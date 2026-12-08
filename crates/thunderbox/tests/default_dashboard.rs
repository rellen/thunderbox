//! Tests for the dashboard that the program holds inside itself.
//!
//! A person who runs `cargo run -p thunderbox` reads this dashboard. The names of
//! its series therefore reach that person, and not a test. These tests read
//! those names back from the real data source of this machine.

use std::sync::Arc;
use std::time::Duration;

use thunderbox_core::GridOrder;
use thunderbox_core::{Dashboard, Field, Gradient, GridBorder, Limit, PanelKind, PartKind, Values};
use thunderbox_dashboard::{DashboardRuntime, PanelState, Snapshot};
use thunderbox_source::Registry;
use thunderbox_source_sysinfo::SysinfoSource;

/// The dashboard that the program holds inside itself.
const DEFAULT_DASHBOARD: &str = include_str!("../src/default.toml");

/// Waits until the set of queries that runs now has finished.
///
/// A set of queries is the whole group of queries that one refresh sends. The
/// helper reads the channel of the runtime, so it never returns on an answer of
/// the set of queries before.
async fn settle(runtime: &DashboardRuntime) {
    let mut rx = runtime.subscribe();
    let wait = async {
        while rx.borrow_and_update().is_refreshing() {
            rx.changed()
                .await
                .expect("The runtime must hold the channel.");
        }
    };
    tokio::time::timeout(Duration::from_secs(5), wait)
        .await
        .expect("The queries did not answer in time.");
}

/// Returns the name that every column of numbers in one panel shows.
fn names(snapshot: &Snapshot, panel: usize) -> Vec<String> {
    let PanelState::Ready(frames) = snapshot.panel(panel) else {
        panic!("The panel must hold an answer. {:?}", snapshot.panel(panel));
    };
    frames
        .iter()
        .flat_map(|f| f.numeric_fields())
        .map(Field::display_name)
        .collect()
}

/// Returns the first name of the field `legend` of a target, or `None` when
/// the target states no field. The first name is the name of the series.
fn first_legend_name(target: &thunderbox_core::Target) -> Option<&str> {
    target.legend.as_deref()?.first().map(String::as_str)
}

/// Returns the answer of the default dashboard, over the real data source of
/// this machine.
async fn answer() -> Arc<Snapshot> {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let sources = Registry::new().with("machine", Arc::new(SysinfoSource::new()));
    let runtime = DashboardRuntime::new(dashboard, sources, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    settle(&runtime).await;
    runtime.snapshot()
}

/// The sysinfo data source attaches a label to each series of the signal
/// `cpu.cores`. The table of the cores names each series with the pattern
/// `C{{core}}`, so its names read `C0`, `C1`, and one name for each other core.
/// The grid `cores` states no pattern on its target. Its names are the short
/// names `0`, `1`, and one name for each other core. Its label part builds the
/// text `C0`, `C1`, and the like from the label `core`.
///
/// The store of that data source orders its names by the text, so a machine of
/// ten cores or more once drew `C0, C1, C10, C11, C2`. It now draws the cores in
/// the order of their position, and this test reads that order back for both
/// panels. The grid takes the order of its cells from this order.
///
/// The table of the cores states a pattern, and a pattern overwrites the name
/// of a column. This test therefore covers a target that states one. The test
/// `a_target_of_the_sysinfo_data_source_that_states_no_pattern_keeps_the_short_name`
/// in `thunderbox-dashboard` covers a target that states none.
#[tokio::test]
async fn the_default_dashboard_names_each_core_by_its_position() {
    let snapshot = answer().await;

    assert_eq!(
        names(&snapshot, 0),
        vec!["cpu"],
        "The panel of the processor draws one series."
    );
    // The panel of the network holds the two sums, and then one series for
    // each direction of each interface that the machine reports. The count of
    // the interfaces depends on the machine, so the test reads the names alone.
    let network = names(&snapshot, 4);
    assert_eq!(
        network[..2],
        ["in", "out"],
        "The panel of the network draws one sum for each direction, and each target names its series."
    );
    assert!(
        network[2..]
            .iter()
            .all(|name| name == "in" || name == "out"),
        "The target of each interface names its series too. {network:?}"
    );

    for (panel, prefix) in [(3, ""), (5, "C")] {
        let cores = names(&snapshot, panel);
        assert!(
            !cores.is_empty(),
            "The machine must report at least one core."
        );
        let expected: Vec<String> = (0..cores.len()).map(|n| format!("{prefix}{n}")).collect();
        assert_eq!(
            cores, expected,
            "This panel names each series after its core, in the order of the position. Panel {panel}."
        );
    }
}

/// The panel `processes` reads the list of the processes of this machine. The
/// process that runs this test is one of them.
///
/// The built-in dashboard takes a list each 2 seconds on a thread, so its
/// first answer holds no row. This test states `processes = "query"` on the
/// data source, so the first answer holds the list. The panel reads the same
/// frame in both modes. ADR 0171 in `docs/contributor/adr` records the modes.
#[tokio::test]
async fn the_panel_of_the_processes_lists_the_process_that_runs_this_test() {
    let dashboard = Dashboard::from_toml(&DEFAULT_DASHBOARD.replace(
        "[source.machine]\nkind = \"sysinfo\"\n",
        "[source.machine]\nkind = \"sysinfo\"\nprocesses = \"query\"\n",
    ))
    .expect("The dashboard must be correct.");
    let source = SysinfoSource::from_declaration(&dashboard.sources["machine"])
        .expect("The declaration must load.");
    let sources = Registry::new().with("machine", Arc::new(source));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let snapshot = runtime.snapshot();
    let index = dashboard
        .panels
        .iter()
        .position(|p| p.title == "processes")
        .expect("The default dashboard must hold the panel of the processes.");
    let PanelState::Ready(frames) = snapshot.panel(index) else {
        panic!("The panel must hold an answer. {:?}", snapshot.panel(index));
    };
    let pid = frames[0]
        .fields
        .iter()
        .find(|f| f.name == "pid")
        .expect("The list must hold the column pid.");
    assert!(pid.config.identifier, "{pid:?}");
    let Values::F64(pids) = &pid.values else {
        panic!("The number of a process is a number. {pid:?}");
    };
    let me = f64::from(std::process::id());
    assert!(
        pids.contains(&Some(me)),
        "The list must hold the process that runs this test."
    );
}

/// The panel `network` states the short form of a count of bytes, so that a
/// label of its axis reads `12.3Mi/s`. The panel `memory` states the short form
/// for its charts of bytes, so a label reads `15.5Gi`. No other panel states a
/// scale or a form, because the other panels leave both to their data source.
#[test]
fn only_the_panels_of_the_network_and_of_the_memory_state_the_short_form_of_a_count_of_bytes() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = ["network", "memory"]
            .contains(&panel.title.as_str())
            .then_some(true);
        assert_eq!(panel.short, expected, "The panel {:?}.", panel.title);
        assert_eq!(panel.scale, None, "The panel {:?}.", panel.title);
    }
}

/// The panel `network` draws a diverging chart. The download draws above the
/// zero line, and the upload draws below it. No other panel diverges, and no
/// chart of the panel `memory` diverges. ADR 0111 in `docs/contributor/adr`
/// records the decision, and ADR 0153 removed the swap traffic from the panel
/// `memory`.
#[test]
fn only_the_network_diverges_with_the_way_out_below_the_zero_line() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        assert_eq!(
            panel.diverges(),
            panel.title == "network",
            "The panel {:?}.",
            panel.title
        );
    }
    let memory = memory_panel(&dashboard);
    let diverging: Vec<&str> = memory
        .charts
        .iter()
        .filter(|chart| chart.fields_in(memory).diverges)
        .map(|chart| chart.title.as_str())
        .collect();
    assert!(diverging.is_empty(), "{diverging:?}");
    let network = dashboard
        .panels
        .iter()
        .find(|panel| panel.title == "network")
        .expect("The default dashboard must hold the panel of the network.");
    let sides: Vec<(&str, Option<bool>)> = network
        .targets
        .iter()
        .map(|target| (target.expr.as_str(), target.below))
        .collect();
    assert_eq!(
        sides,
        vec![
            ("network.rx", None),
            ("network.tx", Some(true)),
            ("network.rx.interfaces", None),
            ("network.tx.interfaces", Some(true)),
        ],
        "The download stays above the line, and the upload draws below it."
    );
}

/// Two panels state the default gradient. The panel `cpu` colours its chart
/// by the height of each cell. The table of the cores colours each number by
/// its value. Each of the two states the range 0 to 100, so the last colour
/// means a load near 100 percent. No other panel states a gradient. The grid
/// `cores` states its gradient in its parts, and the next test reads them.
#[test]
fn the_panels_of_the_processor_and_of_the_cores_state_a_gradient_over_0_to_100() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let with_a_gradient = ["cpu", "the most recent rows for each core"];
    for panel in &dashboard.panels {
        let stated = with_a_gradient.contains(&panel.title.as_str());
        let expected = stated.then(Gradient::default);
        assert_eq!(panel.gradient, expected, "The panel {:?}.", panel.title);
        if stated {
            assert_eq!(
                (panel.min, panel.max),
                (Some(0.0), Some(100.0)),
                "The panel {:?}.",
                panel.title
            );
            assert!(
                panel.thresholds.is_empty(),
                "A gradient decides the colour, so the panel {:?} states no threshold.",
                panel.title
            );
        }
    }
    assert_eq!(dashboard.panels[0].title, "cpu");
}

/// Draws the default dashboard over the data source testdata, with a number of
/// cores. The terminal is 110 cells wide and 31 rows high. That is the area of
/// the `app` scene, which holds 32 rows and gives one row to the status row.
/// The function returns the text of each row.
async fn draw_with_cores(cores: usize) -> Vec<String> {
    draw_with_cores_and_width(cores, 110).await
}

/// Draws the default dashboard as `draw_with_cores` does, in a terminal of
/// `width` cells.
async fn draw_with_cores_and_width(cores: usize, width: u16) -> Vec<String> {
    draw_with_cores_in(cores, width, 31).await
}

