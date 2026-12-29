//! The panel that draws values against time.

use std::collections::BTreeMap;
use std::ops::Range;

use ratatui_core::buffer::{Buffer, Cell};
use ratatui_core::layout::{Alignment, Constraint, Rect};
use ratatui_core::style::{Color, Style};
use ratatui_core::symbols::{half_block, line};
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use ratatui_widgets::block::Block;
use ratatui_widgets::borders::Borders;
use ratatui_widgets::chart::{Axis, Chart, Dataset, GraphType, LegendPosition};
use thunderbox_core::{
    AxisGradient, ChartAxis, ChartLegend, FieldConfig, Frame, Gradient, GradientColor, LabelAlign,
    StepWidth, TimeLabelPlace, TimeWindow, Timestamp,
};

use crate::axis::{
    PercentileRule, axis_ends, percentile, percentile_ends, percentile_top, round_up,
};
use crate::bands::{
    self, LOWER_HALF, Runs, UPPER_HALF, column_owners, dot_owners, dots_of, symbol_of,
};
use crate::cellvalue::{carry_values, values_of_cells};
use crate::diverging::{self, DotAxis, LOWER_BASE, UPPER_BASE};
use crate::legend::border_legend;
use crate::linemarker::{Level, draw_line, levels, line_set};
use crate::marker::MarkerDraw;
use crate::panel::{NO_DATA, frames_or_message, panel_block, render_message};
use crate::plan::{Known, fit_number, plan_number_width};
use crate::theme::terminal_color;
use crate::timecolumns::{TimeColumns, run_on_columns};
use crate::{
    ClockZone, MISSING, Marker, NumberFormat, PanelData, PanelOptions, Theme, draws_a_panel,
    format_from_now,
};

/// The text that a panel writes at each label of its axis of time.
///
/// A window that follows the clock names a new moment on each refresh. A
/// window that stands still names the same moments for ever. The two kinds of
/// window therefore need two kinds of label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TimeLabels {
    /// Each label states the distance from the present moment to its place on
    /// the axis, as `-5m` or `now`.
    #[default]
    FromNow,
    /// Each label states the time of its place on the axis. The clock is the
    /// clock of [`TimeSeriesPanel::clock`], and its default is Coordinated
    /// Universal Time. The text is `HH:MM:SS` for an axis that is narrower than
    /// one day, and `MM-DD HH:MM` for a wider axis. The text does not change
    /// when the present moment changes.
    Clock,
}

/// A panel that draws one or more values against time.
///
/// The panel takes frames. It does not take a data source. A program that
/// already holds its own data can therefore draw this panel, and needs no part
/// of thunderbox that runs a query.
pub struct TimeSeriesPanel<'a> {
    title: &'a str,
    data: PanelData<'a>,
    theme: &'a Theme,
    marker: Marker,
    grid_marker: Option<Marker>,
    options: PanelOptions<'a>,
    focused: bool,
    filled: bool,
    legend: ChartLegend,
    window: Option<TimeWindow>,
    label_width: Option<u16>,
    whole_cells: bool,
    value_labels: LabelAlign,
    axis: ChartAxis,
    time_labels: TimeLabels,
    time_label_place: TimeLabelPlace,
    clock: ClockZone<'a>,
    gradient: Option<&'a Gradient>,
    diverging: bool,
    step: StepWidth,
    stack_series: bool,
    border: bool,
    time_axis: bool,
    axes_with_no_series: bool,
    max_percentile: Option<f64>,
    legend_decimals: Option<u8>,
    kept: Option<KeptEnds>,
}

/// The ends of the axis of values that a chart keeps from one frame to the
/// next.
///
/// A chart that states [`TimeSeriesPanel::max_percentile`] and that holds a
/// value of this type follows a rule with state. The end of its axis grows at
/// once when the percentile passes it, and it shrinks only when the
/// percentile falls below half of it. The chart then scales its axis again
/// rarely, and by small steps. [`TimeSeriesPanel::kept_ends`] states each
/// rule. ADR 0167 in `docs/contributor/adr` records the decision.
///
/// A program keeps one value of this type for each chart. It passes the
/// value to [`TimeSeriesPanel::kept_ends`] at each frame. It then keeps the
/// value that [`TimeSeriesPanel::ends_to_keep`] returns, for the next frame.
/// The default value holds no end, so the chart starts from the first rule.
/// A program passes the default value again after it changes the time range
/// or a variable.
///
/// # Examples
///
/// ```
/// # use thunderbox_core::{Field, Frame};
/// # use thunderbox_widgets::{KeptEnds, PanelData, Theme, TimeSeriesPanel};
/// # let theme = Theme::default();
/// let mut kept = KeptEnds::default();
/// // The percentile 90 of each frame is `level`, and the spike is 900.
/// for level in [50.0, 40.0] {
///     let frames = vec![Frame::new(vec![
///         Field::time("time", (0..20).map(|s| s * 1000).collect()),
///         Field::f64("rx", (0..20).map(|s| Some(if s == 9 { 900.0 } else { level })).collect()),
///     ])];
///     let panel = TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
///         .max_percentile(Some(90.0))
///         .kept_ends(Some(kept));
///     kept = panel.ends_to_keep().expect("A chart with state returns its ends.");
/// }
/// // The first frame put the end at 1.2 times 50. The percentile 40 lies
/// // between half the end and the end, so the second frame kept it.
/// assert_eq!(kept.upper(), Some(60.0));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KeptEnds {
    /// The end of the axis, or of the side above the zero line of a diverging
    /// chart. `None` states that the chart holds no end yet.
    pub(crate) upper: Option<f64>,
    /// The end of the side below the zero line of a diverging chart. `None`
    /// states that the side holds no end yet.
    pub(crate) lower: Option<f64>,
}

impl KeptEnds {
    /// Returns the end of the axis, or of the side above the zero line of a
    /// diverging chart. The value is `None` while the chart holds no end.
    pub fn upper(&self) -> Option<f64> {
        self.upper
    }

    /// Returns the end of the side below the zero line of a diverging chart.
    /// The value is `None` while that side holds no end.
    pub fn lower(&self) -> Option<f64> {
        self.lower
    }
}

/// The name, the shorter names, the colour, and the newest value of one
/// series of a chart.
///
/// A strip panel writes these in the header row of each chart, in place of
/// the legend of the chart (ADR 0149 in `docs/contributor/adr`). The legend in
/// the top border of a time series panel writes them too (ADR 0159).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LegendEntry {
    /// The name of the series, as the legend of the chart writes it.
    pub(crate) name: String,
    /// The shorter forms of the name, from the longest to the shortest. The
    /// list comes from [`thunderbox_core::FieldConfig::short_names`].
    pub(crate) shorter: Vec<String>,
    /// The colour of the series.
    pub(crate) color: Color,
    /// The text of the newest value of the series, in the format of the axis
    /// of values of the chart. The text holds the planned width of the values
    /// of the chart, with spaces at its left
    /// ([`TimeSeriesPanel::value_width`]). A series with no number holds that
    /// width in spaces.
    pub(crate) value: String,
}

impl LegendEntry {
    /// Returns the name of the entry at the level `level`.
    ///
    /// Level 0 is the name. Level `k` is the shorter name `k`, counted from 1.
    /// An entry whose list holds fewer shorter names keeps its shortest name
    /// (ADR 0165 in `docs/contributor/adr`).
    pub(crate) fn name_at(&self, level: usize) -> &str {
        match level.checked_sub(1) {
            None => &self.name,
            Some(index) => self
                .shorter
                .get(index)
                .or(self.shorter.last())
                .unwrap_or(&self.name),
        }
    }
}

/// The total of a chart and the top of its axis of values, as text.
///
/// A strip panel writes these in the header row of a chart that drops the
/// names of its series (ADR 0154 in `docs/contributor/adr`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LegendTotal {
    /// The text of the total, in the format of the axis of values. The text
    /// holds the planned width of the values of the chart, with spaces at its
    /// left ([`TimeSeriesPanel::value_width`]).
    pub(crate) sum: String,
    /// The text of the top of the axis, or `None` when no limit states it.
    pub(crate) top: Option<String>,
}

impl<'a> TimeSeriesPanel<'a> {
    /// Returns a panel that uses the default settings.
    pub fn new(title: &'a str, data: PanelData<'a>, theme: &'a Theme) -> Self {
        Self {
            title,
            data,
            theme,
            marker: Marker::default(),
            grid_marker: None,
            options: PanelOptions::default(),
            focused: false,
            filled: true,
            legend: ChartLegend::Box,
            window: None,
            label_width: None,
            whole_cells: false,
            value_labels: LabelAlign::default(),
            axis: ChartAxis::default(),
            time_labels: TimeLabels::default(),
            time_label_place: TimeLabelPlace::default(),
            clock: ClockZone::Utc,
            gradient: None,
            diverging: false,
            step: StepWidth::default(),
            stack_series: false,
            border: true,
            time_axis: true,
            axes_with_no_series: false,
            max_percentile: None,
            legend_decimals: None,
            kept: None,
        }
    }

    /// States whether a chart with no series draws its axes.
    ///
    /// The default is `false`. The panel then writes `no data` in the middle
    /// of its area, as each other panel does. A chart that states `true`
    /// draws its axes and writes `no data` in the middle of its plot. The
    /// value labels are blank, and the time labels name the window. The chart
    /// needs a window for that ([`TimeSeriesPanel::window`]), and a chart with
    /// no window writes `no data` as before. A strip panel keeps the line of
    /// the value axis of such a chart in its column (ADR 0149 in
    /// `docs/contributor/adr`).
    pub(crate) fn axes_with_no_series(mut self, axes: bool) -> Self {
        self.axes_with_no_series = axes;
        self
    }

    /// Returns `true` when the data holds a series with a value.
    pub(crate) fn holds_a_series(&self) -> bool {
        matches!(self.data, PanelData::Frames(frames) if collect(frames).is_some())
    }

    /// Returns the name, the shorter names, the colour, and the newest value
    /// of each series.
    ///
    /// The order is the order of the legend: the order of the series, or the
    /// top band first for a stacked chart (ADR 0140 in
    /// `docs/contributor/adr`). Each value takes the format of the labels of
    /// the axis of values. The newest value is the value of the latest moment
    /// of the series.
    ///
    /// Each value takes the width of [`TimeSeriesPanel::value_width`], and
    /// [`fit_number`] writes it in that width. The width of each entry
    /// therefore does not change with the data (ADR 0166 in
    /// `docs/contributor/adr`).
    pub(crate) fn legend_entries(&self) -> Vec<LegendEntry> {
        let PanelData::Frames(frames) = self.data else {
            return Vec::new();
        };
        let Some(plot) = collect(frames) else {
            return Vec::new();
        };
        let format = self.legend_format(&plot.config);
        let width = self.value_width(&plot);
        let entries = plot
            .series
            .iter()
            .enumerate()
            .map(|(i, series)| LegendEntry {
                name: series.name.clone(),
                shorter: series.shorter.clone(),
                color: self.theme.series_color(i),
                value: fit_number(
                    &newest(series)
                        .map(|value| format.text(value))
                        .unwrap_or_default(),
                    width,
                ),
            });
        if self.stacks(&plot) {
            entries.rev().collect()
        } else {
            entries.collect()
        }
    }

    /// Returns the entries of the legend in the top border of the panel.
    ///
    /// The entries are the entries of [`TimeSeriesPanel::legend_entries`],
    /// with two rules more (ADR 0159 in `docs/contributor/adr`):
    ///
    /// - A diverging chart lists each series above the zero line first, and
    ///   then each series below it. Each side keeps the order of its series.
    ///   The legend then reads in the order of the plot, from the top down.
    /// - A chart that colours its one series with a gradient draws no cell in
    ///   the colour of the series. Its mark takes the colour of the gradient
    ///   at the newest value.
    fn border_entries(&self) -> Vec<LegendEntry> {
        let Some((plot, _)) = self.plot() else {
            return Vec::new();
        };
        let mut entries = self.legend_entries();
        if self.diverges(&plot) {
            let (above, below): (Vec<_>, Vec<_>) = entries
                .into_iter()
                .zip(&plot.series)
                .partition(|(_, series)| !series.below);
            return above
                .into_iter()
                .chain(below)
                .map(|(entry, _)| entry)
                .collect();
        }
        if let (Some(gradient), [series]) = (self.gradient_of(&plot), plot.series.as_slice())
            && let Some(value) = newest(series)
        {
            for entry in &mut entries {
                entry.color = terminal_color(gradient.color_at(value));
            }
        }
        entries
    }

    /// Returns the total of the chart and the top of its axis of values, or
    /// `None` when the chart holds no total.
    ///
    /// The total follows these rules (ADR 0154 in `docs/contributor/adr`):
    ///
    /// - A stacked chart adds the newest value of each series. That sum is
    ///   the top edge of the stack. A series with a hole in its newest column
    ///   adds its newest value that exists, as its entry in the header does.
    ///   A value below 0 adds 0, as the stack does.
    /// - A chart that does not stack takes the newest value of its first
    ///   series. A diverging chart takes the first series above the zero line,
    ///   and it holds no total when no series stands above that line.
    ///
    /// The top is the `max` of the panel or of the chart. A chart with no such
    /// limit takes the `max` that the columns declare. A diverging chart reads
    /// the columns above the zero line only. The top of a chart with no limit
    /// of either kind is `None`. The round end of the data is not a fact of
    /// the machine. The total and the top take the format of the axis
    /// of values.
    ///
    /// The total takes the width of [`TimeSeriesPanel::value_width`], as each
    /// value of [`TimeSeriesPanel::legend_entries`] does. The top is one
    /// number that a limit states, so it takes the width of its own text
    /// ([`Known::Numbers`]). Neither width changes with the data (ADR 0166 in
    /// `docs/contributor/adr`).
    pub(crate) fn legend_total(&self) -> Option<LegendTotal> {
        let PanelData::Frames(frames) = self.data else {
            return None;
        };
        let plot = collect(frames)?;
        let format = self.legend_format(&plot.config);
        let diverges = self.diverges(&plot);
        let sum = if self.stacks(&plot) {
            plot.series
                .iter()
                .filter_map(newest)
                .map(|value| value.max(0.0))
                .sum()
        } else {
            newest(plot.series.iter().find(|series| !series.below)?)?
        };
        let declared = if diverges {
            plot.series
                .iter()
                .filter(|series| !series.below)
                .filter_map(|series| series.declared_max)
                .reduce(f64::max)
        } else {
            plot.declared_y[1]
        };
        let (_, stated) = self.options.limits_of_panel(&plot.config);
        let top = stated
            .or(declared)
            .filter(|value| value.is_finite())
            .map(|value| {
                let width = plan_number_width(&format, Known::Numbers(&[value]));
                fit_number(&format.text(value), width)
            });
        Some(LegendTotal {
            sum: fit_number(&format.text(sum), self.value_width(&plot)),
            top,
        })
    }

    /// Returns the format that writes the values of the legend.
    ///
    /// The format is the format of the axis of values, with the one change
    /// that [`TimeSeriesPanel::legend_decimals`] states. The method serves
    /// each value of the legend, and the planned width of each value, so
    /// that the two always agree.
    fn legend_format<'b>(&'b self, config: &'b FieldConfig) -> NumberFormat<'b> {
        let mut format = self.options.format_for(config);
        if self.legend_decimals.is_some() {
            format.decimals = self.legend_decimals;
        }
        format
    }

    /// Returns the planned width in cells of each value of the legend and of
    /// the header of a strip chart.
    ///
    /// The legend stands in the top border of the panel. The chart plans the
    /// width before the data arrives.
    ///
    /// The first rule of this list that applies gives the width:
    ///
    /// 1. The widest text that the format writes for any value of the range
    ///    of [`TimeSeriesPanel::known_values`] ([`Known::Range`]).
    /// 2. The widest text that the format of the unit can write
    ///    ([`Known::Format`]).
    ///
    /// No field of the file states this width. The field `label_width` states
    /// the width of the label column. A strip panel and a stack give each chart
    /// one such width, so that the plots start at one cell. A value of a
    /// range can need more cells than the three labels of the axis: `15.9Gi`
    /// takes 6 cells, and `16Gi` takes 4. ADR 0166 in `docs/contributor/adr`
    /// records the rule.
    fn value_width(&self, plot: &Plot) -> u16 {
        let format = self.legend_format(&plot.config);
        match self.known_values(plot) {
            Some((low, high)) => plan_number_width(&format, Known::Range(low, high)),
            None => plan_number_width(&format, Known::Format),
        }
    }

    /// Returns the two ends of the range of the values of the series, when
    /// both ends are known before the data arrives. The method returns `None`
    /// when an end follows the data.
    ///
    /// The method reads the fields of the panel and the limits that the
    /// columns declare. It reads no value of the data. ADR 0166 in
    /// `docs/contributor/adr` states the rules:
    ///
    /// - A chart that does not diverge takes the facts of
    ///   [`TimeSeriesPanel::known_labels`]. The top is the stated `max`, or
    ///   else the largest value that a column declares. The bottom is the
    ///   stated `min`, or else a declared smallest value of 0, or else 0 for
    ///   a stacked chart. The top must lie above the bottom.
    /// - A diverging chart starts each side at 0. Each side that holds a
    ///   series needs its end: the stated `max`, or else the largest value that
    ///   the series of that side declare. The range runs from 0 to the larger
    ///   end.
    /// - A top that follows a percentile ([`TimeSeriesPanel::max_percentile`])
    ///   does not matter here. The percentile moves the top of the axis, and
    ///   the values still lie between the limits that the columns declare.
    fn known_values(&self, plot: &Plot) -> Option<(f64, f64)> {
        let (min, max) = self.options.limits_of_panel(&plot.config);
        let max = max.filter(|value| value.is_finite());
        if self.diverges(plot) {
            let stated = max.filter(|value| *value > 0.0);
            let end = |below: bool| -> Option<f64> {
                let mut side = plot.series.iter().filter(|s| s.below == below).peekable();
                if side.peek().is_none() {
                    return Some(0.0);
                }
                stated.or_else(|| side.filter_map(|s| s.declared_max).reduce(f64::max))
            };
            let top = end(false)?.max(end(true)?);
            return (top > 0.0).then_some((0.0, top));
        }
        let top = max.or(plot.declared_y[1])?;
        let bottom = min
            .filter(|value| value.is_finite())
            .or_else(|| plot.declared_y[0].filter(|low| *low == 0.0))
            .or_else(|| self.stack_series.then_some(0.0))?;
        (top > bottom).then_some((bottom, top))
    }

    /// Returns the points to draw and the present moment, or the empty plot
    /// of a chart that draws its axes with no series
    /// ([`TimeSeriesPanel::axes_with_no_series`]).
    fn plot_or_axes(&self) -> Option<(Plot, f64)> {
        self.plot().or_else(|| {
            let window = self.window.filter(|window| window.to > window.from)?;
            let drawn = self.axes_with_no_series && matches!(self.data, PanelData::Frames(_));
            drawn.then(|| {
                let plot = Plot {
                    series: Vec::new(),
                    x_bounds: [window.from as f64, window.to as f64],
                    label_bounds: None,
                    y_bounds: [0.0, 1.0],
                    data_y: [0.0, 1.0],
                    declared_y: [None, None],
                    config: FieldConfig::default(),
                    diverged: false,
                    stacked: false,
                };
                (plot, window.now as f64)
            })
        })
    }

    /// States whether the chart stacks its series.
    ///
    /// A stacked chart draws each series on top of the sum of the series
    /// before it. The first series lies at the bottom, and the upper edge of
    /// the last series is the sum of all series. The band of a series is the
    /// part of the plot between the upper edge of the series below it and its
    /// own upper edge. The band takes the colour of its series. The legend lists
    /// the series from the top band down. ADR 0140 in `docs/contributor/adr`
    /// states each rule:
    ///
    /// - The chart adds the series at each moment where one series holds a
    ///   point. A series with no point at that moment adds the value of its
    ///   own line there.
    /// - A hole of a series is a hole of its band and of each band above it.
    /// - A value below 0 adds nothing.
    /// - The axis of values starts at 0, and it covers the largest sum.
    /// - A cell takes the colour of the band that owns the most of its dots.
    ///   A cell of half blocks shows the band of each half.
    /// - A stacked chart is a filled chart, so [`TimeSeriesPanel::filled`]
    ///   changes nothing.
    /// - A stacked chart draws with braille in place of a line marker. The edges
    ///   of two bands can share one row of a line. [`Marker::for_chart`] holds
    ///   the rule (ADR 0210).
    /// - A stacked chart draws no gradient. A diverging chart does not stack.
    ///
    /// The default is `false`.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::{Field, Frame};
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let theme = Theme::default();
    /// let frames = vec![Frame::new(vec![
    ///     Field::time("time", vec![0, 1000]),
    ///     Field::f64("user", vec![Some(30.0), Some(40.0)]),
    ///     Field::f64("system", vec![Some(10.0), Some(5.0)]),
    /// ])];
    /// let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&frames), &theme)
    ///     .stack_series(true);
    /// ```
    pub fn stack_series(mut self, stack: bool) -> Self {
        self.stack_series = stack;
        self
    }

    /// States whether the chart is a diverging chart.
    ///
    /// A diverging chart holds a zero line in the middle of its plot. A
    /// series whose column states [`FieldConfig::below`] grows down from that
    /// line, and each other series grows up from it. The chart mirrors the
    /// series, and it reads each number as the data source gave it. Each side
    /// has a scale of its own, and the field `max` of the [`PanelOptions`]
    /// gives both sides one end. A label of the axis of values names the end
    /// of each side and the zero line, with no minus sign. ADR 0111 in
    /// `docs/contributor/adr` states each rule.
    ///
    /// The default is `false`. A chart also diverges when one of its series
    /// states [`FieldConfig::below`]. A caller needs this method only to keep
    /// the zero line in its place while no such series holds a value. A
    /// diverging chart draws no gradient.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::{Field, FieldConfig, Frame};
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let theme = Theme::default();
    /// let upload = Field::f64("tx", vec![Some(2.0), Some(3.0)]).with_config(FieldConfig {
    ///     below: Some(true),
    ///     ..FieldConfig::default()
    /// });
    /// let frames = vec![Frame::new(vec![
    ///     Field::time("time", vec![0, 1000]),
    ///     Field::f64("rx", vec![Some(5.0), Some(8.0)]),
    ///     upload,
    /// ])];
    /// let panel = TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
    ///     .diverging(true);
    /// ```
    pub fn diverging(mut self, diverging: bool) -> Self {
        self.diverging = diverging;
        self
    }

    /// States the percentile of the values that sets the top of the axis of
    /// values.
    ///
    /// A percentile is the value below which that percent of the values lie.
    /// The value `Some(90.0)` puts the top of the axis at the round number
    /// above the 90th percentile of the values in the window. One spike then
    /// does not push every other value into the bottom row. A chart with no
    /// percentile takes the round number above the largest value. ADR 0157 in
    /// `docs/contributor/adr` states each rule:
    ///
    /// - The values are the values of each series inside the window of
    ///   [`TimeSeriesPanel::window`], or each value for a chart with no
    ///   window. A hole is no value.
    /// - A diverging chart takes the percentile of each side by itself. A
    ///   stacked chart takes the percentile of the sum of the stack at each
    ///   moment.
    /// - The percentile lies at rank `percent / 100 * (n - 1)` of the sorted
    ///   values, on the straight line between two ranks.
    /// - The field has no effect on too few values: the count of the values
    ///   times `(100 - percent) / 100` must be 1 or more. The percentile 90
    ///   needs 10 values.
    /// - The top is the round number above the percentile (ADR 0113). The
    ///   chart keeps the top of a chart with no percentile when that top is
    ///   lower, so the percentile never raises the top. A largest value that
    ///   a column declares can therefore hold. The bottom keeps its rule.
    /// - A chart with state ([`TimeSeriesPanel::kept_ends`]) takes another
    ///   top: 1.2 times the percentile, which grows at once and shrinks late
    ///   (ADR 0167). The other rules of this list hold.
    /// - A value above the top draws at the top of the plot. The top cell of
    ///   its column takes the colour [`Theme::clipped`], so a reader does not
    ///   take it for a value at the top. The numbers of the frames do not
    ///   change.
    ///
    /// The value `None` is the default, and it gives the axis of the largest
    /// value. The value 100 gives the same axis. A `max` of the
    /// [`PanelOptions`] wins over this value, and the chart then draws as it
    /// does with no percentile. The chart also ignores a value that is not
    /// more than 0, or that is more than 100.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::{Field, Frame};
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let theme = Theme::default();
    /// let frames = vec![Frame::new(vec![
    ///     Field::time("time", (0..20).map(|s| s * 1000).collect()),
    ///     Field::f64("rx", (0..20).map(|s| Some(if s == 9 { 900.0 } else { 8.0 })).collect()),
    /// ])];
    /// let panel = TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
    ///     .max_percentile(Some(90.0));
    /// ```
    pub fn max_percentile(mut self, percent: Option<f64>) -> Self {
        self.max_percentile = percent;
        self
    }

    /// States the ends of the axis that the chart kept from the frame before.
    ///
    /// A chart that states [`TimeSeriesPanel::max_percentile`] and a value
    /// `Some` follows these rules for the end `E` of its axis, with `P` as the
    /// percentile. A diverging chart applies them to each side by itself.
    /// ADR 0167 in `docs/contributor/adr` records the rules.
    ///
    /// 1. A side with no kept end takes `E = 1.2 * P`, rounded up to two
    ///    significant digits of the number that the label writes. A label
    ///    then reads `520Ki/s`, and not a round number. A panel that shows
    ///    bits rounds the bits. The result holds no decimal place that the
    ///    label does not write.
    /// 2. A percentile above `E` gives a new end at once, by the rule of
    ///    step 1.
    /// 3. A percentile below `0.5 * E` gives a new end by the rule of step 1.
    /// 4. Each other percentile keeps `E`.
    /// 5. The end is never above the end of a chart with no percentile. A
    ///    limit that a column declares therefore holds, as it holds with no
    ///    state.
    ///
    /// A percentile of 0 or less takes the round number of a chart with no
    /// state. A side keeps its end in a frame in which the percentile has no
    /// effect: too few values, a percentile at the largest value, a `max` of
    /// the [`PanelOptions`], or no data. The bottom of the axis keeps its rule.
    ///
    /// The value `None` is the default. The chart then has no state, and it
    /// takes the round number above the percentile at each frame (ADR 0157).
    /// That end does not change at each frame, so a program that keeps no
    /// state still draws a steady axis. [`KeptEnds`] states how a program
    /// keeps the ends.
    pub fn kept_ends(mut self, kept: Option<KeptEnds>) -> Self {
        self.kept = kept;
        self
    }

    /// Returns the ends that the chart draws in this frame, for the caller to
    /// pass to [`TimeSeriesPanel::kept_ends`] in the next frame.
    ///
    /// The value is `None` for a chart with no state. A side in which the
    /// percentile has no effect returns the end that the chart kept from the
    /// frame before. [`TimeSeriesPanel::kept_ends`] states the rules.
    ///
    /// A chart that follows no percentile returns its kept ends with no
    /// plot. A caller that asks each chart of a dashboard for its ends then
    /// adds no work to such a chart.
    pub fn ends_to_keep(&self) -> Option<KeptEnds> {
        let mut kept = self.kept?;
        // A chart with no percentile, or with a `max` that wins over it,
        // changes no end. The plot below is the costly part of this method.
        if self.top_percentile().is_none() {
            return Some(kept);
        }
        let Some((plot, _)) = self.plot() else {
            return Some(kept);
        };
        if self.diverges(&plot) {
            let ends = self.ends_of(&plot);
            if self.side_value(&plot, false).is_some() {
                kept.upper = ends.upper;
            }
            if self.side_value(&plot, true).is_some() {
                kept.lower = ends.lower;
            }
        } else if self.top_value(&plot).is_some() {
            kept.upper = Some(plot.y_bounds[1]);
        }
        Some(kept)
    }

    /// States the gradient that colours the chart by the height of each cell.
    ///
    /// A gradient is a list of colours, from the colour of a low value to the
    /// colour of a high value. Each row of cells of the chart has one value of
    /// the axis of values. Each data cell of that row takes the colour of that
    /// value. A tall peak therefore shows each colour, one above the other.
    /// [`thunderbox_core::AxisGradient::color_at`] holds the rule that selects
    /// the colour.
    ///
    /// A gradient of steps that states no level gives each colour the same
    /// count of rows. The rows that remain go to the hottest colours, one row
    /// each. [`thunderbox_core::AxisGradient::color_of_shared_rows`] holds that
    /// rule, and ADR 0216 in `docs/contributor/adr` records it.
    ///
    /// A chart with fewer rows of cells than the gradient holds colours keeps
    /// the hot colours. The top row takes the last colour, and each row below
    /// it takes the colour before. ADR 0109 in `docs/contributor/adr` states
    /// that rule.
    ///
    /// The gradient colours a chart that draws exactly one series. A chart
    /// that draws two series or more keeps the colour of each series, because
    /// a reader tells the series apart by those colours. The gradient changes
    /// the colour of a data cell alone. The border, the axes, and the labels
    /// keep their cells.
    ///
    /// The value `None` is the default. A panel that states `None` reads the
    /// field `gradient` of its [`PanelOptions`], and it draws no gradient when
    /// that field is `None` too. A gradient of this method wins over that
    /// field. The panel also draws no gradient for a value that
    /// [`thunderbox_core::Gradient::check`] rejects. ADR 0102 and ADR 0108 in
    /// `docs/contributor/adr` state the rules.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::Gradient;
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let (frames, theme) = (vec![], Theme::default());
    /// let gradient = Gradient::default();
    /// let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&frames), &theme)
    ///     .gradient(Some(&gradient));
    /// ```
    pub fn gradient(mut self, gradient: Option<&'a Gradient>) -> Self {
        self.gradient = gradient;
        self
    }

