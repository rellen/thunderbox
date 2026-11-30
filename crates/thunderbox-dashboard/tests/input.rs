//! Tests for the input unit of a target, from the TOML text to the screen.
//!
//! The runtime multiplies each number of an answer so that it holds bytes, and
//! the panel then chooses the letter. These tests drive a whole
//! [`DashboardRuntime`] and draw the panel. They cover every step from the TOML
//! text to the text that a person reads.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, QueryRequest, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

use common::settle;

/// A data source of a tool that reports one number.
///
/// The data source states no unit, as a tool of this kind does not state one.
/// The field holds the number that the tool reports.
struct Tool(f64);

#[async_trait]
impl DataSource for Tool {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("tool", "Tool")
    }

    async fn query(&self, _req: QueryRequest) -> Result<Vec<Frame>> {
        Ok(vec![Frame::named(
            "memory",
            vec![
                Field::time("time", vec![0, 1000]),
                Field::f64("used", vec![Some(self.0), Some(self.0)]),
            ],
        )])
    }
}

/// Returns the text of a dashboard whose one bar gauge panel states these lines.
fn dashboard(panel_lines: &str, target_lines: &str) -> String {
    format!(
        r#"
title = "memory"
[source.tool]
kind = "tool"

[[panel]]
title = "memory"
kind = "bargauge"
grid = {{ x = 0, y = 0, w = 24, h = 6 }}
{panel_lines}
[[panel.target]]
source = "tool"
expr = "used"
{target_lines}
"#
    )
}

/// Runs the dashboard with a tool that reports 1536, and returns the screen.
async fn screen(toml: &str) -> String {
    screen_of(toml, 1536.0).await
}

/// Runs the dashboard, draws it, and returns the text of the screen. The tool
/// reports the number `reported`.
async fn screen_of(toml: &str, reported: f64) -> String {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("tool", Arc::new(Tool(reported)));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, 60, 8);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn a_panel_writes_the_number_of_a_tool_that_reports_kib_on_the_iec_scale() {
    let drawn = screen(&dashboard("", "input = \"KiB\"")).await;
    assert!(
        drawn.contains("1.5MiB"),
        "1536 KiB must read 1.5MiB. {drawn}"
    );
}

#[tokio::test]
async fn a_panel_writes_the_number_of_a_tool_that_reports_mibit_in_bytes() {
    let drawn = screen(&dashboard("", "input = \"Mibit\"")).await;
    assert!(
        drawn.contains("192MiB"),
        "1536 Mibit is 201326592 bytes, and the IEC scale writes 192MiB. {drawn}"
    );
    assert!(
        !drawn.contains("bit"),
        "A panel that states no bits field writes no bits. {drawn}"
    );
}

#[tokio::test]
async fn the_panel_chooses_the_scale_and_the_short_form_of_the_converted_number() {
    let drawn = screen(&dashboard("short = true", "input = \"KiB\"")).await;
    assert!(
        drawn.contains("1.5Mi") && !drawn.contains("1.5MiB"),
        "The short form must leave out the letter B. {drawn}"
    );
    let drawn = screen(&dashboard("scale = \"si\"", "input = \"KiB\"")).await;
    assert!(
        drawn.contains("1.6MB"),
        "1536 KiB is 1572864 bytes, and the SI scale writes 1.6MB. {drawn}"
    );
}

#[tokio::test]
async fn a_target_that_states_no_input_unit_leaves_the_number_as_it_was() {
    let drawn = screen(&dashboard("", "")).await;
    assert!(
        drawn.contains("1.5K") && !drawn.contains("MiB"),
        "A number with no unit keeps the SI scale and takes no conversion. {drawn}"
    );
}

#[tokio::test]
async fn a_target_that_states_a_rate_gives_the_panel_a_rate() {
    let drawn = screen(&dashboard("", "input = \"KiB/s\"")).await;
    assert!(drawn.contains("1.5MiB/s"), "{drawn}");
}

#[tokio::test]
async fn a_panel_in_bits_writes_the_number_that_a_tool_reports_in_mbit_per_second() {
    // The panel states no unit. The runtime sets the unit `bytes/s` on the column.
    let lines = "bits = true\nscale = \"si\"";
    let drawn = screen_of(&dashboard(lines, "input = \"Mbit/s\""), 100.0).await;
    assert!(
        drawn.contains("100Mbit/s"),
        "100 Mbit/s must read 100Mbit/s on the SI scale. {drawn}"
    );
    let drawn = screen_of(
        &dashboard("unit = \"bytes/s\"\nbits = true", "input = \"Mbit/s\""),
        100.0,
    )
    .await;
    assert!(
        drawn.contains("95.4Mibit/s"),
        "100 Mbit/s must read 95.4Mibit/s on the IEC scale. {drawn}"
    );
    let drawn = screen_of(
        &dashboard("unit = \"bytes/s\"", "input = \"Mbit/s\""),
        100.0,
    )
    .await;
    assert!(
        drawn.contains("11.9MiB/s") && !drawn.contains("bit"),
        "A panel that states no bits field writes bytes. {drawn}"
    );
}
