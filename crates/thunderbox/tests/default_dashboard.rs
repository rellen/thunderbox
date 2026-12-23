//! Tests for the dashboard that the program holds inside itself.
//!
//! The program floc shows this dashboard when a person names no file. A person
//! who runs `cargo run -p thunderbox --bin floc` reads it. The names of its
//! series therefore reach that person, and not a test. These tests read
//! those names back from the real data source of this machine.

use std::sync::Arc;
use std::time::Duration;

use thunderbox_core::{Dashboard, Field, Gradient, GridBorder, PanelKind, PartKind, Values};
use thunderbox_dashboard::{DashboardRuntime, PanelState, Snapshot};
use thunderbox_source::Registry;
use thunderbox_source_sysinfo::SysinfoSource;

/// The dashboard that the program holds inside itself.
const DEFAULT_DASHBOARD: &str = include_str!("../src/floc.toml");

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
/// `cpu.cores`. The grid `core charts` states no pattern on its target `load`.
/// Its names are the short names `0`, `1`, and one name for each other core.
/// Its label part builds the text `P0`, `E1`, `C2`, and the like from the labels
/// `core_type` and `core`.
///
/// The store of that data source orders its names by the text, so a machine of
/// ten cores or more once drew `C0, C1, C10, C11, C2`. It now draws the cores in
/// the order of their position, and this test reads that order back. The grid
/// takes the order of its cells from this order. The first frame of the grid
/// holds the target `load`, and the second frame holds the target `heat`.
///
/// The table of the cores stated the pattern `C{{core}}`, and this test read
/// its names too. The table left the built-in dashboard (ADR 0177 in
/// `docs/contributor/adr`), so no panel of the built-in dashboard states a
/// pattern on the query `cpu.cores`. The tests of `legend.rs` in
/// `thunderbox-core` cover a pattern. The test
/// `a_target_of_the_sysinfo_data_source_that_states_no_pattern_keeps_the_short_name`
/// in `thunderbox-dashboard` covers a target that states none.
///
/// The grid `cores` stated the same query and the same order. It left the
/// built-in dashboard too (ADR 0179), and this test reads the grid
/// `core charts` in its place.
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
    let network = names(&snapshot, 3);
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

    let PanelState::Ready(frames) = snapshot.panel(5) else {
        panic!("The grid must hold an answer. {:?}", snapshot.panel(5));
    };
    let cores: Vec<String> = frames[0]
        .numeric_fields()
        .map(Field::display_name)
        .collect();
    assert!(
        !cores.is_empty(),
        "The machine must report at least one core."
    );
    let expected: Vec<String> = (0..cores.len()).map(|n| n.to_string()).collect();
    assert_eq!(
        cores, expected,
        "The grid core charts names each series after its core, in the order of the position."
    );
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

/// Returns the gradient of five colours that the default dashboard states. It
/// states no level and no blend. Each colour of a number therefore takes one
/// fifth of the range. A chart divides its rows between the colours (ADR 0216).
/// ADR 0211 in `docs/contributor/adr` records the decision.
fn five_colours() -> Gradient {
    Gradient {
        colors: ["magenta", "blue", "green", "yellow", "red"]
            .map(String::from)
            .to_vec(),
        levels: Vec::new(),
        blend: false,
    }
}

/// One panel states a gradient. The panel `cpu` colours its chart by the
/// height of each cell, with the five colours of [`five_colours`]. It states
/// the range 0 to 100, so the last colour means a load near 100 percent.
/// No other panel states a gradient. The grid `core charts` states its gradient
/// in its parts, and a later test reads them. The table of the cores also stated a gradient, and it left the
/// built-in dashboard (ADR 0177 in `docs/contributor/adr`). The grid `cores`
/// stated a gradient in its parts too, and it left as well (ADR 0179).
#[test]
fn the_panel_of_the_processor_states_a_gradient_over_0_to_100() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let with_a_gradient = ["cpu"];
    for panel in &dashboard.panels {
        let stated = with_a_gradient.contains(&panel.title.as_str());
        let expected = stated.then(five_colours);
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
    let source = thunderbox_source_testdata::TestData::new().with_series(cores);
    draw_with_source(source, width, height).await
}

