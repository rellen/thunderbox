//! Tests that a dashboard writes each time of day on the clock of its file.
//!
//! The field `clock` of a dashboard file selects the clock of Coordinated
//! Universal Time (UTC), or the local time of a zone. These tests follow the
//! way from the file to the screen through `DashboardView`. A test gives the
//! view a zone that it invents. One test reads the zone of the machine, and it
//! compares the screen against that zone. No test therefore depends on the zone
//! of the machine that runs it. ADR 0137 in `docs/contributor/adr` records the
//! rule.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Clock, Dashboard, Field, Frame, RelativeTime, TimeRange, Timestamp};
use thunderbox_dashboard::widgets::{ClockZone, FixedZone, Zone};
use thunderbox_dashboard::{DashboardView, LocalZone, PanelState, Snapshot};

/// The width of the area that each test draws into.
const WIDTH: u16 = 60;

/// The height of the area that each test draws into.
const HEIGHT: u16 = 30;

/// A count of milliseconds in one hour.
const HOUR: i64 = 3_600_000;

/// The moment 14:00:00 UTC on 1970-01-02, in milliseconds.
const TWO_PM: i64 = 86_400_000 + 14 * HOUR;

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

/// Returns a dashboard that holds a chart, a table panel, and a top panel.
/// The argument `line` is one more line of the top level of the file.
fn dashboard(line: &str) -> Dashboard {
    Dashboard::from_toml(&format!(
        r#"
title = "clock"
{line}

[[panel]]
title = "chart"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 24, h = 10 }}

[[panel]]
title = "table"
kind = "table"
grid = {{ x = 0, y = 10, w = 24, h = 10 }}

[[panel]]
title = "top"
kind = "top"
grid = {{ x = 0, y = 20, w = 24, h = 10 }}
"#
    ))
    .expect("The test dashboard must be correct.")
}

/// Returns frames that hold three points, `step` milliseconds apart.
fn frames(step: i64) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..3).map(|i| TWO_PM + i * step).collect();
    vec![Frame::named(
        "s",
        vec![
            Field::time("time", stamps),
            Field::f64("v", vec![Some(10.0), Some(50.0), Some(30.0)]),
        ],
    )]
}

/// Returns a range that holds a fixed moment at each end.
fn held(width: i64) -> TimeRange {
    TimeRange {
        from: RelativeTime::Absolute(TWO_PM),
        to: RelativeTime::Absolute(TWO_PM + width),
    }
}

