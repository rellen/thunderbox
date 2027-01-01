//! The small chart: one series in an area of any height.
//!
//! The chart has no axis, no label, and no legend, so the plot fills the whole
//! area. The area can be one row high. The stat panel draws its own small chart
//! with the bar characters, and this module holds that code for both users.
//! ADR 0008 in `docs/contributor/adr` asks for a wrapper of the project around
//! each chart. [`SmallChart`] is that wrapper for the chart of one series.
//!
//! A chart that knows its window puts each point on the column of its moment.
//! The oldest moment of the window then stands at the left edge, and the
//! newest moment stands at the right edge. ADR 0155 in `docs/contributor/adr`
//! records the rule.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use ratatui_core::symbols;
use ratatui_core::widgets::Widget;
use ratatui_widgets::chart::{Axis, Chart, Dataset, GraphType};
use ratatui_widgets::sparkline::{RenderDirection, Sparkline};

use thunderbox_core::{StepWidth, TimeWindow, Timestamp};

use crate::Marker;
use crate::axis::LARGEST_END;
use crate::marker::MarkerDraw;
use crate::timecolumns::TimeColumns;

/// The largest bar height that the bar chart uses.
///
/// The bar chart takes a whole number for each bar. The function
/// [`draw_bars`] therefore maps the range of the series onto the numbers from
/// 0 to this one.
pub(crate) const CHART_SCALE: u64 = 10_000;

/// Returns the smallest and the largest number in a column.
///
/// The function ignores a hole in the data, and it ignores a value that is not
/// finite. It returns `None` for a column that holds no number.
pub(crate) fn bounds_of(points: &[Option<f64>]) -> Option<(f64, f64)> {
    points
        .iter()
        .flatten()
        .copied()
        .filter(|v| v.is_finite())
        .fold(None, |acc, v| match acc {
            None => Some((v, v)),
            Some((low, high)) => Some((low.min(v), high.max(v))),
        })
}

/// Returns the height of one bar of the bar chart.
///
/// The function returns `None` for a hole in the data, and for a value that is
/// not finite. The chart then draws the symbol of an absent value in place of a
/// bar. A hole therefore stays a hole.
pub(crate) fn scale_point(value: Option<f64>, min: f64, max: f64) -> Option<u64> {
    let value = value?;
    if !value.is_finite() {
        return None;
    }
    let span = max - min;
    if !span.is_finite() || span <= 0.0 {
        return Some(0);
    }
    let ratio = ((value - min) / span).clamp(0.0, 1.0);
    Some((ratio * CHART_SCALE as f64) as u64)
}

/// Returns the set of bar characters that the marker asks for.
///
/// The line markers take the eight bars `▁▂▃▄▅▆▇█` (ADR 0212 in
/// `docs/contributor/adr`).
pub(crate) fn bar_set(marker: Marker) -> symbols::bar::Set<'static> {
    match marker {
        // A plain terminal holds the half block character and the full block
        // character only.
        Marker::Block => symbols::bar::THREE_LEVELS,
        _ => symbols::bar::NINE_LEVELS,
    }
}

/// Returns the smallest height of a bar in a chart of `rows` rows, on the scale
/// of [`CHART_SCALE`].
///
/// The height fills one eighth of the lowest row, which draws `▁`. The marker
/// [`Marker::Block`] holds no bar of that height, so its smallest height fills
/// half of the lowest row, which draws `▄`.
fn smallest_height(marker: Marker, rows: u16) -> u64 {
    let eighths = if marker == Marker::Block { 4 } else { 1 };
    (eighths * CHART_SCALE).div_ceil(8 * u64::from(rows.max(1)))
}

/// Draws one bar for each cell.
///
/// The argument `cells` holds what each cell of the width shows, from the left
/// edge. [`Series::cells`] returns that list. A cell with a number draws a bar,
/// which the function scales against `bounds`. The argument `bounds` holds the
/// smallest and the largest value. The smallest number also draws a bar, and
/// [`smallest_height`] gives its height. A cell with a number is therefore never
/// blank (ADR 0212 in `docs/contributor/adr`). A cell in a hole draws a light
/// shade in the style `absent`. A blank cell between two cells that are not
/// blank also lies in a hole, and it draws the same shade. Each other blank cell
/// draws nothing. The caller keeps the area inside the buffer.
pub(crate) fn draw_bars(
    area: Rect,
    cells: &[Shown],
    bounds: (f64, f64),
    color: Color,
    absent: Style,
    marker: Marker,
    buf: &mut Buffer,
) {
    let (min, max) = bounds;
    let smallest = smallest_height(marker, area.height);
    let cells = &cells[..cells.len().min(usize::from(area.width))];
    let (Some(first), Some(last)) = (
        cells.iter().position(|cell| *cell != Shown::Blank),
        cells.iter().rposition(|cell| *cell != Shown::Blank),
    ) else {
        return;
    };
    let data: Vec<Option<u64>> = cells[first..=last]
        .iter()
        .map(|cell| match cell {
            Shown::Number(value) => {
                scale_point(Some(*value), min, max).map(|height| height.max(smallest))
            }
            Shown::Hole | Shown::Blank => None,
        })
        .collect();
    // The two indexes lie inside the width of the area, so each fits a `u16`.
    let span = Rect {
        x: area.x + first as u16,
        width: (last - first + 1) as u16,
        ..area
    };
    Sparkline::default()
        .data(data)
        .direction(RenderDirection::LeftToRight)
        .max(CHART_SCALE)
        .style(Style::default().fg(color))
        .absent_value_style(absent)
        .absent_value_symbol(symbols::shade::LIGHT)
        .bar_set(bar_set(marker))
        .render(span, buf);
}

/// What one cell of a small chart shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shown {
    /// The cell holds no point, and no line of the chart crosses it.
    Blank,
    /// The cell holds a hole of the data and no number. A bar chart draws a
    /// light shade there, and a chart of dots draws nothing.
    Hole,
    /// The cell shows this number.
    Number(f64),
}

