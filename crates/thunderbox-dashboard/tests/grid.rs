//! Tests for the panel of the kind `grid`, from the TOML text to the screen.
//!
//! A grid panel draws one cell of small parts for each value of a label. These
//! tests drive a whole [`DashboardRuntime`], so they cover each step between the
//! text of the file and the characters on the screen. ADR 0106 in
//! `docs/contributor/adr` records the rules.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use thunderbox_core::{
    Dashboard, Field, FieldConfig, Frame, Query, QueryRequest, Result, TimeRange,
};
use thunderbox_dashboard::{DashboardRuntime, DashboardView, Key, PanelState, Snapshot};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};
use thunderbox_source_sysinfo::SysinfoSource;
use thunderbox_source_testdata::TestData;
use thunderbox_widgets::{Marker, Theme};

mod common;

use common::settle;

/// The example of the user, with one change. The first target reads the query
/// `cpu.cores` and the second target reads the query `temperature.cores`. The
/// grid is 24 columns wide and 4 rows high.
const CORES: &str = r#"
title = "cores"
[source.machine]
kind = "machine"

[[panel]]
title = "core charts"
kind = "grid"
order = "rows"
by = "core"
grid = { x = 0, y = 0, w = 24, h = 4 }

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
[[panel.part.threshold]]
value = 60.0
color = "warning"
[[panel.part.threshold]]
value = 85.0
color = "critical"
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
[[panel.part]]
kind = "chart"
target = "heat"
min = 30.0
max = 100.0
[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
"#;

/// A data source that answers the queries `cpu.cores` and `temperature.cores`
/// as the data source sysinfo does. Each answer holds one series for each of 4
/// cores, with the label `core`. Core `n` holds the load `10 + 20 n` and the
/// temperature `45 + 5 n`, and each number stays the same for every moment.
struct Machine;

#[async_trait]
impl DataSource for Machine {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("machine", "Machine")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let (base, step, unit) = match req.query.expr.as_str() {
            "cpu.cores" => (10.0, 20.0, "percent"),
            _ => (45.0, 5.0, "celsius"),
        };
        let mut fields = vec![Field::time("time", vec![0, 1000, 2000, 3000])];
        for core in 0..4 {
            let level = base + step * f64::from(core);
            fields.push(
                Field::f64("value", vec![Some(level); 4])
                    .with_label("core", core.to_string())
                    .with_config(FieldConfig {
                        unit: Some(unit.into()),
                        ..Default::default()
                    }),
            );
        }
        Ok(vec![Frame::named(req.query.expr, fields)])
    }
}

/// Runs the queries of a dashboard and returns the state of its one panel.
async fn answer(text: &str, sources: Registry) -> (Dashboard, Arc<Snapshot>) {
    let dashboard = Dashboard::from_toml(text).expect("The test dashboard must be correct.");
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    (dashboard, runtime.snapshot())
}

/// Draws a dashboard and returns the buffer.
fn draw(dashboard: &Dashboard, snapshot: &Snapshot, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(dashboard, snapshot, area, &mut buf);
    buf
}

/// Returns the text of each row of a buffer.
fn rows(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

#[tokio::test]
async fn the_example_of_the_file_draws_one_cell_for_each_core() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    assert!(
        matches!(snapshot.panel(0), PanelState::Ready(_)),
        "The panel must hold an answer."
    );
    let buf = draw(&dashboard, &snapshot, 110, 6);
    let lines = rows(&buf);
    let dump = lines.join("\n");
    assert!(lines[1].contains("C0"), "{dump}");
    assert!(lines[1].contains("10%"), "The load of core 0. {dump}");
    assert!(
        lines[1].contains("45°C"),
        "The temperature of core 0. {dump}"
    );
    assert!(
        lines[1].contains("C1") && lines[1].contains("30%"),
        "{dump}"
    );
    assert!(
        lines[1].contains("C3") && lines[1].contains("70%"),
        "{dump}"
    );
    assert!(
        lines[1].contains("60°C"),
        "The temperature of core 3. {dump}"
    );
}

