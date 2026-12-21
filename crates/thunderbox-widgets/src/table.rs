//! The sheet, its layout, and the row rule of the table panel.
//!
//! The module `sheet_panel` holds the struct of the panel. The table panel and
//! the top panel both call [`draw_sheet`], so they share one layout.
//!
//! The table panel draws every value of the frames, as a table of rows and
//! columns. It shows the values themselves. It does not turn a column of
//! numbers into one number, so it ignores the step in the panel settings.
//!
//! A time series holds more rows than a panel can show. A person wants the most
//! recent rows. The panel therefore shows the last rows that fit. It keeps them
//! in the order of the data, so the newest row sits at the bottom. The panel
//! gives one row to the header, and it gives every other row to the data.
//!
//! Two frames can hold a different number of rows. The panel puts the last row
//! of each frame at the bottom. A frame that holds fewer rows therefore shows
//! its own most recent values. The panel fills the rows above those values with
//! the symbol of a value that is not there.

use std::collections::BTreeMap;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Alignment, Constraint, Rect};
use ratatui_core::style::{Color, Modifier, Style};
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use ratatui_widgets::block::Block;
use ratatui_widgets::table::{Cell, Row, Table};
use thunderbox_core::{Field, Frame, Values};

use crate::order::{SortKey, compare_in, key_of, largest_first};
use crate::panel::clip;
use crate::scroll::{RowPlace, first_row};
use crate::sheet_panel::Selected;
use crate::smallchart::bounds_of;
use crate::{ClockZone, MISSING, NumberFormat, PanelOptions, Theme};

/// The smallest width that the panel gives to a column.
///
/// A reader can read almost nothing in a narrower column, because the panel
/// adds one full stop to a text that it cut. Four cells hold a short number
/// such as `1.5K`, or three letters of a name. The panel therefore drops a
/// column on the right before it makes a column narrower than this width.
pub(crate) const MIN_COLUMN: usize = 4;

/// The number of cells that the panel leaves between two columns.
pub(crate) const COLUMN_GAP: usize = 1;

/// One cell of the table, and the style that the panel draws it with.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    /// The text that the panel draws.
    pub(crate) text: String,
    /// The style that the panel draws the text with.
    pub(crate) style: Style,
    /// The shorter texts of the same number, from the most decimal places to
    /// the fewest.
    ///
    /// The panel draws the first of these texts that fits the column, when
    /// `text` does not fit. The list is empty for a text, a time, a bool, a
    /// value that is not there, and an identifier. The panel rounds none of
    /// them.
    pub(crate) shorter: Vec<String>,
    /// The style that the panel draws the unit of a number with. The unit
    /// takes the style of the number when the panel states `unit_color`, and
    /// the style of plain text otherwise. The field holds `style` for an entry
    /// that is not a number.
    pub(crate) unit_style: Style,
    /// The length in bytes of the number part of each text of the entry. The
    /// first item belongs to `text`, and the next items belong to `shorter`, in
    /// the same order. The rest of a text, after that length, is the unit.
    ///
    /// The list is empty for an entry that is not a number, and for an
    /// identifier. The panel then draws the whole text in `style`.
    pub(crate) number_bytes: Vec<usize>,
}

/// One column of the table.
#[derive(Debug, Clone)]
pub(crate) struct Column {
    /// The text of the header.
    pub(crate) header: String,
    /// One entry for each row that the panel shows.
    pub(crate) entries: Vec<Entry>,
    /// This field is `true` for a column of numbers. The panel puts such a
    /// column at the right, and it never cuts a number of such a column.
    pub(crate) right: bool,
    /// This field is `true` for a column that the dashboard file keeps at the
    /// left. The panel then puts a column of numbers at the left, and it still
    /// never cuts a number.
    pub(crate) left: bool,
    /// This field is `true` for a column of text that the data source puts at
    /// the right, with the field `align_right` of its configuration. The panel
    /// puts its header and its values at the right, and it cuts its text as it
    /// cuts any text.
    pub(crate) align_right: bool,
    /// The number of cells that the column takes, or `None` for a column that
    /// shares the rest of the panel.
    pub(crate) width: Option<usize>,
    /// The weight of the column when it shares the rest of the panel. A fixed
    /// column ignores it. A weight of 0 counts as 1.
    pub(crate) flex: usize,
    /// This field is `true` for the column that puts the rows in order.
    ///
    /// [`draw_sheet`] then draws a line under the header of that column, and
    /// an arrow beside it. A reader therefore sees which column gives the
    /// order. The table panel keeps the order of the data until a person
    /// presses a key of the sort. Until then, it sets the field on no column.
    pub(crate) sorted: bool,
    /// This field is `true` for a column that a key of the sort can select.
    ///
    /// The header of such a column keeps one cell for the arrow, and the
    /// header of the column that gives the order keeps it too. The cell stays
    /// empty while the column gives no order. No header therefore moves when
    /// the order moves to another column. ADR 0188 in `docs/contributor/adr`
    /// records the rule.
    pub(crate) sortable: bool,
    /// This field is `true` for a column that puts its largest value first.
    /// The arrow is then `▼`. A column that puts its text in the order from A to Z
    /// draws `▲`. The module `order` states the direction of each column.
    pub(crate) largest_first: bool,
}

/// Returns the weight that a column states for its share of the free room.
///
/// A column that states no weight has the weight 1. A weight of 0 also becomes
/// 1, because a column of no share would show nothing.
pub(crate) fn weight_of(config: &thunderbox_core::FieldConfig) -> usize {
    usize::try_from(config.flex.unwrap_or(1))
        .unwrap_or(usize::MAX)
        .max(1)
}

/// Returns the number of cells that a text needs on a terminal.
///
/// One character can need two cells. A Chinese character is an example. A mark
/// that joins the character before it needs no cell. The panel measures a text
/// with the rule that the terminal uses. A column therefore holds the whole
/// text that the panel gives it.
pub(crate) fn display_width(text: &str) -> usize {
    Span::raw(text).width()
}

/// Returns the text, cut to `width` cells.
///
/// The function puts one full stop at the end of a text that it cut. A reader
/// therefore sees that the text goes on.
///
/// The shared function `clip` counts one character as one cell. That count is
/// right for a text in which each character needs one cell. This function calls
/// the shared function for such a text. It counts the cells itself for every
/// other text, because the terminal cuts a text by that measure.
fn clip_cells(text: &str, width: usize) -> String {
    let cells = display_width(text);
    if cells == text.chars().count() {
        return clip(text, width);
    }
    if width == 0 {
        return String::new();
    }
    if cells <= width {
        return text.to_string();
    }
    if width == 1 {
        return ".".to_string();
    }
    let mut kept = String::new();
    let mut used = 0;
    for c in text.chars() {
        let mut buffer = [0u8; 4];
        let need = display_width(c.encode_utf8(&mut buffer));
        if used + need > width - 1 {
            break;
        }
        kept.push(c);
        used += need;
    }
    kept.push('.');
    kept
}

/// The table that the panel draws.
#[derive(Debug, Clone)]
pub(crate) struct Sheet {
    /// The columns, in the order of the frames and then of the fields.
    pub(crate) columns: Vec<Column>,
    /// The number of rows that the panel shows. Every column holds this number
    /// of entries.
    pub(crate) rows: usize,
}

impl Sheet {
    /// Keeps each column at the left when its header is one of `headers`.
    ///
    /// A name that matches no header has no effect. The panel compares each
    /// name with the text that the header shows. That text can include the name
    /// of the frame and a full stop.
    pub(crate) fn keep_left(&mut self, headers: &[String]) {
        for column in &mut self.columns {
            column.left = headers.contains(&column.header);
        }
    }
}

impl Sheet {
    /// Marks each column that a key of the sort can select.
    ///
    /// The value `None` marks every column. A list marks each column whose
    /// header the list holds, and an empty list marks no column. The panel
    /// compares each name with the text that the header shows, as
    /// [`Sheet::keep_left`] does.
    pub(crate) fn mark_sortable(&mut self, headers: Option<&[String]>) {
        for column in &mut self.columns {
            column.sortable = headers.is_none_or(|list| list.contains(&column.header));
        }
    }
}

impl Sheet {
    /// Replaces the width of each column that `widths` names.
    ///
    /// The panel compares each name with the text that the header shows, as
    /// [`Sheet::keep_left`] does. A column that `widths` does not name keeps the
    /// width that its data source states. A width of 0 becomes 1, because a
    /// column of no cell shows nothing.
    pub(crate) fn fix_widths(&mut self, widths: &BTreeMap<String, u16>) {
        for column in &mut self.columns {
            if let Some(width) = widths.get(&column.header) {
                column.width = Some(usize::from(*width));
            }
            column.width = column.width.map(|width| width.max(1));
        }
    }
}

/// Returns the text without a control character.
///
/// A data source can return a text that holds a line break. Such a character
/// would damage the row that the panel draws. The function puts one space in
/// the place of each such character.
pub(crate) fn plain(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Returns the cell that stands for a value that is not there.
pub(crate) fn missing_entry(theme: &Theme) -> Entry {
    Entry {
        text: MISSING.to_string(),
        style: theme.muted,
        shorter: Vec::new(),
        unit_style: theme.muted,
        number_bytes: Vec::new(),
    }
}

/// Returns the shorter texts of a number, from the most decimal places to the
/// fewest.
///
/// The function joins the number and the unit of each item that
/// [`shorter_pieces`] returns. [`shorter_pieces`] states the rule. The panels
/// call that function, and the tests of the texts call this function.
///
/// The `decimals` argument of the format is the number of decimal places that
/// the panel asks for. The format writes at most two places when `decimals` is
/// `None`.
#[cfg(test)]
pub(crate) fn shorter_texts(value: f64, format: NumberFormat<'_>, full: &str) -> Vec<String> {
    shorter_pieces(value, format, display_width(full))
        .into_iter()
        .map(|(number, unit)| format!("{number}{unit}"))
        .collect()
}

/// Returns the shorter forms of a number, each as a number and a unit, from
/// the most decimal places to the fewest.
///
/// The function writes the number again with one decimal place fewer at each
/// step, down to no decimal place. It calls [`NumberFormat::parts`] for each
/// form. The format therefore decides how a number rounds, and which letter of
/// the scale it takes. The number 999.9K becomes `1M` with no decimal place. The
/// function keeps a form only when it needs fewer cells than the form before
/// it. The list is therefore empty for a number that has no shorter form.
///
/// The `full_width` argument is the width in cells of the text that no decimal
/// place has left out.
///
/// A format that reads no decimal place, such as the unit `duration`, has no
/// shorter form. The function then returns the empty list at once, and it
/// makes no allocation (ADR 0176 and ADR 0189 in `docs/contributor/adr`).
pub(crate) fn shorter_pieces(
    value: f64,
    format: NumberFormat<'_>,
    full_width: usize,
) -> Vec<(String, String)> {
    if !format.reads_decimals() {
        return Vec::new();
    }
    let most = format.decimals.unwrap_or(2);
    let mut kept: Vec<(String, String)> = Vec::new();
    let mut width = full_width;
    for places in (0..most).rev() {
        let (number, unit) = NumberFormat {
            decimals: Some(places),
            ..format
        }
        .parts(value);
        let cells = display_width(&number) + display_width(&unit);
        if cells < width {
            width = cells;
            kept.push((number, unit));
        }
    }
    kept
}

/// Returns the cell of one column at one row.
///
/// The function returns the symbol of a value that is not there in each of
/// these conditions:
///
/// - the column holds a hole at this row;
/// - the value is not finite;
/// - the column is shorter, and it does not reach this row.
///
/// A number takes the colour that [`PanelOptions::color_for`] returns. A
/// gradient needs the smallest and the largest number of the column, so the
/// function finds that range for a panel that states a gradient.
///
/// A cell of a time column holds the time of day on the clock `clock`.
pub(crate) fn entry(
    field: &Field,
    row: usize,
    options: &PanelOptions<'_>,
    theme: &Theme,
    clock: ClockZone<'_>,
) -> Entry {
    let missing = || missing_entry(theme);
    let plain_entry = |text: String| Entry {
        text,
        style: theme.text,
        shorter: Vec::new(),
        unit_style: theme.text,
        number_bytes: Vec::new(),
    };
    match &field.values {
        Values::Time(values) => match values.get(row) {
            Some(t) => plain_entry(clock.time(*t)),
            None => missing(),
        },
        Values::F64(values) => match values.get(row).copied().flatten().filter(|v| v.is_finite()) {
            Some(v) => {
                let fallback = theme.text.fg.unwrap_or(Color::Reset);
                // Only a gradient reads the range of the column, so a panel
                // with no gradient does not pay for it.
                let data = options.gradient.and_then(|_| bounds_of(values));
                let color = options.color_for(v, &field.config, data, theme, fallback);
                let (number, unit) = options.text_parts(v, &field.config);
                let text = format!("{number}{unit}");
                let (shorter, number_bytes) = if field.config.identifier {
                    (Vec::new(), Vec::new())
                } else {
                    let pieces =
                        shorter_pieces(v, options.format_for(&field.config), display_width(&text));
                    let bytes = std::iter::once(number.len())
                        .chain(pieces.iter().map(|(number, _)| number.len()))
                        .collect();
                    let texts = pieces
                        .into_iter()
                        .map(|(number, unit)| format!("{number}{unit}"))
                        .collect();
                    (texts, bytes)
                };
                let style = theme.text.fg(color);
                Entry {
                    text,
                    style,
                    shorter,
                    unit_style: options.unit_style(style, theme.text),
                    number_bytes,
                }
            }
            None => missing(),
        },
        Values::Str(values) => match values.get(row).and_then(Option::as_ref) {
            Some(text) => plain_entry(plain(text)),
            None => missing(),
        },
        Values::Bool(values) => match values.get(row).copied().flatten() {
            Some(true) => plain_entry("true".to_string()),
            Some(false) => plain_entry("false".to_string()),
            None => missing(),
        },
    }
}

/// Returns the settings of one column, with the range of the gradient that
/// the field `ranges` gives that column.
///
/// The entry of the header `header` replaces the `min` and the `max` of the
/// options. [`PanelOptions::bounds_for`] then reads that range before the
/// range of the data source and the numbers of the column. A header that
/// `ranges` does not name keeps the options as they are. ADR 0208 in
/// `docs/contributor/adr` records the rule.
pub(crate) fn with_range<'o>(
    options: &PanelOptions<'o>,
    ranges: Option<&BTreeMap<String, [f64; 2]>>,
    header: &str,
) -> PanelOptions<'o> {
    match ranges.and_then(|ranges| ranges.get(header)) {
        Some([low, high]) => PanelOptions {
            min: Some(*low),
            max: Some(*high),
            ..*options
        },
        None => *options,
    }
}

