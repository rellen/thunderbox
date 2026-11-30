//! The map from a moment to a column of the plot of a chart.
//!
//! A chart of ratatui maps time to a column in proportion to the window. A
//! window that moves by a part of a column then puts a sample in another part
//! of its column on each refresh. The shape of the chart then changes while
//! the data stays the same. This module holds the rule that stops that fault.
//! It draws nothing. The time series panel draws with it. ADR 0113 in
//! `docs/contributor/adr` records the decisions.
//!
//! A column of dots is the smallest column that a marker draws. A cell of the
//! braille marker and of the octant marker holds 2 columns of dots. A cell of
//! the half block marker and of the block marker holds 1.

use thunderbox_core::{StepWidth, TimeGrid, TimeWindow, Timestamp};

/// The map from a moment to a column of dots of a plot.
///
/// The map holds a grid of time that does not move with the window
/// ([`TimeGrid`]). One step of the grid is one column of dots. Three things
/// give the scale of the grid: the width of the window, the count of the
/// columns, and the form of the step. A moment keeps its step for as long as
/// the scale stays the same. The window only selects the steps that the plot
/// shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TimeColumns {
    /// The grid of time. One step is one column of dots.
    grid: TimeGrid,
    /// The step of the first column of dots of the plot.
    first: i64,
    /// The count of the columns of dots of the plot.
    dots: u32,
}

impl TimeColumns {
    /// Returns the map of a plot.
    ///
    /// The `dots` argument holds the count of the columns of dots of the plot.
    /// The `group` argument holds the count of the columns of dots that move
    /// together. A group of 1 lets the chart move by one column of dots. A
    /// group of the columns of dots of one cell lets the chart move by whole
    /// cells: the last column of the plot is then always the last column of a
    /// group, so a moment keeps its place inside its cell.
    ///
    /// The step that holds the end of the window is the last column of the
    /// plot, or a column of the last group.
    ///
    /// The function returns `None` in each of these conditions, and the chart
    /// then draws with no grid:
    ///
    /// - the plot holds fewer than 2 columns of dots;
    /// - the window has no width;
    /// - one step of the exact form is shorter than 1 millisecond.
    pub(crate) fn of(window: TimeWindow, dots: u32, group: u32, step: StepWidth) -> Option<Self> {
        if dots < 2 {
            return None;
        }
        let width = window.to.checked_sub(window.from)?;
        let grid = match step {
            StepWidth::Exact => TimeGrid::exact(width, dots),
            StepWidth::Round => TimeGrid::round(width, dots),
        }?;
        let group = i64::from(group.max(1));
        let end = grid.step_of(window.to);
        // The last column of the plot ends a group. `div_euclid` by a positive
        // number is the floor, also for a step before the Unix epoch.
        let last = end
            .div_euclid(group)
            .saturating_mul(group)
            .saturating_add(group - 1);
        let first = last.saturating_sub(i64::from(dots) - 1);
        Some(Self { grid, first, dots })
    }

    /// Returns the column of dots that holds a moment.
    ///
    /// Column 0 is the first column of the plot. A moment before the plot
    /// gives a number below 0. A moment after the plot gives a number that is
    /// not less than the count of the columns.
    pub(crate) fn column_of(&self, at: Timestamp) -> i64 {
        self.grid.step_of(at).saturating_sub(self.first)
    }

    /// Returns the count of the columns of dots of the plot.
    pub(crate) fn dots(&self) -> u32 {
        self.dots
    }

    /// Returns the two moments that the labels of the axis of time name.
    ///
    /// The second moment is the end of the window. The first moment lies the
    /// width of the plot before it. The exact form of the step gives the
    /// start of the window, because the plot holds the width of the window.
    /// The round form gives an earlier moment, because the plot then holds a
    /// little more than the window.
    pub(crate) fn label_ends(&self, window: TimeWindow) -> (Timestamp, Timestamp) {
        let (width, columns) = self.grid.step_ratio();
        // The width of the plot is the count of the columns times the step.
        let shown = i128::from(width) * i128::from(self.dots) / i128::from(columns.max(1));
        let from = i128::from(window.to) - shown;
        let from = i64::try_from(from).unwrap_or(if from < 0 { i64::MIN } else { i64::MAX });
        (from, window.to)
    }
}

