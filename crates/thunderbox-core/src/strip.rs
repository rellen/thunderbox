//! The charts of a strip panel, and the checks of a strip panel.
//!
//! A strip panel draws several charts, one above the other, inside one border.
//! The file lists each chart in the table `[[panel.chart]]`. Each chart names
//! the targets that it draws by the field `name` of each target (ADR 0105). A
//! field that a chart leaves out takes the field of the panel.
//! [`StripChart::fields_in`] holds that rule. ADR 0149 in
//! `docs/contributor/adr` records the rules of the panel.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{Error, Gradient, Panel, PanelKind, Result, Scale, UNITS};

/// One chart of a strip panel.
///
/// The chart draws the series of the targets that it names. It takes one
/// header row and its plot rows inside the border of the panel. The fields
/// `unit`, `decimals`, `scale`, `short`, `bits`, `min`, `max`,
/// `max_percentile`, `gradient`, and `stack_series` mean what the same fields
/// of a time series panel mean. A field that the chart leaves out takes the
/// field of the panel.
///
/// The panel alone states the fields `axis`, `value_labels`, `time_labels`,
/// `step`, and `marker`. Every chart of the panel then draws the same form. The
/// one exception is a stacked chart, which draws with braille in place of a line
/// marker ([`crate::Marker::for_chart`]).
/// The reader rejects those fields in a chart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StripChart {
    /// The title of the chart. The header row of the chart starts with it. An
    /// empty text is correct, and the header row then starts with the first
    /// series.
    pub title: String,
    /// The names of the targets that the chart draws.
    ///
    /// Each name is the field `name` of a target of the same panel. The order
    /// of the list is the order of the series. The first target lies at the
    /// bottom of a stacked chart. A chart needs at least one name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<String>,
    /// The share of the spare rows of the panel that the chart takes.
    ///
    /// Each chart takes one header row and one row of plot at the least. The
    /// panel gives the rows that remain to the charts in the ratio of their
    /// weights. A chart that states no weight takes the weight 1. A weight
    /// must be 1 or more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<u16>,
    /// The name of the unit of the chart. [`UNITS`] lists the names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The number of decimal places of the chart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// States whether the chart writes a count of bytes in the short form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    /// States whether the chart writes a count of bytes in bits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<bool>,
    /// The number at the bottom of the axis of values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The number at the top of the axis of values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The percentile of the values in the window that sets the top of the
    /// axis of values. [`Panel::max_percentile`] states the rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_percentile: Option<f64>,
    /// The gradient that colours the chart by the height of each cell.
    ///
    /// The field takes the three forms of the field `gradient` of a panel:
    /// `true`, `false`, or a table. A chart that draws exactly one series uses
    /// the gradient (ADR 0102 in `docs/contributor/adr`).
    #[serde(
        default,
        deserialize_with = "crate::gradient::read_field",
        skip_serializing_if = "Option::is_none"
    )]
    pub gradient: Option<Gradient>,
    /// States whether the chart stacks its series (ADR 0140 in
    /// `docs/contributor/adr`). The value `false` draws no stack, also when
    /// the panel states `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_series: Option<bool>,
}

/// The fields that one chart of a strip panel draws with.
///
/// [`StripChart::fields_in`] returns this value. Each field holds the field of
/// the chart, else the field of the panel. A renderer that draws the chart then
/// reads the configuration of the column for a field that neither states. ADR
/// 0007 in `docs/contributor/adr` states that order for each panel.
#[derive(Debug, Clone, Copy)]
pub struct ChartFields<'a> {
    /// The name of the unit.
    pub unit: Option<&'a str>,
    /// The number of decimal places.
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes.
    pub scale: Option<Scale>,
    /// States whether a count of bytes takes the short form.
    pub short: Option<bool>,
    /// States whether a count of bytes shows in bits.
    pub bits: Option<bool>,
    /// The number at the bottom of the axis of values.
    pub min: Option<f64>,
    /// The number at the top of the axis of values.
    pub max: Option<f64>,
    /// The percentile of the values that sets the top of the axis of values.
    pub max_percentile: Option<f64>,
    /// The gradient that colours the chart.
    pub gradient: Option<&'a Gradient>,
    /// States whether the chart stacks its series.
    pub stack_series: bool,
    /// States whether a target of the chart draws below the zero line. Such a
    /// chart is a diverging chart (ADR 0111 in `docs/contributor/adr`).
    pub diverges: bool,
}

impl StripChart {
    /// Returns the weight of the chart. A chart that states no weight takes
    /// the weight 1.
    pub fn weight_in_effect(&self) -> u16 {
        self.weight.unwrap_or(1)
    }