#[tokio::test]
async fn a_chart_of_the_example_takes_the_threshold_colour_of_its_core() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 6);
    let theme = Theme::default();
    // Each cell holds two charts. A run of braille characters is one chart.
    let mut runs: Vec<Color> = Vec::new();
    let mut inside = false;
    for x in 0..110 {
        let symbol = buf[(x, 1)].symbol();
        let braille = !symbol.is_empty()
            && symbol
                .chars()
                .all(|c| ('\u{2800}'..='\u{28ff}').contains(&c));
        if braille && !inside {
            runs.push(buf[(x, 1)].fg);
        }
        inside = braille;
    }
    assert_eq!(runs.len(), 8, "Four cells hold two charts each. {runs:?}");
    let warning = theme.threshold_color("warning").unwrap();
    // The loads are 10, 30, 50, and 70. Only the load 70 reaches 60.
    assert_eq!(
        runs[0],
        theme.series_color(0),
        "Load 10 reaches no threshold."
    );
    assert_eq!(
        runs[2],
        theme.series_color(0),
        "Load 30 reaches no threshold."
    );
    assert_eq!(
        runs[4],
        theme.series_color(0),
        "Load 50 reaches no threshold."
    );
    assert_eq!(runs[6], warning, "Load 70 reaches the threshold 60.");
    // The charts of the temperature state no threshold.
    for heat in [1, 3, 5, 7] {
        assert_eq!(runs[heat], theme.series_color(1), "Chart {heat}.");
    }
}

#[tokio::test]
async fn the_order_columns_fills_the_height_of_the_panel_first() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES.replace("order = \"rows\"", "order = \"columns\"");
    let (dashboard, snapshot) = answer(&text, sources).await;
    // The panel holds 2 inner rows, so 4 cells fill 2 columns of 2 cells.
    let buf = draw(&dashboard, &snapshot, 110, 4);
    let lines = rows(&buf);
    let dump = lines.join("\n");
    assert!(
        lines[1].contains("C0") && lines[1].contains("C2"),
        "The first row holds the cells 0 and 2. {dump}"
    );
    assert!(
        lines[2].contains("C1") && lines[2].contains("C3"),
        "The second row holds the cells 1 and 3. {dump}"
    );
}

#[tokio::test]
async fn the_order_rows_fills_the_width_of_the_panel_first() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 4);
    let lines = rows(&buf);
    let dump = lines.join("\n");
    assert!(
        ["C0", "C1", "C2", "C3"]
            .iter()
            .all(|name| lines[1].contains(name)),
        "The first row holds the four cells. {dump}"
    );
}

#[tokio::test]
async fn the_field_columns_sets_the_count_of_columns() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES.replace("by = \"core\"", "by = \"core\"\ncolumns = 2");
    let (dashboard, snapshot) = answer(&text, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 6);
    let lines = rows(&buf);
    let dump = lines.join("\n");
    assert!(
        lines[1].contains("C0") && lines[1].contains("C1") && !lines[1].contains("C2"),
        "Two columns put 2 cells in the first row. {dump}"
    );
    assert!(lines[2].contains("C2") && lines[2].contains("C3"), "{dump}");
}

#[tokio::test]
async fn a_grid_over_the_data_source_testdata_draws_the_text_of_a_temperature() {
    // The data source testdata holds no query `cpu.cores`. The test therefore
    // reads the query `temperature.cores` for both targets.
    let text = CORES
        .replace("expr = \"cpu.cores\"", "expr = \"temperature.cores\"")
        .replace("kind = \"machine\"", "kind = \"testdata\"");
    let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(4)));
    let (dashboard, snapshot) = answer(&text, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 6);
    let lines = rows(&buf);
    let dump = lines.join("\n");
    assert!(
        lines[1].contains("°C"),
        "The value of a temperature ends in °C. {dump}"
    );
    assert!(lines[1].contains("C3"), "{dump}");
}

#[test]
fn a_frame_of_a_named_target_carries_the_name_to_the_grid() {
    // The view reads `Frame::target`. A frame with no name joins no part.
    let dashboard = Dashboard::from_toml(CORES).unwrap();
    let mut frame = Frame::new(vec![
        Field::time("time", vec![0, 1000]),
        Field::f64("value", vec![Some(50.0), Some(50.0)]).with_label("core", "0"),
    ]);
    let mut snapshot = Snapshot::loading(1, TimeRange::default());
    snapshot.panels[0] = PanelState::Ready(Arc::new(vec![frame.clone()]));
    let without = rows(&draw(&dashboard, &snapshot, 110, 4)).join("\n");
    assert!(
        !without.contains("50%"),
        "A frame with no target name joins no part. {without}"
    );
    frame.target = Some("load".into());
    snapshot.panels[0] = PanelState::Ready(Arc::new(vec![frame]));
    let with = rows(&draw(&dashboard, &snapshot, 110, 4)).join("\n");
    assert!(with.contains("50%"), "{with}");
}

