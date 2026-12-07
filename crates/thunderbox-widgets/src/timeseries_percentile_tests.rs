//! Tests of the top of an axis of values that follows a percentile of the
//! data.
//!
//! ADR 0157 in `docs/contributor/adr` records the rules. A chart that states
//! [`TimeSeriesPanel::max_percentile`] takes the round number above that
//! percentile of its values as the top of its axis. A value above the top
//! draws at the top, and the top cell of its column takes the colour
//! [`Theme::clipped`].

use super::*;
use thunderbox_core::{Field, FieldConfig, Frame, Gradient};

/// The count of the samples of a series of the tests. The samples are 1000
/// milliseconds apart, and the window covers each of them.
const COUNT: usize = 40;

/// Returns the window that covers the samples of a series of the tests.
fn window() -> TimeWindow {
    TimeWindow {
        from: 0,
        to: (COUNT as i64 - 1) * 1000,
        now: (COUNT as i64 - 1) * 1000,
    }
}

/// Returns 40 values from 5 to 8, with the value `spike` at index `at`.
///
/// Each value from 5 to 8 holds 10 places, less the place of the spike. The
/// percentile 90 of the values is therefore 8, and the top of its axis is 10.
fn spiky(at: usize, spike: f64) -> Vec<Option<f64>> {
    (0..COUNT)
        .map(|k| Some(if k == at { spike } else { 5.0 + (k % 4) as f64 }))
        .collect()
}

/// Returns the column of one series with the name `name` and the values.
fn column(name: &str, values: Vec<Option<f64>>) -> Field {
    Field::f64(name, values)
}

/// Returns one frame of the columns, with a sample each second from 0.
fn frame_of(columns: Vec<Field>) -> Vec<Frame> {
    let count = columns.first().map_or(0, |c| c.values.len()) as i64;
    let stamps = (0..count).map(|k| k * 1000).collect();
    let mut fields = vec![Field::time("time", stamps)];
    fields.extend(columns);
    vec![Frame::new(fields)]
}

/// Returns the options of a chart of a share in percent.
fn percent() -> PanelOptions<'static> {
    PanelOptions {
        unit: Some("percent"),
        ..PanelOptions::default()
    }
}

/// Draws a panel into a plain buffer of 60 by 14 cells.
fn draw(panel: &TimeSeriesPanel<'_>) -> Buffer {
    draw_in(panel, 60, 14)
}

