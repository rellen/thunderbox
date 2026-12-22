//! Tests for the marker that the dashboard file states, from the file to the
//! request that a data source receives and to the screen.
//!
//! ADR 0138 in `docs/contributor/adr` records the decision. The top level of
//! the file states the marker of the dashboard. A time series panel can state
//! a marker of its own. That marker wins over the marker of the dashboard and
//! over the key `m`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Rect, Size};
use thunderbox_core::{Dashboard, Field, Frame, Marker, QueryRequest, Result, TimeGrid};
use thunderbox_dashboard::{Consumed, DashboardRuntime, DashboardView, Key, full_screen_key};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

// A test that reads `is_refreshing` at once after an action runs on the runtime
// of one thread. There, a set of queries that starts cannot answer before the
// next `await` of the test. The data source of these tests answers at once. On
// the runtime of several threads, the set can end before the test reads the
// value, and the test then reads `false`. The workflow met that fault on Linux
// in the test
// `a_panel_with_a_marker_of_one_column_of_dots_asks_for_half_the_points_of_its_neighbour`.

use common::settle;

/// The positions of the three panels of the test dashboard.
const DOTTED: usize = 0;
const LINED: usize = 1;

/// The area of the panels that these tests report.
const AREA: Size = Size::new(100, 40);

/// The width of the window of the dashboard, in milliseconds.
///
/// The width is 235 seconds. A plot of 46 columns of dots takes a round step of
/// 10 seconds. A plot of 48 columns or more takes a round step of 5 seconds. A
/// wrong count of the columns therefore changes the reach of the plot.
const WINDOW_MS: i64 = 235 * 1000;

/// Returns the text of a dashboard of three panels:
///
/// - `dotted` is a chart on the left half of the grid. It states no marker.
/// - `lined` is a chart on the right half. Its field `lined` holds the lines
///   of that panel, which can state a marker.
/// - `level` is a stat panel that holds the whole width.
///
/// The argument `top` holds the lines of the top level. The argument `both`
/// holds the lines that both charts state.
fn text(top: &str, lined: &str, both: &str) -> String {
    format!(
        r#"
title = "marker"
{top}
[source.s]
kind = "test"

[time]
from = "now-235s"
to = "now"

[[panel]]
title = "dotted"
kind = "timeseries"
{both}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.target]]
source = "s"
expr = "dotted"

[[panel]]
title = "lined"
kind = "timeseries"
{both}
{lined}
grid = {{ x = 12, y = 0, w = 12, h = 8 }}
[[panel.target]]
source = "s"
expr = "lined"

[[panel]]
title = "level"
kind = "stat"
grid = {{ x = 0, y = 8, w = 24, h = 8 }}
[[panel.target]]
source = "s"
expr = "level"
"#
    )
}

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
#[derive(Default)]
struct Seen {
    asked: Mutex<Vec<Asked>>,
}

impl Seen {
    /// Returns each request so far, in the order of the expressions, and
    /// forgets them all.
    fn take(&self) -> Vec<Asked> {
        let mut held = self.asked.lock().expect("No test holds this lock twice.");
        let mut asked = std::mem::take(&mut *held);
        asked.sort();
        asked
    }
}

#[async_trait]
impl DataSource for Seen {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("seen", "Seen")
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
        let step = (req.to - req.from) / 20;
        let times: Vec<i64> = (0..=20).map(|k| req.from + k * step).collect();
        let values: Vec<Option<f64>> = (0..=20)
            .map(|k| Some(f64::from(u8::try_from(k).expect("k is small")) * 5.0))
            .collect();
        Ok(vec![Frame::named(
            "f",
            vec![Field::time("time", times), Field::f64(expr, values)],
        )])
    }
}

/// Returns a runtime over the dashboard text, and the source that it asks.
/// The runtime holds an answer for each panel on [`AREA`], and the source has
/// forgotten the requests of that start.
async fn ready(text: &str) -> (DashboardRuntime, Arc<Seen>) {
    let source = Arc::new(Seen::default());
    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    let registry = Registry::new().with("s", source.clone());
    let mut dash = DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    settle(&dash).await;
    dash.set_panel_area(AREA);
    settle(&dash).await;
    source.take();
    (dash, source)
}

