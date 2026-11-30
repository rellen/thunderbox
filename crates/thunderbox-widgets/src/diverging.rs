//! The arithmetic of a diverging chart.
//!
//! A diverging chart holds a zero line inside its plot. Some series grow up
//! from that line, and the others grow down from it. The side above the line
//! is the upper side, and the side below the line is the lower side. This
//! module holds the rules that draw nothing: the rows of each side, the end of
//! each side, the place of a value on the axis, and the text of each label.
//! The time series panel draws with them. ADR 0111 in
//! `docs/contributor/adr` records the decisions.

/// The place on the axis where the fill of the upper side starts.
///
/// The upper side holds a row of dots of its own for the value 0. It is the
/// lowest row of dots of the upper side.
pub(crate) const UPPER_BASE: f64 = 0.0;

/// The place on the axis where the fill of the lower side starts.
///
/// The lower side holds a row of dots of its own for the value 0. It is the
/// highest row of dots of the lower side, one row of dots below
/// [`UPPER_BASE`]. The two sides therefore share no cell.
pub(crate) const LOWER_BASE: f64 = -1.0;

/// Returns the rows of cells of the upper side and of the lower side.
///
/// The zero line lies in the middle of the plot. A plot with an odd count of
/// rows gives the row in the middle to the upper side. A plot of one row
/// therefore gives the lower side no row.
pub(crate) fn side_rows(rows: u16) -> (u16, u16) {
    (rows - rows / 2, rows / 2)
}

/// Returns the largest value that one side shows, or `None` for a side that
/// holds no value.
///
/// The function takes four arguments. The first is the largest value of the
/// series of the side. The second is the largest limit that a data source
/// declares for those series. The third is the field `max` of the panel. The
/// fourth gives the smallest round number that is not below a value
/// ([`crate::axis::round_up`] is that function). The function applies these
/// rules in order:
///
/// 1. A side that holds no value has no end.
/// 2. The `max` of the panel is the end, when it is finite and more than 0.
/// 3. The limit of the data source is the end. The data moves the end to a
///    round number when a value passes the limit.
/// 4. The end is the round number above the largest value.
///
/// An end that is not more than 0 becomes 1, so that the side has a height.
pub(crate) fn side_end(
    largest: Option<f64>,
    declared: Option<f64>,
    stated: Option<f64>,
    round_up: &dyn Fn(f64) -> f64,
) -> Option<f64> {
    let largest = largest?;
    let end = match (stated.filter(|max| max.is_finite() && *max > 0.0), declared) {
        (Some(max), _) => max,
        (None, Some(limit)) if largest <= limit => limit,
        (None, _) => round_up(largest),
    };
    Some(if end.is_finite() && end > 0.0 {
        end
    } else {
        1.0
    })
}

/// The axis of values of a diverging chart, in rows of dots.
///
/// A marker divides each cell into rows of dots. A braille cell holds 4 rows
/// of dots. The chart of ratatui puts the upper end of its axis on the first
/// row of dots of the plot. It puts the lower end on the last row. This axis
/// counts one unit for each row of dots, so a whole number is the middle of
/// one row of dots. The upper side then ends on a row of dots, and the lower
/// side starts on the next row. No value of one side reaches a cell of the
/// other side.
///
/// Each place is a whole number. The axis rounds the distance from the base
/// of a side. The same share therefore gives the same count of rows of dots
/// on both sides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DotAxis {
    /// The rows of dots of the upper side.
    upper: f64,
    /// The rows of dots of the lower side.
    lower: f64,
}

impl DotAxis {
    /// Returns the axis of a plot of `rows` rows of cells. Each cell holds
    /// `dots` rows of dots.
    pub(crate) fn new(rows: u16, dots: u16) -> Self {
        let (upper, lower) = side_rows(rows);
        Self {
            upper: f64::from(upper) * f64::from(dots),
            lower: f64::from(lower) * f64::from(dots),
        }
    }

    /// Returns the two ends of the axis, the lower end first.
    ///
    /// The distance between the ends is the count of the rows of dots minus
    /// 1, so one unit of the axis is one row of dots. An axis of one row of
    /// dots still holds a distance of 1, because a chart cannot divide by 0.
    pub(crate) fn bounds(&self) -> [f64; 2] {
        let top = self.upper - 1.0;
        let span = (self.upper + self.lower - 1.0).max(1.0);
        [top - span, top]
    }

    /// Returns the place of a value of the upper side.
    ///
    /// The value 0 lies on [`UPPER_BASE`], and the value `end` lies on the
    /// first row of dots of the plot. A value below 0 has no size, so it lies
    /// on [`UPPER_BASE`] too.
    pub(crate) fn upper(&self, value: f64, end: f64) -> f64 {
        UPPER_BASE + rows_of_dots(value, end, self.upper)
    }

    /// Returns the place of a value of the lower side, or `None` when the
    /// lower side holds no row.
    ///
    /// The value 0 lies on [`LOWER_BASE`], and the value `end` lies on the
    /// last row of dots of the plot. A value below 0 has no size, so it lies
    /// on [`LOWER_BASE`] too.
    pub(crate) fn lower(&self, value: f64, end: f64) -> Option<f64> {
        (self.lower >= 1.0).then(|| LOWER_BASE - rows_of_dots(value, end, self.lower))
    }
}

