//! Tests of the field `time_labels` from the dashboard file to the screen.
//!
//! A panel that states `time_labels = "in the line"` writes the labels of its
//! axis of time into the line of that axis. The row below the line then
//! belongs to the plot. ADR 0142 in `docs/contributor/adr` records the rules.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, RelativeTime, TimeRange};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// The width of the area that each test draws into.
const WIDTH: u16 = 60;

/// The height of the area that each test draws into.
const HEIGHT: u16 = 12;

/// The moment 14:00:00 UTC on 1970-01-02, in milliseconds.
const TWO_PM: i64 = 86_400_000 + 50_400_000;

/// Returns a dashboard of one chart that holds the whole area. The argument
/// `lines` holds the lines of the fields `axis` and `time_labels`.
fn dashboard(lines: &str) -> Dashboard {
    Dashboard::from_toml(&format!(
        r#"
title = "time"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
{lines}
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
"#
    ))
    .expect("The test dashboard must be correct.")
}

/// Returns frames with a point in each 10 seconds of the hour after 14:00.
fn frames() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=360).map(|i| TWO_PM + i * 10_000).collect();
    let values = (0..=360).map(|i| Some(f64::from(i % 50) + 25.0)).collect();
    vec![Frame::named(
        "s",
        vec![Field::time("time", stamps), Field::f64("v", values)],
    )]
}

