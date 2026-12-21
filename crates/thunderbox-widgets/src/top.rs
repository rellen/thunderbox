//! The row rule that puts the rows in order by one column, with the largest
//! value first.
//!
//! The program `top` shows the processes of a machine in this form. The rule
//! knows nothing of a process. A data source returns a frame in which each row
//! describes one thing, and the rule puts those rows in order. A process, a
//! disk, and a container are three examples of such a thing.
//!
//! The top panel is the sheet panel with this rule. It differs from the table
//! panel in three ways:
//!
//! - The table panel keeps the order of the data, and it shows the last rows
//!   that fit. The top panel puts the rows in order by one column, and it shows
//!   the first rows that fit.
//! - The table panel puts the columns of two frames side by side. The top
//!   panel puts the rows of every frame into one list. A column of one frame
//!   joins the column of another frame that shows the same header.
//! - The settings of the panel describe the column of the dashboard, which the
//!   field `sort` names. Every other column keeps the settings that its data
//!   source states. A list of processes holds a share of the processor beside
//!   a count of bytes, and one unit cannot describe both. A column that the
//!   field `ranges` names takes the gradient too, with its own range (ADR
//!   0208 in `docs/contributor/adr`).
//!
//! The two panels draw a sheet with one function, so they share one layout.
//! The module `sheet_panel` holds the struct of both panels.

use std::collections::BTreeMap;

use thunderbox_core::{Field, Frame, Gradient, Lift, Values};

use crate::order::{SortKey, compare_in, key_of, largest_first as largest_value_first};
use crate::scroll::{RowPlace, first_row};
use crate::sheet_panel::Selected;
use crate::table::{Column, Sheet, entry, missing_entry, plain, weight_of, with_range};
use crate::{ClockZone, PanelOptions, Theme};

/// Puts the larger number first, and a row that holds no number last.
///
/// Two rows that hold the same number compare as equal. A stable sort then
/// keeps the order of the data for those two rows. The module `order` holds
/// the rule of every direction, and this function states the rule of a
/// column of numbers.
#[cfg(test)]
fn largest_first(a: Option<f64>, b: Option<f64>) -> std::cmp::Ordering {
    let key = |value: Option<f64>| value.map_or(SortKey::Missing, SortKey::Number);
    crate::order::compare(&key(a), &key(b))
}

/// One column of a top panel, before the panel builds its cells.
#[derive(Debug, Clone)]
pub(crate) struct Header {
    /// The text of the header.
    pub(crate) text: String,
    /// This field is `true` when a field of the column holds numbers.
    pub(crate) numbers: bool,
    /// This field is `true` when a field of the column is a series, which is
    /// a column of numbers that is not an identifier.
    pub(crate) series: bool,
    /// This field is `true` when a field of the column holds numbers or
    /// times. The column then puts its largest value first. The module
    /// `order` states the rule.
    pub(crate) largest_first: bool,
}

/// The columns of a top panel, and the field of each column in each frame.
///
/// The second value holds one list for each frame. A frame that holds no
/// field of a header holds `None` in the place of that header, and the first
/// field of a header wins.
pub(crate) type Columns<'f> = (Vec<Header>, Vec<Vec<Option<&'f Field>>>);

/// Returns the columns of a top panel, in the order in which the headers
/// first appear.
///
/// A column of one frame joins the column of another frame that shows the
/// same header.
pub(crate) fn columns_of(frames: &[Frame]) -> Columns<'_> {
    let mut headers: Vec<Header> = Vec::new();
    let mut lookup: Vec<Vec<Option<&Field>>> = Vec::with_capacity(frames.len());
    for frame in frames {
        let mut fields: Vec<Option<&Field>> = vec![None; headers.len()];
        for field in &frame.fields {
            let text = plain(&field.display_name());
            let index = match headers.iter().position(|h| h.text == text) {
                Some(index) => index,
                None => {
                    headers.push(Header {
                        text,
                        numbers: false,
                        series: false,
                        largest_first: false,
                    });
                    fields.push(None);
                    headers.len() - 1
                }
            };
            headers[index].numbers |= matches!(field.values, Values::F64(_));
            headers[index].series |= field.is_numeric();
            headers[index].largest_first |= largest_value_first(&field.values);
            if fields[index].is_none() {
                fields[index] = Some(field);
            }
        }
        lookup.push(fields);
    }
    // A frame that came before a new header holds no field of that header.
    for fields in &mut lookup {
        fields.resize(headers.len(), None);
    }
    (headers, lookup)
}

/// Returns the column of the dashboard, which is the column that `sort`
/// names, or the first series when `sort` is `None`.
///
/// The panel draws its settings in this column. The function returns `None`
/// when the frames hold no series and `sort` is `None`.
///
/// # Errors
///
/// The function returns the text of an error when `sort` names a header that
/// no column shows.
pub(crate) fn home_column(headers: &[Header], sort: Option<&str>) -> Result<Option<usize>, String> {
    match sort {
        Some(name) => match headers.iter().position(|h| h.text == name) {
            Some(index) => Ok(Some(index)),
            None => Err(format!("No column shows the header {name:?}.")),
        },
        None => Ok(headers.iter().position(|h| h.series)),
    }
}

/// Returns the column whose values lift the rows of the column `key`.
///
/// The first field of the column `key` that states `lift_by` names a header.
/// The function returns the column that shows that header. It returns `None`
/// in each of these cases:
///
/// - No field of the column states `lift_by`.
/// - No column shows the header.
/// - The header is the header of `key` itself.
pub(crate) fn lift_column(
    headers: &[Header],
    lookup: &[Vec<Option<&Field>>],
    key: usize,
) -> Option<usize> {
    let name = lookup
        .iter()
        .find_map(|fields| fields[key].and_then(|field| field.config.lift_by.as_deref()))?;
    headers
        .iter()
        .position(|header| header.text == name)
        .filter(|by| *by != key)
}

/// Returns the finite number of one row of a field.
///
/// The function returns `None` for a hole, for a value that is not finite, for
/// a field of another type, and for no field.
fn number_at(field: Option<&Field>, row: usize) -> Option<f64> {
    match &field?.values {
        Values::F64(values) => values.get(row).copied().flatten().filter(|v| v.is_finite()),
        _ => None,
    }
}

