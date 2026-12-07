//! Tests of the rule that a cell of a small chart keeps its colour while the
//! window moves, from the dashboard file to the screen.
//!
//! A small chart of a grid part colours each cell by the largest value of the
//! points in that cell (ADR 0117 in `docs/contributor/adr`). A braille cell
//! holds two columns of dots. The chart moves by whole cells, so a cell holds
//! the same points in each frame. ADR 0158 in the same folder records the
//! rule.
//!
//! These tests drive the runtime and the view together, as ADR 0032 in
//! `docs/contributor/adr` asks. The window moves by one second for each frame,
//! as a refresh of one second moves it.

use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

use async_trait::async_trait;
use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use ratatui::style::Color;
use thunderbox_core::{
    Dashboard, Field, FieldConfig, Frame, QueryRequest, RelativeTime, Result, TimeRange,
};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;
use common::settle;

/// The end of the window of the first frame. It lies on no whole second.
const END: i64 = 1_700_000_000_337;

/// The width of the window: 2 minutes, as the built-in dashboard states.
const WIDTH_MS: i64 = 120_000;

/// The count of the frames of each test. The frames stand one second apart.
const FRAMES: i64 = 12;

/// The size of the area of the panels: the terminal of the picture of the
/// fault, less the title bar and the status row.
const AREA: Size = Size::new(266, 43);

/// A dashboard of two panels. The second panel holds the parts of the panel
/// `core charts` of the built-in dashboard, in a narrow column of the
/// dashboard. The stat panel draws bars, and no braille character.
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
grid = { x = 0, y = 6, w = 5, h = 6 }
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

/// The position of the grid panel in [`CORE_CHARTS`].
const GRID: usize = 1;

/// Returns the load of second `k` of core `core`.
///
/// The values run from 5 to 95, so two points that follow each other often
/// fall in different thirds of the gradient.
fn load(k: i64, core: i64) -> f64 {
    let k = k as f64 + 7.0 * core as f64;
    50.0 + 30.0 * (k * 0.31).sin() + 15.0 * (k * 1.7).sin()
}

/// A data source that answers the queries `cpu`, `cpu.cores`, and
/// `temperature.cores` with made-up numbers.
///
/// Each answer holds one point on each whole second of the range of the
/// request. Each answer of `cpu.cores` and `temperature.cores` holds one
/// series for each of 10 cores, with the label `core`. The value of a point
/// depends on its moment alone, so two answers hold the same value for the
/// same moment.
struct Machine;

#[async_trait]
impl DataSource for Machine {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("machine", "Machine")
            .downsampling()
            .with_label_values()
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let first = (req.from + 999).div_euclid(1000);
        let seconds: Vec<i64> = (first..=req.to.div_euclid(1000)).collect();
        let times = seconds.iter().map(|k| k * 1000).collect();
        let mut fields = vec![Field::time("time", times)];
        let (unit, cores) = match req.query.expr.as_str() {
            "cpu" => ("percent", None),
            "cpu.cores" => ("percent", Some(10)),
            _ => ("celsius", Some(10)),
        };
        let config = FieldConfig {
            unit: Some(unit.into()),
            ..Default::default()
        };
        let values = |core: i64| -> Vec<Option<f64>> {
            seconds
                .iter()
                .map(|k| {
                    let value = load(*k, core);
                    Some(if unit == "celsius" {
                        40.0 + 0.6 * value
                    } else {
                        value
                    })
                })
                .collect()
        };
        match cores {
            None => fields.push(Field::f64("cpu", values(0)).with_config(config)),
            Some(count) => {
                for core in 0..count {
                    fields.push(
                        Field::f64("value", values(core))
                            .with_label("core", core.to_string())
                            .with_config(config.clone()),
                    );
                }
            }
        }
        Ok(vec![Frame::named(req.query.expr, fields)])
    }
}

/// Draws [`CORE_CHARTS`] for each of [`FRAMES`] windows one second apart, and
/// returns each screen. The argument `full` names the panel on the full
/// screen.
async fn screens(full: Option<usize>) -> Vec<Buffer> {
    let dashboard = Dashboard::from_toml(CORE_CHARTS).expect("The dashboard must be correct.");
    let registry = Registry::new().with("machine", Arc::new(Machine));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_full_screen(full);
    runtime.set_panel_area(AREA);
    let area = Rect::new(0, 0, AREA.width, AREA.height);
    let mut out = Vec::new();
    for frame in 0..FRAMES {
        let to = END + 1000 * frame;
        runtime.set_time_range(TimeRange {
            from: RelativeTime::Absolute(to - WIDTH_MS),
            to: RelativeTime::Absolute(to),
        });
        settle(&runtime).await;
        let mut buf = Buffer::empty(area);
        DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
        out.push(buf);
    }
    out
}

