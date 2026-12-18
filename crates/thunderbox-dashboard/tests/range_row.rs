//! Tests for the field `range_row` of a gauge panel, from the TOML text to the
//! screen.
//!
//! A gauge that states `range_row = false` draws no range row, and the bar
//! takes the row that the range row held. A gauge that states no field draws
//! the screen of today. ADR 0199 in `docs/contributor/adr` states the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// The character of a cell of the filled part of a bar.
const FULL: &str = "█";

/// Returns one frame that holds one series for each name. The last value of
/// each series is the value beside its name.
fn frames(series: &[(&str, f64)]) -> Vec<Frame> {
    let mut fields = vec![Field::time("time", vec![0, 1000])];
    for (name, value) in series {
        fields.push(Field::f64(*name, vec![Some(*value), Some(*value)]));
    }
    vec![Frame::named("mem", fields)]
}

/// Draws a dashboard of one gauge panel that states these lines, with the
/// range 0 to 100, in an area of `width` by `height` cells.
fn draw(lines: &str, series: &[(&str, f64)], width: u16, height: u16) -> Buffer {
    draw_on(lines, series, width, height, None)
}

/// Draws the dashboard of [`draw`]. The argument `full_screen` is the value of
/// the field of the same name of the snapshot.
fn draw_on(
    lines: &str,
    series: &[(&str, f64)],
    width: u16,
    height: u16,
    full_screen: Option<usize>,
) -> Buffer {
    let text = format!(
        r#"
title = "gauges"

[[panel]]
title = "mem"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = {{ x = 0, y = 0, w = 24, h = 4 }}
{lines}
"#
    );
    let dashboard = Dashboard::from_toml(&text).expect("The test dashboard must be correct.");
    let mut snapshot = Snapshot::loading(1, TimeRange::default());
    snapshot.panels[0] = PanelState::Ready(Arc::new(frames(series)));
    snapshot.full_screen = full_screen;
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns the symbols of one row of the buffer, as one text.
fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, y)].symbol().to_string())
        .collect()
}

/// Returns each row of the buffer, for the message of an assert.
fn screen(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| row(buf, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The one series of the tests of one meter.
const ONE: [(&str, f64); 1] = [("mem", 42.0)];

#[test]
fn a_gauge_that_states_range_row_false_gives_the_range_row_to_the_bar() {
    // The area holds 2 rows inside the border. The range row of today takes
    // the second of them.
    let buf = draw("range_row = false", &ONE, 30, 4);
    let all = screen(&buf);
    for y in 1..=2 {
        let line = row(&buf, y);
        assert!(
            line.starts_with(&format!("│{FULL}")),
            "Row {y} must hold the bar. {all}"
        );
        assert!(
            !(line.contains("0%") && line.contains("100%")),
            "No row may hold the two ends of the range. {all}"
        );
    }
    assert!(
        row(&buf, 2).contains("42%"),
        "The bar keeps its number. {all}"
    );
}

#[test]
fn a_gauge_that_states_no_range_row_draws_the_range_row_below_the_bar() {
    let buf = draw("", &ONE, 30, 4);
    let all = screen(&buf);
    assert!(
        row(&buf, 1).starts_with(&format!("│{FULL}")) && row(&buf, 1).contains("42%"),
        "The first row inside the border must hold the bar. {all}"
    );
    assert_eq!(
        row(&buf, 2),
        "│0%                      100%│",
        "The range row must stand below the bar. {all}"
    );
    assert_eq!(
        buf,
        draw("range_row = true", &ONE, 30, 4),
        "The value true must draw the screen of a gauge that states no field."
    );
}

#[test]
fn the_full_screen_draws_a_gauge_that_states_range_row_false_with_no_range_row() {
    let without = draw_on("range_row = false", &ONE, 30, 4, Some(0));
    let all = screen(&without);
    assert!(
        row(&without, 2).starts_with(&format!("│{FULL}")),
        "The bar must take the range row on the full screen. {all}"
    );
    let with = draw_on("", &ONE, 30, 4, Some(0));
    assert_eq!(
        row(&with, 2),
        "│0%                      100%│",
        "A gauge that states no field keeps its range row on the full screen. {}",
        screen(&with)
    );
}

#[test]
fn a_gauge_that_hides_the_range_row_keeps_the_name_of_each_meter() {
    // Two meters stand side by side, and each holds 6 rows: the name, the bar,
    // and the range row of today.
    let series = [("used", 42.0), ("cache", 70.0)];
    let with = draw("", &series, 30, 8);
    let without = draw("range_row = false", &series, 30, 8);
    let all = screen(&without);
    assert_eq!(
        row(&without, 1),
        row(&with, 1),
        "The row of the names must not change. {all}"
    );
    assert!(row(&without, 1).contains("used"), "{all}");
    assert!(row(&without, 1).contains("cache"), "{all}");
    assert!(
        row(&with, 6).contains("100%"),
        "A gauge that states no field draws the range row in the last row. {}",
        screen(&with)
    );
    assert!(
        row(&without, 6).contains(FULL),
        "The bar must take the last row. {all}"
    );
    assert!(!row(&without, 6).contains("100%"), "{all}");
}
