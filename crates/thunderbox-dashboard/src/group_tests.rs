//! Tests of the groups of a chart in the view: the menu, its keys, and the
//! group that each panel draws.
//!
//! A time series panel that states `group_by` draws one group of its series
//! at a time. The view holds the group of each panel and the menu that
//! chooses it. ADR 0169 in `docs/contributor/adr` records the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame};

use super::*;
use crate::snapshot::{PanelState, Snapshot};

/// A dashboard of a chart with no groups, a chart that states `group_by`, and
/// a row panel.
const GROUPS: &str = r#"
title = "groups"
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel]]
title = "network"
kind = "timeseries"
legend = "border"
group_by = "interface"
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel]]
title = "details"
kind = "row"
grid = { x = 0, y = 8, w = 24, h = 1 }
"#;

/// The same dashboard with no field `group_by`.
fn without_groups() -> Dashboard {
    Dashboard::from_toml(&GROUPS.replace("group_by = \"interface\"\n", ""))
        .expect("The dashboard must be correct.")
}

fn dashboard() -> Dashboard {
    Dashboard::from_toml(GROUPS).expect("The dashboard must be correct.")
}

/// Returns a series of 20 points of one value, with a name for the legend.
fn series(name: &str, value: f64) -> Field {
    let mut field = Field::f64(name, vec![Some(value); 20]);
    field.config.display_name = Some(name.to_string());
    field
}

/// Returns a frame of 20 moments and these series.
fn frame(fields: Vec<Field>) -> Frame {
    let mut all = vec![Field::time("time", (0..20).map(|i| i * 1_000).collect())];
    all.extend(fields);
    Frame::new(all)
}

/// The frame of the sum, which carries no label.
fn sum() -> Frame {
    frame(vec![series("sum", 30.0)])
}

/// The frame of the interfaces. Each series carries the label `interface`.
fn interfaces() -> Frame {
    frame(vec![
        series("wlan0 in", 20.0).with_label("interface", "wlan0"),
        series("eth0 in", 10.0).with_label("interface", "eth0"),
    ])
}

/// Returns a snapshot in which the chart of the groups holds these frames.
fn snapshot_with(frames: Vec<Frame>) -> Snapshot {
    let mut snapshot = Snapshot::loading(3, dashboard().time.clone());
    snapshot.panels[1] = PanelState::Ready(Arc::new(frames));
    snapshot
}

/// Returns a snapshot of the sum and the two interfaces.
fn snapshot() -> Snapshot {
    snapshot_with(vec![sum(), interfaces()])
}

/// Returns a view that has selected the chart of the groups.
fn on_groups() -> DashboardView {
    let mut view = DashboardView::new();
    view.select(1);
    view
}

/// Sends the keys to the view, one at a time.
fn press(view: &mut DashboardView, keys: &[Key], snapshot: &Snapshot) {
    let dash = dashboard();
    for key in keys {
        view.handle_key(*key, &dash, snapshot);
    }
}

