//! The store that holds the samples of this machine over time.

use std::collections::{BTreeMap, VecDeque};

use thunderbox_core::{TimeGrid, Timestamp};

/// The largest number of samples that one series holds.
///
/// A dashboard that refreshes once a second fills this store in about one hour.
/// The store then drops its oldest sample for each new one.
pub const CAPACITY: usize = 4096;

/// One series of samples, in the order that the machine produced them.
type Series = VecDeque<(Timestamp, f64)>;

/// The samples of this machine, by the name of the series.
#[derive(Debug, Default)]
pub struct History {
    series: BTreeMap<String, Series>,
}

impl History {
    /// Returns a store that holds no sample.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one sample to one series.
    ///
    /// The method drops the oldest sample when the series is full.
    pub fn push(&mut self, name: &str, at: Timestamp, value: f64) {
        let series = self.series.entry(name.to_string()).or_default();
        if series.len() >= CAPACITY {
            series.pop_front();
        }
        series.push_back((at, value));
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
    /// `budget + 1` points. A step that holds no sample gives no point.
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
                grid.reduce_to_largest(&samples)
                    .into_iter()
                    .filter_map(|(at, value)| value.map(|v| (at, v)))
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

    #[test]
    fn a_full_series_drops_its_oldest_sample() {
        let history = filled(CAPACITY + 10);
        let all = history.range("cpu", 0, Timestamp::MAX, u32::MAX);
        assert_eq!(all.len(), CAPACITY);
        assert_eq!(all[0].1, 10.0, "The store must drop the oldest sample.");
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
