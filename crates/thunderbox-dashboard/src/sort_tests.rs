//! Tests of the keys of the sort in the view.
//!
//! The keys `,` and `<` move the order of the rows of a table panel or a top
//! panel. They select the sortable column at the left. The keys `.` and `>` move it to
//! the right. The view keeps the choice of each panel. ADR 0188 in
//! `docs/contributor/adr` records the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, Values};

use super::*;
use crate::snapshot::{PanelState, Snapshot};

/// A dashboard of five panels. It holds a table panel, a top panel, and a
/// chart. It also holds a top panel that turns the keys off, and a top panel
/// that limits the keys to two columns. The column `memory` of the panel
/// that turns the keys off takes exactly the 6 cells of its header.
const SORTS: &str = r#"
title = "sorts"
[[panel]]
title = "rows"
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
[[panel]]
title = "fixed"
kind = "top"
sortable = []
widths = { memory = 6 }
grid = { x = 8, y = 8, w = 8, h = 8 }
[[panel]]
title = "some"
kind = "top"
sortable = ["memory", "name"]
grid = { x = 16, y = 8, w = 8, h = 8 }
"#;

fn dashboard() -> Dashboard {
    Dashboard::from_toml(SORTS).expect("The dashboard must be correct.")
}

/// Returns one frame that holds four processes.
///
/// The column `cpu` puts the rows in the order cargo, editor, shell, init.
/// The column `memory` puts them in the order init, editor, cargo, shell.
fn processes() -> Frame {
    Frame::new(vec![
        Field {
            name: "name".into(),
            values: Values::Str(
                ["init", "shell", "cargo", "editor"]
                    .iter()
                    .map(|v| Some((*v).to_string()))
                    .collect(),
            ),
            ..Default::default()
        },
        Field::f64("cpu", vec![Some(0.5), Some(2.0), Some(97.0), Some(12.0)]),
        Field::f64(
            "memory",
            vec![Some(9.0e8), Some(8.0e6), Some(1.5e8), Some(3.0e8)],
        ),
    ])
}

/// Returns a snapshot in which each panel holds the processes, except the
/// chart.
fn snapshot() -> Snapshot {
    let mut snapshot = Snapshot::loading(5, dashboard().time.clone());
    for index in [0, 1, 3, 4] {
        snapshot.panels[index] = PanelState::Ready(Arc::new(vec![processes()]));
    }
    snapshot
}

/// Returns a view that has selected the panel at this position.
fn on(panel: usize) -> DashboardView {
    let mut view = DashboardView::new();
    view.select(panel);
    view
}

/// Sends the keys to the view, one at a time, and returns the last answer.
fn press(view: &mut DashboardView, keys: &str, snapshot: &Snapshot) -> Consumed {
    let dash = dashboard();
    let mut last = Consumed::No;
    for key in keys.chars() {
        last = view.handle_key(Key::Char(key), &dash, snapshot);
    }
    last
}

