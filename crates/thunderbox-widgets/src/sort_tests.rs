//! Tests of the order that a key of the sort gives a sheet panel.
//!
//! ADR 0188 in `docs/contributor/adr` records each rule.

use super::*;
use crate::panel::colour_of;
use crate::table::{ASCENDING, DESCENDING};
use crate::{PanelOptions, TablePanel, TopPanel};
use ratatui_core::style::Modifier;
use thunderbox_core::{Field, FieldConfig, Frame, Threshold, Values};

/// Returns a column of text.
fn text_field(name: &str, values: &[Option<&str>]) -> Field {
    Field {
        name: name.into(),
        values: Values::Str(values.iter().map(|v| v.map(str::to_string)).collect()),
        ..Default::default()
    }
}

/// Returns one frame that holds four processes.
///
/// The column `cpu` puts the rows in the order cargo, editor, shell, init.
/// The column `memory` puts them in the order init, editor, cargo, shell. The
/// column `name` puts them in the order cargo, editor, init, shell. The
/// column `pid` is an identifier, and it puts them in the order editor,
/// cargo, shell, init.
fn processes() -> Vec<Frame> {
    vec![Frame::named(
        "processes",
        vec![
            Field::f64("pid", vec![Some(1.0), Some(2.0), Some(3.0), Some(40.0)]).with_config(
                FieldConfig {
                    identifier: true,
                    ..Default::default()
                },
            ),
            text_field(
                "name",
                &[Some("init"), Some("shell"), Some("cargo"), Some("editor")],
            ),
            Field::f64("cpu", vec![Some(0.5), Some(2.0), Some(97.0), Some(12.0)]),
            Field::f64(
                "memory",
                vec![Some(9.0e8), Some(8.0e6), Some(1.5e8), Some(3.0e8)],
            ),
        ],
    )]
}

/// Draws the panel into a plain buffer of `w` by `h` cells.
fn render<K>(panel: &SheetPanel<'_, K>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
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

/// Returns the cell of the header row at which each header starts.
fn header_starts(buf: &Buffer, headers: &[&str]) -> Vec<Option<usize>> {
    let row: Vec<String> = (0..buf.area.width)
        .map(|x| buf[(x, 1)].symbol().to_string())
        .collect();
    let joined = row.concat();
    headers
        .iter()
        .map(|header| {
            joined
                .find(header)
                .map(|byte| joined[..byte].chars().count())
        })
        .collect()
}

#[test]
fn a_chosen_column_of_text_puts_the_rows_of_a_top_panel_from_a_to_z() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .choose_sort("name");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["cargo", "editor", "init", "shell"]
    );
}

#[test]
fn a_chosen_column_of_numbers_puts_the_largest_number_of_a_top_panel_first() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .choose_sort("memory");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["init", "editor", "cargo", "shell"]
    );
}

#[test]
fn an_identifier_puts_the_largest_number_of_a_top_panel_first() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("pid");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["editor", "cargo", "shell", "init"]
    );
}

#[test]
fn the_field_sort_of_a_top_panel_can_name_a_column_of_text() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("name");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["cargo", "editor", "init", "shell"]
    );
}

#[test]
fn a_top_panel_returns_an_error_for_a_sort_column_that_no_column_shows() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("disk");
    let out: String = (0..8).map(|y| line(&render(&p, 60, 8), y)).collect();
    assert!(
        out.contains("No column shows the header \"disk\"."),
        "{out}"
    );
}

#[test]
fn a_chosen_column_that_no_column_shows_leaves_the_order_of_the_dashboard() {
    let theme = Theme::default();
    let f = processes();
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .choose_sort("disk");
    assert_eq!(
        names_in_order(&render(&top, 44, 8)),
        vec!["cargo", "editor", "shell", "init"]
    );
    let table = TablePanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("disk");
    assert_eq!(
        names_in_order(&render(&table, 44, 8)),
        vec!["init", "shell", "cargo", "editor"]
    );
}

#[test]
fn a_row_with_no_text_comes_last_and_two_equal_texts_keep_the_order_of_the_data() {
    let theme = Theme::default();
    let f = vec![Frame::new(vec![
        text_field(
            "name",
            &[Some("shell"), Some("init"), Some("cargo"), Some("editor")],
        ),
        text_field("user", &[None, Some("root"), Some("ann"), Some("root")]),
    ])];
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("user");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["cargo", "init", "editor", "shell"]
    );
}

#[test]
fn the_settings_of_a_top_panel_stay_with_the_column_of_the_dashboard() {
    let theme = Theme::default();
    let f = processes();
    let thresholds = [Threshold {
        value: 50.0,
        color: "critical".into(),
    }];
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .choose_sort("memory")
        .options(PanelOptions {
            thresholds: &thresholds,
            ..Default::default()
        });
    let buf = render(&p, 44, 8);
    // The process cargo holds 97 in the column cpu, which reaches the
    // threshold. The column memory holds numbers above 50, and the threshold
    // must not reach them.
    assert_eq!(colour_of(&buf, "97"), Some(theme.critical));
    assert_eq!(colour_of(&buf, "900M"), theme.text.fg);
}