/// Draws a panel into a plain buffer of `w` by `h` cells.
fn draw_in(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the text of each row of a buffer, for a message of a test.
fn picture(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the columns and the rows of the plot of a chart of the form full.
/// The plot lies inside the two axes and the border.
fn plot_of(buf: &Buffer) -> (Range<u16>, Range<u16>) {
    let (x, y) = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .unwrap_or_else(|| panic!("The panel must draw the two axes.\n{}", picture(buf)));
    (x + 1..buf.area.width - 1, 1..y)
}

/// Returns the labels of the axis of values, from the top row down. A label
/// has no space at its sides.
fn value_labels(buf: &Buffer) -> Vec<String> {
    let (columns, rows) = plot_of(buf);
    rows.map(|y| {
        (1..columns.start - 1)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>()
            .trim()
            .to_string()
    })
    .filter(|label| !label.is_empty())
    .collect()
}

/// The colour of the mark of a column whose value passes the top.
fn clipped() -> Color {
    Theme::default().clipped
}

/// Returns each cell of the buffer that holds the colour of the mark.
fn marks(buf: &Buffer) -> Vec<(u16, u16)> {
    let colour = clipped();
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .filter(|&at| buf[at].fg == colour)
        .collect()
}

/// Draws the frames as a chart of a share in percent, with the window of the
/// tests and the percentile `percentile`.
fn one_series(frames: &[Frame], theme: &Theme, percentile: Option<f64>) -> Buffer {
    draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
            .options(percent())
            .window(window())
            .max_percentile(percentile),
    )
}

#[test]
fn a_chart_with_a_percentile_takes_the_round_number_above_it_as_the_top() {
    let theme = Theme::default();
    let frames = frame_of(vec![column("load", spiky(20, 100.0))]);
    let buf = one_series(&frames, &theme, Some(90.0));
    // The bottom keeps its rule: the round number below the smallest value,
    // 5, is 2.
    assert_eq!(
        value_labels(&buf),
        ["10%", "6%", "2%"],
        "The percentile 90 is 8, and the top is 10.\n{}",
        picture(&buf)
    );
    let buf = one_series(&frames, &theme, None);
    assert_eq!(
        value_labels(&buf),
        ["100%", "51%", "2%"],
        "A chart with no percentile reaches the spike.\n{}",
        picture(&buf)
    );
}

#[test]
fn a_value_above_the_top_draws_at_the_top_and_marks_the_top_cell_of_its_column() {
    let theme = Theme::default();
    for marker in [
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
        Marker::Line,
        Marker::HeavyLine,
    ] {
        for filled in [true, false] {
            let mut columns_of_marks = Vec::new();
            for at in [12, 26] {
                let frames = frame_of(vec![column("load", spiky(at, 100.0))]);
                let buf = draw(
                    &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                        .options(percent())
                        .window(window())
                        .marker(marker)
                        .filled(filled)
                        .max_percentile(Some(90.0)),
                );
                let (_, rows) = plot_of(&buf);
                let found = marks(&buf);
                assert_eq!(
                    found.len(),
                    1,
                    "{marker:?}, filled {filled}: one column holds the spike. {found:?}\n{}",
                    picture(&buf)
                );
                let (x, y) = found[0];
                assert_eq!(
                    y, rows.start,
                    "{marker:?}: the mark stands in the top row of the plot."
                );
                assert_ne!(
                    buf[(x, y)].symbol(),
                    " ",
                    "{marker:?}: the spike draws at the top, and the mark keeps its glyph."
                );
                columns_of_marks.push(x);
            }
            assert!(
                columns_of_marks[0] < columns_of_marks[1],
                "{marker:?}: the mark follows the column of the spike. {columns_of_marks:?}"
            );
        }
    }
}

#[test]
fn a_chart_with_no_value_above_the_top_draws_no_mark() {
    let theme = Theme::default();
    let calm: Vec<Option<f64>> = (0..COUNT).map(|k| Some(5.0 + (k % 4) as f64)).collect();
    let frames = frame_of(vec![column("load", calm)]);
    let buf = one_series(&frames, &theme, Some(90.0));
    assert_eq!(marks(&buf), Vec::new(), "{}", picture(&buf));
    let frames = frame_of(vec![column("load", spiky(20, 100.0))]);
    let buf = one_series(&frames, &theme, None);
    assert_eq!(
        marks(&buf),
        Vec::new(),
        "A chart with no percentile draws no mark.\n{}",
        picture(&buf)
    );
}

/// Returns the frames of the charts that each test of the percentile 100
/// draws: one series, two series, a diverging chart, and a stack.
fn charts_of_each_kind() -> Vec<(&'static str, Vec<Frame>, bool)> {
    let mut tx = column("tx", spiky(30, 50.0));
    tx.config.below = Some(true);
    vec![
        (
            "one series",
            frame_of(vec![column("a", spiky(20, 100.0))]),
            false,
        ),
        (
            "two series",
            frame_of(vec![
                column("a", spiky(20, 100.0)),
                column("b", spiky(5, 70.0)),
            ]),
            false,
        ),
        (
            "a diverging chart",
            frame_of(vec![column("rx", spiky(20, 100.0)), tx]),
            false,
        ),
        (
            "a stack",
            frame_of(vec![
                column("a", spiky(20, 100.0)),
                column("b", spiky(5, 70.0)),
            ]),
            true,
        ),
    ]
}

#[test]
fn the_percentile_100_draws_the_cells_of_a_chart_with_no_percentile() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    for (what, frames, stack) in charts_of_each_kind() {
        for marker in [Marker::Braille, Marker::HalfBlock, Marker::Line] {
            for axis in [ChartAxis::Full, ChartAxis::Inside] {
                let chart = |percentile: Option<f64>| {
                    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                        .window(window())
                        .marker(marker)
                        .axis(axis)
                        .stack_series(stack)
                        .max_percentile(percentile);
                    let panel = if what == "one series" {
                        panel.gradient(Some(&gradient))
                    } else {
                        panel
                    };
                    draw(&panel)
                };
                assert_eq!(
                    chart(Some(100.0)),
                    chart(None),
                    "{what}, {marker:?}, {axis:?}"
                );
            }
        }
    }
}

