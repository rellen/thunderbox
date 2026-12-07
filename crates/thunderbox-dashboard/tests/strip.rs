//! Tests for the strip panel, from the TOML text to the data source and to
//! the screen.
//!
//! A strip panel draws several charts inside one border. The runtime runs one
//! job for the panel with all its targets (ADR 0030). The view draws each
//! chart with one column for the line of each value axis. These tests drive a
//! whole [`DashboardRuntime`], and they read each request that reaches the data
//! source, as ADR 0032 asks for the path of an area. ADR 0149 in
//! `docs/contributor/adr` records the rules of the panel.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Rect, Size};
use thunderbox_core::{
    Dashboard, Field, FieldConfig, Frame, QueryRequest, Result, TimeGrid, max_data_points,
};
use thunderbox_dashboard::{DashboardRuntime, DashboardView, Key, full_screen_key};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

use common::settle;

/// The width of the window of each dashboard of these tests, in milliseconds.
const WINDOW_MS: i64 = 5 * 60 * 1000;

/// One gibibyte.
const GI: f64 = 1024.0 * 1024.0 * 1024.0;

/// One request that reached the data source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    /// The expression of the query, which names the target.
    expr: String,
    /// The point limit of the request.
    points: u32,
    /// The time from the start to the end of the request, in milliseconds.
    span: i64,
}

/// A data source of made-up memory numbers that records each request.
///
/// Each query returns 60 points that cover the whole request:
///
/// - `share`: a share of 40 percent, with the largest value 100;
/// - `swap`: a count of 1 gibibyte, with the largest value 4 gibibytes;
/// - `in` and `out`: a rate of 1,200 bytes each second;
/// - `nothing`: no frame.
#[derive(Default)]
struct Memory {
    asked: Mutex<Vec<Asked>>,
}

impl Memory {
    /// Returns each request so far, in order, and forgets them all.
    fn take(&self) -> Vec<Asked> {
        let mut held = self.asked.lock().expect("No test holds this lock twice.");
        let mut asked = std::mem::take(&mut *held);
        asked.sort();
        asked
    }
}

#[async_trait]
impl DataSource for Memory {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("memory", "Memory")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let expr = req.query.expr.clone();
        self.asked
            .lock()
            .expect("No test holds this lock twice.")
            .push(Asked {
                expr: expr.clone(),
                points: req.max_data_points,
                span: req.to - req.from,
            });
        let (value, unit, max) = match expr.as_str() {
            "share" => (40.0, "percent", Some(100.0)),
            "swap" => (GI, "bytes", Some(4.0 * GI)),
            "in" | "out" => (1200.0, "bytes/s", None),
            _ => return Ok(Vec::new()),
        };
        let config = FieldConfig {
            unit: Some(unit.into()),
            max,
            ..FieldConfig::default()
        };
        Ok(vec![Frame::new(vec![
            Field::time(
                "time",
                (0..60)
                    .map(|i| req.from + (req.to - req.from) * i / 59)
                    .collect(),
            ),
            Field::f64(expr, vec![Some(value); 60]).with_config(config),
        ])])
    }
}

/// The targets of a strip panel of three charts: `share`, `swap`, `in`, and
/// `out`. The target `out` draws below the zero line.
const TARGETS: &str = r#"
[[panel.target]]
name = "share"
source = "m"
expr = "share"
[[panel.target]]
name = "swap"
source = "m"
expr = "swap"
[[panel.target]]
name = "in"
source = "m"
expr = "in"
[[panel.target]]
name = "out"
source = "m"
expr = "out"
below = true
"#;

/// The three charts of the strip panel, with labels of three widths: a share
/// (`100%`, 4 cells), a count of bytes (`4Gi`, 7 cells for the short form),
/// and a rate (`1.2Ki/s`, 9 cells for the short form).
const CHARTS: &str = r#"
[[panel.chart]]
title = "pressure"
targets = ["share"]
unit = "percent"
[[panel.chart]]
title = "swap"
targets = ["swap"]
unit = "bytes"
[[panel.chart]]
title = "swap in and out"
targets = ["in", "out"]
unit = "bytes/s"
"#;