/// Draws the dashboard for a range and a moment of the last refresh, and
/// returns the text of each row.
fn rows(dashboard: &Dashboard, range: TimeRange, updated_at: i64) -> Vec<String> {
    let mut snapshot = Snapshot::loading(1, range);
    snapshot.panels[0] = PanelState::Ready(Arc::new(frames()));
    snapshot.updated_at = Some(updated_at);
    let area = Rect::new(0, 0, WIDTH, HEIGHT);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(dashboard, &snapshot, area, &mut buf);
    (0..HEIGHT)
        .map(|y| {
            (0..WIDTH)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Returns the labels of a row: each text between the spaces, the cells of a
/// line, the corner, and the border.
fn labels_of(row: &str) -> Vec<String> {
    row.split([' ', '─', '└', '│'])
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .collect()
}

/// Returns the three ranges of the tests: a live range, a following range,
/// and a held range. The function returns each range beside the moment of its
/// refresh.
fn ranges() -> [(&'static str, TimeRange, i64); 3] {
    [
        (
            "live",
            TimeRange {
                from: RelativeTime::Offset(-120_000),
                to: RelativeTime::Now,
            },
            TWO_PM + 1_800_000,
        ),
        (
            "following",
            TimeRange {
                from: RelativeTime::Offset(-180_000),
                to: RelativeTime::Offset(-60_000),
            },
            TWO_PM + 1_800_000,
        ),
        (
            "held",
            TimeRange {
                from: RelativeTime::Absolute(TWO_PM + 600_000),
                to: RelativeTime::Absolute(TWO_PM + 720_000),
            },
            TWO_PM + 3_000_000,
        ),
    ]
}

#[test]
fn a_panel_that_states_the_labels_in_the_line_draws_them_in_the_last_row_inside_the_border() {
    for axis in ["", "axis = \"full\"", "axis = \"inside with time\""] {
        let in_line = dashboard(&format!("{axis}\ntime_labels = \"in the line\""));
        let below = dashboard(axis);
        for (what, range, updated_at) in ranges() {
            let new = rows(&in_line, range.clone(), updated_at);
            let old = rows(&below, range, updated_at);
            // The program draws no title bar here, so the panel holds the
            // whole area. The bottom border stands in the last row. The chart
            // in the line draws its line in the row above the border. The
            // chart below the line draws its labels in that row.
            let last = usize::from(HEIGHT) - 1;
            assert!(new[last].starts_with('╰'), "{axis} {what}: {:?}", new[last]);
            let labels = labels_of(&old[last - 1]);
            assert_eq!(labels.len(), 3, "{axis} {what}: {:?}", old[last - 1]);
            assert_eq!(
                labels_of(&new[last - 1]),
                labels,
                "{axis} {what}: the line must hold the labels of the row below it."
            );
            assert!(
                new[last - 1].contains('─'),
                "{axis} {what}: the row must hold the line. {:?}",
                new[last - 1]
            );
            // The plot takes the row of the line of the old chart.
            assert!(
                !new[last - 2].contains('─'),
                "{axis} {what}: the row above the line belongs to the plot. {:?}",
                new[last - 2]
            );
        }
    }
}

#[test]
fn the_labels_in_the_line_of_a_live_range_and_of_a_following_range_count_from_now() {
    let in_line = dashboard("time_labels = \"in the line\"");
    let [(_, live, at), (_, following, later), (_, held, then)] = ranges();
    let line = usize::from(HEIGHT) - 2;
    assert_eq!(
        labels_of(&rows(&in_line, live, at)[line]),
        ["-2m", "-1m", "now"]
    );
    assert_eq!(
        labels_of(&rows(&in_line, following, later)[line]),
        ["-3m", "-2m", "-1m"]
    );
    let held_labels = labels_of(&rows(&in_line, held, then)[line]);
    assert!(
        held_labels.iter().all(|label| label.contains(':')),
        "A held range writes clock times. {held_labels:?}"
    );
}

/// The labels in the line stand to the right of the corner, so the label
/// column holds the labels of the axis of values alone. The widest label
/// `100%` holds 4 cells, so the corner stands in column 5 in each range. The
/// labels below the line put the first time label below the label column. The
/// clock label of the held range then needs 7 cells, and the corner stands in
/// column 8. ADR 0161 in `docs/contributor/adr` replaces rule 15 of ADR 0142
/// with this rule.
#[test]
fn the_labels_in_the_line_give_the_label_column_the_width_of_the_labels_of_values() {
    let corner = |rows: &[String]| {
        rows.iter()
            .find_map(|row| row.chars().position(|c| c == '└'))
            .expect("The chart must draw its corner.")
    };
    for ((what, range, updated_at), below) in ranges().into_iter().zip([5, 5, 8]) {
        let new = rows(
            &dashboard("time_labels = \"in the line\""),
            range.clone(),
            updated_at,
        );
        let old = rows(&dashboard(""), range, updated_at);
        assert_eq!(corner(&new), 5, "{what}: {new:#?}");
        assert_eq!(corner(&old), below, "{what}: {old:#?}");
    }
}

/// The old name `inside with time` loads as the value `inside`. It draws the
/// same screen as the value `inside` with the default place of the labels.
/// ADR 0164 in `docs/contributor/adr` records the rule.
#[test]
fn the_old_name_inside_with_time_draws_the_same_screen_as_the_axis_inside() {
    for place in [
        "",
        "time_labels = \"in the line\"",
        "time_labels = \"none\"",
    ] {
        let old = dashboard(&format!("axis = \"inside with time\"\n{place}"));
        let new = dashboard(&format!("axis = \"inside\"\n{place}"));
        assert_eq!(old.panels[0].axis, new.panels[0].axis, "{place}");
        for (what, range, updated_at) in ranges() {
            assert_eq!(
                rows(&old, range.clone(), updated_at),
                rows(&new, range, updated_at),
                "{place} {what}"
            );
        }
    }
}

/// A file draws the axis of time below the plot when it states the axis
/// `inside` or `inside right` and no `time_labels`. The default place is
/// `below`.
#[test]
fn a_file_with_the_axis_inside_and_no_time_labels_draws_the_time_axis() {
    for axis in ["inside", "inside right"] {
        let stated = dashboard(&format!("axis = \"{axis}\""));
        let below = dashboard(&format!("axis = \"{axis}\"\ntime_labels = \"below\""));
        for (what, range, updated_at) in ranges() {
            let got = rows(&stated, range.clone(), updated_at);
            assert_eq!(got, rows(&below, range, updated_at), "{axis} {what}");
            let last = usize::from(HEIGHT) - 1;
            assert_eq!(
                labels_of(&got[last - 1]).len(),
                3,
                "{axis} {what}: the row above the border holds the time labels. {:?}",
                got[last - 1]
            );
            assert!(
                got[last - 2].contains('─'),
                "{axis} {what}: {:?}",
                got[last - 2]
            );
        }
    }
}

/// The place `none` draws no line and no label of the axis of time, for each
/// value of `axis`. The plot takes the rows.
#[test]
fn the_place_none_draws_no_time_axis_with_each_value_of_the_axis() {
    for axis in [
        "",
        "axis = \"full\"",
        "axis = \"inside\"",
        "axis = \"inside right\"",
    ] {
        let none = dashboard(&format!("{axis}\ntime_labels = \"none\""));
        let below = dashboard(&format!("{axis}\ntime_labels = \"below\""));
        for (what, range, updated_at) in ranges() {
            let got = rows(&none, range.clone(), updated_at);
            let last = usize::from(HEIGHT) - 1;
            assert!(got[last].starts_with('╰'), "{axis} {what}: {:?}", got[last]);
            for row in &got[1..last] {
                assert!(
                    !row.contains(['─', '└']),
                    "{axis} {what}: no row holds the line of the axis of time. {row:?}"
                );
            }
            let with = rows(&below, range, updated_at);
            assert!(
                labels_of(&with[last - 1]).len() == 3 && labels_of(&got[last - 1]).len() != 3,
                "{axis} {what}: {:?} {:?}",
                with[last - 1],
                got[last - 1]
            );
        }
    }
}

/// The place `inside` writes the line of the axis of time and its labels over
/// the last row of the plot. This holds for each value of `axis`. The row of the axis is
/// the last row inside the border, so no row of the panel goes to the axis.
/// The labels are the labels of the place `in the line`. ADR 0168 in
/// `docs/contributor/adr` records the rules.
#[test]
fn the_place_inside_draws_the_time_axis_over_the_last_row_of_the_plot() {
    // The form full keeps the label of the lower end in its label column,
    // beside the axis. The comparison leaves that label out.
    let time_labels = |row: &str| -> Vec<String> {
        labels_of(&row.replace('├', " "))
            .into_iter()
            .filter(|label| !label.ends_with('%'))
            .collect()
    };
    for axis in [
        "",
        "axis = \"full\"",
        "axis = \"inside\"",
        "axis = \"inside right\"",
    ] {
        let inside = dashboard(&format!("{axis}\ntime_labels = \"inside\""));
        let in_line = dashboard(&format!("{axis}\ntime_labels = \"in the line\""));
        assert_eq!(
            inside.panels[0].time_labels,
            Some(thunderbox_core::TimeLabelPlace::Inside)
        );
        for (what, range, updated_at) in ranges() {
            let got = rows(&inside, range.clone(), updated_at);
            let line = rows(&in_line, range, updated_at);
            let last = usize::from(HEIGHT) - 1;
            assert!(got[last].starts_with('╰'), "{axis} {what}: {:?}", got[last]);
            assert_eq!(
                time_labels(&got[last - 1]),
                time_labels(&line[last - 1]),
                "{axis} {what}: the axis holds the labels of the place in the line."
            );
            assert!(
                got[last - 1].contains('─'),
                "{axis} {what}: {:?}",
                got[last - 1]
            );
            for row in &got[1..last - 1] {
                assert!(
                    !row.contains(['─', '└', '├']),
                    "{axis} {what}: only the last row holds the axis of time. {row:?}"
                );
            }
        }
    }
}