/// Draws the default dashboard over the data source `source`, in a terminal of
/// `width` cells and `height` rows.
async fn draw_with_source(
    source: thunderbox_source_testdata::TestData,
    width: u16,
    height: u16,
) -> Vec<String> {
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use thunderbox_dashboard::DashboardView;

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
    let sources = Registry::new().with("machine", Arc::new(source));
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
    assert_eq!(dashboard.panels.len(), 6, "The dashboard holds 6 panels.");
    for panel in &dashboard.panels {
        assert!(
            dump.contains(&panel.title),
            "The panel {:?} must stay on the screen. {dump}",
            panel.title
        );
    }
}

/// The second row of the grid holds the panels `memory` and `network`, and each
/// panel is 12 columns wide. The grid `cores` stood between the two panels, and
/// it left the built-in dashboard (ADR 0179 in `docs/contributor/adr`). The two
/// panels then took its columns, so the row holds two equal panels.
#[test]
fn the_panels_memory_and_network_hold_the_second_row_in_equal_halves() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let second: Vec<(&str, thunderbox_core::GridPos)> = dashboard
        .panels
        .iter()
        .filter(|panel| panel.grid.y == 7)
        .map(|panel| (panel.title.as_str(), panel.grid))
        .collect();
    assert_eq!(
        second,
        [
            (
                "memory",
                thunderbox_core::GridPos {
                    x: 0,
                    y: 7,
                    w: 12,
                    h: 6
                }
            ),
            (
                "network",
                thunderbox_core::GridPos {
                    x: 12,
                    y: 7,
                    w: 12,
                    h: 6
                }
            )
        ],
        "The panels memory and network must hold the second row."
    );
}

/// The third row of the grid holds the panel `processes` alone, at the whole
/// width of the grid. The table of the cores stood at the left of that panel,
/// and it left the built-in dashboard (ADR 0177 in `docs/contributor/adr`).
#[test]
fn the_panel_of_the_processes_holds_the_third_row_alone() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let third: Vec<(&str, thunderbox_core::GridPos)> = dashboard
        .panels
        .iter()
        .filter(|panel| panel.grid.y == 13)
        .map(|panel| (panel.title.as_str(), panel.grid))
        .collect();
    assert_eq!(
        third,
        [(
            "processes",
            thunderbox_core::GridPos {
                x: 0,
                y: 13,
                w: 24,
                h: 6
            }
        )],
        "The panel processes must hold the whole third row."
    );
}

/// The panel `processes` shows all seven columns on the screen of the `app`
/// scene, over the data source testdata. The panel holds all 24 columns of the
/// grid. The columns `pid`, `cpu`, `lazy`, `cputime`, and `MemB` take a fixed
/// width, and the columns `name` and `user` share the rest.
#[tokio::test]
async fn the_panel_of_the_processes_shows_its_seven_columns_on_a_terminal_of_110_by_32_cells() {
    let lines = draw_with_cores(8).await;
    let dump = lines.join("\n");
    let title = lines
        .iter()
        .position(|l| l.contains("processes"))
        .expect("The panel must keep its title.");
    // The test starts the header at the cell where the title of this panel
    // starts. Another panel stood beside this panel before ADR 0177.
    let row: Vec<char> = lines[title].chars().collect();
    let start = row
        .windows("processes".len())
        .position(|w| w.iter().collect::<String>() == "processes")
        .expect("The title must stand in the row.");
    let header: String = lines[title + 1].chars().skip(start).collect();
    let mut at = 0;
    for column in ["pid", "name", "user", "cpu", "lazy", "cputime", "MemB"] {
        let found = header[at..]
            .find(column)
            .unwrap_or_else(|| panic!("The header must show {column} in order. {dump}"));
        at += found + column.len();
    }
    // The first row of data holds a share, a CPU time, and an amount of memory.
    let row: String = lines[title + 2].chars().skip(start).collect();
    assert!(
        row.contains('%') && (row.contains("Mi") || row.contains("Gi")),
        "The columns cpu and MemB must show values. {dump}"
    );
    assert!(
        row.matches(':').count() == 2 || row.contains('h'),
        "The column cputime must show a CPU time in the form H:MM:SS or 1234h. {dump}"
    );
}

