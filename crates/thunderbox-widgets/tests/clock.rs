//! The tests of the rule that a panel writes each time of day on one clock.
//!
//! A chart with clock labels, a table panel, and a top panel each take a clock.
//! The default is the clock of Coordinated Universal Time (UTC). A local clock
//! takes the offset of a zone, and each moment takes the offset of its own
//! date. No test here reads the zone of the machine that runs it. ADR 0137 in
//! `docs/contributor/adr` records the rule.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::widgets::Widget;
use thunderbox_core::{ChartAxis, Field, Frame, TimeLabelPlace, TimeWindow, Timestamp};
use thunderbox_widgets::{
    ClockZone, FixedZone, PanelData, TablePanel, Theme, TimeLabels, TimeSeriesPanel, TopPanel, Zone,
};

/// A count of milliseconds in one hour.
const HOUR: i64 = 3_600_000;

/// The moment 14:00:00 UTC on 1970-01-02, in milliseconds.
const TWO_PM: i64 = 86_400_000 + 14 * HOUR;

/// A zone that is 11 hours ahead of UTC.
const AHEAD: FixedZone = FixedZone::new(39_600);

/// A zone that is 3 hours and 30 minutes behind UTC.
const BEHIND: FixedZone = FixedZone::new(-12_600);

/// A zone that holds the offset 0.
const ZERO: FixedZone = FixedZone::new(0);

/// A zone that holds one offset before a moment, and another offset at that
/// moment and after it.
#[derive(Debug)]
struct Change {
    /// The moment of the change.
    at: Timestamp,
    /// The offset before the change, in seconds.
    before: i32,
    /// The offset at the change and after it, in seconds.
    after: i32,
}

impl Zone for Change {
    fn offset_seconds(&self, at: Timestamp) -> i32 {
        if at < self.at {
            self.before
        } else {
            self.after
        }
    }
}

/// Returns one frame that holds three points, `step` milliseconds apart.
fn frames_at(start: i64, step: i64) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..3).map(|i| start + i * step).collect();
    vec![Frame::named(
        "s",
        vec![
            Field::time("time", stamps),
            Field::f64("v", vec![Some(1.0), Some(2.0), Some(3.0)]),
        ],
    )]
}

/// Draws a widget into a buffer of 60 cells by 10 rows, and returns the rows.
fn rows(widget: impl Widget) -> Vec<String> {
    let area = Rect::new(0, 0, 60, 10);
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect()
}

/// Returns a held window of `width` milliseconds that starts at `from`.
fn window(from: i64, width: i64) -> TimeWindow {
    TimeWindow {
        from,
        to: from + width,
        now: from + width + 2 * HOUR,
    }
}

/// Returns the row of the labels of the axis of time of a chart of two minutes
/// on a clock.
fn axis_row(clock: ClockZone<'_>, axis: ChartAxis) -> String {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(window(TWO_PM, 120_000))
        .axis(axis)
        .time_labels(TimeLabels::Clock)
        .clock(clock);
    rows(panel)[8].clone()
}

#[test]
fn a_chart_with_no_clock_writes_the_labels_of_utc() {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let stated = axis_row(ClockZone::Utc, ChartAxis::Full);
    let default = rows(
        TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .window(window(TWO_PM, 120_000))
            .time_labels(TimeLabels::Clock),
    )[8]
    .clone();
    assert_eq!(
        default, stated,
        "The default clock must be the clock of UTC."
    );
    for label in ["14:00:00", "14:01:00", "14:02:00"] {
        assert!(
            stated.contains(label),
            "The axis must hold {label}. {stated:?}"
        );
    }
}

#[test]
fn a_chart_on_a_local_clock_writes_each_label_in_local_time() {
    for (zone, labels) in [
        (AHEAD, ["01:00:00", "01:01:00", "01:02:00"]),
        (BEHIND, ["10:30:00", "10:31:00", "10:32:00"]),
        (ZERO, ["14:00:00", "14:01:00", "14:02:00"]),
    ] {
        for axis in [ChartAxis::Full, ChartAxis::InsideWithTime] {
            let row = axis_row(ClockZone::Local(&zone), axis);
            for label in labels {
                assert!(
                    row.contains(label),
                    "The axis {axis:?} of the zone {zone:?} must hold {label}. {row:?}"
                );
            }
        }
    }
}

