//! Tests for the full screen, in which one panel fills the whole area of the
//! panels.
//!
//! The runtime owns the state, and each snapshot carries it. These tests hold
//! the renderer and the runtime together, and they hold the way from a key to
//! the request that a data source receives. ADR 0139 in `docs/contributor/adr`
//! records the decision.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Rect, Size};
use thunderbox_core::{
    Dashboard, Error, Field, FieldConfig, Frame, QueryRequest, RelativeTime, Result, TimeGrid,
    TimeRange,
};
use thunderbox_dashboard::{
    DashboardRuntime, DashboardView, Key, PanelState, Snapshot, full_screen_key,
};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};
use tokio::sync::Semaphore;

mod common;

// Each test runs on the runtime of one thread. There, a set of queries that
// starts cannot answer before the next `await` of the test. A test can
// therefore read `is_refreshing` at once after a key. The data source of these
// tests answers at once. On the runtime of several threads, the set can then
// end before the test reads the value. The workflow met that fault on Linux in
// the test
// `a_panel_that_the_dashboard_drops_fills_the_area_and_asks_its_data_source`.

use common::settle;

/// A dashboard of three panels that can fill the area, and one row panel.
///
/// The panels stand at these positions:
///
/// - 0 is the chart `alpha`, which holds the left half of the grid;
/// - 1 is the chart `bravo`, which holds the right half. It states a round
///   step and an axis inside the plot, so it asks for the columns of its plot;
/// - 2 is a row panel;
/// - 3 is the stat panel `charlie`, which holds the whole width.
const FOUR: &str = r#"
title = "full"
[source.s]
kind = "test"

[time]
from = "now-5m"
to = "now"

[[panel]]
title = "alpha"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "s"
expr = "alpha"

[[panel]]
title = "bravo"
kind = "timeseries"
step = "round"
axis = "inside"
time_labels = "none"
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "s"
expr = "bravo"

[[panel]]
title = "more"
kind = "row"
grid = { x = 0, y = 8, w = 24, h = 1 }

[[panel]]
title = "charlie"
kind = "stat"
grid = { x = 0, y = 9, w = 24, h = 8 }
[[panel.target]]
source = "s"
expr = "charlie"
"#;

/// The position of each panel of [`FOUR`].
const ALPHA: usize = 0;
const BRAVO: usize = 1;
const ROW: usize = 2;
const CHARLIE: usize = 3;

/// The width of the window of [`FOUR`], in milliseconds.
const WINDOW_MS: i64 = 5 * 60 * 1000;

/// The area of the panels that these tests report. Each panel of [`FOUR`]
/// draws on it.
const AREA: Size = Size::new(100, 40);

/// One request that reached the data source.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Asked {
    /// The expression of the query, which names the panel.
    expr: String,
    /// The point limit of the request.
    points: u32,
    /// The time from the start to the end of the request, in milliseconds.
    span: i64,
}

/// A data source that records each request that reaches it.
///
/// The source returns an error for the expression in `broken`. It answers no
/// request until the test adds a permit when `gate` holds a semaphore.
#[derive(Default)]
struct Seen {
    asked: Mutex<Vec<Asked>>,
    broken: Option<&'static str>,
    gate: Option<Arc<Semaphore>>,
}

impl Seen {
    /// Returns each request so far, in order, and forgets them all.
    fn take(&self) -> Vec<Asked> {
        let mut held = self.asked.lock().expect("No test holds this lock twice.");
        let mut asked = std::mem::take(&mut *held);
        asked.sort();
        asked
    }

    /// Returns the expression of each request so far, in order, and forgets
    /// them all.
    fn names(&self) -> Vec<String> {
        self.take().into_iter().map(|asked| asked.expr).collect()
    }
}