/// Returns the header of each column of a table panel, in the order of the
/// frames and then of the fields.
///
/// The header of a column is the display name of the field. The function puts
/// the name of the frame and a full stop in front of that name when more than
/// one frame holds a column. Two fields that carry the same name therefore
/// stay apart.
pub(crate) fn headers_of(frames: &[Frame]) -> Vec<String> {
    let named = frames.iter().filter(|f| !f.fields.is_empty()).count() > 1;
    frames
        .iter()
        .flat_map(|frame| {
            frame
                .fields
                .iter()
                .map(move |field| header_of(frame, field, named))
        })
        .collect()
}

/// Returns the header of one field of a table panel. [`headers_of`] states
/// the rule.
fn header_of(frame: &Frame, field: &Field, named: bool) -> String {
    let name = field.display_name();
    let header = match &frame.name {
        Some(frame_name) if named => format!("{frame_name}.{name}"),
        _ => name,
    };
    plain(&header)
}

/// The rows of a table panel, in the order that the panel draws them.
enum Rows<'f> {
    /// The order of the data, from this row of the sheet.
    Data(usize),
    /// The order of one column. Each item holds the key of the row and the
    /// row of the sheet.
    Sorted(Vec<(SortKey<'f>, usize)>),
}

impl Rows<'_> {
    /// Returns the row of the sheet that the panel draws at the place `n`.
    fn at(&self, n: usize) -> usize {
        match self {
            Self::Data(first) => first + n,
            Self::Sorted(places) => places[n].1,
        }
    }
}

/// Returns the table that the panel draws.
///
/// The function builds one column for each field of each frame, in the order of
/// the frames and then of the fields. [`headers_of`] states the header of each
/// column.
///
/// The longest frame states the number of rows. The function puts the last row
/// of each frame at the bottom. A frame that holds fewer rows therefore shows
/// its own most recent values. The rows above those values hold the symbol of a
/// value that is not there. A short column inside a frame keeps the place of
/// the row that it holds. The other columns of that frame describe the same
/// rows, so the column must not move.
///
/// The `limit` argument states how many rows the panel can show. The argument
/// `place` states where the view stands. With no `sort`, the default place
/// is the last `limit` rows, in the order of the data. A place that a person
/// chose holds the time of its first row, as [`anchor_times`] states.
///
/// The argument `sort` names the header of the column that a person chose with
/// a key. The function then puts the rows of the sheet in order by that
/// column, as the module `order` states. The value `reversed = true` puts
/// those rows in the reverse order (ADR 0202 in `docs/contributor/adr`). The
/// order of the data has no reverse order. The default place is then the first
/// `limit` rows of that order, and a place that a person chose holds its
/// position in the order. A header that no column shows has no effect. ADR
/// 0188 in `docs/contributor/adr` records the order.
///
/// The function builds the rows of the view only, and it counts the rows
/// above and below the view. ADR 0194 in `docs/contributor/adr` records the
/// place and the counts.
///
/// The function returns `None` when the frames hold no column, or when every
/// column holds no row. The panel then reports that it holds no data.
#[allow(clippy::too_many_arguments)]
pub(crate) fn collect(
    frames: &[Frame],
    sort: Option<&str>,
    reversed: bool,
    place: RowPlace,
    options: &PanelOptions<'_>,
    ranges: Option<&BTreeMap<String, [f64; 2]>>,
    theme: &Theme,
    limit: usize,
    clock: ClockZone<'_>,
) -> Option<Selected> {
    let total = frames.iter().map(Frame::len).max().unwrap_or(0);
    if total == 0 {
        return None;
    }
    let rows = total.min(limit);
    let named = frames.iter().filter(|f| !f.fields.is_empty()).count() > 1;

    // The field of each column, the offset of its frame, and its header. The
    // frame ends at the last row of the panel. A frame that holds fewer rows
    // therefore starts later than the longest frame. The function walks the
    // fields again for each use, so the order of the data keeps no list of
    // them. ADR 0176 in docs/contributor/adr holds the count of the
    // allocations of a frame.
    let fields = || {
        frames.iter().flat_map(move |frame| {
            let offset = total.saturating_sub(frame.len());
            frame
                .fields
                .iter()
                .map(move |field| (field, offset, header_of(frame, field, named)))
        })
    };
    let key = sort.and_then(|name| fields().position(|(.., header)| header == name));
    let key_field = key.and_then(|k| fields().nth(k));

    let order = match key_field {
        None => Rows::Data(first_row(place, total, rows, true, anchor_times(frames))),
        Some((field, offset, _)) => {
            let direction = largest_first(&field.values);
            let mut places: Vec<(SortKey<'_>, usize)> = (0..total)
                .map(|row| {
                    let value = match row.checked_sub(offset) {
                        Some(index) => key_of(Some(field), index, direction),
                        None => SortKey::Missing,
                    };
                    (value, row)
                })
                .collect();
            // `sort_by` is a stable sort, so two rows that hold the same value
            // keep the order of the data.
            places.sort_by(|a, b| compare_in(&a.0, &b.0, reversed));
            // The view keeps its place by the position in the order (ADR
            // 0194 in docs/contributor/adr).
            let first = first_row(place, total, rows, false, None);
            places.truncate(first + rows);
            places.drain(..first);
            Rows::Sorted(places)
        }
    };

    let columns = fields()
        .enumerate()
        .map(|(index, (field, offset, header))| {
            // Each column takes the range of its own entry of the field
            // `ranges` (ADR 0208 in docs/contributor/adr).
            let settings = with_range(options, ranges, &header);
            Column {
                header,
                entries: (0..rows)
                    .map(|n| match order.at(n).checked_sub(offset) {
                        Some(row) => entry(field, row, &settings, theme, clock),
                        None => missing_entry(theme),
                    })
                    .collect(),
                right: matches!(field.values, Values::F64(_)),
                left: false,
                align_right: field.config.align_right,
                width: field.config.width.map(|w| usize::from(w).max(1)),
                flex: weight_of(&field.config),
                sorted: key == Some(index),
                sortable: true,
                // The arrow of a reversed order points the other way.
                largest_first: largest_first(&field.values) != (reversed && key == Some(index)),
            }
        })
        .collect();
    let (above, data_order) = match &order {
        Rows::Data(first) => (*first, true),
        Rows::Sorted(_) => (first_row(place, total, rows, false, None), false),
    };
    Some(Selected {
        sheet: Sheet { columns, rows },
        above,
        below: total - above - rows,
        data_order,
    })
}

/// Returns the time of each row of a table panel in the order of the data.
///
/// The function reads the first time column of the first frame that holds
/// every row. That frame starts at the first row of the sheet. The time at a
/// position is therefore the time of the row of the sheet at that position. The
/// function returns `None` when no such frame holds a time column of every
/// row. A table panel then holds its place by the position of the row (ADR
/// 0194 in docs/contributor/adr).
pub(crate) fn anchor_times(frames: &[Frame]) -> Option<&[i64]> {
    let total = frames.iter().map(Frame::len).max()?;
    frames
        .iter()
        .filter(|frame| frame.len() == total)
        .flat_map(|frame| frame.fields.iter())
        .find_map(|field| match &field.values {
            Values::Time(times) if times.len() == total => Some(times.as_slice()),
            _ => None,
        })
}

/// Returns the width of each column that shares `room` cells, in the ratio of
/// the weights.
///
/// The function takes one gap of [`COLUMN_GAP`] cells out of the room for each
/// pair of columns. It divides the rest in the ratio of `weights`, and it
/// rounds each share down. A few cells can remain. The columns from the left
/// take one more cell each, until no cell remains. The widths and the gaps
/// therefore fill the room exactly. Equal weights give equal shares, and two
/// shares then differ by one cell at the most.
///
/// The function reads the weights and the room alone. It never reads the text
/// of a cell or of a header. The list is empty when `weights` is empty.
fn weighted_widths(weights: &[usize], room: usize) -> Vec<usize> {
    if weights.is_empty() {
        return Vec::new();
    }
    let cells = room.saturating_sub((weights.len() - 1) * COLUMN_GAP);
    let total: usize = weights.iter().sum::<usize>().max(1);
    let mut widths: Vec<usize> = weights.iter().map(|w| cells * w / total).collect();
    let extra = cells - widths.iter().sum::<usize>();
    for width in widths.iter_mut().take(extra) {
        *width += 1;
    }
    widths
}

/// Returns one cell of the table.
///
/// The function puts a number at the right of its column, because a reader
/// compares a column of numbers by its last digit. It puts every other value at
/// the left.
fn cell(text: String, style: Style, right: bool) -> Cell<'static> {
    let alignment = if right {
        Alignment::Right
    } else {
        Alignment::Left
    };
    Cell::new(Line::from(Span::styled(text, style)).alignment(alignment))
}

/// The arrow beside the header of a column that puts its largest value first.
pub(crate) const DESCENDING: &str = "\u{25bc}";

/// The arrow beside the header of a column that puts its text in the order from
/// A to Z.
pub(crate) const ASCENDING: &str = "\u{25b2}";

/// Returns the cell of the header of one column, in a column of `width` cells.
///
/// The header of the column that gives the order carries a line under its
/// text. A column that a key of the sort can select, and the column that gives
/// the order, keep one cell for an arrow. The text then takes one cell fewer.
/// The arrow is [`DESCENDING`] for a column that puts its largest value first,
/// and [`ASCENDING`] for a column of text. The cell holds a space while the
/// column gives no order. The cell stands at the side of the text that faces
/// the middle of the column: after a text at the left, and before a text at
/// the right. The text therefore keeps its cells when the order moves, and a
/// header at the right still ends at the last digit of its numbers. ADR 0188
/// in `docs/contributor/adr` records the rule.
fn header_cell(column: &Column, width: usize, theme: &Theme, right: bool) -> Cell<'static> {
    let style = if column.sorted {
        theme.header.add_modifier(Modifier::UNDERLINED)
    } else {
        theme.header
    };
    if !column.sortable && !column.sorted {
        return cell(clip_cells(&column.header, width), style, right);
    }
    let text = Span::styled(clip_cells(&column.header, width.saturating_sub(1)), style);
    let mark = match (column.sorted, column.largest_first) {
        (true, true) => DESCENDING,
        (true, false) => ASCENDING,
        (false, _) => " ",
    };
    let mark = Span::styled(mark, theme.header);
    let (spans, alignment) = if right {
        (vec![mark, text], Alignment::Right)
    } else {
        (vec![text, mark], Alignment::Left)
    };
    Cell::new(Line::from(spans).alignment(alignment))
}

/// Returns the text of one cell, in a column of `width` cells.
///
/// The function cuts a text that is too long, and it marks the cut with one
/// full stop. It returns `None` for a number that is too long, because the
/// panel must not cut a number. A number that lost its last digits states a
/// different number, and a reader believes that number. The caller draws the
/// symbol of a value that is not there in the place of such a number.
///
/// A number first drops decimal places. The function returns the first text of
/// `text` and `shorter` that fits the column. The text `12.3M` in a column of 4
/// cells therefore becomes `12M`. It returns `None` only when no text fits.
pub(crate) fn cell_text(
    text: &str,
    shorter: &[String],
    width: usize,
    number: bool,
) -> Option<String> {
    if number {
        return number_choice(text, shorter, width).map(|(_, chosen)| chosen.to_string());
    }
    Some(clip_cells(text, width))
}

/// Returns the first text of a number that fits `width` cells, and its place in
/// the list.
///
/// The place 0 is `text`, and the place `n` is the item `n - 1` of `shorter`.
/// A caller that knows where the number part of each text ends uses the place
/// to find the unit of the text that fits.
pub(crate) fn number_choice<'t>(
    text: &'t str,
    shorter: &'t [String],
    width: usize,
) -> Option<(usize, &'t str)> {
    std::iter::once(text)
        .chain(shorter.iter().map(String::as_str))
        .enumerate()
        .find(|(_, candidate)| display_width(candidate) <= width)
}

/// Returns the cell of a number that has a unit.
///
/// The digits take `style`, and the unit takes `unit_style`. The unit starts
/// after the first `number_bytes` bytes of the text. The text and the
/// alignment are the text and the alignment that [`cell`] gives.
fn number_cell(
    text: &str,
    number_bytes: usize,
    style: Style,
    unit_style: Style,
    right: bool,
) -> Cell<'static> {
    let alignment = if right {
        Alignment::Right
    } else {
        Alignment::Left
    };
    let (number, unit) = text.split_at(number_bytes.min(text.len()));
    let mut spans = vec![Span::styled(number.to_string(), style)];
    if !unit.is_empty() {
        spans.push(Span::styled(unit.to_string(), unit_style));
    }
    Cell::new(Line::from(spans).alignment(alignment))
}

/// The part of a sheet that a note of [`dropped_text`] counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Counted {
    /// A column that the panel dropped at the right.
    Column,
    /// A row above the view of a table panel or a top panel.
    Above,
    /// A row below the view of a table panel or a top panel.
    Below,
    /// A cell of the grid panel, which holds one row of small parts.
    Cell,
    /// A chart of the strip panel, which holds a header row and a plot.
    Chart,
}

