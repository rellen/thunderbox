//! Tests of the groups of a chart, from the TOML text to the screen.
//!
//! A time series panel that states `group_by` draws one group of its series at
//! a time, and the person chooses the group from a menu. These tests drive a
//! whole [`DashboardRuntime`] and draw the panel through [`DashboardView`].
//! ADR 0169 in `docs/contributor/adr` states the rules.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, QueryRequest, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView, Key};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

use common::settle;

/// A data source of two made-up interfaces, `eth0` and `wlan0`.
///
/// The query `rx` returns the sum of the bytes that both interfaces received.
/// The query `rx.each` returns one series for each interface, with the label
/// `interface`. The queries `tx` and `tx.each` do the same for the
/// bytes that the interfaces sent. The interface `eth0` leaves the answer
/// while the field `eth0_gone` holds `true`.
#[derive(Default)]
struct Interfaces {
    eth0_gone: AtomicBool,
}

impl Interfaces {
    /// Returns the rate of each interface that the answer holds now, in bytes
    /// in each second.
    fn rates(&self, sent: bool) -> Vec<(&'static str, f64)> {
        let scale = if sent { 0.25 } else { 1.0 };
        let mut rates = vec![("wlan0", 2048.0 * scale)];
        if !self.eth0_gone.load(Ordering::SeqCst) {
            rates.insert(0, ("eth0", 1024.0 * scale));
        }
        rates
    }
}

/// Returns a series of 60 points of one value, in bytes in each second.
fn series(name: &str, value: f64) -> Field {
    Field::f64(name, vec![Some(value); 60]).with_config(FieldConfig {
        unit: Some("bytes/s".into()),
        ..FieldConfig::default()
    })
}

#[async_trait]
impl DataSource for Interfaces {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("interfaces", "Interfaces")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let expr = req.query.expr.as_str();
        let rates = self.rates(expr.starts_with("tx"));
        let fields: Vec<Field> = if expr.ends_with(".each") {
            rates
                .iter()
                .map(|(name, rate)| series(name, *rate).with_label("interface", *name))
                .collect()
        } else {
            vec![series(expr, rates.iter().map(|(_, rate)| rate).sum())]
        };
        let mut all = vec![Field::time(
            "time",
            (0..60)
                .map(|i| req.from + (req.to - req.from) * i / 59)
                .collect(),
        )];
        all.extend(fields);
        Ok(vec![Frame::new(all)])
    }
}

/// The end of the fixed window of each dashboard of these tests, in
/// milliseconds after the Unix epoch.
const MOMENT: i64 = 1_764_500_000_000;

/// Returns the text of a dashboard of one diverging chart of the network, in
/// the form of the built-in panel. The text `targets` holds the targets.
fn network(lines: &str, targets: &str) -> String {
    format!(
        r#"
title = "network"
[time]
from = "{from}"
to = "{MOMENT}"
[source.net]
kind = "interfaces"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
legend = "border"
{lines}
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "net"
expr = "rx"
legend = "in"
[[panel.target]]
source = "net"
expr = "tx"
legend = "out"
below = true
{targets}
"#,
        from = MOMENT - 120_000
    )
}

/// The two targets that return one series for each interface.
const EACH: &str = r#"
[[panel.target]]
source = "net"
expr = "rx.each"
legend = "in"
[[panel.target]]
source = "net"
expr = "tx.each"
legend = "out"
below = true
"#;

/// Starts the runtime of the dashboard, and waits for the first answer.
async fn runtime_of(toml: &str, source: Arc<Interfaces>) -> (Dashboard, DashboardRuntime) {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("net", source);
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    (dashboard, runtime)
}

