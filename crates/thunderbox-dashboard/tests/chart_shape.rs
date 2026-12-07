//! Tests of the rule that a chart keeps its shape while its window moves,
//! from the dashboard file to the screen.
//!
//! ADR 0113 in `docs/contributor/adr` records the rule. The data source puts
//! its points on a grid of time, and the chart puts each point on a column of
//! a grid of time. Neither grid moves with the window. Two sets of queries
//! with two windows of one width therefore give two screens that differ by a
//! whole count of columns.

use std::sync::Arc;

use ratatui::buffer::Buffer;
use ratatui::layout::{Rect, Size};
use thunderbox_core::{Dashboard, RelativeTime, TimeRange};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::Registry;

mod common;
use common::settle;

/// The size of the terminal of the tests.
const AREA: Rect = Rect::new(0, 0, 100, 24);

/// Returns a dashboard of one chart over the data source testdata. The lines
/// are fields of the panel.
fn dashboard(lines: &str) -> Dashboard {
    Dashboard::from_toml(&format!(
        "title = \"test\"\n[source.one]\nkind = \"testdata\"\n\
         [[panel]]\ntitle = \"first\"\nkind = \"timeseries\"\n\
         min = 0\nmax = 100\n{lines}\n\
         grid = {{ x = 0, y = 0, w = 24, h = 8 }}\n\
         [[panel.target]]\nsource = \"one\"\nexpr = \"random_walk\"\n"
    ))
    .expect("The dashboard must be correct.")
}

/// Returns the place of the corner where the two axes of the chart meet.
fn corner(buf: &Buffer) -> (u16, u16) {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.")
}

/// Returns one text for each column of dots of the chart, from the oldest to
/// the newest. A braille cell holds two columns of four dots.
fn columns_of_dots(buf: &Buffer) -> Vec<String> {
    let (axis_x, axis_y) = corner(buf);
    let mut out = Vec::new();
    for x in axis_x + 1..buf.area.width - 1 {
        for side in [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]] {
            let mut column = String::new();
            for y in 1..axis_y {
                let bits = buf[(x, y)]
                    .symbol()
                    .chars()
                    .next()
                    .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
                    .map_or(0, |c| c as u32 - 0x2800);
                for bit in side {
                    column.push(if bits & bit != 0 { '1' } else { '0' });
                }
            }
            out.push(column);
        }
    }
    out
}

/// Returns the count of the columns that differ between two screens, after
/// the best whole shift, and that shift. The count leaves out the 2 oldest
/// columns and the 2 newest columns.
fn changed(before: &[String], now: &[String], shifts: usize) -> (usize, usize) {
    let n = before.len().min(now.len());
    (0..=shifts)
        .map(|shift| {
            let count = (shift + 2..n - 2)
                .filter(|&j| before[j] != now[j - shift])
                .count();
            (count, shift)
        })
        .min()
        .expect("The list of shifts holds one shift or more.")
}

/// Runs the dashboard for each window, and returns the columns of dots of the
/// chart of each window. Each window is 60 seconds wide.
async fn screens(dashboard: &Dashboard, starts: &[i64]) -> Vec<Vec<String>> {
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(AREA.width, AREA.height));
    settle(&runtime).await;
    let view = DashboardView::new();
    let mut out = Vec::new();
    for from in starts {
        runtime.set_time_range(TimeRange {
            from: RelativeTime::Absolute(*from),
            to: RelativeTime::Absolute(from + 60_000),
        });
        settle(&runtime).await;
        let snapshot = runtime.snapshot();
        let mut buf = Buffer::empty(AREA);
        view.render(dashboard, &snapshot, AREA, &mut buf);
        out.push(columns_of_dots(&buf));
    }
    out
}

/// The first moment of the first window. It lies on no round step.
const START: i64 = 1_700_000_000_337;

