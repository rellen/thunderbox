//! Tests of the labels of the axis of values of a chart with a short plot.
//!
//! ADR 0143 in `docs/contributor/adr` records the rules. A plot of 3 rows or
//! more writes a label at its bottom, at its middle, and at its top. A plot of
//! 2 rows writes the bottom label and the top label. A plot of 1 row writes the
//! top label alone. The tests draw a chart of a stated height. The chart holds
//! one row of border above the plot. Below the plot it holds the axis line, the
//! labels of the axis of time, and one row of border. A chart of `h` rows
//! therefore holds a plot of `h - 4` rows.

use super::*;
use thunderbox_core::{Field, FieldConfig, Frame, TimeLabelPlace};

const GI: f64 = 1024.0 * 1024.0 * 1024.0;

/// Returns the height of a chart whose plot holds `rows` rows.
fn height_of(rows: u16) -> u16 {
    rows + 4
}

/// Returns a frame of one field that rises from 0 to `top`.
fn rising(name: &str, unit: &str, top: f64, below: bool) -> Field {
    let values = (0..30).map(|i| Some(top * f64::from(i) / 29.0)).collect();
    Field::f64(name, values).with_config(FieldConfig {
        unit: Some(unit.into()),
        below: below.then_some(true),
        ..FieldConfig::default()
    })
}

/// Returns the frames of the fields. The frame holds a column of time first.
fn frames_of(fields: Vec<Field>) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..30).map(|i| i * 1000).collect();
    let mut all = vec![Field::time("time", stamps)];
    all.extend(fields);
    vec![Frame::named("s", all)]
}

/// Draws the panel into a plain buffer.
fn draw(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the column of the axis of values and the row of the axis of time.
fn corner_of(buf: &Buffer) -> (u16, u16) {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "\u{2514}")
        .expect("The chart must draw the two axes.")
}

/// Returns the text that each row of the plot holds left of the axis of
/// values, from the top row to the bottom row. A text has no space at its
/// sides.
fn label_column(buf: &Buffer) -> Vec<String> {
    let (axis_x, axis_y) = corner_of(buf);
    (1..axis_y)
        .map(|y| {
            (1..axis_x)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .collect()
}

/// Draws a chart of one series of percent with a plot of `rows` rows.
fn one_series(rows: u16, options: PanelOptions<'_>) -> Vec<String> {
    let f = frames_of(vec![rising("v", "percent", 60.0, false)]);
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
    label_column(&draw(&p, 40, height_of(rows)))
}

fn labels(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| (*text).to_string()).collect()
}

#[test]
fn a_plot_of_1_row_writes_the_top_label_alone() {
    assert_eq!(one_series(1, PanelOptions::default()), labels(&["100%"]));
}

#[test]
fn a_plot_of_2_rows_writes_the_bottom_label_and_the_top_label() {
    assert_eq!(
        one_series(2, PanelOptions::default()),
        labels(&["100%", "0%"])
    );
}

#[test]
fn a_plot_of_3_rows_writes_three_labels() {
    assert_eq!(
        one_series(3, PanelOptions::default()),
        labels(&["100%", "50%", "0%"])
    );
}

#[test]
fn a_plot_of_4_rows_writes_three_labels_and_leaves_one_row_empty() {
    assert_eq!(
        one_series(4, PanelOptions::default()),
        labels(&["100%", "", "50%", "0%"])
    );
}

#[test]
fn a_plot_of_2_rows_that_holds_four_gibibytes_writes_both_ends() {
    let f = frames_of(vec![rising("v", "bytes", 4.0 * GI, false)]);
    let theme = Theme::default();
    let options = PanelOptions {
        max: Some(4.0 * GI),
        ..PanelOptions::default()
    };
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
    let column = label_column(&draw(&p, 40, 6));
    assert_eq!(column.len(), 2, "{column:?}");
    assert!(column[0].starts_with("4"), "{column:?}");
    assert!(column[1].starts_with("0"), "{column:?}");
}

#[test]
fn a_plot_of_2_rows_that_holds_a_min_and_a_max_writes_both_limits() {
    let options = PanelOptions {
        min: Some(20.0),
        max: Some(80.0),
        ..PanelOptions::default()
    };
    assert_eq!(one_series(2, options), labels(&["80%", "20%"]));
    assert_eq!(one_series(1, options), labels(&["80%"]));
    assert_eq!(one_series(3, options), labels(&["80%", "50%", "20%"]));
}

/// Draws a chart of two series with a plot of `rows` rows.
fn two_series(rows: u16) -> Vec<String> {
    let f = frames_of(vec![
        rising("a", "percent", 60.0, false),
        rising("b", "percent", 30.0, false),
    ]);
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    label_column(&draw(&p, 40, height_of(rows)))
}

#[test]
fn a_chart_of_two_series_follows_the_same_rule() {
    assert_eq!(two_series(1), labels(&["100%"]));
    assert_eq!(two_series(2), labels(&["100%", "0%"]));
    assert_eq!(two_series(3), labels(&["100%", "50%", "0%"]));
}

/// Draws a diverging chart with a plot of `rows` rows. Each side holds one
/// series.
fn diverging_chart(rows: u16) -> Vec<String> {
    let f = frames_of(vec![
        rising("rx", "percent", 40.0, false),
        rising("tx", "percent", 20.0, true),
    ]);
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    label_column(&draw(&p, 40, height_of(rows)))
}

#[test]
fn a_diverging_plot_of_1_row_writes_the_end_of_the_upper_side_alone() {
    assert_eq!(diverging_chart(1), labels(&["50%"]));
}

#[test]
fn a_diverging_plot_of_2_rows_writes_the_end_of_each_side() {
    assert_eq!(diverging_chart(2), labels(&["50%", "20%"]));
}

#[test]
fn a_diverging_plot_of_3_rows_writes_the_zero_line_between_the_ends() {
    assert_eq!(diverging_chart(3), labels(&["50%", "0%", "20%"]));
}

/// Returns the column of the axis of values for a chart of a stated height.
fn axis_column(f: &[Frame], options: PanelOptions<'_>, rows: u16) -> u16 {
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(f), &theme).options(options);
    corner_of(&draw(&p, 40, height_of(rows))).0
}

