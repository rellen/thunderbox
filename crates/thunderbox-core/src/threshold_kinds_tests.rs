//! Tests of the kinds of panel that can state a `[[panel.threshold]]` table.
//!
//! A threshold colours a number. A time series panel, a strip panel, and a row
//! panel colour no number by a threshold. `Dashboard::validate` therefore
//! returns an error for a threshold on each of them. ADR 0200 in `docs/contributor/adr`
//! records the rule and the order of the checks.

use super::*;

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// The lines of one threshold of a panel.
const THRESHOLD: &str = "[[panel.threshold]]\nvalue = 50.0\ncolor = \"critical\"\n";

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `load`. The text `lines` holds more fields of the panel, and
/// `tables` holds the tables of the panel, such as a threshold.
///
/// Each kind gets the fields that it needs to load. A row panel spans the
/// whole grid and holds no target. A grid panel holds the field `by` and one
/// part. A strip panel holds one chart.
fn panel_of(kind: &str, lines: &str, tables: &str) -> String {
    let (place, more) = match kind {
        "row" => ("{ x = 0, y = 0, w = 24, h = 1 }", String::new()),
        "grid" => (
            "{ x = 0, y = 0, w = 24, h = 4 }",
            "by = \"core\"\n".to_string(),
        ),
        _ => ("{ x = 0, y = 0, w = 12, h = 8 }", String::new()),
    };
    let after = match kind {
        "row" => String::new(),
        "grid" => "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"cpu.cores\"\n\
             [[panel.part]]\nkind = \"value\"\ntarget = \"a\"\n"
            .to_string(),
        "strip" => "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"cpu\"\n\
                    [[panel.chart]]\ntitle = \"c\"\ntargets = [\"a\"]\n"
            .to_string(),
        _ => "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"cpu\"\n".to_string(),
    };
    format!(
        "title = \"x\"\n[[panel]]\ntitle = \"load\"\nkind = \"{kind}\"\n{more}{lines}\n\
         grid = {place}\n{tables}{after}"
    )
}

/// The text of the error for a threshold on a panel of a kind that reads none.
fn threshold_error() -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the field threshold. Only a panel of the kind \
         stat, gauge, bargauge, table, or top reads that field"
    )
}

#[test]
fn each_kind_of_panel_takes_its_own_result_for_a_threshold() {
    for kind in ["stat", "gauge", "bargauge", "table", "top"] {
        let dash = Dashboard::from_toml(&panel_of(kind, "", THRESHOLD))
            .unwrap_or_else(|e| panic!("A {kind} panel reads a threshold. {e}"));
        assert_eq!(dash.panels[0].thresholds.len(), 1, "{kind}");
    }
    let grid = Dashboard::from_toml(&panel_of("grid", "", THRESHOLD))
        .expect_err("A grid panel reads its thresholds in its parts.")
        .to_string();
    assert_eq!(
        grid,
        format!(
            "{NOT_CORRECT}panel \"load\" is a grid and states the field threshold. A grid \
             reads that field in a part, and not on the panel"
        )
    );
    for kind in ["timeseries", "strip", "row"] {
        let err = Dashboard::from_toml(&panel_of(kind, "", THRESHOLD))
            .expect_err("The panel colours no number by a threshold.")
            .to_string();
        assert_eq!(err, threshold_error(), "{kind}");
    }
}

/// The same panels with no threshold load. The error therefore comes from the
/// threshold, and not from another field of the text.
#[test]
fn each_kind_of_panel_with_no_threshold_loads() {
    for kind in [
        "timeseries",
        "stat",
        "gauge",
        "bargauge",
        "table",
        "top",
        "row",
        "grid",
        "strip",
    ] {
        Dashboard::from_toml(&panel_of(kind, "", ""))
            .unwrap_or_else(|e| panic!("The {kind} panel of the test must load. {e}"));
    }
}

/// The check of the gradient comes first. A row panel shows no data, so the
/// error of the gradient names the larger fault.
#[test]
fn a_row_that_states_a_gradient_and_a_threshold_returns_the_error_of_the_gradient() {
    let err = Dashboard::from_toml(&panel_of("row", "gradient = true", THRESHOLD))
        .expect_err("A row panel reads neither field.")
        .to_string();
    assert_eq!(
        err,
        format!("{NOT_CORRECT}row \"load\" states the field gradient. A row panel shows no data")
    );
}

/// The check of the gradient comes first for a grid panel too.
#[test]
fn a_grid_that_states_a_gradient_and_a_threshold_returns_the_error_of_the_gradient() {
    let err = Dashboard::from_toml(&panel_of("grid", "gradient = true", THRESHOLD))
        .expect_err("A grid panel reads neither field on the panel itself.")
        .to_string();
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"load\" is a grid and states the field gradient. A part of a \
             grid states the gradient"
        )
    );
}

/// The check of the threshold comes before the check of `unit_color`.
#[test]
fn a_chart_that_states_a_threshold_and_unit_color_returns_the_error_of_the_threshold() {
    for kind in ["timeseries", "strip", "row"] {
        let err = Dashboard::from_toml(&panel_of(kind, "unit_color = true", THRESHOLD))
            .expect_err("The panel reads neither field.")
            .to_string();
        assert_eq!(err, threshold_error(), "{kind}");
    }
}

/// The check of the field `range_row` of ADR 0199 comes before the check of
/// the threshold. Each of the two checks names a field that only some kinds
/// read, so the earlier field in the list of the checks wins.
#[test]
fn a_chart_that_states_range_row_and_a_threshold_returns_the_error_of_range_row() {
    for kind in ["timeseries", "strip", "row"] {
        let err = Dashboard::from_toml(&panel_of(kind, "range_row = false", THRESHOLD))
            .expect_err("The panel reads neither field.")
            .to_string();
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}panel \"load\" states the field range_row. Only a panel of the \
                 kind gauge reads that field"
            ),
            "{kind}"
        );
    }
}
