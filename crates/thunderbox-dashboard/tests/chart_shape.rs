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
        // The plot shows more than the window, and the data source answers
        // for the window. The oldest sample of each answer therefore lies
        // inside the plot, and the columns at that edge can change.
        assert!(count <= 4, "{count} columns changed.");
    }
}
