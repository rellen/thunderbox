//! The small chart: one series in an area of any height.
//!
//! The chart has no axis, no label, and no legend, so the plot fills the whole
//! area. The area can be one row high. The stat panel draws its own small chart
//! with the bar characters, and this module holds that code for both users.
//! ADR 0008 in `docs/contributor/adr` asks for a wrapper of the project around
//! each chart. [`SmallChart`] is that wrapper for the chart of one series.

use std::ops::Range;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use ratatui_core::symbols;
use ratatui_core::widgets::Widget;
use ratatui_widgets::chart::{Axis, Chart, Dataset, GraphType};
use ratatui_widgets::sparkline::{RenderDirection, Sparkline};

use crate::Marker;
use crate::cellvalue::values_of_cells;
use crate::marker::MarkerDraw;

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
pub(crate) fn bar_set(marker: Marker) -> symbols::bar::Set<'static> {
    match marker.for_small_chart() {
        // A plain terminal holds the half block character and the full block
        // character only.
        Marker::Block => symbols::bar::THREE_LEVELS,
        _ => symbols::bar::NINE_LEVELS,
    }
}

/// Draws one bar for each point, one point for each cell of the width.
///
/// The chart shows the most recent points that fit, and it draws the most
/// recent point at the right edge. It scales each point against `bounds`, which
/// holds the smallest and the largest value. A hole draws a light shade in the
/// style `absent`. The caller keeps the area inside the buffer.
pub(crate) fn draw_bars(
    area: Rect,
    points: &[Option<f64>],
    bounds: (f64, f64),
    color: Color,
    absent: Style,
    marker: Marker,
    buf: &mut Buffer,
) {
    let (min, max) = bounds;
    let first = points.len().saturating_sub(usize::from(area.width));
    // The most recent point comes first, because the chart draws from the
    // right edge.
    let data: Vec<Option<u64>> = points[first..]
        .iter()
        .rev()
        .map(|v| scale_point(*v, min, max))
        .collect();
    Sparkline::default()
        .data(data)
        .direction(RenderDirection::RightToLeft)
        .max(CHART_SCALE)
        .style(Style::default().fg(color))
        .absent_value_style(absent)
        .absent_value_symbol(symbols::shade::LIGHT)
        .bar_set(bar_set(marker))
        .render(area, buf);
}

/// A chart of one series that has no axis and no label.
///
/// The chart draws each point with the marker. It works in an area of any
/// height. One row is a normal case: a braille chart then holds 2 points and 4
/// levels in each cell. The marker [`Marker::Block`] holds one level in a row.
/// A chart of one row with that marker therefore draws the bar characters, as
/// the stat panel does.
///
/// The chart shows the most recent points that fit the width. It draws the most
/// recent point at the right edge. A hole in the data draws no dot, and no line
/// or fill crosses the hole.
#[derive(Debug, Clone)]
pub(crate) struct SmallChart<'a> {
    points: &'a [Option<f64>],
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
            points,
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
        // A line marker draws a small chart as the block marker does.
        self.marker = marker.for_small_chart();
        self
    }

    /// Sets the style of the shade that stands for a hole in a bar chart.
    ///
    /// A chart that holds no bars ignores this style.
    pub(crate) fn absent_style(mut self, style: Style) -> Self {
        self.absent = style;
        self
    }

    /// Returns the range of the points that fit in `room` positions.
    fn shown(&self, room: usize) -> Range<usize> {
        self.points.len().saturating_sub(room)..self.points.len()
    }

    /// Returns the value of each cell of a chart that is `width` cells wide.
    ///
    /// The chart draws the most recent points that fit, and it draws the most
    /// recent point at the right edge. [`values_of_cells`] holds the rule of
    /// the value of a cell. A cell with no point, and a cell that stands left
    /// of the oldest point, has the value `None`. The values are the numbers of
    /// the series, and not the numbers that the limits clamp.
    pub(crate) fn cell_values(&self, width: u16) -> Vec<Option<f64>> {
        let sub = usize::from(self.marker.horizontal_subcells());
        let room = usize::from(width) * sub;
        let shown = &self.points[self.shown(room)];
        let offset = room - shown.len();
        values_of_cells(
            usize::from(width),
            sub,
            shown
                .iter()
                .enumerate()
                .filter_map(|(i, v)| v.map(|v| (offset + i, v))),
        )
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
    /// points that holds no hole therefore takes a dataset of its own.
    fn draw_filled(&self, area: Rect, buf: &mut Buffer) {
        let sub = usize::from(self.marker.horizontal_subcells());
        let room = usize::from(area.width) * sub;
        let shown = &self.points[self.shown(room)];
        let (min, max) = self.limits(shown);
        // The most recent point stands at the right edge.
        let offset = room - shown.len();
        let mut runs: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut open = false;
        for (i, v) in shown.iter().enumerate() {
            match v.filter(|v| v.is_finite()) {
                Some(v) => {
                    if !open {
                        runs.push(Vec::new());
                        open = true;
                    }
                    if let Some(run) = runs.last_mut() {
                        run.push(((offset + i) as f64, v.clamp(min, max)));
                    }
                }
                None => open = false,
            }
        }
        let datasets: Vec<Dataset<'_>> = runs
            .iter()
            .map(|run| {
                Dataset::default()
                    .marker(self.marker.to_symbol())
                    .graph_type(GraphType::Area)
                    .fill_to_y(min)
                    .style(Style::default().fg(self.color))
                    .data(run)
            })
            .collect();
        // A chart of one position has no width, so the axis takes a width of
        // one.
        let right = (room.saturating_sub(1) as f64).max(1.0);
        Chart::new(datasets)
            .x_axis(Axis::default().bounds([0.0, right]))
            .y_axis(Axis::default().bounds([min, max]))
            .legend_position(None)
            .render(area, buf);
    }
}

impl Widget for SmallChart<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The chart writes a cell without a check of its own. The area must
        // therefore stay inside the buffer.
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 || self.points.is_empty() {
            return;
        }
        if self.marker == Marker::Block && area.height == 1 {
            let shown = &self.points[self.shown(usize::from(area.width))];
            draw_bars(
                area,
                self.points,
                self.limits(shown),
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
        assert_eq!(bar_set(Marker::Braille), symbols::bar::NINE_LEVELS);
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
        assert_eq!(one(Marker::Block), vec!["  ██"]);
        assert_eq!(three(Marker::Octant), vec!["   █", "  ▗█", "  𜷕█"]);
        assert_eq!(three(Marker::HalfBlock), vec!["  ██", " ▄██", "▄███"]);
        assert_eq!(three(Marker::Block), vec!["  ██", "  ██", "████"]);
    }

    #[test]
    fn the_block_marker_in_one_row_draws_the_bar_characters() {
        let points = some(&[0.0, 30.0, 50.0, 100.0]);
        let chart = limited(&points).marker(Marker::Block);
        assert_eq!(draw(chart, 4, 1), vec![" ▄▄█"]);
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
        assert_eq!(draw(chart, 2, 1), vec!["█ "]);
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
}
