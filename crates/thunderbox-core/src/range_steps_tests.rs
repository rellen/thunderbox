//! Tests of the field `range_steps` of a dashboard.
//!
//! The field states the steps of the width that the keys `-` and `+` move the
//! time range along. ADR 0190 in `docs/contributor/adr` records the rules.

use super::*;

/// Returns the text of a dashboard that holds the line `line` at the top level.
fn steps_dashboard(line: &str) -> String {
    format!(
        "title = \"x\"\n{line}\n[[panel]]\ntitle = \"p\"\nkind = \"timeseries\"\n\
         grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n"
    )
}

/// Returns the text of the error for a dashboard that holds the line `line`.
fn error_of(line: &str) -> String {
    Dashboard::from_toml(&steps_dashboard(line))
        .expect_err("The reader must reject the field.")
        .to_string()
}

#[test]
fn a_dashboard_that_states_no_field_takes_the_default_steps() {
    let dash = Dashboard::from_toml(&steps_dashboard("")).expect("The dashboard is correct.");
    assert_eq!(dash.range_steps, None);
    assert_eq!(dash.range_steps_in_effect(), &RangeSteps::Default);
}

#[test]
fn the_reader_reads_each_name_and_a_list() {
    for (line, want) in [
        ("range_steps = \"default\"", RangeSteps::Default),
        ("range_steps = \"powers_of_two\"", RangeSteps::PowersOfTwo),
        (
            "range_steps = [\"1m\", \"5m\", \"1h\"]",
            RangeSteps::List(vec![60_000, 300_000, 3_600_000]),
        ),
    ] {
        let dash = Dashboard::from_toml(&steps_dashboard(line)).expect("The field is correct.");
        assert_eq!(dash.range_steps.as_ref(), Some(&want), "{line}");
        assert_eq!(dash.range_steps_in_effect(), &want, "{line}");
    }
}

#[test]
fn a_dashboard_written_and_read_again_keeps_the_field() {
    for (line, written) in [
        ("range_steps = \"default\"", "range_steps = \"default\""),
        (
            "range_steps = \"powers_of_two\"",
            "range_steps = \"powers_of_two\"",
        ),
        (
            "range_steps = [\"90s\", \"5m\", \"60m\"]",
            "range_steps = [\n    \"90s\",\n    \"5m\",\n    \"1h\",\n]",
        ),
    ] {
        let dash = Dashboard::from_toml(&steps_dashboard(line)).expect("The field is correct.");
        let text = dash.to_toml().expect("The dashboard can be written.");
        assert!(
            text.contains(written),
            "The text must hold {written}. {text}"
        );
        let back = Dashboard::from_toml(&text).expect("The written text can be read.");
        assert_eq!(back, dash, "{text}");
    }
}

#[test]
fn a_dashboard_that_states_no_field_writes_no_field() {
    let dash = Dashboard::from_toml(&steps_dashboard("")).expect("The dashboard is correct.");
    let text = dash.to_toml().expect("The dashboard can be written.");
    assert!(!text.contains("range_steps"), "{text}");
}

#[test]
fn validate_returns_the_text_of_each_fault_of_a_list() {
    for (line, reason) in [
        (
            "range_steps = []",
            "The list holds no width. The list must hold one width or more.",
        ),
        (
            "range_steps = [\"0m\"]",
            "The width 0ms is narrower than 1 second. Each width must be 1 second or more.",
        ),
        (
            "range_steps = [\"500ms\", \"1m\"]",
            "The width 500ms is narrower than 1 second. Each width must be 1 second or more.",
        ),
        (
            "range_steps = [\"1m\", \"3651d\"]",
            "The width 3651d is wider than 3650 days. Each width must be 3650 days or less.",
        ),
        (
            "range_steps = [\"1m\", \"60m\", \"1h\"]",
            "The width 1h appears two times. Each width must appear one time only.",
        ),
        (
            "range_steps = [\"5m\", \"1m\"]",
            "The width 1m follows the width 5m. The widths must go from the narrowest to the \
             widest.",
        ),
    ] {
        assert_eq!(
            error_of(line),
            format!("The dashboard is not correct. The field range_steps is wrong. {reason}"),
            "{line}"
        );
    }
}

/// A program can build a dashboard with no file. `validate` then checks the
/// list that the program states.
#[test]
fn validate_checks_a_list_that_a_program_builds() {
    let dash = Dashboard {
        title: "x".to_string(),
        range_steps: Some(RangeSteps::List(Vec::new())),
        ..Dashboard::default()
    };
    assert!(dash.validate().is_err());
}

#[test]
fn the_reader_names_the_known_names_for_an_unknown_name() {
    let err = error_of("range_steps = \"fibonacci\"");
    assert!(err.starts_with("The dashboard is not valid TOML."), "{err}");
    assert!(
        err.contains(
            "The name \"fibonacci\" is not a name of a set of steps. Use the name \"default\", \
             the name \"powers_of_two\", or a list of widths such as [\"1m\", \"5m\", \"1h\"]."
        ),
        "{err}"
    );
}

#[test]
fn the_reader_rejects_a_width_that_it_cannot_read() {
    let err = error_of("range_steps = [\"1m\", \"1.5h\"]");
    assert!(err.starts_with("The dashboard is not valid TOML."), "{err}");
    assert!(
        err.contains(
            "The time value \"1.5h\" is not correct. The unit \".5h\" is not known. The known \
             units are ms, s, m, h, d, and w."
        ),
        "{err}"
    );
}

#[test]
fn the_reader_rejects_a_value_of_another_type() {
    for line in [
        "range_steps = 5",
        "range_steps = [60]",
        "range_steps = { a = 1 }",
    ] {
        let err = error_of(line);
        assert!(
            err.starts_with("The dashboard is not valid TOML."),
            "{line} {err}"
        );
    }
    let err = error_of("range_steps = 5");
    assert!(
        err.contains("the name \"default\", the name \"powers_of_two\", or a list of widths"),
        "{err}"
    );
}
