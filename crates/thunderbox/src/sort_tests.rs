//! Tests of the keys of the sort in the program: the hint of the status row,
//! the help text, and the path of a key from the terminal to the view.
//!
//! The keys `,` and `<` move the order of the rows of a table panel or a top
//! panel to the column at the left. The keys `.` and `>` move it to the
//! right. ADR 0188 in `docs/contributor/adr` records the rules.

use super::*;

/// Returns the facts of a row that holds no sentence and no footprint.
fn facts(row_panel: bool, full_screen: bool, sorts: bool) -> StatusFacts<'static> {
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
        groups: false,
        sorts,
        menu: false,
        footprint: "",
    }
}

#[test]
fn the_hint_of_the_keys_of_the_sort_holds_this_text() {
    assert_eq!(SORT_KEY, ",.i sort");
}

/// The list of the keys takes 79 cells, the hint `,.i sort` and its two
/// spaces take 10, and the hint `z full screen` and its two spaces take 15.
#[test]
fn the_status_row_adds_the_hint_of_the_sort_while_the_selected_panel_sorts() {
    let with = facts(false, false, true);
    for (width, want) in [
        (200, format!("{KEYS}  ,.i sort  z full screen")),
        (104, format!("{KEYS}  ,.i sort  z full screen")),
        (103, format!("{KEYS}  ,.i sort")),
        (89, format!("{KEYS}  ,.i sort")),
        (88, KEYS.to_string()),
        (80, KEYS.to_string()),
    ] {
        assert_eq!(status_row(&with, width), want, "A row of {width} cells.");
    }
    assert_eq!(
        status_row(&facts(false, false, false), 200),
        format!("{KEYS}  z full screen"),
        "A selected panel that does not sort keeps the row of before."
    );
}

/// The hint `enter fold` and its two spaces take 12 cells.
#[test]
fn the_hint_of_the_sort_follows_the_hint_enter_fold() {
    let both = facts(true, false, true);
    for (width, want) in [
        (116, format!("{KEYS}  enter fold  ,.i sort  z full screen")),
        (115, format!("{KEYS}  enter fold  ,.i sort")),
        (101, format!("{KEYS}  enter fold  ,.i sort")),
        (100, format!("{KEYS}  enter fold")),
        (91, format!("{KEYS}  enter fold")),
        (90, format!("{KEYS}  ,.i sort")),
        (89, format!("{KEYS}  ,.i sort")),
        (88, KEYS.to_string()),
    ] {
        assert_eq!(status_row(&both, width), want, "A row of {width} cells.");
    }
}

/// On the full screen, the keys of the sort reach the panel on the screen.
/// The list of the full screen takes 85 cells.
#[test]
fn the_full_screen_adds_the_hint_of_the_sort_after_its_list() {
    let full = facts(true, true, true);
    assert_eq!(
        status_row(&full, 95),
        format!("{}  ,.i sort", full_screen_keys())
    );
    assert_eq!(status_row(&full, 94), full_screen_keys());
    assert_eq!(
        status_row(&facts(true, true, false), 200),
        full_screen_keys(),
        "A panel that does not sort takes no hint on the full screen."
    );
}

#[test]
fn a_row_that_dropped_the_list_of_the_keys_takes_no_hint_of_the_sort() {
    let error = StatusFacts {
        errors: 1,
        ..facts(false, false, true)
    };
    assert_eq!(status_row(&error, 40), "1 panel holds an error.");
}

#[test]
fn the_help_text_names_the_keys_of_the_sort() {
    for text in [
        "    ,  <      Put the rows of the selected table panel or top panel in order\n              \
         by the column at the left of the column that gives the order now.",
        "    .  >      Put the rows of the selected table panel or top panel in order\n              \
         by the column at the right of the column that gives the order now.",
        "    i         Reverse the order of the rows of the selected table panel or top\n              \
         panel. Press i again for the order of the column.",
    ] {
        assert!(
            HELP.contains(text),
            "The help text must hold this text. {text}"
        );
    }
}

#[test]
fn translate_keeps_each_character_of_the_keys_of_the_sort() {
    for c in [',', '<', '.', '>', 'i'] {
        assert_eq!(translate(KeyCode::Char(c)), Key::Char(c));
    }
}

