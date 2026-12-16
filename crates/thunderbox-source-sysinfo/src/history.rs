//! The store that holds the samples of this machine over time.

use std::collections::{BTreeMap, VecDeque};

use thunderbox_core::{TimeGrid, Timestamp};

use crate::MIN_SAMPLE_GAP;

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

/// One series of samples, in the order that the machine produced them.
type Series = VecDeque<(Timestamp, f64)>;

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
/// A series starts at its first sample, and its buffer then doubles as it
/// fills. A new store therefore reserves no room for a series. ADR 0160 in
/// `docs/contributor/adr` records the two rules.
#[derive(Debug)]
pub struct History {
    series: BTreeMap<String, Series>,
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

    /// Adds one sample to one series.
    ///
    /// The method first drops the samples that the rule of time or the rule of
    /// count removes. It then adds the sample. The comment of the struct
    /// states both rules.
    pub fn push(&mut self, name: &str, at: Timestamp, value: f64) {
        let (keep_ms, max_samples) = (self.keep_ms, self.max_samples);
        let series = self.series.entry(name.to_string()).or_default();
        // The rule of time drops each sample that is later than the new
        // sample, because its age is below 0. The series is in the order of
        // time, so each such sample sits at the back.
        while series.back().is_some_and(|&(newest, _)| newest > at) {
            series.pop_back();
        }
        // The subtraction saturates, because a moment can be any number.
        while let Some(&(oldest, _)) = series.front()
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
            for (at, value) in series.drain(..) {
                self.push(name, at, value);
            }
        }
    }

    /// Returns each series that holds a sample, with its name, in the order of
    /// the names.
    ///
    /// The writer of the store file reads the series with this method.
    pub fn series(&self) -> Vec<(&str, &VecDeque<(Timestamp, f64)>)> {
        self.series
            .iter()
            .filter(|(_, samples)| !samples.is_empty())
            .map(|(name, samples)| (name.as_str(), samples))
            .collect()
    }

    /// Puts the samples of the store file before the samples of this store,
    /// and returns the count of the saved samples that it kept.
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
        saved: Vec<(String, Vec<(Timestamp, f64)>)>,
        now: Timestamp,
    ) -> usize {
        let mut restored = History::with_duration(self.keep_ms);
        let oldest = now.saturating_sub(self.keep_ms);
        let mut kept = 0;
        for (name, samples) in saved {
            let mut last = None;
            for (at, value) in samples {
                if (oldest..=now).contains(&at) {
                    restored.push(&name, at, value);
                    kept += 1;
                    last = Some(at);
                }
            }
            let Some(last) = last else { continue };
            let next = self
                .series
                .get(&name)
                .and_then(VecDeque::front)
                .map_or(now, |(at, _)| *at);
            let half = i64::try_from((i128::from(next) - i128::from(last)) / 2).unwrap_or(0);
            if half > 0 {
                restored.push(&name, last.saturating_add(half), f64::NAN);
            }
        }
        let mut current = std::mem::replace(self, restored);
        self.take_from(&mut current);
        kept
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
    /// The `budget` is the count of points that the caller asks for. The
    /// answer depends on how many samples the range holds.
    ///
    /// - The range holds `budget` samples or fewer. The method returns each
    ///   sample as it is, with the time of that sample.
    /// - The range holds more samples than `budget`. The method reduces them on
    ///   a [`TimeGrid`]. The width of the grid is the width of the
    ///   range divided by `budget`, and the grid does not move with the range.
    ///   The method returns one point for each step that holds a sample. The
    ///   value of the point is the largest sample of the step, and the time of
    ///   the point is the first moment of the step.
    ///
    /// The range holds both of its ends, so the second case can return
    /// `budget + 1` points. A step that holds no sample gives no point. A step
    /// that holds holes alone gives a hole, so a chart draws a hole there.
    ///
    /// The same moment has the same step for as long as the width of the range
    /// stays the same. A range that moves by one sample therefore keeps the
    /// value of each step that it still holds. The method never drops the
    /// largest sample of the range, because that sample is the largest of its
    /// own step. Only the newest step can change, while it fills.
    ///
    /// A range with no grid keeps the old rule. A range has no grid in three
    /// cases: its width is 0 or less, its width does not fit in the type of
    /// the time, or a step is shorter than one millisecond. The method then takes
    /// `budget` samples at an even distance apart in the order of the samples,
    /// and it always takes the most recent sample.
    pub fn range(
        &self,
        name: &str,
        from: Timestamp,
        to: Timestamp,
        budget: u32,
    ) -> Vec<(Timestamp, f64)> {
        let Some(series) = self.series.get(name) else {
            return Vec::new();
        };
        let inside: Vec<(Timestamp, f64)> = series
            .iter()
            .filter(|(at, _)| *at >= from && *at <= to)
            .copied()
            .collect();

        let budget = budget.max(1);
        if inside.len() <= budget as usize {
            return inside;
        }
        let grid = to
            .checked_sub(from)
            .and_then(|width| TimeGrid::exact(width, budget));
        match grid {
            Some(grid) => {
                let samples: Vec<(Timestamp, Option<f64>)> =
                    inside.iter().map(|(at, v)| (*at, Some(*v))).collect();
                // A step that holds only holes returns a hole, so a chart
                // draws a hole there. A step with no sample returns no point.
                grid.reduce_to_largest(&samples)
                    .into_iter()
                    .map(|(at, value)| (at, value.unwrap_or(f64::NAN)))
                    .collect()
            }
            None => Self::take_evenly(&inside, budget as usize),
        }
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
            staged.series.values().all(VecDeque::is_empty),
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
    fn series_returns_each_series_in_the_order_of_the_names() {
        let mut history = History::new();
        history.push("memory", 0, 1.0);
        history.push("cpu", 0, 2.0);
        let names: Vec<&str> = history.series().iter().map(|(name, _)| *name).collect();
        assert_eq!(names, vec!["cpu", "memory"]);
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
    fn a_full_series_does_not_grow_its_buffer_past_the_limit_of_count() {
        // A history of 63,750 ms holds 63,750 / 250 + 1 = 256 samples or fewer.
        // The buffer doubles from 4 to 256. Assume that a series takes a new
        // sample before it drops the oldest one. It then holds 257 samples for
        // a moment, and its buffer doubles again to 512.
        let mut history = History::with_duration(63_750);
        for i in 0..1000 {
            history.push("cpu", i, i as f64);
        }
        let series = &history.series["cpu"];
        assert_eq!(
            series.len(),
            256,
            "The rule of count must limit the series."
        );
        assert!(
            series.capacity() < 512,
            "The buffer must not grow past the limit of count. {}",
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
}