impl Shown {
    /// Returns the number of the cell, or `None` for a cell that shows no
    /// number.
    pub(crate) fn number(self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(value),
            Self::Hole | Self::Blank => None,
        }
    }
}

/// The points of one series, and the moment of each point when the chart knows
/// its window.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Series<'a> {
    points: &'a [Option<f64>],
    time: Option<(&'a [Timestamp], TimeWindow)>,
}

impl<'a> Series<'a> {
    /// Returns a series that knows no moment. A chart of it draws the most
    /// recent points that fit, and it draws the most recent point at the right
    /// edge.
    pub(crate) fn new(points: &'a [Option<f64>]) -> Self {
        Self { points, time: None }
    }

    /// Puts each point on the column of its moment in the window.
    ///
    /// The list `times` holds the moment of each point, in the order of the
    /// points. The chart keeps the rule of [`Series::new`] in each of these
    /// conditions:
    ///
    /// - the list `times` holds another count of items than the points;
    /// - [`TimeColumns::of`] gives no grid for the window and the width.
    pub(crate) fn on_window(mut self, times: &'a [Timestamp], window: TimeWindow) -> Self {
        self.time = Some((times, window));
        self
    }

    /// Returns the column of dots and the value of each point that a row draws.
    ///
    /// The row holds `width` cells, and a cell holds `sub` columns of dots.
    /// The list keeps the order of the points. Column 0 is the left edge of
    /// the row. A series that knows its moments takes the column of each
    /// moment from a grid of time. That grid does not move with the window
    /// (ADR 0113 in `docs/contributor/adr`). The list then also holds the
    /// nearest point on each side of the row, so that a line can enter the
    /// row and leave it. Each other series takes the most recent points that
    /// fit, one in each column. The most recent point then stands in the last
    /// column.
    ///
    /// The chart of a series that knows its moments moves by whole cells. A
    /// cell then holds the same moments in each frame, so it keeps the value
    /// that colours it (ADR 0158 in `docs/contributor/adr`).
    fn placed(&self, width: usize, sub: u16) -> Vec<(i64, Option<f64>)> {
        let room = width * usize::from(sub.max(1));
        if let Some((times, window)) = self.time
            && times.len() == self.points.len()
            && let Some(columns) = u32::try_from(room)
                .ok()
                .and_then(|dots| TimeColumns::of(window, dots, u32::from(sub), StepWidth::Exact))
        {
            let all: Vec<(i64, Option<f64>)> = times
                .iter()
                .zip(self.points)
                .map(|(at, value)| (columns.column_of(*at), *value))
                .collect();
            let room = i64::from(columns.dots());
            let start = all
                .iter()
                .position(|(column, _)| *column >= 0)
                .unwrap_or(all.len())
                .saturating_sub(1);
            let end = all
                .iter()
                .rposition(|(column, _)| *column < room)
                .map_or(0, |last| (last + 2).min(all.len()));
            return all.get(start..end).map(<[_]>::to_vec).unwrap_or_default();
        }
        let count = self.points.len();
        let first = count.saturating_sub(room);
        let offset = room - (count - first);
        self.points[first..]
            .iter()
            .enumerate()
            .map(|(i, value)| ((offset + i) as i64, *value))
            .collect()
    }

    /// Returns what each cell of a row of `width` cells shows.
    ///
    /// A cell of the row holds `sub` columns of dots. These rules give what a
    /// cell shows:
    ///
    /// - A cell that holds a number shows the largest number that it holds. A
    ///   hole never wins over a number.
    /// - A cell that holds holes alone lies in a hole.
    /// - A cell that holds no point and lies between two numbers that follow
    ///   each other shows the number of the cell on its left. The line of the
    ///   chart crosses such a cell. The plot of a time series panel of one row
    ///   gives such a cell the same value (ADR 0117 in `docs/contributor/adr`).
    /// - Each other cell is blank. A blank cell between two cells that are not
    ///   blank lies beside a hole, because no line crosses a hole.
    pub(crate) fn cells(&self, width: u16, sub: u16) -> Vec<Shown> {
        let width = usize::from(width);
        let placed = self.placed(width, sub);
        let sub = i64::from(sub.max(1));
        let mut cells = vec![Shown::Blank; width];
        let index = |column: i64| usize::try_from(column.div_euclid(sub)).ok();
        for &(column, value) in &placed {
            let Some(cell) = index(column).and_then(|i| cells.get_mut(i)) else {
                continue;
            };
            match value.filter(|v| v.is_finite()) {
                Some(value) => {
                    let held = cell.number().map_or(value, |held| held.max(value));
                    *cell = Shown::Number(held);
                }
                None if *cell == Shown::Blank => *cell = Shown::Hole,
                None => {}
            }
        }
        for pair in placed.windows(2) {
            let (left, right) = (pair[0], pair[1]);
            // The line of the chart joins two numbers that follow each other,
            // and a hole ends the line.
            let (Some(value), Some(_)) = (
                left.1.filter(|v| v.is_finite()),
                right.1.filter(|v| v.is_finite()),
            ) else {
                continue;
            };
            // The cell on the left can lie outside the row. The number of the
            // point on the left then stands in for the number of that cell.
            let fill = Shown::Number(
                index(left.0)
                    .and_then(|i| cells.get(i))
                    .and_then(|cell| cell.number())
                    .unwrap_or(value),
            );
            let start = usize::try_from(left.0.div_euclid(sub).saturating_add(1)).unwrap_or(0);
            let end = usize::try_from(right.0.div_euclid(sub))
                .unwrap_or(0)
                .min(width);
            for cell in cells.iter_mut().take(end).skip(start) {
                if *cell == Shown::Blank {
                    *cell = fill;
                }
            }
        }
        cells
    }
}