#[test]
fn the_header_of_the_column_that_gives_the_order_carries_the_arrow_of_its_direction() {
    let theme = Theme::default();
    let f = processes();
    for (column, arrow) in [
        ("cpu", DESCENDING),
        ("name", ASCENDING),
        ("pid", DESCENDING),
    ] {
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort(column);
        let header = line(&render(&p, 44, 8), 1);
        assert_eq!(
            header.matches(arrow).count(),
            1,
            "The header of {column} carries {arrow}. {header}"
        );
        let other = if arrow == DESCENDING {
            ASCENDING
        } else {
            DESCENDING
        };
        assert!(!header.contains(other), "{header}");
    }
}

#[test]
fn the_arrow_stands_beside_the_text_of_the_header_and_carries_no_line() {
    let theme = Theme::default();
    let f = processes();
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("cpu");
    let buf = render(&p, 44, 8);
    let header = line(&buf, 1);
    assert!(
        header.contains(&format!("{DESCENDING}cpu")),
        "A header at the right has its arrow at its left. {header}"
    );
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("name");
    let buf = render(&p, 44, 8);
    let header = line(&buf, 1);
    assert!(
        header.contains(&format!("name{ASCENDING}")),
        "A header at the left has its arrow at its right. {header}"
    );
    let marked: String = (0..buf.area.width)
        .map(|x| &buf[(x, 1)])
        .filter(|c| c.modifier.contains(Modifier::UNDERLINED))
        .map(|c| c.symbol().to_string())
        .collect();
    assert_eq!(marked, "name", "The line marks the text alone.");
}

#[test]
fn no_header_moves_when_the_order_moves_to_another_column() {
    let theme = Theme::default();
    let f = processes();
    let headers = ["pid", "name", "cpu", "memory"];
    let first = {
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme);
        header_starts(&render(&p, 44, 8), &headers)
    };
    assert!(first.iter().all(Option::is_some), "{first:?}");
    for column in headers {
        let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort(column);
        assert_eq!(
            header_starts(&render(&p, 44, 8), &headers),
            first,
            "The order of {column} moves no header."
        );
    }
    let table = |chosen: Option<&'static str>| {
        let mut p = TablePanel::new("processes", PanelData::Frames(&f), &theme);
        if let Some(column) = chosen {
            p = p.choose_sort(column);
        }
        header_starts(&render(&p, 44, 8), &headers)
    };
    let data = table(None);
    for column in headers {
        assert_eq!(
            table(Some(column)),
            data,
            "The order of {column} moves no header."
        );
    }
}

#[test]
fn a_column_that_no_key_can_select_keeps_no_cell_for_the_arrow() {
    let theme = Theme::default();
    // A column of 4 cells holds the header `name` whole only when the header
    // keeps no cell for the arrow.
    let widths: BTreeMap<String, u16> = [("name".to_string(), 4)].into_iter().collect();
    let f = processes();
    let none: Vec<String> = Vec::new();
    let p = TablePanel::new("processes", PanelData::Frames(&f), &theme)
        .widths(&widths)
        .sortable(&none);
    let header = line(&render(&p, 44, 8), 1);
    assert!(header.contains("name"), "{header}");
    let p = TablePanel::new("processes", PanelData::Frames(&f), &theme).widths(&widths);
    let header = line(&render(&p, 44, 8), 1);
    assert!(
        header.contains("na. "),
        "A sortable column keeps one cell for the arrow. {header}"
    );
}

#[test]
fn a_table_panel_in_the_order_of_the_data_draws_no_arrow_and_no_line() {
    let theme = Theme::default();
    let f = processes();
    let p = TablePanel::new("processes", PanelData::Frames(&f), &theme);
    let buf = render(&p, 44, 8);
    let header = line(&buf, 1);
    assert!(
        !header.contains(DESCENDING) && !header.contains(ASCENDING),
        "{header}"
    );
    assert!(
        !buf.content
            .iter()
            .any(|c| c.modifier.contains(Modifier::UNDERLINED))
    );
}

#[test]
fn a_sorted_table_panel_shows_the_first_rows_and_counts_the_rows_below_the_view() {
    let theme = Theme::default();
    let f = processes();
    let p = TablePanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("cpu");
    // The border takes two rows and the header takes one, so two rows fit.
    let buf = render(&p, 44, 5);
    assert_eq!(names_in_order(&buf), vec!["cargo", "editor"]);
    assert!(
        line(&buf, 4).contains("2 rows are below."),
        "{}",
        line(&buf, 4)
    );
    assert!(!line(&buf, 0).contains("above"), "{}", line(&buf, 0));
    let header = line(&buf, 1);
    assert!(header.contains(&format!("{DESCENDING}cpu")), "{header}");
}