/// The panel `processes` gives the column `name` about three times the width
/// of the column `user`. The data source states the weights 3 and 1, and the
/// columns `pid`, `cpu`, `lazy`, `cputime`, and `MemB` keep their fixed widths.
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
    let (name, user) = (start_of("name"), start_of("user"));
    // The first `cpu` after `user` is the header of the column `cpu`, and not
    // the start of the header `cputime`. The column is 4 cells wide, and its
    // header stands at the right.
    let cpu = (user + 4..header.len() - 2)
        .find(|&i| header[i..i + 3].iter().collect::<String>() == "cpu")
        .expect("The header must show cpu.");
    let name_width = user - name - 1;
    let user_width = cpu - 1 - user - 1;
    assert!(
        name_width.abs_diff(3 * user_width) <= 3,
        "The width of name is {name_width} and the width of user is {user_width}. {lines:?}"
    );
    assert!(user_width >= 4, "The column user must stay readable.");
}

/// The panel `processes` puts its rows in the lazy order of btop. It states no
/// field `lift`, so it takes the limits of btop. ADR 0195 in
/// `docs/contributor/adr` records the decision.
#[test]
fn the_panel_of_the_processes_takes_the_lazy_order_with_the_limits_of_btop() {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let panel = dashboard
        .panels
        .iter()
        .find(|p| p.title == "processes")
        .expect("The default dashboard must hold the processes.");
    assert_eq!(panel.sort.as_deref(), Some("lazy"));
    assert_eq!(panel.lift, None);
    assert_eq!(
        panel.threshold_columns,
        vec!["cpu".to_string()],
        "The thresholds colour the column cpu too."
    );
}

/// The grid `core charts` joins the load and the temperature of each core. It
/// holds five parts: a label, and a chart and a number for each of the two
/// targets. Each chart and each number states the gradient of
/// [`five_colours`]. The range of the load is 0 to 100 percent. The range of the
/// temperature is 40 to 100 degrees. A red part therefore means a core that is near its limit.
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
        assert_eq!(part.gradient, Some(five_colours()), "Part {index}.");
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

/// The five colours of the default dashboard, from low to high, as a terminal
/// draws them. Each one is a named colour, so the theme of the terminal
/// decides its shade.
const FIVE_COLOURS: [ratatui::style::Color; 5] = [
    ratatui::style::Color::Magenta,
    ratatui::style::Color::Blue,
    ratatui::style::Color::Green,
    ratatui::style::Color::Yellow,
    ratatui::style::Color::Red,
];