#[test]
fn a_query_of_a_target_keeps_the_source_and_the_text() {
    // The name of a target belongs to the panel. It never reaches the data
    // source, so the query holds the source and the text alone.
    let dashboard = Dashboard::from_toml(CORES).unwrap();
    let query = dashboard.panels[0].targets[0].to_query(&Default::default());
    assert_eq!(
        query,
        Query {
            source: "machine".into(),
            expr: "cpu.cores".into()
        }
    );
}

/// The file `dashboards/grid.toml` is the file of the how-to guide. The data
/// source sysinfo answers it with the cores of the machine that runs the test.
/// The test cannot state the numbers, so it reads the parts that each machine
/// draws: the label of the first core, and the sign of the load.
#[tokio::test]
async fn the_dashboard_file_of_the_guide_draws_the_cores_of_this_machine() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../dashboards/grid.toml");
    let text = std::fs::read_to_string(path).expect("The test must read the file.");
    let sources = Registry::new().with("machine", Arc::new(SysinfoSource::new()));
    let (dashboard, snapshot) = answer(&text, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 12);
    let dump = rows(&buf).join("\n");
    assert!(
        dump.contains("C0"),
        "The grid must draw the first core. {dump}"
    );
    assert!(dump.contains('%'), "The grid must draw the load. {dump}");
}

#[tokio::test]
async fn the_grid_draws_the_marker_of_the_view() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    let area = Rect::new(0, 0, 110, 6);
    let mut buf = Buffer::empty(area);
    DashboardView::new()
        .with_marker(Marker::Block)
        .render(&dashboard, &snapshot, area, &mut buf);
    let line = rows(&buf)[1].clone();
    assert!(
        line.chars().any(|c| ('\u{2581}'..='\u{2588}').contains(&c)),
        "The marker block draws bar characters. {line}"
    );
    assert!(
        !line.chars().any(|c| ('\u{2800}'..='\u{28ff}').contains(&c)),
        "The marker block draws no braille character. {line}"
    );
}

/// A dashboard of a stat panel and a grid panel, one above the other.
const TWO_PANELS: &str = r#"
title = "two"
[[panel]]
title = "one"
kind = "stat"
grid = { x = 0, y = 0, w = 24, h = 4 }
[[panel.target]]
source = "machine"
expr = "cpu.cores"

[[panel]]
title = "cores"
kind = "grid"
by = "core"
grid = { x = 0, y = 4, w = 24, h = 4 }
[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
"#;

#[tokio::test]
async fn the_selection_moves_to_the_grid_and_the_border_changes_colour() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(TWO_PANELS, sources).await;
    let theme = Theme::default();
    let mut view = DashboardView::new();
    let area = Rect::new(0, 0, 40, 16);
    let corner = |view: &DashboardView| {
        let mut buf = Buffer::empty(area);
        view.render(&dashboard, &snapshot, area, &mut buf);
        // The grid starts at the middle of the screen, at row 8.
        buf[(0, 8)].fg
    };
    assert_eq!(corner(&view), theme.border.fg.unwrap(), "Not selected.");
    assert!(
        view.handle_key(Key::Tab, &dashboard, &snapshot)
            .is_consumed()
    );
    assert_eq!(view.selected(), 1);
    assert_eq!(
        corner(&view),
        theme.border_focused.fg.unwrap(),
        "The grid is selected."
    );
}

#[tokio::test]
async fn a_grid_that_states_no_order_fills_its_rows_first() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES.replace("order = \"rows\"\n", "");
    let (dashboard, snapshot) = answer(&text, sources).await;
    let lines = rows(&draw(&dashboard, &snapshot, 110, 4));
    assert!(
        ["C0", "C1", "C2", "C3"]
            .iter()
            .all(|name| lines[1].contains(name)),
        "The first row holds the four cells. {lines:?}"
    );
}
