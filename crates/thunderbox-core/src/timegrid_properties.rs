//! The properties of the grid of time.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random, and it makes a failed input smaller
//! before it reports it. ADR 0230 in `docs/contributor/adr` records the rules
//! for the seed and for a failure. ADR 0239 in `docs/contributor/adr` records
//! the properties of this file.
//!
//! Each property states a rule of ADR 0113 in `docs/contributor/adr` or of the
//! comment of a method.

use std::collections::{BTreeSet, HashSet};

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::{RngSeed, contextualize_config};

use super::*;

/// A moment and its number, or a moment and a hole.
type Point = (Timestamp, Option<f64>);

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// Returns a width of 1 millisecond or more. Each count of digits occurs, up to
/// the largest number of the type.
fn width() -> impl Strategy<Value = i64> {
    prop_oneof![
        4 => 1..1_000_i64,
        4 => 1_000..100_000_000_i64,
        4 => (1..=i64::MAX, 0..63_u32).prop_map(|(width, shift)| (width >> shift).max(1)),
        1 => select(vec![i64::MAX - 1, i64::MAX]),
    ]
}

/// Returns a count of 1 column or more, up to the largest number of the type.
fn columns() -> impl Strategy<Value = u32> {
    prop_oneof![
        3 => 1..12_u32,
        6 => 1..600_u32,
        2 => (1..=u32::MAX, 0..32_u32).prop_map(|(count, shift)| (count >> shift).max(1)),
        1 => select(vec![u32::MAX - 1, u32::MAX]),
    ]
}

/// Returns a grid of each kind. A grid with an exact step has one millisecond or
/// more for each column.
fn grid() -> impl Strategy<Value = TimeGrid> {
    (width(), columns(), prop::bool::weighted(0.7)).prop_map(|(width, columns, exact)| {
        let grid = if exact {
            TimeGrid::exact(width.max(columns.into()), columns)
        } else {
            TimeGrid::round(width, columns)
        };
        grid.expect("The width and the count are 1 or more.")
    })
}

/// Returns any number of the type. The numbers near 0, near the moments of
/// today, and near the two limits occur often.
fn any_number() -> impl Strategy<Value = i64> {
    prop_oneof![
        3 => -2_000..2_000_i64,
        3 => 1_700_000_000_000..1_900_000_000_000_i64,
        3 => any::<i64>(),
        1 => (0..3_000_i64).prop_map(|n| i64::MIN + n),
        1 => (0..3_000_i64).prop_map(|n| i64::MAX - n),
    ]
}

/// Returns a grid and some moments. Half of the moments lie 1 millisecond or
/// less from the border of two steps.
fn grid_and_moments(count: usize) -> impl Strategy<Value = (TimeGrid, Vec<Timestamp>)> {
    let moment = (any_number(), proptest::option::of(-1..=1_i64));
    (grid(), vec(moment, count)).prop_map(|(grid, drafts)| {
        let moments = drafts.into_iter().map(|(at, border)| match border {
            Some(offset) => grid.start_of_step(grid.step_of(at)).saturating_add(offset),
            None => at,
        });
        (grid, moments.collect())
    })
}

/// Returns a hole or a number. Two equal numbers, the two forms of 0, and a
/// number that is not finite occur often.
fn value() -> impl Strategy<Value = Option<f64>> {
    prop_oneof![
        2 => Just(None),
        4 => (-4..4_i32).prop_map(|n| Some(f64::from(n))),
        2 => select(vec![-0.0, 0.0, f64::MIN, f64::MAX]).prop_map(Some),
        2 => select(vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY]).prop_map(Some),
        1 => any::<f64>().prop_map(Some),
    ]
}