    /// States the window that the panel draws.
    ///
    /// A window is the pair of moments that a time range names, and the moment
    /// that named them. The axis of time then covers the whole window, and
    /// each label states the distance from the present moment to that place on
    /// the axis.
    ///
    /// A panel that holds a window puts each point on a grid of time that does
    /// not move with the window. One step of the grid is one column of dots of
    /// the plot. A sample therefore keeps its shape while the window moves,
    /// and the chart moves to the left by whole columns. The shape can change
    /// when the width of the window, the width of the plot, or the marker
    /// changes. ADR 0113 in docs/contributor/adr records the rule.
    ///
    /// A point outside the window does not widen the axis of time. Two
    /// series on one side of a plot can draw in one cell. A chart that holds
    /// two such series or more therefore moves by whole cells.
    ///
    /// A caller that states no window keeps the rule that the panel followed
    /// before: the newest point of the data is the present moment, the axis
    /// of time covers each point, and the chart uses no grid.
    pub fn window(mut self, window: TimeWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// States the width of one step of the grid of time.
    ///
    /// The default is [`StepWidth::Exact`]. One step is then the width of the
    /// window divided by the count of the columns of dots of the plot. The
    /// plot then shows the window. [`StepWidth::Round`] gives a round step,
    /// such as 1 second. The chart then moves by the same count of columns on each
    /// refresh, and the plot shows a little more than the window. The labels
    /// of the axis of time then name the moments that the plot shows.
    ///
    /// The panel reads this value only when it holds a window
    /// ([`TimeSeriesPanel::window`]).
    pub fn step(mut self, step: StepWidth) -> Self {
        self.step = step;
        self
    }

    /// Sets the kind of label that the axis of time draws.
    ///
    /// The default is [`TimeLabels::FromNow`]. A caller that draws a window
    /// that stands still passes [`TimeLabels::Clock`]. Each label then names
    /// the moment of its place, and it does not count further into the past on
    /// each refresh.
    pub fn time_labels(mut self, labels: TimeLabels) -> Self {
        self.time_labels = labels;
        self
    }

    /// States the time axis of the chart.
    ///
    /// The default is [`TimeLabelPlace::Below`]. The labels then stand in a
    /// row below the line of the axis of time. [`TimeLabelPlace::InTheLine`]
    /// writes the labels into that line, and the plot takes the row below it.
    /// [`TimeLabelPlace::Hidden`] draws no line and no label of the axis of
    /// time, and the plot takes both rows. [`TimeLabelPlace::Inside`] gives the
    /// chart the layout of [`TimeLabelPlace::Hidden`]. It then writes the line
    /// and the labels over one row of the plot, and that row hides its data.
    /// A diverging chart takes the last row of its upper side, and each other
    /// chart takes the last row of its plot.
    ///
    /// The label column of the form [`ChartAxis::Full`] counts the first time
    /// label only below the line. A first time label in the line stands to
    /// the right of the corner of the axes. The label column then holds the
    /// labels of the axis of values alone. The label column of a chart with no
    /// time label, or with the time axis inside the plot, holds them alone
    /// too. ADR 0161 in `docs/contributor/adr` records that rule.
    ///
    /// Every value of [`ChartAxis`] reads this value. ADR 0142, ADR 0164, and
    /// ADR 0168 in `docs/contributor/adr` state each other rule.
    pub fn time_label_place(mut self, place: TimeLabelPlace) -> Self {
        self.time_label_place = place;
        self
    }

    /// Sets the clock that writes each label of [`TimeLabels::Clock`].
    ///
    /// The default is [`ClockZone::Utc`]. Each label takes the offset of its
    /// own moment, so two labels of one axis can hold two offsets. The panel
    /// reads this value only when it draws labels of that kind. ADR 0137 in
    /// `docs/contributor/adr` records the rule.
    pub fn clock(mut self, clock: ClockZone<'a>) -> Self {
        self.clock = clock;
        self
    }

    /// States whether the panel draws its border and its title.
    ///
    /// The default is `true`. A panel with no border fills its whole area
    /// with the chart. It draws in an area of one row, and the label column
    /// takes no more than a third of the area. A strip panel draws several
    /// charts inside its own border, and each chart draws no border (ADR 0149
    /// in `docs/contributor/adr`). Each other part of the chart stays as it
    /// is. Take the same chart with a border, in an area two cells wider and
    /// two rows taller. The cells inside its border equal the cells of the
    /// chart with no border. One style differs: ratatui draws the box of a
    /// legend in the style of the first cell of the area. That cell is the
    /// corner of the border, or a cell of the plot of a chart with no border.
    ///
    /// A chart with no border has no row of a border below its axis of time.
    /// A chart that writes its time labels in the line of that axis
    /// ([`TimeSeriesPanel::time_label_place`]) then puts the line in the last
    /// row of its area.
    pub fn border(mut self, border: bool) -> Self {
        self.border = border;
        self
    }

    /// States whether the chart draws its axis of time.
    ///
    /// The default is `true`. A chart with no axis of time draws no line of
    /// that axis and no time label, and its plot takes those rows. The value
    /// [`TimeLabelPlace::Hidden`] has the same effect. Such a chart also
    /// ignores the value [`TimeLabelPlace::Inside`].
    ///
    /// The label column follows the place of the time labels
    /// ([`TimeSeriesPanel::time_label_place`]), as the column of a chart that
    /// draws the axis follows it. With the labels below the line, the column
    /// counts the first time label. With the labels in the line, it counts no
    /// time label. The plot therefore keeps its columns, and its moments stand
    /// in the columns of a chart that draws the axis in the same place. A strip
    /// panel draws the axis of time under its last chart alone (ADR 0149 and
    /// ADR 0161 in `docs/contributor/adr`).
    pub fn time_axis(mut self, time_axis: bool) -> Self {
        self.time_axis = time_axis;
        self
    }

    /// Sets the glyph that the chart draws each point with.
    ///
    /// A chart that stacks its series ([`TimeSeriesPanel::stack_series`])
    /// draws with [`Marker::Braille`] in place of a line marker.
    /// [`Marker::for_chart`] holds the rule. A caller that asks a data source
    /// for the points of the chart reads that method too (ADR 0210 in
    /// `docs/contributor/adr`).
    pub fn marker(mut self, marker: Marker) -> Self {
        self.marker = marker;
        self
    }

    /// States the marker whose columns of dots make the grid of time.
    ///
    /// The default is the marker that the chart draws with. The charts of a
    /// strip panel share one grid of time (ADR 0170 in `docs/contributor/adr`).
    /// A chart that draws a line beside a stack of braille therefore takes the
    /// grid of braille, which holds 2 columns of dots in each cell. The chart
    /// then moves by whole cells ([`TimeSeriesPanel::moves_by_cells_in`]), and
    /// each cell of its line holds the largest value of its 2 columns of dots.
    /// ADR 0210 records the rule.
    pub(crate) fn grid_marker(mut self, marker: Marker) -> Self {
        self.grid_marker = Some(marker);
        self
    }

    /// Returns `true` when the chart of this plot stacks its series. A
    /// diverging chart does not stack (ADR 0140 in `docs/contributor/adr`).
    fn stacks(&self, plot: &Plot) -> bool {
        self.stack_series && !self.diverges(plot)
    }

    /// Returns the marker that the chart of this plot draws with
    /// ([`Marker::for_chart`]). Each part of the panel that draws reads this
    /// method, and not the marker that the caller stated.
    fn marker_of(&self, plot: &Plot) -> Marker {
        self.marker.for_chart(self.stacks(plot))
    }

    /// Returns the count of the columns of dots in one cell on the grid of
    /// time ([`TimeSeriesPanel::grid_marker`]).
    fn grid_subcells(&self, plot: &Plot) -> u16 {
        self.grid_marker
            .unwrap_or_else(|| self.marker_of(plot))
            .horizontal_subcells()
    }

    /// Sets the unit and the number of decimal places.
    ///
    /// The chart reads no threshold of the options. A stat panel, a gauge, a
    /// bar gauge, a table, and a top panel read the thresholds.
    pub fn options(mut self, options: PanelOptions<'a>) -> Self {
        self.options = options;
        self
    }

    /// States whether a person has selected this panel. The border changes
    /// colour when a person selects a panel.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// States whether the chart fills the area below each line.
    /// The default value is `true`.
    pub fn filled(mut self, filled: bool) -> Self {
        self.filled = filled;
        self
    }

    /// States whether the chart shows a legend.
    ///
    /// This method is a short form of [`TimeSeriesPanel::legend`]. The value
    /// `true` states [`ChartLegend::Box`], and the value `false` states
    /// [`ChartLegend::None`]. The chart hides the box when the chart holds one
    /// series only, or when the panel is too narrow to hold it.
    pub fn show_legend(mut self, show: bool) -> Self {
        self.legend = if show {
            ChartLegend::Box
        } else {
            ChartLegend::None
        };
        self
    }

    /// States the place of the legend of the chart.
    ///
    /// The default is [`ChartLegend::Box`], the legend of ratatui in a corner
    /// of the plot. The chart hides that box in each of these conditions:
    ///
    /// - the chart holds one series only;
    /// - the panel is under 30 cells wide;
    /// - the box needs more than a quarter of the width or of the height of
    ///   the plot.
    ///
    /// [`ChartLegend::Border`] writes the legend in the top border of the
    /// panel, at the right end. The legend holds a mark `■` in the colour of
    /// each series, its name, and its newest value, as in
    /// `■user 12% ■system 5%`. ADR 0159 in `docs/contributor/adr` states the
    /// rules:
    ///
    /// - The legend takes the padding of the title, and it never cuts the
    ///   title. At least one cell of the line stands between the two.
    /// - A border that is too narrow drops the values first. The whole legend
    ///   then leaves. The legend never draws a mark with no name.
    /// - A stacked chart names the top band first. A diverging chart names
    ///   the series above the zero line first.
    /// - Each value takes the number format of the panel.
    /// - A chart with no border ([`TimeSeriesPanel::border`]) shows no such
    ///   legend.
    ///
    /// [`ChartLegend::None`] shows no legend.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::ChartLegend;
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let (frames, theme) = (vec![], Theme::default());
    /// let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&frames), &theme)
    ///     .legend(ChartLegend::Border);
    /// ```
    pub fn legend(mut self, legend: ChartLegend) -> Self {
        self.legend = legend;
        self
    }

    /// States the number of decimal places of the values in the legend.
    ///
    /// A chart with the value `None` writes each value of the legend in the
    /// format of the axis of values. The value `Some(0)` writes each value as
    /// a whole number of at most three digits, with the letter of its scale.
    /// The width of each value then follows that form (ADR 0166). The field
    /// changes the legend alone. The labels of the axis keep their form. ADR
    /// 0173 in `docs/contributor/adr` records the rule.
    pub fn legend_decimals(mut self, places: Option<u8>) -> Self {
        self.legend_decimals = places;
        self
    }

    /// States the side of the label column where the labels of the axis of
    /// values stand.
    ///
    /// The labels of one chart differ in width. `100%` and `0%` are an
    /// example. [`LabelAlign::Right`] ends each label at the axis, and
    /// [`LabelAlign::Left`] starts each label at the left edge of the column.
    /// The panel uses [`LabelAlign::Right`] until a caller states another
    /// value. The axis of time does not change.
    pub fn value_labels(mut self, align: LabelAlign) -> Self {
        self.value_labels = align;
        self
    }

    /// States the form of the axes of the chart.
    ///
    /// The default is [`ChartAxis::Full`]. It draws the chart of today, with a
    /// column of value labels, a line of each axis, and a row of time labels.
    ///
    /// Another form draws no column of value labels and no line of the value
    /// axis. The plot then starts at the first column inside the border. The
    /// chart writes the largest value of its range over the first row of the
    /// plot, and the smallest value over the last row. A label hides the cells
    /// of the chart below it. ADR 0126 in `docs/contributor/adr` states each
    /// rule.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_core::ChartAxis;
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let (frames, theme) = (vec![], Theme::default());
    /// let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&frames), &theme)
    ///     .axis(ChartAxis::Inside);
    /// ```
    pub fn axis(mut self, axis: ChartAxis) -> Self {
        self.axis = axis;
        self
    }

    /// States the width of the column that holds the labels of the axis of
    /// values.
    ///
    /// The chart keeps a column of cells at its left edge for those labels.
    /// The column takes a width that the chart plans before the data arrives,
    /// so the plot never moves while the data changes. The first rule of this
    /// list that applies gives the width of the labels:
    ///
    /// 1. The width that a caller states here.
    /// 2. The widest label of the range of the axis, when both ends of that
    ///    range are known before the data arrives. The panel states `min` and
    ///    `max`, or a column declares a largest value and a known bottom.
    /// 3. The widest label that the format of the unit can write
    ///    ([`NumberFormat::widest_label`]).
    ///
    /// The column also holds the first label of the axis of time, less one
    /// cell, when the chart writes that label below the line. A label that is
    /// wider than the column shows the symbol [`crate::MISSING`] in place of
    /// its number. No width ever comes from the values that the chart holds
    /// now. ADR 0161 in `docs/contributor/adr` states each rule.
    ///
    /// A caller that draws a stack of panels measures each panel with
    /// [`TimeSeriesPanel::measure_label_width`]. The caller takes the largest
    /// of the widths that the panels report, and it states that one width here
    /// for every panel of the stack. Every chart of the stack then starts at
    /// the same cell.
    ///
    /// The chart gives no more than a third of its width to the labels. A panel
    /// that asks for more keeps that third. Every panel of a stack holds the
    /// same width, so every panel of the stack also keeps the same third.
    ///
    /// # Examples
    ///
    /// ```
    /// # use thunderbox_widgets::{PanelData, Theme, TimeSeriesPanel};
    /// # let (frames, theme) = (vec![], Theme::default());
    /// let top = TimeSeriesPanel::new("cpu", PanelData::Frames(&frames), &theme);
    /// let bottom = TimeSeriesPanel::new("net", PanelData::Frames(&frames), &theme);
    /// let width = top.measure_label_width().max(bottom.measure_label_width());
    /// let top = top.label_width(width);
    /// let bottom = bottom.label_width(width);
    /// ```
    pub fn label_width(mut self, width: u16) -> Self {
        self.label_width = Some(width);
        self
    }

    /// Makes the chart move by whole cells, whatever its series hold.
    ///
    /// A strip panel gives this rule to every chart that it draws, when one of
    /// them moves by whole cells. The charts then share one grid of time
    /// (ADR 0170 in `docs/contributor/adr`). A chart that has the rule moves
    /// as a chart of two series does, and [`TimeSeriesPanel::place`] states
    /// the grid.
    pub(crate) fn whole_cells(mut self, whole_cells: bool) -> Self {
        self.whole_cells = whole_cells;
        self
    }

    /// Returns `true` when this chart moves by whole cells in `area`, by its
    /// own series.
    ///
    /// The result follows the rule of [`TimeSeriesPanel::settle`], with no
    /// regard to [`TimeSeriesPanel::whole_cells`]:
    ///
    /// - a chart of two series on one side of the zero line moves by whole
    ///   cells;
    /// - a plot of one row with a gradient moves by whole cells (ADR 0158 in
    ///   `docs/contributor/adr`);
    /// - a chart that draws a line on the grid of braille moves by whole cells
    ///   (ADR 0210 in `docs/contributor/adr`);
    /// - each other chart moves by one column of dots.
    ///
    /// A chart that has no window, and a chart that has no series, move by one
    /// column of dots.
    pub(crate) fn moves_by_cells_in(&self, area: Rect) -> bool {
        let Some(window) = self.window else {
            return false;
        };
        // The panel draws a chart with the labels in the line one row taller
        // than its area ([`TimeSeriesPanel::render_with_a_row_below`]).
        let tall = Rect {
            height: area.height.saturating_add(1),
            ..area
        };
        let area = if !area.is_empty()
            && !self.border
            && self.labels_in_the_line()
            && tall.bottom() != area.bottom()
            && self.plot_or_axes().is_some()
        {
            tall
        } else {
            area
        };
        if !self.fits(area) {
            return false;
        }
        let Some((mut plot, now)) = self.plot() else {
            return false;
        };
        if plot.series.is_empty() {
            return false;
        }
        let diverges = self.diverges(&plot);
        let below = plot.series.iter().filter(|series| series.below).count();
        let shares_cells = if diverges {
            below >= 2 || plot.series.len() - below >= 2
        } else {
            plot.series.len() >= 2
        };
        if shares_cells || self.grid_subcells(&plot) != self.marker_of(&plot).horizontal_subcells()
        {
            return true;
        }
        if self.gradient_of(&plot).is_none() {
            return false;
        }
        plot.label_bounds = window_labels(window);
        let labels = if diverges {
            let (upper, zero, lower) = self.side_labels(&plot, &self.ends_of(&plot));
            self.diverging_labels(3, upper, zero, lower)
        } else {
            self.value_axis_labels(&plot)
        };
        let parts = self.parts_with_labels(&plot, now, area, self.block(area), labels);
        matches!(plot_cells(&parts, &plot, area), Some((_, rows)) if rows.len() == 1)
    }

    /// Returns the width that the labels of this panel need at the left edge.
    ///
    /// The width is the planned width of the labels of the axis of values
    /// ([`TimeSeriesPanel::label_width`] lists the three rules). A chart that
    /// writes its time labels below the line draws the first label of the
    /// axis of time in the same cells. The width then covers that label too.
    /// A chart with the time labels in the line, with the time axis inside the
    /// plot, or with no time label counts no time label. The method returns 0
    /// for a panel that draws a message in place of a chart.
    ///
    /// A caller passes the largest of these widths to
    /// [`TimeSeriesPanel::label_width`]. That method describes the whole rule.
    ///
    /// The method reads no area, so it names the two ends of the window in the
    /// first label of the axis of time. A chart with a round step names an
    /// earlier moment there. [`TimeSeriesPanel::measure_label_width_in`] reads
    /// the moment that the plot shows.
    pub fn measure_label_width(&self) -> u16 {
        if self.axis != ChartAxis::Full {
            return 0;
        }
        self.measure(self.window.and_then(window_labels))
    }

    /// Returns the width that the labels of this panel need at the left edge,
    /// for a chart that fills `area`.
    ///
    /// The result equals [`TimeSeriesPanel::measure_label_width`], except for a
    /// chart with a round step. Such a chart shows more time than its window,
    /// and its first label of the axis of time names the oldest moment of the
    /// plot. The method finds that moment from the plot that `area` holds, so
    /// the measurement covers the label that the chart draws. A panel with the
    /// exact step, a panel with no window, and an area that holds no chart give
    /// the result of [`TimeSeriesPanel::measure_label_width`].
    ///
    /// A chart with an axis inside the plot has no label column, so the method
    /// returns 0 for it. That chart also reads no width from
    /// [`TimeSeriesPanel::label_width`].
    pub fn measure_label_width_in(&self, area: Rect) -> u16 {
        if self.axis != ChartAxis::Full {
            return 0;
        }
        if self.step != StepWidth::Round || self.window.is_none() || !self.fits(area) {
            return self.measure_label_width();
        }
        let Some((plot, now)) = self.plot() else {
            return self.measure_label_width();
        };
        let block = self.block(area);
        let settled = if self.diverges(&plot) {
            let (upper, zero, lower) = self.side_labels(&plot, &self.ends_of(&plot));
            let below = plot.series.iter().filter(|series| series.below).count();
            let shares_cells = below >= 2 || plot.series.len() - below >= 2;
            let first = self.diverging_labels(3, upper, zero, lower);
            self.settle(plot, shares_cells, now, area, &block, &|_| first.clone())
        } else {
            let several = plot.series.len() >= 2;
            self.settle(plot, several, now, area, &block, &|plot| {
                self.value_axis_labels(plot)
            })
        };
        self.measure(settled.plot.label_bounds)
    }

    /// Returns the width that the labels need, with `bounds` as the two moments
    /// that the labels of the axis of time name.
    ///
    /// A chart with no series can draw its axes
    /// ([`TimeSeriesPanel::axes_with_no_series`]). It writes blank labels of
    /// the axis of values, so it measures its first time label alone.
    fn measure(&self, bounds: Option<[f64; 2]>) -> u16 {
        let Some((mut plot, now)) = self.plot_or_axes() else {
            return 0;
        };
        plot.label_bounds = bounds;
        let values = self.planned_width(&plot);
        if !self.counts_the_first_time_label() {
            return values;
        }
        needed_label_width(&plot, self.time_labels, self.clock, now, values)
    }

    /// Returns `true` when the label column of the form [`ChartAxis::Full`]
    /// counts the first time label.
    ///
    /// A chart with the labels below the line draws the first time label
    /// below the label column. A strip panel can hold a chart with no axis of
    /// time and the labels below the line. Such a chart counts that label too,
    /// so its plot keeps the columns of the last chart, which draws the axis.
    /// A chart with the labels in the line draws the first time label to the
    /// right of the corner. A chart with no time label draws none. A chart
    /// with the time axis inside the plot draws the first time label inside
    /// the plot (ADR 0168). The label column of these three charts therefore
    /// counts no time label. ADR 0161 in `docs/contributor/adr` records the
    /// rule.
    fn counts_the_first_time_label(&self) -> bool {
        self.time_label_place == TimeLabelPlace::Below
    }

    /// Returns the width of the labels of the axis of values that the chart
    /// plans before the data arrives.
    ///
    /// The first rule of this list that applies gives the width:
    ///
    /// 1. The width that a caller states ([`TimeSeriesPanel::label_width`]).
    /// 2. The widest label of a range that is known before the data arrives
    ///    ([`TimeSeriesPanel::known_labels`]).
    /// 3. The widest label that the format of the unit can write
    ///    ([`NumberFormat::widest_label`]).
    ///
    /// [`plan_number_width`] applies the rules. It is the one place that plans
    /// the width of a number. A plot with no series writes blank labels, so it
    /// plans no width for them. No rule reads the values of the plot. The
    /// width therefore stays the same while the data changes. ADR 0161 in
    /// `docs/contributor/adr` records the rules.
    fn planned_width(&self, plot: &Plot) -> u16 {
        let format = self.options.format_for(&plot.config);
        if let Some(width) = self.label_width {
            return plan_number_width(&format, Known::Stated(width));
        }
        if plot.series.is_empty() {
            return 0;
        }
        match self.known_labels(plot) {
            Some(numbers) => plan_number_width(&format, Known::Numbers(&numbers)),
            None => plan_number_width(&format, Known::Format),
        }
    }

    /// Returns the numbers that the labels of the axis of values write, when
    /// both ends of the axis are known before the data arrives. The method
    /// returns `None` when an end follows the data.
    ///
    /// The method reads the fields of the panel and the limits that the
    /// columns declare. It reads no value of the data. ADR 0161 in
    /// `docs/contributor/adr` states the rules:
    ///
    /// - The top is known when the panel states `max`, or when a column
    ///   declares a largest value. A chart whose top follows a percentile
    ///   ([`TimeSeriesPanel::max_percentile`]) has no known top.
    /// - The bottom is known when the panel states `min`, when a column
    ///   declares the smallest value 0, or when the chart stacks its series.
    ///   The axis of a stack starts at 0. A declared smallest value that is
    ///   not 0 gives no known bottom. [`round_ends`] takes the smaller of that
    ///   value and a round number below the data.
    /// - The numbers are the bottom, the middle, and the top, as [`y_labels`]
    ///   writes them for those two ends.
    /// - A diverging chart knows the end of a side when the panel states
    ///   `max`, or when the series of that side declare a largest value. Its
    ///   numbers are the end of each side that holds a series, and the zero
    ///   line, as [`TimeSeriesPanel::side_labels`] writes them.
    fn known_labels(&self, plot: &Plot) -> Option<Vec<f64>> {
        let (min, max) = self.options.limits_of_panel(&plot.config);
        let max = max.filter(|value| value.is_finite());
        if self.diverges(plot) {
            let stated = max.filter(|value| *value > 0.0);
            let end = |below: bool| -> Option<Option<f64>> {
                let side = || plot.series.iter().filter(move |s| s.below == below);
                if side().next().is_none() {
                    return Some(None);
                }
                if stated.is_some() {
                    return Some(stated);
                }
                if self.top_percentile().is_some() {
                    return None;
                }
                let declared = side().filter_map(|s| s.declared_max).reduce(f64::max)?;
                // An end that is not more than 0 becomes 1, as
                // `diverging::side_end` states.
                Some(Some(if declared > 0.0 { declared } else { 1.0 }))
            };
            let (upper, lower) = (end(false)?, end(true)?);
            return Some([upper, Some(0.0), lower].into_iter().flatten().collect());
        }
        if self.top_percentile().is_some() {
            return None;
        }
        let top = max.or(plot.declared_y[1])?;
        let bottom = min
            .filter(|value| value.is_finite())
            .or_else(|| plot.declared_y[0].filter(|low| *low == 0.0))
            .or_else(|| plot.stacked.then_some(0.0))?;
        (top > bottom).then(|| vec![bottom, bottom + (top - bottom) / 2.0, top])
    }

    /// Returns the labels of the axis of values of a diverging chart, for a plot
    /// of `rows` rows. [`diverging::label_rows`] places the texts.
    fn diverging_labels(
        &self,
        rows: u16,
        upper: Option<String>,
        zero: String,
        lower: Option<String>,
    ) -> Vec<Line<'static>> {
        diverging::label_rows(rows, upper, zero, lower)
            .into_iter()
            .map(|text| Line::from(Span::styled(text, self.theme.muted)))
            .collect()
    }

