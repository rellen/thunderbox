//! Tests of the mouse and of the keys of the page in the view.
//!
//! The wheel, the scroll bar, and the keys `PgUp`, `PgDn`, `Home`, and `End`
//! move the rows of a table panel or a top panel. A click selects a panel.
//! ADR 0194 in `docs/contributor/adr` records the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, Values};

use super::*;
use crate::snapshot::{PanelState, Snapshot};

/// A dashboard of three panels on 96 by 16 cells. The table panel takes the
/// cells 0 to 47 of the rows 0 to 7, and the top panel takes the cells 48 to
/// 95 of the same rows. The chart takes the cells 0 to 31 of the rows 8 to
/// 15. Each panel of the first row shows a header and 5 rows.
const BOARD: &str = r#"
title = "scroll"
[[panel]]
title = "samples"
kind = "table"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 8, w = 8, h = 8 }
"#;

/// The area of the panels.
const AREA: Rect = Rect::new(0, 0, 96, 16);

/// The column of the scroll bar of the table panel.
const TABLE_BAR: u16 = 47;

fn dashboard() -> Dashboard {
    Dashboard::from_toml(BOARD).expect("The dashboard must be correct.")
}

/// Returns 20 samples, one each second from the second 0.
fn samples() -> Frame {
    Frame::new(vec![
        Field::time("time", (0..20).map(|s| s * 1000).collect()),
        Field::f64("second", (0..20).map(|s| Some(f64::from(s))).collect()),
    ])
}

/// Returns 12 processes. The process `pN` holds the share `N`.
fn processes() -> Frame {
    Frame::new(vec![
        Field {
            name: "name".into(),
            values: Values::Str((0..12).map(|n| Some(format!("p{n}"))).collect()),
            ..Default::default()
        },
        Field::f64("cpu", (0..12).map(|n| Some(f64::from(n))).collect()),
    ])
}

/// Returns a snapshot in which the table panel holds the samples and the
/// top panel holds the processes.
fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::loading(3, dashboard().time.clone());
    snapshot.panels[0] = PanelState::Ready(Arc::new(vec![samples()]));
    snapshot.panels[1] = PanelState::Ready(Arc::new(vec![processes()]));
    snapshot
}

/// Draws the dashboard, and returns the text of each row.
fn draw(view: &DashboardView, snapshot: &Snapshot) -> Vec<String> {
    let mut buf = Buffer::empty(AREA);
    view.render(&dashboard(), snapshot, AREA, &mut buf);
    (0..AREA.height)
        .map(|y| (0..AREA.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Returns a view that selected the chart and drew one frame.
fn drawn() -> DashboardView {
    let mut view = DashboardView::new();
    view.select(2);
    draw(&view, &snapshot());
    view
}

/// Sends one event of the mouse to the view.
fn mouse(view: &mut DashboardView, kind: MouseKind, column: u16, row: u16) -> Consumed {
    view.handle_mouse(Mouse { kind, column, row }, &dashboard(), &snapshot())
}

/// Returns a held place of the table panel at this first row.
fn table_at(first: usize) -> RowPlace {
    RowPlace::Held {
        first,
        time: Some(i64::try_from(first).expect("A small number.") * 1000),
        same_time: 0,
    }
}

#[test]
fn the_wheel_moves_the_rows_of_the_table_panel_under_the_pointer() {
    let mut view = drawn();
    assert_eq!(mouse(&mut view, MouseKind::WheelUp, 10, 4), Consumed::Yes);
    assert_eq!(view.row_place(0), table_at(12));
    assert_eq!(view.selected(), 2, "The wheel selects no panel.");
    assert_eq!(mouse(&mut view, MouseKind::WheelDown, 10, 4), Consumed::Yes);
    assert_eq!(view.row_place(0), RowPlace::Follow);
}

#[test]
fn the_wheel_at_the_end_of_the_rows_changes_nothing() {
    let mut view = drawn();
    assert_eq!(mouse(&mut view, MouseKind::WheelDown, 10, 4), Consumed::No);
    assert_eq!(mouse(&mut view, MouseKind::WheelUp, 60, 4), Consumed::No);
    assert_eq!(view.row_place(1), RowPlace::Follow);
}

#[test]
fn the_wheel_over_another_panel_does_nothing() {
    let mut view = drawn();
    assert_eq!(mouse(&mut view, MouseKind::WheelUp, 10, 12), Consumed::No);
    assert_eq!(mouse(&mut view, MouseKind::WheelUp, 60, 12), Consumed::No);
    assert_eq!(mouse(&mut view, MouseKind::Other, 10, 4), Consumed::No);
}

#[test]
fn a_click_selects_the_panel_under_the_pointer() {
    let mut view = drawn();
    assert_eq!(mouse(&mut view, MouseKind::Press, 60, 4), Consumed::Yes);
    assert_eq!(view.selected(), 1);
    assert_eq!(
        mouse(&mut view, MouseKind::Press, 60, 4),
        Consumed::No,
        "A second click changes nothing."
    );
    assert_eq!(mouse(&mut view, MouseKind::Press, 10, 12), Consumed::Yes);
    assert_eq!(view.selected(), 2);
    assert_eq!(
        mouse(&mut view, MouseKind::Press, 60, 12),
        Consumed::No,
        "No panel stands there."
    );
    assert_eq!(view.selected(), 2);
}

#[test]
fn the_buttons_of_the_bar_move_one_row() {
    let mut view = drawn();
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 1),
        Consumed::Yes
    );
    assert_eq!(view.selected(), 0, "The click also selects the panel.");
    assert_eq!(view.row_place(0), table_at(14));
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 1),
        Consumed::Yes
    );
    assert_eq!(view.row_place(0), table_at(13));
    // One row down from 13 is 14, and one page down would reach the end.
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 6),
        Consumed::Yes
    );
    assert_eq!(view.row_place(0), table_at(14));
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 6),
        Consumed::Yes
    );
    assert_eq!(view.row_place(0), RowPlace::Follow);
}

