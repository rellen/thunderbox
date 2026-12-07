//! Tests of the width of the label column of a chart.
//!
//! The width comes from facts that are known before the data arrives, in this
//! order: a stated width, the range of the axis when both of its ends are
//! known, and the widest label of the format of the unit. No width comes from
//! the values that the chart holds now. ADR 0161 in `docs/contributor/adr`
//! records the rules.

use super::*;
use crate::MISSING;
use thunderbox_core::{Field, Frame, TimeWindow};

/// One gibibyte.
const GI: f64 = 1024.0 * 1024.0 * 1024.0;

/// Returns a frame of one series with a point in each second from 0. The
/// column holds the unit `unit`, and it declares the smallest value `min` and
/// the largest value `max`.
fn frame(unit: &str, values: &[f64], min: Option<f64>, max: Option<f64>) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", values.iter().map(|v| Some(*v)).collect());
    field.config.unit = Some(unit.into());
    field.config.min = min;
    field.config.max = max;
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns 30 values that rise from 0 to `peak`.
fn rise_to(peak: f64) -> Vec<f64> {
    (0..30).map(|i| peak * f64::from(i) / 29.0).collect()
}

/// Draws a panel into a plain buffer of `w` by `h` cells.
fn draw(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the column of the corner where the two axes meet.
fn corner(buf: &Buffer) -> u16 {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .map(|(x, _)| x)
        .unwrap_or_else(|| panic!("The panel must draw the two axes.\n{}", text(buf)))
}

/// Returns the text of each row of a buffer, one row in each line.
fn text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the label of the axis of values in each row above the corner,
/// from the top row, with no space at its sides. A row with no label holds
/// no entry.
fn value_labels(buf: &Buffer) -> Vec<String> {
    let axis_x = corner(buf);
    (1..buf.area.height - 1)
        .map(|y| {
            (1..axis_x)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|label| !label.is_empty() && !label.contains(['─', '└', '-']))
        .collect()
}

/// The options of a chart that writes a count of bytes in the short form.
fn short() -> PanelOptions<'static> {
    PanelOptions {
        short: Some(true),
        ..PanelOptions::default()
    }
}

/// Returns the width of the label column that a panel draws in an area of 60
/// by 12 cells. The function also asserts that the measurement of the panel
/// gives the same width.
fn column_of(panel: &TimeSeriesPanel<'_>) -> u16 {
    let buf = draw(panel, 60, 12);
    let drawn = corner(&buf) - 1;
    assert_eq!(
        panel.measure_label_width_in(Rect::new(0, 0, 60, 12)),
        drawn,
        "The measurement must give the width that the panel draws.\n{}",
        text(&buf)
    );
    drawn
}

#[test]
fn a_stated_width_gives_the_label_column_exactly_that_width() {
    let theme = Theme::default();
    let f = frame("percent", &rise_to(40.0), Some(0.0), Some(100.0));
    for width in [4, 6, 9] {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).label_width(width);
        assert_eq!(column_of(&panel), width, "The stated width is {width}.");
    }
}

/// A label that is wider than the stated column takes the symbol of a number
/// that a panel cannot show. The column never takes the width of a label, and
/// no panel cuts a number (ADR 0065 in `docs/contributor/adr`).
#[test]
fn a_label_that_is_wider_than_the_stated_column_shows_the_symbol_in_place_of_its_number() {
    let theme = Theme::default();
    let f = frame("percent", &rise_to(40.0), Some(0.0), Some(100.0));
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).label_width(3);
    let buf = draw(&panel, 60, 12);
    assert_eq!(corner(&buf), 1 + 3, "{}", text(&buf));
    assert_eq!(value_labels(&buf), [MISSING, "50%", "0%"], "{}", text(&buf));
}

/// Both ends of the axis are known before the data arrives. The column then
/// holds the widest label that those ends give, and no empty cell stands at
/// the left of that label.
#[test]
fn a_known_range_gives_the_column_the_width_of_its_widest_label() {
    let theme = Theme::default();
    // The data source declares 0 and 16 gibibytes. The labels are `16Gi`,
    // `8Gi`, and `0`. The format alone needs the 7 cells of `999.9Gi`.
    let declared = frame("bytes", &rise_to(5.0 * GI), Some(0.0), Some(16.0 * GI));
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&declared), &theme).options(short());
    assert_eq!(column_of(&panel), 4);
    let buf = draw(&panel, 60, 12);
    assert_eq!(value_labels(&buf), ["16Gi", "8Gi", "0"], "{}", text(&buf));
    assert!(text(&buf).contains("│16Gi│"), "{}", text(&buf));
    // The panel states both ends. The labels are `50%`, `25%`, and `0%`.
    let stated = frame("percent", &rise_to(40.0), None, None);
    let options = PanelOptions {
        min: Some(0.0),
        max: Some(50.0),
        ..PanelOptions::default()
    };
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&stated), &theme).options(options);
    assert_eq!(column_of(&panel), 3);
    // The panel states the bottom, and the data source declares the top.
    let top = frame("bytes", &rise_to(5.0 * GI), None, Some(16.0 * GI));
    let options = PanelOptions {
        min: Some(0.0),
        ..short()
    };
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&top), &theme).options(options);
    assert_eq!(column_of(&panel), 4);
}

