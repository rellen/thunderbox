//! Tests of the charts of a strip panel, and of the checks of a strip panel.
//!
//! ADR 0149 in `docs/contributor/adr` records the rules.

use super::*;
use crate::{ChartAxis, Dashboard, LabelAlign, Marker, StepWidth, TimeLabelPlace};

/// The start of the text of each error of [`Dashboard::validate`].
const NOT_CORRECT: &str = "The dashboard is not correct. ";

/// Returns the text of a dashboard of one strip panel with the title `memory`.
///
/// The panel holds four targets: `used`, `cache`, `in`, and `out`. The target
/// `out` draws below the zero line. The text `panel` stands before the
/// targets, so it holds the fields of the panel. The panel holds two charts:
/// `ram` draws `used` and `cache`, and `swap` draws `in` and `out`. The texts
/// `ram` and `swap` hold more fields of each chart.
fn board(panel: &str, ram: &str, swap: &str) -> String {
    format!(
        r#"
title = "board"
[[panel]]
title = "memory"
kind = "strip"
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
{panel}
[[panel.target]]
name = "used"
source = "machine"
expr = "memory.bytes"
[[panel.target]]
name = "cache"
source = "machine"
expr = "memory.cache"
[[panel.target]]
name = "in"
source = "machine"
expr = "swap.in"
[[panel.target]]
name = "out"
source = "machine"
expr = "swap.out"
below = true

[[panel.chart]]
title = "ram"
targets = ["used", "cache"]
{ram}

[[panel.chart]]
title = "swap"
targets = ["in", "out"]
{swap}
"#
    )
}

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `processes`. The text `lines` holds more fields of the panel.
fn one_panel(kind: &str, lines: &str) -> String {
    format!(
        r#"
title = "board"
[[panel]]
title = "processes"
kind = "{kind}"
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
{lines}
[[panel.target]]
source = "machine"
expr = "processes"
"#
    )
}

/// Returns the text of the error that the reader returns for a dashboard.
fn error_of(text: &str) -> String {
    Dashboard::from_toml(text)
        .expect_err("The reader must return an error for this dashboard.")
        .to_string()
}

/// Returns the panel of a dashboard that the reader accepts.
fn strip_panel(text: &str) -> Panel {
    let dashboard = Dashboard::from_toml(text).expect("The reader must accept this dashboard.");
    dashboard.panels[0].clone()
}

#[test]
fn a_strip_panel_reads_its_charts_and_writes_them_back() {
    let text = board(
        "empty_chart = \"leaves\"",
        "unit = \"bytes\"\nshort = true\nscale = \"si\"\ndecimals = 1\nmin = 0\nmax = 16\n\
         stack_series = true\nweight = 3",
        "unit = \"bytes/s\"\nbits = true",
    );
    let dashboard = Dashboard::from_toml(&text).expect("The reader must accept a strip.");
    let panel = &dashboard.panels[0];
    assert_eq!(panel.kind, PanelKind::Strip);
    assert_eq!(panel.charts.len(), 2);
    let ram = &panel.charts[0];
    assert_eq!(ram.title, "ram");
    assert_eq!(ram.targets, ["used", "cache"]);
    assert_eq!(ram.weight, Some(3));
    assert_eq!(ram.unit.as_deref(), Some("bytes"));
    assert_eq!(ram.short, Some(true));
    assert_eq!(ram.scale, Some(Scale::Si));
    assert_eq!(ram.decimals, Some(1));
    assert_eq!((ram.min, ram.max), (Some(0.0), Some(16.0)));
    assert_eq!(ram.stack_series, Some(true));
    assert_eq!(panel.charts[1].bits, Some(true));
    assert_eq!(panel.empty_chart, Some(EmptyChart::Leaves));
    let written = dashboard.to_toml().unwrap();
    assert!(
        written.contains("[[panel.chart]]") && written.contains("kind = \"strip\""),
        "The writer must write the kind and each chart. {written}"
    );
    let round = Dashboard::from_toml(&written).unwrap();
    assert_eq!(round, dashboard, "The panel must survive a round trip.");
}

