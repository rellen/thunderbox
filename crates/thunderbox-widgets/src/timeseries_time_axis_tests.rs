//! Tests of the split between the value axis and the time axis.
//!
//! ADR 0164 in `docs/contributor/adr` records the rules. The field `axis`
//! sets the value axis alone, and the field `time_labels` sets the time axis
//! alone. Every pair of the two fields draws the time axis that its
//! `time_labels` states.

use super::*;
use thunderbox_core::{ChartAxis, Field, Frame, TimeLabelPlace};

/// Returns the frames of one series of the unit `percent` with a point in each
/// second from 0 to 120 seconds. Each point holds the value 100.
fn two_minutes_at_100() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=120_i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", vec![Some(100.0); stamps.len()]);
    field.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns a panel of the flat series with the limits 0 and 100.
fn panel<'a>(frames: &'a [Frame], theme: &'a Theme, axis: ChartAxis) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .options(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        })
        .show_legend(false)
        .axis(axis)
}

/// Draws a panel into a buffer of 30 by 8 cells.
fn draw(panel: &TimeSeriesPanel<'_>) -> Buffer {
    let area = Rect::new(0, 0, 30, 8);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the text of each row inside the border.
fn inner_rows(buf: &Buffer) -> Vec<String> {
    (1..buf.area.height - 1)
        .map(|y| {
            (1..buf.area.width - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect()
        })
        .collect()
}

/// The rows that the axis `inside` draws with the labels below the line.
fn inside_below() -> Vec<String> {
    vec![
        format!("100% {}", "⣿".repeat(23)),
        "⣿".repeat(28),
        "⣿".repeat(28),
        format!("0% {}", "⣿".repeat(25)),
        "─".repeat(28),
        "-2m         -1m          now".to_string(),
    ]
}

/// The rows that the axis `inside` draws with the labels in the line.
fn inside_in_the_line() -> Vec<String> {
    vec![
        format!("100% {}", "⣿".repeat(23)),
        "⣿".repeat(28),
        "⣿".repeat(28),
        "⣿".repeat(28),
        format!("0% {}", "⣿".repeat(25)),
        "-2m ─────── -1m ──────── now".to_string(),
    ]
}

/// The rows that the axis `inside` draws with no time axis.
fn inside_with_no_time_axis() -> Vec<String> {
    vec![
        format!("100% {}", "⣿".repeat(23)),
        "⣿".repeat(28),
        "⣿".repeat(28),
        "⣿".repeat(28),
        "⣿".repeat(28),
        format!("0% {}", "⣿".repeat(25)),
    ]
}

/// The rows that the axis `full` draws with the labels below the line.
fn full_below() -> Vec<String> {
    let plot = "⣿".repeat(23);
    vec![
        format!("100%│{plot}"),
        format!("    │{plot}"),
        format!(" 50%│{plot}"),
        format!("  0%│{plot}"),
        format!("    └{}", "─".repeat(23)),
        "  -2m         -1m        now".to_string(),
    ]
}

/// The rows that the axis `full` draws with the labels in the line.
fn full_in_the_line() -> Vec<String> {
    let plot = "⣿".repeat(23);
    vec![
        format!("100%│{plot}"),
        format!("    │{plot}"),
        format!(" 50%│{plot}"),
        format!("    │{plot}"),
        format!("  0%│{plot}"),
        "    └ -2m ──── -1m ───── now".to_string(),
    ]
}

#[test]
fn the_axis_inside_draws_the_exact_rows_of_each_text_of_time_labels() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    for (place, want) in [
        (TimeLabelPlace::Below, inside_below()),
        (TimeLabelPlace::InTheLine, inside_in_the_line()),
        (TimeLabelPlace::Hidden, inside_with_no_time_axis()),
    ] {
        let p = panel(&f, &theme, ChartAxis::Inside).time_label_place(place);
        assert_eq!(inner_rows(&draw(&p)), want, "{place:?}");
    }
}

#[test]
fn the_axis_full_draws_the_exact_rows_of_the_texts_below_and_in_the_line() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    for (place, want) in [
        (TimeLabelPlace::Below, full_below()),
        (TimeLabelPlace::InTheLine, full_in_the_line()),
    ] {
        let p = panel(&f, &theme, ChartAxis::Full).time_label_place(place);
        assert_eq!(inner_rows(&draw(&p)), want, "{place:?}");
    }
}

