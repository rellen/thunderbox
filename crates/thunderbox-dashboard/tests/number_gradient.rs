//! Tests for the gradient of a number, from the TOML text to the screen.
//!
//! A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` can
//! state the field `gradient`. The panel then colours each number by its
//! value. ADR 0108 in `docs/contributor/adr` states the rule.

use std::collections::BTreeSet;
use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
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

/// Draws a dashboard of one panel of this kind that states these lines, with
/// the range 0 to 100. The function returns each colour that the panel draws
/// inside its border.
fn colours(kind: &str, lines: &str) -> BTreeSet<String> {
    colours_with(kind, "min = 0\nmax = 100", lines)
}

/// Draws a dashboard of one panel of this kind that states the lines `range`
/// and then the lines `lines`. The function returns each colour that the panel
/// draws inside its border.
fn colours_with(kind: &str, range: &str, lines: &str) -> BTreeSet<String> {
    let text = format!(
        r#"
title = "gradient"

[[panel]]
title = "load"
kind = "{kind}"
{range}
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
    let mut found = BTreeSet::new();
    for y in 1..area.height - 1 {
        for x in 1..area.width - 1 {
            let cell = &buf[(x, y)];
            if cell.symbol() != " " {
                found.insert(format!("{:?}", cell.fg));
            }
        }
    }
    found
}

/// Returns `true` when the set holds each of these colours.
fn holds(found: &BTreeSet<String>, want: &[Color]) -> bool {
    want.iter().all(|c| found.contains(&format!("{c:?}")))
}

const DEFAULT: [Color; 3] = [Color::Green, Color::Yellow, Color::Red];

#[test]
fn each_panel_of_numbers_that_states_gradient_true_draws_green_yellow_and_red() {
    for kind in ["stat", "gauge", "bargauge", "table"] {
        let found = colours(kind, "gradient = true");
        assert!(holds(&found, &DEFAULT), "{kind}: {found:?}");
    }
}

/// A table panel reads `min` and `max` for the range of a gradient alone. The
/// program rejects both fields on a table panel with no gradient (ADR 0208 in
/// docs/contributor/adr). The table panel therefore states no range here.
#[test]
fn a_panel_of_numbers_that_states_no_gradient_draws_no_colour_of_the_gradient() {
    for kind in ["stat", "gauge", "bargauge", "table"] {
        let range = if kind == "table" {
            ""
        } else {
            "min = 0\nmax = 100"
        };
        for lines in ["", "gradient = false"] {
            let found = colours_with(kind, range, lines);
            // The theme gives the series the colours cyan, magenta, and green.
            // Yellow and red therefore come from a gradient alone.
            assert!(
                !holds(&found, &[Color::Yellow]) && !holds(&found, &[Color::Red]),
                "{kind} {lines:?}: {found:?}"
            );
        }
    }
}

#[test]
fn a_gradient_table_of_a_panel_of_numbers_draws_the_colours_and_the_levels_that_it_states() {
    for kind in ["stat", "gauge", "bargauge", "table"] {
        let found = colours(
            kind,
            "[panel.gradient]\ncolors = [\"blue\", \"#ff8800\"]\nlevels = [70]",
        );
        // The values 10 and 50 are below the level 70, and the value 90 is
        // above it.
        assert!(
            holds(&found, &[Color::Blue, Color::Rgb(255, 136, 0)]),
            "{kind}: {found:?}"
        );
        assert!(!holds(&found, &[Color::Yellow]), "{kind}: {found:?}");
    }
}

#[test]
fn a_blend_of_a_panel_of_numbers_draws_24_bit_colours() {
    for kind in ["stat", "gauge", "bargauge", "table"] {
        let found = colours(kind, "[panel.gradient]\nblend = true");
        let mixed = found.iter().filter(|c| c.starts_with("Rgb")).count();
        assert!(mixed >= 3, "{kind}: {found:?}");
    }
}

#[test]
fn a_top_panel_that_states_gradient_true_colours_the_column_that_gives_the_order() {
    let found = colours("top", "gradient = true\nsort = \"c\"");
    // The column `c` holds 90 in each row, so it is red. The columns `a` and
    // `b` keep the colour of the text.
    assert!(holds(&found, &[Color::Red]), "{found:?}");
    assert!(
        !holds(&found, &[Color::Yellow]) && !holds(&found, &[Color::Green]),
        "{found:?}"
    );
}
