//! Tests for the colour of the unit of a number, from the TOML text to the
//! screen.
//!
//! A panel colours the digits of a number by a gradient. The unit takes the
//! style of plain text, unless the panel or the part states `unit_color`. These
//! tests show that [`DashboardView`] passes the field from the file to the
//! panel. ADR 0129 in `docs/contributor/adr` records the rule.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use thunderbox_core::{Dashboard, Field, Frame, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};
use thunderbox_widgets::Theme;

/// Draws a dashboard of one panel with these frames, and returns the buffer.
fn draw(text: &str, frames: Vec<Frame>) -> Buffer {
    let dashboard = Dashboard::from_toml(text).expect("The test dashboard must be correct.");
    let mut snapshot = Snapshot::loading(1, TimeRange::default());
    snapshot.panels[0] = PanelState::Ready(Arc::new(frames));
    let area = Rect::new(0, 0, 60, 6);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns the foreground colour of each cell of the first run of `text`.
fn colours_of(buf: &Buffer, text: &str) -> Vec<Color> {
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let count = u16::try_from(wanted.len()).unwrap();
    for y in 0..buf.area.height {
        for x in 0..buf.area.width - count {
            if (0..count).all(|k| buf[(x + k, y)].symbol() == wanted[usize::from(k)]) {
                return (0..count).map(|k| buf[(x + k, y)].fg).collect();
            }
        }
    }
    panic!("The buffer holds no run of {text:?}.");
}

/// Returns the dashboard of one table panel that states these lines.
fn table(lines: &str) -> String {
    format!(
        r#"
title = "unit"

[[panel]]
title = "temperature"
kind = "table"
unit = "celsius"
min = 0
max = 100
gradient = true
{lines}
grid = {{ x = 0, y = 0, w = 24, h = 6 }}
"#
    )
}

/// Returns one frame that holds the number 53.
fn frames() -> Vec<Frame> {
    vec![Frame::named(
        "machine",
        vec![
            Field::time("time", vec![0, 1000]),
            Field::f64("temp", vec![Some(53.0), Some(53.0)]),
        ],
    )]
}

#[test]
fn a_panel_that_states_no_unit_color_draws_the_unit_in_plain_text() {
    let theme = Theme::default();
    for lines in ["", "unit_color = false"] {
        let colours = colours_of(&draw(&table(lines), frames()), "53°C");
        assert_eq!(&colours[..2], &[Color::Yellow, Color::Yellow], "{lines:?}");
        assert_eq!(
            [Some(colours[2]), Some(colours[3])],
            [theme.text.fg, theme.text.fg],
            "The unit takes the style of plain text. {lines:?}"
        );
    }
}

#[test]
fn a_panel_that_states_unit_color_true_draws_the_unit_in_the_colour_of_the_number() {
    let colours = colours_of(&draw(&table("unit_color = true"), frames()), "53°C");
    assert_eq!(colours, vec![Color::Yellow; 4]);
}

/// Returns the dashboard of one grid panel whose value part states these lines.
fn grid(lines: &str) -> String {
    format!(
        r#"
title = "unit"

[[panel]]
title = "cores"
kind = "grid"
by = "core"
grid = {{ x = 0, y = 0, w = 24, h = 6 }}

[[panel.target]]
name = "heat"
source = "machine"
expr = "temperature.cores"

[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
min = 0
max = 100
gradient = true
{lines}
"#
    )
}

/// Returns the frame of the target `heat`, with the series of core 0.
fn heat() -> Vec<Frame> {
    let mut frame = Frame::new(vec![
        Field::time("time", vec![0, 1000]),
        Field::f64("cpu", vec![Some(53.0), Some(53.0)]).with_label("core", "0"),
    ]);
    frame.target = Some("heat".into());
    vec![frame]
}

#[test]
fn a_part_that_states_no_unit_color_draws_the_unit_in_plain_text() {
    let theme = Theme::default();
    for lines in ["", "unit_color = false"] {
        let colours = colours_of(&draw(&grid(lines), heat()), "53°C");
        assert_eq!(&colours[..2], &[Color::Yellow, Color::Yellow], "{lines:?}");
        assert_eq!(
            [Some(colours[2]), Some(colours[3])],
            [theme.text.fg, theme.text.fg],
            "The unit takes the style of plain text. {lines:?}"
        );
    }
}

#[test]
fn a_part_that_states_unit_color_true_draws_the_unit_in_the_colour_of_the_number() {
    let colours = colours_of(&draw(&grid("unit_color = true"), heat()), "53°C");
    assert_eq!(colours, vec![Color::Yellow; 4]);
}