#[async_trait]
impl DataSource for Seen {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("seen", "Seen")
    }
    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        if let Some(gate) = &self.gate {
            gate.acquire()
                .await
                .expect("The test must hold the semaphore open.")
                .forget();
        }
        let expr = req.query.expr.clone();
        self.asked
            .lock()
            .expect("No test holds this lock twice.")
            .push(Asked {
                expr: expr.clone(),
                points: req.max_data_points,
                span: req.to - req.from,
            });
        if self.broken == Some(expr.as_str()) {
            return Err(Error::Query(format!("{expr} returns an error")));
        }
        Ok(vec![Frame::named(
            "f",
            vec![
                Field::time("time", vec![req.from, req.to]),
                Field::f64(expr, vec![Some(1.0), Some(2.0)]),
            ],
        )])
    }
}

/// Returns a runtime over the dashboard [`FOUR`] and this data source.
fn runtime(source: &Arc<Seen>) -> DashboardRuntime {
    let dashboard = Dashboard::from_toml(FOUR).expect("The dashboard must be correct.");
    let registry = Registry::new().with("s", source.clone());
    DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.")
}

/// Returns a runtime that holds an answer for each panel on [`AREA`], and
/// forgets the requests of that start.
async fn ready(source: &Arc<Seen>) -> DashboardRuntime {
    let mut dash = runtime(source);
    settle(&dash).await;
    dash.set_panel_area(AREA);
    settle(&dash).await;
    source.take();
    dash
}

