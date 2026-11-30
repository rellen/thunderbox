//! Tests for the gradient of a chart, from the TOML text to the screen.
//!
//! A panel of the kind `timeseries` can state the field `gradient`. The chart
//! then colours each data cell by the height of that cell. ADR 0102 in
//! `docs/contributor/adr` states the rule.

use std::collections::BTreeSet;
use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use thunderbox_core::{Dashboard, Field, Frame, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// Returns frames that hold one column for each list of values.
fn frames(columns: &[Vec<f64>]) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..columns[0].len() as i64).map(|i| i * 1000).collect();
    let mut fields = vec![Field::time("time", stamps)];
    for (index, values) in columns.iter().enumerate() {
        let values = values.iter().copied().map(Some).collect();
        fields.push(Field::f64(format!("v{index}"), values));
    }
    vec![Frame::named("s", fields)]
}

/// Returns 60 values that rise from 0 to 100.
fn rise() -> Vec<f64> {
    (0..60).map(|i| f64::from(i) * 100.0 / 59.0).collect()
}

/// Draws a dashboard of one chart that states these lines. The function
/// returns the colour of each cell that holds a point of the chart. The axis
/// of the chart runs from 0 to 100.
fn colours(lines: &str, columns: &[Vec<f64>]) -> BTreeSet<String> {
    let text = format!(
        r#"
title = "gradient"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = {{ x = 0, y = 0, w = 24, h = 8 }}
{lines}
"#
    );
    let dashboard = Dashboard::from_toml(&text).expect("The test dashboard must be correct.");
    let mut snapshot = Snapshot::loading(1, TimeRange::default());
    snapshot.panels[0] = PanelState::Ready(Arc::new(frames(columns)));
    let area = Rect::new(0, 0, 60, 16);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    let mut found = BTreeSet::new();
    for y in 0..area.height {
        for x in 0..area.width {
            let cell = &buf[(x, y)];
            // A braille character holds the points of a chart.
            let braille = cell
                .symbol()
                .chars()
                .all(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
            if braille && !cell.symbol().is_empty() {
                found.insert(format!("{:?}", cell.fg));
            }
        }
    }
    found
}

/// Returns a set of the names of these colours.
fn set(want: &[Color]) -> BTreeSet<String> {
    want.iter().map(|c| format!("{c:?}")).collect()
}

#[test]
fn a_panel_that_states_gradient_true_draws_green_yellow_and_red() {
    assert_eq!(
        colours("gradient = true", &[rise()]),
        set(&[Color::Green, Color::Yellow, Color::Red])
    );
}

#[test]
fn a_panel_that_states_no_gradient_draws_the_colour_of_the_series() {
    for lines in ["", "gradient = false"] {
        assert_eq!(colours(lines, &[rise()]), set(&[Color::Cyan]), "{lines:?}");
    }
}

#[test]
fn a_gradient_table_draws_the_colours_that_it_states() {
    assert_eq!(
        colours(
            "[panel.gradient]\ncolors = [\"blue\", \"#ff8800\"]\nlevels = [50]",
            &[rise()]
        ),
        set(&[Color::Blue, Color::Rgb(255, 136, 0)])
    );
}

#[test]
fn a_blend_draws_more_colours_than_the_gradient_states() {
    let found = colours("[panel.gradient]\nblend = true", &[rise()]);
    assert!(
        found.len() > 3,
        "A blend draws a mix between two colours. {found:?}"
    );
    assert!(
        found.iter().all(|c| c.starts_with("Rgb")),
        "A blend draws 24-bit colours alone. {found:?}"
    );
}

#[test]
fn a_chart_of_two_series_keeps_the_colour_of_each_series() {
    let low: Vec<f64> = rise().iter().map(|v| v / 2.0).collect();
    assert_eq!(
        colours("gradient = true", &[rise(), low]),
        set(&[Color::Cyan, Color::Magenta])
    );
}
