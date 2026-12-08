//! Tests of the field `group_by` of a panel.
//!
//! The field names a label. A time series panel then draws one group of its
//! series at a time, and the person chooses the group. ADR 0169 in
//! `docs/contributor/adr` records the rules.

use super::*;

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `processes`. The text `lines` holds more fields of the panel.
fn one_panel(kind: &str, lines: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "processes"
kind = "{kind}"
{lines}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
"#
    )
}

/// Returns the text of a dashboard of one strip panel that holds one chart.
fn strip_panel(lines: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "processes"
kind = "strip"
{lines}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.target]]
name = "used"
source = "machine"
expr = "memory.bytes"
[[panel.chart]]
title = "ram"
targets = ["used"]
"#
    )
}

/// Returns the text of a dashboard of one grid panel that holds one part.
fn grid_panel(lines: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "processes"
kind = "grid"
by = "core"
{lines}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.part]]
kind = "label"
text = "C{{{{core}}}}"
"#
    )
}

/// Returns the text of a dashboard of one row panel.
fn row_panel(lines: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "processes"
kind = "row"
{lines}
grid = {{ x = 0, y = 0, w = 24, h = 1 }}
"#
    )
}

#[test]
fn a_time_series_panel_reads_the_field_group_by_and_writes_it_back() {
    let dash = Dashboard::from_toml(&one_panel("timeseries", "group_by = \"interface\""))
        .expect("The reader must accept the field group_by.");
    assert_eq!(dash.panels[0].group_by.as_deref(), Some("interface"));
    let written = dash.to_toml().unwrap();
    assert!(
        written.contains("group_by = \"interface\""),
        "The writer must write the field. {written}"
    );
    let round = Dashboard::from_toml(&written).unwrap();
    assert_eq!(round, dash, "The field must survive a round trip.");
}

#[test]
fn a_panel_that_states_no_group_by_writes_no_field() {
    let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
    assert_eq!(dash.panels[0].group_by, None);
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("group_by"),
        "The writer writes no field that the panel does not state. {written}"
    );
}

#[test]
fn validate_returns_an_error_for_group_by_on_a_panel_that_is_not_a_time_series() {
    let line = "group_by = \"interface\"";
    let mut texts: Vec<(&str, String)> = ["table", "top", "stat", "gauge", "bargauge"]
        .into_iter()
        .map(|kind| (kind, one_panel(kind, line)))
        .collect();
    texts.push(("strip", strip_panel(line)));
    texts.push(("grid", grid_panel(line)));
    texts.push(("row", row_panel(line)));
    for (kind, text) in texts {
        let err = Dashboard::from_toml(&text).unwrap_err().to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states the field group_by. \
             Only a panel of the kind timeseries reads that field",
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_group_by_with_an_empty_name() {
    for name in ["", "  "] {
        let err = Dashboard::from_toml(&one_panel("timeseries", &format!("group_by = \"{name}\"")))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states the field group_by \
             with an empty name. The field names the label that makes the groups",
            "{name:?}"
        );
    }
}

#[test]
fn the_panels_of_the_tests_of_another_kind_load_with_no_field_group_by() {
    // Each text of the test above is correct with no field group_by. The error
    // of that test therefore comes from the field alone.
    for text in [strip_panel(""), grid_panel(""), row_panel("")] {
        Dashboard::from_toml(&text).expect("The panel must load with no field group_by.");
    }
    for kind in ["table", "top", "stat", "gauge", "bargauge"] {
        Dashboard::from_toml(&one_panel(kind, "")).expect("The panel must load.");
    }
}

#[test]
fn the_field_group_by_and_the_field_by_of_a_grid_are_two_fields() {
    let err = Dashboard::from_toml(&one_panel("timeseries", "by = \"interface\""))
        .unwrap_err()
        .to_string();
    assert_eq!(
        err,
        "The dashboard is not correct. panel \"processes\" states the field by. Only a panel \
         of the kind grid reads that field",
        "A time series panel does not read the field of the grid."
    );
}
