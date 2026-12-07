//! Tests of the field `label_width` of a time series panel and of a strip
//! panel.
//!
//! The field states the width of the label column of a chart, as a count of
//! cells. ADR 0161 in `docs/contributor/adr` records the rules.

use super::*;

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `net`. The text `lines` holds more fields of the panel.
fn one_panel(kind: &str, lines: &str) -> String {
    format!(
        "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"{kind}\"\n\
         grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n{lines}\n\
         [[panel.target]]\nname = \"rx\"\nsource = \"s\"\nexpr = \"rx\"\n"
    )
}

/// Returns the text of a dashboard of one strip panel with the title `net`
/// and one chart. The text `panel` holds more fields of the panel, and the
/// text `chart` holds more fields of the chart.
fn strip(panel: &str, chart: &str) -> String {
    format!(
        "{}[[panel.chart]]\ntitle = \"in\"\ntargets = [\"rx\"]\n{chart}\n",
        one_panel("strip", panel)
    )
}

/// Returns the text of the error that the reader returns for a dashboard.
fn error_of(text: &str) -> String {
    Dashboard::from_toml(text)
        .expect_err("The reader must return an error for this dashboard.")
        .to_string()
}

#[test]
fn a_time_series_panel_and_a_strip_panel_read_the_field_label_width_and_write_it_back() {
    for (text, want) in [("1", 1), ("5", 5), ("32", 32)] {
        for dashboard in [
            one_panel("timeseries", &format!("label_width = {text}")),
            strip(&format!("label_width = {text}"), ""),
        ] {
            let dash = Dashboard::from_toml(&dashboard)
                .expect("The reader must accept the field label_width.");
            assert_eq!(dash.panels[0].label_width, Some(want), "{dashboard}");
            let written = dash.to_toml().expect("The dashboard must write.");
            assert!(
                written.contains(&format!("label_width = {text}")),
                "The writer must write the field. {written}"
            );
            let round = Dashboard::from_toml(&written).expect("The text must load again.");
            assert_eq!(round, dash, "The field must survive a round trip. {text}");
        }
    }
}

#[test]
fn a_panel_that_states_no_label_width_writes_no_field() {
    let dash = Dashboard::from_toml(&one_panel("timeseries", "")).expect("The text must load.");
    assert_eq!(dash.panels[0].label_width, None);
    let written = dash.to_toml().expect("The dashboard must write.");
    assert!(
        !written.contains("label_width"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
}

#[test]
fn validate_returns_an_error_for_label_width_on_a_panel_that_draws_no_chart() {
    for kind in ["stat", "gauge", "bargauge", "table", "top"] {
        assert_eq!(
            error_of(&one_panel(kind, "label_width = 5")),
            format!(
                "{NOT_CORRECT}panel \"net\" states the field label_width. Only a panel of \
                 the kind timeseries or strip reads that field"
            ),
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_label_width_outside_the_range() {
    for value in [0, 33, 200] {
        for dashboard in [
            one_panel("timeseries", &format!("label_width = {value}")),
            strip(&format!("label_width = {value}"), ""),
        ] {
            assert_eq!(
                error_of(&dashboard),
                format!(
                    "{NOT_CORRECT}panel \"net\" states label_width = {value}. The value must \
                     be a whole number from 1 to 32"
                ),
                "{dashboard}"
            );
        }
    }
}

/// The field holds a whole number of cells that is not negative. The reader of
/// the file returns its own error for a negative number and for a fraction.
/// That error names the field and the value.
#[test]
fn the_reader_returns_an_error_for_a_negative_label_width_and_for_a_fraction() {
    for value in ["-1", "4.5"] {
        let error = error_of(&one_panel("timeseries", &format!("label_width = {value}")));
        assert!(
            error.contains("label_width") && error.contains(value),
            "The error must name the field and the value. {error}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_label_width_on_a_chart_with_the_axis_inside() {
    for (kind, form) in [
        ("timeseries", "inside"),
        ("timeseries", "inside right"),
        ("strip", "inside"),
    ] {
        let lines = format!("label_width = 5\naxis = \"{form}\"");
        let dashboard = if kind == "strip" {
            strip(&lines, "")
        } else {
            one_panel(kind, &lines)
        };
        assert_eq!(
            error_of(&dashboard),
            format!(
                "{NOT_CORRECT}panel \"net\" states the field label_width, and its axis is \
                 inside the chart. Such a chart has no label column"
            ),
            "{kind} {form}"
        );
    }
    Dashboard::from_toml(&one_panel("timeseries", "label_width = 5\naxis = \"full\""))
        .expect("The form full holds a label column.");
}

/// The charts of a strip share one label column, so a chart states no width
/// of its own.
#[test]
fn the_reader_returns_an_error_for_label_width_in_a_chart_of_a_strip() {
    let error = error_of(&strip("", "label_width = 5"));
    assert!(
        error.contains("label_width"),
        "The error must name the field. {error}"
    );
}