#[tokio::test]
async fn two_sets_of_queries_give_two_screens_that_differ_by_a_whole_shift() {
    // Each window starts 1,130 milliseconds after the window before it. That
    // shift is no whole count of the steps of the chart.
    let starts: Vec<i64> = (0..12).map(|i| START + i * 1_130).collect();
    let screens = screens(&dashboard(""), &starts).await;
    let marked = screens[0].iter().filter(|c| c.contains('1')).count();
    assert!(marked > 50, "The chart must hold points. {marked}");
    let mut shifts = Vec::new();
    for pair in screens.windows(2) {
        let (count, shift) = changed(&pair[0], &pair[1], 8);
        assert_eq!(count, 0, "A column of dots changed. The shift was {shift}.");
        shifts.push(shift);
    }
    assert!(
        shifts.iter().any(|shift| *shift > 0),
        "The chart must move with its window. {shifts:?}"
    );
}

#[tokio::test]
async fn a_panel_that_states_a_round_step_moves_by_the_same_count_of_columns() {
    // The chart holds less than 200 columns of dots for 60 seconds, so its
    // round step is 500 milliseconds. A window that moves 1 second then moves
    // the chart 2 columns of dots.
    let starts: Vec<i64> = (0..8).map(|i| START + i * 1_000).collect();
    let screens = screens(&dashboard("step = \"round\""), &starts).await;
    for pair in screens.windows(2) {
        let (count, shift) = changed(&pair[0], &pair[1], 8);
        assert_eq!(shift, 2, "{count} columns changed.");
        // The runtime asks the data source for the time that the plot shows.
        // The plot then holds a point in each column up to its oldest column.
        assert_eq!(count, 0, "{count} columns changed.");
    }
}

#[tokio::test]
async fn a_chart_with_a_round_step_holds_a_point_in_each_column_of_its_plot() {
    // The plot shows 500 milliseconds in each of its columns of dots, and that
    // is more than the 60 seconds of the window. The data source must answer
    // for the whole plot.
    let screens = screens(&dashboard("step = \"round\""), &[START]).await;
    let empty = screens[0].iter().filter(|c| !c.contains('1')).count();
    assert!(screens[0].len() > 100, "{}", screens[0].len());
    assert_eq!(empty, 0, "{empty} columns of the plot hold no point.");
}

/// A chart with a round step asks for the time of its plot before the data
/// source answers. The chart plans the width of its label column at the first
/// frame, so the runtime reads each width that the column can take. A narrow
/// column then still gives a plot with a point in each column. ADR 0161 in
/// `docs/contributor/adr` records the rule.
#[tokio::test]
async fn a_chart_with_a_narrow_label_column_holds_a_point_in_each_column_of_its_plot() {
    for lines in [
        "step = \"round\"\nlabel_width = 1\ntime_labels = \"in the line\"",
        "step = \"round\"\nlabel_width = 2",
    ] {
        let screens = screens(&dashboard(lines), &[START]).await;
        let empty = screens[0].iter().filter(|c| !c.contains('1')).count();
        assert!(screens[0].len() > 100, "{lines}: {}", screens[0].len());
        assert_eq!(
            empty, 0,
            "{lines}: {empty} columns of the plot hold no point."
        );
    }
}