/// Drives the runtime as the loop of a program does, and then waits for the
/// set of queries that runs.
///
/// Each wake reports the area and calls `tick`. The loop runs for longer than
/// the quiet time of an area, so an area that waits would arrive in this time.
async fn drive(dash: &mut DashboardRuntime, area: Size) {
    for _ in 0..20 {
        dash.set_panel_area(area);
        dash.tick();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    settle(dash).await;
}

/// Passes one key to the rule of the full screen, as the program does.
///
/// The function returns `true` when the rule took the key. The program then
/// passes the new state to the runtime, and the selection follows the panel
/// on the screen.
fn press(dash: &mut DashboardRuntime, view: &mut DashboardView, key: Key) -> bool {
    let snapshot = dash.snapshot();
    let Some(full) = full_screen_key(key, view.selected(), dash.dashboard(), &snapshot) else {
        return false;
    };
    dash.set_full_screen(full);
    if let Some(panel) = full {
        view.select(panel);
    }
    true
}

/// Returns a view whose selection holds this panel.
fn view_on(panel: usize) -> DashboardView {
    let mut view = DashboardView::new();
    view.select(panel);
    view
}

/// Returns the point limit and the span of the request of a chart with a
/// round step, whose plot holds `dots` columns of dots.
///
/// The set of queries asks for the time that the plot shows. `TimeGrid` gives
/// that time, and the point limit grows with it. The function repeats the
/// arithmetic of `plot_range` in `crates/thunderbox-dashboard/src/query.rs`.
fn round_request(budget: u32, dots: u32) -> (u32, i64) {
    let reach = TimeGrid::round_reach(WINDOW_MS, dots, dots);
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

/// Returns one request.
fn asked(expr: &str, (points, span): (u32, i64)) -> Asked {
    Asked {
        expr: expr.to_string(),
        points,
        span,
    }
}

/// The whole way from the key to the data source. The test drives the loop of
/// the program, and it reads each request that reaches the data source.
///
/// - The key `z` shows `alpha` on the whole area. Its request carries the
///   point limit of 100 cells, which is 200 points with the braille marker.
/// - The key `Tab` shows `bravo`. Its plot holds 98 cells inside the border,
///   which are 196 columns of dots. The request carries the time that such a
///   plot shows.
/// - The key `Esc` shows the dashboard. Each panel then asks for the points of
///   its place on the grid again.
#[tokio::test]
async fn each_key_gives_the_data_source_the_points_and_the_plot_of_the_screen() {
    let source = Arc::new(Seen::default());
    let mut dash = ready(&source).await;
    let mut view = DashboardView::new();

    assert!(press(&mut dash, &mut view, Key::Char('z')));
    assert_eq!(dash.full_screen(), Some(ALPHA));
    assert!(
        dash.is_refreshing(),
        "The key must start a set of queries at once."
    );
    drive(&mut dash, AREA).await;
    assert_eq!(source.take(), vec![asked("alpha", (200, WINDOW_MS))]);

    assert!(press(&mut dash, &mut view, Key::Tab));
    assert_eq!(dash.full_screen(), Some(BRAVO));
    assert_eq!(
        view.selected(),
        BRAVO,
        "The selection must follow the screen."
    );
    assert!(dash.is_refreshing());
    drive(&mut dash, AREA).await;
    assert_eq!(source.take(), vec![asked("bravo", round_request(200, 196))]);

    assert!(press(&mut dash, &mut view, Key::Esc));
    assert_eq!(dash.full_screen(), None);
    assert!(dash.is_refreshing());
    drive(&mut dash, AREA).await;
    assert_eq!(
        source.take(),
        vec![
            asked("alpha", (100, WINDOW_MS)),
            asked("bravo", round_request(100, 96)),
            asked("charlie", (200, WINDOW_MS)),
        ],
        "Each panel must ask for the points of its place on the grid."
    );
}

/// The runtime asks a data source for nothing about a panel that the screen
/// does not show. It does the same for a panel that a collapsed row panel
/// hides.
#[tokio::test]
async fn the_full_screen_asks_no_data_source_about_a_panel_that_it_does_not_show() {
    let source = Arc::new(Seen::default());
    let mut dash = ready(&source).await;
    let mut view = DashboardView::new();
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    settle(&dash).await;
    source.take();
    for _ in 0..3 {
        dash.refresh();
        settle(&dash).await;
    }
    assert_eq!(source.names(), vec!["alpha", "alpha", "alpha"]);
}

/// Each panel that the screen did not show keeps its answer. The return to the
/// dashboard draws that answer at once, and no panel that held an answer reads
/// `loading…`. The data source answers nothing here until the test lets it,
/// so the screen of the return shows the answers that the panels kept.
#[tokio::test]
async fn the_return_to_the_dashboard_shows_no_loading_in_a_panel_that_held_an_answer() {
    let gate = Arc::new(Semaphore::new(0));
    let source = Arc::new(Seen {
        gate: Some(gate.clone()),
        ..Default::default()
    });
    let mut dash = runtime(&source);
    gate.add_permits(3);
    settle(&dash).await;
    dash.set_panel_area(AREA);
    gate.add_permits(3);
    settle(&dash).await;
    let mut view = DashboardView::new();
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    gate.add_permits(1);
    settle(&dash).await;
    source.take();

    assert!(press(&mut dash, &mut view, Key::Esc));
    assert!(
        dash.is_refreshing(),
        "The return must start a set of queries at once."
    );
    let snapshot = dash.snapshot();
    for panel in [ALPHA, BRAVO, CHARLIE] {
        assert!(
            matches!(snapshot.panel(panel), PanelState::Ready(_)),
            "The panel {panel} must keep its answer. {:?}",
            snapshot.panel(panel)
        );
    }
    let area = Rect::new(0, 0, AREA.width, AREA.height);
    let mut buf = Buffer::empty(area);
    view.render(dash.dashboard(), &snapshot, area, &mut buf);
    let text: String = buf.content().iter().map(|cell| cell.symbol()).collect();
    assert!(
        !text.contains("loading"),
        "No panel may read loading. {text}"
    );
    for title in ["alpha", "bravo", "charlie"] {
        assert!(text.contains(title), "The dashboard must draw {title}.");
    }

    gate.add_permits(3);
    settle(&dash).await;
    assert_eq!(source.names(), vec!["alpha", "bravo", "charlie"]);
}

/// No set of queries reaches a panel that the screen does not show, so no set
/// could clear its error. The status row would then count an error that
/// nobody can see.
#[tokio::test]
async fn a_panel_that_the_full_screen_hides_loses_its_error() {
    let source = Arc::new(Seen {
        broken: Some("charlie"),
        ..Default::default()
    });
    let mut dash = ready(&source).await;
    assert_eq!(
        dash.snapshot().error_count(),
        1,
        "The panel charlie holds an error."
    );
    let mut view = DashboardView::new();
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    settle(&dash).await;
    assert_eq!(dash.snapshot().error_count(), 0);
    assert!(dash.snapshot().panel(CHARLIE).is_loading());
}

/// A panel that holds the whole width already asks for the points of the whole
/// area. Its full screen therefore starts no set of queries. The runtime still
/// takes the error of each panel that the screen hides, at once.
#[tokio::test]
async fn a_full_screen_that_changes_no_point_limit_starts_no_set_of_queries() {
    let source = Arc::new(Seen {
        broken: Some("alpha"),
        ..Default::default()
    });
    let mut dash = ready(&source).await;
    assert_eq!(
        dash.snapshot().error_count(),
        1,
        "The panel alpha holds an error."
    );
    let mut view = view_on(CHARLIE);
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    assert_eq!(dash.full_screen(), Some(CHARLIE));
    assert!(
        !dash.is_refreshing(),
        "The key must start no set of queries."
    );
    assert_eq!(
        dash.snapshot().error_count(),
        0,
        "The screen hides the panel alpha, so it must lose its error at once."
    );
    drive(&mut dash, AREA).await;
    assert_eq!(source.names(), Vec::<String>::new());

    assert!(press(&mut dash, &mut view, Key::Esc));
    assert!(
        dash.is_refreshing(),
        "The return shows three panels, so it must start a set of queries."
    );
}

/// The full screen starts no set of queries here, so the set that runs answers
/// after the change. That answer must keep the full screen.
#[tokio::test]
async fn a_set_of_queries_that_started_before_the_full_screen_keeps_the_full_screen() {
    let gate = Arc::new(Semaphore::new(0));
    let source = Arc::new(Seen {
        gate: Some(gate.clone()),
        ..Default::default()
    });
    let mut dash = runtime(&source);
    assert!(dash.is_refreshing(), "The first set waits for the gate.");
    dash.set_full_screen(Some(CHARLIE));
    assert_eq!(dash.snapshot().full_screen, Some(CHARLIE));
    gate.add_permits(10);
    settle(&dash).await;
    assert_eq!(
        dash.snapshot().full_screen,
        Some(CHARLIE),
        "The answer of the set before the change showed the dashboard again."
    );
}

/// A new time range puts every panel back to the state that has no answer. It
/// must keep the full screen.
#[tokio::test]
async fn a_new_time_range_keeps_the_full_screen() {
    let source = Arc::new(Seen::default());
    let mut dash = ready(&source).await;
    let mut view = DashboardView::new();
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    settle(&dash).await;
    source.take();
    dash.set_time_range(TimeRange {
        from: RelativeTime::Offset(-600_000),
        to: RelativeTime::Now,
    });
    assert_eq!(dash.snapshot().full_screen, Some(ALPHA));
    settle(&dash).await;
    assert_eq!(dash.snapshot().full_screen, Some(ALPHA));
    assert_eq!(source.names(), vec!["alpha"]);
}

/// A row panel shows no data, so it cannot fill the area. The runtime ignores
/// such a request, and a position that holds no panel.
#[tokio::test]
async fn set_full_screen_ignores_a_row_panel_and_a_position_that_holds_no_panel() {
    let source = Arc::new(Seen::default());
    let mut dash = ready(&source).await;
    for panel in [ROW, 99] {
        dash.set_full_screen(Some(panel));
        assert_eq!(
            dash.full_screen(),
            None,
            "The runtime must ignore the position {panel}."
        );
        assert_eq!(
            dash.snapshot().full_screen,
            None,
            "The runtime must ignore the position {panel}."
        );
        assert!(
            !dash.is_refreshing(),
            "The runtime must ignore the position {panel}."
        );
    }
}

/// A program can pass the same state again. That call must start nothing,
/// because a set that starts stops the set that runs. It must also write
/// nothing into the channel. A write wakes each reader, and the program then
/// draws a frame that changes no cell.
#[tokio::test]
async fn the_same_full_screen_twice_starts_one_set_of_queries_and_writes_nothing() {
    let source = Arc::new(Seen::default());
    let mut dash = ready(&source).await;
    let mut snapshots = dash.subscribe();
    for state in [Some(ALPHA), None] {
        dash.set_full_screen(state);
        assert!(
            dash.is_refreshing(),
            "The state {state:?} must start a set."
        );
        settle(&dash).await;
        let _ = snapshots.borrow_and_update();
        dash.set_full_screen(state);
        assert!(
            !dash.is_refreshing(),
            "The same state {state:?} must start nothing."
        );
        assert!(
            !snapshots.has_changed().unwrap_or(true),
            "The same state {state:?} must write nothing into the channel."
        );
    }
}

/// A terminal that is too small for the dashboard still shows one panel on the
/// whole area. The panel appears, so it asks its data source at once.
#[tokio::test]
async fn a_panel_that_the_dashboard_drops_fills_the_area_and_asks_its_data_source() {
    let source = Arc::new(Seen::default());
    let mut dash = runtime(&source);
    settle(&dash).await;
    let small = Size::new(100, 5);
    dash.set_panel_area(small);
    settle(&dash).await;
    let view = DashboardView::new();
    let area = Rect::new(0, 0, small.width, small.height);
    assert_eq!(
        view.dropped_panels(dash.dashboard(), &dash.snapshot(), area),
        3,
        "The dashboard must drop each panel that shows data."
    );
    source.take();

    let mut view = DashboardView::new();
    assert!(press(&mut dash, &mut view, Key::Char('z')));
    assert!(
        dash.is_refreshing(),
        "The panel appears, so it must ask at once."
    );
    drive(&mut dash, small).await;
    assert_eq!(source.take(), vec![asked("alpha", (200, WINDOW_MS))]);
    assert!(matches!(dash.snapshot().panel(ALPHA), PanelState::Ready(_)));
    assert_eq!(
        view.dropped_panels(dash.dashboard(), &dash.snapshot(), area),
        0
    );
}

/// Returns frames for each kind of panel: a time column and two columns of
/// numbers. Each number column carries a label, so a grid panel finds a cell.
fn frames() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..40).map(|i| i * 1000).collect();
    let wave = |phase: f64| -> Vec<Option<f64>> {
        (0..40)
            .map(|i| Some(50.0 + 40.0 * (f64::from(i) / 6.0 + phase).sin()))
            .collect()
    };
    let config = FieldConfig {
        unit: Some("percent".into()),
        min: Some(0.0),
        max: Some(100.0),
        ..Default::default()
    };
    let mut frame = Frame::named(
        "load",
        vec![
            Field::time("time", stamps),
            Field::f64("first", wave(0.0))
                .with_config(config.clone())
                .with_label("core", "0"),
            Field::f64("second", wave(1.5))
                .with_config(config)
                .with_label("core", "1"),
        ],
    );
    frame.target = Some("load".into());
    vec![frame]
}