/// Draws the default dashboard as `draw_with_cores` does, in a terminal of
/// `width` cells and `height` rows.
async fn draw_with_cores_in(cores: usize, width: u16, height: u16) -> Vec<String> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;
    use thunderbox_source_testdata::TestData;

    // The data source testdata answers the queries of the grid with the same
    // names as sysinfo. It knows no other query of the dashboard, so the text
    // gives each of them a signal of testdata.
    let text = DEFAULT_DASHBOARD
        .replace(
            "[source.machine]\nkind = \"sysinfo\"",
            "[source.machine]\nkind = \"testdata\"",
        )
        .replace("expr = \"cpu\"", "expr = \"random_walk\"")
        .replace("expr = \"memory\"", "expr = \"sine\"")
        .replace("expr = \"network.rx\"", "expr = \"ramp\"")
        .replace("expr = \"network.tx\"", "expr = \"sine\"");
    let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
    let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(cores)));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(ratatui::layout::Size::new(width, height));
    settle(&runtime).await;
    let snapshot = runtime.snapshot();
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Draws the grid `cores` of the default dashboard alone, over the data source
/// testdata, in a terminal of `width` by `height` cells. The panel takes the
/// whole terminal, so its border takes 2 rows and the grid has `height - 2`
/// rows. The function returns the text of each row.
async fn draw_the_grid_cores(cores: usize, width: u16, height: u16) -> Vec<String> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;
    use thunderbox_source_testdata::TestData;

    let text = DEFAULT_DASHBOARD.replace(
        "[source.machine]\nkind = \"sysinfo\"",
        "[source.machine]\nkind = \"testdata\"",
    );
    let mut dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
    dashboard.panels.retain(|p| p.title == "cores");
    assert_eq!(
        dashboard.panels.len(),
        1,
        "The dashboard holds one panel cores."
    );
    dashboard.panels[0].grid = thunderbox_core::GridPos {
        x: 0,
        y: 0,
        w: 24,
        h: 6,
    };
    let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(cores)));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(ratatui::layout::Size::new(width, height));
    settle(&runtime).await;
    let snapshot = runtime.snapshot();
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Returns the labels `C0`, `C1`, and the like of one row, from the left.
fn core_labels(row: &str) -> Vec<String> {
    row.split(|c: char| !c.is_alphanumeric())
        .filter(|word| {
            word.len() > 1 && word.starts_with('C') && word[1..].chars().all(|c| c.is_ascii_digit())
        })
        .map(str::to_string)
        .collect()
}

/// A machine of 10 cores in a grid of 5 rows shows two columns. The cells fill
/// the first column from the top. `C0` to `C4` stand in the first column, and
/// `C5` to `C9` stand in the second. The user asked for this shape.
#[tokio::test]
async fn ten_cores_in_a_grid_of_5_rows_give_two_columns_and_c5_at_the_top_of_the_second() {
    let lines = draw_the_grid_cores(10, 60, 7).await;
    let dump = lines.join("\n");
    let rows: Vec<Vec<String>> = lines[1..6].iter().map(|l| core_labels(l)).collect();
    let expected: Vec<Vec<String>> = (0..5)
        .map(|r| vec![format!("C{r}"), format!("C{}", r + 5)])
        .collect();
    assert_eq!(rows, expected, "{dump}");
    assert!(!dump.contains("do not fit"), "{dump}");
}

/// A machine of 16 cores in a grid of 5 rows shows three columns. The cells do
/// not all fit, so the last row holds the note, and each column keeps 4 cells.
/// The grid shows 12 cores, and the note counts the 4 cores that do not fit.
#[tokio::test]
async fn sixteen_cores_in_a_grid_of_5_rows_give_three_columns_and_a_note_for_4_cells() {
    let lines = draw_the_grid_cores(16, 60, 7).await;
    let dump = lines.join("\n");
    let rows: Vec<Vec<String>> = lines[1..6].iter().map(|l| core_labels(l)).collect();
    let expected: Vec<Vec<String>> = (0..4)
        .map(|r| {
            vec![
                format!("C{r}"),
                format!("C{}", r + 4),
                format!("C{}", r + 8),
            ]
        })
        .chain([vec![]])
        .collect();
    assert_eq!(rows, expected, "{dump}");
    assert!(lines[5].contains("4 cells do not fit."), "{dump}");
}

/// A machine of 4 cores in a grid of 5 rows shows one column. The grid takes
/// the fewest columns that show every cell.
#[tokio::test]
async fn four_cores_in_a_grid_of_5_rows_give_one_column() {
    let lines = draw_the_grid_cores(4, 60, 7).await;
    let dump = lines.join("\n");
    let rows: Vec<Vec<String>> = lines[1..6].iter().map(|l| core_labels(l)).collect();
    let expected: Vec<Vec<String>> = vec![
        vec!["C0".into()],
        vec!["C1".into()],
        vec!["C2".into()],
        vec!["C3".into()],
        vec![],
    ];
    assert_eq!(rows, expected, "{dump}");
}

/// The bar of a cell of the grid `cores` is a bar of the bar gauge panel, and
/// its number follows the bar. A row holds the label, the bar, and a number in
/// percent.
#[tokio::test]
async fn a_cell_of_the_grid_cores_holds_a_label_a_bar_and_a_number_in_percent() {
    let lines = draw_the_grid_cores(4, 60, 7).await;
    let dump = lines.join("\n");
    let row: Vec<char> = lines[1].chars().collect();
    assert!(row[1..3].iter().collect::<String>() == "C0", "{dump}");
    let bar = row.iter().filter(|c| "▏▎▍▌▋▊▉█░".contains(**c)).count();
    assert!(bar >= 4, "The cell must hold a bar. {dump}");
    assert!(
        lines[1].trim_end_matches(['│', ' ']).ends_with('%'),
        "{dump}"
    );
}

/// The grid of the default dashboard shows each core of a machine that has 8 to
/// 16 cores. The grid takes the fewest columns that show every cell, so it
/// holds no note. Each cell holds its two numbers, so a reader sees both a
/// percent and a degree.
#[tokio::test]
async fn the_grid_of_the_default_dashboard_shows_every_core_of_a_machine_of_8_to_16_cores() {
    for cores in 8..=16 {
        let all = draw_with_cores(cores).await;
        let top = all
            .iter()
            .position(|l| l.contains("core charts"))
            .expect("The panel must keep its title.");
        // Only the grid panel holds the rows from its title down. Another panel
        // of the dashboard can hold a note about a series that does not fit.
        let lines = &all[top..];
        let dump = lines.join("\n");
        for core in 0..cores {
            let label = format!("C{core} ");
            assert!(
                lines.iter().any(|l| l.contains(&label)),
                "The grid must show the core {core} of {cores}. {dump}"
            );
        }
        assert!(
            !dump.contains("do not fit") && !dump.contains(" +"),
            "The grid must hold every cell of {cores} cores. {dump}"
        );
        assert!(
            lines.iter().any(|l| l.contains('%')) && lines.iter().any(|l| l.contains("°C")),
            "A cell must show a load and a temperature. {dump}"
        );
    }
}

/// The stacked panel `user+system` stands in the place of the old stat panel
/// `cpu now`: the second panel, at the right of the panel `cpu`. Its two bands
/// show the share of user code at the bottom and the share of system code on top
/// of it. ADR 0150 in `docs/contributor/adr` records the change.
#[test]
fn the_panel_user_and_system_stands_in_the_place_of_the_panel_cpu_now() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let panel = &dashboard.panels[1];
    assert_eq!(panel.title, "user+system");
    assert_eq!(panel.kind, PanelKind::TimeSeries);
    assert_eq!(
        panel.stack_series,
        Some(true),
        "The panel stacks its bands."
    );
    assert_eq!(panel.unit.as_deref(), Some("percent"));
    assert_eq!((panel.min, panel.max), (Some(0.0), Some(100.0)));
    assert_eq!(
        (panel.grid.x, panel.grid.y, panel.grid.w, panel.grid.h),
        (16, 0, 8, 7),
        "The panel takes the place of the panel cpu now."
    );
    let targets: Vec<(&str, Option<&str>)> = panel
        .targets
        .iter()
        .map(|t| (t.expr.as_str(), first_legend_name(t)))
        .collect();
    assert_eq!(
        targets,
        vec![("cpu.user", Some("user")), ("cpu.system", Some("system"))],
        "The user share lies at the bottom, and the system share lies on top."
    );
    assert!(
        dashboard.panels.iter().all(|p| p.title != "cpu now"),
        "The stat panel cpu now leaves the built-in dashboard."
    );
    assert!(
        dashboard.panels.iter().all(|p| p.kind != PanelKind::Stat),
        "No stat panel stays in the built-in dashboard."
    );
}

/// Only the panel `user+system` and the chart `ram` of the panel `memory` stack
/// their series. No other panel and no other chart of the built-in dashboard
/// does.
#[test]
fn only_the_panel_user_and_system_and_the_chart_ram_stack_their_series() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = (panel.title == "user+system").then_some(true);
        assert_eq!(panel.stack_series, expected, "The panel {:?}.", panel.title);
    }
    let memory = memory_panel(&dashboard);
    let stacked: Vec<&str> = memory
        .charts
        .iter()
        .filter(|chart| chart.fields_in(memory).stack_series)
        .map(|chart| chart.title.as_str())
        .collect();
    assert_eq!(stacked, ["ram"]);
}

/// Each panel of the default dashboard stays on the screen of the `app` scene.
/// A panel that the renderer dropped would leave its title out.
#[tokio::test]
async fn each_panel_of_the_default_dashboard_stays_on_a_terminal_of_110_by_32_cells() {
    let lines = draw_with_cores(8).await;
    let dump = lines.join("\n");
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    assert_eq!(dashboard.panels.len(), 8, "The dashboard holds 8 panels.");
    for panel in &dashboard.panels {
        assert!(
            dump.contains(&panel.title),
            "The panel {:?} must stay on the screen. {dump}",
            panel.title
        );
    }
}

/// The panel `processes` shows all five columns on the screen of the `app`
/// scene, over the data source testdata. The panel holds 14 of 24 columns of the
/// grid, so a column that does not fit would leave the panel at once. The
/// columns `pid`, `cpu`, and `MemB` take a fixed width, and the columns `name`
/// and `user` share the rest.
#[tokio::test]
async fn the_panel_of_the_processes_shows_its_five_columns_on_a_terminal_of_110_by_32_cells() {
    let lines = draw_with_cores(8).await;
    let dump = lines.join("\n");
    let title = lines
        .iter()
        .position(|l| l.contains("processes"))
        .expect("The panel must keep its title.");
    // The grid puts another panel beside this panel, so the test starts the
    // header at the cell where the title of this panel starts.
    let row: Vec<char> = lines[title].chars().collect();
    let start = row
        .windows("processes".len())
        .position(|w| w.iter().collect::<String>() == "processes")
        .expect("The title must stand in the row.");
    let header: String = lines[title + 1].chars().skip(start).collect();
    let mut at = 0;
    for column in ["pid", "name", "user", "cpu", "MemB"] {
        let found = header[at..]
            .find(column)
            .unwrap_or_else(|| panic!("The header must show {column} in order. {dump}"));
        at += found + column.len();
    }
    // The first row of data holds a share and an amount of memory.
    let row: String = lines[title + 2].chars().skip(start).collect();
    assert!(
        row.contains('%') && (row.contains("Mi") || row.contains("Gi")),
        "The columns cpu and MemB must show values. {dump}"
    );
}

