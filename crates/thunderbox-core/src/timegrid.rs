//! A grid of time that does not move with a window.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::ops::RangeInclusive;

use crate::time::Timestamp;

/// The number of milliseconds in one day.
const MS_PER_DAY: i64 = 86_400_000;

/// The round steps, in milliseconds, from the smallest to the largest.
///
/// This list is the only place that holds them. The entries are 1, 2, and 5
/// times a power of ten below one second, then seconds, minutes, hours, and one
/// day. A whole count of days that is larger than the last entry follows the
/// list. [`TimeGrid::round`] reads this list.
const ROUND_STEPS_MS: [i64; 27] = [
    1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 15_000, 30_000, 60_000,
    120_000, 300_000, 600_000, 900_000, 1_800_000, 3_600_000, 7_200_000, 10_800_000, 21_600_000,
    43_200_000, MS_PER_DAY,
];

/// A grid of time that does not move with a window.
///
/// Step `k` of the grid covers the time from `k * step` to `(k + 1) * step`,
/// counted from the Unix epoch. A moment has one step for as long as the grid
/// stays the same. The grid knows no window, so a window that moves never
/// moves a step. A chart that puts each point in the column of its step
/// therefore keeps its shape while the window moves.
///
/// The grid holds a step as a fraction of a millisecond: a width in
/// milliseconds divided by a count. Every calculation uses whole numbers, so no
/// error of a float grows over time. The calculations use the type `i128`
/// inside, and they cannot overflow or panic for any time of the type
/// [`Timestamp`].
///
/// A grid is not available for a step that is shorter than one millisecond. A
/// moment holds a whole count of milliseconds, so such a step would leave most
/// steps without a moment. This limit also keeps each step number inside the
/// type `i64`.
///
/// # Examples
///
/// ```
/// use thunderbox_core::TimeGrid;
///
/// // A window of 120 seconds and 132 columns of dots: 0.909 seconds a step.
/// let grid = TimeGrid::exact(120_000, 132).unwrap();
/// assert_eq!(grid.step_of(0), 0);
/// assert_eq!(grid.step_of(909), 0);
/// assert_eq!(grid.step_of(910), 1);
/// // A moment keeps its step. The window does not change that.
/// assert_eq!(grid.step_of(1_700_000_000_000), 1_870_000_000);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct TimeGrid {
    /// The numerator of the step, in milliseconds. It is 1 or more.
    width_ms: i64,
    /// The denominator of the step. It is 1 or more, and it is not more than
    /// `width_ms`.
    columns: u32,
}

