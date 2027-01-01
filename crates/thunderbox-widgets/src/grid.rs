//! The panel that draws one cell of small parts for each value of a label.
//!
//! A cell is one row of text. It holds a list of parts: a label, a small chart,
//! a bar, and a value. The panel makes one cell for each value of one label of the
//! series, for example one cell for each core of a processor. A series that
//! belongs to one target gives each part its data. The panel therefore joins
//! the series of several targets by the label.
//!
//! ADR 0106 in `docs/contributor/adr` records the rules of this panel. A small
//! chart of a panel with a window shows the whole window across its width, and
//! ADR 0155 in the same folder records that rule.

use std::collections::{HashMap, HashSet};

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use ratatui_core::widgets::Widget;
use thunderbox_core::{
    BarHeight, Field, FieldConfig, Frame, Gradient, Threshold, TimeWindow, Timestamp, legend,
};

use crate::bar::{bar_and_track, ratio_of};
use crate::cells;
use crate::panel::{NO_DATA, frames_or_message, panel_block, render_message};
use crate::smallchart::SmallChart;
use crate::table::{
    COLUMN_GAP, Counted, MIN_COLUMN, display_width, dropped_text, room_needed_with,
    share_with_minimums, shorter_pieces,
};
use crate::value::DURATION_WIDTH;
use crate::{MISSING, Marker, PanelData, PanelOptions, Theme, draws_a_panel};

pub use crate::cells::Order as GridOrder;
pub use thunderbox_core::GridBorder;
pub use thunderbox_core::Limit as GridLimit;

/// The number of empty cells between two parts of one cell. The gap is the gap
/// between two columns of a table.
const PART_GAP: u16 = COLUMN_GAP as u16;

/// The number of empty cells between two cells of one row.
const CELL_GAP: u16 = 2;

/// The number of cells between two cells of one row when a line stands there.
/// The gap holds one space, the line, and one space.
const LINE_GAP: u16 = 3;

/// The number of empty rows between two rows of cells when a line stands there.
const ROW_LINE_GAP: u16 = 1;

/// The number of empty cells between two boxes of one row.
const BOX_GAP: u16 = 1;

/// The height of a box, in rows.
const BOX_HEIGHT: u16 = 3;

/// The smallest width of a flex part that states no `min_width`, in cells. The
/// width is the smallest width of a flex column of a table.
const SMALLEST_FLEX: u16 = MIN_COLUMN as u16;

/// The smallest width at which a bar that states `min_width = 0` draws, in
/// cells. A bar that is thinner than this leaves the cell. ADR 0146 in
/// `docs/contributor/adr` states the rule.
const SMALLEST_DRAWN_BAR: u16 = 3;

/// The width of a value in the unit `percent`, in cells. The longest text is
/// `100%`.
const PERCENT_WIDTH: u16 = 4;

/// The width of a value in the unit `celsius`, in cells. The longest text is
/// `100°C`.
const CELSIUS_WIDTH: u16 = 5;

/// The width of a value in every other unit, in cells. The unit `duration`
/// is the one exception, and it takes [`DURATION_WIDTH`].
const VALUE_WIDTH: u16 = 6;

/// One part of a cell.
///
/// A cell draws its parts in the order of the list, with one empty cell between
/// two parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridPart<'a> {
    /// A text that names the cell. All the labels of one part take the width of
    /// the widest label.
    Label {
        /// The pattern of the text. The pattern `C{{core}}` reads the label
        /// `core` of the series. The rule is the rule of the legend of a
        /// target.
        pattern: &'a str,
        /// The fixed width of the label, in cells. The field `None` leaves
        /// the width to the text, or to `flex`.
        width: Option<u16>,
        /// The share of the room that stays. The field `None` leaves the width
        /// to the text, or to `width`.
        flex: Option<u16>,
        /// The smallest width of a label that states a `flex`, in cells. The
        /// field `None` gives the smallest width 4. A fixed label ignores the
        /// field.
        min_width: Option<u16>,
    },
    /// A chart of one row. Each character of the chart takes the colour of the
    /// gradient at its own value. A chart with no gradient gives each
    /// character the colour of the threshold that its value reaches. The chart
    /// moves by whole cells, so a character keeps its colour while the window
    /// moves (ADR 0117 and ADR 0158 in `docs/contributor/adr`).
    Chart {
        /// The name of the target that gives the series.
        target: &'a str,
        /// The number at the bottom of the chart. The chart reads the series
        /// when the field is `None`.
        min: Option<f64>,
        /// The number at the top of the chart. The chart reads the series when
        /// the field is `None`.
        max: Option<f64>,
        /// The thresholds that change the colour of the chart. The chart
        /// reads no threshold when it states a gradient.
        thresholds: &'a [Threshold],
        /// The gradient that colours each character of the chart by its own
        /// value. The range is `min` and `max`, and then the smallest and the
        /// largest last number of all the cells. The field `None` gives no
        /// gradient.
        gradient: Option<&'a Gradient>,
        /// The fixed width of the chart, in cells. The field `None` leaves the
        /// width to `flex`.
        width: Option<u16>,
        /// The share of the room that stays. A chart that states neither
        /// `width` nor `flex` takes the share 1.
        flex: Option<u16>,
        /// The smallest width of a chart that has a `flex`, in cells. The
        /// field `None` gives the smallest width 4. The smallest width 0 lets
        /// the chart shrink to nothing, so the other flex parts take its
        /// room. A chart that states a `width` ignores the field.
        min_width: Option<u16>,
    },
    /// A bar of one row, for the last number of a series that is not a hole.
    /// The bar starts at the left of the part, and its track fills the rest of
    /// the part. A series with no number gives the track alone. The bar takes
    /// the colour of the gradient at the last number. A bar with no gradient
    /// takes the colour of the threshold that the last number reaches. A bar
    /// that reaches neither takes the series colour of its place among the
    /// bars of the cell.
    Bar {
        /// The name of the target that gives the series.
        target: &'a str,
        /// The number at the empty end of the bar. The bar reads the smallest
        /// last number of all the cells when the field is `None`, and it adds
        /// zero to that range.
        min: Option<f64>,
        /// The number at the full end of the bar. The bar reads the largest
        /// last number of all the cells when the field is `None`, and it adds
        /// zero to that range.
        max: Option<f64>,
        /// The form of the bar. The forms are the forms of a bar gauge panel.
        height: BarHeight,
        /// The thresholds that change the colour of the bar. The bar reads no
        /// threshold when it states a gradient.
        thresholds: &'a [Threshold],
        /// The gradient that colours the whole bar by its last number. The
        /// field `None` gives no gradient.
        gradient: Option<&'a Gradient>,
        /// The fixed width of the bar, in cells. The field `None` leaves the
        /// width to `flex`.
        width: Option<u16>,
        /// The share of the room that stays. A bar that states neither `width`
        /// nor `flex` takes the share 1.
        flex: Option<u16>,
        /// The smallest width of a bar that has a `flex`, in cells. The field
        /// `None` gives the smallest width 4. The smallest width 0 lets the bar
        /// leave the cell. Such a bar also leaves when its width is under 3
        /// cells, as ADR 0146 in `docs/contributor/adr` states. A bar that
        /// states a `width` ignores the field.
        min_width: Option<u16>,
    },
    /// The last number of a series, as text.
    Value {
        /// The name of the target that gives the series.
        target: &'a str,
        /// The unit, the decimal places, the thresholds, the gradient, and the
        /// range of the gradient (`min` and `max`) of the number.
        options: PanelOptions<'a>,
        /// The fixed width of the value, in cells. The width follows the unit
        /// when `width` and `flex` are `None`.
        width: Option<u16>,
        /// The share of the room that stays. The field `None` leaves the width
        /// to the unit, or to `width`.
        flex: Option<u16>,
        /// The smallest width of a value that states a `flex`, in cells. The
        /// field `None` gives the smallest width 4. A fixed value ignores the
        /// field.
        min_width: Option<u16>,
    },
}

impl<'a> GridPart<'a> {
    /// Returns the part that a part of a dashboard file states.
    ///
    /// [`thunderbox_core::Dashboard::validate`] returns an error for a part
    /// that lacks the field that its kind needs. A part that this method reads
    /// without that check takes the empty text for the field that it lacks. A
    /// label then shows nothing, and a chart, a bar, or a value finds no series.
    pub fn from_part(part: &'a thunderbox_core::Part) -> Self {
        let target = part.target.as_deref().unwrap_or("");
        match part.kind {
            thunderbox_core::PartKind::Label => Self::Label {
                pattern: part.text.as_deref().unwrap_or(""),
                width: part.width,
                flex: part.flex,
                min_width: part.min_width,
            },
            thunderbox_core::PartKind::Chart => Self::Chart {
                target,
                min: part.min,
                max: part.max,
                thresholds: &part.thresholds,
                gradient: part.gradient.as_ref(),
                width: part.width,
                flex: part.flex,
                min_width: part.min_width,
            },
            thunderbox_core::PartKind::Bar => Self::Bar {
                target,
                min: part.min,
                max: part.max,
                height: part.bar.unwrap_or_default(),
                thresholds: &part.thresholds,
                gradient: part.gradient.as_ref(),
                width: part.width,
                flex: part.flex,
                min_width: part.min_width,
            },
            thunderbox_core::PartKind::Value => Self::Value {
                target,
                options: PanelOptions {
                    unit: part.unit.as_deref(),
                    decimals: part.decimals,
                    scale: part.scale,
                    short: part.short,
                    bits: part.bits,
                    min: part.min,
                    max: part.max,
                    thresholds: &part.thresholds,
                    gradient: part.gradient.as_ref(),
                    unit_color: part.unit_color,
                    ..PanelOptions::default()
                },
                width: part.width,
                flex: part.flex,
                min_width: part.min_width,
            },
        }
    }

    /// Returns the `width` and the `flex` that the part states.
    fn sizes(&self) -> (Option<u16>, Option<u16>) {
        match *self {
            Self::Label { width, flex, .. }
            | Self::Chart { width, flex, .. }
            | Self::Bar { width, flex, .. }
            | Self::Value { width, flex, .. } => (width, flex),
        }
    }

    /// Returns the `min_width` that the part states.
    fn min_width(&self) -> Option<u16> {
        match *self {
            Self::Label { min_width, .. }
            | Self::Chart { min_width, .. }
            | Self::Bar { min_width, .. }
            | Self::Value { min_width, .. } => min_width,
        }
    }

    /// Returns the gradient that the part states, if it states one.
    fn gradient(&self) -> Option<&'a Gradient> {
        match *self {
            Self::Label { .. } => None,
            Self::Chart { gradient, .. } | Self::Bar { gradient, .. } => gradient,
            Self::Value { options, .. } => options.gradient,
        }
    }

    /// Returns the name of the target that the part reads, if it reads one.
    fn target(&self) -> Option<&'a str> {
        match *self {
            Self::Label { .. } => None,
            Self::Chart { target, .. } | Self::Bar { target, .. } | Self::Value { target, .. } => {
                Some(target)
            }
        }
    }
}

/// Returns the width that a value of this unit takes, in cells.
///
/// A value takes a fixed width, so a number that changes moves no other part.
/// The widths are 4 for `percent`, 5 for `celsius`, 9 for `duration`, and 6 for
/// each other unit.
fn default_value_width(unit: Option<&str>) -> u16 {
    match unit {
        Some("percent") => PERCENT_WIDTH,
        Some("celsius") => CELSIUS_WIDTH,
        Some("duration") => DURATION_WIDTH,
        _ => VALUE_WIDTH,
    }
}

/// A panel that draws one cell of small parts for each value of a label.
///
/// The panel takes frames and the name of the target of each frame. A frame
/// that has no name joins no part. The panel does not take a data source, so a
/// program that holds its own data can draw it.
///
/// # Examples
///
/// ```
/// use ratatui_core::buffer::Buffer;
/// use ratatui_core::layout::Rect;
/// use ratatui_core::widgets::Widget;
/// use thunderbox_core::{BarHeight, Field, Frame};
/// use thunderbox_widgets::{
///     GridLimit, GridOrder, GridPanel, GridPart, PanelData, PanelOptions, Theme,
/// };
///
/// let time = Field::time("time", vec![0, 1000, 2000]);
/// let load = Frame::new(vec![
///     time,
///     Field::f64("cpu", vec![Some(10.0), Some(20.0), Some(30.0)])
///         .with_label("core", "0"),
///     Field::f64("cpu", vec![Some(50.0), Some(60.0), Some(70.0)])
///         .with_label("core", "1"),
/// ]);
/// let frames = [load];
/// let targets = [Some("load")];
/// let parts = [
///     GridPart::Label {
///         pattern: "C{{core}}",
///         width: None,
///         flex: None,
///         min_width: None,
///     },
///     GridPart::Chart {
///         target: "load",
///         min: Some(0.0),
///         max: Some(100.0),
///         thresholds: &[],
///         gradient: None,
///         width: None,
///         flex: Some(2),
///         min_width: Some(0),
///     },
///     GridPart::Bar {
///         target: "load",
///         min: Some(0.0),
///         max: Some(100.0),
///         height: BarHeight::Full,
///         thresholds: &[],
///         gradient: None,
///         width: Some(6),
///         flex: None,
///         min_width: None,
///     },
///     GridPart::Value {
///         target: "load",
///         options: PanelOptions { unit: Some("percent"), ..Default::default() },
///         width: None,
///         flex: None,
///         min_width: None,
///     },
/// ];
/// let theme = Theme::default();
/// let area = Rect::new(0, 0, 40, 3);
/// let mut buf = Buffer::empty(area);
/// GridPanel::new("cores", PanelData::Frames(&frames), &theme)
///     .by("core")
///     .order(GridOrder::Rows)
///     .columns(GridLimit { min: None, max: Some(2) })
///     .rows(GridLimit { min: None, max: None })
///     .parts(&parts)
///     .targets(&targets)
///     .render(area, &mut buf);
/// let text: String = (0..40).map(|x| buf[(x, 1)].symbol().to_string()).collect();
/// assert!(text.contains("C0") && text.contains("C1"));
/// assert!(text.contains('█'), "The bar draws the newest number.");
/// ```
pub struct GridPanel<'a> {
    title: &'a str,
    data: PanelData<'a>,
    theme: &'a Theme,
    by: &'a str,
    order: GridOrder,
    columns: GridLimit,
    rows: GridLimit,
    parts: &'a [GridPart<'a>],
    targets: &'a [Option<&'a str>],
    marker: Marker,
    border: GridBorder,
    window: Option<TimeWindow>,
    focused: bool,
}

impl<'a> GridPanel<'a> {
    /// Returns a panel that has no part. The panel fills its rows first.
    pub fn new(title: &'a str, data: PanelData<'a>, theme: &'a Theme) -> Self {
        Self {
            title,
            data,
            theme,
            by: "",
            order: GridOrder::Rows,
            columns: GridLimit::default(),
            rows: GridLimit::default(),
            parts: &[],
            targets: &[],
            marker: Marker::default(),
            border: GridBorder::default(),
            window: None,
            focused: false,
        }
    }

    /// Sets the name of the label that makes the cells. The panel makes one
    /// cell for each value of this label.
    pub fn by(mut self, by: &'a str) -> Self {
        self.by = by;
        self
    }

    /// Sets the order in which the cells fill the area.
    pub fn order(mut self, order: GridOrder) -> Self {
        self.order = order;
        self
    }

    /// Sets the limits of the count of columns.
    ///
    /// The panel takes the fewest columns that show every cell, inside the
    /// limits. The panel ignores a smallest count that does not fit. A largest
    /// count always applies.
    pub fn columns(mut self, columns: GridLimit) -> Self {
        self.columns = columns;
        self
    }

    /// Sets the limits of the count of rows.
    ///
    /// The panel uses the rows of its area, and not more rows than the largest
    /// count.
    pub fn rows(mut self, rows: GridLimit) -> Self {
        self.rows = rows;
        self
    }

    /// Sets the parts of a cell, in the order of the list.
    pub fn parts(mut self, parts: &'a [GridPart<'a>]) -> Self {
        self.parts = parts;
        self
    }

    /// Sets the name of the target of each frame.
    ///
    /// The list holds one entry for each frame, in the order of the frames. A
    /// frame with no entry, or with the entry `None`, joins no part.
    pub fn targets(mut self, targets: &'a [Option<&'a str>]) -> Self {
        self.targets = targets;
        self
    }

    /// Sets the characters that a chart draws a point with.
    ///
    /// The [`Marker::Block`] value draws the two bars `▄` and `█`. The two line
    /// markers draw the eight bars from `▁` to `█`, and no line. Each number
    /// draws a bar, so a blank cell holds no data.
    pub fn marker(mut self, marker: Marker) -> Self {
        self.marker = marker;
        self
    }

    /// Sets the lines that the panel draws between its cells.
    ///
    /// A panel with no border, or with every key false, draws no line. The keys
    /// of [`GridBorder`] state each line. ADR 0125 in `docs/contributor/adr`
    /// records the rules.
    pub fn border(mut self, border: GridBorder) -> Self {
        self.border = border;
        self
    }

    /// Sets the window of time that each small chart shows.
    ///
    /// A chart then puts each point on the column of its moment. The oldest
    /// moment of the window stands at the left edge of the chart, and the
    /// newest moment stands at the right edge. A part of the window that holds
    /// no point stays empty. The chart reads the moment of each point from the
    /// time field of its frame.
    ///
    /// A panel with no window draws the most recent points that fit, one in
    /// each column of dots. The most recent point then stands at the right
    /// edge. ADR 0155 in `docs/contributor/adr` records the rule.
    pub fn window(mut self, window: TimeWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// States whether a person has selected this panel. The border changes
    /// colour when a person selects a panel.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }
}

/// The width rule of one part of a cell, before the cell shares its spare
/// cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Slot {
    /// The fixed width of the part. The field is `None` for a flex part.
    fixed: Option<u16>,
    /// The share of the room that stays. A fixed part ignores this field.
    weight: u16,
    /// The smallest width of a flex part. The part can take no cell when this
    /// field is 0. A fixed part ignores this field.
    smallest: u16,
    /// States whether the part is a chart. A narrow cell drops its charts.
    chart: bool,
    /// States whether the part is a bar that leaves the cell when its width is
    /// under [`SMALLEST_DRAWN_BAR`]. Only a bar that states `min_width = 0` and
    /// takes a share of the room has this field set.
    leaves_when_thin: bool,
}

impl Slot {
    /// Returns the slot of a part that takes a fixed width.
    fn fixed(width: u16, chart: bool) -> Self {
        Self {
            fixed: Some(width.max(1)),
            weight: 1,
            smallest: SMALLEST_FLEX,
            chart,
            leaves_when_thin: false,
        }
    }

    /// Returns the slot of a part that takes a share of the room that stays.
    fn flex(weight: u16, smallest: u16, chart: bool) -> Self {
        Self {
            fixed: None,
            weight: weight.max(1),
            smallest,
            chart,
            leaves_when_thin: false,
        }
    }
}

/// Returns the slots that a cell keeps. A cell drops its charts when `charts`
/// is false.
fn kept(slots: &[Slot], charts: bool) -> impl Iterator<Item = &Slot> {
    slots.iter().filter(move |slot| charts || !slot.chart)
}

/// Returns the smallest width of each flex part among the kept parts.
fn smallest_widths(slots: &[Slot], charts: bool) -> Vec<usize> {
    kept(slots, charts)
        .map(|slot| usize::from(slot.smallest))
        .collect()
}

/// Returns the width of a cell that holds each part at its smallest width.
///
/// The rule is the rule of the columns of a table: a fixed part needs its
/// width, a flex part needs its smallest width, and each pair of parts needs
/// one gap. A flex part with the smallest width 0 needs no cell and no gap, so
/// it adds nothing. The width counts the charts only when `charts` is true.
fn needed_width(slots: &[Slot], charts: bool) -> u16 {
    let fixed: Vec<Option<usize>> = kept(slots, charts)
        .map(|slot| slot.fixed.map(usize::from))
        .collect();
    let smallest = smallest_widths(slots, charts);
    u16::try_from(room_needed_with(&fixed, &smallest)).unwrap_or(u16::MAX)
}

/// Returns the width of each part in a cell of `cell` cells.
///
/// The widths follow the rule of the columns of a table, as
/// [`share_with_minimums`] states. A fixed part takes exactly its width. The
/// flex parts share the rest in the ratio of their weights, and each takes its
/// smallest width at the least. A part that the cell drops has the width
/// `None`. A part that takes no cell has the width `None` as well, and it takes
/// no gap.
///
/// A bar that states `min_width = 0` also takes no cell when its share is under
/// [`SMALLEST_DRAWN_BAR`] cells. The function removes such a bar, and its gap
/// with it, and then shares the room again. It removes one bar each time, the
/// narrowest first. Of two bars of the same width, the bar at the right
/// leaves first, as ADR 0118 states for the parts of the smallest width 0. A
/// bar that stays after the room grew keeps its place. ADR 0146 in
/// `docs/contributor/adr` states the rule.
fn spread_widths(slots: &[Slot], charts: bool, cell: u16) -> Vec<Option<u16>> {
    let mut gone = vec![false; slots.len()];
    loop {
        let shown: Vec<&Slot> = slots
            .iter()
            .zip(&gone)
            .filter(|(slot, gone)| !**gone && (charts || !slot.chart))
            .map(|(slot, _)| slot)
            .collect();
        let fixed: Vec<Option<usize>> = shown
            .iter()
            .map(|slot| slot.fixed.map(usize::from))
            .collect();
        let weights: Vec<usize> = shown.iter().map(|slot| usize::from(slot.weight)).collect();
        let smallest: Vec<usize> = shown
            .iter()
            .map(|slot| usize::from(slot.smallest))
            .collect();
        let widths = share_with_minimums(&fixed, &weights, &smallest, usize::from(cell));
        // The index of the thin bar that leaves now, among the shown parts.
        let thin = shown
            .iter()
            .zip(&widths)
            .enumerate()
            .filter(|(_, (slot, width))| {
                slot.leaves_when_thin && **width > 0 && **width < usize::from(SMALLEST_DRAWN_BAR)
            })
            .min_by_key(|(place, (_, width))| (**width, std::cmp::Reverse(*place)))
            .map(|(place, _)| place);
        if let Some(place) = thin {
            // Find the slot that the shown part stands for.
            let slot = (0..slots.len())
                .filter(|index| !gone[*index] && (charts || !slots[*index].chart))
                .nth(place)
                .expect("The shown part must stand in the list of slots.");
            gone[slot] = true;
            continue;
        }
        let mut widths = widths.into_iter();
        return slots
            .iter()
            .zip(&gone)
            .map(|(slot, gone)| {
                if !gone && (charts || !slot.chart) {
                    widths
                        .next()
                        .filter(|width| *width > 0)
                        .map(|width| u16::try_from(width).unwrap_or(u16::MAX))
                } else {
                    None
                }
            })
            .collect();
    }
}

