//! Tests of the view of a sheet panel: the place of its rows, the counts in
//! its border, and its scroll bar.
//!
//! ADR 0194 in `docs/contributor/adr` records each rule.

use super::*;
use crate::{TablePanel, TopPanel};
use thunderbox_core::{Field, Frame, Values};

/// Returns one frame of `rows` samples: a time column, which starts at the
/// time `start` seconds, and a column of numbers that holds the second of
/// each sample.
fn samples(start: i64, rows: i64) -> Vec<Frame> {
    vec![Frame::new(vec![
        Field::time("time", (start..start + rows).map(|s| s * 1000).collect()),
        Field::f64(
            "second",
            (start..start + rows).map(|s| Some(s as f64)).collect(),
        ),
    ])]
}

/// Returns one frame of `rows` processes. The process `pN` holds the share
/// `N`, so the top panel puts `p{rows-1}` first.
fn processes(rows: usize) -> Vec<Frame> {
    vec![Frame::new(vec![
        Field {
            name: "name".into(),
            values: Values::Str((0..rows).map(|n| Some(format!("p{n}"))).collect()),
            ..Default::default()
        },
        Field::f64("cpu", (0..rows).map(|n| Some(n as f64)).collect()),
    ])]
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

/// Returns the text of the column of cells at `x`, from the top to the
/// bottom.
fn column(buf: &Buffer, x: u16) -> String {
    (0..buf.area.height)
        .map(|y| buf[(x, y)].symbol().to_string())
        .collect()
}

/// Returns the number of each row of data, from the top. The number stands
/// last in the cells inside the border.
fn seconds(buf: &Buffer) -> Vec<i64> {
    (2..buf.area.height - 1)
        .filter_map(|y| {
            let inside: String = line(buf, y)
                .chars()
                .skip(1)
                .take(usize::from(buf.area.width) - 2)
                .collect();
            inside.split_whitespace().last()?.parse::<i64>().ok()
        })
        .collect()
}

#[test]
fn a_table_panel_that_holds_more_rows_draws_a_scroll_bar_in_its_right_border() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    // The panel shows a header and 6 rows of 20, at the last page.
    let buf = render(&p, 30, 9);
    assert_eq!(
        column(&buf, 29),
        "╮▲░░░██▼╯",
        "The thumb stands at the end."
    );
}

#[test]
fn a_panel_whose_rows_all_fit_keeps_its_border() {
    let theme = Theme::default();
    let f = samples(0, 4);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    let buf = render(&p, 30, 9);
    assert_eq!(column(&buf, 29), "╮│││││││╯");
    assert!(!line(&buf, 0).contains("above"), "{}", line(&buf, 0));
}

#[test]
fn the_columns_keep_their_cells_when_the_bar_comes() {
    let theme = Theme::default();
    let few = samples(0, 4);
    let many = samples(0, 40);
    let short = render(
        &TablePanel::new("samples", PanelData::Frames(&few), &theme),
        30,
        9,
    );
    let long = render(
        &TablePanel::new("samples", PanelData::Frames(&many), &theme),
        30,
        9,
    );
    let inside = |buf: &Buffer| line(buf, 1).chars().take(29).collect::<String>();
    assert_eq!(
        inside(&short),
        inside(&long),
        "The header must keep its cells, and the bar takes the border alone."
    );
    assert_eq!(long[(29, 1)].symbol(), "\u{25b2}");
}

#[test]
fn the_top_border_counts_the_rows_above_the_view() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    let buf = render(&p, 40, 9);
    assert_eq!(
        line(&buf, 0),
        format!("╭samples{}14 rows are above.╮", "─".repeat(13))
    );
    assert_eq!(seconds(&buf), vec![14, 15, 16, 17, 18, 19]);
    assert!(!line(&buf, 8).contains("below"), "{}", line(&buf, 8));
}

#[test]
fn the_count_above_takes_the_short_form_and_leaves_the_title_whole() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    let buf = render(&p, 20, 9);
    assert_eq!(line(&buf, 0), format!("╭samples{}↑14╮", "─".repeat(8)));
    // The title and one cell of the border line leave no room for the count.
    let narrow = render(&p, 10, 9);
    assert_eq!(line(&narrow, 0), "╭samples─╮");
}

#[test]
fn a_held_view_counts_the_rows_above_and_below_it() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme).row_place(RowPlace::Held {
        first: 5,
        time: None,
        same_time: 0,
    });
    let buf = render(&p, 40, 9);
    assert_eq!(seconds(&buf), vec![5, 6, 7, 8, 9, 10]);
    assert!(
        line(&buf, 0).contains("5 rows are above."),
        "{}",
        line(&buf, 0)
    );
    assert!(
        line(&buf, 8).contains("9 rows are below."),
        "{}",
        line(&buf, 8)
    );
    assert_eq!(column(&buf, 39), "╮▲░██░░▼╯");
}