/// Returns the greatest common divisor of two positive numbers.
fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Returns the nearest number that the type `i64` can hold.
fn clamp_i64(value: i128) -> i64 {
    value.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

impl TimeGrid {
    /// Returns the grid whose step is the width of a window divided by a count
    /// of columns.
    ///
    /// The step is often not a whole count of milliseconds. A width of 120,000
    /// milliseconds and 132 columns give 909.09 milliseconds. The grid keeps
    /// the width and the count, and it calculates with whole numbers.
    ///
    /// The method returns `None` when the width is 0 or less, when the count is
    /// 0, and when the width is less than the count. The last case is a step
    /// that is shorter than one millisecond.
    ///
    /// The `None` result suits the callers of this crate. A caller has no text
    /// to show, because a panel that is too small draws a message of its own.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// assert!(TimeGrid::exact(120_000, 132).is_some());
    /// assert!(TimeGrid::exact(0, 132).is_none());
    /// assert!(TimeGrid::exact(120_000, 0).is_none());
    /// ```
    pub fn exact(width_ms: i64, columns: u32) -> Option<Self> {
        if width_ms <= 0 || columns == 0 || width_ms < i64::from(columns) {
            return None;
        }
        Some(Self { width_ms, columns })
    }

    /// Returns the grid whose step is the smallest round time that is not less
    /// than the width divided by the count of columns.
    ///
    /// The round times are:
    ///
    /// - 1, 2, and 5 times a power of ten, for a time below one second;
    /// - 1, 2, 5, 10, 15, and 30 seconds;
    /// - 1, 2, 5, 10, 15, and 30 minutes;
    /// - 1, 2, 3, 6, and 12 hours;
    /// - 1 day, and each whole count of days.
    ///
    /// A chart on this grid shows a little more than the window. It moves by
    /// the same amount in each frame.
    ///
    /// The method returns `None` when the width is 0 or less, and when the
    /// count is 0. A step above the largest whole count of days that fits in
    /// the type `i64` is the largest number of that type.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// // 120 seconds and 132 columns need 0.909 seconds, so the step is 1 second.
    /// let grid = TimeGrid::round(120_000, 132).unwrap();
    /// assert_eq!(grid.step_width_ms(), 1_000);
    /// // 120 seconds and 50 columns need 2.4 seconds, so the step is 5 seconds.
    /// let grid = TimeGrid::round(120_000, 50).unwrap();
    /// assert_eq!(grid.step_width_ms(), 5_000);
    /// ```
    pub fn round(width_ms: i64, columns: u32) -> Option<Self> {
        if width_ms <= 0 || columns == 0 {
            return None;
        }
        let columns = i128::from(columns);
        // The smallest whole count of milliseconds that is not less than the
        // exact step.
        let need = (i128::from(width_ms) + columns - 1) / columns;
        let step = match ROUND_STEPS_MS.iter().find(|s| i128::from(**s) >= need) {
            Some(step) => *step,
            None => {
                let day = i128::from(MS_PER_DAY);
                clamp_i64((need + day - 1) / day * day)
            }
        };
        Some(Self {
            width_ms: step,
            columns: 1,
        })
    }

    /// Returns the largest time that a plot with a round step can show.
    ///
    /// The window has the width `width_ms`. The plot holds a count of columns
    /// that lies between `low` and `high`. A plot of
    /// `n` columns shows `n` round steps, and [`TimeGrid::round`] gives that
    /// step. The time is never less than the window, because a round step is
    /// not less than the exact step. It is less than 2.5 times the window when
    /// the window holds one millisecond or more for each column. The smallest
    /// round step is one millisecond, so a shorter window has no such limit.
    ///
    /// The count of the columns is not known before a chart draws, because the
    /// width of its label column depends on its unit. A caller can ask a data
    /// source for the largest time of the range of counts. Each column then
    /// holds a point.
    ///
    /// The two counts can come in either order, and a count of 0 shows nothing.
    /// The method returns `width_ms` when the width is 0 or less, and when both
    /// counts are 0.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// // 132 columns show 132 steps of 1 second.
    /// assert_eq!(TimeGrid::round_reach(120_000, 132, 132), 132_000);
    /// // 50 columns show 50 steps of 5 seconds.
    /// assert_eq!(TimeGrid::round_reach(120_000, 50, 50), 250_000);
    /// // 59 columns need 2.03 seconds, so they show 59 steps of 5 seconds.
    /// assert_eq!(TimeGrid::round_reach(120_000, 50, 60), 295_000);
    /// ```
    pub fn round_reach(width_ms: i64, low: u32, high: u32) -> i64 {
        let (low, high) = (low.min(high).max(1), low.max(high));
        (low..=high)
            .filter_map(|columns| {
                let step = Self::round(width_ms, columns)?.width_ms;
                Some(clamp_i64(i128::from(step) * i128::from(columns)))
            })
            .max()
            .unwrap_or(width_ms)
    }

    /// Returns the step as a pair of whole numbers.
    ///
    /// The first number is a width in milliseconds. The second number is a count
    /// of columns. The step is the first number divided by the second number.
    /// A grid from [`TimeGrid::round`] returns a whole step and the count 1.
    pub fn step_ratio(&self) -> (i64, u32) {
        (self.width_ms, self.columns)
    }

    /// Returns the width of one step in milliseconds, rounded to the nearest
    /// whole number.
    ///
    /// A half rounds up. The result is 1 or more. Use this method to write a
    /// text. The grid never uses the rounded number to find a step.
    pub fn step_width_ms(&self) -> i64 {
        let width = i128::from(self.width_ms);
        let columns = i128::from(self.columns);
        ((2 * width + columns) / (2 * columns)) as i64
    }

    /// Returns the step that holds a moment.
    ///
    /// The result is the largest whole number that is not more than the moment
    /// divided by the step. A moment on the border of two steps belongs to the
    /// later step. A moment before the Unix epoch gives a negative step.
    ///
    /// The method never panics and never overflows. The step of any moment fits
    /// in the type `i64`, because a step is at least one millisecond long.
    pub fn step_of(&self, at: Timestamp) -> i64 {
        let product = i128::from(at) * i128::from(self.columns);
        // `div_euclid` by a positive number is the floor.
        clamp_i64(product.div_euclid(i128::from(self.width_ms)))
    }

    /// Returns the first moment of a step, calculated in a wide type.
    fn start_wide(&self, step: i128) -> i128 {
        let width = i128::from(self.width_ms);
        let columns = i128::from(self.columns);
        // The smallest whole number that is not less than `step * width / columns`.
        (step * width + columns - 1).div_euclid(columns)
    }

    /// Returns the first moment of a step.
    ///
    /// The first moment is the smallest whole moment that the step holds. The
    /// method returns `i64::MIN` or `i64::MAX` for a step whose first moment
    /// does not fit in the type `i64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// let grid = TimeGrid::exact(120_000, 132).unwrap();
    /// assert_eq!(grid.start_of_step(1), 910);
    /// assert_eq!(grid.step_of(grid.start_of_step(1)), 1);
    /// assert_eq!(grid.step_of(grid.start_of_step(1) - 1), 0);
    /// ```
    pub fn start_of_step(&self, step: i64) -> Timestamp {
        clamp_i64(self.start_wide(i128::from(step)))
    }

    /// Returns the first moment after a step.
    ///
    /// The result is the first moment of the next step. The method returns
    /// `i64::MAX` when that moment does not fit in the type `i64`. The moment
    /// `i64::MAX` is then the one moment that is not less than its own end.
    pub fn end_of_step(&self, step: i64) -> Timestamp {
        clamp_i64(self.start_wide(i128::from(step) + 1))
    }

    /// Returns the steps that a window covers, from the first to the last.
    ///
    /// Both ends of the window belong to it. The first step holds `from`, and
    /// the last step holds `to`. The range is empty when `to` is before `from`.
    pub fn steps_of_window(&self, from: Timestamp, to: Timestamp) -> RangeInclusive<i64> {
        let first = self.step_of(from);
        // Two moments of one step have the same number, so the end of an empty
        // range is the number before it. The subtraction cannot overflow. Only the
        // moment `i64::MIN` can lie in the step `i64::MIN`, and no moment is before
        // it.
        let last = if to < from {
            first - 1
        } else {
            self.step_of(to)
        };
        first..=last
    }

    /// Returns the count of the steps that a window covers.
    ///
    /// The count is 0 when `to` is before `from`. Both ends belong to the
    /// window. A window of the width that built an exact grid therefore covers
    /// one step more than the count of columns. The method returns `u64::MAX`
    /// for a count that does not fit in the type `u64`.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// let grid = TimeGrid::exact(120_000, 132).unwrap();
    /// assert_eq!(grid.count_steps(1_000_000, 1_120_000), 133);
    /// assert_eq!(grid.count_steps(5, 4), 0);
    /// ```
    pub fn count_steps(&self, from: Timestamp, to: Timestamp) -> u64 {
        if to < from {
            return 0;
        }
        let count = i128::from(self.step_of(to)) - i128::from(self.step_of(from)) + 1;
        u64::try_from(count).unwrap_or(u64::MAX)
    }

    /// Reduces points to one point for each step, and keeps the largest.
    ///
    /// A point holds a moment and a number. The number is `None` for a hole.
    /// The points can come in any order.
    ///
    /// The rules:
    ///
    /// 1. A step that holds several numbers keeps the largest. A short peak
    ///    does not vanish.
    /// 2. A hole never wins over a number. A step that holds holes alone stays
    ///    a hole. A number that is not finite counts as a hole.
    /// 3. The point of a step takes the first moment of that step. It does
    ///    not take the moment of the sample. The moment of a point is then a
    ///    function of the step alone, so the same samples give the same point
    ///    while the window moves. Two series that have other sample moments
    ///    also get the same moments.
    /// 4. The points come out in the order of time, one for each step that holds
    ///    a point.
    ///
    /// The result of a step depends on the samples inside that step alone. A
    /// window that moves by one sample therefore changes the first step and the
    /// last step, and it changes no other step.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::TimeGrid;
    /// let grid = TimeGrid::exact(10_000, 10).unwrap();
    /// let points = [(100, Some(1.0)), (900, Some(7.0)), (1_100, None), (1_500, None)];
    /// let reduced = grid.reduce_to_largest(&points);
    /// assert_eq!(reduced, vec![(0, Some(7.0)), (1_000, None)]);
    /// ```
    pub fn reduce_to_largest(
        &self,
        points: &[(Timestamp, Option<f64>)],
    ) -> Vec<(Timestamp, Option<f64>)> {
        self.largest_of_each_step(points.iter().copied())
    }

    /// Reduces the points of an iterator to one point for each step, and keeps
    /// the largest.
    ///
    /// The rules are the rules of [`TimeGrid::reduce_to_largest`]. The method
    /// reads each point one time and copies none. It calculates a step only for
    /// a point that lies outside the step of the point before it. Points in the
    /// order of time therefore cost one division for each step, and not one for
    /// each point.
    pub fn largest_of_each_step(
        &self,
        points: impl IntoIterator<Item = (Timestamp, Option<f64>)>,
    ) -> Vec<(Timestamp, Option<f64>)> {
        // The first of two equal numbers wins, as `-0.0` and `0.0` show.
        let larger = |kept: Option<f64>, value: Option<f64>| match (kept, value) {
            (Some(best), Some(value)) if value > best => Some(value),
            (Some(best), _) => Some(best),
            (None, value) => value,
        };
        let mut steps: BTreeMap<i64, Option<f64>> = BTreeMap::new();
        let mut points = points.into_iter().peekable();
        while let Some((at, value)) = points.next() {
            let step = self.step_of(at);
            // A moment at the end of the type `i64` can lie outside this range.
            // It then takes its step from `step_of`, and the map joins the
            // parts of one step.
            let inside = self.start_of_step(step)..self.end_of_step(step);
            let mut largest = value.filter(|v| v.is_finite());
            while let Some((_, value)) = points.next_if(|(at, _)| inside.contains(at)) {
                largest = larger(largest, value.filter(|v| v.is_finite()));
            }
            let slot = steps.entry(step).or_insert(None);
            *slot = larger(*slot, largest);
        }
        steps
            .into_iter()
            .map(|(step, value)| (self.start_of_step(step), value))
            .collect()
    }

    /// Compares the step of this grid with the step of another grid.
    fn cmp_step(&self, other: &Self) -> Ordering {
        let left = i128::from(self.width_ms) * i128::from(other.columns);
        let right = i128::from(other.width_ms) * i128::from(self.columns);
        left.cmp(&right)
    }
}

impl PartialEq for TimeGrid {
    /// Returns `true` when a moment has the same step in both grids.
    ///
    /// Two grids have the same scale when their steps are the same fraction.
    /// The grid of 120,000 milliseconds and 132 columns equals the grid of
    /// 10,000 milliseconds and 11 columns.
    fn eq(&self, other: &Self) -> bool {
        self.cmp_step(other) == Ordering::Equal
    }
}

impl Eq for TimeGrid {}

impl Hash for TimeGrid {
    /// Writes the step in its lowest terms, so that equal grids hash alike.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let width = self.width_ms as u64;
        let columns = u64::from(self.columns);
        let divisor = gcd(width, columns);
        (width / divisor).hash(state);
        (columns / divisor).hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const CPU: (i64, u32) = (120_000, 132);
    /// A moment that lies exactly on the border of a step of the `cpu` grid.
    const BORDER: i64 = 1_700_000_000_000;
    const BORDER_STEP: i64 = 1_870_000_000;

    fn cpu() -> TimeGrid {
        TimeGrid::exact(CPU.0, CPU.1).unwrap()
    }

    fn round_step(width: i64, columns: u32) -> i64 {
        TimeGrid::round(width, columns).unwrap().step_width_ms()
    }

    #[test]
    fn the_cpu_plot_has_a_step_of_909_milliseconds() {
        let grid = cpu();
        assert_eq!(grid.step_ratio(), (120_000, 132));
        assert_eq!(grid.step_width_ms(), 909);
        assert_eq!(grid.step_of(0), 0);
        assert_eq!(grid.step_of(909), 0);
        assert_eq!(grid.step_of(910), 1);
        assert_eq!(grid.step_of(1_818), 1);
        assert_eq!(grid.step_of(1_819), 2);
        assert_eq!(grid.step_of(120_000), 132);
        assert_eq!(grid.step_of(BORDER), BORDER_STEP);
    }

    #[test]
    fn a_moment_keeps_its_step_when_the_window_moves() {
        // The grid takes no window, so a window that moves cannot reach it. The
        // test reads the step of each moment of 100 windows from the same grid
        // and compares it with the exact fraction.
        let grid = cpu();
        for window_from in (0..100).map(|i| BORDER + i * 1_100) {
            for at in (window_from..window_from + 120_000).step_by(997) {
                let exact = (i128::from(at) * 132).div_euclid(120_000);
                assert_eq!(i128::from(grid.step_of(at)), exact, "The moment {at}.");
            }
        }
    }

    #[test]
    fn a_moment_on_the_border_of_two_steps_belongs_to_the_later_step() {
        let grid = cpu();
        assert_eq!(grid.step_of(BORDER), BORDER_STEP);
        assert_eq!(grid.step_of(BORDER - 1), BORDER_STEP - 1);
        assert_eq!(grid.start_of_step(BORDER_STEP), BORDER);
        assert_eq!(grid.end_of_step(BORDER_STEP - 1), BORDER);
    }

    #[test]
    fn a_moment_before_the_epoch_has_a_negative_step() {
        let grid = cpu();
        assert_eq!(grid.step_of(-1), -1);
        assert_eq!(grid.step_of(-909), -1);
        assert_eq!(grid.step_of(-910), -2);
        assert_eq!(grid.start_of_step(-1), -909);
        assert_eq!(grid.end_of_step(-1), 0);
    }

    #[test]
    fn the_limits_of_the_number_give_a_step_and_never_panic() {
        let grid = cpu();
        assert_eq!(grid.step_of(i64::MAX), 10_145_709_240_540_253);
        assert_eq!(grid.step_of(i64::MIN), -10_145_709_240_540_254);
        let widest = TimeGrid::exact(i64::MAX, u32::MAX).unwrap();
        let narrow = TimeGrid::exact(u32::MAX.into(), u32::MAX).unwrap();
        for grid in [grid, widest, narrow] {
            for at in [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX] {
                let step = grid.step_of(at);
                let start = grid.start_of_step(step);
                let end = grid.end_of_step(step);
                assert!(start <= at, "The start of the step of {at}.");
                assert!(at < end || end == i64::MAX, "The end of the step of {at}.");
            }
            // Steps at the limits of the type of a step do not panic.
            for step in [i64::MIN, i64::MAX, 0] {
                let _ = (grid.start_of_step(step), grid.end_of_step(step));
            }
        }
        assert_eq!(widest.step_of(i64::MAX), i64::from(u32::MAX));
        assert_eq!(narrow.step_of(i64::MAX), i64::MAX);
        assert_eq!(narrow.step_of(i64::MIN), i64::MIN);
    }

    #[test]
    fn the_limits_of_a_step_number_return_the_limits_of_the_number() {
        let grid = TimeGrid::exact(1, 1).unwrap();
        assert_eq!(grid.start_of_step(i64::MAX), i64::MAX);
        assert_eq!(grid.end_of_step(i64::MAX), i64::MAX);
        assert_eq!(grid.start_of_step(i64::MIN), i64::MIN);
        assert_eq!(grid.end_of_step(i64::MIN), i64::MIN + 1);
        let wide = TimeGrid::exact(i64::MAX, 1).unwrap();
        assert_eq!(wide.start_of_step(i64::MAX), i64::MAX);
        assert_eq!(wide.start_of_step(i64::MIN), i64::MIN);
        assert_eq!(wide.end_of_step(-1), 0);
        assert_eq!(wide.start_of_step(1), i64::MAX);
    }

    #[test]
    fn a_grid_of_one_millisecond_gives_each_moment_a_step_of_its_own() {
        let grid = TimeGrid::exact(1_000, 1_000).unwrap();
        for at in [i64::MIN, -3, 0, 7, 1_700_000_000_123, i64::MAX] {
            assert_eq!(grid.step_of(at), at);
            assert_eq!(grid.start_of_step(at), at);
        }
        assert_eq!(grid.step_width_ms(), 1);
        assert_eq!(grid.end_of_step(5), 6);
    }

    #[test]
    fn a_grid_of_one_day_gives_each_day_a_step() {
        let grid = TimeGrid::exact(MS_PER_DAY, 1).unwrap();
        assert_eq!(grid.step_of(-1), -1);
        assert_eq!(grid.step_of(0), 0);
        assert_eq!(grid.step_of(MS_PER_DAY - 1), 0);
        assert_eq!(grid.step_of(MS_PER_DAY), 1);
        assert_eq!(grid.start_of_step(1), MS_PER_DAY);
        assert_eq!(grid.end_of_step(0), MS_PER_DAY);
        assert_eq!(grid.step_width_ms(), MS_PER_DAY);
    }

    #[test]
    fn the_first_moment_of_a_step_is_not_after_its_moments_and_the_end_is() {
        // A loop over many moments, for grids that divide evenly and for grids
        // that do not.
        for (width, columns) in [(120_000, 132), (1_000, 7), (10, 3), (86_400_000, 1_001)] {
            let grid = TimeGrid::exact(width, columns).unwrap();
            let mut at = -3 * width;
            while at < 3 * width {
                let step = grid.step_of(at);
                assert!(grid.start_of_step(step) <= at, "{width} {columns} {at}");
                assert!(at < grid.end_of_step(step), "{width} {columns} {at}");
                assert_eq!(grid.step_of(grid.start_of_step(step)), step);
                assert_eq!(grid.end_of_step(step), grid.start_of_step(step + 1));
                at += width / 100 + 13;
            }
        }
    }

    #[test]
    fn a_step_shorter_than_a_millisecond_gives_no_grid() {
        assert!(TimeGrid::exact(999, 1_000).is_none());
        assert!(TimeGrid::exact(1, u32::MAX).is_none());
        assert!(TimeGrid::exact(1_000, 1_000).is_some());
    }

    #[test]
    fn a_width_of_zero_or_less_or_a_count_of_zero_gives_no_grid() {
        for width in [0, -1, i64::MIN] {
            assert!(TimeGrid::exact(width, 10).is_none());
            assert!(TimeGrid::round(width, 10).is_none());
        }
        assert!(TimeGrid::exact(1_000, 0).is_none());
        assert!(TimeGrid::round(1_000, 0).is_none());
        assert!(TimeGrid::exact(i64::MAX, 1).is_some());
    }

    #[test]
    fn each_round_step_of_the_list_is_a_step() {
        let list = [
            1, 2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 15_000, 30_000,
            60_000, 120_000, 300_000, 600_000, 900_000, 1_800_000, 3_600_000, 7_200_000,
            10_800_000, 21_600_000, 43_200_000, MS_PER_DAY,
        ];
        assert_eq!(ROUND_STEPS_MS.len(), list.len());
        for pair in list.windows(2) {
            let (this, next) = (pair[0], pair[1]);
            // A width of exactly the step: the step itself.
            assert_eq!(round_step(this * 10, 10), this, "exactly {this}");
            // A width of one millisecond more for each column: the next step.
            assert_eq!(round_step(this * 10 + 1, 10), next, "above {this}");
            // A width between the two: the larger of the two.
            assert_eq!(round_step(this * 10 + 5, 10), next, "between {this}");
        }
    }

    #[test]
    fn a_round_step_above_one_day_is_a_whole_count_of_days() {
        let day = MS_PER_DAY;
        assert_eq!(round_step(day * 10 + 1, 10), 2 * day);
        assert_eq!(round_step(day * 30 - 5, 10), 3 * day);
        assert_eq!(round_step(day * 30 + 1, 10), 4 * day);
        assert_eq!(round_step(day * 10_000, 10), 1_000 * day);
    }

    #[test]
    fn a_round_step_is_the_smallest_that_is_not_less_than_the_exact_step() {
        for columns in [1_u32, 7, 66, 132, 500] {
            for width in (1..400).map(|i| i * 4_373) {
                let step = round_step(width, columns);
                assert!(
                    i128::from(step) * i128::from(columns) >= i128::from(width),
                    "{width} {columns}"
                );
                let smaller = ROUND_STEPS_MS.iter().copied().filter(|s| *s < step).max();
                if let Some(smaller) = smaller {
                    assert!(
                        i128::from(smaller) * i128::from(columns) < i128::from(width),
                        "{width} {columns}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_round_step_at_the_limit_of_the_number_does_not_overflow() {
        let grid = TimeGrid::round(i64::MAX, 1).unwrap();
        assert_eq!(grid.step_ratio(), (i64::MAX, 1));
        let grid = TimeGrid::round(i64::MAX, u32::MAX).unwrap();
        assert!(grid.step_width_ms() > 0);
        assert_eq!(grid.step_of(i64::MAX), i64::MAX / grid.step_width_ms());
        assert_eq!(TimeGrid::round(1, u32::MAX).unwrap().step_width_ms(), 1);
    }

    #[test]
    fn the_step_width_rounds_to_the_nearest_millisecond() {
        assert_eq!(TimeGrid::exact(10, 3).unwrap().step_width_ms(), 3);
        assert_eq!(TimeGrid::exact(11, 3).unwrap().step_width_ms(), 4);
        assert_eq!(TimeGrid::exact(5, 2).unwrap().step_width_ms(), 3);
        assert_eq!(TimeGrid::exact(7, 2).unwrap().step_width_ms(), 4);
        assert_eq!(
            TimeGrid::exact(i64::MAX, u32::MAX).unwrap().step_width_ms(),
            2_147_483_648
        );
    }

    #[test]
    fn a_window_of_the_width_of_the_grid_covers_one_step_more_than_the_columns() {
        let grid = cpu();
        for from in (0..200).map(|i| BORDER - 60_000 + i * 551) {
            assert_eq!(grid.count_steps(from, from + 120_000), 133, "{from}");
            let steps = grid.steps_of_window(from, from + 120_000);
            assert_eq!(steps.end() - steps.start(), 132);
        }
        let seconds = TimeGrid::round(120_000, 132).unwrap();
        assert_eq!(seconds.count_steps(0, 120_000), 121);
    }

    #[test]
    fn the_first_and_the_last_step_of_a_window_hold_its_ends() {
        let grid = cpu();
        let steps = grid.steps_of_window(BORDER - 120_000, BORDER);
        assert_eq!(*steps.start(), BORDER_STEP - 132);
        assert_eq!(*steps.end(), BORDER_STEP);
        assert_eq!(grid.count_steps(BORDER, BORDER), 1);
    }

    #[test]
    fn a_window_that_ends_before_it_starts_covers_no_step() {
        let grid = cpu();
        assert_eq!(grid.count_steps(10, 9), 0);
        assert!(grid.steps_of_window(10_000, 5).is_empty());
        assert_eq!(grid.count_steps(i64::MAX, i64::MIN), 0);
    }

    #[test]
    fn a_window_that_ends_before_it_starts_inside_one_step_covers_no_step() {
        // Both moments lie in step 0.
        assert!(cpu().steps_of_window(5, 4).is_empty());
        assert!(cpu().steps_of_window(i64::MAX, i64::MAX - 1).is_empty());
        let narrow = TimeGrid::exact(1, 1).unwrap();
        assert!(narrow.steps_of_window(i64::MIN + 1, i64::MIN).is_empty());
    }

    #[test]
    fn a_window_as_wide_as_the_number_gives_a_count_without_a_panic() {
        let narrow = TimeGrid::exact(1_000, 1_000).unwrap();
        // The count is 2^64, which does not fit in the type `u64`.
        assert_eq!(narrow.count_steps(i64::MIN, i64::MAX), u64::MAX);
        assert_eq!(
            cpu().count_steps(i64::MIN, i64::MAX),
            20_291_418_481_080_508
        );
        assert_eq!(narrow.count_steps(i64::MAX, i64::MAX), 1);
    }

    #[test]
    fn two_grids_are_equal_when_a_moment_has_the_same_step_in_both() {
        let a = cpu();
        let b = TimeGrid::exact(60_000, 66).unwrap();
        let c = TimeGrid::exact(10_000, 11).unwrap();
        assert_eq!(a, b);
        assert_eq!(b, c);
        for at in [-7_001, 0, 909, 910, BORDER, i64::MAX, i64::MIN] {
            assert_eq!(a.step_of(at), c.step_of(at));
        }
        assert_ne!(a, TimeGrid::exact(120_000, 131).unwrap());
        assert_ne!(a, TimeGrid::exact(120_001, 132).unwrap());
        assert_eq!(
            TimeGrid::exact(2_000, 1).unwrap(),
            TimeGrid::round(1_200, 1).unwrap()
        );
        let hashed: HashSet<TimeGrid> = [a, b, c].into_iter().collect();
        assert_eq!(hashed.len(), 1);
    }

    #[test]
    fn a_grid_of_another_scale_gives_another_step() {
        let steps: HashSet<i64> = [(120_000, 132), (120_000, 131), (240_000, 132)]
            .iter()
            .map(|(w, c)| TimeGrid::exact(*w, *c).unwrap().step_of(BORDER))
            .collect();
        assert_eq!(steps.len(), 3);
    }

    /// Returns the samples of a series from `from` to `to`, one each `every`.
    ///
    /// The value of a sample depends on its moment alone, so a window that
    /// moves never changes a sample.
    fn samples(from: i64, to: i64, every: i64) -> Vec<(i64, Option<f64>)> {
        let first = from.div_euclid(every) * every;
        (first..=to)
            .step_by(every as usize)
            .filter(|at| *at >= from)
            .map(|at| (at, Some(((at / every) * 37 % 101) as f64)))
            .collect()
    }

    #[test]
    fn the_reduction_keeps_the_largest_sample_of_a_step() {
        let grid = TimeGrid::exact(10_000, 10).unwrap();
        let points = [
            (0, Some(3.0)),
            (200, Some(9.0)),
            (800, Some(5.0)),
            (1_000, Some(2.0)),
            (1_999, Some(2.5)),
        ];
        assert_eq!(
            grid.reduce_to_largest(&points),
            vec![(0, Some(9.0)), (1_000, Some(2.5))]
        );
        // The sample that is last in time does not win.
        let falling = [(0, Some(9.0)), (500, Some(1.0))];
        assert_eq!(grid.reduce_to_largest(&falling), vec![(0, Some(9.0))]);
    }

    #[test]
    fn the_reduction_puts_each_point_at_the_first_moment_of_its_step() {
        let grid = cpu();
        let out = grid.reduce_to_largest(&[(1_000, Some(1.0)), (1_500, Some(4.0))]);
        assert_eq!(out, vec![(910, Some(4.0))]);
        assert_eq!(grid.step_of(out[0].0), 1);
    }

    #[test]
    fn the_reduction_gives_the_same_point_for_100_windows_that_move_by_one_sample() {
        let grid = TimeGrid::exact(60_000, 20).unwrap();
        let every = 1_000;
        let all = samples(0, 400_000, every);
        let mut seen: BTreeMap<i64, Option<f64>> = BTreeMap::new();
        for shift in 0..100 {
            let from = 100_000 + shift * every;
            let to = from + 60_000;
            let window: Vec<_> = all
                .iter()
                .copied()
                .filter(|(at, _)| *at >= from && *at <= to)
                .collect();
            let out = grid.reduce_to_largest(&window);
            // The first step and the last step of the window can differ.
            for (at, value) in &out[1..out.len() - 1] {
                let known = seen.entry(*at).or_insert(*value);
                assert_eq!(known, value, "The point at {at} changed in window {shift}.");
            }
        }
        assert!(seen.len() > 20);
    }

    #[test]
    fn the_reduction_keeps_each_step_after_the_first_when_a_window_starts_inside_a_step() {
        let grid = TimeGrid::exact(60_000, 20).unwrap();
        let all = samples(0, 100_000, 1_000);
        let whole = grid.reduce_to_largest(&all);
        // Only the first step loses a sample. The steps after it stay.
        let cut: Vec<_> = all.iter().copied().filter(|(at, _)| *at >= 4_000).collect();
        let part = grid.reduce_to_largest(&cut);
        assert_eq!(part[1..], whole[2..]);
    }

    #[test]
    fn a_hole_never_wins_over_a_number() {
        let grid = TimeGrid::exact(10_000, 10).unwrap();
        let points = [(0, None), (10, Some(-4.0)), (20, None)];
        assert_eq!(grid.reduce_to_largest(&points), vec![(0, Some(-4.0))]);
        let negative = [(0, Some(-9.0)), (10, None), (20, Some(-8.0))];
        assert_eq!(grid.reduce_to_largest(&negative), vec![(0, Some(-8.0))]);
    }

    #[test]
    fn a_step_of_holes_alone_stays_a_hole() {
        let grid = TimeGrid::exact(10_000, 10).unwrap();
        let points = [(0, None), (10, None), (1_000, Some(1.0))];
        assert_eq!(
            grid.reduce_to_largest(&points),
            vec![(0, None), (1_000, Some(1.0))]
        );
    }

    #[test]
    fn a_number_that_is_not_finite_counts_as_a_hole() {
        let grid = TimeGrid::exact(10_000, 10).unwrap();
        let points = [
            (0, Some(f64::NAN)),
            (10, Some(2.0)),
            (20, Some(f64::INFINITY)),
            (1_000, Some(f64::NEG_INFINITY)),
        ];
        assert_eq!(
            grid.reduce_to_largest(&points),
            vec![(0, Some(2.0)), (1_000, None)]
        );
    }

    #[test]
    fn the_reduction_returns_the_points_in_the_order_of_time() {
        let grid = TimeGrid::exact(10_000, 10).unwrap();
        let points = [
            (5_500, Some(1.0)),
            (-2_500, Some(2.0)),
            (0, Some(3.0)),
            (3_100, Some(4.0)),
            (-2_501, Some(5.0)),
            (3_200, Some(1.0)),
        ];
        let out = grid.reduce_to_largest(&points);
        let times: Vec<i64> = out.iter().map(|p| p.0).collect();
        assert_eq!(times, vec![-3_000, 0, 3_000, 5_000]);
        assert_eq!(out[0].1, Some(5.0));
        assert_eq!(out[2].1, Some(4.0), "A later smaller point never wins.");
    }

    #[test]
    fn the_reduction_of_no_point_gives_no_point() {
        assert!(cpu().reduce_to_largest(&[]).is_empty());
    }

    #[test]
    fn the_reduction_does_not_panic_at_the_limits_of_the_number() {
        let grid = cpu();
        let points = [(i64::MIN, Some(1.0)), (i64::MAX, Some(2.0)), (0, None)];
        let out = grid.reduce_to_largest(&points);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].0, i64::MIN);
        assert_eq!(out[0].1, Some(1.0));
        assert_eq!(out[2].1, Some(2.0));
    }

    #[test]
    fn the_reach_of_a_round_step_is_never_less_than_the_window() {
        for width in [1_000, 59_999, 60_000, 120_000, 600_000, 86_400_000] {
            for columns in 1..400 {
                let reach = TimeGrid::round_reach(width, columns, columns);
                assert!(reach >= width, "{width} ms and {columns} columns: {reach}");
                assert!(
                    reach * 2 < width * 5 + 1,
                    "{width} ms and {columns}: {reach}"
                );
            }
        }
    }

    #[test]
    fn the_reach_of_a_round_step_is_the_count_of_columns_times_the_step() {
        assert_eq!(TimeGrid::round_reach(120_000, 132, 132), 132_000);
        assert_eq!(TimeGrid::round_reach(120_000, 50, 50), 250_000);
        assert_eq!(TimeGrid::round_reach(120_000, 60, 60), 120_000);
    }

    #[test]
    fn the_reach_of_a_range_of_counts_is_the_largest_reach_of_the_range() {
        let each: Vec<i64> = (50..=60)
            .map(|columns| TimeGrid::round_reach(120_000, columns, columns))
            .collect();
        assert_eq!(
            TimeGrid::round_reach(120_000, 50, 60),
            *each.iter().max().unwrap()
        );
        // The count 59 gives a step of 5 seconds, and the count 60 gives 2.
        assert!(each.iter().any(|reach| *reach > 250_000), "{each:?}");
        assert_eq!(
            TimeGrid::round_reach(120_000, 60, 50),
            each.into_iter().max().unwrap()
        );
    }

    #[test]
    fn the_reach_of_a_window_with_no_width_or_no_column_is_the_width() {
        assert_eq!(TimeGrid::round_reach(0, 10, 20), 0);
        assert_eq!(TimeGrid::round_reach(-5, 10, 20), -5);
        assert_eq!(TimeGrid::round_reach(60_000, 0, 0), 60_000);
    }

    #[test]
    fn the_reach_of_a_window_shorter_than_its_columns_has_no_limit_of_2_5_windows() {
        // Each column shows one step of 1 millisecond, the smallest round step.
        assert_eq!(TimeGrid::round_reach(1, 100, 100), 100);
        assert_eq!(TimeGrid::round_reach(100, 100, 100), 100);
    }

    #[test]
    fn the_reach_reads_the_range_of_counts_when_one_of_the_two_counts_is_0() {
        // The count 50 gives a step of 5 seconds.
        assert_eq!(TimeGrid::round_reach(120_000, 50, 0), 250_000);
        assert_eq!(TimeGrid::round_reach(120_000, 0, 50), 250_000);
    }
}

#[cfg(test)]
#[path = "timegrid_properties.rs"]
mod properties;
