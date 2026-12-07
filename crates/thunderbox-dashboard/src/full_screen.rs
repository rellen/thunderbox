//! The rule that maps a key to the full screen.
//!
//! The full screen is the state in which one panel fills the whole area of the
//! panels. The key `z` shows the selected panel in that way, and the key `z` or
//! `Esc` then shows every panel again. On the full screen, the keys `Tab` and
//! `BackTab` show the next panel or the panel before.
//!
//! The program binds these keys, and thunderbox consumes none of them. This
//! rule follows the rule of [`crate::time_key`], of [`crate::variable_key`],
//! and of [`crate::row_key`]. The program passes a key to [`full_screen_key`],
//! and it passes the answer to [`crate::DashboardRuntime::set_full_screen`]. A
//! program that wants another key ignores this function. ADR 0139 in
//! `docs/contributor/adr` records the decision.

use thunderbox_core::{Dashboard, PanelKind};

use crate::grid::{fill_panel, hidden};
use crate::snapshot::Snapshot;
use crate::view::Key;

/// Returns the full screen that a key asks for.
///
/// The value `None` says that the key asks for nothing, and the program keeps
/// the key. The value `Some(state)` holds the new state, and the program passes
/// that state to [`crate::DashboardRuntime::set_full_screen`]. The state
/// `Some(panel)` shows that panel on the whole area, and the state `None` shows
/// every panel.
///
/// The function reads the state from [`Snapshot::full_screen`]. The renderer
/// reads the same field, so the function and the screen agree. The value
/// `selected` is the position that [`crate::DashboardView::selected`] returns.
///
/// While the screen shows every panel, the function answers one key:
///
/// - `z` shows the selected panel on the whole area. The key does nothing for
///   a row panel, which shows no data. It does nothing either for a panel that
///   a collapsed row panel hides, because a person chose to hide that panel.
///
/// On the full screen, the function answers four keys:
///
/// - `z` and `Esc` show every panel again;
/// - `Tab` shows the next panel, and `BackTab` shows the panel before.
///
/// The step of `Tab` and `BackTab` starts at the panel on the screen. It skips
/// each row panel, and each panel that a collapsed row panel hides. It answers
/// also when no other panel can fill the area, and it then names the same
/// panel. [`crate::DashboardView::handle_key`] must not receive such a key,
/// because the view would move the selection to a row panel that the screen
/// does not show.
///
/// The function answers no other key. `Esc` therefore reaches the program
/// while the screen shows every panel, and the program decides what the
/// key does. The program `thunderbox` then opens the dialog of ADR 0156 in
/// `docs/contributor/adr`, and the example `full_embed` stops. A program that
/// wants another map ignores this function.
///
/// The caller also passes the panel of a state `Some(panel)` to
/// [`crate::DashboardView::select`]. The selection then follows the panel on
/// the screen. A program calls this function from a key press, and never on
/// every frame.
pub fn full_screen_key(
    key: Key,
    selected: usize,
    dashboard: &Dashboard,
    snapshot: &Snapshot,
) -> Option<Option<usize>> {
    let hidden = hidden(dashboard, &snapshot.collapsed);
    // A panel can fill the area when it shows data, and when no collapsed row
    // panel hides it.
    let fills = |index: usize| {
        dashboard
            .panels
            .get(index)
            .is_some_and(|panel| panel.kind != PanelKind::Row)
            && !hidden.get(index).copied().unwrap_or(false)
    };
    // A snapshot that a program built by hand can name a row panel, or no
    // panel. The renderer then draws every panel, so this function reads the
    // same state.
    let Some(full) = fill_panel(dashboard, snapshot.full_screen) else {
        return (key == Key::Char('z') && fills(selected)).then_some(Some(selected));
    };
    let count = dashboard.panels.len().max(1);
    // The step reads each other panel once, and it returns to the panel on
    // the screen when no other panel can fill the area.
    let step = |forward: bool| {
        let mut index = full;
        for _ in 0..count {
            index = if forward {
                (index + 1) % count
            } else {
                (index + count - 1) % count
            };
            if fills(index) {
                return index;
            }
        }
        full
    };
    match key {
        Key::Char('z') | Key::Esc => Some(None),
        Key::Tab => Some(Some(step(true))),
        Key::BackTab => Some(Some(step(false))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::CollapsedRows;

    /// A dashboard of four panels that can fill the area, and two row panels.
    ///
    /// The panels stand at these positions:
    ///
    /// - 0 is a chart, and 1 is a stat panel beside it;
    /// - 2 is the first row panel, and 3 is its gauge;
    /// - 4 is the second row panel, which starts collapsed, and 5 is its table.
    fn dashboard() -> Dashboard {
        Dashboard::from_toml(
            r#"
title = "full"
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 6 }
[[panel]]
title = "memory"
kind = "stat"
grid = { x = 12, y = 0, w = 12, h = 6 }
[[panel]]
title = "details"
kind = "row"
grid = { x = 0, y = 6, w = 24, h = 1 }
[[panel]]
title = "disk"
kind = "gauge"
grid = { x = 0, y = 7, w = 24, h = 6 }
[[panel]]
title = "more"
kind = "row"
collapsed = true
grid = { x = 0, y = 13, w = 24, h = 1 }
[[panel]]
title = "net"
kind = "table"
grid = { x = 0, y = 14, w = 24, h = 6 }
"#,
        )
        .expect("The dashboard must be correct.")
    }

    /// Returns the snapshot of the dashboard, with the row panels that the
    /// dashboard states as collapsed, and with this full screen.
    fn snapshot(full_screen: Option<usize>) -> Snapshot {
        let dash = dashboard();
        Snapshot {
            collapsed: CollapsedRows::of(&dash),
            full_screen,
            ..Snapshot::loading(dash.panels.len(), dash.time.clone())
        }
    }

    #[test]
    fn the_key_z_shows_the_selected_panel_on_the_whole_area() {
        let dash = dashboard();
        for selected in [0, 1, 3] {
            assert_eq!(
                full_screen_key(Key::Char('z'), selected, &dash, &snapshot(None)),
                Some(Some(selected)),
                "The panel {selected} can fill the area."
            );
        }
    }

    /// A row panel shows no data, so it cannot fill the area. The key does
    /// nothing, and the program keeps it.
    #[test]
    fn the_key_z_does_nothing_for_a_row_panel() {
        let dash = dashboard();
        for row in [2, 4] {
            assert_eq!(
                full_screen_key(Key::Char('z'), row, &dash, &snapshot(None)),
                None,
                "The panel {row} is a row panel."
            );
        }
    }

    /// A person chose to hide the panel, so the key does not show it.
    #[test]
    fn the_key_z_does_nothing_for_a_panel_that_a_collapsed_row_panel_hides() {
        let dash = dashboard();
        assert_eq!(
            full_screen_key(Key::Char('z'), 5, &dash, &snapshot(None)),
            None,
            "The second row panel hides the panel 5."
        );
        let open = Snapshot::loading(dash.panels.len(), dash.time.clone());
        assert_eq!(
            full_screen_key(Key::Char('z'), 5, &dash, &open),
            Some(Some(5)),
            "The panel 5 can fill the area while its row panel is expanded."
        );
    }

    #[test]
    fn the_key_z_does_nothing_for_a_position_that_holds_no_panel() {
        let dash = dashboard();
        assert_eq!(
            full_screen_key(Key::Char('z'), 9, &dash, &snapshot(None)),
            None
        );
    }

    #[test]
    fn the_keys_z_and_esc_return_to_the_dashboard() {
        let dash = dashboard();
        for key in [Key::Char('z'), Key::Esc] {
            assert_eq!(
                full_screen_key(key, 1, &dash, &snapshot(Some(1))),
                Some(None),
                "The key {key:?} must show every panel again."
            );
        }
    }

    /// Outside the full screen the key `Esc` belongs to the program, and the
    /// program decides what the key does.
    #[test]
    fn esc_in_the_dashboard_leaves_the_key_to_the_program() {
        let dash = dashboard();
        assert_eq!(full_screen_key(Key::Esc, 1, &dash, &snapshot(None)), None);
    }

    /// The step skips each row panel and each panel that a collapsed row panel
    /// hides. It returns to the first panel after the last one.
    #[test]
    fn tab_on_the_full_screen_shows_the_next_panel_that_can_fill_the_area() {
        let dash = dashboard();
        let next = |full: usize| full_screen_key(Key::Tab, full, &dash, &snapshot(Some(full)));
        assert_eq!(next(0), Some(Some(1)));
        assert_eq!(next(1), Some(Some(3)), "The step skips the row panel 2.");
        assert_eq!(
            next(3),
            Some(Some(0)),
            "The step skips the row panel 4 and the hidden panel 5."
        );
        let open = Snapshot {
            full_screen: Some(3),
            ..Snapshot::loading(dash.panels.len(), dash.time.clone())
        };
        assert_eq!(
            full_screen_key(Key::Tab, 3, &dash, &open),
            Some(Some(5)),
            "The panel 5 can fill the area while its row panel is expanded."
        );
    }

    #[test]
    fn back_tab_on_the_full_screen_shows_the_panel_before() {
        let dash = dashboard();
        let before =
            |full: usize| full_screen_key(Key::BackTab, full, &dash, &snapshot(Some(full)));
        assert_eq!(before(0), Some(Some(3)));
        assert_eq!(before(3), Some(Some(1)));
        assert_eq!(before(1), Some(Some(0)));
    }

    /// The program passes the selection, and the screen shows another panel
    /// when the program did not move the selection. The step starts at the
    /// panel on the screen.
    #[test]
    fn the_step_starts_at_the_panel_on_the_screen() {
        let dash = dashboard();
        assert_eq!(
            full_screen_key(Key::Tab, 0, &dash, &snapshot(Some(3))),
            Some(Some(0))
        );
    }

    /// The key must not reach the view on the full screen. The view would move
    /// the selection to a row panel that the screen does not show.
    #[test]
    fn tab_on_the_full_screen_of_the_only_panel_that_can_fill_the_area_keeps_that_panel() {
        let dash = Dashboard::from_toml(
            r#"
title = "one"
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 0, w = 24, h = 6 }
[[panel]]
title = "details"
kind = "row"
grid = { x = 0, y = 6, w = 24, h = 1 }
"#,
        )
        .expect("The dashboard must be correct.");
        let full = Snapshot {
            full_screen: Some(0),
            ..Snapshot::loading(2, dash.time.clone())
        };
        for key in [Key::Tab, Key::BackTab] {
            assert_eq!(
                full_screen_key(key, 0, &dash, &full),
                Some(Some(0)),
                "The key is {key:?}."
            );
        }
    }

    #[test]
    fn tab_in_the_dashboard_leaves_the_key_to_the_view() {
        let dash = dashboard();
        for key in [Key::Tab, Key::BackTab] {
            assert_eq!(
                full_screen_key(key, 0, &dash, &snapshot(None)),
                None,
                "The key is {key:?}."
            );
        }
    }

    #[test]
    fn another_key_asks_for_nothing_in_either_state() {
        let dash = dashboard();
        let keys = [
            Key::Left,
            Key::Right,
            Key::Enter,
            Key::Char(' '),
            Key::Char('r'),
            Key::Char('m'),
            Key::Char('-'),
            Key::Char('v'),
            Key::Char('Z'),
            Key::Other,
        ];
        for key in keys {
            for state in [None, Some(0)] {
                assert_eq!(
                    full_screen_key(key, 0, &dash, &snapshot(state)),
                    None,
                    "The key {key:?} must ask for nothing in the state {state:?}."
                );
            }
        }
    }
}