#[test]
fn each_side_of_a_diverging_chart_takes_the_percentile_of_its_own_values() {
    let theme = Theme::default();
    let lower: Vec<Option<f64>> = (0..COUNT)
        .map(|k| {
            Some(if k == 27 {
                5000.0
            } else {
                30.0 + 10.0 * (k % 4) as f64
            })
        })
        .collect();
    let mut tx = column("tx", lower);
    tx.config.below = Some(true);
    let frames = frame_of(vec![column("rx", spiky(13, 1000.0)), tx]);
    // A line marker draws the chart through another branch of
    // render_diverging, and that branch marks a clipped value too.
    for marker in [Marker::Braille, Marker::Line, Marker::HeavyLine] {
        let buf = draw(
            &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
                .window(window())
                .marker(marker)
                .max_percentile(Some(90.0)),
        );
        // The upper side holds 5 to 8, so its end is 10. The lower side holds
        // 30 to 60, so its end is 100.
        assert_eq!(
            value_labels(&buf),
            ["10", "0", "100"],
            "{marker:?}: each side takes its own percentile.\n{}",
            picture(&buf)
        );
        let (_, rows) = plot_of(&buf);
        let found = marks(&buf);
        assert_eq!(
            found.len(),
            2,
            "{marker:?}: each side holds one spike. {found:?}\n{}",
            picture(&buf)
        );
        let ys: Vec<u16> = found.iter().map(|(_, y)| *y).collect();
        assert!(
            ys.contains(&rows.start) && ys.contains(&(rows.end - 1)),
            "{marker:?}: the spike of the upper side marks the top row, and the spike of the \
             lower side marks the last row. {found:?}\n{}",
            picture(&buf)
        );
    }
}

#[test]
fn a_stacked_chart_takes_the_percentile_of_the_sums_of_the_stack() {
    let theme = Theme::default();
    // The chart holds three series, and each value is 20. The sum is 60 at
    // each moment but one, where the third series holds a spike. The
    // percentile 50 of the sums is 60, so the top is 100. The values of the
    // three series alone give 20, and the edges of all three bands give 40.
    let flat = |spike: Option<usize>| -> Vec<Option<f64>> {
        (0..COUNT)
            .map(|k| Some(if Some(k) == spike { 1000.0 } else { 20.0 }))
            .collect()
    };
    let frames = frame_of(vec![
        column("a", flat(None)),
        column("b", flat(None)),
        column("c", flat(Some(20))),
    ]);
    let buf = draw(
        &TimeSeriesPanel::new("stack", PanelData::Frames(&frames), &theme)
            .window(window())
            .stack_series(true)
            .max_percentile(Some(50.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("100"),
        "{}",
        picture(&buf)
    );
    assert_eq!(
        marks(&buf).len(),
        1,
        "The sum with the spike passes the top.\n{}",
        picture(&buf)
    );
}

#[test]
fn a_hole_is_no_value_of_the_percentile() {
    let theme = Theme::default();
    // Twelve rows hold 3 holes and 9 values, so the percentile 90 has no
    // effect. A hole that counted as a value would give 12 values.
    let mut values: Vec<Option<f64>> = (0..12).map(|k| Some(5.0 + (k % 4) as f64)).collect();
    for hole in [2, 5, 9] {
        values[hole] = None;
    }
    values[7] = Some(100.0);
    let frames = frame_of(vec![column("load", values)]);
    let buf = draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(percent())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("100%"),
        "{}",
        picture(&buf)
    );
}

#[test]
fn a_series_with_holes_takes_the_percentile_of_its_values() {
    let theme = Theme::default();
    let mut values = spiky(20, 100.0);
    for hole in [3, 4, 30] {
        values[hole] = None;
    }
    let frames = frame_of(vec![column("load", values)]);
    let buf = one_series(&frames, &theme, Some(90.0));
    assert_eq!(value_labels(&buf), ["10%", "6%", "2%"], "{}", picture(&buf));
    assert_eq!(marks(&buf).len(), 1, "{}", picture(&buf));
}

#[test]
fn too_few_values_leave_the_axis_of_a_chart_with_no_field() {
    let theme = Theme::default();
    let few = |count: usize| -> Vec<Frame> {
        let values = (0..count)
            .map(|k| Some(if k == 4 { 100.0 } else { 5.0 + (k % 4) as f64 }))
            .collect();
        frame_of(vec![column("load", values)])
    };
    let top = |frames: &[Frame]| {
        let buf = draw(
            &TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme)
                .options(percent())
                .max_percentile(Some(90.0)),
        );
        value_labels(&buf).first().cloned()
    };
    assert_eq!(
        top(&few(9)).as_deref(),
        Some("100%"),
        "9 values are too few."
    );
    // Rank 8.1 of 10 values lies one tenth of the way from 8 to the spike of
    // 100, at 17.2.
    assert_eq!(
        top(&few(10)).as_deref(),
        Some("20%"),
        "10 values are enough."
    );
}