/// A dashboard that holds one panel of each kind.
const EACH_KIND: &str = r#"
title = "kinds"

[[panel]]
title = "timeseries"
kind = "timeseries"
grid = { x = 0, y = 0, w = 8, h = 6 }
[[panel]]
title = "stat"
kind = "stat"
grid = { x = 8, y = 0, w = 8, h = 6 }
[[panel]]
title = "gauge"
kind = "gauge"
grid = { x = 16, y = 0, w = 8, h = 6 }
[[panel]]
title = "bargauge"
kind = "bargauge"
grid = { x = 0, y = 6, w = 8, h = 6 }
[[panel]]
title = "table"
kind = "table"
grid = { x = 8, y = 6, w = 8, h = 6 }
[[panel]]
title = "top"
kind = "top"
grid = { x = 16, y = 6, w = 8, h = 6 }
[[panel]]
title = "row"
kind = "row"
grid = { x = 0, y = 12, w = 24, h = 1 }
[[panel]]
title = "grid"
kind = "grid"
by = "core"
border = { columns = true, rows = true, join = true }
grid = { x = 0, y = 13, w = 24, h = 6 }
[[panel.target]]
name = "load"
source = "s"
expr = "load"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
[[panel.part]]
kind = "value"
target = "load"
[[panel.part]]
kind = "bar"
target = "load"
"#;