/// Returns the text of a note that states how many columns, rows, cells, or
/// charts the panel does not show.
///
/// The table panel and the top panel draw a note about a column at the right
/// of the header row. They draw the count of the rows above the view at the
/// right of the top border. They draw the count of the rows below the view at
/// the right of the bottom border. The grid panel draws a note about a cell in
/// the last row of its area. The strip panel draws a note about a chart at the
/// right of the bottom border. A reader then knows that the panel holds more.
///
/// The function returns the complete sentence when it fits the width. It
/// returns a short form for a narrow panel: `+N` for a column, a cell, or a
/// chart, `↑N` for the rows above the view, and `↓N` for the rows below it. It
/// cuts the short form when that form does not fit either. It returns an empty
/// text for a panel that has no room for the note. ADR 0194 in
/// `docs/contributor/adr` records the counts of the rows.
pub(crate) fn dropped_text(dropped: usize, width: usize, counted: Counted) -> String {
    let (one, many) = match counted {
        Counted::Column => ("column", "columns"),
        Counted::Above | Counted::Below => ("row", "rows"),
        Counted::Cell => ("cell", "cells"),
        Counted::Chart => ("chart", "charts"),
    };
    let (long, mark) = match (counted, dropped == 1) {
        (Counted::Above, true) => ("1 row is above.".to_string(), UP_MARK),
        (Counted::Above, false) => (format!("{dropped} {many} are above."), UP_MARK),
        (Counted::Below, true) => ("1 row is below.".to_string(), DOWN_MARK),
        (Counted::Below, false) => (format!("{dropped} {many} are below."), DOWN_MARK),
        (_, true) => (format!("1 {one} does not fit."), "+"),
        (_, false) => (format!("{dropped} {many} do not fit."), "+"),
    };
    if display_width(&long) <= width {
        return long;
    }
    clip_cells(&format!("{mark}{dropped}"), width)
}

/// The mark of the short form of the count of the rows above the view.
const UP_MARK: &str = "\u{2191}";

/// The mark of the short form of the count of the rows below the view.
const DOWN_MARK: &str = "\u{2193}";

/// Returns the number of cells that the columns need at the least.
///
/// A fixed column needs its width. A flex column needs [`MIN_COLUMN`] cells.
/// Each pair of columns needs one gap. The grid panel calls this function for
/// the parts of its cells, so a table and a grid use one rule.
pub(crate) fn room_needed(fixed: &[Option<usize>]) -> usize {
    room_needed_with(fixed, &[])
}

/// Returns the number of cells that the columns need at the least, when each
/// flex column states its smallest width.
///
/// The list `minimums` holds one entry for each column. A fixed column ignores
/// its entry. A flex column with no entry needs [`MIN_COLUMN`] cells. A column
/// that needs no cell draws nothing, so it needs no gap. Each pair of the other
/// columns needs one gap.
pub(crate) fn room_needed_with(fixed: &[Option<usize>], minimums: &[usize]) -> usize {
    let widths = fixed
        .iter()
        .enumerate()
        .map(|(index, w)| w.unwrap_or_else(|| minimums.get(index).copied().unwrap_or(MIN_COLUMN)))
        .filter(|width| *width > 0);
    let (cells, count) = widths.fold((0, 0), |(cells, count), width| (cells + width, count + 1));
    cells + usize::saturating_sub(count, 1) * COLUMN_GAP
}

/// Returns the width of each column that shares `room` cells.
///
/// A fixed column takes exactly its width. The flex columns share the rest of
/// the room in equal shares, as [`weighted_widths`] states. The panel draws no
/// cell in the room that a list of fixed columns alone leaves over. That room
/// stays empty at the right of the last column.
#[cfg(test)]
fn share_widths(fixed: &[Option<usize>], room: usize) -> Vec<usize> {
    share_weighted(fixed, &[], room)
}

/// Returns the width of each column that shares `room` cells, in the ratio of
/// the weights of the flex columns.
///
/// The list `weights` holds one entry for each column. A fixed column ignores
/// its entry. A flex column with no entry takes the weight 1. The table panel
/// and the top panel give the weight that a column states with `flex`. The grid
/// panel gives the weight that a part states with `flex`.
///
/// No flex column takes fewer than [`MIN_COLUMN`] cells. A flex column whose
/// share falls below that width takes exactly [`MIN_COLUMN`] cells. The other
/// flex columns then share the rest, again in the ratio of their weights. A
/// caller that gives at least [`room_needed`] cells never takes cells that the
/// room does not hold.
pub(crate) fn share_weighted(
    fixed: &[Option<usize>],
    weights: &[usize],
    room: usize,
) -> Vec<usize> {
    share_with_minimums(fixed, weights, &[], room)
}

/// Returns the width of each column that shares `room` cells, when each flex
/// column states its smallest width.
///
/// The list `minimums` holds one entry for each column. A fixed column ignores
/// its entry. A flex column with no entry takes the smallest width
/// [`MIN_COLUMN`]. The rule has these parts:
///
/// - A fixed column takes exactly its width.
/// - The flex columns share the rest of the room in the ratio of their
///   weights. A flex column whose share falls below its smallest width takes
///   exactly that width. The other flex columns then share the rest again.
/// - A flex column with the smallest width 0 can take no cell. That column then
///   draws nothing, so it takes no gap. When such a column takes no cell, the
///   function removes it, and the other columns share the room again. The
///   column with the lowest weight leaves first. Of two columns with the same
///   weight, the column at the right leaves first.
///
/// A caller that gives at least [`room_needed_with`] cells never takes cells
/// that the room does not hold.
pub(crate) fn share_with_minimums(
    fixed: &[Option<usize>],
    weights: &[usize],
    minimums: &[usize],
    room: usize,
) -> Vec<usize> {
    let weight_of = |index: usize| weights.get(index).copied().unwrap_or(1);
    let mut present = vec![true; fixed.len()];
    loop {
        let widths = share_present(fixed, weights, minimums, &present, room);
        let leaving = (0..fixed.len())
            .filter(|i| present[*i] && fixed[*i].is_none() && widths[*i] == 0)
            .min_by_key(|i| (weight_of(*i), std::cmp::Reverse(*i)));
        match leaving {
            Some(index) => present[index] = false,
            None => return widths,
        }
    }
}

/// Returns the width of each column that shares `room` cells, when the columns
/// that `present` marks false take no cell and no gap.
///
/// The function states the rule of [`share_with_minimums`] without the last
/// part. A column that `present` marks false has the width 0.
fn share_present(
    fixed: &[Option<usize>],
    weights: &[usize],
    minimums: &[usize],
    present: &[bool],
    room: usize,
) -> Vec<usize> {
    let kept: Vec<usize> = (0..fixed.len()).filter(|i| present[*i]).collect();
    let taken: usize = kept.iter().filter_map(|i| fixed[*i]).sum();
    let rest = room.saturating_sub(taken + kept.len().saturating_sub(1) * COLUMN_GAP);
    let flex: Vec<usize> = kept
        .iter()
        .copied()
        .filter(|i| fixed[*i].is_none())
        .collect();
    let flex_weights: Vec<usize> = flex
        .iter()
        .map(|index| weights.get(*index).copied().unwrap_or(1))
        .collect();
    let smallest: Vec<usize> = flex
        .iter()
        .map(|index| minimums.get(*index).copied().unwrap_or(MIN_COLUMN))
        .collect();
    let mut shares: Vec<Option<usize>> = vec![None; flex.len()];
    loop {
        let free: Vec<usize> = (0..shares.len()).filter(|i| shares[*i].is_none()).collect();
        let frozen: usize = shares.iter().flatten().sum();
        let cells = rest.saturating_sub(frozen);
        let free_weights: Vec<usize> = free.iter().map(|i| flex_weights[*i]).collect();
        // The gaps are already out of `cells`. The call below adds them back,
        // so it gives the free columns the same cells that `cells` holds.
        let parts = weighted_widths(
            &free_weights,
            cells + free.len().saturating_sub(1) * COLUMN_GAP,
        );
        let narrow: Vec<usize> = free
            .iter()
            .zip(&parts)
            .filter(|(index, width)| **width < smallest[**index])
            .map(|(index, _)| *index)
            .collect();
        if narrow.is_empty() {
            for (index, width) in free.into_iter().zip(parts) {
                shares[index] = Some(width);
            }
            break;
        }
        for index in narrow {
            shares[index] = Some(smallest[index]);
        }
    }
    let mut widths = vec![0; fixed.len()];
    for (index, width) in kept.iter().filter_map(|i| fixed[*i].map(|w| (*i, w))) {
        widths[index] = width;
    }
    for (index, share) in flex.into_iter().zip(shares) {
        widths[index] = share.unwrap_or(0);
    }
    widths
}

/// Returns the width of each column, and the note about the columns that the
/// panel dropped.
///
/// The argument `fixed` holds one entry for each column. A column that holds a
/// width is a fixed column. A column that holds `None` is a flex column. The
/// widths depend on `fixed` and on `available` alone. The text of a cell never
/// changes a width, so a column stays where it is when the data refreshes. The
/// rule has these parts:
///
/// - The panel draws all columns when they fit. A fixed column needs its
///   width, a flex column needs [`MIN_COLUMN`] cells, and each pair of columns
///   needs one gap. A fixed column takes exactly its width. The flex columns
///   share the rest of `available` in equal parts, and the columns from the
///   left take the remainder. A panel that holds no flex column leaves the
///   spare cells empty at the right.
/// - Otherwise the panel drops columns at the right, fixed or flex. It draws
///   the largest number of columns that still leave room for one gap and for
///   the short note, such as `+3`. The flex columns among them share the rest
///   of `available` after the note.
/// - Otherwise the panel draws the first column with no note, when it fits. A
///   fixed column takes exactly its width. A flex column takes the whole of
///   `available`.
/// - The list of widths is empty otherwise. The panel then draws the border and
///   the title alone.
///
/// The caller cuts each cell to the width that this function returns.
#[cfg(test)]
fn plan_widths(fixed: &[Option<usize>], available: usize) -> (Vec<usize>, String) {
    plan_weighted(fixed, &[], available)
}

/// Returns the width of each column, and the note about the columns that the
/// panel dropped, with a weight for each flex column.
///
/// The function follows the rule of [`plan_widths`]. The flex columns share
/// the free room in the ratio of `weights`, as [`share_weighted`] states. The
/// list `weights` holds one entry for each column, and an empty list gives
/// every flex column the weight 1. The panel then draws exactly as
/// [`plan_widths`] does.
fn plan_weighted(
    fixed: &[Option<usize>],
    weights: &[usize],
    available: usize,
) -> (Vec<usize>, String) {
    let count = fixed.len();
    if count == 0 || available == 0 {
        return (Vec::new(), String::new());
    }
    if room_needed(fixed) <= available {
        return (share_weighted(fixed, weights, available), String::new());
    }
    for keep in (1..count).rev() {
        let note = format!("+{}", count - keep);
        let short = display_width(&note);
        if room_needed(&fixed[..keep]) + COLUMN_GAP + short <= available {
            let room = available - COLUMN_GAP - short;
            let note = dropped_text(count - keep, short, Counted::Column);
            return (share_weighted(&fixed[..keep], weights, room), note);
        }
    }
    if room_needed(&fixed[..1]) <= available {
        return (
            share_weighted(&fixed[..1], weights, available),
            String::new(),
        );
    }
    (Vec::new(), String::new())
}

