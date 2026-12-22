//! The panel that draws several charts of values against time inside one
//! border.
//!
//! Each chart takes one header row and the rows of its plot, one chart above
//! the other. The line of the value axis of every chart stands in the same
//! column of the terminal, whatever the widths of the labels. One moment then
//! stands in the same column of every chart. Only the last chart that the
//! panel shows draws the axis of time.
//!
//! Each chart is a [`TimeSeriesPanel`] with no border, so each rule of a chart
//! applies: the grid of time, the gradient, the markers, the stack, and the
//! diverging chart. ADR 0149 in `docs/contributor/adr` records the rules of
//! this panel.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::symbols::line;
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use thunderbox_core::{ChartAxis, Frame, LabelAlign, Panel, StepWidth, TimeLabelPlace, TimeWindow};

pub use thunderbox_core::EmptyChart;

use crate::legend::{Form, entry_spans, forms};
use crate::panel::{NO_DATA, clip, frames_or_message, panel_block, render_message};
use crate::table::{Counted, dropped_text};
use crate::timeseries::{LegendEntry, LegendTotal};
use crate::{
    ClockZone, KeptEnds, Marker, PanelData, PanelOptions, Theme, TimeLabels, TimeSeriesPanel,
    draws_a_panel,
};

/// One chart of a strip panel.
///
/// The chart draws the series of the targets that it names, in the order of
/// the list. The fields of the chart state its unit, its limits, the
/// percentile of the top of its axis, its gradient, and its stack. The panel
/// states the form of the axes, the marker, and the window, so every chart of
/// the panel draws the same form.
#[derive(Debug, Clone, PartialEq)]
pub struct StripChart<'a> {
    title: &'a str,
    targets: Vec<&'a str>,
    weight: u16,
    options: PanelOptions<'a>,
    stack_series: bool,
    diverging: bool,
    max_percentile: Option<f64>,
    kept: Option<KeptEnds>,
}

impl<'a> StripChart<'a> {
    /// Returns a chart that draws the frames of the named targets, with the
    /// weight 1 and the default options.
    ///
    /// The panel finds the frames of a target by the name that
    /// [`StripPanel::targets`] gives each frame.
    pub fn new(title: &'a str, targets: &[&'a str]) -> Self {
        Self {
            title,
            targets: targets.to_vec(),
            weight: 1,
            options: PanelOptions::default(),
            stack_series: false,
            diverging: false,
            max_percentile: None,
            kept: None,
        }
    }

    /// Returns the chart that a chart of a dashboard file states.
    ///
    /// A field that the chart leaves out takes the field of the panel.
    /// [`thunderbox_core::StripChart::fields_in`] holds that rule.
    pub fn from_chart(chart: &'a thunderbox_core::StripChart, strip: &'a Panel) -> Self {
        let fields = chart.fields_in(strip);
        let targets: Vec<&str> = chart.targets.iter().map(String::as_str).collect();
        Self::new(&chart.title, &targets)
            .weight(chart.weight_in_effect())
            .options(PanelOptions {
                unit: fields.unit,
                decimals: fields.decimals,
                scale: fields.scale,
                short: fields.short,
                bits: fields.bits,
                min: fields.min,
                max: fields.max,
                reduce: strip.reduce_in_effect(),
                thresholds: &strip.thresholds,
                gradient: fields.gradient,
                unit_color: false,
            })
            .stack_series(fields.stack_series)
            .diverging(fields.diverges)
            .max_percentile(fields.max_percentile)
    }

    /// Sets the share of the spare rows that the chart takes. The panel reads
    /// the weight 0 as the weight 1.
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight.max(1);
        self
    }

    /// Sets the unit, the decimal places, the limits, and the gradient of the
    /// chart. [`TimeSeriesPanel::options`] states the rules.
    pub fn options(mut self, options: PanelOptions<'a>) -> Self {
        self.options = options;
        self
    }

    /// States whether the chart stacks its series.
    /// [`TimeSeriesPanel::stack_series`] states the rules.
    pub fn stack_series(mut self, stack: bool) -> Self {
        self.stack_series = stack;
        self
    }

    /// States whether the chart is a diverging chart.
    /// [`TimeSeriesPanel::diverging`] states the rules.
    pub fn diverging(mut self, diverging: bool) -> Self {
        self.diverging = diverging;
        self
    }

    /// States the percentile of the values that sets the top of the axis of
    /// values of the chart. [`TimeSeriesPanel::max_percentile`] states the
    /// rules.
    pub fn max_percentile(mut self, percent: Option<f64>) -> Self {
        self.max_percentile = percent;
        self
    }

    /// States the ends of the axis that the chart kept from the frame before.
    /// [`TimeSeriesPanel::kept_ends`] states the rules, and
    /// [`StripPanel::ends_to_keep`] returns the ends for the next frame. The
    /// value `None` is the default, and the chart then has no state.
    pub fn kept_ends(mut self, kept: Option<KeptEnds>) -> Self {
        self.kept = kept;
        self
    }
}