/// Returns the sizes of the test below.
///
/// The list holds each width from 0 to 200 cells at each height from 0 to 5
/// cells. It also holds each height from 0 to 60 cells at the widths 0 to 8,
/// 37, 120, and 200. A panel meets its hardest case in a small direction, so
/// the list holds every small size. A list of every pair of a width from 0 to
/// 200 and a height from 0 to 60 holds 12,261 sizes. That list took 206
/// seconds in a debug build. This list holds 1,938 sizes.
fn sizes_of_the_whole_area() -> Vec<(u16, u16)> {
    let mut sizes = Vec::new();
    for width in 0..=200_u16 {
        for height in 0..=5_u16 {
            sizes.push((width, height));
        }
    }
    for width in [0_u16, 1, 2, 3, 4, 5, 6, 7, 8, 37, 120, 200] {
        for height in 0..=60_u16 {
            sizes.push((width, height));
        }
    }
    sizes
}

/// This test asserts nothing about the picture, and that is the point of it.
/// Each kind of panel draws on the whole area of each size of
/// [`sizes_of_the_whole_area`]. The test fails only when a panel panics.
#[test]
fn each_kind_of_panel_draws_on_the_whole_area_without_a_panic() {
    let dashboard = Dashboard::from_toml(EACH_KIND).expect("The dashboard must be correct.");
    let count = dashboard.panels.len();
    let view = DashboardView::new();
    let sizes = sizes_of_the_whole_area();
    for (index, panel) in dashboard.panels.iter().enumerate() {
        // A row panel cannot fill the area, and the screen then shows the
        // dashboard. The tests of `places_of_screen` hold that case.
        if panel.title == "row" {
            continue;
        }
        let mut snapshot = Snapshot::loading(count, dashboard.time.clone());
        for state in &mut snapshot.panels {
            *state = PanelState::Ready(Arc::new(frames()));
        }
        snapshot.updated_at = Some(40_000);
        snapshot.full_screen = Some(index);
        for (width, height) in &sizes {
            let area = Rect::new(0, 0, *width, *height);
            let mut buf = Buffer::empty(area);
            view.render(&dashboard, &snapshot, area, &mut buf);
            let _ = view.dropped_panels(&dashboard, &snapshot, area);
        }
        // A wide area must show the title of the panel, so the loop above
        // drew that panel and not the dashboard.
        let area = Rect::new(0, 0, 120, 30);
        let mut buf = Buffer::empty(area);
        view.render(&dashboard, &snapshot, area, &mut buf);
        let text: String = buf.content().iter().map(|cell| cell.symbol()).collect();
        assert!(
            text.contains(panel.title.as_str()),
            "The panel {} must draw. {text}",
            panel.title
        );
        // No other title holds the word `stat`, and no other title holds the
        // word `timeseries`.
        let other = if panel.title == "stat" {
            "timeseries"
        } else {
            "stat"
        };
        assert!(
            !text.contains(other),
            "The panel {} must draw alone. {text}",
            panel.title
        );
    }
}
