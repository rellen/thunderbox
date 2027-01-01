//! Tests of the end of a percentile axis that the view keeps from one frame
//! to the next, from the TOML text to the screen.
//!
//! A chart that states `max_percentile` puts the end of its axis at 1.2 times
//! the percentile in its first frame. The end grows at once, and it shrinks
//! only when the percentile falls below half of it. `DashboardView` keeps the
//! end of each chart. A new time range, a change of a variable, and a new
//! dashboard start each chart from the first rule again. ADR 0167 in
//! `docs/contributor/adr` states the rules.
//!
//! The tests build each snapshot themselves, so each frame holds exactly the
//! values that the test names.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, Timestamp};
use thunderbox_dashboard::{DashboardView, PanelState, Snapshot};

/// The present moment of each snapshot, in milliseconds after the Unix epoch.
const NOW: Timestamp = 1_767_000_000_000;

/// The count of the samples of each frame. The samples are one second apart,
/// and the last one is at [`NOW`].
const COUNT: usize = 40;

/// The dashboard of two time series panels of a share in percent. The panel
/// `other` states no percentile. The panel `load` states the percentile 90.
const TWO_PANELS: &str = r#"
title = "load"
[source.s]
kind = "testdata"

[[panel]]
title = "other"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 12, h = 12 }
[[panel.target]]
source = "s"
expr = "load"

[[panel]]
title = "load"
kind = "timeseries"
unit = "percent"
max_percentile = 90
grid = { x = 12, y = 0, w = 12, h = 12 }
[[panel.target]]
source = "s"
expr = "load"
"#;

/// The dashboard of one strip panel with two charts of a share in percent.
/// Each chart states the percentile 90.
const STRIP: &str = r#"
title = "load"
[source.s]
kind = "testdata"

[[panel]]
title = "strip"
kind = "strip"
unit = "percent"
grid = { x = 0, y = 0, w = 24, h = 12 }
[[panel.target]]
name = "load"
source = "s"
expr = "load"
[[panel.target]]
name = "heat"
source = "s"
expr = "heat"
[[panel.chart]]
title = "load"
targets = ["load"]
max_percentile = 90
[[panel.chart]]
title = "heat"
targets = ["heat"]
max_percentile = 90
"#;

/// Returns the dashboard of a TOML text.
fn dashboard(toml: &str) -> Dashboard {
    Dashboard::from_toml(toml).expect("The test dashboard must be correct.")
}

/// Returns one frame of 40 values whose percentile 90 is `level`.
///
/// The first value is 0, so the bottom of the axis is 0. The value at index
/// 20 is 100, the largest value. Each other value is `level`. The rank of the
/// percentile 90 is 35.1, and the values at ranks 35 and 36 are both `level`.
fn frame(target: &str, level: f64) -> Frame {
    let start = NOW - (COUNT as i64 - 1) * 1000;
    let values = (0..COUNT)
        .map(|k| {
            Some(match k {
                0 => 0.0,
                20 => 100.0,
                _ => level,
            })
        })
        .collect();
    let mut frame = Frame::new(vec![
        Field::time(
            "time",
            (0..COUNT as i64).map(|k| start + k * 1000).collect(),
        ),
        Field::f64(target, values),
    ]);
    frame.target = Some(target.to_string());
    frame
}

/// Returns the snapshot of one set of queries: each panel holds one frame of
/// the target `load` with the percentile 90 `level`.
fn snapshot(dashboard: &Dashboard, level: f64) -> Snapshot {
    snapshot_of(dashboard, &[("load", level)])
}

/// Returns the snapshot of one set of queries: each panel holds one frame of
/// each target, with the percentile 90 that the list names.
fn snapshot_of(dashboard: &Dashboard, levels: &[(&str, f64)]) -> Snapshot {
    let frames = Arc::new(
        levels
            .iter()
            .map(|(target, level)| frame(target, *level))
            .collect(),
    );
    Snapshot {
        panels: vec![PanelState::Ready(frames); dashboard.panels.len()],
        range: dashboard.time.clone(),
        updated_at: Some(NOW),
        ..Snapshot::default()
    }
}

/// Draws the dashboard on 80 by 14 cells and returns the text of each row.
fn draw(view: &DashboardView, dashboard: &Dashboard, snapshot: &Snapshot) -> Vec<String> {
    let area = Rect::new(0, 0, 80, 14);
    let mut buf = Buffer::empty(area);
    view.render(dashboard, snapshot, area, &mut buf);
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect()
}

/// Returns `true` when a row of the screen holds the label `text` beside the
/// line of an axis of values.
fn shows(rows: &[String], text: &str) -> bool {
    let label = format!("{text}│");
    rows.iter().any(|row| row.contains(&label))
}

