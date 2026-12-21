//! Tests of the field `ranges` of a table panel and a top panel, and of the
//! fields `min` and `max` on those two kinds.
//!
//! The field `ranges` gives the range of the gradient for each named column.
//! On a table panel and a top panel the fields `min`, `max`, and `ranges` set
//! the range of the gradient alone. `Dashboard::validate` therefore returns an
//! error for each of them on such a panel with no gradient. ADR 0208 in
//! `docs/contributor/adr` records the rules and the order of the checks.

use super::*;

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// The two kinds of panel that read the field `ranges`.
const SHEET_KINDS: [&str; 2] = ["table", "top"];

/// Each kind of panel that reads no field `ranges`.
const OTHER_KINDS: [&str; 7] = [
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "strip",
    "row",
    "grid",
];

/// One line that states a range for the columns `cpu` and `MemB`.
const RANGES: &str = "ranges = { cpu = [0, 100], MemB = [0, 4000000000] }";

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
        "row" => ("{ x = 0, y = 0, w = 24, h = 1 }", ""),
        "grid" => ("{ x = 0, y = 0, w = 24, h = 4 }", "by = \"core\"\n"),
        _ => ("{ x = 0, y = 0, w = 12, h = 8 }", ""),
    };
    let after = match kind {
        "row" => "",
        "grid" => {
            "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"cpu.cores\"\n\
             [[panel.part]]\nkind = \"value\"\ntarget = \"a\"\n"
        }
        "strip" => {
            "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"cpu\"\n\
             [[panel.chart]]\ntitle = \"c\"\ntargets = [\"a\"]\n"
        }
        _ => "[[panel.target]]\nname = \"a\"\nsource = \"s\"\nexpr = \"processes\"\n",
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

/// The text of the error for the field `ranges` on a kind that reads no such
/// field.
fn kind_error() -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the field ranges. Only a panel of the kind table \
         or top reads that field"
    )
}

/// The text of the error for the field `min`, `max`, or `ranges` on a table
/// panel or a top panel with no gradient.
fn no_gradient_error(field: &str) -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the field {field}, and it states no gradient. A \
         panel of the kind table or top reads that field for the range of the gradient alone"
    )
}

/// The text of the error for a range whose first number is not smaller than
/// its second number.
fn order_error(range: &str, column: &str) -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the range {range} for the column \"{column}\". The \
         first number must be smaller than the second number"
    )
}

/// The text of the error for a range that holds a number that is not finite.
fn finite_error(range: &str, column: &str) -> String {
    format!(
        "{NOT_CORRECT}panel \"load\" states the range {range} for the column \"{column}\". Each \
         number of a range must be finite"
    )
}

#[test]
fn a_table_panel_and_a_top_panel_read_the_field_ranges_and_keep_it_in_a_round_trip() {
    for kind in SHEET_KINDS {
        let text = panel_of(kind, &format!("gradient = true\n{RANGES}"), "");
        let dash = Dashboard::from_toml(&text)
            .unwrap_or_else(|e| panic!("A {kind} panel reads the field ranges. {e}"));
        let ranges = &dash.panels[0].ranges;
        assert_eq!(ranges.len(), 2, "{kind}");
        assert_eq!(ranges.get("cpu"), Some(&[0.0, 100.0]), "{kind}");
        assert_eq!(ranges.get("MemB"), Some(&[0.0, 4_000_000_000.0]), "{kind}");
        let written = dash.to_toml().unwrap();
        assert!(written.contains("ranges"), "{kind}: {written}");
        assert_eq!(Dashboard::from_toml(&written).unwrap(), dash, "{kind}");
    }
}

#[test]
fn a_panel_that_states_no_ranges_holds_an_empty_table_and_writes_no_field() {
    let dash = Dashboard::from_toml(&panel_of("table", "gradient = true", "")).unwrap();
    assert!(dash.panels[0].ranges.is_empty());
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("ranges"),
        "The writer must write no field ranges. {written}"
    );
}

#[test]
fn each_kind_that_draws_no_column_returns_an_error_for_ranges() {
    for kind in OTHER_KINDS {
        let err = error_of(
            &panel_of(kind, RANGES, ""),
            "Only a table panel and a top panel read the field ranges.",
        );
        assert_eq!(err, kind_error(), "{kind}");
    }
}

#[test]
fn a_range_whose_first_number_is_not_smaller_than_its_second_returns_an_error() {
    for kind in SHEET_KINDS {
        for (line, range) in [
            ("ranges = { cpu = [100, 0] }", "[100, 0]"),
            ("ranges = { cpu = [5.5, 5.5] }", "[5.5, 5.5]"),
        ] {
            let err = error_of(
                &panel_of(kind, &format!("gradient = true\n{line}"), ""),
                "The first number of a range must be smaller than the second number.",
            );
            assert_eq!(err, order_error(range, "cpu"), "{kind}: {line}");
        }
    }
}

