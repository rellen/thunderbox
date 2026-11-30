//! Tests for a diverging chart, from the TOML text to the screen.
//!
//! A diverging chart holds a zero line in the middle of its plot. A target
//! that states `below = true` draws its series below that line, and each other
//! target draws its series above it. These tests drive a whole
//! [`DashboardRuntime`] and draw the panel. ADR 0111 in `docs/contributor/adr`
//! states the rules.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use thunderbox_core::{Dashboard, Field, Frame, QueryRequest, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

use common::settle;

/// A data source of a network. The query `rx` returns 60 values of 800, and
/// the query `tx` returns 60 values of 200. The values cover the whole window
/// of the request. The query `none` returns no series.
struct Network;

#[async_trait]
impl DataSource for Network {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("network", "Network")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let value = match req.query.expr.as_str() {
            "rx" => 800.0,
            "tx" => 200.0,
            _ => return Ok(Vec::new()),
        };
        Ok(vec![Frame::new(vec![
            Field::time(
                "time",
                (0..60)
                    .map(|i| req.from + (req.to - req.from) * i / 59)
                    .collect(),
            ),
            Field::f64(req.query.expr.clone(), vec![Some(value); 60]),
        ])])
    }
}

/// Returns the text of a dashboard of one chart. The first target reads the
/// query `rx`. The second target reads the query `second`, and it holds the
/// stated lines.
fn dashboard(second: &str, target_lines: &str) -> String {
    format!(
        r#"
title = "network"
[source.net]
kind = "network"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
max = 1000
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "net"
expr = "rx"
[[panel.target]]
source = "net"
expr = "{second}"
{target_lines}
"#
    )
}

/// Runs the dashboard, draws it on 60 by 12 cells, and returns the buffer.
async fn screen(toml: &str) -> Buffer {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("net", Arc::new(Network));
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

/// Returns the text of the screen.
fn text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the colour of the braille cell in each row of one column, or
/// `None` for a row that holds no point there.
fn column(buf: &Buffer, x: u16) -> Vec<Option<Color>> {
    (0..buf.area.height)
        .map(|y| {
            let cell = &buf[(x, y)];
            let braille = cell
                .symbol()
                .chars()
                .all(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
            (braille && !cell.symbol().is_empty()).then_some(cell.fg)
        })
        .collect()
}

/// The colour of the first series and of the second series of the default
/// theme.
const FIRST: Option<Color> = Some(Color::Cyan);
const SECOND: Option<Color> = Some(Color::Magenta);

#[tokio::test]
async fn a_target_that_states_below_draws_its_series_below_the_zero_line() {
    let buf = screen(&dashboard("tx", "below = true")).await;
    // The panel holds 12 rows: the border, 8 rows of the plot, the axis, the
    // labels of time, and the border. Each side holds 4 rows. The download
    // holds 800 of 1000, so it fills the 4 rows above the line. The upload
    // holds 200 of 1000, so it fills the first row below the line.
    assert_eq!(
        column(&buf, 40),
        vec![
            None, FIRST, FIRST, FIRST, FIRST, SECOND, None, None, None, None, None, None
        ],
        "{}",
        text(&buf)
    );
}

#[tokio::test]
async fn the_labels_of_the_chart_read_the_end_of_each_side_with_no_minus_sign() {
    let buf = screen(&dashboard("tx", "below = true")).await;
    let screen = text(&buf);
    let rows: Vec<&str> = screen.lines().collect();
    // The field max states 1000 bytes for each second. The format writes
    // that number as 1KiB/s.
    assert!(rows[1].contains("1KiB/s"), "{screen}");
    assert!(rows[4].contains("0B/s"), "{screen}");
    assert!(rows[8].contains("1KiB/s"), "{screen}");
    assert!(
        rows[1..9].iter().all(|row| !row.contains('-')),
        "No row of the plot holds a minus sign.\n{screen}"
    );
}

#[tokio::test]
async fn a_panel_with_no_target_below_the_line_draws_both_series_from_the_bottom() {
    for lines in ["", "below = false"] {
        let buf = screen(&dashboard("tx", lines)).await;
        let found = column(&buf, 40);
        assert_eq!(
            found[8],
            SECOND,
            "The upload starts at the bottom of the axis. {lines:?}\n{}",
            text(&buf)
        );
        assert_eq!(found[3], FIRST, "{lines:?}\n{}", text(&buf));
    }
}

#[tokio::test]
async fn the_zero_line_stays_in_the_middle_while_the_target_below_it_holds_no_series() {
    let buf = screen(&dashboard("none", "below = true")).await;
    assert_eq!(
        column(&buf, 40),
        vec![
            None, FIRST, FIRST, FIRST, FIRST, None, None, None, None, None, None, None
        ],
        "The download keeps the 4 rows above the line.\n{}",
        text(&buf)
    );
}
