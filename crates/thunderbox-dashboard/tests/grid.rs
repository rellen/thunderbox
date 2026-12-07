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
///
/// Each answer holds 4 points at an even distance across the range of the
/// request. A small chart puts each point on the column of its moment (ADR
/// 0155 in `docs/contributor/adr`), so each chart then covers its width.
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
        let times = (0..4)
            .map(|i| req.from + (req.to - req.from) * i / 3)
            .collect();
        let mut fields = vec![Field::time("time", times)];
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
    // One inner row holds the four cells in four columns.
    let buf = draw(&dashboard, &snapshot, 110, 3);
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
async fn the_field_border_draws_a_line_between_the_columns_of_the_cells() {
    let sources = || Registry::new().with("machine", Arc::new(Machine));
    let lines_in = |buf: &Buffer| {
        let line = rows(buf)[1].clone();
        let chars: Vec<char> = line.chars().collect();
        chars[1..chars.len() - 1]
            .iter()
            .filter(|c| **c == '│')
            .count()
    };
    let (plain, snapshot) = answer(CORES, sources()).await;
    assert_eq!(lines_in(&draw(&plain, &snapshot, 110, 3)), 0);
    let text = CORES.replace(
        "by = \"core\"\n",
        "by = \"core\"\nborder = { columns = true, join = true }\n",
    );
    let (lined, snapshot) = answer(&text, sources()).await;
    let buf = draw(&lined, &snapshot, 110, 3);
    // Four cells in one row stand in four columns, so three lines stand
    // between them.
    assert_eq!(lines_in(&buf), 3, "{:?}", rows(&buf));
    assert_eq!(
        rows(&buf)[0].chars().filter(|c| *c == '┬').count(),
        3,
        "The key join must reach the top border. {:?}",
        rows(&buf)
    );
}

#[tokio::test]
async fn a_chart_of_the_example_takes_the_threshold_colour_of_its_core() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    let buf = draw(&dashboard, &snapshot, 110, 3);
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
    let buf = draw(&dashboard, &snapshot, 110, 3);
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
    let buf = draw(&dashboard, &snapshot, 110, 3);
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

/// A dashboard of one grid panel. The chart and the value of the load state a
/// gradient with the range 0 to 100.
const GRADIENT_CORES: &str = r#"
title = "cores"
[source.machine]
kind = "machine"

[[panel]]
title = "core charts"
kind = "grid"
by = "core"
grid = { x = 0, y = 0, w = 24, h = 6 }

[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"

[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
gradient = true
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
min = 0.0
max = 100.0
gradient = true
"#;

#[tokio::test]
async fn a_gradient_of_a_part_colours_the_chart_and_the_value_of_each_core() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(GRADIENT_CORES, sources).await;
    let buf = draw(&dashboard, &snapshot, 60, 6);
    // The loads are 10, 30, 50, and 70. The default gradient has 3 equal bands
    // of the range 0 to 100.
    let want = [Color::Green, Color::Green, Color::Yellow, Color::Red];
    for (core, color) in want.into_iter().enumerate() {
        let y = u16::try_from(core).unwrap() + 1;
        let percent = (0..60).find(|x| buf[(*x, y)].symbol() == "%").unwrap();
        // The sign `%` is the unit, and it keeps the style of plain text. The
        // digit before it holds the colour of the number.
        assert_eq!(buf[(percent - 1, y)].fg, color, "The value of core {core}.");
        let chart = (0..percent)
            .find(|x| {
                ('\u{2801}'..='\u{28ff}').contains(&buf[(*x, y)].symbol().chars().next().unwrap())
            })
            .expect("The chart must draw a dot.");
        assert_eq!(buf[(chart, y)].fg, color, "The chart of core {core}.");
    }
}

#[tokio::test]
async fn the_grid_draws_the_marker_of_the_view() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(CORES, sources).await;
    let area = Rect::new(0, 0, 110, 3);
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
    let lines = rows(&draw(&dashboard, &snapshot, 110, 3));
    assert!(
        ["C0", "C1", "C2", "C3"]
            .iter()
            .all(|name| lines[1].contains(name)),
        "The first row holds the four cells. {lines:?}"
    );
}

/// Returns the dashboard text of the example, with `extra` after the field
/// `by`, and the source testdata. Both targets read `temperature.cores`.
fn testdata_text(extra: &str) -> String {
    CORES
        .replace("expr = \"cpu.cores\"", "expr = \"temperature.cores\"")
        .replace("kind = \"machine\"", "kind = \"testdata\"")
        .replace("by = \"core\"", &format!("by = \"core\"\n{extra}"))
}