/// Draws the dashboard on 80 by 12 cells, and returns the text of each row.
fn rows_of(view: &DashboardView, dashboard: &Dashboard, snapshot: &Snapshot) -> Vec<String> {
    let area = Rect::new(0, 0, 80, 12);
    let mut buf = Buffer::empty(area);
    view.render(dashboard, snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

#[test]
fn enter_on_a_selected_panel_with_groups_opens_the_menu() {
    let mut view = on_groups();
    assert_eq!(
        view.handle_key(Key::Enter, &dashboard(), &snapshot()),
        Consumed::Yes
    );
    assert!(view.menu_is_open(), "The key Enter must open the menu.");
}

#[test]
fn enter_on_a_selected_panel_with_no_groups_opens_no_menu() {
    for panel in [0, 2] {
        let mut view = DashboardView::new();
        view.select(panel);
        assert_eq!(
            view.handle_key(Key::Enter, &dashboard(), &snapshot()),
            Consumed::No,
            "The program keeps the key Enter on the panel {panel}."
        );
        assert!(!view.menu_is_open(), "The panel {panel} has no groups.");
    }
}

#[test]
fn the_key_space_opens_no_menu() {
    let mut view = on_groups();
    assert_eq!(
        view.handle_key(Key::Char(' '), &dashboard(), &snapshot()),
        Consumed::No
    );
    assert!(!view.menu_is_open(), "The owner named the key Enter alone.");
}

#[test]
fn a_view_that_does_not_have_the_attention_opens_no_menu() {
    let mut view = on_groups();
    view.set_focused(false);
    assert_eq!(
        view.handle_key(Key::Enter, &dashboard(), &snapshot()),
        Consumed::No
    );
    assert!(!view.menu_is_open());
}

/// The menu lists `all`, `eth0`, and `wlan0`, in that order.
#[test]
fn the_arrows_move_the_cursor_and_enter_shows_the_group_under_the_cursor() {
    let snap = snapshot();
    let mut view = on_groups();
    press(&mut view, &[Key::Enter, Key::Down, Key::Down], &snap);
    assert!(view.menu_is_open(), "The arrows keep the menu open.");
    assert_eq!(view.group(1), None, "The arrows choose no group.");
    assert_eq!(
        view.handle_key(Key::Enter, &dashboard(), &snap),
        Consumed::Yes
    );
    assert_eq!(view.group(1), Some("wlan0"));
    assert!(!view.menu_is_open(), "The key Enter closes the menu.");

    press(&mut view, &[Key::Enter, Key::Up, Key::Enter], &snap);
    assert_eq!(view.group(1), Some("eth0"), "The key Up moves up.");
}

#[test]
fn the_cursor_stops_at_each_end_of_the_list() {
    let snap = snapshot();
    let mut view = on_groups();
    press(&mut view, &[Key::Enter, Key::Up, Key::Enter], &snap);
    assert_eq!(view.group(1), None, "The key Up at the top stays on all.");
    press(
        &mut view,
        &[
            Key::Enter,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Down,
            Key::Enter,
        ],
        &snap,
    );
    assert_eq!(
        view.group(1),
        Some("wlan0"),
        "The key Down at the bottom stays on the last group."
    );
}

#[test]
fn the_key_enter_on_the_group_all_chooses_the_group_all_again() {
    let snap = snapshot();
    let mut view = on_groups();
    view.set_group(1, Some("eth0"));
    press(&mut view, &[Key::Enter, Key::Up, Key::Enter], &snap);
    assert_eq!(view.group(1), None);
}

#[test]
fn esc_closes_the_menu_with_no_change() {
    let snap = snapshot();
    let mut view = on_groups();
    view.set_group(1, Some("eth0"));
    press(&mut view, &[Key::Enter, Key::Down], &snap);
    assert_eq!(
        view.handle_key(Key::Esc, &dashboard(), &snap),
        Consumed::Yes,
        "The menu takes the key Esc, so no dialog opens."
    );
    assert!(!view.menu_is_open(), "The key Esc closes the menu.");
    assert_eq!(view.group(1), Some("eth0"), "The key Esc changes no group.");
}

#[test]
fn the_cursor_starts_on_the_group_that_the_panel_draws() {
    let snap = snapshot();
    let mut view = on_groups();
    view.set_group(1, Some("wlan0"));
    press(&mut view, &[Key::Enter, Key::Enter], &snap);
    assert_eq!(view.group(1), Some("wlan0"));

    // The group eth1 is not in the data, so the panel draws the next group,
    // and the cursor starts there.
    view.set_group(1, Some("eth1"));
    press(&mut view, &[Key::Enter, Key::Enter], &snap);
    assert_eq!(view.group(1), Some("wlan0"));
}

#[test]
fn every_other_key_does_nothing_while_the_menu_is_open() {
    let snap = snapshot();
    let mut view = on_groups();
    press(&mut view, &[Key::Enter, Key::Down], &snap);
    let marker = view.marker();
    for key in [
        Key::Tab,
        Key::BackTab,
        Key::Char('m'),
        Key::Char('q'),
        Key::Char(' '),
        Key::Char('z'),
        Key::Char('g'),
        Key::Left,
        Key::Right,
        Key::Other,
    ] {
        assert_eq!(
            view.handle_key(key, &dashboard(), &snap),
            Consumed::Yes,
            "The menu takes the key {key:?}."
        );
        assert!(view.menu_is_open(), "The key {key:?} keeps the menu open.");
    }
    assert_eq!(view.selected(), 1, "No key moves the selection.");
    assert_eq!(view.marker(), marker, "No key changes the marker.");
    press(&mut view, &[Key::Enter], &snap);
    assert_eq!(
        view.group(1),
        Some("eth0"),
        "The cursor stays where the key Down put it."
    );
}

#[test]
fn the_keys_of_before_keep_their_work_while_the_menu_is_closed() {
    let snap = snapshot();
    let mut view = on_groups();
    let marker = view.marker();
    assert_eq!(
        view.handle_key(Key::Char('m'), &dashboard(), &snap),
        Consumed::Yes
    );
    assert_ne!(view.marker(), marker);
    assert_eq!(
        view.handle_key(Key::Tab, &dashboard(), &snap),
        Consumed::Yes
    );
    assert_eq!(view.selected(), 2);
    for key in [Key::Up, Key::Down, Key::Esc] {
        assert_eq!(
            view.handle_key(key, &dashboard(), &snap),
            Consumed::No,
            "The view uses no key {key:?} while the menu is closed."
        );
    }
}

#[test]
fn enter_on_the_full_screen_opens_the_menu_of_the_panel_on_the_screen() {
    let mut snap = snapshot();
    snap.full_screen = Some(1);
    let mut view = DashboardView::new();
    assert_eq!(
        view.selected(),
        0,
        "The program did not move the selection."
    );
    assert!(view.selection_has_groups(&dashboard(), &snap));
    press(&mut view, &[Key::Enter, Key::Down, Key::Enter], &snap);
    assert_eq!(view.group(1), Some("eth0"));
    assert_eq!(view.group(0), None, "The panel 0 keeps the group all.");
}

#[test]
fn the_selection_has_groups_only_on_a_panel_that_states_group_by() {
    let snap = snapshot();
    let dash = dashboard();
    let mut view = DashboardView::new();
    assert!(!view.selection_has_groups(&dash, &snap));
    view.select(1);
    assert!(view.selection_has_groups(&dash, &snap));
    view.select(2);
    assert!(!view.selection_has_groups(&dash, &snap));
    view.select(9);
    assert!(
        !view.selection_has_groups(&dash, &snap),
        "No panel holds 9."
    );
}

#[test]
fn the_view_keeps_one_group_for_each_panel() {
    let mut view = DashboardView::new();
    view.set_group(1, Some("eth0"));
    view.set_group(4, Some("lo0"));
    assert_eq!(view.group(1), Some("eth0"));
    assert_eq!(view.group(4), Some("lo0"));
    assert_eq!(view.group(0), None);
    view.set_group(1, None);
    assert_eq!(view.group(1), None, "The value None chooses the group all.");
}

#[test]
fn a_panel_at_the_group_all_draws_the_screen_of_a_panel_with_no_field() {
    let view = on_groups();
    assert_eq!(
        rows_of(&view, &dashboard(), &snapshot()),
        rows_of(&view, &without_groups(), &snapshot_with(vec![sum()])),
        "The group all draws the series with no label, and the border keeps the title."
    );
}

#[test]
fn a_panel_names_its_group_in_the_top_border_and_draws_the_series_of_that_group() {
    let mut view = DashboardView::new();
    view.set_group(1, Some("eth0"));
    let rows = rows_of(&view, &dashboard(), &snapshot());
    assert!(
        rows[0].contains("network · eth0"),
        "The border must name the group. {rows:#?}"
    );
    assert!(
        rows[0].contains("■eth0 in") && !rows[0].contains("wlan0") && !rows[0].contains("sum"),
        "The legend must name the series of the group alone. {rows:#?}"
    );
}

#[test]
fn the_full_screen_draws_the_same_group() {
    let mut view = DashboardView::new();
    view.set_group(1, Some("wlan0"));
    let mut snap = snapshot();
    snap.full_screen = Some(1);
    let rows = rows_of(&view, &dashboard(), &snap);
    assert!(
        rows[0].starts_with("╭network · wlan0") && rows[0].contains("■wlan0 in"),
        "The full screen must draw the group of the panel. {rows:#?}"
    );
}

#[test]
fn a_group_that_leaves_the_data_gives_the_next_group_in_the_border() {
    let mut view = DashboardView::new();
    view.set_group(1, Some("eth1"));
    let rows = rows_of(&view, &dashboard(), &snapshot());
    assert!(
        rows[0].contains("network · wlan0") && rows[0].contains("■wlan0 in"),
        "The panel must draw the group after eth1. {rows:#?}"
    );
    assert_eq!(view.group(1), Some("eth1"), "The view keeps the choice.");
    view.set_group(1, Some("zz9"));
    let rows = rows_of(&view, &dashboard(), &snapshot());
    assert!(
        rows[0].contains("network─") && rows[0].contains("■sum"),
        "Past the last group, the panel draws the group all. {rows:#?}"
    );
}

#[test]
fn a_panel_that_holds_no_answer_names_the_group_that_the_person_chose() {
    let mut view = DashboardView::new();
    view.set_group(1, Some("eth0"));
    let loading = Snapshot::loading(3, dashboard().time.clone());
    let rows = rows_of(&view, &dashboard(), &loading);
    assert!(rows[0].contains("network · eth0"), "{rows:#?}");
    let mut failed = loading.clone();
    failed.panels[1] = PanelState::Error("The source failed.".into());
    let rows = rows_of(&view, &dashboard(), &failed);
    assert!(rows[0].contains("network · eth0"), "{rows:#?}");
}

#[test]
fn a_narrow_panel_names_its_group_alone() {
    let text = GROUPS.replace("x = 12, y = 0, w = 12", "x = 21, y = 0, w = 3");
    let narrow =
        Dashboard::from_toml(&text.replace("x = 0, y = 0, w = 12", "x = 0, y = 0, w = 21"))
            .expect("The dashboard must be correct.");
    let mut view = DashboardView::new();
    view.set_group(1, Some("eth0"));
    let rows = rows_of(&view, &narrow, &snapshot());
    let border: String = rows[0].chars().skip(70).collect();
    assert_eq!(border, "╭eth0────╮", "{rows:#?}");
}

#[test]
fn the_menu_stands_over_the_panel_and_lists_the_groups() {
    let snap = snapshot();
    let mut view = on_groups();
    press(&mut view, &[Key::Enter, Key::Down], &snap);
    let rows = rows_of(&view, &dashboard(), &snap);
    let cells = |y: usize| -> String { rows[y].chars().skip(41).take(9).collect() };
    assert_eq!(cells(1), "╭───────╮", "{rows:#?}");
    assert_eq!(cells(2), "│ all   │", "{rows:#?}");
    assert_eq!(cells(3), "│ eth0  │", "{rows:#?}");
    assert_eq!(cells(4), "│ wlan0 │", "{rows:#?}");
    assert_eq!(cells(5), "╰───────╯", "{rows:#?}");
    assert!(
        rows[0].starts_with("╭cpu") && rows[0].contains("╭network"),
        "The title of each panel stays in view. {rows:#?}"
    );
}

#[test]
fn a_closed_menu_draws_nothing() {
    let snap = snapshot();
    let mut view = on_groups();
    let before = rows_of(&view, &dashboard(), &snap);
    press(&mut view, &[Key::Enter, Key::Esc], &snap);
    assert_eq!(rows_of(&view, &dashboard(), &snap), before);
}

/// Under the rule `align = "column"`, the panels of one stack take the width
/// of the widest label column. A panel that states no unit takes the unit of
/// its first series. The sum here holds a rate, whose label column takes 10
/// cells, and each interface holds a share, whose column takes 4 cells. The
/// chart of the groups measures the series of its group, so the sum of the
/// group `all` does not widen the chart below it.
#[test]
fn a_stack_of_charts_measures_the_series_of_the_group_alone() {
    let text = |group_by: &str| {
        format!(
            r#"
title = "align"
align = "column"
[[panel]]
title = "network"
kind = "timeseries"
{group_by}
grid = {{ x = 0, y = 0, w = 24, h = 6 }}
[[panel]]
title = "cpu"
kind = "timeseries"
grid = {{ x = 0, y = 6, w = 24, h = 6 }}
"#
        )
    };
    let grouped = Dashboard::from_toml(&text("group_by = \"interface\""))
        .expect("The dashboard must be correct.");
    let plain = Dashboard::from_toml(&text("")).expect("The dashboard must be correct.");
    let with_unit = |mut field: Field, unit: &str| {
        field.config.unit = Some(unit.to_string());
        field
    };
    let cpu = frame(vec![with_unit(series("cpu", 5.0), "percent")]);
    let snapshot = |frames: Vec<Frame>| {
        let mut snapshot = Snapshot::loading(2, plain.time.clone());
        snapshot.panels[0] = PanelState::Ready(Arc::new(frames));
        snapshot.panels[1] = PanelState::Ready(Arc::new(vec![cpu.clone()]));
        snapshot
    };
    let big_sum = frame(vec![with_unit(series("sum", 123_456_789.0), "bytes/s")]);
    let shares = frame(vec![
        with_unit(series("eth0 in", 10.0), "percent").with_label("interface", "eth0"),
        with_unit(series("wlan0 in", 20.0), "percent").with_label("interface", "wlan0"),
    ]);
    let eth0 = frame(vec![
        with_unit(series("eth0 in", 10.0), "percent").with_label("interface", "eth0"),
    ]);
    let mut view = DashboardView::new();
    view.set_group(0, Some("eth0"));
    let with_groups = rows_of(
        &view,
        &grouped,
        &snapshot(vec![big_sum.clone(), shares.clone()]),
    );
    let eth0_alone = rows_of(&view, &plain, &snapshot(vec![eth0]));
    assert_eq!(
        with_groups[6..],
        eth0_alone[6..],
        "The chart below must take the label width of the group."
    );
    let at_all = rows_of(
        &DashboardView::new(),
        &plain,
        &snapshot(vec![big_sum, shares]),
    );
    assert_ne!(
        at_all[6..],
        eth0_alone[6..],
        "The test needs a sum whose labels are wider than the labels of the group."
    );
}

#[test]
fn the_mouse_does_nothing_while_the_menu_is_open() {
    let mut view = on_groups();
    let snapshot = snapshot();
    rows_of(&view, &dashboard(), &snapshot);
    press(&mut view, &[Key::Enter], &snapshot);
    assert!(view.menu_is_open());
    let click = Mouse {
        kind: MouseKind::Press,
        column: 10,
        row: 2,
    };
    assert_eq!(
        view.handle_mouse(click, &dashboard(), &snapshot),
        Consumed::No,
        "A click on the chart cpu must not select it while the menu is open \
         (ADR 0194 in docs/contributor/adr)."
    );
    assert_eq!(view.selected(), 1);
    assert!(view.menu_is_open());
}