/// Returns one text for each cell column of the plot of a chart that draws
/// with a line marker, from the oldest to the newest. A line marker holds one
/// column for each cell.
fn columns_of_cells(buf: &Buffer) -> Vec<String> {
    let (axis_x, axis_y) = corner(buf);
    (axis_x + 1..buf.area.width - 1)
        .map(|x| (1..axis_y).map(|y| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Runs the dashboard for each window, and returns the cell columns of the
/// plot of the chart of each window. Each window is 60 seconds wide.
async fn cell_screens(dashboard: &Dashboard, starts: &[i64]) -> Vec<Vec<String>> {
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(AREA.width, AREA.height));
    settle(&runtime).await;
    let view = DashboardView::new().with_marker(dashboard.marker_in_effect());
    let mut out = Vec::new();
    for from in starts {
        runtime.set_time_range(TimeRange {
            from: RelativeTime::Absolute(*from),
            to: RelativeTime::Absolute(from + 60_000),
        });
        settle(&runtime).await;
        let mut buf = Buffer::empty(AREA);
        view.render(dashboard, &runtime.snapshot(), AREA, &mut buf);
        out.push(columns_of_cells(&buf));
    }
    out
}

#[tokio::test]
async fn a_panel_that_states_a_line_marker_changes_no_column_but_the_edges() {
    for text in ["line", "heavy line"] {
        let starts: Vec<i64> = (0..12).map(|i| START + i * 1_130).collect();
        let screens = cell_screens(&dashboard(&format!("marker = \"{text}\"")), &starts).await;
        let marked = screens[0]
            .iter()
            .filter(|c| c.chars().any(|ch| "─━│┃╭╮╯╰┏┓┛┗".contains(ch)))
            .count();
        assert!(marked > 50, "The chart must hold a line. {text} {marked}");
        let mut shifts = Vec::new();
        for pair in screens.windows(2) {
            let (count, shift) = changed(&pair[0], &pair[1], 4);
            assert_eq!(count, 0, "{text}: a column changed. The shift was {shift}.");
            shifts.push(shift);
        }
        assert!(
            shifts.iter().any(|shift| *shift > 0),
            "The chart must move with its window. {text} {shifts:?}"
        );
    }
}

/// Returns the row of the labels of the axis of time of a chart that runs over
/// the window from `START`.
async fn time_labels(lines: &str) -> String {
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let dashboard = dashboard(lines);
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(AREA.width, AREA.height));
    runtime.set_time_range(TimeRange {
        from: RelativeTime::Offset(-60_000),
        to: RelativeTime::Now,
    });
    settle(&runtime).await;
    let mut buf = Buffer::empty(AREA);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), AREA, &mut buf);
    let (_, axis_y) = corner(&buf);
    (1..buf.area.width - 1)
        .map(|x| buf[(x, axis_y + 1)].symbol())
        .collect::<String>()
}

#[tokio::test]
async fn the_labels_of_a_round_step_name_the_ends_that_the_plot_shows() {
    let exact = time_labels("").await;
    let round = time_labels("step = \"round\"").await;
    assert!(exact.contains("-60s") && exact.contains("now"), "{exact}");
    // The plot of a round step shows more than 60 seconds, so its first label
    // names a moment before `-60s`.
    assert!(round.contains("now"), "{round}");
    assert!(!round.contains("-60s"), "{round}");
    // The plot of the panel holds 186 columns of dots of 500 milliseconds each.
    assert!(round.contains("-93s"), "{round}");
}

/// Returns the column of the corner of each chart that the screen holds.
fn corners(buf: &Buffer) -> Vec<u16> {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .filter(|&(x, y)| buf[(x, y)].symbol() == "└")
        .map(|(x, _)| x)
        .collect()
}

#[tokio::test]
async fn a_stack_measures_the_first_label_that_the_plot_of_a_round_step_shows() {
    // A held range of 20 hours names the clock. The plot of a round step shows
    // more than one day. Its first label therefore also holds the day, and it
    // holds 3 more cells than the label of the exact step.
    let dashboard = Dashboard::from_toml(
        "title = \"test\"\nalign = \"column\"\n[source.one]\nkind = \"testdata\"\n\
         [[panel]]\ntitle = \"round\"\nkind = \"timeseries\"\nstep = \"round\"\n\
         grid = { x = 0, y = 0, w = 24, h = 8 }\n\
         [[panel.target]]\nsource = \"one\"\nexpr = \"random_walk\"\n\
         [[panel]]\ntitle = \"exact\"\nkind = \"timeseries\"\n\
         grid = { x = 0, y = 8, w = 24, h = 8 }\n\
         [[panel.target]]\nsource = \"one\"\nexpr = \"random_walk\"\n",
    )
    .expect("The dashboard must be correct.");
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let area = Rect::new(0, 0, 66, 24);
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(area.width, area.height));
    runtime.set_time_range(TimeRange {
        from: RelativeTime::Absolute(START - 20 * 3_600_000),
        to: RelativeTime::Absolute(START),
    });
    settle(&runtime).await;
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    let corners = corners(&buf);
    assert_eq!(corners.len(), 2, "The screen must hold two charts.");
    assert_eq!(
        corners[0], corners[1],
        "Both charts must start at the same cell."
    );
    // The label `01-02 14:00` holds 11 cells and needs 10.
    assert_eq!(corners[0], 11);
}

