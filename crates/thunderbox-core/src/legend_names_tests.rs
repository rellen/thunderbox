//! Tests of the list of names in the field `legend` of a target.
//!
//! A target states one name, or a list of names from the longest to the
//! shortest. ADR 0165 in `docs/contributor/adr` records the rules.

use super::*;

/// Returns the text of a dashboard of one time series panel with the title
/// `cpu`. Its one target holds the line `line`.
fn one_target(line: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "cpu"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.target]]
source = "machine"
expr = "cpu.system"
{line}
"#
    )
}

/// Returns the list of names of the first target of the dashboard.
fn names_of(dash: &Dashboard) -> Option<Vec<&str>> {
    dash.panels[0].targets[0]
        .legend
        .as_ref()
        .map(|names| names.iter().map(String::as_str).collect())
}

/// Returns the error that the reader returns for the text of the dashboard.
fn error_of(text: &str) -> String {
    Dashboard::from_toml(text)
        .expect_err("The reader must reject the dashboard.")
        .to_string()
}

#[test]
fn a_target_reads_a_list_of_legend_names_and_writes_it_back() {
    let dash = Dashboard::from_toml(&one_target(r#"legend = ["system", "sys", "s"]"#))
        .expect("The reader must accept a list of names.");
    assert_eq!(names_of(&dash), Some(vec!["system", "sys", "s"]));
    let written = dash.to_toml().unwrap();
    assert!(
        written.contains("legend = [\n    \"system\",\n    \"sys\",\n    \"s\",\n]"),
        "The writer writes a list of three names as a list, one name in each line. {written}"
    );
    assert_eq!(Dashboard::from_toml(&written).unwrap(), dash);
}

#[test]
fn a_target_that_states_one_text_holds_a_list_of_one_name() {
    let dash = Dashboard::from_toml(&one_target(r#"legend = "user""#))
        .expect("The reader must accept one text.");
    assert_eq!(names_of(&dash), Some(vec!["user"]));
    let written = dash.to_toml().unwrap();
    assert!(
        written.contains(r#"legend = "user""#),
        "The writer writes one text back. {written}"
    );
    assert_eq!(Dashboard::from_toml(&written).unwrap(), dash);
}

#[test]
fn the_writer_writes_a_list_of_one_name_as_one_text() {
    let dash = Dashboard::from_toml(&one_target(r#"legend = ["user"]"#))
        .expect("The reader must accept a list of one name.");
    assert_eq!(names_of(&dash), Some(vec!["user"]));
    let written = dash.to_toml().unwrap();
    assert!(
        written.contains(r#"legend = "user""#) && !written.contains("legend = ["),
        "The writer writes a list of one name as one text. {written}"
    );
    assert_eq!(
        Dashboard::from_toml(&written).unwrap(),
        Dashboard::from_toml(&one_target(r#"legend = "user""#)).unwrap(),
        "A list of one name and one text state the same dashboard."
    );
}

#[test]
fn a_target_that_states_no_legend_holds_none_and_the_writer_leaves_the_field_out() {
    let dash = Dashboard::from_toml(&one_target("")).unwrap();
    assert_eq!(names_of(&dash), None);
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("legend"),
        "The writer leaves out a field that the target does not state. {written}"
    );
}

#[test]
fn each_name_of_the_list_can_be_a_pattern() {
    let dash = Dashboard::from_toml(&one_target(r#"legend = ["core {{core}}", "C{{core}}"]"#))
        .expect("The reader must accept a list of patterns.");
    assert_eq!(names_of(&dash), Some(vec!["core {{core}}", "C{{core}}"]));
}

#[test]
fn validate_returns_an_error_for_an_empty_list_of_legend_names() {
    assert_eq!(
        error_of(&one_target("legend = []")),
        "The dashboard is not correct. panel \"cpu\" states the field legend of a target as \
         an empty list. The list needs one name or more"
    );
}

#[test]
fn validate_returns_an_error_for_an_empty_legend_name() {
    for list in [
        r#""""#,
        r#""  ""#,
        r#"["", "s"]"#,
        r#"["system", ""]"#,
        r#"["system", " ", "s"]"#,
    ] {
        assert_eq!(
            error_of(&one_target(&format!("legend = {list}"))),
            "The dashboard is not correct. panel \"cpu\" states an empty name in the field \
             legend of a target",
            "{list}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_legend_names_that_do_not_get_shorter() {
    for (list, first, second) in [
        (r#"["sys", "usr"]"#, "sys", "usr"),
        (r#"["s", "sys"]"#, "s", "sys"),
        (r#"["system", "sys", "usr"]"#, "sys", "usr"),
        (r#"["system", "system"]"#, "system", "system"),
    ] {
        assert_eq!(
            error_of(&one_target(&format!("legend = {list}"))),
            format!(
                "The dashboard is not correct. panel \"cpu\" states the legend names \
                 {first:?} and {second:?} in this order. Each name of the list must take \
                 fewer cells than the name before it"
            ),
            "{list}"
        );
    }
}

#[test]
fn validate_measures_each_legend_name_in_cells_and_not_in_characters() {
    // The first name holds 3 characters in 6 cells, and the second name holds
    // 3 characters in 3 cells.
    Dashboard::from_toml(&one_target(r#"legend = ["メモリ", "mem"]"#))
        .expect("The second name takes fewer cells.");
    // Both names take 2 cells. The second name holds fewer characters.
    assert_eq!(
        error_of(&one_target(r#"legend = ["ab", "中"]"#)),
        "The dashboard is not correct. panel \"cpu\" states the legend names \"ab\" and \
         \"中\" in this order. Each name of the list must take fewer cells than the name \
         before it"
    );
}

#[test]
fn validate_accepts_the_triangles_as_the_shorter_names_of_in_and_out() {
    for list in [r#"["in", "▼"]"#, r#"["out", "▲"]"#] {
        Dashboard::from_toml(&one_target(&format!("legend = {list}")))
            .expect("A triangle takes one cell, and the name before it takes more.");
    }
}

#[test]
fn the_reader_rejects_a_legend_that_is_not_a_text_or_a_list_of_texts() {
    for value in ["3", "[\"in\", 3]", "{ name = \"in\" }"] {
        let err = error_of(&one_target(&format!("legend = {value}")));
        assert!(
            err.starts_with("The dashboard is not valid TOML."),
            "The fault belongs to the first step. {value} {err}"
        );
    }
    let err = error_of(&one_target("legend = 3"));
    assert!(
        err.contains("a name, or a list of names from the longest to the shortest"),
        "The message must state what the field takes. {err}"
    );
}