#[test]
fn the_field_max_wins_over_the_percentile() {
    let theme = Theme::default();
    let frames = frame_of(vec![column("load", spiky(20, 100.0))]);
    let buf = draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(PanelOptions {
                max: Some(50.0),
                ..percent()
            })
            .window(window())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf),
        ["50%", "26%", "2%"],
        "{}",
        picture(&buf)
    );
    assert_eq!(
        marks(&buf),
        Vec::new(),
        "A chart with a max draws as it did before.\n{}",
        picture(&buf)
    );
}

#[test]
fn the_percentile_wins_over_the_largest_value_that_a_column_declares() {
    let theme = Theme::default();
    let mut load = column("load", spiky(20, 90.0));
    load.config = FieldConfig {
        unit: Some("percent".into()),
        min: Some(0.0),
        max: Some(100.0),
        ..FieldConfig::default()
    };
    let frames = frame_of(vec![load]);
    let chart = |percentile: Option<f64>| {
        draw(
            &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                .window(window())
                .max_percentile(percentile),
        )
    };
    assert_eq!(value_labels(&chart(None)), ["100%", "50%", "0%"]);
    let buf = chart(Some(90.0));
    assert_eq!(value_labels(&buf), ["10%", "5%", "0%"], "{}", picture(&buf));
}

#[test]
fn the_percentile_reads_the_values_inside_the_window() {
    let theme = Theme::default();
    // Twenty samples of 1000 lie before the window, and forty samples of 5 to
    // 8 lie inside it. The values of all sixty samples give a percentile of
    // 1000.
    let stamps: Vec<i64> = (-20..COUNT as i64).map(|k| k * 1000).collect();
    let mixed = |name: &str, inside: fn(i64) -> f64| {
        let values = (-20..COUNT as i64)
            .map(|k| Some(if k < 0 { 1000.0 } else { inside(k) }))
            .collect();
        Field::f64(name, values)
    };
    let usual = |k: i64| 5.0 + (k % 4) as f64;
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps.clone()),
        mixed("load", usual),
    ])];
    let buf = one_series(&frames, &theme, Some(90.0));
    assert_eq!(value_labels(&buf), ["10%", "5%", "0%"], "{}", picture(&buf));
    // A value outside the window lies outside the plot, so it takes no mark.
    assert_eq!(marks(&buf), Vec::new(), "{}", picture(&buf));
    // Each side of a diverging chart reads the values inside the window
    // (TimeSeriesPanel::ends_of). The values of all sixty samples give the
    // upper end 1K.
    let mut tx = Field::f64("tx", vec![Some(1.0); 60]);
    tx.config.below = Some(true);
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps.clone()),
        mixed("rx", usual),
        tx,
    ])];
    let buf = draw(
        &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("10"),
        "A side of a diverging chart reads the values inside the window.\n{}",
        picture(&buf)
    );
    // A stacked chart reads the sums inside the window. Each of two series
    // holds 20 inside the window, so each sum is 40, and the top is 50. The
    // sums of all sixty samples give the top 2K.
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        mixed("a", |_| 20.0),
        mixed("b", |_| 20.0),
    ])];
    let buf = draw(
        &TimeSeriesPanel::new("stack", PanelData::Frames(&frames), &theme)
            .window(window())
            .stack_series(true)
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("50"),
        "A stacked chart reads the sums inside the window.\n{}",
        picture(&buf)
    );
}