/// A declared top with no known bottom is no known range. The bottom of
/// such an axis follows the data, and so does the middle label.
#[test]
fn a_declared_top_with_no_known_bottom_takes_the_width_of_the_format() {
    let theme = Theme::default();
    for min in [None, Some(5.0 * GI)] {
        let f = frame("bytes", &rise_to(5.0 * GI), min, Some(16.0 * GI));
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(short());
        assert_eq!(column_of(&panel), 7, "The declared bottom is {min:?}.");
    }
}

/// A stacked chart starts its axis at 0. A declared top is then a known range.
#[test]
fn a_stacked_chart_with_a_declared_top_knows_its_range() {
    let theme = Theme::default();
    let f = frame("bytes", &rise_to(5.0 * GI), None, Some(16.0 * GI));
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .options(short())
        .stack_series(true);
    assert_eq!(column_of(&panel), 4);
}

#[test]
fn no_known_range_gives_the_column_the_widest_label_of_the_format() {
    let theme = Theme::default();
    for (unit, options, width) in [
        ("bytes", short(), 7),
        ("bytes/s", short(), 9),
        ("bytes/s", PanelOptions::default(), 10),
        ("percent", PanelOptions::default(), 4),
        ("seconds", PanelOptions::default(), 6),
        ("", PanelOptions::default(), 6),
    ] {
        let f = frame(unit, &rise_to(3.0), None, None);
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
        assert_eq!(column_of(&panel), width, "The unit is {unit:?}.");
    }
}

/// The first rule that applies sets the width: a stated width, then a known
/// range, then the format.
#[test]
fn a_stated_width_wins_over_a_known_range_and_a_known_range_wins_over_the_format() {
    let theme = Theme::default();
    let known = frame("bytes", &rise_to(5.0 * GI), Some(0.0), Some(16.0 * GI));
    let unknown = frame("bytes", &rise_to(5.0 * GI), None, None);
    let panel =
        |frames| TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme).options(short());
    assert_eq!(column_of(&panel(&unknown)), 7, "the format");
    assert_eq!(column_of(&panel(&known)), 4, "a known range");
    assert_eq!(
        column_of(&panel(&known).label_width(9)),
        9,
        "a wider stated width"
    );
    assert_eq!(
        column_of(&panel(&known).label_width(5)),
        5,
        "a stated width"
    );
    assert_eq!(
        column_of(&panel(&unknown).label_width(5)),
        5,
        "a stated width"
    );
}

/// The window moves by one second in each of 20 steps, and the data rises.
/// The top of the axis goes from `8Gi` to `16Gi`, and the column keeps its
/// width at each step. The plot therefore never moves to the side.
#[test]
fn the_label_column_keeps_its_width_while_the_top_goes_from_8gi_to_16gi_in_20_steps() {
    let theme = Theme::default();
    let mut columns = Vec::new();
    let mut tops = Vec::new();
    for step in 0..20_i64 {
        let from = step * 1000;
        let to = from + 10_000;
        let stamps: Vec<i64> = (0..=10).map(|i| from + i * 1000).collect();
        let values = stamps
            .iter()
            .map(|t| Some(5.0 * GI + 0.2 * GI * (*t as f64) / 1000.0))
            .collect();
        let mut field = Field::f64("v", values);
        field.config.unit = Some("bytes".into());
        let f = vec![Frame::new(vec![Field::time("time", stamps), field])];
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(short())
            .window(TimeWindow { from, to, now: to });
        let buf = draw(&panel, 60, 12);
        columns.push(corner(&buf));
        tops.push(value_labels(&buf)[0].clone());
    }
    assert_eq!(tops.first().map(String::as_str), Some("8Gi"), "{tops:?}");
    assert_eq!(tops.last().map(String::as_str), Some("16Gi"), "{tops:?}");
    assert!(
        columns.iter().all(|x| *x == 1 + 7),
        "The column must keep the 7 cells of `999.9Gi`. {columns:?}"
    );
}