#[test]
fn the_track_moves_one_page_toward_the_click() {
    let mut view = drawn();
    // The thumb stands in the row 5, at the end of the track.
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 2),
        Consumed::Yes
    );
    assert_eq!(view.row_place(0), table_at(10));
}

#[test]
fn a_drag_of_the_thumb_moves_the_rows_until_the_release() {
    let mut view = drawn();
    view.select(0);
    assert_eq!(
        mouse(&mut view, MouseKind::Press, TABLE_BAR, 5),
        Consumed::No,
        "A press on the thumb changes no row."
    );
    assert_eq!(mouse(&mut view, MouseKind::Drag, 30, 2), Consumed::Yes);
    assert_eq!(view.row_place(0), table_at(0));
    assert_eq!(mouse(&mut view, MouseKind::Drag, 30, 1), Consumed::No);
    assert_eq!(mouse(&mut view, MouseKind::Release, 30, 1), Consumed::No);
    assert_eq!(
        mouse(&mut view, MouseKind::Drag, TABLE_BAR, 5),
        Consumed::No
    );
    assert_eq!(view.row_place(0), table_at(0));
}

#[test]
fn the_keys_of_the_page_move_the_selected_panel() {
    let dash = dashboard();
    let snap = snapshot();
    let mut view = drawn();
    view.select(0);
    assert_eq!(view.handle_key(Key::PageUp, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(0), table_at(10));
    assert_eq!(view.handle_key(Key::Home, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(0), table_at(0));
    assert_eq!(view.handle_key(Key::PageDown, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(0), table_at(5));
    assert_eq!(view.handle_key(Key::End, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(0), RowPlace::Follow);

    view.select(1);
    assert_eq!(view.handle_key(Key::End, &dash, &snap), Consumed::Yes);
    assert_eq!(
        view.row_place(1),
        RowPlace::Held {
            first: 7,
            time: None,
            same_time: 0,
        }
    );
    assert_eq!(view.handle_key(Key::Home, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(1), RowPlace::Follow);

    view.select(2);
    assert_eq!(view.handle_key(Key::PageDown, &dash, &snap), Consumed::No);
}

#[test]
fn the_keys_of_the_page_reach_the_panel_of_the_full_screen() {
    let dash = dashboard();
    let mut snap = snapshot();
    snap.full_screen = Some(1);
    let mut view = DashboardView::new();
    view.select(1);
    draw(&view, &snap);
    // The full screen shows a header and 13 rows of 12, so every row fits.
    assert_eq!(view.handle_key(Key::PageDown, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(1), RowPlace::Follow);
    view.set_row_place(
        1,
        RowPlace::Held {
            first: 3,
            time: None,
            same_time: 0,
        },
    );
    assert_eq!(view.handle_key(Key::Home, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(1), RowPlace::Follow);
}

#[test]
fn the_view_moves_no_row_before_its_first_draw() {
    let dash = dashboard();
    let snap = snapshot();
    let mut view = DashboardView::new();
    assert_eq!(
        view.handle_mouse(
            Mouse {
                kind: MouseKind::WheelUp,
                column: 10,
                row: 4
            },
            &dash,
            &snap
        ),
        Consumed::No
    );
    assert_eq!(view.handle_key(Key::PageUp, &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(0), RowPlace::Follow);
}

#[test]
fn a_view_without_the_attention_of_the_person_takes_no_event_of_the_mouse() {
    let mut view = drawn();
    view.set_focused(false);
    assert_eq!(mouse(&mut view, MouseKind::WheelUp, 10, 4), Consumed::No);
    assert_eq!(mouse(&mut view, MouseKind::Press, 60, 4), Consumed::No);
    assert_eq!(view.selected(), 2);
}

#[test]
fn a_new_order_of_the_sort_returns_the_rows_to_their_default_place() {
    let dash = dashboard();
    let snap = snapshot();
    let mut view = drawn();
    view.select(1);
    assert_eq!(view.handle_key(Key::PageDown, &dash, &snap), Consumed::Yes);
    assert_ne!(view.row_place(1), RowPlace::Follow);
    assert_eq!(view.handle_key(Key::Char('.'), &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(1), RowPlace::Follow);
}

#[test]
fn the_view_draws_the_place_that_it_holds() {
    let mut view = drawn();
    view.set_row_place(0, table_at(3));
    let rows = draw(&view, &snapshot());
    assert!(rows[0].contains("3 rows are above."), "{}", rows[0]);
    assert!(rows[7].contains("12 rows are below."), "{}", rows[7]);
    assert!(rows[2].contains("00:00:03"), "{}", rows[2]);
}

#[test]
fn the_reverse_order_returns_the_rows_to_their_default_place() {
    let dash = dashboard();
    let snap = snapshot();
    let mut view = drawn();
    view.select(1);
    assert_eq!(view.handle_key(Key::PageDown, &dash, &snap), Consumed::Yes);
    assert_ne!(view.row_place(1), RowPlace::Follow);
    assert_eq!(view.handle_key(Key::Char('i'), &dash, &snap), Consumed::Yes);
    assert_eq!(view.row_place(1), RowPlace::Follow);
}