/// Returns the labels `C0`, `C1`, and the like of a row, in order.
fn labels_of(line: &str) -> Vec<String> {
    line.trim_matches('│')
        .split_whitespace()
        .filter(|w| w.starts_with('C') && w[1..].chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

#[tokio::test]
async fn eight_cells_in_a_panel_of_four_rows_take_two_columns_and_in_two_rows_four() {
    for order in ["rows", "columns"] {
        let text = testdata_text("").replace("order = \"rows\"", &format!("order = \"{order}\""));
        let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(8)));
        let (dashboard, snapshot) = answer(&text, sources).await;
        // A panel of 6 rows holds 4 inner rows.
        let tall = rows(&draw(&dashboard, &snapshot, 110, 6));
        let first: Vec<Vec<String>> = (1..5).map(|y| labels_of(&tall[y])).collect();
        let expected: Vec<Vec<&str>> = if order == "rows" {
            vec![
                vec!["C0", "C1"],
                vec!["C2", "C3"],
                vec!["C4", "C5"],
                vec!["C6", "C7"],
            ]
        } else {
            vec![
                vec!["C0", "C4"],
                vec!["C1", "C5"],
                vec!["C2", "C6"],
                vec!["C3", "C7"],
            ]
        };
        assert_eq!(first, expected, "{order} {tall:?}");
        // A panel of 4 rows holds 2 inner rows.
        let flat = rows(&draw(&dashboard, &snapshot, 110, 4));
        let first: Vec<Vec<String>> = (1..3).map(|y| labels_of(&flat[y])).collect();
        let expected: Vec<Vec<&str>> = if order == "rows" {
            vec![vec!["C0", "C1", "C2", "C3"], vec!["C4", "C5", "C6", "C7"]]
        } else {
            vec![vec!["C0", "C2", "C4", "C6"], vec!["C1", "C3", "C5", "C7"]]
        };
        assert_eq!(first, expected, "{order} {flat:?}");
    }
}

#[tokio::test]
async fn the_field_columns_reads_a_table_with_a_min_and_a_max() {
    for (limit, tall, in_first_row) in [
        ("columns = { min = 3 }", 6, 3),
        ("columns = { max = 2 }", 3, 2),
        ("columns = { min = 1, max = 4 }", 3, 4),
        ("columns = 2", 6, 2),
    ] {
        let sources = Registry::new().with("machine", Arc::new(Machine));
        let text = CORES.replace("by = \"core\"", &format!("by = \"core\"\n{limit}"));
        let (dashboard, snapshot) = answer(&text, sources).await;
        let lines = rows(&draw(&dashboard, &snapshot, 110, tall));
        assert_eq!(
            labels_of(&lines[1]).len(),
            in_first_row,
            "{limit} {lines:?}"
        );
    }
}

#[tokio::test]
async fn the_field_rows_reads_a_table_and_limits_the_rows() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES.replace("by = \"core\"", "by = \"core\"\nrows = { max = 1 }");
    let (dashboard, snapshot) = answer(&text, sources).await;
    // The panel holds 4 inner rows, and the limit keeps one row of 4 cells.
    let lines = rows(&draw(&dashboard, &snapshot, 110, 6));
    assert_eq!(labels_of(&lines[1]).len(), 4, "{lines:?}");
    assert!(labels_of(&lines[2]).is_empty(), "{lines:?}");
}

#[tokio::test]
async fn a_limit_that_cannot_hold_every_cell_draws_the_note_in_the_last_row() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES.replace("by = \"core\"", "by = \"core\"\ncolumns = { max = 1 }");
    let (dashboard, snapshot) = answer(&text, sources).await;
    let lines = rows(&draw(&dashboard, &snapshot, 110, 4));
    assert_eq!(labels_of(&lines[1]), vec!["C0"], "{lines:?}");
    assert!(lines[2].contains("3 cells do not fit."), "{lines:?}");
}

#[tokio::test]
async fn a_part_that_states_a_flex_or_a_width_draws_in_the_view() {
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let text = CORES
        .replace(
            "kind = \"chart\"\ntarget = \"load\"",
            "kind = \"chart\"\ntarget = \"load\"\nflex = 3",
        )
        .replace(
            "kind = \"chart\"\ntarget = \"heat\"",
            "kind = \"chart\"\ntarget = \"heat\"\nwidth = 5",
        );
    let (dashboard, snapshot) = answer(&text, sources).await;
    let lines = rows(&draw(&dashboard, &snapshot, 110, 3));
    let first = &lines[1];
    // The widths of the parts are the work of the widgets tests. This test
    // shows that a file with both fields loads and draws every cell.
    assert!(first.contains("45°C"), "{first}");
    assert_eq!(labels_of(first).len(), 4, "{first}");
}

#[tokio::test]
async fn a_chart_with_the_smallest_width_0_lets_the_other_chart_stay_in_a_narrow_cell() {
    let one_column = CORES.replace("by = \"core\"", "by = \"core\"\ncolumns = { max = 1 }");
    let shrinking = one_column.replace(
        "kind = \"chart\"\ntarget = \"heat\"",
        "kind = \"chart\"\ntarget = \"heat\"\nmin_width = 0",
    );
    let has_chart = |line: &str| line.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
    // The terminal is 24 cells wide, so a cell is 22 cells wide. Five parts at
    // the smallest width need 23 cells, and the same parts need 18 cells when
    // the chart of the temperature can shrink to nothing.
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(&one_column, sources).await;
    let lines = rows(&draw(&dashboard, &snapshot, 24, 4));
    assert!(!has_chart(&lines[1]), "{lines:?}");
    assert!(lines[1].contains("C0"), "{lines:?}");
    let sources = Registry::new().with("machine", Arc::new(Machine));
    let (dashboard, snapshot) = answer(&shrinking, sources).await;
    let lines = rows(&draw(&dashboard, &snapshot, 24, 4));
    assert!(has_chart(&lines[1]), "{lines:?}");
    assert!(lines[1].contains("45°C"), "{lines:?}");
}
