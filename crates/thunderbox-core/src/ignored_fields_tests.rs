//! Tests of the fields of a number on a kind of panel that reads none of them.
//!
//! A row panel shows no data, so it reads none of the fields `unit`,
//! `decimals`, `scale`, `short`, `bits`, `min`, and `max`. Only a stat panel, a
//! gauge panel, and a bar gauge panel reduce a column to one number, so only
//! they read the field `reduce`. `Dashboard::validate` returns an error for
//! each such field on each other kind. ADR 0205 in `docs/contributor/adr`
//! records the rules and the order of the checks.

use super::*;

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// Each kind of panel that reads the fields of a number on the panel itself.
const NUMBER_KINDS: [&str; 7] = [
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "table",
    "top",
    "strip",
];

/// Each kind of panel that reduces a column to one number.
const REDUCE_KINDS: [&str; 3] = ["stat", "gauge", "bargauge"];

/// Each kind of panel that reads no field `reduce`, except the grid panel. A
/// grid panel returns the error of a grid panel.
const NO_REDUCE_KINDS: [&str; 5] = ["timeseries", "strip", "table", "top", "row"];

/// Each field of a number that a row panel reads none of, with one line that
/// states it.
const NUMBER_FIELDS: [(&str, &str); 7] = [
    ("unit", "unit = \"percent\""),
    ("decimals", "decimals = 2"),
    ("scale", "scale = \"si\""),
    ("short", "short = true"),
    ("bits", "bits = true"),
    ("min", "min = 0.0"),
    ("max", "max = 100.0"),
];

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

/// Returns the text of the error of `validate` for the dashboard, or stops
/// the test when the dashboard loads.
fn error_of(text: &str, why: &str) -> String {
    Dashboard::from_toml(text).expect_err(why).to_string()
}

/// The text of the error for a field of a number on a row panel.
fn number_error(field: &str) -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the field {field}. Only a panel of the kind \
         timeseries, stat, gauge, bargauge, table, top, or strip reads that field"
    )
}

/// The text of the error for the field `reduce` on a panel of a kind that
/// reduces no column to one number.
fn reduce_error() -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the field reduce. Only a panel of the kind \
         stat, gauge, or bargauge reads that field"
    )
}

/// The text of the error of a grid panel that states a field on the panel
/// itself.
fn grid_error(field: &str) -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" is a grid and states the field {field}. A grid reads \
         that field in a part, and not on the panel"
    )
}

#[test]
fn a_row_panel_returns_an_error_for_each_field_of_a_number() {
    for (field, line) in NUMBER_FIELDS {
        let err = error_of(
            &panel_of("row", line, ""),
            "A row panel shows no data, so it reads no field of a number.",
        );
        assert_eq!(err, number_error(field), "{field}");
    }
}

/// A table panel and a top panel read `min` and `max` for the range of a
/// gradient alone (ADR 0208 in docs/contributor/adr). The test therefore gives
/// those two kinds a gradient.
#[test]
fn each_kind_that_reads_a_number_loads_each_field_of_a_number() {
    for kind in NUMBER_KINDS {
        for (field, line) in NUMBER_FIELDS {
            let lines = match (kind, field) {
                ("table" | "top", "min" | "max") => format!("{line}\ngradient = true"),
                _ => line.to_string(),
            };
            Dashboard::from_toml(&panel_of(kind, &lines, ""))
                .unwrap_or_else(|e| panic!("A {kind} panel reads the field {field}. {e}"));
        }
    }
}

/// A grid panel reads each field of a number in its parts. It keeps the error
/// of a grid panel, which tells the person to put the field in a part.
#[test]
fn a_grid_panel_keeps_the_error_of_a_grid_for_each_field_of_a_number() {
    for (field, line) in NUMBER_FIELDS {
        let err = error_of(
            &panel_of("grid", line, ""),
            "A grid panel reads the field in a part.",
        );
        assert_eq!(err, grid_error(field), "{field}");
    }
}

#[test]
fn each_kind_that_reduces_no_column_returns_an_error_for_reduce() {
    for kind in NO_REDUCE_KINDS {
        let err = error_of(
            &panel_of(kind, "reduce = \"max\"", ""),
            "The panel reduces no column to one number.",
        );
        assert_eq!(err, reduce_error(), "{kind}");
    }
}

#[test]
fn each_kind_that_reduces_a_column_reads_the_field_reduce() {
    for kind in REDUCE_KINDS {
        let dash = Dashboard::from_toml(&panel_of(kind, "reduce = \"max\"", ""))
            .unwrap_or_else(|e| panic!("A {kind} panel reads the field reduce. {e}"));
        assert_eq!(dash.panels[0].reduce, Some(Reduce::Max), "{kind}");
        assert_eq!(dash.panels[0].reduce_in_effect(), Reduce::Max, "{kind}");
    }
}

#[test]
fn a_grid_panel_keeps_the_error_of_a_grid_for_reduce() {
    let err = error_of(
        &panel_of("grid", "reduce = \"max\"", ""),
        "A grid panel reads no field reduce.",
    );
    assert_eq!(err, grid_error("reduce"));
}