/// A dashboard of a stat tile and a grid panel with a small chart. Both charts
/// state their limits, so the scale of a bar does not follow the data.
const SMALL_CHARTS: &str = r#"
title = "small"
[source.one]
kind = "testdata"

[[panel]]
title = "tile"
kind = "stat"
min = 0
max = 100
grid = { x = 0, y = 0, w = 24, h = 6 }
[[panel.target]]
source = "one"
expr = "random_walk"

[[panel]]
title = "cores"
kind = "grid"
by = "core"
grid = { x = 0, y = 6, w = 24, h = 4 }
[[panel.target]]
name = "load"
source = "one"
expr = "cpu.cores"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
"#;

/// Returns one text for each column of a part of the screen. The text holds
/// the cells of the column that draw a bar or a dot, and a space for every
/// other cell. The number and the label of a tile therefore change no column.
fn bar_columns(buf: &Buffer, part: Rect) -> Vec<String> {
    (part.left()..part.right())
        .map(|x| {
            (part.top()..part.bottom())
                .map(|y| {
                    let symbol = buf[(x, y)].symbol();
                    let drawn = symbol.chars().next().is_some_and(|c| {
                        ('\u{2801}'..='\u{28FF}').contains(&c)
                            || ('\u{2581}'..='\u{2588}').contains(&c)
                    });
                    if drawn { symbol } else { " " }
                })
                .collect::<String>()
        })
        .collect()
}

/// Returns one text for each column of dots of a part of the screen, as
/// [`columns_of_dots`] does for the plot of a chart. A braille cell holds two
/// columns of dots, so a move by one point regroups the dots into other cells.
/// The dots of a column stay the same.
fn dots_of_columns(buf: &Buffer, part: Rect) -> Vec<String> {
    let mut out = Vec::new();
    for x in part.left()..part.right() {
        for side in [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]] {
            let mut column = String::new();
            for y in part.top()..part.bottom() {
                let bits = buf[(x, y)]
                    .symbol()
                    .chars()
                    .next()
                    .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
                    .map_or(0, |c| c as u32 - 0x2800);
                for bit in side {
                    column.push(if bits & bit != 0 { '1' } else { '0' });
                }
            }
            out.push(column);
        }
    }
    out
}

/// Runs the dashboard for each window of 60 seconds, and returns the screen of
/// each window.
async fn buffers(text: &str, starts: &[i64]) -> (Dashboard, Vec<Buffer>) {
    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(AREA.width, AREA.height));
    settle(&runtime).await;
    let view = DashboardView::new();
    let mut out = Vec::new();
    for from in starts {
        runtime.set_time_range(TimeRange {
            from: RelativeTime::Absolute(*from),
            to: RelativeTime::Absolute(from + 60_000),
        });
        settle(&runtime).await;
        let mut buf = Buffer::empty(AREA);
        view.render(&dashboard, &runtime.snapshot(), AREA, &mut buf);
        out.push(buf);
    }
    (dashboard, out)
}

/// Returns the count of columns that change between two screens after the best
/// whole shift, and the largest of the best shifts. Each window starts 1,130
/// milliseconds after the window before it, which is no whole step.
async fn small_chart_changes(
    text: &str,
    part: Rect,
    columns_of: fn(&Buffer, Rect) -> Vec<String>,
) -> (usize, usize, usize) {
    let starts: Vec<i64> = (0..30).map(|i| START + i * 1_130).collect();
    let (_, screens) = buffers(text, &starts).await;
    let columns: Vec<Vec<String>> = screens.iter().map(|b| columns_of(b, part)).collect();
    let marked = columns[0]
        .iter()
        .filter(|c| !c.trim_matches(&[' ', '0'][..]).is_empty())
        .count();
    let (mut changed_total, mut largest_shift) = (0, 0);
    for pair in columns.windows(2) {
        let (count, shift) = changed(&pair[0], &pair[1], 16);
        changed_total += count;
        largest_shift = largest_shift.max(shift);
    }
    (changed_total, largest_shift, marked)
}