/// A panel that draws several charts of values against time inside one
/// border.
///
/// The panel takes frames, and the name of the target of each frame. Each
/// chart draws the frames of the targets that it names. The panel does not
/// take a data source, so a program that holds its own data can draw it.
///
/// The rules of the panel:
///
/// - Each chart takes one header row above its plot. The row holds the title
///   of the chart, and the name and the newest value of each series. A row
///   with no room for the names holds the title, the total, and the top of
///   the axis.
/// - The line of the value axis of every chart stands in one column. Each
///   chart plans the width of its labels before the data arrives. The panel
///   takes the widest planned width of the charts that it draws, and it gives
///   that width to each chart. The widest label then starts in the first cell
///   inside the border.
/// - Only the last chart that the panel shows draws the axis of time.
/// - The panel shows the first charts that fit. The rows that remain go to
///   the charts in the ratio of their weights. A note on the bottom border
///   counts the charts that do not fit.
///
/// ADR 0149 in `docs/contributor/adr` states each rule. ADR 0161 replaces its
/// rule for the width of the label column.
///
/// # Examples
///
/// ```
/// # use thunderbox_core::{Field, Frame};
/// # use thunderbox_widgets::{PanelData, StripChart, StripPanel, Theme};
/// # use thunderbox_widgets::ratatui_core::{buffer::Buffer, layout::Rect, widgets::Widget};
/// let frames = vec![
///     Frame::new(vec![
///         Field::time("time", vec![0, 1000]),
///         Field::f64("used", vec![Some(30.0), Some(40.0)]),
///     ]),
///     Frame::new(vec![
///         Field::time("time", vec![0, 1000]),
///         Field::f64("swap", vec![Some(2.0), Some(5.0)]),
///     ]),
/// ];
/// let targets = [Some("used"), Some("swap")];
/// let charts = [StripChart::new("ram", &["used"]), StripChart::new("swap", &["swap"])];
/// let theme = Theme::default();
/// let area = Rect::new(0, 0, 40, 10);
/// let mut buf = Buffer::empty(area);
/// StripPanel::new("memory", PanelData::Frames(&frames), &theme)
///     .charts(&charts)
///     .targets(&targets)
///     .render(area, &mut buf);
/// let row: String = (0..40).map(|x| buf[(x, 1)].symbol().to_string()).collect();
/// assert!(row.contains("ram"));
/// ```
pub struct StripPanel<'a> {
    title: &'a str,
    data: PanelData<'a>,
    theme: &'a Theme,
    charts: &'a [StripChart<'a>],
    targets: &'a [Option<&'a str>],
    marker: Marker,
    focused: bool,
    window: Option<TimeWindow>,
    step: StepWidth,
    axis: ChartAxis,
    value_labels: LabelAlign,
    time_labels: TimeLabels,
    time_label_place: TimeLabelPlace,
    clock: ClockZone<'a>,
    empty_chart: EmptyChart,
    label_width: Option<u16>,
}