    /// Returns the border and the title of the panel, or a block that draws
    /// nothing for a panel with no border ([`TimeSeriesPanel::border`]).
    fn block(&self, area: Rect) -> Block<'a> {
        if self.border {
            panel_block(self.title, self.theme, self.focused, area.width)
        } else {
            Block::new()
        }
    }

    /// Returns `true` when the panel draws in this area.
    ///
    /// A panel with a border needs the size of [`draws_a_panel`]. A panel with
    /// no border needs one cell.
    fn fits(&self, area: Rect) -> bool {
        if self.border {
            draws_a_panel(area.as_size())
        } else {
            !area.is_empty()
        }
    }

    /// Returns the width of the area inside the border.
    fn inner_width(&self, area: Rect) -> u16 {
        if self.border {
            area.width.saturating_sub(2)
        } else {
            area.width
        }
    }

    /// Returns `true` when ratatui reserves the rows of the axis of time below
    /// the plot. The places [`TimeLabelPlace::Below`] and
    /// [`TimeLabelPlace::InTheLine`] return `true`. A chart that states no
    /// axis of time ([`TimeSeriesPanel::time_axis`]) returns `false`. The
    /// places [`TimeLabelPlace::Hidden`] and [`TimeLabelPlace::Inside`] return
    /// `false` too, so the plot takes those rows. The value of [`ChartAxis`]
    /// does not change the answer.
    fn reserves_the_rows_of_the_axis_of_time(&self) -> bool {
        self.time_axis
            && matches!(
                self.time_label_place,
                TimeLabelPlace::Below | TimeLabelPlace::InTheLine
            )
    }

    /// Returns `true` when the chart writes its axis of time over one row of
    /// its plot ([`TimeLabelPlace::Inside`]). A chart that states no axis of
    /// time ([`TimeSeriesPanel::time_axis`]) returns `false`. ADR 0168 in
    /// `docs/contributor/adr` states the rules.
    fn draws_the_axis_of_time_inside(&self) -> bool {
        self.time_axis && self.time_label_place == TimeLabelPlace::Inside
    }

    /// Returns `true` when the chart of this plot is a diverging chart.
    ///
    /// The chart diverges when the caller states it with
    /// [`TimeSeriesPanel::diverging`], and when one series of the plot draws
    /// below the zero line.
    fn diverges(&self, plot: &Plot) -> bool {
        self.diverging || plot.series.iter().any(|series| series.below)
    }

    /// Returns the end of each side of a diverging chart.
    ///
    /// The field `max` of the panel is the end of both sides. A panel that
    /// shows bits states that field in bits, and
    /// [`PanelOptions::limits_of_panel`] holds that rule. A diverging chart
    /// reads no field `min`, because each side starts at the zero line.
    ///
    /// A chart whose top follows a percentile takes the percentile of the
    /// values of each side by itself ([`TimeSeriesPanel::max_percentile`]). A
    /// value below 0 has no size, so it counts as 0.
    ///
    /// A chart with state takes the end of each side by the rule of
    /// [`TimeSeriesPanel::kept_ends`].
    fn ends_of(&self, plot: &Plot) -> Ends {
        let (_, max) = self.options.limits_of_panel(&plot.config);
        let at = |below: bool| self.side_value(plot, below);
        let rule = |below: bool| self.rule_of(below);
        Ends::of(
            plot,
            max,
            &at,
            &rule,
            &self.options.format_for(&plot.config),
        )
    }

    /// Returns the value at the percentile of one side of a diverging chart,
    /// or `None` when the percentile has no effect on that side.
    ///
    /// The values are the values of the series of the side inside the
    /// window, and a value below 0 counts as 0. The percentile has no effect
    /// in each of these conditions:
    ///
    /// - the chart states no percentile;
    /// - the side holds too few values;
    /// - the percentile is not below the largest value of the side.
    ///
    /// The argument `below` is `true` for the lower side.
    fn side_value(&self, plot: &Plot, below: bool) -> Option<f64> {
        let percent = self.top_percentile()?;
        let values = plot
            .series
            .iter()
            .filter(|series| series.below == below)
            .flat_map(|series| series.points.iter())
            .filter(|point| self.inside_window(point.0))
            .map(|point| point.1.max(0.0))
            .collect();
        let largest = side_largest(plot, below)?;
        percentile(values, percent).filter(|at| *at < largest)
    }

    /// Returns the value at the percentile of the values of a chart that does
    /// not diverge, or `None` when the percentile has no effect.
    ///
    /// [`TimeSeriesPanel::axis_values`] gives the values. The percentile has
    /// no effect in each of these conditions:
    ///
    /// - the chart states no percentile;
    /// - the values are too few;
    /// - the percentile is not below the largest value.
    fn top_value(&self, plot: &Plot) -> Option<f64> {
        let percent = self.top_percentile().filter(|_| !self.diverges(plot))?;
        percentile(self.axis_values(plot), percent).filter(|at| *at < plot.data_y[1])
    }

    /// Returns the rule that turns the percentile into the end of one side.
    /// A chart that does not diverge reads the upper side. The argument
    /// `below` is `true` for the lower side.
    fn rule_of(&self, below: bool) -> PercentileRule {
        match self.kept {
            None => PercentileRule::Round,
            Some(kept) => PercentileRule::Band(if below { kept.lower } else { kept.upper }),
        }
    }

    /// Returns the percentile that sets the top of the axis of values, or
    /// `None` when the chart takes the top of the largest value.
    ///
    /// A finite `max` of the [`PanelOptions`] wins over the percentile.
    /// [`percentile`] gives no value for a percentile that is not more than 0,
    /// or that is more than 100, so such a percentile has no effect. ADR 0157
    /// in `docs/contributor/adr` states the rules.
    fn top_percentile(&self) -> Option<f64> {
        let max = self.options.max.filter(|max| max.is_finite());
        self.max_percentile.filter(|_| max.is_none())
    }

    /// Returns `true` when a moment lies inside the window of the chart. Each
    /// moment lies inside the window of a chart with no window.
    fn inside_window(&self, time: f64) -> bool {
        self.window
            .is_none_or(|window| (window.from as f64..=window.to as f64).contains(&time))
    }

    /// Returns the values that the percentile of the top of the axis reads.
    ///
    /// The values are the values of each series inside the window. A stacked
    /// chart reads the sum of the stack at each moment instead. That sum is
    /// the largest edge of a band at that moment. A hole of the top band
    /// therefore leaves the sum of the bands below it. The plot holds no hole,
    /// so a hole is no value.
    fn axis_values(&self, plot: &Plot) -> Vec<f64> {
        let points = plot
            .series
            .iter()
            .flat_map(|series| series.points.iter())
            .filter(|point| self.inside_window(point.0));
        if !plot.stacked {
            return points.map(|point| point.1).collect();
        }
        // A time of a point is a whole count of milliseconds, so the cast
        // loses nothing.
        let mut sums: BTreeMap<i64, f64> = BTreeMap::new();
        for &(time, value) in points {
            let sum = sums.entry(time as i64).or_insert(value);
            *sum = sum.max(value);
        }
        sums.into_values().collect()
    }

    /// Replaces each value above the top of its side with that top, and
    /// returns the place of each such value.
    ///
    /// Only a chart whose top follows a percentile does this
    /// ([`TimeSeriesPanel::max_percentile`]). Each other chart returns an
    /// empty list and draws as before. ratatui draws no point above the axis,
    /// and it cuts a line at the edge of the plot. The fill between two such
    /// points would then show a hole. The method changes the points of the
    /// plot alone, so the frames keep their numbers.
    ///
    /// The argument `top` returns the top of the side of a series, or `None`
    /// for a side that has no end. Each item of the result holds the place of
    /// the point on the axis of time. It also holds `true` for a point of the
    /// lower side of a diverging chart. ADR 0157 in `docs/contributor/adr`
    /// states the rule.
    fn clip(&self, plot: &mut Plot, top: &dyn Fn(&Series) -> Option<f64>) -> Vec<(f64, bool)> {
        if self.top_percentile().is_none() {
            return Vec::new();
        }
        let mut clipped = Vec::new();
        for series in &mut plot.series {
            let Some(limit) = top(series) else {
                continue;
            };
            for point in &mut series.points {
                if point.1 > limit {
                    clipped.push((point.0, series.below));
                    point.1 = limit;
                }
            }
        }
        clipped
    }

    /// Gives the top cell of each column that holds a clipped value the
    /// colour [`Theme::clipped`].
    ///
    /// The list `clipped` holds the places that [`TimeSeriesPanel::clip`]
    /// returns. The method finds the cell of each place with the rule of
    /// ratatui: the column of dots is `round((x - x0) * (dots - 1) / (x1 -
    /// x0))`, and a cell holds [`TimeSeriesPanel::grid_subcells`] columns of
    /// dots. [`TimeSeriesPanel::render_line`] uses the same rule. ADR 0157 in
    /// `docs/contributor/adr` states these rules:
    ///
    /// - The mark of the upper side stands in the first row of the plot. The
    ///   mark of the lower side of a diverging chart stands in the last row.
    ///   A plot of one row holds the upper side alone, so
    ///   [`TimeSeriesPanel::render_diverging`] gives this method no place of
    ///   the lower side for such a plot.
    /// - The mark changes the foreground alone, so the cell keeps its glyph and
    ///   its dots. The shape of the chart therefore follows ADR 0113.
    /// - A cell of the legend keeps its colour. A label inside the plot
    ///   (ADR 0126) replaces the cell of a mark, because
    ///   [`ChartParts::draw_ends`] writes after this method.
    fn mark_clipped(
        &self,
        clipped: &[(f64, bool)],
        parts: &ChartParts<'a>,
        plot: &Plot,
        cells: &PlotCells,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let Some((columns, rows)) = cells else {
            return;
        };
        let [x0, x1] = plot.x_bounds;
        if clipped.is_empty() || columns.is_empty() || rows.is_empty() || x1 <= x0 {
            return;
        }
        let per_cell = f64::from(self.grid_subcells(plot));
        let dots = f64::from(columns.end - columns.start) * per_cell;
        // A legend lies over the plot. A cell that differs from the same cell
        // of the chart with no legend belongs to the legend.
        let legend = (!parts.hide_legend).then(|| {
            (
                parts.scratch(self.legend_datasets(plot), area),
                parts.scratch(Vec::new(), area),
            )
        });
        for &(x, below) in clipped {
            // ratatui draws no point outside the axis of time.
            if x < x0 || x > x1 {
                continue;
            }
            let dot = ((x - x0) * (dots - 1.0) / (x1 - x0)).round();
            let column = columns.start + (dot / per_cell) as u16;
            let row = if below { rows.end - 1 } else { rows.start };
            if column >= columns.end {
                continue;
            }
            if let Some((with, without)) = &legend
                && with[(column, row)] != without[(column, row)]
            {
                continue;
            }
            buf[(column, row)].set_fg(self.theme.clipped);
        }
    }

    /// Returns the text of the end of the upper side, of the zero line, and
    /// of the end of the lower side.
    ///
    /// Each text is the size of a value, so no text holds a minus sign. The
    /// format is the format of each other label of this panel.
    fn side_labels(&self, plot: &Plot, ends: &Ends) -> (Option<String>, String, Option<String>) {
        let format = self.options.format_for(&plot.config);
        (
            ends.upper.map(|end| format.text(end)),
            format.text(0.0),
            ends.lower.map(|end| format.text(end)),
        )
    }

    /// Returns the labels of the axis of values of a chart that does not
    /// diverge. The axis holds a label at its lower end, at its middle, and
    /// at its upper end.
    fn value_axis_labels(&self, plot: &Plot) -> Vec<Line<'static>> {
        // A plot with no series has no range, so its labels are blank.
        if plot.series.is_empty() {
            return vec![Line::default(); 3];
        }
        y_labels(
            plot.y_bounds,
            self.options.format_for(&plot.config),
            self.theme.muted,
        )
    }

    /// Returns the labels of the axis of values for a plot of `rows` rows.
    ///
    /// ADR 0143 in docs/contributor/adr states the rules:
    ///
    /// - A plot of 3 rows or more takes the three labels of
    ///   [`TimeSeriesPanel::value_axis_labels`].
    /// - A plot of 2 rows takes the bottom label and the top label.
    /// - A plot of 1 row takes the top label alone. The list holds that label
    ///   two times, because ratatui draws no label for a list of one label.
    ///
    /// ratatui puts the label of index `i` of `n` labels at the row
    /// `i * (rows - 1) / (n - 1)` from the bottom. A list of 3 labels
    /// therefore puts the middle label in the bottom row of a plot of 2 rows,
    /// and it hides the bottom label.
    ///
    /// The column of labels keeps its planned width at each height (ADR 0161
    /// in docs/contributor/adr). [`TimeSeriesPanel::parts_with_labels`] pads
    /// each label to that width.
    fn value_labels_for_rows(&self, plot: &Plot, rows: u16) -> Vec<Line<'static>> {
        let all = self.value_axis_labels(plot);
        match rows {
            0 | 1 => vec![all[2].clone(), all[2].clone()],
            2 => vec![all[0].clone(), all[2].clone()],
            _ => all,
        }
    }

    /// Writes the labels of a short plot into the parts of a settled chart.
    ///
    /// The count of the rows of a plot does not depend on the labels of the
    /// axis of values. [`TimeSeriesPanel::settle`] therefore builds its charts
    /// with three labels. This method then reads the rows of the plot. It
    /// builds the parts again with the labels for those rows
    /// ([`TimeSeriesPanel::value_labels_for_rows`]).
    ///
    /// The method changes nothing for a chart with an axis inside the plot,
    /// because that chart writes the two ends itself. It also changes nothing
    /// for a plot of 3 rows or more.
    fn write_the_ends_of_a_short_plot(
        &self,
        settled: &mut Settled<'a>,
        now: f64,
        area: Rect,
        block: &Block<'a>,
    ) {
        // The block, the axis line, and the labels of time take at most 4
        // rows. A plot of 2 rows or less therefore needs an area of 6 rows or
        // less. The limit holds 2 rows more, as a margin. A taller area needs
        // no probe.
        const SHORT_AREA: u16 = 8;
        if self.axis != ChartAxis::Full || (settled.probed.is_none() && area.height > SHORT_AREA) {
            return;
        }
        let cells = settled
            .probed
            .take()
            .unwrap_or_else(|| plot_cells(&settled.parts, &settled.plot, area));
        let rows = cells.as_ref().map(|(_, rows)| rows.end - rows.start);
        settled.probed = Some(cells);
        let Some(rows) = rows.filter(|rows| *rows <= 2) else {
            return;
        };
        let labels = self.value_labels_for_rows(&settled.plot, rows);
        settled.parts = self.parts_with_labels(&settled.plot, now, area, block.clone(), labels);
    }

    /// Returns the plot on its last axis of time, with the parts of its
    /// chart.
    ///
    /// A panel that holds a window puts each point on a grid of time that does
    /// not move with the window. A sample then keeps its shape while the
    /// window moves. The method needs the count of the columns of the plot for
    /// that, and ratatui tells no caller where the plot lies. The method therefore
    /// draws a probe into a scratch buffer and reads the cells there
    /// ([`plot_cells`]). It then puts each point on its column
    /// ([`on_columns`]). ADR 0113 in docs/contributor/adr states the rules.
    ///
    /// The `shares_cells` argument states whether two series of the chart can
    /// draw in one cell. Such a chart moves by whole cells. A plot of one row
    /// with a gradient also moves by whole cells ([`TimeSeriesPanel::place`]).
    /// A chart that a strip panel asks to move by whole cells does so too
    /// ([`TimeSeriesPanel::whole_cells`]). Each other chart moves by one column
    /// of dots.
    ///
    /// The `labels` argument returns the labels of the axis of values of a
    /// plot.
    ///
    /// A round step changes the labels of the axis of time, and a wider label
    /// can change the width of the plot. The method then reads the cells
    /// again. A round step whose labels do not settle takes the exact step,
    /// whose labels name the two ends of the window and change no width.
    ///
    /// The method returns the plot with no grid in each of these conditions:
    ///
    /// - the caller stated no window;
    /// - the chart has no room for a plot;
    /// - [`TimeColumns::of`] returns `None`.
    ///
    /// The axis of time then covers the window and each point, as it did
    /// before the grid.
    fn settle(
        &self,
        mut plot: Plot,
        shares_cells: bool,
        now: f64,
        area: Rect,
        block: &Block<'a>,
        labels: &dyn Fn(&Plot) -> Vec<Line<'static>>,
    ) -> Settled<'a> {
        let build =
            |plot: &Plot| self.parts_with_labels(plot, now, area, block.clone(), labels(plot));
        let Some(window) = self.window else {
            let parts = build(&plot);
            return self.with_no_grid(plot, parts, area);
        };
        let covered = plot.label_bounds;
        for step in [self.step, StepWidth::Exact] {
            // The first chart names the two ends of the window. The exact step
            // names the same two moments after the placement, so both charts
            // give the plot the same cells.
            plot.label_bounds = window_labels(window);
            if let Some(settled) = self.place(&plot, step, shares_cells, window, area, &build) {
                return settled;
            }
            if step == StepWidth::Exact {
                break;
            }
        }
        plot.label_bounds = covered;
        let parts = build(&plot);
        self.with_no_grid(plot, parts, area)
    }

    /// Returns a plot that takes no grid of time, with its close runs joined
    /// ([`join_runs`]).
    ///
    /// The method needs the count of the columns of the plot for that. It draws
    /// the probe of [`plot_cells`] only for a plot that holds a hole, so each
    /// other plot costs nothing more.
    fn with_no_grid(&self, mut plot: Plot, parts: ChartParts<'a>, area: Rect) -> Settled<'a> {
        let probed = plot
            .series
            .iter()
            .any(|series| series.runs.len() > 1)
            .then(|| plot_cells(&parts, &plot, area));
        if let Some(Some((columns, _))) = &probed {
            let cells = u32::from(columns.end - columns.start);
            let dots = cells * u32::from(self.grid_subcells(&plot));
            for series in &mut plot.series {
                join_runs(&series.points, &mut series.runs, plot.x_bounds, dots);
            }
        }
        Settled {
            plot,
            parts,
            probed,
        }
    }

    /// Puts the points of a plot on the columns of the grid of time.
    ///
    /// [`TimeSeriesPanel::settle`] states the rule. The method returns `None`
    /// when the plot takes no grid, and when the labels of a round step do
    /// not settle in three draws.
    fn place(
        &self,
        plot: &Plot,
        step: StepWidth,
        shares_cells: bool,
        window: TimeWindow,
        area: Rect,
        build: &dyn Fn(&Plot) -> ChartParts<'a>,
    ) -> Option<Settled<'a>> {
        let per_cell = u32::from(self.grid_subcells(plot));
        let mut probed = plot_cells(&build(plot), plot, area);
        for _ in 0..3 {
            let (cells, rows) = probed.as_ref()?;
            // A plot of one row with a gradient colours each cell by the
            // value of its points (ADR 0117). It moves by whole cells, so a
            // cell holds the same moments in each frame (ADR 0158).
            let by_value = rows.len() == 1 && self.gradient_of(plot).is_some();
            let group = if shares_cells || by_value || self.whole_cells {
                per_cell
            } else {
                1
            };
            let count = u32::from(cells.end - cells.start);
            let columns = TimeColumns::of(window, count * per_cell, group, step)?;
            let placed = on_columns(plot, &columns, window);
            let parts = build(&placed);
            if step == StepWidth::Exact {
                return Some(Settled {
                    plot: placed,
                    parts,
                    probed: Some(probed),
                });
            }
            // A round step names another moment at the start of the axis, and
            // a wider label can take a column from the plot.
            let again = plot_cells(&parts, &placed, area);
            let same = again
                .as_ref()
                .is_some_and(|(now, _)| now.end - now.start == cells.end - cells.start);
            if same {
                return Some(Settled {
                    plot: placed,
                    parts,
                    probed: Some(again),
                });
            }
            probed = again;
        }
        None
    }

    /// Returns the block, the axes, and the labels that every chart of the
    /// panel shares.
    ///
    /// The list `value_labels` holds the labels of the axis of values, from
    /// the lower end of the axis to the upper end.
    ///
    /// This method decides the form of the axes. A chart with an axis inside
    /// the plot gives ratatui no label of the axis of values. Then ratatui
    /// draws no column of labels and no line of that axis. The chart writes
    /// the two ends of the range itself ([`ChartParts::draw_ends`]). ADR 0126
    /// in `docs/contributor/adr` states the rules.
    fn parts_with_labels(
        &self,
        plot: &Plot,
        now: f64,
        area: Rect,
        block: Block<'a>,
        mut value_labels: Vec<Line<'static>>,
    ) -> ChartParts<'a> {
        let time = axis_labels(
            self.time_labels,
            self.clock,
            plot.label_bounds.unwrap_or(plot.x_bounds),
            now,
            self.theme.muted,
        );
        // A chart that writes its time labels in the line writes them itself
        // (ADR 0142 in docs/contributor/adr).
        let in_line = self.labels_in_the_line().then(|| time.clone());
        // A chart with the axis of time inside the plot gives ratatui no time
        // label, as a chart with no axis of time does. It writes the line and
        // the labels over one row of the plot itself (ADR 0168 in
        // docs/contributor/adr).
        let axis_inside = self.draws_the_axis_of_time_inside().then(|| AxisInside {
            labels: time.clone(),
            style: self.theme.axis,
            diverging: plot.diverged,
        });
        if self.axis != ChartAxis::Full {
            let mut parts = self.parts_inside(plot, block, &value_labels, (time, in_line), area);
            parts.axis_inside = axis_inside;
            return parts;
        }
        // The column takes the width that the chart planned before the data
        // arrived, so the plot keeps its columns while the labels change. A
        // caller that draws a stack of panels states one width for the whole
        // stack. Every chart of the stack then starts at the same cell (ADR
        // 0161 in docs/contributor/adr).
        let width = self.planned_width(plot);
        // ratatui counts the first time label below the line, less one cell,
        // in the width of the label column. The padding counts it too, so a
        // label that fits beside that time label shows. A chart with no axis
        // of time in a strip gives ratatui no time label. The padding then
        // keeps the columns of the last chart, which draws the axis.
        let width = if self.counts_the_first_time_label() {
            let first = time.first().map_or(0, Line::width) as u16;
            width.max(first.saturating_sub(1))
        } else {
            width
        };
        // A label that is wider than the column shows the symbol of a number
        // that the panel cannot show. The column never takes the width of a
        // label, and no panel cuts a number (ADR 0065).
        fit_labels(&mut value_labels, width, self.theme.muted);
        // ratatui gives no more than a third of the area inside the border to
        // the labels.
        let limit = if self.border {
            label_width_limit(area)
        } else {
            area.width / 3
        };
        pad_labels(
            &mut value_labels,
            width.min(limit),
            self.theme.muted,
            self.value_labels,
        );
        let alignment = match self.value_labels {
            LabelAlign::Left => Alignment::Left,
            LabelAlign::Right => Alignment::Right,
        };
        // A chart with no axis of time gives ratatui no time label, so
        // ratatui reserves no row for that axis. A chart with the time axis
        // inside the plot does the same (ADR 0168). A chart with the labels in
        // the line gives ratatui three blank labels. ratatui then reserves the
        // row of the line, and it counts no time label in the label column.
        // [`ChartParts::draw_in_the_line`] writes the labels, and it draws the
        // border over the row of the blank labels (ADR 0161 in
        // docs/contributor/adr).
        let time = if !self.reserves_the_rows_of_the_axis_of_time() {
            Vec::new()
        } else if in_line.is_some() {
            vec![Line::default(); 3]
        } else {
            time
        };
        ChartParts {
            block,
            border: self.border,
            x_axis: Axis::default()
                .style(self.theme.axis)
                .bounds(plot.x_bounds)
                .labels(time),
            y_axis: Axis::default()
                .style(self.theme.axis)
                .bounds(plot.y_bounds)
                .labels_alignment(alignment)
                .labels(value_labels),
            // A legend takes width from the chart. Hide the legend when the chart
            // holds one series only, or when the panel is too narrow.
            hide_legend: self.hides_the_legend(plot, area),
            inside: Inside::default(),
            in_line,
            axis_inside,
        }
    }

    /// Returns `true` when the chart writes its time labels in the line of the
    /// axis of time. A chart that draws no axis of time ignores the place of
    /// [`TimeSeriesPanel::time_label_place`].
    fn labels_in_the_line(&self) -> bool {
        self.time_label_place == TimeLabelPlace::InTheLine
            && self.reserves_the_rows_of_the_axis_of_time()
    }

    /// Returns `true` when the chart hides its legend. A legend takes width from
    /// the chart. The chart hides it when the chart holds one series only, or
    /// when the panel is too narrow.
    fn hides_the_legend(&self, plot: &Plot, area: Rect) -> bool {
        // The width inside the border decides, so a chart with no border
        // shows the legend of the chart of today in the same cells.
        self.legend != ChartLegend::Box || plot.series.len() < 2 || self.inner_width(area) < 28
    }

    /// Returns the parts of a chart with an axis inside the plot.
    ///
    /// ratatui draws an axis line and reserves the cells of the labels only for
    /// an axis that holds a label. The value axis holds none, so the plot
    /// starts at the first column inside the border.
    ///
    /// A chart of this form keeps the axis of time when it draws one. Its
    /// labels are empty lines, so ratatui reserves the line and the row of
    /// labels, and it writes no text. The chart writes the time labels itself. ratatui puts
    /// the first label to the left of the plot, but the plot starts at the
    /// border.
    ///
    /// The argument `value_labels` holds the labels of the axis of values,
    /// from the lower end to the upper end. The two ends come from that list.
    ///
    /// The argument `time` holds the labels of the axis of time twice. The
    /// second copy is `None` for a chart that writes the labels below the line.
    ///
    /// The parts hold no axis of time inside the plot.
    /// [`TimeSeriesPanel::parts_with_labels`] adds it.
    fn parts_inside(
        &self,
        plot: &Plot,
        block: Block<'a>,
        value_labels: &[Line<'static>],
        (time, in_line): (Vec<Line<'static>>, Option<Vec<Line<'static>>>),
        area: Rect,
    ) -> ChartParts<'a> {
        let with_time = self.reserves_the_rows_of_the_axis_of_time();
        let blank = vec![Line::default(); 3];
        ChartParts {
            block,
            border: self.border,
            x_axis: Axis::default()
                .style(self.theme.axis)
                .bounds(plot.x_bounds)
                .labels(if with_time { blank } else { Vec::new() }),
            y_axis: Axis::default().bounds(plot.y_bounds),
            hide_legend: self.hides_the_legend(plot, area),
            inside: Inside {
                form: self.axis,
                top: value_labels.last().cloned(),
                bottom: value_labels.first().cloned(),
                time: if with_time && in_line.is_none() {
                    time
                } else {
                    Vec::new()
                },
            },
            in_line,
            axis_inside: None,
        }
    }

    /// Returns the datasets of the series that the range names.
    ///
    /// ratatui joins each point of a dataset to the next point. Each run of a
    /// series therefore takes a dataset of its own, and no line crosses a
    /// hole. A dataset of one point still draws that point.
    ///
    /// The legend lists each dataset that holds a name. Only the first run of a
    /// series takes the name when `named` is true, so the legend lists each
    /// series once.
    ///
    /// The layer [`Layer::Identified`] gives a series the colour that
    /// [`series_id`] returns, and not the colour of the theme.
    fn datasets<'p>(
        &self,
        plot: &'p Plot,
        series: Range<usize>,
        layer: Layer,
        named: bool,
    ) -> Vec<Dataset<'p>> {
        plot.series
            .iter()
            .enumerate()
            .skip(series.start)
            .take(series.len())
            .flat_map(|(i, s)| {
                let floor = plot.base_of(s);
                let color = match layer {
                    Layer::Identified => series_id(i),
                    Layer::Line | Layer::Area => self.theme.series_color(i),
                };
                let marker = self.marker_of(plot).to_symbol();
                s.runs.iter().enumerate().map(move |(r, run)| {
                    let ds = Dataset::default()
                        .data(&s.points[run.clone()])
                        .marker(marker)
                        .style(Style::default().fg(color));
                    let ds = if named && r == 0 {
                        ds.name(s.name.clone())
                    } else {
                        ds
                    };
                    match layer {
                        // Fill the area from the line to the base of the
                        // series. The base is the bottom of the axis, or the
                        // zero line of a diverging chart.
                        Layer::Area => ds.graph_type(GraphType::Area).fill_to_y(floor),
                        Layer::Line | Layer::Identified => ds.graph_type(GraphType::Line),
                    }
                })
            })
            .collect()
    }

    /// Draws a filled chart of two series or more.
    ///
    /// ratatui draws each dataset as a layer, and a later layer replaces the
    /// glyph and the colour of each cell that it paints. A cell holds one
    /// colour, so no order of layers shows every series (ADR 0082 and ADR 0090
    /// in docs/contributor/adr). The panel therefore draws the series into
    /// scratch buffers through ratatui, and it then chooses one series for each
    /// cell (ADR 0096). A scratch buffer is a buffer that the panel draws into
    /// and does not show. Each scratch buffer starts blank, so the cells that
    /// the real buffer held before the draw change no choice. The function
    /// `owner` holds the choice.
    ///
    /// The draw holds `n + 4` charts for `n` series:
    ///
    /// - the reference;
    /// - one area chart for each series;
    /// - one chart of all the lines;
    /// - the blank frame;
    /// - the real frame.
    ///
    /// The argument `lower_from` holds the first row of the lower side of a
    /// diverging chart, and `None` for each other chart. A fill below the
    /// zero line grows down, so [`Drawn::paint_owners`] reads the rows of that
    /// side as a mirror shows them.
    fn render_composed(
        &self,
        parts: &ChartParts<'a>,
        plot: &Plot,
        lower_from: Option<u16>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let draw = |datasets: Vec<Dataset<'_>>| parts.scratch(datasets, area);
        let count = plot.series.len();
        // The legend datasets hold the name and the colour of a series and no
        // point. The frame chart then draws the border, the axes, the labels,
        // and the legend.
        let legend = || {
            plot.series
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    Dataset::default()
                        .style(Style::default().fg(self.theme.series_color(i)))
                        .name(s.name.clone())
                })
                .collect::<Vec<_>>()
        };
        let drawn = Drawn {
            empty: draw(Vec::new()),
            frame: draw(legend()),
            areas: (0..count)
                .map(|k| draw(self.datasets(plot, k..k + 1, Layer::Area, false)))
                .collect(),
            lines: draw(self.datasets(plot, 0..count, Layer::Identified, false)),
            lower_from,
        };
        parts.chart(legend()).render(area, buf);
        drawn.paint_owners(buf, area);
    }

    /// Draws a stacked chart of two series or more.
    ///
    /// Series `k` of the plot holds the upper edge of band `k`
    /// ([`stack_plot`]). The panel draws the area of each band into a scratch
    /// buffer: the edge of the band, filled down to the base of the stack. The
    /// areas therefore lie one inside the other. [`Stack::paint`] then chooses
    /// the dots and the colour of each cell. ADR 0140 in docs/contributor/adr
    /// states the rules.
    ///
    /// The draw holds `n + 3` charts for `n` series:
    ///
    /// - the reference;
    /// - the blank frame, which holds the legend;
    /// - one area chart for each series;
    /// - the real frame.
    fn render_stacked(&self, parts: &ChartParts<'a>, plot: &Plot, area: Rect, buf: &mut Buffer) {
        let draw = |datasets: Vec<Dataset<'_>>| parts.scratch(datasets, area);
        let stack = Stack {
            empty: draw(Vec::new()),
            frame: draw(self.legend_datasets(plot)),
            areas: (0..plot.series.len())
                .map(|k| draw(self.datasets(plot, k..k + 1, Layer::Area, false)))
                .collect(),
            marker: self.marker_of(plot),
        };
        parts.chart(self.legend_datasets(plot)).render(area, buf);
        stack.paint(buf, area, &|k| self.theme.series_color(k));
    }

    /// Draws a chart as a line of box drawing characters.
    ///
    /// The markers [`Marker::Line`] and [`Marker::HeavyLine`] draw through
    /// this method, and not through the canvas of ratatui, which draws dots.
    /// The `Chart` of ratatui still draws the border, the axes, the labels, and
    /// the legend (ADR 0008 in docs/contributor/adr). The method then writes the
    /// characters of each series into the cells of the plot. ADR 0123 in
    /// docs/contributor/adr states the rules:
    ///
    /// - A column of the plot holds one point of each series. The value of a
    ///   column is the largest value of its step ([`levels`]).
    /// - The panel draws no fill, whatever [`TimeSeriesPanel::filled`] holds.
    /// - A later series replaces each cell that an earlier series drew. No
    ///   stacked chart draws through this method (ADR 0210).
    /// - A cell of the legend keeps its text.
    /// - A chart of one series with a gradient colours each cell by the height
    ///   of its row. A plot of one row colours each cell by the value of its
    ///   column.
    ///
    /// The `cells` argument holds the columns and the rows of the plot.
    fn render_line(
        &self,
        plot: &Plot,
        parts: &ChartParts<'a>,
        cells: (&Range<u16>, &Range<u16>),
        gradient: Option<&AxisGradient>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let legend = self.legend_datasets(plot);
        parts.chart(legend).render(area, buf);
        let (Some(set), (columns, rows)) = (line_set(self.marker_of(plot)), cells) else {
            return;
        };
        let count = usize::from(columns.end.saturating_sub(columns.start));
        let height = rows.end.saturating_sub(rows.start);
        // A legend lies over the plot. A cell that differs from the same cell
        // of the chart with no legend belongs to the legend.
        let (with, without) = if parts.hide_legend {
            (None, None)
        } else {
            (
                Some(parts.scratch(self.legend_datasets(plot), area)),
                Some(parts.scratch(Vec::new(), area)),
            )
        };
        let writable = |x: u16, y: u16| match (&with, &without) {
            (Some(with), Some(without)) => with[(x, y)] == without[(x, y)],
            _ => true,
        };
        let [x0, x1] = plot.x_bounds;
        // A cell can hold 2 columns of dots of the grid of time
        // ([`TimeSeriesPanel::grid_marker`]). A column of dots before the plot
        // lies in a cell before the plot, so the division takes the floor.
        let per_cell = i64::from(self.grid_subcells(plot));
        let last = (count as i64 * per_cell - 1).max(0) as f64;
        let column_of = |x: f64| {
            if x1 > x0 {
                (((x - x0) / (x1 - x0) * last).round() as i64).div_euclid(per_cell)
            } else {
                0
            }
        };
        for (k, series) in plot.series.iter().enumerate() {
            let runs: Vec<Vec<(i64, f64)>> = series
                .runs
                .iter()
                .map(|run| {
                    series.points[run.clone()]
                        .iter()
                        .map(|&(x, value)| (column_of(x), value))
                        .collect()
                })
                .collect();
            let found = levels(&runs, count, height, plot.y_bounds);
            let colour = |y: u16, level: Level| match gradient {
                Some(gradient) if height == 1 => terminal_color(gradient.color_at(level.value)),
                Some(gradient) => terminal_color(row_colour(y, rows, plot.y_bounds, gradient)),
                None => self.theme.series_color(k),
            };
            draw_line(buf, columns, rows, &found, set, &writable, &colour);
        }
    }

    /// Returns the datasets that hold the name and the colour of each series
    /// and no point. A chart that draws them shows the legend and no data.
    ///
    /// The legend of a stacked chart names the top band first. Its order is
    /// then the order of the bands on the screen (ADR 0140 in
    /// docs/contributor/adr).
    fn legend_datasets(&self, plot: &Plot) -> Vec<Dataset<'static>> {
        let named = |(i, s): (usize, &Series)| {
            Dataset::default()
                .style(Style::default().fg(self.theme.series_color(i)))
                .name(s.name.clone())
        };
        let all = plot.series.iter().enumerate();
        if plot.stacked {
            all.rev().map(named).collect()
        } else {
            all.map(named).collect()
        }
    }

    /// Returns the gradient of this chart on its axis of values, or `None`
    /// when the chart draws no gradient.
    ///
    /// A chart draws no gradient in each of these four conditions:
    ///
    /// - the caller stated no gradient, with [`TimeSeriesPanel::gradient`] or
    ///   in the field `gradient` of [`PanelOptions`];
    /// - the chart draws two series or more, so each series keeps its colour;
    /// - the chart stacks its series, so each band keeps the colour of its
    ///   series;
    /// - [`Gradient::check`] rejects the gradient.
    ///
    /// A panel that shows bits states its levels in bits. The method divides
    /// them by 8 before it compares them with the axis, which holds bytes.
    fn gradient_of(&self, plot: &Plot) -> Option<AxisGradient> {
        if plot.series.len() != 1 || plot.stacked {
            return None;
        }
        let gradient = self.gradient.or(self.options.gradient)?;
        self.options
            .gradient_on(gradient, &plot.config, plot.y_bounds)
    }

    /// Draws a chart of one series, and colours each data cell by its height.
    ///
    /// The `settled` argument holds the plot and the parts of its chart. It
    /// also holds the cells of the plot, when the panel already drew a probe
    /// for them.
    ///
    /// The method draws the chart into the real buffer as a chart with no
    /// gradient does, so each symbol stays the same. It then changes the
    /// colour of each data cell. A data cell is a cell that the chart with the
    /// series draws in another way than the chart with no dataset. The method
    /// finds those cells in two scratch buffers, as the chart of several
    /// series does (ADR 0096 in docs/contributor/adr). The border, the axes,
    /// and the labels hold no data cell, so they keep their colours. A chart
    /// of one series draws no legend, so no cell of a legend is in the way.
    ///
    /// The draw holds 4 charts: the reference, the probe of the cells of the
    /// plot, the scratch chart of the series, and the real chart. A chart on
    /// the grid of time already holds that probe, so it draws no more. ADR
    /// 0102 in docs/contributor/adr states the rule.
    fn render_gradient(
        &self,
        settled: &Settled<'a>,
        layer: Layer,
        gradient: &AxisGradient,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let (parts, plot) = (&settled.parts, &settled.plot);
        let datasets = || self.datasets(plot, 0..plot.series.len(), layer, true);
        // A chart on the grid of time already holds the cells of its plot.
        let cells = settled
            .probed
            .clone()
            .unwrap_or_else(|| plot_cells(parts, plot, area));
        let empty = parts.scratch(Vec::new(), area);
        let drawn = parts.scratch(datasets(), area);
        parts.chart(datasets()).render(area, buf);
        let Some((_, rows)) = cells else {
            return;
        };
        // A plot of one row colours each cell by the value of that cell. A
        // plot of 2 rows or more colours each row (ADR 0117 and ADR 0109 in
        // docs/contributor/adr).
        let values = (rows.len() == 1)
            .then(|| self.values_of_one_row(parts, plot, &empty, area, rows.start));
        for y in rows.clone() {
            let row = terminal_color(row_colour(y, &rows, plot.y_bounds, gradient));
            for x in area.left()..area.right() {
                let colour = match &values {
                    Some(values) => {
                        let at = usize::from(x - area.left());
                        match values.get(at).copied().flatten() {
                            Some(value) => terminal_color(gradient.color_at(value)),
                            None => continue,
                        }
                    }
                    None => row,
                };
                let at = empty.index_of(x, y);
                let (data, plain) = (&drawn.content()[at], &empty.content()[at]);
                // A data cell holds a colour that the chart with no dataset
                // does not hold. A marker of half blocks holds the upper half
                // of a cell in the foreground, and the lower half in the
                // background. The gradient colours each part that the series
                // changed, and it leaves every other cell as it is.
                if data.fg != plain.fg {
                    buf[(x, y)].set_fg(colour);
                }
                if data.bg != plain.bg {
                    buf[(x, y)].set_bg(colour);
                }
            }
        }
    }

    /// Returns the value of each cell of the plot row of a chart of one row.
    ///
    /// The list holds one item for each cell of the area, from the left edge
    /// of the area. A cell outside the plot has no value. The method finds the
    /// columns of the plot with a probe. It places each point of the series in a
    /// column of dots, as ratatui does. [`values_of_cells`] then gives the value
    /// of each cell. A cell that holds a line and no point has the value
    /// of the nearest cell on its left ([`carry_values`]). A cell before the
    /// first point of the plot has the value of the nearest point before the
    /// plot.
    fn values_of_one_row(
        &self,
        parts: &ChartParts<'a>,
        plot: &Plot,
        empty: &Buffer,
        area: Rect,
        row: u16,
    ) -> Vec<Option<f64>> {
        let mut values = vec![None; usize::from(area.width)];
        let [x0, x1] = plot.x_bounds;
        let middle = (plot.y_bounds[0] + plot.y_bounds[1]) / 2.0;
        let ends = [(x0, middle), (x1, middle)];
        let probe = parts.scratch(
            vec![
                Dataset::default()
                    .data(&ends)
                    .marker(Marker::Block.to_symbol())
                    .graph_type(GraphType::Line),
            ],
            area,
        );
        let columns: Vec<u16> = (area.left()..area.right())
            .filter(|&x| {
                let at = empty.index_of(x, row);
                probe.content()[at] != empty.content()[at]
            })
            .collect();
        let (Some(&left), Some(count), Some(series)) =
            (columns.first(), Some(columns.len()), plot.series.first())
        else {
            return values;
        };
        let sub = usize::from(self.marker_of(plot).horizontal_subcells());
        let dots = count * sub;
        let span = x1 - x0;
        let place = |x: f64| ((x - x0) * (dots.saturating_sub(1)) as f64 / span).round();
        let mut drawn = values_of_cells(
            count,
            sub,
            series.points.iter().filter_map(|&(x, value)| {
                let at = place(x);
                (at >= 0.0).then_some((at as usize, value))
            }),
        );
        // A point before the plot gives no cell its value. Each cell before
        // the first point of the plot takes the value of the nearest such
        // point. The line from that point crosses those cells, as in a small
        // chart (ADR 0158).
        let entering = series
            .points
            .iter()
            .rev()
            .find(|&&(x, _)| place(x) < 0.0)
            .map(|&(_, value)| value)
            .filter(|value| value.is_finite());
        if let Some(value) = entering {
            for cell in drawn.iter_mut().take_while(|cell| cell.is_none()) {
                *cell = Some(value);
            }
        }
        carry_values(&mut drawn);
        let from = usize::from(left - area.left());
        for (i, value) in drawn.into_iter().enumerate() {
            values[from + i] = value;
        }
        values
    }

    /// Draws a diverging chart.
    ///
    /// The method needs the count of the rows of the plot before it can put
    /// the zero line in the middle. ratatui selects the plot, so the method
    /// first draws the chart of today into scratch buffers and reads the rows
    /// there ([`plot_rows`]). It then mirrors the series that draw below the
    /// line ([`diverge`]), and it draws the chart through the same code as
    /// each other chart. ADR 0111 in docs/contributor/adr states the rules.
    ///
    /// The draw holds 1 chart more than the same chart with no zero line: the
    /// probe of the cells of the plot. A chart on the grid of time already
    /// holds that probe, so it draws no more.
    ///
    /// A diverging chart with one series on each side shares no cell, so it
    /// moves by one column of dots. Two series on one side can draw in one
    /// cell, and the chart then moves by whole cells (ADR 0113).
    fn render_diverging(
        &self,
        plot: Plot,
        now: f64,
        block: Block<'a>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let ends = self.ends_of(&plot);
        let (upper, zero, lower) = self.side_labels(&plot, &ends);
        // The chart takes the width of its label column from its widest
        // label. The first chart holds the same three texts as the last
        // chart, so both give the plot the same cells.
        let first = self.diverging_labels(3, upper.clone(), zero.clone(), lower.clone());
        let below = plot.series.iter().filter(|series| series.below).count();
        let shares_cells = below >= 2 || plot.series.len() - below >= 2;
        let Settled {
            plot,
            parts: first_parts,
            probed,
        } = self.settle(plot, shares_cells, now, area, &block, &|_| first.clone());
        let cells = probed.unwrap_or_else(|| plot_cells(&first_parts, &plot, area));
        let Some((columns, rows)) = cells else {
            // The area holds no row for a plot, so the chart draws its frame
            // alone.
            first_parts.chart(Vec::new()).render(area, buf);
            return first_parts.draw_ends(&None, area, buf);
        };
        let count = rows.end - rows.start;
        let marker = self.marker_of(&plot);
        let axis = DotAxis::new(count, marker.vertical_subcells());
        let mut plot = plot;
        let mut clipped = self.clip(&mut plot, &|series| {
            if series.below { ends.lower } else { ends.upper }
        });
        // A plot of one row holds the upper side alone, so a value of the
        // lower side draws in no cell. Its mark would colour a cell of the
        // upper side (ADR 0157 in docs/contributor/adr).
        if diverging::side_rows(count).1 == 0 {
            clipped.retain(|&(_, below)| !below);
        }
        let mut diverged = diverge(&plot, &ends, &axis);
        // A value past the end of its side fills that side up to the edge of
        // the plot. The end of a side can lie below a value when the panel
        // states `max`.
        if self.filled && !marker.is_line() {
            diverged.cut_to_the_axis();
        }
        let cells = Some((columns.clone(), rows.clone()));
        let labels = self.diverging_labels(count, upper.clone(), zero.clone(), lower.clone());
        let mut parts = self.parts_with_labels(&diverged, now, area, block, labels);
        // A chart with an axis inside the plot writes the end of each side.
        // The zero line gets no label.
        if self.axis != ChartAxis::Full {
            let text = |end: &Option<String>| {
                end.clone()
                    .map(|text| Line::from(Span::styled(text, self.theme.muted)))
            };
            // A plot of one row holds the upper side alone, and it shows the
            // text of the zero line when that side holds no end.
            let top = if count == 1 {
                text(&Some(upper.clone().unwrap_or_else(|| zero.clone())))
            } else {
                text(&upper)
            };
            parts.inside.top = top;
            parts.inside.bottom = text(&lower);
        }
        // A line marker draws each side with the same rule, and it draws no
        // fill (ADR 0123 in docs/contributor/adr).
        if marker.is_line() {
            self.render_line(&diverged, &parts, (&columns, &rows), None, area, buf);
            self.mark_clipped(&clipped, &parts, &diverged, &cells, area, buf);
            return parts.draw_ends(&cells, area, buf);
        }
        if self.filled && diverged.series.len() >= 2 {
            let (above, _) = diverging::side_rows(count);
            self.render_composed(&parts, &diverged, Some(rows.start + above), area, buf);
        } else {
            let layer = if self.filled {
                Layer::Area
            } else {
                Layer::Line
            };
            let datasets = self.datasets(&diverged, 0..diverged.series.len(), layer, true);
            parts.chart(datasets).render(area, buf);
        }
        self.mark_clipped(&clipped, &parts, &diverged, &cells, area, buf);
        parts.draw_ends(&cells, area, buf);
    }

    /// Returns the points to draw, and the present moment.
    ///
    /// The method returns `None` when the panel draws no chart. A panel draws
    /// no chart in each of these three conditions:
    ///
    /// - the data source has not answered;
    /// - the data source returned an error;
    /// - the result holds no value.
    ///
    /// The present moment comes from the window that the caller states. A
    /// caller that states no window says that its newest point is the present
    /// moment. A program that draws live data holds that promise.
    fn plot(&self) -> Option<(Plot, f64)> {
        #[cfg(test)]
        PLOTS_BUILT.with(|count| count.set(count.get() + 1));
        let PanelData::Frames(frames) = self.data else {
            return None;
        };
        let mut plot = collect(frames)?;
        // A stacked chart draws the sum of the series below each band. A
        // diverging chart does not stack, because each of its sides starts at
        // the zero line (ADR 0140 in docs/contributor/adr).
        if self.stacks(&plot) {
            plot = stack_plot(&plot);
        }
        // The axis of values has round ends, so that it scales again only when
        // the data passes a round number. A percentile of the values can lower
        // the top (ADR 0157 in docs/contributor/adr). A chart with state keeps
        // that top from frame to frame (ADR 0167). A diverging chart takes
        // the percentile of each side in `Ends::of`.
        let format = self.options.format_for(&plot.config);
        let at = self.top_value(&plot);
        plot.y_bounds = round_ends(&plot, at, self.rule_of(false), &format);
        // A limit that the panel states wins over the data source, and over the
        // data. The meter panels follow the same order.
        let (min, max) = self.options.limits_of_panel(&plot.config);
        apply_limits(&mut plot, min, max);
        let now = match self.window {
            Some(window) => {
                cover_window(&mut plot, window);
                window.now as f64
            }
            None => plot.x_bounds[1],
        };
        Some((plot, now))
    }
}

#[cfg(test)]
thread_local! {
    /// The count of the calls of [`TimeSeriesPanel::plot`] on this thread. A
    /// test reads it to count the plots that one call builds. Each test runs
    /// on a thread of its own, so no other test changes the count.
    static PLOTS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Returns the count of the calls of [`TimeSeriesPanel::plot`] on this
/// thread.
#[cfg(test)]
fn plots_built() -> usize {
    PLOTS_BUILT.with(std::cell::Cell::get)
}

/// The points to draw, and the limits that the chart scales them against.
struct Plot {
    series: Vec<Series>,
    x_bounds: [f64; 2],
    /// The two moments that the labels of the axis of time name. A plot
    /// states them when its points hold the number of a column in place of a
    /// time. [`on_columns`] returns such a plot. A plot whose points hold a time
    /// states `None`, and the labels then name the two ends of `x_bounds`.
    label_bounds: Option<[f64; 2]>,
    y_bounds: [f64; 2],
    /// The smallest value and the largest value of the data. [`collect`]
    /// holds them before it adds any space. [`TimeSeriesPanel::plot`] reads
    /// them to find the round ends of the axis of values.
    data_y: [f64; 2],
    /// The smallest limit and the largest limit that a data source declares.
    declared_y: [Option<f64>; 2],
    /// The configuration that the first series states. A label of the axis of
    /// values takes its unit, its decimal places, its scale, and its form from
    /// this value. The panel wins where it states a field.
    config: FieldConfig,
    /// States whether the points stand on the axis of a diverging chart.
    /// [`diverge`] returns such a plot.
    diverged: bool,
    /// States whether each series holds the upper edge of a band of a stacked
    /// chart. [`stack_plot`] returns such a plot.
    stacked: bool,
}

impl Plot {
    /// Returns the place on the axis of values where the fill of a series
    /// starts.
    ///
    /// The fill of a chart starts at the bottom of the axis. The fill of a
    /// diverging chart starts at the zero line of the side of the series. The
    /// fill of a stacked chart starts at the base of the stack. The base is 0,
    /// or the bottom of the axis when that bottom lies above 0.
    fn base_of(&self, series: &Series) -> f64 {
        match (self.diverged, series.below) {
            (false, _) if self.stacked => self.y_bounds[0].max(0.0),
            (false, _) => self.y_bounds[0],
            (true, false) => UPPER_BASE,
            (true, true) => LOWER_BASE,
        }
    }

    /// Cuts the upper edge of each area to the ends of the axis of values.
    ///
    /// ratatui fills an area one pair of points at a time. It first cuts the
    /// line between the two points to the plot. It fills nothing for a line
    /// that lies wholly above the top of the axis. The band of a stack
    /// whose sum passes the top would then leave a hole in place of a fill up
    /// to the top. [`cut_edge`] holds the rule that keeps that fill. The
    /// panel calls this method on a chart that draws areas, after it knows
    /// the ends of the axis. ADR 0192 in `docs/contributor/adr` records the
    /// rule.
    fn cut_to_the_axis(&mut self) {
        let bounds = self.y_bounds;
        for k in 0..self.series.len() {
            let base = self.base_of(&self.series[k]);
            let series = &mut self.series[k];
            if let Some(cut) = cut_edge(&series.points, &series.runs, bounds, base) {
                series.points = cut.points;
                series.runs = cut.runs;
            }
        }
    }
}

/// Returns the points and the runs of the upper edge of an area, cut to the
/// ends of the axis of values.
///
/// The area of a series lies between its edge and its base. `bounds` holds
/// the bottom and the top of the axis. The function applies these rules to
/// each end of the axis that the base does not lie on:
///
/// 1. A line between two points that crosses the end gets a new point where
///    it crosses. The shape of the edge inside the plot stays the same.
/// 2. A point that lies past the end moves onto the end. The area then fills
///    the plot up to that end, as the area of the true value does.
///
/// An end that the base lies on keeps each point past it. The area of such a
/// point lies outside the plot, so ratatui draws nothing for it. A point on
/// that end would draw one row of dots, and no area holds those dots.
///
/// A new point keeps the run of its two points. A run of one point stays a
/// run of one point.
///
/// The function returns `None` when no point lies past an end that it cuts.
/// The edge then stays as it is, and the function allocates nothing. It also
/// returns `None` for an axis that has no height.
fn cut_edge(
    points: &[(f64, f64)],
    runs: &[Range<usize>],
    [bottom, top]: [f64; 2],
    base: f64,
) -> Option<Runs> {
    if top.partial_cmp(&bottom) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let base = base.clamp(bottom, top);
    // The ends that the edge cuts. The base lies on the other end, or between
    // the two ends.
    let ends = [
        (bottom != base).then_some(bottom),
        (top != base).then_some(top),
    ];
    let moved = |y: f64| match ends {
        [_, Some(top)] if y > top => top,
        [Some(bottom), _] if y < bottom => bottom,
        _ => y,
    };
    if points.iter().all(|&(_, y)| moved(y) == y) {
        return None;
    }
    let mut cut = Vec::with_capacity(points.len() + 2 * runs.len());
    let mut cut_runs = Vec::with_capacity(runs.len());
    for run in runs {
        let Some(run_points) = points.get(run.clone()) else {
            continue;
        };
        let start = cut.len();
        let mut before: Option<(f64, f64)> = None;
        for &(x, y) in run_points {
            if let Some((x0, y0)) = before {
                // The places where the line from the point before crosses an
                // end, in the order of time. A line that crosses both ends
                // crosses the end nearer to its first point first.
                let mut crossings = ends.map(|end| {
                    end.filter(|end| (y0 - end) * (y - end) < 0.0)
                        .map(|end| ((end - y0) / (y - y0), end))
                });
                if let [Some(a), Some(b)] = crossings
                    && b.0 < a.0
                {
                    crossings = [Some(b), Some(a)];
                }
                for (share, end) in crossings.into_iter().flatten() {
                    cut.push((x0 + (x - x0) * share, end));
                }
            }
            cut.push((x, moved(y)));
            before = Some((x, y));
        }
        cut_runs.push(start..cut.len());
    }
    Some(Runs {
        points: cut,
        runs: cut_runs,
    })
}

/// One series of the chart.
struct Series {
    name: String,
    /// The shorter forms of the name, from the longest to the shortest. The
    /// column states them in [`FieldConfig::short_names`].
    shorter: Vec<String>,
    /// Each point of the series that holds a value, in the order of the column.
    points: Vec<(f64, f64)>,
    /// The runs of the series. Each run is a range of `points`.
    runs: Vec<Range<usize>>,
    /// States whether a diverging chart draws the series below its zero line.
    /// The column states it in [`FieldConfig::below`].
    below: bool,
    /// The largest value that the data source declares for the column.
    declared_max: Option<f64>,
}

/// Returns the newest value of a series: the value of its latest moment.
///
/// A series with a hole in its newest column gives its newest value that
/// exists. The header of a strip chart, its total, and the legend in the top
/// border of a panel all read this value.
fn newest(series: &Series) -> Option<f64> {
    series
        .points
        .iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|point| point.1)
}

/// Reads the frames and returns the points to draw.
///
/// A hole is a value of `None`, or a value that is not finite. The function
/// removes each hole, and it does not replace a hole with a zero. It cuts each
/// series at its holes. A run is the stretch of points between two holes. The
/// panel draws each run as a line of its own, so the line stops at each hole.
/// A reader therefore sees no line across a hole, and no fall to the bottom of
/// the chart.
///
/// The panel later joins two runs that leave no column of dots empty between
/// them ([`join_runs`]).
///
/// A gap in time between two values is not a hole. The line joins those two
/// values. ADR 0069 in `docs/contributor/adr` states the reason.
///
/// The function returns `None` if the frames hold no value to draw.
fn collect(frames: &[Frame]) -> Option<Plot> {
    let mut series = Vec::new();
    let mut x: Option<(f64, f64)> = None;
    let mut y: Option<(f64, f64)> = None;
    let mut config = FieldConfig::default();
    // A data source can state the limits of a value. A share of use runs from
    // 0 to 100, whatever the data holds today.
    let mut declared_min: Option<f64> = None;
    let mut declared_max: Option<f64> = None;

    for frame in frames {
        // The chart skips a frame with no time column, and a frame with no column
        // of numbers. It also skips a frame where a column of numbers and the time
        // column hold different numbers of rows. The runtime of a dashboard already
        // returned an error for such a frame of two lengths. The frame therefore
        // reaches this loop only from a program that gives frames to the panel
        // directly.
        let Ok((stamps, numeric)) = frame.time_series() else {
            continue;
        };
        for field in numeric {
            if let Some(low) = field.config.min {
                declared_min = Some(declared_min.map_or(low, |m: f64| m.min(low)));
            }
            if let Some(high) = field.config.max {
                declared_max = Some(declared_max.map_or(high, |m: f64| m.max(high)));
            }
            let values = field.values.as_f64().unwrap_or(&[]);
            let mut points = Vec::with_capacity(values.len());
            let mut runs = Vec::new();
            let mut start = 0;
            for (t, v) in stamps.iter().zip(values) {
                let Some(v) = v.filter(|v| v.is_finite()) else {
                    // A hole ends the run that comes before it.
                    if points.len() > start {
                        runs.push(start..points.len());
                    }
                    start = points.len();
                    continue;
                };
                let (tf, vf) = (*t as f64, v);
                x = Some(match x {
                    None => (tf, tf),
                    Some((lo, hi)) => (lo.min(tf), hi.max(tf)),
                });
                y = Some(match y {
                    None => (vf, vf),
                    Some((lo, hi)) => (lo.min(vf), hi.max(vf)),
                });
                points.push((tf, vf));
            }
            if points.len() > start {
                runs.push(start..points.len());
            }
            if !points.is_empty() {
                if series.is_empty() {
                    config = field.config.clone();
                }
                series.push(Series {
                    name: field.display_name(),
                    shorter: field.config.short_names.clone(),
                    points,
                    runs,
                    below: field.config.below == Some(true),
                    declared_max: field.config.max,
                });
            }
        }
    }

    let (x0, mut x1) = x?;
    let (y0, y1) = y?;
    let data_y = [y0, y1];
    // A range that has no width would make the chart divide by zero.
    if (x1 - x0).abs() < f64::EPSILON {
        x1 = x0 + 1.0;
    }
    let declared_y = [declared_min, declared_max];
    Some(Plot {
        series,
        x_bounds: [x0, x1],
        label_bounds: None,
        y_bounds: padded_bounds(data_y, declared_y),
        data_y,
        declared_y,
        config,
        diverged: false,
        stacked: false,
    })
}

/// Returns the ends of the axis of values from the ends of the data and the
/// limits that a data source declares.
///
/// [`TimeSeriesPanel::plot`] replaces these ends with round ends. It keeps
/// them when the round ends have no height ([`round_ends`]).
fn padded_bounds(data_y: [f64; 2], declared: [Option<f64>; 2]) -> [f64; 2] {
    let [mut y0, mut y1] = data_y;
    // A range that has no height would make the chart divide by zero.
    if (y1 - y0).abs() < f64::EPSILON {
        y0 -= 0.5;
        y1 += 0.5;
    }
    // A limit that the data source states wins over the data. An axis of a
    // share of use therefore reaches 100, and it does not stop at the largest
    // value that the machine happened to reach. The data still widens the axis
    // when a value passes the limit.
    match declared[1] {
        Some(high) => y1 = y1.max(high),
        None => {
            // Add space above the largest value, so that the peak does not
            // touch the top border.
            y1 += (y1 - y0) * 0.05;
        }
    }
    match declared[0] {
        Some(low) => y0 = y0.min(low),
        None => {
            if y0 > 0.0 {
                y0 = (y0 - (y1 - y0) * 0.05).max(0.0);
            }
        }
    }
    [y0, y1]
}

/// Returns the plot of a stacked chart.
///
/// Series `k` of the result holds the upper edge of band `k`, which is the
/// sum of the series `0` to `k`. [`bands::stack`] adds the series, and it
/// states the rules of a hole, of a value below 0, and of two series on
/// different moments. Each series keeps its name and its place, so it keeps
/// its colour.
///
/// The data of the axis of values runs from 0 to the largest sum. The axis
/// therefore starts at 0, and it covers the whole stack. A limit that a data
/// source declares holds as for each other chart.
fn stack_plot(plot: &Plot) -> Plot {
    let runs: Vec<Runs> = plot
        .series
        .iter()
        .map(|s| Runs {
            points: s.points.clone(),
            runs: s.runs.clone(),
        })
        .collect();
    let edges = bands::stack(&runs);
    let top = edges
        .iter()
        .flat_map(|edge| edge.points.iter().map(|point| point.1))
        .fold(0.0, f64::max);
    let series = plot
        .series
        .iter()
        .zip(edges)
        .map(|(s, edge)| Series {
            name: s.name.clone(),
            shorter: s.shorter.clone(),
            points: edge.points,
            runs: edge.runs,
            below: s.below,
            declared_max: s.declared_max,
        })
        .collect();
    let data_y = [0.0, top];
    Plot {
        series,
        x_bounds: plot.x_bounds,
        label_bounds: plot.label_bounds,
        y_bounds: padded_bounds(data_y, plot.declared_y),
        data_y,
        declared_y: plot.declared_y,
        config: plot.config.clone(),
        diverged: false,
        stacked: true,
    }
}

/// The largest value that each side of a diverging chart shows.
///
/// A side that holds no value has no end.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ends {
    /// The end of the side above the zero line.
    upper: Option<f64>,
    /// The end of the side below the zero line.
    lower: Option<f64>,
}

impl Ends {
    /// Returns the end of each side of a plot.
    ///
    /// Each side has a scale of its own. The argument `max` holds the field
    /// `max` of the panel, which is the end of both sides.
    /// [`diverging::side_end`] holds the rule of one side. A value below 0
    /// has no size, so it counts as 0.
    ///
    /// The argument `at` returns the value at the percentile of the values
    /// of a side, or `None` when no percentile sets the end. The argument of
    /// `at` is `true` for the lower side. A percentile below the largest value
    /// of its side gives a second end. The argument `rule` gives the rule of
    /// that end for each side: the round number above the percentile
    /// (ADR 0157), or the rule of a chart with state (ADR 0167). The side then
    /// takes the smaller of the two ends. The percentile can therefore lower
    /// the end of a side, and it never raises it. Both records are in
    /// `docs/contributor/adr`.
    fn of(
        plot: &Plot,
        max: Option<f64>,
        at: &dyn Fn(bool) -> Option<f64>,
        rule: &dyn Fn(bool) -> PercentileRule,
        format: &NumberFormat<'_>,
    ) -> Self {
        let end = |below: bool| {
            let side = || plot.series.iter().filter(move |s| s.below == below);
            let largest = side_largest(plot, below);
            let round = |value| round_up(value, format);
            let declared = side().filter_map(|s| s.declared_max).reduce(f64::max);
            let end = diverging::side_end(largest, declared, max, &round);
            if let (Some(largest), Some(at)) = (largest, at(below))
                && at < largest
            {
                let by_rule = |value| percentile_top(value, rule(below), format);
                let by_percentile = diverging::side_end(Some(at), None, None, &by_rule);
                return end.zip(by_percentile).map(|(end, by)| end.min(by));
            }
            end
        };
        Self {
            upper: end(false),
            lower: end(true),
        }
    }
}

