//! The store that holds the samples of this machine over time.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use thunderbox_core::{Reduce, TimeGrid, Timestamp};

use crate::MIN_SAMPLE_GAP;
use crate::stack;

/// The history that a store keeps when the declaration states none, in
/// milliseconds. The value is one hour.
pub const DEFAULT_HISTORY_MS: i64 = 3_600_000;

/// The shortest history that a declaration can state, in milliseconds. The
/// value is one minute.
pub const MIN_HISTORY_MS: i64 = 60_000;

/// The longest history that a declaration can state, in milliseconds. The
/// value is 24 hours.
///
/// The limit keeps the memory of the store small. At one sample each second,
/// 24 hours is 86,400 samples of 16 bytes for each series. ADR 0160 in
/// `docs/contributor/adr` states the total for the built-in dashboard.
pub const MAX_HISTORY_MS: i64 = 86_400_000;

/// The shortest time between two samples, in milliseconds.
const GAP_MS: i64 = MIN_SAMPLE_GAP.as_millis() as i64;

/// The count of samples that one block of a series holds. One block holds
/// 16 KiB.
///
/// ADR 0187 in `docs/contributor/adr` records the value and its measurement.
pub const BLOCK: usize = 1024;

/// One sample: its moment and its value.
pub type Sample = (Timestamp, f64);

/// The samples of one series, in the order that the machine produced them.
///
/// The samples sit in blocks of [`BLOCK`] samples. Each block is behind an
/// `Arc`, which is a pointer that counts its owners. A clone of a series
/// therefore copies no sample, and it shares each block. The open of the day
/// files takes such a clone under the lock of the store.
///
/// A series changes a block only while it is the one owner of that block. It
/// copies a block that a clone shares before it adds a sample to it or
/// removes a sample from its end. A clone therefore keeps the samples that it
/// held when the series made it. A series drops a sample at its start with a
/// count, and not with a change of the block.
///
/// Each block holds `BLOCK` samples or fewer, so a full series of `n` samples
/// takes the room of less than `n + 2 * BLOCK` samples. A buffer that doubles
/// as it fills can take almost twice the room of its samples. ADR 0187 in
/// `docs/contributor/adr` records the rules.
#[derive(Debug, Clone, Default)]
pub struct Samples {
    /// The blocks, from the oldest to the newest. Only the newest block can
    /// hold fewer than [`BLOCK`] samples. Each block holds a sample of the
    /// series, unless the series holds one empty block and no sample.
    blocks: VecDeque<Arc<Vec<Sample>>>,
    /// The count of samples at the start of the first block that the series
    /// dropped.
    skip: usize,
    /// The count of samples of the series.
    len: usize,
}

impl Samples {
    /// Returns the count of samples.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when the series holds no sample.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the oldest sample.
    pub fn front(&self) -> Option<Sample> {
        if self.len == 0 {
            return None;
        }
        self.blocks
            .front()
            .and_then(|block| block.get(self.skip).copied())
    }

    /// Returns the newest sample.
    pub fn back(&self) -> Option<Sample> {
        if self.len == 0 {
            return None;
        }
        self.blocks.back().and_then(|block| block.last().copied())
    }

    /// Returns each sample, from the oldest to the newest.
    pub fn iter(&self) -> impl Iterator<Item = Sample> + Clone + '_ {
        let skip = self.skip;
        self.blocks
            .iter()
            .enumerate()
            .flat_map(move |(index, block)| {
                let from = if index == 0 { skip } else { 0 };
                block.get(from..).unwrap_or_default().iter().copied()
            })
    }

    /// Returns each sample from the moment `from` to the moment `to`, with
    /// both ends, from the oldest to the newest.
    ///
    /// The store keeps the samples of a series in the order of time. The
    /// method therefore finds the first block of the range with a binary
    /// search, and it stops at the first sample after `to`. A query of a short
    /// range reads few samples of a long history.
    pub fn between(&self, from: Timestamp, to: Timestamp) -> impl Iterator<Item = Sample> + '_ {
        // Each block before `first` holds only samples before `from`.
        let first = self
            .blocks
            .partition_point(|block| block.last().is_some_and(|(at, _)| *at < from));
        let skip = self.skip;
        self.blocks
            .iter()
            .enumerate()
            .skip(first)
            .flat_map(move |(index, block)| {
                let start = if index == 0 { skip } else { 0 };
                block.get(start..).unwrap_or_default().iter().copied()
            })
            .skip_while(move |(at, _)| *at < from)
            .take_while(move |(at, _)| *at <= to)
    }

    /// Returns the count of the samples that [`Samples::between`] returns.
    ///
    /// The method finds each end of the range with a binary search, so it reads
    /// few samples of a long range.
    fn count_between(&self, from: Timestamp, to: Timestamp) -> usize {
        // Returns the count of samples before the first sample that `is_before`
        // rejects. The count holds the samples that the series dropped from its
        // first block.
        let count = |is_before: &dyn Fn(Timestamp) -> bool| {
            let full = self
                .blocks
                .partition_point(|block| block.last().is_some_and(|(at, _)| is_before(*at)));
            let rest = self
                .blocks
                .get(full)
                .map_or(0, |block| block.partition_point(|(at, _)| is_before(*at)));
            // Only the newest block can hold fewer samples than `BLOCK`.
            let before = self.blocks.iter().take(full).map(|block| block.len());
            (before.sum::<usize>() + rest).max(self.skip)
        };
        count(&|at| at <= to).saturating_sub(count(&|at| at < from))
    }

    /// Adds a sample at the end.
    pub fn push_back(&mut self, sample: Sample) {
        if !self.blocks.back().is_some_and(|block| block.len() < BLOCK) {
            self.blocks.push_back(Arc::default());
        }
        if let Some(block) = self.blocks.back_mut() {
            owned(block).push(sample);
            self.len += 1;
        }
    }

    /// Removes the newest sample.
    pub fn pop_back(&mut self) {
        if self.len == 0 {
            return;
        }
        if let Some(block) = self.blocks.back_mut() {
            owned(block).pop();
        }
        self.len -= 1;
        if self.len == 0 {
            self.blocks.clear();
            self.skip = 0;
        } else if self.blocks.back().is_some_and(|block| block.is_empty()) {
            self.blocks.pop_back();
        }
    }

    /// Removes the oldest sample.
    ///
    /// The method changes no block. It drops a block when it removed each
    /// sample of that block.
    fn pop_front(&mut self) {
        if self.len == 0 {
            return;
        }
        self.skip += 1;
        self.len -= 1;
        if self.len == 0 {
            self.blocks.clear();
            self.skip = 0;
        } else if self
            .blocks
            .front()
            .is_some_and(|block| self.skip >= block.len())
        {
            self.blocks.pop_front();
            self.skip = 0;
        }
    }

    /// Removes each sample.
    ///
    /// The method keeps the newest block when the series is its one owner, so
    /// the next sample allocates nothing.
    fn clear(&mut self) {
        let kept = self.blocks.pop_back().and_then(|mut block| {
            Arc::get_mut(&mut block)?.clear();
            Some(block)
        });
        self.blocks.clear();
        self.blocks.extend(kept);
        self.skip = 0;
        self.len = 0;
    }

    /// Returns the count of samples that the blocks have room for.
    #[cfg(test)]
    fn capacity(&self) -> usize {
        self.blocks.iter().map(|block| block.capacity()).sum()
    }
}

impl IntoIterator for Samples {
    type Item = Sample;
    type IntoIter = Box<dyn Iterator<Item = Sample>>;

    /// Returns each sample, from the oldest to the newest. The iterator frees each
    /// block after its last sample, unless a clone shares the block.
    fn into_iter(self) -> Self::IntoIter {
        let blocks = self.blocks.into_iter();
        Box::new(blocks.flat_map(Arc::unwrap_or_clone).skip(self.skip))
    }
}

impl FromIterator<Sample> for Samples {
    fn from_iter<I: IntoIterator<Item = Sample>>(samples: I) -> Self {
        let mut series = Self::default();
        for sample in samples {
            series.push_back(sample);
        }
        series
    }
}

/// Returns the moment halfway between two moments, for the hole that separates two
/// runs of the program. It returns `None` when no moment lies between them.
pub fn hole_between(last: Timestamp, next: Timestamp) -> Option<Timestamp> {
    let half = i64::try_from((i128::from(next) - i128::from(last)) / 2).unwrap_or(0);
    (half > 0).then(|| last.saturating_add(half))
}