impl<'a> StripPanel<'a> {
    /// Returns a panel that holds no chart, with the default settings.
    pub fn new(title: &'a str, data: PanelData<'a>, theme: &'a Theme) -> Self {
        Self {
            title,
            data,
            theme,
            charts: &[],
            targets: &[],
            marker: Marker::default(),
            focused: false,
            window: None,
            step: StepWidth::default(),
            axis: ChartAxis::default(),
            value_labels: LabelAlign::default(),
            time_labels: TimeLabels::default(),
            time_label_place: TimeLabelPlace::default(),
            clock: ClockZone::Utc,
            empty_chart: EmptyChart::default(),
            label_width: None,
        }
    }

    /// Sets the charts, from the top of the panel to the bottom.
    pub fn charts(mut self, charts: &'a [StripChart<'a>]) -> Self {
        self.charts = charts;
        self
    }

    /// Sets the name of the target of each frame.
    ///
    /// The list holds one entry for each frame, in the order of the frames. A
    /// frame with no entry, or with the entry `None`, belongs to no chart.
    pub fn targets(mut self, targets: &'a [Option<&'a str>]) -> Self {
        self.targets = targets;
        self
    }

    /// Sets the clock that writes each label of [`TimeLabels::Clock`] under
    /// the last chart. [`TimeSeriesPanel::clock`] states the rules.
    pub fn clock(mut self, clock: ClockZone<'a>) -> Self {
        self.clock = clock;
        self
    }

    /// Sets the glyph that every chart draws each point with.
    ///
    /// A chart that stacks its series draws with braille in place of a line
    /// marker, and each other chart keeps the line. Every chart then takes the
    /// grid of time of braille (ADR 0210 in `docs/contributor/adr`).
    pub fn marker(mut self, marker: Marker) -> Self {
        self.marker = marker;
        self
    }

    /// States whether a person has selected this panel. The border changes
    /// colour when a person selects a panel.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// States the window that every chart draws.
    /// [`TimeSeriesPanel::window`] states the rules.
    pub fn window(mut self, window: TimeWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// States the width of one step of the grid of time of every chart.
    /// [`TimeSeriesPanel::step`] states the rules.
    pub fn step(mut self, step: StepWidth) -> Self {
        self.step = step;
        self
    }

    /// States the form of the axes of every chart.
    /// [`TimeSeriesPanel::axis`] states the rules.
    pub fn axis(mut self, axis: ChartAxis) -> Self {
        self.axis = axis;
        self
    }

    /// States the side of the label column where the value labels of every
    /// chart stand. [`TimeSeriesPanel::value_labels`] states the rules.
    pub fn value_labels(mut self, align: LabelAlign) -> Self {
        self.value_labels = align;
        self
    }

    /// Sets the kind of label that the axis of time draws.
    /// [`TimeSeriesPanel::time_labels`] states the rules.
    pub fn time_labels(mut self, labels: TimeLabels) -> Self {
        self.time_labels = labels;
        self
    }

    /// States the place of the labels of the axis of time under the last
    /// chart. [`TimeSeriesPanel::time_label_place`] states the rules.
    pub fn time_label_place(mut self, place: TimeLabelPlace) -> Self {
        self.time_label_place = place;
        self
    }

    /// States what the panel does with a chart that holds no series.
    ///
    /// [`EmptyChart::Stays`] keeps the rows of the chart, and the chart writes
    /// `no data` in its plot. [`EmptyChart::Leaves`] gives the rows of the
    /// chart to the other charts. A panel in which no chart holds a series
    /// writes `no data` in both cases.
    pub fn empty_chart(mut self, empty: EmptyChart) -> Self {
        self.empty_chart = empty;
        self
    }

    /// States the width of the label column of every chart.
    ///
    /// A panel that states no width takes the widest planned width of the
    /// charts that it draws. A panel that states a width gives it to each
    /// chart, in place of the width that the chart plans. A chart that writes
    /// its time labels below the line still adds the room of its first time
    /// label. A dashboard states the width with the field `label_width`, and a
    /// caller that draws a stack of panels states a wider width here.
    /// [`TimeSeriesPanel::label_width`] states each rule. ADR 0161 in
    /// `docs/contributor/adr` records them.
    pub fn label_width(mut self, width: u16) -> Self {
        self.label_width = Some(width);
        self
    }

    /// Returns the width that the labels of the charts need at the left edge,
    /// for a panel that fills `area`.
    ///
    /// The width is the widest measurement of the charts that the panel draws
    /// in `area`. A chart that does not fit gives the width nothing. The set
    /// of the charts that the panel draws depends on the height of the panel,
    /// and not on the values of the data.
    /// [`TimeSeriesPanel::measure_label_width_in`] measures each chart, and it
    /// reads the planned width of the chart. The method returns 0 for a panel
    /// that draws a message, and for the forms of the axes inside the plot.
    /// ADR 0161 in `docs/contributor/adr` records the rule.
    pub fn measure_label_width_in(&self, area: Rect) -> u16 {
        let block = panel_block(self.title, self.theme, self.focused, area.width);
        let inner = block.inner(area);
        let frames = self.frames_of_charts();
        let (charts, layout, _) = self.charts_on_one_grid(&frames, inner);
        layout.map_or(0, |layout| widest_in(&charts, layout.shown(), inner))
    }

    /// Returns the time series panel of each chart, in the order of the panel.
    /// The argument `whole_cells` states whether each chart moves by whole
    /// cells ([`TimeSeriesPanel::moves_by_cells_in`] states the rule).
    fn charts_of<'p>(
        &'p self,
        frames: &'p [Vec<Frame>],
        whole_cells: bool,
    ) -> Vec<TimeSeriesPanel<'p>> {
        self.charts
            .iter()
            .zip(frames)
            .map(|(chart, frames)| self.chart(chart, frames, whole_cells))
            .collect()
    }

    /// Returns the charts of the panel, the layout of the area `inner`, and
    /// the rule of the grid of time.
    ///
    /// The charts of a strip panel share one axis of time, so they share one
    /// grid of time. Suppose that one chart that the panel draws moves by
    /// whole cells. Then each chart that the panel draws moves by whole cells,
    /// and the third result is `true`. Each chart then puts one moment in one
    /// column of dots, and the charts move at the same moments. When no chart moves by
    /// whole cells, each chart moves by one column of dots. ADR 0170 in
    /// `docs/contributor/adr` records the rule.
    ///
    /// The layout is `None` when no chart holds a series.
    fn charts_on_one_grid<'p>(
        &'p self,
        frames: &'p [Vec<Frame>],
        inner: Rect,
    ) -> (Vec<TimeSeriesPanel<'p>>, Option<Layout>, bool) {
        let charts = self.charts_of(frames, false);
        let Some(layout) = self.layout(&charts, inner) else {
            return (charts, None, false);
        };
        let whole = chart_areas(&layout, inner)
            .iter()
            .zip(layout.shown())
            .any(|(area, &k)| charts[k].moves_by_cells_in(*area));
        if !whole {
            return (charts, Some(layout), false);
        }
        (self.charts_of(frames, true), Some(layout), true)
    }

    /// Returns the charts that the panel draws in the area `inner`, and the
    /// rows of each. The method returns `None` when no chart holds a series,
    /// because the panel then writes `no data`.
    fn layout(&self, charts: &[TimeSeriesPanel<'_>], inner: Rect) -> Option<Layout> {
        let holds: Vec<bool> = charts.iter().map(TimeSeriesPanel::holds_a_series).collect();
        if !holds.contains(&true) {
            return None;
        }
        // A chart with no series leaves when the panel states so. It then
        // counts in no note, because it does not wait for room.
        let present: Vec<usize> = (0..charts.len())
            .filter(|&k| holds[k] || self.empty_chart == EmptyChart::Stays)
            .collect();
        let weights: Vec<u16> = present.iter().map(|&k| self.charts[k].weight).collect();
        let rows = rows(inner.height, &weights, self.time_rows());
        Some(Layout { present, rows })
    }

    /// Returns the ends that each chart draws in this frame, in the order of
    /// the charts.
    ///
    /// The caller passes each item to [`StripChart::kept_ends`] in the next
    /// frame.
    ///
    /// [`TimeSeriesPanel::ends_to_keep`] gives the ends of each chart. A chart
    /// with no state gives `None`. ADR 0167 in `docs/contributor/adr` records
    /// the rules.
    pub fn ends_to_keep(&self) -> Vec<Option<KeptEnds>> {
        let frames = self.frames_of_charts();
        // The ends read the values of the plot alone. The grid of time of ADR
        // 0170 places the points, and it changes no value, so the charts need
        // no area here.
        self.charts
            .iter()
            .zip(&frames)
            .map(|(chart, frames)| self.chart(chart, frames, false).ends_to_keep())
            .collect()
    }

    /// Returns the frames of each chart, in the order of the targets of the
    /// chart.
    fn frames_of_charts(&self) -> Vec<Vec<Frame>> {
        let PanelData::Frames(frames) = self.data else {
            return vec![Vec::new(); self.charts.len()];
        };
        let target = |index: usize| self.targets.get(index).copied().flatten();
        self.charts
            .iter()
            .map(|chart| {
                chart
                    .targets
                    .iter()
                    .flat_map(|name| {
                        frames
                            .iter()
                            .enumerate()
                            .filter(move |(index, _)| target(*index) == Some(*name))
                            .map(|(_, frame)| frame.clone())
                    })
                    .collect()
            })
            .collect()
    }

    /// Returns the marker whose columns of dots make the grid of time of every
    /// chart.
    ///
    /// The charts share one grid of time (ADR 0170 in `docs/contributor/adr`).
    /// A chart that stacks its series draws with braille in place of a line
    /// marker. A cell of braille holds more columns of dots than a cell of
    /// a line. One such chart therefore gives every chart the grid of braille
    /// (ADR 0210). The rule reads the fields of the charts, and not the charts
    /// that fit, so the runtime can follow the same rule
    /// ([`thunderbox_core::Panel::draws_a_stack`]).
    fn grid_marker(&self) -> Marker {
        self.marker
            .for_chart(self.charts.iter().any(|chart| chart.stack_series))
    }

    /// Returns the time series panel that draws one chart, with no border,
    /// no legend, and an axis of time.
    fn chart<'p>(
        &'p self,
        chart: &'p StripChart<'p>,
        frames: &'p [Frame],
        whole_cells: bool,
    ) -> TimeSeriesPanel<'p> {
        let panel = TimeSeriesPanel::new(chart.title, PanelData::Frames(frames), self.theme)
            .border(false)
            .show_legend(false)
            .axes_with_no_series(true)
            .marker(self.marker)
            .grid_marker(self.grid_marker())
            .options(chart.options)
            .stack_series(chart.stack_series)
            .diverging(chart.diverging)
            .max_percentile(chart.max_percentile)
            .kept_ends(chart.kept)
            .axis(self.axis)
            .value_labels(self.value_labels)
            .time_labels(self.time_labels)
            .time_label_place(self.time_label_place)
            .clock(self.clock)
            .step(self.step)
            .whole_cells(whole_cells);
        // A width that the panel states replaces the width that each chart
        // plans (ADR 0161 in docs/contributor/adr).
        let panel = match self.label_width {
            Some(width) => panel.label_width(width),
            None => panel,
        };
        match self.window {
            Some(window) => panel.window(window),
            None => panel,
        }
    }

    /// Returns the count of the rows of the axis of time under the last
    /// chart: 2 rows for labels below the line, 1 row for labels in the line,
    /// and 0 rows when the panel draws no axis of time. The axis inside the
    /// plot takes 0 rows too, because the last chart writes it over a row of
    /// its own plot (ADR 0168 in `docs/contributor/adr`).
    fn time_rows(&self) -> u16 {
        match self.time_label_place {
            TimeLabelPlace::Below => 2,
            TimeLabelPlace::InTheLine => 1,
            TimeLabelPlace::Hidden | TimeLabelPlace::Inside => 0,
        }
    }
}