    /// Returns the fields that this chart draws with, inside the panel
    /// `strip`.
    ///
    /// A field that the chart states wins. A field that the chart leaves out
    /// takes the field of the panel. The value `false` of `stack_series` in a
    /// chart wins over the value `true` of the panel.
    ///
    /// The field `diverges` reads the targets of the panel that the chart
    /// names. It is `true` when one of them states `below = true`.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Dashboard;
    /// let text = r#"
    /// title = "board"
    /// [[panel]]
    /// title = "memory"
    /// kind = "strip"
    /// unit = "bytes"
    /// grid = { x = 0, y = 0, w = 12, h = 8 }
    /// [[panel.target]]
    /// name = "used"
    /// source = "machine"
    /// expr = "memory.bytes"
    /// [[panel.target]]
    /// name = "pressure"
    /// source = "machine"
    /// expr = "memory.pressure"
    /// [[panel.chart]]
    /// title = "ram"
    /// targets = ["used"]
    /// [[panel.chart]]
    /// title = "pressure"
    /// targets = ["pressure"]
    /// unit = "percent"
    /// "#;
    /// let dashboard = Dashboard::from_toml(text).unwrap();
    /// let panel = &dashboard.panels[0];
    /// assert_eq!(panel.charts[0].fields_in(panel).unit, Some("bytes"));
    /// assert_eq!(panel.charts[1].fields_in(panel).unit, Some("percent"));
    /// ```
    pub fn fields_in<'a>(&'a self, strip: &'a Panel) -> ChartFields<'a> {
        let diverges = strip.targets.iter().any(|target| {
            target.below == Some(true)
                && target
                    .name
                    .as_deref()
                    .is_some_and(|name| self.targets.iter().any(|named| named == name))
        });
        ChartFields {
            unit: self.unit.as_deref().or(strip.unit.as_deref()),
            decimals: self.decimals.or(strip.decimals),
            scale: self.scale.or(strip.scale),
            short: self.short.or(strip.short),
            bits: self.bits.or(strip.bits),
            min: self.min.or(strip.min),
            max: self.max.or(strip.max),
            max_percentile: self.max_percentile.or(strip.max_percentile),
            gradient: self.gradient.as_ref().or(strip.gradient.as_ref()),
            stack_series: self.stack_series.or(strip.stack_series) == Some(true),
            diverges,
        }
    }
}

/// What a strip panel does with a chart that holds no series.
///
/// A chart holds no series when no target of the chart gives a series with a
/// value. A data source that has no such number answers with no series, for
/// example. A panel in which no chart holds a series writes `no data`, as each
/// other panel does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmptyChart {
    /// The chart keeps its rows, and it writes `no data` in its plot. This
    /// value is the default value.
    #[default]
    Stays,
    /// The chart takes no row, and the other charts take its rows. The note of
    /// the charts that do not fit does not count such a chart.
    Leaves,
}

/// Checks the fields of a strip panel, and rejects them on a panel of another
/// kind.
///
/// # Errors
///
/// This function returns an error in each of the conditions that
/// [`crate::Dashboard::validate`] states for a strip panel and for a chart.
pub(crate) fn validate(panel: &Panel) -> Result<()> {
    if panel.kind != PanelKind::Strip {
        for (field, stated) in [
            ("chart", !panel.charts.is_empty()),
            ("empty_chart", panel.empty_chart.is_some()),
        ] {
            if stated {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field {field}. Only a panel of the kind strip \
                     reads that field",
                    panel.title
                )));
            }
        }
        return Ok(());
    }
    if panel.charts.is_empty() {
        return Err(Error::Dashboard(format!(
            "panel {:?} is a strip and holds no chart. A strip needs at least one chart, as \
             in [[panel.chart]]",
            panel.title
        )));
    }
    // A chart finds its targets by their names. A target with no name
    // belongs to no chart, and its query would show nothing.
    if let Some(index) = panel.targets.iter().position(|t| t.name.is_none()) {
        return Err(Error::Dashboard(format!(
            "panel {:?} is a strip, and its target {} states no name. A chart of a strip \
             finds each target by its name",
            panel.title,
            index + 1
        )));
    }
    let names: Vec<&str> = panel
        .targets
        .iter()
        .filter_map(|target| target.name.as_deref())
        .collect();
    for (index, chart) in panel.charts.iter().enumerate() {
        let place = format!("chart {} of panel {:?}", index + 1, panel.title);
        check_chart(&place, chart, panel, &names)?;
    }
    // A target that no chart names costs a query, and the panel shows none
    // of its series.
    if let Some(name) = names.iter().find(|name| {
        !panel
            .charts
            .iter()
            .any(|chart| chart.targets.iter().any(|named| named == *name))
    }) {
        return Err(Error::Dashboard(format!(
            "panel {:?} holds the target {name:?}, and no chart names it. Each target of a \
             strip belongs to a chart",
            panel.title
        )));
    }
    // The marker belongs to the panel, and the stack belongs to a chart. A
    // chart that does not stack reads a line marker, so the marker is an error
    // only when every chart stacks (ADR 0210 in docs/contributor/adr).
    if let Some(marker) = panel.line_marker()
        && panel
            .charts
            .iter()
            .all(|chart| chart.fields_in(panel).stack_series)
    {
        return Err(Error::Dashboard(format!(
            "panel {:?} states the marker {marker:?}, and each of its charts stacks its \
             series. A stacked chart draws with no line marker",
            panel.title
        )));
    }
    Ok(())
}