/// Returns the block for a change, and copies it first when a clone shares
/// it.
///
/// The copy has room for [`BLOCK`] samples, so it does not grow again before
/// the series closes it.
fn owned(block: &mut Arc<Vec<Sample>>) -> &mut Vec<Sample> {
    if Arc::get_mut(block).is_none() {
        let mut copy = Vec::with_capacity(BLOCK);
        copy.extend_from_slice(block);
        *block = Arc::new(copy);
    }
    Arc::make_mut(block)
}

/// The samples of this machine, by the name of the series.
///
/// The store applies two rules to each series:
///
/// - The rule of time. A series keeps each sample whose age is from 0 to the
///   history, and it drops each other sample. The age of a sample is the
///   moment of the newest sample less the moment of that sample. The newest
///   sample is the sample that arrived last. A new sample can be earlier than
///   the newest sample, for example after the clock of the machine moves to
///   an earlier time. Each sample that is later than the new sample then has
///   an age below 0, and the series drops it. The samples of a series
///   therefore stay in the order of time.
/// - The rule of count. A series holds `history / MIN_SAMPLE_GAP + 1` samples
///   or fewer. A series that holds that count drops its oldest sample before
///   it takes a new one.
///
/// A sampler that keeps the gap of 250 ms meets both rules at the same sample.
/// The rule of count therefore drops a sample only when the samples arrive
/// closer together than that gap. The collector of the data source keeps that
/// gap, so the rule of count guards against a caller that gives many samples
/// one moment. It keeps the memory of a series inside a limit in that case
/// too.
///
/// The age counts from the newest sample of the same series. A series that
/// gets no new sample therefore keeps its last samples until it gets a new
/// sample, or until the program stops.
///
/// A series starts at its first sample, so a new store reserves no room for a
/// series. ADR 0160 in `docs/contributor/adr` records the two rules. A series
/// keeps its samples in blocks, and [`Samples`] states the rules of the
/// blocks.
#[derive(Debug)]
pub struct History {
    series: BTreeMap<String, Samples>,
    /// The history, in milliseconds.
    keep_ms: i64,
    /// The largest count of samples that one series holds.
    max_samples: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::with_duration(DEFAULT_HISTORY_MS)
    }
}

impl History {
    /// Returns a store that holds no sample and keeps one hour of history.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a store that holds no sample and keeps `keep_ms` milliseconds
    /// of history.
    ///
    /// The caller checks the range of the value.
    pub fn with_duration(keep_ms: i64) -> Self {
        let max_samples = usize::try_from(keep_ms / GAP_MS)
            .unwrap_or(usize::MAX)
            .saturating_add(1);
        Self {
            series: BTreeMap::new(),
            keep_ms,
            max_samples,
        }
    }

    /// Returns each series, with its name, in the order of the names.
    pub fn series(&self) -> impl Iterator<Item = (&String, &Samples)> {
        self.series.iter()
    }

    /// Returns the samples of one series, or `None` for a series that the store does
    /// not hold.
    pub fn samples(&self, name: &str) -> Option<&Samples> {
        self.series.get(name)
    }

    /// Returns the history that the store keeps, in milliseconds.
    pub fn keep_ms(&self) -> i64 {
        self.keep_ms
    }

    /// Adds one sample to one series.
    ///
    /// The method first drops the samples that the rule of time or the rule of
    /// count removes. It then adds the sample. The comment of the struct
    /// states both rules.
    pub fn push(&mut self, name: &str, at: Timestamp, value: f64) {
        let (keep_ms, max_samples) = (self.keep_ms, self.max_samples);
        let series = self.series.entry(name.to_string()).or_default();
        Self::push_into(series, keep_ms, max_samples, at, value);
    }

    /// Adds a sample to `series`, with the rules of [`History::push`].
    fn push_into(
        series: &mut Samples,
        keep_ms: i64,
        max_samples: usize,
        at: Timestamp,
        value: f64,
    ) {
        // The rule of time drops each sample that is later than the new
        // sample, because its age is below 0. The series is in the order of
        // time, so each such sample sits at the back.
        while series.back().is_some_and(|(newest, _)| newest > at) {
            series.pop_back();
        }
        // The subtraction saturates, because a moment can be any number.
        while let Some((oldest, _)) = series.front()
            && (at.saturating_sub(oldest) > keep_ms || series.len() >= max_samples)
        {
            series.pop_front();
        }
        series.push_back((at, value));
    }

    /// Moves each sample of `staged` into this store, and leaves `staged`
    /// empty.
    ///
    /// The method adds the samples of each series with [`History::push`], in
    /// the order of that series, so both rules of the store apply. `staged`
    /// keeps the name and the buffer of each series, so the next sample of
    /// the collector allocates nothing.
    pub fn take_from(&mut self, staged: &mut History) {
        for (name, series) in &mut staged.series {
            for (at, value) in series.iter() {
                self.push(name, at, value);
            }
            series.clear();
        }
    }

    /// Returns a clone of each series that holds a sample, with its name, in
    /// the order of the names.
    ///
    /// The open of the day files calls this method under the lock of the store. It
    /// then saves the samples that the store took before the open. A clone shares
    /// each block of its series, so the method copies no sample. A later change of
    /// the store leaves each clone as it was.
    pub fn snapshot(&self) -> Vec<(String, Samples)> {
        self.series
            .iter()
            .filter(|(_, samples)| !samples.is_empty())
            .map(|(name, samples)| (name.clone(), samples.clone()))
            .collect()
    }

    /// Puts the samples of the store file before the samples of this store,
    /// and returns the count of the saved samples that it kept. The count holds
    /// no hole, because the file holds the holes between two runs.
    ///
    /// `now` is the present moment of the wall clock. The method takes these
    /// steps for each saved series:
    ///
    /// 1. It drops each saved sample that is older than `now` less the
    ///    history, and each saved sample that is later than `now`. A sample
    ///    later than `now` comes from a clock that moved back.
    /// 2. It adds the other saved samples with [`History::push`], in the order
    ///    of the file, so both rules of the store apply.
    /// 3. It adds a hole halfway between the last saved sample and the first
    ///    sample of this store for that series. A series that holds no sample
    ///    in this store takes `now` in place of that first sample. A gap of
    ///    one millisecond or less leaves no moment for the hole, and the
    ///    method then adds none.
    ///
    /// The method then adds each sample of this store after the saved samples,
    /// again with [`History::push`]. The program did not run between the two
    /// parts, so the store holds no sample there. A chart joins two points
    /// across a gap in time, so the hole makes the chart draw a hole there.
    /// ADR 0185 in `docs/contributor/adr` records the rule.
    pub fn restore(
        &mut self,
        saved: impl IntoIterator<Item = (String, impl IntoIterator<Item = Sample>)>,
        now: Timestamp,
    ) -> usize {
        let mut restored = History::with_duration(self.keep_ms);
        let oldest = now.saturating_sub(self.keep_ms);
        let mut kept = 0;
        for (name, samples) in saved {
            let mut last = None;
            let mut series = Samples::default();
            for (at, value) in samples {
                if (oldest..=now).contains(&at) {
                    Self::push_into(&mut series, self.keep_ms, self.max_samples, at, value);
                    kept += usize::from(!value.is_nan());
                    last = Some(at);
                }
            }
            let Some(last) = last else { continue };
            restored.series.insert(name.clone(), series);
            let next = self
                .series
                .get(&name)
                .and_then(Samples::front)
                .map_or(now, |(at, _)| at);
            if let Some(hole) = hole_between(last, next) {
                restored.push(&name, hole, f64::NAN);
            }
        }
        let mut current = std::mem::replace(self, restored);
        self.take_from(&mut current);
        kept
    }

    /// Returns the moment of the newest sample of one series, or `None` for a
    /// series that holds no sample.
    pub fn newest(&self, name: &str) -> Option<Timestamp> {
        self.series
            .get(name)
            .and_then(Samples::back)
            .map(|(at, _)| at)
    }

    /// Returns the name of every series that starts with a prefix.
    ///
    /// The name `cpu.core.` matches every core, and it matches no other series.
    pub fn names_with_prefix(&self, prefix: &str) -> Vec<String> {
        self.series
            .keys()
            .filter(|name| name.starts_with(prefix))
            .cloned()
            .collect()
    }