/// The charts that a strip panel draws in one area.
struct Layout {
    /// The index of each chart that keeps its rows, in the order of the panel.
    /// The panel draws the first of them, as many as `rows` holds.
    present: Vec<usize>,
    /// The rows of each chart that the panel draws, and of the axis of time.
    rows: Rows,
}

impl Layout {
    /// Returns the index of each chart that the panel draws.
    fn shown(&self) -> &[usize] {
        &self.present[..self.rows.plots.len()]
    }
}

/// Returns the area of each chart that the panel draws, in the order of the
/// panel.
///
/// The argument `inner` holds the area inside the border. Each chart takes one
/// header row, and then the rows of its plot. The last chart also takes the
/// rows of the axis of time. The area of a chart with no plot is empty.
fn chart_areas(layout: &Layout, inner: Rect) -> Vec<Rect> {
    let shown = layout.rows.plots.len();
    let mut y = inner.y;
    layout
        .rows
        .plots
        .iter()
        .enumerate()
        .map(|(place, &plot)| {
            let height = plot
                + if place + 1 == shown {
                    layout.rows.time
                } else {
                    0
                };
            let area = Rect::new(inner.x, y + 1, inner.width, height);
            y += 1 + height;
            area
        })
        .collect()
}

/// Returns the widest measurement of the label column of the charts `shown`.
///
/// Every chart measures in the same area, so a round step names the same
/// first moment in each of them. A chart that the panel does not draw gives
/// no width. No empty cell then stands at the left of the widest label that
/// the panel draws (ADR 0161 in `docs/contributor/adr`).
fn widest_in(charts: &[TimeSeriesPanel<'_>], shown: &[usize], inner: Rect) -> u16 {
    shown
        .iter()
        .map(|&k| charts[k].measure_label_width_in(inner))
        .max()
        .unwrap_or(0)
}

/// The rows that a strip panel gives to the charts that it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rows {
    /// The rows of the plot of each chart that the panel shows, from the top.
    /// Each chart also takes one header row above its plot.
    pub(crate) plots: Vec<u16>,
    /// The rows of the axis of time under the last chart.
    pub(crate) time: u16,
}