/// Returns a grid and up to 40 points that lie in about 6 steps. Half of the
/// lists have the order of time.
fn grid_and_points() -> impl Strategy<Value = (TimeGrid, Vec<Point>)> {
    let draft = (0..6_i64, 0..1_000_i64, value());
    (grid(), any_number(), vec(draft, 0..40), any::<bool>()).prop_map(
        |(grid, at, drafts, in_order)| {
            let first = grid.step_of(at).saturating_sub(3);
            let point = |(step, share, value)| {
                let step = first.saturating_add(step);
                let (start, end) = (grid.start_of_step(step), grid.end_of_step(step));
                // The share is a part of 1,000 of the step.
                let length = i128::from(end) - i128::from(start);
                let at = i128::from(start) + length * i128::from(share) / 1_000;
                (clamp_i64(at), value)
            };
            let mut points: Vec<Point> = drafts.into_iter().map(point).collect();
            if in_order {
                points.sort_by_key(|(at, _)| *at);
            }
            (grid, points)
        },
    )
}

/// Returns the numbers of the points. A number that is not finite is a hole.
fn numbers<'a>(points: impl IntoIterator<Item = &'a Point>) -> impl Iterator<Item = f64> {
    points
        .into_iter()
        .filter_map(|(_, value)| value.filter(|v| v.is_finite()))
}

/// Returns the largest number of the points, or `None` when each is a hole.
fn largest(points: &[Point]) -> Option<f64> {
    numbers(points).reduce(f64::max)
}

/// Returns each round time that the comment of [`TimeGrid::round`] lists, up to
/// 1 day.
fn round_times() -> Vec<i64> {
    let (second, minute, hour) = (1_000, 60_000, 3_600_000);
    let below_one_second = [1, 10, 100]
        .into_iter()
        .flat_map(|ten| [ten, 2 * ten, 5 * ten]);
    let sixty = [1, 2, 5, 10, 15, 30];
    below_one_second
        .chain(sixty.map(|n| n * second))
        .chain(sixty.map(|n| n * minute))
        .chain([1, 2, 3, 6, 12].map(|n| n * hour))
        .chain([24 * hour])
        .collect()
}

