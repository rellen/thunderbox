//! The panel that draws one cell of small parts for each value of a label.
//!
//! A cell is one row of text. It holds a list of parts: a label, a small chart,
//! and a value. The panel makes one cell for each value of one label of the
//! series, for example one cell for each core of a processor. A series that
//! belongs to one target gives each part its data. The panel therefore joins
//! the series of several targets by the label.
//!
//! ADR 0106 in `docs/contributor/adr` records the rules of this panel.

use std::collections::{HashMap, HashSet};

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Style};
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, Frame, Threshold, legend};

use crate::cells;
use crate::panel::{NO_DATA, frames_or_message, panel_block, render_message};
use crate::smallchart::SmallChart;
use crate::table::{Counted, cell_text, display_width, dropped_text, shorter_texts};
use crate::{MISSING, Marker, PanelData, PanelOptions, Theme, draws_a_panel};

pub use crate::cells::Order as GridOrder;

/// The smallest width of a chart, in cells.
const MIN_CHART: u16 = 4;

/// The number of empty cells between two parts of one cell.
const PART_GAP: u16 = 1;

/// The number of empty cells between two cells of the grid.
const CELL_GAP: u16 = 2;

/// The width of a value in the unit `percent`, in cells. The longest text is
/// `100%`.
const PERCENT_WIDTH: u16 = 4;

/// The width of a value in the unit `celsius`, in cells. The longest text is
/// `100°C`.
const CELSIUS_WIDTH: u16 = 5;

/// The width of a value in every other unit, in cells.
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
    },
    /// A chart of one row. The chart takes the colour of the threshold that
    /// the last number of the series reaches.
    Chart {
        /// The name of the target that gives the series.
        target: &'a str,
        /// The number at the bottom of the chart. The chart reads the series
        /// when the field is `None`.
        min: Option<f64>,
        /// The number at the top of the chart. The chart reads the series when
        /// the field is `None`.
        max: Option<f64>,
        /// The thresholds that change the colour of the chart.
        thresholds: &'a [Threshold],
    },
    /// The last number of a series, as text.
    Value {
        /// The name of the target that gives the series.
        target: &'a str,
        /// The unit, the decimal places, and the thresholds of the number.
        options: PanelOptions<'a>,
        /// The width of the value in cells. The width follows the unit when the
        /// field is `None`.
        width: Option<u16>,
    },
}

impl<'a> GridPart<'a> {
    /// Returns the part that a part of a dashboard file states.
    ///
    /// [`thunderbox_core::Dashboard::validate`] returns an error for a part
    /// that lacks the field that its kind needs. A part that this method reads
    /// without that check takes the empty text for the field that it lacks. A
    /// label then shows nothing, and a chart or a value finds no series.
    pub fn from_part(part: &'a thunderbox_core::Part) -> Self {
        let target = part.target.as_deref().unwrap_or("");
        match part.kind {
            thunderbox_core::PartKind::Label => Self::Label {
                pattern: part.text.as_deref().unwrap_or(""),
            },
            thunderbox_core::PartKind::Chart => Self::Chart {
                target,
                min: part.min,
                max: part.max,
                thresholds: &part.thresholds,
            },
            thunderbox_core::PartKind::Value => Self::Value {
                target,
                options: PanelOptions {
                    unit: part.unit.as_deref(),
                    decimals: part.decimals,
                    scale: part.scale,
                    short: part.short,
                    bits: part.bits,
                    thresholds: &part.thresholds,
                    ..PanelOptions::default()
                },
                width: part.width,
            },
        }
    }

    /// Returns the name of the target that the part reads, if it reads one.
    fn target(&self) -> Option<&'a str> {
        match *self {
            Self::Label { .. } => None,
            Self::Chart { target, .. } | Self::Value { target, .. } => Some(target),
        }
    }
}