/// The panel `processes` gives the column `name` about three times the width
/// of the column `user`. The data source states the weights 3 and 1, and the
/// columns `pid`, `cpu`, and `MemB` keep their fixed widths.
#[tokio::test]
async fn the_panel_of_the_processes_gives_name_about_three_times_the_width_of_user() {
    let lines = draw_with_cores(8).await;
    let title = lines
        .iter()
        .position(|l| l.contains("processes"))
        .expect("The panel must keep its title.");
    let header: Vec<char> = lines[title + 1].chars().collect();
    let start_of = |word: &str| -> usize {
        header
            .windows(word.len())
            .rposition(|w| w.iter().collect::<String>() == word)
            .unwrap_or_else(|| panic!("The header must show {word}."))
    };
    let (name, user, cpu) = (start_of("name"), start_of("user"), start_of("cpu"));
    // The column `cpu` is 4 cells wide, and its header stands at the right.
    let name_width = user - name - 1;
    let user_width = cpu - 1 - user - 1;
    assert!(
        name_width.abs_diff(3 * user_width) <= 3,
        "The width of name is {name_width} and the width of user is {user_width}. {lines:?}"
    );
    assert!(user_width >= 4, "The column user must stay readable.");
}

/// The grid `core charts` joins the load and the temperature of each core. It
/// holds five parts: a label, and a chart and a number for each of the two
/// targets. Each chart and each number states the default gradient. The range of
/// the load is 0 to 100 percent. The range of the temperature is 40 to 100
/// degrees. A red part therefore means a core that is near its limit.
#[test]
fn the_grid_of_the_cores_colours_each_part_with_a_gradient_over_its_own_range() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let grid = dashboard
        .panels
        .iter()
        .find(|p| p.title == "core charts")
        .expect("The default dashboard must hold the grid of the cores.");
    assert_eq!(grid.by.as_deref(), Some("core"));
    let kinds: Vec<PartKind> = grid.parts.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        vec![
            PartKind::Label,
            PartKind::Chart,
            PartKind::Value,
            PartKind::Chart,
            PartKind::Value
        ]
    );
    for (index, load) in [(1, true), (2, true), (3, false), (4, false)] {
        let part = &grid.parts[index];
        let range = if load { (0.0, 100.0) } else { (40.0, 100.0) };
        assert_eq!(part.gradient, Some(Gradient::default()), "Part {index}.");
        assert_eq!(
            (part.min, part.max),
            (Some(range.0), Some(range.1)),
            "Part {index}."
        );
        assert!(
            part.thresholds.is_empty(),
            "Part {index} states no threshold."
        );
    }
    assert_eq!(grid.parts[2].unit.as_deref(), Some("percent"));
    assert_eq!(grid.parts[2].decimals, Some(0));
    assert_eq!(grid.parts[4].unit.as_deref(), Some("celsius"));
}

/// The grid `core charts` draws a line between two columns of cells, and it
/// draws no other line. The grid `cores` states no border.
#[test]
fn only_the_grid_of_the_core_charts_draws_a_line_between_its_columns() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in dashboard
        .panels
        .iter()
        .filter(|p| p.kind == PanelKind::Grid)
    {
        let want = (panel.title == "core charts").then(|| GridBorder {
            columns: true,
            ..GridBorder::default()
        });
        assert_eq!(
            panel.border, want,
            "The border of the panel {}.",
            panel.title
        );
    }
}

/// The line stands between the cells of the grid `core charts`, and it stops
/// after the last row that holds a cell. A machine of 8 cores fills 4 rows of
/// the panel, and 2 empty rows stay below them. ADR 0131 states the rule.
#[tokio::test]
async fn the_grid_of_the_core_charts_draws_a_line_between_two_columns_of_cells() {
    let all = draw_with_cores(8).await;
    let top = all
        .iter()
        .position(|l| l.contains("core charts"))
        .expect("The panel must keep its title.");
    let inside = |row: &String| -> String {
        let chars: Vec<char> = row.chars().collect();
        chars[1..chars.len() - 1].iter().collect()
    };
    for (y, row) in all.iter().enumerate().skip(top + 1).take(4) {
        assert!(
            inside(row).contains('│'),
            "The row {y} holds cells, so it must hold a line. {row}"
        );
    }
    for (y, row) in all.iter().enumerate().skip(top + 5).take(2) {
        assert!(
            !inside(row).contains('│'),
            "The row {y} holds no cell, so it must hold no line. {row}"
        );
    }
}

/// The grid `cores` draws one cell for each core. A cell holds a label, a bar,
/// and a number. The bar and the number state the default gradient over the
/// range 0 to 100, so a red bar means a load near 100 percent. The cells fill
/// a column before they start the next column, and the grid takes up to three
/// columns.
#[test]
fn the_grid_of_the_cores_holds_a_label_a_bar_and_a_number_that_state_a_gradient_over_0_to_100() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let grid = dashboard
        .panels
        .iter()
        .find(|p| p.title == "cores")
        .expect("The default dashboard must hold the grid cores.");
    assert_eq!(grid.kind, PanelKind::Grid);
    assert_eq!(grid.by.as_deref(), Some("core"));
    assert_eq!(grid.order, Some(GridOrder::Columns));
    assert_eq!(
        grid.columns,
        Some(Limit {
            min: None,
            max: Some(3)
        })
    );
    assert_eq!(grid.targets.len(), 1);
    assert_eq!(grid.targets[0].name.as_deref(), Some("load"));
    assert_eq!(grid.targets[0].expr, "cpu.cores");
    let kinds: Vec<PartKind> = grid.parts.iter().map(|p| p.kind).collect();
    assert_eq!(kinds, vec![PartKind::Label, PartKind::Bar, PartKind::Value]);
    assert_eq!(grid.parts[0].text.as_deref(), Some("C{{core}}"));
    for index in [1, 2] {
        let part = &grid.parts[index];
        assert_eq!(part.target.as_deref(), Some("load"), "Part {index}.");
        assert_eq!(part.gradient, Some(Gradient::default()), "Part {index}.");
        assert_eq!(
            (part.min, part.max),
            (Some(0.0), Some(100.0)),
            "Part {index}."
        );
        assert!(
            part.thresholds.is_empty(),
            "Part {index} states no threshold."
        );
    }
    assert_eq!(grid.parts[2].unit.as_deref(), Some("percent"));
    assert_eq!(grid.parts[2].decimals, Some(0));
}

/// The built-in dashboard states the form `corners`, so each panel draws a
/// round corner on each side of its title.
#[test]
fn the_built_in_dashboard_states_the_form_corners() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    assert_eq!(
        dashboard.title_padding,
        thunderbox_core::TitlePadding::Corners
    );
}

/// The built-in dashboard states no `title_bar_line`, so its title bar takes the
/// form `corners` from its `title_padding`. ADR 0124 in `docs/contributor/adr`
/// records the rule.
#[test]
fn the_built_in_dashboard_draws_the_title_bar_in_the_form_corners() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    assert_eq!(dashboard.title_bar_line, None);
    assert_eq!(
        dashboard.title_bar_line_in_effect(),
        thunderbox_core::TitleBarLine::Corners
    );
}

/// The grid `core charts` gives the load chart the share 3, and it gives the
/// temperature chart the share 1 and the smallest width 0. A machine can
/// report one temperature for every core. The chart of the temperature is then
/// a flat line, and the load chart keeps three quarters of the room.
#[test]
fn the_grid_of_the_cores_lets_the_temperature_chart_shrink_for_the_load_chart() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let grid = dashboard
        .panels
        .iter()
        .find(|p| p.title == "core charts")
        .expect("The default dashboard must hold the grid of the cores.");
    let sizes: Vec<(Option<u16>, Option<u16>, Option<u16>)> = grid
        .parts
        .iter()
        .map(|p| (p.width, p.flex, p.min_width))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (None, None, None),
            (None, Some(3), None),
            (None, None, None),
            (None, Some(1), Some(0)),
            (None, None, None),
        ]
    );
}

/// Returns the width of each chart of a row of the grid `core charts`.
///
/// A chart starts at the first character of a run of braille characters. The
/// newest cell of a chart can stay blank, because the chart moves by whole
/// cells (ADR 0158 in `docs/contributor/adr`). The function therefore reads
/// the end of the value after the chart, and not the end of the run. A gap of
/// one cell stands before each value. The value of the load takes 4 cells and
/// ends with `%`. The value of the temperature takes 5 cells and ends with
/// `°C`.
fn chart_widths(line: &str) -> Vec<usize> {
    let cells: Vec<char> = line.chars().collect();
    let is_dot = |i: usize| ('\u{2800}'..='\u{28ff}').contains(&cells[i]);
    (0..cells.len())
        .filter(|&i| is_dot(i) && (i == 0 || !is_dot(i - 1)))
        .filter_map(|start| {
            let end = (start..cells.len())
                .find(|&i| cells[i] == '%' || (cells[i] == 'C' && i > 0 && cells[i - 1] == '°'))?;
            let value = if cells[end] == '%' { 4 } else { 5 };
            Some(end - start - value)
        })
        .collect()
}

/// The load chart and the temperature chart share the room in the ratio 3 to 1
/// on a wide terminal. On a narrow terminal the temperature chart leaves first,
/// and the load chart stays.
#[tokio::test]
async fn the_load_chart_takes_three_quarters_of_the_charts_and_the_temperature_chart_leaves_first()
{
    let first_row = |lines: Vec<String>| {
        let top = lines
            .iter()
            .position(|l| l.contains("core charts"))
            .expect("The panel must keep its title.");
        lines[top + 1].clone()
    };
    let row = first_row(draw_with_cores_and_width(8, 110).await);
    let runs = chart_widths(&row);
    assert_eq!(runs.len(), 4, "{row}");
    // The line between the two columns makes the gap 3 cells wide, so a cell is
    // 52 cells wide. The label takes 2 cells, the two values take 9, and four
    // gaps take 4. The charts share the 37 cells that remain. The shares of 3
    // to 1 give 27 and 9, and the first chart takes the cell that does not
    // divide.
    assert_eq!(runs[..2], [28, 9], "{row}");
    // A terminal of 20 cells holds one column of 18 cells. The five parts
    // need 4 cells for each chart, and the temperature chart has no room.
    let row = first_row(draw_with_cores_and_width(4, 20).await);
    assert_eq!(chart_widths(&row), vec![4], "{row}");
    assert!(row.contains("C0") && row.contains("°C"), "{row}");
}

/// The panel `network` states the axis `inside`, so its plot takes the room of
/// the label column and of the axis lines. No other panel states an axis. ADR
/// 0126 in `docs/contributor/adr` records the decision.
#[test]
fn only_the_panel_of_the_network_states_the_axis_inside() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = (panel.title == "network").then_some(thunderbox_core::ChartAxis::Inside);
        assert_eq!(panel.axis, expected, "The panel {:?}.", panel.title);
    }
}

/// The panel `network` states `max_percentile = 90`, so one spike of the
/// network does not push the rest of the window into the bottom row. No other
/// panel and no chart of a strip states the field. ADR 0157 in
/// `docs/contributor/adr` records the decision.
#[test]
fn only_the_panel_of_the_network_states_the_percentile_90_as_the_top_of_its_axis() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = (panel.title == "network").then_some(90.0);
        assert_eq!(
            panel.max_percentile, expected,
            "The panel {:?}.",
            panel.title
        );
        for chart in &panel.charts {
            assert_eq!(
                chart.max_percentile, None,
                "A chart of the panel {:?}.",
                panel.title
            );
        }
    }
}

