//! Tests of the groups of a chart in the program: the keys of the menu, the
//! hint of the status row, and the help text.
//!
//! A time series panel that states `group_by` draws one group of its series at
//! a time. The key `Enter` opens the menu of its groups. ADR 0169 in
//! `docs/contributor/adr` records the rules.

use super::*;

/// Returns the facts of a row that holds no sentence and no footprint.
fn facts(row_panel: bool, full_screen: bool, groups: bool, menu: bool) -> StatusFacts<'static> {
    StatusFacts {
        errors: 0,
        dropped: 0,
        variable: None,
        store: None,
        age: None,
        waits: false,
        behind: None,
        row_panel,
        full_screen,
        groups,
        sorts: false,
        menu,
        footprint: "",
    }
}

#[test]
fn the_hint_and_the_list_of_the_menu_hold_these_texts() {
    assert_eq!(GROUP_KEY, "enter group");
    assert_eq!(MENU_KEYS, "arrows move  enter choose  esc close");
}

/// The list of the keys takes 79 cells, the hint `enter group` and its two
/// spaces take 13, and the hint `z full screen` and its two spaces take 15.
#[test]
fn the_status_row_adds_the_hint_enter_group_while_the_selected_panel_has_groups() {
    let with = facts(false, false, true, false);
    for (width, want) in [
        (200, format!("{KEYS}  enter group  z full screen")),
        (107, format!("{KEYS}  enter group  z full screen")),
        (106, format!("{KEYS}  enter group")),
        (92, format!("{KEYS}  enter group")),
        (91, KEYS.to_string()),
        (80, KEYS.to_string()),
    ] {
        assert_eq!(status_row(&with, width), want, "A row of {width} cells.");
    }
    let without = facts(false, false, false, false);
    assert_eq!(
        status_row(&without, 200),
        format!("{KEYS}  z full screen"),
        "A selected panel with no groups keeps the row of before."
    );
}

#[test]
fn the_hint_enter_group_follows_the_hint_enter_fold() {
    let both = facts(true, false, true, false);
    for (width, want) in [
        (
            119,
            format!("{KEYS}  enter fold  enter group  z full screen"),
        ),
        (118, format!("{KEYS}  enter fold  enter group")),
        (104, format!("{KEYS}  enter fold  enter group")),
        (103, format!("{KEYS}  enter fold")),
    ] {
        assert_eq!(status_row(&both, width), want, "A row of {width} cells.");
    }
}

/// On the full screen, the key `Enter` opens the menu of the panel on the
/// screen. The list of the full screen takes 85 cells.
#[test]
fn the_full_screen_adds_the_hint_enter_group_after_its_list() {
    let full = facts(true, true, true, false);
    assert_eq!(
        status_row(&full, 98),
        format!("{}  enter group", full_screen_keys())
    );
    assert_eq!(status_row(&full, 97), full_screen_keys());
    assert_eq!(
        status_row(&facts(true, true, false, false), 200),
        full_screen_keys(),
        "A panel with no groups takes no hint on the full screen."
    );
}

#[test]
fn a_row_that_dropped_the_list_of_the_keys_takes_no_hint_enter_group() {
    let error = StatusFacts {
        errors: 1,
        ..facts(false, false, true, false)
    };
    assert_eq!(status_row(&error, 40), "1 panel holds an error.");
}

#[test]
fn the_status_row_lists_the_keys_of_the_menu_while_the_menu_is_open() {
    for (row_panel, full_screen) in [(false, false), (true, false), (true, true)] {
        assert_eq!(
            status_row(&facts(row_panel, full_screen, true, true), 200),
            MENU_KEYS,
            "The row shows no hint while the menu is open."
        );
    }
    let error = StatusFacts {
        errors: 1,
        ..facts(false, false, true, true)
    };
    assert_eq!(
        status_row(&error, 200),
        format!("1 panel holds an error.    {MENU_KEYS}")
    );
    let footprint = StatusFacts {
        footprint: "thunderbox footprint: cpu  17%  mem  32Mi",
        ..facts(false, false, true, true)
    };
    let row = status_row(&footprint, 100);
    assert!(
        row.starts_with(MENU_KEYS) && row.ends_with("thunderbox footprint: cpu  17%  mem  32Mi"),
        "The footprint keeps its place. {row:?}"
    );
}

#[test]
fn translate_names_the_up_arrow_and_the_down_arrow() {
    assert_eq!(translate(KeyCode::Up), Key::Up);
    assert_eq!(translate(KeyCode::Down), Key::Down);
}

/// A dashboard of a stat panel, a chart of the network that states
/// `group_by`, and a row panel.
const GROUPS: &str = r#"
title = "groups"
[source.test]
kind = "testdata"
[[panel]]
title = "cpu"
kind = "stat"
grid = { x = 0, y = 0, w = 12, h = 6 }
[[panel.target]]
source = "test"
expr = "sine"
[[panel]]
title = "network"
kind = "timeseries"
group_by = "interface"
grid = { x = 12, y = 0, w = 12, h = 6 }
[[panel.target]]
source = "test"
expr = "network.rx"
[[panel.target]]
source = "test"
expr = "network.rx.interfaces"
[[panel]]
title = "more"
kind = "row"
grid = { x = 0, y = 6, w = 24, h = 1 }
"#;