/// Returns the largest value of one side of the plot of a diverging chart, or
/// `None` for a side that holds no value. A value below 0 has no size, so it counts as 0.
/// The argument `below` is `true` for the lower side.
fn side_largest(plot: &Plot, below: bool) -> Option<f64> {
    plot.series
        .iter()
        .filter(|series| series.below == below)
        .flat_map(|series| series.points.iter().map(|(_, v)| v.max(0.0)))
        .reduce(f64::max)
}

/// Returns the ends of the axis of values of a chart that does not diverge.
///
/// [`axis_ends`] holds the rule of the round ends. A limit that the data
/// source declares wins over the data until a value passes it, as it did
/// before the round ends. The data source declares a limit for a share of
/// use, which runs from 0 to 100 whatever the data holds. The function keeps
/// the ends that [`collect`] found when the round ends have no height.
///
/// The argument `at` holds the value at the percentile of the values, when a
/// percentile sets the top ([`TimeSeriesPanel::max_percentile`]). A
/// percentile below the largest value gives a second top with
/// [`percentile_ends`], by the rule `rule`. The axis takes the smaller of the
/// two tops. The percentile can therefore lower the top below a limit
/// that a data source declares, and it never raises the top. A percentile
/// that is not below the largest value changes nothing. ADR 0157 and ADR 0167
/// in `docs/contributor/adr` state the rules.
fn round_ends(
    plot: &Plot,
    at: Option<f64>,
    rule: PercentileRule,
    format: &NumberFormat<'_>,
) -> [f64; 2] {
    let [mut bottom, mut top] = axis_ends(plot.data_y, format);
    if let Some(limit) = plot.declared_y[1].filter(|limit| *limit >= plot.data_y[1]) {
        top = limit;
    }
    if let Some(at) = at.filter(|at| *at < plot.data_y[1]) {
        top = top.min(percentile_ends(plot.data_y, at, rule, format)[1]);
    }
    if let Some(limit) = plot.declared_y[0] {
        bottom = bottom.min(limit);
    }
    if top > bottom {
        [bottom, top]
    } else {
        plot.y_bounds
    }
}

/// Returns the plot of a diverging chart.
///
/// The function mirrors each series that draws below the zero line. It puts
/// each value on the axis of `axis`, which counts in rows of dots, so the two
/// sides share no cell. [`DotAxis`] states that axis. The numbers of the
/// frames do not change.
///
/// A plot of one row holds no lower side. A series that draws below the line
/// then keeps its name and loses its points.
fn diverge(plot: &Plot, ends: &Ends, axis: &DotAxis) -> Plot {
    let series = plot
        .series
        .iter()
        .map(|s| {
            let end = if s.below { ends.lower } else { ends.upper };
            let place = |value: f64| match (s.below, end) {
                (false, Some(end)) => Some(axis.upper(value, end)),
                (true, Some(end)) => axis.lower(value, end),
                (_, None) => None,
            };
            let points: Vec<(f64, f64)> = s
                .points
                .iter()
                .filter_map(|&(time, value)| Some((time, place(value)?)))
                .collect();
            // Each point of a side that has a row keeps its place in the
            // list, so each run keeps its range.
            let runs = if points.len() == s.points.len() {
                s.runs.clone()
            } else {
                Vec::new()
            };
            Series {
                name: s.name.clone(),
                shorter: s.shorter.clone(),
                points,
                runs,
                below: s.below,
                declared_max: s.declared_max,
            }
        })
        .collect();
    Plot {
        series,
        x_bounds: plot.x_bounds,
        label_bounds: plot.label_bounds,
        y_bounds: axis.bounds(),
        data_y: plot.data_y,
        declared_y: plot.declared_y,
        config: plot.config.clone(),
        diverged: true,
        stacked: false,
    }
}

/// Returns the labels of the axis that holds time.
///
/// Each label states the distance from the present moment to that place on the
/// axis. The `now` argument holds the present moment, in the same unit as the
/// two ends of the axis. A label of a place in the past therefore starts with a
/// minus sign, and a label of the present moment reads "now".
///
/// The function passes the distance between two labels to
/// [`format_from_now`], which selects the unit and the precision of the text
/// from that distance. Two labels of one axis therefore differ, unless the
/// axis has no width. An axis of no width names the present moment three
/// times, so each of the three labels then reads "now".
fn x_labels(bounds: [f64; 2], now: f64, style: Style) -> Vec<Line<'static>> {
    let step = (bounds[1] - bounds[0]).max(0.0) / 2.0;
    (0..3)
        .map(|i| {
            let at = bounds[0] + step * f64::from(i);
            let offset = (at - now).round() as i64;
            Line::from(Span::styled(
                format_from_now(offset, step.round() as i64),
                style,
            ))
        })
        .collect()
}

/// Returns the labels of the axis of time in the stated mode.
///
/// The mode [`TimeLabels::FromNow`] gives the labels of [`x_labels`]. The mode
/// [`TimeLabels::Clock`] gives the labels of [`clock_labels`], on the clock
/// `clock`.
fn axis_labels(
    mode: TimeLabels,
    clock: ClockZone<'_>,
    bounds: [f64; 2],
    now: f64,
    style: Style,
) -> Vec<Line<'static>> {
    match mode {
        TimeLabels::FromNow => x_labels(bounds, now, style),
        TimeLabels::Clock => clock_labels(clock, bounds, style),
    }
}

/// Returns the labels of the axis that holds time, as times of day.
///
/// Each label states the time of its place on the axis. The function reads no
/// present moment, so the labels stay the same while the axis stays the same.
/// [`ClockZone::label`] selects the form of the text from the width of the
/// axis, and it gives each label the offset of its own moment.
fn clock_labels(clock: ClockZone<'_>, bounds: [f64; 2], style: Style) -> Vec<Line<'static>> {
    let span = (bounds[1] - bounds[0]).max(0.0);
    let step = span / 2.0;
    (0..3)
        .map(|i| {
            let at = (bounds[0] + step * f64::from(i)).round() as i64;
            Line::from(Span::styled(clock.label(at, span.round() as i64), style))
        })
        .collect()
}

/// Widens the axis of time so that it covers the window and every point.
///
/// This function gives the axis of a chart that takes no grid of time.
/// [`TimeSeriesPanel::settle`] lists those charts. A chart on the grid of time
/// holds the window alone: a point outside the window is outside its plot, and
/// it does not widen the axis. ADR 0113 in docs/contributor/adr records that
/// rule, and [`on_columns`] holds it.
///
/// A chart with no grid draws the window that a person asked for, and not the
/// window that the data happens to cover. A data source can also return a
/// point just outside the window, because a data source aligns its points to a
/// grid of its own. Such a chart draws that point.
fn cover_window(plot: &mut Plot, window: TimeWindow) {
    plot.x_bounds[0] = plot.x_bounds[0].min(window.from as f64);
    plot.x_bounds[1] = plot.x_bounds[1].max(window.to as f64);
}

fn y_labels(bounds: [f64; 2], format: NumberFormat<'_>, style: Style) -> Vec<Line<'static>> {
    (0..3)
        .map(|i| {
            let v = bounds[0] + (bounds[1] - bounds[0]) * i as f64 / 2.0;
            Line::from(Span::styled(format.text(v), style))
        })
        .collect()
}

/// Returns the width that the labels need at the left edge of the chart.
///
/// The chart keeps one column of cells at the left edge, and it draws two kinds
/// of label there. The first kind is every label of the axis of values. The
/// second kind is the first label of the axis of time, which the chart draws
/// below that column. The chart puts the last character of that time label
/// below the axis of values. That label therefore needs one cell less than its
/// own width.
///
/// The argument `values` holds the width of the widest label of the axis of
/// values.
fn needed_label_width(
    plot: &Plot,
    time_labels: TimeLabels,
    clock: ClockZone<'_>,
    now: f64,
    values: u16,
) -> u16 {
    let bounds = plot.label_bounds.unwrap_or(plot.x_bounds);
    let first_time = axis_labels(time_labels, clock, bounds, now, Style::default())
        .first()
        .map_or(0, Line::width) as u16;
    values.max(first_time.saturating_sub(1))
}

/// Returns the widest column of labels that a chart of this area accepts.
///
/// The chart gives no more than a third of its width to the labels at the left
/// edge. It cuts a label that asks for more. The border of the panel takes two
/// cells of the area, and the chart measures the space inside that border.
fn label_width_limit(area: Rect) -> u16 {
    area.width.saturating_sub(2) / 3
}

/// Replaces each label that is wider than the label column with the symbol
/// [`MISSING`].
///
/// The column holds `width` cells, and it never takes the width of a label
/// (ADR 0161 in `docs/contributor/adr`). No panel cuts a number (ADR 0065), so
/// a label that does not fit shows the symbol in place of its number. A column
/// of 0 cells holds no symbol, so such a label is blank.
///
/// The function reads the text of a label with no space at its sides. A label
/// that a caller padded therefore counts its number alone. Each label then
/// holds its text alone, in the style of its text, and [`pad_labels`] pads
/// it again.
fn fit_labels(labels: &mut [Line<'static>], width: u16, style: Style) {
    for label in labels.iter_mut() {
        let text: String = label
            .spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect();
        let text = text.trim();
        let style = label
            .spans
            .iter()
            .find(|span| !span.content.trim().is_empty())
            .map_or(style, |span| span.style);
        let text = if Line::from(text).width() <= usize::from(width) {
            text
        } else if width > 0 {
            MISSING
        } else {
            ""
        };
        *label = Line::from(Span::styled(text.to_string(), style));
    }
}

/// Adds spaces to each label, until every label holds `width`.
///
/// The chart takes the width of the column of labels from the widest label. A
/// caller that pads the labels of two panels to one width therefore gives the
/// two charts one width. The function leaves a label that is wider than `width`
/// as it is.
///
/// The spaces stand on the side that is away from the alignment. A label that
/// the chart aligns at the right takes its spaces at the left. A label that the
/// chart aligns at the left takes its spaces at the right. Every label of one
/// panel then holds the same width, and the chart keeps its width under both
/// values of `align`.
fn pad_labels(labels: &mut [Line<'static>], width: u16, style: Style, align: LabelAlign) {
    for label in labels {
        let pad = usize::from(width).saturating_sub(label.width());
        if pad > 0 {
            let spaces = Span::styled(" ".repeat(pad), style);
            match align {
                LabelAlign::Right => label.spans.insert(0, spaces),
                LabelAlign::Left => label.spans.push(spaces),
            }
        }
    }
}

/// Moves the ends of the axis to the limits that the panel states.
///
/// The function ignores a limit that is not finite. It also ignores a pair of
/// limits that would leave the axis with no height, because the chart would
/// then divide by zero.
fn apply_limits(plot: &mut Plot, min: Option<f64>, max: Option<f64>) {
    let low = min.filter(|v| v.is_finite()).unwrap_or(plot.y_bounds[0]);
    let high = max.filter(|v| v.is_finite()).unwrap_or(plot.y_bounds[1]);
    if high > low {
        plot.y_bounds = [low, high];
    }
}

impl Widget for TimeSeriesPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &TimeSeriesPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The panel draws inside the buffer only. ADR 0070 in docs/contributor/adr
        // states this rule for each panel.
        let area = area.intersection(buf.area);
        if !self.border && self.labels_in_the_line() {
            return self.render_with_a_row_below(area, buf);
        }
        self.render_in(area, buf);
        self.draw_border_legend(area, buf);
    }
}

impl<'a> TimeSeriesPanel<'a> {
    /// Draws a chart with no border that writes its time labels in the line
    /// of the axis of time.
    ///
    /// ratatui reserves a row for the time labels below the line of the axis
    /// of time. A chart with a border gives ratatui the row of its bottom
    /// border for those labels (ADR 0142 in docs/contributor/adr). A chart with
    /// no border has no such row. The chart therefore draws into a scratch
    /// buffer that holds one more row below its area. It then copies each
    /// cell of its area, and it drops the row below. A chart that draws a
    /// message in place of a plot draws in its area alone.
    fn render_with_a_row_below(&self, area: Rect, buf: &mut Buffer) {
        let tall = Rect {
            height: area.height.saturating_add(1),
            ..area
        };
        if area.is_empty() || tall.bottom() == area.bottom() || self.plot_or_axes().is_none() {
            return self.render_in(area, buf);
        }
        let mut scratch = Buffer::empty(tall);
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                scratch[(x, y)] = buf[(x, y)].clone();
            }
        }
        self.render_in(tall, &mut scratch);
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                buf[(x, y)] = scratch[(x, y)].clone();
            }
        }
    }

    /// Writes the legend into the top border of the panel, for a panel that
    /// states [`ChartLegend::Border`].
    ///
    /// The panel takes this step after each other step. [`border_legend`]
    /// puts the legend in the cells of the line that the title leaves. The
    /// legend therefore writes over no other part. A chart with no
    /// border, a panel that draws nothing in its area, and a panel with no
    /// series write no legend. ADR 0159 in `docs/contributor/adr` states the
    /// rules.
    ///
    /// ratatui writes the title over the cells of the border. Each cell of
    /// the title therefore keeps each part of the style of the border that
    /// the title does not state, such as a background. The legend follows
    /// the same rule, so a border with a background draws the title and the
    /// legend on that background.
    fn draw_border_legend(&self, area: Rect, buf: &mut Buffer) {
        if self.legend != ChartLegend::Border || !self.border || !self.fits(area) {
            return;
        }
        let border = if self.focused {
            self.theme.border_focused
        } else {
            self.theme.border
        };
        let entries = self.border_entries();
        let Some((column, line)) =
            border_legend(self.title, &entries, area.width, self.theme, border)
        else {
            return;
        };
        let width = line.width() as u16;
        buf.set_line(area.x + column, area.y, &line, width);
    }

    /// Draws the axes of a chart with no series, and writes `no data` in the
    /// middle of the plot ([`TimeSeriesPanel::axes_with_no_series`]).
    fn render_no_series(
        &self,
        plot: Plot,
        now: f64,
        block: &Block<'a>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let mut settled = self.settle(plot, false, now, area, block, &|plot| {
            self.value_axis_labels(plot)
        });
        self.write_the_ends_of_a_short_plot(&mut settled, now, area, block);
        let parts = &settled.parts;
        let cells = settled
            .probed
            .clone()
            .unwrap_or_else(|| plot_cells(parts, &settled.plot, area));
        parts.chart(Vec::new()).render(area, buf);
        parts.draw_ends(&cells, area, buf);
        let Some((columns, rows)) = cells else {
            return;
        };
        let middle = rows.start + (rows.end - rows.start) / 2;
        // The text stands one row higher when the axis of time stands in the
        // middle row (ADR 0168 in docs/contributor/adr). Only a plot of 2 rows
        // puts the axis there, so the row above is the first row.
        let y = if parts.row_of_the_axis_inside(&rows) == Some(middle) {
            middle - 1
        } else {
            middle
        };
        Line::from(Span::styled(NO_DATA, self.theme.muted))
            .alignment(Alignment::Center)
            .render(
                Rect::new(columns.start, y, columns.end - columns.start, 1),
                buf,
            );
    }

    /// Draws the chart in an area that lies inside the buffer.
    fn render_in(&self, area: Rect, buf: &mut Buffer) {
        if !self.fits(area) {
            return;
        }

        let block = self.block(area);
        if let Err((message, style)) = frames_or_message(self.data, self.theme) {
            return render_message(block, message, style, area, buf);
        }

        let Some((plot, now)) = self.plot_or_axes() else {
            return render_message(block, NO_DATA, self.theme.muted, area, buf);
        };
        if plot.series.is_empty() {
            return self.render_no_series(plot, now, &block, area, buf);
        }

        if self.diverges(&plot) {
            return self.render_diverging(plot, now, block, area, buf);
        }

        // Two series can draw in one cell, so a chart of two series or more
        // moves by whole cells. A chart of one series moves by one column of
        // dots, except a plot of one row with a gradient (`place`).
        let several = plot.series.len() >= 2;
        let mut settled = self.settle(plot, several, now, area, &block, &|plot| {
            self.value_axis_labels(plot)
        });
        self.write_the_ends_of_a_short_plot(&mut settled, now, area, &block);
        let top = settled.plot.y_bounds[1];
        let clipped = self.clip(&mut settled.plot, &|_| Some(top));
        // An area fills up to the end of the axis where its edge passes that
        // end. A stacked chart is a filled chart, whatever `filled` holds, and
        // it draws with no line marker (ADR 0210 in docs/contributor/adr). A
        // line marker draws no fill (ADR 0123).
        let marker = self.marker_of(&settled.plot);
        if (self.filled || settled.plot.stacked) && !marker.is_line() {
            settled.plot.cut_to_the_axis();
        }
        let (plot, parts) = (&settled.plot, &settled.parts);
        if marker.is_line() {
            let gradient = self.gradient_of(plot);
            let cells = settled
                .probed
                .clone()
                .unwrap_or_else(|| plot_cells(parts, plot, area));
            match &cells {
                Some((columns, rows)) => {
                    self.render_line(plot, parts, (columns, rows), gradient.as_ref(), area, buf);
                }
                None => parts.chart(Vec::new()).render(area, buf),
            }
            self.mark_clipped(&clipped, parts, plot, &cells, area, buf);
            return parts.draw_ends(&cells, area, buf);
        }
        if plot.stacked && several {
            self.render_stacked(parts, plot, area, buf);
        } else if self.filled && several {
            self.render_composed(parts, plot, None, area, buf);
        } else {
            // A stacked chart is a filled chart, whatever `filled` holds.
            let layer = if self.filled || plot.stacked {
                Layer::Area
            } else {
                Layer::Line
            };
            match self.gradient_of(plot) {
                Some(gradient) => self.render_gradient(&settled, layer, &gradient, area, buf),
                None => {
                    let datasets = self.datasets(plot, 0..plot.series.len(), layer, true);
                    parts.chart(datasets).render(area, buf);
                }
            }
        }
        if self.axis != ChartAxis::Full
            || parts.in_line.is_some()
            || parts.axis_inside.is_some()
            || !clipped.is_empty()
        {
            let cells = settled
                .probed
                .clone()
                .unwrap_or_else(|| plot_cells(parts, plot, area));
            self.mark_clipped(&clipped, parts, plot, &cells, area, buf);
            parts.draw_ends(&cells, area, buf);
        }
    }
}

/// A plot on its last axis of time, with the parts of its chart.
///
/// [`TimeSeriesPanel::settle`] returns this value.
struct Settled<'a> {
    /// The points to draw. A plot on the grid of time holds the number of a
    /// column in place of each time.
    plot: Plot,
    /// The block, the axes, and the labels of the chart of `plot`.
    parts: ChartParts<'a>,
    /// The cells of the plot, when the panel drew a probe for them.
    probed: Option<PlotCells>,
}

/// The columns and the rows of the buffer that hold the plot of a chart. The
/// value is `None` for a chart that has no room for a plot.
type PlotCells = Option<(Range<u16>, Range<u16>)>;

/// The colour of the probe of [`plot_cells`]. No theme of the project holds
/// this colour.
const PROBE: Color = Color::Rgb(1, 254, 3);

/// Returns the columns and the rows of the buffer that hold the plot of a
/// chart.
///
/// The plot is the part of a chart that holds the data. ratatui selects that
/// part, and it tells no caller where the part lies. The function therefore
/// draws a probe into a scratch buffer: a chart with one line of blocks down
/// the first column of the plot and along its last row, in a colour of its
/// own. The columns and the rows that hold a block of that colour are the
/// columns and the rows of the plot.
///
/// The function returns `None` for a chart that has no room for a plot.
fn plot_cells(parts: &ChartParts<'_>, plot: &Plot, area: Rect) -> PlotCells {
    let ([x0, x1], [y0, y1]) = (plot.x_bounds, plot.y_bounds);
    let ends = [(x0, y1), (x0, y0), (x1, y0)];
    let probe = parts.scratch(
        vec![
            Dataset::default()
                .data(&ends)
                .marker(Marker::Block.to_symbol())
                .graph_type(GraphType::Line)
                .style(Style::default().fg(PROBE)),
        ],
        area,
    );
    let marked = |x: u16, y: u16| {
        let cell = &probe[(x, y)];
        cell.fg == PROBE && cell.symbol() == "█"
    };
    let in_row = |y: u16| (area.left()..area.right()).any(|x| marked(x, y));
    let in_column = |x: u16| (area.top()..area.bottom()).any(|y| marked(x, y));
    let top = (area.top()..area.bottom()).find(|&y| in_row(y))?;
    let bottom = (area.top()..area.bottom()).rev().find(|&y| in_row(y))?;
    let left = (area.left()..area.right()).find(|&x| in_column(x))?;
    let right = (area.left()..area.right()).rev().find(|&x| in_column(x))?;
    Some((left..right + 1, top..bottom + 1))
}

/// Returns the first column of each time label in the line of the axis of time.
///
/// The result holds `None` for a label that leaves.
///
/// The argument `widths` holds the widths of the first, the middle, and the
/// last label. The argument `columns` holds the columns of the plot. The
/// argument `gap` holds the count of the cells before the first label: 1
/// after the corner of the form full, and 0 at the border.
///
/// ADR 0142 in `docs/contributor/adr` states the rules:
///
/// - The first label starts `gap` cells after the first column of the plot.
///   The last label ends at the last column of the plot. The middle label
///   stands in the middle of the plot.
/// - A label needs one space on each side, inside the plot. The first label
///   needs no space before it at the border, and the last label needs no
///   space after it. A label and its spaces share no cell with another label
///   and its spaces.
/// - When the three labels do not fit, the middle label leaves. When the first
///   and the last label do not fit, the last label leaves. When the first label
///   does not fit alone, it leaves too. No label is cut (ADR 0065).
///
/// The code of today cuts the labels below the line in the same order: the
/// place of the middle label is the narrowest, and the first label stands in
/// the label column.
fn places_in_the_line(widths: [u16; 3], columns: Range<u16>, gap: u16) -> [Option<u16>; 3] {
    let (left, right) = (u32::from(columns.start), u32::from(columns.end));
    let span = right.saturating_sub(left);
    let [a, b, c] = widths.map(u32::from);
    let gap = u32::from(gap);
    // Each pair holds the first cell and the end of the cells that a label
    // and its spaces take.
    let first = (left, left + gap + a + 1);
    let middle = (span >= b)
        .then(|| left + (span - b) / 2)
        .filter(|&x| x > left)
        .map(|x| (x - 1, x + b + 1));
    let last = (span > c).then(|| (right - c - 1, right));
    let fits = |claim: &(u32, u32)| claim.0 >= left && claim.1 <= right;
    let apart = |one: (u32, u32), two: (u32, u32)| one.1 <= two.0;
    let at = |x: u32| u16::try_from(x).ok();
    if !fits(&first) {
        return [None; 3];
    }
    let first_at = at(left + gap);
    let last = last.filter(|claim| fits(claim) && apart(first, *claim));
    let Some(last) = last else {
        return [first_at, None, None];
    };
    let last_at = at(last.0 + 1);
    let middle = middle.filter(|claim| fits(claim) && apart(first, *claim) && apart(*claim, last));
    [first_at, middle.and_then(|claim| at(claim.0 + 1)), last_at]
}

/// Returns the two moments that the labels of a window name, or `None` for a
/// window that has no width.
///
/// A chart on the grid of time names the two ends of its window. A point
/// outside the window does not change a label.
fn window_labels(window: TimeWindow) -> Option<[f64; 2]> {
    (window.to > window.from).then_some([window.from as f64, window.to as f64])
}

/// Returns the plot whose points hold the number of a column of dots in place
/// of a time.
///
/// [`TimeColumns`] gives the column of each moment. The axis of time of the
/// result runs from column 0 to the last column of the plot. ratatui then
/// puts each point in its own column, and the line between two columns
/// depends on those two points alone. A point of a column outside that axis is outside
/// the plot. ratatui cuts the line to such a point at the edge of the plot.
///
/// Each run keeps its points. [`join_runs`] then joins two runs that leave no
/// column of dots empty between them. No line crosses an empty column of a hole
/// (ADR 0069 and ADR 0227 in docs/contributor/adr). One column can hold several points. The line of the
/// chart then covers each of their values, and the fill of a filled chart
/// reaches the largest of them.
///
/// The labels of the axis of time name the two moments of
/// [`TimeColumns::label_ends`].
fn on_columns(plot: &Plot, columns: &TimeColumns, window: TimeWindow) -> Plot {
    let x_bounds = [0.0, f64::from(columns.dots() - 1)];
    let series = plot
        .series
        .iter()
        .map(|s| {
            let mut points = Vec::with_capacity(s.points.len());
            let mut runs = Vec::with_capacity(s.runs.len());
            for run in &s.runs {
                let start = points.len();
                points.extend(run_on_columns(columns, &s.points[run.clone()]));
                runs.push(start..points.len());
            }
            join_runs(&points, &mut runs, x_bounds, columns.dots());
            Series {
                name: s.name.clone(),
                shorter: s.shorter.clone(),
                points,
                runs,
                below: s.below,
                declared_max: s.declared_max,
            }
        })
        .collect();
    let (from, to) = columns.label_ends(window);
    Plot {
        series,
        x_bounds,
        label_bounds: Some([from as f64, to as f64]),
        y_bounds: plot.y_bounds,
        data_y: plot.data_y,
        declared_y: plot.declared_y,
        config: plot.config.clone(),
        diverged: plot.diverged,
        stacked: plot.stacked,
    }
}

/// Joins each two runs of one series that leave no column of dots empty between
/// them.
///
/// ratatui draws each run as a layer, and a later layer replaces each whole
/// cell that it paints. Two runs that share a cell would therefore lose the
/// dots of the first run. A cell holds 2 columns of dots at most. Two runs
/// therefore share a cell only when they share a column of dots, or when their
/// columns are neighbours. The rule does not read the border of a cell, so
/// the chart keeps its shape while the window moves. ADR 0227 in
/// docs/contributor/adr states the rule.
///
/// The plot runs over `x_bounds`, and it holds `dots` columns of dots.
fn join_runs(points: &[(f64, f64)], runs: &mut Vec<Range<usize>>, x_bounds: [f64; 2], dots: u32) {
    let [x0, x1] = x_bounds;
    // ratatui puts a point in this column.
    let column = |at: usize| {
        let (x, _) = points[at];
        ((x - x0) * f64::from(dots.saturating_sub(1)) / (x1 - x0)).round()
    };
    runs.dedup_by(|next, last| {
        let close = (column(next.start) - column(last.end - 1)).abs() <= 1.0;
        if close {
            last.end = next.end;
        }
        close
    });
}

/// Returns the value of the axis of values at the middle of one row of cells.
///
/// The `rows` argument holds the rows of the plot. The top of the first row is
/// the upper end of the axis, and the bottom of the last row is the lower end.
fn row_value(y: u16, rows: &Range<u16>, bounds: [f64; 2]) -> f64 {
    let count = f64::from(rows.end.saturating_sub(rows.start).max(1));
    let from_top = f64::from(y.saturating_sub(rows.start)) + 0.5;
    bounds[1] - from_top * (bounds[1] - bounds[0]) / count
}

/// Returns the colour of one row of cells of the plot.
///
/// The function follows the first of these rules that applies:
///
/// - A plot of 2 rows or more that holds fewer rows than the gradient holds
///   colours keeps the hot end of the gradient.
///   [`AxisGradient::color_of_short_plot`] holds that rule (ADR 0109).
/// - A gradient of steps that states no level gives each colour the same count
///   of rows. The rows that remain go to the hottest colours.
///   [`AxisGradient::color_of_shared_rows`] holds that rule (ADR 0216).
/// - Each row takes the colour of the value at its middle (ADR 0102).
///
/// The records are in docs/contributor/adr. A plot of one row has no
/// colour for each row, because [`TimeSeriesPanel::values_of_one_row`] gives
/// the colour of each cell (ADR 0117).
fn row_colour(
    y: u16,
    rows: &Range<u16>,
    bounds: [f64; 2],
    gradient: &AxisGradient,
) -> GradientColor {
    let count = usize::from(rows.end.saturating_sub(rows.start));
    let from_top = usize::from(y.saturating_sub(rows.start));
    gradient
        .color_of_short_plot(from_top, count)
        .or_else(|| gradient.color_of_shared_rows(from_top, count))
        .unwrap_or_else(|| gradient.color_at(row_value(y, rows, bounds)))
}

/// The layer that a dataset draws.
#[derive(Clone, Copy)]
enum Layer {
    /// The points of a series and the line between them.
    Line,
    /// The points, the line, and the fill below the line.
    Area,
    /// The points and the line, in a colour that names the series. The panel
    /// draws the lines of every series into one buffer, and it reads the
    /// series of a cell from the colour of that cell.
    Identified,
}

/// The block, the axes, and the labels that every chart of a panel shares.
///
/// All charts of a panel share one block, one set of axes, and one area.
/// ratatui therefore puts the plot of each chart in the same cells.
struct ChartParts<'a> {
    block: Block<'a>,
    /// States whether the block draws a border. A chart with no border
    /// ([`TimeSeriesPanel::border`]) holds `false`.
    border: bool,
    x_axis: Axis<'static>,
    y_axis: Axis<'static>,
    hide_legend: bool,
    /// The labels that a chart with an axis inside the plot writes itself.
    inside: Inside,
    /// The three labels of the axis of time, for a chart that writes them in
    /// the line of that axis. Each other chart holds `None`. ADR 0142 in
    /// `docs/contributor/adr` states the rules.
    in_line: Option<Vec<Line<'static>>>,
    /// The axis of time that a chart writes over one row of its plot. Each
    /// other chart holds `None`. ADR 0168 in `docs/contributor/adr` states the
    /// rules.
    axis_inside: Option<AxisInside>,
}

/// The axis of time of a chart that states [`TimeLabelPlace::Inside`].
///
/// The chart takes the layout of a chart with no axis of time, so the plot
/// takes every row. It then writes the line and the labels of the axis over
/// one row of the plot ([`ChartParts::draw_the_axis_inside`]).
#[derive(Clone)]
struct AxisInside {
    /// The three labels of the axis of time.
    labels: Vec<Line<'static>>,
    /// The style of the line of the axis.
    style: Style,
    /// States whether the chart diverges. The row of the axis depends on it.
    diverging: bool,
}

impl AxisInside {
    /// Returns the row of the axis in a plot of the rows `rows`, or `None`
    /// when the plot has no room for the axis.
    ///
    /// - A chart that does not diverge takes the last row of its plot. A plot
    ///   of one row has no room, because the axis would hide the whole plot.
    /// - A diverging chart takes the last row of its upper side
    ///   ([`diverging::side_rows`]). That row holds the zero of the upper side,
    ///   and the label of the value 0 of the form full. A plot of fewer than 3
    ///   rows has no room, because the axis would hide a whole side.
    fn row(&self, rows: &Range<u16>) -> Option<u16> {
        let count = rows.end.saturating_sub(rows.start);
        if self.diverging {
            let (above, below) = diverging::side_rows(count);
            (above >= 2 && below >= 1).then(|| rows.start + above - 1)
        } else {
            (count >= 2).then(|| rows.end - 1)
        }
    }
}

/// The text that a chart with an axis inside the plot writes over its cells.
///
/// A chart of the form [`ChartAxis::Full`] holds the default value, and it
/// writes nothing of this kind. ADR 0126 in `docs/contributor/adr` states the
/// rules.
#[derive(Clone, Default)]
struct Inside {
    /// The form of the axes. The default is [`ChartAxis::Full`].
    form: ChartAxis,
    /// The label at the largest value of the axis. It stands in the first row
    /// of the plot.
    top: Option<Line<'static>>,
    /// The label at the smallest value of the axis. It stands in the last row
    /// of the plot.
    bottom: Option<Line<'static>>,
    /// The three labels of the axis of time below the plot, for a chart that
    /// draws that axis. A chart with another place of the labels holds an
    /// empty list.
    time: Vec<Line<'static>>,
}

impl<'a> ChartParts<'a> {
    /// Returns a chart that draws the datasets with the shared parts.
    fn chart<'d>(&self, datasets: Vec<Dataset<'d>>) -> Chart<'d>
    where
        'a: 'd,
    {
        // A chart that writes its time labels in the line gives ratatui a
        // block with no bottom border. ratatui then puts its row of time
        // labels on the row of that border, and the plot takes the row above
        // it. [`ChartParts::draw_in_the_line`] draws the border again.
        let block = if self.in_line.is_some() && self.border {
            self.block
                .clone()
                .borders(Borders::TOP | Borders::LEFT | Borders::RIGHT)
        } else {
            self.block.clone()
        };
        let chart = Chart::new(datasets)
            .block(block)
            .x_axis(self.x_axis.clone())
            .y_axis(self.y_axis.clone());
        let chart = if self.inside.form == ChartAxis::InsideRight {
            // The top label of this form stands at the top right, so the
            // legend takes the top left.
            chart.legend_position(Some(LegendPosition::TopLeft))
        } else {
            chart
        };
        if self.hide_legend {
            chart.hidden_legend_constraints((Constraint::Ratio(0, 1), Constraint::Ratio(0, 1)))
        } else {
            chart
        }
    }

    /// Writes the two ends of the range, and the labels of the axis of time,
    /// over the cells that the chart drew.
    ///
    /// A chart that writes its time labels in the line of the axis of time
    /// first takes the step of [`ChartParts::draw_in_the_line`]. Every chart
    /// that does so calls this method as its last step.
    ///
    /// The method writes no end for the form [`ChartAxis::Full`]. The `cells`
    /// argument holds the columns and the rows of the plot ([`plot_cells`]).
    ///
    /// - The top label stands in the first row of the plot, and the bottom
    ///   label stands in the last row. A plot of one row holds the top label
    ///   alone.
    /// - A label and one space replace the cells of the chart. The space takes
    ///   no style. The form `inside` starts the label at the first column of
    ///   the plot, and the space follows it. The form `inside right` ends the
    ///   label at the last column, and the space stands before it.
    /// - A plot that is narrower than its widest label and 5 more cells holds
    ///   no label.
    /// - No label stands in the row of an axis of time inside the plot
    ///   ([`ChartParts::draw_the_axis_inside`]). That row is never the first
    ///   row. When it is the last row, the bottom label stands in the row
    ///   above it. That row is the last row that the axis leaves (ADR 0168 in
    ///   `docs/contributor/adr`).
    fn draw_ends(&self, cells: &PlotCells, area: Rect, buf: &mut Buffer) {
        self.draw_in_the_line(cells, area, buf);
        self.draw_the_axis_inside(cells, area, buf);
        let inside = &self.inside;
        if inside.form == ChartAxis::Full {
            return;
        }
        let Some((columns, rows)) = cells else {
            return;
        };
        // The list of the time labels is empty unless the chart keeps its axis
        // of time below the plot, so this call writes nothing otherwise.
        self.draw_time_labels(self.block.inner(area), buf);
        let blank = |line: &Option<Line<'static>>| {
            line.clone()
                .filter(|line| !line.spans.iter().all(|span| span.content.trim().is_empty()))
        };
        let (top, bottom) = (blank(&inside.top), blank(&inside.bottom));
        let widest = [&top, &bottom]
            .into_iter()
            .flatten()
            .map(Line::width)
            .max()
            .unwrap_or(0);
        let wide = usize::from(columns.end.saturating_sub(columns.start));
        if widest == 0 || wide < widest + 5 {
            return;
        }
        let last = rows.end.saturating_sub(1);
        let last = if self.row_of_the_axis_inside(rows) == Some(last) {
            last - 1
        } else {
            last
        };
        let places = [
            (top, rows.start),
            (bottom.filter(|_| last > rows.start), last),
        ];
        for (line, y) in places {
            let Some(line) = line else { continue };
            let width = line.width() as u16;
            let label_x = if inside.form == ChartAxis::InsideRight {
                columns.end - width
            } else {
                columns.start
            };
            // The space stands after the label, or before it for the form
            // `inside right`.
            let from = if inside.form == ChartAxis::InsideRight {
                label_x - 1
            } else {
                label_x
            };
            for x in from..from + width + 1 {
                buf[(x, y)].reset();
            }
            buf.set_line(label_x, y, &line, width);
        }
    }

    /// Draws the bottom border again, and writes the labels of the axis of
    /// time into the line of that axis.
    ///
    /// The method does nothing for a chart that writes its time labels below
    /// the line. ADR 0142 in `docs/contributor/adr` states the rules:
    ///
    /// - [`ChartParts::chart`] gave ratatui a block with no bottom border, and
    ///   ratatui drew its row of time labels over that border. The method
    ///   writes the cells that the block draws into the last row of a blank
    ///   buffer.
    /// - The line stands in the row below the plot. A plot that reaches the
    ///   last row inside the border has no line, so the method writes no label.
    /// - [`places_in_the_line`] gives the first column of each label that
    ///   fits. A space stands between a label and each cell of the line beside
    ///   it. A space takes no style, and a label keeps the style of a time
    ///   label.
    fn draw_in_the_line(&self, cells: &PlotCells, area: Rect, buf: &mut Buffer) {
        let Some(labels) = &self.in_line else {
            return;
        };
        let bottom = area.bottom().saturating_sub(1);
        let mut border = Buffer::empty(area);
        self.block.clone().render(area, &mut border);
        for x in area.left()..area.right() {
            buf[(x, bottom)] = border[(x, bottom)].clone();
        }
        let (Some((columns, rows)), [first, middle, last]) = (cells, labels.as_slice()) else {
            return;
        };
        let y = rows.end;
        if y >= self.block.inner(area).bottom() {
            return;
        }
        // The form full holds the corner of the two axes before the plot. A
        // minus sign beside the corner would read as a part of the line, so a
        // space stands between them.
        let gap = u16::from(self.inside.form == ChartAxis::Full);
        let lines = [first, middle, last];
        let widths = lines.map(|line| line.width() as u16);
        let places = places_in_the_line(widths, columns.clone(), gap);
        for ((line, width), place) in lines.into_iter().zip(widths).zip(places) {
            let Some(x) = place else { continue };
            // The spaces stand inside the plot. The border needs no space.
            let from = x.saturating_sub(1).max(columns.start);
            let to = (x + width + 1).min(columns.end);
            for space in from..to {
                buf[(space, y)].reset();
            }
            buf.set_line(x, y, line, width);
        }
    }

    /// Returns the row of the axis of time inside the plot of the rows `rows`.
    ///
    /// The method returns `None` for a chart with no such axis. It also
    /// returns `None` for a plot with no room for the axis
    /// ([`AxisInside::row`]).
    fn row_of_the_axis_inside(&self, rows: &Range<u16>) -> Option<u16> {
        self.axis_inside.as_ref()?.row(rows)
    }

    /// Writes the line of the axis of time and its labels over one row of the
    /// plot.
    ///
    /// The method does nothing for a chart with another place of the time
    /// labels. ADR 0168 in `docs/contributor/adr` states the rules:
    ///
    /// - [`AxisInside::row`] gives the row.
    /// - Each cell of the row inside the columns of the plot takes the symbol
    ///   of the line, in the style of the axis. The cell keeps no dot and no
    ///   colour of the data.
    /// - [`places_in_the_line`] gives the first column of each label that
    ///   fits, as it does for the labels in the line (ADR 0142). A space
    ///   stands between a label and each cell of the line beside it. A space
    ///   takes no style, and a label keeps the style of a time label.
    /// - The form full starts the first label one cell after the first column
    ///   of the plot. The line of the value axis takes a tee in that row, so
    ///   the two axes meet. A minus sign beside the tee would read as a part
    ///   of the line, so a space stands between them.
    fn draw_the_axis_inside(&self, cells: &PlotCells, area: Rect, buf: &mut Buffer) {
        let (Some(axis), Some((columns, rows))) = (&self.axis_inside, cells) else {
            return;
        };
        let Some(y) = axis.row(rows) else {
            return;
        };
        for x in columns.clone() {
            buf[(x, y)].reset();
            buf[(x, y)]
                .set_symbol(line::HORIZONTAL)
                .set_style(axis.style);
        }
        let full = self.inside.form == ChartAxis::Full;
        if full
            && let Some(x) = columns.start.checked_sub(1).filter(|x| *x >= area.left())
            && buf[(x, y)].symbol() == line::VERTICAL
        {
            buf[(x, y)].set_symbol(line::VERTICAL_RIGHT);
        }
        let [first, middle, last] = axis.labels.as_slice() else {
            return;
        };
        let lines = [first, middle, last];
        let widths = lines.map(|line| line.width() as u16);
        let places = places_in_the_line(widths, columns.clone(), u16::from(full));
        for ((line, width), place) in lines.into_iter().zip(widths).zip(places) {
            let Some(x) = place else { continue };
            // The spaces stand inside the plot. The border needs no space.
            let from = x.saturating_sub(1).max(columns.start);
            let to = (x + width + 1).min(columns.end);
            for space in from..to {
                buf[(space, y)].reset();
            }
            buf.set_line(x, y, line, width);
        }
    }

    /// Writes the three labels of the axis of time into the last row of the
    /// inner area.
    ///
    /// The places follow the places that ratatui gives to the labels of a
    /// chart: one third of the width for each label. The first label starts at
    /// the left edge, the last label ends at the right edge, and the middle
    /// label stands in the middle.
    fn draw_time_labels(&self, inner: Rect, buf: &mut Buffer) {
        let [first, middle, last] = self.inside.time.as_slice() else {
            return;
        };
        if inner.height < 2 {
            return;
        }
        let y = inner.bottom() - 1;
        let third = inner.width / 3;
        let places = [
            (first, Rect::new(inner.left(), y, third, 1), Alignment::Left),
            (
                middle,
                Rect::new(inner.left() + third + 1, y, third.saturating_sub(1), 1),
                Alignment::Center,
            ),
            (
                last,
                Rect::new(inner.right().saturating_sub(third), y, third, 1),
                Alignment::Right,
            ),
        ];
        for (label, place, alignment) in places {
            let line = label.clone().alignment(alignment);
            line.render(place, buf);
        }
    }

    /// Draws a chart of the datasets into a scratch buffer, and returns that
    /// buffer.
    ///
    /// A scratch buffer is a buffer that the panel draws into and does not
    /// show. It starts blank, so it holds no cell of the real buffer.
    fn scratch(&self, datasets: Vec<Dataset<'_>>, area: Rect) -> Buffer {
        let mut scratch = Buffer::empty(area);
        self.chart(datasets).render(area, &mut scratch);
        scratch
    }
}