/// Returns the rows of each chart that a strip panel shows.
///
/// The argument `height` holds the rows inside the border. The list `weights`
/// holds the weight of each chart that the panel can show, in the order of
/// the panel. The argument `time` holds the rows of the axis of time.
///
/// The rules:
///
/// - Each chart needs 2 rows: its header row and 1 row of plot. The panel
///   shows the first charts, as many as fit with the axis of time.
/// - When one chart and the axis of time do not fit, the axis of time leaves
///   first.
/// - When one chart does not fit alone, the 1 row holds the header row of the
///   first chart, and no plot.
/// - The rows that remain go to the charts in the ratio of their weights. Each
///   chart takes the whole part of its share. Each row that is left then goes
///   to the chart with the largest remainder, and the first of two equal
///   remainders.
pub(crate) fn rows(height: u16, weights: &[u16], time: u16) -> Rows {
    let none = Rows {
        plots: Vec::new(),
        time: 0,
    };
    if weights.is_empty() || height == 0 {
        return none;
    }
    let fit = |time: u16| usize::from(height.saturating_sub(time) / 2).min(weights.len());
    let time = if height >= time + 2 { time } else { 0 };
    let shown = fit(time);
    // The header of the first chart names the chart and the newest value of
    // each series. One row then holds more facts than one row of plot.
    if shown == 0 {
        return Rows {
            plots: vec![0],
            time: 0,
        };
    }
    let spare = height - time - 2 * shown as u16;
    let extra = share(&weights[..shown], spare);
    Rows {
        plots: extra.into_iter().map(|rows| rows + 1).collect(),
        time,
    }
}

