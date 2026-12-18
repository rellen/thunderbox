//! Tests of the field `range_row` of a panel.
//!
//! The field states whether each meter of a gauge panel draws its range row
//! below the bar. ADR 0199 in `docs/contributor/adr` records the rules.

use super::*;

/// Returns the text of a dashboard of one panel of the kind `kind` with the
/// title `memory`. The text `lines` holds more fields of the panel.
fn one_panel(kind: &str, lines: &str) -> String {
    format!(
        r#"
title = "x"
[[panel]]
title = "memory"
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
title = "memory"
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
title = "memory"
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
title = "memory"
kind = "row"
{lines}
grid = {{ x = 0, y = 0, w = 24, h = 1 }}
"#
    )
}

/// Each kind of [`PanelKind`], in the order of [`place_of`].
const KINDS: [PanelKind; 9] = [
    PanelKind::TimeSeries,
    PanelKind::Stat,
    PanelKind::Gauge,
    PanelKind::BarGauge,
    PanelKind::Table,
    PanelKind::Top,
    PanelKind::Row,
    PanelKind::Grid,
    PanelKind::Strip,
];

/// Returns the place of a kind in [`KINDS`].
///
/// The match holds no arm for every other kind. A new kind of [`PanelKind`]
/// therefore stops the build of this test. Give the new kind the next place
/// here, add it to [`KINDS`], and give it a text in [`panel_of`].
const fn place_of(kind: PanelKind) -> usize {
    match kind {
        PanelKind::TimeSeries => 0,
        PanelKind::Stat => 1,
        PanelKind::Gauge => 2,
        PanelKind::BarGauge => 3,
        PanelKind::Table => 4,
        PanelKind::Top => 5,
        PanelKind::Row => 6,
        PanelKind::Grid => 7,
        PanelKind::Strip => 8,
    }
}

/// Returns the text of a correct dashboard of one panel of the kind `kind`,
/// with the more fields that the text `lines` holds.
fn panel_of(kind: PanelKind, lines: &str) -> String {
    match kind {
        PanelKind::TimeSeries => one_panel("timeseries", lines),
        PanelKind::Stat => one_panel("stat", lines),
        PanelKind::Gauge => one_panel("gauge", lines),
        PanelKind::BarGauge => one_panel("bargauge", lines),
        PanelKind::Table => one_panel("table", lines),
        PanelKind::Top => one_panel("top", lines),
        PanelKind::Row => row_panel(lines),
        PanelKind::Grid => grid_panel(lines),
        PanelKind::Strip => strip_panel(lines),
    }
}

#[test]
fn the_list_of_the_kinds_holds_each_kind_at_its_place() {
    for (place, kind) in KINDS.into_iter().enumerate() {
        assert_eq!(place_of(kind), place, "{kind:?}");
    }
}

#[test]
fn the_panel_of_each_kind_loads_with_no_field_range_row() {
    // The test of the error below gives the field to these texts. Each text is
    // correct with no field, so that error comes from the field alone.
    for kind in KINDS {
        let dash = Dashboard::from_toml(&panel_of(kind, ""))
            .unwrap_or_else(|err| panic!("{kind:?}: the panel must load. {err}"));
        assert_eq!(dash.panels[0].kind, kind);
    }
}

#[test]
fn a_gauge_panel_reads_the_field_range_row_and_writes_it_back() {
    for (value, draws) in [(false, false), (true, true)] {
        let dash = Dashboard::from_toml(&one_panel("gauge", &format!("range_row = {value}")))
            .expect("The reader must accept the field range_row on a gauge.");
        assert_eq!(dash.panels[0].range_row, Some(value), "{value}");
        assert_eq!(dash.panels[0].draws_range_row(), draws, "{value}");
        let written = dash.to_toml().unwrap();
        assert!(
            written.contains(&format!("range_row = {value}")),
            "The writer must write the value {value}. {written}"
        );
        let round = Dashboard::from_toml(&written).unwrap();
        assert_eq!(round, dash, "The field must survive a round trip.");
    }
}

#[test]
fn a_gauge_panel_that_states_no_range_row_draws_the_row_and_writes_no_field() {
    let dash = Dashboard::from_toml(&one_panel("gauge", "")).unwrap();
    assert_eq!(dash.panels[0].range_row, None);
    assert!(
        dash.panels[0].draws_range_row(),
        "A gauge that states no field draws the range row of today."
    );
    let written = dash.to_toml().unwrap();
    assert!(
        !written.contains("range_row"),
        "The writer leaves out a field that the panel does not state. {written}"
    );
    let round = Dashboard::from_toml(&written).unwrap();
    assert_eq!(round, dash, "The dashboard must survive a round trip.");
    assert_eq!(
        round.to_toml().unwrap(),
        written,
        "A second write must give the same text."
    );
}

#[test]
fn validate_returns_an_error_for_range_row_on_a_panel_that_is_not_a_gauge() {
    for value in [false, true] {
        let line = format!("range_row = {value}");
        for kind in KINDS {
            let result = Dashboard::from_toml(&panel_of(kind, &line));
            if kind == PanelKind::Gauge {
                assert!(result.is_ok(), "{value}: a gauge reads the field.");
                continue;
            }
            let err = result.unwrap_err().to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"memory\" states the field range_row. \
                 Only a panel of the kind gauge reads that field",
                "{kind:?} {value}"
            );
        }
    }
}

#[test]
fn the_reader_rejects_a_value_of_range_row_that_is_not_true_or_false() {
    let err = Dashboard::from_toml(&one_panel("gauge", "range_row = \"none\""))
        .unwrap_err()
        .to_string();
    assert!(
        err.starts_with("The dashboard is not valid TOML."),
        "The fault belongs to the first step. {err}"
    );
    assert!(
        err.contains("range_row"),
        "The message must name the field. {err}"
    );
}