#[test]
fn the_percentile_reads_every_series_that_shares_the_axis() {
    let theme = Theme::default();
    // The first series holds 5 to 8 and a spike, and the second series holds
    // 50 to 80. The percentile 90 of the 80 values lies in the values of the
    // second series, so the top is 100. The first series alone gives the top
    // 10.
    let tens: Vec<Option<f64>> = (0..COUNT)
        .map(|k| Some(50.0 + 10.0 * (k % 4) as f64))
        .collect();
    let frames = frame_of(vec![
        column("a", spiky(13, 1000.0)),
        column("b", tens.clone()),
    ]);
    let buf = draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("100"),
        "The second series of the chart sets the percentile.\n{}",
        picture(&buf)
    );
    // The upper side of a diverging chart holds the same two series.
    let mut tx = column("tx", vec![Some(1.0); COUNT]);
    tx.config.below = Some(true);
    let frames = frame_of(vec![column("a", spiky(13, 1000.0)), column("b", tens), tx]);
    let buf = draw(
        &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("100"),
        "The second series of the upper side sets the percentile.\n{}",
        picture(&buf)
    );
}

#[test]
fn a_value_below_two_times_the_top_draws_at_the_top_with_the_mark() {
    let theme = Theme::default();
    // The value 15 lies above the top 10, and below two times the top.
    let frames = frame_of(vec![column("load", spiky(20, 15.0))]);
    let buf = one_series(&frames, &theme, Some(90.0));
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("10%"),
        "{}",
        picture(&buf)
    );
    let (_, rows) = plot_of(&buf);
    let found = marks(&buf);
    assert_eq!(
        found.len(),
        1,
        "One column holds the value 15. {found:?}\n{}",
        picture(&buf)
    );
    assert_eq!(
        found[0].1,
        rows.start,
        "The mark stands in the top row of the plot.\n{}",
        picture(&buf)
    );
}

#[test]
fn a_diverging_plot_of_one_row_marks_no_value_of_the_lower_side() {
    let theme = Theme::default();
    // A plot of one row holds the upper side alone (ADR 0111), so a value of
    // the lower side draws in no cell. A mark of such a value would colour a
    // cell of the upper side. A spike of the upper side keeps its mark.
    let mut tx = column("tx", spiky(20, 100.0));
    tx.config.below = Some(true);
    let mut faults = Vec::new();
    for (axis, height) in [
        (ChartAxis::Inside, 3),
        (ChartAxis::Full, 4),
        (ChartAxis::Full, 5),
    ] {
        for marker in [Marker::Braille, Marker::Line] {
            for (rx, spikes) in [(vec![Some(5.0); COUNT], 0), (spiky(10, 1000.0), 1)] {
                let frames = frame_of(vec![column("rx", rx), tx.clone()]);
                let buf = draw_in(
                    &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
                        .window(window())
                        .axis(axis)
                        .marker(marker)
                        .max_percentile(Some(90.0)),
                    40,
                    height,
                );
                let found = marks(&buf);
                if found.len() != spikes {
                    faults.push(format!(
                        "{axis:?}, {height} rows, {marker:?}: the chart must draw {spikes} marks, and it drew {found:?}.\n{}",
                        picture(&buf)
                    ));
                }
            }
        }
    }
    assert!(
        faults.is_empty(),
        "Only a spike of the upper side takes a mark.\n{}",
        faults.join("\n")
    );
}

