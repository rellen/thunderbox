//! Tests of the field `max_percentile` of a panel and of a chart of a strip.
//!
//! The field sets the top of the axis of values of a chart to a percentile of
//! the values in the window. ADR 0157 in `docs/contributor/adr` records the
//! rules.

use super::*;

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `net`. The text `lines` holds more fields of the panel.
fn one_panel(kind: &str, lines: &str) -> String {
    format!(
        "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"{kind}\"\n\
         grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n{lines}\n\
         [[panel.target]]\nsource = \"s\"\nexpr = \"rx\"\n"
    )
}

/// Returns the text of a dashboard of one strip panel with the title `net`.
///
/// The panel holds the targets `rx` and `tx`, and two charts: `in` draws `rx`,
/// and `out` draws `tx`. The text `panel` holds more fields of the panel. The
/// texts `first` and `second` hold more fields of each chart.
fn strip(panel: &str, first: &str, second: &str) -> String {
    format!(
        "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"strip\"\n\
         grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n{panel}\n\
         [[panel.target]]\nname = \"rx\"\nsource = \"s\"\nexpr = \"rx\"\n\
         [[panel.target]]\nname = \"tx\"\nsource = \"s\"\nexpr = \"tx\"\n\
         [[panel.chart]]\ntitle = \"in\"\ntargets = [\"rx\"]\n{first}\n\
         [[panel.chart]]\ntitle = \"out\"\ntargets = [\"tx\"]\n{second}\n"
    )
}

/// Returns the text of the error that the reader returns for a dashboard.
fn error_of(text: &str) -> String {
    Dashboard::from_toml(text)
        .expect_err("The reader must return an error for this dashboard.")
        .to_string()
}

#[test]
fn a_time_series_panel_reads_the_field_max_percentile_and_writes_it_back() {
    for (text, want) in [("90", 90.0), ("99.5", 99.5), ("100", 100.0), ("0.1", 0.1)] {
        let dash = Dashboard::from_toml(&one_panel(
            "timeseries",
            &format!("max_percentile = {text}"),
        ))
        .expect("The reader must accept the field max_percentile.");
        assert_eq!(dash.panels[0].max_percentile, Some(want), "{text}");
        let written = dash.to_toml().unwrap();
        assert!(
            written.contains("max_percentile"),
            "The writer must write the field. {written}"
        );
        let round = Dashboard::from_toml(&written).unwrap();
        assert_eq!(round, dash, "The field must survive a round trip. {text}");
    }
}