#[test]
fn the_count_of_one_row_is_a_sentence_of_one_row() {
    let theme = Theme::default();
    let f = samples(0, 8);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme).row_place(RowPlace::Held {
        first: 1,
        time: None,
        same_time: 0,
    });
    let buf = render(&p, 40, 9);
    assert!(
        line(&buf, 0).contains("1 row is above."),
        "{}",
        line(&buf, 0)
    );
    assert!(
        line(&buf, 8).contains("1 row is below."),
        "{}",
        line(&buf, 8)
    );
}

#[test]
fn a_held_table_keeps_its_rows_when_the_oldest_rows_leave_the_data() {
    let theme = Theme::default();
    let before = samples(0, 20);
    let first = TablePanel::new("samples", PanelData::Frames(&before), &theme);
    let area = Rect::new(0, 0, 40, 9);
    let place = first
        .place_after(Scroll::PageUp, area)
        .expect("The panel holds rows.");
    assert_eq!(
        place,
        RowPlace::Held {
            first: 8,
            time: Some(8_000),
            same_time: 0,
        }
    );
    // Three refreshes later, the window lost the seconds 0 to 2 and gained
    // the seconds 20 to 22.
    let after = samples(3, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&after), &theme).row_place(place);
    let buf = render(&p, 40, 9);
    assert_eq!(seconds(&buf), vec![8, 9, 10, 11, 12, 13]);
    assert!(
        line(&buf, 0).contains("5 rows are above."),
        "{}",
        line(&buf, 0)
    );
    assert!(
        line(&buf, 8).contains("9 rows are below."),
        "{}",
        line(&buf, 8)
    );
}

/// Returns one frame with a row for each time of `seconds`. The column `row`
/// holds the number of the row, which starts at `from`.
fn timed(from: i64, seconds: &[i64]) -> Vec<Frame> {
    let rows = (from..).take(seconds.len()).map(|row| Some(row as f64));
    vec![Frame::new(vec![
        Field::time("time", seconds.iter().map(|s| s * 1000).collect()),
        Field::f64("row", rows.collect()),
    ])]
}

/// Moves the view of a table panel one time for each item of `moves`, and
/// returns the place after the last move.
fn moved(frames: &[Frame], moves: &[Scroll]) -> RowPlace {
    let theme = Theme::default();
    let area = Rect::new(0, 0, 40, 6);
    moves.iter().fold(RowPlace::Follow, |place, step| {
        TablePanel::new("rows", PanelData::Frames(frames), &theme)
            .row_place(place)
            .place_after(*step, area)
            .expect("The panel holds rows.")
    })
}

/// Returns the numbers of the rows that a table panel shows at this place.
fn rows_at(frames: &[Frame], place: RowPlace) -> Vec<i64> {
    let theme = Theme::default();
    let panel = TablePanel::new("rows", PanelData::Frames(frames), &theme).row_place(place);
    seconds(&render(&panel, 40, 6))
}

#[test]
fn a_held_table_moves_down_through_the_rows_of_one_time() {
    let f = timed(0, &[5; 12]);
    let place = moved(&f, &[Scroll::First, Scroll::Down(1), Scroll::Down(1)]);
    assert_eq!(rows_at(&f, place), vec![2, 3, 4]);
}

#[test]
fn a_held_table_keeps_its_row_of_one_time_when_older_times_leave_the_data() {
    let f = timed(0, &[1, 1, 1, 2, 2, 2, 2, 2, 3, 3, 3, 3]);
    let place = moved(&f, &[Scroll::First, Scroll::Down(5)]);
    let after = timed(3, &[2, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4]);
    assert_eq!(rows_at(&after, place), vec![5, 6, 7]);
}

#[test]
fn a_held_table_moves_through_rows_whose_times_fall() {
    let f = timed(0, &[12, 11, 10, 9, 8, 7, 6, 5]);
    let place = moved(&f, &[Scroll::First, Scroll::Down(2)]);
    assert_eq!(rows_at(&f, place), vec![2, 3, 4]);
}

#[test]
fn a_held_top_panel_keeps_its_position_in_the_order() {
    let theme = Theme::default();
    let f = processes(12);
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .row_place(RowPlace::Held {
            first: 2,
            time: None,
            same_time: 0,
        });
    let buf = render(&p, 30, 6);
    assert!(line(&buf, 2).contains("p9"), "{}", line(&buf, 2));
    assert!(line(&buf, 4).contains("p7"), "{}", line(&buf, 4));
    assert!(
        line(&buf, 0).contains("2 rows are above."),
        "{}",
        line(&buf, 0)
    );
    assert!(
        line(&buf, 5).contains("7 rows are below."),
        "{}",
        line(&buf, 5)
    );
}

#[test]
fn a_held_sorted_table_panel_keeps_its_position_in_the_order() {
    let theme = Theme::default();
    let f = samples(0, 20);
    // The order of the column `second` puts 19 first. A sorted order holds
    // the position alone, so the panel ignores the time of the place.
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme)
        .choose_sort("second")
        .row_place(RowPlace::Held {
            first: 2,
            time: Some(0),
            same_time: 0,
        });
    let buf = render(&p, 40, 9);
    assert_eq!(seconds(&buf), vec![17, 16, 15, 14, 13, 12]);
    assert!(
        line(&buf, 0).contains("2 rows are above."),
        "{}",
        line(&buf, 0)
    );
    assert!(
        line(&buf, 8).contains("12 rows are below."),
        "{}",
        line(&buf, 8)
    );
}