/// The panels `cpu`, `user+system`, and `memory` state `time_labels = "in the
/// line"`, so their plots take the row of their time labels. The panel
/// `network` states `time_labels = "inside"`, so its plot takes both rows of
/// the time axis, and the axis stands on its zero line. No other panel states
/// the field. ADR 0142, ADR 0162, ADR 0164, and ADR 0168 in
/// `docs/contributor/adr` record the decision.
#[test]
fn only_the_panels_cpu_and_user_and_system_and_memory_state_the_time_labels_in_the_line() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = match panel.title.as_str() {
            "cpu" | "user+system" | "memory" => Some(thunderbox_core::TimeLabelPlace::InTheLine),
            "network" => Some(thunderbox_core::TimeLabelPlace::Inside),
            _ => None,
        };
        assert_eq!(panel.time_labels, expected, "The panel {:?}.", panel.title);
    }
}

#[tokio::test]
async fn the_panel_cpu_writes_its_time_labels_in_the_line_of_its_axis_of_time() {
    let screen = draw_with_cores(4).await;
    let top = screen
        .iter()
        .position(|l| l.contains("╭cpu"))
        .expect("The screen must show the panel cpu.");
    let chars: Vec<char> = screen[top].chars().collect();
    let left = (0..chars.len())
        .find(|&x| chars[x..].iter().take(4).collect::<String>() == "╭cpu")
        .expect("The title row must start the panel.");
    let right = (left..chars.len())
        .find(|&x| chars[x] == '╮')
        .expect("The title row must end the panel.");
    let rows: Vec<String> = screen[top..]
        .iter()
        .map(|row| row.chars().skip(left).take(right - left + 1).collect())
        .collect();
    let line = rows
        .iter()
        .position(|row| row.contains('└'))
        .expect("The panel cpu must draw its corner.");
    let labels: Vec<&str> = rows[line]
        .split([' ', '─', '└', '│'])
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(labels, ["-2m", "-1m", "now"], "{:?}", rows[line]);
    assert!(
        rows[line + 1].starts_with('╰'),
        "The bottom border follows the line. {:?}",
        rows[line + 1]
    );
}

/// The moment of the last refresh of the tests of the exact rows of the panel
/// `network`, in milliseconds after the Unix epoch. The moment is made up.
const NETWORK_NOW: i64 = 1_764_500_000_000;

/// Returns the frames of the two targets of the panel `network`: a download
/// that climbs in steps, and an upload below the zero line. Each series holds
/// a point in each second of the two minutes before [`NETWORK_NOW`]. The values
/// are made up, so the rows of the panel do not change from one run to the
/// next.
fn network_frames() -> Vec<thunderbox_core::Frame> {
    let stamps: Vec<i64> = (0..=120_i64)
        .map(|i| NETWORK_NOW - 120_000 + i * 1000)
        .collect();
    let rate = |values: Vec<Option<f64>>, name: &str, below: bool| {
        let config = thunderbox_core::FieldConfig {
            unit: Some("bytes/s".into()),
            below: below.then_some(true),
            ..thunderbox_core::FieldConfig::default()
        };
        thunderbox_core::Frame::new(vec![
            Field::time("time", stamps.clone()),
            Field::f64(name, values).with_config(config),
        ])
    };
    let down = (0..=120).map(|i| Some(100.0 * f64::from(i % 40) + 50.0));
    let up = (0..=120).map(|i| Some(30.0 * f64::from((i + 20) % 40) + 10.0));
    vec![
        rate(down.collect(), "in", false),
        rate(up.collect(), "out", true),
    ]
}

/// Draws the built-in dashboard in the area of the panels of the `app` scene,
/// 110 by 30 cells, and returns the rows of the panel `network`.
///
/// Each title stands between two round corners, as the program draws it for
/// this dashboard. The panel `network` holds the frames of [`network_frames`],
/// and each other panel waits for its first answer. The argument
/// `full_screen` shows the panel `network` on the whole area.
fn rows_of_the_panel_network(full_screen: bool) -> Vec<String> {
    rows_of_the_panel_network_in_group(full_screen, network_frames(), None)
}

/// Draws the built-in dashboard as [`rows_of_the_panel_network`] does, with
/// these frames in the panel `network`, and with the group `group` chosen for
/// that panel. The value `None` is the group `all`.
fn rows_of_the_panel_network_in_group(
    full_screen: bool,
    frames: Vec<thunderbox_core::Frame>,
    group: Option<&str>,
) -> Vec<String> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;

    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let index = dashboard
        .panels
        .iter()
        .position(|panel| panel.title == "network")
        .expect("The default dashboard must hold the panel of the network.");
    let mut snapshot = Snapshot::loading(dashboard.panels.len(), dashboard.time.clone());
    snapshot.panels[index] = PanelState::Ready(Arc::new(frames));
    snapshot.updated_at = Some(NETWORK_NOW);
    snapshot.full_screen = full_screen.then_some(index);
    let theme = thunderbox_widgets::Theme {
        title_padding: thunderbox_core::TitlePadding::Corners,
        ..thunderbox_widgets::Theme::default()
    };
    let area = Rect::new(0, 0, 110, 30);
    let mut buf = Buffer::empty(area);
    let mut view = DashboardView::new().with_theme(theme);
    view.set_group(index, group);
    view.render(&dashboard, &snapshot, area, &mut buf);
    let screen: Vec<Vec<String>> = (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect();
    let dump = screen
        .iter()
        .map(|row| row.concat())
        .collect::<Vec<_>>()
        .join("\n");
    // The title part starts with `─╮network`, and the corner of the panel
    // stands two cells before the title. The panel is the last panel of its
    // row of the grid, so it ends at the right edge of the area. A group adds
    // its name after the title.
    let (top, left) = screen
        .iter()
        .enumerate()
        .find_map(|(y, row)| {
            (0..row.len().saturating_sub(9))
                .find(|&x| {
                    let part = row[x..x + 9].concat();
                    part == "╮network╭" || part == "╮network "
                })
                .map(|x| (y, x - 2))
        })
        .unwrap_or_else(|| panic!("The screen must show the panel network. {dump}"));
    let mut rows = Vec::new();
    for row in &screen[top..] {
        let cut = row[left..].concat();
        let end = cut.starts_with('╰');
        rows.push(cut);
        if end {
            break;
        }
    }
    rows
}

/// The panel `network` states `time_labels = "inside"`. Its time axis then
/// stands on its zero line, inside the plot, and it hides the data of that
/// row. The plot keeps the 5 rows inside the border. The upper side holds the
/// row in the middle, so the axis takes that row, and each side shows 2 rows.
/// Each row of this test except the third row is the row that the panel drew
/// with `time_labels = "none"`. ADR 0168 in `docs/contributor/adr` records the
/// decision. The frames of this test declare no largest rate. Each value of the
/// legend therefore plans the width of the format, and the border shows the
/// names alone (ADR 0166). The end of the lower side is 1.2 times its 90th
/// percentile, rounded up to two digits (ADR 0167).
#[test]
fn the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app() {
    let rows = rows_of_the_panel_network(false);
    let want = [
        "╭─╮network╭──────────────╮■in ■out╭─╮",
        "│4Ki/s   ⣀⣤⣶⡇       ⢀⣠⣴⣾        ⣀⣠⣶⣾│",
        "│   ⢀⣠⣴⣾⣿⣿⣿⣿⣧   ⣀⣤⣶⣾⣿⣿⣿⣿⡄  ⢀⣀⣤⣶⣿⣿⣿⣿⣿│",
        "│-2m ─────────── -1m ─────────── now│",
        "│⣿⣿⣿⣿⣿⣿⠙⠛⠻⠿⣿⣿⣿⣿⣿⣿⣿⡏⠛⠛⠿⠿⣿⣿⣿⣿⣿⣿⣿⡟⠛⠻⠿⢿⣿│",
        "│1.3Ki/s     ⠉⠉⠛⠻⠿⠇     ⠈⠉⠙⠛⠻⠿      │",
        "╰───────────────────────────────────╯",
    ];
    assert_eq!(rows, want, "\n{}", rows.join("\n"));
}

/// The panel `network` states `legend_decimals = 0`, and no other panel states
/// the field. ADR 0173 in `docs/contributor/adr` records the decision.
#[test]
fn only_the_panel_network_states_legend_decimals_0() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = (panel.title == "network").then_some(0);
        assert_eq!(
            panel.legend_decimals, expected,
            "The panel {:?}.",
            panel.title
        );
    }
}

/// Returns the frames of [`network_frames`], with the shorter names of the
/// built-in dashboard: `in` and `▼` for the download, and `out` and `▲` for the
/// upload. The newest value of the download is 9.2 kibibytes per second, and
/// the newest value of the upload is 6.9 kibibytes per second.
fn network_frames_with_short_names() -> Vec<thunderbox_core::Frame> {
    network_frames()
        .into_iter()
        .map(|mut frame| {
            for field in &mut frame.fields {
                if field.is_numeric() {
                    let triangle = if field.name == "in" { "▼" } else { "▲" };
                    field.config.short_names = vec![triangle.to_string()];
                    let newest = if field.name == "in" { 9.2 } else { 6.9 };
                    if let thunderbox_core::Values::F64(values) = &mut field.values {
                        *values.last_mut().expect("The column holds a value.") =
                            Some(newest * 1024.0);
                    }
                }
            }
            frame
        })
        .collect()
}

/// The legend of the panel `network` writes each value as a whole number of
/// at most three digits. Each value takes the 7 cells of `999Ki/s`. The newest
/// values are 9.2 and 6.9 kibibytes per second, and the legend writes `9Ki/s`
/// and `7Ki/s`. The panel of the scene `app` holds 37 cells. It shows the
/// triangles with the values, which need 37 cells. The key `z` shows the names
/// with the values, which need 40 cells.
/// ADR 0173 in `docs/contributor/adr` records the rule.
#[test]
fn the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app() {
    let rows = rows_of_the_panel_network_in_group(false, network_frames_with_short_names(), None);
    assert_eq!(
        rows[0],
        "╭─╮network╭─╮■▼   9Ki/s ■▲   7Ki/s╭─╮",
        "\n{}",
        rows.join("\n")
    );
    let full = rows_of_the_panel_network_in_group(true, network_frames_with_short_names(), None);
    let legend = "╮■in   9Ki/s ■out   7Ki/s╭─";
    assert_eq!(
        full[0],
        format!("╭─╮network╭{}{legend}╮", "─".repeat(110 - 11 - 27 - 1)),
        "\n{}",
        full.join("\n")
    );
}