    /// Returns the samples of one series that sit inside a range of time.
    ///
    /// The method reads each sample up to `to`, and
    /// [`History::range_until`] states the rules. The tests read the store
    /// through it.
    #[cfg(test)]
    pub fn range(
        &self,
        name: &str,
        from: Timestamp,
        to: Timestamp,
        budget: u32,
    ) -> Vec<(Timestamp, f64)> {
        self.range_until(name, from, to, budget, to)
    }

    /// Returns the samples of one series that sit inside a range of time, and
    /// reads no sample after the moment `last`.
    ///
    /// The `budget` is the count of points that the caller asks for. The
    /// answer depends on how many samples the range holds.
    ///
    /// - The range holds `budget` samples or fewer. The method returns each
    ///   sample as it is, with the time of that sample.
    /// - The range holds more samples than `budget`. The method reduces them on
    ///   a [`TimeGrid`]. The width of the grid is the width of the
    ///   range divided by `budget`, and the grid does not move with the range.
    ///   The method returns one point for each step that holds a sample. The
    ///   time of the point is the first moment of the step. The value of the
    ///   point is the largest sample of the step, for a series in no stack
    ///   group. A series in a stack group takes its value of one sample of the
    ///   step, and the next paragraph states that sample.
    ///
    /// A stack group is a set of series that one sample records together
    /// ([`crate::stack`]). Each series of a group gives each step the values of
    /// the same sample: the sample where the sum of the series that rank the
    /// group is the largest. ADR 0192 in `docs/contributor/adr` records the
    /// rule.
    ///
    /// The range holds both of its ends, so the second case can return
    /// `budget + 1` points. A step that holds no sample gives no point. A step
    /// that holds holes alone gives a hole, so a chart draws a hole there.
    ///
    /// The same moment has the same step for as long as the width of the range
    /// stays the same. A range that moves by one sample therefore keeps the
    /// value of each step that it still holds. The method never drops the
    /// peak of the range: the largest sample of a series in no group, and the
    /// sample with the largest sum of a group. That sample is the peak of its
    /// own step. Only the newest step can change, while it fills.
    ///
    /// The grid takes the width from `from` to `to`, whatever `last` holds, so
    /// a moment keeps its step. A query of a stack group passes as `last` the
    /// newest sample that the group held at the first query of the same
    /// moment ([`crate::collect::Store::end_of_group`]). Each other caller
    /// passes `to`.
    ///
    /// A range with no grid keeps the old rule. A range has no grid in three
    /// cases: its width is 0 or less, its width does not fit in the type of
    /// the time, or a step is shorter than one millisecond. The method then takes
    /// `budget` samples at an even distance apart in the order of the samples,
    /// and it always takes the most recent sample.
    pub fn range_until(
        &self,
        name: &str,
        from: Timestamp,
        to: Timestamp,
        budget: u32,
        last: Timestamp,
    ) -> Vec<(Timestamp, f64)> {
        let Some(series) = self.series.get(name) else {
            return Vec::new();
        };
        let until = to.min(last);
        let inside = series.between(from, until);

        let budget = budget.max(1);
        if series.count_between(from, until) <= budget as usize {
            let mut inside: Vec<Sample> = inside.collect();
            // A moment can hold two samples (ADR 0172 in docs/contributor/adr).
            // A series of a stack group keeps the first of them, as each
            // other series of its group does. The parts of the moment then
            // come from one sample.
            if stack::group_of(name).is_some() {
                inside.dedup_by_key(|(at, _)| *at);
            }
            return inside;
        }
        let grid = to
            .checked_sub(from)
            .and_then(|width| TimeGrid::exact(width, budget));
        match (grid, stack::group_of(name)) {
            (Some(grid), Some(group)) => self.reduce_group(&grid, inside, group, from, until),
            // A step that holds only holes returns a hole, so a chart draws a
            // hole there. A step with no sample returns no point.
            (Some(grid), None) => grid
                .largest_of_each_step(inside.map(|(at, value)| (at, Some(value))))
                .into_iter()
                .map(|(at, value)| (at, value.unwrap_or(f64::NAN)))
                .collect(),
            (None, _) => Self::take_evenly(&inside.collect::<Vec<_>>(), budget as usize),
        }
    }

    /// Returns the one number that a step gives for the samples of one series
    /// from the moment `from` to the moment `until`, with both ends.
    ///
    /// The method reads each sample of the range, whatever count of points the
    /// query asks for. The number is therefore the number that the step gives
    /// for an answer with no limit of points. A moment that holds two samples
    /// counts as one value, by the rules of such an answer. A series of a stack
    /// group takes the first sample of the moment, and each other series takes
    /// the largest. ADR 0223 in `docs/contributor/adr` records the rule.
    ///
    /// The method returns `None` when the step has no value that it can use.
    pub fn reduce(
        &self,
        name: &str,
        from: Timestamp,
        until: Timestamp,
        step: Reduce,
    ) -> Option<f64> {
        let takes_first = stack::group_of(name).is_some();
        let mut samples = self.series.get(name)?.between(from, until).peekable();
        step.apply_to(std::iter::from_fn(|| {
            let (at, mut value) = samples.next()?;
            while let Some((_, other)) = samples.next_if(|(moment, _)| *moment == at) {
                if !takes_first {
                    // The method `max` never takes a hole in place of a number.
                    value = value.max(other);
                }
            }
            Some(value)
        }))
    }

    /// Reduces the samples of one series of a stack group to one point for
    /// each step of the grid.
    ///
    /// `inside` holds the samples of the series inside the range, in the order
    /// of time. The rank of a sample is the sum of the finite values that the
    /// series of [`stack::StackGroup::ranked_by`] hold at the moment of that
    /// sample. A sample whose moment no such series holds has no rank. Each
    /// step takes the value of its first sample with the largest rank. A step
    /// whose samples hold no rank takes its largest finite value, and a step
    /// of holes alone takes a hole, as [`TimeGrid::reduce_to_largest`] does.
    ///
    /// The method reads the samples of each series of the rank once, beside
    /// the samples of the series. It therefore costs one pass over each of
    /// them. It copies no sample, and it calculates a step one time for each
    /// step that holds a sample.
    fn reduce_group(
        &self,
        grid: &TimeGrid,
        inside: impl Iterator<Item = Sample>,
        group: usize,
        from: Timestamp,
        to: Timestamp,
    ) -> Vec<(Timestamp, f64)> {
        let mut ranked: Vec<_> = stack::GROUPS[group]
            .ranked_by
            .iter()
            .filter_map(|part| self.series.get(*part))
            .map(|part| part.between(from, to).peekable())
            .collect();
        let mut rank_at = |at: Timestamp| -> Option<f64> {
            let mut sum = None;
            for part in &mut ranked {
                while part.next_if(|(moment, _)| *moment < at).is_some() {}
                if let Some(&(moment, value)) = part.peek()
                    && moment == at
                    && value.is_finite()
                {
                    sum = Some(sum.unwrap_or(0.0) + value);
                }
            }
            sum
        };
        let mut out = Vec::new();
        let mut samples = inside.peekable();
        while let Some(&(first, _)) = samples.peek() {
            let step = grid.step_of(first);
            // The samples are in the order of time. The end of a step at the
            // limit of the type `i64` is not after the last moment, so
            // `step_of` decides there.
            let end = grid.end_of_step(step);
            let in_step = |at: Timestamp| at < end || grid.step_of(at) == step;
            // The sample of the largest rank, and the largest finite value.
            let mut best: Option<(f64, f64)> = None;
            let mut largest: Option<f64> = None;
            while let Some((at, value)) = samples.next_if(|(at, _)| in_step(*at)) {
                if let Some(rank) = rank_at(at)
                    && best.is_none_or(|(kept, _)| rank > kept)
                {
                    best = Some((rank, value));
                }
                if value.is_finite() {
                    largest = Some(largest.map_or(value, |kept| kept.max(value)));
                }
            }
            let value = best.map_or(largest.unwrap_or(f64::NAN), |(_, value)| value);
            out.push((grid.start_of_step(step), value));
        }
        out
    }