proptest! {
    #![proptest_config(settings())]

    /// Step `k` covers the time from `k * step` to `(k + 1) * step`, counted from
    /// the Unix epoch. Each moment of the type lies in the step that the grid
    /// names.
    #[test]
    fn each_moment_lies_in_the_time_that_its_step_covers((grid, moments) in grid_and_moments(4)) {
        let (width, columns) = grid.step_ratio();
        let (width, columns) = (i128::from(width), i128::from(columns));
        for at in moments {
            let step = i128::from(grid.step_of(at));
            let at = i128::from(at) * columns;
            prop_assert!(step * width <= at, "The step {step} starts later.");
            prop_assert!(at < (step + 1) * width, "The step {step} ends earlier.");
        }
    }

    /// The first moment of a step is the smallest moment that the step holds. The
    /// end of a step is the first moment of the next step. A step whose first
    /// moment does not fit in the type gives the limit of the type.
    #[test]
    fn the_first_moment_and_the_end_of_a_step_agree_with_the_step_of_a_moment(
        (grid, moments) in grid_and_moments(3),
        far in any_number(),
    ) {
        let (first, last) = (grid.step_of(i64::MIN), grid.step_of(i64::MAX));
        let near = moments.iter().map(|at| grid.step_of(*at));
        for step in near.chain([far, first, last, i64::MIN, i64::MAX]) {
            let start = grid.start_of_step(step);
            if step <= first {
                prop_assert_eq!(start, i64::MIN);
            } else if step > last {
                prop_assert_eq!(start, i64::MAX);
            } else {
                prop_assert_eq!(grid.step_of(start), step);
                prop_assert_eq!(grid.step_of(start - 1), step - 1);
            }
            let next = step.checked_add(1).map_or(i64::MAX, |next| grid.start_of_step(next));
            prop_assert_eq!(grid.end_of_step(step), next);
        }
    }

    /// The steps of a window cover each moment from its start to its end. Each
    /// step starts at the end of the step before it, and the count is the count
    /// of these steps.
    #[test]
    fn the_steps_of_a_window_cover_it_with_no_gap_and_no_overlap(
        (grid, moments) in grid_and_moments(1),
        more in 0..40_i64,
        offset in -1..=1_i64,
    ) {
        let from = moments[0];
        let far = grid.start_of_step(grid.step_of(from).saturating_add(more));
        let to = far.saturating_add(offset).max(from);
        let steps: Vec<i64> = grid.steps_of_window(from, to).collect();
        prop_assert_eq!(steps.len() as u64, grid.count_steps(from, to));
        prop_assert!(grid.start_of_step(steps[0]) <= from);
        prop_assert!(from < grid.end_of_step(steps[0]) || from == i64::MAX);
        let last = steps[steps.len() - 1];
        prop_assert!(grid.start_of_step(last) <= to);
        prop_assert!(to < grid.end_of_step(last) || to == i64::MAX);
        for step in &steps {
            prop_assert!(grid.start_of_step(*step) < grid.end_of_step(*step) || *step == last);
        }
        for pair in steps.windows(2) {
            prop_assert_eq!(grid.end_of_step(pair[0]), grid.start_of_step(pair[1]));
        }
        if from < to {
            prop_assert!(grid.steps_of_window(to, from).is_empty());
            prop_assert_eq!(grid.count_steps(to, from), 0);
        }
    }

    /// Both ends of a window belong to it. Two windows that share one moment
    /// therefore share one step. A count that does not fit in the type gives the
    /// largest number.
    #[test]
    fn the_counts_of_two_windows_that_share_a_moment_add_up(
        (grid, mut moments) in grid_and_moments(3),
        whole in prop::bool::weighted(0.1),
    ) {
        if whole {
            (moments[0], moments[1]) = (i64::MIN, i64::MAX);
        }
        moments.sort_unstable();
        let [from, middle, to] = moments[..] else { unreachable!("The list holds 3 moments.") };
        prop_assert_eq!(grid.count_steps(middle, middle), 1);
        let parts = [grid.count_steps(from, middle), grid.count_steps(middle, to)];
        let sum = parts.map(u128::from).iter().sum::<u128>() - 1;
        prop_assert_eq!(u128::from(grid.count_steps(from, to)), sum.min(u64::MAX.into()));
    }

    /// A window of the width that built an exact grid covers one step more than
    /// the count of columns, at each place of the window.
    #[test]
    fn a_window_of_the_width_of_an_exact_grid_covers_one_step_more_than_the_columns(
        width in width(),
        columns in columns(),
        from in any_number(),
    ) {
        let width = width.max(columns.into());
        let grid = TimeGrid::exact(width, columns).expect("Each column has a millisecond.");
        let from = from.min(i64::MAX - width);
        prop_assert_eq!(grid.count_steps(from, from + width), u64::from(columns) + 1);
    }

    /// A width of 0 or less, a count of 0, and an exact step that is shorter than
    /// one millisecond give no grid. Each other input gives one. The exact grid
    /// keeps its two numbers, and the round grid has the count 1.
    #[test]
    fn a_grid_exists_for_each_width_and_count_that_the_comments_permit(
        width in prop_oneof![3 => width(), 1 => any_number(), 1 => -2..3_i64],
        columns in prop_oneof![4 => columns(), 1 => 0..3_u32],
        beside in proptest::option::of(-1..=1_i64),
    ) {
        // Some widths lie at the limit of one millisecond for each column.
        let width = beside.map_or(width, |offset| i64::from(columns) + offset);
        let round = TimeGrid::round(width, columns);
        prop_assert_eq!(round.is_some(), width > 0 && columns > 0);
        prop_assert!(round.is_none_or(|grid| grid.step_ratio().1 == 1));
        let exact = TimeGrid::exact(width, columns).map(|grid| grid.step_ratio());
        let long_enough = width > 0 && columns > 0 && width >= i64::from(columns);
        prop_assert_eq!(exact, long_enough.then_some((width, columns)));
    }

    /// The step of a round grid is a round time. It is not less than the exact
    /// step, and the round time before it is less than the exact step. A step
    /// above the largest whole count of days is the largest number of the type.
    #[test]
    fn a_round_step_is_the_smallest_round_time_that_is_long_enough(
        width in width(),
        columns in columns(),
        beside in proptest::option::of((select(round_times()), 1..40_i64, -1..=1_i64)),
    ) {
        // Some widths lie at the limit between two round times.
        let width = beside.map_or(width, |(time, days, offset)| {
            let time = if time == MS_PER_DAY { time * days } else { time };
            time.saturating_mul(columns.into()).saturating_add(offset).max(1)
        });
        let step = TimeGrid::round(width, columns).expect("Both numbers are 1 or more.").step_ratio().0;
        let long_enough = |step: i64| i128::from(step) * i128::from(columns) >= i128::from(width);
        prop_assert!(long_enough(step), "The step {step} is too short.");
        let times = round_times();
        let before = if step == i64::MAX {
            Some(i64::MAX / MS_PER_DAY * MS_PER_DAY)
        } else if step > MS_PER_DAY {
            prop_assert_eq!(step % MS_PER_DAY, 0);
            Some(step - MS_PER_DAY)
        } else {
            prop_assert!(times.contains(&step), "The step {step} is not a round time.");
            times.into_iter().rfind(|time| *time < step)
        };
        prop_assert!(!before.is_some_and(long_enough), "{before:?} is long enough.");
    }

    /// The reach is the largest time that a count of the range shows, and the
    /// order of the two counts does not matter. It is never less than the window.
    /// It is less than 2.5 times the window when the window holds a millisecond
    /// for each column.
    #[test]
    fn the_reach_of_a_round_step_is_the_largest_time_of_the_range(
        width in width(),
        low in prop_oneof![1 => Just(0), 8 => columns()],
        more in 0..20_u32,
    ) {
        let high = low.saturating_add(more);
        let reach = TimeGrid::round_reach(width, low, high);
        prop_assert_eq!(reach, TimeGrid::round_reach(width, high, low));
        let shown = (low..=high).filter_map(|count| {
            let (step, _) = TimeGrid::round(width, count)?.step_ratio();
            Some(step.saturating_mul(count.into()))
        });
        prop_assert_eq!(reach, shown.max().unwrap_or(width));
        prop_assert!(reach >= width);
        if width >= i64::from(high) {
            prop_assert!(2 * i128::from(reach) < 5 * i128::from(width), "The reach is {reach}.");
        }
    }

    /// The rounded width is the whole number nearest to the step, and a half
    /// rounds up. It is 1 or more.
    #[test]
    fn the_rounded_width_is_the_nearest_whole_number(grid in grid()) {
        let (width, columns) = grid.step_ratio();
        let (width, columns) = (i128::from(width), i128::from(columns));
        let rounded = i128::from(grid.step_width_ms());
        prop_assert!(rounded >= 1);
        let twice_above = 2 * (rounded * columns - width);
        prop_assert!(-columns < twice_above && twice_above <= columns, "{rounded}");
    }

    /// Two grids are equal when their steps are the same fraction. Each moment
    /// then has the same step in both, and the two hash alike. Two grids with
    /// other fractions are not equal.
    #[test]
    fn two_grids_are_equal_exactly_when_their_steps_are_the_same_fraction(
        (width, columns) in (1..1_i64 << 40, 1..1_u32 << 20),
        (one, two) in (1..2_000_u32, 1..2_000_u32),
        other in (1..1_i64 << 40, 1..1_u32 << 20),
        (long, few) in (1_i64 << 54..1_i64 << 58, 1..8_u32),
        step in -3..=3_i64,
        at in any_number(),
    ) {
        let exact = |width: i64, columns: u32| {
            TimeGrid::exact(width.max(columns.into()), columns).expect("The step is long enough.")
        };
        let width = width.max(columns.into());
        let [a, b] = [one, two].map(|n| exact(width * i64::from(n), columns * n));
        prop_assert_eq!(a, b);
        prop_assert_eq!(a.step_of(at), b.step_of(at));
        prop_assert_eq!([a, b].into_iter().collect::<HashSet<_>>().len(), 1);
        // The step with the number `m * n` starts at a whole moment in a grid of
        // `m` columns and in a grid of `n` columns. The two moments are equal
        // only when the two fractions are equal.
        // A float cannot hold the difference of the last two grids.
        for (a, b) in [
            (exact(width, columns), exact(other.0, other.1)),
            (exact(width, columns), exact(width + step, columns)),
            (exact(long, few), exact(long + step, few)),
        ] {
            let shared = i64::from(a.step_ratio().1) * i64::from(b.step_ratio().1);
            prop_assert_eq!(a == b, a.start_of_step(shared) == b.start_of_step(shared));
        }
    }

    /// The answer holds one point for each step that holds a point, in the order
    /// of time, at the first moment of the step. The point holds the largest
    /// number of the step. It is a hole only when the step holds no number.
    #[test]
    fn the_reduction_keeps_the_largest_number_of_each_step((grid, points) in grid_and_points()) {
        let out = grid.reduce_to_largest(&points);
        let steps: BTreeSet<i64> = points.iter().map(|(at, _)| grid.step_of(*at)).collect();
        let starts: Vec<i64> = steps.iter().map(|step| grid.start_of_step(*step)).collect();
        prop_assert_eq!(out.iter().map(|(at, _)| *at).collect::<Vec<_>>(), starts);
        for (step, (_, value)) in steps.into_iter().zip(&out) {
            let inside: Vec<Point> =
                points.iter().copied().filter(|(at, _)| grid.step_of(*at) == step).collect();
            prop_assert_eq!(*value, largest(&inside), "The step {}.", step);
            // The first of two equal numbers wins, and -0.0 equals 0.0.
            let first = numbers(&inside).find(|number| Some(*number) == *value);
            prop_assert_eq!(value.map(f64::to_bits), first.map(f64::to_bits));
        }
    }

    /// The points can come in any order.
    #[test]
    fn the_order_of_the_points_does_not_change_the_reduction(
        ((grid, points), mixed) in grid_and_points()
            .prop_flat_map(|(grid, points)| {
                (Just((grid, points.clone())), Just(points).prop_shuffle())
            }),
    ) {
        prop_assert_eq!(grid.reduce_to_largest(&points), grid.reduce_to_largest(&mixed));
    }

    /// The point of a step depends on the samples of that step alone. A window
    /// therefore gives each step that lies inside it the same point as a longer
    /// window does.
    #[test]
    fn a_window_changes_no_step_that_lies_inside_it(
        (grid, points) in grid_and_points(),
        ends in (0..1_000_usize, 0..1_000_usize),
    ) {
        prop_assume!(!points.is_empty());
        let end = |n: usize| points[n % points.len()].0;
        let (from, to) = (end(ends.0).min(end(ends.1)), end(ends.0).max(end(ends.1)));
        let window: Vec<Point> =
            points.iter().copied().filter(|(at, _)| (from..=to).contains(at)).collect();
        let is_inside = |(at, _): &Point| {
            let step = grid.step_of(*at);
            from <= grid.start_of_step(step) && grid.end_of_step(step) <= to
        };
        let inside = |points: &[Point]| -> Vec<Point> {
            grid.reduce_to_largest(points).into_iter().filter(is_inside).collect()
        };
        prop_assert_eq!(inside(&window), inside(&points));
    }

    /// A data source reduces on its grid, and the chart reduces the answer on
    /// another grid. The largest number of the window stays in the answer. A
    /// second reduction on the same grid changes nothing.
    #[test]
    fn two_reductions_never_lose_the_largest_number(
        (source, points) in grid_and_points(),
        chart in grid(),
    ) {
        let answer = source.reduce_to_largest(&points);
        prop_assert_eq!(&source.reduce_to_largest(&answer), &answer);
        prop_assert_eq!(largest(&answer), largest(&points));
        prop_assert_eq!(largest(&chart.reduce_to_largest(&answer)), largest(&points));
    }
}