/// Draws a sheet inside the border of a panel.
///
/// The function gives each column a width, and it drops the columns at the
/// right that have no room. It then draws the header, the rows, and the note
/// about the columns that it dropped. The table panel and the top panel both
/// call this function, so the two panels share one layout.
///
/// The function draws the border and the title alone when the width is smaller
/// than one column.
pub(crate) fn draw_sheet(
    sheet: &Sheet,
    block: Block<'_>,
    theme: &Theme,
    area: Rect,
    buf: &mut Buffer,
) {
    let inner = block.inner(area);
    let fixed: Vec<Option<usize>> = sheet.columns.iter().map(|c| c.width).collect();
    let weights: Vec<usize> = sheet.columns.iter().map(|c| c.flex).collect();
    let (widths, note) = plan_weighted(&fixed, &weights, usize::from(inner.width));
    if widths.is_empty() {
        // The panel is narrower than one column. It draws the border and the
        // title, and it draws no column.
        return block.render(area, buf);
    }
    let columns = || widths.iter().zip(&sheet.columns);
    // A number stands at the right. A column of text that states `align_right`
    // stands there too. The dashboard file can keep either at the left.
    let at_right = |column: &Column| (column.right || column.align_right) && !column.left;

    let header = Row::new(
        columns()
            .map(|(width, column)| header_cell(column, *width, theme, at_right(column)))
            .collect::<Vec<Cell<'_>>>(),
    )
    .style(theme.header);

    let rows: Vec<Row<'_>> = (0..sheet.rows)
        .map(|row| {
            Row::new(
                columns()
                    .map(|(width, column)| {
                        let Some(found) = column.entries.get(row) else {
                            return cell(String::new(), theme.text, at_right(column));
                        };
                        // A number that has a unit draws its digits and its unit
                        // in two styles. The place of the text that fits gives
                        // the end of its number part.
                        if column.right
                            && !found.number_bytes.is_empty()
                            && let Some((place, text)) =
                                number_choice(&found.text, &found.shorter, *width)
                        {
                            return number_cell(
                                text,
                                found.number_bytes[place],
                                found.style,
                                found.unit_style,
                                at_right(column),
                            );
                        }
                        match cell_text(&found.text, &found.shorter, *width, column.right) {
                            Some(text) => cell(text, found.style, at_right(column)),
                            // The number does not fit. The panel draws the
                            // symbol of a value that it cannot show.
                            None => {
                                cell(clip_cells(MISSING, *width), theme.muted, at_right(column))
                            }
                        }
                    })
                    .collect::<Vec<Cell<'_>>>(),
            )
        })
        .collect();

    let constraints: Vec<Constraint> = widths
        .iter()
        .map(|w| Constraint::Length(u16::try_from(*w).unwrap_or(u16::MAX)))
        .collect();

    Table::new(rows, constraints)
        .header(header)
        .block(block)
        .column_spacing(u16::try_from(COLUMN_GAP).unwrap_or(1))
        .render(area, buf);

    if !note.is_empty() {
        // The note sits at the right of the header row, in the cells that the
        // columns left free.
        Line::from(Span::styled(note, theme.muted))
            .alignment(Alignment::Right)
            .render(Rect { height: 1, ..inner }, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PanelData, TablePanel};
    use thunderbox_core::{FieldConfig, Scale, Threshold};

    /// Returns a list that holds one frame. The frame holds a time column and
    /// one column of numbers.
    fn frames(values: Vec<Option<f64>>) -> Vec<Frame> {
        let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
        vec![Frame::named(
            "cpu",
            vec![Field::time("time", stamps), Field::f64("usage", values)],
        )]
    }

    /// Draws the panel into a plain buffer. This test needs no terminal backend
    /// and no terminal. That fact is the promise of this crate.
    fn render(panel: &TablePanel<'_>, w: u16, h: u16) -> Buffer {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        buf
    }

    /// Draws the panel at a place inside a larger buffer, and checks that the
    /// panel wrote inside its own area only.
    ///
    /// A dashboard gives every panel one part of one buffer. A panel that
    /// writes outside its area damages the panel beside it. The buffer of the
    /// helper above hides such a fault, because ratatui drops a write that
    /// falls outside the buffer.
    fn render_beside_a_neighbour(panel: &TablePanel<'_>, w: u16, h: u16) {
        let mut sentinel = ratatui_core::buffer::Cell::default();
        sentinel.set_char('#');
        let outer = Rect::new(0, 0, w + 10, h + 10);
        let mut buf = Buffer::filled(outer, sentinel);
        let area = Rect::new(3, 4, w, h);
        panel.render(area, &mut buf);
        for y in outer.y..outer.bottom() {
            for x in outer.x..outer.right() {
                if area.contains(ratatui_core::layout::Position::new(x, y)) {
                    continue;
                }
                assert_eq!(
                    buf[(x, y)].symbol(),
                    "#",
                    "The panel wrote outside its area at the column {x} and the row {y}."
                );
            }
        }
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
        let p = TablePanel::new("CPU", PanelData::Loading, &theme);
        assert!(text(&render(&p, 30, 8)).contains("loading"));
    }

    #[test]
    fn the_panel_shows_the_text_of_an_error() {
        let theme = Theme::default();
        let p = TablePanel::new("CPU", PanelData::Error("upstream refused"), &theme);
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
        let p = TablePanel::new("CPU", PanelData::Frames(&empty), &theme);
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_reports_no_data_for_a_frame_that_holds_no_column() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_reports_no_data_for_a_column_that_holds_no_row() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64("usage", vec![])])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_draws_the_header_and_the_values() {
        let theme = Theme::default();
        let f = frames(vec![Some(10.0), Some(42.0)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        assert!(!out.contains("no data"), "The panel holds data. {out}");
        assert!(out.contains("time"), "The panel must draw a header. {out}");
        assert!(out.contains("usage"), "The panel must draw a header. {out}");
        assert!(
            out.contains("00:00:00"),
            "The panel must draw a time. {out}"
        );
        assert!(
            out.contains("00:00:01"),
            "The panel must draw a time. {out}"
        );
        assert!(out.contains("10"), "The panel must draw a number. {out}");
        assert!(out.contains("42"), "The panel must draw a number. {out}");
    }

    #[test]
    fn the_panel_shows_the_last_rows_and_puts_the_newest_row_at_the_bottom() {
        let theme = Theme::default();
        let f = frames(vec![Some(1.0), Some(2.0), Some(3.0), Some(4.0)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The panel is five cells tall. The border takes two rows, and the
        // header takes one row. Two rows of data therefore fit.
        let out = text(&render(&p, 30, 5));
        assert!(
            !out.contains("00:00:00") && !out.contains("00:00:01"),
            "The panel must drop the oldest rows. {out}"
        );
        let lines: Vec<&str> = out.lines().collect();
        assert!(
            lines[2].contains("00:00:02"),
            "The older row must sit above. {out}"
        );
        assert!(
            lines[3].contains("00:00:03"),
            "The newest row must sit at the bottom. {out}"
        );
    }

    #[test]
    fn the_panel_draws_the_header_alone_when_one_row_fits() {
        let theme = Theme::default();
        let f = frames(vec![Some(1.0)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 3));
        assert!(out.contains("usage"), "The header must stay. {out}");
        assert!(
            !out.contains("00:00:00"),
            "No row of data fits, so the panel draws none. {out}"
        );
    }

    #[test]
    fn the_panel_draws_a_column_for_each_field_of_each_frame() {
        let theme = Theme::default();
        let f = vec![
            Frame::named("a", vec![Field::f64("up", vec![Some(1.0)])]),
            Frame::named("b", vec![Field::f64("up", vec![Some(2.0)])]),
        ];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 5));
        assert!(
            out.contains("a.up") && out.contains("b.up"),
            "The name of the frame must keep two headers apart. {out}"
        );
    }

    #[test]
    fn the_panel_keeps_the_header_of_one_frame_short() {
        let theme = Theme::default();
        let f = frames(vec![Some(1.0)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 5));
        assert!(
            !out.contains("cpu.usage"),
            "One frame needs no name in front of the header. {out}"
        );
        assert!(out.contains("usage"), "{out}");
    }

    #[test]
    fn the_panel_draws_the_symbol_for_a_hole_and_for_a_value_that_is_not_finite() {
        let theme = Theme::default();
        let f = frames(vec![None, Some(f64::NAN)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        assert!(
            !out.contains("no data"),
            "The time column holds values. {out}"
        );
        assert_eq!(
            out.matches(MISSING).count(),
            2,
            "The panel must draw one symbol for each value that is not there. {out}"
        );
        assert!(
            !out.contains(" 0"),
            "The panel must never draw a zero in place of a hole. {out}"
        );
    }

    #[test]
    fn the_panel_draws_a_symbol_for_a_column_that_holds_only_holes() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64("usage", vec![None, None])])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        assert!(
            out.contains(MISSING),
            "The column holds two rows, and both are holes. {out}"
        );
        assert!(
            !out.contains("no data"),
            "The column holds two rows, so the panel draws two rows. {out}"
        );
    }

    #[test]
    fn the_panel_fills_a_short_column_with_the_symbol() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("long", vec![Some(1.0), Some(2.0)]),
            Field::f64("short", vec![Some(3.0)]),
        ])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        assert_eq!(
            out.matches(MISSING).count(),
            1,
            "The short column must show one symbol. {out}"
        );
    }

    #[test]
    fn the_panel_draws_the_words_true_and_false() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field {
            name: "up".into(),
            values: Values::Bool(vec![Some(true), Some(false), None]),
            ..Default::default()
        }])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 7));
        assert!(out.contains("true") && out.contains("false"), "{out}");
        assert!(out.contains(MISSING), "A hole keeps its symbol. {out}");
    }

    #[test]
    fn the_panel_draws_a_text_value() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field {
            name: "host".into(),
            values: Values::Str(vec![Some("alpha".into()), None]),
            ..Default::default()
        }])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        assert!(out.contains("alpha"), "{out}");
        assert!(out.contains(MISSING), "A hole keeps its symbol. {out}");
    }

    #[test]
    fn the_panel_puts_a_number_at_the_right_of_its_column() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64(
            "x",
            vec![Some(1500.0), Some(5.0)],
        )])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The widest value is four cells wide, so the column is four cells
        // wide, and the panel needs six cells with the border.
        let out = text(&render(&p, 6, 5));
        assert!(out.contains("1.5K"), "{out}");
        assert!(
            out.lines().any(|line| line.contains("   5")),
            "The panel must put the short number at the right. {out}"
        );
    }

    #[test]
    fn the_panel_reads_the_unit_of_the_panel_and_not_of_the_column() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("x", vec![Some(42.0)]).with_config(FieldConfig {
                unit: Some("bytes".into()),
                ..Default::default()
            }),
        ])];
        let options = PanelOptions {
            unit: Some("percent"),
            ..Default::default()
        };
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme).options(options);
        let out = text(&render(&p, 20, 5));
        assert!(out.contains("42%"), "The panel wins over the column. {out}");
    }

    #[test]
    fn the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_of_the_panel_and_the_column() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("x", vec![Some(1.5 * 1_048_576.0)]).with_config(FieldConfig {
                unit: Some("bytes".into()),
                short: Some(true),
                ..Default::default()
            }),
        ])];
        let draw = |options| {
            let p = TablePanel::new("mem", PanelData::Frames(&f), &theme).options(options);
            text(&render(&p, 20, 5))
        };
        let column = draw(PanelOptions::default());
        assert!(
            column.contains("1.5Mi") && !column.contains("1.5MiB"),
            "{column}"
        );
        let panel = draw(PanelOptions {
            scale: Some(Scale::Si),
            short: Some(false),
            ..Default::default()
        });
        assert!(panel.contains("1.6MB"), "{panel}");
    }

    #[test]
    fn the_panel_colours_a_number_that_reaches_a_threshold() {
        let theme = Theme::default();
        let f = frames(vec![Some(95.0)]);
        let list = [Threshold {
            value: 90.0,
            color: "critical".into(),
        }];
        let options = PanelOptions {
            thresholds: &list,
            ..Default::default()
        };
        let plain_panel = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let hot = TablePanel::new("CPU", PanelData::Frames(&f), &theme).options(options);
        let red = |buf: &Buffer| {
            buf.content
                .iter()
                .any(|c| c.fg == theme.critical && c.symbol() != " ")
        };
        assert!(
            !red(&render(&plain_panel, 30, 5)),
            "The panel names no threshold, so no cell is red."
        );
        assert!(
            red(&render(&hot, 30, 5)),
            "The value reaches the threshold, so the cell is red."
        );
    }

    #[test]
    fn the_panel_drops_a_column_that_has_no_room() {
        let theme = Theme::default();
        let fields: Vec<Field> = (0..8)
            .map(|i| Field::f64(format!("column{i}"), vec![Some(f64::from(i))]))
            .collect();
        let f = vec![Frame::new(fields)];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // Two columns of 4 cells fit. Each header keeps one cell for the
        // arrow of the order, so its text takes 3 cells.
        let out = text(&render(&p, 14, 4));
        assert!(out.contains("co."), "The first column must stay. {out}");
        assert!(
            !out.contains("column7"),
            "The last column has no room. {out}"
        );
    }

    #[test]
    fn the_panel_states_the_number_of_columns_that_it_dropped() {
        let theme = Theme::default();
        let fields: Vec<Field> = (0..500)
            .map(|i| Field::f64(format!("m{i}"), vec![Some(f64::from(i))]))
            .collect();
        let f = vec![Frame::new(fields)];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 5));
        let header = out.lines().nth(1).unwrap_or_default().to_string();
        assert!(
            header.contains('+'),
            "The panel must state the columns that it dropped. {out}"
        );
        assert!(
            header.contains("49"),
            "The note must state how many columns the panel dropped. {out}"
        );
        assert!(out.contains("m0"), "The first column must stay. {out}");
    }

    #[test]
    fn the_panel_cuts_a_text_that_is_longer_than_the_share_of_its_column() {
        let theme = Theme::default();
        let column = |name: &str, value: &str| Field {
            name: name.into(),
            values: Values::Str(vec![Some(value.into())]),
            ..Default::default()
        };
        let f = vec![Frame::new(vec![
            column("a", "x"),
            column("b", "y"),
            column("c", "hello world"),
        ])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The panel holds 14 cells inside its border. The three columns and
        // the two gaps leave 12 cells, and each column takes 4 of them. The
        // short columns hold empty cells, and the third column loses its end.
        let out = text(&render(&p, 16, 5));
        assert!(
            out.contains("hel."),
            "The third column holds four cells, and the panel cuts its text. {out}"
        );
        assert!(!out.contains("hello"), "{out}");
    }

    #[test]
    fn the_panel_draws_no_number_that_it_cannot_show_in_full() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("aaaa", vec![Some(98_765.0)]),
            Field::f64("bbbb", vec![Some(98_765.0)]),
        ])];
        let options = PanelOptions {
            unit: Some("percent"),
            decimals: Some(0),
            ..Default::default()
        };
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme).options(options);
        // Each column holds four cells, and the value needs six.
        let out = text(&render(&p, 11, 5));
        assert!(
            !out.contains("987"),
            "A number that lost its last digits states a different number. {out}"
        );
        assert_eq!(
            out.matches(MISSING).count(),
            2,
            "The panel must draw the symbol of a value that it cannot show. {out}"
        );
    }

    #[test]
    fn the_panel_gives_a_wide_character_the_cells_that_it_needs() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field {
            name: "host".into(),
            values: Values::Str(vec![Some("北京机房一号".into()), Some("東京".into())]),
            ..Default::default()
        }])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 30, 6));
        // A character that needs two cells fills the cell beside it with a
        // space. The test removes each space, and it then reads the value.
        let row = out.lines().nth(2).unwrap_or_default().replace(' ', "");
        assert!(
            row.contains("北京机房一号"),
            "Each of the six characters needs two cells, and the panel holds them. {out}"
        );
    }

    #[test]
    fn the_panel_shows_the_last_rows_of_a_frame_that_holds_fewer_rows() {
        let theme = Theme::default();
        let long: Vec<Option<f64>> = (0..100).map(|i| Some(f64::from(i))).collect();
        let f = vec![
            Frame::named("a", vec![Field::f64("v", long)]),
            Frame::named(
                "b",
                vec![Field::f64(
                    "v",
                    vec![Some(7000.0), Some(8000.0), Some(9000.0)],
                )],
            ),
        ];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The panel holds five rows of data. The short frame holds three rows,
        // and those three rows sit at the bottom.
        let out = text(&render(&p, 24, 8));
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[4].contains("7K"), "{out}");
        assert!(lines[5].contains("8K"), "{out}");
        assert!(lines[6].contains("9K"), "{out}");
        assert_eq!(
            out.matches(MISSING).count(),
            2,
            "The short frame reaches no value in the two rows above. {out}"
        );
    }

    #[test]
    fn the_panel_cuts_a_name_that_is_too_long() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64(
            "a_very_long_column_name",
            vec![Some(1.0)],
        )])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The column takes the 10 cells inside the border. The header keeps
        // one cell for the arrow of the order, so its text takes 9 cells.
        let out = text(&render(&p, 12, 4));
        assert!(
            out.contains("a_very_l."),
            "The panel must mark the name that it cut. {out}"
        );
    }

    #[test]
    fn the_panel_draws_the_border_alone_when_no_column_fits() {
        let theme = Theme::default();
        let f = frames(vec![Some(1.0)]);
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 4, 4));
        assert!(!out.contains("no data"), "The panel holds data. {out}");
        assert!(
            !out.contains("0"),
            "No column fits, so the panel draws no value. {out}"
        );
    }

    #[test]
    fn the_panel_draws_the_header_of_the_first_column_when_only_one_column_fits() {
        let theme = Theme::default();
        let f = three_text_columns("a", "b", "c");
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme);
        // The 6 inner cells hold one column of 4 cells. They hold no second
        // column, and they hold no room for the note.
        let out = text(&render(&p, 8, 5));
        let header = out.lines().nth(1).unwrap_or_default();
        assert!(
            header.contains("one"),
            "The panel draws the first header. {out}"
        );
        assert!(
            !header.contains("two") && !header.contains('+'),
            "The panel draws no second column and no note. {out}"
        );
    }

    #[test]
    fn the_panel_draws_nothing_in_a_small_area() {
        let f = frames(vec![Some(1.0), Some(2.0)]);
        let theme = Theme::default();
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        for (w, h) in [(0, 0), (1, 1), (2, 2), (2, 20), (20, 2)] {
            let out = text(&render(&p, w, h));
            assert!(out.chars().all(|c| c == ' ' || c == '\n'), "{out}");
        }
    }

    #[test]
    fn the_panel_draws_every_size_of_area_without_a_panic() {
        let theme = Theme::default();
        let long: Vec<Option<f64>> = (0..500).map(|i| Some(f64::from(i))).collect();
        let mut fields = vec![Field::time("time", (0..500).map(|i| i * 1000).collect())];
        fields.push(Field::f64("usage", long));
        fields.push(Field {
            name: "host".into(),
            values: Values::Str(vec![Some("alpha".into()); 500]),
            ..Default::default()
        });
        fields.push(Field {
            name: "up".into(),
            values: Values::Bool(vec![Some(true); 3]),
            ..Default::default()
        });
        let f = vec![
            Frame::named("first", fields),
            Frame::named("second", vec![Field::f64("empty", vec![])]),
        ];
        let p = TablePanel::new(
            "A table with a very long title",
            PanelData::Frames(&f),
            &theme,
        )
        .focused(true);
        for (w, h) in [
            (0, 0),
            (3, 3),
            (4, 3),
            (5, 3),
            (8, 4),
            (20, 3),
            (40, 12),
            (120, 40),
            (200, 1),
            (1, 200),
        ] {
            let _ = render(&p, w, h);
        }
        // Every small size follows. A panel that a person makes smaller passes
        // through each of them. The panel draws beside a neighbour at each
        // size, so that the test also finds a write outside the area.
        for w in 0..40_u16 {
            for h in 0..10_u16 {
                let _ = render(&p, w, h);
                render_beside_a_neighbour(&p, w, h);
            }
        }
    }

    #[test]
    fn the_panel_writes_no_cell_outside_its_area() {
        let theme = Theme::default();
        let f = vec![
            Frame::named(
                "first",
                vec![
                    Field::time("time", (0..40).map(|i| i * 1000).collect()),
                    Field::f64("usage", (0..40).map(|i| Some(f64::from(i))).collect()),
                ],
            ),
            Frame::named("second", vec![Field::f64("short", vec![Some(1.0)])]),
        ];
        let p = TablePanel::new("A table", PanelData::Frames(&f), &theme).focused(true);
        for (w, h) in [(3, 3), (4, 3), (8, 4), (11, 5), (20, 3), (40, 12), (45, 12)] {
            render_beside_a_neighbour(&p, w, h);
        }
    }

    #[test]
    fn collect_returns_none_for_frames_that_hold_no_row() {
        let theme = Theme::default();
        let options = PanelOptions::default();
        assert!(
            collect(
                &[],
                None,
                false,
                RowPlace::Follow,
                &options,
                None,
                &theme,
                10,
                ClockZone::Utc
            )
            .is_none()
        );
        let f = vec![Frame::new(vec![Field::f64("x", vec![])])];
        assert!(
            collect(
                &f,
                None,
                false,
                RowPlace::Follow,
                &options,
                None,
                &theme,
                10,
                ClockZone::Utc
            )
            .is_none()
        );
    }

    #[test]
    fn collect_builds_the_last_rows_only() {
        let theme = Theme::default();
        let options = PanelOptions::default();
        let f = frames(vec![Some(1.0), Some(2.0), Some(3.0)]);
        let sheet = collect(
            &f,
            None,
            false,
            RowPlace::Follow,
            &options,
            None,
            &theme,
            2,
            ClockZone::Utc,
        )
        .expect("The frames hold rows.")
        .sheet;
        assert_eq!(sheet.rows, 2);
        assert_eq!(sheet.columns.len(), 2);
        assert_eq!(sheet.columns[1].entries[0].text, "2");
        assert_eq!(sheet.columns[1].entries[1].text, "3");
    }

    #[test]
    fn collect_builds_no_row_for_a_panel_that_shows_none() {
        let theme = Theme::default();
        let options = PanelOptions::default();
        let f = frames(vec![Some(1.0)]);
        let sheet = collect(
            &f,
            None,
            false,
            RowPlace::Follow,
            &options,
            None,
            &theme,
            0,
            ClockZone::Utc,
        )
        .expect("The frames hold rows.")
        .sheet;
        assert_eq!(sheet.rows, 0);
        assert_eq!(sheet.columns[0].entries.len(), 0);
    }

    #[test]
    fn equal_widths_gives_each_column_an_equal_share_of_the_room() {
        // Four columns and three gaps share 40 cells. The 37 cells of the
        // columns divide into 9 for each column, and 1 cell remains.
        assert_eq!(weighted_widths(&[1; 4], 40), vec![10, 9, 9, 9]);
        // Three columns and two gaps share 40 cells. The 38 cells of the
        // columns divide into 12 for each column, and 2 cells remain.
        assert_eq!(weighted_widths(&[1; 3], 40), vec![13, 13, 12]);
        assert_eq!(weighted_widths(&[1; 2], 21), vec![10, 10]);
    }

    #[test]
    fn equal_widths_fills_the_room_exactly() {
        for room in 0..80_usize {
            for count in 1..9_usize {
                if room_needed(&vec![None; count]) > room {
                    continue;
                }
                let out = weighted_widths(&vec![1; count], room);
                assert_eq!(out.len(), count);
                assert_eq!(
                    out.iter().sum::<usize>() + (count - 1) * COLUMN_GAP,
                    room,
                    "The widths and the gaps must fill the room. {out:?}"
                );
                let widest = out.iter().max().copied().unwrap_or(0);
                let narrowest = out.iter().min().copied().unwrap_or(0);
                assert!(widest - narrowest <= 1, "The shares are equal. {out:?}");
                assert!(
                    out.windows(2).all(|pair| pair[0] >= pair[1]),
                    "The columns from the left take the remainder. {out:?}"
                );
            }
        }
        assert!(weighted_widths(&[], 40).is_empty());
    }

    #[test]
    fn plan_widths_draws_every_column_in_the_whole_width() {
        let (widths, note) = plan_widths(&[None; 4], 40);
        assert_eq!(widths, vec![10, 9, 9, 9]);
        assert!(note.is_empty(), "No column is missing. {note}");
        // Two columns need nine cells at the least. One cell is the gap.
        assert_eq!(plan_widths(&[None; 2], 9), (vec![4, 4], String::new()));
        assert_eq!(plan_widths(&[None; 1], 4), (vec![4], String::new()));
    }

    #[test]
    fn plan_widths_drops_the_columns_at_the_right_and_leaves_room_for_the_note() {
        // Eight columns need 39 cells. Three columns, one gap, and the note
        // `+5` need 14 + 1 + 2 = 17 cells. Four columns need 22 cells.
        let (widths, note) = plan_widths(&[None; 8], 20);
        assert_eq!(widths, vec![5, 5, 5]);
        assert_eq!(note, "+5");
        // The columns and the gaps fill the room that the note leaves.
        assert_eq!(widths.iter().sum::<usize>() + 2 * COLUMN_GAP, 20 - 1 - 2);
        // The remainder goes to the columns from the left.
        let (widths, note) = plan_widths(&[None; 8], 23);
        assert_eq!(widths, vec![5, 4, 4, 4]);
        assert_eq!(note, "+4");
    }

    #[test]
    fn plan_widths_keeps_one_column_without_a_note_when_no_column_fits_with_its_note() {
        // One column, one gap, and the note `+1` need 4 + 1 + 2 = 7 cells.
        // One column alone needs 4 cells, so the column takes the whole width.
        assert_eq!(plan_widths(&[None; 2], 6), (vec![6], String::new()));
        assert_eq!(plan_widths(&[None; 2], 4), (vec![4], String::new()));
        assert_eq!(plan_widths(&[None; 5], 5), (vec![5], String::new()));
        assert_eq!(plan_widths(&[None; 2], 7), (vec![4], "+1".to_string()));
    }

    #[test]
    fn plan_widths_returns_no_width_when_the_width_is_smaller_than_one_column() {
        assert_eq!(plan_widths(&[None; 2], 3), (Vec::new(), String::new()));
        assert_eq!(plan_widths(&[None; 2], 0), (Vec::new(), String::new()));
        assert_eq!(plan_widths(&[], 40), (Vec::new(), String::new()));
    }

    #[test]
    fn plan_widths_never_returns_more_than_the_width_of_the_panel() {
        for available in 0..60_usize {
            for count in 1..30_usize {
                let (widths, note) = plan_widths(&vec![None; count], available);
                if widths.is_empty() {
                    continue;
                }
                let used = widths.iter().sum::<usize>() + (widths.len() - 1) * COLUMN_GAP;
                let noted = if note.is_empty() {
                    0
                } else {
                    COLUMN_GAP + display_width(&note)
                };
                assert_eq!(
                    used + noted,
                    available,
                    "The columns and the note fill the panel. {widths:?} {note} {count}"
                );
                if widths.len() == 1 && note.is_empty() {
                    continue;
                }
                assert!(
                    widths.iter().all(|w| *w >= MIN_COLUMN),
                    "No column is narrower than the smallest width. {widths:?}"
                );
                assert_eq!(
                    note.is_empty(),
                    widths.len() == count,
                    "The note appears when the panel drops a column. {widths:?} {note}"
                );
            }
        }
    }

    #[test]
    fn plan_widths_gives_a_fixed_column_exactly_its_width() {
        // The widths 6, 4, and 4 and three gaps leave 40 - 14 - 3 = 23 cells
        // for the flex column.
        let fixed = [Some(6), None, Some(4), Some(4)];
        let (widths, note) = plan_widths(&fixed, 40);
        assert_eq!(widths, vec![6, 23, 4, 4]);
        assert!(note.is_empty(), "No column is missing. {note}");
        assert_eq!(widths.iter().sum::<usize>() + 3 * COLUMN_GAP, 40);
    }

    #[test]
    fn plan_widths_shares_the_rest_among_the_flex_columns_and_gives_the_remainder_to_the_left() {
        // Two flex columns share 40 - 6 - 4 - 3 = 27 cells. The left column
        // takes the remainder.
        let (widths, _) = plan_widths(&[Some(6), None, None, Some(4)], 40);
        assert_eq!(widths, vec![6, 14, 13, 4]);
        // The left flex column keeps the remainder when a fixed column stands
        // between the flex columns.
        let (widths, _) = plan_widths(&[None, Some(5), None], 30);
        assert_eq!(widths, vec![12, 5, 11]);
    }

    #[test]
    fn plan_widths_leaves_the_spare_cells_empty_when_every_column_is_fixed() {
        let (widths, note) = plan_widths(&[Some(6), Some(4)], 40);
        assert_eq!(widths, vec![6, 4]);
        assert!(note.is_empty(), "No column is missing. {note}");
    }

    #[test]
    fn plan_widths_drops_a_column_at_the_right_when_the_fixed_widths_do_not_fit() {
        // The four columns need 6 + 4 + 4 + 4 + 3 = 21 cells. Three columns,
        // one gap, and the note `+1` need 6 + 4 + 4 + 2 + 1 + 2 = 19 cells.
        let fixed = [Some(6), Some(4), None, Some(4)];
        let (widths, note) = plan_widths(&fixed, 20);
        assert_eq!(widths, vec![6, 4, 5]);
        assert_eq!(note, "+1");
        assert_eq!(widths.iter().sum::<usize>() + 2 * COLUMN_GAP, 20 - 1 - 2);
        // A fixed column that stands last drops first. The flex column then
        // takes the rest: 20 - 10 - 1 - 1 - 2 = 6 cells.
        let (widths, note) = plan_widths(&[None, Some(10), Some(10)], 20);
        assert_eq!(widths, vec![6, 10], "{widths:?}");
        assert_eq!(note, "+1");
    }

    #[test]
    fn plan_widths_draws_the_first_column_alone_when_no_column_fits_with_its_note() {
        // A fixed column needs its width and takes exactly that width. The
        // column and the note `+1` need 6 + 1 + 2 = 9 cells.
        assert_eq!(plan_widths(&[Some(6), None], 8), (vec![6], String::new()));
        // A flex column needs the smallest width and takes all of the room.
        // The column and the note need 4 + 1 + 2 = 7 cells.
        assert_eq!(plan_widths(&[None, Some(6)], 6), (vec![6], String::new()));
        // The first column does not fit, so the panel draws no column.
        assert_eq!(
            plan_widths(&[Some(6), None], 5),
            (Vec::new(), String::new())
        );
        assert_eq!(
            plan_widths(&[None, Some(6)], 3),
            (Vec::new(), String::new())
        );
    }

    #[test]
    fn plan_widths_gives_the_same_widths_as_before_when_no_column_is_fixed() {
        for available in 0..60_usize {
            for count in 1..12_usize {
                let (widths, note) = plan_widths(&vec![None; count], available);
                if widths.is_empty() {
                    continue;
                }
                if note.is_empty() && widths.len() > 1 {
                    assert_eq!(widths, weighted_widths(&vec![1; count], available));
                }
            }
        }
        assert_eq!(plan_widths(&[None; 4], 40).0, vec![10, 9, 9, 9]);
    }

    #[test]
    fn plan_widths_never_returns_more_than_the_width_of_the_panel_with_fixed_columns() {
        for available in 0..60_usize {
            for count in 1..8_usize {
                for mask in 0..(1_usize << count) {
                    let fixed: Vec<Option<usize>> = (0..count)
                        .map(|i| (mask >> i & 1 == 1).then_some(3 + i))
                        .collect();
                    let (widths, note) = plan_widths(&fixed, available);
                    if widths.is_empty() {
                        continue;
                    }
                    let used = widths.iter().sum::<usize>() + (widths.len() - 1) * COLUMN_GAP;
                    let noted = if note.is_empty() {
                        0
                    } else {
                        COLUMN_GAP + display_width(&note)
                    };
                    assert!(
                        used + noted <= available,
                        "{fixed:?} {available} {widths:?}"
                    );
                    for (width, state) in widths.iter().zip(&fixed) {
                        if let Some(own) = state {
                            assert_eq!(width, own, "{fixed:?} {available} {widths:?}");
                        }
                    }
                }
            }
        }
    }

    /// Returns one frame of four columns, in the shape of a process list.
    fn four_columns(pid: Option<u16>, cpu: Option<u16>) -> Vec<Frame> {
        let text_of = |name: &str, width: Option<u16>| Field {
            name: name.into(),
            values: Values::Str(vec![Some("x".into()); 2]),
            config: FieldConfig {
                width,
                ..Default::default()
            },
            ..Default::default()
        };
        vec![Frame::new(vec![
            text_of("pid", pid),
            text_of("name", None),
            text_of("cpu", cpu),
            text_of("mem", None),
        ])]
    }

    #[test]
    fn the_panel_gives_a_column_the_width_that_its_data_source_states() {
        let theme = Theme::default();
        let f = four_columns(Some(6), Some(4));
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 40, 4));
        let header = out.lines().nth(1).unwrap_or_default().to_string();
        // The 38 inner cells hold the widths 6 and 4, three gaps, and two flex
        // columns of 13 and 12 cells. The border stands in the cell 0, and the
        // first header follows it without a space.
        assert_eq!(starts_of(&header), vec![0, 8, 22, 27, 39], "{header}");
    }

    #[test]
    fn the_widths_of_the_panel_replace_the_widths_of_the_data_source() {
        let theme = Theme::default();
        let f = four_columns(Some(6), Some(4));
        let widths = BTreeMap::from([("pid".to_string(), 8_u16), ("mem".to_string(), 5)]);
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme).widths(&widths);
        let out = text(&render(&p, 40, 4));
        let header = out.lines().nth(1).unwrap_or_default().to_string();
        // The widths are 8 for the pid, 4 for the cpu, and 5 for the mem. The
        // 38 inner cells leave 38 - 17 - 3 = 18 cells for the name.
        assert_eq!(starts_of(&header), vec![0, 10, 29, 34, 39], "{header}");
    }

    #[test]
    fn a_width_of_the_panel_for_a_name_that_no_header_shows_has_no_effect() {
        let theme = Theme::default();
        let f = four_columns(Some(6), Some(4));
        let widths = BTreeMap::from([("nothing".to_string(), 9_u16)]);
        let plain = TablePanel::new("T", PanelData::Frames(&f), &theme);
        let named = TablePanel::new("T", PanelData::Frames(&f), &theme).widths(&widths);
        assert_eq!(text(&render(&plain, 40, 4)), text(&render(&named, 40, 4)));
    }

    #[test]
    fn the_fixed_columns_stay_at_the_same_cells_when_the_rows_change() {
        let theme = Theme::default();
        let header_of = |name_text: &str| {
            let f = vec![Frame::new(vec![
                Field {
                    name: "id".into(),
                    values: Values::Str(vec![Some("a".into())]),
                    config: FieldConfig {
                        width: Some(6),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                Field {
                    name: "name".into(),
                    values: Values::Str(vec![Some(name_text.into())]),
                    ..Default::default()
                },
            ])];
            let p = TablePanel::new("T", PanelData::Frames(&f), &theme);
            let out = text(&render(&p, 30, 4));
            out.lines().nth(1).unwrap_or_default().to_string()
        };
        assert_eq!(
            starts_of(&header_of("x")),
            starts_of(&header_of("a very long name of a process")),
        );
    }

    /// Returns the x position of the first cell of each header word in a row
    /// of text.
    fn starts_of(line: &str) -> Vec<usize> {
        let cells: Vec<char> = line.chars().collect();
        (0..cells.len())
            .filter(|i| cells[*i] != ' ' && (*i == 0 || cells[*i - 1] == ' '))
            .collect()
    }

    /// Returns one frame of three text columns, with the same text in each cell.
    fn three_text_columns(first: &str, second: &str, third: &str) -> Vec<Frame> {
        let column = |name: &str, value: &str| Field {
            name: name.into(),
            values: Values::Str(vec![Some(value.into()); 2]),
            ..Default::default()
        };
        vec![Frame::new(vec![
            column("one", first),
            column("two", second),
            column("three", third),
        ])]
    }

    #[test]
    fn the_columns_start_at_the_same_cells_when_the_text_of_the_cells_changes() {
        let theme = Theme::default();
        let short = three_text_columns("a", "b", "c");
        let long = three_text_columns("alpha beta", "gamma delta", "epsilon zeta");
        let header_of = |frames: &[Frame]| {
            let p = TablePanel::new("T", PanelData::Frames(frames), &theme);
            let out = text(&render(&p, 32, 5));
            out.lines().nth(1).unwrap_or_default().to_string()
        };
        let with_short = header_of(&short);
        let with_long = header_of(&long);
        // The 30 inner cells hold three columns of 10, 9, and 9 cells and two
        // gaps. The remainder of 28 / 3 goes to the first column. The border
        // stands in the cell 0, and the first header follows it without a
        // space. The last start is the border at the right.
        assert_eq!(starts_of(&with_short), vec![0, 12, 22, 31], "{with_short}");
        assert_eq!(
            starts_of(&with_short),
            starts_of(&with_long),
            "The text of a cell must not move a column. {with_short} {with_long}"
        );
    }

    #[test]
    fn the_table_fills_the_width_of_the_panel() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("aa", vec![Some(1.0)]),
            Field::f64("bb", vec![Some(2.0)]),
            Field::f64("cc", vec![Some(3.0)]),
        ])];
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme);
        for w in [16_u16, 17, 31, 40] {
            let out = text(&render(&p, w, 4));
            let header: Vec<char> = out.lines().nth(1).unwrap_or_default().chars().collect();
            assert_eq!(
                header[usize::from(w) - 2],
                'c',
                "The last column must end at the last inner cell. {out}"
            );
            assert_eq!(header[usize::from(w) - 1], '\u{2502}', "{out}");
        }
    }

    #[test]
    fn the_panel_draws_the_columns_that_fit_and_the_note_of_the_columns_that_it_dropped() {
        let theme = Theme::default();
        let fields: Vec<Field> = (0..8)
            .map(|i| Field::f64(format!("col{i}"), vec![Some(f64::from(i))]))
            .collect();
        let f = vec![Frame::new(fields)];
        // A key of the sort can select no column, so no header keeps a cell
        // for the arrow. Each header of four characters then fits its column.
        let none: Vec<String> = Vec::new();
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme).sortable(&none);
        // The panel holds 22 inner cells. Four columns, one gap, and the note
        // `+4` need 19 + 1 + 2 = 22 cells.
        let out = text(&render(&p, 24, 4));
        let header = out.lines().nth(1).unwrap_or_default().to_string();
        assert!(header.contains("col3"), "Four columns fit. {out}");
        assert!(!header.contains("col4"), "The fifth column drops. {out}");
        assert!(
            header
                .trim_end_matches('\u{2502}')
                .trim_end()
                .ends_with("+4"),
            "The note stands at the right of the header row. {out}"
        );
    }

    #[test]
    fn dropped_text_states_the_number_of_columns() {
        assert_eq!(
            dropped_text(1, 30, Counted::Column),
            "1 column does not fit."
        );
        assert_eq!(
            dropped_text(4, 30, Counted::Column),
            "4 columns do not fit."
        );
    }

    #[test]
    fn dropped_text_states_the_number_of_cells() {
        assert_eq!(dropped_text(1, 30, Counted::Cell), "1 cell does not fit.");
        assert_eq!(dropped_text(10, 30, Counted::Cell), "10 cells do not fit.");
        assert_eq!(dropped_text(10, 19, Counted::Cell), "+10");
    }

    #[test]
    fn dropped_text_returns_a_short_form_for_a_narrow_panel() {
        assert_eq!(
            dropped_text(4, 21, Counted::Column),
            "4 columns do not fit."
        );
        assert_eq!(dropped_text(4, 20, Counted::Column), "+4");
        assert_eq!(dropped_text(12, 2, Counted::Column), "+.");
        assert_eq!(dropped_text(4, 0, Counted::Column), "");
    }

    #[test]
    fn cell_text_cuts_a_name_and_marks_the_cut() {
        assert_eq!(
            cell_text("hostname", &[], 4, false).as_deref(),
            Some("hos.")
        );
        assert_eq!(cell_text("host", &[], 4, false).as_deref(), Some("host"));
    }

    #[test]
    fn cell_text_returns_nothing_for_a_number_that_does_not_fit() {
        assert_eq!(cell_text("98765%", &[], 6, true).as_deref(), Some("98765%"));
        assert_eq!(cell_text("98765%", &[], 4, true), None);
        assert_eq!(cell_text("-12.3M", &["-12M".to_string()], 3, true), None);
    }

    #[test]
    fn cell_text_returns_the_first_shorter_text_that_fits() {
        let shorter = vec!["12.3M".to_string(), "12M".to_string()];
        assert_eq!(
            cell_text("12.34M", &shorter, 6, true).as_deref(),
            Some("12.34M")
        );
        assert_eq!(
            cell_text("12.34M", &shorter, 5, true).as_deref(),
            Some("12.3M")
        );
        assert_eq!(
            cell_text("12.34M", &shorter, 4, true).as_deref(),
            Some("12M")
        );
        assert_eq!(cell_text("12.34M", &shorter, 2, true), None);
        let one = vec!["1.3G".to_string(), "1G".to_string()];
        assert_eq!(cell_text("1.26G", &one, 2, true).as_deref(), Some("1G"));
    }

    /// Returns a format for a unit and a count of decimal places. The format
    /// takes the IEC scale and the long form.
    fn format(unit: Option<&str>, decimals: Option<u8>) -> NumberFormat<'_> {
        NumberFormat {
            unit,
            decimals,
            ..NumberFormat::default()
        }
    }

    #[test]
    fn shorter_texts_round_with_the_format_and_never_cut_a_digit() {
        assert_eq!(
            shorter_texts(12_300_000.0, format(None, None), "12.3M"),
            ["12M"]
        );
        assert_eq!(
            shorter_texts(1_260_000_000.0, format(None, Some(2)), "1.26G"),
            ["1.3G", "1G"]
        );
        assert_eq!(
            shorter_texts(999_950.0, format(None, Some(1)), "1.0M"),
            ["1M"]
        );
        assert!(
            shorter_texts(855.0 * 1_048_576.0, format(Some("bytes"), None), "855MiB").is_empty()
        );
        assert!(shorter_texts(98_765.0, format(Some("percent"), Some(0)), "98765%").is_empty());
    }

    /// A duration writes whole seconds whatever `decimals` states, so it has
    /// no shorter form. A duration that does not fit its column therefore
    /// shows the symbol of a value that the panel cannot show.
    #[test]
    fn a_duration_has_no_shorter_text_and_never_takes_a_cut() {
        for decimals in [None, Some(2)] {
            assert!(
                shorter_texts(187.4, format(Some("duration"), decimals), "0:03:07").is_empty(),
                "{decimals:?}"
            );
        }
        assert_eq!(cell_text("0:03:07", &[], 6, true), None);
        assert_eq!(
            cell_text("0:03:07", &[], 7, true).as_deref(),
            Some("0:03:07")
        );
    }

    #[test]
    fn shorter_texts_keep_the_form_in_bits_of_the_format() {
        let bits = NumberFormat {
            unit: Some("bytes/s"),
            decimals: Some(2),
            scale: Scale::Si,
            short: true,
            bits: true,
        };
        assert_eq!(
            shorter_texts(157_500.0, bits, "1.26Mb/s"),
            ["1.3Mb/s", "1Mb/s"]
        );
    }

    #[test]
    fn shorter_texts_keep_the_scale_and_the_short_form_of_the_format() {
        let short = NumberFormat {
            unit: Some("bytes"),
            decimals: Some(2),
            scale: Scale::Iec,
            short: true,
            bits: false,
        };
        assert_eq!(
            shorter_texts(1_261.0 * 1_048_576.0, short, "1.23Gi"),
            ["1.2Gi", "1Gi"]
        );
        let si = NumberFormat {
            scale: Scale::Si,
            short: false,
            ..short
        };
        assert_eq!(
            shorter_texts(1_260_000_000.0, si, "1.26GB"),
            ["1.3GB", "1GB"]
        );
    }

    #[test]
    fn display_width_counts_the_cells_of_a_character() {
        assert_eq!(display_width("host"), 4);
        assert_eq!(display_width("東京"), 4, "Each character needs two cells.");
        assert_eq!(display_width(MISSING), 1, "The symbol needs one cell.");
    }

    #[test]
    fn clip_cells_keeps_a_text_that_fits() {
        assert_eq!(clip_cells("cpu", 3), "cpu");
        assert_eq!(clip_cells("cpu", 8), "cpu");
        assert_eq!(clip_cells("東京", 4), "東京");
    }

    #[test]
    fn clip_cells_cuts_a_text_by_the_cells_that_it_needs() {
        assert_eq!(clip_cells("throughput", 5), "thro.");
        assert_eq!(clip_cells("throughput", 1), ".");
        assert_eq!(clip_cells("throughput", 0), "");
        // The two characters need four cells. Three cells hold one character
        // and the full stop.
        assert_eq!(clip_cells("東京", 3), "東.");
        assert!(display_width(&clip_cells("北京机房", 5)) <= 5);
    }

    #[test]
    fn plain_puts_a_space_in_the_place_of_a_line_break() {
        assert_eq!(plain("a\nb\tc"), "a b c");
        assert_eq!(plain("alpha"), "alpha");
    }

    #[test]
    fn the_panel_puts_an_identifier_at_the_right_and_writes_every_digit() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("pid", vec![Some(1234.0), Some(5.0)]).with_config(FieldConfig {
                identifier: true,
                ..Default::default()
            }),
        ])];
        let p = TablePanel::new("CPU", PanelData::Frames(&f), &theme);
        // The column is four cells wide, and the panel needs six cells with the
        // border. The header has three letters and holds one blank at its left.
        let out = text(&render(&p, 6, 5));
        assert!(out.contains("1234"), "No letter of the scale. {out}");
        assert!(!out.contains("1.2K"), "{out}");
        assert!(
            out.lines().any(|line| line.contains(" pid")),
            "The header must stand at the right. {out}"
        );
        assert!(
            out.lines().any(|line| line.contains("   5")),
            "The cell must stand at the right. {out}"
        );
    }

    /// Returns one frame of two columns of text of 5 cells each. The column `b`
    /// states `align_right`, and the column `a` does not.
    fn two_text_columns() -> Vec<Frame> {
        let column = |name: &str, align_right: bool| {
            Field {
                name: name.into(),
                values: Values::Str(vec![Some("xy".into()), Some("z".into())]),
                ..Default::default()
            }
            .with_config(FieldConfig {
                width: Some(5),
                align_right,
                ..Default::default()
            })
        };
        vec![Frame::new(vec![column("a", false), column("b", true)])]
    }

    #[test]
    fn a_column_of_text_that_states_align_right_puts_its_header_and_its_text_at_the_right() {
        let theme = Theme::default();
        let f = two_text_columns();
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme);
        // The 11 inner cells hold two columns of 5 cells and one gap. The
        // column `a` stands at the left, and the column `b` at the right.
        let out = text(&render(&p, 13, 5));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[1], "\u{2502}a         b\u{2502}", "{out}");
        assert_eq!(lines[2], "\u{2502}xy       xy\u{2502}", "{out}");
        assert_eq!(lines[3], "\u{2502}z         z\u{2502}", "{out}");
    }

    #[test]
    fn the_dashboard_keeps_a_column_of_text_that_states_align_right_at_the_left() {
        let theme = Theme::default();
        let f = two_text_columns();
        let names = vec!["b".to_string()];
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme).left(&names);
        let out = text(&render(&p, 13, 5));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[1], "\u{2502}a     b    \u{2502}", "{out}");
        assert_eq!(lines[2], "\u{2502}xy    xy   \u{2502}", "{out}");
    }

    /// Returns one frame of two columns of numbers, `a` and `b`.
    fn two_number_columns() -> Vec<Frame> {
        vec![Frame::new(vec![
            Field::f64("a", vec![Some(1234.0), Some(5.0)]),
            Field::f64("b", vec![Some(12.0), Some(7.0)]),
        ])]
    }

    #[test]
    fn the_panel_keeps_a_column_of_numbers_at_the_left_when_the_dashboard_names_it() {
        let theme = Theme::default();
        let f = two_number_columns();
        let names = vec!["a".to_string()];
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme).left(&names);
        // The 10 inner cells hold a column of 5 cells, a gap, and a column of 4
        // cells. The column `a` stands at the left, and the column `b` stands
        // at the right.
        let out = text(&render(&p, 12, 5));
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[1], "\u{2502}a        b\u{2502}", "{out}");
        assert_eq!(lines[2], "\u{2502}1.2K    12\u{2502}", "{out}");
        assert_eq!(lines[3], "\u{2502}5        7\u{2502}", "{out}");
    }

    #[test]
    fn the_panel_stands_every_column_of_numbers_at_the_right_when_no_name_matches() {
        let theme = Theme::default();
        let f = two_number_columns();
        let names = vec!["c".to_string()];
        let plain_panel = TablePanel::new("T", PanelData::Frames(&f), &theme);
        let named = TablePanel::new("T", PanelData::Frames(&f), &theme).left(&names);
        let out = text(&render(&plain_panel, 12, 5));
        assert_eq!(
            out.lines().nth(1),
            Some("\u{2502}    a    b\u{2502}"),
            "{out}"
        );
        assert_eq!(
            out,
            text(&render(&named, 12, 5)),
            "A name that matches no header has no effect."
        );
    }

    #[test]
    fn the_panel_matches_a_left_name_with_the_header_that_includes_the_name_of_the_frame() {
        let theme = Theme::default();
        let f = vec![
            Frame::named("x", vec![Field::f64("v", vec![Some(5.0)])]),
            Frame::named("y", vec![Field::f64("v", vec![Some(6.0)])]),
        ];
        let short = vec!["v".to_string()];
        let long = vec!["x.v".to_string()];
        let none = TablePanel::new("T", PanelData::Frames(&f), &theme);
        let by_short = TablePanel::new("T", PanelData::Frames(&f), &theme).left(&short);
        let by_long = TablePanel::new("T", PanelData::Frames(&f), &theme).left(&long);
        assert_eq!(
            text(&render(&none, 14, 4)),
            text(&render(&by_short, 14, 4)),
            "The header is `x.v`, so the name `v` matches nothing."
        );
        let out = text(&render(&by_long, 14, 4));
        assert_eq!(
            out.lines().nth(1),
            Some("\u{2502}x.v      y.v\u{2502}"),
            "{out}"
        );
    }

    #[test]
    fn the_panel_never_cuts_a_number_in_a_column_that_stands_at_the_left() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64("a", vec![Some(98_765.0)])])];
        let names = vec!["a".to_string()];
        let options = PanelOptions {
            unit: Some("percent"),
            decimals: Some(0),
            ..Default::default()
        };
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme)
            .options(options)
            .left(&names);
        let out = text(&render(&p, 6, 4));
        assert!(!out.contains("987"), "{out}");
        assert!(out.contains(MISSING), "{out}");
    }
    /// Returns the text that a table panel draws for one number in a column of
    /// `column` cells. The panel is `column + 2` cells wide.
    fn one_number(
        value: f64,
        options: PanelOptions<'_>,
        config: FieldConfig,
        column: u16,
    ) -> String {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            Field::f64("v", vec![Some(value)]).with_config(config),
        ])];
        let p = TablePanel::new("T", PanelData::Frames(&f), &theme).options(options);
        let out = text(&render(&p, column + 2, 4));
        let line = out.lines().nth(2).unwrap_or_default();
        line.trim_matches('\u{2502}').trim().to_string()
    }

    #[test]
    fn the_panel_drops_decimal_places_of_a_number_that_does_not_fit_its_column() {
        let none = || PanelOptions::default();
        assert_eq!(
            one_number(12_300_000.0, none(), FieldConfig::default(), 5),
            "12.3M"
        );
        assert_eq!(
            one_number(12_300_000.0, none(), FieldConfig::default(), 4),
            "12M"
        );
    }

    #[test]
    fn the_panel_draws_the_symbol_for_a_number_that_has_no_shorter_form_that_fits() {
        let options = PanelOptions {
            unit: Some("bytes"),
            ..Default::default()
        };
        // The text `855MiB` needs six cells, and its form with no decimal place
        // is the same text.
        assert_eq!(
            one_number(855.0 * 1_048_576.0, options, FieldConfig::default(), 4),
            MISSING
        );
    }

    #[test]
    fn the_panel_drops_decimal_places_of_a_count_of_bytes_in_the_short_form() {
        let options = PanelOptions {
            unit: Some("bytes"),
            decimals: Some(2),
            short: Some(true),
            ..Default::default()
        };
        let value = 1.26 * 1_073_741_824.0;
        assert_eq!(
            one_number(value, options, FieldConfig::default(), 6),
            "1.26Gi"
        );
        assert_eq!(
            one_number(value, options, FieldConfig::default(), 5),
            "1.3Gi"
        );
        assert_eq!(one_number(value, options, FieldConfig::default(), 4), "1Gi");
    }

    #[test]
    fn the_panel_rounds_a_count_of_bytes_in_bits_to_fit_its_column() {
        let options = PanelOptions {
            unit: Some("bytes"),
            decimals: Some(2),
            short: Some(true),
            bits: Some(true),
            ..Default::default()
        };
        // The value is 1.26 GiB, and 10.08 Gib in bits.
        let value = 1.26 * 1_073_741_824.0;
        let config = FieldConfig::default;
        assert_eq!(one_number(value, options, config(), 8), "10.08Gib");
        assert_eq!(one_number(value, options, config(), 7), "10.1Gib");
        assert_eq!(one_number(value, options, config(), 5), "10Gib");
        assert_eq!(one_number(value, options, config(), 4), MISSING);
    }

    #[test]
    fn the_panel_drops_one_decimal_place_at_each_step_down_to_none() {
        let options = || PanelOptions {
            decimals: Some(2),
            ..Default::default()
        };
        let c = FieldConfig::default;
        assert_eq!(one_number(1_260_000_000.0, options(), c(), 5), "1.26G");
        assert_eq!(one_number(1_260_000_000.0, options(), c(), 4), "1.3G");
    }

    #[test]
    fn the_panel_never_rounds_an_identifier() {
        let options = PanelOptions::default();
        let config = FieldConfig {
            identifier: true,
            decimals: Some(1),
            ..Default::default()
        };
        assert_eq!(one_number(1234.5, options, config, 4), MISSING);
    }

    #[test]
    fn the_panel_takes_the_next_letter_when_a_rounded_number_reaches_1000() {
        let options = PanelOptions {
            decimals: Some(2),
            ..Default::default()
        };
        // The value 999900 with two decimal places gives `999.90K`, and with one
        // place it gives `999.9K`. Both need more than four cells. With no
        // decimal place the number reaches 1000K, and the format writes `1M`.
        assert_eq!(
            one_number(999_900.0, options, FieldConfig::default(), 4),
            "1M"
        );
    }

    /// Returns one frame that holds a time column and two columns of numbers.
    fn two_columns() -> Vec<Frame> {
        vec![Frame::named(
            "load",
            vec![
                Field::time("time", vec![0, 1000, 2000]),
                Field::f64("a", vec![Some(11.0), Some(55.0), Some(99.0)]),
                Field::f64("b", vec![Some(111.0), Some(555.0), Some(999.0)]),
            ],
        )]
    }

    #[test]
    fn a_gradient_colours_each_cell_of_a_table_by_its_own_value() {
        let theme = Theme::default();
        let f = two_columns();
        let gradient = thunderbox_core::Gradient::default();
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(&gradient),
            ..Default::default()
        };
        let p = TablePanel::new("load", PanelData::Frames(&f), &theme).options(options);
        let buf = render(&p, 40, 7);
        let out = text(&buf);
        for (cell, want) in [
            ("11", Color::Green),
            ("55", Color::Yellow),
            ("99", Color::Red),
            // The range is 0 to 100 for each column, so each number of the
            // second column is above the last level.
            ("111", Color::Red),
            ("555", Color::Red),
            ("999", Color::Red),
        ] {
            assert_eq!(
                crate::panel::colour_of(&buf, cell),
                Some(want),
                "The cell {cell}. {out}"
            );
        }
    }

    #[test]
    fn a_gradient_with_no_stated_range_divides_the_range_of_each_column_of_a_table() {
        let theme = Theme::default();
        let f = two_columns();
        let gradient = thunderbox_core::Gradient::default();
        let options = PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        };
        let p = TablePanel::new("load", PanelData::Frames(&f), &theme).options(options);
        let buf = render(&p, 40, 7);
        let out = text(&buf);
        // The first column holds 0 to 99, and the second column holds 0 to
        // 999. Each column therefore shows the three colours.
        for (cell, want) in [
            ("11", Color::Green),
            ("55", Color::Yellow),
            ("99", Color::Red),
            ("111", Color::Green),
            ("555", Color::Yellow),
            ("999", Color::Red),
        ] {
            assert_eq!(
                crate::panel::colour_of(&buf, cell),
                Some(want),
                "The cell {cell}. {out}"
            );
        }
    }

    #[test]
    fn a_gradient_leaves_the_time_column_the_header_and_a_missing_number_as_they_are() {
        let theme = Theme::default();
        let gradient = thunderbox_core::Gradient::default();
        let f = vec![Frame::named(
            "load",
            vec![
                Field::time("time", vec![0, 1000]),
                Field::f64("a", vec![None, Some(99.0)]),
            ],
        )];
        let draw = |options| {
            let p = TablePanel::new("load", PanelData::Frames(&f), &theme).options(options);
            render(&p, 40, 6)
        };
        let plain = draw(PanelOptions::default());
        let coloured = draw(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(&gradient),
            ..Default::default()
        });
        assert_eq!(
            text(&plain),
            text(&coloured),
            "A gradient changes no symbol."
        );
        let mut changed = Vec::new();
        for (index, (before, after)) in plain.content.iter().zip(&coloured.content).enumerate() {
            if before.fg != after.fg {
                changed.push((index, after.symbol().to_string(), after.fg));
            }
        }
        assert!(!changed.is_empty(), "The gradient changed no cell.");
        for (index, symbol, colour) in &changed {
            assert!(
                symbol == "9" && *colour == Color::Red,
                "Only the digits of the number 99 change their colour. The cell {index} \
                 holds {symbol:?} in {colour:?}."
            );
        }
    }

    #[test]
    fn a_gradient_leaves_an_identifier_of_a_table_in_the_colour_of_the_text() {
        let theme = Theme::default();
        let gradient = thunderbox_core::Gradient::default();
        let f = vec![Frame::new(vec![
            Field::f64("pid", vec![Some(99.0)]).with_config(FieldConfig {
                identifier: true,
                ..Default::default()
            }),
            Field::f64("cpu", vec![Some(98.0)]),
        ])];
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(&gradient),
            ..Default::default()
        };
        let p = TablePanel::new("load", PanelData::Frames(&f), &theme).options(options);
        let buf = render(&p, 30, 5);
        assert_eq!(crate::panel::colour_of(&buf, "98"), Some(Color::Red));
        assert_eq!(
            crate::panel::colour_of(&buf, "99"),
            theme.text.fg,
            "An identifier is a name, and a gradient colours a value."
        );
    }

    #[test]
    fn a_panel_with_no_gradient_writes_each_number_of_a_table_in_the_colour_of_the_text() {
        let theme = Theme::default();
        let f = two_columns();
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..Default::default()
        };
        let p = TablePanel::new("load", PanelData::Frames(&f), &theme).options(options);
        let buf = render(&p, 40, 7);
        for cell in ["11", "55", "99"] {
            assert_eq!(crate::panel::colour_of(&buf, cell), theme.text.fg);
        }
    }

    #[test]
    fn share_weighted_gives_the_flex_columns_shares_in_the_ratio_of_their_weights() {
        // Two gaps and 4 fixed cells leave 30 of 39 cells for the flex columns.
        let fixed = [Some(2), None, None, Some(4)];
        assert_eq!(
            share_weighted(&fixed, &[1, 2, 1, 1], 2 + 4 + 3 + 30),
            vec![2, 20, 10, 4]
        );
        // The column from the left takes the cell that does not divide.
        assert_eq!(
            share_weighted(&fixed, &[1, 2, 1, 1], 2 + 4 + 3 + 31),
            vec![2, 21, 10, 4]
        );
    }

    #[test]
    fn share_weighted_gives_the_same_widths_as_share_widths_when_no_weight_is_stated() {
        for room in 9..70_usize {
            let fixed = [None, Some(5), None, None];
            if room_needed(&fixed) > room {
                continue;
            }
            assert_eq!(
                share_weighted(&fixed, &[], room),
                share_widths(&fixed, room)
            );
            assert_eq!(
                share_weighted(&fixed, &[1, 1, 1, 1], room),
                share_widths(&fixed, room)
            );
        }
    }

    #[test]
    fn share_weighted_gives_a_fixed_column_exactly_its_width_whatever_its_weight() {
        let widths = share_weighted(&[Some(6), None], &[9, 1], 20);
        assert_eq!(widths, vec![6, 13]);
    }

    #[test]
    fn share_weighted_never_gives_a_flex_column_less_than_the_smallest_width() {
        // The shares of 5 to 1 give 7 cells and 1 cell. The second column
        // takes the smallest width, and the first column takes the rest.
        let widths = share_weighted(&[None, None], &[5, 1], 9);
        assert_eq!(widths, vec![4, 4]);
        let widths = share_weighted(&[None, None], &[5, 1], 12);
        assert_eq!(widths, vec![7, 4]);
        for room in room_needed(&[None; 3])..60 {
            let widths = share_weighted(&[None; 3], &[8, 1, 1], room);
            assert!(widths.iter().all(|w| *w >= MIN_COLUMN), "{room} {widths:?}");
            assert_eq!(
                widths.iter().sum::<usize>() + 2 * COLUMN_GAP,
                room,
                "The widths and the gaps fill the room."
            );
        }
    }

    #[test]
    fn share_with_minimums_gives_two_flex_columns_shares_in_the_ratio_3_to_1() {
        // One gap leaves 40 cells for the two columns.
        let widths = share_with_minimums(&[None, None], &[3, 1], &[4, 4], 41);
        assert_eq!(widths, vec![30, 10]);
    }

    #[test]
    fn share_with_minimums_gives_a_column_below_its_smallest_width_that_width() {
        // The shares of 3 to 1 give 15 cells and 5 cells. The second column
        // needs 10 cells, so it takes 10, and the first column takes the rest.
        let widths = share_with_minimums(&[None, None], &[3, 1], &[0, 10], 21);
        assert_eq!(widths, vec![10, 10]);
        // The second column states its own smallest width. The first column
        // keeps the smallest width of a table.
        let widths = share_with_minimums(&[None, None], &[5, 1], &[4, 8], 20);
        assert_eq!(widths, vec![11, 8]);
        // Both columns fall below their smallest widths, and the third column
        // takes the rest again.
        let widths = share_with_minimums(&[None; 3], &[1, 1, 8], &[6, 6, 4], 30);
        assert_eq!(widths, vec![6, 6, 16]);
    }

    #[test]
    fn share_with_minimums_lets_a_column_with_the_smallest_width_0_shrink_to_nothing() {
        // The room holds the first column at 4 cells, and no cell more.
        assert_eq!(
            share_with_minimums(&[None, None], &[3, 1], &[4, 0], 4),
            vec![4, 0]
        );
        // The second column takes no cell and no gap, so the first column takes
        // all 5 cells.
        assert_eq!(
            share_with_minimums(&[None, None], &[3, 1], &[4, 0], 5),
            vec![5, 0]
        );
        // The room holds a gap and one cell for the second column.
        assert_eq!(
            share_with_minimums(&[None, None], &[3, 1], &[4, 0], 6),
            vec![4, 1]
        );
    }

    #[test]
    fn share_with_minimums_takes_no_gap_for_a_column_that_takes_no_cell() {
        let with = share_with_minimums(
            &[Some(2), None, None, Some(4)],
            &[1, 3, 1, 1],
            &[4, 4, 0, 4],
            13,
        );
        let without = share_with_minimums(&[Some(2), None, Some(4)], &[1, 3, 1], &[4, 4, 4], 13);
        assert_eq!(with, vec![2, 5, 0, 4]);
        assert_eq!(with[..2], without[..2]);
        assert_eq!(with[3], without[2]);
        assert_eq!(with.iter().sum::<usize>() + 2 * COLUMN_GAP, 13);
    }

    #[test]
    fn share_with_minimums_removes_the_column_with_the_lowest_weight_first() {
        // Two columns can shrink to nothing. The room holds one of them.
        let widths = share_with_minimums(&[None, None, None], &[6, 1, 2], &[4, 0, 0], 6);
        assert_eq!(widths, vec![4, 0, 1]);
        // Two columns of the same weight: the column at the right leaves first.
        let widths = share_with_minimums(&[None, None, None], &[3, 1, 1], &[4, 0, 0], 6);
        assert_eq!(widths, vec![4, 1, 0]);
    }

    #[test]
    fn share_with_minimums_gives_the_same_widths_as_share_weighted_for_the_smallest_width_of_a_table()
     {
        for room in 9..70_usize {
            let fixed = [None, Some(5), None, None];
            if room_needed(&fixed) > room {
                continue;
            }
            assert_eq!(
                share_with_minimums(&fixed, &[2, 1, 1, 3], &[MIN_COLUMN; 4], room),
                share_weighted(&fixed, &[2, 1, 1, 3], room)
            );
        }
    }

    #[test]
    fn room_needed_with_counts_no_cell_and_no_gap_for_a_column_with_the_smallest_width_0() {
        let fixed = [Some(2), None, None, Some(4)];
        assert_eq!(room_needed_with(&fixed, &[4, 4, 4, 4]), room_needed(&fixed));
        assert_eq!(room_needed(&fixed), 2 + 4 + 4 + 4 + 3);
        assert_eq!(room_needed_with(&fixed, &[4, 4, 0, 4]), 2 + 4 + 4 + 2);
        assert_eq!(room_needed_with(&fixed, &[4, 0, 0, 4]), 2 + 4 + 1);
    }
    /// Returns one frame that holds the text columns `alpha` and `beta`. The
    /// arguments give the settings of the two columns.
    fn weighted_pair(alpha: FieldConfig, beta: FieldConfig) -> Vec<Frame> {
        let column = |name: &str, config: FieldConfig| {
            Field {
                name: name.into(),
                values: Values::Str(vec![Some("x".into()); 2]),
                ..Default::default()
            }
            .with_config(config)
        };
        vec![Frame::new(vec![
            column("alpha", alpha),
            column("beta", beta),
        ])]
    }

    /// Returns the cell where the header `beta` starts when the panel is `w`
    /// cells wide.
    fn start_of_beta(frames: &[Frame], w: u16) -> usize {
        let theme = Theme::default();
        let p = TablePanel::new("T", PanelData::Frames(frames), &theme);
        let out = text(&render(&p, w, 5));
        let header = out.lines().nth(1).unwrap_or_default().to_string();
        header.chars().take_while(|c| *c != 'b').count()
    }

    fn flex(weight: u32) -> FieldConfig {
        FieldConfig {
            flex: Some(weight),
            ..Default::default()
        }
    }

    #[test]
    fn the_weights_of_two_columns_give_three_to_one_in_a_room_that_divides_evenly() {
        // The 41 inner cells hold one gap and 40 cells for the two columns.
        let f = weighted_pair(flex(3), flex(1));
        // The first column takes 30 cells. The second column starts at the cell
        // 1 + 30 + 1 = 32.
        assert_eq!(start_of_beta(&f, 43), 32);
    }

    #[test]
    fn the_weights_of_two_columns_give_the_nearest_whole_cells_in_a_room_that_does_not_divide() {
        // The 38 inner cells hold one gap and 37 cells. The shares are 27.75
        // and 9.25. The cells round down to 27 and 9, and the first column
        // takes the one cell that remains, so it takes 28 cells.
        let f = weighted_pair(flex(3), flex(1));
        assert_eq!(start_of_beta(&f, 40), 30);
        // The weights 1 and 3 give 9 and 27 cells. The first column takes the
        // cell that remains, so it takes 10 cells.
        let f = weighted_pair(flex(1), flex(3));
        assert_eq!(start_of_beta(&f, 40), 12);
    }

    #[test]
    fn a_fixed_column_ignores_its_weight() {
        let fixed = FieldConfig {
            width: Some(6),
            flex: Some(9),
            ..Default::default()
        };
        let f = weighted_pair(fixed, flex(1));
        // The first column takes exactly 6 cells, so the second starts at 8.
        assert_eq!(start_of_beta(&f, 40), 8);
    }

    #[test]
    fn a_column_with_no_weight_gives_the_widths_of_a_table_that_states_no_weight() {
        let none = weighted_pair(FieldConfig::default(), FieldConfig::default());
        let ones = weighted_pair(flex(1), flex(1));
        for w in 12..60 {
            assert_eq!(start_of_beta(&none, w), start_of_beta(&ones, w), "{w}");
        }
        // The 38 inner cells give 37 cells, which divide into 19 and 18.
        assert_eq!(start_of_beta(&none, 40), 21);
    }

    #[test]
    fn a_weight_of_0_counts_as_the_weight_1() {
        let zero = weighted_pair(flex(0), flex(1));
        let one = weighted_pair(flex(1), flex(1));
        assert_eq!(start_of_beta(&zero, 40), start_of_beta(&one, 40));
    }

    #[test]
    fn plan_weighted_gives_the_widths_of_plan_widths_when_it_gets_no_weight() {
        for available in 0..70 {
            for fixed in [
                vec![None; 3],
                vec![Some(6), None, None, Some(4), Some(5)],
                vec![None, Some(5), None],
            ] {
                assert_eq!(
                    plan_weighted(&fixed, &[], available),
                    plan_widths(&fixed, available)
                );
            }
        }
    }

    #[test]
    fn plan_weighted_keeps_the_weights_of_the_columns_that_stay_when_it_drops_a_column() {
        // The fifth column does not fit, so the panel drops it. The first two
        // columns keep the ratio 3 to 1.
        let fixed = [None, None, Some(4), Some(30), Some(30)];
        let (widths, note) = plan_weighted(&fixed, &[3, 1, 1, 1, 1], 60);
        assert!(!note.is_empty(), "The panel drops a column.");
        assert_eq!(widths.len(), 4);
        assert_eq!(widths[..2], [15, 5], "{widths:?}");
    }
}