#[test]
fn a_chart_on_a_local_clock_writes_the_local_date_for_a_window_of_two_days() {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 86_400_000);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(window(TWO_PM, 172_800_000))
        .time_labels(TimeLabels::Clock)
        .clock(ClockZone::Local(&AHEAD));
    let row = rows(panel)[8].clone();
    // 14:00 UTC on 2 January is 01:00 on 3 January, 11 hours ahead.
    for label in ["01-03 01:00", "01-04 01:00", "01-05 01:00"] {
        assert!(row.contains(label), "The axis must hold {label}. {row:?}");
    }
}

/// The zone moves its clock back by one hour at the middle of the window. The
/// first label lies before the change, and the last label lies after it.
#[test]
fn one_chart_gives_each_label_the_offset_of_its_own_moment() {
    let change = Change {
        at: TWO_PM + HOUR,
        before: 39_600,
        after: 36_000,
    };
    let theme = Theme::default();
    let f = frames_at(TWO_PM, HOUR);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(window(TWO_PM, 2 * HOUR))
        .time_labels(TimeLabels::Clock)
        .clock(ClockZone::Local(&change));
    let row = rows(panel)[8].clone();
    // The row also holds the border of the panel, so the test keeps the
    // digits and the colons alone.
    let labels: Vec<&str> = row
        .split(|c: char| !(c.is_ascii_digit() || c == ':'))
        .filter(|label| !label.is_empty())
        .collect();
    assert_eq!(
        labels,
        ["01:00:00", "01:00:00", "02:00:00"],
        "The first label holds the offset +11:00. The other two hold +10:00. {row:?}"
    );
}

#[test]
fn the_labels_from_now_do_not_read_the_clock() {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let live = TimeWindow {
        from: TWO_PM,
        to: TWO_PM + 120_000,
        now: TWO_PM + 120_000,
    };
    let draw = |clock: ClockZone<'_>| {
        rows(
            TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
                .window(live)
                .clock(clock),
        )
    };
    assert_eq!(
        draw(ClockZone::Utc),
        draw(ClockZone::Local(&AHEAD)),
        "A chart with labels from now holds no time of day."
    );
}

#[test]
fn a_stack_of_charts_measures_the_labels_of_the_local_clock() {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(window(TWO_PM, 120_000))
        .time_labels(TimeLabels::Clock);
    assert_eq!(
        TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .window(window(TWO_PM, 120_000))
            .time_labels(TimeLabels::Clock)
            .clock(ClockZone::Local(&AHEAD))
            .measure_label_width(),
        panel.measure_label_width(),
        "A label of a local clock holds the same count of cells."
    );
}

/// Returns the rows of a table panel that holds the three points on a clock.
fn table_rows(clock: Option<ClockZone<'_>>) -> Vec<String> {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let panel = TablePanel::new("t", PanelData::Frames(&f), &theme);
    match clock {
        Some(clock) => rows(panel.clock(clock)),
        None => rows(panel),
    }
}

#[test]
fn a_table_with_no_clock_writes_the_times_of_utc() {
    let default = table_rows(None);
    assert_eq!(
        default,
        table_rows(Some(ClockZone::Utc)),
        "The default clock must be the clock of UTC."
    );
    let text = default.join("\n");
    for time in ["14:00:00", "14:01:00", "14:02:00"] {
        assert!(text.contains(time), "The table must hold {time}. {text}");
    }
}

#[test]
fn a_table_on_a_local_clock_writes_each_time_in_local_time() {
    for (zone, times) in [
        (AHEAD, ["01:00:00", "01:01:00", "01:02:00"]),
        (BEHIND, ["10:30:00", "10:31:00", "10:32:00"]),
        (ZERO, ["14:00:00", "14:01:00", "14:02:00"]),
    ] {
        let text = table_rows(Some(ClockZone::Local(&zone))).join("\n");
        for time in times {
            assert!(
                text.contains(time),
                "The table of the zone {zone:?} must hold {time}. {text}"
            );
        }
    }
}

#[test]
fn a_table_gives_each_row_the_offset_of_its_own_moment() {
    let change = Change {
        at: TWO_PM + 60_000,
        before: 39_600,
        after: 36_000,
    };
    let text = table_rows(Some(ClockZone::Local(&change))).join("\n");
    for time in ["01:00:00", "00:01:00", "00:02:00"] {
        assert!(text.contains(time), "The table must hold {time}. {text}");
    }
}