/// Draws the dashboard on 60 by 20 cells, and returns the text of each row.
fn rows_of(view: &DashboardView, dashboard: &Dashboard, runtime: &DashboardRuntime) -> Vec<String> {
    let area = Rect::new(0, 0, 60, 20);
    let mut buf = Buffer::empty(area);
    view.render(dashboard, &runtime.snapshot(), area, &mut buf);
    (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Sends the keys to the view, one at a time, as a program does.
fn press(
    view: &mut DashboardView,
    keys: &[Key],
    dashboard: &Dashboard,
    runtime: &DashboardRuntime,
) {
    for key in keys {
        view.handle_key(*key, dashboard, &runtime.snapshot());
    }
}

#[tokio::test]
async fn a_file_with_group_by_draws_the_screen_of_today_until_the_person_chooses_a_group() {
    let source = Arc::new(Interfaces::default());
    let (grouped, with_groups) = runtime_of(
        &network("group_by = \"interface\"", EACH),
        Arc::clone(&source),
    )
    .await;
    let (plain, without) = runtime_of(&network("", ""), source).await;
    let view = DashboardView::new();
    let rows = rows_of(&view, &grouped, &with_groups);
    assert_eq!(rows, rows_of(&view, &plain, &without));
    assert!(
        rows[0].ends_with("■in     3Ki/s ■out     768/s╮"),
        "The group all draws the two sums. {rows:#?}"
    );
}

#[tokio::test]
async fn the_menu_chooses_a_group_and_the_values_of_that_group_reach_the_border() {
    let source = Arc::new(Interfaces::default());
    let (dashboard, runtime) = runtime_of(&network("group_by = \"interface\"", EACH), source).await;
    let mut view = DashboardView::new();
    press(
        &mut view,
        &[Key::Enter, Key::Down, Key::Down, Key::Enter],
        &dashboard,
        &runtime,
    );
    let rows = rows_of(&view, &dashboard, &runtime);
    assert_eq!(
        rows[0], "╭network · wlan0───────────────■in     2Ki/s ■out     512/s╮",
        "The border must name the group and its values. {rows:#?}"
    );
}

/// Each value of the legend takes the width that ADR 0166 plans from the
/// format, and not the width of the value of the group. The legend of a group
/// therefore stands in the cells of the legend of the group `all`. The axis of
/// values keeps its width as well.
#[tokio::test]
async fn a_group_keeps_the_planned_width_of_each_value_of_the_legend() {
    let source = Arc::new(Interfaces::default());
    let (dashboard, runtime) = runtime_of(&network("group_by = \"interface\"", EACH), source).await;
    let all = rows_of(&DashboardView::new(), &dashboard, &runtime);
    let mut view = DashboardView::new();
    press(
        &mut view,
        &[Key::Enter, Key::Down, Key::Enter],
        &dashboard,
        &runtime,
    );
    let eth0 = rows_of(&view, &dashboard, &runtime);
    let legend = |row: &str| row.chars().position(|c| c == '■');
    assert_eq!(
        legend(&eth0[0]),
        legend(&all[0]),
        "The legend of a group must start where the legend of the group all starts. {all:#?} {eth0:#?}"
    );
    assert!(
        eth0[0].ends_with("■in     1Ki/s ■out     256/s╮"),
        "{eth0:#?}"
    );
    let axis = |rows: &[String]| rows[1].chars().position(|c| c == '│' || c == '┤');
    assert_eq!(
        axis(&eth0[1..]),
        axis(&all[1..]),
        "The value axis keeps its column."
    );
}

#[tokio::test]
async fn a_group_that_leaves_the_answer_gives_the_next_group_until_it_returns() {
    let source = Arc::new(Interfaces::default());
    let (dashboard, mut runtime) = runtime_of(
        &network("group_by = \"interface\"", EACH),
        Arc::clone(&source),
    )
    .await;
    let mut view = DashboardView::new();
    press(
        &mut view,
        &[Key::Enter, Key::Down, Key::Enter],
        &dashboard,
        &runtime,
    );
    assert!(rows_of(&view, &dashboard, &runtime)[0].starts_with("╭network · eth0"));

    source.eth0_gone.store(true, Ordering::SeqCst);
    runtime.refresh();
    settle(&runtime).await;
    let rows = rows_of(&view, &dashboard, &runtime);
    assert!(
        rows[0].starts_with("╭network · wlan0"),
        "The panel must draw the next group. {rows:#?}"
    );

    source.eth0_gone.store(false, Ordering::SeqCst);
    runtime.refresh();
    settle(&runtime).await;
    let rows = rows_of(&view, &dashboard, &runtime);
    assert!(
        rows[0].starts_with("╭network · eth0"),
        "The group of the person returns with its value. {rows:#?}"
    );
}

/// The name of the group and the legend share the top border. The title wins,
/// as ADR 0159 states for a title: the legend takes the room that the title
/// leaves. The legend therefore drops its values, takes its shorter names, and
/// leaves before the title drops a part. The title then drops its padding,
/// takes the name of the group alone, and drops its padding again. ADR 0169 in
/// `docs/contributor/adr` records the order.
#[tokio::test]
async fn the_legend_leaves_the_top_border_before_the_title_drops_the_name_of_the_panel() {
    let source = Arc::new(Interfaces::default());
    let text = network("group_by = \"interface\"", EACH)
        .replace("legend = \"in\"", "legend = [\"in\", \"▼\"]")
        .replace("legend = \"out\"", "legend = [\"out\", \"▲\"]");
    let (dashboard, runtime) = runtime_of(&text, source).await;
    let theme = thunderbox_dashboard::widgets::Theme {
        title_padding: thunderbox_core::TitlePadding::Corners,
        ..Default::default()
    };
    let mut view = DashboardView::new().with_theme(theme);
    press(
        &mut view,
        &[Key::Enter, Key::Down, Key::Enter],
        &dashboard,
        &runtime,
    );
    for (width, border) in [
        (51, "╭─╮network · eth0╭─╮■in     1Ki/s ■out     256/s╭─╮"),
        (50, "╭─╮network · eth0╭───╮■▼     1Ki/s ■▲     256/s╭─╮"),
        (47, "╭─╮network · eth0╭─────────────────╮■in ■out╭─╮"),
        (30, "╭─╮network · eth0╭───╮■▼ ■▲╭─╮"),
        (27, "╭─╮network · eth0╭────────╮"),
        (18, "╭network · eth0──╮"),
        (15, "╭─╮eth0╭──────╮"),
        (8, "╭eth0──╮"),
    ] {
        let area = Rect::new(0, 0, width, 12);
        let mut buf = Buffer::empty(area);
        view.render(&dashboard, &runtime.snapshot(), area, &mut buf);
        let row: String = (0..width).map(|x| buf[(x, 0)].symbol()).collect();
        assert_eq!(row, border, "A panel of {width} cells.");
    }
}