#[test]
fn a_chart_with_a_gradient_survives_a_round_trip() {
    let text = format!(
        "{}\n[[panel.chart]]\ntitle = \"warm\"\ntargets = [\"warm\"]\ngradient = true\n",
        board("", "", "").replace(
            "[[panel.chart]]\ntitle = \"ram\"",
            "[[panel.target]]\nname = \"warm\"\nsource = \"machine\"\nexpr = \"warm\"\n\n\
             [[panel.chart]]\ntitle = \"ram\""
        )
    );
    let dashboard = Dashboard::from_toml(&text).expect("The reader must accept a gradient.");
    assert_eq!(
        dashboard.panels[0].charts[2].gradient,
        Some(Gradient::default())
    );
    let round = Dashboard::from_toml(&dashboard.to_toml().unwrap()).unwrap();
    assert_eq!(round, dashboard, "The gradient must survive a round trip.");
}

#[test]
fn a_chart_that_states_no_weight_takes_the_weight_1() {
    let panel = strip_panel(&board("", "weight = 4", ""));
    assert_eq!(panel.charts[0].weight_in_effect(), 4);
    assert_eq!(panel.charts[1].weight, None);
    assert_eq!(panel.charts[1].weight_in_effect(), 1);
}

#[test]
fn a_strip_panel_reads_each_text_of_the_field_empty_chart_and_writes_it_back() {
    for (text, want) in [("stays", EmptyChart::Stays), ("leaves", EmptyChart::Leaves)] {
        let dashboard = Dashboard::from_toml(&board(&format!("empty_chart = \"{text}\""), "", ""))
            .expect("The reader must accept the field empty_chart.");
        assert_eq!(dashboard.panels[0].empty_chart, Some(want), "{text}");
        let written = dashboard.to_toml().unwrap();
        assert!(
            written.contains(&format!("empty_chart = \"{text}\"")),
            "The writer must write the text {text}. {written}"
        );
    }
}