/// Checks one chart of a strip panel.
///
/// The argument `place` names the chart in each error, as in
/// `chart 2 of panel "memory"`. The list `names` holds the name of each target
/// of the panel.
///
/// # Errors
///
/// This function returns an error in each of the conditions that
/// [`crate::Dashboard::validate`] states for a chart.
fn check_chart(place: &str, chart: &StripChart, panel: &Panel, names: &[&str]) -> Result<()> {
    if chart.targets.is_empty() {
        return Err(Error::Dashboard(format!(
            "{place} names no target. A chart needs the name of at least one target of the \
             panel"
        )));
    }
    let mut seen = BTreeSet::new();
    for target in &chart.targets {
        if !names.contains(&target.as_str()) {
            return Err(Error::Dashboard(format!(
                "{place} names the target {target:?}, and no target of the panel has that \
                 name. The names of the targets are {}.",
                names.join(", ")
            )));
        }
        if !seen.insert(target.as_str()) {
            return Err(Error::Dashboard(format!(
                "{place} names the target {target:?} two times. A chart draws each target \
                 once"
            )));
        }
    }
    if chart.weight == Some(0) {
        return Err(Error::Dashboard(format!(
            "{place} states the weight 0. A weight must be 1 or more"
        )));
    }
    if let Some(unit) = &chart.unit
        && !UNITS.contains(&unit.as_str())
    {
        return Err(Error::Dashboard(format!(
            "{place} states the unit {unit:?}, and no rule knows that unit. The known units \
             are {}.",
            UNITS.join(", ")
        )));
    }
    let fields = chart.fields_in(panel);
    // A chart can take the short form, the scale, or the form in bits from
    // the panel, and a chart of another unit ignores it. A chart that states
    // such a field itself expects a change that its unit never draws.
    if let Some(unit) = fields.unit
        && !matches!(unit, "bytes" | "bytes/s")
    {
        for (field, noun, stated) in [
            ("scale", "scale", chart.scale.is_some()),
            ("short", "short form", chart.short.is_some()),
            ("bits", "form in bits", chart.bits.is_some()),
        ] {
            if stated {
                return Err(Error::Dashboard(format!(
                    "{place} states the field {field}, and its unit is {unit}. Only a count \
                     of bytes has a {noun}"
                )));
            }
        }
    }
    if let (Some(min), Some(max)) = (fields.min, fields.max)
        && !crate::dashboard::is_range(min, max)
    {
        return Err(Error::Dashboard(format!(
            "{place} has min {min} and max {max}; min must be smaller than max"
        )));
    }
    // A time series panel holds the same two checks of the field
    // max_percentile (ADR 0157 in docs/contributor/adr). The check of the
    // range reads the field of the chart, because the panel checks its own
    // field. The check of the pair reads the fields that the chart has.
    if let Some(percent) = chart.max_percentile
        && !crate::dashboard::percentile_is_correct(percent)
    {
        return Err(Error::Dashboard(format!(
            "{place} states max_percentile = {percent}. The value must be more than 0 and \
             not more than 100"
        )));
    }
    if fields.max.is_some() && fields.max_percentile.is_some() {
        return Err(Error::Dashboard(format!(
            "{place} has a max and a max_percentile. Only one of the two can set the top of \
             the axis of values"
        )));
    }
    if let Some(gradient) = &chart.gradient
        && let Err(fault) = gradient.check()
    {
        return Err(Error::Dashboard(format!("{place} states {fault}")));
    }
    // A time series panel holds the same checks of a diverging chart and of
    // a stack (ADR 0111 and ADR 0140 in docs/contributor/adr). A chart reads
    // each of these fields from the panel too, so the text states what the
    // chart has.
    if fields.diverges {
        if fields.min.is_some() {
            return Err(Error::Dashboard(format!(
                "{place} has a min, and a target of it draws below the zero line. Each side \
                 of that chart starts at the zero line"
            )));
        }
        if fields.gradient.is_some() {
            return Err(Error::Dashboard(format!(
                "{place} has a gradient, and a target of it draws below the zero line. That \
                 chart keeps the colour of each series"
            )));
        }
        if fields.stack_series {
            return Err(Error::Dashboard(format!(
                "{place} stacks its series, and a target of it draws below the zero line. A \
                 stack starts at the bottom of the axis"
            )));
        }
    }
    if fields.stack_series && fields.gradient.is_some() {
        return Err(Error::Dashboard(format!(
            "{place} stacks its series and has a gradient. Each band of a stack keeps the \
             colour of its series"
        )));
    }
    // An input unit turns the numbers into bytes. A chart whose unit is a
    // share or a time would draw those bytes with that unit.
    if let Some(unit) = fields.unit
        && crate::dashboard::is_not_bytes(unit)
    {
        for target in &panel.targets {
            let Some(name) = target.name.as_deref() else {
                continue;
            };
            if let Some(input) = &target.input
                && chart.targets.iter().any(|named| named == name)
            {
                return Err(Error::Dashboard(format!(
                    "{place} has the unit {unit}, and its target {name:?} states the input \
                     unit {input:?}. An input unit gives a count of bytes"
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "strip_tests.rs"]
mod tests;