#[test]
fn a_place_past_the_end_shows_the_last_page() {
    let theme = Theme::default();
    let f = processes(12);
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme)
        .sort_by("cpu")
        .row_place(RowPlace::Held {
            first: 40,
            time: None,
            same_time: 0,
        });
    let buf = render(&p, 30, 6);
    assert!(line(&buf, 4).contains("p0"), "{}", line(&buf, 4));
    assert!(!line(&buf, 5).contains("below"), "{}", line(&buf, 5));
}

#[test]
fn the_keys_of_the_page_move_a_top_panel_by_the_rows_of_the_view() {
    let theme = Theme::default();
    let f = processes(12);
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
    let area = Rect::new(0, 0, 30, 6);
    assert_eq!(
        p.place_after(Scroll::PageDown, area),
        Some(RowPlace::Held {
            first: 3,
            time: None,
            same_time: 0,
        })
    );
    assert_eq!(
        p.place_after(Scroll::Last, area),
        Some(RowPlace::Held {
            first: 9,
            time: None,
            same_time: 0,
        })
    );
    assert_eq!(p.place_after(Scroll::Up(3), area), Some(RowPlace::Follow));
    assert_eq!(p.place_after(Scroll::First, area), Some(RowPlace::Follow));
}

#[test]
fn a_panel_with_no_rows_takes_no_place() {
    let theme = Theme::default();
    let area = Rect::new(0, 0, 30, 6);
    let p = TablePanel::new("samples", PanelData::Loading, &theme);
    assert_eq!(p.place_after(Scroll::PageDown, area), None);
    assert_eq!(p.bar_part(area, 29, 1), None);
    let f = samples(0, 2);
    let fits = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    assert_eq!(
        fits.place_after(Scroll::PageUp, area),
        Some(RowPlace::Follow)
    );
    assert_eq!(fits.bar_part(area, 29, 1), None);
}

#[test]
fn the_panel_names_the_part_of_its_bar_under_a_cell() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    let area = Rect::new(5, 2, 30, 9);
    assert_eq!(p.bar_part(area, 34, 3), Some(BarPart::Up));
    assert_eq!(p.bar_part(area, 34, 4), Some(BarPart::Above));
    assert_eq!(p.bar_part(area, 34, 7), Some(BarPart::Thumb { grab: 0 }));
    assert_eq!(p.bar_part(area, 34, 8), Some(BarPart::Thumb { grab: 1 }));
    assert_eq!(p.bar_part(area, 34, 9), Some(BarPart::Down));
    assert_eq!(p.bar_part(area, 33, 4), None);
}

#[test]
fn a_drag_of_the_thumb_to_the_top_shows_the_first_rows() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme);
    let area = Rect::new(0, 0, 30, 9);
    assert_eq!(
        p.place_after(Scroll::Thumb { row: 0, grab: 0 }, area),
        Some(RowPlace::Held {
            first: 0,
            time: Some(0),
            same_time: 0,
        })
    );
    assert_eq!(
        p.place_after(Scroll::Thumb { row: 8, grab: 1 }, area),
        Some(RowPlace::Follow)
    );
}

#[test]
fn a_selected_panel_draws_its_bar_in_the_style_of_its_border() {
    let theme = Theme::default();
    let f = samples(0, 20);
    let p = TablePanel::new("samples", PanelData::Frames(&f), &theme).focused(true);
    let buf = render(&p, 30, 9);
    for y in 1..8 {
        assert_eq!(
            buf[(29, y)].style(),
            buf[(0, y)].style(),
            "The cell of the bar at row {y} takes the style of the left border."
        );
    }
}

#[test]
fn a_panel_that_shows_the_header_alone_counts_every_row_below_and_draws_no_bar() {
    let theme = Theme::default();
    let f = processes(12);
    let p = TopPanel::new("processes", PanelData::Frames(&f), &theme).sort_by("cpu");
    let buf = render(&p, 30, 3);
    assert_eq!(column(&buf, 29), "╮│╯");
    assert!(
        line(&buf, 2).contains("12 rows are below."),
        "{}",
        line(&buf, 2)
    );
}

#[test]
fn the_bar_stays_inside_the_area_at_every_size() {
    let theme = Theme::default();
    let f = samples(0, 30);
    for w in 0..12 {
        for h in 0..12 {
            let area = Rect::new(1, 1, w, h);
            let mut buf = Buffer::empty(Rect::new(0, 0, 14, 14));
            TablePanel::new("samples", PanelData::Frames(&f), &theme).render(area, &mut buf);
            for y in 0..14 {
                for x in 0..14 {
                    if !area.contains((x, y).into()) {
                        assert_eq!(buf[(x, y)].symbol(), " ", "{w} by {h}: the cell {x}, {y}.");
                    }
                }
            }
        }
    }
}
