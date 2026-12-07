//! Tests of the field `label_width`, from the dashboard file to the screen.
//!
//! The field states the width of the label column of a time series panel or
//! of a strip panel. [`DashboardView`] gives it to the chart, and a stack of
//! `align = "column"` can give a wider width. ADR 0161 in
//! `docs/contributor/adr` records the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// The width of the area that every test in this file draws into.
const WIDTH: u16 = 60;

/// The height of the area that every test in this file draws into.
const HEIGHT: u16 = 20;

/// Returns frames of one share of use that rises from 10 to 80 percent. The
/// column declares the smallest value 0 and the largest value 100. The frame
/// carries the name of the target `target`.
fn shares(target: &str) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..8).map(|i| i * 1000).collect();
    let values = (0..8).map(|i| Some(10.0 + 10.0 * f64::from(i))).collect();
    let config = FieldConfig {
        unit: Some("percent".into()),
        min: Some(0.0),
        max: Some(100.0),
        ..FieldConfig::default()
    };
    let mut frame = Frame::named(
        "s",
        vec![
            Field::time("time", stamps),
            Field::f64("v", values).with_config(config),
        ],
    );
    frame.target = Some(target.into());
    vec![frame]
}

/// Draws the dashboard with frames of a share for each panel, and returns
/// the buffer.
fn draw(text: &str) -> Buffer {
    let dashboard = Dashboard::from_toml(text).expect("The test dashboard must be correct.");
    let count = dashboard.panels.len();
    let mut snapshot = Snapshot::loading(count, TimeRange::default());
    for panel in &mut snapshot.panels {
        *panel = PanelState::Ready(Arc::new(shares("share")));
    }
    let area = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &snapshot, area, &mut buf);
    buf
}

/// Returns the text of row `y` of a buffer.
fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// Returns the column of the line of the value axis in row `y`. The border of
/// a panel draws the same character, so the function takes the second such
/// cell of the row.
fn axis_column(buf: &Buffer, y: u16) -> Option<u16> {
    (0..buf.area.width)
        .filter(|x| buf[(*x, y)].symbol() == "\u{2502}")
        .nth(1)
}

/// Returns the text of a dashboard of one time series panel over the whole
/// area. The text `fields` holds more fields of the panel.
fn time_series(fields: &str) -> String {
    format!(
        "title = \"t\"\n[[panel]]\ntitle = \"cpu\"\nkind = \"timeseries\"\n{fields}\n\
         grid = {{ x = 0, y = 0, w = 24, h = 20 }}\n"
    )
}

#[test]
fn the_field_label_width_of_a_time_series_panel_reaches_the_screen() {
    // The data source declares 0 and 100, so the panel plans the 4 cells of
    // `100%` when the file states no width.
    let planned = draw(&time_series(""));
    assert_eq!(axis_column(&planned, 1), Some(5), "{}", row(&planned, 1));
    let stated = draw(&time_series("label_width = 9"));
    assert_eq!(axis_column(&stated, 1), Some(10), "{}", row(&stated, 1));
    assert!(
        row(&stated, 1).starts_with("│     100%│"),
        "{}",
        row(&stated, 1)
    );
}

#[test]
fn the_field_label_width_of_a_strip_panel_reaches_each_chart() {
    let text = "title = \"t\"\n[[panel]]\ntitle = \"memory\"\nkind = \"strip\"\n\
                label_width = 7\ngrid = { x = 0, y = 0, w = 24, h = 20 }\n\
                [[panel.target]]\nname = \"share\"\nsource = \"s\"\nexpr = \"share\"\n\
                [[panel.chart]]\ntitle = \"a\"\ntargets = [\"share\"]\n\
                [[panel.chart]]\ntitle = \"b\"\ntargets = [\"share\"]\n";
    let buf = draw(text);
    let columns: Vec<Option<u16>> = (1..HEIGHT - 3).map(|y| axis_column(&buf, y)).collect();
    assert!(
        columns.iter().all(|x| *x == Some(8)),
        "The line of each value axis stands after a column of 7 cells. {columns:?}"
    );
}

/// A stack of `align = "column"` gives each panel the widest width of the
/// stack. A width that one panel states then reaches the other panel too.
#[test]
fn a_stack_gives_the_width_that_one_panel_states_to_each_panel() {
    let text = "title = \"t\"\nalign = \"column\"\n\
                [[panel]]\ntitle = \"a\"\nkind = \"timeseries\"\nlabel_width = 9\n\
                grid = { x = 0, y = 0, w = 24, h = 10 }\n\
                [[panel]]\ntitle = \"b\"\nkind = \"timeseries\"\n\
                grid = { x = 0, y = 10, w = 24, h = 10 }\n";
    let buf = draw(text);
    assert_eq!(axis_column(&buf, 1), Some(10), "{}", row(&buf, 1));
    assert_eq!(axis_column(&buf, 11), Some(10), "{}", row(&buf, 11));
}