#[test]
fn a_percentile_at_the_largest_value_keeps_the_largest_value_that_a_column_declares() {
    let theme = Theme::default();
    // Each value is 20, so the percentile is the largest value. The chart then
    // draws the axis of a chart with no field, which ends at the declared
    // 100. The ends of the data alone would give the top 50. Data of one value
    // takes the round number after the round number above that value.
    let flat = |name: &str, below: bool| {
        let mut field = column(name, vec![Some(20.0); COUNT]);
        field.config = FieldConfig {
            unit: Some("percent".into()),
            max: Some(100.0),
            below: below.then_some(true),
            ..FieldConfig::default()
        };
        field
    };
    let frames = frame_of(vec![flat("load", false)]);
    let buf = one_series(&frames, &theme, Some(90.0));
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("100%"),
        "{}",
        picture(&buf)
    );
    // Each side of a diverging chart keeps the declared 100 in the same way
    // (Ends::of). The end of the percentile alone would be 20.
    let frames = frame_of(vec![flat("rx", false), flat("tx", true)]);
    let chart = |percentile: Option<f64>| {
        draw(
            &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
                .window(window())
                .max_percentile(percentile),
        )
    };
    let buf = chart(Some(90.0));
    assert_eq!(
        value_labels(&buf),
        ["100%", "0%", "100%"],
        "Each side of a diverging chart keeps the declared 100.\n{}",
        picture(&buf)
    );
    assert_eq!(
        buf,
        chart(None),
        "A diverging chart draws as a chart with no field.\n{}",
        picture(&buf)
    );
}

#[test]
fn the_percentile_never_puts_the_top_above_the_top_of_a_chart_with_no_percentile() {
    let theme = Theme::default();
    // The values rise from 0 to 97.5, and each column declares the range 0 to
    // 100. The percentile 90 is 88. A count of bytes takes the powers of 2 as
    // its round numbers, so the round number above 88 is 128. A chart with no
    // percentile ends at the declared 100, so the top stays at 100.
    let ramp = |name: &str, below: bool| {
        let mut field = column(name, (0..COUNT).map(|k| Some(k as f64 * 2.5)).collect());
        field.config = FieldConfig {
            unit: Some("bytes/s".into()),
            max: Some(100.0),
            below: below.then_some(true),
            ..FieldConfig::default()
        };
        field
    };
    for (what, frames) in [
        ("one series", frame_of(vec![ramp("rx", false)])),
        (
            "a diverging chart",
            frame_of(vec![ramp("rx", false), ramp("tx", true)]),
        ),
    ] {
        // A chart whose top follows a percentile plans the width of the
        // format. A diverging chart that declares the end of each side plans
        // the width of its texts (ADR 0161 in docs/contributor/adr).
        // Both charts state the width of the format, so the test compares the
        // top and the plot alone.
        let chart = |percentile: Option<f64>| {
            draw(
                &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
                    .window(window())
                    .max_percentile(percentile)
                    .label_width(10),
            )
        };
        let buf = chart(Some(90.0));
        assert_eq!(
            buf,
            chart(None),
            "{what}: the top stays at the declared 100.\n{}",
            picture(&buf)
        );
    }
}

#[test]
fn the_gradient_runs_over_the_ends_of_the_axis_that_the_percentile_sets() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    // The values rise from 0 to 9.75, and index 10 holds a spike.
    let values = (0..COUNT)
        .map(|k| Some(if k == 10 { 1000.0 } else { k as f64 / 4.0 }))
        .collect();
    let frames = frame_of(vec![column("load", values)]);
    let chart = |percentile: Option<f64>| {
        draw(
            &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                .window(window())
                .gradient(Some(&gradient))
                .max_percentile(percentile),
        )
    };
    let buf = chart(Some(90.0));
    let (columns, rows) = plot_of(&buf);
    let last = columns.end - 1;
    // The newest value, 9.75, lies in the top row of an axis of 0 to 10. The
    // top row takes the last colour of the gradient.
    assert_eq!(buf[(last, rows.start)].fg, Color::Red, "{}", picture(&buf));
    // On an axis of 0 to 1000, the same value lies in the bottom row, which
    // takes the first colour.
    let buf = chart(None);
    let (columns, rows) = plot_of(&buf);
    let last = columns.end - 1;
    assert_eq!(buf[(last, rows.start)].symbol(), " ", "{}", picture(&buf));
    assert_eq!(
        buf[(last, rows.end - 1)].fg,
        Color::Green,
        "{}",
        picture(&buf)
    );
}