#[test]
fn the_axis_full_with_no_time_axis_draws_a_value_axis_and_no_time_axis() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    let p = panel(&f, &theme, ChartAxis::Full).time_label_place(TimeLabelPlace::Hidden);
    let rows = inner_rows(&draw(&p));
    assert_eq!(rows.len(), 6, "{rows:?}");
    for row in &rows {
        assert_eq!(
            row.chars().nth(4),
            Some('│'),
            "The value axis stays. {row:?}"
        );
        assert!(
            row.ends_with(&"⣿".repeat(23)),
            "The plot keeps its columns and fills its row. {row:?}"
        );
        assert!(
            !row.contains(['─', '└']) && !row.contains("now"),
            "No row holds a part of the time axis. {row:?}"
        );
    }
    assert!(rows[0].starts_with("100%"), "{rows:?}");
    assert!(rows[5].starts_with("  0%"), "{rows:?}");
}

#[test]
fn a_chart_that_states_the_axis_inside_and_no_place_draws_the_time_axis_below() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    for axis in [ChartAxis::Inside, ChartAxis::InsideRight] {
        let stated = panel(&f, &theme, axis);
        let below = panel(&f, &theme, axis).time_label_place(TimeLabelPlace::Below);
        assert_eq!(draw(&stated), draw(&below), "{axis:?}");
    }
    let stated = inner_rows(&draw(&panel(&f, &theme, ChartAxis::Inside)));
    assert_eq!(stated, inside_below());
}

#[test]
fn the_axis_inside_right_draws_the_time_axis_that_time_labels_states() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    let none = inner_rows(&draw(
        &panel(&f, &theme, ChartAxis::InsideRight).time_label_place(TimeLabelPlace::Hidden),
    ));
    assert_eq!(none.len(), 6);
    assert!(
        none.iter()
            .all(|row| !row.contains('─') && !row.contains("now")),
        "{none:?}"
    );
    for (place, line) in [(TimeLabelPlace::Below, 4), (TimeLabelPlace::InTheLine, 5)] {
        let rows = inner_rows(&draw(
            &panel(&f, &theme, ChartAxis::InsideRight).time_label_place(place),
        ));
        assert!(rows[line].contains('─'), "{place:?} {rows:?}");
        assert!(rows[5].contains("now"), "{place:?} {rows:?}");
    }
}

#[test]
fn a_chart_with_no_time_axis_gives_the_rows_of_that_axis_to_the_plot() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    let plot_rows = |place| {
        inner_rows(&draw(
            &panel(&f, &theme, ChartAxis::Inside).time_label_place(place),
        ))
        .iter()
        .filter(|row| row.contains('⣿'))
        .count()
    };
    assert_eq!(plot_rows(TimeLabelPlace::Hidden), 6);
    assert_eq!(plot_rows(TimeLabelPlace::InTheLine), 5);
    assert_eq!(plot_rows(TimeLabelPlace::Below), 4);
}

#[test]
fn the_axis_full_counts_the_first_time_label_in_the_label_column_below_the_line_alone() {
    // A held window writes clock labels, such as `14:00:00`. The first label is
    // wider than the value labels. ratatui counts that label in the width of
    // the label column below the line, so the line of the value axis stands
    // after 7 cells. A chart with the labels in the line, or with no time
    // label, counts no time label (ADR 0161 in docs/contributor/adr). The
    // panel states the ends 0 and 9, so each value label holds 1 cell.
    let end = 50_400_000_i64;
    let stamps: Vec<i64> = (0..=120_i64).map(|i| end - 120_000 + i * 1000).collect();
    let values = vec![Some(5.0); stamps.len()];
    let f = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("v", values),
    ])];
    let theme = Theme::default();
    let axis_column = |place| {
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(9.0),
                ..PanelOptions::default()
            })
            .window(TimeWindow {
                from: end - 120_000,
                to: end,
                now: end + 600_000,
            })
            .time_labels(TimeLabels::Clock)
            .show_legend(false)
            .time_label_place(place);
        let buf = draw(&p);
        (0..30)
            .find(|&x| buf[(x, 1)].symbol() == "│" && x > 0)
            .expect("The chart must draw the line of the value axis.")
    };
    assert_eq!(axis_column(TimeLabelPlace::Below), 1 + 7);
    assert_eq!(axis_column(TimeLabelPlace::Hidden), 1 + 1);
    assert_eq!(axis_column(TimeLabelPlace::InTheLine), 1 + 1);
}