/// Returns the last number of a series that is not a hole.
fn latest(points: &[Option<f64>]) -> Option<f64> {
    points
        .iter()
        .rev()
        .find_map(|value| value.filter(|v| v.is_finite()))
}

/// Returns the name of the target of the frame at `index`.
fn target_of<'t>(targets: &[Option<&'t str>], index: usize) -> Option<&'t str> {
    targets.get(index).copied().flatten()
}

/// One series of a target, beside the moments of its points.
#[derive(Clone, Copy)]
struct Joined<'a> {
    /// The series.
    field: &'a Field,
    /// The moment of each point of the series. The list is empty when the
    /// frame of the series holds no time field.
    times: &'a [Timestamp],
}

/// The data that one render reads.
struct Join<'a> {
    /// The value of the label and the first series of that value, for each cell.
    keys: Vec<(&'a str, &'a Field)>,
    /// For each part, the series of its target by the value of the label.
    series: Vec<HashMap<&'a str, Joined<'a>>>,
}

impl<'a> Join<'a> {
    /// Joins the series of the frames by the label `by`.
    ///
    /// The cells follow the order of the first target that a part names. Every
    /// frame gives cells when no part names a target. The series of a part
    /// holds the first series of each value in its target.
    fn new(
        frames: &'a [Frame],
        targets: &[Option<&str>],
        parts: &[GridPart<'_>],
        by: &str,
    ) -> Self {
        let first = parts.iter().find_map(GridPart::target);
        let mut keys = Vec::new();
        let mut seen = HashSet::new();
        for (index, frame) in frames.iter().enumerate() {
            if first.is_some() && target_of(targets, index) != first {
                continue;
            }
            for field in frame.numeric_fields() {
                if let Some(key) = field.labels.get(by)
                    && seen.insert(key.as_str())
                {
                    keys.push((key.as_str(), field));
                }
            }
        }
        let series = parts
            .iter()
            .map(|part| {
                let mut map = HashMap::new();
                let Some(target) = part.target() else {
                    return map;
                };
                for (index, frame) in frames.iter().enumerate() {
                    if target_of(targets, index) != Some(target) {
                        continue;
                    }
                    let times = frame
                        .time_field()
                        .and_then(|field| field.values.as_time())
                        .unwrap_or(&[]);
                    for field in frame.numeric_fields() {
                        if let Some(key) = field.labels.get(by) {
                            map.entry(key.as_str()).or_insert(Joined { field, times });
                        }
                    }
                }
                map
            })
            .collect();
        Self { keys, series }
    }
}

/// The text of each label part, and the widths that follow from them.
struct Texts {
    /// For each part, the text of the label of each cell. The list is empty
    /// for a part that is not a label.
    labels: Vec<Vec<String>>,
    /// The width of each part before the cell shares its spare cells.
    slots: Vec<Slot>,
    /// For each part, the smallest and the largest last number of its series
    /// across all the cells. The field is `None` for a part that states no
    /// gradient and is not a bar, and for a part whose series hold no number. A
    /// bar needs the range even when it states no gradient. The range gives the
    /// ends of the bar that its `min` and `max` leave open.
    ranges: Vec<Option<(f64, f64)>>,
}

impl Texts {
    /// Reads the labels and the fixed widths of the parts.
    fn new(join: &Join<'_>, parts: &[GridPart<'_>]) -> Self {
        let mut labels = Vec::with_capacity(parts.len());
        let mut slots = Vec::with_capacity(parts.len());
        let ranges = parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                let reads_range = part.gradient().is_some() || matches!(part, GridPart::Bar { .. });
                if !reads_range {
                    return None;
                }
                let lasts = join.keys.iter().filter_map(|(key, _)| {
                    let joined = join.series[index].get(key)?;
                    latest(joined.field.values.as_f64().unwrap_or(&[]))
                });
                lasts.fold(None, |range, value| match range {
                    None => Some((value, value)),
                    Some((low, high)) => Some((low.min(value), high.max(value))),
                })
            })
            .collect();
        for (index, part) in parts.iter().enumerate() {
            let (width, flex) = part.sizes();
            let smallest = part.min_width().unwrap_or(SMALLEST_FLEX);
            // A width wins over a flex and over a smallest width. The
            // dashboard file allows one of the three, and a program that
            // embeds the panel can state all of them.
            let stated = match (width, flex) {
                (Some(width), _) => Some(Slot::fixed(width, false)),
                (None, Some(flex)) => Some(Slot::flex(flex, smallest, false)),
                (None, None) => None,
            };
            let slot = match part {
                GridPart::Label { pattern, .. } => {
                    let texts: Vec<String> = join
                        .keys
                        .iter()
                        .map(|(key, field)| {
                            legend::render(pattern, field).unwrap_or_else(|| (*key).to_string())
                        })
                        .collect();
                    let widest = texts.iter().map(|t| display_width(t)).max().unwrap_or(0);
                    labels.push(texts);
                    stated.unwrap_or(Slot::fixed(
                        u16::try_from(widest).unwrap_or(u16::MAX),
                        false,
                    ))
                }
                GridPart::Chart { .. } => {
                    labels.push(Vec::new());
                    let mut slot = stated.unwrap_or(Slot::flex(1, smallest, true));
                    slot.chart = true;
                    slot
                }
                GridPart::Bar { .. } => {
                    labels.push(Vec::new());
                    let mut slot = stated.unwrap_or(Slot::flex(1, smallest, true));
                    slot.chart = true;
                    slot.leaves_when_thin = slot.fixed.is_none() && part.min_width() == Some(0);
                    slot
                }
                GridPart::Value { options, .. } => {
                    let unit = join.keys.iter().find_map(|(key, _)| {
                        join.series[index]
                            .get(key)
                            .and_then(|joined| options.unit_for(&joined.field.config))
                    });
                    labels.push(Vec::new());
                    stated.unwrap_or(Slot::fixed(default_value_width(unit), false))
                }
            };
            slots.push(slot);
        }
        Self {
            labels,
            slots,
            ranges,
        }
    }
}

impl GridPanel<'_> {
    /// Draws one cell of the grid.
    fn draw_cell(
        &self,
        join: &Join<'_>,
        texts: &Texts,
        charts: bool,
        cell: Rect,
        index: usize,
        buf: &mut Buffer,
    ) {
        let (key, _) = join.keys[index];
        let widths = spread_widths(&texts.slots, charts, cell.width);
        let mut x = cell.x;
        let mut chart_number = 0;
        let mut bar_number = 0;
        for (part_index, (part, width)) in self.parts.iter().zip(widths).enumerate() {
            let Some(width) = width else {
                continue;
            };
            let area = Rect {
                x,
                width,
                height: 1,
                ..cell
            };
            let joined = join.series[part_index].get(key).copied();
            let field = joined.map(|joined| joined.field);
            match part {
                GridPart::Label { .. } => {
                    let text = texts.labels[part_index][index].as_str();
                    buf.set_stringn(area.x, area.y, text, usize::from(width), self.theme.text);
                }
                GridPart::Chart {
                    min,
                    max,
                    thresholds,
                    gradient,
                    ..
                } => {
                    let options = PanelOptions {
                        min: *min,
                        max: *max,
                        thresholds,
                        gradient: *gradient,
                        ..PanelOptions::default()
                    };
                    let range = texts.ranges[part_index];
                    self.draw_chart(joined, &options, range, chart_number, area, buf);
                    chart_number += 1;
                }
                GridPart::Bar {
                    min,
                    max,
                    height,
                    thresholds,
                    gradient,
                    ..
                } => {
                    let options = PanelOptions {
                        min: *min,
                        max: *max,
                        thresholds,
                        gradient: *gradient,
                        ..PanelOptions::default()
                    };
                    let range = texts.ranges[part_index];
                    self.draw_bar(field, *height, &options, range, bar_number, area, buf);
                    bar_number += 1;
                }
                GridPart::Value { options, .. } => {
                    self.draw_value(field, options, texts.ranges[part_index], area, buf);
                }
            }
            x = x.saturating_add(width).saturating_add(PART_GAP);
        }
    }

    /// Draws one chart. Each character of the chart takes the colour that
    /// [`PanelOptions::color_for`] gives for the value of that character: the
    /// colour of the gradient, or the colour of the threshold that the value
    /// reaches. A character that reaches neither takes the colour of the place
    /// of the chart in the cell. The value of a character is the largest
    /// value of the points in its cell, and [`SmallChart::cell_values`] holds
    /// that rule (ADR 0117 in docs/contributor/adr). The number beside the
    /// chart keeps the colour of the newest number.
    /// `range` holds the smallest and the largest last number of all the cells.
    /// A panel with a window puts each point on the column of its moment
    /// ([`GridPanel::window`]).
    fn draw_chart(
        &self,
        joined: Option<Joined<'_>>,
        options: &PanelOptions<'_>,
        range: Option<(f64, f64)>,
        number: usize,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let Some(Joined { field, times }) = joined else {
            return;
        };
        let points = field.values.as_f64().unwrap_or(&[]);
        let series = self.theme.series_color(number);
        let mut chart = SmallChart::new(points)
            .min(options.min)
            .max(options.max)
            .color(series)
            .marker(self.marker)
            .absent_style(self.theme.muted);
        if let Some(window) = self.window {
            chart = chart.window(times, window);
        }
        let values = chart.cell_values(area.width);
        chart.render(area, buf);
        for (x, value) in (area.x..area.right()).zip(values) {
            let Some(value) = value else {
                continue;
            };
            let color = options.color_for(value, &field.config, range, self.theme, series);
            // The chart draws the part of the area that the buffer holds, so
            // the recolour does the same.
            if color != series && buf.area.contains((x, area.y).into()) {
                buf[(x, area.y)].set_fg(color);
            }
        }
    }

    /// Draws one bar, and its track, from the left of the area.
    ///
    /// The bar and its track come from [`bar_and_track`]. The cells are therefore
    /// the cells that a bar gauge panel draws for the same number and the same
    /// width. The ends of the bar come from [`PanelOptions::bounds_for`]. That
    /// method reads the part and `range`, which holds the smallest and the
    /// largest last number of all the cells. The bar takes the colour that [`PanelOptions::color_for`]
    /// gives for the last number. A bar that reaches no colour takes the series
    /// colour of `number`, which counts the bars of the cell from 0. A series
    /// with no number, and a cell that holds no series of the target, draw the
    /// track alone, in the muted style.
    #[allow(clippy::too_many_arguments)]
    fn draw_bar(
        &self,
        field: Option<&Field>,
        height: BarHeight,
        options: &PanelOptions<'_>,
        range: Option<(f64, f64)>,
        number: usize,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let none = FieldConfig::default();
        let config = field.map_or(&none, |field| &field.config);
        let last = field.and_then(|field| latest(field.values.as_f64().unwrap_or(&[])));
        let (min, max) = options.bounds_for(config, range);
        let ratio = last.map_or(f64::NAN, |value| ratio_of(value, min, max));
        let (filled, track) = bar_and_track(ratio, usize::from(area.width), height);
        let color = last.map_or(Color::Reset, |value| {
            options.color_for(
                value,
                config,
                range,
                self.theme,
                self.theme.series_color(number),
            )
        });
        let width = usize::from(area.width);
        let (x, y) = buf.set_stringn(area.x, area.y, &filled, width, Style::default().fg(color));
        let used = usize::from(x - area.x);
        buf.set_stringn(x, y, &track, width - used, self.theme.muted);
    }

    /// Draws one value at the right of its area. The symbol `MISSING` stands
    /// in the place of a number that is not there, and of a number that does
    /// not fit.
    fn draw_value(
        &self,
        field: Option<&Field>,
        options: &PanelOptions<'_>,
        range: Option<(f64, f64)>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let width = usize::from(area.width);
        // The digits and the unit of a number take two styles. The text that
        // fits gives the length of its number part.
        let shown = field.and_then(|field| {
            let value = latest(field.values.as_f64().unwrap_or(&[]))?;
            let (number, unit) = options.text_parts(value, &field.config);
            let full = format!("{number}{unit}");
            let pieces = shorter_pieces(
                value,
                options.format_for(&field.config),
                display_width(&full),
            );
            let mut forms = vec![(number, unit)];
            forms.extend(pieces);
            let (number, unit) = forms
                .into_iter()
                .find(|(number, unit)| display_width(number) + display_width(unit) <= width)?;
            let fallback = self.theme.text.fg.unwrap_or(Color::Reset);
            let color = options.color_for(value, &field.config, range, self.theme, fallback);
            let style = self.theme.text.fg(color);
            let unit_style = options.unit_style(style, self.theme.text);
            Some((number, style, unit, unit_style))
        });
        let (number, number_style, unit, unit_style) = shown.unwrap_or_else(|| {
            (
                MISSING.to_string(),
                self.theme.muted,
                String::new(),
                self.theme.muted,
            )
        });
        let pad = width.saturating_sub(display_width(&number) + display_width(&unit));
        // The pad is under 65,536 because the width is a `u16`.
        let x = area.x.saturating_add(pad as u16);
        let (after_number, y) = buf.set_stringn(x, area.y, &number, width - pad, number_style);
        let used = usize::from(after_number - x);
        buf.set_stringn(
            after_number,
            y,
            &unit,
            (width - pad).saturating_sub(used),
            unit_style,
        );
    }
}

/// The place of the cells inside the panel, and the gaps between them.
///
/// One function chooses these values from the border. A new key of the border
/// changes this function only. The planner and the code that draws the lines
/// read its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Geometry {
    /// The area that holds the cells and the gaps between them.
    area: Rect,
    /// The number of cells between two cells of one row.
    column_gap: u16,
    /// The number of rows between two rows of cells.
    row_gap: u16,
    /// The height of one place, in rows. A place is the cell, or the box that
    /// holds the cell.
    place_height: u16,
    /// The number of cells that a box adds to each side of a cell. The number
    /// is 0 when the grid draws no box.
    margin: u16,
    /// The rectangle of the frame round the grid. The field is `None` when the
    /// grid draws no frame.
    frame: Option<Rect>,
}

impl Geometry {
    /// Returns the start and the end of the cells that a line between two rows
    /// covers. With a frame, the line crosses the space inside the frame, so
    /// it reaches the frame. Without a frame, the line fills the width of the
    /// body.
    fn row_span(&self, body: Rect) -> (u16, u16) {
        match self.frame {
            Some(frame) => (frame.x + 1, frame.right() - 1),
            None => (body.x, body.right()),
        }
    }
}

/// Returns the border that the panel draws. A box round each cell makes a line
/// between the cells useless, so the box wins over the keys of the lines.
fn effective(border: GridBorder) -> GridBorder {
    if border.cells {
        GridBorder {
            columns: false,
            rows: false,
            join: false,
            ..border
        }
    } else {
        border
    }
}

/// Returns the rectangle that remains after `across` cells leave each side and
/// `down` rows leave the top and the bottom.
fn shrink(area: Rect, across: u16, down: u16) -> Rect {
    Rect {
        x: area.x.saturating_add(across),
        y: area.y.saturating_add(down),
        width: area.width.saturating_sub(across.saturating_mul(2)),
        height: area.height.saturating_sub(down.saturating_mul(2)),
    }
}

/// Returns the geometry of a grid in the area inside the border of the panel.
///
/// A frame takes one cell on each side and one row at the top and at the
/// bottom. A frame with a line between two columns also takes one space on each
/// side, so each cell has the same room on both sides.
fn geometry(border: GridBorder, inner: Rect) -> Geometry {
    let border = effective(border);
    let area = match (border.outer, border.columns) {
        (false, _) => inner,
        (true, false) => shrink(inner, 1, 1),
        (true, true) => Rect {
            y: inner.y.saturating_add(1),
            height: inner.height.saturating_sub(2),
            ..shrink(inner, 2, 0)
        },
    };
    let (column_gap, place_height, margin) = if border.cells {
        (BOX_GAP, BOX_HEIGHT, 1)
    } else if border.columns {
        (LINE_GAP, 1, 0)
    } else {
        (CELL_GAP, 1, 0)
    };
    Geometry {
        area,
        column_gap,
        row_gap: if border.rows { ROW_LINE_GAP } else { 0 },
        place_height,
        margin,
        frame: border.outer.then_some(inner),
    }
}

/// Returns the `x` of the line between each two columns of cells. The line
/// stands in the middle of the gap of 3 cells, with one space on each side.
fn column_lines(plan: &cells::Plan, geometry: Geometry) -> Vec<u16> {
    let Some(first) = plan.cells.first() else {
        return Vec::new();
    };
    let step = u32::from(first.width) + u32::from(geometry.column_gap);
    (1..u32::from(plan.columns))
        .map(|column| {
            // The gap ends where the next column starts, and the line stands
            // in the second cell of the gap.
            let x = u32::from(plan.body.x) + column * step + 1 - u32::from(geometry.column_gap);
            u16::try_from(x).unwrap_or(u16::MAX)
        })
        .collect()
}

/// Returns the `y` of the line between each two rows of cells.
fn row_lines(plan: &cells::Plan, geometry: Geometry) -> Vec<u16> {
    let Some(first) = plan.cells.first() else {
        return Vec::new();
    };
    let step = u32::from(first.height) + u32::from(geometry.row_gap);
    (1..u32::from(plan.rows))
        .map(|row| {
            let y = u32::from(plan.body.y) + row * step - u32::from(geometry.row_gap);
            u16::try_from(y).unwrap_or(u16::MAX)
        })
        .collect()
}

/// Draws one character in a cell that the buffer holds.
fn put(buf: &mut Buffer, x: u16, y: u16, symbol: &str, style: Style) {
    if buf.area.contains((x, y).into()) {
        buf[(x, y)].set_symbol(symbol).set_style(style);
    }
}

/// Draws the lines between the columns and between the rows of cells.
///
/// A line between two columns stands in each row from the first row of cells to
/// the last row that holds a cell. With the key `join` or the key `outer`, the
/// line stands in each row of the body of the plan. It then reaches the border
/// or the frame. The body holds no row of the note. A line between two rows
/// fills the width of the body, or the width inside the frame. It holds a cross
/// where it meets a line between two columns. ADR 0131 in
/// `docs/contributor/adr` states the rule for the rows of a line between two
/// columns.
fn draw_lines(
    plan: &cells::Plan,
    geometry: Geometry,
    border: GridBorder,
    style: Style,
    buf: &mut Buffer,
) {
    let columns = if border.columns {
        column_lines(plan, geometry)
    } else {
        Vec::new()
    };
    let rows = if border.rows {
        row_lines(plan, geometry)
    } else {
        Vec::new()
    };
    let body = plan.body;
    let reaches_an_edge = border.join || border.outer;
    let end = if reaches_an_edge {
        body.bottom()
    } else {
        plan.cells
            .iter()
            .map(|cell| cell.bottom())
            .max()
            .unwrap_or(body.y)
    };
    for x in &columns {
        for y in body.y..end {
            put(buf, *x, y, "│", style);
        }
    }
    let (from, to) = geometry.row_span(body);
    for y in &rows {
        for x in from..to {
            let symbol = if columns.contains(&x) { "┼" } else { "─" };
            put(buf, x, *y, symbol, style);
        }
    }
}

/// Replaces a cell of the edge with a tee when that cell holds the plain line
/// character. A tee is a line character that joins a line to an edge, as `┬`
/// does. The tee keeps the style of the cell.
fn put_tee(buf: &mut Buffer, x: u16, y: u16, plain: &str, tee: &str) {
    if buf.area.contains((x, y).into()) && buf[(x, y)].symbol() == plain {
        buf[(x, y)].set_symbol(tee);
    }
}

/// Joins each line that reaches the edge to that edge.
///
/// `edge` is the rectangle whose border the lines join. A line reaches an edge
/// when the body of the plan stands next to that edge. A line between two
/// columns that stops at the note does not reach the bottom edge.
fn draw_joins(
    plan: &cells::Plan,
    geometry: Geometry,
    border: GridBorder,
    edge: Rect,
    buf: &mut Buffer,
) {
    let body = plan.body;
    if border.columns {
        let reaches_top = body.y == edge.y + 1;
        let reaches_bottom = body.bottom() + 1 == edge.bottom();
        for x in column_lines(plan, geometry) {
            if reaches_top {
                put_tee(buf, x, edge.y, "─", "┬");
            }
            if reaches_bottom {
                put_tee(buf, x, edge.bottom() - 1, "─", "┴");
            }
        }
    }
    if border.rows {
        let (from, to) = geometry.row_span(body);
        let reaches_left = from == edge.x + 1;
        let reaches_right = to + 1 == edge.right();
        for y in row_lines(plan, geometry) {
            if reaches_left {
                put_tee(buf, edge.x, y, "│", "├");
            }
            if reaches_right {
                put_tee(buf, edge.right() - 1, y, "│", "┤");
            }
        }
    }
}