/// Returns the rows that the panel draws.
///
/// The function builds one column for each header that a field of the frames
/// shows, in the order in which the headers first appear. It puts the rows of
/// every frame into one list, and it puts that list in order by one column. A
/// frame that holds no field for a header shows the symbol of a value that is
/// not there in that column.
///
/// The column that `sort` names is the column of the dashboard. The first
/// series is the column of the dashboard when `sort` is `None`. The settings
/// of the panel describe that column. A person can choose another column with
/// a key, and `chosen` then names it. That column gives the order, and the
/// settings of the panel stay with the column of the dashboard. A `chosen`
/// header that no column shows has no effect. Each column that `colored`
/// names takes the thresholds of the panel too. It takes none of the other
/// settings of the panel (ADR 0195 in `docs/contributor/adr`).
///
/// Each column takes the range of its entry of `ranges` first. A column that
/// `ranges` names also takes the gradient of the panel, whatever column gives
/// the order. It takes the colours and the blend of the gradient, and no
/// stated level. The `min` and the `max` of the panel reach the column of the
/// dashboard alone. ADR 0208 in `docs/contributor/adr` records the rules.
///
/// The value `reversed = true` puts the rows in the reverse order of the
/// column, and the arrow of the header points the other way. A reversed order
/// lifts no row. ADR 0202 in `docs/contributor/adr` records the rule.
///
/// A column that gives the order and states `lift_by` then lifts its busy
/// rows. [`lift_column`] finds the column that lifts, and [`Lift::apply`]
/// moves the rows with the limits of `lift`. The lift comes before the view
/// takes its place in the order. ADR 0195 in `docs/contributor/adr` records
/// the rule.
///
/// The `limit` argument states how many rows the panel can show. The argument
/// `place` states where the view stands in the order. The function builds the
/// rows of the view only, and it counts the rows above and below the view. A
/// place after the last page gives the last page. ADR 0194 in
/// `docs/contributor/adr` records the rule.
///
/// The function returns `Ok(None)` when the frames hold no row. The panel then
/// reports that it holds no data. That check comes first, because a data
/// source can return an empty answer that holds no column at all.
///
/// # Errors
///
/// The function returns the text of an error when `sort` names a header that
/// no column shows.
#[allow(clippy::too_many_arguments)]
pub(crate) fn rank(
    frames: &[Frame],
    sort: Option<&str>,
    chosen: Option<&str>,
    place: RowPlace,
    lift: &Lift,
    reversed: bool,
    colored: &[String],
    options: &PanelOptions<'_>,
    ranges: Option<&BTreeMap<String, [f64; 2]>>,
    theme: &Theme,
    limit: usize,
    clock: ClockZone<'_>,
) -> Result<Option<Selected>, String> {
    let total: usize = frames.iter().map(Frame::len).sum();
    if total == 0 {
        return Ok(None);
    }

    let (headers, lookup) = columns_of(frames);
    let home = home_column(&headers, sort)?;
    let key = chosen
        .and_then(|name| headers.iter().position(|h| h.text == name))
        .or(home);
    let direction = key.is_some_and(|k| headers[k].largest_first);

    // One place for each row: the key, the index of the frame, and the row
    // inside it.
    let mut places: Vec<(SortKey<'_>, usize, usize)> = Vec::with_capacity(total);
    for (index, frame) in frames.iter().enumerate() {
        for row in 0..frame.len() {
            let value = match key {
                Some(k) => key_of(lookup[index][k], row, direction),
                None => SortKey::Missing,
            };
            places.push((value, index, row));
        }
    }
    // `sort_by` is a stable sort. Two rows that hold the same value therefore
    // keep the order of the data, and a list that refreshes stays calm.
    places.sort_by(|a, b| compare_in(&a.0, &b.0, reversed));
    // A reversed order lifts no row, as in btop (ADR 0202 in
    // docs/contributor/adr).
    if let Some(by) = key
        .filter(|_| !reversed)
        .and_then(|k| lift_column(&headers, &lookup, k))
    {
        lift.apply(&mut places, |(_, frame, row)| {
            number_at(lookup[*frame][by], *row)
        });
    }

    let shown = total.min(limit);
    // The view keeps its place by the position in the order, because the rows
    // change order at each refresh (ADR 0194 in docs/contributor/adr).
    let first = first_row(place, total, shown, false, None);
    let view = &places[first..first + shown];
    // The scale, the short form, and the form in bits describe a count of
    // bytes, and a column of another unit ignores all three. They therefore
    // reach every column. The gradient and its range describe one column, as
    // the unit does, so they stay with the column of the dashboard. A column
    // that the field `ranges` names is the one exception.
    let plain_options = PanelOptions {
        scale: options.scale,
        short: options.short,
        bits: options.bits,
        ..PanelOptions::default()
    };
    // A column that the field `threshold_columns` names takes the thresholds
    // of the panel too. It takes none of the other settings of the column of
    // the dashboard (ADR 0195 in docs/contributor/adr).
    let colored_options = PanelOptions {
        scale: options.scale,
        short: options.short,
        bits: options.bits,
        thresholds: options.thresholds,
        ..PanelOptions::default()
    };
    // A column that the field `ranges` names takes the gradient too, with its
    // own range, whatever column gives the order. A stated level holds a
    // value in the unit of the column of the dashboard. Such a column
    // therefore takes the colours of the gradient in equal parts of its
    // range. ADR 0208 in docs/contributor/adr records the rule.
    let named = |text: &str| ranges.is_some_and(|ranges| ranges.contains_key(text));
    let even = options
        .gradient
        .filter(|gradient| !gradient.levels.is_empty())
        .filter(|_| ranges.is_some_and(|ranges| !ranges.is_empty()))
        .map(|gradient| Gradient {
            colors: gradient.colors.clone(),
            levels: Vec::new(),
            blend: gradient.blend,
        });
    let named_gradient = even.as_ref().or(options.gradient);
    let columns = headers
        .into_iter()
        .enumerate()
        .map(|(column, header)| {
            // The unit and the decimal places of the panel describe the column
            // of the dashboard. Every other column keeps the settings of its
            // data source. A key that moves the order leaves the settings
            // where they are. ADR 0188 in docs/contributor/adr records why.
            let base = if home == Some(column) {
                *options
            } else if colored.contains(&header.text) {
                colored_options
            } else {
                plain_options
            };
            // The `min` and the `max` of the panel reach the column of the
            // dashboard alone. Each column takes the range of its own entry
            // of the field `ranges`.
            let base = if home != Some(column) && named(&header.text) {
                PanelOptions {
                    gradient: named_gradient,
                    ..base
                }
            } else {
                base
            };
            let settings = with_range(&base, ranges, &header.text);
            Column {
                header: header.text,
                entries: view
                    .iter()
                    .map(|(_, frame, row)| match lookup[*frame][column] {
                        Some(field) => entry(field, *row, &settings, theme, clock),
                        None => missing_entry(theme),
                    })
                    .collect(),
                right: header.numbers,
                left: false,
                // The first field of a header states whether a column of text
                // stands at the right, as it states the width.
                align_right: lookup
                    .iter()
                    .find_map(|fields| fields[column])
                    .is_some_and(|field| field.config.align_right),
                // The first field of a header states the width of the column.
                width: lookup
                    .iter()
                    .find_map(|fields| fields[column])
                    .and_then(|field| field.config.width)
                    .map(|width| usize::from(width).max(1)),
                flex: lookup
                    .iter()
                    .find_map(|fields| fields[column])
                    .map_or(1, |field| weight_of(&field.config)),
                sorted: key == Some(column),
                sortable: true,
                // The arrow of a reversed order points the other way.
                largest_first: header.largest_first != (reversed && key == Some(column)),
            }
        })
        .collect();
    Ok(Some(Selected {
        sheet: Sheet {
            columns,
            rows: shown,
        },
        above: first,
        below: total - first - shown,
        data_order: false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PanelData, TopPanel};
    use ratatui_core::buffer::Buffer;
    use ratatui_core::layout::Rect;
    use ratatui_core::style::{Color, Modifier};
    use ratatui_core::widgets::Widget;
    use std::cmp::Ordering;
    use std::collections::BTreeMap;
    use thunderbox_core::{FieldConfig, Threshold, Values};

    use crate::MISSING;

    /// Returns a column of text.
    fn text_field(name: &str, values: &[&str]) -> Field {
        Field {
            name: name.into(),
            values: Values::Str(values.iter().map(|v| Some((*v).to_string())).collect()),
            ..Default::default()
        }
    }

    /// Returns a column of numbers in this unit.
    fn number_field(name: &str, unit: &str, values: Vec<Option<f64>>) -> Field {
        Field::f64(name, values).with_config(FieldConfig {
            unit: Some(unit.into()),
            ..Default::default()
        })
    }

    /// Returns one frame that holds four processes.
    ///
    /// The column `cpu` puts the rows in the order cargo, editor, shell, init.
    /// The column `memory` puts them in the order init, editor, cargo, shell.
    /// The two orders differ, so a test can tell which column gave the order.
    fn processes() -> Vec<Frame> {
        vec![Frame::named(
            "processes",
            vec![
                text_field("pid", &["1", "2", "3", "4"]),
                text_field("name", &["init", "shell", "cargo", "editor"]),
                number_field(
                    "cpu",
                    "percent",
                    vec![Some(0.5), Some(2.0), Some(97.0), Some(12.0)],
                ),
                number_field(
                    "memory",
                    "bytes",
                    vec![Some(9.0e8), Some(8.0e6), Some(1.5e8), Some(3.0e8)],
                ),
            ],
        )]
    }

    /// Draws the panel into a plain buffer. This test needs no terminal backend
    /// and no terminal. That fact is the promise of this crate.
    fn render(panel: &TopPanel<'_>, w: u16, h: u16) -> Buffer {
        let area = Rect::new(0, 0, w, h);
        let mut buf = Buffer::empty(area);
        panel.render(area, &mut buf);
        buf
    }

    /// Draws the panel at a place inside a larger buffer, and checks that the
    /// panel wrote inside its own area only.
    ///
    /// The panel writes a note on its bottom border. A note that started one
    /// cell too far to the right would damage the panel beside it. The buffer
    /// of the helper above would hide that fault.
    fn render_beside_a_neighbour(panel: &TopPanel<'_>, w: u16, h: u16) {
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
            .map(|y| line(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Returns the text of one row of the buffer.
    fn line(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width)
            .map(|x| buf[(x, y)].symbol().to_string())
            .collect()
    }

    /// Returns the names of the processes, in the order that the panel drew
    /// them. The border takes the first row, and the header takes the second.
    fn names_in_order(buf: &Buffer) -> Vec<&'static str> {
        let mut out = Vec::new();
        for y in 2..buf.area.height {
            let row = line(buf, y);
            for name in ["init", "shell", "cargo", "editor"] {
                if row.contains(name) {
                    out.push(name);
                }
            }
        }
        out
    }

    #[test]
    fn the_panel_shows_that_the_data_source_has_not_answered() {
        let theme = Theme::default();
        let p = TopPanel::new("processes", PanelData::Loading, &theme);
        assert!(text(&render(&p, 30, 8)).contains("loading"));
    }

    #[test]
    fn the_panel_shows_the_text_of_an_error() {
        let theme = Theme::default();
        let p = TopPanel::new("processes", PanelData::Error("upstream refused"), &theme);
        let out = text(&render(&p, 40, 8));
        assert!(out.contains("upstream refused"), "{out}");
        assert!(
            out.contains("processes"),
            "The panel must still draw the title."
        );
    }

    #[test]
    fn the_panel_reports_that_it_has_no_data() {
        let theme = Theme::default();
        let empty: Vec<Frame> = vec![];
        let p = TopPanel::new("processes", PanelData::Frames(&empty), &theme).sort_by("cpu");
        assert!(
            text(&render(&p, 30, 8)).contains("no data"),
            "An answer that holds no row is not a fault of the sort column."
        );
    }

    /// The sysinfo data source returns this answer for a window that does not
    /// hold the present moment. The frame holds every column, and no row.
    #[test]
    fn the_panel_reports_no_data_for_columns_that_hold_no_row() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            text_field("name", &[]),
            number_field("cpu", "percent", vec![]),
        ])];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        assert!(text(&render(&p, 30, 8)).contains("no data"));
    }

    #[test]
    fn the_panel_puts_the_largest_value_of_the_column_first() {
        let theme = Theme::default();
        let f = processes();
        let by_cpu = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        assert_eq!(
            names_in_order(&render(&by_cpu, 40, 8)),
            vec!["cargo", "editor", "shell", "init"],
            "The column cpu gives the order."
        );
        let by_memory = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("memory");
        assert_eq!(
            names_in_order(&render(&by_memory, 40, 8)),
            vec!["init", "editor", "cargo", "shell"],
            "The column memory gives the order."
        );
    }

    #[test]
    fn a_panel_that_names_no_column_takes_its_first_column_of_numbers() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        assert_eq!(
            names_in_order(&render(&p, 40, 8)),
            vec!["cargo", "editor", "shell", "init"],
            "The first column of numbers is cpu. The text columns before it give no order."
        );
    }

    /// Most processes of a machine use no share of the processor. A list that
    /// refreshed would put those rows in a new order each time, and the rows
    /// would jump about. The panel keeps the order of the data instead.
    #[test]
    fn two_rows_that_hold_the_same_number_keep_the_order_of_the_data() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            text_field("name", &["init", "shell", "cargo", "editor"]),
            number_field("cpu", "percent", vec![Some(0.0); 4]),
        ])];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        assert_eq!(
            names_in_order(&render(&p, 40, 8)),
            vec!["init", "shell", "cargo", "editor"]
        );
    }

    #[test]
    fn a_row_that_holds_no_number_comes_last() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![
            text_field("name", &["init", "shell", "cargo", "editor"]),
            number_field(
                "cpu",
                "percent",
                vec![None, Some(1.0), Some(f64::NAN), Some(5.0)],
            ),
        ])];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let buf = render(&p, 40, 8);
        assert_eq!(
            names_in_order(&buf),
            vec!["editor", "shell", "init", "cargo"],
            "A hole and a value that is not finite come last, in the order of the data."
        );
        assert_eq!(
            text(&buf).matches(MISSING).count(),
            2,
            "The panel draws the symbol for each row that holds no number."
        );
    }

    #[test]
    fn the_panel_reports_a_sort_column_that_the_data_does_not_hold() {
        let theme = Theme::default();
        let f = processes();
        for name in ["threads", "Name"] {
            let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by(name);
            let out = text(&render(&p, 70, 8));
            assert!(
                out.contains("No column shows the header"),
                "The panel must name the fault. {name} {out}"
            );
            assert!(
                out.contains(name),
                "The message must name the column. {name} {out}"
            );
            assert!(
                !out.contains("cargo"),
                "The panel draws no rows in an order that nobody asked for. {out}"
            );
        }
    }

    #[test]
    fn the_panel_shows_the_first_rows_and_counts_the_rows_below_the_view() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        // The border takes two rows, and the header takes one. Two rows fit.
        let buf = render(&p, 40, 5);
        assert_eq!(names_in_order(&buf), vec!["cargo", "editor"]);
        assert!(
            line(&buf, 4).contains("2 rows are below."),
            "The bottom border must count the rows below the view. {}",
            text(&buf)
        );
        assert!(
            line(&buf, 4).starts_with('╰') && line(&buf, 4).ends_with('╯'),
            "The note must leave the corners of the border. {}",
            text(&buf)
        );
    }

    #[test]
    fn the_note_takes_a_short_form_in_a_narrow_panel() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let buf = render(&p, 12, 5);
        assert!(line(&buf, 4).contains("\u{2193}2"), "{}", text(&buf));
    }

    /// Checks each cell of the bottom row of a panel that drops rows.
    ///
    /// A panel of the same width that drops no row gives the border. The note
    /// must stand at the right end of the inner width. It must take the
    /// symbol and the muted colour of the note, over the style of the border.
    /// Every other cell must stay as the border draws it, and that includes
    /// the two corners.
    fn check_the_note_cells(width: u16, note: &str, focused: bool) {
        let theme = Theme::default();
        let f = processes();
        let panel = |h: u16| {
            let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
                .sort_by("cpu")
                .focused(focused);
            render(&p, width, h)
        };
        let with_note = panel(5);
        let border = panel(8);
        let length = u16::try_from(note.chars().count()).expect("The note is short.");
        let start = width - 1 - length;
        let mut note_chars = note.chars();
        for x in 0..width {
            let found = &with_note[(x, 4)];
            let base = &border[(x, 7)];
            if x >= start && x < start + length {
                let expected = note_chars.next().expect("The note holds this cell.");
                assert_eq!(found.symbol(), expected.to_string(), "The cell {x}.");
                assert_eq!(
                    found.style(),
                    base.style().patch(theme.muted),
                    "The cell {x} takes the muted style over the border."
                );
            } else {
                assert_eq!(found.symbol(), base.symbol(), "The cell {x}.");
                assert_eq!(found.style(), base.style(), "The cell {x}.");
            }
        }
    }

    #[test]
    fn the_note_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style() {
        check_the_note_cells(40, "2 rows are below.", false);
    }

    #[test]
    fn the_short_note_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style() {
        check_the_note_cells(12, "\u{2193}2", false);
    }

    #[test]
    fn the_note_of_a_selected_panel_keeps_the_focused_border_around_it() {
        check_the_note_cells(40, "2 rows are below.", true);
    }

    #[test]
    fn the_panel_writes_no_note_when_every_row_fits() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let buf = render(&p, 40, 8);
        assert!(
            !text(&buf).contains("fit") && !text(&buf).contains('+'),
            "{}",
            text(&buf)
        );
    }

    /// The note counts the rows of the data and not the rows that the panel
    /// draws. A panel that holds room for the header alone drops every row.
    #[test]
    fn a_panel_that_holds_room_for_the_header_alone_counts_every_row() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let buf = render(&p, 40, 3);
        assert!(
            line(&buf, 1).contains("cpu"),
            "The header must stay. {}",
            text(&buf)
        );
        assert!(
            line(&buf, 2).contains("4 rows are below."),
            "{}",
            text(&buf)
        );
    }

    #[test]
    fn the_rows_of_two_frames_join_into_one_list() {
        let theme = Theme::default();
        let f = vec![
            Frame::named(
                "this",
                vec![
                    text_field("pid", &["1", "2"]),
                    text_field("name", &["init", "shell"]),
                    number_field("cpu", "percent", vec![Some(3.0), Some(1.0)]),
                ],
            ),
            Frame::named(
                "that",
                vec![
                    text_field("name", &["cargo", "editor"]),
                    number_field("cpu", "percent", vec![Some(50.0), Some(2.0)]),
                    text_field("host", &["beta", "beta"]),
                ],
            ),
        ];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let buf = render(&p, 40, 8);
        assert_eq!(
            names_in_order(&buf),
            vec!["cargo", "init", "editor", "shell"],
            "The panel ranks the rows of both frames together. {}",
            text(&buf)
        );
        let header = line(&buf, 1);
        for column in ["pid", "name", "cpu", "host"] {
            assert!(
                header.contains(column),
                "One header for each name. {column} {header}"
            );
        }
        assert_eq!(
            text(&buf).matches(MISSING).count(),
            4,
            "Each frame lacks one column for two rows. {}",
            text(&buf)
        );
    }

    /// A list of processes holds a share of the processor beside a count of
    /// bytes. The unit of the panel would turn the count of bytes into a share
    /// if it reached every column.
    #[test]
    fn the_settings_of_the_panel_describe_the_column_that_gives_the_order() {
        let theme = Theme::default();
        let f = processes();
        let options = PanelOptions {
            unit: Some("percent"),
            decimals: Some(1),
            ..Default::default()
        };
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(options);
        let out = text(&render(&p, 40, 8));
        assert!(
            out.contains("97.0%"),
            "The panel sets the column cpu. {out}"
        );
        assert!(
            out.contains("143MiB"),
            "The column memory keeps the unit of its data source. {out}"
        );
    }

    /// The scale and the short form describe a count of bytes, so they reach
    /// every column. The unit and the decimal places of the panel describe the
    /// column that gives the order alone.
    #[test]
    fn the_scale_and_the_short_form_of_the_panel_reach_every_column() {
        let theme = Theme::default();
        let f = processes();
        let options = PanelOptions {
            unit: Some("percent"),
            scale: Some(thunderbox_core::Scale::Si),
            short: Some(true),
            ..Default::default()
        };
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(options);
        let out = text(&render(&p, 40, 8));
        assert!(
            out.contains("150M") && !out.contains("150MB") && !out.contains("143Mi"),
            "The column memory takes the SI scale and the short form. {out}"
        );
        assert!(out.contains("97%"), "The column cpu keeps its unit. {out}");
    }

    /// The field `bits` reaches every column of bytes, as `scale` and `short`
    /// do, and a column of another unit ignores it.
    #[test]
    fn the_bits_field_of_the_panel_reaches_every_column_of_bytes() {
        let theme = Theme::default();
        let f = processes();
        let options = PanelOptions {
            unit: Some("percent"),
            scale: Some(thunderbox_core::Scale::Si),
            short: Some(true),
            bits: Some(true),
            ..Default::default()
        };
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(options);
        let out = text(&render(&p, 40, 8));
        assert!(
            out.contains("1.2G") && !out.contains("150M"),
            "The column memory holds 150 MB, and the panel writes 1.2 Gb. {out}"
        );
        assert!(out.contains("97%"), "The column cpu keeps its unit. {out}");
    }

    #[test]
    fn a_threshold_of_the_panel_colours_the_column_that_gives_the_order_alone() {
        let theme = Theme::default();
        let f = processes();
        let list = [Threshold {
            value: 50.0,
            color: "critical".into(),
        }];
        let options = PanelOptions {
            thresholds: &list,
            ..Default::default()
        };
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(options);
        let buf = render(&p, 40, 8);
        let red: String = buf
            .content
            .iter()
            .filter(|c| c.fg == theme.critical && c.symbol() != " ")
            .map(|c| c.symbol().to_string())
            .collect();
        // The sign `%` is the unit, and the unit keeps the style of plain
        // text. Only the digits of the number take the colour.
        assert_eq!(
            red, "97",
            "Each count of bytes passes 50, and no count of bytes may turn red."
        );
    }

    #[test]
    fn the_header_of_the_column_that_gives_the_order_carries_a_line() {
        let theme = Theme::default();
        let f = processes();
        for (column, other) in [("cpu", "memory"), ("memory", "cpu")] {
            let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by(column);
            let buf = render(&p, 40, 8);
            let marked: String = (0..buf.area.width)
                .map(|x| &buf[(x, 1)])
                .filter(|c| c.modifier.contains(Modifier::UNDERLINED))
                .map(|c| c.symbol().to_string())
                .collect();
            assert!(
                marked.contains(column) && !marked.contains(other),
                "The line marks {column} alone. It marks {marked:?}."
            );
        }
    }

    #[test]
    fn a_panel_that_holds_no_column_of_numbers_keeps_the_order_of_the_data() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![text_field(
            "name",
            &["init", "shell", "cargo", "editor"],
        )])];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let buf = render(&p, 40, 8);
        assert_eq!(
            names_in_order(&buf),
            vec!["init", "shell", "cargo", "editor"]
        );
        assert!(
            !buf.content
                .iter()
                .any(|c| c.modifier.contains(Modifier::UNDERLINED)),
            "No column gives the order, so the panel marks none."
        );
    }

    #[test]
    fn the_panel_draws_nothing_in_a_small_area() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        for (w, h) in [(0, 0), (1, 1), (2, 2), (2, 20), (20, 2)] {
            let out = text(&render(&p, w, h));
            assert!(out.chars().all(|c| c == ' ' || c == '\n'), "{out}");
        }
    }

    #[test]
    fn the_panel_draws_every_size_of_area_inside_its_area() {
        let theme = Theme::default();
        let many: Vec<Option<f64>> = (0..500).map(|i| Some(f64::from(i % 37))).collect();
        let names: Vec<String> = (0..500).map(|i| format!("process{i}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let f = vec![
            Frame::new(vec![
                text_field("name", &names),
                number_field("cpu", "percent", many),
            ]),
            Frame::new(vec![number_field("cpu", "percent", vec![None])]),
        ];
        let p = TopPanel::new(
            "A list of processes with a very long title",
            PanelData::Frames(&f),
            &theme,
        )
        .sort_by("cpu")
        .focused(true);
        for (w, h) in [(120, 40), (200, 1), (1, 200), (200, 3)] {
            let _ = render(&p, w, h);
        }
        // Every small size follows. A panel that a person makes smaller passes
        // through each of them.
        for w in 0..40_u16 {
            for h in 0..10_u16 {
                render_beside_a_neighbour(&p, w, h);
            }
        }
    }

    #[test]
    fn largest_first_puts_a_row_that_holds_no_number_last() {
        assert_eq!(largest_first(Some(2.0), Some(1.0)), Ordering::Less);
        assert_eq!(largest_first(Some(1.0), Some(2.0)), Ordering::Greater);
        assert_eq!(largest_first(Some(1.0), Some(1.0)), Ordering::Equal);
        assert_eq!(largest_first(Some(0.0), None), Ordering::Less);
        assert_eq!(largest_first(None, Some(0.0)), Ordering::Greater);
        assert_eq!(largest_first(None, None), Ordering::Equal);
    }

    #[test]
    fn rank_counts_the_rows_below_the_view() {
        let theme = Theme::default();
        let f = processes();
        let ranked = rank(
            &f,
            Some("cpu"),
            None,
            RowPlace::Follow,
            &Lift::default(),
            false,
            &[],
            &PanelOptions::default(),
            None,
            &theme,
            3,
            ClockZone::Utc,
        )
        .expect("The data holds the column cpu.")
        .expect("The data holds rows.");
        assert_eq!(ranked.sheet.rows, 3);
        assert_eq!((ranked.above, ranked.below), (0, 1));
        assert!(
            ranked.sheet.columns.iter().all(|c| c.entries.len() == 3),
            "Each column holds one entry for each row that the panel shows."
        );
    }

    /// Returns one frame that holds four processes, with the number of each
    /// process as an identifier in the first column.
    fn processes_with_identifiers() -> Vec<Frame> {
        vec![Frame::named(
            "processes",
            vec![
                Field::f64("pid", vec![Some(1.0), Some(2.0), Some(3.0), Some(1234.0)]).with_config(
                    FieldConfig {
                        identifier: true,
                        ..Default::default()
                    },
                ),
                text_field("name", &["init", "shell", "cargo", "editor"]),
                number_field(
                    "cpu",
                    "percent",
                    vec![Some(0.5), Some(2.0), Some(97.0), Some(12.0)],
                ),
            ],
        )]
    }

    #[test]
    fn the_panel_puts_an_identifier_at_the_right_of_its_column() {
        let theme = Theme::default();
        let f = processes_with_identifiers();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let buf = render(&p, 40, 8);
        let out = text(&buf);
        assert!(out.contains("1234"), "No letter of the scale. {out}");
        let row_of = |name: &str| {
            out.lines()
                .find(|l| l.contains(name))
                .unwrap_or_else(|| panic!("The row of {name} is missing. {out}"))
                .chars()
                .collect::<Vec<_>>()
        };
        let long = row_of("editor");
        let short = row_of("init");
        let start = long.iter().position(|c| *c == '1').unwrap();
        assert_eq!(&long[start..start + 4].iter().collect::<String>(), "1234");
        assert_eq!(
            short[start + 3],
            '1',
            "The short number must end where the long number ends. {out}"
        );
        let header: Vec<char> = out.lines().nth(1).unwrap().chars().collect();
        assert_eq!(
            &header[start + 1..start + 4].iter().collect::<String>(),
            "pid",
            "The header must end where the long number ends. {out}"
        );
    }

    #[test]
    fn a_panel_that_names_no_column_skips_an_identifier() {
        let theme = Theme::default();
        let f = processes_with_identifiers();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        assert_eq!(
            names_in_order(&render(&p, 40, 8)),
            vec!["cargo", "editor", "shell", "init"],
            "The first column of numbers that is not an identifier is cpu."
        );
    }

    #[test]
    fn a_sort_column_that_is_an_identifier_puts_the_largest_number_first() {
        let theme = Theme::default();
        let f = processes_with_identifiers();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("pid");
        let buf = render(&p, 70, 8);
        assert!(!text(&buf).contains("No column"), "{}", text(&buf));
        assert_eq!(
            names_in_order(&buf),
            vec!["editor", "cargo", "shell", "init"]
        );
    }

    #[test]
    fn the_columns_of_the_panel_start_at_the_same_cells_when_the_text_of_the_cells_changes() {
        let theme = Theme::default();
        let build = |pid: &str, name: &str| {
            vec![Frame::new(vec![
                text_field("pid", &[pid, pid]),
                text_field("name", &[name, name]),
                number_field("cpu", "percent", vec![Some(5.0), Some(50.0)]),
            ])]
        };
        let header_of = |frames: &[Frame]| {
            let p = TopPanel::new("top", PanelData::Frames(frames), &theme);
            line(&render(&p, 32, 6), 1)
        };
        let short = header_of(&build("1", "sh"));
        let long = header_of(&build("1234567", "a very long process name"));
        // The 30 inner cells hold three columns of 10, 9, and 9 cells.
        let at = short.chars().take_while(|c| *c != 'n').count();
        assert_eq!(at, 12, "{short}");
        assert_eq!(
            short, long,
            "The text of a cell must not move a header. {short} {long}"
        );
    }

    #[test]
    fn the_columns_of_the_panel_fill_the_width_of_the_panel() {
        let theme = Theme::default();
        let f = processes();
        let p = TopPanel::new("top", PanelData::Frames(&f), &theme);
        for w in [31_u16, 40, 50] {
            let header: Vec<char> = line(&render(&p, w, 8), 1).chars().collect();
            // The header keeps one cell for the arrow of the order, so a
            // narrow panel cuts it, and its full stop ends the text then.
            assert!(
                matches!(header[usize::from(w) - 2], 'y' | '.'),
                "The header memory ends at the last inner cell. {header:?}"
            );
        }
    }

    #[test]
    fn the_panel_keeps_a_column_of_numbers_at_the_left_when_the_dashboard_names_it() {
        let theme = Theme::default();
        let f = processes();
        let names = vec!["cpu".to_string()];
        let plain_panel = TopPanel::new("top", PanelData::Frames(&f), &theme).sort_by("cpu");
        let named = TopPanel::new("top", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .left(&names);
        let right = render(&plain_panel, 40, 8);
        let left = render(&named, 40, 8);
        // The 38 inner cells hold four columns of 9, 9, 9, and 8 cells and
        // three gaps. The column `cpu` takes the third place, from the cell 21.
        assert_eq!(
            line(&right, 1).chars().nth(21 + 6),
            Some('c'),
            "{}",
            line(&right, 1)
        );
        assert_eq!(
            line(&left, 1).chars().nth(21),
            Some('c'),
            "{}",
            line(&left, 1)
        );
        assert_eq!(
            line(&left, 2).chars().skip(21).take(5).collect::<String>(),
            "97%  ",
            "The cell of the column must stand at the left. {}",
            line(&left, 2)
        );
        assert_eq!(
            line(&right, 2).chars().skip(21).take(9).collect::<String>(),
            "      97%",
            "{}",
            line(&right, 2)
        );
    }

    #[test]
    fn the_column_pid_of_a_panel_that_names_no_left_column_stands_at_the_right() {
        let theme = Theme::default();
        let f = processes_with_identifiers();
        let named = vec!["name".to_string()];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).left(&named);
        let out = text(&render(&p, 40, 8));
        let header: Vec<char> = out.lines().nth(1).unwrap().chars().collect();
        // The 38 inner cells hold three columns of 12 cells. The first column
        // runs from the cell 1 to the cell 12. The header ends at the cell 12,
        // and so does the number 1234.
        assert_eq!(header[10..13].iter().collect::<String>(), "pid", "{out}");
        assert!(
            out.lines()
                .any(|l| l.chars().skip(9).take(4).collect::<String>() == "1234"),
            "{out}"
        );
    }

    #[test]
    fn the_panel_keeps_the_column_pid_at_the_left_when_the_dashboard_names_it() {
        let theme = Theme::default();
        let f = processes_with_identifiers();
        let names = vec!["pid".to_string()];
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).left(&names);
        let out = text(&render(&p, 40, 8));
        let header = out.lines().nth(1).unwrap();
        assert!(header.starts_with("\u{2502}pid "), "{out}");
        assert!(
            out.lines().any(|l| l.starts_with("\u{2502}1234 ")),
            "The cell must stand at the left. {out}"
        );
        assert!(out.lines().any(|l| l.starts_with("\u{2502}1    ")), "{out}");
    }
    #[test]
    fn the_panel_drops_decimal_places_of_a_number_that_does_not_fit_its_column() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![Field::f64("v", vec![Some(12_300_000.0)])])];
        let p = TopPanel::new("T", PanelData::Frames(&f), &theme);
        // The panel holds one column of four cells, inside a border of two.
        let narrow = text(&render(&p, 6, 4));
        assert!(
            narrow.lines().nth(2).unwrap_or_default().contains("12M"),
            "{narrow}"
        );
        assert!(!narrow.contains("12.3M"), "{narrow}");
        let wide = text(&render(&p, 7, 4));
        assert!(
            wide.lines().nth(2).unwrap_or_default().contains("12.3M"),
            "{wide}"
        );
    }

    #[test]
    fn the_panel_draws_the_symbol_for_a_number_that_has_no_shorter_form_that_fits() {
        let theme = Theme::default();
        let f = vec![Frame::new(vec![number_field(
            "v",
            "bytes",
            vec![Some(855.0 * 1_048_576.0)],
        )])];
        let p = TopPanel::new("T", PanelData::Frames(&f), &theme);
        let out = text(&render(&p, 6, 4));
        assert!(!out.contains("855"), "{out}");
        assert!(
            out.lines()
                .nth(2)
                .unwrap_or_default()
                .contains(crate::MISSING),
            "{out}"
        );
    }

    /// Returns one frame of processes in the shape of the process list. The
    /// column `MemB` holds bytes in the short form. The columns `pid`, `cpu`,
    /// and `MemB` state the widths 6, 4, and 5.
    fn processes_with_widths(names: &[&str]) -> Vec<Frame> {
        let sized = |field: Field, width: u16| {
            let mut config = field.config.clone();
            config.width = Some(width);
            field.with_config(config)
        };
        let rows = names.len();
        vec![Frame::named(
            "processes",
            vec![
                sized(
                    Field::f64("pid", vec![Some(1.0); rows]).with_config(FieldConfig {
                        identifier: true,
                        ..Default::default()
                    }),
                    6,
                ),
                text_field("name", names),
                sized(number_field("cpu", "percent", vec![Some(5.0); rows]), 4),
                sized(
                    Field::f64("MemB", vec![Some(12_000_000.0); rows]).with_config(FieldConfig {
                        unit: Some("bytes".into()),
                        short: Some(true),
                        ..Default::default()
                    }),
                    5,
                ),
            ],
        )]
    }

    #[test]
    fn the_panel_gives_the_process_columns_the_widths_that_the_data_source_states() {
        let theme = Theme::default();
        let f = processes_with_widths(&["init", "shell"]);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let header = line(&render(&p, 40, 8), 1);
        // The 38 inner cells hold the widths 6, 4, and 5, three gaps, and the
        // name with the other 20 cells. The `pid` ends at the cell 6, and the
        // name starts at the cell 8. The `cpu` ends at the cell 32, and the
        // `MemB` ends at the cell 38.
        assert_eq!(
            header.chars().skip(4).take(3).collect::<String>(),
            "pid",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(8).take(4).collect::<String>(),
            "name",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(30).take(3).collect::<String>(),
            "cpu",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(35).take(4).collect::<String>(),
            "MemB",
            "{header}"
        );
        let row = line(&render(&p, 40, 8), 2);
        assert_eq!(
            row.chars().skip(34).take(5).collect::<String>(),
            " 11Mi",
            "{row}"
        );
    }

    /// Returns one frame of processes in the shape of the process list. The
    /// column `user` takes 8 cells, and it stands after the column `pid`.
    fn processes_with_users(users: &[&str]) -> Vec<Frame> {
        let rows = users.len();
        let mut user = text_field("user", users);
        user.config.width = Some(8);
        let mut pid = Field::f64("pid", vec![Some(1.0); rows]).with_config(FieldConfig {
            identifier: true,
            ..Default::default()
        });
        pid.config.width = Some(6);
        let mut cpu = number_field("cpu", "percent", vec![Some(5.0); rows]);
        cpu.config.width = Some(4);
        vec![Frame::named(
            "processes",
            vec![pid, user, text_field("name", &vec!["init"; rows]), cpu],
        )]
    }

    #[test]
    fn the_panel_draws_the_column_user_in_8_cells_and_cuts_a_longer_name() {
        let theme = Theme::default();
        let f = processes_with_users(&["root", "a_user_with_a_long_name"]);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
        let out = render(&p, 40, 8);
        // The 38 inner cells hold 6 and 8 cells, 4 cells of `cpu`, three gaps,
        // and 17 cells of the name. The `user` starts at the cell 8.
        let header = line(&out, 1);
        assert_eq!(
            header.chars().skip(8).take(4).collect::<String>(),
            "user",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(17).take(4).collect::<String>(),
            "name",
            "The name starts after the 8 cells of the column user. {header}"
        );
        let cells = |row: u16| line(&out, row).chars().skip(8).take(8).collect::<String>();
        let rows = [cells(2), cells(3)];
        assert!(rows.contains(&"root    ".to_string()), "{rows:?}");
        assert!(
            rows.contains(&"a_user_.".to_string()),
            "A name of more than 8 cells keeps 7 cells and a full stop. {rows:?}"
        );
    }

    #[test]
    fn a_sort_column_that_holds_text_puts_the_text_from_a_to_z() {
        let theme = Theme::default();
        let f = processes_with_users(&["root", "build"]);
        let by_user = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("user");
        let out = text(&render(&by_user, 70, 8));
        assert!(!out.contains("No column"), "{out}");
        let lines: Vec<&str> = out.lines().collect();
        assert!(
            lines[2].contains("build") && lines[3].contains("root"),
            "The text build comes before the text root. {out}"
        );
        let by_default = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let header = line(&render(&by_default, 70, 8), 1);
        assert!(
            header.contains("\u{25bc}cpu"),
            "A panel that names no column takes the column cpu. {header}"
        );
    }

    #[test]
    fn the_process_columns_stay_at_the_same_cells_when_the_rows_change() {
        let theme = Theme::default();
        let header_of = |names: &[&str]| {
            let f = processes_with_widths(names);
            let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
            line(&render(&p, 40, 8), 1)
        };
        assert_eq!(
            header_of(&["a"]),
            header_of(&["a very long name of a process", "b"])
        );
    }

    #[test]
    fn the_widths_of_the_panel_replace_the_widths_of_the_process_columns() {
        let theme = Theme::default();
        let f = processes_with_widths(&["init"]);
        let widths = BTreeMap::from([("pid".to_string(), 8_u16), ("cpu".to_string(), 5)]);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).widths(&widths);
        let header = line(&render(&p, 40, 8), 1);
        // The widths are 8, 5, and 5, so the name takes 38 - 18 - 3 = 17 cells
        // and starts at the cell 10.
        assert_eq!(
            header.chars().skip(6).take(3).collect::<String>(),
            "pid",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(10).take(4).collect::<String>(),
            "name",
            "{header}"
        );
        assert_eq!(
            header.chars().skip(30).take(3).collect::<String>(),
            "cpu",
            "{header}"
        );
    }

    #[test]
    fn the_panel_takes_the_width_of_the_first_field_of_a_header() {
        let theme = Theme::default();
        let mut f = processes_with_widths(&["init"]);
        // A second frame holds the same headers and states other widths. The
        // first frame wins.
        let mut second = processes_with_widths(&["shell"]);
        for field in &mut second[0].fields {
            field.config.width = Some(9);
        }
        f.extend(second);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let header = line(&render(&p, 40, 8), 1);
        assert_eq!(
            header.chars().skip(4).take(3).collect::<String>(),
            "pid",
            "{header}"
        );
    }

    /// Returns the list of four processes, with thresholds of the data
    /// source. The column `cpu` carries two thresholds, and the column `memory`
    /// carries one.
    fn processes_with_thresholds() -> Vec<Frame> {
        let mut f = processes();
        let cpu = f[0].fields[2].clone();
        f[0].fields[2] = cpu.with_config(FieldConfig {
            unit: Some("percent".into()),
            thresholds: vec![
                Threshold {
                    value: 1.0,
                    color: "warning".into(),
                },
                Threshold {
                    value: 90.0,
                    color: "critical".into(),
                },
            ],
            ..Default::default()
        });
        let memory = f[0].fields[3].clone();
        f[0].fields[3] = memory.with_config(FieldConfig {
            unit: Some("bytes".into()),
            thresholds: vec![Threshold {
                value: 8.0e8,
                color: "critical".into(),
            }],
            ..Default::default()
        });
        f
    }

    #[test]
    fn a_gradient_of_a_top_panel_wins_over_the_thresholds_of_the_column_that_gives_the_order() {
        let theme = Theme::default();
        let f = processes_with_thresholds();
        let gradient = thunderbox_core::Gradient::default();
        let draw = |options| {
            let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
                .sort_by("cpu")
                .options(options);
            render(&p, 44, 8)
        };
        // With no gradient, the thresholds of the data source give the colour.
        let plain = draw(PanelOptions::default());
        assert_eq!(crate::panel::colour_of(&plain, "97%"), Some(theme.critical));
        assert_eq!(crate::panel::colour_of(&plain, "12%"), Some(theme.warning));
        let coloured = draw(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            gradient: Some(&gradient),
            ..Default::default()
        });
        let out = text(&coloured);
        for (cell, want) in [
            ("97%", Color::Red),
            // The value 12 reaches the threshold `warning` of the column. The
            // gradient wins, and 12 is in the first third of 0 to 100.
            ("12%", Color::Green),
            ("2%", Color::Green),
        ] {
            assert_eq!(
                crate::panel::colour_of(&coloured, cell),
                Some(want),
                "The cell {cell}. {out}"
            );
        }
    }

    /// The limits and the thresholds of a top panel describe the column that
    /// gives the order. The gradient follows the same rule.
    #[test]
    fn a_gradient_of_a_top_panel_leaves_each_other_column_to_its_data_source() {
        let theme = Theme::default();
        let f = processes_with_thresholds();
        let gradient = thunderbox_core::Gradient::default();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(100.0),
                gradient: Some(&gradient),
                ..Default::default()
            });
        let buf = render(&p, 44, 8);
        let out = text(&buf);
        // The process `init` holds 900000000 bytes, which reaches the
        // threshold of the column `memory`.
        assert_eq!(
            crate::panel::colour_of(&buf, "858MiB"),
            Some(theme.critical),
            "{out}"
        );
        assert_eq!(
            crate::panel::colour_of(&buf, "143MiB"),
            theme.text.fg,
            "{out}"
        );
    }

    /// Returns one frame that holds three processes with a low, a middle, and
    /// a high number in the column `cpu`.
    fn three_loads() -> Vec<Frame> {
        vec![Frame::named(
            "processes",
            vec![
                text_field("name", &["idle", "editor", "cargo"]),
                number_field("cpu", "percent", vec![Some(10.0), Some(50.0), Some(90.0)]),
            ],
        )]
    }

    #[test]
    fn a_gradient_colours_the_number_of_the_column_that_gives_the_order_by_its_value() {
        let theme = Theme::default();
        let f = three_loads();
        let gradient = thunderbox_core::Gradient::default();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(100.0),
                gradient: Some(&gradient),
                ..Default::default()
            });
        let buf = render(&p, 40, 8);
        let out = text(&buf);
        for (cell, want) in [
            ("10%", Color::Green),
            ("50%", Color::Yellow),
            ("90%", Color::Red),
        ] {
            assert_eq!(
                crate::panel::colour_of(&buf, cell),
                Some(want),
                "The number {cell}. {out}"
            );
        }
    }

    #[test]
    fn a_panel_with_no_gradient_writes_the_number_of_a_top_panel_in_the_colour_of_the_text() {
        let theme = Theme::default();
        let f = three_loads();
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
            .sort_by("cpu")
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(100.0),
                ..Default::default()
            });
        let buf = render(&p, 40, 8);
        for cell in ["10%", "50%", "90%"] {
            assert_eq!(crate::panel::colour_of(&buf, cell), theme.text.fg);
        }
    }
    /// Returns one frame of processes whose columns `name` and `user` state a
    /// weight and no width.
    fn processes_with_weights(name_weight: u32, user_weight: u32) -> Vec<Frame> {
        let weighted = |mut field: Field, weight: u32| {
            field.config.flex = Some(weight);
            field
        };
        let mut pid = Field::f64("pid", vec![Some(1.0); 2]).with_config(FieldConfig {
            identifier: true,
            ..Default::default()
        });
        pid.config.width = Some(6);
        let mut cpu = number_field("cpu", "percent", vec![Some(5.0); 2]);
        cpu.config.width = Some(4);
        vec![Frame::named(
            "processes",
            vec![
                pid,
                weighted(text_field("name", &["init", "shell"]), name_weight),
                weighted(text_field("user", &["root", "guest"]), user_weight),
                cpu,
            ],
        )]
    }

    #[test]
    fn the_panel_shares_the_free_room_among_the_columns_in_the_ratio_of_their_weights() {
        let theme = Theme::default();
        let f = processes_with_weights(3, 1);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let header = line(&render(&p, 40, 8), 1);
        // The 38 inner cells hold the widths 6 and 4, three gaps, and 25 cells
        // for the two columns of text. The shares 18.75 and 6.25 give 19 and 6
        // cells, so `name` starts at the cell 8 and `user` at the cell 28.
        let at =
            |start: usize, count: usize| header.chars().skip(start).take(count).collect::<String>();
        assert_eq!(at(8, 4), "name", "{header}");
        assert_eq!(at(28, 4), "user", "{header}");
        // The weights 1 and 1 give 13 and 12 cells, so `user` starts at 22.
        let f = processes_with_weights(1, 1);
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        let header = line(&render(&p, 40, 8), 1);
        let at =
            |start: usize, count: usize| header.chars().skip(start).take(count).collect::<String>();
        assert_eq!(at(22, 4), "user", "{header}");
    }
}

#[cfg(test)]
#[path = "lift_tests.rs"]
mod lift_tests;

#[cfg(test)]
#[path = "reverse_tests.rs"]
mod reverse_tests;