/// A chart of one series that has no axis and no label.
///
/// The chart draws each point with the marker. It works in an area of any
/// height. One row is a normal case: a braille chart then holds 2 points and 4
/// levels in each cell. The marker [`Marker::Block`] and the two line markers
/// hold one level in a row. A chart of one row with one of those markers
/// therefore draws the bar characters, as the stat panel does. A chart of
/// several rows draws a line marker as the marker [`Marker::Block`].
///
/// A chart that knows its window puts each point on the column of its moment
/// ([`SmallChart::window`]). Each other chart shows the most recent points that
/// fit the width, and it draws the most recent point at the right edge. A hole
/// in the data draws no dot, and no line or fill crosses the hole. A hole that
/// leaves no column of dots empty draws no gap.
#[derive(Debug, Clone)]
pub(crate) struct SmallChart<'a> {
    series: Series<'a>,
    min: Option<f64>,
    max: Option<f64>,
    color: Color,
    marker: Marker,
    absent: Style,
}

impl<'a> SmallChart<'a> {
    /// Creates a chart of the points.
    ///
    /// The chart takes its limits from the points, in the colour of the
    /// default style, with the braille marker.
    pub(crate) fn new(points: &'a [Option<f64>]) -> Self {
        Self {
            series: Series::new(points),
            min: None,
            max: None,
            color: Color::Reset,
            marker: Marker::default(),
            absent: Style::default(),
        }
    }

    /// Sets the value at the bottom of the chart.
    ///
    /// A value that is not finite counts as no limit. The chart then takes the
    /// limit from the points.
    pub(crate) fn min(mut self, min: Option<f64>) -> Self {
        self.min = min.filter(|v| v.is_finite());
        self
    }

    /// Sets the value at the top of the chart.
    ///
    /// A value that is not finite counts as no limit. The chart then takes the
    /// limit from the points.
    pub(crate) fn max(mut self, max: Option<f64>) -> Self {
        self.max = max.filter(|v| v.is_finite());
        self
    }

    /// Sets the colour of the chart.
    pub(crate) fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the marker that draws each point.
    pub(crate) fn marker(mut self, marker: Marker) -> Self {
        self.marker = marker;
        self
    }

    /// Sets the style of the shade that stands for a hole in a bar chart.
    ///
    /// A chart that holds no bars ignores this style.
    pub(crate) fn absent_style(mut self, style: Style) -> Self {
        self.absent = style;
        self
    }

    /// Puts each point on the column of its moment in the window.
    ///
    /// The oldest moment of the window then stands at the left edge, and the
    /// newest moment stands at the right edge. A part of the window that holds
    /// no point stays empty. [`Series::on_window`] states the conditions in
    /// which the chart keeps the rule of a chart with no window.
    pub(crate) fn window(mut self, times: &'a [Timestamp], window: TimeWindow) -> Self {
        self.series = self.series.on_window(times, window);
        self
    }

    /// Returns the values of the points that a row of `width` cells shows.
    /// The list leaves out each point outside the row.
    fn shown(&self, width: u16) -> Vec<Option<f64>> {
        let sub = self.marker.horizontal_subcells();
        let room = usize::from(width) * usize::from(sub);
        self.series
            .placed(usize::from(width), sub)
            .into_iter()
            .filter(|(column, _)| usize::try_from(*column).is_ok_and(|c| c < room))
            .map(|(_, value)| value)
            .collect()
    }

    /// Returns the value of each cell of a chart that is `width` cells wide.
    ///
    /// [`Series::cells`] holds the rule of the value of a cell. A cell that
    /// shows no number has the value `None`. The values are the numbers of
    /// the series, and not the numbers that the limits clamp.
    pub(crate) fn cell_values(&self, width: u16) -> Vec<Option<f64>> {
        self.series
            .cells(width, self.marker.horizontal_subcells())
            .into_iter()
            .map(Shown::number)
            .collect()
    }

    /// Returns the limits of the chart for the points that it shows.
    ///
    /// A stated limit wins. The points give each limit that is not stated. A
    /// range that has no width gets the width 1, so no later step divides by
    /// zero.
    fn limits(&self, shown: &[Option<f64>]) -> (f64, f64) {
        let data = bounds_of(shown);
        let min = self.min.or(data.map(|b| b.0)).unwrap_or(0.0);
        let max = self.max.or(data.map(|b| b.1)).unwrap_or(min + 1.0);
        if max > min {
            (min, max)
        } else {
            (min, min + 1.0)
        }
    }

    /// Draws the points as runs of a filled chart of ratatui.
    ///
    /// ratatui joins each point to the next point of its dataset. Each run of
    /// points that holds no hole therefore takes a dataset of its own. A hole
    /// that leaves no column of dots empty ends no run, because two datasets
    /// that share a cell lose dots (ADR 0227 in `docs/contributor/adr`). The axis
    /// of the chart holds the row, so ratatui cuts a line that enters the row
    /// or leaves it.
    fn draw_filled(&self, area: Rect, buf: &mut Buffer) {
        let sub = self.marker.horizontal_subcells();
        let room = usize::from(area.width) * usize::from(sub);
        let (min, max) = self.limits(&self.shown(area.width));
        // The axis and the points take one factor, so the shape stays the same.
        let factor = if min.abs().max(max.abs()) > LARGEST_END {
            LARGEST_END / f64::MAX
        } else {
            1.0
        };
        let (bottom, top) = (min * factor, max * factor);
        let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
        // The column of the last number, and whether a hole follows it.
        let mut last = None;
        let mut hole = false;
        for (column, v) in self.series.placed(usize::from(area.width), sub) {
            let Some(v) = v.filter(|v| v.is_finite()) else {
                hole = true;
                continue;
            };
            let close = last.is_some_and(|last: i64| column.abs_diff(last) <= 1);
            if last.is_none() || (hole && !close) {
                runs.push(Vec::new());
            }
            if let Some(run) = runs.last_mut() {
                run.push((column as f64, v.clamp(min, max) * factor));
            }
            last = Some(column);
            hole = false;
        }
        let datasets: Vec<Dataset<'_>> = runs
            .iter()
            .map(|run| {
                Dataset::default()
                    .marker(self.marker.to_symbol())
                    .graph_type(GraphType::Area)
                    .fill_to_y(bottom)
                    .style(Style::default().fg(self.color))
                    .data(run)
            })
            .collect();
        // A chart of one position has no width, so the axis takes a width of
        // one.
        let right = (room.saturating_sub(1) as f64).max(1.0);
        Chart::new(datasets)
            .x_axis(Axis::default().bounds([0.0, right]))
            .y_axis(Axis::default().bounds([bottom, top]))
            .legend_position(None)
            .render(area, buf);
    }
}