/// Returns the text of a dashboard of one strip panel. The text `fields`
/// holds more fields of the panel, and `rest` holds more panels.
fn dashboard(top: &str, fields: &str, grid: &str, rest: &str) -> String {
    format!(
        r#"
title = "strip"
{top}
[source.m]
kind = "memory"

[time]
from = "now-5m"
to = "now"

[[panel]]
title = "memory"
kind = "strip"
short = true
{fields}
grid = {grid}
{TARGETS}
{CHARTS}
{rest}
"#
    )
}

/// Returns a runtime over the dashboard text and this data source.
fn runtime(text: &str, source: &Arc<Memory>) -> DashboardRuntime {
    let dashboard = Dashboard::from_toml(text).expect("The test dashboard must be correct.");
    let registry = Registry::new().with("m", source.clone());
    DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.")
}

/// Returns a runtime that holds an answer for each panel on the area.
///
/// The function forgets the requests of the start, which no area reached
/// yet. The data source then holds the requests of the area alone.
async fn ready(text: &str, source: &Arc<Memory>, area: Size) -> DashboardRuntime {
    let mut dash = runtime(text, source);
    settle(&dash).await;
    source.take();
    for _ in 0..20 {
        dash.set_panel_area(area);
        dash.tick();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    settle(&dash).await;
    dash
}

/// Draws the dashboard of the runtime on the area.
fn screen(dash: &DashboardRuntime, view: &DashboardView, area: Size) -> Buffer {
    let rect = Rect::new(0, 0, area.width, area.height);
    let mut buf = Buffer::empty(rect);
    view.render(dash.dashboard(), &dash.snapshot(), rect, &mut buf);
    buf
}

/// Returns the text of each row of a buffer.
fn rows_of(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Returns each column that holds a cell of a line of a value axis inside the
/// columns `from..to`: a vertical line or a corner in the style of an axis.
fn axis_columns(buf: &Buffer, from: u16, to: u16) -> BTreeSet<u16> {
    let axis = thunderbox_widgets::Theme::default()
        .axis
        .fg
        .unwrap_or_default();
    let mut found = BTreeSet::new();
    for y in 0..buf.area.height {
        for x in from..to {
            let cell = &buf[(x, y)];
            if matches!(cell.symbol(), "│" | "└") && cell.fg == axis {
                found.insert(x);
            }
        }
    }
    found
}

/// The whole way from the file to the data source: the runtime runs one job
/// for the strip panel, with each of its targets. Each request carries the
/// point limit of the width of the panel and the window of the dashboard.
#[tokio::test]
async fn a_strip_panel_asks_for_each_of_its_targets_with_the_point_limit_of_its_width() {
    let source = Arc::new(Memory::default());
    let area = Size::new(60, 20);
    let _dash = ready(
        &dashboard("", "", "{ x = 0, y = 0, w = 24, h = 20 }", ""),
        &source,
        area,
    )
    .await;
    let points = max_data_points(60, 2);
    let asked = source.take();
    let last: Vec<Asked> = ["in", "out", "share", "swap"]
        .iter()
        .map(|expr| Asked {
            expr: (*expr).into(),
            points,
            span: WINDOW_MS,
        })
        .collect();
    assert_eq!(
        asked, last,
        "Each target must reach the data source once, with the limit of the width."
    );
}

/// The whole way from the file to the screen: the line of the value axis of
/// every chart stands in one column. The widest label is a rate of 9 cells,
/// so the line stands in column 10.
#[tokio::test]
async fn a_strip_panel_draws_the_line_of_each_value_axis_in_one_column() {
    let source = Arc::new(Memory::default());
    let area = Size::new(60, 20);
    let dash = ready(
        &dashboard("", "", "{ x = 0, y = 0, w = 24, h = 20 }", ""),
        &source,
        area,
    )
    .await;
    let buf = screen(&dash, &DashboardView::new(), area);
    let rows = rows_of(&buf);
    assert_eq!(
        axis_columns(&buf, 1, 59),
        BTreeSet::from([10]),
        "{}",
        rows.join("\n")
    );
    for title in ["pressure ■share", "swap ■swap", "swap in and out ■in"] {
        assert!(
            rows.iter().any(|row| row.contains(title)),
            "The header row of each chart must name its series. {rows:#?}"
        );
    }
}

/// Returns the point limit and the span of the request of a chart with a
/// round step. The plot of the chart holds `low` to `high` columns of dots.
/// The function repeats the arithmetic of `plot_range` in
/// `crates/thunderbox-dashboard/src/query.rs`.
fn round_request(budget: u32, low: u32, high: u32) -> (u32, i64) {
    let reach = TimeGrid::round_reach(WINDOW_MS, low, high);
    if reach <= WINDOW_MS {
        return (budget, WINDOW_MS);
    }
    let scaled = (i128::from(budget) * i128::from(reach) + i128::from(WINDOW_MS) - 1)
        / i128::from(WINDOW_MS);
    (
        u32::try_from(scaled).expect("The point limit must fit."),
        reach,
    )
}

/// A strip panel with a round step asks for the time that the plot of its
/// charts shows. A time series panel of the same width asks for the same
/// time. The runtime knows no unit and no declared limit before the first
/// answer. It therefore reads the label columns from 2 cells to 12 cells
/// (ADR 0161 in `docs/contributor/adr`).
#[tokio::test]
async fn a_strip_panel_with_a_round_step_asks_for_the_time_that_its_plot_shows() {
    let source = Arc::new(Memory::default());
    let area = Size::new(100, 20);
    let chart = r#"
[[panel]]
title = "chart"
kind = "timeseries"
step = "round"
grid = { x = 12, y = 0, w = 12, h = 20 }
[[panel.target]]
source = "m"
expr = "alone"
"#;
    let _dash = ready(
        &dashboard(
            "",
            "step = \"round\"",
            "{ x = 0, y = 0, w = 12, h = 20 }",
            chart,
        ),
        &source,
        area,
    )
    .await;
    // Each panel holds 50 cells. The plot holds 48 cells less the label
    // column and the line of the axis.
    let inner = 48;
    let (points, span) = round_request(100, (inner - 13) * 2, (inner - 3) * 2);
    assert!(
        span > WINDOW_MS,
        "A round step asks for more than the window."
    );
    let asked = source.take();
    for expr in ["alone", "in", "out", "share", "swap"] {
        assert!(
            asked.contains(&Asked {
                expr: expr.into(),
                points,
                span,
            }),
            "{expr} must carry the request of a round step. {asked:?}"
        );
    }
}

/// The key `z` shows the strip panel on the whole area of the panels. The
/// runtime then asks for the points of the whole width, and the view draws
/// every chart with one column for the value axes.
#[tokio::test]
async fn the_key_z_shows_a_strip_panel_on_the_whole_screen() {
    let source = Arc::new(Memory::default());
    let area = Size::new(80, 30);
    let other = r#"
[[panel]]
title = "chart"
kind = "timeseries"
grid = { x = 12, y = 0, w = 12, h = 6 }
[[panel.target]]
source = "m"
expr = "alone"

[[panel]]
title = "below"
kind = "timeseries"
grid = { x = 0, y = 6, w = 24, h = 24 }
[[panel.target]]
source = "m"
expr = "below"
"#;
    let mut dash = ready(
        &dashboard("", "", "{ x = 0, y = 0, w = 12, h = 6 }", other),
        &source,
        area,
    )
    .await;
    let before = screen(&dash, &DashboardView::new(), area);
    assert!(
        !rows_of(&before)
            .iter()
            .any(|row| row.contains("swap in and out")),
        "The small panel shows the first chart alone. {:#?}",
        rows_of(&before)
    );
    source.take();
    let view = DashboardView::new();
    let full = full_screen_key(Key::Char('z'), 0, dash.dashboard(), &dash.snapshot())
        .expect("The key z must show the selected panel.");
    dash.set_full_screen(full);
    for _ in 0..20 {
        dash.set_panel_area(area);
        dash.tick();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    settle(&dash).await;
    let points = max_data_points(80, 2);
    let asked = source.take();
    for expr in ["in", "out", "share", "swap"] {
        assert!(
            asked.contains(&Asked {
                expr: expr.into(),
                points,
                span: WINDOW_MS,
            }),
            "{expr} must carry the point limit of the whole width. {asked:?}"
        );
    }
    assert!(
        !asked
            .iter()
            .any(|one| one.expr == "alone" || one.expr == "below"),
        "The full screen asks about no other panel. {asked:?}"
    );
    let buf = screen(&dash, &view, area);
    let rows = rows_of(&buf);
    assert!(
        rows.iter().any(|row| row.contains("swap in and out")),
        "The full screen shows every chart. {rows:#?}"
    );
    assert_eq!(
        axis_columns(&buf, 1, 79),
        BTreeSet::from([10]),
        "{}",
        rows.join("\n")
    );
}

/// The rule `align = "column"` gives one label width to a strip panel and to a
/// time series panel below it. The chart below writes a rate in bits, whose
/// widest label holds 12 cells, so the strip takes that width from its stack.
/// The line of every value axis then stands in column 13. With no rule, the
/// strip keeps its own width of 9 cells.
#[tokio::test]
async fn align_column_gives_a_strip_and_a_chart_below_it_one_column() {
    let source = Arc::new(Memory::default());
    let area = Size::new(60, 30);
    let below = r#"
[[panel]]
title = "chart"
kind = "timeseries"
unit = "bytes/s"
bits = true
grid = { x = 0, y = 16, w = 24, h = 14 }
[[panel.target]]
source = "m"
expr = "in"
"#;
    for (align, want) in [
        ("align = \"column\"", BTreeSet::from([13])),
        ("", BTreeSet::from([10, 13])),
    ] {
        let dash = ready(
            &dashboard(align, "", "{ x = 0, y = 0, w = 24, h = 16 }", below),
            &source,
            area,
        )
        .await;
        let buf = screen(&dash, &DashboardView::new(), area);
        assert_eq!(
            axis_columns(&buf, 1, 59),
            want,
            "{align:?}\n{}",
            rows_of(&buf).join("\n")
        );
    }
}

/// A chart whose targets give no series stays, and it writes `no data`. A
/// panel that states `empty_chart = "leaves"` gives its rows to the other
/// charts.
#[tokio::test]
async fn a_chart_with_no_series_stays_or_leaves_as_the_file_states() {
    let source = Arc::new(Memory::default());
    let area = Size::new(60, 20);
    let empty = r#"
[[panel.target]]
name = "nothing"
source = "m"
expr = "nothing"
[[panel.chart]]
title = "zswap"
targets = ["nothing"]
"#;
    for (field, stays) in [("", true), ("empty_chart = \"leaves\"", false)] {
        let text = dashboard("", field, "{ x = 0, y = 0, w = 24, h = 20 }", "")
            .replace(CHARTS, &format!("{CHARTS}{empty}"));
        let dash = ready(&text, &source, area).await;
        let rows = rows_of(&screen(&dash, &DashboardView::new(), area));
        assert_eq!(
            rows.iter().any(|row| row.contains("zswap")),
            stays,
            "{field:?} {rows:#?}"
        );
        assert_eq!(
            rows.iter().any(|row| row.contains("no data")),
            stays,
            "{field:?} {rows:#?}"
        );
    }
}

/// A strip panel that states a marker asks for the points of that marker,
/// and every chart draws with it. The key `m` does not change it.
#[tokio::test]
async fn a_strip_panel_that_states_a_marker_draws_every_chart_with_it() {
    let source = Arc::new(Memory::default());
    let area = Size::new(60, 20);
    let dash = ready(
        &dashboard(
            "",
            "marker = \"block\"",
            "{ x = 0, y = 0, w = 24, h = 20 }",
            "",
        ),
        &source,
        area,
    )
    .await;
    let asked = source.take();
    assert!(
        asked.iter().all(|one| one.points == max_data_points(60, 1)),
        "The marker block holds 1 column of dots in a cell. {asked:?}"
    );
    let mut view = DashboardView::new();
    view.handle_key(Key::Char('m'), dash.dashboard(), &dash.snapshot());
    let rows = rows_of(&screen(&dash, &view, area));
    // Each glyph of a chart is a full block. The filter removes the text, the
    // lines of the border and of the axes, and the marks of the headers.
    let glyphs: BTreeSet<char> = rows
        .iter()
        .flat_map(|row| row.chars())
        .filter(|c| !c.is_ascii() && !('\u{2500}'..='\u{257f}').contains(c) && *c != '■')
        .collect();
    assert_eq!(glyphs, BTreeSet::from(['█']), "{rows:#?}");
}

/// A moment at 14:00:00 on the second day after the Unix epoch.
const TWO_PM: i64 = 86_400_000 + 50_400_000;

/// Returns the frames of the targets `share`, `swap`, `in`, and `out`, with
/// the name of each target, from `from` to `to`. The runtime writes the name
/// of each target on its frames (ADR 0105), and these frames hold it already.
fn named_frames(from: i64, to: i64) -> Vec<Frame> {
    ["share", "swap", "in", "out"]
        .iter()
        .map(|name| {
            let (value, unit, max) = match *name {
                "share" => (40.0, "percent", Some(100.0)),
                "swap" => (GI, "bytes", Some(4.0 * GI)),
                _ => (1200.0, "bytes/s", None),
            };
            let config = FieldConfig {
                unit: Some(unit.into()),
                max,
                below: (*name == "out").then_some(true),
                ..FieldConfig::default()
            };
            let mut frame = Frame::new(vec![
                Field::time(
                    "time",
                    (0..60).map(|i| from + (to - from) * i / 59).collect(),
                ),
                Field::f64(*name, vec![Some(value); 60]).with_config(config),
            ]);
            frame.target = Some((*name).into());
            frame
        })
        .collect()
}

/// Draws the first panel of the dashboard text from a snapshot that holds
/// the frames of [`named_frames`] in the range.
fn drawn(text: &str, range: thunderbox_core::TimeRange, now: i64, view: &DashboardView) -> Buffer {
    let dashboard = Dashboard::from_toml(text).expect("The test dashboard must be correct.");
    let window = range.window(now);
    let mut snapshot = thunderbox_dashboard::Snapshot::loading(dashboard.panels.len(), range);
    snapshot.panels[0] =
        thunderbox_dashboard::PanelState::Ready(Arc::new(named_frames(window.from, window.to)));
    snapshot.updated_at = Some(now);
    let area = Rect::new(0, 0, 60, 20);
    let mut buf = Buffer::empty(area);
    view.render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// A window that stands still names the same moments on each refresh, so the
/// axis of time under the last chart writes clock labels (ADR 0091).
#[test]
fn a_held_window_writes_clock_labels_under_the_last_chart() {
    let range = thunderbox_core::TimeRange {
        from: thunderbox_core::RelativeTime::Absolute(TWO_PM),
        to: thunderbox_core::RelativeTime::Absolute(TWO_PM + 120_000),
    };
    let text = dashboard("", "", "{ x = 0, y = 0, w = 24, h = 20 }", "");
    let rows = rows_of(&drawn(
        &text,
        range,
        TWO_PM + 3_600_000,
        &DashboardView::new(),
    ));
    assert!(
        rows.iter()
            .any(|row| row.contains("14:00:00") && row.contains("14:02:00")),
        "{rows:#?}"
    );
}

/// The fields of the whole panel reach every chart: the form of the axes, the
/// side of the value labels, the place of the time labels, and the step.
#[test]
fn the_fields_of_the_whole_panel_reach_every_chart() {
    let range = thunderbox_core::TimeRange::default();
    let now = TWO_PM;
    let grid = "{ x = 0, y = 0, w = 24, h = 20 }";
    let view = DashboardView::new();
    let inside = rows_of(&drawn(
        &dashboard("", "axis = \"inside\"", grid, ""),
        range.clone(),
        now,
        &view,
    ));
    assert!(
        inside.iter().any(|row| row.starts_with("│pressure")),
        "Each header starts at the first column. {inside:#?}"
    );
    let left = rows_of(&drawn(
        &dashboard("", "value_labels = \"left\"", grid, ""),
        range.clone(),
        now,
        &view,
    ));
    assert!(
        left.iter().any(|row| row.starts_with("│100%     │")),
        "{left:#?}"
    );
    let in_line = rows_of(&drawn(
        &dashboard("", "time_labels = \"in the line\"", grid, ""),
        range.clone(),
        now,
        &view,
    ));
    assert!(
        in_line[18].contains('└') && in_line[18].contains("now"),
        "The line holds the time labels in the last row. {in_line:#?}"
    );
    let exact = rows_of(&drawn(
        &dashboard("", "", grid, ""),
        range.clone(),
        now,
        &view,
    ));
    let round = rows_of(&drawn(
        &dashboard("", "step = \"round\"", grid, ""),
        range,
        now,
        &view,
    ));
    assert!(exact[18].contains("-5m"), "{exact:#?}");
    assert!(
        !round[18].contains("-5m "),
        "A round step names an earlier moment at the start of the axis. {round:#?}"
    );
}

/// The selected panel draws its border in the colour of the selection.
#[test]
fn the_selected_strip_panel_draws_its_border_in_the_colour_of_the_selection() {
    let text = dashboard("", "", "{ x = 0, y = 0, w = 24, h = 20 }", "");
    let theme = thunderbox_widgets::Theme::default();
    let range = thunderbox_core::TimeRange::default();
    let selected = drawn(&text, range.clone(), TWO_PM, &DashboardView::new());
    assert_eq!(
        selected[(0, 0)].fg,
        theme.border_focused.fg.unwrap_or_default()
    );
    let mut away = DashboardView::new();
    away.set_focused(false);
    let plain = drawn(&text, range, TWO_PM, &away);
    assert_eq!(plain[(0, 0)].fg, theme.border.fg.unwrap_or_default());
}

/// A dashboard that states `clock = "local"` writes each time of day on the
/// local clock (ADR 0137). The clock labels under the last chart of a strip
/// panel follow that rule too.
#[test]
fn a_local_clock_writes_the_clock_labels_of_a_strip_panel() {
    let range = thunderbox_core::TimeRange {
        from: thunderbox_core::RelativeTime::Absolute(TWO_PM),
        to: thunderbox_core::RelativeTime::Absolute(TWO_PM + 120_000),
    };
    let text = dashboard(
        "clock = \"local\"",
        "",
        "{ x = 0, y = 0, w = 24, h = 20 }",
        "",
    );
    let view = DashboardView::new().with_zone(thunderbox_widgets::FixedZone::new(3600));
    let rows = rows_of(&drawn(&text, range, TWO_PM + 3_600_000, &view));
    assert!(
        rows[18].contains("15:00:00") && !rows[18].contains("14:00:00"),
        "{rows:#?}"
    );
}