/// Returns the bits of the dots of a braille character, or 0 for each other
/// symbol.
fn braille_bits(symbol: &str) -> u32 {
    symbol
        .chars()
        .next()
        .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
        .map_or(0, |c| c as u32 - 0x2800)
}

/// Returns each chart of a screen: the row, and the columns of a run of
/// braille characters that holds 4 cells or more.
fn charts(buf: &Buffer) -> Vec<(u16, Range<u16>)> {
    let mut out = Vec::new();
    for y in 0..buf.area.height {
        let mut start = None;
        for x in 0..=buf.area.width {
            let dot = x < buf.area.width && braille_bits(buf[(x, y)].symbol()) != 0;
            match (dot, start) {
                (true, None) => start = Some(x),
                (false, Some(from)) => {
                    if x - from >= 4 {
                        out.push((y, from..x));
                    }
                    start = None;
                }
                _ => {}
            }
        }
    }
    out
}

/// Returns the columns of dots of a run of cells: the dots of the four rows
/// of each column, and the colour of its cell.
fn dots_of(buf: &Buffer, y: u16, cells: Range<u16>) -> Vec<(u8, Color)> {
    let mut out = Vec::new();
    for x in cells {
        let cell = &buf[(x, y)];
        let bits = braille_bits(cell.symbol());
        let side = |masks: [u32; 4]| {
            masks.iter().enumerate().fold(0_u8, |all, (row, bit)| {
                all | (u8::from(bits & bit != 0) << row)
            })
        };
        out.push((side([0x01, 0x02, 0x04, 0x40]), cell.fg));
        out.push((side([0x08, 0x10, 0x20, 0x80]), cell.fg));
    }
    out
}

/// Returns the count of the cells of the second run that change their colour
/// while their dots stay.
///
/// The function finds the move to the left that gives the fewest changed
/// columns of dots. The comparison leaves out the oldest cell and the newest
/// cell of each run.
fn recoloured(before: &[(u8, Color)], now: &[(u8, Color)]) -> usize {
    let n = before.len().min(now.len());
    let inside = |shift: usize| 2..n.saturating_sub(2 + shift);
    let (_, shift) = (0..=8)
        .map(|shift| {
            let count = inside(shift)
                .filter(|&j| before[j + shift].0 != now[j].0)
                .count();
            (count, shift)
        })
        .min()
        .expect("The list of moves holds one move or more.");
    inside(shift)
        .filter(|&j| {
            let (old, new) = (before[j + shift], now[j]);
            new.0 != 0 && old.0 == new.0 && old.1 != new.1
        })
        .map(|j| j / 2)
        .collect::<BTreeSet<_>>()
        .len()
}

/// Returns the width of the widest chart and a count of cells. The count holds
/// the cells that change their colour while their dots stay, over each pair of
/// frames.
async fn changed_cells(full: Option<usize>) -> (u16, usize) {
    let screens = screens(full).await;
    let mut total = 0;
    let mut widest = 0;
    for pair in screens.windows(2) {
        let (before, now) = (&pair[0], &pair[1]);
        let found = charts(before);
        assert!(found.len() >= 20, "The panel must draw its charts.");
        for (y, cells) in found {
            widest = widest.max(cells.end - cells.start);
            total += recoloured(&dots_of(before, y, cells.clone()), &dots_of(now, y, cells));
        }
    }
    (widest, total)
}

#[tokio::test]
async fn a_small_chart_of_the_normal_size_keeps_the_colour_of_each_cell() {
    let (widest, changed) = changed_cells(None).await;
    assert!(
        (20..=40).contains(&widest),
        "The load chart of the normal size is {widest} cells wide."
    );
    assert_eq!(
        changed, 0,
        "No cell can change its colour while its dots stay."
    );
}

#[tokio::test]
async fn a_small_chart_on_the_full_screen_keeps_the_colour_of_each_cell() {
    let (widest, changed) = changed_cells(Some(GRID)).await;
    assert!(
        widest >= 150,
        "The load chart on the full screen is {widest} cells wide."
    );
    assert_eq!(
        changed, 0,
        "No cell can change its colour while its dots stay."
    );
}