/// Returns the runtime of the dashboard [`GROUPS`], a view, and a closed
/// dialog. The view has selected the chart of the network.
fn on_groups() -> (
    tokio::runtime::Runtime,
    DashboardRuntime,
    DashboardView,
    Dialog,
) {
    let async_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("The test must be able to start the async runtime.");
    let dashboard = Dashboard::from_toml(GROUPS).expect("The dashboard must be correct.");
    let sources = sources::build(&dashboard).expect("The data sources must start.");
    let dash = DashboardRuntime::new(dashboard, sources, async_runtime.handle().clone())
        .expect("The runtime must start.");
    let mut view = DashboardView::new();
    view.select(1);
    (async_runtime, dash, view, Dialog::Closed)
}

/// Returns a key press with no modifier.
fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn enter_on_a_panel_with_groups_opens_the_menu() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    assert!(!apply_key(
        key(KeyCode::Enter),
        &mut dash,
        &mut view,
        &mut dialog
    ));
    assert!(view.menu_is_open(), "The key Enter must open the menu.");
    assert_eq!(dialog, Dialog::Closed);
}

#[test]
fn each_key_of_the_dashboard_does_nothing_while_the_menu_is_open() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    apply_key(key(KeyCode::Enter), &mut dash, &mut view, &mut dialog);
    let range = dash.time_range().clone();
    for code in [
        KeyCode::Char('q'),
        KeyCode::Char('z'),
        KeyCode::Char('m'),
        KeyCode::Char('f'),
        KeyCode::Char('-'),
        KeyCode::Char(' '),
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Tab,
        KeyCode::BackTab,
    ] {
        assert!(
            !apply_key(key(code), &mut dash, &mut view, &mut dialog),
            "The key {code:?} must not stop the program."
        );
        assert!(view.menu_is_open(), "The key {code:?} keeps the menu open.");
    }
    assert_eq!(dialog, Dialog::Closed, "The key q opens no dialog.");
    assert_eq!(
        dash.snapshot().full_screen,
        None,
        "The key z shows no panel alone."
    );
    assert_eq!(dash.time_range(), &range, "No key moves the time range.");
    assert_eq!(view.selected(), 1, "The key Tab moves no selection.");
}

#[test]
fn esc_closes_the_menu_and_opens_no_dialog() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    apply_key(key(KeyCode::Enter), &mut dash, &mut view, &mut dialog);
    assert!(!apply_key(
        key(KeyCode::Esc),
        &mut dash,
        &mut view,
        &mut dialog
    ));
    assert!(!view.menu_is_open(), "The key Esc must close the menu.");
    assert_eq!(dialog, Dialog::Closed, "The key Esc must open no dialog.");
    apply_key(key(KeyCode::Esc), &mut dash, &mut view, &mut dialog);
    assert_eq!(
        dialog,
        Dialog::Open,
        "A second key Esc opens the dialog, as it did before."
    );
}

#[test]
fn the_key_control_c_stops_the_program_while_the_menu_is_open() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    apply_key(key(KeyCode::Enter), &mut dash, &mut view, &mut dialog);
    assert!(apply_key(
        KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        &mut dash,
        &mut view,
        &mut dialog
    ));
}

#[test]
fn enter_on_a_row_panel_still_folds_it_and_opens_no_menu() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    view.select(2);
    apply_key(key(KeyCode::Enter), &mut dash, &mut view, &mut dialog);
    assert!(!view.menu_is_open());
    assert!(
        dash.snapshot().collapsed.contains(2),
        "The key Enter must fold the row panel."
    );
}

#[test]
fn enter_on_a_panel_with_no_groups_opens_no_menu() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_groups();
    view.select(0);
    apply_key(key(KeyCode::Enter), &mut dash, &mut view, &mut dialog);
    assert!(!view.menu_is_open());
    assert_eq!(dialog, Dialog::Closed);
}

#[test]
fn the_help_text_names_the_menu_of_the_groups() {
    for text in [
        "    Enter     Collapse or expand the row panel that you selected. On a chart\n              \
         that shows groups of series, open the menu of the groups.",
        "    Space     Collapse or expand the row panel that you selected, as Enter\n              \
         does.",
        "\nMenu:\n    \
         The menu lists the groups of a chart. The keys Up and Down move in the\n    \
         menu, Enter shows the group under the cursor, and Esc closes the menu\n    \
         with no change. Every other key does nothing, and Ctrl+C still stops the\n    \
         program.\n",
    ] {
        assert!(
            HELP.contains(text),
            "The help text must hold this text. {text}"
        );
    }
    assert!(
        !HELP.contains("Do what Enter does."),
        "The key Space opens no menu, so it does not do all that Enter does."
    );
}