#[test]
fn a_panel_that_states_no_max_percentile_writes_no_field() {
    let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
    assert_eq!(dash.panels[0].max_percentile, None);
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("max_percentile"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
}

#[test]
fn a_chart_of_a_strip_reads_the_field_max_percentile_and_writes_it_back() {
    let dash = Dashboard::from_toml(&strip("", "max_percentile = 90", ""))
        .expect("The reader must accept the field in a chart.");
    let panel = &dash.panels[0];
    assert_eq!(panel.charts[0].max_percentile, Some(90.0));
    assert_eq!(panel.charts[1].max_percentile, None);
    let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
    assert_eq!(round, dash, "The field must survive a round trip.");
}

#[test]
fn a_chart_of_a_strip_takes_the_max_percentile_of_the_panel_when_it_states_none() {
    let dash = Dashboard::from_toml(&strip("max_percentile = 90", "max_percentile = 75", ""))
        .expect("The reader must accept the field in a panel and in a chart.");
    let panel = &dash.panels[0];
    assert_eq!(panel.max_percentile, Some(90.0));
    assert_eq!(
        panel.charts[0].fields_in(panel).max_percentile,
        Some(75.0),
        "The field of the chart wins."
    );
    assert_eq!(
        panel.charts[1].fields_in(panel).max_percentile,
        Some(90.0),
        "A chart that states no field takes the field of the panel."
    );
}

#[test]
fn validate_returns_an_error_for_max_percentile_on_a_panel_that_draws_no_chart() {
    for kind in ["stat", "gauge", "bargauge", "table", "top"] {
        let error = error_of(&one_panel(kind, "max_percentile = 90"));
        assert_eq!(
            error,
            format!(
                "{NOT_CORRECT}panel \"net\" states the field max_percentile. Only a panel of \
                 the kind timeseries or strip reads that field"
            ),
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_max_percentile_on_a_grid_panel_and_on_a_row_panel() {
    let grid = "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"grid\"\nby = \"core\"\n\
                grid = { x = 0, y = 0, w = 12, h = 8 }\nmax_percentile = 90\n\
                [[panel.target]]\nname = \"load\"\nsource = \"s\"\nexpr = \"rx\"\n\
                [[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\n";
    assert_eq!(
        error_of(grid),
        format!(
            "{NOT_CORRECT}panel \"net\" states the field max_percentile. Only a panel of the \
             kind timeseries or strip reads that field"
        )
    );
    let row = "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"row\"\n\
               grid = { x = 0, y = 0, w = 24, h = 1 }\nmax_percentile = 90\n";
    assert_eq!(
        error_of(row),
        format!(
            "{NOT_CORRECT}panel \"net\" states the field max_percentile. Only a panel of the \
             kind timeseries or strip reads that field"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_max_percentile_outside_the_range() {
    for (text, shown) in [
        ("0", "0"),
        ("-5", "-5"),
        ("100.5", "100.5"),
        ("150", "150"),
        ("nan", "NaN"),
        ("inf", "inf"),
    ] {
        for kind in ["timeseries", "strip"] {
            let text_of = if kind == "strip" {
                strip(&format!("max_percentile = {text}"), "", "")
            } else {
                one_panel(kind, &format!("max_percentile = {text}"))
            };
            assert_eq!(
                error_of(&text_of),
                format!(
                    "{NOT_CORRECT}panel \"net\" states max_percentile = {shown}. The value must \
                     be more than 0 and not more than 100"
                ),
                "{kind} {text}"
            );
        }
    }
}

#[test]
fn validate_accepts_a_max_percentile_at_each_end_of_the_range() {
    for text in ["0.001", "1", "50", "99.99", "100"] {
        Dashboard::from_toml(&one_panel(
            "timeseries",
            &format!("max_percentile = {text}"),
        ))
        .unwrap_or_else(|error| panic!("The reader must accept {text}. {error}"));
    }
}

#[test]
fn validate_returns_an_error_for_a_time_series_panel_with_max_and_max_percentile() {
    let error = error_of(&one_panel("timeseries", "max = 100\nmax_percentile = 90"));
    assert_eq!(
        error,
        format!(
            "{NOT_CORRECT}panel \"net\" states the fields max and max_percentile. Only one of \
             the two can set the top of the axis of values"
        )
    );
    for lines in [
        "min = 0\nmax_percentile = 90",
        "max = 100",
        "max_percentile = 90",
    ] {
        Dashboard::from_toml(&one_panel("timeseries", lines))
            .unwrap_or_else(|error| panic!("The reader must accept {lines}. {error}"));
    }
}

#[test]
fn validate_accepts_max_percentile_with_each_other_field_of_a_chart() {
    let lines = [
        "axis = \"inside\"",
        "value_labels = \"left\"",
        "step = \"round\"",
        "min = 0",
        "unit = \"bytes/s\"\nshort = true",
        "gradient = true",
        "stack_series = true",
        "marker = \"line\"",
    ];
    for line in lines {
        Dashboard::from_toml(&one_panel(
            "timeseries",
            &format!("max_percentile = 90\n{line}"),
        ))
        .unwrap_or_else(|error| panic!("The field accepts {line}. {error}"));
    }
}

#[test]
fn validate_accepts_max_percentile_on_a_diverging_chart() {
    let text = format!(
        "{}[[panel.target]]\nsource = \"s\"\nexpr = \"tx\"\nbelow = true\n",
        one_panel("timeseries", "max_percentile = 90")
    );
    Dashboard::from_toml(&text)
        .unwrap_or_else(|error| panic!("A diverging chart accepts the field. {error}"));
}

#[test]
fn validate_returns_an_error_for_a_chart_of_a_strip_with_a_max_percentile_outside_the_range() {
    for (text, shown) in [("0", "0"), ("101", "101"), ("-1", "-1")] {
        let error = error_of(&strip("", "", &format!("max_percentile = {text}")));
        assert_eq!(
            error,
            format!(
                "{NOT_CORRECT}chart 2 of panel \"net\" states max_percentile = {shown}. The \
                 value must be more than 0 and not more than 100"
            ),
            "{text}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_chart_of_a_strip_that_has_a_max_and_a_max_percentile() {
    let expected = format!(
        "{NOT_CORRECT}chart 1 of panel \"net\" has a max and a max_percentile. Only one of the \
         two can set the top of the axis of values"
    );
    // The chart states both, the chart states one and the panel states the
    // other, and the panel states both.
    for (panel, first) in [
        ("", "max = 100\nmax_percentile = 90"),
        ("max_percentile = 90", "max = 100"),
        ("max = 100", "max_percentile = 90"),
        ("max = 100\nmax_percentile = 90", ""),
    ] {
        assert_eq!(
            error_of(&strip(panel, first, "")),
            expected,
            "{panel} and {first}"
        );
    }
    // Each chart has one of the two.
    Dashboard::from_toml(&strip("", "max = 100", "max_percentile = 90"))
        .unwrap_or_else(|error| panic!("Each chart can have one of the two. {error}"));
}
