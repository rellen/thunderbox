//! The rule that finds the times with no sample.
//!
//! A machine that sleeps takes no sample. A chart joins two samples across a gap in
//! time, so such a gap needs a hole. The collector adds the hole for a gap of its own
//! run. The start adds the hole for a gap in the files, which an older release left
//! there. ADR 0244 in `docs/contributor/adr` records the rules.

use std::sync::Arc;

use thunderbox_core::Timestamp;

use crate::days::{DAY_MS, day_of};
use crate::history::{Sample, Samples, hole_between};

/// The series that holds a number at each sample. Its moments are the moments of the
/// samples.
pub const CLOCK: &str = "cpu";

/// The shortest limit of a gap, in milliseconds.
const MIN_LIMIT_MS: i64 = 10_000;

/// The count of intervals that a gap can hold with no hole.
const INTERVALS: i64 = 3;

/// The interval that the rule takes when no other one is known, in milliseconds. It
/// is the longest interval of the collector.
const UNKNOWN_MS: i64 = crate::MAX_INTERVAL_MS;

/// The count of spaces on each side of a gap that give the interval.
const NEAR: usize = 30;

/// A hole between two samples of one run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hole {
    /// The moment of the last sample before the gap.
    after: Timestamp,
    /// The moment of the hole.
    pub at: Timestamp,
}

/// Returns the hole between two samples that follow each other, or `None` when the
/// second sample is only late. `interval` is the usual time between two samples.
///
/// The limit is [`INTERVALS`] intervals, and it is [`MIN_LIMIT_MS`] or more. The
/// moments come from the wall clock, because a chart draws that time. A clock that
/// moves forward therefore gives a hole too, and a clock that moves back gives none.
///
/// The hole stands halfway, so a step of a chart that holds no sample holds the hole.
/// It never lies in a day that holds neither of the two samples, because that hole
/// alone would fill the file of a day. The start of the later day then takes its
/// place.
pub fn hole_in(last: Timestamp, next: Timestamp, interval: i64) -> Option<Hole> {
    let limit = interval.saturating_mul(INTERVALS).max(MIN_LIMIT_MS);
    if next.saturating_sub(last) <= limit {
        return None;
    }
    let half = hole_between(last, next)?;
    let at = if day_of(half) == day_of(last) {
        half
    } else {
        half.max(day_of(next).saturating_mul(DAY_MS))
    };
    Some(Hole { after: last, at })
}

/// Returns the middle one of the spaces, or [`UNKNOWN_MS`] for no space.
fn middle(mut spaces: Vec<i64>) -> i64 {
    spaces.sort_unstable();
    let index = spaces.len().saturating_sub(1) / 2;
    spaces.get(index).copied().unwrap_or(UNKNOWN_MS)
}

/// Returns the time between each two samples that follow each other.
fn spaces(samples: &[Sample]) -> impl Iterator<Item = i64> + '_ {
    samples
        .windows(2)
        .map(|pair| pair[1].0.saturating_sub(pair[0].0))
}

/// Returns the usual time between the newest samples of a store that takes a sample
/// only for a query. `clock` is the series [`CLOCK`].
///
/// A person can send many queries in a short time, so the value is never less than
/// [`UNKNOWN_MS`].
pub fn interval_of_queries(clock: &Samples) -> i64 {
    let skip = clock.len().saturating_sub(NEAR + 1);
    let near: Vec<Sample> = clock.iter().skip(skip).collect();
    let run = near.rsplit(|(_, value)| value.is_nan()).next();
    middle(spaces(run.unwrap_or_default()).collect()).max(UNKNOWN_MS)
}

/// Returns each hole that the samples of the files need. `clock` is the series
/// [`CLOCK`].
///
/// The files do not state the interval of the collector. The function takes the
/// middle one of the [`NEAR`] spaces before the gap and the [`NEAR`] spaces after it.
/// It reads no space beyond a hole, because another run can have another interval.
pub fn holes_of(clock: &Samples) -> Vec<Hole> {
    let samples: Vec<Sample> = clock.iter().collect();
    let runs = samples.split(|(_, value)| value.is_nan());
    runs.flat_map(|run| {
        let all: Vec<i64> = spaces(run).collect();
        let long = (0..all.len()).filter(|index| all[*index] > MIN_LIMIT_MS);
        let hole = |index: usize| {
            let before = &all[index.saturating_sub(NEAR)..index];
            let after = &all[index + 1..all.len().min(index + 1 + NEAR)];
            hole_in(
                run[index].0,
                run[index + 1].0,
                middle([before, after].concat()),
            )
        };
        long.filter_map(hole).collect::<Vec<_>>()
    })
    .collect()
}