#[test]
fn a_table_panel_in_the_order_of_the_data_counts_the_rows_above_the_view() {
    let theme = Theme::default();
    let f = processes();
    let p = TablePanel::new("processes", PanelData::Frames(&f), &theme);
    let buf = render(&p, 44, 5);
    assert_eq!(names_in_order(&buf), vec!["cargo", "editor"]);
    assert!(
        line(&buf, 0).contains("2 rows are above."),
        "{}",
        line(&buf, 0)
    );
    assert!(!line(&buf, 4).contains("below"), "{}", line(&buf, 4));
}

#[test]
fn a_sorted_table_panel_puts_the_rows_of_a_shorter_frame_in_order_with_its_holes_last() {
    let theme = Theme::default();
    let long = Frame::named(
        "a",
        vec![text_field(
            "name",
            &[Some("init"), Some("shell"), Some("cargo"), Some("editor")],
        )],
    );
    // The shorter frame stands at the bottom, so its rows are the rows of
    // cargo and editor. The rows of init and shell hold no value in it.
    let short = Frame::named("b", vec![Field::f64("cpu", vec![Some(1.0), Some(5.0)])]);
    let f = vec![long, short];
    let p = TablePanel::new("t", PanelData::Frames(&f), &theme).choose_sort("b.cpu");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["editor", "cargo", "init", "shell"]
    );
}

#[test]
fn the_key_to_the_right_selects_the_next_column_and_wraps_on_a_top_panel() {
    let theme = Theme::default();
    let f = processes();
    let column = |name: &str| Some(RowOrder::Column(name.to_string()));
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
    assert_eq!(top.order_after(SortStep::Right), column("memory"));
    assert_eq!(top.order_after(SortStep::Left), column("name"));
    let top = top.choose_sort("memory");
    assert_eq!(top.order_after(SortStep::Right), column("pid"));
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("pid");
    assert_eq!(top.order_after(SortStep::Left), column("memory"));
}

#[test]
fn a_top_panel_with_no_sort_field_starts_the_keys_at_its_first_series() {
    let theme = Theme::default();
    let f = processes();
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme);
    assert_eq!(
        top.order_after(SortStep::Right),
        Some(RowOrder::Column("memory".to_string()))
    );
}

#[test]
fn the_keys_of_a_table_panel_pass_through_the_order_of_the_data() {
    let theme = Theme::default();
    let f = processes();
    let column = |name: &str| Some(RowOrder::Column(name.to_string()));
    let table = TablePanel::new("processes", PanelData::Frames(&f), &theme);
    assert_eq!(table.order_after(SortStep::Right), column("pid"));
    assert_eq!(table.order_after(SortStep::Left), column("memory"));
    let table = table.choose_sort("memory");
    assert_eq!(table.order_after(SortStep::Right), Some(RowOrder::Data));
    let table = TablePanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("pid");
    assert_eq!(table.order_after(SortStep::Left), Some(RowOrder::Data));
}

#[test]
fn the_keys_select_only_the_columns_of_the_list_sortable() {
    let theme = Theme::default();
    let f = processes();
    let list = vec!["memory".to_string(), "name".to_string()];
    let column = |name: &str| Some(RowOrder::Column(name.to_string()));
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .sortable(&list);
    assert_eq!(top.order_after(SortStep::Right), column("memory"));
    assert_eq!(top.order_after(SortStep::Left), column("name"));
    let top = top.choose_sort("memory");
    assert_eq!(
        top.order_after(SortStep::Right),
        column("name"),
        "The key wraps to the first column of the list on the screen."
    );
}

#[test]
fn the_keys_change_nothing_on_a_panel_with_an_empty_list_or_with_no_frames() {
    let theme = Theme::default();
    let f = processes();
    let none: Vec<String> = Vec::new();
    let top = TopPanel::new("processes", PanelData::Frames(&f), &theme).sortable(&none);
    assert_eq!(top.order_after(SortStep::Right), None);
    let table = TablePanel::new("processes", PanelData::Loading, &theme);
    assert_eq!(table.order_after(SortStep::Left), None);
}

#[test]
fn a_column_of_one_frame_of_a_top_panel_sorts_the_rows_of_every_frame() {
    let theme = Theme::default();
    let one = Frame::new(vec![text_field("name", &[Some("shell"), Some("init")])]);
    let two = Frame::new(vec![text_field("name", &[Some("editor"), Some("cargo")])]);
    let f = vec![one, two];
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).choose_sort("name");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["cargo", "editor", "init", "shell"]
    );
}

#[test]
fn a_time_column_puts_the_newest_time_first() {
    let theme = Theme::default();
    let f = vec![Frame::new(vec![
        Field::time("time", vec![1_000, 3_000, 2_000]),
        text_field("name", &[Some("init"), Some("shell"), Some("cargo")]),
    ])];
    let p = TablePanel::new("t", PanelData::Frames(&f), &theme).choose_sort("time");
    assert_eq!(
        names_in_order(&render(&p, 44, 8)),
        vec!["shell", "cargo", "init"]
    );
}