/// Returns the share of `rows` that each weight takes, by the largest
/// remainder.
fn share(weights: &[u16], rows: u16) -> Vec<u16> {
    let total: u32 = weights
        .iter()
        .map(|weight| u32::from((*weight).max(1)))
        .sum();
    let rows32 = u32::from(rows);
    let mut parts: Vec<(u16, u32)> = weights
        .iter()
        .map(|weight| {
            let product = rows32 * u32::from((*weight).max(1));
            ((product / total) as u16, product % total)
        })
        .collect();
    let given: u32 = parts.iter().map(|(part, _)| u32::from(*part)).sum();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    // The sort keeps the order of two equal remainders, so the first chart
    // takes the row.
    order.sort_by(|a, b| parts[*b].1.cmp(&parts[*a].1));
    for index in order.into_iter().take((rows32 - given) as usize) {
        parts[index].0 += 1;
    }
    parts.into_iter().map(|(part, _)| part).collect()
}

/// Returns the first column of the plot of each chart, and the column of the
/// line of the value axis.
///
/// The argument `inner` holds the area inside the border. The argument
/// `width` holds the width of the label column of every chart. ratatui gives no more
/// than a third of the area to the labels. It draws the line of the axis only
/// when a column of the plot stays to its right. A form with the axis inside
/// the plot has no label column and no line.
pub(crate) fn columns(inner: Rect, width: u16, axis: ChartAxis) -> (u16, Option<u16>) {
    if axis != ChartAxis::Full {
        return (inner.x, None);
    }
    let labels = width.min(inner.width / 3);
    if labels + 1 < inner.width {
        (inner.x + labels + 1, Some(inner.x + labels))
    } else {
        (inner.x + labels, None)
    }
}