/// The panel `network` keeps its time axis on its zero line while it shows a
/// group. The frames hold the two sums of [`network_frames`], and the same two
/// series for the made-up interface `eth0`, with the label `interface`. The
/// group `eth0` therefore draws the rows of the group `all`, and the top border
/// names the group. ADR 0168 and ADR 0169 in `docs/contributor/adr` record the
/// two rules.
#[test]
fn the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group() {
    let mut frames = network_frames();
    let each: Vec<thunderbox_core::Frame> = frames
        .iter()
        .map(|frame| {
            let mut frame = frame.clone();
            for field in &mut frame.fields {
                if field.is_numeric() {
                    field.labels.insert("interface".into(), "eth0".into());
                    // The runtime writes the name of the pattern of the
                    // target, so the legend reads `in` and not the labels.
                    field.config.display_name = Some(field.name.clone());
                }
            }
            frame
        })
        .collect();
    frames.extend(each);
    let all = rows_of_the_panel_network_in_group(false, frames.clone(), None);
    let eth0 = rows_of_the_panel_network_in_group(false, frames, Some("eth0"));
    let before = rows_of_the_panel_network(false);
    assert_eq!(all, before, "The group all draws the screen of before.");
    assert_eq!(
        eth0[0],
        "╭─╮network · eth0╭───────╮■in ■out╭─╮",
        "\n{}",
        eth0.join("\n")
    );
    // The rows of the plot of the test of the scene app above. The upload
    // stays below the zero line, and the axis of time stands on that line.
    let plot = [
        "│4Ki/s   ⣀⣤⣶⡇       ⢀⣠⣴⣾        ⣀⣠⣶⣾│",
        "│   ⢀⣠⣴⣾⣿⣿⣿⣿⣧   ⣀⣤⣶⣾⣿⣿⣿⣿⡄  ⢀⣀⣤⣶⣿⣿⣿⣿⣿│",
        "│-2m ─────────── -1m ─────────── now│",
        "│⣿⣿⣿⣿⣿⣿⠙⠛⠻⠿⣿⣿⣿⣿⣿⣿⣿⡏⠛⠛⠿⠿⣿⣿⣿⣿⣿⣿⣿⡟⠛⠻⠿⢿⣿│",
        "│1.3Ki/s     ⠉⠉⠛⠻⠿⠇     ⠈⠉⠙⠛⠻⠿      │",
        "╰───────────────────────────────────╯",
    ];
    assert_eq!(eth0[1..], plot, "\n{}", eth0.join("\n"));
}

/// The full screen draws the panel `network` on the whole area. The axis of
/// time stays on the zero line, which is the last row of the upper side.
#[test]
fn the_full_screen_keeps_the_time_axis_of_the_panel_network_on_its_zero_line() {
    let rows = rows_of_the_panel_network(true);
    let dump = rows.join("\n");
    let inner = rows.len() - 2;
    assert_eq!(inner, 28, "{dump}");
    let axis: Vec<usize> = (1..=inner).filter(|&y| rows[y].contains("now")).collect();
    // The upper side of a plot of 28 rows holds 14 rows.
    assert_eq!(axis, [14], "{dump}");
    let labels: Vec<&str> = rows[14]
        .split([' ', '─', '│'])
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(labels, ["-2m", "-1m", "now"], "{dump}");
    assert!(rows[1].starts_with("│4Ki/s "), "{dump}");
    assert!(rows[inner].starts_with("│1.3Ki/s "), "{dump}");
}

/// Returns the rows of the panel `cores` between its title row and its bottom
/// row, cut to the width of the panel. The panel stands beside other panels, so
/// the function cuts the columns of the panel out of each row of the screen.
fn rows_of_the_panel_cores(screen: &[String]) -> Vec<String> {
    let top = screen
        .iter()
        .position(|l| l.contains("╭cores"))
        .expect("The screen must show the panel cores.");
    let chars: Vec<char> = screen[top].chars().collect();
    let left = (0..chars.len())
        .find(|&x| chars[x..].iter().take(6).collect::<String>() == "╭cores")
        .expect("The title row must start the panel.");
    let right = (left..chars.len())
        .find(|&x| chars[x] == '╮')
        .expect("The title row must end the panel.");
    screen[top + 1..]
        .iter()
        .map(|row| {
            row.chars()
                .skip(left)
                .take(right - left + 1)
                .collect::<String>()
        })
        .take_while(|row| !row.starts_with('╰'))
        .collect()
}

/// Returns the count of cores that each row of the panel `cores` holds.
fn cores_in_each_row(screen: &[String]) -> Vec<usize> {
    rows_of_the_panel_cores(screen)
        .iter()
        .map(|row| core_labels(row).len())
        .collect()
}

/// The grid `cores` balances its columns. On a terminal of 110 by 32 cells, 8
/// cores fill 4 rows of 2 columns, and 10 cores fill 5 rows of 2 columns. The
/// panel is 6 rows high, so the old rule put 6 cores in the first column. ADR
/// 0132 records the rule.
#[tokio::test]
async fn the_grid_cores_balances_its_columns_on_a_terminal_of_110_by_32_cells() {
    for (cores, expected) in [
        (8, vec![2, 2, 2, 2, 0, 0]),
        (10, vec![2, 2, 2, 2, 2, 0]),
        (12, vec![2, 2, 2, 2, 2, 2]),
    ] {
        let screen = draw_with_cores(cores).await;
        assert_eq!(
            cores_in_each_row(&screen),
            expected,
            "{cores} cores. {}",
            rows_of_the_panel_cores(&screen).join("\n")
        );
    }
}

/// The bar of the grid `cores` can leave a cell. A machine of 16 cores then
/// shows every core in 3 columns, on a terminal of 110 by 32 cells. Without
/// the key, the panel showed 10 cores and a note for 6 cells.
#[tokio::test]
async fn the_grid_cores_shows_16_cores_in_three_columns_on_a_terminal_of_110_by_32_cells() {
    let screen = draw_with_cores(16).await;
    let rows = rows_of_the_panel_cores(&screen);
    let dump = rows.join("\n");
    assert_eq!(cores_in_each_row(&screen), [3, 3, 3, 3, 2, 2], "{dump}");
    let labels: Vec<String> = rows.iter().flat_map(|r| core_labels(r)).collect();
    let mut sorted = labels.clone();
    sorted.sort_by_key(|l| l[1..].parse::<usize>().unwrap_or(0));
    let expected: Vec<String> = (0..16).map(|n| format!("C{n}")).collect();
    assert_eq!(sorted, expected, "{dump}");
    assert!(!dump.contains("do not fit"), "{dump}");
    assert_eq!(
        dump.matches('%').count(),
        16,
        "Each cell keeps its number. {dump}"
    );
}

/// Returns the widths of the runs of bar characters in the rows, without
/// repeats and in order of size.
fn bar_widths(rows: &[String]) -> Vec<usize> {
    let mut widths = std::collections::BTreeSet::new();
    for row in rows {
        let mut run = 0;
        for c in row.chars().chain(std::iter::once(' ')) {
            if "▏▎▍▌▋▊▉█░".contains(c) {
                run += 1;
            } else {
                if run > 0 {
                    widths.insert(run);
                }
                run = 0;
            }
        }
    }
    widths.into_iter().collect()
}

/// The bars of the grid `cores` stay where the panel has room for them. A
/// machine of 8 cores shows a bar of 8 cells in each cell. The terminal of
/// 160 by 45 cells gives a machine of 10 cores bars of 16 cells. A machine of
/// 12 cores on a terminal of 110 by 32 cells keeps bars of 7 cells.
#[tokio::test]
async fn the_bars_of_the_grid_cores_stay_where_the_panel_has_room() {
    let small = rows_of_the_panel_cores(&draw_with_cores(8).await);
    assert_eq!(bar_widths(&small), [8], "{}", small.join("\n"));
    let medium = rows_of_the_panel_cores(&draw_with_cores(12).await);
    assert_eq!(bar_widths(&medium), [7], "{}", medium.join("\n"));
    let large = rows_of_the_panel_cores(&draw_with_cores_in(10, 160, 44).await);
    assert_eq!(bar_widths(&large), [16], "{}", large.join("\n"));
}

/// A bar of the grid `cores` that is under 3 cells wide leaves the cell. ADR
/// 0146 in `docs/contributor/adr` records the rule. A machine of 16 cores on a
/// terminal of 110 by 32 cells gives each cell 10 cells. The label takes 3
/// cells for `C15`, the value takes 4 cells, and two gaps take 2 cells. The bar
/// would take 1 cell, so it leaves, and the gap leaves with it. Each cell
/// then draws 8 cells: the label, one gap, and the value.
#[tokio::test]
async fn the_grid_cores_draws_16_cores_as_a_label_and_a_number_with_no_bar() {
    let screen = draw_with_cores(16).await;
    let rows = rows_of_the_panel_cores(&screen);
    let dump = rows.join("\n");
    assert!(bar_widths(&rows).is_empty(), "{dump}");
    let mut seen = 0;
    for row in &rows {
        // The panel holds a border at each end. Each cell takes 10 cells, and
        // the next cell starts 12 cells after it.
        let inner: Vec<char> = row.chars().skip(1).collect();
        for cell in inner.chunks(12).take(3) {
            let text: String = cell.iter().take(10).collect();
            let text = text.trim_end();
            if text.is_empty() {
                continue;
            }
            seen += 1;
            assert_eq!(text.chars().count(), 8, "{text:?}\n{dump}");
            assert!(text.starts_with('C') && text.ends_with('%'), "{text:?}");
        }
    }
    assert_eq!(seen, 16, "{dump}");
}

/// The bar of the grid `cores` states `min_width = 0`, so it can leave a cell.
#[test]
fn the_bar_of_the_grid_cores_states_a_smallest_width_of_0() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let grid = dashboard
        .panels
        .iter()
        .find(|p| p.title == "cores")
        .expect("The default dashboard must hold the grid cores.");
    let bars: Vec<_> = grid
        .parts
        .iter()
        .filter(|p| p.kind == thunderbox_core::PartKind::Bar)
        .collect();
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].min_width, Some(0));
}

/// Returns the panel `memory` of the built-in dashboard.
fn memory_panel(dashboard: &Dashboard) -> &thunderbox_core::Panel {
    dashboard
        .panels
        .iter()
        .find(|panel| panel.title == "memory")
        .expect("The built-in dashboard must hold the panel memory.")
}