#[test]
fn a_range_with_a_number_that_is_not_finite_returns_an_error() {
    for kind in SHEET_KINDS {
        for (line, range) in [
            ("ranges = { cpu = [nan, 100] }", "[NaN, 100]"),
            ("ranges = { cpu = [0, inf] }", "[0, inf]"),
            ("ranges = { cpu = [-inf, 0] }", "[-inf, 0]"),
        ] {
            let err = error_of(
                &panel_of(kind, &format!("gradient = true\n{line}"), ""),
                "Each number of a range must be finite.",
            );
            assert_eq!(err, finite_error(range, "cpu"), "{kind}: {line}");
        }
    }
}

#[test]
fn a_range_for_a_column_with_an_empty_name_returns_an_error() {
    for kind in SHEET_KINDS {
        for line in ["ranges = { \"\" = [0, 1] }", "ranges = { \" \" = [0, 1] }"] {
            let err = error_of(
                &panel_of(kind, &format!("gradient = true\n{line}"), ""),
                "A range names a column by its header.",
            );
            assert_eq!(
                err,
                format!(
                    "{NOT_CORRECT}panel \"load\" states a range for a column with an empty name"
                ),
                "{kind}: {line}"
            );
        }
    }
}

/// The headers are known only while the program runs, so a name that no
/// column shows has no effect, as for the field `left`.
#[test]
fn a_range_for_a_header_that_no_column_shows_loads() {
    for kind in SHEET_KINDS {
        let text = panel_of(kind, "gradient = true\nranges = { nothing = [0, 1] }", "");
        Dashboard::from_toml(&text)
            .unwrap_or_else(|e| panic!("A {kind} panel accepts any header. {e}"));
    }
}

/// On a table panel and a top panel the three fields set the range of the
/// gradient alone. A panel with no gradient would ignore them.
#[test]
fn a_table_or_a_top_panel_with_no_gradient_returns_an_error_for_min_max_and_ranges() {
    for kind in SHEET_KINDS {
        for (field, line) in [
            ("min", "min = 0.0"),
            ("max", "max = 100.0"),
            ("ranges", RANGES),
        ] {
            let err = error_of(
                &panel_of(kind, line, ""),
                "The field sets the range of a gradient alone.",
            );
            assert_eq!(err, no_gradient_error(field), "{kind}: {field}");
        }
    }
}

#[test]
fn a_table_or_a_top_panel_with_a_gradient_loads_min_max_and_ranges() {
    for kind in SHEET_KINDS {
        let text = panel_of(
            kind,
            &format!("gradient = true\nmin = 0.0\nmax = 100.0\n{RANGES}"),
            "",
        );
        let dash = Dashboard::from_toml(&text).unwrap_or_else(|e| {
            panic!("A {kind} panel with a gradient reads the three fields. {e}")
        });
        assert_eq!(dash.panels[0].min, Some(0.0), "{kind}");
        assert_eq!(dash.panels[0].max, Some(100.0), "{kind}");
    }
}

/// A threshold is not a gradient. A table panel that states a threshold and
/// `min` still returns the error of the field `min`.
#[test]
fn a_threshold_does_not_take_the_place_of_a_gradient() {
    for kind in SHEET_KINDS {
        let err = error_of(
            &panel_of(kind, "min = 0.0", THRESHOLD),
            "A threshold reads no range.",
        );
        assert_eq!(err, no_gradient_error("min"), "{kind}");
    }
}

/// The checks of a panel with no gradient take the fields in the order `min`,
/// `max`, and then `ranges`.
#[test]
fn the_checks_of_a_panel_with_no_gradient_take_the_order_min_max_and_ranges() {
    for kind in SHEET_KINDS {
        let all = format!("min = 0.0\nmax = 100.0\n{RANGES}");
        assert_eq!(
            error_of(&panel_of(kind, &all, ""), "The panel states no gradient."),
            no_gradient_error("min"),
            "{kind}"
        );
        let two = format!("max = 100.0\n{RANGES}");
        assert_eq!(
            error_of(&panel_of(kind, &two, ""), "The panel states no gradient."),
            no_gradient_error("max"),
            "{kind}"
        );
    }
}