/// Drives the runtime as the loop of a program does, and then waits for the
/// set of queries that runs.
async fn drive(dash: &mut DashboardRuntime, view: &DashboardView) {
    for _ in 0..20 {
        dash.set_panel_area(AREA);
        dash.set_marker(view.marker());
        dash.tick();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    settle(dash).await;
}

/// Returns the view that a program makes for this dashboard.
fn view_of(dash: &DashboardRuntime) -> DashboardView {
    DashboardView::new().with_marker(dash.dashboard().marker_in_effect())
}

/// Presses the key `m`, as the program does.
fn press_m(dash: &DashboardRuntime, view: &mut DashboardView) {
    let used = view.handle_key(Key::Char('m'), dash.dashboard(), &dash.snapshot());
    assert_eq!(used, Consumed::Yes, "The view must use the key m.");
}

/// Returns the point limit of each request, in the order of the panels
/// `dotted`, `level`, and `lined`.
fn points(source: &Seen) -> Vec<(String, u32)> {
    source
        .take()
        .into_iter()
        .map(|asked| (asked.expr, asked.points))
        .collect()
}

/// Returns the answer that a list of the three panels must hold.
fn want(dotted: u32, level: u32, lined: u32) -> Vec<(String, u32)> {
    vec![
        ("dotted".to_string(), dotted),
        ("level".to_string(), level),
        ("lined".to_string(), lined),
    ]
}

/// Rule 6 of ADR 0138 holds on the whole way from `set_panel_area` to the data
/// source. The panel `lined` draws with one column of dots for each cell, and
/// the panel `dotted` draws with two. The two panels hold 50 cells each.
#[tokio::test]
async fn a_panel_with_a_marker_of_one_column_of_dots_asks_for_half_the_points_of_its_neighbour() {
    let source = Arc::new(Seen::default());
    let dashboard = Dashboard::from_toml(&text("", "marker = \"block\"", ""))
        .expect("The dashboard must be correct.");
    let registry = Registry::new().with("s", source.clone());
    let mut dash = DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    settle(&dash).await;
    source.take();

    dash.set_panel_area(AREA);
    assert!(
        dash.is_refreshing(),
        "The first area must start a set of queries at once."
    );
    settle(&dash).await;
    assert_eq!(
        points(&source),
        want(100, 200, 50),
        "The braille panel holds 50 cells and asks for 100 points. The panel \
         with the block marker asks for 50. The stat panel holds 100 cells."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_marker_of_the_top_level_is_the_marker_of_each_panel_that_states_none() {
    let (mut dash, source) = ready(&text("marker = \"block\"", "marker = \"braille\"", "")).await;
    // The program has not called `set_marker`. The runtime starts with the
    // marker that the file states.
    dash.refresh();
    settle(&dash).await;
    assert_eq!(
        points(&source),
        want(50, 100, 100),
        "The block marker of the top level gives 50 points to the chart and \
         100 to the stat panel. The panel that states braille keeps 100."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_key_m_changes_each_panel_that_states_no_marker_and_no_other() {
    let (mut dash, source) = ready(&text("", "marker = \"braille\"", "")).await;
    let mut view = view_of(&dash);
    assert_eq!(view.marker(), Marker::Braille);

    press_m(&dash, &mut view);
    press_m(&dash, &mut view);
    assert_eq!(view.marker(), Marker::HalfBlock);
    drive(&mut dash, &view).await;
    assert_eq!(
        points(&source),
        want(50, 100, 100),
        "The half block marker holds one column of dots in each cell. The \
         panel that states braille keeps its 100 points."
    );
}

/// The program passes the marker of its view to the runtime on each wake. A
/// view that starts with the marker of the file finds the runtime in the same
/// state. The call must then start no set of queries.
#[tokio::test]
async fn the_first_wake_of_a_program_that_starts_with_the_marker_of_the_file_starts_no_set_of_queries()
 {
    let (mut dash, source) = ready(&text("marker = \"block\"", "", "")).await;
    let view = view_of(&dash);
    dash.set_marker(view.marker());
    assert!(
        !dash.is_refreshing(),
        "An equal marker must start no set of queries."
    );
    assert!(source.take().is_empty());
}

#[tokio::test]
async fn the_key_m_goes_from_a_marker_that_the_file_states_to_the_next_one() {
    let (dash, _source) = ready(&text("marker = \"line\"", "", "")).await;
    let mut view = view_of(&dash);
    assert_eq!(view.marker(), Marker::Line);
    press_m(&dash, &mut view);
    assert_eq!(view.marker(), Marker::HeavyLine);
    press_m(&dash, &mut view);
    assert_eq!(view.marker(), Marker::Braille);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_full_screen_asks_with_the_marker_of_the_panel_that_fills_the_area() {
    let (mut dash, source) = ready(&text("", "marker = \"block\"", "")).await;
    let mut view = view_of(&dash);

    let snapshot = dash.snapshot();
    view.select(LINED);
    let full = full_screen_key(Key::Char('z'), LINED, dash.dashboard(), &snapshot)
        .expect("The key z must take the panel.");
    dash.set_full_screen(full);
    drive(&mut dash, &view).await;
    assert_eq!(
        source.take(),
        vec![Asked {
            expr: "lined".to_string(),
            points: 100,
            span: WINDOW_MS,
        }],
        "The panel with the block marker holds 100 cells on the full screen."
    );

    dash.set_full_screen(Some(DOTTED));
    drive(&mut dash, &view).await;
    assert_eq!(
        source.take(),
        vec![Asked {
            expr: "dotted".to_string(),
            points: 200,
            span: WINDOW_MS,
        }],
        "The braille panel holds 100 cells on the full screen."
    );
}

/// Returns the point limit and the span of the request of a chart with a
/// round step, whose plot holds `dots` columns of dots.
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

/// A chart with a round step asks for the time that its plot shows. The plot
/// holds 48 cells inside the border and no label column. The panel with the
/// block marker therefore holds 48 columns of dots, and the braille panel holds
/// 96.
#[tokio::test(flavor = "multi_thread")]
async fn a_round_step_counts_the_columns_of_dots_with_the_marker_of_the_panel() {
    let both = "step = \"round\"\naxis = \"inside\"";
    let (mut dash, source) = ready(&text("", "marker = \"block\"", both)).await;
    dash.refresh();
    settle(&dash).await;
    let asked = source.take();
    let of = |expr: &str| {
        let found = asked.iter().find(|asked| asked.expr == expr).unwrap();
        (found.points, found.span)
    };
    assert_eq!(of("dotted"), round_request(100, 96));
    assert_eq!(of("lined"), round_request(50, 48));
    assert_ne!(
        of("lined"),
        round_request(50, 96),
        "The count of the columns must follow the marker of the panel."
    );
}

/// Returns the text of the cells of one rectangle of the buffer.
fn text_of(buf: &Buffer, area: Rect) -> String {
    let mut out = String::new();
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            out.push_str(buf[(x, y)].symbol());
        }
    }
    out
}

/// Returns the screen of the dashboard text, drawn by this view.
async fn screen(text: &str, view: &DashboardView) -> Buffer {
    let (dash, _source) = ready(text).await;
    let area = Rect::new(0, 0, 100, 24);
    let mut buf = Buffer::empty(area);
    view.render(dash.dashboard(), &dash.snapshot(), area, &mut buf);
    buf
}

const LEFT: Rect = Rect::new(0, 0, 50, 8);
const RIGHT: Rect = Rect::new(50, 0, 50, 8);

fn has_braille(text: &str) -> bool {
    text.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
}

fn has_heavy_line(text: &str) -> bool {
    text.chars().any(|c| "━┃┏┓┗┛".contains(c))
}

fn has_block(text: &str) -> bool {
    text.chars().any(|c| ('\u{2581}'..='\u{2588}').contains(&c))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_panel_that_states_a_marker_draws_it_whatever_the_view_holds() {
    let file = text("", "marker = \"heavy line\"", "");
    for marker in [Marker::Braille, Marker::Block, Marker::Line] {
        let view = DashboardView::new().with_marker(marker);
        let buf = screen(&file, &view).await;
        let right = text_of(&buf, RIGHT);
        assert!(
            has_heavy_line(&right),
            "The panel draws its heavy line when the view holds {marker:?}."
        );
        assert!(!has_braille(&right), "{marker:?}");
        let left = text_of(&buf, LEFT);
        assert!(
            !has_heavy_line(&left),
            "The panel that states no marker draws no heavy line. {marker:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_panel_that_states_no_marker_draws_the_marker_of_the_view() {
    let file = text("", "marker = \"heavy line\"", "");
    let buf = screen(&file, &DashboardView::new()).await;
    assert!(has_braille(&text_of(&buf, LEFT)));
    let buf = screen(&file, &DashboardView::new().with_marker(Marker::Block)).await;
    let left = text_of(&buf, LEFT);
    assert!(has_block(&left), "The block marker draws bar characters.");
    assert!(!has_braille(&left));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dashboard_that_states_no_marker_draws_the_screen_of_before() {
    // Both screens read one snapshot. A chart puts each point on a grid of
    // time, and the grid moves with the clock. Two runtimes that start at two
    // moments could draw two grids, so the test asks one runtime for the
    // answer. The two dashboards hold the same panels in the same places.
    let plain = text("", "", "");
    let braille = text("marker = \"braille\"", "", "");
    let (dash, _source) = ready(&plain).await;
    let snapshot = dash.snapshot();
    let area = Rect::new(0, 0, 100, 24);
    let draw = |text: &str, view: &DashboardView| {
        let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        let mut buf = Buffer::empty(area);
        view.render(&dashboard, &snapshot, area, &mut buf);
        buf
    };
    let one = draw(&plain, &DashboardView::new());
    let two = draw(&braille, &view_of_text(&braille));
    assert_eq!(one, two, "A stated braille marker is the default marker.");
    assert!(has_braille(&text_of(&one, LEFT)));
    assert!(has_braille(&text_of(&one, RIGHT)));
}

/// Returns the view that a program makes for the dashboard text.
fn view_of_text(text: &str) -> DashboardView {
    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    DashboardView::new().with_marker(dashboard.marker_in_effect())
}

#[tokio::test(flavor = "multi_thread")]
async fn the_top_level_marker_reaches_the_charts_of_the_screen() {
    let file = text("marker = \"heavy line\"", "", "");
    let buf = screen(&file, &view_of_text(&file)).await;
    assert!(has_heavy_line(&text_of(&buf, LEFT)));
    assert!(has_heavy_line(&text_of(&buf, RIGHT)));
}

/// Returns the text of a dashboard of one strip panel that states the marker
/// `line`. The panel spans 100 cells and holds two charts of one target each.
/// The argument `panel` holds more lines of the panel. The argument `ram`
/// holds the lines of the first chart.
fn strip_text(panel: &str, ram: &str) -> String {
    format!(
        r#"
title = "marker"
[source.s]
kind = "test"

[time]
from = "now-235s"
to = "now"

[[panel]]
title = "memory"
kind = "strip"
marker = "line"
{panel}
grid = {{ x = 0, y = 0, w = 24, h = 8 }}
[[panel.target]]
name = "ram"
source = "s"
expr = "ram"
[[panel.target]]
name = "swap"
source = "s"
expr = "swap"

[[panel.chart]]
title = "ram"
targets = ["ram"]
{ram}
[[panel.chart]]
title = "swap"
targets = ["swap"]
"#
    )
}

/// A stacked chart draws with braille in place of a line marker, so its panel
/// asks for the points of braille (ADR 0210 in `docs/contributor/adr`).
#[tokio::test]
async fn a_stacked_panel_asks_for_the_points_of_braille_while_the_marker_is_a_line() {
    let file = text("", "stack_series = true", "");
    let (mut dash, source) = ready(&file).await;
    let mut view = view_of(&dash);
    for _ in 0..4 {
        press_m(&dash, &mut view);
    }
    for marker in [Marker::Line, Marker::HeavyLine] {
        assert_eq!(view.marker(), marker);
        drive(&mut dash, &view).await;
        source.take();
        dash.refresh();
        settle(&dash).await;
        assert_eq!(
            points(&source),
            want(50, 100, 100),
            "The chart that does not stack asks for the points of {marker:?}."
        );
        press_m(&dash, &mut view);
    }
}

#[tokio::test]
async fn a_round_step_of_a_stacked_panel_counts_the_columns_of_dots_of_braille() {
    let both = "step = \"round\"\naxis = \"inside\"";
    let (mut dash, source) = ready(&text("marker = \"line\"", "stack_series = true", both)).await;
    dash.refresh();
    settle(&dash).await;
    let asked = source.take();
    let of = |expr: &str| {
        let found = asked.iter().find(|asked| asked.expr == expr).unwrap();
        (found.points, found.span)
    };
    assert_eq!(of("dotted"), round_request(50, 48));
    assert_eq!(of("lined"), round_request(100, 96));
}

/// The charts of a strip share one grid of time. One chart that stacks gives
/// the grid of braille to each chart, so each query asks for those points.
#[tokio::test]
async fn a_strip_with_a_stack_asks_for_the_points_of_braille_while_the_marker_is_a_line() {
    let round = "step = \"round\"\naxis = \"inside\"";
    for (panel, ram, budget, dots) in [
        ("", "", 100, 0),
        ("", "stack_series = true", 200, 0),
        ("", "stack_series = false", 100, 0),
        (round, "", 100, 98),
        (round, "stack_series = true", 200, 196),
    ] {
        let (mut dash, source) = ready(&strip_text(panel, ram)).await;
        dash.refresh();
        settle(&dash).await;
        let want = if dots == 0 {
            (budget, WINDOW_MS)
        } else {
            round_request(budget, dots)
        };
        let asked = source.take();
        assert_eq!(asked.len(), 2);
        for asked in asked {
            assert_eq!((asked.points, asked.span), want, "{panel} {ram} {asked:?}");
        }
    }
}

#[tokio::test]
async fn a_stacked_panel_draws_braille_beside_a_panel_that_draws_the_line_of_the_dashboard() {
    let file = text("marker = \"heavy line\"", "stack_series = true", "");
    let buf = screen(&file, &view_of_text(&file)).await;
    let (left, right) = (text_of(&buf, LEFT), text_of(&buf, RIGHT));
    assert!(has_heavy_line(&left) && !has_braille(&left));
    assert!(has_braille(&right) && !has_heavy_line(&right));
}