/// Returns the distance of a value from the base of its side, as a whole
/// count of rows of dots.
///
/// The side holds `dots` rows of dots. The value 0 lies on the first of them,
/// and the value `end` lies on the last. A value below 0 has no size, so its
/// distance is 0.
fn rows_of_dots(value: f64, end: f64, dots: f64) -> f64 {
    (value.max(0.0) / end * (dots - 1.0).max(0.0)).round()
}

/// Returns the text of each label of the axis of values, from the bottom row
/// of the plot to the top row.
///
/// The chart of ratatui spreads its labels in equal steps. A list that holds
/// one label for each row therefore puts each label on its own row. The
/// function writes three labels, and it leaves each other row empty:
///
/// - the top row holds `upper`, the end of the upper side;
/// - the last row of the upper side holds `zero`, the text of the value 0;
/// - the bottom row holds `lower`, the end of the lower side.
///
/// A side that holds no value has no end, so its label is `None`. The end of
/// a side wins over `zero` where the two take one row. A plot of one row
/// holds the upper side alone. The chart of ratatui draws no label for a list
/// of one label, so the function returns that one text two times.
pub(crate) fn label_rows(
    rows: u16,
    upper: Option<String>,
    zero: String,
    lower: Option<String>,
) -> Vec<String> {
    let (above, below) = side_rows(rows);
    if rows == 0 {
        return Vec::new();
    }
    if below == 0 {
        let only = upper.unwrap_or(zero);
        return vec![only.clone(), only];
    }
    let mut labels = vec![String::new(); usize::from(rows)];
    labels[usize::from(below)] = zero;
    if let Some(lower) = lower {
        labels[0] = lower;
    }
    if let Some(upper) = upper {
        labels[usize::from(above + below - 1)] = upper;
    }
    labels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_upper_side_takes_the_row_in_the_middle_of_an_odd_count_of_rows() {
        assert_eq!(side_rows(6), (3, 3));
        assert_eq!(side_rows(5), (3, 2));
        assert_eq!(side_rows(3), (2, 1));
        assert_eq!(side_rows(2), (1, 1));
    }

    #[test]
    fn a_plot_of_one_row_gives_the_lower_side_no_row() {
        assert_eq!(side_rows(1), (1, 0));
        assert_eq!(side_rows(0), (0, 0));
    }

    #[test]
    fn a_side_that_holds_no_value_has_no_end() {
        assert_eq!(side_end(None, Some(100.0), Some(50.0), &hundred), None);
    }

    /// The tests round a value up to the next multiple of 100.
    fn hundred(value: f64) -> f64 {
        (value / 100.0).ceil() * 100.0
    }

    #[test]
    fn the_max_of_the_panel_is_the_end_of_a_side() {
        assert_eq!(
            side_end(Some(30.0), Some(100.0), Some(50.0), &hundred),
            Some(50.0)
        );
        assert_eq!(side_end(Some(70.0), None, Some(50.0), &hundred), Some(50.0));
    }

    #[test]
    fn a_max_of_the_panel_that_is_not_more_than_0_is_not_an_end() {
        for max in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                side_end(Some(40.0), Some(100.0), Some(max), &hundred),
                Some(100.0)
            );
        }
    }

    #[test]
    fn the_limit_of_the_data_source_is_the_end_until_a_value_passes_it() {
        assert_eq!(
            side_end(Some(30.0), Some(100.0), None, &hundred),
            Some(100.0)
        );
        assert_eq!(
            side_end(Some(100.0), Some(100.0), None, &hundred),
            Some(100.0)
        );
    }

    #[test]
    fn a_value_that_passes_the_limit_of_the_data_source_takes_a_round_end() {
        assert_eq!(
            side_end(Some(130.0), Some(100.0), None, &hundred),
            Some(200.0)
        );
    }

    #[test]
    fn a_side_with_no_limit_ends_at_the_round_number_above_its_largest_value() {
        assert_eq!(side_end(Some(120.0), None, None, &hundred), Some(200.0));
        assert_eq!(side_end(Some(200.0), None, None, &hundred), Some(200.0));
    }

    #[test]
    fn a_side_whose_values_are_all_0_ends_at_1() {
        assert_eq!(side_end(Some(0.0), None, None, &hundred), Some(1.0));
        assert_eq!(side_end(Some(0.0), Some(0.0), None, &hundred), Some(1.0));
    }

    #[test]
    fn one_unit_of_the_axis_is_one_row_of_dots() {
        // 6 rows of braille cells hold 24 rows of dots, 12 for each side.
        let axis = DotAxis::new(6, 4);
        assert_eq!(axis.bounds(), [-12.0, 11.0]);
        // 5 rows give the upper side 3 rows, so 12 rows of dots, and the
        // lower side 8.
        assert_eq!(DotAxis::new(5, 4).bounds(), [-8.0, 11.0]);
        assert_eq!(DotAxis::new(2, 1).bounds(), [-1.0, 0.0]);
    }

    #[test]
    fn an_axis_of_one_row_of_dots_still_holds_a_distance() {
        assert_eq!(DotAxis::new(1, 1).bounds(), [-1.0, 0.0]);
        assert_eq!(DotAxis::new(1, 4).bounds(), [0.0, 3.0]);
    }

    #[test]
    fn a_value_of_the_upper_side_lies_between_the_upper_base_and_the_top() {
        let axis = DotAxis::new(6, 4);
        assert_eq!(axis.upper(0.0, 100.0), UPPER_BASE);
        assert_eq!(axis.upper(100.0, 100.0), 11.0);
        assert_eq!(axis.upper(40.0, 100.0), 4.0);
    }

    #[test]
    fn a_value_of_the_lower_side_lies_between_the_lower_base_and_the_bottom() {
        let axis = DotAxis::new(6, 4);
        assert_eq!(axis.lower(0.0, 100.0), Some(LOWER_BASE));
        assert_eq!(axis.lower(100.0, 100.0), Some(-12.0));
        assert_eq!(axis.lower(40.0, 100.0), Some(-5.0));
    }

    #[test]
    fn the_same_share_gives_the_same_count_of_rows_of_dots_on_both_sides() {
        let axis = DotAxis::new(6, 4);
        for step in 0..=40 {
            let value = f64::from(step) * 2.5;
            let up = axis.upper(value, 100.0) - UPPER_BASE;
            let down = LOWER_BASE - axis.lower(value, 100.0).unwrap();
            assert_eq!(up, down, "The value {value}.");
            assert_eq!(up, up.round(), "Each place is a whole row of dots.");
        }
        // A share of one half lies between two rows of dots. Both sides
        // round it away from the zero line.
        assert_eq!(axis.upper(50.0, 100.0), 6.0);
        assert_eq!(axis.lower(50.0, 100.0), Some(-7.0));
    }

    #[test]
    fn no_value_of_one_side_reaches_the_rows_of_dots_of_the_other_side() {
        for (rows, dots) in [(2, 1), (2, 4), (3, 2), (5, 4), (6, 4), (9, 2)] {
            let axis = DotAxis::new(rows, dots);
            for step in 0..=20 {
                let value = f64::from(step) * 5.0;
                assert!(
                    axis.upper(value, 100.0) >= UPPER_BASE,
                    "{rows} {dots} {value}"
                );
                assert!(
                    axis.lower(value, 100.0).unwrap() <= LOWER_BASE,
                    "{rows} {dots} {value}"
                );
            }
        }
    }

    #[test]
    fn a_value_below_0_lies_on_the_base_of_its_side() {
        let axis = DotAxis::new(6, 4);
        assert_eq!(axis.upper(-40.0, 100.0), UPPER_BASE);
        assert_eq!(axis.lower(-40.0, 100.0), Some(LOWER_BASE));
    }

    #[test]
    fn the_lower_side_of_a_plot_of_one_row_has_no_place() {
        assert_eq!(DotAxis::new(1, 4).lower(50.0, 100.0), None);
        assert_eq!(DotAxis::new(1, 4).upper(100.0, 100.0), 3.0);
        assert_eq!(DotAxis::new(1, 1).upper(100.0, 100.0), 0.0);
    }

    fn rows_of(rows: u16, upper: Option<&str>, lower: Option<&str>) -> Vec<String> {
        label_rows(
            rows,
            upper.map(str::to_string),
            "0".to_string(),
            lower.map(str::to_string),
        )
    }

    #[test]
    fn the_labels_stand_on_the_top_row_the_zero_row_and_the_bottom_row() {
        // The list starts at the bottom row.
        assert_eq!(
            rows_of(6, Some("up"), Some("down")),
            ["down", "", "", "0", "", "up"]
        );
        assert_eq!(
            rows_of(5, Some("up"), Some("down")),
            ["down", "", "0", "", "up"]
        );
        assert_eq!(rows_of(3, Some("up"), Some("down")), ["down", "0", "up"]);
    }

    #[test]
    fn the_end_of_a_side_wins_over_the_zero_label_on_a_plot_of_two_rows() {
        assert_eq!(rows_of(2, Some("up"), Some("down")), ["down", "up"]);
        assert_eq!(rows_of(2, None, Some("down")), ["down", "0"]);
    }

    #[test]
    fn a_side_with_no_end_has_no_label() {
        assert_eq!(rows_of(4, None, Some("down")), ["down", "", "0", ""]);
        assert_eq!(rows_of(4, Some("up"), None), ["", "", "0", "up"]);
    }

    #[test]
    fn a_plot_of_one_row_writes_the_label_of_the_upper_side_two_times() {
        assert_eq!(rows_of(1, Some("up"), Some("down")), ["up", "up"]);
        assert_eq!(rows_of(1, None, Some("down")), ["0", "0"]);
        assert!(rows_of(0, Some("up"), Some("down")).is_empty());
    }
}