/// The number of series that a colour of [`series_id`] can name.
///
/// The colour holds one byte for red, one for green, and one for blue. A
/// dashboard cannot hold so many series, because the panel keeps one buffer
/// for each series.
const SERIES_IDS: usize = 1 << 24;

/// Returns the colour that names series `k` in the buffer of the lines.
///
/// The palette of a theme repeats after a few series, so the palette cannot
/// name a series. This colour holds the number `k` in its three bytes. The
/// function gives series `SERIES_IDS - 1` and each later series the same colour.
fn series_id(k: usize) -> Color {
    let k = k.min(SERIES_IDS - 1);
    Color::Rgb((k >> 16) as u8, (k >> 8) as u8, k as u8)
}

/// Returns the series that a colour names, or `None` for a colour that
/// [`series_id`] cannot return.
fn series_of(color: Color) -> Option<usize> {
    match color {
        Color::Rgb(r, g, b) => {
            Some((usize::from(r) << 16) | (usize::from(g) << 8) | usize::from(b))
        }
        _ => None,
    }
}

/// Returns the series that owns a cell of the buffer of the lines, or `None`
/// when the cell holds no line.
///
/// The cell holds a line when it differs from the same cell of `empty`. The
/// colour of the cell names the owner. A marker of half blocks can put two
/// series in one cell. The foreground holds the upper half, and the background
/// holds the lower half. The later series owns such a cell. A colour that
/// equals the colour of `empty` names no series. The cells of the plot in
/// `empty` hold no colour of [`series_id`].
fn line_owner(cell: &Cell, empty: &Cell) -> Option<usize> {
    [(cell.fg, empty.fg), (cell.bg, empty.bg)]
        .into_iter()
        .filter(|(colour, plain)| colour != plain)
        .filter_map(|(colour, _)| series_of(colour))
        .max()
}

/// The scratch buffers of a filled chart of several series.
///
/// Each buffer holds the area of one chart, starts blank, and holds no cell of
/// the real buffer. All charts draw the same block, axes, labels, and area.
struct Drawn {
    /// The chart with no dataset. A cell that differs from `empty` holds data,
    /// or it belongs to the legend.
    empty: Buffer,
    /// The chart with the name of each series and no point. A cell that
    /// differs from `empty` belongs to the legend.
    frame: Buffer,
    /// The `Area` datasets of each series, in the order of the series.
    areas: Vec<Buffer>,
    /// The `Line` datasets of all series. The colour of a cell names the
    /// series that owns the cell (`series_id`).
    lines: Buffer,
    /// The first row of the lower side of a diverging chart, or `None` for
    /// each other chart.
    lower_from: Option<u16>,
}

impl Drawn {
    /// Writes into `buf` the cell of the series that owns each cell.
    ///
    /// The function replaces the whole cell that `buf` held, and it keeps no
    /// part of it. A cell that belongs to the legend stays as it is.
    fn paint_owners(&self, buf: &mut Buffer, area: Rect) {
        let area_cells: Vec<Vec<bool>> = self
            .areas
            .iter()
            .map(|layer| {
                layer
                    .content()
                    .iter()
                    .zip(self.empty.content())
                    .map(|(a, b)| a != b)
                    .collect()
            })
            .collect();
        let count = self.areas.len();
        let mut has_area = vec![false; count];
        let mut area_top = vec![None; count];
        // The fill of the lower side of a diverging chart grows down from the
        // zero line. A mirror at that line turns it into a fill that grows
        // up, and `owner` then applies its rule with no change. The mirror of
        // a row is the distance from the last row of the area.
        let mut mirror_top = vec![None; count];
        let mirror = |y: u16| area.bottom().saturating_sub(1).saturating_sub(y);
        for x in area.left()..area.right() {
            for k in 0..count {
                let holds = |y: &u16| area_cells[k][self.empty.index_of(x, *y)];
                area_top[k] = (area.top()..area.bottom()).find(holds);
                mirror_top[k] = (area.top()..area.bottom()).rev().find(holds).map(mirror);
            }
            for y in area.top()..area.bottom() {
                let at = self.empty.index_of(x, y);
                if self.frame.content()[at] != self.empty.content()[at] {
                    continue;
                }
                let line = line_owner(&self.lines.content()[at], &self.empty.content()[at]);
                for (k, has) in has_area.iter_mut().enumerate() {
                    *has = area_cells[k][at];
                }
                let below_the_line = self.lower_from.is_some_and(|from| y >= from);
                let tops = if below_the_line {
                    &mirror_top
                } else {
                    &area_top
                };
                if let Some(k) = owner(line, &has_area, tops) {
                    buf[(x, y)] = self.areas[k].content()[at].clone();
                }
            }
        }
    }
}

/// The scratch buffers of a stacked chart of several series.
///
/// Each buffer holds the area of one chart, starts blank, and holds no cell of
/// the real buffer. All charts draw the same block, axes, labels, and area.
struct Stack {
    /// The chart with no dataset. A cell that differs from `empty` holds data,
    /// or it belongs to the legend.
    empty: Buffer,
    /// The chart with the name of each series and no point. A cell that
    /// differs from `empty` belongs to the legend.
    frame: Buffer,
    /// The area of each band, in the order of the series: the upper edge of
    /// the band, filled down to the base of the stack.
    areas: Vec<Buffer>,
    /// The marker of the chart. It gives the dots of a symbol.
    marker: Marker,
}

impl Stack {
    /// Writes into `buf` the dots and the colour of each cell of the stack.
    ///
    /// The function applies these rules to each cell that does not belong to
    /// the legend. ADR 0140 in docs/contributor/adr records them.
    ///
    /// 1. The dots of a cell are the dots of the last area that holds a dot
    ///    there. The areas lie one inside the other, so these are the dots of
    ///    every band. A column with no hole then holds the dots of the chart
    ///    of the sum.
    /// 2. Each dot belongs to the band of the first series whose area holds
    ///    it ([`dot_owners`]).
    /// 3. A cell of half blocks takes the colour of the owner of each half: the
    ///    upper half in the foreground and the lower half in the background.
    /// 4. A cell of blocks holds one dot, and it takes the colour of its owner.
    /// 5. A cell of braille or of octants holds one colour for 8 dots.
    ///    [`column_owners`] chooses that colour for each cell of a column. A
    ///    band of one row of dots or more then keeps a cell of its own colour
    ///    where the column has room for it.
    ///
    /// The function replaces the whole cell that `buf` held, and it keeps no
    /// part of it. A cell that no area holds stays as it is.
    fn paint(&self, buf: &mut Buffer, area: Rect, colour: &dyn Fn(usize) -> Color) {
        let across = u32::from(self.marker.horizontal_subcells());
        for x in area.left()..area.right() {
            let cells: Vec<Vec<u8>> = (area.top()..area.bottom())
                .map(|y| self.dots_at(x, y))
                .collect();
            let owners = column_owners(&cells, across);
            for ((y, dots), owner) in (area.top()..area.bottom()).zip(&cells).zip(owners) {
                let at = self.empty.index_of(x, y);
                let plain = &self.empty.content()[at];
                let Some(outer) = dots.iter().rposition(|mask| *mask != 0) else {
                    continue;
                };
                let Some(symbol) = symbol_of(dots[outer], self.marker) else {
                    continue;
                };
                let mut cell = self.areas[outer].content()[at].clone();
                cell.set_char(symbol);
                if self.marker == Marker::HalfBlock {
                    let owners = dot_owners(dots);
                    let half = |mask: u8, bit: usize| {
                        (dots[outer] & mask != 0).then(|| owners[bit]).flatten()
                    };
                    let upper = half(UPPER_HALF, UPPER_HALF.trailing_zeros() as usize);
                    let lower = half(LOWER_HALF, LOWER_HALF.trailing_zeros() as usize);
                    // These are the four forms of a cell of half blocks that
                    // ratatui draws.
                    let (symbol, fg, bg) = match (upper, lower) {
                        (Some(u), Some(l)) if u == l => (half_block::FULL, colour(u), colour(u)),
                        (Some(u), Some(l)) => (half_block::UPPER, colour(u), colour(l)),
                        (Some(u), None) => (half_block::UPPER, colour(u), plain.bg),
                        (None, Some(l)) => (half_block::LOWER, colour(l), plain.bg),
                        (None, None) => continue,
                    };
                    cell.set_char(symbol).set_fg(fg).set_bg(bg);
                } else if let Some(owner) = owner {
                    // The marker of blocks colours the background too. The
                    // colour goes to each part that the area changed.
                    if cell.fg != plain.fg {
                        cell.set_fg(colour(owner));
                    }
                    if cell.bg != plain.bg {
                        cell.set_bg(colour(owner));
                    }
                }
                buf[(x, y)] = cell;
            }
        }
    }

    /// Returns the dots that the area of each series holds in one cell, as
    /// masks of [`dots_of`]. A cell of the legend holds no dot.
    fn dots_at(&self, x: u16, y: u16) -> Vec<u8> {
        let at = self.empty.index_of(x, y);
        let plain = &self.empty.content()[at];
        if &self.frame.content()[at] != plain {
            return vec![0; self.areas.len()];
        }
        self.areas
            .iter()
            .map(|layer| {
                let cell = &layer.content()[at];
                if cell == plain {
                    0
                } else {
                    dots_of(cell.symbol(), self.marker)
                }
            })
            .collect()
    }
}

/// Returns the series that owns one cell of a filled chart of several series.
///
/// The argument `line` holds the last series that has a line in the cell, or
/// `None`. The list `areas` holds one entry for each series, in the order of
/// the series. It tells whether the area buffer of the series holds a data cell
/// in this cell. The list `area_top` holds, for the column of this cell, the
/// smallest row that holds a data cell of the area buffer of the series. A row
/// with a smaller number is higher on the screen.
///
/// The function applies these rules in order:
///
/// 1. A series that has a line in the cell owns the cell. `line` already names
///    the later series when two series or more have a line there.
/// 2. Otherwise, a series that has a fill in the cell owns the cell. The
///    series whose area starts lowest in the column has the nearest line above
///    the cell, so its fill is in front. When two series start at the same
///    row, the later series owns the cell.
/// 3. Otherwise the cell has no owner, and the function returns `None`.
fn owner(line: Option<usize>, areas: &[bool], area_top: &[Option<u16>]) -> Option<usize> {
    if line.is_some() {
        return line;
    }
    // The series with the largest top row starts lowest. The comparison of a
    // tuple puts the later series after the earlier series on a tie.
    (0..areas.len())
        .filter(|&k| areas[k])
        .filter_map(|k| Some((area_top.get(k).copied().flatten()?, k)))
        .max()
        .map(|(_, k)| k)
}