/// Returns the text of a header row that fits `width` cells.
///
/// The function returns the first of these forms that fits:
///
/// 1. The full form holds the title, and for each series a mark in the colour
///    of the series, its name, and its value: `ram ■cache 9.1Gi ■apps 20.3Gi`.
/// 2. The form of names drops the values: `ram ■cache ■apps`.
/// 3. The form of the total holds the title, the total, and the top of the
///    axis: `ram 29.4Gi of 64Gi`. A chart with no top skips this form.
/// 4. The form of the total alone drops the top: `ram 29.4Gi`.
/// 5. The title alone: `ram`.
///
/// A header never draws the marks with no names, because colours with no
/// names tell a reader nothing. A title that does not fit alone takes the
/// cut of [`clip`]. A chart with no total skips the forms 3 and 4.
///
/// Each value of `entries` holds the width that the chart plans for its
/// values, and so does the total of `total`. The top holds the width of its
/// own text. The width of each form therefore does not change with the data.
/// A header of one width takes the same form at each refresh (ADR 0166 in
/// `docs/contributor/adr`).
pub(crate) fn header(
    title: &str,
    entries: &[LegendEntry],
    total: Option<&LegendTotal>,
    width: usize,
    theme: &Theme,
) -> Line<'static> {
    let text = |content: String| Span::styled(content, theme.text);
    let lead = |spans: &mut Vec<Span<'static>>| {
        if !title.is_empty() {
            spans.push(Span::styled(title.to_string(), theme.title));
        }
    };
    let gap = |spans: &mut Vec<Span<'static>>| {
        if !spans.is_empty() {
            spans.push(text(" ".into()));
        }
    };
    // The legend in the top border of a time series panel writes the same
    // entries (ADR 0159 in docs/contributor/adr).
    let with_entries = |form: Form| {
        let mut spans = Vec::new();
        lead(&mut spans);
        if !entries.is_empty() {
            gap(&mut spans);
            spans.extend(entry_spans(entries, form, theme));
        }
        spans
    };
    let with_total = |top: bool| {
        let total = total?;
        let mut spans = Vec::new();
        lead(&mut spans);
        gap(&mut spans);
        match (&total.top, top) {
            (Some(top), true) => spans.push(text(format!("{} of {top}", total.sum))),
            (None, true) => return None,
            (_, false) => spans.push(text(total.sum.clone())),
        }
        Some(spans)
    };
    let mut alone = Vec::new();
    lead(&mut alone);
    let named = forms(entries).into_iter().map(with_entries);
    let totals = [with_total(true), with_total(false)].into_iter().flatten();
    for spans in named.chain(totals).chain([alone]) {
        let line = Line::from(spans);
        if line.width() <= width {
            return line;
        }
    }
    Line::from(Span::styled(clip(title, width), theme.title))
}