/// Returns the width that a value of this unit takes, in cells.
///
/// A value takes a fixed width, so a number that changes moves no other part.
/// The widths are 4 for `percent`, 5 for `celsius`, and 6 for each other unit.
fn default_value_width(unit: Option<&str>) -> u16 {
    match unit {
        Some("percent") => PERCENT_WIDTH,
        Some("celsius") => CELSIUS_WIDTH,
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
/// use thunderbox_core::{Field, Frame};
/// use thunderbox_widgets::{
///     GridOrder, GridPanel, GridPart, PanelData, PanelOptions, Theme,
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
///     GridPart::Label { pattern: "C{{core}}" },
///     GridPart::Chart { target: "load", min: Some(0.0), max: Some(100.0), thresholds: &[] },
///     GridPart::Value {
///         target: "load",
///         options: PanelOptions { unit: Some("percent"), ..Default::default() },
///         width: None,
///     },
/// ];
/// let theme = Theme::default();
/// let area = Rect::new(0, 0, 40, 4);
/// let mut buf = Buffer::empty(area);
/// GridPanel::new("cores", PanelData::Frames(&frames), &theme)
///     .by("core")
///     .order(GridOrder::Rows)
///     .parts(&parts)
///     .targets(&targets)
///     .render(area, &mut buf);
/// let text: String = (0..40).map(|x| buf[(x, 1)].symbol().to_string()).collect();
/// assert!(text.contains("C0") && text.contains("C1"));
/// ```
pub struct GridPanel<'a> {
    title: &'a str,
    data: PanelData<'a>,
    theme: &'a Theme,
    by: &'a str,
    order: GridOrder,
    columns: Option<u16>,
    parts: &'a [GridPart<'a>],
    targets: &'a [Option<&'a str>],
    marker: Marker,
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
            columns: None,
            parts: &[],
            targets: &[],
            marker: Marker::default(),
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

    /// Sets the count of columns. The panel uses fewer columns when this count
    /// does not fit. A panel with no stated count uses as many columns as fit.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = Some(columns);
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
}

/// The width of one part of a cell, before the cell shares its spare cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// A label or a value. The width is fixed.
    Fixed(u16),
    /// A chart. The charts share the cells that remain.
    Chart,
}

/// Returns the width of a cell that holds each part at its smallest width.
///
/// The width counts the charts only when `charts` is true.
fn needed_width(slots: &[Slot], charts: bool) -> u16 {
    let mut total: u32 = 0;
    let mut count: u32 = 0;
    for slot in slots {
        match slot {
            Slot::Fixed(width) => total += u32::from(*width),
            Slot::Chart if charts => total += u32::from(MIN_CHART),
            Slot::Chart => continue,
        }
        count += 1;
    }
    let gaps = count.saturating_sub(1) * u32::from(PART_GAP);
    u16::try_from(total + gaps).unwrap_or(u16::MAX)
}