#[test]
fn a_strip_panel_that_states_no_empty_chart_writes_no_field_and_keeps_each_chart() {
    let dashboard = Dashboard::from_toml(&board("", "", "")).unwrap();
    assert_eq!(dashboard.panels[0].empty_chart, None);
    assert_eq!(EmptyChart::default(), EmptyChart::Stays);
    let written = dashboard.to_toml().unwrap();
    assert!(
        !written.contains("empty_chart"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
}

#[test]
fn the_reader_rejects_a_text_of_empty_chart_that_is_not_stays_or_leaves() {
    let err = error_of(&board("empty_chart = \"hides\"", "", ""));
    assert!(
        ["hides", "stays", "leaves"]
            .iter()
            .all(|name| err.contains(name)),
        "The message must name the text and the two choices. {err}"
    );
}

/// The panel alone states the form of the axes, the place of the labels, the
/// step, and the marker. Every chart of the panel then draws the same form.
#[test]
fn the_reader_rejects_each_field_of_the_whole_panel_in_a_chart() {
    for line in [
        "axis = \"inside\"",
        "value_labels = \"left\"",
        "time_labels = \"in the line\"",
        "step = \"round\"",
        "marker = \"block\"",
        "empty_chart = \"leaves\"",
        "below = true",
        "kind = \"timeseries\"",
    ] {
        let err = error_of(&board("", line, ""));
        let field = line.split(' ').next().unwrap();
        assert!(
            err.contains(field) && err.contains("unknown field"),
            "The reader must reject the field {field} in a chart. {err}"
        );
    }
}

#[test]
fn a_chart_takes_each_field_that_it_leaves_out_from_the_panel() {
    // A diverging chart takes no min and no stack, so no target here draws
    // below the zero line.
    let text = board(
        "unit = \"bytes\"\ndecimals = 2\nscale = \"si\"\nshort = true\nbits = true\nmin = 1\n\
         max = 9\nstack_series = true",
        "",
        "",
    )
    .replace("below = true\n", "");
    let panel = strip_panel(&text);
    let fields = panel.charts[0].fields_in(&panel);
    assert_eq!(fields.unit, Some("bytes"));
    assert_eq!(fields.decimals, Some(2));
    assert_eq!(fields.scale, Some(Scale::Si));
    assert_eq!(fields.short, Some(true));
    assert_eq!(fields.bits, Some(true));
    assert_eq!((fields.min, fields.max), (Some(1.0), Some(9.0)));
    assert!(fields.stack_series);
    assert!(fields.gradient.is_none());
}

#[test]
fn a_chart_takes_the_gradient_of_the_panel() {
    let mut panel = strip_panel(&board("", "", ""));
    panel.gradient = Some(Gradient::default());
    assert_eq!(
        panel.charts[0].fields_in(&panel).gradient,
        Some(&Gradient::default())
    );
}

#[test]
fn a_field_of_a_chart_wins_over_the_field_of_the_panel() {
    let panel = strip_panel(&board(
        "unit = \"bytes\"\ndecimals = 2\nscale = \"si\"\nshort = true\nbits = true\nmax = 9",
        "unit = \"bytes/s\"\ndecimals = 0\nscale = \"iec\"\nshort = false\nbits = false\nmax = 4",
        "",
    ));
    let fields = panel.charts[0].fields_in(&panel);
    assert_eq!(fields.unit, Some("bytes/s"));
    assert_eq!(fields.decimals, Some(0));
    assert_eq!(fields.scale, Some(Scale::Iec));
    assert_eq!(fields.short, Some(false));
    assert_eq!(fields.bits, Some(false));
    assert_eq!(fields.max, Some(4.0));
}

#[test]
fn a_chart_that_states_stack_series_false_draws_no_stack_of_the_panel() {
    let panel = strip_panel(&board("stack_series = true", "", "stack_series = false"));
    assert!(panel.charts[0].fields_in(&panel).stack_series);
    assert!(!panel.charts[1].fields_in(&panel).stack_series);
}

#[test]
fn a_chart_diverges_when_a_target_that_it_names_draws_below_the_zero_line() {
    let panel = strip_panel(&board("", "", ""));
    assert!(!panel.charts[0].fields_in(&panel).diverges);
    assert!(panel.charts[1].fields_in(&panel).diverges);
}

#[test]
fn validate_returns_an_error_for_a_chart_on_a_panel_that_is_not_a_strip() {
    for kind in ["timeseries", "table", "top", "stat", "gauge", "bargauge"] {
        let lines = "\n[[panel.chart]]\ntitle = \"ram\"\ntargets = [\"used\"]";
        let err = error_of(&format!("{}{lines}", one_panel(kind, "")));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}panel \"processes\" states the field chart. Only a panel of \
                 the kind strip reads that field"
            ),
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_empty_chart_on_a_panel_that_is_not_a_strip() {
    for kind in ["timeseries", "table", "top", "stat", "gauge", "bargauge"] {
        let err = error_of(&one_panel(kind, "empty_chart = \"stays\""));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}panel \"processes\" states the field empty_chart. Only a panel \
                 of the kind strip reads that field"
            ),
            "{kind}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_strip_that_holds_no_chart() {
    let err = error_of(
        &one_panel("strip", "").replace("[[panel.target]]\n", "[[panel.target]]\nname = \"p\"\n"),
    );
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"processes\" is a strip and holds no chart. A strip needs at \
             least one chart, as in [[panel.chart]]"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_target_of_a_strip_that_states_no_name() {
    let text = board("", "", "").replacen("name = \"cache\"\n", "", 1);
    let err = error_of(&text);
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"memory\" is a strip, and its target 2 states no name. A \
             chart of a strip finds each target by its name"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_target_that_no_chart_names() {
    let text = board("", "", "").replace("targets = [\"used\", \"cache\"]", "targets = [\"used\"]");
    let err = error_of(&text);
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"memory\" holds the target \"cache\", and no chart names it. \
             Each target of a strip belongs to a chart"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_chart_that_names_no_target() {
    for list in ["targets = []", ""] {
        let text = board("", "", "").replace("targets = [\"in\", \"out\"]", list);
        let text = text.replace(
            "targets = [\"used\", \"cache\"]",
            "targets = [\"used\", \"cache\", \"in\", \"out\"]",
        );
        let err = error_of(&text);
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 2 of panel \"memory\" names no target. A chart needs the \
                 name of at least one target of the panel"
            ),
            "{list:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_chart_that_names_a_target_that_the_panel_does_not_hold() {
    let text = board("", "", "").replace("[\"in\", \"out\"]", "[\"in\", \"out\", \"free\"]");
    let err = error_of(&text);
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}chart 2 of panel \"memory\" names the target \"free\", and no target \
             of the panel has that name. The names of the targets are used, cache, in, out."
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_chart_that_names_one_target_two_times() {
    let text =
        board("", "", "").replace("[\"used\", \"cache\"]", "[\"used\", \"cache\", \"used\"]");
    let err = error_of(&text);
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}chart 1 of panel \"memory\" names the target \"used\" two times. A \
             chart draws each target once"
        )
    );
}

#[test]
fn two_charts_can_name_the_same_target() {
    let text = board("", "", "").replace("[\"in\", \"out\"]", "[\"in\", \"out\", \"used\"]");
    let panel = strip_panel(&text);
    assert_eq!(panel.charts[1].targets, ["in", "out", "used"]);
}

#[test]
fn validate_returns_an_error_for_a_weight_of_0() {
    let err = error_of(&board("", "", "weight = 0"));
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}chart 2 of panel \"memory\" states the weight 0. A weight must be 1 \
             or more"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_unit_of_a_chart_that_no_rule_knows() {
    let err = error_of(&board("", "unit = \"Bytes\"", ""));
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}chart 1 of panel \"memory\" states the unit \"Bytes\", and no rule \
             knows that unit. The known units are percent, bytes, bytes/s, seconds, celsius, \
             duration."
        )
    );
}