/// Draws the dashboard on 96 by 16 cells, and returns the text of each row.
fn rows_of(view: &DashboardView, snapshot: &Snapshot) -> Vec<String> {
    let area = Rect::new(0, 0, 96, 16);
    let mut buf = Buffer::empty(area);
    view.render(&dashboard(), snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Returns the names of the processes in the order of one panel.
///
/// The panel stands in the left half of the screen, or in the right half
/// when `right` is `true`.
fn names_in(rows: &[String], right: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    for row in &rows[2..7] {
        let half: String = if right {
            row.chars().skip(48).collect()
        } else {
            row.chars().take(48).collect()
        };
        for name in ["init", "shell", "cargo", "editor"] {
            if half.contains(name) {
                out.push(name);
            }
        }
    }
    out
}

#[test]
fn the_full_stop_moves_the_order_of_a_top_panel_to_the_next_column() {
    let mut view = on(1);
    assert_eq!(press(&mut view, ".", &snapshot()), Consumed::Yes);
    assert_eq!(view.sort(1), Some("memory"));
    assert_eq!(press(&mut view, ".", &snapshot()), Consumed::Yes);
    assert_eq!(
        view.sort(1),
        Some("name"),
        "The key wraps to the first column."
    );
}

#[test]
fn the_comma_moves_the_order_of_a_top_panel_to_the_column_at_the_left() {
    let mut view = on(1);
    assert_eq!(press(&mut view, ",", &snapshot()), Consumed::Yes);
    assert_eq!(view.sort(1), Some("name"));
}

#[test]
fn the_keys_with_the_shift_key_do_what_the_keys_without_it_do() {
    let mut comma = on(1);
    let mut less = on(1);
    press(&mut comma, ",", &snapshot());
    press(&mut less, "<", &snapshot());
    assert_eq!(less.sort(1), comma.sort(1));
    let mut stop = on(1);
    let mut more = on(1);
    press(&mut stop, ".", &snapshot());
    press(&mut more, ">", &snapshot());
    assert_eq!(more.sort(1), stop.sort(1));
    assert_ne!(more.sort(1), less.sort(1));
}

#[test]
fn the_keys_of_a_table_panel_return_to_the_order_of_the_data_after_the_last_column() {
    let mut view = on(0);
    press(&mut view, ".", &snapshot());
    assert_eq!(view.sort(0), Some("name"));
    press(&mut view, "..", &snapshot());
    assert_eq!(view.sort(0), Some("memory"));
    press(&mut view, ".", &snapshot());
    assert_eq!(
        view.sort(0),
        None,
        "The order of the data follows the last column."
    );
    press(&mut view, ",", &snapshot());
    assert_eq!(view.sort(0), Some("memory"));
}

#[test]
fn a_key_of_the_sort_on_a_chart_does_nothing() {
    let mut view = on(2);
    assert_eq!(press(&mut view, ".,<>", &snapshot()), Consumed::No);
    for panel in 0..5 {
        assert_eq!(view.sort(panel), None);
    }
}

#[test]
fn a_key_of_the_sort_on_a_panel_with_an_empty_list_does_nothing() {
    let mut view = on(3);
    assert_eq!(press(&mut view, ".", &snapshot()), Consumed::No);
    assert_eq!(view.sort(3), None);
    assert!(!view.selection_sorts(&dashboard(), &snapshot()));
}

#[test]
fn a_key_of_the_sort_selects_only_the_columns_of_the_list() {
    let mut view = on(4);
    press(&mut view, ".", &snapshot());
    assert_eq!(view.sort(4), Some("memory"));
    press(&mut view, ".", &snapshot());
    assert_eq!(view.sort(4), Some("name"));
}

#[test]
fn a_key_of_the_sort_reaches_the_panel_of_the_full_screen() {
    let mut view = on(2);
    let mut snapshot = snapshot();
    snapshot.full_screen = Some(1);
    assert!(view.selection_sorts(&dashboard(), &snapshot));
    assert_eq!(press(&mut view, ".", &snapshot), Consumed::Yes);
    assert_eq!(view.sort(1), Some("memory"));
}

#[test]
fn selection_sorts_names_a_table_panel_and_a_top_panel_with_their_keys_on() {
    let snapshot = snapshot();
    let sorts: Vec<bool> = (0..5)
        .map(|panel| on(panel).selection_sorts(&dashboard(), &snapshot))
        .collect();
    assert_eq!(sorts, vec![true, true, false, false, true]);
}

#[test]
fn each_panel_keeps_its_own_order() {
    let mut view = on(1);
    press(&mut view, ".", &snapshot());
    view.select(0);
    press(&mut view, ",", &snapshot());
    assert_eq!(view.sort(1), Some("memory"));
    assert_eq!(view.sort(0), Some("memory"));
    view.set_sort(0, None);
    assert_eq!(view.sort(0), None);
    assert_eq!(view.sort(1), Some("memory"));
}

#[test]
fn the_view_uses_no_key_of_the_sort_while_the_dashboard_does_not_have_the_attention() {
    let mut view = on(1);
    view.set_focused(false);
    assert_eq!(press(&mut view, ".", &snapshot()), Consumed::No);
    assert_eq!(view.sort(1), None);
}

#[test]
fn the_view_draws_each_panel_in_the_order_that_a_key_chose() {
    let snapshot = snapshot();
    let mut view = on(1);
    let before = rows_of(&view, &snapshot);
    assert_eq!(
        names_in(&before, true),
        vec!["cargo", "editor", "shell", "init"]
    );
    assert_eq!(
        names_in(&before, false),
        vec!["init", "shell", "cargo", "editor"]
    );
    press(&mut view, ".", &snapshot);
    view.select(0);
    press(&mut view, ".", &snapshot);
    let after = rows_of(&view, &snapshot);
    assert_eq!(
        names_in(&after, true),
        vec!["init", "editor", "cargo", "shell"],
        "{after:#?}"
    );
    assert_eq!(
        names_in(&after, false),
        vec!["cargo", "editor", "init", "shell"],
        "{after:#?}"
    );
    assert!(after[1].contains("name\u{25b2}"), "{}", after[1]);
}

#[test]
fn the_view_gives_the_list_sortable_to_the_panel_that_it_draws() {
    let snapshot = snapshot();
    let view = on(0);
    let rows = rows_of(&view, &snapshot);
    // The panel `fixed` stands in the columns 32 to 63 of the second row of
    // panels. Its list `sortable = []` keeps no cell for an arrow beside the
    // header `memory`, so the whole header fits its 6 cells. A panel that
    // read no list would keep the cell, and it would cut the header to
    // `memor.`.
    let header: String = rows[9].chars().skip(32).take(32).collect();
    assert!(header.contains("memory"), "{header}");
    assert!(!header.contains("memor."), "{header}");
}

#[test]
fn the_key_i_reverses_the_order_of_a_top_panel_and_the_view_draws_it() {
    let mut view = on(1);
    assert_eq!(press(&mut view, "i", &snapshot()), Consumed::Yes);
    assert!(view.reversed(1));
    assert_eq!(
        names_in(&rows_of(&view, &snapshot()), true),
        vec!["init", "shell", "editor", "cargo"],
        "The smallest share comes first."
    );
    assert_eq!(press(&mut view, "I", &snapshot()), Consumed::Yes);
    assert!(!view.reversed(1), "The key I does what the key i does.");
    assert_eq!(
        names_in(&rows_of(&view, &snapshot()), true),
        vec!["cargo", "editor", "shell", "init"]
    );
}

#[test]
fn a_new_column_of_the_sort_starts_in_its_own_direction() {
    let mut view = on(1);
    press(&mut view, "i.", &snapshot());
    assert_eq!(view.sort(1), Some("memory"));
    assert!(!view.reversed(1));
}

#[test]
fn the_key_i_does_nothing_on_a_table_panel_in_the_order_of_the_data() {
    let mut view = on(0);
    assert_eq!(press(&mut view, "i", &snapshot()), Consumed::Yes);
    assert!(
        !view.reversed(0),
        "The order of the data has no reverse order."
    );
    press(&mut view, ".i", &snapshot());
    assert_eq!(view.sort(0), Some("name"));
    assert!(view.reversed(0), "A column of the table panel reverses.");
    assert_eq!(
        names_in(&rows_of(&view, &snapshot()), false),
        vec!["shell", "init", "editor", "cargo"],
        "The text goes from Z to A."
    );
}

#[test]
fn the_key_i_on_a_chart_or_on_a_panel_with_its_keys_off_does_nothing() {
    for panel in [2, 3] {
        let mut view = on(panel);
        assert_eq!(press(&mut view, "i", &snapshot()), Consumed::No);
        assert!(!view.reversed(panel));
    }
}