/// The step `last` is the default step, and it changes no number. A panel
/// that reads no step still ignores it, so the file states a field that does
/// nothing.
#[test]
fn the_step_last_returns_the_same_error_as_each_other_step() {
    for kind in NO_REDUCE_KINDS {
        let err = error_of(
            &panel_of(kind, "reduce = \"last\"", ""),
            "The panel reduces no column to one number.",
        );
        assert_eq!(err, reduce_error(), "{kind}");
    }
    let err = error_of(
        &panel_of("grid", "reduce = \"last\"", ""),
        "A grid panel reads no field reduce.",
    );
    assert_eq!(err, grid_error("reduce"));
    for kind in REDUCE_KINDS {
        let dash = Dashboard::from_toml(&panel_of(kind, "reduce = \"last\"", ""))
            .unwrap_or_else(|e| panic!("A {kind} panel reads the step last. {e}"));
        assert_eq!(dash.panels[0].reduce, Some(Reduce::Last), "{kind}");
    }
}

/// A panel that states no step holds no step, and it uses the step `last`.
#[test]
fn a_panel_that_states_no_step_holds_none_and_uses_the_step_last() {
    for kind in ["timeseries", "stat", "row", "strip"] {
        let dash = Dashboard::from_toml(&panel_of(kind, "", ""))
            .unwrap_or_else(|e| panic!("The {kind} panel of the test must load. {e}"));
        assert_eq!(dash.panels[0].reduce, None, "{kind}");
        assert_eq!(dash.panels[0].reduce_in_effect(), Reduce::Last, "{kind}");
    }
}

/// The writer writes the step that the file states, and no step when the
/// file states none.
#[test]
fn the_writer_keeps_the_step_last_that_the_file_states() {
    let stated = Dashboard::from_toml(&panel_of("stat", "reduce = \"last\"", "")).unwrap();
    let written = stated.to_toml().unwrap();
    assert!(
        written.contains("reduce = \"last\""),
        "The writer must keep the step. {written}"
    );
    assert_eq!(Dashboard::from_toml(&written).unwrap(), stated);
    let plain = Dashboard::from_toml(&panel_of("stat", "", "")).unwrap();
    let written = plain.to_toml().unwrap();
    assert!(
        !written.contains("reduce"),
        "The writer must write no step. {written}"
    );
}

/// A row panel reads neither field, so the order of `min` and `max` means
/// nothing. The error of the field comes first, and the person removes both
/// fields in one step.
#[test]
fn a_row_with_a_min_above_its_max_returns_the_error_of_the_field_min() {
    let err = error_of(
        &panel_of("row", "min = 10.0\nmax = 5.0", ""),
        "A row panel reads neither field.",
    );
    assert_eq!(err, number_error("min"));
}

/// The same two fields on a panel that reads them keep the error of their
/// order.
#[test]
fn a_chart_with_a_min_above_its_max_keeps_the_error_of_the_order() {
    let err = error_of(
        &panel_of("timeseries", "min = 10.0\nmax = 5.0", ""),
        "The minimum must be smaller than the maximum.",
    );
    assert_eq!(
        err,
        format!("{NOT_CORRECT}panel \"load\" has min 10 and max 5; min must be smaller than max")
    );
}

/// The error of the field comes before the check of the name of the unit. It
/// also comes before the check of the fields of a count of bytes.
#[test]
fn a_row_with_a_wrong_unit_returns_the_error_of_the_field_unit() {
    for lines in ["unit = \"parsec\"", "unit = \"percent\"\nscale = \"si\""] {
        let err = error_of(&panel_of("row", lines, ""), "A row panel reads no unit.");
        assert_eq!(err, number_error("unit"), "{lines}");
    }
}

/// The check of each field of a number takes the fields in the order unit,
/// decimals, scale, short, bits, min, max, and then reduce.
#[test]
fn a_row_that_states_each_field_returns_the_error_of_the_first_field() {
    let all = "unit = \"bytes\"\ndecimals = 2\nscale = \"si\"\nshort = true\nbits = true\n\
               min = 0.0\nmax = 100.0\nreduce = \"max\"";
    assert_eq!(
        error_of(
            &panel_of("row", all, ""),
            "A row panel reads no such field."
        ),
        number_error("unit")
    );
    assert_eq!(
        error_of(
            &panel_of("row", "max = 100.0\nreduce = \"max\"", ""),
            "A row panel reads no such field."
        ),
        number_error("max")
    );
}

/// The new checks come before the check of the field `range_row` (ADR 0199),
/// the gradient, and the threshold (ADR 0200). The panel then returns the error
/// of the new field.
#[test]
fn a_new_field_returns_its_error_before_range_row_a_gradient_and_a_threshold() {
    for kind in NO_REDUCE_KINDS {
        let err = error_of(
            &panel_of(kind, "reduce = \"max\"\nrange_row = false", THRESHOLD),
            "The panel reads none of the three fields.",
        );
        assert_eq!(err, reduce_error(), "{kind}");
    }
    let err = error_of(
        &panel_of("row", "unit = \"percent\"\ngradient = true", THRESHOLD),
        "A row panel reads none of the three fields.",
    );
    assert_eq!(err, number_error("unit"));
}

/// The check of the targets of a row panel runs before each check of a field.
#[test]
fn a_row_with_a_target_and_a_unit_returns_the_error_of_the_target() {
    let text = panel_of("row", "unit = \"percent\"", "")
        + "[[panel.target]]\nsource = \"s\"\nexpr = \"cpu\"\n";
    assert_eq!(
        error_of(&text, "A row panel holds no target."),
        format!("{NOT_CORRECT}row \"load\" holds a target. A row panel shows no data")
    );
}