#[test]
fn validate_returns_an_error_for_scale_short_or_bits_on_a_chart_whose_unit_is_not_a_count_of_bytes()
{
    for (panel, chart) in [("", "unit = \"percent\"\n"), ("unit = \"percent\"", "")] {
        for (line, field, noun) in [
            ("scale = \"si\"", "scale", "scale"),
            ("short = true", "short", "short form"),
            ("bits = true", "bits", "form in bits"),
        ] {
            let err = error_of(&board(panel, &format!("{chart}{line}"), ""));
            assert_eq!(
                err,
                format!(
                    "{NOT_CORRECT}chart 1 of panel \"memory\" states the field {field}, and \
                     its unit is percent. Only a count of bytes has a {noun}"
                ),
                "{panel:?} {line}"
            );
        }
    }
}

/// The panel states the short form for its charts of bytes. A chart of a share
/// ignores that field, as a column of a share does.
#[test]
fn a_strip_can_state_short_for_its_charts_of_bytes_and_hold_a_chart_of_percent() {
    let panel = strip_panel(&board(
        "short = true\nscale = \"si\"\nbits = true",
        "unit = \"percent\"",
        "unit = \"bytes/s\"",
    ));
    assert_eq!(panel.charts[0].fields_in(&panel).short, Some(true));
}

#[test]
fn validate_returns_an_error_for_a_chart_whose_min_is_not_smaller_than_its_max() {
    for (panel, chart, min, max) in [
        ("", "min = 5\nmax = 5", 5, 5),
        ("max = 4", "min = 6", 6, 4),
        ("min = 8", "max = 2", 8, 2),
    ] {
        let err = error_of(&board(panel, chart, ""));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 1 of panel \"memory\" has min {min} and max {max}; min \
                 must be smaller than max"
            ),
            "{panel:?} {chart:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_gradient_of_a_chart_that_the_check_rejects() {
    let err = error_of(&board("", "gradient = { colors = [\"green\"] }", ""));
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}chart 1 of panel \"memory\" states a gradient with fewer than 2 \
             colours. A gradient needs 2 colours or more"
        )
    );
}

#[test]
fn validate_returns_an_error_for_a_min_on_a_chart_that_diverges() {
    for (panel, swap) in [("", "min = 0"), ("min = 0", "")] {
        let err = error_of(&board(panel, "", swap));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 2 of panel \"memory\" has a min, and a target of it draws \
                 below the zero line. Each side of that chart starts at the zero line"
            ),
            "{panel:?} {swap:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_gradient_on_a_chart_that_diverges() {
    for (panel, swap) in [("", "gradient = true"), ("gradient = true", "")] {
        let err = error_of(&board(panel, "", swap));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 2 of panel \"memory\" has a gradient, and a target of it \
                 draws below the zero line. That chart keeps the colour of each series"
            ),
            "{panel:?} {swap:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_stack_on_a_chart_that_diverges() {
    for (panel, swap) in [("", "stack_series = true"), ("stack_series = true", "")] {
        let err = error_of(&board(panel, "", swap));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 2 of panel \"memory\" stacks its series, and a target of it \
                 draws below the zero line. A stack starts at the bottom of the axis"
            ),
            "{panel:?} {swap:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_a_stack_and_a_gradient_on_one_chart() {
    for (panel, ram) in [
        ("", "stack_series = true\ngradient = true"),
        ("gradient = true", "stack_series = true"),
    ] {
        // The check reads chart 1 before chart 2, so the gradient that the
        // diverging chart 2 takes from the panel gives no other error first.
        let err = error_of(&board(panel, ram, ""));
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 1 of panel \"memory\" stacks its series and has a gradient. \
                 Each band of a stack keeps the colour of its series"
            ),
            "{panel:?} {ram:?}"
        );
    }
}