    /// Takes `budget` samples at an even distance apart, counted from the
    /// newest sample.
    ///
    /// The result always holds the newest sample. This rule serves a range that
    /// has no grid.
    fn take_evenly(inside: &[(Timestamp, f64)], budget: usize) -> Vec<(Timestamp, f64)> {
        let step = inside.len() as f64 / budget as f64;
        let mut out: Vec<(Timestamp, f64)> = (0..budget)
            .map(|i| {
                let index = inside.len() - 1 - (i as f64 * step) as usize;
                inside[index]
            })
            .collect();
        out.reverse();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(count: usize) -> History {
        let mut history = History::new();
        for i in 0..count {
            history.push("cpu", i as Timestamp * 1000, i as f64);
        }
        history
    }

    /// Returns the moment of each sample of the series `cpu`.
    fn moments(history: &History) -> Vec<Timestamp> {
        history
            .range("cpu", Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .iter()
            .map(|(at, _)| *at)
            .collect()
    }

    #[test]
    fn a_series_that_moves_gives_the_samples_that_it_still_holds() {
        let count = 2 * BLOCK as i64 + 10;
        for dropped in [0, 5, BLOCK as i64 + 7] {
            let mut series: Samples = (0..count).map(|at| (at, at as f64)).collect();
            for _ in 0..dropped {
                series.pop_front();
            }
            let shared = series.clone();
            assert!(series.into_iter().eq(shared.iter()));
            assert_eq!(shared.front(), Some((dropped, dropped as f64)));
        }
    }

    #[test]
    fn take_from_moves_each_staged_sample_and_leaves_the_staging_empty() {
        let mut store = History::with_duration(60_000);
        store.push("cpu", 0, 1.0);
        let mut staged = History::new();
        staged.push("cpu", 1_000, 2.0);
        staged.push("memory", 1_000, 3.0);
        store.take_from(&mut staged);
        assert_eq!(
            store.range("cpu", Timestamp::MIN, Timestamp::MAX, u32::MAX),
            vec![(0, 1.0), (1_000, 2.0)],
            "The store must keep its sample and add the staged sample after it."
        );
        assert_eq!(
            store.range("memory", Timestamp::MIN, Timestamp::MAX, u32::MAX),
            vec![(1_000, 3.0)],
            "The store must add a series that it did not hold."
        );
        assert!(
            staged.series.values().all(Samples::is_empty),
            "The staging must hold no sample after the move."
        );
        // The rule of time of the store applies to each staged sample.
        staged.push("cpu", 61_000, 4.0);
        store.take_from(&mut staged);
        assert_eq!(
            moments(&store),
            vec![1_000, 61_000],
            "A staged sample must drop each sample that is older than the history of the store."
        );
    }

    #[test]
    fn a_move_from_the_staging_keeps_the_block_of_the_staging() {
        let mut store = History::new();
        let mut staged = History::new();
        staged.push("cpu", 1_000, 1.0);
        store.take_from(&mut staged);
        let kept = &staged.series["cpu"];
        assert_eq!(
            kept.blocks.len(),
            1,
            "The staging must keep its block, so the next sample allocates nothing."
        );
        assert!(kept.capacity() > 0 && kept.is_empty());
    }

    /// The present moment of the tests of a restore.
    const NOW: Timestamp = 1_700_000_600_000;

    /// Returns the samples of a series of the store, with the bits of each
    /// value, so that a hole compares equal to a hole.
    fn bits_of(history: &History, name: &str) -> Vec<(Timestamp, u64)> {
        history
            .range(name, Timestamp::MIN, Timestamp::MAX, u32::MAX)
            .iter()
            .map(|(at, value)| (*at, value.to_bits()))
            .collect()
    }

    /// Returns samples one second apart from `from` to `to`, with the value 1.
    fn saved(from: Timestamp, to: Timestamp) -> Vec<(Timestamp, f64)> {
        (from / 1000..=to / 1000).map(|s| (s * 1000, 1.0)).collect()
    }

    #[test]
    fn a_restore_drops_each_saved_sample_older_than_the_history() {
        let mut history = History::with_duration(60_000);
        let kept = history.restore(
            vec![("cpu".to_string(), saved(NOW - 120_000, NOW - 10_000))],
            NOW,
        );
        assert_eq!(
            kept, 51,
            "The store must keep the samples of the last minute."
        );
        let moments = moments(&history);
        assert_eq!(
            moments.first(),
            Some(&(NOW - 60_000)),
            "The oldest sample must be one history older than the present moment."
        );
    }

    #[test]
    fn a_restore_drops_a_saved_sample_later_than_the_present_moment() {
        // The clock of the machine moved back after the program wrote the file.
        let mut history = History::with_duration(60_000);
        let kept = history.restore(
            vec![("cpu".to_string(), saved(NOW - 5_000, NOW + 5_000))],
            NOW,
        );
        assert_eq!(
            kept, 6,
            "The store must keep no sample after the present moment."
        );
        assert!(moments(&history).iter().all(|at| *at <= NOW));
    }

    #[test]
    fn a_restore_puts_a_hole_between_the_saved_samples_and_the_new_samples() {
        let mut history = History::with_duration(60_000);
        history.push("cpu", NOW - 2_000, 5.0);
        history.push("cpu", NOW, 6.0);
        history.restore(
            vec![("cpu".to_string(), saved(NOW - 30_000, NOW - 20_000))],
            NOW,
        );
        let samples = bits_of(&history, "cpu");
        let hole = samples
            .iter()
            .position(|(_, bits)| f64::from_bits(*bits).is_nan())
            .expect("The store must hold a hole after a restore.");
        assert_eq!(
            samples[hole - 1].0,
            NOW - 20_000,
            "The hole must follow the last saved sample."
        );
        assert_eq!(
            samples[hole].0,
            NOW - 11_000,
            "The hole must stand halfway between the last saved sample and the first new sample."
        );
        assert_eq!(
            samples[hole + 1..],
            [(NOW - 2_000, 5.0_f64.to_bits()), (NOW, 6.0_f64.to_bits())],
            "The new samples must follow the hole."
        );
    }

    #[test]
    fn a_restore_puts_the_hole_before_the_present_moment_for_a_series_with_no_new_sample() {
        let mut history = History::with_duration(60_000);
        history.restore(
            vec![("temperature".to_string(), saved(NOW - 30_000, NOW - 20_000))],
            NOW,
        );
        let samples = bits_of(&history, "temperature");
        assert_eq!(samples.len(), 12);
        assert_eq!(samples[11].0, NOW - 10_000);
        assert!(f64::from_bits(samples[11].1).is_nan());
    }

    #[test]
    fn a_restore_with_no_room_between_the_two_parts_adds_no_hole() {
        let mut history = History::with_duration(60_000);
        history.push("cpu", NOW - 999, 5.0);
        history.restore(vec![("cpu".to_string(), vec![(NOW - 1_000, 1.0)])], NOW);
        assert_eq!(
            bits_of(&history, "cpu"),
            vec![
                (NOW - 1_000, 1.0_f64.to_bits()),
                (NOW - 999, 5.0_f64.to_bits())
            ],
            "A gap of one millisecond leaves no moment for a hole."
        );
    }

    #[test]
    fn a_snapshot_returns_each_series_in_the_order_of_the_names() {
        let mut history = History::new();
        history.push("memory", 0, 1.0);
        history.push("cpu", 0, 2.0);
        let names: Vec<String> = history
            .snapshot()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, vec!["cpu", "memory"]);
    }

    /// Returns the samples of a series with the bits of each value.
    fn bits_of_samples(samples: &Samples) -> Vec<(Timestamp, u64)> {
        samples
            .iter()
            .map(|(at, value)| (at, value.to_bits()))
            .collect()
    }

    #[test]
    fn a_snapshot_shares_each_block_and_copies_no_sample() {
        let mut history = History::with_duration(86_400_000);
        for second in 0..3_000 {
            history.push("cpu", second * 1000, 1.0);
        }
        let snapshot = history.snapshot();
        let store = &history.series["cpu"];
        let copy = &snapshot[0].1;
        assert_eq!(
            store.blocks.len(),
            3,
            "3,000 samples must fill three blocks."
        );
        for (mine, theirs) in store.blocks.iter().zip(&copy.blocks) {
            assert!(
                Arc::ptr_eq(mine, theirs),
                "The snapshot must share each block of the store, and copy no sample."
            );
        }
    }

    #[test]
    fn a_snapshot_keeps_its_samples_while_the_store_changes() {
        let mut history = History::with_duration(60_000);
        for second in 0..=2_000 {
            history.push("cpu", second * 250, second as f64);
        }
        let snapshot = history.snapshot();
        let before = bits_of(&history, "cpu");
        assert_eq!(bits_of_samples(&snapshot[0].1), before);

        // The store adds samples into the block that the snapshot shares, and
        // it drops old samples at its start.
        for second in 2_001..=2_100 {
            history.push("cpu", second * 250, -1.0);
        }
        // The clock moves back, so the store drops samples at its end.
        history.push("cpu", 400_000, -2.0);
        assert_eq!(
            bits_of_samples(&snapshot[0].1),
            before,
            "A change of the store must leave each sample of the snapshot as it was."
        );
        assert_eq!(
            history.series["cpu"].back(),
            Some((400_000, -2.0)),
            "The store must still take each change."
        );
        // A sample after a gap longer than the history empties the store.
        history.push("cpu", 10_000_000, -3.0);
        assert_eq!(bits_of_samples(&snapshot[0].1), before);
        assert_eq!(moments(&history), vec![10_000_000]);
    }

    #[test]
    fn a_block_that_the_store_copies_has_the_room_of_one_block() {
        // The second block holds 476 samples when the snapshot shares it. The
        // next sample makes the store copy that block, and the store then
        // fills it to the end.
        let mut history = History::with_duration(86_400_000);
        for second in 0..1_500 {
            history.push("cpu", second * 1000, 1.0);
        }
        let snapshot = history.snapshot();
        for second in 1_500..2_048 {
            history.push("cpu", second * 1000, 2.0);
        }
        let series = &history.series["cpu"];
        assert_eq!(series.blocks.len(), 2);
        assert!(
            series.blocks.iter().all(|block| block.capacity() == BLOCK),
            "Each full block must take the room of one block. {:?}",
            series
                .blocks
                .iter()
                .map(|block| block.capacity())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            snapshot[0].1.len(),
            1_500,
            "The snapshot must keep its samples."
        );
    }

    #[test]
    fn a_series_gives_each_sample_again_across_the_ends_of_its_blocks() {
        // The series drops samples at its start and at its end across the
        // ends of blocks, and it must stay equal to a plain list.
        let mut series = Samples::default();
        let mut plain: VecDeque<Sample> = VecDeque::new();
        for i in 0..5_000_i64 {
            series.push_back((i, i as f64));
            plain.push_back((i, i as f64));
            if i % 3 == 0 {
                series.pop_front();
                plain.pop_front();
            }
            if i % 7 == 0 {
                series.pop_back();
                plain.pop_back();
            }
            assert_eq!(series.len(), plain.len());
            assert_eq!(series.front(), plain.front().copied());
            assert_eq!(series.back(), plain.back().copied());
        }
        assert!(series.iter().eq(plain.iter().copied()));
        while !plain.is_empty() {
            series.pop_front();
            plain.pop_front();
            assert!(series.iter().eq(plain.iter().copied()));
        }
        assert!(series.is_empty() && series.blocks.is_empty());
    }

    #[test]
    fn a_range_holds_the_samples_of_a_filter_of_the_whole_series() {
        // Two samples share each tenth moment, and the store dropped the
        // first 700 samples, so the first block starts after a part that the
        // series dropped.
        let mut history = History::with_duration(4_000_000);
        for second in 0..4_700_i64 {
            history.push("cpu", second * 1000, second as f64);
            if second % 10 == 0 {
                history.push("cpu", second * 1000, -(second as f64));
            }
        }
        let series = &history.series["cpu"];
        assert!(series.blocks.len() > 3);
        for (from, to) in [
            (Timestamp::MIN, Timestamp::MAX),
            (0, 699_000),
            (700_000, 700_000),
            (1_023_500, 1_025_000),
            (2_000_000, 2_000_000),
            (2_000_001, 2_000_999),
            (4_699_000, Timestamp::MAX),
            (4_700_000, Timestamp::MAX),
            (3_000_000, 1_000_000),
        ] {
            let expected: Vec<Sample> = series
                .iter()
                .filter(|(at, _)| *at >= from && *at <= to)
                .collect();
            assert_eq!(
                bits_of_slice(&series.between(from, to).collect::<Vec<_>>()),
                bits_of_slice(&expected),
                "The range from {from} to {to} must hold each sample inside it."
            );
        }
    }

    /// Returns the moment and the bits of the value of each sample.
    fn bits_of_slice(samples: &[Sample]) -> Vec<(Timestamp, u64)> {
        samples
            .iter()
            .map(|(at, value)| (*at, value.to_bits()))
            .collect()
    }

    #[test]
    fn a_full_day_of_one_series_takes_little_more_room_than_its_samples() {
        // One sample each second for two days. The store keeps 86,401
        // samples, the last 24 hours. A buffer that doubles as it fills takes
        // the room of 131,072 samples.
        let mut history = History::with_duration(86_400_000);
        for second in 0..=2 * 86_400 {
            history.push("cpu", second * 1000, 1.0);
        }
        let series = &history.series["cpu"];
        assert_eq!(series.len(), 86_401);
        assert!(
            series.capacity() < 86_401 + 2 * BLOCK,
            "A full day must take the room of fewer than 86,401 + 2 blocks of samples. {}",
            series.capacity()
        );
    }

    #[test]
    fn a_reduced_step_that_holds_only_a_hole_returns_a_hole() {
        // The store holds 200 samples, and the budget is 50, so the method
        // reduces them. The samples from 100 to 109 seconds are holes.
        let mut history = History::new();
        for i in 0..200 {
            let value = if (100..110).contains(&i) {
                f64::NAN
            } else {
                1.0
            };
            history.push("cpu", i * 1000, value);
        }
        let out = history.range("cpu", 0, 199_000, 50);
        assert!(
            out.iter().any(|(_, value)| value.is_nan()),
            "A step of holes alone must return a hole, so a chart draws a hole. {out:?}"
        );
    }

    #[test]
    fn a_new_store_keeps_one_hour_of_samples() {
        let mut history = History::new();
        history.push("cpu", 0, 1.0);
        history.push("cpu", 3_600_000, 2.0);
        assert_eq!(
            moments(&history),
            vec![0, 3_600_000],
            "The store must keep a sample that is one hour older than the newest sample."
        );
        history.push("cpu", 3_600_001, 3.0);
        assert_eq!(
            moments(&history),
            vec![3_600_000, 3_600_001],
            "The store must drop a sample that is more than one hour older than the newest sample."
        );
    }

    #[test]
    fn a_stated_duration_keeps_each_younger_sample_and_drops_each_older_one() {
        let mut history = History::with_duration(1_800_000);
        for second in 0..=3_600 {
            history.push("cpu", second * 1000, second as f64);
        }
        let kept = moments(&history);
        let expected: Vec<Timestamp> = (1_800..=3_600).map(|second| second * 1000).collect();
        assert_eq!(
            kept, expected,
            "A history of 30 minutes must keep the last 30 minutes and no older sample."
        );
    }

    #[test]
    fn a_sample_after_a_gap_longer_than_the_history_drops_each_older_sample() {
        // The collector takes no sample while the machine sleeps. A machine
        // that sleeps for ten minutes therefore gives a gap of ten minutes
        // between two samples.
        let mut history = History::with_duration(60_000);
        for second in 0..60 {
            history.push("cpu", second * 1000, 1.0);
        }
        history.push("cpu", 600_000, 2.0);
        assert_eq!(
            moments(&history),
            vec![600_000],
            "One new sample must drop each sample that is older than the history."
        );
    }

    #[test]
    fn a_sample_from_before_the_newest_sample_drops_each_later_sample() {
        // The clock of the machine moves from the moment 600 s to the moment
        // 480 s. The series must then hold no sample from the time before
        // that move, and it must hold the new samples in the order of time.
        let mut history = History::with_duration(60_000);
        for second in 0..=600 {
            history.push("cpu", second * 1000, 1.0);
        }
        history.push("cpu", 480_000, 2.0);
        assert_eq!(
            moments(&history),
            vec![480_000],
            "A sample at an earlier moment must drop each sample after that moment."
        );
        for second in 481..=600 {
            history.push("cpu", second * 1000, 2.0);
        }
        let expected: Vec<Timestamp> = (540..=600).map(|second| second * 1000).collect();
        assert_eq!(
            moments(&history),
            expected,
            "The series must hold the last minute of the new samples alone."
        );
    }

    #[test]
    fn a_sample_at_the_moment_of_the_newest_sample_drops_no_sample() {
        // A caller can give two samples the same moment. The older sample
        // then has an age of 0, and the rule of time keeps it.
        let mut history = History::with_duration(60_000);
        history.push("cpu", 1_000, 1.0);
        history.push("cpu", 1_000, 2.0);
        assert_eq!(
            history.range("cpu", Timestamp::MIN, Timestamp::MAX, u32::MAX),
            vec![(1_000, 1.0), (1_000, 2.0)],
            "A sample with an age of 0 must stay."
        );
    }

    #[test]
    fn a_fast_sampler_meets_the_limit_of_count() {
        // A history of one minute holds 60,000 / 250 + 1 = 241 samples or
        // fewer. These samples stand 1 millisecond apart, so the rule of time
        // drops none of them.
        let mut history = History::with_duration(60_000);
        for i in 0..1000 {
            history.push("cpu", i, i as f64);
        }
        let kept = history.range("cpu", Timestamp::MIN, Timestamp::MAX, u32::MAX);
        assert_eq!(kept.len(), 241, "The rule of count must limit the series.");
        assert_eq!(kept[0].1, 759.0, "The store must drop the oldest samples.");
        assert_eq!(kept[240].1, 999.0, "The store must keep the newest sample.");
    }

    #[test]
    fn a_sampler_at_the_shortest_gap_fills_the_limit_of_count_exactly() {
        // A sampler that keeps the gap of 250 ms meets both rules at the same
        // sample. The limit of count then drops no sample that the rule of
        // time keeps.
        let mut history = History::with_duration(60_000);
        for i in 0..=480 {
            history.push("cpu", i * 250, i as f64);
        }
        let kept = moments(&history);
        let expected: Vec<Timestamp> = (240..=480).map(|i| i * 250).collect();
        assert_eq!(
            kept, expected,
            "The store must keep each sample of the last minute and no older sample."
        );
    }

    #[test]
    fn a_full_series_does_not_grow_its_blocks_past_the_limit_of_count() {
        // A history of 63,750 ms holds 63,750 / 250 + 1 = 256 samples or fewer.
        // The samples stand 1 millisecond apart, so the rule of count drops
        // them. A series that never dropped a block would hold each of the
        // 10,000 samples.
        let mut history = History::with_duration(63_750);
        for i in 0..10_000 {
            history.push("cpu", i, i as f64);
        }
        let series = &history.series["cpu"];
        assert_eq!(
            series.len(),
            256,
            "The rule of count must limit the series."
        );
        assert!(
            series.capacity() < 256 + 2 * BLOCK,
            "The blocks must not grow past the limit of count and two blocks. {}",
            series.capacity()
        );
    }

    #[test]
    fn a_series_allocates_nothing_before_its_first_sample() {
        let mut history = History::with_duration(86_400_000);
        assert!(
            history.series.is_empty(),
            "A new store must hold no series, so it holds no buffer."
        );
        history.push("cpu", 0, 1.0);
        let capacity = history.series["cpu"].capacity();
        assert!(
            capacity < 1024,
            "The first sample must not reserve the room of the whole history. {capacity}"
        );
    }

    #[test]
    fn range_returns_only_the_samples_inside_the_range() {
        let history = filled(100);
        let out = history.range("cpu", 10_000, 20_000, u32::MAX);
        assert_eq!(out.len(), 11);
        assert_eq!(out.first().unwrap().0, 10_000);
        assert_eq!(out.last().unwrap().0, 20_000);
    }

    #[test]
    fn range_returns_the_samples_in_order() {
        let history = filled(1000);
        let out = history.range("cpu", 0, 999_000, 50);
        assert!(
            out.windows(2).all(|w| w[0].0 < w[1].0),
            "The times must rise."
        );
    }

    /// Returns a store of `count` samples, one each second. The values are
    /// fixed, they differ from each other, and they do not rise or fall in
    /// order.
    fn scattered(count: usize) -> History {
        let mut history = History::new();
        for i in 0..count {
            let value = (i * i * 31 + i * 7) % 1009;
            history.push("cpu", i as Timestamp * 1000, value as f64);
        }
        history
    }

    /// Returns the answers for `windows` windows of 120 seconds. Each window
    /// starts one sample after the window before it.
    fn successive_answers(history: &History, windows: usize) -> Vec<Vec<(Timestamp, f64)>> {
        (0..windows)
            .map(|k| {
                let from = 300_000 + k as Timestamp * 1000;
                history.range("cpu", from, from + 120_000, 50)
            })
            .collect()
    }

    #[test]
    fn a_moment_that_two_successive_answers_share_holds_the_same_value() {
        let history = scattered(1000);
        let answers = successive_answers(&history, 100);
        let mut compared = 0;
        for pair in answers.windows(2) {
            let (older, newer) = (&pair[0], &pair[1]);
            let newest_step = older.last().unwrap().0;
            let oldest_step = newer.first().unwrap().0;
            for (at, value) in older {
                if *at == newest_step || *at == oldest_step {
                    // The newest step can still fill. The oldest step can lose
                    // a sample that left the window.
                    continue;
                }
                if let Some((_, other)) = newer.iter().find(|(t, _)| t == at) {
                    assert_eq!(value, other, "The value at {at} changed.");
                    compared += 1;
                }
            }
        }
        assert!(compared > 4000, "The test compared {compared} values.");
    }

    #[test]
    fn the_largest_sample_of_the_range_is_in_each_answer() {
        let history = scattered(1000);
        for k in 0..100 {
            let from = 300_000 + k * 1000;
            let to = from + 120_000;
            let largest = (from / 1000..=to / 1000)
                .map(|i| ((i * i * 31 + i * 7) % 1009) as f64)
                .fold(f64::MIN, f64::max);
            let answer = history.range("cpu", from, to, 50);
            let best = answer.iter().map(|(_, v)| *v).fold(f64::MIN, f64::max);
            assert_eq!(best, largest, "The window from {from} dropped its largest.");
        }
    }

    #[test]
    fn a_range_with_fewer_samples_than_the_budget_returns_each_sample() {
        let history = scattered(1000);
        let out = history.range("cpu", 10_000, 40_000, 50);
        let times: Vec<Timestamp> = out.iter().map(|(at, _)| *at).collect();
        let expected: Vec<Timestamp> = (10..=40).map(|i| i * 1000).collect();
        assert_eq!(times, expected, "Each sample keeps the time that it has.");
        for (at, value) in &out {
            let i = (*at / 1000) as usize;
            assert_eq!(*value, ((i * i * 31 + i * 7) % 1009) as f64);
        }
    }

    #[test]
    fn a_step_with_no_sample_gives_no_point() {
        let mut history = History::new();
        for i in (0..100).chain(200..300) {
            history.push("cpu", i * 1000, i as f64);
        }
        let out = history.range("cpu", 0, 300_000, 50);
        assert!(
            out.iter().all(|(at, _)| !(102_000..=192_000).contains(at)),
            "The hole must stay a hole. {out:?}"
        );
        assert!(out.iter().any(|(at, _)| *at < 102_000));
        assert!(out.iter().any(|(at, _)| *at > 192_000));
    }

    #[test]
    fn a_reduced_answer_holds_the_time_of_a_step_and_not_the_time_of_a_sample() {
        let history = scattered(1000);
        let out = history.range("cpu", 300_000, 420_000, 50);
        // The step is 2,400 milliseconds, so each time is a multiple of 2,400
        // that the plot of 120 seconds and 50 points gives.
        for (at, _) in &out {
            assert_eq!(*at * 50 % 120_000, 0, "The time {at} is not a step start.");
        }
    }

    #[test]
    fn a_range_with_no_grid_keeps_the_old_rule() {
        let history = filled(1000);
        let wide = history.range("cpu", i64::MIN, i64::MAX, 50);
        assert_eq!(wide.len(), 50, "The width does not fit in the time type.");
        assert_eq!(wide.last().unwrap().1, 999.0, "The newest sample stays.");
        assert!(wide.windows(2).all(|w| w[0].0 < w[1].0));

        // Twenty samples inside nine milliseconds, and a budget of ten. The
        // step would be shorter than one millisecond.
        let mut crowded = History::new();
        for i in 0..20 {
            crowded.push("cpu", i / 2, i as f64);
        }
        let out = crowded.range("cpu", 0, 9, 10);
        assert_eq!(out.len(), 10);
        assert_eq!(out.last().unwrap().1, 19.0);
    }

    #[test]
    fn a_reduced_answer_holds_at_most_one_point_more_than_the_budget() {
        let history = filled(1000);
        let out = history.range("cpu", 0, 999_000, 50);
        assert!(out.len() > 40 && out.len() <= 51, "{}", out.len());
    }

    #[test]
    fn range_of_a_series_that_is_not_there_is_empty() {
        assert!(History::new().range("nothing", 0, 1, 10).is_empty());
    }

    #[test]
    fn a_budget_of_zero_still_returns_a_sample() {
        let history = filled(100);
        assert_eq!(history.range("cpu", 0, Timestamp::MAX, 0).len(), 1);
    }

    #[test]
    fn names_with_prefix_finds_each_core_and_nothing_else() {
        let mut history = History::new();
        history.push("cpu", 0, 1.0);
        history.push("cpu.core.0", 0, 1.0);
        history.push("cpu.core.1", 0, 1.0);
        assert_eq!(history.names_with_prefix("cpu.core.").len(), 2);
        assert!(history.names_with_prefix("memory").is_empty());
    }

    #[test]
    fn range_does_not_panic_for_ends_at_the_limits_of_the_number() {
        let history = filled(100);
        for from in [i64::MIN, 0, i64::MAX] {
            for to in [i64::MIN, 0, i64::MAX] {
                for budget in [0, 1, 7, u32::MAX] {
                    let out = history.range("cpu", from, to, budget);
                    assert!(out.len() <= 100);
                }
            }
        }
        assert_eq!(
            history.range("cpu", i64::MIN, i64::MAX, u32::MAX).len(),
            100
        );
        assert!(
            history
                .range("cpu", i64::MAX, i64::MIN, u32::MAX)
                .is_empty()
        );
    }

    // The tests below hold the reduce of a stack group. ADR 0192 in
    // docs/contributor/adr records the rule.

    /// Returns a store of 100 samples of the user time and the system time,
    /// one each second from the moment 0. The function `shares` gives the
    /// two values of each sample.
    fn processor(shares: impl Fn(i64) -> (f64, f64)) -> History {
        let mut history = History::new();
        for i in 0..100 {
            let (user, system) = shares(i);
            history.push("cpu.user", i * 1000, user);
            history.push("cpu.system", i * 1000, system);
        }
        history
    }

    /// Returns the values of a reduced answer of the window from 0 to 100
    /// seconds, in 50 steps of 2 seconds. Each step holds two samples.
    fn steps_of(history: &History, name: &str) -> Vec<f64> {
        let out = history.range(name, 0, 100_000, 50);
        assert_eq!(out.len(), 50, "The answer holds one point for each step.");
        out.iter().map(|(_, value)| *value).collect()
    }

    #[test]
    fn each_part_of_a_stack_group_takes_its_value_of_the_sample_with_the_largest_sum() {
        // The first sample of each step gives 90 and 5, a sum of 95. The
        // second sample gives 40 and 50, a sum of 90. The largest of each part
        // by itself would give 90 and 50, a sum of 140.
        let history = processor(|i| {
            if i % 2 == 0 {
                (90.0, 5.0)
            } else {
                (40.0, 50.0)
            }
        });
        assert_eq!(steps_of(&history, "cpu.user"), vec![90.0; 50]);
        assert_eq!(steps_of(&history, "cpu.system"), vec![5.0; 50]);
        let other = processor(|i| {
            if i % 2 == 0 {
                (40.0, 50.0)
            } else {
                (90.0, 5.0)
            }
        });
        assert_eq!(steps_of(&other, "cpu.user"), vec![90.0; 50]);
        assert_eq!(steps_of(&other, "cpu.system"), vec![5.0; 50]);
    }

    #[test]
    fn the_first_sample_wins_a_tie_of_the_sum_for_each_part_of_the_group() {
        let history = processor(|i| {
            if i % 2 == 0 {
                (60.0, 20.0)
            } else {
                (20.0, 60.0)
            }
        });
        assert_eq!(steps_of(&history, "cpu.user"), vec![60.0; 50]);
        assert_eq!(steps_of(&history, "cpu.system"), vec![20.0; 50]);
    }

    #[test]
    fn each_reduced_step_of_the_group_holds_one_sample_and_the_range_keeps_the_largest_sum() {
        // Values that rise and fall, with a sum of 100 or less in each sample.
        let share = |i: i64, by: f64| 50.0 + 45.0 * ((i as f64) / by).sin();
        let history = processor(|i| {
            let user = share(i, 3.0);
            (user, (100.0 - user) * share(i, 7.0) / 100.0)
        });
        let users = steps_of(&history, "cpu.user");
        let systems = steps_of(&history, "cpu.system");
        let samples: Vec<(f64, f64)> = (0..100)
            .map(|i| {
                let at = i * 1000;
                let value = |name| {
                    history
                        .range(name, at, at, u32::MAX)
                        .first()
                        .map(|(_, value)| *value)
                        .expect("Each moment holds a sample.")
                };
                (value("cpu.user"), value("cpu.system"))
            })
            .collect();
        for (step, (user, system)) in users.iter().zip(&systems).enumerate() {
            let pair = &samples[2 * step..2 * step + 2];
            assert!(
                pair.contains(&(*user, *system)),
                "Step {step} holds the values {user} and {system} of one sample: {pair:?}."
            );
            assert!(user + system <= 100.0, "Step {step} passes 100.");
        }
        let largest = |sums: &mut dyn Iterator<Item = f64>| sums.fold(f64::MIN, f64::max);
        assert_eq!(
            largest(&mut users.iter().zip(&systems).map(|(u, s)| u + s)),
            largest(&mut samples.iter().map(|(u, s)| u + s)),
            "The reduced answer keeps the largest sum of the range."
        );
    }

    #[test]
    fn the_memory_group_takes_the_sample_with_the_most_memory_that_is_not_free() {
        // The first sample of each step holds 8 in use and 2 of cache, and
        // the second sample holds 6 in use and 5 of cache. The second sample
        // has more memory that is not free, so each part takes its value.
        let mut history = History::new();
        for i in 0..100 {
            let (apps, used, cache, free) = if i % 2 == 0 {
                (5.0, 8.0, 2.0, 6.0)
            } else {
                (4.0, 6.0, 5.0, 5.0)
            };
            for (name, value) in [
                ("memory.apps", apps),
                ("memory.bytes", used),
                ("memory.cache", cache),
                ("memory.free", free),
            ] {
                history.push(name, i * 1000, value);
            }
        }
        assert_eq!(steps_of(&history, "memory.apps"), vec![4.0; 50]);
        assert_eq!(steps_of(&history, "memory.bytes"), vec![6.0; 50]);
        assert_eq!(steps_of(&history, "memory.cache"), vec![5.0; 50]);
        assert_eq!(steps_of(&history, "memory.free"), vec![5.0; 50]);
    }

    #[test]
    fn a_series_in_no_group_keeps_the_largest_sample_of_each_step_by_itself() {
        let mut history = History::new();
        for i in 0..100 {
            let (cpu, memory) = if i % 2 == 0 {
                (90.0, 5.0)
            } else {
                (40.0, 50.0)
            };
            history.push("cpu", i * 1000, cpu);
            history.push("memory", i * 1000, memory);
        }
        assert_eq!(steps_of(&history, "cpu"), vec![90.0; 50]);
        assert_eq!(steps_of(&history, "memory"), vec![50.0; 50]);
    }

    #[test]
    fn a_step_of_a_group_with_no_rank_keeps_the_largest_value_or_the_hole() {
        // The store holds no series that ranks the memory, so no sample holds
        // a rank. The first 50 samples hold holes alone.
        let mut history = History::new();
        for i in 0..100 {
            let value = match i {
                0..50 => f64::NAN,
                _ if i % 2 == 0 => 3.0,
                _ => 7.0,
            };
            history.push("memory.apps", i * 1000, value);
        }
        let steps = steps_of(&history, "memory.apps");
        assert!(steps[..25].iter().all(|value| value.is_nan()), "{steps:?}");
        assert_eq!(steps[25..], vec![7.0; 25]);
    }

    #[test]
    fn a_hole_of_the_parts_that_rank_a_group_gives_that_sample_no_rank() {
        // The store puts a hole into each series after a restore. The hole has
        // no rank, so the sample beside it gives the step its values.
        let history = processor(|i| {
            if i % 2 == 0 {
                (f64::NAN, f64::NAN)
            } else {
                (30.0, 10.0)
            }
        });
        assert_eq!(steps_of(&history, "cpu.user"), vec![30.0; 50]);
        assert_eq!(steps_of(&history, "cpu.system"), vec![10.0; 50]);
    }

    #[test]
    fn a_range_with_a_last_moment_reads_no_later_sample_and_keeps_the_grid_of_the_window() {
        // The sum rises with each sample, so the last sample of each step
        // gives the point of the step. The window of 100 seconds in 25 steps
        // gives steps of 4 seconds. The step 12 starts at 48 seconds.
        let history = processor(|i| (i as f64, 50.0));
        let whole = history.range("cpu.user", 0, 100_000, 25);
        let until = history.range_until("cpu.user", 0, 100_000, 25, 49_000);
        assert_eq!(
            until[..12],
            whole[..12],
            "Each earlier step stays the same."
        );
        assert_eq!(whole[12], (48_000, 51.0));
        assert_eq!(
            until[12],
            (48_000, 49.0),
            "The step keeps its moment and reads no sample after 49 seconds."
        );
        assert_eq!(until.len(), 13);
    }

    #[test]
    fn a_moment_with_two_samples_of_a_group_gives_the_first_sample_to_each_part() {
        // Two reads at one moment, as after the first query of a temperature
        // (ADR 0172 in docs/contributor/adr). The first read gives 60 and 30,
        // and the second read gives 70 and 20.
        let mut history = History::new();
        for (user, system) in [(60.0, 30.0), (70.0, 20.0)] {
            history.push("cpu.user", 1_000, user);
            history.push("cpu.system", 1_000, system);
            history.push("cpu", 1_000, user + system - 5.0);
        }
        assert_eq!(history.range("cpu.user", 0, 2_000, 10), vec![(1_000, 60.0)]);
        assert_eq!(
            history.range("cpu.system", 0, 2_000, 10),
            vec![(1_000, 30.0)]
        );
        assert_eq!(
            history.range("cpu", 0, 2_000, 10).len(),
            2,
            "A series in no group keeps both samples."
        );
    }

    /// The rule of a query before the store reduced its samples in one pass.
    /// The function copies each sample, and it gives each sample a step of its
    /// own. The answer of [`History::range_until`] must equal its answer.
    fn range_by_copies(
        history: &History,
        name: &str,
        from: Timestamp,
        to: Timestamp,
        budget: u32,
        last: Timestamp,
    ) -> Vec<(Timestamp, f64)> {
        let Some(series) = history.series.get(name) else {
            return Vec::new();
        };
        let mut inside: Vec<Sample> = series
            .iter()
            .filter(|(at, _)| (from..=to.min(last)).contains(at))
            .collect();
        let budget = budget.max(1);
        let group = stack::group_of(name).map(|index| stack::GROUPS[index]);
        if inside.len() <= budget as usize {
            if group.is_some() {
                inside.dedup_by_key(|(at, _)| *at);
            }
            return inside;
        }
        let grid = to
            .checked_sub(from)
            .and_then(|width| TimeGrid::exact(width, budget));
        let Some(grid) = grid else {
            return History::take_evenly(&inside, budget as usize);
        };
        // Each series of the rank gives the first sample that it holds at the
        // moment, as the walk of `reduce_group` reads it. A map holds those
        // samples, because a search of the series for each sample takes minutes
        // on a slow machine.
        let ranked_by = group.map_or(&[][..], |group| group.ranked_by);
        let firsts: Vec<BTreeMap<Timestamp, f64>> = ranked_by
            .iter()
            .filter_map(|part| history.series.get(*part))
            .map(|part| {
                let mut first = BTreeMap::new();
                for (moment, value) in part.iter() {
                    first.entry(moment).or_insert(value);
                }
                first
            })
            .collect();
        let rank_at = |at: Timestamp| -> Option<f64> {
            firsts
                .iter()
                .filter_map(|first| first.get(&at).copied())
                .filter(|value| value.is_finite())
                .fold(None, |sum, value| Some(sum.unwrap_or(0.0) + value))
        };
        let mut steps: BTreeMap<i64, Vec<Sample>> = BTreeMap::new();
        for (at, value) in inside {
            steps.entry(grid.step_of(at)).or_default().push((at, value));
        }
        steps
            .into_iter()
            .map(|(step, samples)| {
                let mut best: Option<(f64, f64)> = None;
                let mut largest: Option<f64> = None;
                for (at, value) in samples {
                    if let Some(rank) = rank_at(at)
                        && best.is_none_or(|(kept, _)| rank > kept)
                    {
                        best = Some((rank, value));
                    }
                    if value.is_finite() && largest.is_none_or(|kept| value > kept) {
                        largest = Some(value);
                    }
                }
                let value = best.map_or(largest.unwrap_or(f64::NAN), |(_, value)| value);
                (grid.start_of_step(step), value)
            })
            .collect()
    }

    /// Returns a store of `cpu`, `cpu.user`, and `cpu.system` with holes, with
    /// values that are not finite, with gaps, and with moments that hold two
    /// samples. The numbers follow a fixed generator, so each run is the same.
    fn uneven(seed: u64) -> (History, Timestamp) {
        let mut state = seed;
        let mut next = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            (state >> 33) % limit
        };
        let mut history = History::with_duration(MAX_HISTORY_MS);
        // The first samples lie before the Unix epoch.
        let mut at: Timestamp = -400_000;
        for _ in 0..3_000 {
            at += match next(40) {
                0..4 => 0,
                4 => 45_000,
                _ => 700 + next(600) as i64,
            };
            for name in ["cpu", "cpu.user", "cpu.system"] {
                let value = match next(30) {
                    0..4 => f64::NAN,
                    4 => f64::INFINITY,
                    // The stack group takes `f64::max`, which states no sign
                    // for a tie of the two zeros.
                    5 if name == "cpu" => -0.0,
                    // Equal numbers give a tie inside a step.
                    _ => next(12) as f64 * 4.0 - 8.0,
                };
                history.push(name, at, value);
            }
        }
        (history, at)
    }

