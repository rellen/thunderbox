//! Tests of the grid of time of a strip panel, from the dashboard file to the
//! screen.
//!
//! The dashboard that the program holds inside itself holds the panel `memory`.
//! That panel draws the chart `ram`, which stacks four series. It also draws
//! the chart `swap`, which holds one series. The two charts must end in one
//! column of dots in each frame. ADR 0170 in `docs/contributor/adr` records the rule.

use std::ops::Range;
use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, PanelKind};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// The dashboard that the program holds inside itself.
const DEFAULT_DASHBOARD: &str = include_str!("../../thunderbox/src/default.toml");

/// The size of the scene `app`, less the title bar and the status row.
const AREA: (u16, u16) = (110, 30);

/// A moment on no round step, in milliseconds after the Unix epoch.
const NOW: i64 = 1_764_500_123_456;

/// Returns one frame of one series with a point in each second, from 130
/// seconds before `now` to `now`. The value of a point depends on its moment
/// alone.
fn series(name: &str, now: i64) -> Frame {
    let stamps: Vec<i64> = (-130..=0).map(|s| now + s * 1000).collect();
    let values = stamps
        .iter()
        .map(|t| Some(2.0e9 + 1.0e9 * ((*t / 1000) as f64 / 7.0).sin()))
        .collect();
    let config = FieldConfig {
        unit: Some("bytes".into()),
        ..FieldConfig::default()
    };
    let mut frame = Frame::new(vec![
        Field::time("time", stamps),
        Field::f64(name, values).with_config(config),
    ]);
    // The runtime writes the name of the target on each frame.
    frame.target = Some(name.to_string());
    frame
}

/// Returns the screen of the dashboard for the refresh at `now`. The panel
/// `memory` holds the answer of a live source, and each other panel waits.
fn screen(now: i64) -> Buffer {
    let dashboard = Dashboard::from_toml(DEFAULT_DASHBOARD).expect("The dashboard must load.");
    let index = dashboard
        .panels
        .iter()
        .position(|panel| panel.kind == PanelKind::Strip && panel.title == "memory")
        .expect("The dashboard holds the panel memory.");
    let mut snapshot = Snapshot::loading(dashboard.panels.len(), dashboard.time.clone());
    let frames: Vec<Frame> = ["apps", "wired", "compressed", "cache", "swap", "pressure"]
        .iter()
        .map(|name| series(name, now))
        .collect();
    snapshot.panels[index] = PanelState::Ready(Arc::new(frames));
    snapshot.updated_at = Some(now);
    let area = Rect::new(0, 0, AREA.0, AREA.1);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns the text of each row of the part of a buffer that the panel
/// `memory` holds: the columns 0 to 35.
fn rows_of(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| (0..36).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// Returns the column of dots in which the newest dot of a plot stands. A
/// cell holds 2 columns of dots. The plot is the rows `rows` and the columns
/// `columns` of the buffer.
fn newest_dot_column(buf: &Buffer, rows: &Range<u16>, columns: &Range<u16>) -> u16 {
    let right = |symbol: &str| {
        let bits = symbol
            .chars()
            .next()
            .and_then(|c| (c as u32).checked_sub(0x2800))
            .unwrap_or(0);
        bits & 0b1011_1000 != 0
    };
    let cell = columns
        .clone()
        .rev()
        .find(|&x| rows.clone().any(|y| buf[(x, y)].symbol() != " "))
        .expect("The plot must hold a dot.");
    let on_right = rows.clone().any(|y| right(buf[(cell, y)].symbol()));
    cell * 2 + u16::from(on_right)
}

/// Returns the newest column of dots of the chart `ram` and of the chart
/// `swap` on a screen of the panel `memory`.
///
/// The header row of each chart names it. The plot of `ram` lies between the
/// header of `ram` and the header of `swap`. The plot of `swap` ends at the
/// row of the axis of time.
fn newest_columns(buf: &Buffer) -> [u16; 2] {
    let rows = rows_of(buf);
    let row_with = |text: &str| {
        rows.iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("A row must hold {text}.\n{}", rows.join("\n")))
    };
    let (ram, swap, axis) = (row_with("│ram"), row_with("│swap"), row_with("└"));
    let corner = rows[axis].chars().position(|c| c == '└').unwrap_or(0) as u16;
    let columns = corner + 1..35;
    let ram_rows = ram as u16 + 1..swap as u16;
    let swap_rows = swap as u16 + 1..axis as u16;
    [
        newest_dot_column(buf, &ram_rows, &columns),
        newest_dot_column(buf, &swap_rows, &columns),
    ]
}

/// The refresh moves by 1 second in each frame. The chart `ram` stacks four
/// series, so it moves by whole cells. The chart `swap` holds one series, and
/// it moved by one column of dots. The two charts then ended in two columns of
/// dots in half of the frames.
#[test]
fn the_charts_ram_and_swap_of_the_built_in_panel_end_in_the_same_column_of_dots() {
    for k in 0..20 {
        let buf = screen(NOW + k * 1000);
        let columns = newest_columns(&buf);
        assert_eq!(
            columns[0],
            columns[1],
            "The two charts must end in one column of dots at frame {k}. {columns:?}\n{}",
            rows_of(&buf).join("\n")
        );
    }
}