/// Returns the width of each part in a cell of `cell` cells.
///
/// The charts share the cells that remain in equal parts. The first charts take
/// the cells that do not divide, so two charts differ by one cell at most. A
/// part that the cell drops has the width `None`.
fn spread_widths(slots: &[Slot], charts: bool, cell: u16) -> Vec<Option<u16>> {
    let kept = slots
        .iter()
        .filter(|slot| charts || matches!(slot, Slot::Fixed(_)))
        .count();
    let fixed: u32 = slots
        .iter()
        .map(|slot| match slot {
            Slot::Fixed(width) => u32::from(*width),
            Slot::Chart => 0,
        })
        .sum();
    let gaps = kept.saturating_sub(1) as u32 * u32::from(PART_GAP);
    let rest = u32::from(cell).saturating_sub(fixed + gaps);
    let chart_count = if charts {
        slots.iter().filter(|s| matches!(s, Slot::Chart)).count() as u32
    } else {
        0
    };
    let each = rest.checked_div(chart_count).unwrap_or(0);
    let extra = rest.checked_rem(chart_count).unwrap_or(0);
    let mut seen = 0;
    slots
        .iter()
        .map(|slot| match slot {
            Slot::Fixed(width) => Some(*width),
            Slot::Chart if charts => {
                let width = each + u32::from(seen < extra);
                seen += 1;
                Some(u16::try_from(width).unwrap_or(u16::MAX))
            }
            Slot::Chart => None,
        })
        .collect()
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

/// The data that one render reads.
struct Join<'a> {
    /// The value of the label and the first series of that value, for each cell.
    keys: Vec<(&'a str, &'a Field)>,
    /// For each part, the series of its target by the value of the label.
    series: Vec<HashMap<&'a str, &'a Field>>,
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
                    for field in frame.numeric_fields() {
                        if let Some(key) = field.labels.get(by) {
                            map.entry(key.as_str()).or_insert(field);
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
}

impl Texts {
    /// Reads the labels and the fixed widths of the parts.
    fn new(join: &Join<'_>, parts: &[GridPart<'_>]) -> Self {
        let mut labels = Vec::with_capacity(parts.len());
        let mut slots = Vec::with_capacity(parts.len());
        for (index, part) in parts.iter().enumerate() {
            match part {
                GridPart::Label { pattern } => {
                    let texts: Vec<String> = join
                        .keys
                        .iter()
                        .map(|(key, field)| {
                            legend::render(pattern, field).unwrap_or_else(|| (*key).to_string())
                        })
                        .collect();
                    let width = texts.iter().map(|t| display_width(t)).max().unwrap_or(0);
                    slots.push(Slot::Fixed(u16::try_from(width).unwrap_or(u16::MAX)));
                    labels.push(texts);
                }
                GridPart::Chart { .. } => {
                    slots.push(Slot::Chart);
                    labels.push(Vec::new());
                }
                GridPart::Value { options, width, .. } => {
                    let unit = join.keys.iter().find_map(|(key, _)| {
                        join.series[index]
                            .get(key)
                            .and_then(|field| options.unit_for(&field.config))
                    });
                    let width = width.map_or_else(|| default_value_width(unit), |w| w.max(1));
                    slots.push(Slot::Fixed(width));
                    labels.push(Vec::new());
                }
            }
        }
        Self { labels, slots }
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
            let field = join.series[part_index].get(key).copied();
            match part {
                GridPart::Label { .. } => {
                    let text = texts.labels[part_index][index].as_str();
                    buf.set_stringn(area.x, area.y, text, usize::from(width), self.theme.text);
                }
                GridPart::Chart {
                    min,
                    max,
                    thresholds,
                    ..
                } => {
                    self.draw_chart(field, *min, *max, thresholds, chart_number, area, buf);
                    chart_number += 1;
                }
                GridPart::Value { options, .. } => {
                    self.draw_value(field, options, area, buf);
                }
            }
            x = x.saturating_add(width).saturating_add(PART_GAP);
        }
    }

    /// Draws one chart. The chart takes the colour of the threshold that the
    /// last number reaches, and otherwise the colour of its place in the cell.
    #[allow(clippy::too_many_arguments)]
    fn draw_chart(
        &self,
        field: Option<&Field>,
        min: Option<f64>,
        max: Option<f64>,
        thresholds: &[Threshold],
        number: usize,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let Some(field) = field else {
            return;
        };
        let points = field.values.as_f64().unwrap_or(&[]);
        let series = self.theme.series_color(number);
        let color = match latest(points) {
            Some(value) => PanelOptions {
                thresholds,
                ..PanelOptions::default()
            }
            .color_for(value, &field.config, None, self.theme, series),
            None => series,
        };
        SmallChart::new(points)
            .min(min)
            .max(max)
            .color(color)
            .marker(self.marker)
            .absent_style(self.theme.muted)
            .render(area, buf);
    }

    /// Draws one value at the right of its area. The symbol `MISSING` stands
    /// in the place of a number that is not there, and of a number that does
    /// not fit.
    fn draw_value(
        &self,
        field: Option<&Field>,
        options: &PanelOptions<'_>,
        area: Rect,
        buf: &mut Buffer,
    ) {
        let width = usize::from(area.width);
        let shown = field.and_then(|field| {
            let value = latest(field.values.as_f64().unwrap_or(&[]))?;
            let full = options.text(value, &field.config);
            let shorter = shorter_texts(value, options.format_for(&field.config), &full);
            let text = cell_text(&full, &shorter, width, true)?;
            let fallback = self.theme.text.fg.unwrap_or(Color::Reset);
            let color = options.color_for(value, &field.config, None, self.theme, fallback);
            Some((text, self.theme.text.fg(color)))
        });
        let (text, style): (String, Style) =
            shown.unwrap_or_else(|| (MISSING.to_string(), self.theme.muted));
        let pad = width.saturating_sub(display_width(&text));
        // The pad is under 65,536 because the width is a `u16`.
        let x = area.x.saturating_add(pad as u16);
        buf.set_stringn(x, area.y, &text, width - pad, style);
    }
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
        let block = panel_block(self.title, self.theme, self.focused);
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
        let plan_with = |charts: bool| {
            cells::plan(&cells::Request {
                area: inner,
                count: join.keys.len(),
                min_width: needed_width(&texts.slots, charts),
                height: 1,
                gap: CELL_GAP,
                order: self.order,
                columns: self.columns,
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
        for (index, cell) in plan.cells.iter().enumerate() {
            self.draw_cell(&join, &texts, charts, *cell, index, buf);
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

    /// Returns the five parts of the example in the brief. The unit of the heat
    /// is a unit that has no rule of its own, so it takes the width 6.
    fn example(thresholds: &[Threshold]) -> Vec<GridPart<'_>> {
        vec![
            GridPart::Label {
                pattern: "C{{core}}",
            },
            GridPart::Chart {
                target: "load",
                min: Some(0.0),
                max: Some(100.0),
                thresholds,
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
            },
            GridPart::Chart {
                target: "heat",
                min: Some(30.0),
                max: Some(100.0),
                thresholds: &[],
            },
            GridPart::Value {
                target: "heat",
                options: PanelOptions {
                    unit: Some("degrees"),
                    ..PanelOptions::default()
                },
                width: None,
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
        let buf = grid(8, GridOrder::Rows, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[
                &["C0", "C1", "C2", "C3"],
                &["C4", "C5", "C6", "C7"],
                &[],
                &[],
            ])
        );
    }

    #[test]
    fn column_order_fills_every_row_before_it_starts_the_next_column() {
        let buf = grid(8, GridOrder::Columns, 110, 6);
        assert_eq!(
            label_rows(&buf),
            strings(&[&["C0", "C4"], &["C1", "C5"], &["C2", "C6"], &["C3", "C7"]])
        );
    }

    #[test]
    fn sixteen_cells_in_row_order_fill_four_columns() {
        let buf = grid(16, GridOrder::Rows, 110, 8);
        assert_eq!(
            label_rows(&buf),
            strings(&[
                &["C0", "C1", "C2", "C3"],
                &["C4", "C5", "C6", "C7"],
                &["C8", "C9", "C10", "C11"],
                &["C12", "C13", "C14", "C15"],
                &[],
                &[],
            ])
        );
    }

    #[test]
    fn sixteen_cells_in_column_order_fill_the_height_first() {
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
            .columns(2)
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
            .columns(9)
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
        let two = label_rows(&grid(2, GridOrder::Rows, 52, 4));
        assert_eq!(two[0], ["C0", "C1"]);
        let one = label_rows(&grid(2, GridOrder::Rows, 51, 4));
        assert_eq!(one[0], ["C0"]);
        let row = &rows(&grid(2, GridOrder::Rows, 52, 4))[1];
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
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: Some(30),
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
        let buf = draw(&panel, 110, 4);
        assert_eq!(label_rows(&buf), strings(&[&["C0", "C1", "C2", "C3"], &[]]));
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
        let out = rows(&draw(&panel, 110, 4));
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
        let skel = skeleton(&draw(&panel, 80, 4));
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
            },
            GridPart::Chart {
                target: "load",
                min: None,
                max: None,
                thresholds: &thresholds,
            },
            GridPart::Chart {
                target: "heat",
                min: None,
                max: None,
                thresholds: &[],
            },
        ];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        let skel = skeleton(&draw(&panel, 40, 4));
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
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: None,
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
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions::default(),
                width: None,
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
        assert!(skel[3].contains("C10 "), "{skel:?}");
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
            },
            GridPart::Value {
                target: "load",
                options: PanelOptions {
                    unit: Some("percent"),
                    ..PanelOptions::default()
                },
                width: Some(8),
            },
            GridPart::Label { pattern: "|" },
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
            },
            GridPart::Label { pattern: "|" },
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
    fn a_chart_takes_the_colour_of_the_threshold_that_its_last_number_reaches() {
        let theme = Theme::default();
        // The first chart of the cell spans the cells 4 to 12.
        assert_eq!(chart_color(&one_cell(90.0), 1, 4, 12), Some(theme.critical));
        assert_eq!(chart_color(&one_cell(70.0), 1, 4, 12), Some(theme.warning));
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
            buf[(at, 1)].fg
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
        }];
        let theme = Theme::default();
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .columns(1)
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
        use thunderbox_core::{Part, PartKind};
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
            bits: None,
            width: None,
            thresholds: Vec::new(),
        };
        let label = Part {
            text: Some("C{{core}}".into()),
            ..blank.clone()
        };
        assert_eq!(
            GridPart::from_part(&label),
            GridPart::Label {
                pattern: "C{{core}}"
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
            }
        );
    }
}
