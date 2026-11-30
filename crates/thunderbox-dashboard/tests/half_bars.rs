//! Tests for the field `bar` of a bar gauge panel, from the TOML text to the
//! screen.
//!
//! The values `half`, `third`, and `line` draw a bar that is thinner than a row,
//! in the middle of the height of that row. ADR 0115 in `docs/contributor/adr` states the rule.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// Returns one frame that holds three series. The last values are 10, 50, and
/// 90.
fn frames() -> Vec<Frame> {
    let mut fields = vec![Field::time("time", vec![0, 1000])];
    for (name, value) in [("a", 10.0), ("b", 50.0), ("c", 90.0)] {
        fields.push(Field::f64(name, vec![Some(value), Some(value)]));
    }
    vec![Frame::named("load", fields)]
}

/// Draws a dashboard of one bar gauge panel that states these lines, with the
/// range 0 to 100. The function returns the buffer.
fn draw(lines: &str) -> Buffer {
    let text = format!(
        r#"
title = "bars"

[[panel]]
title = "load"
kind = "bargauge"
min = 0
max = 100
grid = {{ x = 0, y = 0, w = 24, h = 8 }}
{lines}
"#
    );
    let dashboard = Dashboard::from_toml(&text).expect("The test dashboard must be correct.");
    let mut snapshot = Snapshot::loading(1, TimeRange::default());
    snapshot.panels[0] = PanelState::Ready(Arc::new(frames()));
    let area = Rect::new(0, 0, 60, 12);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns every symbol that the buffer holds, as one text.
fn symbols(buf: &Buffer) -> String {
    buf.content().iter().map(|cell| cell.symbol()).collect()
}

/// The character that draws a whole cell of each thin form.
const FILLS: [(&str, char); 3] = [("half", '\u{1CD33}'), ("third", '\u{1FB0B}'), ("line", '━')];

/// The character that ends a bar of each thin form on one half of a cell.
const ENDS: [(&str, char); 3] = [("half", '\u{1FBE6}'), ("third", '\u{1FB03}'), ("line", '╸')];

#[test]
fn a_bar_gauge_panel_that_states_a_thin_form_draws_its_character_and_no_block() {
    for (form, fill) in FILLS {
        let all = symbols(&draw(&format!("bar = \"{form}\"")));
        assert!(all.contains(fill), "{form}: {all}");
        for block in "▏▎▍▌▋▊▉█░".chars() {
            assert!(
                !all.contains(block),
                "{form}: the panel drew {block}. {all}"
            );
        }
    }
}

#[test]
fn a_bar_gauge_panel_that_states_no_bar_and_one_that_states_full_draw_the_same_screen() {
    let none = draw("");
    assert_eq!(none, draw("bar = \"full\""));
    let all = symbols(&none);
    assert!(all.contains('█'), "{all}");
    for (form, fill) in FILLS {
        assert!(!all.contains(fill), "{form}: {all}");
    }
}

#[test]
fn a_bar_gauge_panel_that_states_a_thin_form_ends_a_bar_on_one_half_of_a_cell() {
    for (form, end) in ENDS {
        let all = symbols(&draw(&format!("bar = \"{form}\"")));
        assert!(all.contains(end), "{form}: {all}");
    }
}