#[test]
fn the_view_keeps_the_end_of_a_percentile_from_one_frame_to_the_next() {
    let dashboard = dashboard(TWO_PANELS);
    let view = DashboardView::new();
    // Each pair holds the percentile of a frame and the end that the frame
    // shows. The first frame takes 1.2 times 50. The percentiles 40 and 30
    // lie inside the band of 60. The percentile 29 shrinks the end to 1.2
    // times 29, rounded up. The percentile 70 grows it to 1.2 times 70.
    let steps = [
        (50.0, "60%"),
        (40.0, "60%"),
        (30.0, "60%"),
        (29.0, "35%"),
        (35.0, "35%"),
        (70.0, "84%"),
    ];
    for (index, (level, end)) in steps.into_iter().enumerate() {
        // Each frame comes from a later refresh. A refresh of the same time
        // range keeps the ends.
        let mut later = snapshot(&dashboard, level);
        later.updated_at = Some(NOW + 1000 * index as i64);
        let rows = draw(&view, &dashboard, &later);
        assert!(
            shows(&rows, end),
            "Frame {index}: the percentile {level} shows the end {end}.\n{}",
            rows.join("\n")
        );
        assert!(
            shows(&rows, "100%"),
            "Frame {index}: the panel with no percentile ends at the largest value.\n{}",
            rows.join("\n")
        );
    }
}

#[test]
fn the_full_screen_shows_the_end_that_the_dashboard_keeps() {
    let dashboard = dashboard(TWO_PANELS);
    let view = DashboardView::new();
    let rows = draw(&view, &dashboard, &snapshot(&dashboard, 50.0));
    assert!(shows(&rows, "60%"), "{}", rows.join("\n"));
    // The full screen shows the panel `load`. The percentile 40 lies inside
    // the band of 60, so the end stays. The first rule would give 48.
    let mut full = snapshot(&dashboard, 40.0);
    full.full_screen = Some(1);
    let rows = draw(&view, &dashboard, &full);
    assert!(
        shows(&rows, "60%") && !shows(&rows, "48%"),
        "The full screen keeps the end of the dashboard.\n{}",
        rows.join("\n")
    );
    let rows = draw(&view, &dashboard, &snapshot(&dashboard, 40.0));
    assert!(
        shows(&rows, "60%"),
        "The dashboard keeps the end after the full screen.\n{}",
        rows.join("\n")
    );
}

#[test]
fn a_new_time_range_starts_the_end_from_the_first_rule() {
    let dashboard = dashboard(TWO_PANELS);
    let view = DashboardView::new();
    draw(&view, &dashboard, &snapshot(&dashboard, 50.0));
    let mut moved = snapshot(&dashboard, 40.0);
    moved.range = dashboard.time.with_span_ms(NOW, 120_000);
    let rows = draw(&view, &dashboard, &moved);
    assert!(
        shows(&rows, "48%"),
        "A new time range takes 1.2 times the percentile 40.\n{}",
        rows.join("\n")
    );
}

#[test]
fn a_change_of_a_variable_starts_the_end_from_the_first_rule() {
    let dashboard = dashboard(TWO_PANELS);
    let view = DashboardView::new();
    let mut first = snapshot(&dashboard, 50.0);
    first.variables.insert("host".into(), "alpha".into());
    draw(&view, &dashboard, &first);
    let mut second = snapshot(&dashboard, 40.0);
    second.variables.insert("host".into(), "alpha".into());
    let rows = draw(&view, &dashboard, &second);
    assert!(shows(&rows, "60%"), "{}", rows.join("\n"));
    let mut changed = snapshot(&dashboard, 40.0);
    changed.variables.insert("host".into(), "beta".into());
    let rows = draw(&view, &dashboard, &changed);
    assert!(
        shows(&rows, "48%"),
        "A new value of a variable takes 1.2 times the percentile 40.\n{}",
        rows.join("\n")
    );
}

#[test]
fn a_new_dashboard_starts_the_end_from_the_first_rule() {
    let first = dashboard(TWO_PANELS);
    let view = DashboardView::new();
    draw(&view, &first, &snapshot(&first, 50.0));
    let second =
        dashboard(&TWO_PANELS.replace("title = \"load\"\n[source", "title = \"new\"\n[source"));
    assert_ne!(first, second, "The second dashboard differs in its title.");
    let rows = draw(&view, &second, &snapshot(&second, 40.0));
    assert!(
        shows(&rows, "48%"),
        "A new dashboard takes 1.2 times the percentile 40.\n{}",
        rows.join("\n")
    );
}

/// A TOML file can state `nan` in the `value` of a threshold, and such a number
/// never equals itself. The dashboard then differs from its own copy, and the
/// view still keeps the ends. A stat panel holds the threshold, because a time
/// series panel reads none.
#[test]
fn a_number_that_is_not_a_number_in_the_file_keeps_the_ends() {
    let text = TWO_PANELS.replace(
        "title = \"other\"\nkind = \"timeseries\"\n",
        "title = \"other\"\nkind = \"stat\"\n\
         threshold = [{ value = nan, color = \"warning\" }]\n",
    );
    let dashboard = dashboard(&text);
    assert!(
        dashboard.panels[0].thresholds[0].value.is_nan(),
        "The file reader accepts nan."
    );
    assert_ne!(
        dashboard,
        dashboard.clone(),
        "A dashboard that holds nan differs from its own copy."
    );
    let view = DashboardView::new();
    for (index, level) in [50.0, 40.0, 30.0].into_iter().enumerate() {
        let rows = draw(&view, &dashboard, &snapshot(&dashboard, level));
        assert!(
            shows(&rows, "60%") && !shows(&rows, "48%"),
            "Frame {index}: the chart `load` keeps the end 60.\n{}",
            rows.join("\n")
        );
    }
}