/// The panel `memory` is a strip panel of three charts in the place of the
/// gauge `memory`, with the same size. ADR 0152 in `docs/contributor/adr`
/// records the decision, and ADR 0153 replaces the charts.
#[test]
fn the_panel_memory_is_a_strip_of_three_charts_in_the_place_of_the_gauge() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    assert!(
        dashboard.panels.iter().all(|p| p.kind != PanelKind::Gauge),
        "No gauge stays in the built-in dashboard."
    );
    let memory = memory_panel(&dashboard);
    assert_eq!(memory.kind, PanelKind::Strip);
    assert_eq!(
        (memory.grid.x, memory.grid.y, memory.grid.w, memory.grid.h),
        (0, 7, 8, 6),
        "The panel takes the place of the gauge memory."
    );
    assert_eq!(
        memory.empty_chart,
        Some(thunderbox_core::EmptyChart::Leaves),
        "A chart with no series leaves, so one panel serves Linux and macOS."
    );
    let charts: Vec<(&str, Vec<&str>, Option<&str>)> = memory
        .charts
        .iter()
        .map(|chart| {
            let exprs = chart
                .targets
                .iter()
                .map(|name| {
                    memory
                        .targets
                        .iter()
                        .find(|t| t.name.as_deref() == Some(name.as_str()))
                        .map(|t| t.expr.as_str())
                        .expect("Each name names a target.")
                })
                .collect();
            (chart.title.as_str(), exprs, chart.fields_in(memory).unit)
        })
        .collect();
    assert_eq!(
        charts,
        vec![
            (
                "ram",
                vec![
                    "memory.apps",
                    "memory.wired",
                    "memory.compressed",
                    "memory.cache"
                ],
                Some("bytes")
            ),
            ("swap", vec!["swap.bytes"], Some("bytes")),
            ("pressure", vec!["memory.pressure"], Some("percent")),
        ]
    );
    let weights: Vec<u16> = memory
        .charts
        .iter()
        .map(|chart| chart.weight_in_effect())
        .collect();
    assert!(
        weights[1..].iter().all(|weight| *weight < weights[0]),
        "The chart ram takes the most rows. {weights:?}"
    );
    assert_eq!(
        memory.charts[0].fields_in(memory).max,
        None,
        "The total that the data source declares is the top of the chart ram."
    );
}

/// The built-in dashboard holds no chart of the swap traffic, and no target
/// reads `swap.in` or `swap.out`. ADR 0153 in `docs/contributor/adr` records
/// the decision. The two queries stay in the data sources.
#[test]
fn the_built_in_dashboard_holds_no_chart_of_the_swap_traffic() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let memory = memory_panel(&dashboard);
    for chart in &memory.charts {
        assert_ne!(chart.title, "swap in and out", "The chart must leave.");
    }
    for panel in &dashboard.panels {
        for target in &panel.targets {
            assert!(
                !["swap.in", "swap.out"].contains(&target.expr.as_str()),
                "The panel {:?} reads {:?}.",
                panel.title,
                target.expr
            );
        }
    }
    for target in &memory.targets {
        assert_eq!(target.below, None, "The target {:?}.", target.name);
    }
}

/// The chart `ram` holds the four bands in this order, from the bottom: the
/// memory of programs, the wired memory, the compressed memory, and the cache.
/// The legends have the same names, so the names fit Linux and macOS.
#[test]
fn the_chart_ram_stacks_apps_wired_compressed_and_cache_from_the_bottom() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let memory = memory_panel(&dashboard);
    let ram = &memory.charts[0];
    assert_eq!(ram.title, "ram");
    let bands: Vec<(&str, Option<&str>)> = ram
        .targets
        .iter()
        .map(|name| {
            let target = memory
                .targets
                .iter()
                .find(|t| t.name.as_deref() == Some(name.as_str()))
                .expect("Each name names a target.");
            (target.expr.as_str(), first_legend_name(target))
        })
        .collect();
    assert_eq!(
        bands,
        vec![
            ("memory.apps", Some("apps")),
            ("memory.wired", Some("wired")),
            ("memory.compressed", Some("compressed")),
            ("memory.cache", Some("cache")),
        ]
    );
}

/// Returns the values of the only series that the data source testdata answers
/// for a query of the memory, over one day.
async fn testdata_values(expr: &str) -> Vec<f64> {
    use thunderbox_core::{Query, QueryRequest, RelativeTime, TimeRange};
    use thunderbox_source::DataSource;
    use thunderbox_source_testdata::TestData;

    let range = TimeRange {
        from: RelativeTime::Absolute(0),
        to: RelativeTime::Absolute(86_400_000),
    };
    let request = QueryRequest::new(
        Query {
            source: "machine".into(),
            expr: expr.into(),
        },
        &range,
        86_400_000,
        200,
    );
    let frames = TestData::new()
        .query(request)
        .await
        .expect("The query must answer.");
    let (_, numbers) = frames[0].time_series().expect("The frame must hold data.");
    numbers[0]
        .values
        .as_f64()
        .unwrap()
        .iter()
        .map(|v| v.expect("A memory series holds no hole."))
        .collect()
}

/// The chart `ram` counts each byte one time. The query `memory.bytes` already
/// holds the three parts, so the stack must not hold it. The parts and the
/// cache must add up to the memory in use and the cache of the data source
/// testdata at each point.
#[tokio::test]
async fn no_target_of_the_chart_ram_counts_a_byte_two_times() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let memory = memory_panel(&dashboard);
    let exprs: Vec<&str> = memory.charts[0]
        .targets
        .iter()
        .map(|name| {
            memory
                .targets
                .iter()
                .find(|t| t.name.as_deref() == Some(name.as_str()))
                .map(|t| t.expr.as_str())
                .expect("Each name names a target.")
        })
        .collect();
    for forbidden in ["memory.bytes", "memory.free"] {
        assert!(
            !exprs.contains(&forbidden),
            "The stack must not hold {forbidden}, which overlaps the other bands. {exprs:?}"
        );
    }
    let mut stack: Vec<Vec<f64>> = Vec::new();
    for expr in &exprs {
        stack.push(testdata_values(expr).await);
    }
    let used = testdata_values("memory.bytes").await;
    let cache = testdata_values("memory.cache").await;
    for i in 0..used.len() {
        let top: f64 = stack.iter().map(|series| series[i]).sum();
        assert_eq!(
            top,
            used[i] + cache[i],
            "The top of the stack must be the memory in use plus the cache. Point {i}."
        );
    }
}

/// Draws the built-in dashboard over the data source testdata in an area of
/// 110 by 30 cells. That is the area of the panels of the `app` scene: the
/// scene holds 32 rows, the title bar takes the first row, and the status row
/// takes the last row. The data source
/// testdata answers each query of the panel `memory` (ADR 0144). The argument
/// `full` names the panel of the full screen. The function returns the text of
/// each row.
async fn draw_the_built_in_dashboard(full: Option<&str>) -> Vec<String> {
    draw_the_built_in_dashboard_with(full, thunderbox_widgets::Theme::default(), 4, 110).await
}

/// Draws the built-in dashboard as [`draw_the_built_in_dashboard`] does,
/// through a view of the theme `theme`, in an area of `width` by 30 cells.
/// The data source testdata answers each query with `series` series.
async fn draw_the_built_in_dashboard_with(
    full: Option<&str>,
    theme: thunderbox_widgets::Theme,
    series: usize,
    width: u16,
) -> Vec<String> {
    draw_the_text_of_a_dashboard(
        &over_testdata(DEFAULT_DASHBOARD),
        full,
        theme,
        series,
        width,
    )
    .await
}

/// Returns the text of a dashboard with the data source testdata in place of
/// sysinfo. The queries that testdata does not know take a signal of
/// testdata: `cpu` takes `random_walk`, `network.rx` takes `ramp`, and
/// `network.tx` takes `sine`.
fn over_testdata(text: &str) -> String {
    text.replace(
        "[source.machine]\nkind = \"sysinfo\"",
        "[source.machine]\nkind = \"testdata\"",
    )
    .replace("expr = \"cpu\"", "expr = \"random_walk\"")
    .replace("expr = \"network.rx\"", "expr = \"ramp\"")
    .replace("expr = \"network.tx\"", "expr = \"sine\"")
}