#[test]
fn validate_returns_an_error_for_an_input_unit_on_a_target_of_a_chart_of_a_share() {
    for (panel, ram, unit) in [
        ("", "unit = \"percent\"", "percent"),
        ("unit = \"seconds\"", "", "seconds"),
        ("", "unit = \"duration\"", "duration"),
    ] {
        let text = board(panel, ram, "unit = \"bytes/s\"").replace(
            "expr = \"memory.cache\"\n",
            "expr = \"memory.cache\"\ninput = \"KiB\"\n",
        );
        let err = error_of(&text);
        assert_eq!(
            err,
            format!(
                "{NOT_CORRECT}chart 1 of panel \"memory\" has the unit {unit}, and its target \
                 \"cache\" states the input unit \"KiB\". An input unit gives a count of bytes"
            ),
            "{panel:?} {ram:?}"
        );
    }
}

/// A chart of a strip reads the unit of the chart, and not the unit of the
/// panel alone. A target with an input unit can then stand in a chart of bytes
/// of a panel whose unit is a share.
#[test]
fn a_target_with_an_input_unit_can_stand_in_a_chart_of_bytes_of_a_panel_of_percent() {
    let text = board(
        "unit = \"percent\"",
        "unit = \"bytes\"",
        "unit = \"bytes/s\"",
    )
    .replace(
        "expr = \"memory.cache\"\n",
        "expr = \"memory.cache\"\ninput = \"KiB\"\n",
    );
    let panel = strip_panel(&text);
    assert_eq!(panel.charts[0].fields_in(&panel).unit, Some("bytes"));
}

#[test]
fn a_strip_can_hold_a_stacked_chart_and_a_diverging_chart() {
    let panel = strip_panel(&board("", "stack_series = true\nmin = 0\nmax = 16", ""));
    assert!(panel.charts[0].fields_in(&panel).stack_series);
    assert!(panel.charts[1].fields_in(&panel).diverges);
}

/// Returns [`board`] with no target below the zero line, so each chart can
/// stack its series.
fn board_of_stacks(panel: &str, ram: &str, swap: &str) -> String {
    board(panel, ram, swap).replace("below = true\n", "")
}

/// The marker belongs to the panel, and the stack belongs to a chart. The
/// marker is an error only when no chart reads it (ADR 0210 in
/// `docs/contributor/adr`).
#[test]
fn validate_returns_an_error_for_a_line_marker_on_a_strip_whose_charts_all_stack() {
    for marker in ["line", "heavy line"] {
        let line = format!("marker = \"{marker}\"");
        let all = format!("{line}\nstack_series = true");
        for (panel, ram, swap) in [
            (all.as_str(), "", ""),
            (line.as_str(), "stack_series = true", "stack_series = true"),
        ] {
            assert_eq!(
                error_of(&board_of_stacks(panel, ram, swap)),
                format!(
                    "{NOT_CORRECT}panel \"memory\" states the marker \"{marker}\", and each of \
                     its charts stacks its series. A stacked chart draws with no line marker"
                )
            );
        }
        for (panel, ram, swap) in [
            (line.as_str(), "", ""),
            (line.as_str(), "stack_series = true", ""),
            (line.as_str(), "", "stack_series = true"),
            (all.as_str(), "", "stack_series = false"),
        ] {
            strip_panel(&board_of_stacks(panel, ram, swap));
        }
    }
    strip_panel(&board_of_stacks(
        "marker = \"octant\"\nstack_series = true",
        "",
        "",
    ));
}

#[test]
fn validate_accepts_each_field_of_the_whole_panel_on_a_strip() {
    let panel = strip_panel(&board(
        "axis = \"full\"\nvalue_labels = \"left\"\ntime_labels = \"in the line\"\n\
         step = \"round\"\nmarker = \"half block\"\nempty_chart = \"leaves\"",
        "",
        "",
    ));
    assert_eq!(panel.axis, Some(ChartAxis::Full));
    assert_eq!(panel.value_labels, Some(LabelAlign::Left));
    assert_eq!(panel.time_labels, Some(TimeLabelPlace::InTheLine));
    assert_eq!(panel.step, Some(StepWidth::Round));
    assert_eq!(panel.marker, Some(Marker::HalfBlock));
    for axis in ["inside", "inside right", "inside with time"] {
        strip_panel(&board(&format!("axis = \"{axis}\""), "", ""));
    }
    strip_panel(&board("stack_series = false", "", ""));
}