#[test]
fn a_chart_of_a_strip_panel_keeps_its_end_through_the_view() {
    let dashboard = dashboard(STRIP);
    let view = DashboardView::new();
    // The percentile of the chart `heat` is half the percentile of the chart
    // `load`. The first frame gives the ends 60 and 30, and each later
    // percentile lies inside the band of its chart.
    for (index, level) in [50.0, 40.0, 30.0].into_iter().enumerate() {
        let levels = [("load", level), ("heat", level / 2.0)];
        let rows = draw(&view, &dashboard, &snapshot_of(&dashboard, &levels));
        assert!(
            shows(&rows, "60%") && !shows(&rows, "48%"),
            "Frame {index}: the chart `load` keeps the end 60.\n{}",
            rows.join("\n")
        );
        assert!(
            shows(&rows, "30%") && !shows(&rows, "24%"),
            "Frame {index}: the chart `heat` keeps the end 30.\n{}",
            rows.join("\n")
        );
    }
}

/// The dashboard of one time series panel of groups that states the
/// percentile 90. Each series carries the label `interface`.
const GROUPS: &str = r#"
title = "load"
[source.s]
kind = "testdata"

[[panel]]
title = "load"
kind = "timeseries"
unit = "percent"
max_percentile = 90
group_by = "interface"
grid = { x = 0, y = 0, w = 24, h = 12 }
[[panel.target]]
source = "s"
expr = "load"
"#;

/// Returns the snapshot of one set of queries. The panel holds one frame of
/// each interface, with the percentile 90 that the list names.
fn interfaces(dashboard: &Dashboard, levels: &[(&str, f64)], refresh: i64) -> Snapshot {
    let frames: Vec<Frame> = levels
        .iter()
        .map(|(name, level)| {
            let mut frame = frame("load", *level);
            frame.fields[1]
                .labels
                .insert("interface".into(), (*name).into());
            frame
        })
        .collect();
    Snapshot {
        panels: vec![PanelState::Ready(Arc::new(frames)); dashboard.panels.len()],
        range: dashboard.time.clone(),
        updated_at: Some(NOW + 1000 * refresh),
        ..Snapshot::default()
    }
}

/// A panel of groups keeps the ends of the group that it draws. Another group
/// starts the chart from the first rule, because its series can lie in
/// another range. The group `wlan0` holds the percentile 40, which lies
/// inside the band of the end 60 of the group `eth0`. The kept end would stay
/// at 60, and the first rule gives 48. ADR 0169 in `docs/contributor/adr`
/// records the rule.
#[test]
fn another_group_starts_the_end_from_the_first_rule() {
    let dashboard = dashboard(GROUPS);
    let mut view = DashboardView::new();
    let levels = [("eth0", 50.0), ("wlan0", 40.0)];
    view.set_group(0, Some("eth0"));
    let rows = draw(&view, &dashboard, &interfaces(&dashboard, &levels, 0));
    assert!(shows(&rows, "60%"), "{}", rows.join("\n"));
    // A refresh of the same group keeps the end.
    let calmer = [("eth0", 40.0), ("wlan0", 40.0)];
    let rows = draw(&view, &dashboard, &interfaces(&dashboard, &calmer, 1));
    assert!(
        shows(&rows, "60%") && !shows(&rows, "48%"),
        "The group eth0 keeps its end.\n{}",
        rows.join("\n")
    );
    view.set_group(0, Some("wlan0"));
    let rows = draw(&view, &dashboard, &interfaces(&dashboard, &levels, 2));
    assert!(
        shows(&rows, "48%") && !shows(&rows, "60%"),
        "The group wlan0 takes 1.2 times its percentile 40.\n{}",
        rows.join("\n")
    );
    // The group eth0 leaves the answer, and the panel draws the next group.
    // That group is the group of the ends, so the end stays.
    view.set_group(0, Some("eth0"));
    let gone = [("wlan0", 30.0)];
    let rows = draw(&view, &dashboard, &interfaces(&dashboard, &gone, 3));
    assert!(
        shows(&rows, "48%"),
        "The next group is wlan0, and it keeps its end.\n{}",
        rows.join("\n")
    );
    // The group eth0 returns, so the panel draws another group again.
    let rows = draw(&view, &dashboard, &interfaces(&dashboard, &levels, 4));
    assert!(
        shows(&rows, "60%") && !shows(&rows, "48%"),
        "The group eth0 starts from the first rule again.\n{}",
        rows.join("\n")
    );
}
