//! Tests of the rule that a small chart draws the whole window across its
//! width, from the dashboard file to the screen.
//!
//! A small chart is the chart of a part of a grid panel, and the chart under
//! the number of a stat tile. Each one puts a point on the column of its
//! moment. The oldest moment of the window stands at the left edge, and the
//! newest moment stands at the right edge. ADR 0155 in `docs/contributor/adr`
//! records the rule.
//!
//! These tests drive the runtime and the view together, as ADR 0032 in
//! `docs/contributor/adr` asks. A data source answers for the window that the
//! runtime asks for, so the point limit and the window both come from the
//! runtime.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use thunderbox_core::{
    Dashboard, Field, FieldConfig, Frame, QueryRequest, RelativeTime, Result, TimeRange,
};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;
use common::settle;

/// The end of the window of each test. It lies on no whole second.
const END: i64 = 1_700_000_000_337;

/// The width of the window of each test: 2 minutes, as the built-in dashboard
/// states.
const WIDTH_MS: i64 = 120_000;

/// The size of the area of the panels: the terminal of the picture of the
/// fault, less the title bar and the status row.
const AREA: Size = Size::new(266, 43);

/// A dashboard of two panels. The second panel holds the parts of the panel
/// `core charts` of the built-in dashboard. The first panel stands beside it,
/// so the full screen changes the place of the second panel.
const CORE_CHARTS: &str = r#"
title = "cores"
[source.machine]
kind = "machine"

[[panel]]
title = "tile"
kind = "stat"
min = 0
max = 100
grid = { x = 0, y = 0, w = 24, h = 6 }
[[panel.target]]
source = "machine"
expr = "cpu"

[[panel]]
title = "core charts"
kind = "grid"
by = "core"
border = { columns = true }
grid = { x = 0, y = 6, w = 24, h = 6 }
[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.target]]
name = "heat"
source = "machine"
expr = "temperature.cores"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
gradient = true
flex = 3
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
[[panel.part]]
kind = "chart"
target = "heat"
min = 40.0
max = 100.0
gradient = true
flex = 1
min_width = 0
[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
"#;

/// The position of the stat panel in [`CORE_CHARTS`].
const TILE: usize = 0;

/// The position of the grid panel in [`CORE_CHARTS`].
const GRID: usize = 1;

/// How a data source of these tests spaces its points.
#[derive(Debug, Clone, Copy)]
enum Spacing {
    /// One point on each whole second, as the data source sysinfo holds one
    /// sample for each refresh of one second.
    EachSecond,
    /// As many points as the point limit, at an even distance across the
    /// window, as the data source testdata answers.
    Limit,
}

/// A data source that answers the queries `cpu`, `cpu.cores`, and
/// `temperature.cores` with made-up numbers.
///
/// Each answer of `cpu.cores` and `temperature.cores` holds one series for
/// each of 10 cores, with the label `core`. The points cover the last
/// `covered_ms` milliseconds of the window, and no point stands before that.
/// The load is 90 in the older half of the window and 30 in the newer half.
/// The temperature is 56 at each moment.
struct Machine {
    spacing: Spacing,
    covered_ms: i64,
}

impl Machine {
    /// Returns the moments of the points of one answer.
    fn times(&self, req: &QueryRequest) -> Vec<i64> {
        let from = req.from.max(req.to - self.covered_ms);
        match self.spacing {
            Spacing::EachSecond => {
                let first = (from + 999).div_euclid(1000) * 1000;
                (0..)
                    .map(|i| first + i * 1000)
                    .take_while(|t| *t <= req.to)
                    .collect()
            }
            Spacing::Limit => {
                let count = i64::from(req.max_data_points.max(2));
                (0..count)
                    .map(|i| from + (req.to - from) * i / (count - 1))
                    .collect()
            }
        }
    }
}

#[async_trait]
impl DataSource for Machine {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("machine", "Machine")
            .downsampling()
            .with_label_values()
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let times = self.times(&req);
        let middle = req.from + (req.to - req.from) / 2;
        let load: Vec<Option<f64>> = times
            .iter()
            .map(|t| Some(if *t < middle { 90.0 } else { 30.0 }))
            .collect();
        let mut fields = vec![Field::time("time", times.clone())];
        let (unit, cores) = match req.query.expr.as_str() {
            "cpu" => ("percent", None),
            "cpu.cores" => ("percent", Some(10)),
            _ => ("celsius", Some(10)),
        };
        let values = if unit == "celsius" {
            vec![Some(56.0); times.len()]
        } else {
            load
        };
        let config = FieldConfig {
            unit: Some(unit.into()),
            ..Default::default()
        };
        match cores {
            None => fields.push(Field::f64("cpu", values).with_config(config)),
            Some(count) => {
                for core in 0..count {
                    fields.push(
                        Field::f64("value", values.clone())
                            .with_label("core", core.to_string())
                            .with_config(config.clone()),
                    );
                }
            }
        }
        Ok(vec![Frame::named(req.query.expr, fields)])
    }
}