/// Returns the rows of a top panel that holds the three points on a clock.
fn top_rows(clock: Option<ClockZone<'_>>) -> Vec<String> {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let panel = TopPanel::new("t", PanelData::Frames(&f), &theme);
    match clock {
        Some(clock) => rows(panel.clock(clock)),
        None => rows(panel),
    }
}

#[test]
fn a_top_panel_writes_a_time_column_on_its_clock() {
    let default = top_rows(None);
    assert_eq!(
        default,
        top_rows(Some(ClockZone::Utc)),
        "The default clock must be the clock of UTC."
    );
    let utc = default.join("\n");
    assert!(utc.contains("14:02:00"), "{utc}");
    let ahead = top_rows(Some(ClockZone::Local(&AHEAD))).join("\n");
    assert!(
        ahead.contains("01:02:00") && !ahead.contains("14:02:00"),
        "The top panel must write the local time. {ahead}"
    );
    let behind = top_rows(Some(ClockZone::Local(&BEHIND))).join("\n");
    assert!(behind.contains("10:32:00"), "{behind}");
}

/// Compiles only for a type that a program can send to another thread, and
/// share between threads.
fn send_and_sync<T: Send + Sync>() {}

/// A panel that holds a clock keeps the traits `Send` and `Sync`, as each
/// panel held them before it took a clock. A program that draws on another
/// thread therefore keeps each call that it holds.
#[test]
fn a_panel_that_holds_a_clock_stays_send_and_sync() {
    send_and_sync::<ClockZone<'static>>();
    send_and_sync::<TimeSeriesPanel<'static>>();
    send_and_sync::<TablePanel<'static>>();
    send_and_sync::<TopPanel<'static>>();
}

/// Returns the rows of a chart of two minutes on a clock, with the time labels
/// at a place.
fn chart_rows(clock: ClockZone<'_>, axis: ChartAxis, place: TimeLabelPlace) -> Vec<String> {
    let theme = Theme::default();
    let f = frames_at(TWO_PM, 60_000);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .window(window(TWO_PM, 120_000))
        .axis(axis)
        .time_label_place(place)
        .time_labels(TimeLabels::Clock)
        .clock(clock);
    rows(panel)
}

/// A chart writes its time labels in the line of the axis of time on the
/// clock of the panel. The labels of a local clock take the places of the
/// labels of UTC, because each label of both clocks holds 8 cells. ADR 0142 in
/// `docs/contributor/adr` records the place of the labels.
#[test]
fn a_chart_on_a_local_clock_writes_its_time_labels_in_the_line_in_local_time() {
    for axis in [ChartAxis::Full, ChartAxis::InsideWithTime] {
        let utc = chart_rows(ClockZone::Utc, axis, TimeLabelPlace::InTheLine);
        for (zone, labels) in [
            (AHEAD, ["01:00:00", "01:01:00", "01:02:00"]),
            (BEHIND, ["10:30:00", "10:31:00", "10:32:00"]),
            (ZERO, ["14:00:00", "14:01:00", "14:02:00"]),
        ] {
            let local = chart_rows(ClockZone::Local(&zone), axis, TimeLabelPlace::InTheLine);
            let line = &local[8];
            assert!(
                line.contains("─ "),
                "The row 8 of the axis {axis:?} must be the line of the axis of time. {line:?}"
            );
            for label in labels {
                assert!(
                    line.contains(label),
                    "The line of the axis {axis:?} of the zone {zone:?} must hold {label}. {line:?}"
                );
            }
            let mut back = line.clone();
            for (local_label, utc_label) in labels.iter().zip(["14:00:00", "14:01:00", "14:02:00"])
            {
                back = back.replace(local_label, utc_label);
            }
            assert_eq!(
                back, utc[8],
                "Each local label of the axis {axis:?} must stand at the place of its label of UTC."
            );
            let below = chart_rows(ClockZone::Local(&zone), axis, TimeLabelPlace::Below);
            assert!(
                labels.iter().all(|label| below[8].contains(label)),
                "The labels below the line must be the same labels. {:?}",
                below[8]
            );
        }
        let ahead = chart_rows(ClockZone::Local(&AHEAD), axis, TimeLabelPlace::InTheLine);
        assert!(
            !ahead.iter().any(|row| row.contains("14:0")),
            "A chart of the zone +11:00 must hold no label of UTC. {ahead:?}"
        );
    }
}