/// Returns the points of one run of a series on the columns of a plot.
///
/// A run is a stretch of points with no hole. Each point of the result holds
/// the number of its column in place of its time. The points keep their order
/// and their count.
///
/// One column can hold several points. The line of a chart then covers each
/// of their values in that column. The fill of a filled chart reaches the
/// largest of them.
pub(crate) fn run_on_columns(columns: &TimeColumns, run: &[(f64, f64)]) -> Vec<(f64, f64)> {
    run.iter()
        .map(|&(time, value)| {
            // A time of a point is a whole count of milliseconds, so the cast
            // loses nothing. A time outside the type takes the nearest limit.
            (columns.column_of(time as i64) as f64, value)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(from: i64, to: i64) -> TimeWindow {
        TimeWindow { from, to, now: to }
    }

    fn exact(from: i64, to: i64, dots: u32) -> TimeColumns {
        TimeColumns::of(window(from, to), dots, 1, StepWidth::Exact)
            .expect("The window and the count give a grid.")
    }

    #[test]
    fn the_end_of_the_window_lies_in_the_last_column() {
        // A window of 120 seconds and 132 columns: 0.909 seconds a step.
        let columns = exact(1_000_000, 1_120_000, 132);
        assert_eq!(columns.column_of(1_120_000), 131);
        assert_eq!(columns.dots(), 132);
    }

    #[test]
    fn a_moment_moves_by_a_whole_count_of_columns_when_the_window_moves() {
        let moment = 1_764_500_060_337_i64;
        let width = 120_000;
        let mut last: Option<(i64, i64)> = None;
        for shift in 0..200_i64 {
            // The window moves by 1,045 milliseconds, which is no whole step.
            let to = 1_764_500_100_000 + shift * 1_045;
            let columns = exact(to - width, to, 132);
            let end = columns.column_of(to);
            let at = columns.column_of(moment);
            assert_eq!(end, 131, "The end of the window keeps the last column.");
            if let Some((before_at, before_end)) = last {
                let moved = before_at - at;
                assert!(
                    (1..=2).contains(&moved),
                    "A window that moves 1.15 steps moves a moment 1 or 2 columns. {moved}"
                );
                assert_eq!(before_end, end);
            }
            last = Some((at, end));
        }
    }

    #[test]
    fn two_moments_keep_their_distance_in_columns_while_the_window_moves() {
        let (a, b) = (1_764_500_010_000_i64, 1_764_500_047_123_i64);
        let width = 90_000;
        let distance = |to: i64| {
            let columns = exact(to - width, to, 104);
            columns.column_of(b) - columns.column_of(a)
        };
        let first = distance(1_764_500_090_000);
        for shift in 1..300_i64 {
            assert_eq!(distance(1_764_500_090_000 + shift * 333), first, "{shift}");
        }
    }

    #[test]
    fn a_moment_on_the_border_of_two_steps_belongs_to_the_later_step() {
        // 100 columns for 100 seconds: one step is 1 second.
        let columns = exact(0, 100_000, 100);
        assert_eq!(columns.column_of(99_999) + 1, columns.column_of(100_000));
        assert_eq!(columns.column_of(98_999) + 1, columns.column_of(99_000));
    }

    #[test]
    fn a_moment_outside_the_plot_gets_a_column_outside_the_plot() {
        let columns = exact(1_000_000, 1_100_000, 100);
        assert!(columns.column_of(990_000) < 0, "A moment before the plot.");
        assert!(
            columns.column_of(1_110_000) >= 100,
            "A moment after the plot."
        );
    }

    #[test]
    fn a_group_of_two_puts_the_end_of_the_window_in_the_last_cell() {
        let width = 120_000;
        let mut ends = std::collections::BTreeSet::new();
        for shift in 0..200_i64 {
            let to = 1_764_500_100_000 + shift * 1_045;
            let columns = TimeColumns::of(window(to - width, to), 132, 2, StepWidth::Exact)
                .expect("The window gives a grid.");
            let end = columns.column_of(to);
            assert!((130..=131).contains(&end), "{end}");
            ends.insert(end);
            // The first column of the plot is the first column of a cell: the
            // step of column 0 is a whole count of groups.
            let first_step = columns.grid.step_of(to) - end;
            assert_eq!(first_step.rem_euclid(2), 0, "{shift}");
        }
        assert_eq!(
            ends.len(),
            2,
            "The end takes both columns of the last cell."
        );
    }

    #[test]
    fn a_group_of_two_moves_a_moment_by_whole_cells() {
        let moment = 1_764_500_060_337_i64;
        let width = 120_000;
        let cell = |to: i64| {
            let columns = TimeColumns::of(window(to - width, to), 132, 2, StepWidth::Exact)
                .expect("The window gives a grid.");
            columns.column_of(moment)
        };
        let side = cell(1_764_500_100_000).rem_euclid(2);
        for shift in 1..200_i64 {
            let at = cell(1_764_500_100_000 + shift * 1_045);
            assert_eq!(
                at.rem_euclid(2),
                side,
                "The moment keeps its side of the cell."
            );
        }
    }

    #[test]
    fn the_exact_step_names_the_two_ends_of_the_window() {
        let w = window(1_000_337, 1_120_337);
        let columns = TimeColumns::of(w, 132, 1, StepWidth::Exact).unwrap();
        assert_eq!(columns.label_ends(w), (1_000_337, 1_120_337));
    }

    #[test]
    fn the_round_step_holds_a_round_time_and_names_the_start_of_the_plot() {
        // 120 seconds in 132 columns need 0.909 seconds, so the round step is
        // 1 second, and the plot shows 132 seconds.
        let w = window(1_000_337, 1_120_337);
        let columns = TimeColumns::of(w, 132, 1, StepWidth::Round).unwrap();
        assert_eq!(columns.grid.step_ratio(), (1_000, 1));
        assert_eq!(columns.label_ends(w), (1_120_337 - 132_000, 1_120_337));
        assert_eq!(
            columns.column_of(1_120_337) - columns.column_of(1_119_337),
            1,
            "A sample of each second moves by one column."
        );
    }

    #[test]
    fn two_scales_give_two_grids() {
        let w = window(0, 120_000);
        let base = TimeColumns::of(w, 132, 1, StepWidth::Exact).unwrap();
        // A resize gives another count of columns.
        assert_ne!(
            base.grid,
            TimeColumns::of(w, 130, 1, StepWidth::Exact).unwrap().grid
        );
        // A key that scales the range gives another width of the window.
        let wider = window(0, 240_000);
        assert_ne!(
            base.grid,
            TimeColumns::of(wider, 132, 1, StepWidth::Exact)
                .unwrap()
                .grid
        );
        // A marker with one column of dots for each cell gives half the count.
        assert_ne!(
            base.grid,
            TimeColumns::of(w, 66, 1, StepWidth::Exact).unwrap().grid
        );
        // A window that moves keeps the grid.
        let moved = window(7_777, 127_777);
        assert_eq!(
            base.grid,
            TimeColumns::of(moved, 132, 1, StepWidth::Exact)
                .unwrap()
                .grid
        );
    }

    #[test]
    fn a_plot_with_no_grid_returns_none() {
        assert!(TimeColumns::of(window(0, 100_000), 1, 1, StepWidth::Exact).is_none());
        assert!(TimeColumns::of(window(0, 100_000), 0, 1, StepWidth::Exact).is_none());
        assert!(TimeColumns::of(window(5, 5), 100, 1, StepWidth::Exact).is_none());
        assert!(TimeColumns::of(window(9, 5), 100, 1, StepWidth::Exact).is_none());
        // 50 milliseconds in 100 columns: a step is shorter than 1 millisecond.
        assert!(TimeColumns::of(window(0, 50), 100, 1, StepWidth::Exact).is_none());
        // A window that is wider than the number can hold.
        assert!(TimeColumns::of(window(i64::MIN, i64::MAX), 100, 1, StepWidth::Exact).is_none());
    }

    #[test]
    fn a_window_at_the_limits_of_the_number_gives_no_panic() {
        let ends = [i64::MIN, -1, 0, 1, i64::MAX];
        for from in ends {
            for to in ends {
                for step in [StepWidth::Exact, StepWidth::Round] {
                    for group in [0, 1, 2] {
                        let w = window(from, to);
                        if let Some(columns) = TimeColumns::of(w, 100, group, step) {
                            for at in ends {
                                let _ = columns.column_of(at);
                            }
                            let _ = columns.label_ends(w);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_run_keeps_each_point_of_a_column_and_its_order() {
        // 10 columns for 10 seconds: one step is 1 second.
        let columns = exact(0, 10_000, 10);
        let run = [
            (1_000.0, 5.0),
            (1_400.0, 9.0),
            (1_900.0, 2.0),
            (2_100.0, 4.0),
            (4_000.0, 1.0),
        ];
        let first = columns.column_of(1_000) as f64;
        assert_eq!(
            run_on_columns(&columns, &run),
            vec![
                (first, 5.0),
                (first, 9.0),
                (first, 2.0),
                (first + 1.0, 4.0),
                (first + 3.0, 1.0)
            ]
        );
    }

    #[test]
    fn a_run_of_no_point_gives_no_point() {
        let columns = exact(0, 10_000, 10);
        assert!(run_on_columns(&columns, &[]).is_empty());
    }
}