#[test]
fn the_column_of_labels_keeps_its_width_when_the_height_of_the_plot_changes() {
    // The axis runs from -1 to 1000, with one decimal place. The panel states
    // both ends, so the chart plans the width of the widest of the three
    // labels `-1.0`, `499.5`, and `1.0K`. The middle label is wider than each
    // end. The plot of 1 row writes the top label alone, and the plot of 2
    // rows writes no middle label. The planned width keeps the column at the
    // width of the middle label at each height (ADR 0161 in
    // docs/contributor/adr).
    let f = frames_of(vec![rising("v", "", 1000.0, false)]);
    let options = PanelOptions {
        min: Some(-1.0),
        max: Some(1000.0),
        decimals: Some(1),
        ..PanelOptions::default()
    };
    let columns: Vec<u16> = (1..=6).map(|rows| axis_column(&f, options, rows)).collect();
    assert!(
        columns.iter().all(|column| *column == columns[0]),
        "The columns of the axis of values for a plot of 1 row to 6 rows: {columns:?}."
    );
    assert_eq!(columns[0], 1 + 5, "{columns:?}");
}

#[test]
fn a_chart_with_an_axis_inside_the_plot_keeps_its_two_ends() {
    let f = frames_of(vec![rising("v", "percent", 60.0, false)]);
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .axis(ChartAxis::Inside)
        .time_label_place(TimeLabelPlace::Hidden);
    let two = rows_of(&draw(&p, 20, 4));
    assert!(two[1].starts_with("\u{2502}100%"), "{two:?}");
    assert!(two[2].starts_with("\u{2502}0%"), "{two:?}");
    let one = rows_of(&draw(&p, 20, 3));
    assert!(one[1].starts_with("\u{2502}100%"), "{one:?}");
}

/// Returns the text of each row of the buffer.
fn rows_of(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect()
}

/// Draws a chart of one series that rises to 60 percent, and returns its rows.
fn rising_chart(w: u16, h: u16) -> Vec<String> {
    let f = frames_of(vec![rising("v", "percent", 60.0, false)]);
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    rows_of(&draw(&p, w, h))
}

// The three tests below hold the text that the chart drew before ADR 0143.
// A plot of 3 rows or more must draw the same cells.

#[test]
fn a_plot_of_3_rows_draws_the_cells_of_the_chart_before_the_change() {
    assert_eq!(
        rising_chart(30, 7),
        [
            "╭p───────────────────────────╮",
            "│100%│                       │",
            "│ 50%│            ⢀⣀⣀⣠⣤⣤⣤⣴⣶⣶⣾│",
            "│  0%│⣀⣀⣠⣤⣤⣴⣶⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│",
            "│    └───────────────────────│",
            "│ -29s         -14s       now│",
            "╰────────────────────────────╯",
        ]
    );
}

#[test]
fn a_plot_of_4_rows_draws_the_cells_of_the_chart_before_the_change() {
    assert_eq!(
        rising_chart(40, 8),
        [
            "╭p─────────────────────────────────────╮",
            "│100%│                                 │",
            "│    │                            ⣀⣀⣀⣠⣤│",
            "│ 50%│             ⢀⣀⣀⣠⣤⣤⣤⣶⣶⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿│",
            "│  0%│⣀⣀⣤⣤⣤⣴⣶⣶⣶⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│",
            "│    └─────────────────────────────────│",
            "│ -29s               -14s           now│",
            "╰──────────────────────────────────────╯",
        ]
    );
}

#[test]
fn a_plot_of_6_rows_draws_the_cells_of_the_chart_before_the_change() {
    assert_eq!(
        rising_chart(24, 10),
        [
            "╭p─────────────────────╮",
            "│100%│                 │",
            "│    │                 │",
            "│    │              ⣀⣠⣴│",
            "│ 50%│         ⣀⣤⣴⣶⣿⣿⣿⣿│",
            "│    │    ⢀⣠⣤⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿│",
            "│  0%│⣀⣤⣴⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿│",
            "│    └─────────────────│",
            "│ -29s      -14s    now│",
            "╰──────────────────────╯",
        ]
    );
}