/// Returns the most recent value in the frames, and its time.
///
/// The function ignores a hole in the data. It also ignores a value that is not
/// finite. It returns `None` if the frames hold no value. A panel that shows a
/// single number uses this function.
pub fn last_value(frames: &[Frame]) -> Option<(Timestamp, f64)> {
    let mut best: Option<(Timestamp, f64)> = None;
    for frame in frames {
        // The function skips a frame with no time column, and a frame with no
        // column of numbers. It also skips a frame where a column of numbers and
        // the time column hold different numbers of rows. The runtime of a
        // dashboard already returned an error for such a frame of two lengths.
        let Ok((stamps, numeric)) = frame.time_series() else {
            continue;
        };
        for field in numeric {
            let values = field.values.as_f64().unwrap_or(&[]);
            for (t, v) in stamps.iter().zip(values).rev() {
                if let Some(v) = v.filter(|v| v.is_finite()) {
                    if best.is_none_or(|(bt, _)| *t > bt) {
                        best = Some((*t, v));
                    }
                    break;
                }
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui_core::style::Modifier;
    use thunderbox_core::{Field, Frame};

    fn frames(values: Vec<Option<f64>>) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
        vec![Frame::named(
            "cpu",
            vec![Field::time("time", stamps), Field::f64("usage", values)],
        )]
    }

    /// Draws the panel into a plain buffer. This test needs no terminal
    /// backend and no terminal. That fact is the promise of this crate.
    fn render(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        buf
    }

    fn text(buf: &Buffer) -> String {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_panel_shows_that_the_data_source_has_not_answered() {
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Loading, &theme);
        assert!(text(&render(&p, 30, 8)).contains("loading"));
    }

    #[test]
    fn the_panel_shows_the_text_of_an_error() {
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Error("upstream refused"), &theme);
        let out = text(&render(&p, 40, 8));
        assert!(
            out.contains("upstream refused"),
            "The panel drew this. {out}"
        );
        assert!(out.contains("CPU"), "The panel must still draw the title.");
    }

    #[test]
    fn the_panel_reports_that_it_has_no_data() {
        let theme = Theme::default();
        let empty: Vec<Frame> = vec![];
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&empty), &theme);
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_reports_no_data_for_a_column_of_holes() {
        let f = frames(vec![None, None, None]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme);
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_draws_braille_characters_for_a_series() {
        let f = frames(vec![Some(10.0), Some(50.0), Some(20.0), Some(80.0)]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 40, 10));
        assert!(
            !out.contains("no data"),
            "The panel must draw the series. {out}"
        );
        // Unicode holds the braille characters from U+2800 to U+28FF.
        assert!(
            out.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c)),
            "The panel must draw braille characters. {out}"
        );
    }

    /// Returns 10 points at 80, then 10 holes, then 10 points at 20.
    fn series_with_a_hole() -> Vec<Option<f64>> {
        let mut values = vec![Some(80.0); 10];
        values.extend([None; 10]);
        values.extend([Some(20.0); 10]);
        values
    }

    /// Returns the place of the corner where the two axes meet.
    fn corner(buf: &Buffer) -> (u16, u16) {
        (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .find(|&(x, y)| buf[(x, y)].symbol() == "└")
            .expect("The panel must draw the two axes.")
    }

    /// Returns the number of columns inside the axes that hold no mark.
    ///
    /// The columns run from the axis of values to the right border. The rows
    /// run from the top border to the axis of time.
    fn empty_columns(buf: &Buffer) -> usize {
        let (axis_x, axis_y) = corner(buf);
        let right = buf.area.width - 1;
        (axis_x + 1..right)
            .filter(|&x| (1..axis_y).all(|y| buf[(x, y)].symbol() == " "))
            .count()
    }

    /// Returns the number of cells of one row inside the axes that hold a mark.
    fn marks_in_row(buf: &Buffer, y: u16) -> usize {
        let (axis_x, _) = corner(buf);
        let right = buf.area.width - 1;
        (axis_x + 1..right)
            .filter(|&x| buf[(x, y)].symbol() != " ")
            .count()
    }

    #[test]
    fn a_line_chart_leaves_the_columns_over_a_hole_empty() {
        let f = frames(series_with_a_hole());
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme).filled(false);
        let buf = render(&p, 62, 12);
        let empty = empty_columns(&buf);
        assert!(
            empty >= 12,
            "The line must stop at the hole. {empty} columns are empty.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn a_filled_chart_leaves_the_columns_over_a_hole_empty() {
        let f = frames(series_with_a_hole());
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme).filled(true);
        let buf = render(&p, 62, 12);
        let empty = empty_columns(&buf);
        assert!(
            empty >= 12,
            "The fill must stop at the hole. {empty} columns are empty.\n{}",
            text(&buf)
        );
    }

    /// The single point sits at 80, and every other point sits at 20. The
    /// point at 80 is therefore the one mark in the top row of the chart.
    #[test]
    fn a_run_of_one_point_between_two_holes_draws_a_cell() {
        let mut values = vec![Some(20.0); 5];
        values.extend([None; 5]);
        values.push(Some(80.0));
        values.extend([None; 5]);
        values.extend([Some(20.0); 5]);
        let f = frames(values);
        let theme = Theme::default();
        for filled in [false, true] {
            // The axis ends at 80, so that the point is the one mark in the
            // top row. The round end of a chart with no limit is 100.
            let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme)
                .filled(filled)
                .options(top_of(80.0));
            let buf = render(&p, 62, 12);
            assert!(
                marks_in_row(&buf, 1) >= 1,
                "A run of one point must stay on the screen.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn the_legend_lists_each_series_once_when_each_series_holds_a_hole() {
        let stamps: Vec<i64> = (0..30).map(|i| i * 1000).collect();
        let high = series_with_a_hole();
        let low: Vec<Option<f64>> = high.iter().map(|v| v.map(|v| v / 2.0)).collect();
        let f = vec![Frame::named(
            "cpu",
            vec![
                Field::time("time", stamps),
                Field::f64("alpha", high),
                Field::f64("beta", low),
            ],
        )];
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 80, 24));
        for name in ["alpha", "beta"] {
            assert_eq!(
                out.matches(name).count(),
                1,
                "The legend must list {name} once.\n{out}"
            );
        }
    }

    /// Returns one frame with two series over the same times. The first
    /// series lies below the second series at each time.
    fn a_lower_series_then_a_higher_series() -> Vec<Frame> {
        let stamps: Vec<i64> = (0..16).map(|i| i * 1000).collect();
        let lower: Vec<Option<f64>> = (0..16).map(|i| Some(1000.0 + i as f64 * 10.0)).collect();
        let higher: Vec<Option<f64>> = (0..16)
            .map(|i| Some(5000.0 + i as f64 * 320.0 / 15.0))
            .collect();
        vec![Frame::named(
            "cpu",
            vec![
                Field::time("time", stamps),
                Field::f64("lower", lower),
                Field::f64("higher", higher),
            ],
        )]
    }

    /// Counts the cells that hold a braille character in the colour of the
    /// first series, and in the colour of the second series. The panel hides
    /// its legend, so the count holds no cell of the legend.
    fn cells_of_two_colours(filled: bool) -> (usize, usize) {
        let f = a_lower_series_then_a_higher_series();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme)
            .filled(filled)
            .show_legend(false);
        let buf = render(&p, 60, 12);
        let (first, second) = (theme.series_color(0), theme.series_color(1));
        let (mut a, mut b) = (0, 0);
        for y in 0..buf.area.height {
            for x in 0..buf.area.width {
                let cell = &buf[(x, y)];
                let braille = cell
                    .symbol()
                    .chars()
                    .next()
                    .is_some_and(|c| ('\u{2801}'..='\u{28FF}').contains(&c));
                if braille && cell.fg == first {
                    a += 1;
                } else if braille && cell.fg == second {
                    b += 1;
                }
            }
        }
        (a, b)
    }

    #[test]
    fn a_filled_chart_shows_a_series_that_lies_below_a_later_series() {
        let (first, second) = cells_of_two_colours(true);
        assert!(
            first > 0,
            "The chart shows no cell in the colour of the first series. Cells of the first colour: {first}. Cells of the second colour: {second}."
        );
    }

    #[test]
    fn a_filled_chart_shows_the_series_that_lies_above_an_earlier_series() {
        let (first, second) = cells_of_two_colours(true);
        assert!(
            second > 0,
            "The chart shows no cell in the colour of the second series. Cells of the first colour: {first}. Cells of the second colour: {second}."
        );
    }

    #[test]
    fn a_line_chart_shows_each_series_that_lies_below_a_later_series() {
        let (first, second) = cells_of_two_colours(false);
        assert!(first > 0, "The chart shows no cell of the first colour.");
        assert!(second > 0, "The chart shows no cell of the second colour.");
    }

    /// Returns 60 values of one series. The values stay low, near 5. A bump of
    /// 40 to 55 sits between the 30th value and the 40th value.
    fn a_low_series_with_a_bump() -> Vec<Frame> {
        let values: Vec<Option<f64>> = (0..60)
            .map(|i| {
                if (30..40).contains(&i) {
                    Some(40.0 + (i - 30) as f64 * 1.5)
                } else {
                    Some(5.0 + (i % 3) as f64)
                }
            })
            .collect();
        frames(values)
    }

    /// Returns the number of dots that one cell draws. A braille character
    /// holds one bit for each dot.
    fn dots_of(cell: &ratatui_core::buffer::Cell) -> u32 {
        cell.symbol()
            .chars()
            .next()
            .filter(|c| ('\u{2801}'..='\u{28FF}').contains(c))
            .map_or(0, |c| (c as u32 - 0x2800).count_ones())
    }

    fn dots_in(buf: &Buffer) -> u32 {
        (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .map(|(x, y)| dots_of(&buf[(x, y)]))
            .sum()
    }

    /// Returns the labels of the axis of values that a reference chart draws.
    ///
    /// The frames of these tests declare no limit. The panel therefore pads
    /// each label to the width of its format (rule 3 of ADR 0161), and the
    /// reference does the same. The argument `width` is the width of the area.
    fn reference_labels(
        panel: &TimeSeriesPanel<'_>,
        plot: &Plot,
        width: u16,
    ) -> Vec<Line<'static>> {
        let format = panel.options.format_for(&plot.config);
        let mut labels = y_labels(plot.y_bounds, format, panel.theme.muted);
        pad_labels(
            &mut labels,
            format
                .widest_label()
                .min(label_width_limit(Rect::new(0, 0, width, 1))),
            panel.theme.muted,
            LabelAlign::Right,
        );
        labels
    }

    /// Draws the datasets that a filled chart of one series needs and no more.
    /// This function draws the `Area` datasets alone, with the axes of the
    /// panel. It is the reference that ratatui draws without a line pass.
    fn reference_of_the_fill(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
        let (plot, now) = panel.plot().expect("The frames hold a value.");
        let floor = plot.y_bounds[0];
        let data: Vec<&[(f64, f64)]> = plot
            .series
            .iter()
            .flat_map(|s| s.runs.iter().map(move |run| &s.points[run.clone()]))
            .collect();
        let datasets: Vec<Dataset<'_>> = data
            .into_iter()
            .map(|points| {
                Dataset::default()
                    .data(points)
                    .marker(panel.marker.to_symbol())
                    .style(Style::default().fg(panel.theme.series_color(0)))
                    .graph_type(GraphType::Area)
                    .fill_to_y(floor)
            })
            .collect();
        let chart = Chart::new(datasets)
            .block(panel_block(panel.title, panel.theme, panel.focused, w))
            .x_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.x_bounds)
                    .labels(x_labels(plot.x_bounds, now, panel.theme.muted)),
            )
            .y_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.y_bounds)
                    // The panel puts each label at the right by default
                    // (ADR 0089), so the reference does the same.
                    .labels_alignment(Alignment::Right)
                    .labels(reference_labels(panel, &plot, w)),
            )
            .hidden_legend_constraints((
                ratatui_core::layout::Constraint::Ratio(0, 1),
                ratatui_core::layout::Constraint::Ratio(0, 1),
            ));
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        buf
    }

    #[test]
    fn a_filled_chart_of_one_series_draws_a_fill_below_its_line_in_the_bottom_row() {
        let f = a_low_series_with_a_bump();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme).filled(true);
        let buf = render(&p, 60, 10);
        let (axis_x, axis_y) = corner(&buf);
        let bottom = axis_y - 1;
        let cells: Vec<u32> = (axis_x + 1..buf.area.width - 1)
            .map(|x| dots_of(&buf[(x, bottom)]))
            .filter(|&dots| dots > 0)
            .collect();
        assert!(
            !cells.is_empty(),
            "The bottom row of the plot holds no mark."
        );
        let thin = cells.iter().filter(|&&dots| dots < 4).count();
        assert!(
            thin <= 1,
            "The bottom row holds {thin} cells that hold fewer than 4 dots. The dots of the cells: {cells:?}."
        );
    }

    #[test]
    fn a_filled_chart_of_one_series_draws_the_same_cells_as_its_fill_alone() {
        let f = a_low_series_with_a_bump();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false);
        let buf = render(&p, 60, 10);
        let reference = reference_of_the_fill(&p, 60, 10);
        assert_eq!(
            dots_in(&buf),
            dots_in(&reference),
            "The chart draws a different number of dots than its fill alone."
        );
        assert_eq!(
            text(&buf),
            text(&reference),
            "The chart draws different cells than its fill alone."
        );
    }

    // The tests below hold the rule of ADR 0096 in docs/contributor/adr. A
    // filled chart of several series chooses one series for each cell.

    #[test]
    fn the_owner_of_a_cell_is_the_series_whose_line_crosses_it_before_any_fill() {
        let areas = [true, true];
        let tops = [Some(8), Some(2)];
        assert_eq!(
            owner(Some(1), &areas, &tops),
            Some(1),
            "A line must win over a fill, even over a fill that starts lower."
        );
        assert_eq!(
            owner(Some(0), &areas, &tops),
            Some(0),
            "A line must win over the fill of a later series."
        );
    }

    #[test]
    fn the_owner_of_a_cell_with_no_line_is_the_series_whose_area_starts_lowest() {
        let areas = [true; 3];
        let tops = [Some(3), Some(7), Some(5)];
        assert_eq!(
            owner(None, &areas, &tops),
            Some(1),
            "The series with the largest top row must win."
        );
    }

    #[test]
    fn the_owner_of_a_cell_goes_to_the_later_series_when_two_areas_start_at_one_row() {
        let areas = [true; 3];
        let tops = [Some(4), Some(4), Some(2)];
        assert_eq!(
            owner(None, &areas, &tops),
            Some(1),
            "The later series must win a tie."
        );
    }

    #[test]
    fn a_series_with_no_area_in_a_cell_cannot_own_the_cell() {
        let areas = [true, false];
        let tops = [Some(3), Some(9)];
        assert_eq!(
            owner(None, &areas, &tops),
            Some(0),
            "A series whose area does not reach the cell must not win."
        );
    }

    #[test]
    fn a_cell_that_holds_no_data_has_no_owner() {
        assert_eq!(owner(None, &[false; 2], &[None, None]), None);
        assert_eq!(owner(None, &[], &[]), None);
    }

    /// Returns a cell that holds a mark in the given colours.
    fn marked_cell(fg: Color, bg: Color) -> Cell {
        let mut cell = Cell::default();
        cell.set_symbol("\u{28FF}").set_fg(fg).set_bg(bg);
        cell
    }

    #[test]
    fn the_colour_that_names_a_series_returns_the_series() {
        // The numbers cross the limit of one byte and the limit of two bytes.
        for k in [0, 1, 7, 255, 256, 257, 65_535, 65_536, SERIES_IDS - 1] {
            assert_eq!(
                series_of(series_id(k)),
                Some(k),
                "Series {k} lost its name."
            );
        }
        assert_ne!(
            series_id(255),
            series_id(256),
            "The colour of series 256 must differ from the colour of series 255."
        );
        assert_ne!(series_id(65_535), series_id(65_536));
        assert_eq!(series_of(Color::Red), None);
        assert_eq!(series_of(Color::Indexed(4)), None);
        assert_eq!(series_of(Color::Reset), None);
    }

    #[test]
    fn the_owner_of_a_cell_that_two_lines_cross_is_the_later_series() {
        let empty = Cell::default();
        // A marker of half blocks puts the upper half in the foreground and
        // the lower half in the background.
        let upper_later = marked_cell(series_id(3), series_id(1));
        let lower_later = marked_cell(series_id(1), series_id(3));
        assert_eq!(
            line_owner(&upper_later, &empty),
            Some(3),
            "The later series must win when it owns the upper half."
        );
        assert_eq!(
            line_owner(&lower_later, &empty),
            Some(3),
            "The later series must win when it owns the lower half."
        );
        assert_eq!(
            line_owner(&marked_cell(series_id(2), Color::Reset), &empty),
            Some(2)
        );
    }

    #[test]
    fn a_cell_with_no_line_has_no_line_owner() {
        let empty = Cell::default();
        assert_eq!(line_owner(&empty, &empty), None);
        let mut other = Cell::default();
        other
            .set_fg(Color::Rgb(0, 0, 5))
            .set_bg(Color::Rgb(0, 0, 9));
        assert_eq!(
            line_owner(&other, &other),
            None,
            "A colour that `empty` holds names no series."
        );
        assert_eq!(
            line_owner(&marked_cell(Color::Red, Color::Reset), &empty),
            None,
            "A colour that names no series gives no owner."
        );
    }

    /// Returns one frame that holds one series for each entry. An entry holds
    /// the name of the series and its values. A value of `None` is a hole.
    fn frame_of(series: &[(&str, Vec<Option<f64>>)]) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..series[0].1.len() as i64).map(|i| i * 1000).collect();
        let mut fields = vec![Field::time("time", stamps)];
        for (name, values) in series {
            fields.push(Field::f64(*name, values.clone()));
        }
        vec![Frame::named("net", fields)]
    }

    fn flat(value: f64, len: usize) -> Vec<Option<f64>> {
        vec![Some(value); len]
    }

    /// Returns the colour of the mark in a cell, or `None` for a blank cell.
    fn mark_colour(buf: &Buffer, x: u16, y: u16) -> Option<ratatui_core::style::Color> {
        let cell = &buf[(x, y)];
        (cell.symbol() != " ").then_some(cell.fg)
    }

    /// Returns the columns inside the axes, from the axis of values to the
    /// right border.
    fn plot_columns(buf: &Buffer) -> Range<u16> {
        let (axis_x, _) = corner(buf);
        axis_x + 1..buf.area.width - 1
    }

    /// Returns the colour of each cell of one column inside the axes, from the
    /// top row down to the row above the axis of time.
    fn column_colours(buf: &Buffer, x: u16) -> Vec<Option<ratatui_core::style::Color>> {
        let (_, axis_y) = corner(buf);
        (1..axis_y).map(|y| mark_colour(buf, x, y)).collect()
    }

    /// Returns the middle column inside the axes.
    fn middle_column(buf: &Buffer) -> u16 {
        let columns = plot_columns(buf);
        columns.start + (columns.end - columns.start) / 2
    }

    /// Draws a filled chart of the frames, with no legend.
    fn filled_chart(f: &[Frame], theme: &Theme, w: u16, h: u16) -> Buffer {
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(f), theme)
            .filled(true)
            .show_legend(false);
        render(&p, w, h)
    }

    /// Returns two series that both lie in the bottom row of the chart. The
    /// first series rises to 40 between the 26th value and the 34th value.
    fn rx_and_tx() -> Vec<Frame> {
        let rx = (0..60)
            .map(|i| Some(if (26..34).contains(&i) { 40.0 } else { 1.0 }))
            .collect();
        frame_of(&[("rx", rx), ("tx", flat(1.0, 60))])
    }

    #[test]
    fn a_filled_chart_shows_the_second_series_on_the_bottom_row_outside_the_burst_of_the_first() {
        let f = rx_and_tx();
        let theme = Theme::default();
        let buf = filled_chart(&f, &theme, 70, 12);
        let (_, axis_y) = corner(&buf);
        let columns = plot_columns(&buf);
        let outside =
            (columns.start + 1..columns.start + 8).chain(columns.end - 8..columns.end - 1);
        for x in outside {
            assert_eq!(
                mark_colour(&buf, x, axis_y - 1),
                Some(theme.series_color(1)),
                "The bottom row at column {x} must show the second series.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn a_filled_chart_shows_the_first_series_above_the_second_series_inside_the_burst() {
        let f = rx_and_tx();
        let theme = Theme::default();
        let buf = filled_chart(&f, &theme, 70, 12);
        let colours = column_colours(&buf, middle_column(&buf));
        let (bottom, above) = colours.split_last().expect("The column holds a cell.");
        assert_eq!(
            *bottom,
            Some(theme.series_color(1)),
            "The bottom row must show the second series.\n{}",
            text(&buf)
        );
        assert!(
            above.contains(&Some(theme.series_color(0))),
            "The cells above the bottom row must show the first series.\n{}",
            text(&buf)
        );
        assert!(
            !above.contains(&Some(theme.series_color(1))),
            "The cells above the bottom row must not show the second series.\n{}",
            text(&buf)
        );
    }

    /// Returns two series that hold a constant value. The lower series holds
    /// 14, and the higher series holds 40. The lower series starts at 0, so
    /// the axis of values starts at 0 and the fill of the lower series has
    /// room below its line.
    fn a_lower_and_a_higher_series(lower_first: bool) -> Vec<Frame> {
        let mut low = flat(14.0, 60);
        low[0] = Some(0.0);
        let lower = ("lower", low);
        let higher = ("higher", flat(40.0, 60));
        if lower_first {
            frame_of(&[lower, higher])
        } else {
            frame_of(&[higher, lower])
        }
    }

    #[test]
    fn a_filled_chart_shows_the_fill_of_a_lower_series_below_its_line_and_the_higher_series_above()
    {
        let f = a_lower_and_a_higher_series(true);
        let theme = Theme::default();
        let buf = filled_chart(&f, &theme, 60, 12);
        let colours = column_colours(&buf, middle_column(&buf));
        let (lower, higher) = (theme.series_color(0), theme.series_color(1));
        assert_eq!(
            colours.last().copied().flatten(),
            Some(lower),
            "The bottom row must show the lower series.\n{}",
            text(&buf)
        );
        assert_eq!(
            colours.iter().flatten().next(),
            Some(&higher),
            "The top mark of the column must belong to the higher series.\n{}",
            text(&buf)
        );
        let first_lower = colours.iter().position(|c| *c == Some(lower));
        let last_higher = colours.iter().rposition(|c| *c == Some(higher));
        assert!(
            last_higher < first_lower,
            "Every cell of the higher series must lie above every cell of the lower series.\n{}",
            text(&buf)
        );
    }

    /// Returns three blocks of rows: the symbols, the foreground colours, and
    /// the background colours of a buffer. A series colour is a digit, the
    /// reset colour is `_`, and each other colour is a letter in the order of
    /// first appearance.
    fn picture_of(buf: &Buffer, theme: &Theme, series: usize) -> String {
        let mut others: Vec<Color> = Vec::new();
        let mut code = |c: Color| -> char {
            if c == Color::Reset {
                return '_';
            }
            if let Some(k) = (0..series).find(|&k| theme.series_color(k) == c) {
                return char::from(b'0' + k as u8);
            }
            let at = others.iter().position(|o| *o == c).unwrap_or_else(|| {
                others.push(c);
                others.len() - 1
            });
            char::from(b'a' + at as u8)
        };
        let rows = |pick: &mut dyn FnMut(&ratatui_core::buffer::Cell) -> String| {
            (0..buf.area.height)
                .map(|y| {
                    (0..buf.area.width)
                        .map(|x| pick(&buf[(x, y)]))
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let symbols = rows(&mut |c| c.symbol().to_string());
        let fg = rows(&mut |c| code(c.fg).to_string());
        let bg = rows(&mut |c| code(c.bg).to_string());
        format!("{symbols}\n\n{fg}\n\n{bg}")
    }

    /// Returns three series that cross: a climb, a flat series, and a low series.
    fn three_series_that_cross() -> Vec<Frame> {
        let climb = (0..60)
            .map(|i| Some(if i < 29 { 0.0 } else { 60.0 }))
            .collect();
        let wave = (0..60)
            .map(|i| Some(20.0 + 15.0 * ((i as f64) / 6.0).sin()))
            .collect();
        frame_of(&[("climb", climb), ("flat", flat(30.0, 60)), ("wave", wave)])
    }

    // The three pictures below hold the cells that the first version of the
    // rule of ADR 0096 drew on a blank buffer. Each picture holds the symbols,
    // the foreground colours, and the background colours. Five pictures of
    // docs/media depend on these cells.

    // The label column holds the width of its format since ADR 0113. A label
    // that is narrower than the column takes padding, and the padding takes the
    // colour of the labels. The three pictures therefore hold that colour in
    // the blank cells of the label column, and each other cell is as it was.

    const PICTURE_A: &str = r"╭network─────────────────────────────────────────────────────────────╮
│ 42│                            ⣶⣶⣶⣶⣶⣶⣶⣶                            │
│   │                            ⣿⣿⣿⣿⣿⣿⣿⣿                            │
│   │                           ⢰⣿⣿⣿⣿⣿⣿⣿⣿⡆                           │
│   │                           ⢸⣿⣿⣿⣿⣿⣿⣿⣿⡇                           │
│ 21│                           ⢸⣿⣿⣿⣿⣿⣿⣿⣿⡇                           │
│   │                           ⣸⣿⣿⣿⣿⣿⣿⣿⣿⣇                           │
│   │                           ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿                           │
│  0│⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤│
│   └────────────────────────────────────────────────────────────────│
│-59s                              -30s                           now│
╰────────────────────────────────────────────────────────────────────╯

abbbbbbbaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa____________________________00000000____________________________a
a___a____________________________00000000____________________________a
a___a___________________________0000000000___________________________a
a___a___________________________0000000000___________________________a
aaaaa___________________________0000000000___________________________a
a___a___________________________0000000000___________________________a
a___a___________________________0000000000___________________________a
aaaaa1111111111111111111111111111111111111111111111111111111111111111a
a___aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa______________________________aaaa___________________________aaaa
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________
______________________________________________________________________";

    const PICTURE_B: &str = r"╭mix───────────────────────────────────────────────────────╮
│ 63│                          ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄│
│   │                          ████████████████████████████│
│   │                          ████████████████████████████│
│   │                          ████████████████████████████│
│   │                          ████████████████████████████│
│   │     ▄▄████▄▄             █████████████▄▄████▄▄███████│
│ 32│███▄██████████▄██████████████████████▄██████████▄▄████│
│   │█▄██████████████▄█████████████████▄▄██████████████▄███│
│   │██████████████████▄█████████████▄███████████████████▄█│
│   │█████████████████████▄████████████████████████████████│
│   │███████████████████████▄▄▄▄▄▄█████████████████████████│
│  0│▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄█████████████████████████████│
│   └──────────────────────────────────────────────────────│
│-59s                         -30s                      now│
╰──────────────────────────────────────────────────────────╯

abbbaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa__________________________0000000000000000000000000000a
a___a__________________________0000000000000000000000000000a
a___a__________________________0000000000000000000000000000a
a___a__________________________0000000000000000000000000000a
a___a__________________________0000000000000000000000000000a
a___a_____22222222_____________0000000000000222222220000000a
aaaaa111221111111122111111111111111111111122111111112221111a
a___a122221111111122221111111101111111122222111111112222111a
a___a222221111111122222211111101111112222222111111112222221a
a___a222221111111122222222211101111122222222111111112222222a
a___a222221111111122222222222222222222222222111111112222222a
aaaaa000000000000000000000000002222222222222111111112222222a
a___aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa_________________________aaaa______________________aaaa
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

____________________________________________________________
____________________________________________________________
_______________________________0000000000000000000000000000_
_______________________________0000000000000000000000000000_
_______________________________0000000000000000000000000000_
_______________________________0000000000000000000000000000_
____________2222_______________0000000000000__2222__0000000_
_____111_2111111112_1111111111111111111111_2111111112__1111_
_____1_22211111111222_11111111011111111__22211111111222_111_
_____222221111111122222_1111110111111_2222221111111122222_1_
_____222221111111122222222_11101111122222222111111112222222_
_____22222111111112222222222______2222222222111111112222222_
______________________________02222222222222111111112222222_
____________________________________________________________
____________________________________________________________
____________________________________________________________";

    const PICTURE_C: &str = r"╭mix───────────────────────────────────────────────────────────────────────────╮
│ 63│                                                                   ┌─────┐│
│   │                                    ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│climb││
│   │                                    ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│flat ││
│   │                                    ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│wave ││
│   │                                    ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿└─────┘│
│   │                                    ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │                                   ⢰⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │                                   ⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │                                   ⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │         ⢀⣀⣀⣀⣀                     ⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣀⣀⣀⣀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │      ⢀⣠⣾⣿⣿⣿⣿⣿⣿⣶⣄⡀                 ⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢀⣤⣶⣿⣿⣿⣿⣿⣿⣶⣄⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│ 32│⣤⣤⣤⣤⣤⣰⣿⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣿⣆⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣠⣿⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣿⣦⣤⣤⣤⣤⣤⣤⣤⣤│
│   │⣿⣿⣿⣰⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣄⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢠⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣄⣿⣿⣿⣿⣿⣿│
│   │⣿⢀⣴⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣦⡀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢀⣴⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣧⡀⣿⣿⣿⣿│
│   │⣰⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡄⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣠⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣆⣿⣿⣿│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣦⡀⣿⣿⣿⣿⣿⣿⣿⣿⣿⢸⣿⣿⣿⣿⣿⣿⣿⣿⣿⢀⣴⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣦⡀⣿│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⡀⣿⣿⣿⣿⣿⣿⣿⣿⣸⣿⣿⣿⣿⣿⣿⣿⣿⣠⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡄│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣦⡀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⢀⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣤⡀⣿⣿⣿⣿⣿⣿⣿⣿⣿⢀⣴⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣦⣄⡀⣿⣿⣿⣀⣠⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│  0│⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣀⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│
│   └──────────────────────────────────────────────────────────────────────────│
│-59s                                  -30s                                 now│
╰──────────────────────────────────────────────────────────────────────────────╯

abbbaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa___________________________________________________________________aaaaaaaa
a___a____________________________________0000000000000000000000000000000a00000aa
a___a____________________________________0000000000000000000000000000000a11111aa
a___a____________________________________0000000000000000000000000000000a22222aa
a___a____________________________________0000000000000000000000000000000aaaaaaaa
a___a____________________________________00000000000000000000000000000000000000a
a___a___________________________________000000000000000000000000000000000000000a
a___a___________________________________000000000000000000000000000000000000000a
a___a___________________________________000000000000000000000000000000000000000a
a___a_________22222_____________________000000000000000000000022220000000000000a
a___a______222222222222_________________000000000000000000222222222220000000000a
aaaaa11111221111111111221111111111111111111111111111111112211111111112211111111a
a___a11122211111111111122211111111111111011111111111111222111111111112222111111a
a___a12222211111111111122222111111111111011111111111122222111111111112222221111a
a___a22222211111111111122222211111111111011111111111222222111111111112222222111a
a___a22222211111111111122222222111111111011111111122222222111111111112222222221a
a___a22222211111111111122222222211111111011111111222222222111111111112222222222a
a___a22222211111111111122222222222111111011111122222222222111111111112222222222a
a___a22222211111111111122222222222221111011112222222222222111111111112222222222a
a___a22222211111111111122222222222222221012222222222222222111111111112222222222a
a___a22222211111111111122222222222222222222222222222222222111111111112222222222a
aaaaa00000000000000000000000000000000000022222222222222222111111111112222222222a
a___aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
aaaaa__________________________________aaaa_________________________________aaaa
aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________
________________________________________________________________________________";

    /// Returns the options that state the top of the axis of values. The
    /// three pictures above hold the axis of the first version, which ended 5
    /// percent above the largest value. The round ends of ADR 0113 end the axis
    /// at another number, so the pictures state the old end. The pictures also
    /// state the old width of the label column, which was 3 cells. The column
    /// of a chart with no unit now holds 6 cells.
    fn top_of(max: f64) -> PanelOptions<'static> {
        PanelOptions {
            max: Some(max),
            ..PanelOptions::default()
        }
    }

    #[test]
    fn a_composed_chart_of_the_shape_of_rx_and_tx_draws_the_cells_of_the_first_version() {
        let theme = Theme::default();
        let f = rx_and_tx();
        let p = TimeSeriesPanel::new("network", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false)
            .label_width(3)
            .options(top_of(42.0));
        assert_eq!(picture_of(&render(&p, 70, 12), &theme, 2), PICTURE_A);
    }

    #[test]
    fn a_composed_chart_of_three_series_with_the_marker_half_block_draws_the_cells_of_the_first_version()
     {
        let theme = Theme::default();
        let f = three_series_that_cross();
        let p = TimeSeriesPanel::new("mix", PanelData::Frames(&f), &theme)
            .filled(true)
            .marker(Marker::HalfBlock)
            .label_width(3)
            .options(top_of(63.0));
        assert_eq!(picture_of(&render(&p, 60, 16), &theme, 3), PICTURE_B);
    }

    #[test]
    fn a_composed_chart_of_three_series_with_a_legend_draws_the_cells_of_the_first_version() {
        let theme = Theme::default();
        let f = three_series_that_cross();
        let p = TimeSeriesPanel::new("mix", PanelData::Frames(&f), &theme)
            .filled(true)
            .label_width(3)
            .options(top_of(63.0));
        assert_eq!(picture_of(&render(&p, 80, 26), &theme, 3), PICTURE_C);
    }

    /// Returns the symbol of each cell inside the axes, and the series that
    /// the colour of the cell names. The function names a series by the
    /// colour that the given order of the series gives it.
    fn owners_of_cells(buf: &Buffer, lower: ratatui_core::style::Color) -> Vec<(String, bool)> {
        let (_, axis_y) = corner(buf);
        plot_columns(buf)
            .flat_map(|x| (1..axis_y).map(move |y| (x, y)))
            .map(|(x, y)| {
                let cell = &buf[(x, y)];
                (cell.symbol().to_string(), cell.fg == lower)
            })
            .collect()
    }

    #[test]
    fn the_order_of_two_series_does_not_change_a_cell_that_holds_no_line_of_both() {
        let theme = Theme::default();
        let first = filled_chart(&a_lower_and_a_higher_series(true), &theme, 60, 12);
        let second = filled_chart(&a_lower_and_a_higher_series(false), &theme, 60, 12);
        let one = owners_of_cells(&first, theme.series_color(0));
        let other = owners_of_cells(&second, theme.series_color(1));
        assert!(
            one.iter().any(|(_, lower)| *lower) && one.iter().any(|(_, lower)| !*lower),
            "The chart must show both series.\n{}",
            text(&first)
        );
        assert!(
            one == other,
            "The two orders must draw the same cells.\n{}\n\n{}",
            text(&first),
            text(&second)
        );
    }

    /// Returns a flat series at 30, and a series that jumps from 0 to 60
    /// between two values. The line of the jump crosses the flat series.
    fn a_flat_series_and_a_steep_climb() -> Vec<Frame> {
        let climb = (0..60)
            .map(|i| Some(if i < 29 { 0.0 } else { 60.0 }))
            .collect();
        frame_of(&[("climb", climb), ("flat", flat(30.0, 60))])
    }

    #[test]
    fn a_line_shows_in_the_fill_of_another_series_that_starts_higher_in_the_column() {
        let f = a_flat_series_and_a_steep_climb();
        let theme = Theme::default();
        let buf = filled_chart(&f, &theme, 70, 14);
        let (climb, flat) = (theme.series_color(0), theme.series_color(1));
        let found = plot_columns(&buf).any(|x| {
            let colours = column_colours(&buf, x);
            colours
                .iter()
                .position(|c| *c == Some(flat))
                .is_some_and(|top| {
                    colours[..top].contains(&Some(climb))
                        && colours[top + 1..].contains(&Some(climb))
                })
        });
        assert!(
            found,
            "No column shows the climb on both sides of the line of the flat series.\n{}",
            text(&buf)
        );
    }

    /// Draws a chart that holds the `Area` datasets of one series alone. The
    /// chart uses the plot, the axes, and the labels of the panel.
    fn reference_of_the_area_of(
        panel: &TimeSeriesPanel<'_>,
        series: usize,
        w: u16,
        h: u16,
    ) -> Buffer {
        let (plot, now) = panel.plot().expect("The frames hold a value.");
        let floor = plot.y_bounds[0];
        let s = &plot.series[series];
        let datasets: Vec<Dataset<'_>> = s
            .runs
            .iter()
            .map(|run| {
                Dataset::default()
                    .data(&s.points[run.clone()])
                    .marker(panel.marker.to_symbol())
                    .style(Style::default().fg(panel.theme.series_color(series)))
                    .graph_type(GraphType::Area)
                    .fill_to_y(floor)
            })
            .collect();
        let chart = Chart::new(datasets)
            .block(panel_block(panel.title, panel.theme, panel.focused, w))
            .x_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.x_bounds)
                    .labels(x_labels(plot.x_bounds, now, panel.theme.muted)),
            )
            .y_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.y_bounds)
                    .labels_alignment(Alignment::Right)
                    .labels(reference_labels(panel, &plot, w)),
            );
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        buf
    }

    #[test]
    fn a_cell_that_the_line_of_a_series_crosses_equals_the_cell_of_its_area_alone() {
        let f = a_lower_and_a_higher_series(true);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false);
        let buf = render(&p, 60, 12);
        let x = middle_column(&buf);
        let (_, axis_y) = corner(&buf);
        for series in 0..2 {
            let reference = reference_of_the_area_of(&p, series, 60, 12);
            // The top mark of the area alone is the cell that the line crosses.
            let y = (1..axis_y)
                .find(|&y| mark_colour(&reference, x, y).is_some())
                .expect("The series must show a cell.");
            assert_eq!(
                buf[(x, y)],
                reference[(x, y)],
                "The line of series {series} lost a dot of its own fill in row {y}.\n{}\n\n{}",
                text(&buf),
                text(&reference)
            );
        }
    }

    #[test]
    fn the_legend_lists_each_series_once_and_no_data_cell_replaces_a_cell_of_the_legend() {
        let f = frame_of(&[
            ("alpha", flat(90.0, 60)),
            ("beta", flat(80.0, 60)),
            ("gamma", flat(70.0, 60)),
        ]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(true);
        let out = text(&render(&p, 80, 26));
        for name in ["alpha", "beta", "gamma"] {
            assert_eq!(
                out.matches(name).count(),
                1,
                "The legend must list {name} once.\n{out}"
            );
        }
        for corner in ["┌", "┐", "└", "┘"] {
            assert!(
                out.matches(corner).count() >= 1,
                "The legend must keep its border.\n{out}"
            );
        }
        assert_eq!(
            out.matches('┌').count(),
            1,
            "The legend must keep its top left corner.\n{out}"
        );
        assert_eq!(
            out.matches('┐').count(),
            1,
            "The legend must keep its top right corner.\n{out}"
        );
        assert_eq!(
            out.matches('┘').count(),
            1,
            "The legend must keep its bottom right corner.\n{out}"
        );
    }

    const MARKERS: [Marker; 4] = [
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
    ];

    /// Returns the same filled panel of three series that holds a legend.
    fn three_series_with_a_legend() -> Vec<Frame> {
        let wave = (0..60)
            .map(|i| Some(50.0 + 30.0 * ((i as f64) / 5.0).sin()))
            .collect();
        frame_of(&[
            ("alphabetical", flat(90.0, 60)),
            ("beta", wave),
            ("gamma", flat(20.0, 60)),
        ])
    }

    #[test]
    fn a_filled_panel_drawn_twice_into_one_buffer_draws_the_cells_of_one_draw() {
        let f = three_series_with_a_legend();
        let theme = Theme::default();
        for marker in MARKERS {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .filled(true)
                .marker(marker);
            let once = render(&p, 90, 26);
            let mut twice = once.clone();
            p.render(Rect::new(0, 0, 90, 26), &mut twice);
            assert_eq!(
                once,
                twice,
                "The second draw changed the chart of the marker {marker:?}.\n{}\n\n{}",
                text(&once),
                text(&twice)
            );
        }
    }

    #[test]
    fn a_buffer_that_held_other_cells_gives_the_cells_of_a_blank_buffer_where_the_chart_draws_data()
    {
        let f = three_series_with_a_legend();
        let theme = Theme::default();
        for marker in MARKERS {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .filled(true)
                .show_legend(false)
                .marker(marker);
            let area = Rect::new(0, 0, 90, 26);
            let blank = render(&p, 90, 26);
            // Each old cell holds a full braille cell, a blue background, and
            // a bold style. The colour of the old cell changes from one cell to
            // the next, and it takes the colour of each series in turn. A data
            // cell of a series therefore equals an old cell in the symbol and
            // in the foreground at some places.
            let mut dirty = Buffer::empty(area);
            for y in 0..area.height {
                for x in 0..area.width {
                    dirty[(x, y)]
                        .set_symbol("\u{28FF}")
                        .set_fg(theme.series_color(usize::from(x + y) % 3))
                        .set_bg(Color::Blue)
                        .set_style(Style::default().add_modifier(Modifier::BOLD));
                }
            }
            p.render(area, &mut dirty);
            let (_, axis_y) = corner(&blank);
            let mut data = 0;
            for x in plot_columns(&blank) {
                for y in 1..axis_y {
                    if blank[(x, y)] == Cell::default() {
                        continue;
                    }
                    data += 1;
                    assert_eq!(
                        dirty[(x, y)],
                        blank[(x, y)],
                        "The cell ({x}, {y}) of the marker {marker:?} depends on the old cell.\n{}\n\n{}",
                        text(&blank),
                        text(&dirty)
                    );
                }
            }
            assert!(data > 300, "The chart must draw data cells.");
        }
    }

    /// Returns the place of the first cell of a text in a buffer.
    fn find_text(buf: &Buffer, word: &str) -> (u16, u16) {
        (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .find(|&(x, y)| {
                word.chars()
                    .enumerate()
                    .all(|(i, c)| buf[(x + i as u16, y)].symbol() == c.to_string())
            })
            .unwrap_or_else(|| panic!("The chart must hold the text {word}.\n{}", text(buf)))
    }

    #[test]
    fn each_name_of_the_legend_has_the_colour_of_its_series() {
        let f = three_series_with_a_legend();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(true);
        let buf = render(&p, 90, 26);
        for (k, name) in ["alphabetical", "beta", "gamma"].into_iter().enumerate() {
            let (x, y) = find_text(&buf, name);
            assert_eq!(
                buf[(x, y)].fg,
                theme.series_color(k),
                "The name {name} must hold the colour of series {k}.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn a_legend_that_does_not_fit_leaves_no_legend_of_one_name_in_the_chart() {
        // Six series make a legend that is too tall for the panel. The legend
        // of one name is shorter, and it would fit.
        let series: Vec<(String, Vec<Option<f64>>)> = (0..6)
            .map(|k| (format!("series{k}"), flat(10.0 + 15.0 * k as f64, 60)))
            .collect();
        let named: Vec<(&str, Vec<Option<f64>>)> = series
            .iter()
            .map(|(n, v)| (n.as_str(), v.clone()))
            .collect();
        let f = frame_of(&named);
        let theme = Theme::default();
        let shown = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(true);
        let hidden = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false);
        let out = render(&shown, 80, 12);
        assert!(
            !text(&out).contains("series"),
            "The legend of six names must not fit.\n{}",
            text(&out)
        );
        assert_eq!(
            out,
            render(&hidden, 80, 12),
            "A legend that does not fit must leave the chart as a chart with no legend."
        );
    }

    #[test]
    fn a_legend_that_fits_leaves_the_cells_outside_the_legend_as_a_chart_with_no_legend() {
        let f = three_series_with_a_legend();
        let theme = Theme::default();
        let shown = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(true);
        let hidden = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false);
        let (with, without) = (render(&shown, 90, 26), render(&hidden, 90, 26));
        let (x, y) = find_text(&with, "alphabetical");
        // The legend has one column of border on each side of the names, and
        // one row of border above the first name.
        let legend = Rect::new(x - 1, y - 1, 14, 5);
        for cy in 0..26 {
            for cx in 0..90 {
                if legend.contains((cx, cy).into()) {
                    continue;
                }
                assert_eq!(
                    with[(cx, cy)],
                    without[(cx, cy)],
                    "The legend changed the cell ({cx}, {cy}).\n{}\n\n{}",
                    text(&with),
                    text(&without)
                );
            }
        }
    }

    #[test]
    fn each_marker_draws_the_glyphs_of_its_own_in_a_composed_chart() {
        let f = a_lower_and_a_higher_series(true);
        let theme = Theme::default();
        let in_plot = |buf: &Buffer| -> Vec<String> {
            let (_, axis_y) = corner(buf);
            plot_columns(buf)
                .flat_map(|x| (1..axis_y).map(move |y| (x, y)))
                .map(|(x, y)| buf[(x, y)].symbol().to_string())
                .filter(|symbol| symbol != " ")
                .collect()
        };
        let is_braille = |symbol: &String| {
            symbol
                .chars()
                .any(|c| ('\u{2800}'..='\u{28FF}').contains(&c))
        };
        for marker in MARKERS {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .filled(true)
                .show_legend(false)
                .marker(marker);
            let buf = render(&p, 60, 12);
            let symbols = in_plot(&buf);
            assert!(!symbols.is_empty(), "The marker {marker:?} draws nothing.");
            match marker {
                Marker::Braille => assert!(
                    symbols.iter().all(is_braille),
                    "The marker Braille must draw braille characters only.\n{}",
                    text(&buf)
                ),
                Marker::Octant => assert!(
                    !symbols.iter().any(is_braille),
                    "The marker Octant must draw no braille character.\n{}",
                    text(&buf)
                ),
                Marker::HalfBlock => assert!(
                    symbols
                        .iter()
                        .all(|s| ["\u{2580}", "\u{2584}", "\u{2588}"].contains(&s.as_str())),
                    "The marker HalfBlock must draw half blocks only.\n{}",
                    text(&buf)
                ),
                Marker::Block => assert!(
                    symbols.iter().all(|s| s == "\u{2588}"),
                    "The marker Block must draw full blocks only.\n{}",
                    text(&buf)
                ),
                Marker::Line | Marker::HeavyLine => assert!(
                    symbols.iter().all(|s| "─│╭╮╯╰━┃┏┓┛┗".contains(s.as_str())),
                    "A line marker must draw box drawing characters only.\n{}",
                    text(&buf)
                ),
            }
        }
    }

    #[test]
    fn a_chart_of_more_than_256_series_shows_the_last_series_where_all_lines_share_a_cell() {
        let theme = Theme::default();
        let (last, before) = (299, 255);
        assert_ne!(
            theme.series_color(last),
            theme.series_color(before),
            "The test needs two series that hold two colours."
        );
        let series: Vec<(String, Vec<Option<f64>>)> = (0..=last)
            .map(|k| (format!("s{k}"), flat(5.0, 12)))
            .collect();
        let named: Vec<(&str, Vec<Option<f64>>)> = series
            .iter()
            .map(|(n, v)| (n.as_str(), v.clone()))
            .collect();
        let f = frame_of(&named);
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .filled(true)
            .show_legend(false);
        let buf = render(&p, 30, 10);
        let colours: Vec<_> = plot_columns(&buf)
            .flat_map(|x| column_colours(&buf, x))
            .flatten()
            .collect();
        assert!(!colours.is_empty(), "The chart must draw cells.");
        assert!(
            colours.iter().all(|c| *c == theme.series_color(last)),
            "Every cell must show the last series.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn a_series_with_a_hole_draws_no_fill_in_the_columns_of_the_hole_in_a_chart_of_two_series() {
        let mut high = flat(80.0, 60);
        high[20..40].fill(None);
        let f = frame_of(&[("high", high), ("low", flat(10.0, 60))]);
        let theme = Theme::default();
        let buf = filled_chart(&f, &theme, 70, 12);
        let columns = plot_columns(&buf);
        let width = columns.end - columns.start;
        let hole = columns.start + width * 24 / 59..columns.start + width * 35 / 59;
        for x in hole {
            let colours = column_colours(&buf, x);
            assert!(
                !colours.contains(&Some(theme.series_color(0))),
                "Column {x} shows the series that holds a hole.\n{}",
                text(&buf)
            );
            assert!(
                colours.contains(&Some(theme.series_color(1))),
                "Column {x} must still show the other series.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn every_marker_composes_a_chart_of_two_series_and_shows_both_colours() {
        let f = a_lower_and_a_higher_series(true);
        let theme = Theme::default();
        for marker in [
            Marker::Braille,
            Marker::Octant,
            Marker::HalfBlock,
            Marker::Block,
        ] {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .filled(true)
                .show_legend(false)
                .marker(marker);
            let buf = render(&p, 60, 12);
            let colours = column_colours(&buf, middle_column(&buf));
            for series in 0..2 {
                assert!(
                    colours.contains(&Some(theme.series_color(series))),
                    "The marker {marker:?} shows no cell of series {series}.\n{}",
                    text(&buf)
                );
            }
        }
    }

    /// Draws the chart that commit b35320a drew for a chart that is not filled:
    /// one `Line` dataset for each run of each series, and the name on the
    /// first run of each series.
    fn reference_of_the_lines(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
        let (plot, now) = panel.plot().expect("The frames hold a value.");
        let mut datasets = Vec::new();
        for (i, s) in plot.series.iter().enumerate() {
            for (r, run) in s.runs.iter().enumerate() {
                let ds = Dataset::default()
                    .data(&s.points[run.clone()])
                    .marker(panel.marker.to_symbol())
                    .style(Style::default().fg(panel.theme.series_color(i)))
                    .graph_type(GraphType::Line);
                datasets.push(if r == 0 { ds.name(s.name.clone()) } else { ds });
            }
        }
        let chart = Chart::new(datasets)
            .block(panel_block(panel.title, panel.theme, panel.focused, w))
            .x_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.x_bounds)
                    .labels(x_labels(plot.x_bounds, now, panel.theme.muted)),
            )
            .y_axis(
                Axis::default()
                    .style(panel.theme.axis)
                    .bounds(plot.y_bounds)
                    .labels_alignment(Alignment::Right)
                    .labels(reference_labels(panel, &plot, w)),
            );
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        buf
    }

    #[test]
    fn a_chart_that_is_not_filled_draws_the_cells_that_one_chart_of_lines_draws() {
        let mut middle = flat(50.0, 60);
        middle[10..20].fill(None);
        let f = frame_of(&[
            ("alpha", flat(90.0, 60)),
            ("beta", middle),
            ("gamma", flat(20.0, 60)),
        ]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(false);
        let buf = render(&p, 80, 26);
        let reference = reference_of_the_lines(&p, 80, 26);
        assert_eq!(
            text(&buf),
            text(&reference),
            "The chart draws other symbols than one chart of lines."
        );
        assert_eq!(
            buf, reference,
            "The chart draws other styles than one chart of lines."
        );
    }

    /// A gap in time between two values is not a hole. The line therefore
    /// joins the values at 2 seconds and at 10 seconds.
    #[test]
    fn a_line_chart_joins_two_values_with_a_gap_in_time_between_them() {
        let stamps = vec![0, 1_000, 2_000, 10_000, 11_000, 12_000];
        let values = [30.0, 40.0, 50.0, 60.0, 70.0, 80.0].map(Some).to_vec();
        let f = vec![Frame::named(
            "cpu",
            vec![Field::time("time", stamps), Field::f64("usage", values)],
        )];
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme).filled(false);
        let buf = render(&p, 62, 12);
        assert_eq!(
            empty_columns(&buf),
            0,
            "The line must cross the gap in time.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn collect_removes_a_hole_and_keeps_the_floor_above_zero() {
        let f = frames(vec![Some(80.0), None, Some(80.0)]);
        let plot = collect(&f).expect("The frames must hold data.");
        assert_eq!(
            plot.series[0].points.len(),
            2,
            "The function must remove the hole."
        );
        assert!(
            plot.y_bounds[0] > 0.0,
            "The bottom of the range must stay above zero."
        );
    }

    #[test]
    fn collect_widens_a_range_that_has_no_height() {
        let f = frames(vec![Some(5.0), Some(5.0), Some(5.0)]);
        let plot = collect(&f).expect("The frames must hold data.");
        assert!(
            plot.y_bounds[1] > plot.y_bounds[0],
            "A range that has no height would divide by zero. {:?}",
            plot.y_bounds
        );
    }

    #[test]
    fn collect_widens_a_range_that_has_no_width() {
        let f = frames(vec![Some(5.0)]);
        let plot = collect(&f).expect("The frames must hold data.");
        assert!(plot.x_bounds[1] > plot.x_bounds[0], "{:?}", plot.x_bounds);
    }

    #[test]
    fn collect_ignores_a_value_that_is_not_finite() {
        let f = frames(vec![Some(1.0), Some(f64::NAN), Some(2.0)]);
        let plot = collect(&f).expect("The frames must hold data.");
        assert_eq!(plot.series[0].points.len(), 2);
    }

    /// Returns the time of each point of each run of the first series, in
    /// seconds. The helper `frames` puts one value at each second.
    ///
    /// The function returns `None` when `collect` finds no value to draw.
    fn run_seconds(values: Vec<Option<f64>>) -> Option<Vec<Vec<i64>>> {
        let plot = collect(&frames(values))?;
        let series = &plot.series[0];
        let runs = series
            .runs
            .iter()
            .map(|run| {
                series.points[run.clone()]
                    .iter()
                    .map(|(t, _)| (*t / 1000.0) as i64)
                    .collect()
            })
            .collect();
        Some(runs)
    }

    #[test]
    fn collect_cuts_a_series_at_a_hole_at_the_start_in_the_middle_and_at_the_end() {
        assert_eq!(
            run_seconds(vec![None, Some(1.0), Some(2.0)]),
            Some(vec![vec![1, 2]])
        );
        assert_eq!(
            run_seconds(vec![Some(0.0), None, Some(2.0)]),
            Some(vec![vec![0], vec![2]])
        );
        assert_eq!(
            run_seconds(vec![Some(0.0), Some(1.0), None]),
            Some(vec![vec![0, 1]])
        );
    }

    #[test]
    fn collect_makes_one_cut_for_two_holes_next_to_each_other() {
        assert_eq!(
            run_seconds(vec![Some(0.0), None, None, Some(3.0)]),
            Some(vec![vec![0], vec![3]])
        );
    }

    #[test]
    fn collect_keeps_a_run_of_one_point_between_two_holes() {
        assert_eq!(
            run_seconds(vec![Some(0.0), None, Some(2.0), None, Some(4.0)]),
            Some(vec![vec![0], vec![2], vec![4]])
        );
    }

    #[test]
    fn collect_finds_no_value_in_a_series_of_holes_alone() {
        assert_eq!(run_seconds(vec![None, None, None]), None);
        assert_eq!(run_seconds(vec![Some(f64::NAN), None]), None);
    }

    #[test]
    fn collect_cuts_a_series_at_each_value_that_is_not_finite() {
        let values = vec![
            Some(0.0),
            Some(f64::NAN),
            Some(2.0),
            Some(f64::INFINITY),
            Some(4.0),
            Some(f64::NEG_INFINITY),
            Some(6.0),
        ];
        assert_eq!(
            run_seconds(values),
            Some(vec![vec![0], vec![2], vec![4], vec![6]])
        );
    }

    /// A gap in time between two values is not a hole, so the series holds one
    /// run.
    #[test]
    fn collect_keeps_a_gap_in_time_inside_one_run() {
        let stamps = vec![0, 1_000, 10_000];
        let values = vec![Some(1.0), Some(2.0), Some(3.0)];
        let f = vec![Frame::named(
            "cpu",
            vec![Field::time("time", stamps), Field::f64("usage", values)],
        )];
        let plot = collect(&f).expect("The frames must hold data.");
        assert_eq!(plot.series[0].runs, vec![0..3]);
    }

    #[test]
    fn the_panel_draws_nothing_in_a_small_area() {
        let f = frames(vec![Some(1.0), Some(2.0)]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("CPU", PanelData::Frames(&f), &theme);
        for (w, h) in [(0, 0), (1, 1), (2, 2), (2, 20), (20, 2)] {
            let _ = render(&p, w, h);
        }
    }

    #[test]
    fn a_limit_of_the_panel_moves_the_ends_of_the_axis() {
        let frames = frames(vec![Some(10.0), Some(20.0)]);
        let mut plot = collect(&frames).expect("The frames hold data.");
        apply_limits(&mut plot, Some(0.0), Some(100.0));
        assert_eq!(plot.y_bounds, [0.0, 100.0]);
    }

    #[test]
    fn a_limit_of_the_panel_that_is_not_correct_leaves_the_axis_alone() {
        let frames = frames(vec![Some(10.0), Some(20.0)]);
        let mut plot = collect(&frames).expect("The frames hold data.");
        let before = plot.y_bounds;
        // The chart would divide by zero for an axis of no height.
        apply_limits(&mut plot, Some(50.0), Some(50.0));
        assert_eq!(plot.y_bounds, before);
        apply_limits(&mut plot, Some(f64::NAN), Some(f64::INFINITY));
        assert_eq!(plot.y_bounds, before);
    }

    #[test]
    fn the_panel_draws_the_axis_that_its_limits_state() {
        let f = frames(vec![Some(10.0), Some(20.0)]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme).options(PanelOptions {
            unit: Some("percent"),
            min: Some(0.0),
            max: Some(100.0),
            ..Default::default()
        });
        let out = text(&render(&p, 40, 10));
        assert!(out.contains("100%"), "The panel drew this. {out}");
    }

    /// A person who moves the range one hour into the past must not read
    /// "now" at the right edge of a panel. The panel measured every label from
    /// the newest point before it took a window, so the right label was always
    /// "now".
    #[test]
    fn a_panel_that_draws_a_window_in_the_past_writes_no_label_that_reads_now() {
        let f = frames(vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)]);
        let theme = Theme::default();
        let window = TimeWindow {
            from: 0,
            to: 3_000,
            now: 3_603_000,
        };
        let p = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme).window(window);
        let out = text(&render(&p, 40, 10));
        assert!(
            !out.contains("now"),
            "No place on this axis is the present moment. {out}"
        );
    }

    /// A panel draws the window that a person asked for. A data source that
    /// covers one part of that window therefore fills one part of the panel.
    /// A person then sees how much of the window that data source holds.
    #[test]
    fn a_window_that_the_data_covers_in_part_leaves_the_rest_of_the_axis_empty() {
        let f = frames(vec![Some(10.0), Some(20.0)]);
        let mut plot = collect(&f).expect("The frames must hold data.");
        assert_eq!(plot.x_bounds, [0.0, 1_000.0], "The data covers one second.");
        cover_window(
            &mut plot,
            TimeWindow {
                from: -300_000,
                to: 1_000,
                now: 1_000,
            },
        );
        assert_eq!(
            plot.x_bounds,
            [-300_000.0, 1_000.0],
            "The axis must cover the whole window."
        );
    }

    /// A chart that takes no grid of time keeps the rule that each chart had
    /// before the grid: a point just outside the window widens the axis of
    /// time. A chart on the grid holds the window alone, and the test
    /// `a_point_outside_the_window_does_not_widen_the_axis_of_time` records
    /// that rule.
    #[test]
    fn a_point_outside_the_window_widens_the_axis_of_a_chart_with_no_grid() {
        let f = frames(vec![Some(10.0), Some(20.0), Some(30.0)]);
        let mut plot = collect(&f).expect("The frames must hold data.");
        cover_window(
            &mut plot,
            TimeWindow {
                from: 500,
                to: 1_500,
                now: 1_500,
            },
        );
        assert_eq!(
            plot.x_bounds,
            [0.0, 2_000.0],
            "The chart must draw every point."
        );
    }

    #[test]
    fn last_value_returns_the_most_recent_value() {
        let f = frames(vec![Some(1.0), Some(9.0), None]);
        assert_eq!(last_value(&f), Some((1000, 9.0)));
    }

    #[test]
    fn last_value_returns_none_for_frames_that_hold_no_value() {
        assert_eq!(last_value(&[]), None);
        assert_eq!(last_value(&frames(vec![None])), None);
    }

    /// A caller can state any number in a window. A panel must still draw.
    #[test]
    fn a_window_at_the_limits_of_the_number_draws_without_a_panic() {
        let f = frames(vec![Some(10.0), Some(50.0), Some(20.0)]);
        let theme = Theme::default();
        let ends = [i64::MIN, 0, i64::MAX];
        for from in ends {
            for to in ends {
                for now in ends {
                    let window = TimeWindow { from, to, now };
                    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).window(window);
                    let out = text(&render(&p, 40, 10));
                    assert!(out.contains('p'), "The panel drew nothing. {out}");
                }
            }
        }
    }

    // The tests below hold the rule of ADR 0102 in docs/contributor/adr. A
    // chart of one series can colour its cells by their height.

    /// Returns one series of 60 values that rises from 0 to 90.
    fn a_rise_from_0_to_90() -> Vec<Frame> {
        let values = (0..60).map(|i| Some(f64::from(i) * 90.0 / 59.0)).collect();
        frame_of(&[("load", values)])
    }

    /// The options of a chart whose axis of values runs from 0 to 90.
    fn from_0_to_90() -> PanelOptions<'static> {
        PanelOptions {
            min: Some(0.0),
            max: Some(90.0),
            ..PanelOptions::default()
        }
    }

    /// Draws the rise from 0 to 90 on an axis from 0 to 90. The chart of 60 by
    /// 13 cells holds 9 rows of plot, so each third of the axis holds 3 rows.
    fn rise(gradient: Option<&Gradient>, filled: bool, marker: Marker) -> Buffer {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(from_0_to_90())
            .filled(filled)
            .marker(marker)
            .gradient(gradient);
        render(&p, 60, 13)
    }

    #[test]
    fn a_chart_reads_the_gradient_that_its_options_state() {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        let gradient = Gradient::default();
        let from_options =
            TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme).options(PanelOptions {
                gradient: Some(&gradient),
                ..from_0_to_90()
            });
        assert_eq!(
            render(&from_options, 60, 13),
            rise(Some(&gradient), true, Marker::Braille),
            "The gradient of the options draws the chart of the builder."
        );
        assert_ne!(
            render(&from_options, 60, 13),
            rise(None, true, Marker::Braille),
            "The gradient of the options must change the chart."
        );
    }

    #[test]
    fn the_gradient_of_the_builder_wins_over_the_gradient_of_the_options() {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        let of_options = Gradient::default();
        let of_builder = Gradient {
            colors: vec!["blue".into(), "white".into()],
            ..Gradient::default()
        };
        let both = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                gradient: Some(&of_options),
                ..from_0_to_90()
            })
            .gradient(Some(&of_builder));
        assert_eq!(
            render(&both, 60, 13),
            rise(Some(&of_builder), true, Marker::Braille)
        );
    }

    /// Returns each colour that the data cells of one row of the plot hold.
    /// A marker of half blocks holds a colour in the background too.
    fn row_colours(buf: &Buffer, y: u16) -> Vec<Color> {
        let mut colours = Vec::new();
        for x in plot_columns(buf) {
            let cell = &buf[(x, y)];
            if cell.symbol() != " " {
                colours.push(cell.fg);
            }
            if cell.bg != Color::Reset {
                colours.push(cell.bg);
            }
        }
        colours.sort_by_key(|c| format!("{c:?}"));
        colours.dedup();
        colours
    }

    #[test]
    fn the_cells_of_the_plot_lie_between_the_two_axes_and_the_border() {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        for (w, h) in [(60, 13), (40, 8), (110, 32), (30, 6)] {
            let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme);
            let area = Rect::new(0, 0, w, h);
            let (plot, now) = p.plot().expect("The panel holds data.");
            let block = panel_block("Load", &theme, false, w);
            let labels = p.value_axis_labels(&plot);
            let parts = p.parts_with_labels(&plot, now, area, block, labels);
            let (axis_x, axis_y) = corner(&render(&p, w, h));
            assert_eq!(
                plot_cells(&parts, &plot, area),
                Some((axis_x + 1..w - 1, 1..axis_y)),
                "A chart of {w} by {h} cells."
            );
        }
    }

    #[test]
    fn the_value_of_a_row_is_the_value_at_the_middle_of_that_row() {
        let rows = 1..10;
        assert_eq!(row_value(1, &rows, [0.0, 90.0]), 85.0);
        assert_eq!(row_value(5, &rows, [0.0, 90.0]), 45.0);
        assert_eq!(row_value(9, &rows, [0.0, 90.0]), 5.0);
        assert_eq!(row_value(1, &(1..3), [-10.0, 10.0]), 5.0);
    }

    #[test]
    fn a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band() {
        let gradient = Gradient::default();
        for marker in MARKERS {
            for filled in [true, false] {
                let buf = rise(Some(&gradient), filled, marker);
                let (_, axis_y) = corner(&buf);
                assert_eq!(axis_y, 10, "The chart holds 9 rows of plot.");
                for (rows, colour) in [
                    (1..4, Color::Red),
                    (4..7, Color::Yellow),
                    (7..10, Color::Green),
                ] {
                    for y in rows {
                        assert_eq!(
                            row_colours(&buf, y),
                            vec![colour],
                            "Row {y}, the marker {marker:?}, filled {filled}.\n{}",
                            text(&buf)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_gradient_changes_the_colour_of_a_cell_and_not_its_symbol() {
        let gradient = Gradient::default();
        for marker in MARKERS {
            for filled in [true, false] {
                assert_eq!(
                    text(&rise(Some(&gradient), filled, marker)),
                    text(&rise(None, filled, marker)),
                    "The marker {marker:?}, filled {filled}."
                );
            }
        }
    }

    #[test]
    fn a_gradient_changes_no_cell_of_the_border_the_axes_and_the_labels() {
        let gradient = Gradient::default();
        for marker in MARKERS {
            let with = rise(Some(&gradient), true, marker);
            let without = rise(None, true, marker);
            let (_, axis_y) = corner(&with);
            let columns = plot_columns(&with);
            let mut changed = 0;
            for y in 0..with.area.height {
                for x in 0..with.area.width {
                    if with[(x, y)] == without[(x, y)] {
                        continue;
                    }
                    changed += 1;
                    assert!(
                        (1..axis_y).contains(&y) && columns.contains(&x),
                        "The cell at column {x}, row {y} lies outside the plot. {marker:?}"
                    );
                    assert_ne!(
                        without[(x, y)].symbol(),
                        " ",
                        "The cell at column {x}, row {y} holds no data. {marker:?}"
                    );
                }
            }
            assert!(changed > 0, "The gradient changed no cell. {marker:?}");
        }
    }

    #[test]
    fn a_gradient_leaves_a_chart_of_two_series_as_it_is() {
        let f = a_lower_and_a_higher_series(true);
        let theme = Theme::default();
        let gradient = Gradient::default();
        for filled in [true, false] {
            let plain = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).filled(filled);
            let with = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .filled(filled)
                .gradient(Some(&gradient));
            assert_eq!(
                render(&with, 90, 20),
                render(&plain, 90, 20),
                "A chart of two series keeps the colour of each series. Filled {filled}."
            );
        }
    }

    #[test]
    fn a_chart_with_stated_levels_starts_each_colour_at_its_level() {
        // The chart of 60 by 14 cells holds 10 rows of plot. The values at the
        // middle of the rows are 95, 85, 75, and so on down to 5.
        let f = frame_of(&[(
            "load",
            (0..60).map(|i| Some(f64::from(i) * 100.0 / 59.0)).collect(),
        )]);
        let theme = Theme::default();
        let gradient = Gradient {
            levels: vec![60.0, 85.0],
            ..Gradient::default()
        };
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(100.0),
                ..PanelOptions::default()
            })
            .gradient(Some(&gradient));
        let buf = render(&p, 60, 14);
        let colours: Vec<Vec<Color>> = (1..11).map(|y| row_colours(&buf, y)).collect();
        let mut want = vec![vec![Color::Red]; 2];
        want.extend(vec![vec![Color::Yellow]; 2]);
        want.extend(vec![vec![Color::Green]; 6]);
        assert_eq!(colours, want, "{}", text(&buf));
    }

    /// Returns the colour of each of the 10 rows of the plot of a chart of a
    /// rate in `bytes/s`. The data rise from 0 to 100 bytes. The axis runs from
    /// 0 to 100 bytes, and the panel states that axis as `max`.
    fn rows_of_a_rate(max: f64, bits: bool, levels: Vec<f64>) -> Vec<Vec<Color>> {
        let f = frame_of(&[(
            "rate",
            (0..60).map(|i| Some(f64::from(i) * 100.0 / 59.0)).collect(),
        )]);
        let theme = Theme::default();
        let gradient = Gradient {
            levels,
            ..Gradient::default()
        };
        let p = TimeSeriesPanel::new("Rate", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                unit: Some("bytes/s"),
                bits: Some(bits),
                min: Some(0.0),
                max: Some(max),
                ..PanelOptions::default()
            })
            .gradient(Some(&gradient));
        let buf = render(&p, 60, 14);
        (1..11).map(|y| row_colours(&buf, y)).collect()
    }

    /// The colours of 10 rows when the first level lies at 50 bytes, which is
    /// the middle of the axis. The second level lies at the top of the axis.
    fn first_level_at_the_middle() -> Vec<Vec<Color>> {
        let mut want = vec![vec![Color::Yellow]; 5];
        want.extend(vec![vec![Color::Green]; 5]);
        want
    }

    #[test]
    fn a_level_of_a_panel_in_bits_starts_its_colour_at_that_count_of_bits_in_bytes() {
        // The levels 400 and 800 count bits. They are 50 and 100 bytes.
        assert_eq!(
            rows_of_a_rate(800.0, true, vec![400.0, 800.0]),
            first_level_at_the_middle()
        );
    }

    #[test]
    fn a_level_of_a_panel_in_bytes_starts_its_colour_at_that_count_of_bytes() {
        // The levels 400 and 800 count bytes, and the axis ends at 100 bytes.
        // No value reaches the first level, so every row holds the first colour.
        assert_eq!(
            rows_of_a_rate(100.0, false, vec![400.0, 800.0]),
            vec![vec![Color::Green]; 10]
        );
    }

    #[test]
    fn levels_in_equal_parts_do_not_move_when_the_panel_shows_bits() {
        // Equal parts of the axis hold bytes in both cases. The max differs
        // only because the panel in bits states its max in bits.
        assert_eq!(
            rows_of_a_rate(800.0, true, Vec::new()),
            rows_of_a_rate(100.0, false, Vec::new())
        );
    }

    #[test]
    fn a_blend_writes_a_different_colour_in_two_rows_of_one_band() {
        let gradient = Gradient {
            blend: true,
            ..Gradient::default()
        };
        let buf = rise(Some(&gradient), true, Marker::Braille);
        // Rows 4, 5, and 6 are the band of the second colour. Row 5 holds the
        // anchor of that colour, and the rows beside it hold a mix.
        let band: Vec<Vec<Color>> = (4..7).map(|y| row_colours(&buf, y)).collect();
        for row in &band {
            assert!(
                matches!(row.as_slice(), [Color::Rgb(..)]),
                "Each row of a blend holds one 24-bit colour. {row:?}"
            );
        }
        assert_ne!(band[0], band[1]);
        assert_ne!(band[1], band[2]);
        assert_eq!(
            band[1],
            vec![Color::Rgb(205, 205, 0)],
            "Row 5 is the anchor."
        );
        // The top row and the bottom row hold the anchors of the two end
        // colours.
        assert_eq!(row_colours(&buf, 2), vec![Color::Rgb(205, 0, 0)]);
        assert_eq!(row_colours(&buf, 8), vec![Color::Rgb(0, 205, 0)]);
    }

    #[test]
    fn a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient() {
        for gradient in [
            Gradient {
                colors: vec!["green".into()],
                ..Gradient::default()
            },
            Gradient {
                colors: vec!["green".into(), "orange".into()],
                ..Gradient::default()
            },
            Gradient {
                levels: vec![50.0],
                ..Gradient::default()
            },
        ] {
            assert_eq!(
                rise(Some(&gradient), true, Marker::Braille),
                rise(None, true, Marker::Braille),
                "{gradient:?}"
            );
        }
    }

    #[test]
    fn a_gradient_chart_drawn_twice_into_one_buffer_draws_the_cells_of_one_draw() {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        let gradient = Gradient::default();
        for marker in MARKERS {
            let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
                .options(from_0_to_90())
                .marker(marker)
                .gradient(Some(&gradient));
            let once = render(&p, 60, 13);
            let mut twice = once.clone();
            p.render(Rect::new(0, 0, 60, 13), &mut twice);
            assert_eq!(once, twice, "The marker {marker:?}.");
        }
    }

    #[test]
    fn a_series_that_stays_low_shows_the_first_colour_of_the_gradient_alone() {
        let f = frame_of(&[("load", flat(5.0, 60))]);
        let theme = Theme::default();
        let gradient = Gradient::default();
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(from_0_to_90())
            .gradient(Some(&gradient));
        let buf = render(&p, 60, 13);
        let all: Vec<Color> = (1..10).flat_map(|y| row_colours(&buf, y)).collect();
        assert!(!all.is_empty(), "The chart holds data.");
        assert!(
            all.iter().all(|c| *c == Color::Green),
            "A low value shows the first colour alone. {all:?}"
        );
    }

    // The tests below hold the rule of ADR 0109 in docs/contributor/adr. A
    // chart with a gradient and with few rows keeps the hot colours.

    /// Returns a gradient of steps that holds the stated colours.
    fn gradient_of(colors: &[&str]) -> Gradient {
        Gradient {
            colors: colors.iter().map(|name| (*name).to_string()).collect(),
            ..Gradient::default()
        }
    }

    /// Draws the rise from 0 to 90 on a chart whose plot holds `rows` rows.
    /// Returns the colours of the data cells of each row, from the top row
    /// down.
    fn colours_of_each_row(
        rows: u16,
        gradient: &Gradient,
        filled: bool,
        marker: Marker,
    ) -> Vec<Vec<Color>> {
        let f = a_rise_from_0_to_90();
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(from_0_to_90())
            .filled(filled)
            .marker(marker)
            .gradient(Some(gradient));
        let buf = render(&p, 60, rows + 4);
        let (_, axis_y) = corner(&buf);
        assert_eq!(axis_y - 1, rows, "The plot must hold {rows} rows.");
        (1..axis_y).map(|y| row_colours(&buf, y)).collect()
    }

    /// The five colours of a long gradient, from the cool end to the hot end.
    const FIVE: [&str; 5] = ["blue", "cyan", "green", "yellow", "red"];

    #[test]
    fn a_plot_of_two_rows_loses_the_first_colour_and_keeps_the_last_two() {
        let gradient = Gradient::default();
        for filled in [true, false] {
            assert_eq!(
                colours_of_each_row(2, &gradient, filled, Marker::Braille),
                vec![vec![Color::Red], vec![Color::Yellow]],
                "The top row is red, and the bottom row is yellow. Filled {filled}."
            );
        }
    }

    #[test]
    fn a_plot_of_one_row_takes_the_colour_of_each_value_and_not_the_last_colour() {
        // The row holds the three colours of a rise from 0 to 90. The test
        // lists the colours in the order of their names.
        for filled in [true, false] {
            assert_eq!(
                colours_of_each_row(1, &Gradient::default(), filled, Marker::Braille),
                vec![vec![Color::Green, Color::Red, Color::Yellow]],
                "Filled {filled}."
            );
            assert_eq!(
                colours_of_each_row(1, &gradient_of(&FIVE), filled, Marker::Braille),
                vec![vec![
                    Color::Blue,
                    Color::Cyan,
                    Color::Green,
                    Color::Red,
                    Color::Yellow
                ]],
                "Filled {filled}."
            );
        }
    }

    #[test]
    fn each_marker_keeps_the_last_two_colours_on_a_plot_of_two_rows() {
        for marker in MARKERS {
            assert_eq!(
                colours_of_each_row(2, &Gradient::default(), true, marker),
                vec![vec![Color::Red], vec![Color::Yellow]],
                "The marker {marker:?}."
            );
        }
    }

    #[test]
    fn a_plot_with_a_row_for_each_colour_takes_the_colour_at_the_middle_of_each_row() {
        let gradient = Gradient::default();
        let (red, yellow, green) = (vec![Color::Red], vec![Color::Yellow], vec![Color::Green]);
        assert_eq!(
            colours_of_each_row(3, &gradient, true, Marker::Braille),
            vec![red.clone(), yellow.clone(), green.clone()]
        );
        assert_eq!(
            colours_of_each_row(4, &gradient, true, Marker::Braille),
            vec![red.clone(), red, yellow, green],
            "The fourth row goes to the hottest colour (ADR 0216)."
        );
    }

    #[test]
    fn a_gradient_of_two_colours_keeps_both_colours_on_a_plot_of_one_row() {
        let gradient = gradient_of(&["blue", "magenta"]);
        // The rise reaches 90, so it passes the level 80 at its right end. The
        // gradient with no level changes colour at 45.
        let high_level = Gradient {
            levels: vec![80.0],
            ..gradient.clone()
        };
        for one_row in [&gradient, &high_level] {
            assert_eq!(
                colours_of_each_row(1, one_row, true, Marker::Braille),
                vec![vec![Color::Blue, Color::Magenta]]
            );
        }
        assert_eq!(
            colours_of_each_row(2, &gradient, true, Marker::Braille),
            vec![vec![Color::Magenta], vec![Color::Blue]],
            "Two rows hold both colours, so the rule of the middle of a row applies."
        );
    }

    #[test]
    fn a_gradient_of_five_colours_keeps_one_hot_colour_for_each_row() {
        let gradient = gradient_of(&FIVE);
        let one = |c: Color| vec![c];
        assert_eq!(
            colours_of_each_row(2, &gradient, true, Marker::Braille),
            vec![one(Color::Red), one(Color::Yellow)]
        );
        assert_eq!(
            colours_of_each_row(3, &gradient, true, Marker::Braille),
            vec![one(Color::Red), one(Color::Yellow), one(Color::Green)]
        );
        assert_eq!(
            colours_of_each_row(4, &gradient, true, Marker::Braille),
            vec![
                one(Color::Red),
                one(Color::Yellow),
                one(Color::Green),
                one(Color::Cyan)
            ]
        );
        assert_eq!(
            colours_of_each_row(5, &gradient, true, Marker::Braille),
            vec![
                one(Color::Red),
                one(Color::Yellow),
                one(Color::Green),
                one(Color::Cyan),
                one(Color::Blue)
            ],
            "Five rows hold the five colours."
        );
    }

    #[test]
    fn a_blend_on_a_plot_with_two_rows_takes_the_last_colours_with_no_mix() {
        let blend = Gradient {
            blend: true,
            ..Gradient::default()
        };
        let (red, yellow, green) = (
            vec![Color::Rgb(205, 0, 0)],
            vec![Color::Rgb(205, 205, 0)],
            vec![Color::Rgb(0, 205, 0)],
        );
        assert_eq!(
            colours_of_each_row(2, &blend, true, Marker::Braille),
            vec![red.clone(), yellow.clone()]
        );
        assert_eq!(
            colours_of_each_row(3, &blend, true, Marker::Braille),
            vec![red, yellow, green],
            "Three rows hold the anchor of each colour, as before."
        );
    }

    #[test]
    fn stated_levels_do_not_change_the_rule_of_a_plot_with_few_rows() {
        let gradient = Gradient {
            levels: vec![70.0, 85.0],
            ..Gradient::default()
        };
        // The middles of the two rows are 67.5 and 22.5. Both lie below the
        // first level, so the rule of the middle gives green two times.
        assert_eq!(
            colours_of_each_row(2, &gradient, true, Marker::Braille),
            vec![vec![Color::Red], vec![Color::Yellow]]
        );
    }

    #[test]
    fn a_narrow_band_of_stated_levels_can_hold_no_row_on_a_plot_with_enough_rows() {
        let gradient = Gradient {
            levels: vec![40.0, 44.0],
            ..Gradient::default()
        };
        // The middles of the three rows are 75, 45, and 15. No middle lies in
        // the band from 40 to 44, so no row is yellow. ADR 0109 keeps this
        // rule, because the file states those levels.
        assert_eq!(
            colours_of_each_row(3, &gradient, true, Marker::Braille),
            vec![vec![Color::Red], vec![Color::Red], vec![Color::Green]]
        );
    }

    #[test]
    fn equal_parts_lose_no_colour_on_a_plot_with_a_row_for_each_colour() {
        for count in 2..=6_usize {
            let names: Vec<&str> = FIVE
                .iter()
                .copied()
                .chain(["magenta"])
                .take(count)
                .collect();
            let gradient = gradient_of(&names)
                .on_axis([0.0, 90.0])
                .expect("The gradient is correct.");
            for rows in count..=40 {
                let rows_of_plot = 1..1 + u16::try_from(rows).expect("The count is small.");
                let mut seen: Vec<Option<&str>> = rows_of_plot
                    .clone()
                    .map(|y| row_colour(y, &rows_of_plot, [0.0, 90.0], &gradient).name())
                    .collect();
                seen.dedup();
                assert_eq!(
                    seen.len(),
                    count,
                    "{count} colours on {rows} rows must show each colour. {seen:?}"
                );
            }
        }
    }

    #[test]
    fn the_colour_of_a_row_is_the_colour_at_its_middle_when_the_rows_divide_equally() {
        let gradient = Gradient::default()
            .on_axis([0.0, 90.0])
            .expect("The gradient is correct.");
        let rows = 1..10;
        for y in rows.clone() {
            assert_eq!(
                row_colour(y, &rows, [0.0, 90.0], &gradient),
                gradient.color_at(row_value(y, &rows, [0.0, 90.0])),
                "Row {y}."
            );
        }
    }

    // The tests below hold the rule of ADR 0216 in docs/contributor/adr. The
    // rows that remain go to the hottest colours.

    /// Draws a plot of `rows` rows. Returns the count of the rows of each colour
    /// of [`FIVE`], from the coldest colour to the hottest colour.
    fn rows_of_each_of_five(rows: u16, gradient: &Gradient, marker: Marker) -> Vec<usize> {
        let drawn = colours_of_each_row(rows, gradient, true, marker);
        let mut runs: Vec<(Vec<Color>, usize)> = Vec::new();
        for row in drawn {
            match runs.last_mut() {
                Some((colour, count)) if *colour == row => *count += 1,
                _ => runs.push((row, 1)),
            }
        }
        runs.reverse();
        let colours: Vec<Vec<Color>> = runs.iter().map(|run| run.0.clone()).collect();
        let five = [
            Color::Blue,
            Color::Cyan,
            Color::Green,
            Color::Yellow,
            Color::Red,
        ];
        assert_eq!(colours, five.map(|colour| vec![colour]), "{rows} rows.");
        runs.into_iter().map(|run| run.1).collect()
    }

    #[test]
    fn the_rows_that_remain_go_to_the_hottest_colours_of_a_chart() {
        for marker in MARKERS {
            for (rows, want) in [
                (6, [1, 1, 1, 1, 2]),
                (7, [1, 1, 1, 2, 2]),
                (8, [1, 1, 2, 2, 2]),
                (9, [1, 2, 2, 2, 2]),
                (10, [2, 2, 2, 2, 2]),
            ] {
                assert_eq!(
                    rows_of_each_of_five(rows, &gradient_of(&FIVE), marker),
                    want,
                    "{rows} rows, the marker {marker:?}."
                );
            }
        }
    }

    #[test]
    fn levels_that_a_file_states_keep_the_colour_at_the_middle_of_each_row() {
        // The levels are the levels of equal parts. The chart showed these
        // counts for equal parts too, before ADR 0216.
        let gradient = Gradient {
            levels: vec![18.0, 36.0, 54.0, 72.0],
            ..gradient_of(&FIVE)
        };
        for (rows, want) in [
            (6, [1, 1, 2, 1, 1]),
            (7, [1, 2, 1, 2, 1]),
            (8, [2, 1, 2, 1, 2]),
            (9, [2, 2, 1, 2, 2]),
            (10, [2, 2, 2, 2, 2]),
        ] {
            assert_eq!(
                rows_of_each_of_five(rows, &gradient, Marker::Braille),
                want,
                "{rows} rows."
            );
        }
    }

    #[test]
    fn a_blend_keeps_the_colour_at_the_middle_of_each_row() {
        let blend = Gradient {
            blend: true,
            ..gradient_of(&FIVE)
        };
        let on_axis = blend
            .on_axis([0.0, 90.0])
            .expect("The gradient is correct.");
        for rows in [5, 7, 9] {
            let plot = 1..1 + rows;
            let want: Vec<Vec<Color>> = plot
                .clone()
                .map(|y| {
                    vec![terminal_color(on_axis.color_at(row_value(
                        y,
                        &plot,
                        [0.0, 90.0],
                    )))]
                })
                .collect();
            assert_eq!(
                colours_of_each_row(rows, &blend, true, Marker::Braille),
                want,
                "{rows} rows."
            );
        }
    }

    #[test]
    fn a_chart_whose_axis_comes_from_the_data_gives_the_rows_that_remain_to_the_hot_colours() {
        // The values are negative, and the panel states no end of the axis. The
        // hot colour stands at the top, and not far from zero.
        let f = frame_of(&[("load", (0..60).map(|i| Some(f64::from(i) - 80.0)).collect())]);
        let theme = Theme::default();
        let gradient = Gradient::default();
        let p =
            TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme).gradient(Some(&gradient));
        let bounds = p.plot().expect("The panel holds data.").0.y_bounds;
        assert!(bounds[0] < 0.0, "{bounds:?}");
        let parts = p
            .gradient_of(&p.plot().expect("The panel holds data.").0)
            .expect("The chart has a gradient.");
        let rows = 1..9;
        let names: Vec<Option<&str>> = rows
            .clone()
            .map(|y| row_colour(y, &rows, bounds, &parts).name())
            .collect();
        let (red, yellow, green) = (Some("red"), Some("yellow"), Some("green"));
        assert_eq!(names, [red, red, red, yellow, yellow, yellow, green, green]);
    }

    #[test]
    fn the_mark_of_a_value_keeps_the_colour_of_that_value() {
        // A load of 50 percent reaches the fourth colour of a plot of 7 rows.
        // Its mark in the legend takes the third colour, which is its fifth of
        // the axis.
        let f = frame_of(&[("load", flat(50.0, 60))]);
        let theme = Theme::default();
        let gradient = gradient_of(&FIVE);
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(100.0),
                ..PanelOptions::default()
            })
            .gradient(Some(&gradient));
        let buf = render(&p, 60, 11);
        let top = (1..8)
            .map(|y| row_colours(&buf, y))
            .find(|colours| !colours.is_empty());
        assert_eq!(top, Some(vec![Color::Yellow]), "{}", text(&buf));
        assert_eq!(p.border_entries()[0].color, Color::Green);
    }

    // The tests below hold the rules of a diverging chart. ADR 0111 in
    // docs/contributor/adr records the decisions.

    /// Returns a column that a diverging chart draws below its zero line.
    fn below(name: &str, values: Vec<Option<f64>>) -> Field {
        Field::f64(name, values).with_config(FieldConfig {
            below: Some(true),
            ..FieldConfig::default()
        })
    }

    /// Returns one frame of the stated columns, with one moment for each
    /// second.
    fn frame_with(fields: Vec<Field>) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..fields[0].len() as i64).map(|i| i * 1000).collect();
        let mut all = vec![Field::time("time", stamps)];
        all.extend(fields);
        vec![Frame::named("net", all)]
    }

    /// Returns a download above the zero line and an upload below it.
    fn down_and_up(rx: Vec<Option<f64>>, tx: Vec<Option<f64>>) -> Vec<Frame> {
        frame_with(vec![Field::f64("rx", rx), below("tx", tx)])
    }

    /// Returns values that rise in equal steps from 0 to `top`.
    fn rise_to(top: f64, len: usize) -> Vec<Option<f64>> {
        (0..len)
            .map(|i| Some(top * i as f64 / (len - 1) as f64))
            .collect()
    }

    /// Returns the options of a panel that states the field `max`.
    fn max_of(max: f64) -> PanelOptions<'static> {
        PanelOptions {
            max: Some(max),
            ..PanelOptions::default()
        }
    }

    /// Draws a filled chart with no legend and the stated options.
    fn chart_with(f: &[Frame], options: PanelOptions<'_>, w: u16, h: u16) -> Buffer {
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(f), &theme)
            .options(options)
            .show_legend(false);
        render(&p, w, h)
    }

    /// Returns the rows of the upper side and the rows of the lower side of a
    /// diverging chart.
    fn sides(buf: &Buffer) -> (Range<u16>, Range<u16>) {
        let (_, axis_y) = corner(buf);
        let (above, _) = crate::diverging::side_rows(axis_y - 1);
        (1..1 + above, 1 + above..axis_y)
    }

    /// Returns each colour that a mark of the stated rows holds.
    fn colours_of(buf: &Buffer, rows: Range<u16>) -> Vec<Color> {
        let mut colours = Vec::new();
        for y in rows {
            for x in plot_columns(buf) {
                if let Some(colour) = mark_colour(buf, x, y)
                    && !colours.contains(&colour)
                {
                    colours.push(colour);
                }
            }
        }
        colours
    }

    /// Returns the rows of one column that hold a mark.
    fn marked_rows(buf: &Buffer, x: u16, rows: Range<u16>) -> Vec<u16> {
        rows.filter(|&y| mark_colour(buf, x, y).is_some()).collect()
    }

    /// Returns the text of the label column in one row, with no space at its
    /// ends.
    fn label_at(buf: &Buffer, y: u16) -> String {
        let (axis_x, _) = corner(buf);
        (1..axis_x)
            .map(|x| buf[(x, y)].symbol().to_string())
            .collect::<String>()
            .trim()
            .to_string()
    }

    #[test]
    fn a_diverging_chart_draws_the_download_above_the_zero_line_and_the_upload_below_it() {
        let f = down_and_up(flat(50.0, 60), flat(50.0, 60));
        let theme = Theme::default();
        let buf = chart_with(&f, PanelOptions::default(), 60, 12);
        let (upper, lower) = sides(&buf);
        assert_eq!(
            colours_of(&buf, upper),
            vec![theme.series_color(0)],
            "The upper side must hold the first series alone.\n{}",
            text(&buf)
        );
        assert_eq!(
            colours_of(&buf, lower),
            vec![theme.series_color(1)],
            "The lower side must hold the second series alone.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn a_larger_value_below_the_zero_line_reaches_further_down() {
        let f = down_and_up(flat(10.0, 60), rise_to(100.0, 60));
        let buf = chart_with(&f, PanelOptions::default(), 60, 12);
        let (_, lower) = sides(&buf);
        let columns = plot_columns(&buf);
        let deepest = |x: u16| marked_rows(&buf, x, lower.clone()).into_iter().max();
        let (first, last) = (deepest(columns.start + 1), deepest(columns.end - 2));
        assert_eq!(
            first,
            Some(lower.start),
            "A value near 0 stays in the first row below the line.\n{}",
            text(&buf)
        );
        assert_eq!(
            last,
            Some(lower.end - 1),
            "The largest value reaches the bottom row.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn the_fill_of_each_side_goes_from_the_zero_line_outward() {
        let f = down_and_up(flat(40.0, 60), flat(40.0, 60));
        let buf = chart_with(&f, max_of(100.0), 60, 12);
        let (upper, lower) = sides(&buf);
        let x = middle_column(&buf);
        // Each side holds 4 rows of cells, so 16 rows of dots. The side ends
        // at 100, so a value of 40 lies on the 7th row of dots from the zero
        // line. It fills the 2 rows of cells next to that line.
        assert_eq!(
            marked_rows(&buf, x, upper.clone()),
            vec![upper.end - 2, upper.end - 1],
            "The fill above the line must end at the zero line.\n{}",
            text(&buf)
        );
        assert_eq!(
            marked_rows(&buf, x, lower.clone()),
            vec![lower.start, lower.start + 1],
            "The fill below the line must start at the zero line.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn the_labels_of_a_diverging_chart_name_the_two_ends_and_the_zero_line_with_no_minus_sign() {
        let mebi = 1024.0 * 1024.0;
        let rx = Field::f64("rx", flat(mebi, 60)).with_config(FieldConfig {
            max: Some(4.0 * mebi),
            ..FieldConfig::default()
        });
        let tx = Field::f64("tx", flat(mebi / 2.0, 60)).with_config(FieldConfig {
            below: Some(true),
            max: Some(mebi),
            ..FieldConfig::default()
        });
        let f = frame_with(vec![rx, tx]);
        let options = PanelOptions {
            unit: Some("bytes/s"),
            short: Some(true),
            ..PanelOptions::default()
        };
        let buf = chart_with(&f, options, 60, 12);
        let (upper, lower) = sides(&buf);
        assert_eq!(label_at(&buf, upper.start), "4Mi/s", "{}", text(&buf));
        assert_eq!(label_at(&buf, upper.end - 1), "0/s", "{}", text(&buf));
        assert_eq!(label_at(&buf, lower.end - 1), "1Mi/s", "{}", text(&buf));
        for y in upper.start..lower.end {
            assert!(
                !label_at(&buf, y).contains('-'),
                "A label of a diverging chart holds no minus sign.\n{}",
                text(&buf)
            );
        }
        let between: Vec<String> = (upper.start + 1..upper.end - 1)
            .chain(lower.start..lower.end - 1)
            .map(|y| label_at(&buf, y))
            .collect();
        assert!(
            between.iter().all(String::is_empty),
            "Each other row holds no label. {between:?}"
        );
    }

    #[test]
    fn each_side_of_a_diverging_chart_has_a_scale_of_its_own() {
        let f = down_and_up(rise_to(1000.0, 60), rise_to(10.0, 60));
        let theme = Theme::default();
        let buf = chart_with(&f, PanelOptions::default(), 60, 12);
        let (upper, lower) = sides(&buf);
        assert_eq!(
            colours_of(&buf, upper.start..upper.start + 1),
            vec![theme.series_color(0)],
            "The large series must reach the top row.\n{}",
            text(&buf)
        );
        assert_eq!(
            colours_of(&buf, lower.end - 1..lower.end),
            vec![theme.series_color(1)],
            "The small series must reach the bottom row.\n{}",
            text(&buf)
        );
        assert_eq!(
            colours_of(&buf, lower.start..lower.start + 1),
            vec![theme.series_color(1)],
            "The first row below the line holds the small series alone.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn the_max_of_the_panel_gives_both_sides_of_a_diverging_chart_one_scale() {
        let f = down_and_up(rise_to(1000.0, 60), rise_to(10.0, 60));
        let buf = chart_with(&f, max_of(1000.0), 60, 12);
        let (upper, lower) = sides(&buf);
        assert!(
            !colours_of(&buf, upper.start..upper.start + 1).is_empty(),
            "The large series must reach the top row.\n{}",
            text(&buf)
        );
        assert!(
            colours_of(&buf, lower.start + 1..lower.end).is_empty(),
            "The small series must stay in the first row below the line.\n{}",
            text(&buf)
        );
        assert!(!colours_of(&buf, lower.start..lower.start + 1).is_empty());
    }

    #[test]
    fn the_two_sides_of_a_diverging_chart_share_no_cell_when_both_series_hold_0() {
        let f = down_and_up(flat(0.0, 60), flat(0.0, 60));
        let theme = Theme::default();
        for marker in [
            Marker::Braille,
            Marker::Octant,
            Marker::HalfBlock,
            Marker::Block,
        ] {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .options(max_of(100.0))
                .show_legend(false)
                .marker(marker);
            let buf = render(&p, 60, 12);
            let (upper, lower) = sides(&buf);
            assert_eq!(
                colours_of(&buf, upper.clone()),
                vec![theme.series_color(0)],
                "The marker {marker:?}.\n{}",
                text(&buf)
            );
            assert_eq!(
                colours_of(&buf, lower.clone()),
                vec![theme.series_color(1)],
                "The marker {marker:?}.\n{}",
                text(&buf)
            );
            assert_eq!(
                marks_in_row(&buf, upper.end - 1),
                marks_in_row(&buf, lower.start),
                "Each side draws the value 0 in the row next to the zero line.\n{}",
                text(&buf)
            );
            assert_eq!(marks_in_row(&buf, upper.start), 0);
            assert_eq!(marks_in_row(&buf, lower.end - 1), 0);
        }
    }

    #[test]
    fn every_marker_draws_each_side_of_a_diverging_chart_in_its_own_rows() {
        let f = down_and_up(rise_to(100.0, 60), rise_to(100.0, 60));
        let theme = Theme::default();
        for marker in [
            Marker::Braille,
            Marker::Octant,
            Marker::HalfBlock,
            Marker::Block,
        ] {
            for filled in [true, false] {
                let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                    .filled(filled)
                    .show_legend(false)
                    .marker(marker);
                let buf = render(&p, 60, 12);
                let (upper, lower) = sides(&buf);
                assert_eq!(
                    colours_of(&buf, upper),
                    vec![theme.series_color(0)],
                    "The marker {marker:?}, filled {filled}.\n{}",
                    text(&buf)
                );
                assert_eq!(
                    colours_of(&buf, lower),
                    vec![theme.series_color(1)],
                    "The marker {marker:?}, filled {filled}.\n{}",
                    text(&buf)
                );
            }
        }
    }

    #[test]
    fn a_diverging_chart_of_an_odd_count_of_rows_gives_the_row_in_the_middle_to_the_upper_side() {
        let f = down_and_up(flat(100.0, 60), flat(100.0, 60));
        let theme = Theme::default();
        // A panel of 7 rows holds a plot of 3 rows.
        let buf = chart_with(&f, max_of(100.0), 60, 7);
        let x = middle_column(&buf);
        assert_eq!(
            column_colours(&buf, x),
            vec![
                Some(theme.series_color(0)),
                Some(theme.series_color(0)),
                Some(theme.series_color(1)),
            ],
            "{}",
            text(&buf)
        );
    }

    #[test]
    fn a_diverging_chart_of_two_rows_gives_each_side_one_row() {
        let f = down_and_up(flat(100.0, 60), flat(100.0, 60));
        let theme = Theme::default();
        let buf = chart_with(&f, max_of(100.0), 60, 6);
        assert_eq!(
            column_colours(&buf, middle_column(&buf)),
            vec![Some(theme.series_color(0)), Some(theme.series_color(1))],
            "{}",
            text(&buf)
        );
    }

    #[test]
    fn a_diverging_chart_of_one_row_draws_the_upper_side_alone() {
        let f = down_and_up(flat(100.0, 60), flat(100.0, 60));
        let theme = Theme::default();
        for marker in [Marker::Braille, Marker::HalfBlock, Marker::Block] {
            let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
                .options(max_of(100.0))
                .show_legend(false)
                .marker(marker);
            let buf = render(&p, 60, 5);
            assert_eq!(
                column_colours(&buf, middle_column(&buf)),
                vec![Some(theme.series_color(0))],
                "The marker {marker:?}.\n{}",
                text(&buf)
            );
        }
    }

    /// Returns a chart of one series above the line and two series below it.
    /// The series `near` holds 60 and the series `far` holds 100, so the line
    /// of `near` is nearer to the zero line.
    fn two_series_below(near_first: bool) -> Vec<Frame> {
        let near = below("near", flat(60.0, 60));
        let far = below("far", flat(100.0, 60));
        let rx = Field::f64("rx", flat(50.0, 60));
        frame_with(if near_first {
            vec![rx, near, far]
        } else {
            vec![rx, far, near]
        })
    }

    #[test]
    fn below_the_zero_line_the_fill_of_the_series_whose_line_is_nearer_to_that_line_is_in_front() {
        let theme = Theme::default();
        for near_first in [true, false] {
            let f = two_series_below(near_first);
            let buf = chart_with(&f, max_of(100.0), 60, 12);
            let (_, lower) = sides(&buf);
            let (near, far) = if near_first {
                (theme.series_color(1), theme.series_color(2))
            } else {
                (theme.series_color(2), theme.series_color(1))
            };
            let column: Vec<Option<Color>> = lower
                .clone()
                .map(|y| mark_colour(&buf, middle_column(&buf), y))
                .collect();
            // The lower side holds 4 rows of 4 rows of dots. The line of
            // `near` lies in the third row, and the line of `far` in the
            // fourth row.
            assert_eq!(
                column,
                vec![Some(near), Some(near), Some(near), Some(far)],
                "The series near comes first: {near_first}.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn above_the_zero_line_the_fill_of_the_series_whose_line_is_nearer_to_that_line_is_in_front() {
        let theme = Theme::default();
        for near_first in [true, false] {
            let near = Field::f64("near", flat(60.0, 60));
            let far = Field::f64("far", flat(100.0, 60));
            let tx = below("tx", flat(50.0, 60));
            let f = frame_with(if near_first {
                vec![near, far, tx]
            } else {
                vec![far, near, tx]
            });
            let buf = chart_with(&f, max_of(100.0), 60, 12);
            let (upper, _) = sides(&buf);
            let (near, far) = if near_first {
                (theme.series_color(0), theme.series_color(1))
            } else {
                (theme.series_color(1), theme.series_color(0))
            };
            let column: Vec<Option<Color>> = upper
                .clone()
                .map(|y| mark_colour(&buf, middle_column(&buf), y))
                .collect();
            // The upper side holds 4 rows of 4 rows of dots. The line of `far`
            // lies in the top row, and the line of `near` in the second row.
            // The mirror of the lower side must not reach these rows.
            assert_eq!(
                column,
                vec![Some(far), Some(near), Some(near), Some(near)],
                "The series near comes first: {near_first}.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn a_number_below_0_draws_on_the_zero_line_of_its_side() {
        let f = frame_with(vec![Field::f64("rx", flat(-50.0, 60))]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .options(max_of(100.0))
            .diverging(true);
        let buf = render(&p, 60, 12);
        let (upper, lower) = sides(&buf);
        let x = middle_column(&buf);
        assert_eq!(
            marked_rows(&buf, x, upper.clone()),
            vec![upper.end - 1],
            "{}",
            text(&buf)
        );
        assert!(colours_of(&buf, lower).is_empty(), "{}", text(&buf));
    }

    #[test]
    fn a_number_below_0_does_not_move_the_end_of_its_side() {
        let mut rx = flat(10.0, 60);
        for value in rx.iter_mut().take(5) {
            *value = Some(-500.0);
        }
        let f = frame_with(vec![Field::f64("rx", rx)]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                decimals: Some(1),
                ..PanelOptions::default()
            })
            .diverging(true);
        let buf = render(&p, 60, 12);
        let (upper, _) = sides(&buf);
        // The largest value is 10, which is a round number, so the side ends
        // at 10. The number -500 counts as 0.
        assert_eq!(label_at(&buf, upper.start), "10.0", "{}", text(&buf));
        assert!(
            mark_colour(&buf, middle_column(&buf), upper.start).is_some(),
            "The value 10 must reach the top row.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn a_diverging_chart_with_no_series_below_the_line_keeps_the_zero_line_in_the_middle() {
        let f = frame_with(vec![Field::f64("rx", flat(100.0, 60))]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .options(max_of(100.0))
            .diverging(true);
        let buf = render(&p, 60, 12);
        let (upper, lower) = sides(&buf);
        let x = middle_column(&buf);
        assert_eq!(
            marked_rows(&buf, x, upper.clone()),
            upper.clone().collect::<Vec<_>>(),
            "The series fills the upper side.\n{}",
            text(&buf)
        );
        assert!(
            colours_of(&buf, lower.clone()).is_empty(),
            "The lower side stays empty.\n{}",
            text(&buf)
        );
        assert_eq!(label_at(&buf, upper.start), "100");
        assert_eq!(label_at(&buf, upper.end - 1), "0");
        assert_eq!(
            label_at(&buf, lower.end - 1),
            "",
            "An empty side has no end."
        );
    }

    #[test]
    fn a_diverging_chart_of_one_series_below_the_line_fills_down_from_the_zero_line() {
        let f = frame_with(vec![below("tx", flat(40.0, 60))]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).options(max_of(100.0));
        let buf = render(&p, 60, 12);
        let (upper, lower) = sides(&buf);
        let x = middle_column(&buf);
        assert!(colours_of(&buf, upper.clone()).is_empty(), "{}", text(&buf));
        assert_eq!(
            marked_rows(&buf, x, lower.clone()),
            vec![lower.start, lower.start + 1],
            "{}",
            text(&buf)
        );
        assert_eq!(label_at(&buf, upper.start), "", "An empty side has no end.");
        assert_eq!(label_at(&buf, lower.end - 1), "100");
    }

    #[test]
    fn a_hole_of_a_series_below_the_zero_line_leaves_its_columns_empty() {
        let mut tx = flat(50.0, 60);
        for value in tx.iter_mut().take(40).skip(20) {
            *value = None;
        }
        let f = down_and_up(flat(50.0, 60), tx);
        let buf = chart_with(&f, max_of(100.0), 60, 12);
        let (upper, lower) = sides(&buf);
        let x = middle_column(&buf);
        assert!(
            marked_rows(&buf, x, lower.clone()).is_empty(),
            "The lower side must hold no mark over the hole.\n{}",
            text(&buf)
        );
        assert!(
            !marked_rows(&buf, x, upper).is_empty(),
            "The upper side holds no hole.\n{}",
            text(&buf)
        );
        assert!(!marked_rows(&buf, plot_columns(&buf).start + 2, lower).is_empty());
    }

    #[test]
    fn a_diverging_chart_draws_no_gradient() {
        let f = frame_with(vec![Field::f64("rx", rise_to(100.0, 60))]);
        let theme = Theme::default();
        let gradient = Gradient::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme)
            .options(max_of(100.0))
            .gradient(Some(&gradient))
            .diverging(true);
        let buf = render(&p, 60, 12);
        let (upper, _) = sides(&buf);
        assert_eq!(
            colours_of(&buf, upper),
            vec![theme.series_color(0)],
            "The chart keeps the colour of its series.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn the_legend_of_a_diverging_chart_names_each_series_in_its_colour() {
        let f = down_and_up(flat(50.0, 60), flat(50.0, 60));
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme);
        let buf = render(&p, 90, 26);
        for (k, name) in ["rx", "tx"].into_iter().enumerate() {
            let (x, y) = find_text(&buf, name);
            assert_eq!(
                buf[(x, y)].fg,
                theme.series_color(k),
                "The name {name} must hold the colour of series {k}.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn the_label_width_of_a_diverging_chart_covers_the_end_of_each_side() {
        let wide = Field::f64("tx", flat(123_456.0, 60)).with_config(FieldConfig {
            below: Some(true),
            max: Some(123_456_789.0),
            ..FieldConfig::default()
        });
        let f = frame_with(vec![Field::f64("rx", flat(1.0, 60)), wide]);
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).options(PanelOptions {
            unit: Some("bytes/s"),
            ..PanelOptions::default()
        });
        // The end of the lower side reads `118MiB/s`, which holds 8 cells. The
        // end of the upper side reads `1B/s`, and the zero line reads `0B/s`.
        // The column of the unit `bytes/s` in the long form holds 10 cells
        // (`999.9MiB/s` has 10), and it covers each of those labels.
        assert_eq!(p.measure_label_width(), 10);
        let buf = render(&p, 60, 12);
        let (upper, lower) = sides(&buf);
        assert_eq!(label_at(&buf, lower.end - 1), "118MiB/s", "{}", text(&buf));
        assert_eq!(label_at(&buf, upper.start), "1B/s", "{}", text(&buf));
    }

    #[test]
    fn a_chart_that_states_diverging_as_false_and_holds_no_series_below_draws_the_chart_of_today() {
        let f = rx_and_tx();
        let theme = Theme::default();
        let plain = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme);
        let stated = TimeSeriesPanel::new("Net", PanelData::Frames(&f), &theme).diverging(false);
        assert_eq!(render(&plain, 70, 12), render(&stated, 70, 12));
        // The reference test of the composed chart holds the cells of today.
        // This check holds that the chart did not start to diverge.
        let buf = render(&plain, 70, 12);
        let (_, axis_y) = corner(&buf);
        assert_eq!(
            mark_colour(&buf, plot_columns(&buf).start + 3, axis_y - 1),
            Some(theme.series_color(1)),
            "Both series start at the bottom of the axis.\n{}",
            text(&buf)
        );
    }

    // The tests below hold the rule of ADR 0117 in docs/contributor/adr. A
    // plot of one row colours each character by its own value.

    /// Draws the frames on a chart whose plot holds one row. The function
    /// returns the colour of each cell of the plot row from the left, and a
    /// blank cell gives `None`. The argument `width` is the width of the chart.
    /// The axis of values runs from 0 to 90.
    fn one_row_cells(
        frames: &[Frame],
        gradient: &Gradient,
        filled: bool,
        marker: Marker,
        width: u16,
    ) -> Vec<Option<Color>> {
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("Load", PanelData::Frames(frames), &theme)
            .options(from_0_to_90())
            .filled(filled)
            .marker(marker)
            .gradient(Some(gradient));
        let buf = render(&p, width, 5);
        let (_, axis_y) = corner(&buf);
        assert_eq!(axis_y - 1, 1, "The plot must hold one row.");
        plot_columns(&buf)
            .map(|x| {
                let cell = &buf[(x, 1)];
                if cell.bg != Color::Reset {
                    Some(cell.bg)
                } else {
                    (cell.symbol() != " ").then_some(cell.fg)
                }
            })
            .collect()
    }

    /// Returns the colours of the cells that hold a mark.
    fn marked(cells: &[Option<Color>]) -> Vec<Color> {
        cells.iter().flatten().copied().collect()
    }

    #[test]
    fn a_plot_of_one_row_shows_the_first_colour_at_the_left_the_middle_colour_in_the_middle_and_the_last_colour_at_the_right()
     {
        for marker in MARKERS {
            for filled in [true, false] {
                let cells = one_row_cells(
                    &a_rise_from_0_to_90(),
                    &Gradient::default(),
                    filled,
                    marker,
                    60,
                );
                let colours = marked(&cells);
                assert_eq!(colours.first(), Some(&Color::Green), "{marker:?} {filled}");
                assert_eq!(
                    colours.get(colours.len() / 2),
                    Some(&Color::Yellow),
                    "{marker:?} {filled}"
                );
                assert_eq!(colours.last(), Some(&Color::Red), "{marker:?} {filled}");
            }
        }
    }

    #[test]
    fn a_plot_of_one_row_with_a_blend_mixes_the_colours_from_the_left_to_the_right() {
        let blend = Gradient {
            blend: true,
            ..Gradient::default()
        };
        let cells = one_row_cells(&a_rise_from_0_to_90(), &blend, true, Marker::Braille, 60);
        let colours = marked(&cells);
        assert_eq!(colours.first(), Some(&Color::Rgb(0, 205, 0)));
        assert_eq!(colours.last(), Some(&Color::Rgb(205, 0, 0)));
        let Some(Color::Rgb(red, green, 0)) = colours.get(colours.len() / 2) else {
            panic!("The middle must hold a colour between green and red. {colours:?}");
        };
        assert!(*red >= 190 && *green >= 190, "{red} {green}");
        let mut distinct = colours.clone();
        distinct.dedup();
        assert!(distinct.len() > 3, "A blend holds more than the anchors.");
    }

    #[test]
    fn a_plot_of_one_row_takes_the_larger_value_of_the_points_in_a_cell() {
        // The values alternate between 5 and 85. A cell of the chart holds
        // two points or more, so each cell holds the value 85.
        let values = (0..60)
            .map(|i| Some(if i % 2 == 0 { 5.0 } else { 85.0 }))
            .collect();
        let frames = frame_of(&[("load", values)]);
        let cells = one_row_cells(&frames, &Gradient::default(), true, Marker::Braille, 30);
        let colours = marked(&cells);
        assert!(colours.len() > 10);
        assert!(
            colours.iter().all(|c| *c == Color::Red),
            "Each cell takes the larger value. {colours:?}"
        );
    }

    #[test]
    fn a_hole_in_a_plot_of_one_row_draws_no_colour() {
        let mut values = vec![Some(5.0); 20];
        values.extend(vec![None; 20]);
        values.extend(vec![Some(85.0); 20]);
        let frames = frame_of(&[("load", values)]);
        let cells = one_row_cells(&frames, &Gradient::default(), false, Marker::Block, 60);
        let colours = marked(&cells);
        assert_eq!(colours.first(), Some(&Color::Green));
        assert_eq!(colours.last(), Some(&Color::Red));
        assert!(
            colours
                .iter()
                .all(|c| matches!(c, Color::Green | Color::Red)),
            "A cell of the hole takes no colour of its own. {colours:?}"
        );
        assert!(cells.iter().any(Option::is_none), "The hole stays blank.");
    }

    #[test]
    fn a_cell_that_holds_a_line_and_no_point_takes_the_colour_of_the_cell_on_its_left() {
        // Three points lie far apart, so most cells hold a part of the line and
        // no point.
        let frames = frame_of(&[("load", vec![Some(5.0), Some(45.0), Some(85.0)])]);
        let cells = one_row_cells(&frames, &Gradient::default(), false, Marker::Braille, 60);
        let colours = marked(&cells);
        assert!(colours.len() > 20, "The line crosses many cells.");
        assert!(
            colours
                .iter()
                .all(|c| matches!(c, Color::Green | Color::Yellow | Color::Red)),
            "Each cell of the line takes a colour of the gradient. {colours:?}"
        );
        assert_eq!(colours.first(), Some(&Color::Green));
        assert_eq!(colours.last(), Some(&Color::Red));
    }

    #[test]
    fn a_plot_of_one_row_with_stated_levels_follows_those_levels() {
        let gradient = Gradient {
            colors: vec!["blue".into(), "white".into()],
            levels: vec![80.0],
            ..Gradient::default()
        };
        let cells = one_row_cells(&a_rise_from_0_to_90(), &gradient, true, Marker::Braille, 60);
        let colours = marked(&cells);
        assert_eq!(colours.first(), Some(&Color::Blue));
        assert_eq!(colours.last(), Some(&Color::White));
    }

    // The tests below hold the rule that cuts the edge of an area to the ends
    // of the axis of values. ADR 0192 in docs/contributor/adr records the rule.

    /// Returns the options of an axis from 0 to 100.
    fn zero_to_100() -> PanelOptions<'static> {
        PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        }
    }

    #[test]
    fn a_filled_chart_of_one_series_above_the_top_fills_each_cell_of_the_plot() {
        let theme = Theme::default();
        let f = frame_with(vec![Field::f64("cpu", flat(150.0, 60))]);
        let p = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
            .options(zero_to_100())
            .filled(true);
        let buf = render(&p, 40, 10);
        let (_, axis_y) = corner(&buf);
        for x in plot_columns(&buf) {
            for y in 1..axis_y {
                assert_eq!(buf[(x, y)].symbol(), "⣿", "cell ({x}, {y})\n{}", text(&buf));
            }
        }
    }

    #[test]
    fn a_filled_chart_of_two_series_above_the_top_shows_the_lower_series_below_the_higher() {
        // The first series is 150 and the second series is 50, on an axis from
        // 0 to 100. The fill of the first series reaches the top, and the
        // second series lies in front of it in the lower half.
        let theme = Theme::default();
        let f = frame_with(vec![
            Field::f64("high", flat(150.0, 60)),
            Field::f64("low", flat(50.0, 60)),
        ]);
        let p = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
            .options(zero_to_100())
            .filled(true)
            .show_legend(false);
        let buf = render(&p, 40, 10);
        let x = middle_column(&buf);
        let colours = column_colours(&buf, x);
        assert_eq!(
            colours.first(),
            Some(&Some(theme.series_color(0))),
            "The top cell belongs to the series above the top.\n{}",
            text(&buf)
        );
        assert_eq!(
            colours.last(),
            Some(&Some(theme.series_color(1))),
            "The bottom cell belongs to the lower series.\n{}",
            text(&buf)
        );
        assert!(
            colours.iter().all(Option::is_some),
            "Each cell of the column holds a mark.\n{}",
            text(&buf)
        );
    }

    #[test]
    fn each_side_of_a_diverging_chart_fills_up_to_its_end_for_a_value_past_the_stated_max() {
        let f = down_and_up(flat(150.0, 60), flat(150.0, 60));
        let buf = chart_with(&f, max_of(100.0), 60, 12);
        let (upper, lower) = sides(&buf);
        for x in plot_columns(&buf) {
            assert_eq!(
                marked_rows(&buf, x, upper.clone()),
                upper.clone().collect::<Vec<_>>(),
                "The upper side of column {x} must be full.\n{}",
                text(&buf)
            );
            assert_eq!(
                marked_rows(&buf, x, lower.clone()),
                lower.clone().collect::<Vec<_>>(),
                "The lower side of column {x} must be full.\n{}",
                text(&buf)
            );
        }
    }

    #[test]
    fn a_chart_that_is_not_filled_draws_no_line_above_the_top() {
        // A line marks a value. The panel cuts no line to the top, so a line
        // above the top leaves the plot empty, as before ADR 0192.
        let theme = Theme::default();
        let f = frame_with(vec![Field::f64("cpu", flat(150.0, 60))]);
        let p = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
            .options(zero_to_100())
            .filled(false);
        let buf = render(&p, 40, 10);
        let (_, axis_y) = corner(&buf);
        for x in plot_columns(&buf) {
            for y in 1..axis_y {
                assert_eq!(buf[(x, y)].symbol(), " ", "cell ({x}, {y})\n{}", text(&buf));
            }
        }
    }
}

#[cfg(test)]
mod axis_tests {
    use super::*;

    /// Returns the labels of an axis that ends at the present moment.
    fn labels(span_ms: f64) -> Vec<String> {
        labels_of([0.0, span_ms], span_ms)
    }

    /// Returns the labels of an axis, for a stated present moment.
    fn labels_of(bounds: [f64; 2], now: f64) -> Vec<String> {
        x_labels(bounds, now, Style::default())
            .iter()
            .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn a_short_range_does_not_report_the_same_time_three_times() {
        let out = labels(900.0);
        assert_eq!(out[2], "now");
        assert_ne!(out[0], out[1], "The labels must differ. {out:?}");
        assert_ne!(out[1], out[2], "The labels must differ. {out:?}");
    }

    #[test]
    fn a_range_of_seconds_reports_seconds() {
        assert_eq!(labels(60_000.0), vec!["-60s", "-30s", "now"]);
    }

    #[test]
    fn a_range_of_minutes_reports_minutes() {
        assert_eq!(labels(600_000.0), vec!["-10m", "-5m", "now"]);
    }

    #[test]
    fn a_range_of_hours_reports_hours() {
        let out = labels(21_600_000.0);
        assert_eq!(out[0], "-6h", "{out:?}");
        assert_eq!(out[2], "now");
    }

    #[test]
    fn a_range_of_no_width_reports_now_only() {
        assert_eq!(labels(0.0), vec!["now", "now", "now"]);
    }

    /// A window that ended in the past holds no place that is the present
    /// moment. The axis lied about this before the panel took a window.
    #[test]
    fn a_window_that_ended_in_the_past_labels_no_place_as_now() {
        let now = 3_600_000.0 + 120_000.0;
        let out = labels_of([0.0, 120_000.0], now);
        assert_eq!(out, vec!["-62m", "-61m", "-60m"], "{out:?}");
        assert!(
            !out.iter().any(|label| label == "now"),
            "No place on this axis is the present moment. {out:?}"
        );
    }

    /// A window that ends one second before the present moment must not read
    /// `-0m` at its right edge. That text states both a distance and no
    /// distance, and the axis keeps the word `now` for a distance of nothing.
    #[test]
    fn a_window_that_ended_a_moment_ago_writes_no_count_of_zero() {
        let out = labels_of([0.0, 120_000.0], 121_000.0);
        assert_eq!(out, vec!["-2m", "-1m", "-1s"], "{out:?}");
    }

    /// An axis of one second that stands one minute in the past must not read
    /// a count of milliseconds. Three labels of eight characters do not fit a
    /// panel that a person can read.
    #[test]
    fn a_narrow_axis_far_from_the_present_moment_reports_seconds() {
        let out = labels_of([0.0, 1_000.0], 61_000.0);
        assert_eq!(out, vec!["-61.0s", "-60.5s", "-60.0s"], "{out:?}");
    }

    /// A dashboard can ask for a moment in the future. The parser reads the
    /// form `now+5m`, so the axis must mark such a place with a plus sign.
    #[test]
    fn a_place_in_the_future_carries_a_plus_sign() {
        let out = labels_of([0.0, 600_000.0], 300_000.0);
        assert_eq!(out, vec!["-5m", "now", "+5m"], "{out:?}");
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;
    use thunderbox_core::{Field, FieldConfig, Frame};

    fn percent_frame(values: Vec<Option<f64>>) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
        vec![Frame::named(
            "m",
            vec![
                Field::time("time", stamps),
                Field::f64("share", values).with_config(FieldConfig {
                    unit: Some("percent".into()),
                    min: Some(0.0),
                    max: Some(100.0),
                    ..Default::default()
                }),
            ],
        )]
    }

    #[test]
    fn a_declared_limit_sets_the_axis_rather_than_the_data() {
        let frames = percent_frame(vec![Some(4.1), Some(4.2), Some(4.3)]);
        let plot = collect(&frames).expect("The frames hold data.");
        assert_eq!(
            plot.y_bounds,
            [0.0, 100.0],
            "A share of use runs from 0 to 100, whatever the data holds."
        );
    }

    #[test]
    fn a_full_value_does_not_push_the_axis_past_its_limit() {
        let frames = percent_frame(vec![Some(100.0), Some(99.0)]);
        let plot = collect(&frames).expect("The frames hold data.");
        assert_eq!(
            plot.y_bounds[1], 100.0,
            "An axis of a share of use must not read 105."
        );
    }

    #[test]
    fn a_value_past_the_limit_still_widens_the_axis() {
        let frames = percent_frame(vec![Some(110.0)]);
        let plot = collect(&frames).expect("The frames hold data.");
        assert!(
            plot.y_bounds[1] >= 110.0,
            "The chart must draw every value. {:?}",
            plot.y_bounds
        );
    }

    #[test]
    fn a_field_that_declares_no_limit_keeps_the_space_above_the_peak() {
        let stamps = vec![0_i64, 1000];
        let frames = vec![Frame::named(
            "m",
            vec![
                Field::time("time", stamps),
                Field::f64("bytes", vec![Some(10.0), Some(20.0)]),
            ],
        )];
        let plot = collect(&frames).expect("The frames hold data.");
        assert!(
            plot.y_bounds[1] > 20.0,
            "The peak must not touch the border. {:?}",
            plot.y_bounds
        );
    }

    #[test]
    fn a_declared_limit_keeps_the_labels_of_the_axis_apart() {
        let frames = percent_frame(vec![Some(4.1), Some(4.2), Some(4.3)]);
        let plot = collect(&frames).expect("The frames hold data.");
        let labels: Vec<String> = y_labels(
            plot.y_bounds,
            NumberFormat {
                unit: Some("percent"),
                ..NumberFormat::default()
            },
            Style::default(),
        )
        .iter()
        .map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect())
        .collect();
        assert_eq!(labels, vec!["0%", "50%", "100%"], "{labels:?}");
    }
}

#[cfg(test)]
mod align_tests {
    use std::collections::BTreeSet;

    use super::*;
    use thunderbox_core::{Field, Frame};

    /// Returns frames that hold one column of these values.
    fn frames(values: Vec<Option<f64>>) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
        vec![Frame::named(
            "s",
            vec![Field::time("time", stamps), Field::f64("v", values)],
        )]
    }

    /// Returns a panel that draws these values in this unit.
    fn panel<'a>(frames: &'a [Frame], unit: &'a str, theme: &'a Theme) -> TimeSeriesPanel<'a> {
        TimeSeriesPanel::new("p", PanelData::Frames(frames), theme).options(PanelOptions {
            unit: Some(unit),
            ..Default::default()
        })
    }

    /// Draws the panel, and returns the cell that holds the axis of values.
    ///
    /// The chart draws that axis as a vertical line. The border of the panel
    /// draws the same character, so the function takes the second one of the
    /// row. The function returns `None` for a panel that draws no axis.
    fn axis_column(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Option<u16> {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        (0..w)
            .filter(|x| buf[(*x, 1)].symbol() == "\u{2502}")
            .nth(1)
    }

    /// Returns the labels of the axis of values that the panel draws.
    fn drawn_labels(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Vec<String> {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        let axis = axis_column(panel, w, h).expect("The panel must draw an axis.");
        (1..h - 1)
            .map(|y| {
                (1..axis)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect()
    }

    /// Returns the labels of a chart of a rate, drawn with these options. The
    /// column states this configuration.
    fn rate_labels(options: PanelOptions<'_>, config: FieldConfig) -> String {
        let theme = Theme::default();
        let stamps = vec![0, 1000, 2000];
        let frames = vec![Frame::named(
            "s",
            vec![
                Field::time("time", stamps),
                Field::f64("v", vec![Some(1.0e9), Some(5.0e9), Some(8.0e9)]).with_config(config),
            ],
        )];
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme).options(options);
        drawn_labels(&panel, 40, 8).join(" ")
    }

    #[test]
    fn the_labels_of_a_rate_take_the_iec_scale_and_the_long_form_by_default() {
        let labels = rate_labels(
            PanelOptions {
                unit: Some("bytes/s"),
                ..Default::default()
            },
            FieldConfig::default(),
        );
        assert!(labels.contains("GiB/s"), "{labels}");
    }

    /// The limit of the panel counts bits, and the data counts bytes. The top
    /// label of the axis therefore reads the limit that the panel states.
    #[test]
    fn the_axis_of_a_panel_in_bits_ends_at_the_limit_that_the_panel_states_in_bits() {
        let labels = rate_labels(
            PanelOptions {
                unit: Some("bytes/s"),
                scale: Some(thunderbox_core::Scale::Si),
                bits: Some(true),
                min: Some(0.0),
                max: Some(80.0e9),
                ..Default::default()
            },
            FieldConfig::default(),
        );
        assert!(labels.contains("80Gbit/s"), "{labels}");
    }

    #[test]
    fn the_labels_follow_the_scale_and_the_short_form_of_the_panel() {
        let labels = rate_labels(
            PanelOptions {
                unit: Some("bytes/s"),
                scale: Some(thunderbox_core::Scale::Si),
                short: Some(true),
                ..Default::default()
            },
            FieldConfig::default(),
        );
        assert!(labels.contains("G/s"), "{labels}");
        assert!(!labels.contains('B') && !labels.contains('i'), "{labels}");
    }

    #[test]
    fn the_labels_follow_the_scale_and_the_short_form_of_the_first_column() {
        let column = FieldConfig {
            unit: Some("bytes/s".into()),
            scale: Some(thunderbox_core::Scale::Si),
            short: Some(true),
            ..Default::default()
        };
        let labels = rate_labels(PanelOptions::default(), column.clone());
        assert!(labels.contains("G/s"), "{labels}");
        assert!(!labels.contains('B') && !labels.contains('i'), "{labels}");
        let panel_wins = rate_labels(
            PanelOptions {
                scale: Some(thunderbox_core::Scale::Iec),
                short: Some(false),
                ..Default::default()
            },
            column,
        );
        assert!(panel_wins.contains("GiB/s"), "{panel_wins}");
    }

    /// A stack of panels measures the width of the labels of each chart. The
    /// measure must follow the scale and the form that the chart draws.
    #[test]
    fn the_measured_label_width_follows_the_short_form_of_the_panel() {
        let theme = Theme::default();
        let rate = frames(vec![Some(1.0e9), Some(8.0e9)]);
        let measured = |short: bool| {
            let options = PanelOptions {
                unit: Some("bytes/s"),
                short: Some(short),
                ..Default::default()
            };
            let panel =
                TimeSeriesPanel::new("p", PanelData::Frames(&rate), &theme).options(options);
            let drawn = drawn_labels(&panel, 40, 8)
                .iter()
                .map(|label| label.trim().chars().count())
                .max()
                .unwrap();
            (panel.measure_label_width(), drawn)
        };
        let (long, long_drawn) = measured(false);
        let (short, short_drawn) = measured(true);
        assert!(
            short < long,
            "The short form needs fewer cells than the long form. {short} and {long}."
        );
        assert_eq!(
            (long as usize, short as usize),
            (10, 9),
            "The measured width must equal the width of the format. The widest label that the chart draws holds {long_drawn} and {short_drawn} cells."
        );
    }

    /// A share of use and a rate hold labels of different widths. This test
    /// records the fault that [`TimeSeriesPanel::label_width`] answers.
    #[test]
    fn two_panels_that_hold_labels_of_different_widths_draw_charts_of_different_widths() {
        let theme = Theme::default();
        let share = frames(vec![Some(10.0), Some(80.0)]);
        let rate = frames(vec![Some(1.0e9), Some(8.0e9)]);
        let top = axis_column(&panel(&share, "percent", &theme), 40, 8);
        let bottom = axis_column(&panel(&rate, "bytes/s", &theme), 40, 8);
        assert_ne!(
            top, bottom,
            "A panel that states no width measures its own labels."
        );
    }

    #[test]
    fn a_width_that_the_caller_states_gives_two_panels_one_chart_width() {
        let theme = Theme::default();
        let share = frames(vec![Some(10.0), Some(80.0)]);
        let rate = frames(vec![Some(1.0e9), Some(8.0e9)]);
        let width = panel(&share, "percent", &theme)
            .measure_label_width()
            .max(panel(&rate, "bytes/s", &theme).measure_label_width());
        let top = axis_column(&panel(&share, "percent", &theme).label_width(width), 40, 8);
        let bottom = axis_column(&panel(&rate, "bytes/s", &theme).label_width(width), 40, 8);
        assert_eq!(
            top, bottom,
            "The two charts must start at the same cell. {top:?} {bottom:?}"
        );
        assert!(top.is_some(), "The panels must draw an axis.");
    }

    /// The chart gives no more than a third of its width to the labels. A
    /// caller that asks for more must still receive two charts of one width,
    /// and each label must still hold a number.
    #[test]
    fn a_width_that_is_too_large_still_gives_two_panels_one_chart_width() {
        let theme = Theme::default();
        let share = frames(vec![Some(10.0), Some(80.0)]);
        let rate = frames(vec![Some(1.0e9), Some(8.0e9)]);
        let top = panel(&share, "percent", &theme).label_width(200);
        let bottom = panel(&rate, "bytes/s", &theme).label_width(200);
        assert_eq!(
            axis_column(&top, 30, 8),
            axis_column(&bottom, 30, 8),
            "The two charts must start at the same cell."
        );
        let labels = drawn_labels(&top, 30, 8);
        assert!(
            labels.iter().any(|l| l.contains('%')),
            "The labels must still hold a number. {labels:?}"
        );
    }

    /// A panel that shows a stack draws the same width at every size of
    /// terminal. This test walks the widths that a person can reach.
    #[test]
    fn two_panels_hold_one_chart_width_at_every_width_of_the_area() {
        let theme = Theme::default();
        let share = frames(vec![Some(10.0), Some(80.0)]);
        let rate = frames(vec![Some(1.0e9), Some(8.0e9)]);
        let width = panel(&share, "percent", &theme)
            .measure_label_width()
            .max(panel(&rate, "bytes/s", &theme).measure_label_width());
        for w in 4..80 {
            let top = axis_column(&panel(&share, "percent", &theme).label_width(width), w, 8);
            let bottom = axis_column(&panel(&rate, "bytes/s", &theme).label_width(width), w, 8);
            assert_eq!(
                top, bottom,
                "The two charts differ in an area of {w} cells."
            );
        }
    }

    #[test]
    fn a_panel_that_draws_a_message_measures_no_labels() {
        let theme = Theme::default();
        let empty: Vec<Frame> = vec![];
        for data in [
            PanelData::Loading,
            PanelData::Error("upstream refused"),
            PanelData::Frames(&empty),
        ] {
            let p = TimeSeriesPanel::new("p", data, &theme);
            assert_eq!(
                p.measure_label_width(),
                0,
                "A panel that draws no chart widens no other panel."
            );
        }
    }

    /// Returns frames whose points lie inside a window of two minutes.
    fn frames_at(start: i64, step: i64) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..3).map(|i| start + i * step).collect();
        vec![Frame::named(
            "s",
            vec![
                Field::time("time", stamps),
                Field::f64("v", vec![Some(1.0), Some(2.0), Some(3.0)]),
            ],
        )]
    }

    /// Draws the panel, and returns the text of its last row but one, which
    /// holds the labels of the axis of time.
    fn axis_row(panel: &TimeSeriesPanel<'_>) -> String {
        let area = Rect::new(0, 0, 60, 10);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        (0..area.width)
            .map(|x| buf[(x, 8)].symbol().to_string())
            .collect()
    }

    /// 14:00:00 UTC on 1970-01-02, in milliseconds.
    const TWO_PM: i64 = 86_400_000 + 50_400_000;

    #[test]
    fn a_panel_with_clock_labels_writes_the_time_of_each_place() {
        let theme = Theme::default();
        let f = frames_at(TWO_PM, 60_000);
        let window = TimeWindow {
            from: TWO_PM,
            to: TWO_PM + 120_000,
            now: TWO_PM + 7_200_000,
        };
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .window(window)
            .time_labels(TimeLabels::Clock);
        let row = axis_row(&panel);
        for label in ["14:00:00", "14:01:00", "14:02:00"] {
            assert!(row.contains(label), "The axis must hold {label}. {row:?}");
        }
        assert!(!row.contains('-') && !row.contains("now"), "{row:?}");
    }

    #[test]
    fn a_panel_with_clock_labels_writes_the_date_for_a_window_of_two_days() {
        let theme = Theme::default();
        let f = frames_at(TWO_PM, 86_400_000);
        let window = TimeWindow {
            from: TWO_PM,
            to: TWO_PM + 172_800_000,
            now: TWO_PM + 200_000_000,
        };
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .window(window)
            .time_labels(TimeLabels::Clock);
        let row = axis_row(&panel);
        for label in ["01-02 14:00", "01-03 14:00", "01-04 14:00"] {
            assert!(row.contains(label), "The axis must hold {label}. {row:?}");
        }
    }

    #[test]
    fn the_clock_labels_of_a_window_do_not_change_when_only_now_changes() {
        let theme = Theme::default();
        let f = frames_at(TWO_PM, 60_000);
        let axis_at = |now: i64| {
            let window = TimeWindow {
                from: TWO_PM,
                to: TWO_PM + 120_000,
                now,
            };
            let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
                .window(window)
                .time_labels(TimeLabels::Clock);
            axis_row(&panel)
        };
        assert_eq!(axis_at(TWO_PM + 3_600_000), axis_at(TWO_PM + 7_200_000));
    }

    #[test]
    fn the_labels_from_now_change_when_only_now_changes() {
        let theme = Theme::default();
        let f = frames_at(TWO_PM, 60_000);
        let axis_at = |now: i64| {
            let window = TimeWindow {
                from: TWO_PM,
                to: TWO_PM + 120_000,
                now,
            };
            axis_row(&TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).window(window))
        };
        assert_ne!(axis_at(TWO_PM + 3_600_000), axis_at(TWO_PM + 7_200_000));
    }

    #[test]
    fn the_measurement_covers_the_first_clock_label() {
        let theme = Theme::default();
        let f = frames_at(TWO_PM, 60_000);
        let window = TimeWindow {
            from: TWO_PM,
            to: TWO_PM + 120_000,
            now: TWO_PM + 120_000,
        };
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).window(window);
        assert_eq!(
            p.measure_label_width(),
            6,
            "The column of a number with no unit holds 6 cells, and the label -2m needs 2."
        );
        assert_eq!(
            p.time_labels(TimeLabels::Clock).measure_label_width(),
            7,
            "The label 14:00:00 needs one cell less than its own width."
        );
    }

    /// The chart draws the first label of the axis of time below the labels of
    /// the axis of values. The measurement covers that label.
    #[test]
    fn the_measurement_covers_the_first_label_of_the_axis_of_time() {
        let theme = Theme::default();
        let f = frames(vec![Some(1.0), Some(2.0)]);
        let window = TimeWindow {
            from: 0,
            to: 1_000,
            now: 61_000,
        };
        // The column of a percent holds 4 cells, so the label of the axis of time
        // is the wider one.
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                unit: Some("percent"),
                ..PanelOptions::default()
            })
            .window(window);
        assert_eq!(
            x_labels(
                p.plot().expect("The frames hold data.").0.x_bounds,
                61_000.0,
                Style::default()
            )
            .first()
            .map_or(0, Line::width),
            6,
            "The axis starts at -61.0s."
        );
        assert_eq!(
            p.measure_label_width(),
            5,
            "That label needs one cell less than its own width."
        );
    }

    #[test]
    fn pad_labels_puts_the_spaces_on_the_side_away_from_the_alignment() {
        let mut right = vec![Line::from("1%")];
        pad_labels(&mut right, 6, Style::default(), LabelAlign::Right);
        let text: String = right[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(
            text, "    1%",
            "A right label takes its spaces at the left."
        );
        let mut left = vec![Line::from("1%")];
        pad_labels(&mut left, 6, Style::default(), LabelAlign::Left);
        let text: String = left[0].spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(
            text, "1%    ",
            "A left label takes its spaces at the right."
        );
    }

    /// Returns a panel whose axis of values holds `0%` and `100%`.
    fn percent_frames() -> Vec<Frame> {
        frames(vec![Some(0.0), Some(100.0)])
    }

    /// Returns the rows of the label column that hold a label of the axis of
    /// values. The last row inside the border holds the first label of the axis
    /// of time, and the function leaves that row out.
    fn label_rows(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Vec<String> {
        let mut rows = drawn_labels(panel, w, h);
        rows.pop();
        let rows: Vec<String> = rows
            .into_iter()
            .filter(|row| !row.trim().is_empty())
            .collect();
        assert!(rows.len() >= 2, "The chart must draw two labels. {rows:?}");
        assert!(
            rows.iter()
                .map(|r| r.trim().len())
                .collect::<BTreeSet<_>>()
                .len()
                > 1,
            "The labels must differ in width. {rows:?}"
        );
        rows
    }

    #[test]
    fn a_chart_ends_each_label_of_the_axis_of_values_in_the_same_cell_by_default() {
        let theme = Theme::default();
        let data = percent_frames();
        let rows = label_rows(&panel(&data, "percent", &theme), 40, 8);
        for row in &rows {
            assert!(
                !row.ends_with(' '),
                "Each label must end at the axis. {rows:?}"
            );
        }
    }

    #[test]
    fn a_chart_starts_each_label_of_the_axis_of_values_in_the_same_cell_for_the_value_left() {
        let theme = Theme::default();
        let data = percent_frames();
        let p = panel(&data, "percent", &theme).value_labels(LabelAlign::Left);
        let rows = label_rows(&p, 40, 8);
        for row in &rows {
            assert!(
                !row.starts_with(' '),
                "Each label must start at the left edge. {rows:?}"
            );
        }
    }

    #[test]
    fn the_value_right_draws_the_same_chart_as_the_default() {
        let theme = Theme::default();
        let data = percent_frames();
        let plain = panel(&data, "percent", &theme);
        let right = panel(&data, "percent", &theme).value_labels(LabelAlign::Right);
        assert_eq!(
            drawn_labels(&plain, 40, 8),
            drawn_labels(&right, 40, 8),
            "The default must be the value right."
        );
    }

    #[test]
    fn a_stack_keeps_the_chart_width_under_both_values_and_the_labels_follow_the_value() {
        let theme = Theme::default();
        let data = percent_frames();
        let wide = panel(&data, "percent", &theme).measure_label_width() + 4;
        let left = panel(&data, "percent", &theme)
            .label_width(wide)
            .value_labels(LabelAlign::Left);
        let right = panel(&data, "percent", &theme).label_width(wide);
        let axis = axis_column(&right, 40, 8);
        assert!(axis.is_some(), "The panel must draw an axis.");
        assert_eq!(
            axis_column(&left, 40, 8),
            axis,
            "Both values must keep the chart at one width."
        );
        for row in label_rows(&right, 40, 8) {
            assert!(
                !row.ends_with(' '),
                "The labels must end at the axis. {row:?}"
            );
        }
        for row in label_rows(&left, 40, 8) {
            assert!(
                !row.starts_with(' '),
                "The labels must start at the left edge. {row:?}"
            );
        }
    }

    #[test]
    fn pad_labels_gives_every_label_one_width() {
        let mut labels = vec![Line::from("1%"), Line::from("100%")];
        pad_labels(&mut labels, 6, Style::default(), LabelAlign::Right);
        let widths: Vec<usize> = labels.iter().map(Line::width).collect();
        assert_eq!(widths, vec![6, 6]);
    }

    #[test]
    fn pad_labels_leaves_a_label_that_is_wider_than_the_width() {
        let mut labels = vec![Line::from("100000%")];
        pad_labels(&mut labels, 3, Style::default(), LabelAlign::Right);
        assert_eq!(labels[0].width(), 7, "The function removes nothing.");
    }

    #[test]
    fn the_limit_gives_no_more_than_a_third_of_the_chart_to_the_labels() {
        assert_eq!(label_width_limit(Rect::new(0, 0, 32, 8)), 10);
        assert_eq!(label_width_limit(Rect::new(0, 0, 3, 8)), 0);
        assert_eq!(label_width_limit(Rect::new(0, 0, 0, 8)), 0);
    }
}

#[cfg(test)]
#[path = "timeseries_steady_tests.rs"]
mod steady_tests;

#[cfg(test)]
#[path = "timeseries_axis_tests.rs"]
mod value_axis_tests;

#[cfg(test)]
#[path = "timeseries_line_tests.rs"]
mod line_tests;

#[cfg(test)]
#[path = "timeseries_inside_tests.rs"]
mod inside_tests;

#[cfg(test)]
#[path = "timeseries_short_tests.rs"]
mod short_tests;

#[cfg(test)]
#[path = "timeseries_in_line_tests.rs"]
mod in_line_tests;

#[cfg(test)]
#[path = "timeseries_time_axis_tests.rs"]
mod time_axis_tests;

#[cfg(test)]
#[path = "timeseries_stack_tests.rs"]
mod stack_tests;

#[cfg(test)]
#[path = "timeseries_bare_tests.rs"]
mod bare_tests;

#[cfg(test)]
#[path = "timeseries_percentile_tests.rs"]
mod percentile_tests;

#[cfg(test)]
#[path = "timeseries_legend_tests.rs"]
mod legend_tests;

#[cfg(test)]
#[path = "timeseries_plan_tests.rs"]
mod plan_tests;

#[cfg(test)]
#[path = "timeseries_time_inside_tests.rs"]
mod time_inside_tests;

#[cfg(test)]
#[path = "timeseries_kept_tests.rs"]
mod kept_tests;

#[cfg(test)]
#[path = "timeseries_runs_tests.rs"]
mod runs_tests;