/// Draws the dashboard of the text `text` as
/// [`draw_the_built_in_dashboard_with`] does.
async fn draw_the_text_of_a_dashboard(
    text: &str,
    full: Option<&str>,
    theme: thunderbox_widgets::Theme,
    series: usize,
    width: u16,
) -> Vec<String> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;
    use thunderbox_source_testdata::TestData;

    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(series)));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    let height = 30;
    runtime.set_panel_area(ratatui::layout::Size::new(width, height));
    settle(&runtime).await;
    if let Some(title) = full {
        let index = dashboard
            .panels
            .iter()
            .position(|panel| panel.title == title)
            .expect("The dashboard must hold the panel.");
        runtime.set_full_screen(Some(index));
        settle(&runtime).await;
    }
    let snapshot = runtime.snapshot();
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    DashboardView::new()
        .with_theme(theme)
        .render(&dashboard, &snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Returns the rows of a panel from its title row to its bottom row, cut to
/// the width of the panel.
fn rows_of_the_panel(screen: &[String], title: &str) -> Vec<String> {
    let mark = format!("╭{title}");
    let top = screen
        .iter()
        .position(|l| l.contains(&mark))
        .expect("The screen must show the panel.");
    let chars: Vec<char> = screen[top].chars().collect();
    let width = mark.chars().count();
    let left = (0..chars.len())
        .find(|&x| chars[x..].iter().take(width).collect::<String>() == mark)
        .expect("The title row must start the panel.");
    let right = (left..chars.len())
        .find(|&x| chars[x] == '╮')
        .expect("The title row must end the panel.");
    let mut rows = Vec::new();
    for row in &screen[top..] {
        let cut: String = row.chars().skip(left).take(right - left + 1).collect();
        let end = cut.starts_with('╰');
        rows.push(cut);
        if end {
            break;
        }
    }
    rows
}

/// Returns the columns of the panel that hold a line of a value axis.
fn axis_columns(rows: &[String]) -> std::collections::BTreeSet<usize> {
    rows[1..rows.len() - 1]
        .iter()
        .flat_map(|row| {
            let chars: Vec<char> = row.chars().collect();
            let last = chars.len().saturating_sub(1);
            (1..last)
                .filter(|&x| matches!(chars[x], '│' | '└'))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The panel `memory` of the `app` scene shows the charts `ram` and `swap`, and
/// a note that counts the chart `pressure`. The labels of the time stand in the
/// line (ADR 0162), so the second chart fits. The key `z` shows them all.
#[tokio::test]
async fn the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart() {
    let screen = draw_the_built_in_dashboard(None).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    // The panel is 36 cells wide. The names of four bands do not fit in the
    // header, so the header shows the title, the total, and the top. The data
    // source testdata declares 16 Gi as the total memory (ADR 0154). The
    // total takes the 6 cells of `15.9Gi`, with spaces at its left (ADR 0166).
    let header = rows[1].split('│').nth(2).unwrap_or_default().trim_end();
    let total = header
        .strip_prefix("ram ")
        .and_then(|rest| rest.strip_suffix("Gi of 16Gi"))
        .unwrap_or_else(|| panic!("The header must hold the total and the top. {dump}"));
    assert!(
        total
            .trim_start()
            .parse::<f64>()
            .is_ok_and(|value| (0.0..=16.0).contains(&value)),
        "The total must be a number of gibibytes under 16. {header:?}"
    );
    assert!(!dump.contains("■■"), "{dump}");
    assert!(dump.contains("│swap ■used"), "{dump}");
    assert!(!dump.contains("pressure"), "{dump}");
    assert!(
        rows.last().unwrap().ends_with("1 chart does not fit.╯"),
        "{dump}"
    );
    assert_eq!(axis_columns(&rows).len(), 1, "{dump}");
}

/// The key `z` shows the panel `memory` on the whole area of the panels. Each
/// chart then shows, and the line of each value axis stands in one column.
#[tokio::test]
async fn the_full_screen_shows_every_chart_of_the_panel_memory_with_one_column() {
    let screen = draw_the_built_in_dashboard(Some("memory")).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    let ram = rows
        .iter()
        .find(|row| row.contains("│ram "))
        .unwrap_or_else(|| panic!("The full screen must show the chart ram. {dump}"));
    let at = |name: &str| {
        ram.find(name)
            .unwrap_or_else(|| panic!("The header of ram must hold {name:?}. {dump}"))
    };
    assert!(
        at("■cache") < at("■compressed")
            && at("■compressed") < at("■wired")
            && at("■wired") < at("■apps"),
        "The header lists the top band first. {dump}"
    );
    for header in ["│swap ■used", "│pressure ■waits"] {
        assert!(
            rows.iter().any(|row| row.contains(header)),
            "The full screen must show the header {header:?}. {dump}"
        );
    }
    assert!(!dump.contains("swap in and out"), "{dump}");
    assert!(!dump.contains("do not fit"), "{dump}");
    assert_eq!(axis_columns(&rows).len(), 1, "{dump}");
}

/// The chart `ram` takes more rows than each other chart on the full screen.
/// Four bands need the most room.
#[tokio::test]
async fn on_the_full_screen_the_chart_ram_takes_more_rows_than_each_other_chart() {
    let screen = draw_the_built_in_dashboard(Some("memory")).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    let header = |text: &str| {
        rows.iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("The header {text:?} must show. {dump}"))
    };
    let (ram, swap, pressure) = (header("│ram "), header("│swap "), header("│pressure "));
    let heights = [swap - ram, pressure - swap, rows.len() - 1 - pressure];
    assert!(
        heights[0] > heights[1] && heights[0] > heights[2],
        "The chart ram must take the most rows. {heights:?}\n{dump}"
    );
}

/// The panel `memory` writes its time labels in the line of its axis of time,
/// in the form `─ -1m ─`. The row below the line belongs to the plot, so the
/// bottom border follows the line. ADR 0162 in `docs/contributor/adr` records
/// the decision.
#[tokio::test]
async fn the_panel_memory_writes_its_time_labels_in_the_line_of_its_axis_of_time() {
    let screen = draw_the_built_in_dashboard(None).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    let line = rows
        .iter()
        .position(|row| row.contains('└'))
        .unwrap_or_else(|| panic!("The panel memory must draw its corner. {dump}"));
    let labels: Vec<&str> = rows[line]
        .split([' ', '─', '└', '│'])
        .filter(|text| !text.is_empty())
        .collect();
    assert_eq!(labels, ["-2m", "-1m", "now"], "{dump}");
    let row = &rows[line];
    let at = row.find("-1m").expect("The row must hold the label.");
    assert!(
        row[..at].ends_with("─ ") && row[at + 3..].starts_with(" ─"),
        "Line characters must stand on both sides of the label. {row:?}"
    );
    assert!(
        rows[line + 1].starts_with('╰'),
        "The bottom border follows the line. {dump}"
    );
}

/// The table of the cores keeps its whole time. The panel states a fixed width
/// of 8 cells for the column time. A flex column shrinks to 4 cells when the
/// table holds 16 cores, and it then cuts the time. ADR 0163 records the rule.
#[tokio::test]
async fn the_table_of_the_cores_shows_a_whole_time_when_the_machine_has_16_cores() {
    let screen = draw_with_cores_and_width(16, 110).await;
    let rows = rows_of_the_panel(&screen, "the most recent rows for each core");
    let first = rows
        .get(2)
        .expect("The table must hold a first row of data.");
    let chars: Vec<char> = first.chars().collect();
    let whole_time = chars.windows(8).any(|w| {
        w.iter().enumerate().all(|(i, c)| match i {
            2 | 5 => *c == ':',
            _ => c.is_ascii_digit(),
        })
    });
    assert!(
        whole_time,
        "The first row of the table must hold a time of the form HH:MM:SS. {first:?}"
    );
}

/// The panels `user+system` and `network` state `legend = "border"`, and no
/// other panel states the field. The targets of the panel `network` name
/// their series `in` and `out`: the two sums, and the two targets of the
/// interfaces of ADR 0169. ADR 0159 in `docs/contributor/adr` records the
/// decision.
#[test]
fn only_the_panels_user_and_system_and_network_write_their_legend_in_the_border() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = ["user+system", "network"]
            .contains(&panel.title.as_str())
            .then_some(thunderbox_core::ChartLegend::Border);
        assert_eq!(panel.legend, expected, "The panel {:?}.", panel.title);
    }
    let network = dashboard
        .panels
        .iter()
        .find(|panel| panel.title == "network")
        .expect("The default dashboard must hold the panel of the network.");
    let names: Vec<(&str, Option<&str>)> = network
        .targets
        .iter()
        .map(|target| (target.expr.as_str(), first_legend_name(target)))
        .collect();
    assert_eq!(
        names,
        vec![
            ("network.rx", Some("in")),
            ("network.tx", Some("out")),
            ("network.rx.interfaces", Some("in")),
            ("network.tx.interfaces", Some("out")),
        ]
    );
}

/// Returns the names of the legend in the top border of a panel, in their
/// order, and checks the form of that border.
///
/// The border must hold these parts, from the left:
///
/// - the corner `╭` and the title part `title`;
/// - one cell of the line or more;
/// - the corner `╮`, the entries, the text `╭─`, and the right corner.
///
/// Each value of an entry must end with `unit`. A value can take spaces at its
/// left, up to its planned width (ADR 0166 in `docs/contributor/adr`). The
/// function returns the names.
fn legend_names(border: &str, title: &str, unit: &str) -> Vec<String> {
    let rest = border
        .strip_prefix(&format!("╭{title}─"))
        .unwrap_or_else(|| panic!("The border starts with the title part. {border}"))
        .trim_start_matches('─');
    let entries = rest
        .strip_prefix('╮')
        .and_then(|rest| rest.strip_suffix("╭─╮"))
        .unwrap_or_else(|| panic!("The legend stands at the right end. {border}"));
    let mut names = Vec::new();
    for word in entries.split_whitespace() {
        match word.strip_prefix('■') {
            Some(name) => names.push(name.to_string()),
            None => assert!(word.ends_with(unit), "The value {word:?}. {border}"),
        }
    }
    names
}

/// The `app` scene draws the built-in dashboard on 110 by 32 cells, over a
/// source testdata that answers each of these queries with one series. The
/// panels `user+system` and `network` then write their legend at the right end
/// of their top border, after the title and its round corners. The stacked
/// chart names the top band first, and the diverging chart names the series
/// above the zero line first. The panel `user+system` is 37 cells wide there.
/// Each value takes the 4 cells of `100%`. The level `sys` and `usr` with the
/// values then needs 19 cells, and the border holds 18 cells for the legend.
/// The legend takes the shorter names `s` and `u` with their values (ADR 0165
/// and ADR 0166 in `docs/contributor/adr`).
#[tokio::test]
async fn the_panels_user_and_system_and_network_write_their_legend_in_the_top_border() {
    let theme = thunderbox_widgets::Theme {
        title_padding: thunderbox_core::TitlePadding::Corners,
        ..thunderbox_widgets::Theme::default()
    };
    let screen = draw_the_built_in_dashboard_with(None, theme, 1, 110).await;
    let dump = screen.join("\n");
    for (title, unit, expected) in [
        ("user+system", "%", ["s", "u"]),
        ("network", "/s", ["in", "out"]),
    ] {
        let part = format!("─╮{title}╭");
        let row = screen
            .iter()
            .find(|row| row.contains(&part))
            .unwrap_or_else(|| panic!("The screen shows the panel {title}. {dump}"));
        // Each of the two panels is the last panel of its row of the grid, so
        // its top border ends the row.
        let start = row.find(&part).expect("The row holds the title part.");
        let border: String =
            row[..start].chars().last().into_iter().collect::<String>() + &row[start..];
        assert_eq!(
            legend_names(&border, &part, unit),
            expected,
            "The panel {title}. {dump}"
        );
    }
}

/// Returns the top border of the panel `title` on the screen. The panel is
/// the last panel of its row of the grid, so its top border ends the row.
fn top_border<'a>(screen: &'a [String], title: &str) -> &'a str {
    let part = format!("─╮{title}╭");
    let row = screen
        .iter()
        .find(|row| row.contains(&part))
        .unwrap_or_else(|| panic!("The screen shows the panel {title}.\n{}", screen.join("\n")));
    let start = row.find(&part).expect("The row holds the title part.");
    let corner = row[..start]
        .char_indices()
        .last()
        .map_or(start, |(index, _)| index);
    &row[corner..]
}

/// The built-in dashboard states shorter names for the series of the panels
/// `user+system` and `network`. A narrow terminal then shows a legend in the
/// border of each panel. The panel `user+system` takes 8 of the 24 columns of
/// the grid, so a terminal of 80 columns gives it 27 cells. Its title part
/// `─╮user+system╭` takes 14 cells. The legend then holds 7 cells or fewer,
/// and only `■s ■u` fits. The panel `network` keeps `■in ■out` on that
/// terminal, and a terminal of 66 columns gives it 22 cells and `■▼ ■▲`. A
/// terminal of 110 columns gives the panel `user+system` 37 cells, and the
/// legend holds `s` and `u` with the values. The tutorial
/// `watch-this-machine.md` and ADR 0165 in `docs/contributor/adr` state these
/// facts.
#[tokio::test]
async fn each_legend_in_a_border_takes_a_shorter_level_of_names_on_a_narrow_terminal() {
    let theme = || thunderbox_widgets::Theme {
        title_padding: thunderbox_core::TitlePadding::Corners,
        ..thunderbox_widgets::Theme::default()
    };
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 80).await;
    let dump = screen.join("\n");
    assert_eq!(
        top_border(&screen, "user+system"),
        "╭─╮user+system╭───╮■s ■u╭─╮",
        "{dump}"
    );
    assert_eq!(
        top_border(&screen, "network"),
        "╭─╮network╭────╮■in ■out╭─╮",
        "{dump}"
    );
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 66).await;
    let dump = screen.join("\n");
    assert_eq!(
        top_border(&screen, "network"),
        "╭─╮network╭──╮■▼ ■▲╭─╮",
        "{dump}"
    );
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 110).await;
    let dump = screen.join("\n");
    assert_eq!(
        legend_names(top_border(&screen, "user+system"), "─╮user+system╭", "%"),
        ["s", "u"],
        "{dump}"
    );
}