/// The top of a chart that follows a percentile is not known before the data
/// arrives. The column takes the width of the format, and it does not move
/// when the percentile moves the top.
#[test]
fn a_top_that_follows_a_percentile_keeps_the_width_of_the_format() {
    let theme = Theme::default();
    let mut columns = Vec::new();
    let mut tops = Vec::new();
    for peak in [0.3, 3.0, 30.0] {
        let mut values = vec![peak * GI; 40];
        values[20] = 60.0 * GI;
        let f = frame("bytes", &values, Some(0.0), Some(64.0 * GI));
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(short())
            .max_percentile(Some(90.0));
        let buf = draw(&panel, 60, 12);
        columns.push(corner(&buf));
        tops.push(value_labels(&buf)[0].clone());
    }
    assert_eq!(
        tops,
        ["512Mi", "4Gi", "32Gi"],
        "The percentile moves the top."
    );
    assert!(columns.iter().all(|x| *x == 1 + 7), "{columns:?}");
}

/// A label of a chart with no known range can still be wider than the format
/// plans, as `2000%` is. It takes the symbol of a number that a panel cannot
/// show, and the column keeps the width of the format.
#[test]
fn a_label_that_is_wider_than_the_format_shows_the_symbol_in_place_of_its_number() {
    let theme = Theme::default();
    let f = frame("percent", &rise_to(1500.0), None, None);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    let buf = draw(&panel, 60, 12);
    assert_eq!(corner(&buf), 1 + 4, "{}", text(&buf));
    let labels = value_labels(&buf);
    assert_eq!(labels[0], MISSING, "{labels:?}");
    assert_eq!(labels.last().map(String::as_str), Some("0%"), "{labels:?}");
}

/// A diverging chart knows the end of each side when the series of that side
/// declare a largest value. The texts are the two ends and the zero line.
#[test]
fn a_diverging_chart_with_a_declared_end_on_each_side_takes_the_width_of_its_texts() {
    let theme = Theme::default();
    let stamps: Vec<i64> = (0..30).map(|i| i * 1000).collect();
    let mut up = Field::f64("up", rise_to(63.0).into_iter().map(Some).collect());
    up.config.max = Some(100.0);
    let mut down = Field::f64("down", rise_to(12.0).into_iter().map(Some).collect());
    down.config.below = Some(true);
    down.config.max = Some(20.0);
    let f = vec![Frame::new(vec![Field::time("time", stamps), up, down])];
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).diverging(true);
    // The texts are `100`, `0`, and `20`. A number with no unit needs the
    // 6 cells of `999.9K` when no end is known.
    assert_eq!(column_of(&panel), 3);
}

/// Returns a panel of a share over a window that stands still, with the labels
/// of a clock and the time labels at `place`. A clock label holds 8 cells.
fn held(frames: &[Frame], theme: &Theme, place: TimeLabelPlace) -> u16 {
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .window(TimeWindow {
            from: 0,
            to: 29_000,
            now: 29_000,
        })
        .time_labels(TimeLabels::Clock)
        .time_label_place(place);
    let buf = draw(&panel, 60, 12);
    let drawn = corner(&buf) - 1;
    assert_eq!(
        panel.measure_label_width_in(Rect::new(0, 0, 60, 12)),
        drawn,
        "{place:?}\n{}",
        text(&buf)
    );
    assert_eq!(panel.measure_label_width(), drawn, "{place:?}");
    drawn
}

/// A chart that writes its time labels in the line counts no time label in
/// its label column. Its first clock label stands to the right of the corner.
#[test]
fn a_held_window_with_the_time_labels_in_the_line_counts_no_time_label_in_the_column() {
    let theme = Theme::default();
    let f = frame("percent", &rise_to(40.0), Some(0.0), Some(100.0));
    assert_eq!(held(&f, &theme, TimeLabelPlace::Below), 7, "below the line");
    assert_eq!(
        held(&f, &theme, TimeLabelPlace::InTheLine),
        4,
        "in the line"
    );
}

/// The value `none` of `time_labels` draws no time label, so the column
/// counts none.
#[test]
fn a_chart_with_no_time_labels_counts_no_time_label_in_the_column() {
    let theme = Theme::default();
    let f = frame("percent", &rise_to(40.0), Some(0.0), Some(100.0));
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(TimeWindow {
            from: 0,
            to: 29_000,
            now: 29_000,
        })
        .time_labels(TimeLabels::Clock)
        .time_label_place(TimeLabelPlace::Hidden);
    assert_eq!(panel.measure_label_width(), 4);
    let buf = draw(&panel, 60, 12);
    let rows = text(&buf);
    assert!(
        rows.lines().any(|row| row.starts_with("│100%│")),
        "The widest label starts in the first cell inside the border.\n{rows}"
    );
}