#[tokio::test]
async fn the_small_chart_of_a_stat_tile_keeps_its_shape_while_the_window_moves() {
    // The chart lies in the last rows of the tile, below the number and inside
    // the border. The screen of the terminal is 100 cells wide.
    let tile = Rect::new(1, 7, 98, 6);
    let (changed_total, shift, marked) = small_chart_changes(SMALL_CHARTS, tile, bar_columns).await;
    assert!(marked > 10, "The tile must hold a chart. {marked}");
    assert!(shift > 0, "The chart must move with its window.");
    assert_eq!(changed_total, 0, "{changed_total} columns changed.");
}

#[tokio::test]
async fn the_small_chart_of_a_grid_part_keeps_its_shape_while_the_window_moves() {
    let part = Rect::new(1, 15, 98, 1);
    let (changed_total, shift, marked) =
        small_chart_changes(SMALL_CHARTS, part, dots_of_columns).await;
    assert!(marked > 5, "The part must hold a chart. {marked}");
    assert!(shift > 0, "The chart must move with its window.");
    assert_eq!(changed_total, 0, "{changed_total} columns changed.");
}

/// Returns the text of the row of the buffer that holds the label `0%`, and the
/// number of that row. The label stands in the last row of the plot of a chart
/// with the axis `inside` and no time axis.
fn row_of_the_bottom_label(buf: &Buffer) -> u16 {
    (0..buf.area.height)
        .find(|&y| {
            let row: String = (1..buf.area.width - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect();
            row.starts_with("0% ")
        })
        .expect("The chart must write the bottom label.")
}

#[tokio::test]
async fn a_chart_with_an_axis_inside_the_plot_holds_a_point_in_each_column_of_its_plot() {
    // The plot of the chart takes the whole inner width. That width is 98
    // cells, which are 196 columns of dots. After `set_panel_area`, the runtime
    // must ask the data source for that many columns. It must not ask for the
    // range of a label column, because the chart draws no such column.
    //
    // The test reads every row of the plot, and it accepts any braille
    // character. The value of a column can lie near 0, and then the fill of
    // that column holds the bottom rows alone. A fixed window keeps the values
    // the same at each run.
    let lines = "step = \"round\"\naxis = \"inside\"\ntime_labels = \"none\"";
    let dashboard = dashboard(lines);
    let registry =
        Registry::new().with("one", Arc::new(thunderbox_source_testdata::TestData::new()));
    let mut runtime = DashboardRuntime::new(
        dashboard.clone(),
        registry,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    runtime.set_panel_area(Size::new(AREA.width, AREA.height));
    runtime.set_time_range(TimeRange {
        from: RelativeTime::Absolute(START),
        to: RelativeTime::Absolute(START + 60_000),
    });
    settle(&runtime).await;
    let mut buf = Buffer::empty(AREA);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), AREA, &mut buf);
    // The plot ends at the row of the bottom label, and it starts below the
    // title row.
    let last = row_of_the_bottom_label(&buf);
    let empty: Vec<u16> = (1..AREA.width - 1)
        .filter(|&x| {
            !(1..=last).any(|y| {
                buf[(x, y)]
                    .symbol()
                    .chars()
                    .next()
                    .is_some_and(|c| ('\u{2800}'..='\u{28FF}').contains(&c) && c != '\u{2800}')
            })
        })
        .collect();
    assert!(
        empty.is_empty(),
        "{} columns of the plot hold no point. {empty:?}",
        empty.len()
    );
}