/// The built-in dashboard states the lists of names of ADR 0165 in
/// `docs/contributor/adr`. Each other target states one name or none.
#[test]
fn the_built_in_dashboard_states_shorter_legend_names_for_user_and_system_and_network() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let lists = |title: &str| -> Vec<(String, Vec<String>)> {
        dashboard
            .panels
            .iter()
            .find(|panel| panel.title == title)
            .unwrap_or_else(|| panic!("The default dashboard must hold the panel {title}."))
            .targets
            .iter()
            .map(|target| {
                (
                    target.expr.clone(),
                    target.legend.clone().unwrap_or_default(),
                )
            })
            .collect()
    };
    let list = |expr: &str, names: &[&str]| {
        (
            expr.to_string(),
            names
                .iter()
                .map(|name| (*name).to_string())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        lists("user+system"),
        vec![
            list("cpu.user", &["user", "usr", "u"]),
            list("cpu.system", &["system", "sys", "s"]),
        ]
    );
    assert_eq!(
        lists("network"),
        vec![
            list("network.rx", &["in", "▼"]),
            list("network.tx", &["out", "▲"]),
            list("network.rx.interfaces", &["in", "▼"]),
            list("network.tx.interfaces", &["out", "▲"]),
        ]
    );
    for panel in &dashboard.panels {
        if ["user+system", "network"].contains(&panel.title.as_str()) {
            continue;
        }
        for target in &panel.targets {
            assert!(
                target.legend.as_ref().is_none_or(|names| names.len() == 1),
                "The panel {:?} states no shorter name. {:?}",
                panel.title,
                target.legend
            );
        }
    }
}

/// Returns the label column of each row of a panel inside the border, from
/// the left border to the line of the value axis. The line of each value axis
/// stands in one column.
fn label_column(rows: &[String]) -> Vec<String> {
    let dump = rows.join("\n");
    let lines = axis_columns(rows);
    assert_eq!(
        lines.len(),
        1,
        "The line of each value axis stands in one column. {dump}"
    );
    let line = *lines.first().expect("The panel holds a line.");
    rows[1..rows.len() - 1]
        .iter()
        .map(|row| row.chars().take(line + 1).collect())
        .collect()
}

/// The panel `memory` of the `app` scene shows the charts `ram` and `swap`.
/// The data source testdata declares 0 and 16 Gi for `ram`, and 0 and 4 Gi
/// for `swap`. Each chart therefore plans its column from that range, and the
/// widest label `16Gi` starts in the first cell inside the border. The column
/// once held the 7 cells of `999.9Gi`. ADR 0161 in `docs/contributor/adr`
/// records the rule.
#[tokio::test]
async fn the_label_column_of_the_panel_memory_holds_its_widest_label_at_the_size_of_the_scene_app()
{
    let screen = draw_the_built_in_dashboard(None).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    assert_eq!(
        label_column(&rows),
        ["│    │", "│16Gi│", "│    │", "│ 4Gi│", "│    └"],
        "{dump}"
    );
}

/// On the full screen the panel `memory` shows each of its three charts, and
/// each plot holds its three labels. The widest labels `16Gi` and `100%`
/// start in the first cell inside the border.
#[tokio::test]
async fn the_label_column_of_the_panel_memory_holds_its_widest_label_when_every_chart_fits() {
    let screen = draw_the_built_in_dashboard(Some("memory")).await;
    let rows = rows_of_the_panel(&screen, "memory");
    let dump = rows.join("\n");
    let blank = "│    │";
    let mut want = vec![blank, "│16Gi│"];
    want.extend([blank; 6]);
    want.push("│ 8Gi│");
    want.extend([blank; 5]);
    want.push("│   0│");
    want.extend([blank, "│ 4Gi│", blank, "│ 2Gi│", blank, "│   0│"]);
    want.extend([blank, "│100%│", blank, "│ 50%│", blank, "│  0%│", "│    └"]);
    assert_eq!(label_column(&rows), want, "{dump}");
}

/// Returns the text of the built-in dashboard over the data source testdata,
/// with a window of 2 minutes that ends at `moment` and stands still. Each
/// moment gives other values.
fn held_at(moment: i64) -> String {
    let text = over_testdata(DEFAULT_DASHBOARD);
    let held = text.replace(
        "[time]\nfrom = \"now-2m\"\nto = \"now\"",
        &format!("[time]\nfrom = \"{}\"\nto = \"{moment}\"", moment - 120_000),
    );
    assert_ne!(
        held, text,
        "The built-in dashboard must state the window now-2m."
    );
    held
}

/// Returns the cell of each character `mark` of the text, counted from 0.
fn cells_of(text: &str, mark: char) -> Vec<usize> {
    text.chars()
        .enumerate()
        .filter(|(_, c)| *c == mark)
        .map(|(cell, _)| cell)
        .collect()
}

/// Returns the row of the screen that starts the header of the chart `ram`,
/// from its first cell to the next line of a border.
fn ram_header(screen: &[String]) -> String {
    screen
        .iter()
        .find_map(|row| {
            let start = row.find("│ram ")?;
            let rest = &row[start + '│'.len_utf8()..];
            Some(rest.split('│').next().unwrap_or_default().to_string())
        })
        .unwrap_or_else(|| panic!("The screen shows the chart ram.\n{}", screen.join("\n")))
}

/// The scene `app` draws the built-in dashboard on 110 columns, and each
/// refresh brings other values. The legends of the panels `user+system` and
/// `network`, and the header of the chart `ram`, keep one form at each
/// moment. Each mark and the text ` of ` keep their cells, on the screen of
/// the scene and on the whole screen of the panel `memory`. ADR 0166 in
/// `docs/contributor/adr` records the rule.
#[tokio::test]
async fn the_legends_and_the_header_of_ram_keep_their_form_at_each_moment_of_the_scene_app() {
    let theme = || thunderbox_widgets::Theme {
        title_padding: thunderbox_core::TitlePadding::Corners,
        ..thunderbox_widgets::Theme::default()
    };
    let mut widths = std::collections::BTreeSet::new();
    for step in 0..20 {
        let moment = 1_764_500_000_000 + step * 433_000;
        let text = held_at(moment);
        let screen = draw_the_text_of_a_dashboard(&text, None, theme(), 1, 110).await;
        let dump = screen.join("\n");
        let user = top_border(&screen, "user+system");
        assert!(
            user.starts_with("╭─╮user+system╭───╮■s ") && user.ends_with("%╭─╮"),
            "{dump}"
        );
        assert_eq!(cells_of(user, '■'), [19, 27], "{dump}");
        assert_eq!(user.chars().count(), 37, "{dump}");
        let network = top_border(&screen, "network");
        assert!(
            network.starts_with("╭─╮network╭──╮■in ") && network.ends_with("/s╭─╮"),
            "{dump}"
        );
        assert_eq!(cells_of(network, '■'), [14, 24], "{dump}");
        let header = ram_header(&screen);
        let sum = header
            .strip_prefix("ram ")
            .and_then(|rest| rest.trim_end().strip_suffix(" of 16Gi"))
            .unwrap_or_else(|| panic!("The header holds the total and the top. {header:?}"));
        assert_eq!(sum.chars().count(), 6, "{header:?}");
        widths.insert(sum.trim_start().chars().count());
        let full = draw_the_text_of_a_dashboard(&text, Some("memory"), theme(), 1, 110).await;
        let header = ram_header(&full);
        assert!(header.starts_with("ram ■cache "), "{header:?}");
        assert_eq!(cells_of(&header, '■'), [4, 18, 37, 51], "{header:?}");
    }
    assert!(
        widths.len() >= 2,
        "The sums must write texts of two widths or more, so that the test reads a change. {widths:?}"
    );
}

/// The panel `network` splits its series by the label `interface`, so a
/// person can show one network interface at a time. No other panel states the
/// field. The panel keeps the two targets of the sum, and it adds one target
/// for each direction that returns one series for each interface. ADR 0169 in
/// `docs/contributor/adr` records the decision.
#[test]
fn only_the_panel_network_states_group_by_interface_and_it_keeps_the_two_sums() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    for panel in &dashboard.panels {
        let expected = (panel.title == "network").then_some("interface");
        assert_eq!(panel.group_by.as_deref(), expected, "{}", panel.title);
    }
    let network = dashboard
        .panels
        .iter()
        .find(|panel| panel.title == "network")
        .expect("The default dashboard must hold the panel of the network.");
    let targets: Vec<(&str, Vec<String>)> = network
        .targets
        .iter()
        .map(|target| {
            (
                target.expr.as_str(),
                target.legend.clone().unwrap_or_default(),
            )
        })
        .collect();
    let names = |list: &[&str]| list.iter().map(|name| (*name).to_string()).collect();
    assert_eq!(
        targets,
        vec![
            ("network.rx", names(&["in", "▼"])),
            ("network.tx", names(&["out", "▲"])),
            ("network.rx.interfaces", names(&["in", "▼"])),
            ("network.tx.interfaces", names(&["out", "▲"])),
        ],
        "The target of each interface states the names of its sum, so a group \
         names its series as the group all does."
    );
}

/// The panel `network` draws the group `all` until a person chooses another
/// group. That group draws the two sums, so the screen of the built-in
/// dashboard is the screen of before: the same file with no field `group_by`
/// and no target of the interfaces.
#[tokio::test]
async fn the_built_in_dashboard_draws_the_screen_of_before_at_the_group_all() {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;
    use thunderbox_source_testdata::TestData;

    let before = DEFAULT_DASHBOARD
        .replace("group_by = \"interface\"\n", "")
        .replace(
            "[[panel.target]]\nsource = \"machine\"\nexpr = \"network.rx.interfaces\"\nlegend = [\"in\", \"▼\"]\n",
            "",
        )
        .replace(
            "[[panel.target]]\nsource = \"machine\"\nexpr = \"network.tx.interfaces\"\nlegend = [\"out\", \"▲\"]\nbelow = true\n",
            "",
        );
    let parsed = Dashboard::from_toml(&before).expect("The text of before must be correct.");
    let network = parsed
        .panels
        .iter()
        .find(|panel| panel.title == "network")
        .expect("The text of before must hold the panel of the network.");
    assert_eq!(
        (network.group_by.as_deref(), network.targets.len()),
        (None, 2),
        "The text of before holds no part of the groups."
    );
    // A fixed window puts each point in the same column in both screens.
    let window = "from = \"1764499880000\"\nto = \"1764500000000\"";
    let mut screens = Vec::new();
    for text in [DEFAULT_DASHBOARD.to_string(), before] {
        let text = text
            .replace(
                "[source.machine]\nkind = \"sysinfo\"",
                "[source.machine]\nkind = \"testdata\"",
            )
            .replace("from = \"now-2m\"\nto = \"now\"", window)
            .replace("expr = \"cpu\"", "expr = \"random_walk\"");
        assert!(text.contains(window), "The window must be fixed.");
        let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
        let sources = Registry::new().with("machine", Arc::new(TestData::new().with_series(4)));
        let mut runtime = DashboardRuntime::new(
            dashboard.clone(),
            sources,
            tokio::runtime::Handle::current(),
        )
        .expect("The runtime must start.");
        runtime.set_panel_area(ratatui::layout::Size::new(110, 30));
        settle(&runtime).await;
        let area = Rect::new(0, 0, 110, 30);
        let mut buf = Buffer::empty(area);
        DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
        screens.push(buf);
    }
    assert_eq!(screens[0], screens[1]);
}