/// Returns the samples of one series, with each hole of `holes` in its place.
///
/// A series gets a hole only when it holds a sample at the moment before the gap. A
/// network interface that came later gets none. Each series of one gap gets the same
/// moment.
pub fn with_holes(
    samples: impl IntoIterator<Item = Sample>,
    holes: Arc<[Hole]>,
) -> impl Iterator<Item = Sample> {
    let mut index = 0;
    let mut last = None;
    samples.into_iter().flat_map(move |(at, value)| {
        while holes.get(index).is_some_and(|hole| Some(hole.after) < last) {
            index += 1;
        }
        let hole = holes
            .get(index)
            .filter(|hole| hole.at <= at && Some(hole.after) == last)
            .map(|hole| (hole.at, f64::NAN));
        last = Some(at);
        hole.into_iter().chain([(at, value)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::{RngSeed, contextualize_config};
    use thunderbox_core::TimeGrid;

    /// Noon of 2026-12-31 in UTC.
    const NOON: Timestamp = 1_798_718_400_000;
    const SECOND: i64 = 1_000;
    const MINUTE: i64 = 60_000;
    const HOUR: i64 = 3_600_000;

    /// Returns a series that starts at noon. Each space gives one more number.
    fn series(spaces: &[i64]) -> Samples {
        let mut at = NOON;
        let later = spaces.iter().map(|space| {
            at += space;
            (at, 1.0)
        });
        std::iter::once((NOON, 1.0)).chain(later).collect()
    }

    /// Returns the moments before the gaps, after noon.
    fn gaps_of(clock: &Samples) -> Vec<i64> {
        let holes = holes_of(clock);
        holes.iter().map(|hole| hole.after - NOON).collect()
    }

    fn times(count: usize, space: i64) -> Vec<i64> {
        vec![space; count]
    }

    #[test]
    fn a_gap_needs_a_hole_above_three_intervals_and_above_ten_seconds() {
        for (interval, limit) in [
            (250, 10 * SECOND),
            (SECOND, 10 * SECOND),
            (5 * SECOND, 15 * SECOND),
            (MINUTE, 3 * MINUTE),
        ] {
            assert_eq!(hole_in(NOON, NOON + limit, interval), None);
            let next = NOON + limit + 2;
            let hole = hole_in(NOON, next, interval).expect("A longer gap needs a hole.");
            assert_eq!((hole.after, hole.at), (NOON, NOON + limit / 2 + 1));
        }
    }

    #[test]
    fn a_clock_that_moves_back_gives_no_hole() {
        for next in [NOON, NOON - 1, NOON - HOUR, Timestamp::MIN] {
            assert_eq!(hole_in(NOON, next, SECOND), None);
        }
    }

    #[test]
    fn a_hole_lies_in_the_day_of_one_of_its_samples() {
        let midnight = NOON + 12 * HOUR;
        for (last, next, at) in [
            (NOON, midnight + 2 * HOUR, NOON + 7 * HOUR),
            (midnight - HOUR, midnight + 3 * HOUR, midnight + HOUR),
            (NOON, NOON + 10 * DAY_MS, midnight + 9 * DAY_MS),
        ] {
            assert_eq!(hole_in(last, next, SECOND).map(|hole| hole.at), Some(at));
        }
    }

    #[test]
    fn a_gap_in_the_files_takes_the_interval_of_the_samples_near_it() {
        let gap = 2 * MINUTE;
        for (interval, needs_hole) in [(SECOND, true), (30 * SECOND, true), (MINUTE, false)] {
            let spaces = [times(40, interval), vec![gap], times(40, interval)].concat();
            let expected = if needs_hole {
                vec![40 * interval]
            } else {
                Vec::new()
            };
            assert_eq!(gaps_of(&series(&spaces)), expected, "{interval}");
        }
    }

    #[test]
    fn the_samples_on_one_side_of_a_gap_give_the_interval() {
        let gap = vec![2 * MINUTE];
        let before = series(&[times(40, SECOND), gap.clone()].concat());
        assert_eq!(gaps_of(&before), [40 * SECOND]);
        let after = series(&[gap, times(40, SECOND)].concat());
        assert_eq!(gaps_of(&after), [0]);
    }

    #[test]
    fn many_short_wakes_in_one_night_do_not_change_the_interval() {
        // Each wake gives three samples, and the machine then sleeps 15 minutes.
        let night = [SECOND, SECOND, 15 * MINUTE].repeat(20);
        assert_eq!(gaps_of(&series(&night)).len(), 20);
        // A wake of two samples gives as many sleeps as seconds.
        let night = [SECOND, 15 * MINUTE].repeat(20);
        assert_eq!(gaps_of(&series(&night)).len(), 20);
    }

    #[test]
    fn many_queries_in_a_short_time_do_not_break_the_samples_near_them() {
        let spaces = [times(100, SECOND), times(100, MINUTE)].concat();
        let found = gaps_of(&series(&spaces));
        assert!(found.len() <= 1, "{found:?}");
    }

    #[test]
    fn a_gap_with_no_other_sample_near_it_takes_the_longest_interval() {
        assert_eq!(gaps_of(&series(&[3 * MINUTE])), [] as [i64; 0]);
        assert_eq!(gaps_of(&series(&[3 * MINUTE + 1])), [0]);
        assert_eq!(gaps_of(&Samples::default()), [] as [i64; 0]);
    }

    #[test]
    fn the_samples_of_another_run_do_not_change_the_interval() {
        // A run with an interval of one minute stands between two fast runs.
        let fast = series(&times(40, SECOND));
        let mut all: Vec<Sample> = fast.iter().collect();
        for part in [times(4, MINUTE), times(40, SECOND)] {
            let last = all.last().expect("The list holds the first run.").0;
            all.push((last + 30 * SECOND, f64::NAN));
            let move_by = last + MINUTE - NOON;
            all.extend(
                series(&part)
                    .iter()
                    .map(|(at, value)| (at + move_by, value)),
            );
        }
        assert_eq!(gaps_of(&all.into_iter().collect()), [] as [i64; 0]);
    }

    #[test]
    fn a_hole_that_the_collector_added_gets_no_second_hole() {
        let all = [
            (NOON, 1.0),
            (NOON + SECOND, 1.0),
            (NOON + HOUR, f64::NAN),
            (NOON + 2 * HOUR, 1.0),
        ];
        assert_eq!(gaps_of(&all.into_iter().collect()), [] as [i64; 0]);
    }

    #[test]
    fn a_store_for_queries_takes_the_middle_space_and_one_minute_or_more() {
        for (spaces, interval) in [
            (vec![], MINUTE),
            (times(5, SECOND), MINUTE),
            (times(5, 5 * MINUTE), 5 * MINUTE),
            (
                [times(40, HOUR), times(30, 2 * MINUTE)].concat(),
                2 * MINUTE,
            ),
        ] {
            assert_eq!(interval_of_queries(&series(&spaces)), interval);
        }
        // The samples before a hole are of another run.
        let other = series(&times(4, HOUR));
        let own = NOON + 6 * HOUR;
        let own = [(own - HOUR, f64::NAN), (own, 1.0), (own + 2 * MINUTE, 1.0)];
        let all = other.iter().chain(own).collect();
        assert_eq!(interval_of_queries(&all), 2 * MINUTE);
    }

    #[test]
    fn each_series_with_a_sample_before_the_gap_gets_the_hole_of_that_gap() {
        let holes: Arc<[Hole]> = [(0, 50), (100, 150), (200, 250)]
            .map(|(after, at)| Hole { after, at })
            .into();
        let result = |moments: &[i64]| -> Vec<i64> {
            let samples = moments.iter().map(|at| (*at, *at as f64));
            with_holes(samples, Arc::clone(&holes))
                .map(|(at, value)| if value.is_nan() { -at } else { at })
                .collect()
        };
        assert_eq!(
            result(&[0, 100, 200, 300]),
            [0, -50, 100, -150, 200, -250, 300]
        );
        // This series came after the first gap, and it was away at the third one.
        assert_eq!(result(&[100, 200, 201, 300]), [100, -150, 200, 201, 300]);
        // This series was away at the moment before the second gap.
        assert_eq!(result(&[0, 99, 200]), [0, -50, 99, 200]);
        assert_eq!(result(&[0]), [0], "The end of a series needs no hole.");
    }

    proptest! {
        #![proptest_config(contextualize_config(ProptestConfig {
            cases: 1_000,
            rng_seed: RngSeed::Fixed(244),
            failure_persistence: None,
            ..ProptestConfig::default()
        }))]

        /// A chart reduces a wide window to steps, and a step with a number drops its
        /// hole.
        #[test]
        fn a_gap_that_leaves_a_whole_step_empty_keeps_its_hole(
            start in 0..DAY_MS,
            gap in 10_001..DAY_MS,
            width in 250..2 * HOUR,
        ) {
            let (last, next) = (NOON + start, NOON + start + gap);
            let grid = TimeGrid::exact(width * 200, 200).expect("The width is correct.");
            let (first, end) = (grid.step_of(last), grid.step_of(next));
            prop_assume!(end - first >= 2);
            let hole = hole_in(last, next, SECOND).expect("The gap is above the limit.");
            let step = grid.step_of(hole.at);
            prop_assert!(first < step && step < end, "{} {} {}", first, step, end);
        }
    }
}