    #[test]
    fn a_query_returns_the_bits_that_the_rule_with_copies_returns_for_each_window() {
        let bits = |points: Vec<Sample>| -> Vec<(Timestamp, u64)> {
            points.iter().map(|(at, v)| (*at, v.to_bits())).collect()
        };
        let mut compared = 0;
        for seed in [1, 2, 3] {
            let (history, end) = uneven(seed);
            for (from, to) in [
                (-500_000, end),
                (-500_000, end + 90_000),
                (-1_000, 1_000),
                (0, 300_000),
                (end - 120_000, end),
                (end - 1_234_567, end - 7),
                (i64::MIN, i64::MAX),
                (0, i64::MAX),
                (end, end),
                (end, 0),
            ] {
                for budget in [0, 1, 7, 132, 200, 1_001, 5_000] {
                    for last in [to, to.saturating_sub(33_333)] {
                        for name in ["cpu", "cpu.user", "cpu.system", "nothing"] {
                            assert_eq!(
                                bits(history.range_until(name, from, to, budget, last)),
                                bits(range_by_copies(&history, name, from, to, budget, last)),
                                "{name} from {from} to {to} with {budget} points until {last}, \
                                 seed {seed}."
                            );
                            compared += 1;
                        }
                    }
                }
            }
        }
        assert_eq!(compared, 3 * 10 * 7 * 2 * 4);
    }

    #[test]
    fn the_count_of_a_range_is_the_count_of_the_samples_that_the_range_returns() {
        // A history of 50 minutes drops a part of the first block, and the
        // samples that remain take several blocks.
        let mut history = History::with_duration(3_000_000);
        for i in 0..5_000 {
            history.push("cpu", i * 1_000, 1.0);
        }
        for i in 10_000..14_000 {
            // Each of these moments holds two samples.
            history.push("cpu", i / 2 * 1_000, 1.0);
        }
        let series = &history.series["cpu"];
        assert!(
            series.skip > 0 && series.blocks.len() > 2,
            "{}",
            series.skip
        );
        let (oldest, newest) = (series.front().unwrap().0, series.back().unwrap().0);
        let ends = [
            i64::MIN,
            0,
            oldest - 1,
            oldest,
            oldest + 1,
            6_000_000,
            6_000_500,
            newest - 1,
            newest,
            newest + 1,
            i64::MAX,
        ];
        for from in ends {
            for to in ends {
                assert_eq!(
                    series.count_between(from, to),
                    series.between(from, to).count(),
                    "From {from} to {to}."
                );
            }
        }
        assert_eq!(Samples::default().count_between(i64::MIN, i64::MAX), 0);
    }
}
