//! Tests for the field `max_percentile`, from the TOML text to the screen.
//!
//! The field sets the top of the axis of values of a chart to a percentile of
//! the values in the window. These tests drive a whole [`DashboardRuntime`],
//! and they draw the dashboard through `DashboardView`. ADR 0157 in
//! `docs/contributor/adr` states the rules. The view keeps the top of each
//! chart, so the first frame takes 1.2 times the percentile (ADR 0167).

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, QueryRequest, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};
use thunderbox_widgets::Theme;

mod common;

use common::settle;

/// A data source of a share in percent. Each query returns 60 values that
/// cover the whole window of the request. The values run from 5 to 8, and
/// the value at index 30 is a spike of 100. The percentile 90 of the values
/// is 8.
struct Spiky;

#[async_trait]
impl DataSource for Spiky {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("spiky", "Spiky")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let values = (0..60)
            .map(|i| {
                Some(if i == 30 {
                    100.0
                } else {
                    5.0 + f64::from(i % 4)
                })
            })
            .collect();
        Ok(vec![Frame::new(vec![
            Field::time(
                "time",
                (0..60)
                    .map(|i| req.from + (req.to - req.from) * i / 59)
                    .collect(),
            ),
            Field::f64(req.query.expr.clone(), values).with_config(FieldConfig {
                unit: Some("percent".into()),
                ..FieldConfig::default()
            }),
        ])])
    }
}

/// Returns the text of a dashboard of one time series panel. The text
/// `lines` holds more fields of the panel.
fn chart(lines: &str) -> String {
    format!(
        r#"
title = "load"
[source.s]
kind = "spiky"

[[panel]]
title = "load"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
{lines}
[[panel.target]]
source = "s"
expr = "load"
"#
    )
}

/// Returns the text of a dashboard of one strip panel with one chart. The
/// text `lines` holds more fields of the chart.
fn strip(lines: &str) -> String {
    format!(
        r#"
title = "load"
[source.s]
kind = "spiky"

[[panel]]
title = "load"
kind = "strip"
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
name = "load"
source = "s"
expr = "load"
[[panel.chart]]
title = "load"
targets = ["load"]
{lines}
"#
    )
}

/// Runs the dashboard, draws it on 60 by 12 cells, and returns the buffer.
async fn screen(toml: &str) -> Buffer {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("s", Arc::new(Spiky));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, 60, 12);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    buf
}

/// Returns the text of each row of the screen.
fn rows(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Returns the count of the cells that hold the colour of the mark of a
/// clipped column.
fn marks(buf: &Buffer) -> usize {
    let colour = Theme::default().clipped;
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .filter(|&at| buf[at].fg == colour)
        .count()
}

#[tokio::test]
async fn a_time_series_panel_of_the_file_takes_the_top_of_its_percentile() {
    let buf = screen(&chart("max_percentile = 90")).await;
    let text = rows(&buf);
    assert!(
        text.iter().any(|row| row.contains("10%│")),
        "The top of the axis is 1.2 times 8, rounded up to the whole percent 10.\n{}",
        text.join("\n")
    );
    assert_eq!(
        marks(&buf),
        1,
        "The spike passes the top.\n{}",
        text.join("\n")
    );
    let buf = screen(&chart("")).await;
    let text = rows(&buf);
    assert!(
        text.iter().any(|row| row.contains("100%│")),
        "A panel with no field reaches the spike.\n{}",
        text.join("\n")
    );
    assert_eq!(marks(&buf), 0, "{}", text.join("\n"));
}

#[tokio::test]
async fn a_chart_of_a_strip_panel_of_the_file_takes_the_top_of_its_percentile() {
    let buf = screen(&strip("max_percentile = 90")).await;
    let text = rows(&buf);
    assert!(
        text.iter().any(|row| row.contains("10%│")),
        "{}",
        text.join("\n")
    );
    assert_eq!(marks(&buf), 1, "{}", text.join("\n"));
    let buf = screen(&strip("")).await;
    let text = rows(&buf);
    assert!(
        text.iter().any(|row| row.contains("100%│")),
        "{}",
        text.join("\n")
    );
}
