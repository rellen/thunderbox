//! Tests of the field `clock` of a dashboard file.
//!
//! The field selects the clock that writes each time of day of one dashboard.
//! ADR 0137 in `docs/contributor/adr` records the rule.

use thunderbox_core::{Clock, Dashboard, Marker};

/// Returns the text of a dashboard that holds one more line at the top level.
fn with_line(line: &str) -> String {
    format!(
        r#"title = "board"
{line}

[[panel]]
title = "cpu"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 24, h = 8 }}
"#
    )
}

#[test]
fn a_dashboard_that_states_no_clock_takes_utc_and_the_file_writes_no_clock() {
    let dashboard = Dashboard::from_toml(&with_line("")).expect("The dashboard must load.");
    assert_eq!(
        dashboard.clock,
        Clock::Utc,
        "A dashboard with no field clock must take UTC."
    );
    assert_eq!(
        Clock::default(),
        Clock::Utc,
        "The default clock must be UTC."
    );
    let written = dashboard
        .to_toml()
        .expect("The writer must accept the dashboard.");
    assert!(
        !written.contains("clock"),
        "The writer must leave out the default clock. {written}"
    );
}

#[test]
fn the_field_clock_takes_each_of_its_two_names_and_the_writer_keeps_the_local_clock() {
    for (text, want) in [("utc", Clock::Utc), ("local", Clock::Local)] {
        let line = format!("clock = \"{text}\"");
        let dashboard = Dashboard::from_toml(&with_line(&line))
            .unwrap_or_else(|error| panic!("The line {line} must load. {error}"));
        assert_eq!(dashboard.clock, want, "{line}");
        let written = dashboard
            .to_toml()
            .expect("The writer must accept the dashboard.");
        let round = Dashboard::from_toml(&written).expect("The written text must load.");
        assert_eq!(
            round, dashboard,
            "The clock must survive a round trip. {written}"
        );
    }
    let local = Dashboard::from_toml(&with_line("clock = \"local\""))
        .expect("The dashboard must load.")
        .to_toml()
        .expect("The writer must accept the dashboard.");
    assert!(
        local.contains("clock = \"local\""),
        "The writer must write the local clock. {local}"
    );
}

#[test]
fn a_clock_that_is_not_in_the_list_returns_an_error_that_names_the_two_values() {
    for line in [
        "clock = \"Local\"",
        "clock = \"UTC\"",
        "clock = \"+11:00\"",
        "clock = \"\"",
        "clock = 11",
    ] {
        let error = Dashboard::from_toml(&with_line(line))
            .expect_err("The reader must reject a clock that is not in the list.")
            .to_string();
        assert!(
            error.contains("clock"),
            "The error must name the field. Line: {line}. Error: {error}"
        );
    }
    let error = Dashboard::from_toml(&with_line("clock = \"sydney\""))
        .expect_err("The reader must reject a clock that is not in the list.")
        .to_string();
    assert!(
        error.contains("`utc`") && error.contains("`local`"),
        "The error must list the two values. {error}"
    );
}

/// The field `marker` of the top level and the field `clock` are two fields of
/// one dashboard. Each one keeps its value beside the other, and the writer
/// keeps both. ADR 0138 in `docs/contributor/adr` records the field `marker`.
#[test]
fn a_dashboard_that_states_a_marker_and_a_local_clock_keeps_both_fields() {
    let text = with_line("marker = \"octant\"\nclock = \"local\"");
    let dashboard = Dashboard::from_toml(&text).expect("The dashboard must load.");
    assert_eq!(dashboard.clock, Clock::Local);
    assert_eq!(dashboard.marker, Some(Marker::Octant));
    let written = dashboard
        .to_toml()
        .expect("The writer must accept the dashboard.");
    assert!(
        written.contains("marker = \"octant\"") && written.contains("clock = \"local\""),
        "The writer must write both fields. {written}"
    );
    assert_eq!(
        Dashboard::from_toml(&written).expect("The written text must load."),
        dashboard,
        "Both fields must survive a round trip. {written}"
    );
}