impl Widget for SmallChart<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The chart writes a cell without a check of its own. The area must
        // therefore stay inside the buffer.
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 || self.series.points.is_empty() {
            return;
        }
        let one_level = self.marker == Marker::Block || self.marker.is_line();
        if one_level && area.height == 1 {
            let shown = self.shown(area.width);
            draw_bars(
                area,
                &self.series.cells(area.width, 1),
                self.limits(&shown),
                self.color,
                self.absent,
                self.marker,
                buf,
            );
        } else {
            self.draw_filled(area, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws the chart into a buffer and returns the rows as text.
    fn draw(chart: SmallChart<'_>, w: u16, h: u16) -> Vec<String> {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        rows(&buf)
    }

    fn rows(buf: &Buffer) -> Vec<String> {
        (buf.area.top()..buf.area.bottom())
            .map(|y| {
                (buf.area.left()..buf.area.right())
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect()
            })
            .collect()
    }

    fn some(values: &[f64]) -> Vec<Option<f64>> {
        values.iter().map(|v| Some(*v)).collect()
    }

    #[test]
    fn bounds_of_ignores_a_hole_and_a_value_that_is_not_finite() {
        assert_eq!(
            bounds_of(&[Some(3.0), None, Some(f64::NAN), Some(1.0)]),
            Some((1.0, 3.0))
        );
        assert_eq!(bounds_of(&[None, None]), None);
        assert_eq!(bounds_of(&[]), None);
    }

    #[test]
    fn scale_point_keeps_a_hole_as_a_hole() {
        assert_eq!(scale_point(None, 0.0, 10.0), None);
        assert_eq!(scale_point(Some(f64::NAN), 0.0, 10.0), None);
        assert_eq!(scale_point(Some(f64::INFINITY), 0.0, 10.0), None);
    }

    #[test]
    fn scale_point_maps_the_range_onto_the_scale() {
        assert_eq!(scale_point(Some(0.0), 0.0, 10.0), Some(0));
        assert_eq!(scale_point(Some(5.0), 0.0, 10.0), Some(CHART_SCALE / 2));
        assert_eq!(scale_point(Some(10.0), 0.0, 10.0), Some(CHART_SCALE));
    }

    #[test]
    fn scale_point_holds_a_value_inside_the_range() {
        assert_eq!(scale_point(Some(-5.0), 0.0, 10.0), Some(0));
        assert_eq!(scale_point(Some(99.0), 0.0, 10.0), Some(CHART_SCALE));
        assert_eq!(
            scale_point(Some(4.0), 5.0, 5.0),
            Some(0),
            "A range of no width must not divide by zero."
        );
    }

    #[test]
    fn bar_set_reads_the_marker() {
        assert_eq!(bar_set(Marker::Block), symbols::bar::THREE_LEVELS);
        for marker in [Marker::Braille, Marker::Line, Marker::HeavyLine] {
            assert_eq!(bar_set(marker), symbols::bar::NINE_LEVELS, "{marker:?}");
        }
    }

    #[test]
    fn a_chart_of_the_largest_numbers_has_the_shape_of_a_chart_of_small_numbers() {
        let small = [Some(-1.0), Some(-0.2), Some(1.0), Some(0.4)];
        let large = small.map(|v| v.map(|v| v * f64::MAX));
        let wanted = draw(SmallChart::new(&small), 2, 2);
        assert_eq!(draw(SmallChart::new(&large), 2, 2), wanted);
    }

    /// Returns a chart with the limits 0 and 100.
    fn limited(points: &[Option<f64>]) -> SmallChart<'_> {
        SmallChart::new(points).min(Some(0.0)).max(Some(100.0))
    }

    #[test]
    fn a_chart_of_one_row_draws_two_points_in_each_cell() {
        let points = some(&[0.0, 0.0, 100.0, 100.0]);
        assert_eq!(draw(limited(&points), 4, 1), vec!["  ⣠⣿"]);
    }

    #[test]
    fn a_chart_of_three_rows_draws_the_series_over_the_whole_height() {
        let points = some(&[0.0, 0.0, 100.0, 100.0]);
        assert_eq!(draw(limited(&points), 4, 3), vec!["   ⣿", "  ⢠⣿", "  ⣸⣿"]);
    }

    #[test]
    fn a_chart_draws_the_most_recent_point_at_the_right_edge() {
        let points = some(&[100.0]);
        assert_eq!(draw(limited(&points), 3, 1), vec!["  ⠈"]);
    }

    #[test]
    fn each_marker_draws_with_its_own_characters() {
        let points = some(&[0.0, 0.0, 100.0, 100.0]);
        let one = |marker| draw(limited(&points).marker(marker), 4, 1);
        let three = |marker| draw(limited(&points).marker(marker), 4, 3);
        assert_eq!(one(Marker::Braille), vec!["  ⣠⣿"]);
        assert_eq!(one(Marker::Octant), vec!["  𜷋█"]);
        assert_eq!(one(Marker::HalfBlock), vec!["▄▄██"]);
        assert_eq!(one(Marker::Block), vec!["▄▄██"]);
        assert_eq!(three(Marker::Octant), vec!["   █", "  ▗█", "  𜷕█"]);
        assert_eq!(three(Marker::HalfBlock), vec!["  ██", " ▄██", "▄███"]);
        assert_eq!(three(Marker::Block), vec!["  ██", "  ██", "████"]);
        for marker in [Marker::Line, Marker::HeavyLine] {
            assert_eq!(three(marker), three(Marker::Block), "{marker:?}");
        }
    }

    #[test]
    fn the_block_marker_in_one_row_draws_the_bar_characters() {
        let points = some(&[0.0, 30.0, 50.0, 100.0]);
        let chart = limited(&points).marker(Marker::Block);
        assert_eq!(draw(chart, 4, 1), vec!["▄▄▄█"]);
    }

    #[test]
    fn a_hole_draws_no_dot() {
        let points = vec![
            Some(100.0),
            None,
            Some(100.0),
            Some(100.0),
            None,
            Some(100.0),
        ];
        assert_eq!(draw(limited(&points), 3, 1), vec!["⠁⣿⠈"]);
    }

    #[test]
    fn a_hole_in_a_bar_chart_draws_the_light_shade() {
        let points = vec![Some(100.0), None, Some(100.0)];
        let chart = limited(&points).marker(Marker::Block);
        assert_eq!(draw(chart, 3, 1), vec!["█░█"]);
    }

    #[test]
    fn a_value_that_is_not_finite_counts_as_a_hole() {
        let points = vec![Some(100.0), Some(f64::NAN), Some(100.0), Some(100.0)];
        let with_hole = vec![Some(100.0), None, Some(100.0), Some(100.0)];
        assert_eq!(
            draw(limited(&points), 2, 1),
            draw(limited(&with_hole), 2, 1)
        );
    }

    #[test]
    fn fixed_limits_clamp_a_value_outside_them() {
        let outside = some(&[500.0, -50.0, 100.0, 0.0]);
        let inside = some(&[100.0, 0.0, 100.0, 0.0]);
        let drawn = draw(limited(&outside), 2, 2);
        assert_eq!(drawn, vec!["⡇⡇", "⣿⣿"]);
        assert_eq!(drawn, draw(limited(&inside), 2, 2));
    }

    #[test]
    fn fixed_limits_clamp_a_value_outside_them_in_a_bar_chart() {
        let outside = some(&[500.0, -50.0]);
        let chart = limited(&outside).marker(Marker::Block);
        assert_eq!(draw(chart, 2, 1), vec!["█▄"]);
    }

    #[test]
    fn the_chart_shows_the_most_recent_points_that_fit() {
        let mut points = some(&[0.0; 94]);
        points.extend(some(&[100.0; 6]));
        assert_eq!(draw(limited(&points), 3, 1), vec!["⣿⣿⣿"]);
        // This slice ends two points sooner. The chart then shows four low points
        // and two high points.
        assert_eq!(draw(limited(&points[..96]), 3, 1), vec!["⣀⣠⣿"]);
    }

    #[test]
    fn the_bar_chart_shows_the_most_recent_points_that_fit() {
        let mut points = some(&[0.0; 97]);
        points.extend(some(&[100.0; 3]));
        let chart = limited(&points).marker(Marker::Block);
        assert_eq!(draw(chart, 3, 1), vec!["███"]);
    }

    #[test]
    fn a_chart_with_no_point_draws_nothing() {
        assert_eq!(draw(limited(&[]), 3, 1), vec!["   "]);
        let holes = [None, None];
        assert_eq!(draw(limited(&holes), 3, 1), vec!["   "]);
    }

    #[test]
    fn a_chart_of_no_width_or_no_height_draws_nothing() {
        let points = some(&[0.0, 100.0]);
        assert_eq!(draw(limited(&points), 0, 1), vec![String::new()]);
        assert!(draw(limited(&points), 3, 0).is_empty());
    }

    #[test]
    fn the_chart_takes_a_limit_from_the_points_when_the_caller_states_none() {
        let points = some(&[10.0, 20.0, 30.0, 40.0]);
        assert_eq!(draw(SmallChart::new(&points), 2, 1), vec!["⣠⣾"]);
    }

    #[test]
    fn the_chart_takes_only_the_limit_that_the_caller_leaves_out() {
        let points = some(&[10.0, 20.0, 30.0, 40.0]);
        let chart = SmallChart::new(&points).max(Some(100.0));
        assert_eq!(draw(chart, 2, 1), vec!["⣀⣤"]);
    }

    #[test]
    fn the_chart_draws_a_series_of_one_value_at_the_bottom() {
        let points = some(&[5.0, 5.0, 5.0, 5.0]);
        assert_eq!(draw(SmallChart::new(&points), 2, 1), vec!["⣀⣀"]);
    }

    #[test]
    fn the_chart_ignores_a_limit_that_is_not_finite() {
        let points = some(&[10.0, 20.0, 30.0, 40.0]);
        let chart = SmallChart::new(&points)
            .min(Some(f64::NAN))
            .max(Some(f64::INFINITY));
        assert_eq!(draw(chart, 2, 1), draw(SmallChart::new(&points), 2, 1));
    }

    #[test]
    fn the_chart_draws_every_dot_in_the_colour_of_the_caller() {
        let points = some(&[0.0, 100.0, 100.0]);
        for marker in [Marker::Braille, Marker::Block] {
            let area = Rect::new(0, 0, 3, 1);
            let mut buf = Buffer::empty(area);
            limited(&points)
                .color(Color::Red)
                .marker(marker)
                .render(area, &mut buf);
            let drawn: Vec<Color> = (0..3)
                .filter(|x| buf[(*x, 0)].symbol() != " ")
                .map(|x| buf[(x, 0)].fg)
                .collect();
            assert!(!drawn.is_empty(), "The chart must draw a cell. {marker:?}");
            assert!(
                drawn.iter().all(|c| *c == Color::Red),
                "Every drawn cell must be red. {marker:?} {drawn:?}"
            );
        }
    }

    #[test]
    fn a_bar_chart_draws_a_hole_in_the_style_of_the_caller() {
        let points = vec![None, Some(100.0)];
        let area = Rect::new(0, 0, 2, 1);
        let mut buf = Buffer::empty(area);
        limited(&points)
            .marker(Marker::Block)
            .absent_style(Style::default().fg(Color::DarkGray))
            .render(area, &mut buf);
        assert_eq!(buf[(0, 0)].symbol(), "░");
        assert_eq!(buf[(0, 0)].fg, Color::DarkGray);
    }

    #[test]
    fn the_chart_draws_nothing_outside_its_own_area() {
        let points = some(&[100.0; 20]);
        for marker in [Marker::Braille, Marker::Block] {
            let mut buf = Buffer::empty(Rect::new(0, 0, 10, 7));
            limited(&points)
                .marker(marker)
                .render(Rect::new(3, 2, 4, 3), &mut buf);
            for y in 0..7 {
                for x in 0..10 {
                    let inside = (3..7).contains(&x) && (2..5).contains(&y);
                    assert!(
                        inside || buf[(x, y)].symbol() == " ",
                        "The cell {x},{y} must stay blank. {marker:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_chart_draws_only_the_part_of_the_area_that_the_buffer_holds() {
        let points = some(&[100.0; 20]);
        let mut buf = Buffer::empty(Rect::new(0, 0, 4, 2));
        limited(&points).render(Rect::new(2, 1, 20, 20), &mut buf);
        assert_eq!(rows(&buf), vec!["    ", "  ⣿⣿"]);
    }

    #[test]
    fn the_chart_gives_the_value_of_each_cell_from_its_points() {
        let points = some(&[1.0, 5.0, 2.0, 8.0, 3.0]);
        // The chart draws five points at the right edge of three cells. The
        // first cell holds one point, and the other cells hold two.
        let values = limited(&points).cell_values(3);
        assert_eq!(values, vec![Some(1.0), Some(5.0), Some(8.0)]);
    }

    #[test]
    fn a_short_series_leaves_the_cells_at_the_left_with_no_value() {
        let points = some(&[4.0, 6.0]);
        let values = limited(&points).cell_values(3);
        assert_eq!(values, vec![None, None, Some(6.0)]);
        let block = limited(&points).marker(Marker::Block).cell_values(3);
        assert_eq!(block, vec![None, Some(4.0), Some(6.0)]);
    }

    #[test]
    fn a_hole_gives_a_cell_no_value() {
        let points = [Some(1.0), None, None, Some(7.0)];
        let values = limited(&points).cell_values(2);
        assert_eq!(values, vec![Some(1.0), Some(7.0)]);
        let hole = [Some(1.0), Some(2.0), None, None, Some(7.0), Some(8.0)];
        assert_eq!(
            limited(&hole).cell_values(3),
            vec![Some(2.0), None, Some(8.0)]
        );
    }
    /// Returns a window of 10 seconds that ends on no whole second.
    ///
    /// A chart of 10 columns of dots then holds one second in each column.
    /// The grid of time counts whole seconds from the Unix epoch, so the moment
    /// `1_000_000 + 1_000 * k` stands in column `k`. The end of the window
    /// lies in step 1,009, which is the last column of a braille cell. A
    /// chart that moves by whole cells therefore ends its plot at that step
    /// (ADR 0158 in `docs/contributor/adr`).
    fn ten_seconds() -> TimeWindow {
        TimeWindow {
            from: 999_337,
            to: 1_009_337,
            now: 1_009_337,
        }
    }

    /// Returns the moment of column `k` of a chart of 10 columns over
    /// [`ten_seconds`].
    fn second(k: i64) -> Timestamp {
        1_000_000 + 1_000 * k
    }

    #[test]
    fn a_chart_with_a_window_puts_the_oldest_moment_at_the_left_edge() {
        let points = some(&[100.0, 100.0, 100.0]);
        let times = [second(0), second(4), second(9)];
        let chart = limited(&points).window(&times, ten_seconds());
        // The line joins the three points, so the fill covers each column.
        assert_eq!(draw(chart, 5, 1), vec!["⣿⣿⣿⣿⣿"]);
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(chart.cell_values(5), vec![Some(100.0); 5]);
    }

    #[test]
    fn a_chart_with_a_window_draws_the_whole_window_when_it_holds_more_points_than_columns() {
        // Forty points stand 250 milliseconds apart, so each column holds four
        // points. The first 22 points hold 100, and the others hold 0. The
        // first two points stand before the first column.
        let points: Vec<Option<f64>> = (0..40)
            .map(|i| Some(if i < 22 { 100.0 } else { 0.0 }))
            .collect();
        let times: Vec<Timestamp> = (0..40).map(|i| 999_500 + 250 * i).collect();
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(
            chart.cell_values(5),
            vec![Some(100.0), Some(100.0), Some(100.0), Some(0.0), Some(0.0)]
        );
    }

    #[test]
    fn a_chart_with_a_window_leaves_the_time_before_its_first_point_empty() {
        // Two points cover the last 4 columns. A chart with no window would
        // draw them in the last 2 columns.
        let points = some(&[100.0, 100.0]);
        let times = [second(6), second(9)];
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(draw(chart, 5, 1), vec!["   ⣿⣿"]);
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(
            chart.cell_values(5),
            vec![None, None, None, Some(100.0), Some(100.0)]
        );
    }

    #[test]
    fn a_cell_between_two_points_shows_the_number_of_the_cell_on_its_left() {
        let points = some(&[10.0, 50.0, 90.0]);
        let times = [second(0), second(4), second(8)];
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(
            chart.cell_values(5),
            vec![Some(10.0), Some(10.0), Some(50.0), Some(50.0), Some(90.0)]
        );
    }

    #[test]
    fn a_cell_between_two_points_takes_the_largest_number_of_the_cell_on_its_left() {
        // The first cell holds 90 and then 10. The cells after it take 90, the
        // number of that cell, and not 10, the number of its last point.
        let points = some(&[90.0, 10.0, 50.0]);
        let times = [second(0), second(1), second(6)];
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(
            chart.cell_values(5),
            vec![Some(90.0), Some(90.0), Some(90.0), Some(50.0), None]
        );
    }

    #[test]
    fn a_bar_chart_with_a_window_puts_each_bar_on_the_cell_of_its_moment() {
        // A bar chart of 10 cells holds one second in each cell. A cell between
        // two points takes the bar of the cell on its left.
        let points = some(&[100.0, 50.0, 100.0]);
        let times = [second(0), second(4), second(7)];
        let chart = limited(&points)
            .marker(Marker::Block)
            .window(&times, ten_seconds());
        assert_eq!(draw(chart, 10, 1), vec!["████▄▄▄█  "]);
    }

    #[test]
    fn a_bar_chart_with_a_window_draws_the_light_shade_from_the_last_number_to_the_next() {
        let points = vec![Some(100.0), None, Some(100.0)];
        let times = [second(0), second(3), second(6)];
        let chart = limited(&points)
            .marker(Marker::Block)
            .window(&times, ten_seconds());
        assert_eq!(draw(chart, 10, 1), vec!["█░░░░░█   "]);
    }

    #[test]
    fn a_chart_with_a_window_draws_no_dot_between_a_number_and_a_hole() {
        let points = vec![Some(100.0), None, Some(100.0)];
        let times = [second(0), second(4), second(8)];
        let chart = limited(&points).window(&times, ten_seconds());
        // No line joins a number to a hole. Each number therefore draws the
        // top dot of its own column alone.
        assert_eq!(draw(chart, 5, 1), vec!["⠁   ⠁"]);
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(
            chart.cell_values(5),
            vec![Some(100.0), None, None, None, Some(100.0)]
        );
    }

    #[test]
    fn a_chart_whose_moments_do_not_match_its_points_keeps_the_newest_point_at_the_right_edge() {
        let points = some(&[100.0]);
        let times = [second(0), second(1)];
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(draw(chart, 3, 1), vec!["  ⠈"]);
    }

    #[test]
    fn a_chart_of_one_column_of_dots_keeps_the_newest_point_at_the_right_edge() {
        // A grid of time needs 2 columns of dots, and a bar chart of one cell
        // holds one column.
        let points = some(&[0.0, 100.0]);
        let times = [second(0), second(9)];
        let chart = limited(&points)
            .marker(Marker::Block)
            .window(&times, ten_seconds());
        assert_eq!(draw(chart, 1, 1), vec!["█"]);
    }
    #[test]
    fn a_point_before_the_window_changes_no_limit_of_the_chart() {
        // The chart states no limit, so the points in the window give both
        // limits: 10 and 40. The line from the point before the window enters
        // the chart, and the limit clamps that point to 40. The point of 500
        // therefore draws as a point of 40 does.
        let times = [second(-1), second(6), second(7), second(8), second(9)];
        let high = some(&[500.0, 10.0, 20.0, 30.0, 40.0]);
        let clamped = some(&[40.0, 10.0, 20.0, 30.0, 40.0]);
        assert_eq!(
            draw(SmallChart::new(&high).window(&times, ten_seconds()), 5, 2),
            draw(
                SmallChart::new(&clamped).window(&times, ten_seconds()),
                5,
                2
            )
        );
    }

    #[test]
    fn a_cell_after_a_point_before_the_window_shows_the_number_of_that_point() {
        // The first point stands two columns before the window, and the next
        // point stands in column 2. The line between them crosses the first
        // two cells of the bar chart.
        let points = some(&[50.0, 100.0]);
        let times = [second(-2), second(2)];
        let chart = limited(&points)
            .marker(Marker::Block)
            .window(&times, ten_seconds());
        assert_eq!(draw(chart, 10, 1), vec!["▄▄█       "]);
    }

    // The tests below hold the rules of ADR 0212 in docs/contributor/adr. A cell
    // that shows a number is never blank.

    /// The six markers.
    const MARKERS: [Marker; 6] = [
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
        Marker::Line,
        Marker::HeavyLine,
    ];

    /// The numbers of the table of ADR 0212, in percent of the range.
    const PERCENTS: [f64; 8] = [0.0, 10.0, 24.0, 25.0, 50.0, 87.0, 88.0, 100.0];

    /// Returns the points of a chart that shows each number in one cell.
    fn one_cell_each(values: &[f64], marker: Marker) -> Vec<Option<f64>> {
        values
            .iter()
            .flat_map(|v| vec![Some(*v); usize::from(marker.horizontal_subcells())])
            .collect()
    }

    /// Draws the numbers as bars of the colour red, as a stat tile does.
    fn bars(cells: &[Shown], height: u16, marker: Marker) -> Vec<String> {
        let area = Rect::new(0, 0, cells.len() as u16, height);
        let mut buf = Buffer::empty(area);
        draw_bars(
            area,
            cells,
            (0.0, 100.0),
            Color::Red,
            Style::default(),
            marker,
            &mut buf,
        );
        rows(&buf)
    }

    #[test]
    fn a_chart_of_one_row_draws_each_number_with_each_marker() {
        let drawn: Vec<(Marker, String)> = MARKERS
            .into_iter()
            .map(|marker| {
                let points = one_cell_each(&PERCENTS, marker);
                let chart = limited(&points).marker(marker);
                (marker, draw(chart, 8, 1).remove(0))
            })
            .collect();
        let expected = [
            (Marker::Braille, "⣀⣀⣤⣤⣤⣿⣿⣿"),
            (Marker::Octant, "▂▂▄▄▄███"),
            (Marker::HalfBlock, "▄▄▄▄▄███"),
            (Marker::Block, "▄▄▄▄▄▄██"),
            (Marker::Line, "▁▁▁▂▄▆▇█"),
            (Marker::HeavyLine, "▁▁▁▂▄▆▇█"),
        ];
        assert_eq!(drawn, expected.map(|(marker, row)| (marker, row.into())));
    }

    #[test]
    fn the_bars_of_a_stat_tile_of_one_row_draw_each_number_with_each_marker() {
        let cells = PERCENTS.map(Shown::Number);
        for marker in MARKERS {
            let expected = if marker == Marker::Block {
                "▄▄▄▄▄▄██"
            } else {
                "▁▁▁▂▄▆▇█"
            };
            assert_eq!(bars(&cells, 1, marker), vec![expected], "{marker:?}");
        }
    }

    #[test]
    fn the_smallest_bar_of_several_rows_draws_in_the_lowest_row_alone() {
        let cells = [-5.0, 0.0, 1.0, 100.0].map(Shown::Number);
        for marker in MARKERS {
            let low = if marker == Marker::Block {
                "▄▄▄█"
            } else {
                "▁▁▁█"
            };
            for height in [2, 3, 7] {
                let mut expected = vec!["   █"; usize::from(height) - 1];
                expected.push(low);
                assert_eq!(bars(&cells, height, marker), expected, "{marker:?}");
            }
        }
    }

    #[test]
    fn a_bar_of_a_range_of_no_width_draws_the_smallest_bar() {
        let area = Rect::new(0, 0, 1, 1);
        for (marker, symbol) in [(Marker::Braille, "▁"), (Marker::Block, "▄")] {
            let mut buf = Buffer::empty(area);
            let cells = [Shown::Number(5.0)];
            let style = Style::default();
            draw_bars(
                area,
                &cells,
                (5.0, 5.0),
                Color::Red,
                style,
                marker,
                &mut buf,
            );
            assert_eq!(buf[(0, 0)].symbol(), symbol, "{marker:?}");
        }
    }

    #[test]
    fn a_cell_with_no_number_stays_blank_and_a_hole_keeps_the_light_shade() {
        let zero = Shown::Number(0.0);
        let cells = [Shown::Blank, zero, Shown::Hole, zero, Shown::Blank];
        for marker in MARKERS {
            let low = if marker == Marker::Block {
                '▄'
            } else {
                '▁'
            };
            assert_eq!(
                bars(&cells, 2, marker),
                vec!["  ░  ".to_string(), format!(" {low}░{low} ")],
                "{marker:?}"
            );
        }
    }

    #[test]
    fn a_chart_of_any_height_draws_the_lowest_row_of_each_cell_with_a_small_number() {
        for marker in MARKERS {
            for height in 1..=5 {
                for value in [-50.0, 0.0, 0.1, 10.0] {
                    let points = one_cell_each(&[value; 4], marker);
                    let out = draw(limited(&points).marker(marker), 4, height);
                    let lowest = out.last().expect("The chart must hold a row.");
                    assert!(
                        !lowest.contains(' '),
                        "{marker:?}, height {height}, value {value}: {out:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_chart_with_a_window_draws_a_cell_for_each_cell_that_shows_a_number() {
        // The points stand 3 seconds apart, so a line crosses some cells that
        // hold no point. The two holes leave one number alone between them.
        let points = [
            Some(0.0),
            Some(4.0),
            None,
            Some(0.0),
            None,
            Some(0.0),
            Some(100.0),
        ];
        let times = [0, 1, 2, 4, 5, 6, 9].map(second);
        for marker in MARKERS {
            for height in 1..=3 {
                let chart = || {
                    limited(&points)
                        .marker(marker)
                        .window(&times, ten_seconds())
                };
                let width = 10 / marker.horizontal_subcells();
                let out = draw(chart(), width, height);
                for (x, value) in chart().cell_values(width).into_iter().enumerate() {
                    let blank = out.iter().all(|row| row.chars().nth(x) == Some(' '));
                    assert!(
                        value.is_none() || !blank,
                        "{marker:?}, height {height}, cell {x}: {out:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_hole_that_leaves_no_column_empty_draws_no_gap() {
        // The samples stand 250 milliseconds apart in a window of 10 seconds,
        // so each column of dots of the 5 cells holds a sample.
        let times: Vec<Timestamp> = (0..40).map(|k| 999_400 + k * 250).collect();
        let value = |k: i64| Some(50.0 + 40.0 * (k as f64 * 0.7).sin());
        let points: Vec<Option<f64>> = (0..40).map(value).collect();
        let mut faults = Vec::new();
        for marker in MARKERS {
            for height in 1..=3 {
                let whole = draw(
                    limited(&points)
                        .marker(marker)
                        .window(&times, ten_seconds()),
                    5,
                    height,
                );
                for cut in 15..25 {
                    let (mut times, mut points) = (times.clone(), points.clone());
                    times.insert(cut + 1, times[cut] + 125);
                    points.insert(cut + 1, None);
                    let chart = limited(&points)
                        .marker(marker)
                        .window(&times, ten_seconds());
                    if draw(chart, 5, height) != whole {
                        faults.push((marker, height, cut));
                    }
                }
            }
        }
        assert_eq!(faults, []);
    }

    #[test]
    fn a_hole_of_one_column_of_dots_stays_empty() {
        let mut points = some(&[100.0; 10]);
        points[5] = None;
        let times: Vec<Timestamp> = (0..10).map(second).collect();
        let chart = limited(&points).window(&times, ten_seconds());
        assert_eq!(draw(chart, 5, 1), vec!["⣿⣿⡇⣿⣿"]);
    }
}