/// Draws the default dashboard in an area of `width` by `height` cells, with
/// `frames` in the panel `title`. Each other panel waits for its first answer.
fn draw_with_frames(
    title: &str,
    frames: Vec<thunderbox_core::Frame>,
    width: u16,
    height: u16,
) -> ratatui::buffer::Buffer {
    let dashboard =
        Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must be correct.");
    let index = dashboard
        .panels
        .iter()
        .position(|panel| panel.title == title)
        .expect("The default dashboard must hold the panel.");
    let mut snapshot = Snapshot::loading(dashboard.panels.len(), dashboard.time.clone());
    snapshot.panels[index] = PanelState::Ready(Arc::new(frames));
    snapshot.updated_at = Some(NETWORK_NOW);
    let area = ratatui::layout::Rect::new(0, 0, width, height);
    let mut buf = ratatui::buffer::Buffer::empty(area);
    thunderbox_dashboard::DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns the colour of each row of the plot of the panel `cpu`, from the
/// bottom row to the top row. The load rises from 0 to 100 percent. Every other
/// panel waits for its first answer, so each braille character of the screen
/// belongs to that chart.
fn colours_of_the_rows_of_the_panel_cpu(width: u16, height: u16) -> Vec<ratatui::style::Color> {
    let stamps: Vec<i64> = (0..=120_i64)
        .map(|i| NETWORK_NOW - 120_000 + i * 1000)
        .collect();
    let load = (0..=120).map(|i| Some(f64::from(i) / 1.2)).collect();
    let frame =
        thunderbox_core::Frame::new(vec![Field::time("time", stamps), Field::f64("cpu", load)]);
    let buf = draw_with_frames("cpu", vec![frame], width, height);
    let mut rows = Vec::new();
    for y in (0..height).rev() {
        let mut colours: Vec<_> = (0..width)
            .map(|x| &buf[(x, y)])
            .filter(|cell| {
                let symbol = cell.symbol().chars().next().unwrap_or(' ');
                ('\u{2801}'..='\u{28ff}').contains(&symbol)
            })
            .map(|cell| cell.fg)
            .collect();
        colours.dedup();
        assert!(
            colours.len() < 2,
            "One row shows one colour. {y}: {colours:?}"
        );
        rows.extend(colours);
    }
    rows
}

/// The chart of the panel `cpu` shows the five colours from the bottom to the
/// top at the size of the scene `app`. Each colour takes one row or more.
/// ADR 0211 in `docs/contributor/adr` records the decision.
#[test]
fn the_chart_of_the_panel_cpu_shows_five_colours_from_the_bottom_to_the_top() {
    let mut colours = colours_of_the_rows_of_the_panel_cpu(110, 30);
    colours.dedup();
    assert_eq!(colours, FIVE_COLOURS);
}

/// A chart of the panel `cpu` with fewer than 5 rows keeps the last colours of
/// the list, as ADR 0109 in `docs/contributor/adr` states. The title bar and the
/// status row take 2 rows of the terminal. A terminal of 24 rows then gives the
/// chart 3 rows, and a terminal of 30 rows gives it 4 rows. A terminal of 31
/// rows is the first one that shows every colour.
#[test]
fn a_short_chart_of_the_panel_cpu_keeps_the_last_colours() {
    for (terminal, first) in [(24, 2), (30, 1), (31, 0)] {
        assert_eq!(
            colours_of_the_rows_of_the_panel_cpu(80, terminal - 2),
            FIVE_COLOURS[first..],
            "A terminal of {terminal} rows."
        );
    }
}

/// The rows that remain go to the hottest colours, as ADR 0216 in
/// `docs/contributor/adr` states. The test names no height of the terminal,
/// because another change of the dashboard can move that height.
#[test]
fn a_chart_of_the_panel_cpu_with_seven_rows_gives_two_rows_to_the_two_hottest_colours() {
    let rows = (30..60)
        .map(|height| colours_of_the_rows_of_the_panel_cpu(110, height))
        .find(|rows| rows.len() == 7)
        .expect("One height of the terminal must give the chart 7 rows.");
    let [magenta, blue, green, yellow, red] = FIVE_COLOURS;
    assert_eq!(rows, [magenta, blue, green, yellow, yellow, red, red]);
}

/// Each number of the grid `core charts` takes the colour of its fifth of the
/// range. A fifth of the load is 20 percentage points, and a fifth of the
/// temperature is 12 degrees. Each pair of values below stands at the lowest
/// value of its fifth, and at a value near the end of its fifth. ADR 0211 in
/// `docs/contributor/adr` records the decision.
#[test]
fn each_number_of_the_core_charts_takes_the_colour_of_its_fifth_of_the_range() {
    let loads = [0.0, 19.0, 20.0, 39.0, 40.0, 59.0, 60.0, 79.0, 80.0, 100.0];
    let heats = [40.0, 51.0, 52.0, 63.0, 64.0, 75.0, 76.0, 87.0, 88.0, 100.0];
    let frame_of = |value: f64, core: usize| {
        let mut field = Field::f64("value", vec![Some(value); 2]);
        field.labels = [("core", core.to_string()), ("core_type", "C".to_string())]
            .map(|(label, value)| (label.to_string(), value))
            .into_iter()
            .collect();
        thunderbox_core::Frame::new(vec![
            Field::time("time", vec![NETWORK_NOW - 60_000, NETWORK_NOW]),
            field,
        ])
    };
    // The view tells the two targets apart by the name of each frame.
    let mut frames = Vec::new();
    for (name, values) in [("load", loads), ("heat", heats)] {
        for (core, value) in values.into_iter().enumerate() {
            let mut frame = frame_of(value, core);
            frame.target = Some(name.to_string());
            frames.push(frame);
        }
    }
    let buf = draw_with_frames("core charts", frames, 110, 30);
    let rows: Vec<Vec<&str>> = (0..30)
        .map(|y| (0..110).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    let dump = rows
        .iter()
        .map(|r| r.concat())
        .collect::<Vec<_>>()
        .join("\n");
    // Returns the first place of `text` in a row, at the column `from` or after
    // it.
    let find = |y: usize, from: usize, text: &str| {
        (from..rows[y].len()).find(|&x| rows[y][x..].concat().starts_with(text))
    };
    for core in 0..10 {
        let label = format!("C{core} ");
        let (y, left) = (0..rows.len())
            .find_map(|y| find(y, 0, &label).map(|x| (y, x)))
            .unwrap_or_else(|| panic!("The grid must show the core {core}. {dump}"));
        for text in [format!("{}%", loads[core]), format!("{}°C", heats[core])] {
            let x = find(y, left, &text)
                .unwrap_or_else(|| panic!("The core {core} must show {text}. {dump}"));
            assert_eq!(
                buf[(x as u16, y as u16)].fg,
                FIVE_COLOURS[core / 2],
                "The core {core} shows {text}."
            );
        }
    }
}

/// The grid `core charts` draws a line between two columns of cells, and it
/// draws no other line. The grid `cores` stated no border, and it left the
/// built-in dashboard (ADR 0179 in `docs/contributor/adr`).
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

/// The label of a cell of the grid `core charts` holds the letter of the type of
/// the core and its number. A core with no known type keeps the letter `C`. Each
/// letter takes one cell, so the charts keep their width. The cells stay in the
/// order of the numbers. ADR 0213 in `docs/contributor/adr` records the decision.
#[tokio::test]
async fn the_grid_of_the_cores_names_each_core_by_its_type_and_its_number() {
    use thunderbox_source_testdata::TestData;

    let cells = |lines: Vec<String>| {
        let top = lines
            .iter()
            .position(|l| l.contains("core charts"))
            .expect("The panel must keep its title.");
        let rows = &lines[top + 1..top + 5];
        // Each cell starts after a line of the border or of the grid.
        let label = |cell: &str| cell.trim().chars().take(3).collect::<String>();
        let labels: Vec<String> = rows
            .iter()
            .flat_map(|row| row.split('│').map(label).collect::<Vec<_>>())
            .filter(|text| !text.is_empty())
            .collect();
        let widths: Vec<_> = rows.iter().map(|row| chart_widths(row)).collect();
        (labels, widths)
    };
    let source = TestData::new().with_series(8);
    let (plain, plain_widths) = cells(draw_with_source(source.clone(), 110, 31).await);
    let (typed, typed_widths) =
        cells(draw_with_source(source.with_efficiency_cores(2), 110, 31).await);
    assert_eq!(
        plain,
        ["C0 ", "C1 ", "C2 ", "C3 ", "C4 ", "C5 ", "C6 ", "C7 "]
    );
    assert_eq!(
        typed,
        ["E0 ", "E1 ", "P2 ", "P3 ", "P4 ", "P5 ", "P6 ", "P7 "]
    );
    assert_eq!(plain_widths, typed_widths, "The charts keep their width.");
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
    rows_of_the_panel_network_in_width(110, full_screen, frames, group)
}

/// Draws the built-in dashboard as [`rows_of_the_panel_network_in_group`] does,
/// in an area that is `width` cells wide. The panel `network` holds half of the
/// width, so an area of 74 cells gives it 37 cells.
fn rows_of_the_panel_network_in_width(
    width: u16,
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
    let area = Rect::new(0, 0, width, 30);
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
/// ADR 0168 in `docs/contributor/adr` records the decision. The panel holds 12
/// of the 24 columns of the grid, so it is 55 cells wide in the area of the
/// scene `app` (ADR 0179). The frames of this test declare no largest rate.
/// Each value of the legend therefore plans the width of the format, and the
/// border shows the names with the values (ADR 0166). The end of the lower
/// side is 1.2 times its 90th percentile, rounded up to two digits (ADR 0167).
#[test]
fn the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app() {
    let rows = rows_of_the_panel_network(false);
    let want = [
        "╭─╮network╭────────────────╮■in    50/s ■out   610/s╭─╮",
        "│4Ki/s       ⣀⣠⣤⣶⣶⡇           ⢀⣀⣠⣴⣶⣾            ⢀⣀⣤⣴⣶⡇│",
        "│     ⢀⣀⣤⣴⣶⣿⣿⣿⣿⣿⣿⣿⣧     ⣀⣀⣤⣶⣶⣿⣿⣿⣿⣿⣿⣿⡄    ⢀⣀⣠⣤⣶⣾⣿⣿⣿⣿⣿⣿⣧│",
        "│-2m ──────────────────── -1m ──────────────────── now│",
        "│⣿⣿⣿⣿⣿⣿⣿⣿⣿⠙⠛⠛⠛⠿⠿⢿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡏⠙⠛⠛⠻⠿⠿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡏⠛⠛⠛⠿⠿⠿⣿⣿│",
        "│1.3Ki/s ⠇         ⠉⠉⠉⠛⠛⠛⠿⠿          ⠉⠉⠉⠛⠛⠻⠿⠿         │",
        "╰─────────────────────────────────────────────────────╯",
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
/// and `7Ki/s`. The panel of the scene `app` holds 55 cells. It shows the
/// names with the values, which need 40 cells. An area of 74 cells gives the
/// panel 37 cells, and the panel then shows the triangles with the values,
/// which need 37 cells. Before ADR 0179 the panel held 37 cells in the area of
/// the scene `app`. The key `z` shows the names with the values on any
/// width that holds 40 cells.
/// ADR 0173 in `docs/contributor/adr` records the rule.
#[test]
fn the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app() {
    let rows = rows_of_the_panel_network_in_group(false, network_frames_with_short_names(), None);
    assert_eq!(
        rows[0],
        "╭─╮network╭────────────────╮■in   9Ki/s ■out   7Ki/s╭─╮",
        "\n{}",
        rows.join("\n")
    );
    let narrow =
        rows_of_the_panel_network_in_width(74, false, network_frames_with_short_names(), None);
    assert_eq!(
        narrow[0],
        "╭─╮network╭─╮■▼   9Ki/s ■▲   7Ki/s╭─╮",
        "\n{}",
        narrow.join("\n")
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
        "╭─╮network · eth0╭─────────╮■in    50/s ■out   610/s╭─╮",
        "\n{}",
        eth0.join("\n")
    );
    // The rows of the plot of the test of the scene app above. The upload
    // stays below the zero line, and the axis of time stands on that line.
    let plot = [
        "│4Ki/s       ⣀⣠⣤⣶⣶⡇           ⢀⣀⣠⣴⣶⣾            ⢀⣀⣤⣴⣶⡇│",
        "│     ⢀⣀⣤⣴⣶⣿⣿⣿⣿⣿⣿⣿⣧     ⣀⣀⣤⣶⣶⣿⣿⣿⣿⣿⣿⣿⡄    ⢀⣀⣠⣤⣶⣾⣿⣿⣿⣿⣿⣿⣧│",
        "│-2m ──────────────────── -1m ──────────────────── now│",
        "│⣿⣿⣿⣿⣿⣿⣿⣿⣿⠙⠛⠛⠛⠿⠿⢿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡏⠙⠛⠛⠻⠿⠿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡏⠛⠛⠛⠿⠿⠿⣿⣿│",
        "│1.3Ki/s ⠇         ⠉⠉⠉⠛⠛⠛⠿⠿          ⠉⠉⠉⠛⠛⠻⠿⠿         │",
        "╰─────────────────────────────────────────────────────╯",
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
        (0, 7, 12, 6),
        "The panel takes the left half of the second row."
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
///
/// The panel is 53 cells wide in the scene, and the names of the four bands fit
/// in the header of the chart `ram`. The panel took 36 cells before ADR 0179 in
/// `docs/contributor/adr`, and the names did not fit then. The test also draws
/// the panel on 72 columns, which gives it 36 cells again. The header then
/// shows the title, the total, and the top.
#[tokio::test]
async fn the_panel_memory_shows_the_charts_ram_and_swap_and_a_note_for_the_other_chart() {
    let screen = draw_the_built_in_dashboard(None).await;
    let narrow =
        draw_the_built_in_dashboard_with(None, thunderbox_widgets::Theme::default(), 4, 72).await;
    for (width, screen) in [(110, screen), (72, narrow)] {
        let rows = rows_of_the_panel(&screen, "memory");
        let dump = rows.join("\n");
        let header = rows[1].split('│').nth(2).unwrap_or_default().trim_end();
        if width == 110 {
            assert_eq!(header, "ram ■cache ■compressed ■wired ■apps", "{dump}");
        } else {
            // The data source testdata declares 16 Gi as the total memory
            // (ADR 0154). The total takes the 6 cells of `15.9Gi`, with spaces
            // at its left (ADR 0166).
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
        }
        assert!(!dump.contains("■■"), "{dump}");
        assert!(dump.contains("│swap ■used"), "{dump}");
        assert!(!dump.contains("pressure"), "{dump}");
        assert!(
            rows.last().unwrap().ends_with("1 chart does not fit.╯"),
            "{dump}"
        );
        assert_eq!(axis_columns(&rows).len(), 1, "{dump}");
    }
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
/// and only `■s ■u` fits. A terminal of 110 columns gives that panel 37
/// cells, and the legend holds `s` and `u` with the values.
///
/// The panel `network` takes 12 of the 24 columns (ADR 0179 in
/// `docs/contributor/adr`). A terminal of 54 columns gives it 27 cells, and
/// only `■in ■out` fits. A terminal of 44 columns gives it 22 cells and
/// `■▼ ■▲`. A terminal of 66 columns gives it 33 cells. The legend then holds
/// `▼` and `▲` with the values. A terminal of 80 columns gives it 40 cells.
/// The legend then holds `in` and `out` with the values. The tutorial `watch-this-machine.md` and ADR 0165 in
/// `docs/contributor/adr` state these facts.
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
        legend_names(top_border(&screen, "network"), "─╮network╭", "/s"),
        ["in", "out"],
        "{dump}"
    );
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 66).await;
    let dump = screen.join("\n");
    assert_eq!(
        legend_names(top_border(&screen, "network"), "─╮network╭", "/s"),
        ["▼", "▲"],
        "{dump}"
    );
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 54).await;
    let dump = screen.join("\n");
    assert_eq!(
        top_border(&screen, "network"),
        "╭─╮network╭────╮■in ■out╭─╮",
        "{dump}"
    );
    let screen = draw_the_built_in_dashboard_with(None, theme(), 1, 44).await;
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
/// moment. Each mark and the text ` of ` keep their cells. The test reads the
/// legends on the screen of the scene. It reads the header of the chart `ram`
/// on 72 columns. The panel `memory` is 36 cells wide there, and the header
/// shows the total (ADR 0179 in `docs/contributor/adr`). It also reads the
/// header on the whole screen of the panel `memory`. ADR 0166 in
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
            network.starts_with("╭─╮network╭") && network.ends_with("/s╭─╮"),
            "{dump}"
        );
        assert_eq!(cells_of(network, '■'), [32, 42], "{dump}");
        assert_eq!(network.chars().count(), 55, "{dump}");
        let narrow = draw_the_text_of_a_dashboard(&text, None, theme(), 1, 72).await;
        let header = ram_header(&narrow);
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