/// The error of a panel with no gradient comes before the check of the order
/// of `min` and `max`. It also comes before each check of an entry of
/// `ranges`. The person then adds a gradient or removes the fields in one
/// step.
#[test]
fn a_panel_with_no_gradient_returns_that_error_before_the_order_of_its_numbers() {
    for kind in SHEET_KINDS {
        assert_eq!(
            error_of(
                &panel_of(kind, "min = 10.0\nmax = 5.0", ""),
                "The panel states no gradient."
            ),
            no_gradient_error("min"),
            "{kind}"
        );
        for line in [
            "ranges = { cpu = [100, 0] }",
            "ranges = { cpu = [nan, 1] }",
            "ranges = { \"\" = [0, 1] }",
        ] {
            assert_eq!(
                error_of(&panel_of(kind, line, ""), "The panel states no gradient."),
                no_gradient_error("ranges"),
                "{kind}: {line}"
            );
        }
    }
}

/// A panel with a gradient keeps the error of the order of `min` and `max`.
/// That check comes before the checks of the entries of `ranges`.
#[test]
fn a_panel_with_a_gradient_returns_the_error_of_min_and_max_before_a_wrong_range() {
    for kind in SHEET_KINDS {
        let text = panel_of(
            kind,
            "gradient = true\nmin = 10.0\nmax = 5.0\nranges = { cpu = [100, 0] }",
            "",
        );
        assert_eq!(
            error_of(&text, "The minimum must be smaller than the maximum."),
            format!(
                "{NOT_CORRECT}panel \"load\" has min 10 and max 5; min must be smaller than max"
            ),
            "{kind}"
        );
    }
}

/// A name that is empty comes before the order of the numbers of its range.
#[test]
fn a_range_with_an_empty_name_returns_that_error_before_the_order_of_its_numbers() {
    let text = panel_of("table", "gradient = true\nranges = { \"\" = [5, 1] }", "");
    assert_eq!(
        error_of(&text, "A range names a column by its header."),
        format!("{NOT_CORRECT}panel \"load\" states a range for a column with an empty name")
    );
}

/// A row panel reads no field of a number (ADR 0205 in docs/contributor/adr).
/// That check comes first, so a row panel that states `min` and `ranges`
/// returns the error of the field `min`.
#[test]
fn a_row_with_min_and_ranges_returns_the_error_of_the_field_min() {
    let err = error_of(
        &panel_of("row", &format!("min = 0.0\n{RANGES}"), ""),
        "A row panel reads no field of a number.",
    );
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"load\" states the field min. Only a panel of the kind \
             timeseries, stat, gauge, bargauge, table, top, or strip reads that field"
        )
    );
}

/// The check of the field `reduce` (ADR 0205 in docs/contributor/adr) comes
/// before the checks of this record.
#[test]
fn the_error_of_reduce_comes_before_each_error_of_ranges() {
    let reduce = format!(
        "{NOT_CORRECT}panel \"load\" states the field reduce. Only a panel of the kind stat, \
         gauge, or bargauge reads that field"
    );
    for kind in ["timeseries", "table", "top"] {
        let err = error_of(
            &panel_of(kind, &format!("reduce = \"max\"\n{RANGES}"), ""),
            "The panel reduces no column to one number.",
        );
        assert_eq!(err, reduce, "{kind}");
    }
}

/// The checks of this record come before the checks of the field `range_row`
/// (ADR 0199), of the gradient, and of the threshold (ADR 0200). The panel
/// then returns the error of the field `ranges`.
#[test]
fn the_error_of_ranges_comes_before_range_row_a_gradient_and_a_threshold() {
    for kind in ["timeseries", "stat", "bargauge", "strip"] {
        let err = error_of(
            &panel_of(kind, &format!("{RANGES}\nrange_row = false"), THRESHOLD),
            "The panel reads none of the three fields.",
        );
        assert_eq!(err, kind_error(), "{kind}");
    }
    let err = error_of(
        &panel_of("row", &format!("{RANGES}\ngradient = true"), ""),
        "A row panel reads neither field.",
    );
    assert_eq!(err, kind_error());
    let err = error_of(
        &panel_of("grid", &format!("{RANGES}\ngradient = true"), ""),
        "A grid panel reads neither field on the panel itself.",
    );
    assert_eq!(err, kind_error());
}

/// A table panel or a top panel with no gradient and with `range_row` returns
/// the error of the field `min`, because that check comes first.
#[test]
fn a_panel_with_no_gradient_returns_the_error_of_min_before_range_row() {
    for kind in SHEET_KINDS {
        let err = error_of(
            &panel_of(kind, "min = 0.0\nrange_row = false", ""),
            "The panel states no gradient.",
        );
        assert_eq!(err, no_gradient_error("min"), "{kind}");
    }
}