#[test]
fn validate_returns_an_error_for_value_labels_with_an_axis_inside_a_strip() {
    let err = error_of(&board("axis = \"inside\"\nvalue_labels = \"left\"", "", ""));
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"memory\" states the field value_labels, and its axis is \
             inside the chart. Such a chart has no label column"
        )
    );
}

#[test]
fn validate_accepts_each_text_of_time_labels_with_an_axis_inside_a_strip() {
    for axis in ["inside", "inside right"] {
        for place in ["below", "in the line", "none", "inside"] {
            let panel = strip_panel(&board(
                &format!("axis = \"{axis}\"\ntime_labels = \"{place}\""),
                "",
                "",
            ));
            assert!(panel.time_labels.is_some(), "{axis} {place}");
        }
    }
}

#[test]
fn validate_returns_an_error_for_unit_color_on_a_strip() {
    let err = error_of(&board("unit_color = true", "", ""));
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"memory\" states the field unit_color. A panel of the kind \
             strip colours no number of its own"
        )
    );
}

/// The dashboard file of section 5.4 of the investigation, with the name of
/// the kind and of the field of a stack that the project chose.
#[test]
fn the_memory_panel_of_the_investigation_reads_as_a_strip() {
    let text = r#"
title = "board"
[[panel]]
title = "memory"
kind = "strip"
short = true
grid = { x = 0, y = 7, w = 8, h = 12 }
[[panel.target]]
name = "used"
legend = "used"
source = "machine"
expr = "memory.bytes"
[[panel.target]]
name = "cache"
legend = "cache"
source = "machine"
expr = "memory.cache"
[[panel.target]]
name = "swap"
legend = "used"
source = "machine"
expr = "swap.bytes"
[[panel.target]]
name = "in"
legend = "in"
source = "machine"
expr = "swap.in"
[[panel.target]]
name = "out"
legend = "out"
source = "machine"
expr = "swap.out"
below = true

[[panel.chart]]
title = "ram"
targets = ["used", "cache"]
unit = "bytes"
stack_series = true
weight = 3

[[panel.chart]]
title = "swap"
targets = ["swap"]
unit = "bytes"

[[panel.chart]]
title = "swap"
targets = ["in", "out"]
unit = "bytes/s"
"#;
    let panel = strip_panel(text);
    assert_eq!(panel.charts.len(), 3);
    assert!(panel.charts[0].fields_in(&panel).stack_series);
    assert!(panel.charts[2].fields_in(&panel).diverges);
    assert_eq!(panel.charts[2].fields_in(&panel).short, Some(true));
}

/// A chart reads no threshold, as a time series panel does. The check of the
/// threshold therefore returns its error for a strip that states a gradient
/// too. ADR 0200 in `docs/contributor/adr` records the rule.
#[test]
fn validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_strip_panel() {
    let text = board("gradient = true", "", "").replace("below = true\n", "");
    let text = format!("{text}\n[[panel.threshold]]\nvalue = 80.0\ncolor = \"critical\"\n");
    let err = Dashboard::from_toml(&text).unwrap_err().to_string();
    assert_eq!(
        err,
        format!(
            "{NOT_CORRECT}panel \"memory\" states the field threshold. Only a panel of the \
             kind stat, gauge, bargauge, table, or top reads that field"
        )
    );
}

/// The fields `scale`, `short`, and `bits` of a strip panel are the defaults
/// of its charts. A chart of bytes can use them, also when the unit of the
/// panel is a share.
#[test]
fn a_strip_panel_of_percent_can_state_short_for_a_chart_of_bytes() {
    let panel = strip_panel(&board(
        "unit = \"percent\"\nshort = true\nscale = \"si\"\nbits = true",
        "unit = \"bytes\"",
        "",
    ));
    let fields = panel.charts[0].fields_in(&panel);
    assert_eq!(fields.unit, Some("bytes"));
    assert_eq!(fields.short, Some(true));
}
