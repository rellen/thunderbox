//! Tests for a stacked chart, from the TOML text to the screen.
//!
//! A panel that states `stack_series = true` draws each series on top of the
//! sum of the series before it. These tests drive a whole
//! [`DashboardRuntime`] and draw the panel through [`DashboardView`]. ADR 0140
//! in `docs/contributor/adr` states the rules.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use thunderbox_core::{Dashboard, Field, Frame, QueryRequest, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};
use thunderbox_source_testdata::TestData;

mod common;

use common::settle;

/// A data source of the share of the processor. The query `user` returns 60
/// values of 30, and the query `system` returns 60 values of 21. The values
/// cover the whole window of the request.
struct Shares;

#[async_trait]
impl DataSource for Shares {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("shares", "Shares")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let value = match req.query.expr.as_str() {
            "user" => 30.0,
            "system" => 21.0,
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

/// Returns the text of a dashboard of one chart of two targets: `user`, then
/// `system`. The panel holds the stated lines.
fn dashboard(panel_lines: &str) -> String {
    format!(
        r#"
title = "cpu"
[source.cpu]
kind = "shares"

[[panel]]
title = "cpu"
kind = "timeseries"
min = 0
max = 100
{panel_lines}
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "cpu"
expr = "user"
[[panel.target]]
source = "cpu"
expr = "system"
"#
    )
}

/// Runs the dashboard, draws it on 60 by 12 cells, and returns the buffer.
async fn screen(toml: &str) -> Buffer {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("cpu", Arc::new(Shares));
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
async fn a_panel_that_states_stack_series_draws_the_second_series_on_top_of_the_first() {
    let buf = screen(&dashboard("stack_series = true")).await;
    // The panel holds 12 rows: the border, 8 rows of the plot, the axis, the
    // labels of time, and the border. The plot holds 32 rows of dots. The
    // first area ends at the row of dots 22 (30 percent), and the second area
    // at the row of dots 15 (51 percent). The plot row of the rows of dots 20
    // to 23 holds two rows of each band, and the tie goes to the second band.
    assert_eq!(
        column(&buf, 40),
        vec![
            None, None, None, None, SECOND, SECOND, SECOND, FIRST, FIRST, None, None, None
        ],
        "{}",
        text(&buf)
    );
}

#[tokio::test]
async fn a_panel_that_does_not_stack_draws_both_series_from_the_bottom() {
    for lines in ["", "stack_series = false"] {
        let buf = screen(&dashboard(lines)).await;
        let found = column(&buf, 40);
        // The second series (21) lies below the first series (30), and ADR
        // 0096 puts its fill in front at the bottom of the axis.
        assert_eq!(found[8], SECOND, "{lines:?}\n{}", text(&buf));
        assert_eq!(found[6], FIRST, "{lines:?}\n{}", text(&buf));
        assert_eq!(
            found[4],
            None,
            "No band reaches 51 percent.\n{}",
            text(&buf)
        );
    }
}

/// The fixed moment that the test of the example file draws. The values of
/// the data source testdata depend on the moment alone, so the screen is the
/// same in each run.
const MOMENT: i64 = 1_764_500_000_000;

/// Returns the screen of the file `dashboards/stacked.toml`, with a fixed
/// window of 2 minutes that ends at [`MOMENT`].
async fn example_screen(w: u16, h: u16) -> Buffer {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../dashboards/stacked.toml");
    let text = std::fs::read_to_string(path).expect("The test must read the file.");
    let text = text
        .replace(
            "from = \"now-2m\"",
            &format!("from = \"{}\"", MOMENT - 120_000),
        )
        .replace("to = \"now\"", &format!("to = \"{MOMENT}\""));
    let dashboard = Dashboard::from_toml(&text).expect("The example file must load.");
    let mut sources = Registry::new();
    for (name, declaration) in &dashboard.sources {
        let source = TestData::from_declaration(declaration).expect("Each source is testdata.");
        sources = sources.with(name, Arc::new(source));
    }
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    buf
}

#[tokio::test]
async fn the_example_file_draws_the_share_of_system_code_on_top_of_the_share_of_user_code() {
    let buf = example_screen(80, 24).await;
    // The panel `cpu` takes the left half. Its plot ends at the corner of its
    // two axes, which is the lowest corner of the left half. The box of the
    // legend holds a corner of the same symbol higher up.
    let (axis_x, axis_y) = (0..buf.area.height)
        .rev()
        .flat_map(|y| (0..buf.area.width / 2).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel cpu must draw its axes.");
    let mut both = 0;
    for x in axis_x + 1..buf.area.width / 2 - 1 {
        let cells: Vec<Color> = column(&buf, x)[..usize::from(axis_y)]
            .iter()
            .flatten()
            .copied()
            .collect();
        assert!(
            cells
                .iter()
                .all(|c| Some(*c) == FIRST || Some(*c) == SECOND),
            "The panel holds two colours alone.\n{}",
            text(&buf)
        );
        if cells.first().map(|c| Some(*c)) == Some(SECOND)
            && cells.last().map(|c| Some(*c)) == Some(FIRST)
        {
            both += 1;
        }
    }
    assert!(
        both > 10,
        "The system band stands on top of the user band in most columns. {both}\n{}",
        text(&buf)
    );
}