impl Widget for StripPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &StripPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The panel draws inside the buffer only. ADR 0070 in docs/contributor/adr
        // states this rule for each panel.
        let area = area.intersection(buf.area);
        if !draws_a_panel(area.as_size()) {
            return;
        }
        let block = panel_block(self.title, self.theme, self.focused, area.width);
        if let Err((message, style)) = frames_or_message(self.data, self.theme) {
            return render_message(block, message, style, area, buf);
        }
        let frames = self.frames_of_charts();
        let inner = block.inner(area);
        let (charts, layout, whole_cells) = self.charts_on_one_grid(&frames, inner);
        let Some(layout) = layout else {
            return render_message(block, NO_DATA, self.theme.muted, area, buf);
        };
        // The panel takes the widest planned width of the charts that it
        // draws. A width that the panel states reaches each chart through
        // `StripPanel::chart`. Each chart still adds the room of its first
        // time label below the line (ADR 0161 in docs/contributor/adr).
        let width = widest_in(&charts, layout.shown(), inner);
        let areas = chart_areas(&layout, inner);
        let Layout { present, rows } = layout;
        let shown = rows.plots.len();
        // The note sits at the right of the bottom border, as a bottom title.
        // It leaves the two corners of the border as they are.
        let hidden = present.len() - shown;
        let note = dropped_text(
            hidden,
            usize::from(area.width.saturating_sub(2)),
            Counted::Chart,
        );
        let block = if hidden > 0 && !note.is_empty() {
            block.title_bottom(Line::from(Span::styled(note, self.theme.muted)).right_aligned())
        } else {
            block
        };
        block.render(area, buf);
        let (start, line) = columns(inner, width, self.axis);
        for (place, (&k, &chart)) in present.iter().zip(&areas).enumerate() {
            let last = place + 1 == shown;
            // The header row stands above the area of the chart.
            self.draw_header(
                &charts[k],
                self.charts[k].title,
                chart.y - 1,
                inner,
                (start, line),
                buf,
            );
            if chart.height == 0 {
                continue;
            }
            // The panel builds the chart again, because the builder takes the
            // value. The chart borrows its frames, and it copies nothing.
            // The axis inside the plot takes no row, so the last chart draws
            // it whenever that chart shows.
            let inside = self.time_label_place == TimeLabelPlace::Inside;
            self.chart(&self.charts[k], &frames[k], whole_cells)
                .label_width(width)
                .time_axis(last && (rows.time > 0 || inside))
                .render(chart, buf);
        }
    }
}

impl StripPanel<'_> {
    /// Draws the header row of one chart.
    ///
    /// The label column of the row stays blank, and the line of the value
    /// axis runs through it. The text starts at the first column of the plot.
    /// The argument `columns` holds that column and the column of the line.
    fn draw_header(
        &self,
        chart: &TimeSeriesPanel<'_>,
        title: &str,
        y: u16,
        inner: Rect,
        (start, line): (u16, Option<u16>),
        buf: &mut Buffer,
    ) {
        for x in inner.left()..inner.right() {
            buf[(x, y)].reset();
        }
        if let Some(x) = line {
            buf[(x, y)]
                .set_symbol(line::VERTICAL)
                .set_style(self.theme.axis);
        }
        let width = inner.right().saturating_sub(start);
        let text = header(
            title,
            &chart.legend_entries(),
            chart.legend_total().as_ref(),
            usize::from(width),
            self.theme,
        );
        text.render(Rect::new(start, y, width, 1), buf);
    }
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