/// A dashboard of a top panel of the processes of the data source testdata,
/// and a stat panel.
const SORTS: &str = r#"
title = "sorts"
[source.test]
kind = "testdata"
[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
grid = { x = 0, y = 0, w = 12, h = 6 }
[[panel.target]]
source = "test"
expr = "processes"
[[panel]]
title = "cpu"
kind = "stat"
grid = { x = 12, y = 0, w = 12, h = 6 }
[[panel.target]]
source = "test"
expr = "sine"
"#;

/// Returns the runtime of the dashboard [`SORTS`] after its first answer, a
/// view, and a closed dialog.
fn on_sorts() -> (
    tokio::runtime::Runtime,
    DashboardRuntime,
    DashboardView,
    Dialog,
) {
    let async_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("The test must be able to start the async runtime.");
    let dashboard = Dashboard::from_toml(SORTS).expect("The dashboard must be correct.");
    let sources = sources::build(&dashboard).expect("The data sources must start.");
    let dash = DashboardRuntime::new(dashboard, sources, async_runtime.handle().clone())
        .expect("The runtime must start.");
    let start = std::time::Instant::now();
    while dash.snapshot().panel(0).is_loading() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "The query of the processes did not answer in time."
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    (async_runtime, dash, DashboardView::new(), Dialog::Closed)
}

/// Returns a key press with no modifier.
fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

#[test]
fn the_keys_of_the_sort_reach_the_selected_top_panel() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_sorts();
    assert!(view.selection_sorts(dash.dashboard(), &dash.snapshot()));
    // A terminal sends the key `>` with the shift key.
    let greater = KeyEvent::new(KeyCode::Char('>'), KeyModifiers::SHIFT);
    assert!(!apply_key(greater, &mut dash, &mut view, &mut dialog));
    assert_eq!(view.sort(0), Some("lazy"));
    apply_key(key(KeyCode::Char(',')), &mut dash, &mut view, &mut dialog);
    assert_eq!(view.sort(0), Some("cpu"));
    assert_eq!(dialog, Dialog::Closed);
}

#[test]
fn the_keys_of_the_sort_change_nothing_while_a_stat_panel_is_selected() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_sorts();
    view.select(1);
    assert!(!view.selection_sorts(dash.dashboard(), &dash.snapshot()));
    let range = dash.time_range().clone();
    for c in [',', '<', '.', '>', 'i'] {
        assert!(!apply_key(
            key(KeyCode::Char(c)),
            &mut dash,
            &mut view,
            &mut dialog
        ));
    }
    assert_eq!(view.sort(0), None);
    assert!(!view.reversed(0));
    assert_eq!(dash.time_range(), &range, "No key moves the time range.");
}

#[test]
fn the_keys_r_and_0_keep_the_order_that_a_key_chose() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_sorts();
    apply_key(key(KeyCode::Char('.')), &mut dash, &mut view, &mut dialog);
    let chosen = view.sort(0).map(str::to_string);
    assert!(chosen.is_some());
    apply_key(key(KeyCode::Char('r')), &mut dash, &mut view, &mut dialog);
    apply_key(key(KeyCode::Char('0')), &mut dash, &mut view, &mut dialog);
    assert_eq!(view.sort(0).map(str::to_string), chosen);
}

#[test]
fn the_key_i_reverses_the_order_of_the_selected_top_panel_and_a_new_column_clears_it() {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_sorts();
    assert!(!apply_key(
        key(KeyCode::Char('i')),
        &mut dash,
        &mut view,
        &mut dialog
    ));
    assert!(view.reversed(0), "The key i reverses the order.");
    apply_key(key(KeyCode::Char('i')), &mut dash, &mut view, &mut dialog);
    assert!(!view.reversed(0), "A second press returns the order.");
    apply_key(key(KeyCode::Char('i')), &mut dash, &mut view, &mut dialog);
    apply_key(key(KeyCode::Char('.')), &mut dash, &mut view, &mut dialog);
    assert!(
        !view.reversed(0),
        "A new column starts in its own direction."
    );
    assert_eq!(dialog, Dialog::Closed);
}