#[test]
fn a_label_inside_the_plot_names_the_top_and_keeps_its_cells_over_a_mark() {
    let theme = Theme::default();
    // The spike stands at the moment of 1 second, near the left edge of the
    // plot, below the label of the top.
    let frames = frame_of(vec![column("load", spiky(1, 100.0))]);
    let buf = draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(percent())
            .window(window())
            .axis(ChartAxis::Inside)
            .max_percentile(Some(90.0)),
    );
    let top: String = (1..4).map(|x| buf[(x, 1)].symbol()).collect();
    assert_eq!(top, "10%", "{}", picture(&buf));
    assert_eq!(
        marks(&buf),
        Vec::new(),
        "The label replaces the cell of the mark.\n{}",
        picture(&buf)
    );
    // A spike away from the label keeps its mark.
    let frames = frame_of(vec![column("load", spiky(20, 100.0))]);
    let buf = draw(
        &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(percent())
            .window(window())
            .axis(ChartAxis::Inside)
            .max_percentile(Some(90.0)),
    );
    assert_eq!(marks(&buf).len(), 1, "{}", picture(&buf));
}

#[test]
fn a_cell_of_the_legend_keeps_its_cells_over_a_mark() {
    let theme = Theme::default();
    let legend = |at: usize| {
        let frames = frame_of(vec![
            column("rx", spiky(at, 100.0)),
            column("tx", spiky(3, 6.0)),
        ]);
        // ratatui shows a legend that takes no more than a quarter of the
        // height of the chart, so the chart takes 20 rows.
        draw_in(
            &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                .options(percent())
                .window(window())
                .max_percentile(Some(90.0)),
            60,
            20,
        )
    };
    // The newest column lies below the legend at the top right.
    let buf = legend(COUNT - 1);
    assert!(
        picture(&buf).contains("rx"),
        "The chart shows its legend.\n{}",
        picture(&buf)
    );
    assert_eq!(
        marks(&buf),
        Vec::new(),
        "The legend keeps its cells.\n{}",
        picture(&buf)
    );
    let buf = legend(20);
    assert_eq!(marks(&buf).len(), 1, "{}", picture(&buf));
}

#[test]
fn a_value_below_0_counts_as_0_in_the_percentile_of_a_side() {
    let theme = Theme::default();
    // The upper side holds 36 values of -5, 3 values of 80, and a spike. Rank
    // 35.1 lies between the value at rank 35 and 80. A value of -5 counts as
    // 0, so the percentile is 8 and the end is 10. A value of -5 that kept its
    // sign would give 3.5 and the end 5.
    let rx = (0..COUNT)
        .map(|k| {
            Some(match k {
                0..36 => -5.0,
                36..39 => 80.0,
                _ => 1000.0,
            })
        })
        .collect();
    let mut tx = column("tx", vec![Some(1.0); COUNT]);
    tx.config.below = Some(true);
    let frames = frame_of(vec![column("rx", rx), tx]);
    let buf = draw(
        &TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0)),
    );
    assert_eq!(
        value_labels(&buf).first().map(String::as_str),
        Some("10"),
        "{}",
        picture(&buf)
    );
}

/// Returns `true` when a braille glyph holds a dot in its top row of dots.
fn dot_in_the_top_row(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
        .is_some_and(|c| (c as u32 - 0x2800) & (0x01 | 0x08) != 0)
}

#[test]
fn the_mark_stands_on_the_cell_that_holds_the_dot_of_the_spike() {
    let theme = Theme::default();
    for at in [7, 8, 20, 21, 33] {
        for filled in [true, false] {
            let frames = frame_of(vec![column("load", spiky(at, 100.0))]);
            let buf = draw(
                &TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                    .options(percent())
                    .window(window())
                    .filled(filled)
                    .max_percentile(Some(90.0)),
            );
            let (columns, rows) = plot_of(&buf);
            // Only the spike reaches the top row of dots. A line to a
            // neighbour starts below it.
            let tops: Vec<(u16, u16)> = columns
                .clone()
                .map(|x| (x, rows.start))
                .filter(|&cell| dot_in_the_top_row(buf[cell].symbol()))
                .collect();
            assert_eq!(
                marks(&buf),
                tops,
                "The spike stands at {at}, and filled is {filled}.\n{}",
                picture(&buf)
            );
        }
    }
}
