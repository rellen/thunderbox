//! The new samples that no day file holds yet.
//!
//! The collector adds each sample to the store and to this queue. The thread of
//! the keeper takes the queue at each write. ADR 0232 in `docs/contributor/adr`
//! records the rules.

use std::collections::{BTreeMap, BTreeSet};

use thunderbox_core::Timestamp;

use crate::days::{DAY_MS, day_of};
use crate::history::Samples;

/// The samples of one chunk. They lie in one UTC day, and the moments of each
/// series do not fall.
#[derive(Debug, Clone)]
pub struct Part {
    /// The day, as the count of the days since 1970-01-01 in UTC.
    pub day: i64,
    /// The samples of each series.
    pub series: BTreeMap<String, Samples>,
}

/// The samples since the last write, in the order of their arrival.
#[derive(Debug, Default)]
pub struct Unsaved {
    /// The parts. A sample of another day starts a new part, and so does a sample
    /// that is earlier than the last one of its series.
    parts: Vec<Part>,
    /// The names of the series that hold a sample of this run, or whose end the
    /// open of the files found.
    known: BTreeSet<String>,
    /// `true` when the folder holds the file of an earlier day.
    has_older: bool,
    /// `true` when the next sample starts a new part.
    is_split: bool,
}

impl Unsaved {
    /// Returns an empty queue. `has_older` tells whether the folder holds the
    /// file of an earlier day.
    pub fn new(has_older: bool) -> Self {
        Self {
            has_older,
            ..Self::default()
        }
    }

    /// Adds the hole that separates the saved samples of a series from the
    /// samples of this run.
    pub fn add_hole(&mut self, name: &str, at: Timestamp) {
        self.know(name);
        self.put(name, at, f64::NAN);
    }

    /// Lets the next sample start a new part.
    ///
    /// The collector calls this method before it adds the holes of a long time with no
    /// sample. A chunk replaces each older sample from its first value to its last
    /// sample ([`crate::days::add_chunk`]). A hole at the end of a chunk would then hide
    /// the saved samples before the hole.
    pub fn split(&mut self) {
        self.is_split = true;
    }

    /// Marks a series whose saved samples need no other hole.
    pub fn know(&mut self, name: &str) {
        self.known.insert(name.to_string());
    }

    /// Adds one sample.
    ///
    /// The first sample of a series can follow samples in the file of an earlier
    /// day. The method then first adds a hole at the start of the day of the
    /// sample. A chart then draws no line across the time between the two.
    pub fn add(&mut self, name: &str, at: Timestamp, value: f64) {
        if !self.known.contains(name) {
            self.know(name);
            let start = day_of(at).saturating_mul(DAY_MS);
            if self.has_older && start < at {
                self.put(name, start, f64::NAN);
            }
        }
        self.put(name, at, value);
    }

    /// Adds one sample to the last part, or to a new one.
    fn put(&mut self, name: &str, at: Timestamp, value: f64) {
        let day = day_of(at);
        let is_split = std::mem::take(&mut self.is_split);
        let fits = !is_split
            && self.parts.last().is_some_and(|part| {
                let last = part.series.get(name).and_then(Samples::back);
                part.day == day && last.is_none_or(|(last, _)| last <= at)
            });
        if !fits {
            self.parts.push(Part {
                day,
                series: BTreeMap::new(),
            });
        }
        if let Some(part) = self.parts.last_mut() {
            let series = part.series.entry(name.to_string()).or_default();
            series.push_back((at, value));
        }
    }

    /// Takes each part out of the queue.
    pub fn take(&mut self) -> Vec<Part> {
        std::mem::take(&mut self.parts)
    }

    /// Returns the count of the samples of one series that wait for a write.
    #[cfg(test)]
    pub fn count(&self, name: &str) -> usize {
        let series = self.parts.iter().filter_map(|part| part.series.get(name));
        series.map(Samples::len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the day and the samples of `cpu` of each part. A hole has the
    /// value -1.
    fn parts_of(unsaved: &mut Unsaved) -> Vec<(i64, Vec<(Timestamp, f64)>)> {
        let parts = unsaved.take().into_iter();
        parts
            .map(|part| {
                let samples = part.series.get("cpu").map(Samples::iter);
                let samples = samples.into_iter().flatten();
                let plain = |value: f64| if value.is_nan() { -1.0 } else { value };
                (part.day, samples.map(|(at, v)| (at, plain(v))).collect())
            })
            .collect()
    }

    #[test]
    fn a_new_day_or_an_earlier_moment_starts_a_new_part() {
        let mut unsaved = Unsaved::new(false);
        for (at, value) in [(10, 1.0), (20, 2.0), (20, 3.0), (15, 4.0), (DAY_MS, 5.0)] {
            unsaved.add("cpu", at, value);
            unsaved.add("memory", at, value);
        }
        assert_eq!(
            parts_of(&mut unsaved),
            [
                (0, vec![(10, 1.0), (20, 2.0), (20, 3.0)]),
                (0, vec![(15, 4.0)]),
                (1, vec![(DAY_MS, 5.0)])
            ]
        );
        assert!(unsaved.take().is_empty(), "A take must empty the queue.");
    }

    #[test]
    fn the_first_sample_after_an_earlier_day_follows_a_hole_at_the_start_of_its_day() {
        let mut unsaved = Unsaved::new(true);
        unsaved.add("cpu", DAY_MS + 10, 1.0);
        unsaved.add("cpu", DAY_MS + 20, 2.0);
        let samples = vec![(DAY_MS, -1.0), (DAY_MS + 10, 1.0), (DAY_MS + 20, 2.0)];
        assert_eq!(parts_of(&mut unsaved), [(1, samples)]);
        unsaved.add("cpu", 2 * DAY_MS + 10, 3.0);
        assert_eq!(
            parts_of(&mut unsaved),
            [(2, vec![(2 * DAY_MS + 10, 3.0)])],
            "A run needs one hole."
        );
    }

    #[test]
    fn a_split_starts_one_new_part() {
        let mut unsaved = Unsaved::new(false);
        unsaved.add("cpu", 1, 1.0);
        unsaved.split();
        for name in ["cpu", "memory"] {
            unsaved.add(name, 2, f64::NAN);
            unsaved.add(name, 3, 1.0);
        }
        let count: Vec<usize> = unsaved
            .take()
            .iter()
            .map(|part| part.series.len())
            .collect();
        assert_eq!(count, [1, 2]);
    }

    #[test]
    fn a_series_with_a_known_end_gets_no_hole_at_the_start_of_the_day() {
        let mut unsaved = Unsaved::new(true);
        unsaved.add_hole("cpu", 5);
        unsaved.add("cpu", 10, 1.0);
        assert_eq!(parts_of(&mut unsaved), [(0, vec![(5, -1.0), (10, 1.0)])]);
        let mut unsaved = Unsaved::new(true);
        unsaved.know("cpu");
        unsaved.add("cpu", 10, 1.0);
        assert_eq!(parts_of(&mut unsaved), [(0, vec![(10, 1.0)])]);
        let mut unsaved = Unsaved::new(true);
        unsaved.add("cpu", DAY_MS, 1.0);
        assert_eq!(
            parts_of(&mut unsaved),
            [(1, vec![(DAY_MS, 1.0)])],
            "The start of the day has no room for a hole."
        );
    }
}