/// Draws the dashboard with a view, for a held window of `width`
/// milliseconds. The function returns the three panels, in the order of the
/// file.
fn picture(view: &DashboardView, dashboard: &Dashboard, width: i64) -> [String; 3] {
    let mut snapshot = Snapshot::loading(3, held(width));
    for panel in &mut snapshot.panels {
        *panel = PanelState::Ready(Arc::new(frames(width / 2)));
    }
    snapshot.updated_at = Some(TWO_PM + width + HOUR);
    let area = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut buf = Buffer::empty(area);
    view.render(dashboard, &snapshot, area, &mut buf);
    let rows: Vec<String> = (0..HEIGHT)
        .map(|y| {
            (0..WIDTH)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect();
    [
        rows[0..10].join("\n"),
        rows[10..20].join("\n"),
        rows[20..30].join("\n"),
    ]
}

/// Returns a view that reads a zone 11 hours ahead of UTC.
fn ahead() -> DashboardView {
    DashboardView::new().with_zone(FixedZone::new(39_600))
}

/// Asserts that each panel of a picture holds one text and not another.
fn assert_each_panel(picture: &[String; 3], holds: &str, not: &str) {
    for (panel, name) in picture.iter().zip(["chart", "table", "top"]) {
        assert!(
            panel.contains(holds),
            "The {name} panel must hold {holds}. It drew this.\n{panel}"
        );
        assert!(
            !panel.contains(not),
            "The {name} panel must not hold {not}. It drew this.\n{panel}"
        );
    }
}

#[test]
fn a_dashboard_with_no_clock_draws_utc_and_ignores_the_zone_of_the_view() {
    let with_zone = picture(&ahead(), &dashboard(""), 120_000);
    assert_each_panel(&with_zone, "14:02:00", "01:02:00");
    assert_eq!(
        with_zone,
        picture(&DashboardView::new(), &dashboard(""), 120_000),
        "A zone must not change a dashboard that states no clock."
    );
}

#[test]
fn a_dashboard_that_states_utc_draws_the_screen_of_a_dashboard_with_no_clock() {
    let stated = dashboard("clock = \"utc\"");
    assert_eq!(stated.clock, Clock::Utc);
    assert_eq!(
        picture(&ahead(), &stated, 120_000),
        picture(&DashboardView::new(), &dashboard(""), 120_000),
        "The value utc must draw the screen of the default."
    );
}

#[test]
fn a_dashboard_that_states_local_draws_each_time_of_day_in_the_zone_of_the_view() {
    let local = dashboard("clock = \"local\"");
    for (seconds, holds, not) in [
        (39_600, "01:02:00", "14:02:00"),
        (-12_600, "10:32:00", "14:02:00"),
        (0, "14:02:00", "01:02:00"),
    ] {
        let view = DashboardView::new().with_zone(FixedZone::new(seconds));
        assert_each_panel(&picture(&view, &local, 120_000), holds, not);
    }
}

#[test]
fn a_local_dashboard_writes_the_local_date_of_a_window_of_two_days() {
    let local = dashboard("clock = \"local\"");
    let [chart, _, _] = picture(&ahead(), &local, 172_800_000);
    // 14:00 UTC on 2 January is 01:00 on 3 January, 11 hours ahead.
    assert!(
        chart.contains("01-03 01:00") && chart.contains("01-05 01:00"),
        "The chart must hold the local date. It drew this.\n{chart}"
    );
}

/// The zone moves its clock back by one hour in the middle of the window. The
/// first moment lies before the change, and the last moment lies after it.
#[test]
fn one_local_dashboard_gives_each_moment_the_offset_of_its_own_date() {
    let local = dashboard("clock = \"local\"");
    let view = DashboardView::new().with_zone(Change {
        at: TWO_PM + HOUR,
        before: 39_600,
        after: 36_000,
    });
    let [chart, table, _] = picture(&view, &local, 2 * HOUR);
    // The three moments are 14:00, 15:00, and 16:00 UTC. The first one holds
    // the offset +11:00, and the other two hold the offset +10:00.
    for panel in [&chart, &table] {
        assert!(
            panel.matches("01:00:00").count() == 2 && panel.contains("02:00:00"),
            "The panel must hold 01:00:00 two times, and 02:00:00. It drew this.\n{panel}"
        );
        assert!(
            !panel.contains("03:00:00"),
            "No moment holds the first offset after the change. It drew this.\n{panel}"
        );
    }
}

#[test]
fn the_view_gives_a_program_the_clock_that_it_gives_each_panel() {
    let view = ahead();
    assert!(matches!(view.clock_zone(&dashboard("")), ClockZone::Utc));
    assert!(matches!(
        view.clock_zone(&dashboard("clock = \"utc\"")),
        ClockZone::Utc
    ));
    let local = dashboard("clock = \"local\"");
    assert_eq!(view.clock_zone(&local).named(TWO_PM, 0), "01:00:00 +11:00");
    assert_eq!(
        view.clone().clock_zone(&local).named(TWO_PM, 0),
        "01:00:00 +11:00",
        "A copy of the view must keep the zone."
    );
}

/// A view with no zone of its own reads the zone of this machine. The test
/// does not know that zone, so it compares the screen against the zone that
/// `LocalZone` reads.
#[test]
fn a_view_with_no_zone_of_its_own_draws_the_zone_of_the_machine() {
    let local = dashboard("clock = \"local\"");
    let machine = LocalZone::new();
    let want = ClockZone::Local(&machine).time(TWO_PM + 120_000);
    let [chart, table, top] = picture(&DashboardView::new(), &local, 120_000);
    for panel in [chart, table, top] {
        assert!(
            panel.contains(&want),
            "The panel must hold the time of the zone of the machine."
        );
    }
    assert!(matches!(
        DashboardView::new().clock_zone(&local),
        ClockZone::Local(_)
    ));
}

/// Compiles only for a type that a program can send to another thread, and
/// share between threads.
fn send_and_sync<T: Send + Sync>() {}

/// The view holds a zone, and it keeps the traits `Send` and `Sync` that it
/// held before. A program that moves its view to another thread therefore
/// keeps each call that it holds.
#[test]
fn the_view_and_the_zone_of_the_machine_stay_send_and_sync() {
    send_and_sync::<DashboardView>();
    send_and_sync::<LocalZone>();
}

/// Draws a snapshot with a view, and returns each row of the area.
fn rows_of(view: &DashboardView, dashboard: &Dashboard, snapshot: &Snapshot) -> Vec<String> {
    let area = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut buf = Buffer::empty(area);
    view.render(dashboard, snapshot, area, &mut buf);
    (0..HEIGHT)
        .map(|y| {
            (0..WIDTH)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect()
}

/// Returns a snapshot of a held window of two minutes, in which each panel
/// holds the frames of [`frames`].
fn held_snapshot(panels: usize) -> Snapshot {
    let mut snapshot = Snapshot::loading(panels, held(120_000));
    for panel in &mut snapshot.panels {
        *panel = PanelState::Ready(Arc::new(frames(60_000)));
    }
    snapshot.updated_at = Some(TWO_PM + 120_000 + HOUR);
    snapshot
}

/// A chart that states `time_labels = "in the line"` writes its labels in the
/// line of the axis of time, on the clock of the dashboard. ADR 0142 in
/// `docs/contributor/adr` records the place of the labels.
#[test]
fn a_local_dashboard_writes_the_time_labels_in_the_line_on_its_clock() {
    let file = |line: &str| {
        Dashboard::from_toml(&format!(
            r#"
title = "clock"
{line}

[[panel]]
title = "chart"
kind = "timeseries"
time_labels = "in the line"
grid = {{ x = 0, y = 0, w = 24, h = 10 }}
"#
        ))
        .expect("The test dashboard must be correct.")
    };
    for (line, labels, not) in [
        (
            "clock = \"local\"",
            ["01:00:00", "01:01:00", "01:02:00"],
            "14:0",
        ),
        ("", ["14:00:00", "14:01:00", "14:02:00"], "01:00:00"),
    ] {
        let rows = rows_of(&ahead(), &file(line), &held_snapshot(1));
        let axis = rows
            .iter()
            .find(|row| row.contains("└ "))
            .unwrap_or_else(|| {
                panic!("The chart must draw the line of the axis of time. {rows:?}")
            });
        assert!(
            rows.iter().all(|row| !row.contains('└') || row == axis),
            "The chart must draw one line of the axis of time. {rows:?}"
        );
        for label in labels {
            assert!(
                axis.contains(label),
                "The line of the axis must hold {label}. {axis:?}"
            );
        }
        assert!(
            !rows.iter().any(|row| row.contains(not)),
            "The dashboard with the line {line:?} at its top level must draw no {not}. {rows:?}"
        );
    }
}

/// The full screen draws one panel on the whole area. That panel writes each
/// time of day on the clock of the dashboard, as it does beside the other
/// panels. ADR 0139 in `docs/contributor/adr` records the full screen.
#[test]
fn the_full_screen_draws_its_panel_on_the_clock_of_the_dashboard() {
    for (line, holds, not) in [
        ("clock = \"local\"", "01:02:00", "14:02:00"),
        ("clock = \"utc\"", "14:02:00", "01:02:00"),
    ] {
        let dashboard = dashboard(line);
        for (index, title) in ["chart", "table", "top"].into_iter().enumerate() {
            let mut snapshot = held_snapshot(3);
            snapshot.full_screen = Some(index);
            let screen = rows_of(&ahead(), &dashboard, &snapshot).join("\n");
            assert!(
                screen.contains(title) && screen.contains(holds),
                "The full screen of the {title} panel must hold {holds}. It drew this.\n{screen}"
            );
            assert!(
                !screen.contains(not),
                "The full screen of the {title} panel must not hold {not}. It drew this.\n{screen}"
            );
        }
    }
}