/// Draws a frame with round corners along the edge of `frame`.
fn draw_frame(frame: Rect, style: Style, buf: &mut Buffer) {
    if frame.width < 2 || frame.height < 2 {
        return;
    }
    let (left, right) = (frame.x, frame.right() - 1);
    let (top, bottom) = (frame.y, frame.bottom() - 1);
    for x in left + 1..right {
        put(buf, x, top, "─", style);
        put(buf, x, bottom, "─", style);
    }
    for y in top + 1..bottom {
        put(buf, left, y, "│", style);
        put(buf, right, y, "│", style);
    }
    put(buf, left, top, "╭", style);
    put(buf, right, top, "╮", style);
    put(buf, left, bottom, "╰", style);
    put(buf, right, bottom, "╯", style);
}

impl Widget for GridPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        (&self).render(area, buf);
    }
}

impl Widget for &GridPanel<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // The panel draws inside the buffer only. ADR 0070 in docs/contributor/adr
        // states this rule for each panel.
        let area = area.intersection(buf.area);
        if !draws_a_panel(area.as_size()) {
            return;
        }
        let block = panel_block(self.title, self.theme, self.focused, area.width);
        let frames = match frames_or_message(self.data, self.theme) {
            Ok(frames) => frames,
            Err((message, style)) => return render_message(block, message, style, area, buf),
        };
        let join = Join::new(frames, self.targets, self.parts, self.by);
        if join.keys.is_empty() {
            return render_message(block, NO_DATA, self.theme.muted, area, buf);
        }
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let texts = Texts::new(&join, self.parts);
        let geometry = geometry(self.border, inner);
        let plan_with = |charts: bool| {
            cells::plan(&cells::Request {
                area: geometry.area,
                count: join.keys.len(),
                min_width: needed_width(&texts.slots, charts).saturating_add(2 * geometry.margin),
                height: geometry.place_height,
                gap: geometry.column_gap,
                row_gap: geometry.row_gap,
                order: self.order,
                choice: cells::Choice::Fewest,
                columns: self.columns,
                rows: self.rows,
                at_least_one: false,
            })
        };
        let mut charts = true;
        let mut plan = plan_with(true);
        if plan.cells.is_empty() {
            // The area is too narrow for one cell with its charts. Each cell
            // drops its charts and keeps the labels and the values.
            charts = false;
            plan = plan_with(false);
        }
        if plan.cells.is_empty() {
            // Not even one narrow cell fits. The note stands alone.
            let note = dropped_text(join.keys.len(), usize::from(inner.width), Counted::Cell);
            buf.set_stringn(
                inner.x,
                inner.y,
                &note,
                usize::from(inner.width),
                self.theme.muted,
            );
            return;
        }
        let line_style = if self.focused {
            self.theme.border_focused
        } else {
            self.theme.border
        };
        let border = effective(self.border);
        for (index, place) in plan.cells.iter().enumerate() {
            let cell = shrink(*place, geometry.margin, geometry.margin);
            if border.cells {
                draw_frame(*place, line_style, buf);
            }
            self.draw_cell(&join, &texts, charts, cell, index, buf);
        }
        if let Some(frame) = geometry.frame {
            draw_frame(frame, line_style, buf);
        }
        draw_lines(&plan, geometry, border, line_style, buf);
        // A frame always takes the lines that reach it. The key `join` joins the
        // lines to the border of the panel.
        let edge = geometry.frame.or(border.join.then_some(area));
        if let Some(edge) = edge {
            draw_joins(&plan, geometry, border, edge, buf);
        }
        if let Some(note) = plan.note {
            let text = dropped_text(plan.dropped, usize::from(note.width), Counted::Cell);
            buf.set_stringn(
                note.x,
                note.y,
                &text,
                usize::from(note.width),
                self.theme.muted,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::{Part, PartKind};

    /// The target names of the frames that `cores_frames` returns.
    const TARGETS: [Option<&str>; 2] = [Some("load"), Some("heat")];

    /// Returns a frame that holds one series for each core. The series of core
    /// `c` ends at the number `last(c)`.
    fn frame_of(cores: &[usize], last: impl Fn(usize) -> f64) -> Frame {
        let mut fields = vec![Field::time("time", (0..24).map(|i| i * 1000).collect())];
        for core in cores {
            let end = last(*core);
            let values = (0..24).map(|i| Some(end - (23 - i) as f64 * 0.5)).collect();
            fields.push(Field::f64("cpu", values).with_label("core", core.to_string()));
        }
        Frame::new(fields)
    }

    /// Returns the frame of the target `load` and the frame of the target
    /// `heat`, with one series for each of `count` cores. The load of core `c`
    /// ends at `10 c + 8`. The heat of core `c` ends at `40 + c`.
    fn cores_frames(count: usize) -> Vec<Frame> {
        let cores: Vec<usize> = (0..count).collect();
        vec![
            frame_of(&cores, |c| 10.0 * c as f64 + 8.0),
            frame_of(&cores, |c| 40.0 + c as f64),
        ]
    }

    /// Returns the thresholds of the load chart.
    fn load_thresholds() -> Vec<Threshold> {
        vec![
            Threshold {
                value: 60.0,
                color: "warning".into(),
            },
            Threshold {
                value: 85.0,
                color: "critical".into(),
            },
        ]
    }

    /// Returns the five parts of the example: a label, and a chart and a value
    /// for each of the two targets. The unit of the heat is a unit that has no
    /// rule of its own, so it takes the width 6.
    fn example(thresholds: &[Threshold]) -> Vec<GridPart<'_>> {
        vec![
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(100.0),
                thresholds,
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    decimals: Some(0),
                    thresholds,
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "heat",
                min: Some(30.0),
                max: Some(100.0),
                thresholds: &[],
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "heat",
                options: PanelOptions {
                    unit: Some("degrees"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ]
    }

    /// Draws a panel into a buffer that holds nothing else.
    fn draw(panel: &GridPanel<'_>, w: u16, h: u16) -> Buffer {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        buf
    }

    #[test]
    fn a_part_of_the_largest_width_fits_in_no_cell_with_a_frame() {
        let frames = cores_frames(2);
        let theme = Theme::default();
        let parts = [GridPart::Label {
            pattern: "C{{core}}",
            width: Some(u16::MAX),
            flex: None,
            min_width: None,
        }];
        let panel = GridPanel::new("Cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .border(GridBorder {
                cells: true,
                ..GridBorder::default()
            });
        let buf = draw(&panel, 40, 8);
        assert!(
            rows(&buf)[1].contains("2 cells do not fit."),
            "{:?}",
            rows(&buf)
        );
    }

    /// Returns the rows of the buffer as text.
    fn rows(buf: &Buffer) -> Vec<String> {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect()
    }

    /// Returns the rows of the buffer as text. The function writes the
    /// character `#` in place of each chart character. A test then compares
    /// the place of each part, and it does not compare the dots of a chart.
    fn skeleton(buf: &Buffer) -> Vec<String> {
        rows(buf)
            .iter()
            .map(|row| {
                row.chars()
                    .map(|c| match c {
                        '\u{2800}'..='\u{28ff}' | '\u{2581}'..='\u{2588}' | '\u{2591}' => '#',
                        other => other,
                    })
                    .collect()
            })
            .collect()
    }

    /// Returns the labels `C0`, `C1`, and the like of a row, in order.
    fn labels_of(row: &str) -> Vec<String> {
        row.trim_start_matches('│')
            .split_whitespace()
            .filter(|word| {
                word.len() > 1
                    && word.starts_with('C')
                    && word[1..].chars().all(|c| c.is_ascii_digit())
            })
            .map(str::to_string)
            .collect()
    }

    /// Returns the labels of each row of the area inside the border.
    fn label_rows(buf: &Buffer) -> Vec<Vec<String>> {
        rows(buf)
            .iter()
            .skip(1)
            .take(buf.area.height as usize - 2)
            .map(|row| labels_of(row))
            .collect()
    }

    /// Draws a grid of the example and returns the buffer.
    fn grid(count: usize, order: GridOrder, w: u16, h: u16) -> Buffer {
        let frames = cores_frames(count);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .order(order)
            .parts(&parts)
            .targets(&TARGETS);
        draw(&panel, w, h)
    }

    fn strings(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter()
            .map(|row| row.iter().map(|s| (*s).to_string()).collect())
            .collect()
    }

    #[test]
    fn row_order_fills_a_row_before_it_starts_the_next_row() {
        // Four rows hold 8 cells in 2 columns. The grid takes the fewest
        // columns that show every cell.
        let buf = grid(8, GridOrder::Rows, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C1"], &["C2", "C3"], &["C4", "C5"], &["C6", "C7"]])
        );
        // Two rows need 4 columns.
        let buf = grid(8, GridOrder::Rows, 110, 4);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C1", "C2", "C3"], &["C4", "C5", "C6", "C7"]])
        );
    }

    #[test]
    fn column_order_fills_every_row_before_it_starts_the_next_column() {
        let buf = grid(8, GridOrder::Columns, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C4"], &["C1", "C5"], &["C2", "C6"], &["C3", "C7"]])
        );
        // Two rows need 4 columns. Each column holds two cells.
        let buf = grid(8, GridOrder::Columns, 110, 4);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C2", "C4", "C6"], &["C1", "C3", "C5", "C7"]])
        );
    }

    #[test]
    fn sixteen_cells_in_row_order_fill_four_columns() {
        // Four rows hold 16 cells in 4 columns.
        let buf = grid(16, GridOrder::Rows, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[
                &["C0", "C1", "C2", "C3"],
                &["C4", "C5", "C6", "C7"],
                &["C8", "C9", "C10", "C11"],
                &["C12", "C13", "C14", "C15"],
            ])
        );
    }

    #[test]
    fn sixteen_cells_in_column_order_balance_their_columns_in_a_panel_of_6_rows() {
        let buf = grid(16, GridOrder::Columns, 110, 8);
        assert_eq!(
            label_rows(&buf),
            strings(&[
                &["C0", "C6", "C12"],
                &["C1", "C7", "C13"],
                &["C2", "C8", "C14"],
                &["C3", "C9", "C15"],
                &["C4", "C10"],
                &["C5", "C11"],
            ])
        );
    }

    #[test]
    fn a_stated_count_of_columns_sets_the_shape() {
        let frames = cores_frames(8);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .columns(GridLimit::exact(2))
            .parts(&parts)
            .targets(&TARGETS);
        let buf = draw(&panel, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C1"], &["C2", "C3"], &["C4", "C5"], &["C6", "C7"]])
        );
    }

    #[test]
    fn a_stated_count_of_columns_that_does_not_fit_gives_fewer_columns() {
        let frames = cores_frames(4);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .columns(GridLimit::exact(9))
            .parts(&parts)
            .targets(&TARGETS);
        let buf = draw(&panel, 56, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C1"], &["C2", "C3"], &[], &[]])
        );
    }

    #[test]
    fn cells_that_do_not_fit_leave_the_last_row_to_the_note() {
        let buf = grid(16, GridOrder::Rows, 64, 6);
        let out = rows(&buf);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C1"], &["C2", "C3"], &["C4", "C5"], &[]])
        );
        assert!(
            out[4].contains("10 cells do not fit."),
            "The last row holds the note. {out:?}"
        );
    }

    #[test]
    fn the_note_takes_the_short_form_when_the_sentence_does_not_fit() {
        // A cell without its charts needs 15 cells. The note row holds 16
        // cells, and the sentence needs 20.
        let buf = grid(16, GridOrder::Rows, 18, 6);
        let out = rows(&buf);
        assert!(out[4].contains("+13"), "{out:?}");
        assert!(!out[4].contains("do not fit"), "{out:?}");
    }

    #[test]
    fn a_narrow_cell_drops_its_charts_and_keeps_the_labels_and_the_values() {
        let buf = grid(3, GridOrder::Rows, 18, 5);
        let out = skeleton(&buf);
        assert!(out.iter().all(|row| !row.contains('#')), "{out:?}");
        assert!(out[1].contains("C0") && out[1].contains("8%") && out[1].contains("40"));
        assert!(out[2].contains("C1") && out[2].contains("18%") && out[2].contains("41"));
        assert!(out[3].contains("C2") && out[3].contains("28%") && out[3].contains("42"));
    }

    #[test]
    fn a_cell_with_its_charts_draws_the_charts() {
        let buf = grid(1, GridOrder::Rows, 30, 3);
        assert!(skeleton(&buf)[1].contains("####"), "{:?}", skeleton(&buf));
    }

    #[test]
    fn a_cell_with_charts_needs_four_cells_for_each_chart() {
        // The label takes 2 cells, the values take 4 and 6, and each of the
        // two charts takes 4. Four gaps of one cell complete 24 cells.
        let fits = skeleton(&grid(1, GridOrder::Rows, 26, 3));
        assert!(fits[1].contains('#'), "{fits:?}");
        let narrow = skeleton(&grid(1, GridOrder::Rows, 25, 3));
        assert!(!narrow[1].contains('#'), "{narrow:?}");
        assert!(narrow[1].contains("C0"), "{narrow:?}");
    }

    #[test]
    fn two_cells_of_one_row_stand_two_empty_cells_apart() {
        // Two cells of 24 cells and a gap of 2 cells need 50 cells.
        let two = label_rows(&grid(2, GridOrder::Rows, 52, 3));
        assert_eq!(two[0], ["C0", "C1"]);
        let one = label_rows(&grid(2, GridOrder::Rows, 51, 3));
        assert_eq!(one[0], ["C0"]);
        let row = &rows(&grid(2, GridOrder::Rows, 52, 3))[1];
        let column_of = |label: &str| row.split(label).next().unwrap().chars().count();
        assert_eq!(column_of("C1") - column_of("C0"), 24 + 2, "{row}");
    }

    #[test]
    fn the_note_stands_alone_when_not_even_a_narrow_cell_fits() {
        let buf = grid(8, GridOrder::Rows, 12, 5);
        let out = rows(&buf);
        assert!(out[1].contains("+8"), "{out:?}");
        assert!(out.iter().all(|row| !row.contains("C0")), "{out:?}");
    }

    #[test]
    fn the_note_that_stands_alone_takes_the_long_form_when_it_fits() {
        let frames = cores_frames(8);
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: Some(30),
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let out = rows(&draw(&panel, 24, 5));
        assert!(out[1].contains("8 cells do not fit."), "{out:?}");
    }

    #[test]
    fn the_cells_follow_the_order_of_the_first_target_that_a_part_names() {
        let mut frames = cores_frames(4);
        // The heat frame comes first and lists the cores in the other order.
        let backwards = frame_of(&[3, 2, 1, 0], |c| 40.0 + c as f64);
        frames[1] = backwards;
        frames.reverse();
        let targets = [Some("heat"), Some("load")];
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&targets);
        // The first part that names a target reads `load`. Its frame lists the
        // cores from 0 to 3.
        let buf = draw(&panel, 110, 3);
        assert_eq!(label_rows(&buf), strings(&[&["C0", "C1", "C2", "C3"]]));
        let first_row = &rows(&buf)[1];
        assert!(
            first_row.contains("C0") && first_row.contains(" 40"),
            "{first_row}"
        );
    }

    #[test]
    fn the_join_matches_each_series_by_the_value_of_the_label() {
        // The load frame lists the cores from 0 to 3. The heat frame lists
        // them from 3 to 0. Each value must still reach its own cell.
        let mut frames = cores_frames(4);
        frames[1] = frame_of(&[3, 2, 1, 0], |c| 40.0 + c as f64);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let out = rows(&draw(&panel, 110, 3));
        let row = &out[1];
        let at = |label: &str, text: &str| {
            let start = row.find(label).expect("The row holds the label.");
            row[start..].find(text).map(|i| i + start)
        };
        assert!(
            at("C0", " 40").is_some_and(|i| i < row.find("C1").unwrap()),
            "{row}"
        );
        assert!(at("C3", " 43").is_some(), "{row}");
        let c2 = row.find("C2").unwrap();
        let c3 = row.find("C3").unwrap();
        assert!(row[c2..c3].contains(" 42"), "{row}");
    }

    #[test]
    fn a_value_that_one_target_does_not_hold_shows_the_symbol_for_a_number_that_is_not_there() {
        let mut frames = cores_frames(3);
        frames[1] = frame_of(&[0, 2], |c| 40.0 + c as f64);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let skel = skeleton(&draw(&panel, 80, 3));
        let row = &skel[1];
        let c1 = row.find("C1").unwrap();
        let c2 = row.find("C2").unwrap();
        let cell = &row[c1..c2];
        assert!(cell.contains("18%"), "{row}");
        assert!(
            cell.contains(MISSING),
            "The heat of core 1 is not there. {row}"
        );
        assert!(
            cell.contains('#'),
            "The load chart of core 1 still draws. {row}"
        );
    }

    #[test]
    fn a_chart_that_one_target_does_not_hold_stays_empty() {
        let mut frames = cores_frames(2);
        frames[1] = frame_of(&[0], |c| 40.0 + c as f64);
        let thresholds = load_thresholds();
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: None,
                max: None,
                thresholds: &thresholds,
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "heat",
                min: None,
                max: None,
                thresholds: &[],
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let skel = skeleton(&draw(&panel, 40, 3));
        // Cell 0 draws two charts, and cell 1 draws one chart.
        let split = skel[1].find("C1").unwrap();
        let first = skel[1][..split].matches('#').count();
        let second = skel[1][split..].matches('#').count();
        assert!(first > 0 && second > 0, "{skel:?}");
        assert!(second < first, "{skel:?}");
    }

    #[test]
    fn a_core_that_only_a_later_target_holds_gets_no_cell() {
        let mut frames = cores_frames(2);
        frames[1] = frame_of(&[0, 1, 9], |c| 40.0 + c as f64);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let out = rows(&draw(&panel, 110, 4));
        assert!(!out.iter().any(|row| row.contains("C9")), "{out:?}");
    }

    #[test]
    fn a_frame_without_a_target_name_joins_no_part() {
        let frames = cores_frames(2);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts);
        let out = rows(&draw(&panel, 60, 4)).join("\n");
        assert!(out.contains("no data"), "{out}");
    }

    #[test]
    fn parts_that_name_no_target_take_the_cells_from_every_frame() {
        let frames = cores_frames(3);
        let parts = [GridPart::Label {
            pattern: "core {{core}}",
            width: None,
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts);
        let out = rows(&draw(&panel, 40, 4)).join("\n");
        assert!(out.contains("core 0") && out.contains("core 2"), "{out}");
    }

    #[test]
    fn the_label_pattern_reads_the_label_of_the_series() {
        let frames = cores_frames(2);
        let parts = [
            GridPart::Label {
                pattern: "Core {{core}}!",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let out = rows(&draw(&panel, 40, 4)).join("\n");
        assert!(out.contains("Core 0!") && out.contains("Core 1!"), "{out}");
    }

    #[test]
    fn a_label_pattern_that_builds_no_text_shows_the_value_of_the_label() {
        let frames = cores_frames(2);
        let parts = [
            GridPart::Label {
                pattern: "{{nothing}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let row = rows(&draw(&panel, 40, 4))[1].clone();
        assert!(row.starts_with("│0 "), "{row}");
    }

    #[test]
    fn all_the_labels_take_the_width_of_the_widest_label() {
        let buf = grid(12, GridOrder::Rows, 120, 6);
        let skel = skeleton(&buf);
        // The widest label is `C10`, so `C0` stands in three cells.
        assert!(skel[1].starts_with("│C0  "), "{skel:?}");
        assert!(skel[4].contains("C10 "), "{skel:?}");
    }

    #[test]
    fn the_charts_share_the_cells_that_remain_and_the_first_charts_take_the_extra_cell() {
        // Four columns in 108 cells give a cell of 25 cells. The label takes
        // 2, the values take 4 and 6, and four gaps take 4. The charts share 9.
        let buf = grid(4, GridOrder::Rows, 110, 3);
        let skel = skeleton(&buf);
        assert!(skel[1].starts_with("│C0 ##### "), "{skel:?}");
        assert!(skel[1].contains("% #### "), "{skel:?}");
    }

    #[test]
    fn a_value_takes_a_fixed_width_so_that_a_number_that_changes_moves_no_other_part() {
        let draw_with = |last: f64| {
            let mut frames = cores_frames(2);
            frames[0] = frame_of(&[0, 1], |c| if c == 0 { last } else { 18.0 });
            let thresholds = load_thresholds();
            let parts = example(&thresholds);
            let theme = Theme::default();
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS);
            skeleton(&draw(&panel, 60, 4))
        };
        let small = draw_with(9.0);
        let large = draw_with(100.0);
        assert!(small[1].contains("  9%"), "{small:?}");
        assert!(large[1].contains("100%"), "{large:?}");
        assert_eq!(small[1].replace("  9%", "100%"), large[1]);
        assert_eq!(small[2], large[2]);
    }

    #[test]
    fn a_value_with_a_stated_width_takes_that_width() {
        let frames = cores_frames(2);
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: Some(8),
                flex: None,
                min_width: None,
            },
            GridPart::Label {
                pattern: "|",
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let row = rows(&draw(&panel, 60, 4))[1].clone();
        assert!(row.starts_with("│C0       8% |"), "{row}");
    }

    #[test]
    fn a_number_that_is_too_long_for_its_width_shows_the_symbol_of_a_number_that_is_not_there() {
        let mut frames = cores_frames(1);
        frames[0] = frame_of(&[0], |_| 123_456.0);
        let parts = [GridPart::Value {
            target: "load",
            options: PanelOptions {
                unit: Some("percent"),
                decimals: Some(0),
                ..PanelOptions::default()
            },
            width: None,
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let row = rows(&draw(&panel, 20, 3))[1].clone();
        assert!(row.starts_with(&format!("│   {MISSING}")), "{row}");
    }

    #[test]
    fn a_number_rounds_to_fit_its_width() {
        let mut frames = cores_frames(1);
        frames[0] = frame_of(&[0], |_| 1_234.5);
        let parts = [GridPart::Value {
            target: "load",
            options: PanelOptions::default(),
            width: Some(3),
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let row = rows(&draw(&panel, 20, 3))[1].clone();
        assert!(row.starts_with("│ 1K "), "{row}");
    }

    #[test]
    fn a_value_has_the_width_of_its_unit() {
        assert_eq!(default_value_width(Some("percent")), 4);
        assert_eq!(default_value_width(Some("celsius")), 5);
        assert_eq!(default_value_width(Some("bytes")), 6);
        assert_eq!(default_value_width(Some("seconds")), 6);
        assert_eq!(default_value_width(Some("duration")), 9);
        assert_eq!(default_value_width(None), 6);
    }

    #[test]
    fn a_value_takes_the_unit_of_the_column_when_the_part_states_none() {
        let mut frames = cores_frames(1);
        frames[0].fields[1].config.unit = Some("percent".into());
        let parts = [
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Label {
                pattern: "|",
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let row = rows(&draw(&panel, 20, 3))[1].clone();
        assert!(row.starts_with("│  8% |"), "{row}");
    }

    /// Returns the foreground colour of the first cell in a range that holds a
    /// chart character.
    fn chart_color(buf: &Buffer, y: u16, from: u16, to: u16) -> Option<Color> {
        (from..to)
            .find(|x| {
                let symbol = buf[(*x, y)].symbol();
                symbol
                    .chars()
                    .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
            })
            .map(|x| buf[(x, y)].fg)
    }

    /// Returns the foreground colour of the last cell in a range that holds a
    /// chart character.
    fn last_chart_color(buf: &Buffer, y: u16, from: u16, to: u16) -> Option<Color> {
        (from..to)
            .rev()
            .find(|x| {
                let symbol = buf[(*x, y)].symbol();
                symbol
                    .chars()
                    .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
            })
            .map(|x| buf[(x, y)].fg)
    }

    /// Draws one cell with the example parts and the load `last`, and returns
    /// the buffer.
    fn one_cell(last: f64) -> Buffer {
        let mut frames = cores_frames(1);
        frames[0] = frame_of(&[0], |_| last);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        draw(&panel, 40, 3)
    }

    #[test]
    fn the_last_character_of_a_chart_takes_the_colour_of_the_threshold_that_its_last_number_reaches()
     {
        let theme = Theme::default();
        // The first chart of the cell spans the cells 4 to 12. The first
        // character of the chart holds an older number, which is lower.
        assert_eq!(
            last_chart_color(&one_cell(90.0), 1, 4, 12),
            Some(theme.critical)
        );
        assert_eq!(chart_color(&one_cell(90.0), 1, 4, 12), Some(theme.warning));
        assert_eq!(
            last_chart_color(&one_cell(70.0), 1, 4, 12),
            Some(theme.warning)
        );
    }

    #[test]
    fn a_chart_that_reaches_no_threshold_takes_the_series_colour_of_its_place_in_the_cell() {
        let theme = Theme::default();
        let buf = one_cell(30.0);
        assert_eq!(chart_color(&buf, 1, 4, 12), Some(theme.series_color(0)));
        // The second chart of the cell starts after the first value.
        let row = rows(&buf)[1].clone();
        let from = row.chars().position(|c| c == '%').unwrap() as u16 + 2;
        assert_eq!(
            chart_color(&buf, 1, from, from + 8),
            Some(theme.series_color(1))
        );
    }

    #[test]
    fn a_value_takes_its_threshold_colour_or_the_text_colour() {
        let theme = Theme::default();
        let find = |buf: &Buffer, text: &str| {
            let row = rows(buf)[1].clone();
            let at = row.chars().position(|c| c == '%').unwrap() as u16;
            let _ = text;
            // The sign `%` is the unit, and the unit keeps the style of plain
            // text. The last digit before it holds the colour of the number.
            buf[(at - 1, 1)].fg
        };
        assert_eq!(find(&one_cell(90.0), "%"), theme.critical);
        assert_eq!(find(&one_cell(70.0), "%"), theme.warning);
        assert_eq!(find(&one_cell(30.0), "%"), theme.text.fg.unwrap());
    }

    #[test]
    fn a_label_takes_the_text_colour() {
        let theme = Theme::default();
        let buf = one_cell(90.0);
        assert_eq!(buf[(1, 1)].fg, theme.text.fg.unwrap());
    }

    #[test]
    fn a_hole_at_the_end_leaves_the_colour_and_the_value_of_the_last_number() {
        let mut frames = cores_frames(1);
        let mut values: Vec<Option<f64>> = (0..23).map(|i| Some(90.0 + i as f64 * 0.1)).collect();
        values.push(None);
        frames[0].fields[1].values = thunderbox_core::Values::F64(values);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let buf = draw(&panel, 40, 3);
        assert!(rows(&buf)[1].contains("92%"), "{:?}", rows(&buf));
        assert_eq!(chart_color(&buf, 1, 4, 12), Some(theme.critical));
    }

    #[test]
    fn a_series_of_holes_shows_the_symbol_of_a_number_that_is_not_there_and_no_chart() {
        let mut frames = cores_frames(1);
        frames[0].fields[1].values = thunderbox_core::Values::F64(vec![None; 6]);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let buf = draw(&panel, 40, 3);
        assert!(rows(&buf)[1].contains(MISSING), "{:?}", rows(&buf));
        assert_eq!(chart_color(&buf, 1, 4, 12), None);
    }

    /// Draws a grid of the example with one marker.
    fn with_marker(marker: Marker) -> Vec<String> {
        let mut frames = cores_frames(2);
        frames[0] = frame_of(&[0, 1], |_| 90.0);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS)
            .marker(marker);
        rows(&draw(&panel, 60, 4))
    }

    /// Returns the characters of the chart of a load that rises from 0 to 100
    /// in steps of 10.
    fn rise_of_the_load(marker: Marker) -> String {
        let load = (0..=10).map(|i| Some(f64::from(i) * 10.0)).collect();
        let frames = vec![Frame::new(vec![
            Field::time("time", (0..=10).map(|i| i * 1000).collect()),
            Field::f64("cpu", load).with_label("core", "0"),
        ])];
        let parts = [GridPart::Chart {
            target: "load",
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &[],
            gradient: None,
            width: Some(11),
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")])
            .marker(marker);
        rows(&draw(&panel, 13, 3)).remove(1)
    }

    #[test]
    fn a_chart_part_draws_a_bar_for_each_number() {
        // ADR 0212 in docs/contributor/adr records the rule.
        assert_eq!(rise_of_the_load(Marker::Block), "│▄▄▄▄▄▄▄▄▄██│");
        for marker in [Marker::Line, Marker::HeavyLine] {
            assert_eq!(rise_of_the_load(marker), "│▁▁▁▂▃▄▄▅▆▇█│", "{marker:?}");
        }
    }

    /// Returns a frame of one core whose load holds 100 at each moment.
    fn one_core(times: Vec<i64>) -> Frame {
        let count = times.len();
        Frame::new(vec![
            Field::time("time", times),
            Field::f64("cpu", vec![Some(100.0); count]).with_label("core", "0"),
        ])
    }

    /// Returns the parts of a label and a chart of the load, which runs from 0
    /// to 100.
    fn label_and_chart() -> Vec<GridPart<'static>> {
        vec![
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(100.0),
                thresholds: &[],
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
        ]
    }

    #[test]
    fn a_chart_with_a_window_draws_the_whole_window_across_its_width() {
        // The panel is 15 cells wide. The label takes 2 cells and the gap 1,
        // so the chart takes 10 cells: 20 columns of dots. The window of 20
        // seconds then holds one second in each column. The data source holds
        // one point each 4 seconds, from the first column to the last. The
        // end of the window lies in the last column of a cell, because the
        // chart moves by whole cells (ADR 0158 in docs/contributor/adr).
        let window = TimeWindow {
            from: 999_337,
            to: 1_019_337,
            now: 1_019_337,
        };
        let frames = [one_core((0..5).map(|k| 1_000_000 + 4_750 * k).collect())];
        let targets = [Some("load")];
        let parts = label_and_chart();
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&targets);
        let without = rows(&draw(&panel, 15, 3))[1].clone();
        let with = rows(&draw(&panel.window(window), 15, 3))[1].clone();
        assert_eq!(with, "│C0 ⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│", "The chart covers its width.");
        // A panel with no window draws the five points in the last five
        // columns of dots.
        assert_eq!(without, "│C0        ⢸⣿⣿│", "{without}");
    }

    #[test]
    fn a_chart_with_a_window_leaves_the_time_before_its_first_point_empty() {
        let window = TimeWindow {
            from: 999_337,
            to: 1_019_337,
            now: 1_019_337,
        };
        // Two points cover the last 6 seconds of the window, so the chart
        // draws in its last 3 cells alone. A panel with no window would draw
        // them in the last cell.
        let frames = [one_core(vec![1_014_000, 1_019_000])];
        let targets = [Some("load")];
        let parts = label_and_chart();
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&targets)
            .window(window);
        assert_eq!(rows(&draw(&panel, 15, 3))[1], "│C0        ⣿⣿⣿│");
    }

    #[test]
    fn the_braille_marker_draws_braille_characters() {
        let out = with_marker(Marker::Braille).join("");
        assert!(out.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
    }

    #[test]
    fn the_block_marker_draws_bar_characters() {
        let out = with_marker(Marker::Block).join("");
        assert!(out.chars().any(|c| ('\u{2581}'..='\u{2588}').contains(&c)));
        assert!(!out.chars().any(|c| ('\u{2800}'..='\u{28ff}').contains(&c)));
    }

    #[test]
    fn the_half_block_marker_and_the_octant_marker_draw_their_own_characters() {
        let half = with_marker(Marker::HalfBlock).join("");
        assert!(
            half.chars()
                .any(|c| matches!(c, '\u{2580}' | '\u{2584}' | '\u{2588}'))
        );
        let octant = with_marker(Marker::Octant).join("");
        assert!(octant.contains('█'), "{octant}");
        assert!(
            !octant
                .chars()
                .any(|c| ('\u{2800}'..='\u{28ff}').contains(&c))
        );
    }

    #[test]
    fn the_panel_shows_that_the_data_source_has_not_answered() {
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Loading, &theme).by("core");
        assert!(rows(&draw(&panel, 30, 5)).join("\n").contains("loading…"));
    }

    #[test]
    fn the_panel_reports_that_it_has_no_data() {
        let theme = Theme::default();
        let empty: Vec<Frame> = vec![];
        let panel = GridPanel::new("cores", PanelData::Frames(&empty), &theme).by("core");
        assert!(rows(&draw(&panel, 30, 5)).join("\n").contains("no data"));
    }

    #[test]
    fn the_panel_shows_the_text_of_an_error_and_the_title() {
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Error("upstream refused"), &theme);
        let out = rows(&draw(&panel, 40, 5)).join("\n");
        assert!(
            out.contains("upstream refused") && out.contains("cores"),
            "{out}"
        );
    }

    #[test]
    fn the_selection_changes_the_colour_of_the_border() {
        let frames = cores_frames(2);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let make = |focused: bool| {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS)
                .focused(focused);
            draw(&panel, 60, 4)
        };
        assert_ne!(make(true)[(0, 0)].fg, make(false)[(0, 0)].fg);
    }

    #[test]
    fn a_zero_area_and_a_small_area_draw_without_a_panic() {
        let frames = cores_frames(3);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        for (w, h) in [
            (0, 0),
            (0, 5),
            (5, 0),
            (1, 1),
            (2, 2),
            (3, 3),
            (4, 3),
            (12, 3),
        ] {
            draw(&panel, w, h);
        }
    }

    #[test]
    fn a_zero_area_draws_nothing() {
        let frames = cores_frames(3);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme).by("core");
        let mut buf = Buffer::empty(Rect::new(0, 0, 20, 5));
        let before = buf.clone();
        panel.render(Rect::new(3, 3, 0, 0), &mut buf);
        assert_eq!(buf, before);
    }

    #[test]
    fn the_panel_draws_inside_its_own_area() {
        let frames = cores_frames(16);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let area = Rect::new(3, 3, 70, 6);
        let mut buf = Buffer::empty(Rect::new(0, 0, 76, 12));
        panel.render(area, &mut buf);
        let empty = Buffer::empty(Rect::new(0, 0, 76, 12));
        for y in 0..12 {
            for x in 0..76 {
                if !area.contains((x, y).into()) {
                    assert_eq!(buf[(x, y)], empty[(x, y)], "The cell {x},{y} changed.");
                }
            }
        }
    }

    #[test]
    fn an_area_that_reaches_past_the_buffer_draws_the_part_that_the_buffer_holds() {
        let frames = cores_frames(4);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 4));
        (&panel).render(Rect::new(0, 0, 200, 40), &mut buf);
        let mut same = Buffer::empty(Rect::new(0, 0, 40, 4));
        panel.render(Rect::new(0, 0, 40, 4), &mut same);
        assert_eq!(
            buf, same,
            "The panel draws what it draws in the intersection."
        );
        assert!(rows(&buf).join("\n").contains("C0"));
    }

    #[test]
    fn a_temperature_of_the_unit_celsius_fills_a_value_of_5_cells() {
        // The heat of core 9 ends at 49, so the text is `49°C`. The text takes
        // 4 of the 5 cells, and it stands at the right of them.
        let frames = cores_frames(10);
        let parts = [GridPart::Value {
            target: "heat",
            options: PanelOptions {
                unit: Some("celsius"),
                ..PanelOptions::default()
            },
            width: None,
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .columns(GridLimit::exact(1))
            .targets(&TARGETS);
        let lines = rows(&draw(&panel, 12, 12));
        assert!(lines[1].starts_with("│ 40°C"), "{lines:?}");
        assert!(lines[10].starts_with("│ 49°C"), "{lines:?}");
        // A temperature of 100 degrees is the longest text that fits.
        let mut frames = cores_frames(1);
        frames[1] = frame_of(&[0], |_| 100.0);
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let lines = rows(&draw(&panel, 12, 3));
        assert!(lines[1].starts_with("│100°C"), "{lines:?}");
    }

    #[test]
    fn a_duration_fills_a_value_of_9_cells() {
        // The heat of core 0 is 40, and the part reads it as 40 seconds. The
        // text `0:00:40` takes 7 of the 9 cells, and it stands at the right.
        let frames = cores_frames(1);
        let parts = [GridPart::Value {
            target: "heat",
            options: PanelOptions {
                unit: Some("duration"),
                ..PanelOptions::default()
            },
            width: None,
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let lines = rows(&draw(&panel, 13, 3));
        assert!(lines[1].starts_with("│  0:00:40 "), "{lines:?}");
    }

    #[test]
    fn a_negative_temperature_of_the_unit_celsius_fits_a_value_of_5_cells() {
        let mut frames = cores_frames(1);
        frames[1] = frame_of(&[0], |_| -4.0);
        let parts = [GridPart::Value {
            target: "heat",
            options: PanelOptions {
                unit: Some("celsius"),
                ..PanelOptions::default()
            },
            width: None,
            flex: None,
            min_width: None,
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let lines = rows(&draw(&panel, 12, 3));
        assert!(lines[1].starts_with("│ -4°C"), "{lines:?}");
    }

    #[test]
    fn a_part_of_the_dashboard_file_gives_the_part_of_the_panel() {
        let blank = Part {
            kind: PartKind::Label,
            text: None,
            target: None,
            min: None,
            max: None,
            unit: None,
            decimals: None,
            scale: None,
            short: None,
            gradient: None,
            unit_color: false,
            bits: None,
            bar: None,
            width: None,
            flex: None,
            min_width: None,
            thresholds: Vec::new(),
        };
        let label = Part {
            text: Some("C{{core}}".into()),
            ..blank.clone()
        };
        assert_eq!(
            GridPart::from_part(&label),
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            }
        );
        let warning = Threshold {
            value: 60.0,
            color: "warning".into(),
        };
        let chart = Part {
            kind: PartKind::Chart,
            target: Some("load".into()),
            min: Some(0.0),
            max: Some(100.0),
            thresholds: vec![warning.clone()],
            ..blank.clone()
        };
        assert_eq!(
            GridPart::from_part(&chart),
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(100.0),
                thresholds: std::slice::from_ref(&warning),
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            }
        );
        let value = Part {
            kind: PartKind::Value,
            target: Some("heat".into()),
            unit: Some("celsius".into()),
            decimals: Some(1),
            width: Some(7),
            thresholds: vec![warning.clone()],
            ..blank
        };
        assert_eq!(
            GridPart::from_part(&value),
            GridPart::Value {
                target: "heat",
                options: PanelOptions {
                    unit: Some("celsius"),
                    decimals: Some(1),
                    thresholds: &[warning],
                    ..PanelOptions::default()
                },
                width: Some(7),
                flex: None,
                min_width: None,
            }
        );
    }

    /// Returns the widths of the runs of chart characters in the first row of
    /// the grid, and the whole row.
    fn chart_widths(parts: &[GridPart<'_>], inner: u16) -> (Vec<usize>, String) {
        // A series of 200 points fills a chart of 100 cells.
        let long = |last: f64| {
            let values = (0..200)
                .map(|i| Some(last - (199 - i) as f64 * 0.01))
                .collect();
            Frame::new(vec![
                Field::time("time", (0..200).map(|i| i * 1000).collect()),
                Field::f64("cpu", values).with_label("core", "0"),
            ])
        };
        let frames = vec![long(8.0), long(40.0)];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(parts)
            .targets(&TARGETS);
        let row = skeleton(&draw(&panel, inner + 2, 3))[1].clone();
        let widths = row
            .split(|c| c != '#')
            .filter(|run| !run.is_empty())
            .map(str::len)
            .collect();
        (widths, row)
    }

    /// Returns a label, two charts, and a value of the unit `percent`. The
    /// charts state the widths and the flexes that the arguments give.
    fn two_charts(
        first: (Option<u16>, Option<u16>),
        second: (Option<u16>, Option<u16>),
    ) -> Vec<GridPart<'static>> {
        let chart = |target, (width, flex)| GridPart::Chart {
            target,
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &[],
            gradient: None,
            width,
            flex,
            min_width: None,
        };
        vec![
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            chart("load", first),
            chart("heat", second),
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ]
    }

    #[test]
    fn two_charts_with_flex_2_and_flex_1_share_the_room_in_the_ratio_2_to_1() {
        // The label takes 2 cells, the value takes 4, and three gaps take 3.
        // The charts share 39 - 9 = 30 cells.
        let parts = two_charts((None, Some(2)), (None, Some(1)));
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![20, 10], "{row}");
        // One cell does not divide. The first chart takes it.
        let (widths, row) = chart_widths(&parts, 40);
        assert_eq!(widths, vec![21, 10], "{row}");
    }

    #[test]
    fn a_chart_that_states_a_width_takes_exactly_that_width() {
        let parts = two_charts((Some(6), None), (None, None));
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![6, 24], "{row}");
        let (widths, row) = chart_widths(&parts, 60);
        assert_eq!(widths, vec![6, 45], "{row}");
    }

    #[test]
    fn a_chart_that_states_no_width_and_no_flex_takes_flex_1() {
        let parts = two_charts((None, None), (None, Some(1)));
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![15, 15], "{row}");
    }

    #[test]
    fn the_widths_of_the_defaults_are_the_text_of_a_label_and_the_unit_of_a_value() {
        let parts = two_charts((None, None), (None, None));
        let (_, row) = chart_widths(&parts, 39);
        // The label `C0` takes 2 cells, and the value takes 4 cells at the end.
        assert!(row.starts_with("│C0 #"), "{row}");
        assert!(row.ends_with("  8%│"), "{row}");
    }

    #[test]
    fn a_flex_chart_takes_at_least_four_cells_whatever_its_weight() {
        // The smallest cell is 2 + 4 + 4 + 4 + 3 gaps = 17 cells.
        let parts = two_charts((None, Some(5)), (None, Some(1)));
        let (widths, row) = chart_widths(&parts, 17);
        assert_eq!(widths, vec![4, 4], "{row}");
        let (widths, row) = chart_widths(&parts, 20);
        assert!(widths.iter().all(|w| *w >= 4), "{row}");
        assert_eq!(widths.iter().sum::<usize>(), 20 - 9, "{row}");
        // One cell less, and the cell drops its charts.
        let (widths, row) = chart_widths(&parts, 16);
        assert!(widths.is_empty(), "{row}");
        assert!(row.contains("C0"), "{row}");
    }

    #[test]
    fn a_label_and_a_value_can_state_a_flex() {
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: Some(6),
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: Some(1),
                min_width: None,
            },
        ];
        let (_, row) = chart_widths(&parts, 20);
        // The label takes 6 cells. The value takes the rest, 13 cells, and it
        // stands at the right of them.
        assert!(row.starts_with("│C0     "), "{row}");
        assert!(row.ends_with("8%│"), "{row}");
        assert_eq!(row.chars().count(), 22);
    }

    #[test]
    fn a_width_wins_over_a_flex_on_the_same_part() {
        let parts = two_charts((Some(8), Some(3)), (None, None));
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![8, 22], "{row}");
    }

    #[test]
    fn a_part_of_the_dashboard_file_gives_its_width_and_its_flex_to_the_part_of_the_panel() {
        use thunderbox_core::Dashboard;
        let text = "title = \"x\"\n[[panel]]\ntitle = \"p\"\nkind = \"grid\"\nby = \"core\"\n\
                    grid = { x = 0, y = 0, w = 12, h = 4 }\n\
                    [[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"q\"\n\
                    [[panel.part]]\nkind = \"label\"\ntext = \"x\"\nwidth = 3\n\
                    [[panel.part]]\nkind = \"label\"\ntext = \"x\"\nflex = 4\n\
                    [[panel.part]]\nkind = \"chart\"\ntarget = \"a\"\nflex = 2\n\
                    [[panel.part]]\nkind = \"chart\"\ntarget = \"a\"\nwidth = 7\n\
                    [[panel.part]]\nkind = \"value\"\ntarget = \"a\"\nflex = 1\n\
                    [[panel.part]]\nkind = \"value\"\ntarget = \"a\"\nwidth = 5\n";
        let dashboard = Dashboard::from_toml(text).unwrap();
        let parts: Vec<(Option<u16>, Option<u16>)> = dashboard.panels[0]
            .parts
            .iter()
            .map(|part| GridPart::from_part(part).sizes())
            .collect();
        assert_eq!(
            parts,
            vec![
                (Some(3), None),
                (None, Some(4)),
                (None, Some(2)),
                (Some(7), None),
                (None, Some(1)),
                (Some(5), None),
            ]
        );
    }

    #[test]
    fn a_label_that_states_a_width_takes_that_width_and_not_the_width_of_its_text() {
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: Some(6),
                flex: None,
                min_width: None,
            },
            two_charts((None, None), (None, None)).remove(1),
        ];
        let (_, row) = chart_widths(&parts, 30);
        assert!(row.starts_with("│C0     #"), "{row}");
        // A label that states a flex shares the room with the chart.
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: Some(1),
                min_width: None,
            },
            two_charts((None, None), (None, None)).remove(1),
        ];
        let (widths, row) = chart_widths(&parts, 21);
        // The label and the chart share 20 cells in equal parts.
        assert_eq!(widths, vec![10], "{row}");
        assert!(row.starts_with("│C0         #"), "{row}");
    }

    #[test]
    fn a_width_of_0_stands_for_one_cell() {
        let parts = two_charts((Some(0), None), (None, None));
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![1, 29], "{row}");
    }

    #[test]
    fn a_number_that_changes_its_count_of_digits_moves_no_part() {
        let place_of = |last: f64| {
            let frames = vec![frame_of(&[0], |_| last), frame_of(&[0], |_| 40.0)];
            let parts = two_charts((None, Some(2)), (None, Some(1)));
            let theme = Theme::default();
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS);
            let row = skeleton(&draw(&panel, 41, 3))[1].clone();
            // The place of the label, of the first chart, and of the second.
            let first = row.find('#').unwrap();
            let after = row[first..].find(' ').unwrap() + first + 1;
            (row.find("C0").unwrap(), first, after)
        };
        assert_eq!(place_of(8.0), place_of(100.0));
        assert_eq!(place_of(8.0), place_of(-4.0));
    }

    /// Returns a label, a chart, and a value of the target `load`. The chart
    /// and the value state the gradient and the limits that the arguments give.
    fn gradient_parts<'g>(
        gradient: Option<&'g thunderbox_core::Gradient>,
        limits: (Option<f64>, Option<f64>),
    ) -> Vec<GridPart<'g>> {
        vec![
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: limits.0,
                max: limits.1,
                thresholds: &[],
                gradient,
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    decimals: Some(0),
                    min: limits.0,
                    max: limits.1,
                    gradient,
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ]
    }

    /// Draws one row of cells. Cell `c` ends at the load `lasts[c]`. The
    /// buffer is 60 cells wide, so every cell has room for its chart.
    fn gradient_buf(lasts: &[f64], parts: &[GridPart<'_>]) -> Buffer {
        let cores: Vec<usize> = (0..lasts.len()).collect();
        let frames = vec![frame_of(&cores, |c| lasts[c])];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(parts)
            .targets(&[Some("load")]);
        draw(&panel, 60, 3)
    }

    /// Returns the colour of the chart of one cell, and the colour of its
    /// value. The cell is the cell `index` of one row.
    fn colours_of(buf: &Buffer, index: usize) -> (Option<Color>, Option<Color>) {
        let row = rows(buf)[1].clone();
        let start = row.find(&format!("C{index}")).unwrap();
        let start = row[..start].chars().count() as u16;
        let end = row
            .find(&format!("C{}", index + 1))
            .map_or(buf.area.width - 1, |at| row[..at].chars().count() as u16);
        let percent = (start..end)
            .find(|x| buf[(*x, 1)].symbol() == "%")
            .expect("The cell must hold a value in percent.");
        // The last digit before the sign `%` holds the colour of the number.
        // The sign is the unit, and it keeps the style of plain text.
        (
            chart_color(buf, 1, start, end),
            Some(buf[(percent - 1, 1)].fg),
        )
    }

    /// Returns the colour of the last character of the chart of one cell. The
    /// cell is the cell `index` of one row.
    fn last_colour_of(buf: &Buffer, index: usize) -> Option<Color> {
        let row = rows(buf)[1].clone();
        let start = row.find(&format!("C{index}")).unwrap();
        let start = row[..start].chars().count() as u16;
        let end = row
            .find(&format!("C{}", index + 1))
            .map_or(buf.area.width - 1, |at| row[..at].chars().count() as u16);
        last_chart_color(buf, 1, start, end)
    }

    #[test]
    fn a_gradient_gives_the_chart_and_the_value_the_colour_at_the_last_number() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        for (last, want) in [
            (10.0, Color::Green),
            (50.0, Color::Yellow),
            (90.0, Color::Red),
        ] {
            let buf = gradient_buf(&[last], &parts);
            assert_eq!(colours_of(&buf, 0), (Some(want), Some(want)), "{last}");
        }
    }

    #[test]
    fn a_gradient_colours_each_cell_by_its_own_number() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let buf = gradient_buf(&[10.0, 90.0], &parts);
        assert_eq!(colours_of(&buf, 0).0, Some(Color::Green));
        assert_eq!(colours_of(&buf, 1).0, Some(Color::Red));
    }

    #[test]
    fn a_gradient_reads_the_colours_and_the_levels_that_it_states() {
        let gradient = thunderbox_core::Gradient {
            colors: vec!["blue".into(), "white".into()],
            levels: vec![20.0],
            blend: false,
        };
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let low = gradient_buf(&[19.0], &parts);
        let high = gradient_buf(&[21.0], &parts);
        assert_eq!(colours_of(&low, 0), (Some(Color::Blue), Some(Color::Blue)));
        // The first character of the chart holds an older number below 20.
        assert_eq!(
            colours_of(&high, 0),
            (Some(Color::Blue), Some(Color::White))
        );
        assert_eq!(last_colour_of(&high, 0), Some(Color::White));
    }

    #[test]
    fn a_blend_gives_the_chart_and_the_value_a_colour_between_two_anchors() {
        let gradient = thunderbox_core::Gradient {
            blend: true,
            ..thunderbox_core::Gradient::default()
        };
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let buf = gradient_buf(&[30.0], &parts);
        let (_, value) = colours_of(&buf, 0);
        let chart = last_colour_of(&buf, 0);
        assert_eq!(chart, value);
        assert!(matches!(chart, Some(Color::Rgb(_, 205, 0))), "{chart:?}");
    }

    #[test]
    fn a_part_with_a_gradient_and_no_limit_reads_the_range_of_the_last_numbers_of_all_cells() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (None, None));
        // The last numbers are 10 and 60. The range is 0 to 60, so 10 is
        // green and 60 is red. A range of 0 to 1 would colour both red.
        let buf = gradient_buf(&[10.0, 60.0], &parts);
        assert_eq!(
            colours_of(&buf, 0),
            (Some(Color::Green), Some(Color::Green))
        );
        assert_eq!(colours_of(&buf, 1), (Some(Color::Red), Some(Color::Red)));
    }

    #[test]
    fn a_limit_of_the_part_wins_over_the_range_of_the_data() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(1000.0)));
        let buf = gradient_buf(&[10.0, 60.0], &parts);
        assert_eq!(
            colours_of(&buf, 1),
            (Some(Color::Green), Some(Color::Green))
        );
    }

    #[test]
    fn each_part_reads_the_range_of_its_own_target() {
        let gradient = thunderbox_core::Gradient::default();
        let frames = cores_frames(2);
        // The load of cell 0 ends at 8 in a range of 0 to 18, so its chart
        // runs from green to yellow. The heat of cell 0 ends at 40 in a range
        // of 0 to 41, so its chart is red. One shared range would colour the
        // load green alone, or it would colour the heat yellow. The test names the two charts in both
        // orders, so a range that belongs to the wrong part fails one order.
        for (first, second, want) in [
            ("load", "heat", [Color::Green, Color::Yellow, Color::Red]),
            ("heat", "load", [Color::Red, Color::Green, Color::Yellow]),
        ] {
            let chart = |target| GridPart::Chart {
                target,
                min: None,
                max: None,
                thresholds: &[],
                gradient: Some(&gradient),
                width: None,
                flex: None,
                min_width: None,
            };
            let parts = [
                GridPart::Label {
                    pattern: "C{{core}}",
                    width: None,
                    flex: None,
                    min_width: None,
                },
                chart(first),
                chart(second),
            ];
            let theme = Theme::default();
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS);
            let buf = draw(&panel, 60, 3);
            let row = rows(&buf)[1].clone();
            let split = row[..row.find("C1").unwrap()].chars().count() as u16;
            let mut colours: Vec<Color> = (1..split)
                .filter(|x| {
                    buf[(*x, 1)]
                        .symbol()
                        .chars()
                        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
                })
                .map(|x| buf[(x, 1)].fg)
                .collect();
            colours.dedup();
            assert_eq!(colours, want, "{first} then {second}");
        }
    }

    #[test]
    fn a_gradient_reads_the_last_number_that_is_not_a_hole() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let mut frames = vec![frame_of(&[0], |_| 90.0)];
        let mut values: Vec<Option<f64>> = (0..23).map(|_| Some(90.0)).collect();
        values.push(None);
        frames[0].fields[1].values = thunderbox_core::Values::F64(values);
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")]);
        let buf = draw(&panel, 60, 3);
        assert_eq!(colours_of(&buf, 0), (Some(Color::Red), Some(Color::Red)));
    }

    #[test]
    fn a_gradient_of_a_chart_wins_over_the_thresholds_that_the_program_gives_it() {
        let gradient = thunderbox_core::Gradient::default();
        let thresholds = load_thresholds();
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(100.0),
                thresholds: &thresholds,
                gradient: Some(&gradient),
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let frames = vec![frame_of(&[0], |_| 90.0)];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")]);
        let buf = draw(&panel, 40, 3);
        assert_eq!(chart_color(&buf, 1, 3, 38), Some(Color::Red));
    }

    #[test]
    fn a_part_with_no_gradient_keeps_the_colour_of_the_series_and_the_text() {
        let parts = gradient_parts(None, (Some(0.0), Some(100.0)));
        let theme = Theme::default();
        let buf = gradient_buf(&[90.0], &parts);
        assert_eq!(
            colours_of(&buf, 0),
            (Some(theme.series_color(0)), theme.text.fg)
        );
    }

    /// Returns a label part that states nothing.
    fn blank_part() -> Part {
        Part {
            kind: PartKind::Label,
            text: None,
            target: None,
            min: None,
            max: None,
            unit: None,
            decimals: None,
            scale: None,
            short: None,
            bits: None,
            bar: None,
            gradient: None,
            unit_color: false,
            width: None,
            flex: None,
            min_width: None,
            thresholds: Vec::new(),
        }
    }

    #[test]
    fn from_part_reads_the_gradient_and_the_limits_of_a_part() {
        let gradient = thunderbox_core::Gradient::default();
        let chart = Part {
            kind: PartKind::Chart,
            target: Some("load".into()),
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(gradient.clone()),
            ..blank_part()
        };
        assert!(matches!(
            GridPart::from_part(&chart),
            GridPart::Chart { gradient: Some(g), .. } if *g == gradient
        ));
        let value = Part {
            kind: PartKind::Value,
            target: Some("load".into()),
            min: Some(40.0),
            max: Some(100.0),
            gradient: Some(gradient.clone()),
            ..blank_part()
        };
        let GridPart::Value { options, .. } = GridPart::from_part(&value) else {
            panic!("A value part must give a value.");
        };
        assert_eq!(options.gradient, Some(&gradient));
        assert_eq!((options.min, options.max), (Some(40.0), Some(100.0)));
    }

    // The tests below hold the rule of ADR 0117 in docs/contributor/adr. Each
    // character of a small chart takes the colour of its own value.

    /// Returns a frame that holds one series of 24 points. Point `i` holds the
    /// number `i * step`, so the series rises.
    fn rise_frame(step: f64) -> Frame {
        let values = (0..24).map(|i| Some(f64::from(i) * step)).collect();
        Frame::new(vec![
            Field::time("time", (0..24).map(|i| i * 1000).collect()),
            Field::f64("cpu", values).with_label("core", "0"),
        ])
    }

    /// Returns true for a character that a small chart draws: a braille
    /// character, a block element, or the light shade.
    fn is_chart_char(symbol: &str) -> bool {
        symbol.chars().any(|c| {
            ('\u{2801}'..='\u{28ff}').contains(&c) || ('\u{2580}'..='\u{259f}').contains(&c)
        })
    }

    /// Draws one cell of the parts over a series. The function returns the colour
    /// of each character of the chart from the left, and it folds a repeat into
    /// one colour. The second item holds the colour of the character `%` of the
    /// value.
    fn chart_colours(
        frame: Frame,
        parts: &[GridPart<'_>],
        marker: Marker,
    ) -> (Vec<Color>, Option<Color>) {
        let frames = vec![frame];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(parts)
            .targets(&[Some("load")])
            .marker(marker);
        let buf = draw(&panel, 60, 3);
        let mut colours: Vec<Color> = (1..59)
            .filter(|x| is_chart_char(buf[(*x, 1)].symbol()))
            .map(|x| buf[(x, 1)].fg)
            .collect();
        colours.dedup();
        let number = (1..59)
            .find(|x| buf[(*x, 1)].symbol() == "%")
            .map(|x| buf[(x - 1, 1)].fg);
        (colours, number)
    }

    #[test]
    fn a_small_chart_with_a_gradient_shows_three_colours_for_a_rise() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let (colours, _) = chart_colours(rise_frame(4.0), &parts, Marker::Braille);
        assert_eq!(colours, vec![Color::Green, Color::Yellow, Color::Red]);
    }

    #[test]
    fn a_small_chart_with_a_blend_shows_a_mix_between_the_ends() {
        let gradient = thunderbox_core::Gradient {
            blend: true,
            ..thunderbox_core::Gradient::default()
        };
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let (colours, _) = chart_colours(rise_frame(4.0), &parts, Marker::Braille);
        assert!(colours.len() > 3, "{colours:?}");
        assert_eq!(colours.first(), Some(&Color::Rgb(0, 205, 0)));
        assert_eq!(colours.last(), Some(&Color::Rgb(205, 0, 0)));
    }

    #[test]
    fn a_small_chart_with_two_thresholds_shows_the_series_colour_and_then_each_threshold() {
        let theme = Theme::default();
        let thresholds = load_thresholds();
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(120.0),
                thresholds: &thresholds,
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let (colours, _) = chart_colours(rise_frame(5.0), &parts, Marker::Braille);
        assert_eq!(
            colours,
            vec![theme.series_color(0), theme.warning, theme.critical]
        );
    }

    #[test]
    fn a_small_chart_with_no_gradient_and_no_threshold_shows_one_colour() {
        let theme = Theme::default();
        let parts = gradient_parts(None, (Some(0.0), Some(100.0)));
        let (colours, number) = chart_colours(rise_frame(4.0), &parts, Marker::Braille);
        assert_eq!(colours, vec![theme.series_color(0)]);
        assert_eq!(number, theme.text.fg);
    }

    #[test]
    fn the_number_keeps_the_colour_of_the_newest_number_while_the_chart_shows_another_colour() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let (colours, number) = chart_colours(rise_frame(4.0), &parts, Marker::Braille);
        assert_eq!(colours.first(), Some(&Color::Green));
        assert_eq!(number, Some(Color::Red));
    }

    #[test]
    fn each_marker_colours_each_character_by_its_own_value() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        for marker in [
            Marker::Braille,
            Marker::Octant,
            Marker::HalfBlock,
            Marker::Block,
        ] {
            let (colours, _) = chart_colours(rise_frame(4.0), &parts, marker);
            assert_eq!(
                colours,
                vec![Color::Green, Color::Yellow, Color::Red],
                "The marker {marker:?}."
            );
        }
    }

    /// Returns the colour that the default gradient gives to a number on the
    /// axis from 0 to 100.
    fn default_colour(value: f64) -> Color {
        match value {
            v if v < 100.0 / 3.0 => Color::Green,
            v if v < 200.0 / 3.0 => Color::Yellow,
            _ => Color::Red,
        }
    }

    #[test]
    fn a_bar_takes_the_colour_of_its_own_value() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let frames = vec![rise_frame(4.0)];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")])
            .marker(Marker::Block);
        let buf = draw(&panel, 60, 3);
        let bars: Vec<Color> = (1..59)
            .filter(|x| is_chart_char(buf[(*x, 1)].symbol()))
            .map(|x| buf[(x, 1)].fg)
            .collect();
        // The chart shows the newest points, one bar for each point.
        let first = 24 - bars.len();
        assert!(bars.len() > 8, "{}", bars.len());
        for (i, colour) in bars.iter().enumerate() {
            let value = (first + i) as f64 * 4.0;
            assert_eq!(
                *colour,
                default_colour(value),
                "The bar {i}, value {value}."
            );
        }
        assert_eq!(bars.first(), Some(&Color::Green));
        assert_eq!(bars.last(), Some(&Color::Red));
    }

    #[test]
    fn a_hole_keeps_its_own_colour_and_changes_the_colour_of_no_other_cell() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = gradient_parts(Some(&gradient), (Some(0.0), Some(100.0)));
        let theme = Theme::default();
        let mut values: Vec<Option<f64>> = (0..24).map(|i| Some(f64::from(i) * 4.0)).collect();
        for hole in &mut values[8..16] {
            *hole = None;
        }
        let mut frame = rise_frame(4.0);
        frame.fields[1].values = thunderbox_core::Values::F64(values);
        let frames = vec![frame];
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")])
            .marker(Marker::Block);
        let buf = draw(&panel, 60, 3);
        let bars: Vec<Color> = (1..59)
            .filter(|x| is_chart_char(buf[(*x, 1)].symbol()))
            .map(|x| buf[(x, 1)].fg)
            .collect();
        let first = 24 - bars.len();
        assert!(bars.len() > 12, "{}", bars.len());
        for (i, colour) in bars.iter().enumerate() {
            let at = first + i;
            if (8..16).contains(&at) {
                assert_eq!(
                    *colour,
                    theme.muted.fg.unwrap_or(Color::Reset),
                    "A hole draws the light shade in the muted colour. Bar {i}."
                );
            } else {
                assert_eq!(*colour, default_colour(at as f64 * 4.0), "Bar {i}.");
            }
        }
    }

    /// Returns a label, two charts, and a value of the unit `percent`. Each
    /// chart states the flex and the smallest width that the arguments give.
    fn charts_with_minimums(
        first: (Option<u16>, Option<u16>),
        second: (Option<u16>, Option<u16>),
    ) -> Vec<GridPart<'static>> {
        let chart = |target, (flex, min_width)| GridPart::Chart {
            target,
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &[],
            gradient: None,
            width: None,
            flex,
            min_width,
        };
        let mut parts = two_charts((None, None), (None, None));
        parts[1] = chart("load", first);
        parts[2] = chart("heat", second);
        parts
    }

    #[test]
    fn a_chart_with_the_smallest_width_0_leaves_its_room_to_the_other_chart_as_the_cell_narrows() {
        // The label takes 2 cells and the value takes 4. The first chart has
        // flex 3 and the smallest width 4. The second chart has flex 1 and the
        // smallest width 0.
        let parts = charts_with_minimums((Some(3), Some(4)), (Some(1), Some(0)));
        let expected: [(u16, &[usize]); 11] = [
            // Three gaps and 6 cells leave 40 cells, shared 30 and 10.
            (49, &[30, 10]),
            (29, &[15, 5]),
            (21, &[9, 3]),
            (17, &[6, 2]),
            // The cell narrows. The second chart shrinks to one cell.
            (16, &[6, 1]),
            (15, &[5, 1]),
            // The first chart takes its smallest width, and the second chart
            // takes the one cell that remains.
            (14, &[4, 1]),
            // The room holds no gap for the second chart, so it leaves, and
            // the gap leaves with it. The first chart takes the room.
            (13, &[5]),
            (12, &[4]),
            // The room holds no chart at the smallest width, so the cell drops
            // its charts.
            (11, &[]),
            (7, &[]),
        ];
        for (inner, widths) in expected {
            let (seen, row) = chart_widths(&parts, inner);
            assert_eq!(seen, widths, "{inner} {row}");
            assert!(row.contains("C0"), "{inner} {row}");
            assert!(row.contains("8%"), "{inner} {row}");
        }
    }

    #[test]
    fn a_part_of_the_width_0_draws_nothing_and_takes_no_gap() {
        let with = charts_with_minimums((Some(3), Some(4)), (Some(1), Some(0)));
        let mut without = with.clone();
        without.remove(2);
        let frames = vec![
            frame_of(&[0], |c| 10.0 * c as f64 + 8.0),
            frame_of(&[0], |c| 40.0 + c as f64),
        ];
        let theme = Theme::default();
        for inner in [12_u16, 13] {
            let a = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&with)
                .targets(&TARGETS);
            let b = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&without)
                .targets(&TARGETS);
            assert_eq!(
                rows(&draw(&a, inner + 2, 3)),
                rows(&draw(&b, inner + 2, 3)),
                "{inner}"
            );
        }
    }

    #[test]
    fn a_part_that_states_no_smallest_width_takes_the_smallest_width_4() {
        for flexes in [
            ((None, None), (None, None)),
            ((Some(5), None), (Some(1), None)),
            ((Some(1), None), (Some(2), None)),
        ] {
            let plain = charts_with_minimums(flexes.0, flexes.1);
            let four = charts_with_minimums((flexes.0.0, Some(4)), (flexes.1.0, Some(4)));
            for inner in 10..70_u16 {
                let (plain_widths, plain_row) = chart_widths(&plain, inner);
                let (four_widths, four_row) = chart_widths(&four, inner);
                assert_eq!(plain_widths, four_widths, "{inner} {plain_row}");
                assert_eq!(plain_row, four_row, "{inner}");
            }
        }
    }

    #[test]
    fn a_chart_that_states_a_smallest_width_above_4_keeps_that_width() {
        let parts = charts_with_minimums((Some(1), Some(10)), (Some(9), None));
        // The smallest cell is 2 + 10 + 4 + 4 + 3 gaps = 23 cells.
        let (widths, row) = chart_widths(&parts, 23);
        assert_eq!(widths, vec![10, 4], "{row}");
        // The shares of 1 to 9 give 3 cells and 27 cells. The first chart
        // takes 10, and the second chart takes the rest.
        let (widths, row) = chart_widths(&parts, 39);
        assert_eq!(widths, vec![10, 20], "{row}");
        let (widths, row) = chart_widths(&parts, 22);
        assert!(widths.is_empty(), "{row}");
    }

    #[test]
    fn a_width_wins_over_a_smallest_width_on_the_same_part() {
        let fixed = |min_width| GridPart::Chart {
            target: "load",
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &[],
            gradient: None,
            width: Some(6),
            flex: None,
            min_width,
        };
        let (widths, row) = chart_widths(&[fixed(Some(0))], 20);
        assert_eq!(widths, vec![6], "{row}");
        assert_eq!(chart_widths(&[fixed(None)], 20), (widths, row));
    }

    #[test]
    fn a_part_with_the_smallest_width_0_adds_nothing_to_the_smallest_cell() {
        let flex = |smallest, chart| Slot::flex(1, smallest, chart);
        let slots = [
            Slot::fixed(2, false),
            flex(4, true),
            flex(0, true),
            Slot::fixed(4, false),
        ];
        // The cell needs 2 + 4 + 4 cells, and two gaps.
        assert_eq!(needed_width(&slots, true), 12);
        let slots = [
            Slot::fixed(2, false),
            flex(4, true),
            flex(4, true),
            Slot::fixed(4, false),
        ];
        assert_eq!(needed_width(&slots, true), 17);
        // A cell that drops its charts needs the label and the value alone.
        assert_eq!(needed_width(&slots, false), 2 + 4 + 1);
    }

    #[test]
    fn the_smallest_cell_lets_the_grid_show_every_cell_on_a_narrower_panel() {
        let frames = cores_frames(2);
        let theme = Theme::default();
        let draw_row = |parts: &[GridPart<'_>]| {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(parts)
                .targets(&TARGETS);
            // The panel has one row, so the cells stand side by side. Two
            // cells and the gap between them need 26 cells with the smallest
            // width 0, and 36 cells with the smallest width 4.
            rows(&draw(&panel, 30, 3))[1].clone()
        };
        let narrow = charts_with_minimums((Some(3), Some(4)), (Some(1), Some(0)));
        let row = draw_row(&narrow);
        assert!(row.contains("C0") && row.contains("C1"), "{row}");
        let wide = charts_with_minimums((Some(3), None), (Some(1), None));
        let row = draw_row(&wide);
        assert!(row.contains("C0") && !row.contains("C1"), "{row}");
    }

    #[test]
    fn a_label_and_a_value_with_a_flex_and_the_smallest_width_0_leave_the_cell_first() {
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: Some(1),
                min_width: Some(0),
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        // The value needs 4 cells, so the label can take no cell at 4 cells.
        let (_, row) = chart_widths(&parts, 4);
        assert!(!row.contains("C0") && row.contains("8%"), "{row}");
        let (_, row) = chart_widths(&parts, 10);
        assert!(row.starts_with("│C0") && row.ends_with("8%│"), "{row}");
    }

    #[test]
    fn from_part_reads_the_smallest_width_of_a_part() {
        let chart = Part {
            kind: PartKind::Chart,
            target: Some("heat".into()),
            flex: Some(1),
            min_width: Some(0),
            ..blank_part()
        };
        assert!(matches!(
            GridPart::from_part(&chart),
            GridPart::Chart {
                flex: Some(1),
                min_width: Some(0),
                ..
            }
        ));
        let label = Part {
            kind: PartKind::Label,
            text: Some("x".into()),
            flex: Some(2),
            min_width: Some(3),
            ..blank_part()
        };
        assert!(matches!(
            GridPart::from_part(&label),
            GridPart::Label {
                min_width: Some(3),
                ..
            }
        ));
    }

    /// The fields of a bar part that a test states. A field that a test leaves
    /// out takes its default.
    #[derive(Default)]
    struct BarSpec<'g> {
        height: BarHeight,
        min: Option<f64>,
        max: Option<f64>,
        thresholds: &'g [Threshold],
        gradient: Option<&'g thunderbox_core::Gradient>,
        width: Option<u16>,
        flex: Option<u16>,
        min_width: Option<u16>,
    }

    impl<'g> BarSpec<'g> {
        /// Returns the bar part of the target `load` that the spec states.
        fn part(self) -> GridPart<'g> {
            GridPart::Bar {
                target: "load",
                min: self.min,
                max: self.max,
                height: self.height,
                thresholds: self.thresholds,
                gradient: self.gradient,
                width: self.width,
                flex: self.flex,
                min_width: self.min_width,
            }
        }
    }

    /// Draws the cells of the frames with the parts, in a buffer of `w` cells
    /// and 3 rows. The first row of cells stands in the row 1 of the buffer.
    fn bar_buf(frames: &[Frame], parts: &[GridPart<'_>], w: u16) -> Buffer {
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(frames), &theme)
            .by("core")
            .parts(parts)
            .targets(&[Some("load")]);
        draw(&panel, w, 3)
    }

    /// Returns the text of row 1 between the borders, with its cell colours.
    fn bar_cells(buf: &Buffer) -> Vec<(String, Color)> {
        (1..buf.area.width - 1)
            .map(|x| (buf[(x, 1)].symbol().to_string(), buf[(x, 1)].fg))
            .collect()
    }

    /// Returns the text of row 1 between the borders.
    fn bar_text_of(buf: &Buffer) -> String {
        bar_cells(buf).into_iter().map(|(s, _)| s).collect()
    }

    /// Returns one frame with one series, of the core 0, that ends at `last`.
    fn one_load(last: f64) -> Vec<Frame> {
        vec![frame_of(&[0], |_| last)]
    }

    #[test]
    fn a_bar_part_draws_the_bar_of_the_newest_number_in_each_of_the_four_forms() {
        for height in [
            BarHeight::Full,
            BarHeight::Half,
            BarHeight::Third,
            BarHeight::Line,
        ] {
            // The cell is 20 cells wide, and the bar takes all of them.
            let parts = [BarSpec {
                height,
                min: Some(0.0),
                max: Some(100.0),
                ..BarSpec::default()
            }
            .part()];
            let buf = bar_buf(&one_load(60.0), &parts, 22);
            let (filled, track) = bar_and_track(0.6, 20, height);
            assert_eq!(bar_text_of(&buf), format!("{filled}{track}"), "{height:?}");
            assert!(!filled.is_empty() && !track.is_empty(), "{height:?}");
        }
    }

    #[test]
    fn a_bar_part_draws_the_newest_number_that_is_not_a_hole() {
        let mut values: Vec<Option<f64>> = (0..24).map(|i| Some(f64::from(i))).collect();
        values[23] = None;
        values[22] = Some(50.0);
        let frames = vec![Frame::new(vec![
            Field::time("time", (0..24).map(|i| i * 1000).collect()),
            Field::f64("cpu", values).with_label("core", "0"),
        ])];
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            ..BarSpec::default()
        }
        .part()];
        let buf = bar_buf(&frames, &parts, 22);
        let (filled, track) = bar_and_track(0.5, 20, BarHeight::Full);
        assert_eq!(bar_text_of(&buf), format!("{filled}{track}"));
    }

    #[test]
    fn a_bar_part_draws_its_track_in_the_muted_style_after_the_bar() {
        let theme = Theme::default();
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            ..BarSpec::default()
        }
        .part()];
        let cells = bar_cells(&bar_buf(&one_load(50.0), &parts, 22));
        assert_eq!(cells.len(), 20);
        let (filled, _) = bar_and_track(0.5, 20, BarHeight::Full);
        let bar = filled.chars().count();
        assert_eq!(bar, 10);
        for (index, (symbol, colour)) in cells.iter().enumerate() {
            if index < bar {
                assert_eq!(symbol, "█", "{index}");
            } else {
                assert_eq!(symbol, "░", "{index}");
                assert_eq!(Some(*colour), theme.muted.fg, "{index}");
            }
        }
    }

    #[test]
    fn a_bar_part_for_a_number_at_the_empty_end_draws_the_track_alone() {
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            ..BarSpec::default()
        }
        .part()];
        let text = bar_text_of(&bar_buf(&one_load(0.0), &parts, 22));
        assert_eq!(text, "░".repeat(20));
    }

    #[test]
    fn a_bar_part_for_a_missing_number_draws_the_track_alone() {
        let theme = Theme::default();
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            ..BarSpec::default()
        }
        .part()];
        let holes = vec![Frame::new(vec![
            Field::time("time", vec![0, 1000]),
            Field::f64("cpu", vec![None, None]).with_label("core", "0"),
        ])];
        let cells = bar_cells(&bar_buf(&holes, &parts, 22));
        assert_eq!(cells.len(), 20);
        assert!(
            cells
                .iter()
                .all(|(s, colour)| s == "░" && Some(*colour) == theme.muted.fg),
            "{cells:?}"
        );
    }

    #[test]
    fn a_bar_part_for_a_cell_that_its_target_does_not_hold_draws_the_track_alone() {
        // The second bar reads the target `heat`, and the frames hold the target
        // `load` alone. The first bar names the cell, so the cell exists.
        let parts = [
            BarSpec {
                min: Some(0.0),
                max: Some(100.0),
                ..BarSpec::default()
            }
            .part(),
            GridPart::Bar {
                target: "heat",
                min: Some(0.0),
                max: Some(100.0),
                height: BarHeight::Full,
                thresholds: &[],
                gradient: None,
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        let text = bar_text_of(&bar_buf(&one_load(60.0), &parts, 42));
        let (filled, track) = bar_and_track(0.6, 20, BarHeight::Full);
        assert_eq!(text, format!("{filled}{track} {}", "░".repeat(19)));
    }

    #[test]
    fn a_bar_part_takes_the_colour_of_a_gradient_at_the_newest_number() {
        let gradient = thunderbox_core::Gradient::default();
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(&gradient),
            ..BarSpec::default()
        }
        .part()];
        for (last, colour) in [(5.0, Color::Green), (100.0, Color::Red)] {
            let cells = bar_cells(&bar_buf(&one_load(last), &parts, 22));
            assert_eq!(cells[0].1, colour, "{last}");
        }
    }

    #[test]
    fn a_bar_part_takes_the_colour_of_the_threshold_that_the_newest_number_reaches() {
        let theme = Theme::default();
        let thresholds = load_thresholds();
        let parts = [BarSpec {
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &thresholds,
            ..BarSpec::default()
        }
        .part()];
        let reached = |last: f64| bar_cells(&bar_buf(&one_load(last), &parts, 22))[0].1;
        assert_eq!(Some(reached(90.0)), theme.threshold_color("critical"));
        assert_eq!(Some(reached(70.0)), theme.threshold_color("warning"));
        assert_eq!(reached(30.0), theme.series_color(0));
    }

    #[test]
    fn a_bar_part_with_no_gradient_and_no_threshold_takes_the_series_colour_of_its_place() {
        let theme = Theme::default();
        let parts = [
            BarSpec {
                min: Some(0.0),
                max: Some(100.0),
                ..BarSpec::default()
            }
            .part(),
            BarSpec {
                min: Some(0.0),
                max: Some(100.0),
                ..BarSpec::default()
            }
            .part(),
        ];
        let cells = bar_cells(&bar_buf(&one_load(100.0), &parts, 42));
        assert_eq!(cells[0].1, theme.series_color(0));
        assert_eq!(cells[21].1, theme.series_color(1));
    }

    #[test]
    fn a_bar_part_reads_the_ends_that_it_states() {
        let half_of = |min: f64, max: f64| {
            let parts = [BarSpec {
                min: Some(min),
                max: Some(max),
                ..BarSpec::default()
            }
            .part()];
            bar_text_of(&bar_buf(&one_load(100.0), &parts, 22))
        };
        let want = |ratio: f64| {
            let (filled, track) = bar_and_track(ratio, 20, BarHeight::Full);
            format!("{filled}{track}")
        };
        assert_eq!(half_of(0.0, 200.0), want(0.5));
        assert_eq!(half_of(50.0, 150.0), want(0.5));
        assert_eq!(half_of(0.0, 400.0), want(0.25));
        // A number above the full end draws a full bar.
        assert_eq!(half_of(0.0, 50.0), "█".repeat(20));
    }

    #[test]
    fn a_bar_part_with_no_limit_reads_the_range_of_the_newest_numbers_of_all_the_cells() {
        // The range of 10 and 50 starts at 0, so 50 fills the bar and 10 fills
        // a fifth of it. Each cell is 9 cells wide inside 22 cells.
        let cores = [0, 1];
        let frames = vec![frame_of(&cores, |c| [10.0, 50.0][c])];
        let parts = [BarSpec::default().part()];
        let buf = bar_buf(&frames, &parts, 22);
        let (filled, track) = bar_and_track(0.2, 9, BarHeight::Full);
        let (full, _) = bar_and_track(1.0, 9, BarHeight::Full);
        assert_eq!(bar_text_of(&buf), format!("{filled}{track}  {full}"));
    }

    #[test]
    fn a_bar_part_states_its_width_by_flex() {
        // Free room: 41 cells less the gap of 1 cell.
        let parts = [
            BarSpec {
                flex: Some(1),
                ..BarSpec::default()
            }
            .part(),
            BarSpec {
                flex: Some(3),
                ..BarSpec::default()
            }
            .part(),
        ];
        let (widths, row) = bar_widths(&parts, 41);
        assert_eq!(widths, vec![10, 30], "{row}");
    }

    #[test]
    fn a_bar_part_with_no_width_and_no_flex_takes_flex_1() {
        let parts = [BarSpec::default().part(), BarSpec::default().part()];
        let (widths, row) = bar_widths(&parts, 41);
        assert_eq!(widths, vec![20, 20], "{row}");
    }

    #[test]
    fn a_bar_part_that_states_a_width_takes_exactly_that_width() {
        let parts = [
            BarSpec {
                width: Some(7),
                ..BarSpec::default()
            }
            .part(),
            BarSpec::default().part(),
        ];
        let (widths, row) = bar_widths(&parts, 41);
        assert_eq!(widths, vec![7, 33], "{row}");
    }

    #[test]
    fn a_bar_part_takes_at_least_four_cells_unless_it_states_a_smaller_width() {
        let heavy = BarSpec {
            flex: Some(100),
            ..BarSpec::default()
        };
        let parts = [
            BarSpec {
                flex: Some(1),
                ..BarSpec::default()
            }
            .part(),
            heavy.part(),
        ];
        let (widths, row) = bar_widths(&parts, 40);
        assert_eq!(widths, vec![4, 35], "{row}");
        let parts = [
            BarSpec {
                flex: Some(1),
                min_width: Some(0),
                ..BarSpec::default()
            }
            .part(),
            BarSpec {
                flex: Some(100),
                ..BarSpec::default()
            }
            .part(),
        ];
        let (widths, row) = bar_widths(&parts, 40);
        // The share of the bar is 39 / 101 of a cell, and it takes one cell.
        // A bar that is under 3 cells wide leaves, so the other bar takes the
        // whole cell. ADR 0146 in docs/contributor/adr states the rule.
        assert_eq!(widths, vec![40], "{row}");
        let parts = [
            BarSpec {
                flex: Some(1),
                min_width: Some(1),
                ..BarSpec::default()
            }
            .part(),
            BarSpec {
                flex: Some(100),
                ..BarSpec::default()
            }
            .part(),
        ];
        let (widths, row) = bar_widths(&parts, 40);
        // A stated smallest width of 1 or more keeps the rule of before.
        assert_eq!(widths, vec![1, 38], "{row}");
        let parts = [
            BarSpec {
                flex: Some(1),
                min_width: Some(7),
                ..BarSpec::default()
            }
            .part(),
            BarSpec {
                flex: Some(100),
                ..BarSpec::default()
            }
            .part(),
        ];
        let (widths, row) = bar_widths(&parts, 40);
        assert_eq!(widths, vec![7, 32], "{row}");
    }

    /// Returns a label of 2 cells, a bar that states the smallest width 0, and
    /// a value of 4 cells.
    fn label_bar_and_value(min_width: Option<u16>) -> [GridPart<'static>; 3] {
        [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            BarSpec {
                min_width,
                ..BarSpec::default()
            }
            .part(),
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ]
    }

    /// Draws a cell that holds a label of 2 cells, a bar of `bar` cells, and a
    /// value of 4 cells. The function returns the widths of the bars, and the
    /// row.
    fn bar_of_width(bar: u16, min_width: Option<u16>) -> (Vec<usize>, String) {
        // The three parts need 2 + 4 cells and two gaps. The bar takes the
        // cells that remain.
        let parts = label_bar_and_value(min_width);
        bar_widths(&parts, 2 + 4 + 2 + bar)
    }

    #[test]
    fn a_bar_with_the_smallest_width_0_draws_at_a_width_of_3_cells() {
        let (widths, row) = bar_of_width(3, Some(0));
        assert_eq!(widths, vec![3], "{row}");
        assert!(row.starts_with("│C0 ### "), "{row}");
        let (widths, row) = bar_of_width(7, Some(0));
        assert_eq!(widths, vec![7], "{row}");
    }

    #[test]
    fn a_bar_with_the_smallest_width_0_leaves_the_cell_at_a_width_of_2_cells() {
        let (widths, row) = bar_of_width(2, Some(0));
        assert!(widths.is_empty(), "{row}");
        assert!(row.contains("C0") && row.contains(" 0%"), "{row}");
    }

    #[test]
    fn a_bar_with_the_smallest_width_0_leaves_the_cell_at_a_width_of_1_cell() {
        let (widths, row) = bar_of_width(1, Some(0));
        assert!(widths.is_empty(), "{row}");
        assert!(row.contains("C0") && row.contains(" 0%"), "{row}");
    }

    #[test]
    fn a_bar_with_the_smallest_width_0_draws_nothing_at_a_width_of_0_cells() {
        let (widths, row) = bar_of_width(0, Some(0));
        assert!(widths.is_empty(), "{row}");
        assert!(row.contains("C0") && row.contains(" 0%"), "{row}");
    }

    #[test]
    fn a_bar_that_leaves_the_cell_takes_its_gap_with_it() {
        // The label takes 2 cells, and the value takes 4 cells. One gap
        // separates the two, so the value starts at the fourth cell after the
        // border. The text of the value stands at the right end of its 4
        // cells.
        for bar in [2, 1] {
            let parts = label_bar_and_value(Some(0));
            let buf = bar_buf(&one_load(60.0), &parts, 2 + 4 + 2 + bar + 2);
            let row = bar_text_of(&buf);
            assert!(row.starts_with("C0  60%"), "{bar}: {row:?}");
        }
    }

    #[test]
    fn the_other_bars_take_the_room_of_a_bar_that_leaves() {
        let first = |flex| {
            BarSpec {
                flex: Some(flex),
                min_width: Some(0),
                ..BarSpec::default()
            }
            .part()
        };
        let second = BarSpec {
            flex: Some(30),
            ..BarSpec::default()
        }
        .part();
        // The share of the first bar is 39 / 31 = 1.26 cells. It takes 2
        // cells, because the first part takes the cell that does not divide.
        // The bar leaves, and the second bar takes the cell with no gap.
        let (widths, row) = bar_widths(&[first(1), second], 40);
        assert_eq!(widths, vec![40], "{row}");
        let second = BarSpec {
            flex: Some(12),
            ..BarSpec::default()
        }
        .part();
        // The share of the first bar is 39 / 13 = 3 cells. The bar stays.
        let (widths, row) = bar_widths(&[first(1), second], 40);
        assert_eq!(widths, vec![3, 36], "{row}");
    }

    #[test]
    fn a_bar_with_a_stated_smallest_width_of_1_or_more_keeps_its_cells() {
        for min in [1, 2] {
            let (widths, row) = bar_of_width(min, Some(min));
            assert_eq!(widths, vec![usize::from(min)], "{row}");
        }
    }

    #[test]
    fn a_bar_that_states_no_smallest_width_still_takes_4_cells() {
        // A bar of 3 cells does not fit. The cell drops its bars as before.
        let (widths, row) = bar_of_width(3, None);
        assert!(widths.is_empty(), "{row}");
        let (widths, row) = bar_of_width(4, None);
        assert_eq!(widths, vec![4], "{row}");
    }

    #[test]
    fn a_bar_with_the_smallest_width_0_leaves_one_by_one_from_the_narrowest() {
        // Two bars of the same flex share 39 cells, and each takes 19. Two more
        // gaps in the cell remove cells until each bar has 2 cells. One bar
        // leaves, and the other bar then takes the room of both.
        let bar = || {
            BarSpec {
                flex: Some(1),
                min_width: Some(0),
                ..BarSpec::default()
            }
            .part()
        };
        // 5 cells hold two bars of 2 cells and one gap.
        let (widths, row) = bar_widths(&[bar(), bar()], 5);
        // The bar at the right leaves first. The bar at the left takes 5.
        assert_eq!(widths, vec![5], "{row}");
        // 7 cells hold two bars of 3 cells and one gap.
        let (widths, row) = bar_widths(&[bar(), bar()], 7);
        assert_eq!(widths, vec![3, 3], "{row}");
    }

    #[test]
    fn of_two_thin_bars_of_one_width_the_bar_at_the_right_leaves() {
        // The first bar reads the series `load`, which holds a number. The
        // second bar reads the target `heat`, which no frame holds, so it
        // draws a track alone. 5 cells hold two bars of 2 cells and one gap.
        let thin = |target| GridPart::Bar {
            target,
            min: Some(0.0),
            max: Some(100.0),
            height: BarHeight::Full,
            thresholds: &[],
            gradient: None,
            width: None,
            flex: Some(1),
            min_width: Some(0),
        };
        let parts = [thin("load"), thin("heat")];
        let theme = Theme::default();
        let frames = one_load(100.0);
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")]);
        let row = bar_text_of(&draw(&panel, 7, 3));
        assert_eq!(row.trim_end(), "█████", "{row:?}");
    }

    #[test]
    fn of_two_thin_bars_of_two_widths_the_narrower_bar_leaves_first() {
        // The first bar reads the series `load`, and it draws a bar. The second
        // bar reads the target `heat`, and it draws a track alone. 3 cells
        // and one gap hold the shares 1 and 2. Both are under 3 cells. The
        // first bar is the narrower, and it leaves. The second bar then takes
        // the 4 cells.
        let thin = |target, flex| GridPart::Bar {
            target,
            min: Some(0.0),
            max: Some(100.0),
            height: BarHeight::Full,
            thresholds: &[],
            gradient: None,
            width: None,
            flex: Some(flex),
            min_width: Some(0),
        };
        let parts = [thin("load", 1), thin("heat", 2)];
        let theme = Theme::default();
        let frames = one_load(100.0);
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&[Some("load")]);
        let row = bar_text_of(&draw(&panel, 6, 3));
        assert_eq!(row, "░░░░", "{row:?}");
    }

    #[test]
    fn a_bar_that_states_a_width_keeps_it_even_when_it_also_states_the_smallest_width_0() {
        // A width wins over a smallest width, as the comment of `Texts::new`
        // states. The bar therefore stays at 2 cells.
        let parts = [BarSpec {
            width: Some(2),
            min_width: Some(0),
            ..BarSpec::default()
        }
        .part()];
        let (widths, row) = bar_widths(&parts, 10);
        assert_eq!(widths, vec![2], "{row}");
    }

    /// Returns the widths of the runs of track characters in the first row of
    /// cells, and the whole row. The newest number of each cell is the empty
    /// end of its bar, so a bar draws its track alone.
    fn bar_widths(parts: &[GridPart<'_>], inner: u16) -> (Vec<usize>, String) {
        let parts: Vec<GridPart<'_>> = parts
            .iter()
            .map(|part| match *part {
                GridPart::Bar {
                    target,
                    height,
                    thresholds,
                    gradient,
                    width,
                    flex,
                    min_width,
                    ..
                } => GridPart::Bar {
                    target,
                    min: Some(0.0),
                    max: Some(100.0),
                    height,
                    thresholds,
                    gradient,
                    width,
                    flex,
                    min_width,
                },
                other => other,
            })
            .collect();
        let row = skeleton(&bar_buf(&one_load(0.0), &parts, inner + 2))[1].clone();
        let widths = row
            .split(|c| c != '#')
            .filter(|run| !run.is_empty())
            .map(str::len)
            .collect();
        (widths, row)
    }

    #[test]
    fn a_narrow_cell_drops_its_bars_and_keeps_the_labels_and_the_values() {
        let parts = [
            GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            },
            BarSpec {
                min: Some(0.0),
                max: Some(100.0),
                ..BarSpec::default()
            }
            .part(),
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: None,
                flex: None,
                min_width: None,
            },
        ];
        // The cell needs 2 + 4 + 4 + 2 gaps = 12 cells with its bar.
        let with = bar_text_of(&bar_buf(&one_load(60.0), &parts, 14));
        assert!(
            with.contains('█') && with.contains("C0") && with.contains("60%"),
            "{with}"
        );
        let without = bar_text_of(&bar_buf(&one_load(60.0), &parts, 13));
        assert!(
            !without.contains('█') && !without.contains('░'),
            "{without}"
        );
        assert!(
            without.contains("C0") && without.contains("60%"),
            "{without}"
        );
    }

    #[test]
    fn from_part_reads_each_field_of_a_bar_part() {
        let gradient = thunderbox_core::Gradient::default();
        let part = Part {
            kind: PartKind::Bar,
            target: Some("load".into()),
            min: Some(1.0),
            max: Some(9.0),
            bar: Some(BarHeight::Half),
            gradient: Some(gradient.clone()),
            flex: Some(2),
            min_width: Some(0),
            ..blank_part()
        };
        assert_eq!(
            GridPart::from_part(&part),
            GridPart::Bar {
                target: "load",
                min: Some(1.0),
                max: Some(9.0),
                height: BarHeight::Half,
                thresholds: &[],
                gradient: Some(&gradient),
                width: None,
                flex: Some(2),
                min_width: Some(0),
            }
        );
        let plain = Part {
            kind: PartKind::Bar,
            target: Some("load".into()),
            ..blank_part()
        };
        assert!(matches!(
            GridPart::from_part(&plain),
            GridPart::Bar {
                height: BarHeight::Full,
                ..
            }
        ));
    }

    // The tests of the lines between the cells (ADR 0125 in
    // docs/contributor/adr). Each cell holds a label only, so a test can
    // compare the rows as text.

    /// Returns a border that states the three keys.
    fn lines(columns: bool, rows: bool, join: bool) -> GridBorder {
        GridBorder {
            columns,
            rows,
            join,
            ..GridBorder::default()
        }
    }

    /// The settings of a grid of cells that hold a label only.
    struct Setup {
        count: usize,
        order: GridOrder,
        border: Option<GridBorder>,
        columns: GridLimit,
        rows: GridLimit,
        focused: bool,
        theme: Theme,
    }

    impl Setup {
        /// Returns the settings of `count` cells in row order with no border.
        fn new(count: usize) -> Self {
            Self {
                count,
                order: GridOrder::Rows,
                border: None,
                columns: GridLimit::default(),
                rows: GridLimit::default(),
                focused: false,
                theme: Theme::default(),
            }
        }

        /// Returns the settings with a border.
        fn border(self, border: GridBorder) -> Self {
            Self {
                border: Some(border),
                ..self
            }
        }

        /// Returns the settings with an exact count of columns.
        fn columns(self, count: u16) -> Self {
            Self {
                columns: GridLimit::exact(count),
                ..self
            }
        }

        /// Draws the grid in an area of `w` cells and `h` rows.
        fn draw(&self, w: u16, h: u16) -> Buffer {
            let frames = cores_frames(self.count);
            let parts = [GridPart::Label {
                pattern: "C{{core}}",
                width: None,
                flex: None,
                min_width: None,
            }];
            let mut panel = GridPanel::new("cores", PanelData::Frames(&frames), &self.theme)
                .by("core")
                .order(self.order)
                .columns(self.columns)
                .rows(self.rows)
                .parts(&parts)
                .targets(&TARGETS)
                .focused(self.focused);
            if let Some(border) = self.border {
                panel = panel.border(border);
            }
            draw(&panel, w, h)
        }

        /// Returns the rows of the grid as text.
        fn text(&self, w: u16, h: u16) -> Vec<String> {
            rows(&self.draw(w, h))
        }
    }

    /// Returns the border of a sketch of ADR 0125, from A to G.
    fn sketch(name: char) -> GridBorder {
        match name {
            'A' => lines(true, false, false),
            'B' => lines(true, false, true),
            'C' => lines(false, true, false),
            'E' => GridBorder {
                outer: true,
                ..GridBorder::default()
            },
            'F' => GridBorder {
                cells: true,
                ..GridBorder::default()
            },
            'G' => GridBorder {
                outer: true,
                ..lines(true, true, false)
            },
            _ => lines(true, true, false),
        }
    }

    #[test]
    fn a_grid_with_no_border_draws_two_empty_cells_between_two_cells() {
        assert_eq!(
            Setup::new(10).text(20, 6),
            [
                "╭cores─────────────╮",
                "│C0    C1    C2    │",
                "│C3    C4    C5    │",
                "│C6    C7    C8    │",
                "│C9                │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn a_border_with_every_key_false_draws_the_panel_of_today() {
        for (count, w, h) in [
            (10, 20, 6),
            (10, 60, 6),
            (3, 13, 4),
            (10, 12, 4),
            (6, 40, 9),
        ] {
            let plain = Setup::new(count).draw(w, h);
            let empty = Setup::new(count).border(GridBorder::default()).draw(w, h);
            assert_eq!(plain, empty, "{count} cells in {w} by {h}");
        }
    }

    #[test]
    fn the_sketch_a_draws_a_line_between_the_columns() {
        assert_eq!(
            Setup::new(10).border(sketch('A')).text(20, 6),
            [
                "╭cores─────────────╮",
                "│C0   │ C1   │ C2  │",
                "│C3   │ C4   │ C5  │",
                "│C6   │ C7   │ C8  │",
                "│C9   │      │     │",
                "╰──────────────────╯",
            ]
        );
    }

    // The tests below hold ADR 0131. A line between two columns stops after the
    // last row that holds a cell. The key `join` and the key `outer` are the
    // exceptions. They ask for a line that reaches the border or the frame.

    #[test]
    fn the_sketch_a_stops_the_line_after_the_last_row_of_cells() {
        assert_eq!(
            Setup::new(10).border(sketch('A')).text(20, 9),
            [
                "╭cores─────────────╮",
                "│C0      │ C1      │",
                "│C2      │ C3      │",
                "│C4      │ C5      │",
                "│C6      │ C7      │",
                "│C8      │ C9      │",
                "│                  │",
                "│                  │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_line_stands_in_the_last_row_of_cells_when_that_row_holds_fewer_cells_than_columns() {
        assert_eq!(
            Setup::new(10).border(sketch('A')).columns(3).text(20, 9),
            [
                "╭cores─────────────╮",
                "│C0   │ C1   │ C2  │",
                "│C3   │ C4   │ C5  │",
                "│C6   │ C7   │ C8  │",
                "│C9   │      │     │",
                "│                  │",
                "│                  │",
                "│                  │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_line_stops_after_the_last_row_of_cells_in_column_order() {
        let mut setup = Setup::new(5).border(sketch('A'));
        setup.order = GridOrder::Columns;
        setup.rows = GridLimit {
            min: None,
            max: Some(3),
        };
        assert_eq!(
            setup.text(20, 9),
            [
                "╭cores─────────────╮",
                "│C0      │ C3      │",
                "│C1      │ C4      │",
                "│C2      │         │",
                "│                  │",
                "│                  │",
                "│                  │",
                "│                  │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_d_stops_the_line_and_the_crossings_after_the_last_row_of_cells() {
        assert_eq!(
            Setup::new(10).border(sketch('D')).text(20, 12),
            [
                "╭cores─────────────╮",
                "│C0      │ C1      │",
                "│────────┼─────────│",
                "│C2      │ C3      │",
                "│────────┼─────────│",
                "│C4      │ C5      │",
                "│────────┼─────────│",
                "│C6      │ C7      │",
                "│────────┼─────────│",
                "│C8      │ C9      │",
                "│                  │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_b_keeps_the_line_in_each_row_so_that_it_reaches_the_border() {
        assert_eq!(
            Setup::new(10).border(sketch('B')).text(20, 9),
            [
                "╭cores───┬─────────╮",
                "│C0      │ C1      │",
                "│C2      │ C3      │",
                "│C4      │ C5      │",
                "│C6      │ C7      │",
                "│C8      │ C9      │",
                "│        │         │",
                "│        │         │",
                "╰────────┴─────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_g_keeps_the_line_in_each_row_so_that_it_reaches_the_frame() {
        assert_eq!(
            Setup::new(10).border(sketch('G')).text(20, 12),
            [
                "╭cores─────────────╮",
                "│╭────┬────┬──────╮│",
                "││ C0 │ C1 │ C2   ││",
                "│├────┼────┼──────┤│",
                "││ C3 │ C4 │ C5   ││",
                "│├────┼────┼──────┤│",
                "││ C6 │ C7 │ C8   ││",
                "│├────┼────┼──────┤│",
                "││ C9 │    │      ││",
                "││    │    │      ││",
                "│╰────┴────┴──────╯│",
                "╰──────────────────╯",
            ]
        );
    }

    // The tests below hold ADR 0132. A grid in column order balances its
    // columns when every cell fits.

    #[test]
    fn ten_cells_in_column_order_fill_two_columns_of_five_cells() {
        let mut setup = Setup::new(10);
        setup.order = GridOrder::Columns;
        assert_eq!(
            setup.text(20, 9),
            [
                "╭cores─────────────╮",
                "│C0        C5      │",
                "│C1        C6      │",
                "│C2        C7      │",
                "│C3        C8      │",
                "│C4        C9      │",
                "│                  │",
                "│                  │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn sixteen_cells_in_column_order_fill_three_columns_of_six_six_and_four_cells() {
        let mut setup = Setup::new(16);
        setup.order = GridOrder::Columns;
        assert_eq!(
            setup.text(28, 9),
            [
                "╭cores─────────────────────╮",
                "│C0       C6       C12     │",
                "│C1       C7       C13     │",
                "│C2       C8       C14     │",
                "│C3       C9       C15     │",
                "│C4       C10              │",
                "│C5       C11              │",
                "│                          │",
                "╰──────────────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_b_joins_the_lines_between_the_columns_to_the_border() {
        assert_eq!(
            Setup::new(10).border(sketch('B')).text(20, 6),
            [
                "╭cores┬──────┬─────╮",
                "│C0   │ C1   │ C2  │",
                "│C3   │ C4   │ C5  │",
                "│C6   │ C7   │ C8  │",
                "│C9   │      │     │",
                "╰─────┴──────┴─────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_c_draws_a_line_between_the_rows() {
        assert_eq!(
            Setup::new(10).border(sketch('C')).text(18, 9),
            [
                "╭cores───────────╮",
                "│C0    C1    C2  │",
                "│────────────────│",
                "│C3    C4    C5  │",
                "│────────────────│",
                "│C6    C7    C8  │",
                "│────────────────│",
                "│C9              │",
                "╰────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_d_draws_a_line_between_the_columns_and_between_the_rows() {
        assert_eq!(
            Setup::new(10).border(sketch('D')).text(20, 9),
            [
                "╭cores─────────────╮",
                "│C0   │ C1   │ C2  │",
                "│─────┼──────┼─────│",
                "│C3   │ C4   │ C5  │",
                "│─────┼──────┼─────│",
                "│C6   │ C7   │ C8  │",
                "│─────┼──────┼─────│",
                "│C9   │      │     │",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_key_join_gives_each_line_a_tee_where_it_reaches_the_border() {
        let border = lines(true, true, true);
        assert_eq!(
            Setup::new(10).border(border).text(20, 9),
            [
                "╭cores┬──────┬─────╮",
                "│C0   │ C1   │ C2  │",
                "├─────┼──────┼─────┤",
                "│C3   │ C4   │ C5  │",
                "├─────┼──────┼─────┤",
                "│C6   │ C7   │ C8  │",
                "├─────┼──────┼─────┤",
                "│C9   │      │     │",
                "╰─────┴──────┴─────╯",
            ]
        );
        assert_eq!(
            Setup::new(10).border(lines(false, true, true)).text(18, 9)[2],
            "├────────────────┤"
        );
    }

    #[test]
    fn the_gap_between_two_columns_is_a_space_a_line_and_a_space() {
        let out = Setup::new(2).border(sketch('A')).text(20, 3);
        let row: Vec<char> = out[1].chars().collect();
        // Two cells of 7 cells, and a gap of 3 cells, fill the 17 cells inside.
        assert_eq!(row[1 + 7], ' ', "{out:?}");
        assert_eq!(row[1 + 7 + 1], '│', "{out:?}");
        assert_eq!(row[1 + 7 + 2], ' ', "{out:?}");
        assert_eq!(row[1 + 7 + 3], 'C', "{out:?}");
    }

    #[test]
    fn a_line_between_two_columns_does_not_stand_in_a_row_below_the_last_cell() {
        // ADR 0131 replaced the rule of ADR 0125 that put the line in these rows.
        let out = Setup::new(6).columns(3).border(sketch('A')).text(20, 8);
        for y in 1..=2 {
            assert_eq!(out[y].chars().filter(|c| *c == '│').count(), 4, "{out:?}");
        }
        for (y, row) in out.iter().enumerate().take(7).skip(3) {
            assert!(
                row.chars().skip(1).take(18).all(|c| c == ' '),
                "The row {y} holds no cell and no line. {out:?}"
            );
        }
    }

    #[test]
    fn the_row_of_the_note_holds_no_line() {
        let out = Setup::new(10).columns(3).border(sketch('A')).text(20, 4);
        assert!(out[1].contains('│'), "{out:?}");
        let note: Vec<char> = out[2].chars().collect();
        assert!(note[1..19].iter().all(|c| *c != '│'), "{out:?}");
        assert!(out[2].contains("+7"), "{out:?}");
    }

    #[test]
    fn no_line_stands_after_the_last_column_that_holds_a_cell() {
        let mut setup = Setup::new(2).border(sketch('A'));
        setup.columns = GridLimit {
            min: Some(3),
            max: None,
        };
        let out = setup.text(30, 3);
        let inside: Vec<char> = out[1].chars().collect();
        let count = inside[1..29].iter().filter(|c| **c == '│').count();
        assert_eq!(count, 1, "{out:?}");
    }

    #[test]
    fn a_line_between_two_rows_fills_the_width_and_meets_a_column_line_with_a_cross() {
        let out = Setup::new(6).columns(3).border(sketch('D')).text(20, 6);
        assert_eq!(out[2], "│─────┼──────┼─────│", "{out:?}");
        let only = Setup::new(6).columns(3).border(sketch('C')).text(20, 6);
        assert_eq!(only[2], format!("│{}│", "─".repeat(18)), "{only:?}");
    }

    #[test]
    fn no_line_between_two_rows_stands_after_the_last_row_of_cells() {
        let out = Setup::new(6).columns(3).border(sketch('C')).text(18, 6);
        // Two rows of cells and one line need 3 rows. The fourth row stays empty.
        assert_eq!(
            out,
            [
                "╭cores───────────╮",
                "│C0    C1    C2  │",
                "│────────────────│",
                "│C3    C4    C5  │",
                "│                │",
                "╰────────────────╯",
            ]
        );
    }

    #[test]
    fn no_line_between_two_rows_stands_before_the_note() {
        let out = Setup::new(9).columns(3).border(sketch('C')).text(18, 6);
        assert!(out[1].contains("C0"), "{out:?}");
        assert!(out[2].contains('─'), "The line between the rows. {out:?}");
        assert!(out[3].contains("C3"), "{out:?}");
        let note: Vec<char> = out[4].chars().collect();
        assert!(note[1..17].iter().all(|c| *c != '─'), "{out:?}");
        assert!(out[4].contains("+3"), "{out:?}");
    }

    #[test]
    fn four_rows_of_the_screen_hold_two_rows_of_cells_and_a_line() {
        let out = Setup::new(6).columns(3).border(sketch('C')).text(18, 6);
        let with_cells = out
            .iter()
            .filter(|row| row.contains("C0") || row.contains("C3"));
        assert_eq!(with_cells.count(), 2, "{out:?}");
        let more = Setup::new(9).columns(3).border(sketch('C')).text(18, 7);
        let rows_of_cells = more.iter().filter(|row| row.contains('C')).count();
        assert_eq!(rows_of_cells, 3, "5 rows hold 3 rows of cells. {more:?}");
    }

    #[test]
    fn a_tee_does_not_replace_a_cell_of_the_title_or_of_its_padding() {
        let mut setup = Setup::new(10).border(lines(true, false, true));
        setup.theme.title_padding = thunderbox_core::TitlePadding::Corners;
        let out = setup.text(20, 6);
        // The title and its padding stand in the cells 1 to 8. A line stands
        // under the cell 6, which holds the letter e of the title.
        assert_eq!(out[0], "╭─╮cores╭────┬─────╮", "{out:?}");
        // A line under the corner of the padding leaves that corner.
        let mut narrow = Setup::new(2).columns(2).border(lines(true, false, true));
        narrow.theme.title_padding = thunderbox_core::TitlePadding::Corners;
        let out = narrow.text(18, 3);
        assert_eq!(out[0], "╭─╮cores╭────────╮", "{out:?}");
        assert_eq!(out[2], "╰───────┴────────╯", "{out:?}");
    }

    #[test]
    fn no_tee_of_the_bottom_border_stands_under_a_line_that_the_note_stops() {
        let out = Setup::new(10)
            .columns(3)
            .border(lines(true, false, true))
            .text(20, 4);
        assert_eq!(out[0], "╭cores┬──────┬─────╮", "{out:?}");
        assert_eq!(out[3], format!("╰{}╯", "─".repeat(18)), "{out:?}");
    }

    #[test]
    fn a_tee_takes_the_style_of_the_border_of_a_selected_panel() {
        let theme = Theme::default();
        for focused in [false, true] {
            let mut setup = Setup::new(10).border(lines(true, true, true));
            setup.focused = focused;
            let buf = setup.draw(20, 9);
            let want = if focused {
                theme.border_focused.fg
            } else {
                theme.border.fg
            };
            let want = want.unwrap();
            for (x, y) in [(6, 0), (13, 0), (0, 2), (19, 2), (6, 8), (13, 8)] {
                assert!(
                    matches!(buf[(x, y)].symbol(), "┬" | "├" | "┤" | "┴"),
                    "The cell {x},{y} must hold a tee."
                );
                assert_eq!(buf[(x, y)].fg, want, "The tee {x},{y}, selected {focused}.");
            }
        }
    }

    #[test]
    fn each_character_of_a_line_takes_the_style_of_the_border() {
        let theme = Theme::default();
        for focused in [false, true] {
            let mut setup = Setup::new(10).border(sketch('D'));
            setup.focused = focused;
            let buf = setup.draw(20, 9);
            let want = if focused {
                theme.border_focused.fg
            } else {
                theme.border.fg
            }
            .unwrap();
            for (x, y, symbol) in [
                (6, 1, "│"),
                (3, 2, "─"),
                (6, 2, "┼"),
                (13, 4, "┼"),
                (13, 7, "│"),
            ] {
                assert_eq!(buf[(x, y)].symbol(), symbol, "The cell {x},{y}.");
                assert_eq!(
                    buf[(x, y)].fg,
                    want,
                    "The cell {x},{y}, selected {focused}."
                );
            }
        }
    }

    #[test]
    fn a_line_between_two_columns_needs_one_more_cell_for_each_gap() {
        let mut plain = Setup::new(3);
        plain.rows = GridLimit {
            min: None,
            max: Some(1),
        };
        let mut line = Setup::new(3).border(sketch('A'));
        line.rows = plain.rows;
        // Three cells of 2 cells and two gaps of 2 cells need 10 cells. With
        // two gaps of 3 cells they need 12 cells. The area holds 11 cells.
        assert_eq!(label_rows(&plain.draw(13, 4))[0], ["C0", "C1", "C2"]);
        let out = line.text(13, 4);
        assert_eq!(label_rows(&line.draw(13, 4))[0], ["C0", "C1"], "{out:?}");
        assert!(
            out[2].contains("+1"),
            "The cell that drops goes to the note. {out:?}"
        );
        // A panel of 14 cells holds 12 cells inside its border. That is the
        // exact width that the line needs.
        let exact = line.text(14, 4);
        assert_eq!(exact[1], "│C0 │ C1 │ C2│", "{exact:?}");
    }

    #[test]
    fn a_line_between_two_rows_takes_more_columns() {
        let plain = Setup::new(3);
        let line = Setup::new(3).border(sketch('C'));
        // Without a line, 2 rows hold 3 cells in 2 columns. With a line, 2 rows
        // hold 1 row of cells, so the 3 cells take 3 columns.
        assert_eq!(
            label_rows(&plain.draw(13, 4)),
            strings(&[&["C0", "C1"], &["C2"]])
        );
        assert_eq!(
            label_rows(&line.draw(13, 4)),
            strings(&[&["C0", "C1", "C2"], &[]])
        );
    }

    #[test]
    fn a_narrow_area_drops_the_charts_with_each_form() {
        let frames = cores_frames(1);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        for name in ['A', 'B', 'C', 'D'] {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS)
                .border(sketch(name));
            let narrow = skeleton(&draw(&panel, 25, 3));
            assert!(!narrow[1].contains('#'), "Form {name}. {narrow:?}");
            assert!(narrow[1].contains("C0"), "Form {name}. {narrow:?}");
            let wide = skeleton(&draw(&panel, 26, 3));
            assert!(wide[1].contains('#'), "Form {name}. {wide:?}");
        }
    }

    #[test]
    fn the_limits_of_the_columns_and_of_the_rows_hold_with_each_form() {
        for name in ['A', 'B', 'C', 'D'] {
            let mut setup = Setup::new(10).border(sketch(name));
            setup.columns = GridLimit {
                min: None,
                max: Some(2),
            };
            setup.rows = GridLimit {
                min: None,
                max: Some(2),
            };
            let buf = setup.draw(60, 20);
            for row in label_rows(&buf) {
                assert!(row.len() <= 2, "Form {name}. {row:?}");
            }
            let with_cells = label_rows(&buf).iter().filter(|r| !r.is_empty()).count();
            assert!(with_cells <= 2, "Form {name}. {:?}", rows(&buf));
        }
    }

    #[test]
    fn each_form_fills_the_columns_in_column_order() {
        for name in ['A', 'B', 'C', 'D'] {
            let mut setup = Setup::new(6).border(sketch(name));
            setup.order = GridOrder::Columns;
            setup.rows = GridLimit {
                min: None,
                max: Some(3),
            };
            let buf = setup.draw(30, 9);
            let filled: Vec<Vec<String>> = label_rows(&buf)
                .into_iter()
                .filter(|row| !row.is_empty())
                .collect();
            assert_eq!(
                filled,
                strings(&[&["C0", "C3"], &["C1", "C4"], &["C2", "C5"]]),
                "Form {name}. {:?}",
                rows(&buf)
            );
        }
    }

    #[test]
    fn the_cells_that_do_not_fit_go_to_the_note_with_each_form() {
        for name in ['A', 'B', 'C', 'D'] {
            let out = Setup::new(10).border(sketch(name)).text(20, 4);
            assert!(
                out.iter().any(|row| row.contains("+")),
                "Form {name}. {out:?}"
            );
        }
    }

    #[test]
    fn each_form_draws_a_panel_in_every_size_inside_its_own_area() {
        let frames = cores_frames(10);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let forms = [
            lines(true, false, false),
            lines(true, false, true),
            lines(false, true, false),
            lines(false, true, true),
            lines(true, true, false),
            lines(true, true, true),
            lines(false, false, true),
        ];
        let screen = Rect::new(0, 0, 125, 14);
        let empty = Buffer::empty(screen);
        for form in forms {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS)
                .border(form);
            for w in 0..=120 {
                for h in 0..=12 {
                    let area = Rect::new(2, 1, w, h);
                    let mut buf = Buffer::empty(screen);
                    (&panel).render(area, &mut buf);
                    for y in 0..14 {
                        for x in 0..125 {
                            if !area.contains((x, y).into()) {
                                assert_eq!(
                                    buf[(x, y)],
                                    empty[(x, y)],
                                    "Form {form:?}, area {w} by {h}, cell {x},{y}."
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // The tests of the frame round the grid and of the box round each cell.

    /// Returns a border with a frame, and the lines that the arguments state.
    fn framed(columns: bool, rows: bool) -> GridBorder {
        GridBorder {
            outer: true,
            ..lines(columns, rows, false)
        }
    }

    /// Returns the labels `C0`, `C1`, and the like of each row of the area
    /// inside the border. The function ignores each line character, so it reads
    /// a box and a frame as well.
    fn labels_anywhere(buf: &Buffer) -> Vec<Vec<String>> {
        rows(buf)
            .iter()
            .skip(1)
            .take(buf.area.height as usize - 2)
            .map(|row| {
                let plain: String = row
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' })
                    .collect();
                plain
                    .split_whitespace()
                    .filter(|word| {
                        word.len() > 1
                            && word.starts_with('C')
                            && word[1..].chars().all(|c| c.is_ascii_digit())
                    })
                    .map(str::to_string)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_sketch_e_draws_a_frame_round_the_grid() {
        assert_eq!(
            Setup::new(10).border(sketch('E')).text(20, 8),
            [
                "╭cores─────────────╮",
                "│╭────────────────╮│",
                "││C0    C1    C2  ││",
                "││C3    C4    C5  ││",
                "││C6    C7    C8  ││",
                "││C9              ││",
                "│╰────────────────╯│",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_f_draws_a_box_round_each_cell() {
        assert_eq!(
            Setup::new(10).border(sketch('F')).text(19, 14),
            [
                "╭cores────────────╮",
                "│╭───╮ ╭───╮ ╭───╮│",
                "││C0 │ │C1 │ │C2 ││",
                "│╰───╯ ╰───╯ ╰───╯│",
                "│╭───╮ ╭───╮ ╭───╮│",
                "││C3 │ │C4 │ │C5 ││",
                "│╰───╯ ╰───╯ ╰───╯│",
                "│╭───╮ ╭───╮ ╭───╮│",
                "││C6 │ │C7 │ │C8 ││",
                "│╰───╯ ╰───╯ ╰───╯│",
                "│╭───╮            │",
                "││C9 │            │",
                "│╰───╯            │",
                "╰─────────────────╯",
            ]
        );
    }

    #[test]
    fn the_sketch_g_draws_the_lines_and_a_frame_with_a_space_inside_the_frame() {
        assert_eq!(
            Setup::new(10).border(sketch('G')).text(24, 11),
            [
                "╭cores─────────────────╮",
                "│╭──────┬──────┬──────╮│",
                "││ C0   │ C1   │ C2   ││",
                "│├──────┼──────┼──────┤│",
                "││ C3   │ C4   │ C5   ││",
                "│├──────┼──────┼──────┤│",
                "││ C6   │ C7   │ C8   ││",
                "│├──────┼──────┼──────┤│",
                "││ C9   │      │      ││",
                "│╰──────┴──────┴──────╯│",
                "╰──────────────────────╯",
            ]
        );
    }

    #[test]
    fn a_box_and_a_frame_draw_together_with_nothing_that_joins_the_frame() {
        let border = GridBorder {
            cells: true,
            outer: true,
            ..GridBorder::default()
        };
        assert_eq!(
            Setup::new(10).border(border).text(21, 16),
            [
                "╭cores──────────────╮",
                "│╭─────────────────╮│",
                "││╭───╮ ╭───╮ ╭───╮││",
                "│││C0 │ │C1 │ │C2 │││",
                "││╰───╯ ╰───╯ ╰───╯││",
                "││╭───╮ ╭───╮ ╭───╮││",
                "│││C3 │ │C4 │ │C5 │││",
                "││╰───╯ ╰───╯ ╰───╯││",
                "││╭───╮ ╭───╮ ╭───╮││",
                "│││C6 │ │C7 │ │C8 │││",
                "││╰───╯ ╰───╯ ╰───╯││",
                "││╭───╮            ││",
                "│││C9 │            ││",
                "││╰───╯            ││",
                "│╰─────────────────╯│",
                "╰───────────────────╯",
            ]
        );
    }

    #[test]
    fn a_frame_with_lines_between_the_rows_joins_the_frame_with_a_tee_on_each_side() {
        assert_eq!(
            Setup::new(6)
                .columns(3)
                .border(framed(false, true))
                .text(20, 7),
            [
                "╭cores─────────────╮",
                "│╭────────────────╮│",
                "││C0    C1    C2  ││",
                "│├────────────────┤│",
                "││C3    C4    C5  ││",
                "│╰────────────────╯│",
                "╰──────────────────╯",
            ]
        );
    }

    #[test]
    fn the_frame_keeps_its_line_where_the_row_of_the_note_stands() {
        let out = Setup::new(10)
            .columns(3)
            .border(framed(true, false))
            .text(24, 7);
        let note: Vec<char> = out[4].chars().collect();
        assert_eq!(
            (note[0], note[1], note[22], note[23]),
            ('│', '│', '│', '│'),
            "{out:?}"
        );
        assert!(note[2..22].iter().all(|c| *c != '│'), "{out:?}");
        assert!(out[4].contains("+4"), "{out:?}");
        assert_eq!(out[1].chars().filter(|c| *c == '┬').count(), 2, "{out:?}");
        assert_eq!(out[5], format!("│╰{}╯│", "─".repeat(20)), "{out:?}");
    }

    #[test]
    fn an_area_that_is_too_small_for_the_frame_and_one_cell_draws_the_note_alone() {
        let out = Setup::new(3).border(sketch('E')).text(5, 5);
        assert_eq!(out[1], "│+3 │", "{out:?}");
        assert!(out[2..4].iter().all(|row| row == "│   │"), "{out:?}");
        let plain = Setup::new(3).text(5, 5);
        assert!(
            plain[1].contains("C0"),
            "The plain grid holds a cell. {plain:?}"
        );
        // A frame that fits and holds no cell is not drawn.
        let wide = Setup::new(3).border(sketch('E')).text(13, 4);
        assert!(wide[1].contains("+3"), "{wide:?}");
        assert!(
            wide.iter()
                .all(|row| !row.contains('╭') || row.starts_with("╭c")),
            "{wide:?}"
        );
    }

    #[test]
    fn a_box_does_not_stand_in_a_place_that_holds_no_cell() {
        let out = Setup::new(4).columns(3).border(sketch('F')).text(19, 8);
        assert_eq!(out[4], "│╭───╮            │", "{out:?}");
        assert_eq!(out[6], "│╰───╯            │", "{out:?}");
    }

    #[test]
    fn one_empty_cell_stands_between_two_boxes_and_no_row_between_two_rows_of_boxes() {
        let out = Setup::new(6).columns(3).border(sketch('F')).text(19, 8);
        let top: Vec<char> = out[1].chars().collect();
        assert_eq!((top[5], top[6]), ('╮', ' '), "{out:?}");
        assert_eq!((top[7], top[11]), ('╭', '╮'), "{out:?}");
        assert!(
            out[3].starts_with("│╰"),
            "The second row starts at once. {out:?}"
        );
        assert!(
            out[4].starts_with("│╭"),
            "The second row starts at once. {out:?}"
        );
    }

    #[test]
    fn six_rows_of_the_screen_hold_two_rows_of_boxes() {
        let out = Setup::new(6).columns(3).border(sketch('F')).text(19, 8);
        assert_eq!(
            labels_anywhere(&Setup::new(6).columns(3).border(sketch('F')).draw(19, 8)),
            strings(&[&[], &["C0", "C1", "C2"], &[], &[], &["C3", "C4", "C5"], &[]]),
            "{out:?}"
        );
        let short = Setup::new(6).columns(3).border(sketch('F')).text(19, 7);
        // Five rows hold one row of boxes, and the other cells go to the note.
        assert!(short[1].starts_with("│╭"), "{short:?}");
        assert!(short[5].contains("+3"), "{short:?}");
    }

    #[test]
    fn each_character_of_a_frame_and_of_a_box_takes_the_style_of_the_border() {
        let theme = Theme::default();
        for focused in [false, true] {
            let want = if focused {
                theme.border_focused.fg
            } else {
                theme.border.fg
            }
            .unwrap();
            for (name, cells) in [
                ('E', [(1, 1, "╭"), (18, 1, "╮"), (5, 1, "─"), (1, 3, "│")]),
                ('F', [(1, 1, "╭"), (5, 1, "╮"), (3, 1, "─"), (1, 2, "│")]),
            ] {
                let mut setup = Setup::new(10).border(sketch(name));
                setup.focused = focused;
                let buf = setup.draw(20, 14);
                for (x, y, symbol) in cells {
                    assert_eq!(buf[(x, y)].symbol(), symbol, "Form {name}, cell {x},{y}.");
                    assert_eq!(
                        buf[(x, y)].fg,
                        want,
                        "Form {name}, cell {x},{y}, selected {focused}."
                    );
                }
            }
            let mut setup = Setup::new(10).border(sketch('G'));
            setup.focused = focused;
            let buf = setup.draw(24, 11);
            for (x, y, symbol) in [
                (8, 1, "┬"),
                (1, 3, "├"),
                (22, 3, "┤"),
                (8, 3, "┼"),
                (8, 9, "┴"),
            ] {
                assert_eq!(buf[(x, y)].symbol(), symbol, "Form G, cell {x},{y}.");
                assert_eq!(
                    buf[(x, y)].fg,
                    want,
                    "Form G, cell {x},{y}, selected {focused}."
                );
            }
        }
    }

    #[test]
    fn a_frame_and_a_box_need_more_room_and_the_cells_that_do_not_fit_go_to_the_note() {
        let mut framed_grid = Setup::new(3).border(sketch('E'));
        framed_grid.rows = GridLimit {
            min: None,
            max: Some(1),
        };
        // Three cells of 2 cells and two gaps of 2 cells need 10 cells.
        let wide = framed_grid.text(15, 6);
        assert_eq!(
            labels_anywhere(&framed_grid.draw(15, 6))[1],
            ["C0", "C1", "C2"],
            "{wide:?}"
        );
        let narrow = framed_grid.text(13, 6);
        assert_eq!(
            labels_anywhere(&framed_grid.draw(13, 6))[1],
            ["C0", "C1"],
            "{narrow:?}"
        );
        assert!(narrow[3].contains("+1"), "{narrow:?}");
        let mut boxes = Setup::new(3).border(sketch('F'));
        boxes.rows = framed_grid.rows;
        // Three boxes of 4 cells and two gaps of 1 cell need 14 cells.
        let wide = boxes.text(16, 6);
        assert_eq!(
            labels_anywhere(&boxes.draw(16, 6))[1],
            ["C0", "C1", "C2"],
            "{wide:?}"
        );
        let narrow = boxes.text(15, 6);
        assert_eq!(
            labels_anywhere(&boxes.draw(15, 6))[1],
            ["C0", "C1"],
            "{narrow:?}"
        );
        assert!(narrow[4].contains("+1"), "{narrow:?}");
    }

    #[test]
    fn a_narrow_area_drops_the_charts_with_a_frame_and_with_boxes() {
        let frames = cores_frames(1);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        // A cell with its charts needs 24 cells. The frame and the space take
        // 2 cells and 4 cells of the width, and a box takes 2 cells.
        for (name, width) in [('E', 28), ('F', 28), ('G', 30)] {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS)
                .border(sketch(name));
            let narrow = skeleton(&draw(&panel, width - 1, 5));
            assert!(
                narrow.iter().all(|row| !row.contains('#')),
                "Form {name}. {narrow:?}"
            );
            assert!(
                narrow.iter().any(|row| row.contains("C0")),
                "Form {name}. {narrow:?}"
            );
            let wide = skeleton(&draw(&panel, width, 5));
            assert!(
                wide.iter().any(|row| row.contains('#')),
                "Form {name}. {wide:?}"
            );
        }
    }

    #[test]
    fn the_limits_of_the_columns_and_of_the_rows_hold_with_a_frame_and_with_boxes() {
        for name in ['E', 'F', 'G'] {
            let mut setup = Setup::new(10).border(sketch(name));
            setup.columns = GridLimit {
                min: None,
                max: Some(2),
            };
            setup.rows = GridLimit {
                min: None,
                max: Some(2),
            };
            let buf = setup.draw(60, 24);
            let found = labels_anywhere(&buf);
            for row in &found {
                assert!(row.len() <= 2, "Form {name}. {row:?}");
            }
            let with_cells = found.iter().filter(|r| !r.is_empty()).count();
            assert!(with_cells <= 2, "Form {name}. {:?}", rows(&buf));
            assert_eq!(
                found.iter().flatten().count(),
                4,
                "Form {name}. {:?}",
                rows(&buf)
            );
        }
    }

    #[test]
    fn a_frame_and_boxes_fill_the_columns_in_column_order() {
        for name in ['E', 'F', 'G'] {
            let mut setup = Setup::new(6).border(sketch(name));
            setup.order = GridOrder::Columns;
            setup.rows = GridLimit {
                min: None,
                max: Some(3),
            };
            let buf = setup.draw(30, 14);
            let filled: Vec<Vec<String>> = labels_anywhere(&buf)
                .into_iter()
                .filter(|row| !row.is_empty())
                .collect();
            assert_eq!(
                filled,
                strings(&[&["C0", "C3"], &["C1", "C4"], &["C2", "C5"]]),
                "Form {name}. {:?}",
                rows(&buf)
            );
        }
    }

    #[test]
    fn the_cells_that_do_not_fit_go_to_the_note_with_a_frame_and_with_boxes() {
        for name in ['E', 'F', 'G'] {
            let out = Setup::new(10).border(sketch(name)).text(16, 6);
            assert!(
                out.iter().any(|row| row.contains('+')),
                "Form {name}. {out:?}"
            );
        }
    }

    #[test]
    fn a_box_wins_over_a_line_that_a_dashboard_file_would_reject() {
        let both = GridBorder {
            cells: true,
            ..lines(true, true, true)
        };
        let boxes = Setup::new(10).border(sketch('F')).draw(19, 14);
        assert_eq!(Setup::new(10).border(both).draw(19, 14), boxes);
    }

    #[test]
    fn each_form_with_a_frame_or_boxes_draws_a_panel_in_every_size_inside_its_own_area() {
        let frames = cores_frames(10);
        let thresholds = load_thresholds();
        let parts = example(&thresholds);
        let theme = Theme::default();
        let all = GridBorder::default();
        let forms = [
            sketch('E'),
            sketch('F'),
            sketch('G'),
            framed(true, false),
            framed(false, true),
            GridBorder {
                cells: true,
                outer: true,
                ..all
            },
            GridBorder {
                cells: true,
                ..lines(true, true, true)
            },
            GridBorder {
                outer: true,
                ..lines(true, true, true)
            },
        ];
        let screen = Rect::new(0, 0, 125, 14);
        let empty = Buffer::empty(screen);
        for form in forms {
            let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
                .by("core")
                .parts(&parts)
                .targets(&TARGETS)
                .border(form);
            for w in 0..=120 {
                for h in 0..=12 {
                    let area = Rect::new(2, 1, w, h);
                    let mut buf = Buffer::empty(screen);
                    (&panel).render(area, &mut buf);
                    for y in 0..14 {
                        for x in 0..125 {
                            if !area.contains((x, y).into()) {
                                assert_eq!(
                                    buf[(x, y)],
                                    empty[(x, y)],
                                    "Form {form:?}, area {w} by {h}, cell {x},{y}."
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
