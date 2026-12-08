//! Tests of the field `legend` of a panel.
//!
//! The field states the place of the legend of a chart: a box in the plot,
//! the top border of the panel, or no legend. ADR 0159 in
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
fn a_time_series_panel_reads_each_text_of_the_field_legend_and_writes_it_back() {
    for (text, want) in [
        ("box", ChartLegend::Box),
        ("border", ChartLegend::Border),
        ("none", ChartLegend::None),
    ] {
        let dash = Dashboard::from_toml(&one_panel("timeseries", &format!("legend = \"{text}\"")))
            .expect("The reader must accept the field legend.");
        assert_eq!(dash.panels[0].legend, Some(want), "{text}");
        let written = dash.to_toml().unwrap();
        assert!(
            written.contains(&format!("legend = \"{text}\"")),
            "The writer must write the text {text}. {written}"
        );
        let round = Dashboard::from_toml(&written).unwrap();
        assert_eq!(round, dash, "The field must survive a round trip.");
    }
}

#[test]
fn a_panel_that_states_no_legend_writes_no_field_and_takes_the_box() {
    let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
    assert_eq!(dash.panels[0].legend, None);
    assert_eq!(
        dash.panels[0].legend.unwrap_or_default(),
        ChartLegend::Box,
        "A panel that states no legend draws the box of today."
    );
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("legend"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
}

#[test]
fn the_field_legend_of_a_panel_and_the_field_legend_of_a_target_are_two_fields() {
    let text = r#"
title = "x"
[[panel]]
title = "network"
kind = "timeseries"
legend = "border"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "machine"
expr = "network.rx"
legend = "in"
"#;
    let dash = Dashboard::from_toml(text).expect("The reader must accept both fields.");
    assert_eq!(dash.panels[0].legend, Some(ChartLegend::Border));
    assert_eq!(
        dash.panels[0].targets[0].legend.as_deref(),
        Some(&["in".to_string()][..])
    );
}

#[test]
fn the_reader_rejects_a_text_of_legend_that_is_not_one_of_the_three_texts() {
    for text in ["top", "Border", ""] {
        let err = Dashboard::from_toml(&one_panel("timeseries", &format!("legend = \"{text}\"")))
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("The dashboard is not valid TOML."),
            "The fault belongs to the first step. {err}"
        );
        assert!(
            err.contains(&format!(
                "unknown variant `{text}`, expected one of `box`, `border`, `none`"
            )),
            "The message must name the text and the three choices. {err}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_legend_on_a_panel_that_is_not_a_time_series() {
    for value in ["box", "border", "none"] {
        let line = format!("legend = \"{value}\"");
        let mut texts: Vec<(&str, String)> = ["table", "top", "stat", "gauge", "bargauge"]
            .into_iter()
            .map(|kind| (kind, one_panel(kind, &line)))
            .collect();
        texts.push(("strip", strip_panel(&line)));
        texts.push(("grid", grid_panel(&line)));
        texts.push(("row", row_panel(&line)));
        for (kind, text) in texts {
            let err = Dashboard::from_toml(&text).unwrap_err().to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field legend. \
                 Only a panel of the kind timeseries reads that field",
                "{kind} {value}"
            );
        }
    }
}

#[test]
fn the_panels_of_the_tests_of_another_kind_load_with_no_field_legend() {
    // Each text of the test above is correct with no field legend. The error
    // of that test therefore comes from the field alone.
    for text in [strip_panel(""), grid_panel(""), row_panel("")] {
        Dashboard::from_toml(&text).expect("The panel must load with no field legend.");
    }
    for kind in ["table", "top", "stat", "gauge", "bargauge"] {
        Dashboard::from_toml(&one_panel(kind, "")).expect("The panel must load.");
    }
}

/// A time series panel that writes its legend in the border, with the field
/// `legend_decimals` that the text `lines` holds.
fn border_panel(lines: &str) -> String {
    one_panel("timeseries", &format!("legend = \"border\"\n{lines}"))
}

#[test]
fn a_time_series_panel_reads_the_field_legend_decimals_and_writes_it_back() {
    for places in [0_u8, 1, 2] {
        let dash = Dashboard::from_toml(&border_panel(&format!("legend_decimals = {places}")))
            .expect("The reader must accept the field legend_decimals.");
        assert_eq!(dash.panels[0].legend_decimals, Some(places));
        assert_eq!(
            dash.panels[0].decimals, None,
            "The field decimals is another field."
        );
        let written = dash.to_toml().unwrap();
        assert!(
            written.contains(&format!("legend_decimals = {places}")),
            "The writer must write the field. {written}"
        );
        assert_eq!(Dashboard::from_toml(&written).unwrap(), dash);
    }
}

#[test]
fn a_panel_that_states_no_legend_decimals_holds_none_and_writes_no_field() {
    let dash = Dashboard::from_toml(&border_panel("")).unwrap();
    assert_eq!(dash.panels[0].legend_decimals, None);
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("legend_decimals"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
}

#[test]
fn validate_returns_an_error_for_legend_decimals_on_a_panel_that_is_not_a_time_series() {
    let line = "legend_decimals = 0";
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
            "The dashboard is not correct. panel \"processes\" states the field \
             legend_decimals. Only a panel of the kind timeseries reads that field",
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_legend_decimals_when_the_legend_is_not_in_the_border() {
    for legend in ["legend = \"box\"\n", "legend = \"none\"\n", ""] {
        let text = one_panel("timeseries", &format!("{legend}legend_decimals = 0"));
        let err = Dashboard::from_toml(&text).unwrap_err().to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states the field \
             legend_decimals, and its legend is not in the border. The field changes the \
             values of a legend in the border only",
            "{legend:?}"
        );
    }
}