/// Runs [`CORE_CHARTS`] over a data source on [`AREA`], with one panel on the
/// full screen, and returns the screen.
async fn screen(machine: Machine, full: usize) -> Buffer {
    let dashboard = Dashboard::from_toml(CORE_CHARTS).expect("The dashboard must be correct.");
    let registry = Registry::new().with("machine", Arc::new(machine));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_time_range(TimeRange {
        from: RelativeTime::Absolute(END - WIDTH_MS),
        to: RelativeTime::Absolute(END),
    });
    runtime.set_full_screen(Some(full));
    runtime.set_panel_area(AREA);
    settle(&runtime).await;
    let area = Rect::new(0, 0, AREA.width, AREA.height);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    buf
}

/// Returns the text of one row of a buffer.
fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// States whether a symbol is a braille character that holds a dot.
fn is_dot(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .is_some_and(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
}

/// States whether a symbol is a braille character that holds a dot in its top
/// row. A load of 90 reaches that row in a chart of one row, and a load of 30
/// does not.
fn reaches_the_top(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
        .is_some_and(|c| (c as u32 - 0x2800) & 0x09 != 0)
}

/// The first column of the load chart of each cell on the full screen. The
/// border takes column 0, the label `C0` takes columns 1 and 2, and the gap
/// takes column 3.
const LOAD_LEFT: u16 = 4;

/// The width of the load chart on the full screen, in cells.
///
/// The inner width is 264 cells. The label takes 2 cells, the value of the
/// load 4, and the value of the temperature 5. The four gaps take 4 cells. The
/// two charts share the 249 cells that remain in the ratio 3 to 1.
const LOAD_WIDTH: u16 = 187;

/// Returns the columns of the load chart in the row of the first cell that
/// hold a dot.
fn load_dots(buf: &Buffer) -> Vec<u16> {
    (LOAD_LEFT..LOAD_LEFT + LOAD_WIDTH)
        .filter(|&x| is_dot(buf[(x, 1)].symbol()))
        .collect()
}

#[tokio::test]
async fn a_wide_grid_chart_on_the_full_screen_draws_the_whole_window_across_its_width() {
    let machine = Machine {
        spacing: Spacing::EachSecond,
        covered_ms: WIDTH_MS,
    };
    let buf = screen(machine, GRID).await;
    let first = row(&buf, 1);
    assert!(
        first.starts_with("│C0 "),
        "The label takes the 2 cells of its text and one gap. {first}"
    );
    // The column of the value of the load must hold no dot, so the chart
    // ends where the constant states.
    assert!(
        !is_dot(buf[(LOAD_LEFT + LOAD_WIDTH, 1)].symbol()),
        "The load chart ends at its width. {first}"
    );
    let dots = load_dots(&buf);
    // The data source holds one point each second for 120 seconds. The chart
    // holds 374 columns of dots, so one point stands each 3 columns. The line
    // joins two points, so each cell of the chart holds a dot. The chart moves
    // by whole cells, so its newest cell can hold only time after the newest
    // point (ADR 0158 in `docs/contributor/adr`).
    let older = dots
        .iter()
        .filter(|&&x| x < LOAD_LEFT + LOAD_WIDTH - 1)
        .count();
    assert_eq!(
        older,
        usize::from(LOAD_WIDTH - 1),
        "Each cell of the load chart before the newest cell must hold a dot. {first}"
    );
    assert_eq!(
        dots.first(),
        Some(&LOAD_LEFT),
        "The oldest moment stands at the left edge. {first}"
    );
}

#[tokio::test]
async fn a_wide_grid_chart_leaves_the_time_before_its_first_point_empty() {
    // The data covers the last 30 seconds of a window of 120 seconds. The
    // first 90 seconds hold no point, so three quarters of the chart stay
    // empty.
    let machine = Machine {
        spacing: Spacing::EachSecond,
        covered_ms: 30_000,
    };
    let buf = screen(machine, GRID).await;
    let dots = load_dots(&buf);
    let first = *dots.first().expect("The load chart must hold a dot.");
    let empty = first - LOAD_LEFT;
    // 187 cells times 90 of 120 seconds is 140.25 cells.
    assert!(
        (139..=142).contains(&empty),
        "{empty} cells before the first point. {}",
        row(&buf, 1)
    );
    // The newest cell can hold only time after the newest point, as the test
    // of the whole window states.
    let older = dots
        .iter()
        .filter(|&&x| x < LOAD_LEFT + LOAD_WIDTH - 1)
        .count();
    assert_eq!(
        older,
        usize::from(LOAD_LEFT + LOAD_WIDTH - 1 - first),
        "Each cell from the first point to the newest cell must hold a dot. {}",
        row(&buf, 1)
    );
}

#[tokio::test]
async fn a_wide_grid_chart_with_more_points_than_columns_draws_the_whole_window() {
    // The data source answers 532 points, as many as the point limit of a
    // panel of 266 cells. The chart holds 374 columns of dots. The load is 90
    // in the older half of the window, so the older half of the chart reaches
    // the top row.
    let machine = Machine {
        spacing: Spacing::Limit,
        covered_ms: WIDTH_MS,
    };
    let buf = screen(machine, GRID).await;
    let high = (LOAD_LEFT..LOAD_LEFT + LOAD_WIDTH)
        .filter(|&x| reaches_the_top(buf[(x, 1)].symbol()))
        .count();
    assert_eq!(
        load_dots(&buf).first(),
        Some(&LOAD_LEFT),
        "The oldest moment stands at the left edge. {}",
        row(&buf, 1)
    );
    // Half of 187 cells is 93.5 cells.
    assert!(
        (92..=95).contains(&high),
        "{high} cells reach the top row. {}",
        row(&buf, 1)
    );
}

/// Returns the columns of the row of the bars of the stat tile that hold a bar,
/// and the number of that row. The row of the bars is the last row of the
/// tile that holds a bar character.
fn tile_bars(buf: &Buffer) -> (u16, Vec<u16>) {
    let is_bar = |s: &str| s.chars().next().is_some_and(|c| ('▁'..='█').contains(&c));
    let y = (1..buf.area.height - 1)
        .rev()
        .find(|&y| (1..buf.area.width - 1).any(|x| is_bar(buf[(x, y)].symbol())))
        .expect("The tile must draw its chart.");
    let bars = (1..buf.area.width - 1)
        .filter(|&x| is_bar(buf[(x, y)].symbol()))
        .collect();
    (y, bars)
}

#[tokio::test]
async fn a_wide_stat_tile_draws_the_whole_window_across_its_width() {
    let machine = Machine {
        spacing: Spacing::EachSecond,
        covered_ms: WIDTH_MS,
    };
    let buf = screen(machine, TILE).await;
    let (y, bars) = tile_bars(&buf);
    // The tile is 264 cells wide, and it draws one bar in each cell. The data
    // source holds 121 points, one each second.
    assert!(
        bars.first().is_some_and(|x| *x <= 2),
        "The oldest moment stands at the left edge. {}",
        row(&buf, y)
    );
    assert!(
        bars.len() >= 262,
        "{} cells hold a bar. {}",
        bars.len(),
        row(&buf, y)
    );
}

#[tokio::test]
async fn a_wide_stat_tile_leaves_the_time_before_its_first_point_empty() {
    let machine = Machine {
        spacing: Spacing::EachSecond,
        covered_ms: 30_000,
    };
    let buf = screen(machine, TILE).await;
    let (y, bars) = tile_bars(&buf);
    let first = *bars.first().expect("The tile must draw a bar.");
    // 264 cells times 90 of 120 seconds is 198 cells. The tile starts at
    // column 1.
    assert!(
        (197..=201).contains(&first),
        "The first bar stands at column {first}. {}",
        row(&buf, y)
    );
}
