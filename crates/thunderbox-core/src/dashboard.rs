//! The dashboard document, and the parts that it holds.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthStr;

use crate::{
    EmptyChart, Error, Gradient, INPUT_UNITS, InputUnit, Lift, Marker, Query, RangeSteps, Reduce,
    Result, Scale, StripChart, Threshold, TimeRange, variable,
};

/// The width of the layout grid, in grid columns.
///
/// A dashboard places each panel inside this grid. The renderer then scales the
/// grid to the width of the terminal.
pub const GRID_COLUMNS: u16 = 24;

/// The names of the units that a panel can state in its field `unit`.
///
/// `thunderbox-widgets` holds one rule of format for each name, and a test of
/// that crate holds the two lists together. [`Dashboard::validate`] returns an
/// error for a panel that states any other name. The match is exact, so
/// `Percent` is not `percent`. ADR 0080 in `docs/contributor/adr` states the
/// reason.
///
/// A data source can state any unit in [`crate::FieldConfig`]. No dashboard
/// check reads that unit, and a name outside this list then takes the format
/// of a value with no unit.
///
/// # Examples
///
/// ```
/// use thunderbox_core::UNITS;
/// assert!(UNITS.contains(&"bytes/s"));
/// assert!(UNITS.contains(&"celsius"));
/// assert!(UNITS.contains(&"duration"));
/// assert!(!UNITS.contains(&"Percent"));
/// ```
pub const UNITS: [&str; 6] = [
    "percent", "bytes", "bytes/s", "seconds", "celsius", "duration",
];

/// Returns `true` for a name of [`UNITS`] that is not a count of bytes.
///
/// An input unit turns the numbers of a target into bytes. A panel, a chart,
/// or a value part of such a unit would draw those bytes in the wrong form.
/// It would draw them as a share, a time, or a temperature. Each check of an
/// input unit reads this function, so the list of these units stays in one
/// place. ADR 0189 in `docs/contributor/adr` added the unit `duration` to it.
pub(crate) fn is_not_bytes(unit: &str) -> bool {
    UNITS.contains(&unit) && !matches!(unit, "bytes" | "bytes/s")
}

/// A dashboard document.
///
/// The native file format is TOML. A later version can add a reader for the
/// Grafana JSON format. See ADR 0014 in `docs/contributor/adr`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dashboard {
    /// The name of the dashboard. This name must not be empty.
    pub title: String,
    /// The time between two refreshes, as a duration. The value `5s` is an
    /// example. [`Dashboard::validate`] returns an error for a duration of 0. A
    /// dashboard with no such field does not refresh on a clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<String>,
    /// The rule that gives one width to the charts of a stack.
    #[serde(default, skip_serializing_if = "Align::is_default")]
    pub align: Align,
    /// The padding on each side of the title of a panel that has a border.
    ///
    /// ADR 0112 in `docs/contributor/adr` states the reason. A row panel has no
    /// border, so the padding does not reach it.
    #[serde(default, skip_serializing_if = "TitlePadding::is_default")]
    pub title_padding: TitlePadding,
    /// The line that goes through the title bar, which is the first row of the
    /// screen.
    ///
    /// A dashboard that states no value takes the form of its `title_padding`.
    /// [`Dashboard::title_bar_line_in_effect`] returns the form that applies.
    /// ADR 0124 in `docs/contributor/adr` states the reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_bar_line: Option<TitleBarLine>,
    /// The marker that the charts of the dashboard draw with when the
    /// program starts.
    ///
    /// The texts are `braille`, `octant`, `half block`, `block`, `line`, and
    /// `heavy line`. A dashboard that states no value starts with braille. The
    /// key `m` of the program changes the marker, except for a chart whose
    /// panel states a marker of its own. [`Dashboard::marker_in_effect`]
    /// returns the marker that applies. ADR 0138 in `docs/contributor/adr`
    /// states the reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<Marker>,
    /// The clock that writes each time of day of the dashboard.
    ///
    /// ADR 0137 in `docs/contributor/adr` states the reason.
    #[serde(default, skip_serializing_if = "Clock::is_default")]
    pub clock: Clock,
    /// The steps of the width that the keys `-` and `+` move the time range
    /// along.
    ///
    /// The field takes the name `default`, the name `powers_of_two`, or a
    /// list of widths. A dashboard that states no value takes
    /// [`RangeSteps::Default`]. [`Dashboard::range_steps_in_effect`] returns
    /// the steps that apply. ADR 0190 in `docs/contributor/adr` states the
    /// reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_steps: Option<RangeSteps>,
    /// The time range that every panel shares.
    #[serde(default)]
    pub time: TimeRange,
    /// The data sources that this dashboard needs. The key is the name of the
    /// data source.
    #[serde(default, rename = "source", skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, SourceDecl>,
    /// The variables that a person can change from the dashboard.
    #[serde(default, rename = "variable", skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<Variable>,
    /// The panels, and their places on the grid.
    #[serde(default, rename = "panel")]
    pub panels: Vec<Panel>,
}

impl Dashboard {
    /// Reads a dashboard from TOML text and checks the content.
    ///
    /// # Errors
    ///
    /// This method returns an error if the text is not valid TOML, or if
    /// [`Dashboard::validate`] rejects the content.
    pub fn from_toml(s: &str) -> Result<Self> {
        let dash: Self = toml::from_str(s)?;
        dash.validate()?;
        Ok(dash)
    }

    /// Writes the dashboard as TOML text.
    ///
    /// # Errors
    ///
    /// This method returns an error if the dashboard holds a value that the
    /// TOML format cannot express.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string_pretty(self).map_err(|e| Error::Dashboard(e.to_string()))
    }

    /// Returns the form of the line that goes through the title bar.
    ///
    /// The form is the value of the field `title_bar_line`. A dashboard that
    /// states no such field takes the form that matches its `title_padding`.
    #[must_use]
    pub fn title_bar_line_in_effect(&self) -> TitleBarLine {
        self.title_bar_line
            .clone()
            .unwrap_or_else(|| TitleBarLine::from(&self.title_padding))
    }

    /// Returns the marker that the dashboard draws with when the program
    /// starts.
    ///
    /// The marker is the value of the field `marker`. A dashboard that states
    /// no such field takes braille.
    #[must_use]
    pub fn marker_in_effect(&self) -> Marker {
        self.marker.unwrap_or_default()
    }

    /// Returns the steps of the width that the keys `-` and `+` move the time
    /// range along.
    ///
    /// The steps are the value of the field `range_steps`. A dashboard that
    /// states no such field takes [`RangeSteps::Default`].
    #[must_use]
    pub fn range_steps_in_effect(&self) -> &RangeSteps {
        /// The steps of a dashboard that states no field `range_steps`.
        static DEFAULT_STEPS: RangeSteps = RangeSteps::Default;
        self.range_steps.as_ref().unwrap_or(&DEFAULT_STEPS)
    }

    /// Checks that the renderer can show this dashboard.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of these conditions:
    ///
    /// - the field `title_padding` states a text that holds no character, more
    ///   than [`MAX_TITLE_PADDING_CHARS`] characters, or a control character;
    /// - the field `title_bar_line` states a table with such a text;
    /// - the field `range_steps` states a list that [`RangeSteps::check`]
    ///   rejects;
    /// - the title is empty;
    /// - the refresh duration has a form that this crate cannot read;
    /// - the refresh duration does not fit in a count of milliseconds;
    /// - an end of the `[time]` table is an offset whose sum with the present
    ///   moment does not fit in a count of milliseconds;
    /// - the time range is wider than [`crate::MAX_SPAN_MS`];
    /// - the time range is narrower than [`crate::MIN_SPAN_MS`];
    /// - the refresh duration is 0, in any unit;
    /// - a panel has a width or a height of 0;
    /// - a panel states a unit that [`UNITS`] does not hold;
    /// - a panel states one of the fields `scale`, `short`, and `bits`, and its
    ///   unit is `percent` or `seconds`. No count of bytes can reach such a
    ///   panel. A top panel and a strip panel are not in this rule;
    /// - a panel reaches past the right edge of the grid;
    /// - a row panel states one of the fields `unit`, `decimals`, `scale`,
    ///   `short`, `bits`, `min`, and `max`. A row panel shows no data. This
    ///   check comes before each other check of a field of the panel. A row
    ///   panel with a `min` above its `max` therefore returns this error;
    /// - a panel of the kind timeseries, strip, table, top, or row states the
    ///   field `reduce`, also with the step `last`. Such a panel reduces no
    ///   column to one number. A grid panel returns the error of a grid panel,
    ///   which a later item of this list states;
    /// - a panel of the kind timeseries, stat, gauge, bargauge, strip, row, or
    ///   grid states the field `ranges`;
    /// - a table panel or a top panel that states no gradient states the field
    ///   `min`, `max`, or `ranges`. Such a panel reads the three fields for the
    ///   range of the gradient alone. This check comes before the check of the
    ///   order of `min` and `max`;
    /// - a panel sets a `min` that is not smaller than its `max`;
    /// - a panel states a range for a column with an empty name;
    /// - a panel states a range that holds a number that is not finite;
    /// - a panel states a range whose first number is not smaller than its
    ///   second number;
    /// - a panel that is not a top panel states a `sort` column;
    /// - a top panel states a `sort` column that has an empty name;
    /// - a panel that is not a table panel or a top panel states the field
    ///   `left`;
    /// - a panel states a `left` column that has an empty name;
    /// - a panel that is not a table panel or a top panel states the field
    ///   `widths`;
    /// - a panel states a width for a column that has an empty name;
    /// - a panel states the width 0 for a column;
    /// - a panel that is not a table panel or a top panel states the field
    ///   `sortable`. An empty list counts, because it states that the keys
    ///   of the sort select no column;
    /// - a panel states a `sortable` column that has an empty name;
    /// - a panel that is not a top panel states the field `lift`;
    /// - a panel states a limit of the field `lift` that is negative or that
    ///   is not finite;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `value_labels`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `axis`;
    /// - a panel states the field `value_labels`, and its `axis` is not `full`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `time_labels`;
    /// - a panel that is not a bar gauge panel states the field `bar`;
    /// - a panel that is not a gauge panel states the field `range_row`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `step`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `marker`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `stack_series`;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `max_percentile`;
    /// - a panel states a `max_percentile` that is not more than 0, or that is
    ///   more than 100;
    /// - a time series panel states the fields `max` and `max_percentile`. A
    ///   strip panel checks the pair for each chart instead;
    /// - a panel that is not a time series panel or a strip panel states the
    ///   field `label_width`;
    /// - a panel states a `label_width` that is not from 1 to
    ///   [`MAX_LABEL_WIDTH`];
    /// - a panel states the field `label_width`, and its `axis` is not `full`;
    /// - a panel that is not a time series panel states the field `group_by`;
    /// - a panel states a `group_by` with an empty name;
    /// - a row panel states the field `gradient`;
    /// - a panel states a gradient that [`Gradient::check`] rejects. That
    ///   method lists the five conditions;
    /// - a panel of the kind stat, gauge, bargauge, table, or top states a
    ///   gradient and a threshold. One of the two decides the colour of a
    ///   number;
    /// - a time series panel, a strip panel, or a row panel states a
    ///   threshold. Such a panel colours no number by a threshold. A row panel
    ///   that states a gradient returns the error of the gradient first. A
    ///   grid panel returns the error of a grid panel, which a later item of
    ///   this list states;
    /// - a grid panel states the field `gradient`. A part of a grid states the
    ///   gradient;
    /// - a panel that is not a grid panel states one of the fields `order`,
    ///   `by`, `columns`, `rows`, `border`, and `part`;
    /// - a grid panel states one of the fields `unit`, `decimals`, `scale`,
    ///   `short`, `bits`, `min`, `max`, `reduce`, and `threshold`. A grid panel
    ///   reads these fields in its parts;
    /// - a grid panel states no `by`, or a `by` with an empty name;
    /// - a grid panel states a limit of 0 for `columns` or `rows`;
    /// - a grid panel states a `min` above the `max` for `columns` or `rows`;
    /// - a grid panel states the key `cells` and the key `columns` or `rows` in
    ///   the field `border`;
    /// - a grid panel states the key `join` in the field `border`, and it
    ///   states neither the key `columns` nor the key `rows`;
    /// - a grid panel states the keys `join` and `outer` in the field `border`;
    /// - a grid panel holds no part;
    /// - a part states a field that its kind does not read. A label reads
    ///   `text`, `width`, `flex`, and `min_width`. A chart reads `target`, `min`,
    ///   `max`, `threshold`, `gradient`, `width`, `flex`, and `min_width`. A
    ///   value reads `target`, `min`, `max`, `unit`, `decimals`, `scale`,
    ///   `short`, `bits`, `threshold`, `gradient`, `width`, `flex`, and
    ///   `min_width`. A bar reads `target`, `min`, `max`, `bar`, `threshold`,
    ///   `gradient`, `width`, `flex`, and `min_width`;
    /// - a chart part, a bar part, or a value part states a gradient that
    ///   [`Gradient::check`] rejects;
    /// - a chart part, a bar part, or a value part states a gradient and a
    ///   threshold;
    /// - a part states both `width` and `flex`;
    /// - a part states both `width` and `min_width`;
    /// - a label part or a value part states `min_width` and no `flex`. A chart
    ///   part and a bar part can state `min_width` with no `flex`;
    /// - a part states the width 0, or the flex 0;
    /// - a label part states no text, or an empty text;
    /// - a chart part, a bar part, or a value part states no target, or states
    ///   a target name that no target of the panel has;
    /// - a chart part, a bar part, or a value part has a `min` that is not
    ///   smaller than its `max`;
    /// - a value part states a unit that [`UNITS`] does not hold;
    /// - a value part states `scale`, `short`, or `bits`, and its unit is not a
    ///   count of bytes;
    /// - a value part states the unit `percent`, `seconds`, or `celsius`, and
    ///   its target states an input unit;
    /// - a row panel does not span the whole width of the grid with one row;
    /// - a row panel holds a target;
    /// - a panel that is not a row panel states the field `collapsed`;
    /// - a panel crosses the line of a row panel;
    /// - two row panels stand on one line;
    /// - a panel names a data source that the dashboard does not declare, and
    ///   the dashboard declares at least one data source;
    /// - a variable has a name that no query can refer to;
    /// - two variables carry one name;
    /// - a variable states no choice;
    /// - a variable states its choices in two places;
    /// - a variable states a current value that is not one of its options;
    /// - a variable names a data source that the dashboard does not declare,
    ///   and the dashboard declares at least one data source;
    /// - the query of a variable refers to a variable;
    /// - a panel refers to a variable that the dashboard does not declare;
    /// - a target states a name that is empty;
    /// - two targets of one panel state the same name;
    /// - a target states the field `legend` as an empty list;
    /// - a target states an empty name in the field `legend`;
    /// - a name of the field `legend` of a target takes as many cells as the
    ///   name before it, or more;
    /// - a target states an input unit that [`INPUT_UNITS`] does not hold, with
    ///   or without the suffix `/s`;
    /// - a target states an input unit, and its panel states the unit `percent`
    ///   or the unit `seconds`. An input unit gives a count of bytes. A strip
    ///   panel checks the unit of each chart instead;
    /// - a target of a panel that is not a time series panel or a strip panel
    ///   states the field `below` as `true`;
    /// - a time series panel states the field `min`, and one of its targets
    ///   draws below the zero line;
    /// - a time series panel states a gradient, and one of its targets draws
    ///   below the zero line;
    /// - a time series panel states `stack_series = true`, and one of its
    ///   targets draws below the zero line;
    /// - a time series panel states `stack_series = true` and a gradient;
    /// - a time series panel states `stack_series = true` and the marker
    ///   `line` or `heavy line`;
    /// - a target states an input unit, and its time series panel states the
    ///   unit `percent`, `seconds`, or `celsius`;
    /// - a panel that is not a strip panel states the list `chart` or the
    ///   field `empty_chart`;
    /// - a strip panel holds no chart;
    /// - a target of a strip panel states no name;
    /// - a target of a strip panel has a name that no chart names;
    /// - a chart names no target, names a target that the panel does not
    ///   hold, or names one target two times;
    /// - a chart states the weight 0;
    /// - a chart states a unit that [`UNITS`] does not hold;
    /// - a chart states one of the fields `scale`, `short`, and `bits`, and
    ///   the unit of the chart is not a count of bytes;
    /// - a chart has a `min` that is not smaller than its `max`;
    /// - a chart states a `max_percentile` that is not more than 0, or that is
    ///   more than 100;
    /// - a chart has a `max` and a `max_percentile`;
    /// - a chart states a gradient that [`Gradient::check`] rejects;
    /// - a chart draws below the zero line, and it has a `min`, a gradient, or
    ///   a stack;
    /// - a chart has a stack and a gradient;
    /// - a strip panel states the marker `line` or `heavy line`, and each of
    ///   its charts has a stack;
    /// - a chart has the unit `percent`, `seconds`, or `celsius`, and one of
    ///   its targets states an input unit.
    ///
    /// A chart has a field when the chart states it, or when the panel states
    /// it and the chart does not. [`StripChart::fields_in`] holds that rule.
    ///
    /// Both checks read the data sources that the dashboard declares. This
    /// method therefore accepts any name in a dashboard that declares no data
    /// source. A program that embeds thunderbox can hold such a dashboard,
    /// because that program supplies its own data sources.
    /// ADR 0016 in `docs/contributor/adr` states that rule, and it states how a wrong name
    /// then reaches the screen.
    pub fn validate(&self) -> Result<()> {
        self.title_padding.check().map_err(|reason| {
            Error::Dashboard(format!("The field title_padding is wrong. {reason}"))
        })?;
        if let Some(line) = &self.title_bar_line {
            line.check().map_err(|reason| {
                Error::Dashboard(format!("The field title_bar_line is wrong. {reason}"))
            })?;
        }
        if let Some(steps) = &self.range_steps {
            steps.check().map_err(|reason| {
                Error::Dashboard(format!("The field range_steps is wrong. {reason}"))
            })?;
        }
        if self.title.trim().is_empty() {
            return Err(Error::Dashboard("title must not be empty".into()));
        }
        if let Some(r) = &self.refresh
            && crate::time::parse_duration_ms(r)? == 0
        {
            return Err(Error::Dashboard(format!(
                "The field refresh holds {r:?}. The value must be more than 0. A \
                 dashboard with no field refresh does not refresh on a clock."
            )));
        }
        self.time.validate(crate::time::now_ms())?;
        let names = self.validate_variables()?;
        self.validate_rows()?;
        for panel in &self.panels {
            let g = &panel.grid;
            if g.w == 0 || g.h == 0 {
                return Err(Error::Dashboard(format!(
                    "panel {:?} has zero extent",
                    panel.title
                )));
            }
            // The addition saturates. A panel of `x = 65535` and `w = 1` would
            // otherwise end the program, and this function must return an error
            // for such a panel.
            if g.x.saturating_add(g.w) > GRID_COLUMNS {
                return Err(Error::Dashboard(format!(
                    "panel {:?} spans past the {GRID_COLUMNS}-column grid (x={} w={})",
                    panel.title, g.x, g.w
                )));
            }
            // A field that the kind ignores comes before each other check of
            // a field, so its error names the larger fault. ADR 0205 in
            // docs/contributor/adr records the order.
            Self::validate_ignored_fields(panel)?;
            // A unit that no rule knows would take the format of a value with
            // no unit. The panel would then look like a data source that
            // answers wrongly.
            if let Some(unit) = &panel.unit
                && !UNITS.contains(&unit.as_str())
            {
                return Err(Error::Dashboard(format!(
                    "The panel {:?} states the unit {unit:?}, and no rule knows that unit. \
                     The known units are {}.",
                    panel.title,
                    UNITS.join(", ")
                )));
            }
            // Only a count of bytes has a scale, a short form, and a form in
            // bits. A panel whose unit is not a count of bytes would ignore
            // these fields. A panel that states no unit can state them,
            // because its columns can hold bytes. A top panel can also state
            // them, because its unit describes one column alone, and the
            // fields reach each of the other columns. A strip panel states
            // them for its charts, and a chart of bytes can take them. A strip
            // checks the fields of each chart instead.
            if !matches!(panel.kind, PanelKind::Top | PanelKind::Strip)
                && let Some(unit) = panel.unit.as_deref()
                && !matches!(unit, "bytes" | "bytes/s")
            {
                for (field, noun, stated) in [
                    ("scale", "scale", panel.scale.is_some()),
                    ("short", "short form", panel.short.is_some()),
                    ("bits", "form in bits", panel.bits.is_some()),
                ] {
                    if stated {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} states the field {field}, and its unit is {unit}. \
                             Only a count of bytes has a {noun}",
                            panel.title
                        )));
                    }
                }
            }
            if let (Some(min), Some(max)) = (panel.min, panel.max)
                && min >= max
            {
                return Err(Error::Dashboard(format!(
                    "panel {:?} has min {min} and max {max}; min must be smaller than max",
                    panel.title
                )));
            }
            Self::validate_ranges(panel)?;
            if let Some(sort) = &panel.sort {
                // A panel of another kind ignores the field. A person who
                // writes it on such a panel expects an order that the panel
                // never draws.
                if panel.kind != PanelKind::Top {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the sort column {sort:?}. Only a panel of the \
                         kind top reads that field",
                        panel.title
                    )));
                }
                if sort.trim().is_empty() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a sort column with an empty name",
                        panel.title
                    )));
                }
            }
            if !panel.left.is_empty() {
                // A panel of another kind draws no column of numbers. A person
                // who writes the field on such a panel expects a change that
                // the panel never draws.
                if !matches!(panel.kind, PanelKind::Table | PanelKind::Top) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field left. Only a panel of the kind table \
                         or top reads that field",
                        panel.title
                    )));
                }
                if panel.left.iter().any(|name| name.trim().is_empty()) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a left column with an empty name",
                        panel.title
                    )));
                }
            }
            if let Some(sortable) = &panel.sortable {
                // A panel of another kind puts no rows in order. A person who
                // writes the field on such a panel expects keys that the
                // panel never reads. An empty list counts too, because it
                // states that the keys select no column.
                if !matches!(panel.kind, PanelKind::Table | PanelKind::Top) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field sortable. Only a panel of the kind \
                         table or top reads that field",
                        panel.title
                    )));
                }
                if sortable.iter().any(|name| name.trim().is_empty()) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a sortable column with an empty name",
                        panel.title
                    )));
                }
            }
            if let Some(lift) = &panel.lift {
                // A panel of another kind puts no rows in order by a column,
                // so it lifts no row. A person who writes the field on such a
                // panel expects a lift that the panel never draws.
                if panel.kind != PanelKind::Top {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field lift. Only a panel of the kind top \
                         reads that field",
                        panel.title
                    )));
                }
                if let Err(text) = lift.check() {
                    return Err(Error::Dashboard(format!("panel {:?} {text}", panel.title)));
                }
            }
            if !panel.threshold_columns.is_empty() {
                // Only a top panel keeps its thresholds on one column while a
                // key moves the order. A table panel gives every column the
                // thresholds of the panel already, and every other kind draws
                // no column.
                if panel.kind != PanelKind::Top {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field threshold_columns. Only a panel of the \
                         kind top reads that field",
                        panel.title
                    )));
                }
                if panel
                    .threshold_columns
                    .iter()
                    .any(|name| name.trim().is_empty())
                {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a threshold column with an empty name",
                        panel.title
                    )));
                }
            }
            if !panel.widths.is_empty() {
                // A panel of another kind draws no column. A person who writes
                // the field on such a panel expects a change that the panel
                // never draws.
                if !matches!(panel.kind, PanelKind::Table | PanelKind::Top) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field widths. Only a panel of the kind table \
                         or top reads that field",
                        panel.title
                    )));
                }
                if panel.widths.keys().any(|name| name.trim().is_empty()) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a width for a column with an empty name",
                        panel.title
                    )));
                }
                if let Some((name, _)) = panel.widths.iter().find(|(_, width)| **width == 0) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the width 0 for the column {name:?}. A width must \
                         be 1 or more",
                        panel.title
                    )));
                }
            }
            // A panel of another kind draws no axis of values. A person who
            // writes the field on such a panel expects a change that the panel
            // never draws.
            if panel.value_labels.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field value_labels. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // A panel of another kind draws no chart axis. A person who writes
            // the field on such a panel expects a change that the panel never
            // draws.
            if panel.axis.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field axis. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // A chart with its axis inside the plot has no label column. The
            // field value_labels would then change nothing.
            if panel.value_labels.is_some()
                && panel.axis.is_some_and(|axis| axis != ChartAxis::Full)
            {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field value_labels, and its axis is inside the \
                     chart. Such a chart has no label column",
                    panel.title
                )));
            }
            // A panel of another kind draws no axis of time. A person who
            // writes the field on such a panel expects a change that the panel
            // never draws.
            if panel.time_labels.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field time_labels. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // A panel of another kind draws no bar. A person who writes the
            // field on such a panel expects a change that the panel never
            // draws.
            if panel.bar.is_some() && panel.kind != PanelKind::BarGauge {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field bar. Only a panel of the kind bargauge \
                     reads that field",
                    panel.title
                )));
            }
            // A panel of another kind draws no range row. A person who writes
            // the field on such a panel expects a change that the panel never
            // draws (ADR 0199 in docs/contributor/adr).
            if panel.range_row.is_some() && panel.kind != PanelKind::Gauge {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field range_row. Only a panel of the kind gauge \
                     reads that field",
                    panel.title
                )));
            }
            // A panel of another kind draws no axis of time. A step of a
            // grid of time means nothing there.
            if panel.step.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field step. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // A marker draws a chart. A panel of another kind has no chart of
            // its own to draw, so a marker there means nothing.
            if panel.marker.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field marker. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // A panel of another kind draws no series against time, so it has
            // no series to stack.
            if panel.stack_series.is_some() && !panel.draws_charts() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field stack_series. Only a panel of the kind \
                     timeseries or strip reads that field",
                    panel.title
                )));
            }
            // The field sets the top of the axis of values of a chart. A panel
            // of another kind draws no such axis. A percentile lies above 0
            // and at 100 or below. The field `max` also sets the top, and one
            // of the two would hide the other with no report. A strip checks
            // the pair for each of its charts instead. ADR 0157 in
            // docs/contributor/adr records the three checks.
            if let Some(percent) = panel.max_percentile {
                if !panel.draws_charts() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field max_percentile. Only a panel of the kind \
                         timeseries or strip reads that field",
                        panel.title
                    )));
                }
                if !percentile_is_correct(percent) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states max_percentile = {percent}. The value must be more \
                         than 0 and not more than 100",
                        panel.title
                    )));
                }
                if panel.kind == PanelKind::TimeSeries && panel.max.is_some() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the fields max and max_percentile. Only one of the \
                         two can set the top of the axis of values",
                        panel.title
                    )));
                }
            }
            // The field states the width of the label column of a chart. A
            // panel of another kind draws no such column, and neither does a
            // chart with the axis inside the plot. A column of 0 cells holds
            // no label, and a chart gives no more than a third of its width to
            // the column. ADR 0161 in docs/contributor/adr records the checks.
            if let Some(width) = panel.label_width {
                if !panel.draws_charts() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field label_width. Only a panel of the kind \
                         timeseries or strip reads that field",
                        panel.title
                    )));
                }
                if !(1..=MAX_LABEL_WIDTH).contains(&width) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states label_width = {width}. The value must be a whole \
                         number from 1 to {MAX_LABEL_WIDTH}",
                        panel.title
                    )));
                }
                if panel.axis.is_some_and(|axis| axis != ChartAxis::Full) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field label_width, and its axis is inside the \
                         chart. Such a chart has no label column",
                        panel.title
                    )));
                }
            }
            // A strip panel writes a header row above each chart, and each
            // other kind draws no chart with a legend. A person who writes the
            // field on such a panel expects a legend that the panel never
            // draws (ADR 0159 in docs/contributor/adr).
            if panel.legend.is_some() && panel.kind != PanelKind::TimeSeries {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field legend. Only a panel of the kind \
                     timeseries reads that field",
                    panel.title
                )));
            }
            // The field sets the form of the values in a legend in the border.
            // A panel of another kind draws no such legend, and a legend in a
            // box or no legend shows no value. A person who writes the field
            // there expects a change that the panel never draws (ADR 0173 in
            // docs/contributor/adr).
            if panel.legend_decimals.is_some() {
                if panel.kind != PanelKind::TimeSeries {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field legend_decimals. Only a panel of the kind \
                         timeseries reads that field",
                        panel.title
                    )));
                }
                if panel.legend != Some(ChartLegend::Border) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field legend_decimals, and its legend is not in \
                         the border. The field changes the values of a legend in the border only",
                        panel.title
                    )));
                }
            }
            // The groups split the series of a chart, and the person sees one
            // group at a time. A grid draws every value of a label at once with
            // its field by, and each other kind draws no series against time.
            // ADR 0169 in docs/contributor/adr records the rules.
            if let Some(label) = &panel.group_by {
                if panel.kind != PanelKind::TimeSeries {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field group_by. Only a panel of the kind \
                         timeseries reads that field",
                        panel.title
                    )));
                }
                if label.trim().is_empty() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field group_by with an empty name. The field \
                         names the label that makes the groups",
                        panel.title
                    )));
                }
            }
            // A gradient colours a chart or a number. A row panel shows
            // neither. The list names each kind, so the compiler asks for a
            // decision when a new kind arrives.
            if let Some(gradient) = &panel.gradient {
                let colours_a_number = match panel.kind {
                    PanelKind::TimeSeries | PanelKind::Strip => false,
                    PanelKind::Stat
                    | PanelKind::Gauge
                    | PanelKind::BarGauge
                    | PanelKind::Table
                    | PanelKind::Top => true,
                    PanelKind::Row => {
                        return Err(Error::Dashboard(format!(
                            "row {:?} states the field gradient. A row panel shows no data",
                            panel.title
                        )));
                    }
                    // A grid panel reads no gradient on the panel itself. A
                    // part of the grid states the gradient.
                    PanelKind::Grid => {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} is a grid and states the field gradient. A part of a \
                             grid states the gradient",
                            panel.title
                        )));
                    }
                };
                if let Err(fault) = gradient.check() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states {fault}",
                        panel.title
                    )));
                }
                // One rule decides the colour of a number. A panel that states
                // both would hide one of them with no report. A time series
                // panel and a strip panel read no threshold, and the next
                // check returns an error for a threshold on them. ADR 0108 and
                // ADR 0200 in docs/contributor/adr record the decision.
                if colours_a_number && !panel.thresholds.is_empty() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a gradient and a threshold. One of the two \
                         decides the colour of a number",
                        panel.title
                    )));
                }
            }
            // A threshold colours a number. A chart takes the colour of its
            // series or of its gradient, and a row panel shows no data. A
            // grid panel reads its thresholds in its parts, and
            // `validate_grid_fields` returns its error. The list names each
            // kind, so the compiler asks for a decision when a new kind
            // arrives. ADR 0200 in docs/contributor/adr records the rule.
            if !panel.thresholds.is_empty() {
                match panel.kind {
                    PanelKind::Stat
                    | PanelKind::Gauge
                    | PanelKind::BarGauge
                    | PanelKind::Table
                    | PanelKind::Top
                    | PanelKind::Grid => {}
                    PanelKind::TimeSeries | PanelKind::Strip | PanelKind::Row => {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} states the field threshold. Only a panel of the kind \
                             stat, gauge, bargauge, table, or top reads that field",
                            panel.title
                        )));
                    }
                }
            }
            // The field `unit_color` decides the style of the unit of a number.
            // A panel that colours no number of its own has no such unit. A
            // part of a grid states the field in a grid panel. ADR 0129 in
            // docs/contributor/adr records the rule.
            if panel.unit_color {
                match panel.kind {
                    PanelKind::Stat
                    | PanelKind::Gauge
                    | PanelKind::BarGauge
                    | PanelKind::Table
                    | PanelKind::Top => {}
                    PanelKind::TimeSeries | PanelKind::Row | PanelKind::Strip => {
                        let kind = match panel.kind {
                            PanelKind::Row => "row",
                            PanelKind::Strip => "strip",
                            _ => "timeseries",
                        };
                        return Err(Error::Dashboard(format!(
                            "panel {:?} states the field unit_color. A panel of the kind \
                             {kind} colours no number of its own",
                            panel.title
                        )));
                    }
                    PanelKind::Grid => {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} is a grid and states the field unit_color. A part of a \
                             grid of the kind value states it",
                            panel.title
                        )));
                    }
                }
            }
            Self::validate_grid_fields(panel)?;
            // A diverging chart is a time series panel. Each other kind of
            // panel draws no zero line, so it would ignore the field. ADR
            // 0111 in docs/contributor/adr records the three checks.
            if panel.diverges() {
                if !panel.draws_charts() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field below for a target. Only a panel of \
                         the kind timeseries or strip draws a series below a zero line",
                        panel.title
                    )));
                }
                // The zero line is the lower end of each side, so the chart
                // can use no other lower end. A strip checks each of its
                // charts instead (ADR 0149 in docs/contributor/adr).
                if panel.kind == PanelKind::TimeSeries && panel.min.is_some() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field min, and a target of it draws below \
                         the zero line. Each side of that chart starts at the zero line",
                        panel.title
                    )));
                }
                // A gradient colours a chart of one series by the height of
                // each row. The two sides of a diverging chart grow in two
                // directions, and a reader tells the series apart by their
                // colours.
                if panel.kind == PanelKind::TimeSeries && panel.gradient.is_some() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states a gradient, and a target of it draws below the \
                         zero line. That chart keeps the colour of each series",
                        panel.title
                    )));
                }
            }
            // A stack starts at the bottom of the axis, and a diverging chart
            // starts each side at the zero line. A gradient colours a cell by
            // its height, and a reader tells the bands of a stack apart by the
            // colour of each series. ADR 0140 in docs/contributor/adr records
            // the two checks.
            if panel.kind == PanelKind::TimeSeries && panel.stacks() {
                if panel.diverges() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field stack_series, and a target of it draws \
                         below the zero line. A stack starts at the bottom of the axis",
                        panel.title
                    )));
                }
                if panel.gradient.is_some() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field stack_series and a gradient. Each band \
                         of a stack keeps the colour of its series",
                        panel.title
                    )));
                }
                // A stacked chart draws with braille in place of a line
                // marker, so the panel would ignore its field `marker`. ADR
                // 0210 in docs/contributor/adr records the check.
                if let Some(marker) = panel.line_marker() {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field stack_series and the marker {marker:?}. A \
                         stacked chart draws with no line marker",
                        panel.title
                    )));
                }
            }
            // A panel finds the frames of a target by its name. An empty name
            // and a name that two targets share would give no answer to that
            // search.
            let mut target_names: BTreeSet<&str> = BTreeSet::new();
            for target in &panel.targets {
                if let Some(name) = target.name.as_deref() {
                    if name.is_empty() {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} states a target with an empty name",
                            panel.title
                        )));
                    }
                    if !target_names.insert(name) {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} states the target name {name:?} two times. Each \
                             target of a panel needs its own name",
                            panel.title
                        )));
                    }
                }
                if let Some(names) = &target.legend {
                    check_legend_names(&panel.title, names)?;
                }
                if !self.sources.is_empty() && !self.sources.contains_key(&target.source) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} refers to undeclared source {:?}",
                        panel.title, target.source
                    )));
                }
                for name in variable::references(&target.expr) {
                    if !names.contains(name) {
                        return Err(Error::Dashboard(format!(
                            "panel {:?} refers to undeclared variable {:?}",
                            panel.title, name
                        )));
                    }
                }
                // A text that no rule knows would leave the numbers as the
                // data source gave them. The panel would then draw a wrong
                // number with no sign of the fault.
                if let Some(input) = &target.input
                    && InputUnit::parse(input).is_none()
                {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the input unit {input:?}. The known input units \
                         are {}, each with or without /s",
                        panel.title,
                        INPUT_UNITS.join(", ")
                    )));
                }
                // An input unit turns the numbers into bytes. A panel whose
                // unit is a share or a time would draw those bytes with that
                // unit, and the number would mean nothing.
                // A strip checks the unit of each chart instead, because a
                // chart can state a unit of its own.
                if let Some(input) = &target.input
                    && panel.kind != PanelKind::Strip
                    && let Some(unit) = panel.unit.as_deref()
                    && is_not_bytes(unit)
                {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the unit {unit}, and a target of it states the \
                         input unit {input:?}. An input unit gives a count of bytes",
                        panel.title
                    )));
                }
            }
            if panel.kind == PanelKind::Grid {
                Self::validate_parts(panel)?;
            }
            crate::strip::validate(panel)?;
        }
        Ok(())
    }

    /// Checks the fields of a number on a panel of a kind that ignores them.
    ///
    /// A row panel shows no data, so it reads none of the fields `unit`,
    /// `decimals`, `scale`, `short`, `bits`, `min`, and `max`. Only a stat
    /// panel, a gauge panel, and a bar gauge panel reduce a column to one
    /// number, so only they read the field `reduce`. A person who writes such
    /// a field expects a change that the panel never draws. Each list names
    /// each kind, so the compiler asks for a decision when a new kind arrives.
    /// The arm of the kinds that read a field holds `grid`, because
    /// [`Dashboard::validate_grid_fields`] returns the error of a grid panel
    /// later. ADR 0205 in `docs/contributor/adr` records the rules.
    ///
    /// Only a table panel and a top panel read the field `ranges`. On those
    /// two kinds the fields `min`, `max`, and `ranges` set the range of the
    /// gradient alone, so a panel with no gradient ignores them. ADR 0208 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for these fields.
    fn validate_ignored_fields(panel: &Panel) -> Result<()> {
        let reads_numbers = match panel.kind {
            PanelKind::TimeSeries
            | PanelKind::Stat
            | PanelKind::Gauge
            | PanelKind::BarGauge
            | PanelKind::Table
            | PanelKind::Top
            | PanelKind::Strip
            | PanelKind::Grid => true,
            PanelKind::Row => false,
        };
        if !reads_numbers {
            for (field, stated) in [
                ("unit", panel.unit.is_some()),
                ("decimals", panel.decimals.is_some()),
                ("scale", panel.scale.is_some()),
                ("short", panel.short.is_some()),
                ("bits", panel.bits.is_some()),
                ("min", panel.min.is_some()),
                ("max", panel.max.is_some()),
            ] {
                if stated {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field {field}. Only a panel of the kind \
                         timeseries, stat, gauge, bargauge, table, top, or strip reads that \
                         field",
                        panel.title
                    )));
                }
            }
        }
        if panel.reduce.is_some() {
            match panel.kind {
                PanelKind::Stat | PanelKind::Gauge | PanelKind::BarGauge | PanelKind::Grid => {}
                PanelKind::TimeSeries
                | PanelKind::Strip
                | PanelKind::Table
                | PanelKind::Top
                | PanelKind::Row => {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field reduce. Only a panel of the kind stat, \
                         gauge, or bargauge reads that field",
                        panel.title
                    )));
                }
            }
        }
        // Only a table panel and a top panel draw a column of numbers that
        // a gradient colours. ADR 0208 in docs/contributor/adr records the
        // rule.
        let reads_ranges = match panel.kind {
            PanelKind::Table | PanelKind::Top => true,
            PanelKind::TimeSeries
            | PanelKind::Stat
            | PanelKind::Gauge
            | PanelKind::BarGauge
            | PanelKind::Strip
            | PanelKind::Row
            | PanelKind::Grid => false,
        };
        if !panel.ranges.is_empty() && !reads_ranges {
            return Err(Error::Dashboard(format!(
                "panel {:?} states the field ranges. Only a panel of the kind table or top \
                 reads that field",
                panel.title
            )));
        }
        // A table panel and a top panel read these three fields for the
        // range of the gradient alone. With no gradient the panel ignores
        // them (ADR 0208 in docs/contributor/adr).
        if reads_ranges && panel.gradient.is_none() {
            for (field, stated) in [
                ("min", panel.min.is_some()),
                ("max", panel.max.is_some()),
                ("ranges", !panel.ranges.is_empty()),
            ] {
                if stated {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field {field}, and it states no gradient. A \
                         panel of the kind table or top reads that field for the range of the \
                         gradient alone",
                        panel.title
                    )));
                }
            }
        }
        Ok(())
    }

    /// Checks each entry of the field `ranges` of a panel.
    ///
    /// An entry names a column by the text of its header, so an empty name
    /// names no column. A range holds two finite numbers, and the first number
    /// is smaller than the second, as the `min` and the `max` of a panel are.
    /// A name that no header shows has no effect, because the headers are
    /// known only while the program runs. ADR 0208 in `docs/contributor/adr`
    /// records the rules.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for the field `ranges`.
    fn validate_ranges(panel: &Panel) -> Result<()> {
        if panel.ranges.keys().any(|name| name.trim().is_empty()) {
            return Err(Error::Dashboard(format!(
                "panel {:?} states a range for a column with an empty name",
                panel.title
            )));
        }
        for (name, [low, high]) in &panel.ranges {
            if !low.is_finite() || !high.is_finite() {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the range [{low}, {high}] for the column {name:?}. Each \
                     number of a range must be finite",
                    panel.title
                )));
            }
            if low >= high {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the range [{low}, {high}] for the column {name:?}. The \
                     first number must be smaller than the second number",
                    panel.title
                )));
            }
        }
        Ok(())
    }

    /// Checks the fields of a panel that belong to the kind grid.
    ///
    /// A panel of another kind draws no cell of parts. A person who writes
    /// these fields on such a panel expects a change that the panel never
    /// draws. A grid panel reads the unit, the limits, and the thresholds in
    /// its parts. The same fields on the panel itself would have no effect.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for the fields of a grid panel.
    fn validate_grid_fields(panel: &Panel) -> Result<()> {
        if panel.kind != PanelKind::Grid {
            for (field, stated) in [
                ("order", panel.order.is_some()),
                ("by", panel.by.is_some()),
                ("columns", panel.columns.is_some()),
                ("rows", panel.rows.is_some()),
                ("border", panel.border.is_some()),
                ("part", !panel.parts.is_empty()),
            ] {
                if stated {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states the field {field}. Only a panel of the kind grid \
                         reads that field",
                        panel.title
                    )));
                }
            }
            return Ok(());
        }
        for (field, stated) in [
            ("unit", panel.unit.is_some()),
            ("decimals", panel.decimals.is_some()),
            ("scale", panel.scale.is_some()),
            ("short", panel.short.is_some()),
            ("bits", panel.bits.is_some()),
            ("min", panel.min.is_some()),
            ("max", panel.max.is_some()),
            ("reduce", panel.reduce.is_some()),
            ("threshold", !panel.thresholds.is_empty()),
        ] {
            if stated {
                return Err(Error::Dashboard(format!(
                    "panel {:?} is a grid and states the field {field}. A grid reads that \
                     field in a part, and not on the panel",
                    panel.title
                )));
            }
        }
        match panel.by.as_deref() {
            None => {
                return Err(Error::Dashboard(format!(
                    "panel {:?} is a grid and states no field by. A grid needs the name of \
                     the label that makes its cells",
                    panel.title
                )));
            }
            Some(by) if by.trim().is_empty() => {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states a field by with an empty name",
                    panel.title
                )));
            }
            Some(_) => {}
        }
        for (field, noun, limit) in [
            ("columns", "column", panel.columns),
            ("rows", "row", panel.rows),
        ] {
            let Some(limit) = limit else {
                continue;
            };
            if limit.min == Some(0) && limit.max == Some(0) {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states {field} = 0. A grid needs 1 {noun} or more",
                    panel.title
                )));
            }
            for (key, value) in [("min", limit.min), ("max", limit.max)] {
                if value == Some(0) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} states {field}.{key} = 0. A grid needs 1 {noun} or more",
                        panel.title
                    )));
                }
            }
            if let (Some(min), Some(max)) = (limit.min, limit.max)
                && min > max
            {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states {field}.min = {min} and {field}.max = {max}. The \
                     min must not be above the max",
                    panel.title
                )));
            }
        }
        if let Some(border) = panel.border {
            if border.cells && (border.columns || border.rows) {
                let key = if border.columns { "columns" } else { "rows" };
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the keys cells and {key} in the field border. A box \
                     round each cell already separates the cells",
                    panel.title
                )));
            }
            if border.join && !border.columns && !border.rows {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the key join in the field border, and it states no \
                     line. The key join needs the key columns or the key rows",
                    panel.title
                )));
            }
            if border.join && border.outer {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the keys join and outer in the field border. The \
                     lines join the frame, and they do not reach the border of the panel",
                    panel.title
                )));
            }
        }
        if panel.parts.is_empty() {
            return Err(Error::Dashboard(format!(
                "panel {:?} is a grid and holds no part. A grid needs at least one part, \
                 as in [[panel.part]]",
                panel.title
            )));
        }
        Ok(())
    }

    /// Checks each part of a grid panel.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for a part of a grid panel.
    fn validate_parts(panel: &Panel) -> Result<()> {
        let names: Vec<&str> = panel
            .targets
            .iter()
            .filter_map(|target| target.name.as_deref())
            .collect();
        for (index, part) in panel.parts.iter().enumerate() {
            let place = format!("part {} of panel {:?}", index + 1, panel.title);
            let kind = part.kind.name();
            let used: &[&str] = match part.kind {
                PartKind::Label => &["text", "width", "flex", "min_width"],
                PartKind::Chart => &[
                    "target",
                    "min",
                    "max",
                    "threshold",
                    "gradient",
                    "width",
                    "flex",
                    "min_width",
                ],
                PartKind::Bar => &[
                    "target",
                    "min",
                    "max",
                    "bar",
                    "threshold",
                    "gradient",
                    "width",
                    "flex",
                    "min_width",
                ],
                PartKind::Value => &[
                    "target",
                    "min",
                    "max",
                    "unit",
                    "decimals",
                    "scale",
                    "short",
                    "bits",
                    "threshold",
                    "gradient",
                    "unit_color",
                    "width",
                    "flex",
                    "min_width",
                ],
            };
            for (field, stated) in [
                ("text", part.text.is_some()),
                ("target", part.target.is_some()),
                ("min", part.min.is_some()),
                ("max", part.max.is_some()),
                ("bar", part.bar.is_some()),
                ("unit", part.unit.is_some()),
                ("decimals", part.decimals.is_some()),
                ("scale", part.scale.is_some()),
                ("short", part.short.is_some()),
                ("bits", part.bits.is_some()),
                ("width", part.width.is_some()),
                ("flex", part.flex.is_some()),
                ("min_width", part.min_width.is_some()),
                ("threshold", !part.thresholds.is_empty()),
                ("gradient", part.gradient.is_some()),
                ("unit_color", part.unit_color),
            ] {
                if stated && !used.contains(&field) {
                    return Err(Error::Dashboard(format!(
                        "{place} is a {kind} and states the field {field}. A {kind} does \
                         not read that field"
                    )));
                }
            }
            if part.width.is_some() && part.flex.is_some() {
                return Err(Error::Dashboard(format!(
                    "{place} states both width and flex. A part states one of the two"
                )));
            }
            if part.width.is_some() && part.min_width.is_some() {
                return Err(Error::Dashboard(format!(
                    "{place} states both width and min_width. A part with a fixed width \
                     does not shrink"
                )));
            }
            if !matches!(part.kind, PartKind::Chart | PartKind::Bar)
                && part.min_width.is_some()
                && part.flex.is_none()
            {
                return Err(Error::Dashboard(format!(
                    "{place} is a {kind} and states min_width and no flex. A {kind} that \
                     states no flex takes a fixed width, so it does not shrink"
                )));
            }
            if part.width == Some(0) {
                return Err(Error::Dashboard(format!(
                    "{place} states the width 0. A width must be 1 or more"
                )));
            }
            if part.flex == Some(0) {
                return Err(Error::Dashboard(format!(
                    "{place} states the flex 0. A flex must be 1 or more"
                )));
            }
            if part.kind == PartKind::Label {
                match part.text.as_deref() {
                    None => {
                        return Err(Error::Dashboard(format!(
                            "{place} is a label and states no text. A label needs the \
                             field text"
                        )));
                    }
                    Some("") => {
                        return Err(Error::Dashboard(format!(
                            "{place} states a text that is empty"
                        )));
                    }
                    Some(_) => {}
                }
                continue;
            }
            let Some(target) = part.target.as_deref() else {
                return Err(Error::Dashboard(format!(
                    "{place} is a {kind} and states no target. A {kind} needs the name \
                     of a target of the panel"
                )));
            };
            if !names.contains(&target) {
                let known = if names.is_empty() {
                    "No target of the panel states a name.".to_string()
                } else {
                    format!("The names of the targets are {}.", names.join(", "))
                };
                return Err(Error::Dashboard(format!(
                    "{place} names the target {target:?}, and no target of the panel has \
                     that name. {known}"
                )));
            }
            if let (Some(min), Some(max)) = (part.min, part.max)
                && min >= max
            {
                return Err(Error::Dashboard(format!(
                    "{place} has min {min} and max {max}; min must be smaller than max"
                )));
            }
            if let Some(gradient) = &part.gradient {
                if let Err(fault) = gradient.check() {
                    return Err(Error::Dashboard(format!("{place} states {fault}")));
                }
                // One rule decides the colour of a part, as it does on a
                // panel. ADR 0108 in docs/contributor/adr records the rule.
                if !part.thresholds.is_empty() {
                    return Err(Error::Dashboard(format!(
                        "{place} states a gradient and a threshold. One of the two \
                         decides the colour of a number"
                    )));
                }
            }
            let Some(unit) = part.unit.as_deref() else {
                continue;
            };
            if !UNITS.contains(&unit) {
                return Err(Error::Dashboard(format!(
                    "{place} states the unit {unit:?}, and no rule knows that unit. The \
                     known units are {}.",
                    UNITS.join(", ")
                )));
            }
            if !matches!(unit, "bytes" | "bytes/s") {
                for (field, noun, stated) in [
                    ("scale", "scale", part.scale.is_some()),
                    ("short", "short form", part.short.is_some()),
                    ("bits", "form in bits", part.bits.is_some()),
                ] {
                    if stated {
                        return Err(Error::Dashboard(format!(
                            "{place} states the field {field}, and its unit is {unit}. \
                             Only a count of bytes has a {noun}"
                        )));
                    }
                }
            }
            let input = panel
                .targets
                .iter()
                .find(|t| t.name.as_deref() == Some(target))
                .and_then(|t| t.input.as_deref());
            if let Some(input) = input
                && is_not_bytes(unit)
            {
                return Err(Error::Dashboard(format!(
                    "{place} states the unit {unit}, and its target {target:?} states the \
                     input unit {input:?}. An input unit gives a count of bytes"
                )));
            }
        }
        Ok(())
    }

    /// Checks each row panel, and each panel against the line of a row panel.
    ///
    /// A row panel holds the panels below it by their place on the grid. A
    /// panel that crossed the line of a row panel would belong to two places,
    /// so this method rejects it. A row panel spans the whole width with one
    /// row of the grid, because the renderer draws it as one line across the
    /// screen.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for a row panel.
    fn validate_rows(&self) -> Result<()> {
        for panel in &self.panels {
            let is_row = panel.kind == PanelKind::Row;
            if panel.collapsed.is_some() && !is_row {
                return Err(Error::Dashboard(format!(
                    "panel {:?} states the field collapsed. Only a panel of the kind row \
                     reads that field",
                    panel.title
                )));
            }
            if !is_row {
                continue;
            }
            let g = &panel.grid;
            if g.x != 0 || g.w != GRID_COLUMNS || g.h != 1 {
                return Err(Error::Dashboard(format!(
                    "row {:?} must span the whole grid with one row, as in \
                     grid = {{ x = 0, y = {}, w = {GRID_COLUMNS}, h = 1 }}",
                    panel.title, g.y
                )));
            }
            if !panel.targets.is_empty() {
                return Err(Error::Dashboard(format!(
                    "row {:?} holds a target. A row panel shows no data",
                    panel.title
                )));
            }
            for other in &self.panels {
                if std::ptr::eq(other, panel) {
                    continue;
                }
                let o = &other.grid;
                // The other panel covers the rows from `o.y` up to
                // `o.y + o.h`. The addition saturates, as the check of the
                // width does.
                if o.y <= g.y && g.y < o.y.saturating_add(o.h) {
                    return Err(Error::Dashboard(format!(
                        "panel {:?} crosses the line of the row {:?} at y = {}",
                        other.title, panel.title, g.y
                    )));
                }
            }
        }
        Ok(())
    }

    /// Checks every variable, and returns the name of each one.
    ///
    /// [`Dashboard::validate`] checks each target against the set that this
    /// method returns. A dashboard can therefore declare a variable after the
    /// panel that refers to it.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of the conditions that
    /// [`Dashboard::validate`] states for a variable.
    fn validate_variables(&self) -> Result<BTreeSet<&str>> {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for var in &self.variables {
            if !variable::is_name(&var.name) {
                return Err(Error::Dashboard(format!(
                    "variable {:?} has a name that no query can refer to. A name holds \
                     letters, digits and underscores, and it starts with a letter or an \
                     underscore",
                    var.name
                )));
            }
            if !names.insert(var.name.as_str()) {
                return Err(Error::Dashboard(format!(
                    "the dashboard declares two variables that carry the name {:?}",
                    var.name
                )));
            }
            match (var.options.is_empty(), &var.query) {
                (true, None) => {
                    return Err(Error::Dashboard(format!(
                        "variable {:?} states no option and no query, so it holds no choice",
                        var.name
                    )));
                }
                (false, Some(_)) => {
                    return Err(Error::Dashboard(format!(
                        "variable {:?} states both options and a query. A variable takes \
                         its choices from one place",
                        var.name
                    )));
                }
                _ => {}
            }
            if let Some(current) = &var.current
                && !var.options.is_empty()
                && !var.options.iter().any(|option| option == current)
            {
                return Err(Error::Dashboard(format!(
                    "variable {:?} states the current value {current:?}, which is not one \
                     of its options",
                    var.name
                )));
            }
            if let Some(query) = &var.query {
                if !self.sources.is_empty() && !self.sources.contains_key(&query.source) {
                    return Err(Error::Dashboard(format!(
                        "variable {:?} refers to undeclared source {:?}",
                        var.name, query.source
                    )));
                }
                if let Some(other) = variable::references(&query.expr).first() {
                    return Err(Error::Dashboard(format!(
                        "variable {:?} refers to the variable {other:?}. The query of a \
                         variable refers to no variable",
                        var.name
                    )));
                }
            }
        }
        Ok(names)
    }
}

/// One data source that a dashboard declares.
///
/// This type takes an unknown key, and it puts that key in the `options` field.
/// Each type of data source reads its own options, and this crate knows none of
/// them. A data source returns an error for an option that it does not know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceDecl {
    /// The type of the data source. The values `prometheus`, `sysinfo`, and
    /// `testdata` are examples.
    pub kind: String,
    /// The address of the data source, if the data source needs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The other settings. Each type of data source reads its own settings.
    #[serde(default, flatten)]
    pub options: BTreeMap<String, toml::Value>,
}

/// A variable that a person selects, and that a query then uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    /// The name that a query uses to refer to this variable.
    pub name: String,
    /// The name that the dashboard shows to a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The fixed choices. The `query` field supplies the choices instead when
    /// the dashboard sets that field.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The query that supplies the choices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<Query>,
    /// The choice that is now active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
}

/// One panel, and its place on the grid.
///
/// The `unit`, `decimals`, `scale`, `short`, `min`, `max`, and `thresholds`
/// fields repeat the fields of [`crate::FieldConfig`]. A data source fills the column configuration. The
/// panel wins where the two disagree, because a person wrote the panel and a
/// machine wrote the column configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// The name that the panel border shows.
    pub title: String,
    /// The type of the panel.
    pub kind: PanelKind,
    /// The name of the unit. The panel uses this name to format a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The number of decimal places that the panel shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes. The value is `iec` or `si`. A
    /// panel that states no scale takes the scale of the column, and then
    /// [`Scale::Iec`].
    ///
    /// [`Dashboard::validate`] rejects the field when the unit of the panel is
    /// `percent` or `seconds`, unless the panel is a top panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// States whether a count of bytes takes the short form, which leaves out
    /// the letter `B`. The text `1.5Ki` is the short form, and `1.5KiB` is the
    /// long form. A panel that states no value takes the form of the column, and
    /// then the long form.
    ///
    /// [`Dashboard::validate`] rejects the field when the unit of the panel is
    /// `percent` or `seconds`, unless the panel is a top panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    /// States whether a count of bytes shows in bits. The text `95.4Mibit/s`
    /// is a count in bits, and `12MiB/s` is the same rate in bytes. The column
    /// stays in bytes, and the panel multiplies each number by 8 when it
    /// writes the number. A panel that states no value takes the form of the
    /// column, and then bytes.
    ///
    /// The fields `min` and `max`, and the thresholds of the panel, use the
    /// unit that the screen shows. They count bits when this field is `true`.
    ///
    /// [`Dashboard::validate`] rejects the field when the unit of the panel is
    /// `percent` or `seconds`, unless the panel is a top panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<bool>,
    /// The smallest value that a meter shows. A gauge needs this value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The largest value that a meter shows. A gauge needs this value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The percentile of the values in the window that sets the top of the
    /// axis of values of a chart.
    ///
    /// A percentile is the value below which that percent of the values lie.
    /// The value `90` puts the top of the axis at the round number above the
    /// 90th percentile. One spike then does not push every other value into
    /// the bottom row. A chart with no field takes the round number above the
    /// largest value. A value above the top draws at the top of the plot, and the
    /// top cell of its column takes another colour. The field never puts the
    /// top above the top of a chart that states no field. The value `100`
    /// gives the axis of a chart that states no field. ADR 0157 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel. It also rejects a value that
    /// is not more than 0, and a value that is more than 100. It rejects a
    /// time series panel that states this field and the field `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_percentile: Option<f64>,
    /// The step that turns a column of numbers into the one number that a stat
    /// panel, a gauge panel, or a bar gauge panel shows.
    ///
    /// The value `None` states that the file names no step.
    /// [`Panel::reduce_in_effect`] then returns [`Reduce::Last`]. The field
    /// keeps the step `last` apart from no step, so [`Dashboard::validate`]
    /// sees the step `last` on a panel that reads no step.
    ///
    /// Only a panel of the kind [`PanelKind::Stat`], [`PanelKind::Gauge`], or
    /// [`PanelKind::BarGauge`] reads this field. [`Dashboard::validate`]
    /// rejects the field on every other kind of panel, and it rejects the step
    /// `last` there too. ADR 0205 in `docs/contributor/adr` records the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduce: Option<Reduce>,
    /// The name of the column that puts the rows of a top panel in order.
    ///
    /// The name is the text that the header of the column shows. A column of
    /// numbers puts the row that holds the largest number first. A column of
    /// text puts its text in the order from A to Z. A top panel that states no
    /// column puts its rows in order by its first column of numbers that is
    /// not an identifier. A key of the sort can choose another column while
    /// the program runs, and the field `sortable` limits the keys. ADR 0188
    /// in `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::Top`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    /// The headers of the columns that stand at the left of their cells.
    ///
    /// A table panel and a top panel stand a column of numbers at the right,
    /// header and cells. Each name in this list is the text that the header of
    /// a column shows. The panel stands that column at the left, even when the
    /// column holds numbers. A name that no header shows has no effect.
    ///
    /// Only a panel of the kind [`PanelKind::Table`] or [`PanelKind::Top`]
    /// reads this field. [`Dashboard::validate`] rejects the field on every
    /// other kind of panel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// The number of cells that each named column takes.
    ///
    /// The key is the text that the header of a column shows. The value is the
    /// number of cells of that column. A table panel and a top panel give a
    /// column of this table exactly that width. The columns that state no width
    /// share the rest of the panel in equal shares. An entry here replaces the
    /// `width` that the data source states for the column. A name that no
    /// header shows has no effect.
    ///
    /// Only a panel of the kind [`PanelKind::Table`] or [`PanelKind::Top`]
    /// reads this field. [`Dashboard::validate`] rejects the field on every
    /// other kind of panel. It also rejects a width of 0 and a name that is
    /// empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widths: BTreeMap<String, u16>,
    /// The headers of the columns that a key of the sort can select.
    ///
    /// A person puts the rows of a table panel or a top panel in order by
    /// another column with the keys `,` and `.`. A panel that states no list
    /// lets the keys select every column. A list limits the keys to the
    /// columns of its headers, in the order of the columns on the screen. An
    /// empty list turns the keys off for the panel. Each name is the text
    /// that the header of a column shows. A name that no header shows has no
    /// effect. ADR 0188 in `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::Table`] or [`PanelKind::Top`]
    /// reads this field. [`Dashboard::validate`] rejects the field on every
    /// other kind of panel. It also rejects a name that is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sortable: Option<Vec<String>>,
    /// The two limits of the lift of a top panel.
    ///
    /// A top panel in the order of a column that states
    /// [`crate::FieldConfig::lift_by`] moves a busy row up to the top. The
    /// column `lazy` of the list of the processes is such a column, and the
    /// column `cpu` lifts its rows. The field takes the form
    /// `lift = { high = 30, low = 10 }`. A limit that the field does not
    /// state takes the value of btop, and a panel that states no field takes
    /// both values of btop. [`crate::Lift::apply`] states the rule. ADR 0195
    /// in `docs/contributor/adr` records the decision.
    ///
    /// Only a panel of the kind [`PanelKind::Top`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a limit that is negative or that is not finite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lift: Option<Lift>,
    /// The headers of more columns that take the thresholds of the panel.
    ///
    /// The thresholds of a top panel colour the column of its field `sort`,
    /// also while a key gives the order to another column. Each column that
    /// this list names takes the same thresholds, whichever column gives the
    /// order. It takes none of the other settings of the panel. A name that no header
    /// shows has no effect. The built-in dashboard names the column `cpu`, so
    /// both `cpu` and `lazy` keep their colours. ADR 0195 in
    /// `docs/contributor/adr` records the rule.
    ///
    /// Only a panel of the kind [`PanelKind::Top`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel,
    /// and it rejects a name that is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threshold_columns: Vec<String>,
    /// The range of the gradient for each named column.
    ///
    /// The key is the text that the header of a column shows. The value holds
    /// two numbers, the low end and the high end of the range, as in
    /// `ranges = { cpu = [0, 100], MemB = [0, 4000000000] }`. The numbers
    /// count bits when the panel shows the column in bits, as `min` and `max`
    /// do. A name that no header shows has no effect.
    ///
    /// A table panel gives each column its own range. The column takes the
    /// entry of this table first, and then the `min` and the `max` of the
    /// panel. It then takes the range that the data source attached to the
    /// column, and then its own smallest and largest number. A top panel
    /// colours the column of its field `sort` with the gradient. It also
    /// colours each column that this table names, whatever column gives the
    /// order.
    /// The `min` and the `max` of a top panel describe the column of its
    /// field `sort` alone. ADR 0208 in `docs/contributor/adr` records the
    /// rules.
    ///
    /// Only a panel of the kind [`PanelKind::Table`] or [`PanelKind::Top`]
    /// reads this field, and only with a gradient. [`Dashboard::validate`]
    /// rejects the field on every other kind of panel, and on such a panel
    /// with no gradient. It also rejects a name that is empty and a number
    /// that is not finite. It rejects a range whose first number is not
    /// smaller than its second number.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ranges: BTreeMap<String, [f64; 2]>,
    /// States whether a row panel starts collapsed.
    ///
    /// A collapsed row panel hides the panels that it holds, and the panels
    /// below it move up. A person can collapse and expand a row panel while
    /// the program runs. This field states the first state alone, and the
    /// program never writes the file.
    ///
    /// Only a panel of the kind [`PanelKind::Row`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsed: Option<bool>,
    /// States the side of the label column where the labels of the axis of
    /// values stand.
    ///
    /// A chart keeps a column of cells at its left edge for those labels. The
    /// value `right` ends each label at the axis, and the value `left` starts
    /// each label at the edge of the panel. A panel that states no value uses
    /// [`LabelAlign::Right`].
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value_labels: Option<LabelAlign>,
    /// States the form of the value axis of a chart.
    ///
    /// The value `full` draws a column of value labels and a line. The values
    /// `inside` and `inside right` draw no such column. They write the two
    /// ends of the range inside the plot. A panel that states no value uses
    /// [`ChartAxis::Full`]. This field does not set the time axis. The field
    /// `time_labels` sets it.
    ///
    /// The text `inside with time` still loads, as an old name for `inside`.
    /// ADR 0164 in `docs/contributor/adr` records the rule.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    /// It also rejects a panel that states `value_labels` and a form other
    /// than `full`, because such a chart has no label column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<ChartAxis>,
    /// States the time axis of a chart.
    ///
    /// The value `below` draws the labels in a row below the line of the axis
    /// of time. The value `in the line` writes the labels into that line, and
    /// the plot takes the row below it. The value `none` draws no line and no
    /// label, and the plot takes those rows. The value `inside` writes the
    /// line and the labels over one row of the plot, and the plot takes the
    /// rows of the axis. A panel that states no value uses
    /// [`TimeLabelPlace::Below`], for every value of `axis`. ADR 0142, ADR
    /// 0164, and ADR 0168 in `docs/contributor/adr` record the rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_labels: Option<TimeLabelPlace>,
    /// The width of the label column of a chart, as a count of cells.
    ///
    /// A chart keeps a column of cells at the left of its plot for the labels
    /// of the axis of values. The column takes a width that the chart plans
    /// before the data arrives, and the width never follows the values that
    /// the chart holds now. This field states that width. A panel that states
    /// no width plans it from the range of the axis when both ends are known.
    /// Otherwise it plans it from the widest label of the unit. A label that is wider than the
    /// column shows the symbol `—` in place of its number. ADR 0161 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel. It also rejects a value that is
    /// not from 1 to [`MAX_LABEL_WIDTH`]. It rejects a panel whose `axis` is
    /// not `full`, because such a chart has no label column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_width: Option<u16>,
    /// States the height of the bars of a bar gauge panel.
    ///
    /// The value `full` fills the whole height of each row. The values `half`,
    /// `third`, and `line` draw a thinner bar in the middle of the row. A panel
    /// that states no value uses [`BarHeight::Full`].
    ///
    /// Only a panel of the kind [`PanelKind::BarGauge`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<BarHeight>,
    /// States whether each meter of a gauge panel draws its range row.
    ///
    /// The range row stands below the bar. It writes the smallest value of
    /// the range at the left, and the largest value at the right. The value
    /// `false` draws no range row, and the bar takes that row. The value
    /// `true`, and a panel that states no value, draw the row.
    /// [`Panel::draws_range_row`] tells the fact. ADR 0199 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::Gauge`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range_row: Option<bool>,
    /// States the width of one step of the grid of time of a chart.
    ///
    /// A chart puts each point on a grid of time that does not move with the
    /// window. The value `exact` gives a step of the width of the window
    /// divided by the columns of the plot. The value `round` gives a round
    /// step, such as 1 second. A panel that states no value uses
    /// [`StepWidth::Exact`]. ADR 0113 in `docs/contributor/adr` records the
    /// rule.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StepWidth>,
    /// The marker that this chart draws with.
    ///
    /// The texts are `braille`, `octant`, `half block`, `block`, `line`, and
    /// `heavy line`. A chart that states a marker always draws with it. The
    /// field `marker` of the dashboard and the key `m` of the program do not
    /// change it. A chart that states no marker draws with the marker of the
    /// dashboard. ADR 0138 in `docs/contributor/adr` states the rule.
    ///
    /// A stacked chart draws with braille in place of `line` and `heavy line`
    /// ([`Marker::for_chart`]). [`Dashboard::validate`] therefore rejects the
    /// two texts on a panel whose charts all stack (ADR 0210).
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<Marker>,
    /// States whether a chart stacks its series.
    ///
    /// The value `true` draws each series on top of the sum of the series
    /// before it. The upper edge of the last series is then the sum of all of
    /// them. The first series lies at the bottom. Each series shows as a band
    /// of its own colour. A panel that states no value, or `false`, draws each
    /// series from the bottom of the axis, and the areas lie one behind the
    /// other. [`Panel::stacks`] tells the fact. ADR 0140 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] or
    /// [`PanelKind::Strip`] reads this field. [`Dashboard::validate`] rejects
    /// the field on every other kind of panel.
    /// It also rejects a stack with a target that draws below the zero line,
    /// and a stack with a gradient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_series: Option<bool>,
    /// States the place of the legend of a chart.
    ///
    /// The value `box` draws the legend of today, in a box in a corner of the
    /// plot. The value `border` writes the legend in the top border of the
    /// panel, at the right end. The value `none` draws no legend. A panel that
    /// states no value uses [`ChartLegend::Box`]. ADR 0159 in
    /// `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// A strip panel writes a header row above each chart in place of a
    /// legend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend: Option<ChartLegend>,
    /// The number of decimal places of the values in the legend of a chart.
    ///
    /// The value `0` writes each value of the legend as a whole number of at
    /// most three digits, with the letter of its scale: `9Ki/s`, `920Ki/s`,
    /// and `1Mi/s`. A number that rounds to 1000 takes the next letter. A
    /// panel that states no value writes the values of its legend in the
    /// form of the axis of values. The field changes the legend alone. The
    /// labels of the axis, and the end of an axis that follows a percentile,
    /// keep their form. ADR 0173 in `docs/contributor/adr` records the
    /// rules.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects the field on a panel whose legend is not in the border
    /// (`legend = "border"`), because only that legend shows values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_decimals: Option<u8>,
    /// The gradient that colours a chart by the height of each cell, or a
    /// number by its value.
    ///
    /// The field accepts `true`, `false`, or a table. The value `true` gives
    /// the default gradient: `green`, `yellow`, and `red`, in equal parts of
    /// a range of values. A table states the colours, the levels, and the
    /// blend, and [`Gradient`] describes each of them. The value `false` gives
    /// no gradient, as a panel that states no field does.
    ///
    /// A panel of the kind [`PanelKind::TimeSeries`] colours a chart. A chart
    /// that draws exactly one series uses the gradient, and the range is the
    /// axis of values. A chart that draws two series or more keeps the colour
    /// of each series. ADR 0102 in `docs/contributor/adr` states the rule. A
    /// panel of the kind [`PanelKind::Strip`] gives its gradient to each chart
    /// that states no gradient.
    ///
    /// A panel of the kind [`PanelKind::Stat`], [`PanelKind::Gauge`],
    /// [`PanelKind::BarGauge`], [`PanelKind::Table`], or [`PanelKind::Top`]
    /// colours a number by its value. The range is the `min` and the `max` of
    /// the panel, then of the column, then of the data. Such a panel cannot
    /// state a threshold too, because one rule decides the colour. ADR 0108
    /// states the rule.
    ///
    /// [`Dashboard::validate`] rejects the field on a panel of the kind
    /// [`PanelKind::Row`], which shows no data.
    #[serde(
        default,
        deserialize_with = "crate::gradient::read_field",
        skip_serializing_if = "Option::is_none"
    )]
    pub gradient: Option<Gradient>,
    /// States whether the unit of a number takes the colour of the number.
    ///
    /// A number and its unit form one text, for example `53°C`. The colour of a
    /// gradient, of a threshold, or of the series applies to the digits. The
    /// unit takes the style of plain text, unless this field is `true`. The
    /// field is `false` when the panel states no value. ADR 0129 in
    /// `docs/contributor/adr` records the rule.
    ///
    /// A panel of the kind [`PanelKind::Stat`], [`PanelKind::Gauge`],
    /// [`PanelKind::BarGauge`], [`PanelKind::Table`], or [`PanelKind::Top`]
    /// reads this field. [`Dashboard::validate`] rejects the field on a panel
    /// of the kind [`PanelKind::TimeSeries`], [`PanelKind::Strip`], or
    /// [`PanelKind::Row`], and on a grid panel. A part of the kind `value` states the field in a grid.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unit_color: bool,
    /// The order in which the cells of a grid panel fill the panel.
    ///
    /// The value `rows` fills a row from left to right before it starts the
    /// next row. The value `columns` fills a column from the top before it
    /// starts the next column, and it balances the columns when every cell
    /// fits. A grid panel that states no order uses [`GridOrder::Rows`].
    ///
    /// Only a panel of the kind [`PanelKind::Grid`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<GridOrder>,
    /// The name of the label that makes the cells of a grid panel.
    ///
    /// The panel makes one cell for each value of this label. The name `core`
    /// makes one cell for each core of a processor.
    ///
    /// A panel of the kind [`PanelKind::Grid`] needs this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a name that is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The name of the label that splits the series of a chart into groups.
    ///
    /// Each value of the label is one group. The chart draws one group at a
    /// time, and the person chooses the group from a menu. The name
    /// `interface` gives one group for each network interface. The list of
    /// groups starts with the group `all`, which draws each series that
    /// carries no value of the label. [`crate::group`] states the rules, and
    /// ADR 0169 in `docs/contributor/adr` records them.
    ///
    /// The field [`Panel::by`] of a grid panel also names a label. A grid
    /// draws every value at once, one cell for each value. This field draws
    /// one value at a time.
    ///
    /// Only a panel of the kind [`PanelKind::TimeSeries`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a name that is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_by: Option<String>,
    /// The limits of the count of columns of a grid panel.
    ///
    /// A number states an exact count, as in `columns = 2`. A table states a
    /// smallest count, a largest count, or both, as in
    /// `columns = { min = 1, max = 4 }`. The panel takes the fewest columns
    /// that show every cell, inside these limits. A grid panel that states no
    /// limit takes any count that fits.
    ///
    /// Only a panel of the kind [`PanelKind::Grid`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a limit of 0, and a `min` that is above the `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Limit>,
    /// The limits of the count of rows of a grid panel.
    ///
    /// The field takes the same forms as [`Panel::columns`]. The panel uses
    /// the rows of its area, and not more rows than the largest count.
    ///
    /// Only a panel of the kind [`PanelKind::Grid`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a limit of 0, and a `min` that is above the `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Limit>,
    /// The lines that a grid panel draws between its cells.
    ///
    /// The field is a table of keys, as in `border = { columns = true }`.
    /// [`GridBorder`] describes each key. A grid panel that states no border
    /// draws no line. It draws the same panel as a grid panel that states every
    /// key as false. ADR 0125 in `docs/contributor/adr` records the rules.
    ///
    /// Only a panel of the kind [`PanelKind::Grid`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    /// It also rejects a `join` that has no line to join, a `join` with an
    /// `outer`, and a `cells` with a line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<GridBorder>,
    /// The place of the panel on the grid.
    pub grid: GridPos,
    /// The thresholds that change the colour of a value.
    ///
    /// A panel of the kind [`PanelKind::Stat`], [`PanelKind::Gauge`],
    /// [`PanelKind::BarGauge`], [`PanelKind::Table`], or [`PanelKind::Top`]
    /// reads the list. [`Dashboard::validate`] rejects a threshold on a panel
    /// of the kind [`PanelKind::TimeSeries`], [`PanelKind::Strip`], or
    /// [`PanelKind::Row`], which colours no number by a threshold. A grid
    /// panel states its thresholds in its parts. ADR 0200 in
    /// `docs/contributor/adr` records the rule.
    #[serde(default, rename = "threshold", skip_serializing_if = "Vec::is_empty")]
    pub thresholds: Vec<Threshold>,
    /// The queries that supply the data for this panel.
    #[serde(default, rename = "target", skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Target>,
    /// The parts of each cell of a grid panel, in the order that the cell
    /// draws them.
    ///
    /// A grid panel needs at least one part. [`Part`] describes each kind of
    /// part. Only a panel of the kind [`PanelKind::Grid`] reads this list.
    /// [`Dashboard::validate`] rejects the list on every other kind of panel.
    #[serde(default, rename = "part", skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// The charts of a strip panel, from the top of the panel to the bottom.
    ///
    /// A strip panel needs at least one chart. [`StripChart`] describes the
    /// fields of a chart. Only a panel of the kind [`PanelKind::Strip`] reads
    /// this list. [`Dashboard::validate`] rejects the list on every other kind
    /// of panel. ADR 0149 in `docs/contributor/adr` records the rules.
    #[serde(default, rename = "chart", skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<StripChart>,
    /// States what a strip panel does with a chart that holds no series.
    ///
    /// The value `stays` keeps the rows of the chart, and the chart writes
    /// `no data` in its plot. The value `leaves` gives the rows of the chart to
    /// the other charts. A panel that states no value uses
    /// [`EmptyChart::Stays`].
    ///
    /// Only a panel of the kind [`PanelKind::Strip`] reads this field.
    /// [`Dashboard::validate`] rejects the field on every other kind of panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty_chart: Option<EmptyChart>,
}

/// The order in which the cells of a grid panel fill the panel.
///
/// The variant [`GridOrder::Rows`] fills a row from left to right before it
/// starts the next row. The variant [`GridOrder::Columns`] fills a column from
/// the top before it starts the next column. A panel of 4 rows and 8 cells
/// shows the difference. In row order, the first row holds the cells 0 to 3.
/// In column order, the first column holds the cells 0 to 3. When every cell
/// fits, column order balances the columns: 10 cells fill two columns of 5.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GridOrder {
    /// The cells fill a row from left to right. This value is the default
    /// value.
    #[default]
    Rows,
    /// The cells fill a column from top to bottom.
    Columns,
}

/// The lines that a grid panel draws between its cells.
///
/// Each key is false when the dashboard file does not state it. The writer of
/// the dashboard leaves out a key that is false.
///
/// ```toml
/// border = { columns = true, join = true }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridBorder {
    /// Draws a line between two columns of cells.
    #[serde(default, skip_serializing_if = "is_false")]
    pub columns: bool,
    /// Draws a line between two rows of cells.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rows: bool,
    /// Joins the lines of `columns` and `rows` to the border of the panel.
    /// The key needs `columns` or `rows`, and it does not combine with `outer`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub join: bool,
    /// Draws a frame round the grid, inside the border of the panel.
    #[serde(default, skip_serializing_if = "is_false")]
    pub outer: bool,
    /// Draws a box round each cell. The key does not combine with `columns` or
    /// `rows`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cells: bool,
}

/// Returns true when a value is false. A field of a table uses this function
/// to leave a false value out of the output.
fn is_false(value: &bool) -> bool {
    !*value
}

/// The smallest and the largest count of columns or of rows of a grid panel.
///
/// The dashboard file writes a limit in one of two forms. A number states an
/// exact count: `columns = 2` stands for a `min` of 2 and a `max` of 2. A table
/// states either key, or both: `columns = { min = 1, max = 4 }`. A key that the
/// table omits states no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Limit {
    /// The smallest count. A grid panel uses no fewer, when that many fit.
    pub min: Option<u16>,
    /// The largest count. A grid panel never uses more.
    pub max: Option<u16>,
}

impl Limit {
    /// Returns the limit that states one exact count.
    pub fn exact(count: u16) -> Self {
        Self {
            min: Some(count),
            max: Some(count),
        }
    }
}

/// The table form of a [`Limit`]. The type rejects a key that it does not
/// know.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    min: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max: Option<u16>,
}

impl Serialize for Limit {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match (self.min, self.max) {
            (Some(min), Some(max)) if min == max => serializer.serialize_u16(min),
            (min, max) => LimitTable { min, max }.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Limit {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        struct Reader;

        impl<'de> serde::de::Visitor<'de> for Reader {
            type Value = Limit;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a count, or a table with the keys min and max")
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> std::result::Result<Limit, E> {
                u16::try_from(value)
                    .map(Limit::exact)
                    .map_err(|_| E::invalid_value(serde::de::Unexpected::Unsigned(value), &self))
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> std::result::Result<Limit, E> {
                u16::try_from(value)
                    .map(Limit::exact)
                    .map_err(|_| E::invalid_value(serde::de::Unexpected::Signed(value), &self))
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> std::result::Result<Limit, A::Error> {
                let table =
                    LimitTable::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(Limit {
                    min: table.min,
                    max: table.max,
                })
            }
        }

        deserializer.deserialize_any(Reader)
    }
}

/// The type of a part of a cell of a grid panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PartKind {
    /// A text that names the cell. The part reads the fields `text`, `width`,
    /// `flex`, and `min_width`.
    Label,
    /// A small chart of one row. The part reads the fields `target`, `min`,
    /// `max`, `threshold`, `gradient`, `width`, `flex`, and `min_width`.
    Chart,
    /// A bar of one row, for the newest number of a series. The part reads the
    /// fields `target`, `min`, `max`, `bar`, `threshold`, `gradient`, `width`,
    /// `flex`, and `min_width`. ADR 0121 in `docs/contributor/adr` records the
    /// part.
    Bar,
    /// The last number of a series, as text. The part reads the fields
    /// `target`, `unit`, `decimals`, `scale`, `short`, `bits`, `threshold`,
    /// `gradient`, `unit_color`, `width`, `flex`, and `min_width`.
    Value,
}

impl PartKind {
    /// Returns the name that the file uses for this kind.
    pub fn name(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Chart => "chart",
            Self::Bar => "bar",
            Self::Value => "value",
        }
    }
}

/// One part of a cell of a grid panel.
///
/// A cell is one row of text. It draws its parts in the order of the list, from
/// left to right. The field `kind` selects the type of the part, and each type
/// reads some of the other fields. [`Dashboard::validate`] returns an error for
/// a field that the type of the part does not read.
///
/// The fields `unit`, `decimals`, `scale`, `short`, and `bits` repeat the
/// fields of [`Panel`], and a value part reads them. A grid panel reads none of
/// those fields on the panel itself.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The type of the part.
    pub kind: PartKind,
    /// The pattern of the text of a label part.
    ///
    /// A name between two pairs of brace brackets reads a label of the series.
    /// The pattern `C{{core}}` is an example. [`crate::legend`] states the
    /// whole rule. A label part needs this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The name of the target that gives the series of a chart part, of a
    /// bar part, or of a value part. The name is the field `name` of a target of
    /// the same panel. A chart part, a bar part, and a value part need this
    /// field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The number at the bottom of a chart part, and the number at the empty
    /// end of a bar part. A chart that states no number reads the lowest number
    /// of its series. A bar that states no number reads the smallest last
    /// number of all the cells. A value part reads this field for the range of
    /// its gradient alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The number at the top of a chart part, and the number at the full end
    /// of a bar part. A chart that states no number reads the highest number of
    /// its series. A bar that states no number reads the largest last number
    /// of all the cells. A value part reads this field for the range of its
    /// gradient alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// The form of a bar part: `full`, `half`, `third`, or `line`. A bar that
    /// states no form uses [`BarHeight::Full`]. The forms are the forms of the
    /// field `bar` of a bar gauge panel. Only a bar part reads this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<BarHeight>,
    /// The name of the unit of a value part. [`UNITS`] lists the names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The number of decimal places of a value part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes in a value part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// States whether a value part writes a count of bytes in the short form.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    /// States whether a value part writes a count of bytes in bits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bits: Option<bool>,
    /// The fixed width of a part, in cells. A part that states a width takes
    /// exactly that width. A width must be 1 or more. A part must not state
    /// both `width` and `flex`.
    ///
    /// A part that states neither field takes a width from its kind. A label
    /// takes the width of its widest text. A value takes the width that its
    /// unit needs. A chart and a bar take `flex = 1`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u16>,
    /// The share of the room that stays, as a whole number. The parts that
    /// state a flex share the cells that the fixed parts leave, in the ratio of
    /// their numbers. A part that states `flex = 2` takes twice the width of a
    /// part that states `flex = 1`. The number must be 1 or more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex: Option<u16>,
    /// The smallest width of a part that has a flex, in cells. The field is a
    /// whole number of 0 or more. A part whose share of the room is below this
    /// number takes this number, and the other flex parts share the rest. A
    /// part that states `min_width = 0` can shrink to nothing. It then draws
    /// nothing and takes no gap, and it leaves its room to the other flex
    /// parts.
    ///
    /// A part that states no `min_width` takes 4. A chart part and a bar part can
    /// state this field with no `flex`, because each takes `flex = 1`. A label part or a
    /// value part must state a `flex` with it. A part must not state both
    /// `width` and `min_width`, because a fixed part does not shrink. ADR 0118
    /// in `docs/contributor/adr` records the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<u16>,
    /// The thresholds that change the colour of a chart part, of a bar part, or
    /// of a value part.
    #[serde(default, rename = "threshold", skip_serializing_if = "Vec::is_empty")]
    pub thresholds: Vec<Threshold>,
    /// The gradient that colours a chart part, a bar part, or a value part by
    /// its number.
    ///
    /// The field accepts the three forms of the field `gradient` of a panel:
    /// `true`, `false`, or a table that states the colours, the levels, and the
    /// blend. A value part takes the colour of the gradient at the last number
    /// of its series, and so does a bar part. A chart part takes the colour of
    /// the gradient at the value of each character (ADR 0117 in
    /// `docs/contributor/adr`). The range of the gradient is the `min` and the
    /// `max` of the part.
    /// A part that states no limit takes the smallest and the largest last
    /// number of all the cells. A part that states a gradient must not state a
    /// threshold. A label part cannot state this field. ADR 0106 in
    /// `docs/contributor/adr` records the rule.
    #[serde(
        default,
        deserialize_with = "crate::gradient::read_field",
        skip_serializing_if = "Option::is_none"
    )]
    pub gradient: Option<Gradient>,
    /// States whether the unit of a value part takes the colour of its number.
    ///
    /// The field is `false` when the part states no value. The unit then takes
    /// the style of plain text, and only the digits take the colour. Only a
    /// part of the kind `value` reads this field. The field means the same as
    /// the field `unit_color` of a panel. ADR 0129 in `docs/contributor/adr`
    /// records the rule.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unit_color: bool,
}

impl Panel {
    /// Returns `true` when one target of the panel draws below the zero line.
    ///
    /// A panel that returns `true` here draws a diverging chart. ADR 0111 in
    /// `docs/contributor/adr` states the rule.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Dashboard;
    /// let text = r#"
    /// title = "board"
    /// [[panel]]
    /// title = "network"
    /// kind = "timeseries"
    /// grid = { x = 0, y = 0, w = 12, h = 8 }
    /// [[panel.target]]
    /// source = "machine"
    /// expr = "network.rx"
    /// [[panel.target]]
    /// source = "machine"
    /// expr = "network.tx"
    /// below = true
    /// "#;
    /// let dashboard = Dashboard::from_toml(text).unwrap();
    /// assert!(dashboard.panels[0].diverges());
    /// ```
    pub fn diverges(&self) -> bool {
        self.targets.iter().any(|target| target.below == Some(true))
    }

    /// Returns `true` when the panel draws charts of values against time.
    ///
    /// A panel of the kind [`PanelKind::TimeSeries`] draws one chart. A panel
    /// of the kind [`PanelKind::Strip`] draws several charts, one above the
    /// other. Both kinds read the fields `axis`, `value_labels`,
    /// `time_labels`, `step`, `marker`, and `stack_series`, and the field
    /// `below` of a target.
    pub fn draws_charts(&self) -> bool {
        matches!(self.kind, PanelKind::TimeSeries | PanelKind::Strip)
    }

    /// Returns `true` when the panel states `stack_series = true`.
    ///
    /// A panel that returns `true` here draws a stacked chart. ADR 0140 in
    /// `docs/contributor/adr` states the rules.
    pub fn stacks(&self) -> bool {
        self.stack_series == Some(true)
    }

    /// Returns `true` when the panel draws a stacked chart.
    ///
    /// A strip panel draws one when one of its charts has a stack.
    /// [`StripChart::fields_in`] holds the rule for a chart. A panel of each
    /// other kind follows [`Panel::stacks`].
    ///
    /// The marker for the points of a panel is [`Marker::for_chart`] with this
    /// value. The charts of a strip panel share one grid of time. A strip panel
    /// with one stacked chart therefore takes the grid of braille for each of
    /// its charts (ADR 0210 in `docs/contributor/adr`).
    pub fn draws_a_stack(&self) -> bool {
        if self.kind == PanelKind::Strip {
            self.charts
                .iter()
                .any(|chart| chart.fields_in(self).stack_series)
        } else {
            self.stacks()
        }
    }

    /// Returns the text of the line marker that the panel states, or `None`
    /// when the panel states no line marker.
    pub(crate) fn line_marker(&self) -> Option<&'static str> {
        match self.marker? {
            Marker::Line => Some("line"),
            Marker::HeavyLine => Some("heavy line"),
            Marker::Braille | Marker::Octant | Marker::HalfBlock | Marker::Block => None,
        }
    }

    /// Returns `false` when the panel states `range_row = false`.
    ///
    /// A gauge panel that returns `true` here draws the range row below the
    /// bar of each meter. A panel that states no field returns `true`. ADR
    /// 0199 in `docs/contributor/adr` states the rules.
    pub fn draws_range_row(&self) -> bool {
        self.range_row != Some(false)
    }

    /// Returns the step that turns a column of numbers into one number.
    ///
    /// Returns [`Reduce::Last`] when the panel states no field `reduce`.
    pub fn reduce_in_effect(&self) -> Reduce {
        self.reduce.unwrap_or_default()
    }

    /// Returns the step that the queries of the panel state in
    /// [`crate::QueryRequest::reduce`].
    ///
    /// Returns [`Panel::reduce_in_effect`] for a panel that shows one number for
    /// each series: a stat panel, a gauge panel, and a bar gauge panel. Returns
    /// `None` for each other kind of panel. ADR 0223 in `docs/contributor/adr`
    /// records the rule.
    pub fn reduce_of_queries(&self) -> Option<Reduce> {
        matches!(
            self.kind,
            PanelKind::Stat | PanelKind::Gauge | PanelKind::BarGauge
        )
        .then(|| self.reduce_in_effect())
    }
}

/// Returns `true` when a value of the field `max_percentile` is more than 0
/// and not more than 100. A value that is not a number returns `false`.
pub(crate) fn percentile_is_correct(percent: f64) -> bool {
    percent > 0.0 && percent <= 100.0
}

/// One query that belongs to a panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// The name of this target.
    ///
    /// The runtime writes the name on each frame of the answer, in the field
    /// [`crate::Frame::target`]. A panel can then tell the frames of one target
    /// from the frames of another target. A target that states no name leaves
    /// that field empty. A name must not be empty, and two targets of one
    /// panel must not state the same name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The name of the data source that answers this query.
    pub source: String,
    /// The query text. Only the data source reads this text.
    pub expr: String,
    /// The patterns that build the name of each series, from the longest name
    /// to the shortest name.
    ///
    /// A name between two pairs of brace brackets reads a label of the column.
    /// The pattern `{{instance}}` is an example. The reserved word
    /// `{{__name__}}` reads the name of the column itself.
    /// [`crate::legend`] states the whole rule.
    ///
    /// The file states one text, as in `legend = "user"`, or a list of texts,
    /// as in `legend = ["user", "usr", "u"]`. One text is a list of one name.
    /// The first name is the name of the series. A legend that does not fit
    /// takes the next name, and then the name after it.
    /// [`crate::legend::apply_names`] states that rule, and ADR 0165 in
    /// `docs/contributor/adr` records it. The writer writes a list of one name
    /// as one text.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_legend_names",
        serialize_with = "write_legend_names"
    )]
    pub legend: Option<Vec<String>>,
    /// The unit that the tool behind the query reports.
    ///
    /// The runtime multiplies each number of the answer so that it holds
    /// bytes, or bytes for each second. The tool can report bytes or bits.
    /// The values for bytes are `B`, `kB`, `KB`, `MB`, `GB`, `TB`, `KiB`,
    /// `MiB`, `GiB`, and `TiB`. The values for bits are `bit`, `kbit`,
    /// `Kbit`, `Mbit`, `Gbit`, `Tbit`, `Kibit`, `Mibit`, `Gibit`, and `Tibit`.
    /// Each value can end in `/s`. [`crate::INPUT_UNITS`] holds the list. A
    /// target that states no unit leaves the numbers as the data source gave
    /// them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// States whether a chart draws each series of this target below its zero
    /// line.
    ///
    /// A diverging chart holds a zero line inside its plot. Some series grow
    /// up from that line, and the others grow down from it. A time series
    /// panel diverges when one of its targets states `true` here. A chart of
    /// a strip panel diverges when one of the targets that it names states
    /// `true` here. The chart
    /// mirrors the series, and the numbers stay as the data source gave them.
    /// The runtime writes this value into [`crate::FieldConfig::below`] of
    /// each series of the answer. A target that states no value draws above
    /// the line. ADR 0111 in `docs/contributor/adr` states the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<bool>,
}

/// Reads the field `legend` of a target: one text, or a list of texts.
///
/// The reader accepts an empty list and an empty name.
/// [`Dashboard::validate`] returns the error for each of them, with the title
/// of the panel, as it does for each other fault of a target.
fn read_legend_names<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Vec<String>>, D::Error> {
    struct Names;

    impl<'de> serde::de::Visitor<'de> for Names {
        type Value = Vec<String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a name, or a list of names from the longest to the shortest")
        }

        fn visit_str<E: serde::de::Error>(self, name: &str) -> std::result::Result<Self::Value, E> {
            Ok(vec![name.to_string()])
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut names = Vec::new();
            while let Some(name) = seq.next_element::<String>()? {
                names.push(name);
            }
            Ok(names)
        }
    }

    deserializer.deserialize_any(Names).map(Some)
}

/// Writes the field `legend` of a target. A list of one name becomes one
/// text.
fn write_legend_names<S: serde::Serializer>(
    names: &Option<Vec<String>>,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    match names.as_deref() {
        Some([name]) => serializer.serialize_str(name),
        _ => serializer.collect_seq(names.iter().flatten()),
    }
}

/// Checks the field `legend` of a target of the panel `panel`.
///
/// The list must hold one name or more. No name can be empty, and each name
/// must take fewer cells than the name before it. Take a name that is as wide
/// as the name before it. Where that name does not fit, the name before it
/// does not fit either. The legend would therefore never draw it.
///
/// The function measures the text of each name as the file writes it, and a
/// pattern can build a wider name. ADR 0165 in `docs/contributor/adr` states
/// the rules.
fn check_legend_names(panel: &str, names: &[String]) -> Result<()> {
    if names.is_empty() {
        return Err(Error::Dashboard(format!(
            "panel {panel:?} states the field legend of a target as an empty list. The list \
             needs one name or more"
        )));
    }
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(Error::Dashboard(format!(
            "panel {panel:?} states an empty name in the field legend of a target"
        )));
    }
    for pair in names.windows(2) {
        let [longer, shorter] = pair else {
            continue;
        };
        if UnicodeWidthStr::width(shorter.as_str()) >= UnicodeWidthStr::width(longer.as_str()) {
            return Err(Error::Dashboard(format!(
                "panel {panel:?} states the legend names {longer:?} and {shorter:?} in this \
                 order. Each name of the list must take fewer cells than the name before it"
            )));
        }
    }
    Ok(())
}

impl Target {
    /// Returns this target as a [`Query`].
    ///
    /// The method puts the value of each variable into the text of the query.
    /// [`crate::variable::apply`] holds that rule, and the `values` parameter
    /// takes the value that each variable holds now. A data source therefore
    /// reads the value that a person selected, and it reads no name of a
    /// variable.
    ///
    /// The method takes those values as a parameter, and it reads no state of
    /// its own. A caller cannot build the query of a target without them, so
    /// no caller can send a name to a data source by mistake.
    ///
    /// The query holds no pattern. A data source answers the query, and
    /// [`crate::legend::apply`] then applies the pattern to that answer. The
    /// pattern belongs to the side that draws, so it never reaches a data
    /// source. The input unit follows the same rule. The runtime converts the
    /// numbers of the answer, and the data source never reads the unit.
    pub fn to_query(&self, values: &BTreeMap<String, String>) -> Query {
        Query {
            source: self.source.clone(),
            expr: variable::apply(&self.expr, values),
        }
    }
}

/// The rule that gives one width to the charts of a stack.
///
/// A stack is the set of panels that hold the same columns of the grid, one
/// above another.
///
/// A chart keeps a column of cells at its left edge. That column holds the
/// labels of the axis of values. The chart plans the width of that column from
/// its own unit and range, before the data arrives (ADR 0161 in
/// `docs/contributor/adr`). A panel that shows a share of use writes `100%`,
/// and a panel that shows a rate writes `8.3GiB/s`. The second panel therefore
/// draws the narrower chart. A person who reads one panel above the other reads two
/// axes of time that start at different cells.
///
/// This rule states what a dashboard does about that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    /// Each panel measures its own labels. This value is the default value.
    #[default]
    None,
    /// Every chart of a stack starts at the same cell.
    ///
    /// The renderer measures the labels of every panel of the stack. It then
    /// gives the widest of those measurements to each panel of that stack.
    /// Every axis of time of the stack then starts at the same cell, and a
    /// person reads one moment in one place.
    ///
    /// Two panels hold the same columns of the grid when they state the same
    /// `x` and the same `w`. Two panels of different widths keep their own
    /// measurements, because two such charts cannot start and end at the same
    /// two cells.
    Column,
}

impl Align {
    /// Returns `true` for the rule that a dashboard uses while it states no
    /// rule.
    ///
    /// The TOML writer asks this question. It leaves the field out of the
    /// document when the answer is `true`.
    fn is_default(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// The clock that writes each time of day of a dashboard.
///
/// A dashboard writes a time of day in four places: the title bar, the status
/// row, the labels of a chart that shows a held range, and the time column of
/// a table. This value selects the clock of all four, so one dashboard never
/// shows two clocks.
///
/// The TOML file takes one of two names:
///
/// ```toml
/// clock = "utc"
/// clock = "local"
/// ```
///
/// This crate reads no time zone. The crate `thunderbox-dashboard` reads the
/// zone of the machine for a dashboard that states [`Clock::Local`]. ADR 0137
/// in `docs/contributor/adr` states the reason.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clock {
    /// Each time of day is a time of Coordinated Universal Time (UTC). This
    /// value is the default value.
    #[default]
    Utc,
    /// Each time of day is a local time of the machine that runs the program.
    ///
    /// The offset of a local time from UTC belongs to each moment. A time of
    /// last summer therefore shows the offset of last summer.
    Local,
}

impl Clock {
    /// Returns `true` for the clock that a dashboard uses while it states no
    /// clock.
    ///
    /// The TOML writer asks this question. It leaves the field out of the
    /// document when the answer is `true`.
    fn is_default(&self) -> bool {
        matches!(self, Self::Utc)
    }
}

/// The longest text, in characters, that a dashboard can state for one side of
/// a title.
pub const MAX_TITLE_PADDING_CHARS: usize = 4;

/// The widest label column, in cells, that the field `label_width` of a panel
/// can state.
///
/// A chart gives no more than a third of its width to the label column. A
/// panel of 100 cells therefore gives it 32 cells at most. The widest label
/// that a format writes holds 12 cells (`999.9Mibit/s`). ADR 0161 in
/// `docs/contributor/adr` records the limit.
pub const MAX_LABEL_WIDTH: u16 = 32;

/// The padding on each side of the title of a panel.
///
/// A panel draws its title in the top line of its border, as in `╭cpu───╮`.
/// This value states what stands on each side of the title.
///
/// The TOML file takes a name, or a table with the keys `left` and `right`:
///
/// ```toml
/// title_padding = "corners"
/// title_padding = "square"
/// title_padding = { left = "┤ ", right = " ├" }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TitlePadding {
    /// The title has no padding. This value is the default value. The top line
    /// is `╭cpu─────╮`.
    #[default]
    None,
    /// One space stands on each side of the title: `╭ cpu ────╮`.
    Space,
    /// A corner of the border stands on each side, so the border steps round
    /// the title: `╭─╮cpu╭───╮`. The corners are round, as the corners of the
    /// border of the panel are.
    Corners,
    /// A square corner stands on each side of the title: `╭─┐cpu┌───╮`. The
    /// corners are square, and the border of the panel keeps its round corners.
    Square,
    /// The dashboard states the text of each side. The text for the left side
    /// and the text for the right side each hold 1 to
    /// [`MAX_TITLE_PADDING_CHARS`] characters, and no control character.
    Text {
        /// The text that stands before the title.
        left: String,
        /// The text that stands after the title.
        right: String,
    },
}

impl TitlePadding {
    /// The names that a dashboard file can state in place of a table, in the
    /// order that the error for an unknown name lists them.
    const NAMES: [&'static str; 4] = ["none", "space", "corners", "square"];

    /// Returns the value that a name states, or `None` for an unknown name.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "space" => Some(Self::Space),
            "corners" => Some(Self::Corners),
            "square" => Some(Self::Square),
            _ => None,
        }
    }

    /// Returns `true` for the value that a dashboard uses while it states no
    /// padding. The TOML writer asks this question.
    fn is_default(&self) -> bool {
        matches!(self, Self::None)
    }

    /// Checks the text of each side.
    ///
    /// # Errors
    ///
    /// This method returns the reason as text in each of these conditions:
    ///
    /// - a side holds no character;
    /// - a side holds more than [`MAX_TITLE_PADDING_CHARS`] characters;
    /// - a side holds a control character.
    pub fn check(&self) -> std::result::Result<(), String> {
        match self {
            Self::Text { left, right } => check_side_texts(left, right),
            _ => Ok(()),
        }
    }
}

/// Returns the names as a list of the form `"none", "space", or "square"`.
fn names_text(names: &[&str]) -> String {
    let (last, first) = names
        .split_last()
        .expect("The list of the names holds a name.");
    let first: Vec<String> = first.iter().map(|name| format!("\"{name}\"")).collect();
    format!("{}, or \"{last}\"", first.join(", "))
}

/// Checks the two texts of a table with the keys `left` and `right`.
///
/// The fields `title_padding` and `title_bar_line` share this check.
///
/// # Errors
///
/// The function returns the reason as text in each of these conditions:
///
/// - a side holds no character;
/// - a side holds more than [`MAX_TITLE_PADDING_CHARS`] characters;
/// - a side holds a control character.
fn check_side_texts(left: &str, right: &str) -> std::result::Result<(), String> {
    for (key, text) in [("left", left), ("right", right)] {
        let count = text.chars().count();
        if count == 0 || count > MAX_TITLE_PADDING_CHARS {
            return Err(format!(
                "The text of the key {key} holds {count} characters. It must hold 1 to \
                 {MAX_TITLE_PADDING_CHARS} characters."
            ));
        }
        if text.chars().any(char::is_control) {
            return Err(format!(
                "The text of the key {key} holds a control character. A control \
                 character draws no cell."
            ));
        }
    }
    Ok(())
}

/// Writes a table with the keys `left` and `right`.
fn serialize_side_texts<S: serde::Serializer>(
    serializer: S,
    left: &str,
    right: &str,
) -> std::result::Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut map = serializer.serialize_map(Some(2))?;
    map.serialize_entry("left", left)?;
    map.serialize_entry("right", right)?;
    map.end()
}

/// Reads a field that holds a name, or a table with the keys `left` and `right`.
///
/// The fields `title_padding` and `title_bar_line` share this reader. The
/// members state what differs between the two fields.
struct NameOrTexts<T> {
    /// The name of the field, which the errors quote.
    field: &'static str,
    /// The words that name the value in the error for an unknown name, with an
    /// article.
    noun: &'static str,
    /// The names that the field takes.
    names: &'static [&'static str],
    /// Returns the value that a name states, or `None` for an unknown name.
    from_name: fn(&str) -> Option<T>,
    /// Returns the value that a table states.
    from_texts: fn(String, String) -> T,
}

impl<'de, T> serde::de::Visitor<'de> for NameOrTexts<T> {
    type Value = T;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "one of the names {}, or a table with the keys left and right",
            names_text(self.names)
        )
    }

    fn visit_str<E: serde::de::Error>(self, name: &str) -> std::result::Result<T, E> {
        (self.from_name)(name).ok_or_else(|| {
            E::custom(format!(
                "The name {name:?} is not {}. Use one of the names {}, or use a table with \
                 the keys left and right.",
                self.noun,
                names_text(self.names)
            ))
        })
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut map: A,
    ) -> std::result::Result<T, A::Error> {
        use serde::de::Error as _;
        let mut left: Option<String> = None;
        let mut right: Option<String> = None;
        while let Some(key) = map.next_key::<String>()? {
            let slot = match key.as_str() {
                "left" => &mut left,
                "right" => &mut right,
                other => {
                    return Err(A::Error::custom(format!(
                        "The key {other:?} is not a key of {}. Use the keys left and right.",
                        self.field
                    )));
                }
            };
            if slot.is_some() {
                return Err(A::Error::custom(format!(
                    "The key {key} appears two times."
                )));
            }
            *slot = Some(map.next_value()?);
        }
        match (left, right) {
            (Some(left), Some(right)) => Ok((self.from_texts)(left, right)),
            _ => Err(A::Error::custom(format!(
                "A table of {} needs both keys, left and right.",
                self.field
            ))),
        }
    }
}

impl Serialize for TitlePadding {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::None => serializer.serialize_str("none"),
            Self::Space => serializer.serialize_str("space"),
            Self::Corners => serializer.serialize_str("corners"),
            Self::Square => serializer.serialize_str("square"),
            Self::Text { left, right } => serialize_side_texts(serializer, left, right),
        }
    }
}

impl<'de> Deserialize<'de> for TitlePadding {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(NameOrTexts {
            field: "title_padding",
            noun: "a title padding",
            names: &Self::NAMES,
            from_name: Self::from_name,
            from_texts: |left, right| Self::Text { left, right },
        })
    }
}

/// The line that goes through the title bar, which is the first row of the
/// screen.
///
/// The bar holds up to six parts at the left, and it holds the time now at the
/// right end. This value states what stands between and around the parts. The
/// forms `Space`, `Corners`, `Square`, `Tees`, and `Text` draw a line of the
/// character `─` through the row. They put a text on each side of each part.
/// The form `Vertical` puts a vertical line between the parts. The form `None`
/// draws no line, and it separates the parts with spaces.
///
/// A dashboard that states no value takes the form of its `title_padding`. The
/// method [`Dashboard::title_bar_line_in_effect`] returns that form.
///
/// The TOML file takes a name, or a table with the keys `left` and `right`:
///
/// ```toml
/// title_bar_line = "corners"
/// title_bar_line = "vertical"
/// title_bar_line = { left = "┤ ", right = " ├" }
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TitleBarLine {
    /// The row holds no line. Two spaces separate the parts. This value is the
    /// form of a dashboard that states neither field.
    #[default]
    None,
    /// One space stands on each side of each part: `─ thunderbox ─ now-2m to now ──`.
    Space,
    /// A round corner stands on each side of each part:
    /// `─╮thunderbox╭─╮now-2m to now╭──`.
    Corners,
    /// A square corner stands on each side of each part:
    /// `─┐thunderbox┌─┐now-2m to now┌──`.
    Square,
    /// A tee stands on each side of each part: `─┤thunderbox├─┤now-2m to now├──`.
    Tees,
    /// A vertical line stands between two parts, and before the time now:
    /// `thunderbox │ now-2m to now      │ 14:03:22 UTC`.
    Vertical,
    /// The dashboard states the text of each side. The text for the left side
    /// and the text for the right side each hold 1 to
    /// [`MAX_TITLE_PADDING_CHARS`] characters, and no control character.
    Text {
        /// The text that stands before a part.
        left: String,
        /// The text that stands after a part.
        right: String,
    },
}

impl TitleBarLine {
    /// The names that a dashboard file can state in place of a table, in the
    /// order that the error for an unknown name lists them.
    const NAMES: [&'static str; 6] = ["none", "space", "corners", "square", "tees", "vertical"];

    /// Returns the value that a name states, or `None` for an unknown name.
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "none" => Some(Self::None),
            "space" => Some(Self::Space),
            "corners" => Some(Self::Corners),
            "square" => Some(Self::Square),
            "tees" => Some(Self::Tees),
            "vertical" => Some(Self::Vertical),
            _ => None,
        }
    }

    /// Returns the text of each side of a part, for a form that draws a line
    /// of the character `─`. The form `None` and the form `Vertical` return
    /// `None`, because they draw no such line.
    #[must_use]
    pub fn side_texts(&self) -> Option<(&str, &str)> {
        match self {
            Self::None | Self::Vertical => None,
            Self::Space => Some((" ", " ")),
            Self::Corners => Some(("╮", "╭")),
            Self::Square => Some(("┐", "┌")),
            Self::Tees => Some(("┤", "├")),
            Self::Text { left, right } => Some((left, right)),
        }
    }

    /// Checks the text of each side.
    ///
    /// # Errors
    ///
    /// This method returns the reason as text in each of these conditions:
    ///
    /// - a side holds no character;
    /// - a side holds more than [`MAX_TITLE_PADDING_CHARS`] characters;
    /// - a side holds a control character.
    pub fn check(&self) -> std::result::Result<(), String> {
        match self {
            Self::Text { left, right } => check_side_texts(left, right),
            _ => Ok(()),
        }
    }
}

impl From<&TitlePadding> for TitleBarLine {
    /// Returns the form of the bar that matches the padding of the titles.
    fn from(padding: &TitlePadding) -> Self {
        match padding {
            TitlePadding::None => Self::None,
            TitlePadding::Space => Self::Space,
            TitlePadding::Corners => Self::Corners,
            TitlePadding::Square => Self::Square,
            TitlePadding::Text { left, right } => Self::Text {
                left: left.clone(),
                right: right.clone(),
            },
        }
    }
}

impl Serialize for TitleBarLine {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::None => serializer.serialize_str("none"),
            Self::Space => serializer.serialize_str("space"),
            Self::Corners => serializer.serialize_str("corners"),
            Self::Square => serializer.serialize_str("square"),
            Self::Tees => serializer.serialize_str("tees"),
            Self::Vertical => serializer.serialize_str("vertical"),
            Self::Text { left, right } => serialize_side_texts(serializer, left, right),
        }
    }
}

impl<'de> Deserialize<'de> for TitleBarLine {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(NameOrTexts {
            field: "title_bar_line",
            noun: "a title bar line",
            names: &Self::NAMES,
            from_name: Self::from_name,
            from_texts: |left, right| Self::Text { left, right },
        })
    }
}

/// The side of the label column where a chart draws the labels of its axis of
/// values.
///
/// The labels of one chart differ in width. `100%` and `0%` are an example. The
/// chart draws all of them in one column. This value states whether the labels
/// start at the same cell or end at the same cell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelAlign {
    /// Each label starts at the left edge of the column.
    Left,
    /// Each label ends at the axis. This value is the default value.
    #[default]
    Right,
}

/// The form of the value axis of a chart.
///
/// A chart of the form `full` draws these two parts of the value axis:
///
/// - a column of value labels;
/// - a line of the value axis.
///
/// A chart of another form gives that room to the plot. It then writes the
/// two ends of its range inside the plot, over the cells of the chart. This
/// type does not set the time axis. [`TimeLabelPlace`] sets it. ADR 0126 and
/// ADR 0164 in `docs/contributor/adr` record the rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartAxis {
    /// The chart draws a column of value labels and a line of the value axis.
    /// This value is the default value.
    #[default]
    #[serde(rename = "full")]
    Full,
    /// The chart draws no column of value labels and no line of the value
    /// axis. The plot takes the whole inner width. The largest value of the
    /// range stands in the first row of the plot, and the smallest value
    /// stands in the last row. Each label starts at the first column of the
    /// plot.
    ///
    /// The text `inside with time` is an old name for this value. The reader
    /// accepts it, and the writer writes `inside`.
    #[serde(rename = "inside", alias = "inside with time")]
    Inside,
    /// The chart draws the same parts as [`ChartAxis::Inside`]. Each label
    /// ends at the last column of the plot.
    #[serde(rename = "inside right")]
    InsideRight,
}

/// The place of the legend of a chart.
///
/// The legend names each series of a chart in the colour of that series. ADR
/// 0159 in `docs/contributor/adr` records the rules of each place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChartLegend {
    /// The legend stands in a box in a corner of the plot. This value is the
    /// default value. The chart hides the box in each of these conditions:
    ///
    /// - the chart holds one series;
    /// - the panel is under 30 cells wide;
    /// - the box needs more than a quarter of the width or of the height of
    ///   the plot.
    #[default]
    Box,
    /// The legend stands in the top border of the panel, at the right end. It
    /// shows a mark, the name, and the newest value of each series. It never
    /// cuts the title.
    Border,
    /// The chart shows no legend.
    None,
}

/// The time axis of a chart.
///
/// A chart draws a line for the axis of time. The labels of that axis stand
/// in a row below the line, or in the line itself. The line and its labels
/// can also stand inside the plot. A chart can also draw no axis of time. The
/// value of [`ChartAxis`] does not change this choice. ADR 0142, ADR 0164, and
/// ADR 0168 in `docs/contributor/adr` record the rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeLabelPlace {
    /// The labels stand in a row below the line of the axis of time. This
    /// value is the default value.
    #[default]
    #[serde(rename = "below")]
    Below,
    /// The labels stand in the line of the axis of time. The row below the
    /// line then belongs to the plot.
    #[serde(rename = "in the line")]
    InTheLine,
    /// The chart draws no line and no label of the axis of time. The plot
    /// takes those rows.
    #[serde(rename = "none")]
    Hidden,
    /// The line of the axis of time and its labels stand inside the plot.
    /// They replace the cells of one row of the plot, and that row hides its
    /// data. A diverging chart takes the last row of its upper side, which
    /// holds its zero line. Each other chart takes the last row of its plot.
    /// The plot keeps every row.
    #[serde(rename = "inside")]
    Inside,
}

/// The height of a bar that a bar gauge panel draws.
///
/// A full bar fills the whole height of its row, so two bars in two rows touch.
/// Each other form stands in the middle of the height of its row. Empty space
/// then separates two bars in two rows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarHeight {
    /// The bar fills the whole height of its row. This value is the default
    /// value.
    #[default]
    Full,
    /// The bar has exactly half the height of its row. An octant character
    /// draws it, and that character needs Unicode 16.
    Half,
    /// The bar has one third of the height of its row. A sextant character
    /// draws it, and that character needs Unicode 13.
    Third,
    /// The bar is a heavy line, which is thinner than a third of the height of
    /// its row. A line character of the Unicode block U+2500 to U+257F draws
    /// it. Every font that holds that block draws it.
    Line,
}

/// The width of one step of the grid of time of a chart.
///
/// A chart puts each point on a grid of time that does not move with the
/// window. A shape then keeps its form while it moves to the left. ADR 0113
/// in `docs/contributor/adr` records the rule. This value selects the width
/// of one step of that grid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepWidth {
    /// One step is the width of the window divided by the count of the
    /// columns of the plot. The plot shows the window that the dashboard
    /// states. This value is the default value.
    #[default]
    Exact,
    /// One step is a round time, such as 1 second, 2 seconds, or 5 seconds.
    /// The chart then moves by the same count of columns on each refresh, and
    /// the plot shows a little more than the window.
    Round,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
/// The type of a panel. The type selects the renderer.
pub enum PanelKind {
    /// A chart of one or more values against time.
    TimeSeries,
    /// A single large number.
    Stat,
    /// One value, shown against a range.
    Gauge,
    /// One bar for each value, shown against a range.
    BarGauge,
    /// Rows and columns of values.
    Table,
    /// A list of rows in order by one column, with the largest value first.
    ///
    /// The program `top` shows the processes of a machine in this form. The
    /// panel reads the field [`Panel::sort`] for the column that puts the rows
    /// in order.
    Top,
    /// A line across the whole grid that holds the panels below it.
    ///
    /// A row panel holds each panel below it on the grid, up to the next row
    /// panel. The file lists those panels beside the row panel, and never
    /// inside it. A person collapses a row panel to hide the panels that it
    /// holds, and the panels below then move up. The field
    /// [`Panel::collapsed`] states the first state.
    ///
    /// A row panel shows no data, so it holds no target. It takes one line of
    /// the terminal, whatever the height of the terminal.
    Row,
    /// One cell of small parts for each value of a label.
    ///
    /// A cell is one row of text. It holds a label, a small chart, and a value,
    /// for example. The fields [`Panel::by`], [`Panel::order`],
    /// [`Panel::columns`], and [`Panel::parts`] describe the panel. Each part
    /// names a target of the panel by the field `name` of that target. ADR
    /// 0106 in `docs/contributor/adr` records the rules.
    Grid,
    /// Several charts of values against time, one above the other, inside one
    /// border.
    ///
    /// The list [`Panel::charts`] holds the charts. Each chart names its
    /// targets by the field `name` of each target. The line of the value axis
    /// of every chart stands in the same column of the terminal. Only the last
    /// chart draws the axis of time. ADR 0149 in `docs/contributor/adr`
    /// records the rules.
    Strip,
}

/// The place of a panel on the grid.
///
/// The `x` and `w` fields count grid columns. The grid is [`GRID_COLUMNS`] wide.
/// The `y` and `h` fields count rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridPos {
    /// The distance from the left edge of the grid, in grid columns.
    pub x: u16,
    /// The distance from the top of the grid, in rows.
    pub y: u16,
    /// The width, in grid columns. This value must be 1 or more.
    pub w: u16,
    /// The height, in rows. This value must be 1 or more.
    pub h: u16,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RelativeTime;

    const SAMPLE: &str = r#"
title = "System"
refresh = "1s"

[time]
from = "now-5m"
to = "now"

[source.testdata]
kind = "testdata"

[[panel]]
title = "CPU"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "testdata"
expr = "random_walk"
legend = "cpu {{series}}"
"#;

    #[test]
    fn from_toml_and_to_toml_keep_the_same_dashboard() {
        let dash = Dashboard::from_toml(SAMPLE).unwrap();
        assert_eq!(dash.title, "System");
        assert_eq!(dash.refresh.as_deref(), Some("1s"));
        assert_eq!(dash.time.from, RelativeTime::Offset(-300_000));
        assert_eq!(dash.panels.len(), 1);
        assert_eq!(dash.panels[0].kind, PanelKind::TimeSeries);
        assert_eq!(dash.panels[0].targets[0].expr, "random_walk");

        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
    }

    #[test]
    fn a_dashboard_that_states_no_rule_lets_each_panel_measure_its_own_labels() {
        let dash = Dashboard::from_toml(SAMPLE).unwrap();
        assert_eq!(dash.align, Align::None);
        let written = dash
            .to_toml()
            .expect("The writer must accept the dashboard.");
        assert!(
            !written.contains("align"),
            "The writer leaves out the rule that a dashboard uses by default. {written}"
        );
    }

    #[test]
    fn a_dashboard_can_state_that_a_stack_of_charts_holds_one_width() {
        let text = r#"
title = "stack"
align = "column"

[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 0, w = 24, h = 8 }
"#;
        let dash = Dashboard::from_toml(text).expect("The reader must accept the rule.");
        assert_eq!(dash.align, Align::Column);
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The rule must survive a round trip.");
    }

    #[test]
    fn a_dashboard_that_names_a_rule_which_does_not_exist_returns_an_error() {
        let text = r#"
title = "stack"
align = "row"
"#;
        assert!(
            Dashboard::from_toml(text).is_err(),
            "The reader knows two rules only."
        );
    }

    const METERS: &str = r#"
title = "meters"

[[panel]]
title = "load"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
decimals = 1
reduce = "mean"
grid = { x = 0, y = 0, w = 12, h = 6 }

[[panel.threshold]]
value = 80.0
color = "critical"
"#;

    #[test]
    fn from_toml_reads_the_settings_that_a_meter_needs() {
        let dash = Dashboard::from_toml(METERS).unwrap();
        let panel = &dash.panels[0];
        assert_eq!(panel.kind, PanelKind::Gauge);
        assert_eq!(panel.min, Some(0.0));
        assert_eq!(panel.max, Some(100.0));
        assert_eq!(panel.decimals, Some(1));
        assert_eq!(panel.reduce, Some(crate::Reduce::Mean));
        assert_eq!(panel.thresholds.len(), 1);
        assert_eq!(panel.thresholds[0].color, "critical");

        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
    }

    /// A panel holds two arrays of tables, which are the thresholds and the
    /// targets. The TOML writer must place both after every plain value.
    #[test]
    fn to_toml_writes_a_panel_that_holds_thresholds_and_targets() {
        let toml = r#"
title = "board"

[source.test]
kind = "testdata"

[[panel]]
title = "load"
kind = "bargauge"
unit = "percent"
min = 0.0
max = 100.0
reduce = "max"
grid = { x = 0, y = 0, w = 12, h = 6 }

[[panel.threshold]]
value = 50.0
color = "warning"

[[panel.threshold]]
value = 90.0
color = "critical"

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "core {{series}}"
"#;
        let dash = Dashboard::from_toml(toml).unwrap();
        let written = dash.to_toml().expect("The writer must accept the panel.");
        let round = Dashboard::from_toml(&written).expect("The reader must accept the text.");
        assert_eq!(
            round, dash,
            "The text that the writer made is this. {written}"
        );
        assert_eq!(round.panels[0].thresholds.len(), 2);
        assert_eq!(round.panels[0].targets.len(), 1);
    }

    #[test]
    fn a_panel_that_names_no_step_uses_the_most_recent_value() {
        let dash = Dashboard::from_toml(SAMPLE).unwrap();
        assert_eq!(dash.panels[0].reduce, None);
        assert_eq!(dash.panels[0].reduce_in_effect(), crate::Reduce::Last);
        assert!(dash.panels[0].thresholds.is_empty());
    }

    #[test]
    fn validate_returns_an_error_when_min_is_not_smaller_than_max() {
        let toml = r#"
title = "x"
[[panel]]
title = "meter"
kind = "gauge"
min = 100.0
max = 0.0
grid = { x = 0, y = 0, w = 4, h = 4 }
"#;
        let err = Dashboard::from_toml(toml).unwrap_err().to_string();
        assert!(
            err.contains("smaller than max"),
            "The message is wrong. {err}"
        );
    }

    /// Returns the text of a dashboard that holds one panel of this kind. The
    /// `sort` argument holds the line of the field, or an empty text.
    fn one_panel(kind: &str, sort: &str) -> String {
        format!(
            r#"
title = "x"
[[panel]]
title = "processes"
kind = "{kind}"
{sort}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
"#
        )
    }

    #[test]
    fn a_top_panel_reads_the_column_that_puts_its_rows_in_order() {
        let dash = Dashboard::from_toml(&one_panel("top", r#"sort = "memory""#))
            .expect("The reader must accept a top panel that names a column.");
        assert_eq!(dash.panels[0].kind, PanelKind::Top);
        assert_eq!(dash.panels[0].sort.as_deref(), Some("memory"));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The column must survive a round trip.");
    }

    #[test]
    fn a_top_panel_can_state_no_column() {
        let dash = Dashboard::from_toml(&one_panel("top", ""))
            .expect("The panel then takes its first column of numbers.");
        assert_eq!(dash.panels[0].sort, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("sort"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    /// Every other kind of panel ignores the field. A person who writes it on
    /// such a panel expects an order that the panel never draws.
    #[test]
    fn validate_returns_an_error_for_a_sort_column_on_a_panel_that_is_not_a_top_panel() {
        for kind in ["timeseries", "stat", "gauge", "bargauge", "table"] {
            let err = Dashboard::from_toml(&one_panel(kind, r#"sort = "cpu""#))
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("kind top"),
                "The message must name the kind that reads the field. {kind} {err}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_sort_column_with_an_empty_name() {
        let err = Dashboard::from_toml(&one_panel("top", r#"sort = " ""#))
            .unwrap_err()
            .to_string();
        assert!(err.contains("empty name"), "The message is wrong. {err}");
    }

    #[test]
    fn a_table_panel_and_a_top_panel_read_the_columns_that_a_key_of_the_sort_selects() {
        for kind in ["table", "top"] {
            let dash = Dashboard::from_toml(&one_panel(kind, r#"sortable = ["cpu", "name"]"#))
                .expect("The reader must accept a panel that names its sortable columns.");
            assert_eq!(
                dash.panels[0].sortable,
                Some(vec!["cpu".to_string(), "name".to_string()])
            );
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The columns must survive a round trip.");
        }
    }

    #[test]
    fn an_empty_list_of_sortable_columns_turns_the_keys_off_and_survives_a_round_trip() {
        let dash = Dashboard::from_toml(&one_panel("top", "sortable = []"))
            .expect("An empty list turns the keys of the sort off.");
        assert_eq!(dash.panels[0].sortable, Some(Vec::new()));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The empty list must survive a round trip.");
    }

    #[test]
    fn a_panel_that_states_no_sortable_column_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("table", "")).unwrap();
        assert_eq!(dash.panels[0].sortable, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("sortable"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_sortable_list_on_a_panel_that_is_not_a_table_or_a_top() {
        for (kind, list) in [
            ("timeseries", r#"["cpu"]"#),
            ("stat", "[]"),
            ("gauge", r#"["cpu"]"#),
            ("bargauge", "[]"),
        ] {
            let err = Dashboard::from_toml(&one_panel(kind, &format!("sortable = {list}")))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field sortable. \
                 Only a panel of the kind table or top reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_sortable_column_with_an_empty_name() {
        for names in [r#"[""]"#, r#"["cpu", "  "]"#] {
            let err = Dashboard::from_toml(&one_panel("top", &format!("sortable = {names}")))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states a sortable column \
                 with an empty name",
                "{names}"
            );
        }
    }

    #[test]
    fn a_top_panel_reads_the_limits_of_the_lift_and_they_survive_a_round_trip() {
        let dash = Dashboard::from_toml(&one_panel("top", "lift = { high = 40, low = 12.5 }"))
            .expect("The reader must accept a top panel that states the lift.");
        assert_eq!(
            dash.panels[0].lift,
            Some(Lift {
                high: 40.0,
                low: 12.5
            })
        );
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The limits must survive a round trip.");
    }

    #[test]
    fn a_limit_of_the_lift_that_the_file_does_not_state_takes_the_value_of_btop() {
        let dash = Dashboard::from_toml(&one_panel("top", "lift = { low = 5 }")).unwrap();
        assert_eq!(
            dash.panels[0].lift,
            Some(Lift {
                high: 30.0,
                low: 5.0
            })
        );
        let dash = Dashboard::from_toml(&one_panel("top", "lift = {}")).unwrap();
        assert_eq!(dash.panels[0].lift, Some(Lift::default()));
    }

    #[test]
    fn a_panel_that_states_no_lift_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("top", "")).unwrap();
        assert_eq!(dash.panels[0].lift, None);
        assert!(!dash.to_toml().unwrap().contains("lift"));
    }

    #[test]
    fn validate_returns_an_error_for_a_lift_on_a_panel_that_is_not_a_top() {
        for kind in ["table", "timeseries", "stat", "gauge", "bargauge", "strip"] {
            let err = Dashboard::from_toml(&one_panel(kind, "lift = { high = 30 }"))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field lift. \
                 Only a panel of the kind top reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn a_top_panel_reads_the_threshold_columns_and_keeps_them_in_a_round_trip() {
        let dash = Dashboard::from_toml(&one_panel("top", r#"threshold_columns = ["cpu"]"#))
            .expect("The reader must accept the field on a top panel.");
        assert_eq!(dash.panels[0].threshold_columns, vec!["cpu".to_string()]);
        let text = dash.to_toml().unwrap();
        assert!(text.contains("threshold_columns"), "{text}");
        let round = Dashboard::from_toml(&text).unwrap();
        assert_eq!(round, dash);
        let none = Dashboard::from_toml(&one_panel("top", "")).unwrap();
        assert!(none.panels[0].threshold_columns.is_empty());
        assert!(!none.to_toml().unwrap().contains("threshold_columns"));
    }

    #[test]
    fn validate_returns_an_error_for_threshold_columns_on_a_panel_that_is_not_a_top() {
        for kind in ["table", "timeseries", "stat", "gauge", "bargauge", "strip"] {
            let err = Dashboard::from_toml(&one_panel(kind, r#"threshold_columns = ["cpu"]"#))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 threshold_columns. Only a panel of the kind top reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_threshold_column_with_an_empty_name() {
        let err = Dashboard::from_toml(&one_panel("top", r#"threshold_columns = ["cpu", " "]"#))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states a threshold column \
             with an empty name"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_negative_limit_of_the_lift() {
        for (field, text) in [
            ("lift = { high = -1 }", "high = -1"),
            ("lift = { low = -0.5 }", "low = -0.5"),
        ] {
            let err = Dashboard::from_toml(&one_panel("top", field))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!(
                    "The dashboard is not correct. panel \"processes\" states the lift limit \
                     {text}. A limit of the lift must be a finite number of 0 or more"
                ),
                "{field}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_limit_of_the_lift_that_is_not_finite() {
        for field in ["lift = { high = inf }", "lift = { low = nan }"] {
            let err = Dashboard::from_toml(&one_panel("top", field))
                .unwrap_err()
                .to_string();
            assert!(
                err.contains("A limit of the lift must be a finite number of 0 or more"),
                "{field}: {err}"
            );
        }
    }

    #[test]
    fn the_reader_returns_an_error_for_a_limit_of_the_lift_that_is_not_a_number() {
        for (field, word) in [
            (r#"lift = { high = "30" }"#, "high"),
            ("lift = { low = true }", "low"),
            ("lift = 30", "lift"),
            ("lift = { above = 30 }", "above"),
        ] {
            let err = Dashboard::from_toml(&one_panel("top", field))
                .unwrap_err()
                .to_string();
            assert!(err.contains(word), "{field}: {err}");
        }
    }

    #[test]
    fn a_table_panel_and_a_top_panel_read_the_columns_that_stand_at_the_left() {
        for kind in ["table", "top"] {
            let dash = Dashboard::from_toml(&one_panel(kind, r#"left = ["pid", "name"]"#))
                .expect("The reader must accept a panel that names its left columns.");
            assert_eq!(dash.panels[0].left, vec!["pid", "name"]);
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The columns must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_left_column_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("table", "")).unwrap();
        assert!(dash.panels[0].left.is_empty());
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("left"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_left_column_on_a_panel_that_is_not_a_table_or_a_top() {
        for kind in ["timeseries", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, r#"left = ["pid"]"#))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field left. \
                 Only a panel of the kind table or top reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_left_column_with_an_empty_name() {
        for names in [r#"[""]"#, r#"["pid", "  "]"#] {
            let err = Dashboard::from_toml(&one_panel("top", &format!("left = {names}")))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states a left column \
                 with an empty name",
                "{names}"
            );
        }
    }

    #[test]
    fn a_table_panel_and_a_top_panel_read_the_widths_of_their_columns() {
        for kind in ["table", "top"] {
            let dash =
                Dashboard::from_toml(&one_panel(kind, "widths = { pid = 6, cpu = 4, MemB = 5 }"))
                    .expect("The reader must accept a panel that states its widths.");
            assert_eq!(dash.panels[0].widths.get("pid"), Some(&6));
            assert_eq!(dash.panels[0].widths.get("MemB"), Some(&5));
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The widths must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_widths_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("table", "")).unwrap();
        assert!(dash.panels[0].widths.is_empty());
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("widths"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_widths_on_a_panel_that_is_not_a_table_or_a_top() {
        for kind in ["timeseries", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "widths = { pid = 6 }"))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field widths. \
                 Only a panel of the kind table or top reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn a_bar_gauge_panel_reads_the_field_bar() {
        for (text, want) in [
            ("full", BarHeight::Full),
            ("half", BarHeight::Half),
            ("third", BarHeight::Third),
            ("line", BarHeight::Line),
        ] {
            let dash = Dashboard::from_toml(&one_panel("bargauge", &format!("bar = \"{text}\"")))
                .expect("The reader must accept the field bar.");
            assert_eq!(dash.panels[0].bar, Some(want));
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_bar_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("bargauge", "")).unwrap();
        assert_eq!(dash.panels[0].bar, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("bar ="),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_bar_on_a_panel_that_is_not_a_bar_gauge() {
        for kind in ["timeseries", "stat", "gauge", "table", "top"] {
            let err = Dashboard::from_toml(&one_panel(kind, "bar = \"half\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field bar. \
                 Only a panel of the kind bargauge reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn the_reader_rejects_a_value_of_bar_that_is_not_full_half_third_or_line() {
        let err = Dashboard::from_toml(&one_panel("bargauge", "bar = \"thick\""))
            .unwrap_err()
            .to_string();
        assert!(
            ["thick", "full", "half", "third", "line"]
                .iter()
                .all(|name| err.contains(name)),
            "The message must name the value and the four choices. {err}"
        );
    }

    #[test]
    fn a_time_series_panel_reads_the_field_value_labels() {
        for (text, want) in [("left", LabelAlign::Left), ("right", LabelAlign::Right)] {
            let dash = Dashboard::from_toml(&one_panel(
                "timeseries",
                &format!("value_labels = \"{text}\""),
            ))
            .expect("The reader must accept the field value_labels.");
            assert_eq!(dash.panels[0].value_labels, Some(want));
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_value_labels_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.panels[0].value_labels, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("value_labels"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_value_labels_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "value_labels = \"left\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 value_labels. Only a panel of the kind timeseries or strip reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn a_time_series_panel_reads_each_text_of_the_field_axis_and_writes_it_back() {
        for (text, want, back) in [
            ("full", ChartAxis::Full, "full"),
            ("inside", ChartAxis::Inside, "inside"),
            ("inside right", ChartAxis::InsideRight, "inside right"),
            // The old name of the value inside. ADR 0164 in
            // docs/contributor/adr keeps it loadable.
            ("inside with time", ChartAxis::Inside, "inside"),
        ] {
            let dash =
                Dashboard::from_toml(&one_panel("timeseries", &format!("axis = \"{text}\"")))
                    .expect("The reader must accept the field axis.");
            assert_eq!(dash.panels[0].axis, Some(want), "{text}");
            let written = dash.to_toml().unwrap();
            assert!(
                written.contains(&format!("axis = \"{back}\"")),
                "The writer must write the text {back}. {written}"
            );
            assert!(
                !written.contains("inside with time"),
                "The writer must not write the old name. {written}"
            );
            let round = Dashboard::from_toml(&written).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_axis_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.panels[0].axis, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("axis ="),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn the_reader_rejects_a_text_of_axis_that_is_not_one_of_the_accepted_texts() {
        let err = Dashboard::from_toml(&one_panel("timeseries", "axis = \"outside\""))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(
                "unknown variant `outside`, expected one of `full`, `inside`, \
                 `inside with time`, `inside right`"
            ),
            "The message must name the text and each accepted choice. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_axis_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "axis = \"inside\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field axis. \
                 Only a panel of the kind timeseries or strip reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_value_labels_with_an_axis_inside_the_chart() {
        for text in ["inside", "inside right", "inside with time"] {
            let err = Dashboard::from_toml(&one_panel(
                "timeseries",
                &format!("value_labels = \"left\"\naxis = \"{text}\""),
            ))
            .unwrap_err()
            .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 value_labels, and its axis is inside the chart. Such a chart has no label \
                 column",
                "{text}"
            );
        }
    }

    #[test]
    fn validate_accepts_value_labels_with_the_axis_full() {
        Dashboard::from_toml(&one_panel(
            "timeseries",
            "value_labels = \"left\"\naxis = \"full\"",
        ))
        .expect("The axis full keeps the label column, so value_labels has a meaning.");
    }

    #[test]
    fn a_time_series_panel_reads_each_text_of_the_field_time_labels_and_writes_it_back() {
        for (text, want) in [
            ("below", TimeLabelPlace::Below),
            ("in the line", TimeLabelPlace::InTheLine),
            ("none", TimeLabelPlace::Hidden),
            ("inside", TimeLabelPlace::Inside),
        ] {
            let dash = Dashboard::from_toml(&one_panel(
                "timeseries",
                &format!("time_labels = \"{text}\""),
            ))
            .expect("The reader must accept the field time_labels.");
            assert_eq!(dash.panels[0].time_labels, Some(want), "{text}");
            let written = dash.to_toml().unwrap();
            assert!(
                written.contains(&format!("time_labels = \"{text}\"")),
                "The writer must write the text {text}. {written}"
            );
            let round = Dashboard::from_toml(&written).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_time_labels_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.panels[0].time_labels, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("time_labels"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn the_reader_rejects_a_text_of_time_labels_that_is_not_one_of_the_four_texts() {
        let err = Dashboard::from_toml(&one_panel("timeseries", "time_labels = \"above\""))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains(
                "unknown variant `above`, expected one of `below`, `in the line`, `none`, `inside`"
            ),
            "The message must name the text and the four choices. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_time_labels_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "time_labels = \"in the line\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 time_labels. Only a panel of the kind timeseries or strip reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_accepts_each_text_of_time_labels_with_each_text_of_axis() {
        for axis in [
            "",
            "axis = \"full\"",
            "axis = \"inside\"",
            "axis = \"inside right\"",
            "axis = \"inside with time\"",
        ] {
            for place in ["below", "in the line", "none", "inside"] {
                Dashboard::from_toml(&one_panel(
                    "timeseries",
                    &format!("time_labels = \"{place}\"\n{axis}"),
                ))
                .unwrap_or_else(|error| panic!("{axis} {place}. {error}"));
            }
        }
    }

    #[test]
    fn a_panel_that_states_the_axis_inside_and_no_time_labels_states_no_place() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "axis = \"inside\"")).unwrap();
        assert_eq!(dash.panels[0].time_labels, None);
        assert_eq!(TimeLabelPlace::default(), TimeLabelPlace::Below);
    }

    #[test]
    fn a_time_series_panel_reads_the_value_true_as_the_default_gradient() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "gradient = true"))
            .expect("The reader must accept the field gradient.");
        assert_eq!(dash.panels[0].gradient, Some(Gradient::default()));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The field must survive a round trip.");
    }

    #[test]
    fn the_value_false_and_no_field_both_give_no_gradient() {
        for line in ["gradient = false", ""] {
            let dash = Dashboard::from_toml(&one_panel("timeseries", line)).unwrap();
            assert_eq!(dash.panels[0].gradient, None, "{line:?}");
            let written = dash.to_toml().unwrap();
            assert!(
                !written.contains("gradient"),
                "The writer leaves out a gradient that the panel does not use. {written}"
            );
        }
    }

    /// Returns a dashboard of one time series panel that ends with a table
    /// `[panel.gradient]`.
    fn gradient_table(lines: &str) -> String {
        format!(
            r#"
title = "x"
[[panel]]
title = "cpu"
kind = "timeseries"
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[panel.gradient]
{lines}
"#
        )
    }

    #[test]
    fn a_gradient_table_reads_each_key() {
        let dash = Dashboard::from_toml(&gradient_table(
            "colors = [\"blue\", \"#ff8800\"]\nlevels = [60]\nblend = true",
        ))
        .expect("The reader must accept the table.");
        assert_eq!(
            dash.panels[0].gradient,
            Some(Gradient {
                colors: vec!["blue".into(), "#ff8800".into()],
                levels: vec![60.0],
                blend: true,
            })
        );
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The table must survive a round trip.");
    }

    #[test]
    fn a_gradient_table_gives_each_key_that_it_leaves_out_the_default() {
        for (lines, want) in [
            ("", Gradient::default()),
            (
                "blend = true",
                Gradient {
                    blend: true,
                    ..Gradient::default()
                },
            ),
            (
                "levels = [60, 85]",
                Gradient {
                    levels: vec![60.0, 85.0],
                    ..Gradient::default()
                },
            ),
            (
                "colors = [\"cyan\", \"white\"]",
                Gradient {
                    colors: vec!["cyan".into(), "white".into()],
                    ..Gradient::default()
                },
            ),
        ] {
            let dash = Dashboard::from_toml(&gradient_table(lines)).unwrap();
            assert_eq!(dash.panels[0].gradient, Some(want), "{lines:?}");
        }
    }

    #[test]
    fn the_reader_rejects_a_key_of_a_gradient_table_that_no_rule_knows() {
        let err = Dashboard::from_toml(&gradient_table("colours = [\"cyan\", \"white\"]"))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("colours") && err.contains("colors"),
            "The message must name the key and the known keys. {err}"
        );
    }

    #[test]
    fn the_reader_rejects_a_gradient_that_is_not_a_switch_and_not_a_table() {
        let err = Dashboard::from_toml(&one_panel("timeseries", "gradient = \"on\""))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("true, false, or a table that states a gradient"),
            "The message must name the three forms. {err}"
        );
    }

    #[test]
    fn a_panel_that_shows_a_number_reads_the_field_unit_color() {
        for kind in ["stat", "gauge", "bargauge", "table", "top"] {
            let dash = Dashboard::from_toml(&one_panel(kind, "unit_color = true"))
                .unwrap_or_else(|e| panic!("A {kind} panel can state unit_color. {e}"));
            assert!(dash.panels[0].unit_color, "{kind}");
            let written = dash.to_toml().unwrap();
            assert!(
                written.contains("unit_color = true"),
                "The writer keeps the field of a {kind} panel. {written}"
            );
            let round = Dashboard::from_toml(&written).unwrap();
            assert_eq!(round, dash, "The field survives a round trip. {kind}");
        }
    }

    #[test]
    fn a_panel_that_states_no_unit_color_and_a_panel_that_states_false_both_give_false() {
        for kind in ["stat", "gauge", "bargauge", "table", "top", "timeseries"] {
            for line in ["unit_color = false", ""] {
                let dash = Dashboard::from_toml(&one_panel(kind, line))
                    .unwrap_or_else(|e| panic!("A {kind} panel accepts {line:?}. {e}"));
                assert!(!dash.panels[0].unit_color, "{kind} {line:?}");
                let written = dash.to_toml().unwrap();
                assert!(
                    !written.contains("unit_color"),
                    "The writer leaves out a value false. {kind} {written}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_unit_color_on_a_panel_that_colours_no_number() {
        let row = r#"
title = "x"
[[panel]]
title = "processes"
kind = "row"
unit_color = true
grid = { x = 0, y = 0, w = 24, h = 1 }
"#;
        for (kind, text) in [
            ("timeseries", one_panel("timeseries", "unit_color = true")),
            ("row", row.to_string()),
        ] {
            let err = Dashboard::from_toml(&text).unwrap_err().to_string();
            assert_eq!(
                err,
                format!(
                    "The dashboard is not correct. panel \"processes\" states the field \
                     unit_color. A panel of the kind {kind} colours no number of its own"
                ),
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_unit_color_on_the_grid_panel_itself() {
        let text = r#"
title = "x"
[[panel]]
title = "cores"
kind = "grid"
by = "core"
unit_color = true
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.part]]
kind = "value"
target = "load"
"#;
        let err = Dashboard::from_toml(text).unwrap_err().to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"cores\" is a grid and states the field \
             unit_color. A part of a grid of the kind value states it"
        );
    }

    #[test]
    fn validate_accepts_a_gradient_on_each_panel_that_shows_a_chart_or_a_number() {
        for kind in ["timeseries", "stat", "gauge", "bargauge", "table", "top"] {
            let dash = Dashboard::from_toml(&one_panel(kind, "gradient = true"))
                .unwrap_or_else(|e| panic!("A {kind} panel can state a gradient. {e}"));
            assert_eq!(dash.panels[0].gradient, Some(Gradient::default()), "{kind}");
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_on_a_row_panel() {
        let text = r#"
title = "x"
[[panel]]
title = "processor"
kind = "row"
gradient = true
grid = { x = 0, y = 0, w = 24, h = 1 }
"#;
        let err = Dashboard::from_toml(text).unwrap_err().to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. row \"processor\" states the field gradient. A \
             row panel shows no data"
        );
    }

    /// Returns the lines of a panel that states a gradient and one threshold.
    /// A table of the panel must come after each plain field, so the grid
    /// comes first.
    fn gradient_and_threshold(kind: &str, gradient: &str) -> String {
        format!(
            r#"
title = "x"
[[panel]]
title = "processes"
kind = "{kind}"
{gradient}
grid = {{ x = 0, y = 0, w = 12, h = 8 }}
[[panel.threshold]]
value = 80.0
color = "critical"
"#
        )
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_panel_that_shows_a_number() {
        for kind in ["stat", "gauge", "bargauge", "table", "top"] {
            let err = Dashboard::from_toml(&gradient_and_threshold(kind, "gradient = true"))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states a gradient and a \
                 threshold. One of the two decides the colour of a number",
                "{kind}"
            );
        }
    }

    #[test]
    fn a_panel_that_states_the_gradient_false_can_state_a_threshold() {
        for kind in ["stat", "gauge", "bargauge", "table", "top"] {
            for gradient in ["gradient = false", ""] {
                let dash = Dashboard::from_toml(&gradient_and_threshold(kind, gradient))
                    .unwrap_or_else(|e| panic!("No gradient decides the colour. {kind} {e}"));
                assert_eq!(dash.panels[0].gradient, None, "{kind}");
                assert_eq!(dash.panels[0].thresholds.len(), 1, "{kind}");
            }
        }
    }

    /// A time series panel reads no threshold. The check of the threshold
    /// therefore returns its error, and the check of the gradient returns
    /// none. ADR 0200 in docs/contributor/adr records the rule.
    #[test]
    fn validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_time_series_panel() {
        let err = Dashboard::from_toml(&gradient_and_threshold("timeseries", "gradient = true"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states the field threshold. Only \
             a panel of the kind stat, gauge, bargauge, table, or top reads that field"
        );
    }

    #[test]
    fn validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel() {
        for (lines, want) in [
            (
                "colors = [\"green\"]",
                "a gradient with fewer than 2 colours. A gradient needs 2 colours or more",
            ),
            (
                "colors = [\"green\", \"orange\"]",
                "the gradient colour \"orange\". The known colours are black, red, green, \
                 yellow, blue, magenta, cyan, gray, darkgray, lightred, lightgreen, \
                 lightyellow, lightblue, lightmagenta, lightcyan, white, and a text of the \
                 form #rrggbb",
            ),
            (
                "levels = [50]",
                "a gradient of 3 colours, and the count of its levels is 1. The count must \
                 be 2, or the list must be empty",
            ),
            (
                "levels = [60, inf]",
                "a gradient level that is not a finite number",
            ),
            (
                "levels = [85, 60]",
                "the gradient levels 85 and 60 in that order. Each level must be larger \
                 than the level before it",
            ),
        ] {
            let err = Dashboard::from_toml(&gradient_table(lines))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                format!("The dashboard is not correct. panel \"cpu\" states {want}"),
                "{lines:?}"
            );
        }
    }

    #[test]
    fn a_time_series_panel_reads_the_field_step() {
        for (text, want) in [("exact", StepWidth::Exact), ("round", StepWidth::Round)] {
            let dash =
                Dashboard::from_toml(&one_panel("timeseries", &format!("step = \"{text}\"")))
                    .expect("The reader must accept the field step.");
            assert_eq!(dash.panels[0].step, Some(want));
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_step_writes_no_field_and_takes_the_exact_step() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.panels[0].step, None);
        assert_eq!(StepWidth::default(), StepWidth::Exact);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("step"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_step_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "step = \"round\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 step. Only a panel of the kind timeseries or strip reads that field",
                "{kind}"
            );
        }
    }

    #[test]
    fn the_reader_rejects_a_value_of_step_that_is_not_exact_or_round() {
        let err = Dashboard::from_toml(&one_panel("timeseries", "step = \"even\""))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("even") && err.contains("exact") && err.contains("round"),
            "The message must name the value and the two choices. {err}"
        );
    }

    #[test]
    fn the_reader_rejects_a_value_of_value_labels_that_is_not_left_or_right() {
        let err = Dashboard::from_toml(&one_panel("timeseries", "value_labels = \"centre\""))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("centre") && err.contains("left") && err.contains("right"),
            "The message must name the value and the two choices. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_width_of_a_column_with_an_empty_name() {
        for names in [r#""""#, r#""  ""#] {
            let err =
                Dashboard::from_toml(&one_panel("top", &format!("widths = {{ {names} = 6 }}")))
                    .unwrap_err()
                    .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states a width for a column \
                 with an empty name",
                "{names}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_width_of_0() {
        let err = Dashboard::from_toml(&one_panel("table", "widths = { pid = 6, cpu = 0 }"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            err,
            "The dashboard is not correct. panel \"processes\" states the width 0 for the \
             column \"cpu\". A width must be 1 or more"
        );
    }

    /// A dashboard of two row panels. The first one holds the chart, and the
    /// second one starts collapsed and holds the table.
    const ROWS: &str = r#"
title = "rows"
[[panel]]
title = "now"
kind = "stat"
grid = { x = 0, y = 0, w = 24, h = 4 }
[[panel]]
title = "processor"
kind = "row"
grid = { x = 0, y = 4, w = 24, h = 1 }
[[panel]]
title = "cpu"
kind = "timeseries"
grid = { x = 0, y = 5, w = 24, h = 6 }
[[panel]]
title = "details"
kind = "row"
collapsed = true
grid = { x = 0, y = 11, w = 24, h = 1 }
[[panel]]
title = "table"
kind = "table"
grid = { x = 0, y = 12, w = 24, h = 6 }
"#;

    #[test]
    fn a_dashboard_reads_a_row_panel_and_the_state_that_it_starts_in() {
        let dash = Dashboard::from_toml(ROWS).expect("The reader must accept row panels.");
        assert_eq!(dash.panels[1].kind, PanelKind::Row);
        assert_eq!(dash.panels[1].collapsed, None);
        assert_eq!(dash.panels[3].collapsed, Some(true));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash, "The row panels must survive a round trip.");
    }

    /// Returns the error of the dashboard `ROWS` after one change to its text.
    fn rows_error(old: &str, new: &str) -> String {
        assert!(
            ROWS.contains(old),
            "The test must change a line that exists."
        );
        Dashboard::from_toml(&ROWS.replacen(old, new, 1))
            .unwrap_err()
            .to_string()
    }

    /// The renderer draws a row panel as one line across the screen. A row
    /// panel of another shape would draw a line that the file does not state.
    #[test]
    fn validate_returns_an_error_for_a_row_panel_that_does_not_span_the_grid() {
        for grid in [
            "grid = { x = 2, y = 4, w = 22, h = 1 }",
            "grid = { x = 0, y = 4, w = 12, h = 1 }",
            "grid = { x = 0, y = 4, w = 24, h = 2 }",
        ] {
            let err = rows_error("grid = { x = 0, y = 4, w = 24, h = 1 }", grid);
            assert!(
                err.contains("whole grid"),
                "The message must state the shape. {grid} {err}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_row_panel_that_holds_a_target() {
        let err = rows_error(
            "grid = { x = 0, y = 4, w = 24, h = 1 }",
            "grid = { x = 0, y = 4, w = 24, h = 1 }\n[[panel.target]]\nsource = \"s\"\nexpr = \"cpu\"",
        );
        assert!(err.contains("shows no data"), "The message is wrong. {err}");
    }

    /// Every other kind of panel ignores the field. A person who writes it on
    /// such a panel expects a collapse that the panel never draws.
    #[test]
    fn validate_returns_an_error_for_the_field_collapsed_on_a_panel_that_is_not_a_row() {
        let err = rows_error("kind = \"table\"", "kind = \"table\"\ncollapsed = false");
        assert!(err.contains("kind row"), "The message is wrong. {err}");
    }

    /// A row panel holds the panels below it by their place on the grid. A
    /// panel that crosses the line of a row panel would belong to two places.
    #[test]
    fn validate_returns_an_error_for_a_panel_that_crosses_the_line_of_a_row_panel() {
        let err = rows_error(
            "grid = { x = 0, y = 5, w = 24, h = 6 }",
            "grid = { x = 0, y = 5, w = 24, h = 7 }",
        );
        assert!(
            err.contains("crosses the line of the row \"details\""),
            "The message must name the panel and the row panel. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_two_row_panels_on_one_line() {
        let err = rows_error(
            "grid = { x = 0, y = 11, w = 24, h = 1 }",
            "grid = { x = 0, y = 4, w = 24, h = 1 }",
        );
        assert!(
            err.contains("crosses the line"),
            "The message is wrong. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_when_a_panel_passes_the_grid_edge() {
        let toml = r#"
title = "x"
[[panel]]
title = "wide"
kind = "stat"
grid = { x = 20, y = 0, w = 8, h = 4 }
"#;
        let err = Dashboard::from_toml(toml).unwrap_err().to_string();
        assert!(err.contains("column grid"), "The message is wrong. {err}");
    }

    /// A panel of a very large `x` must return an error, and it must not end
    /// the program. The check adds `x` and `w`, and that addition passed the
    /// largest number that a `u16` holds before this rule.
    #[test]
    fn validate_returns_an_error_for_a_panel_that_starts_past_the_grid() {
        let toml = r#"
title = "x"
[[panel]]
title = "far"
kind = "stat"
grid = { x = 65535, y = 0, w = 1, h = 4 }
"#;
        let err = Dashboard::from_toml(toml).unwrap_err().to_string();
        assert!(err.contains("column grid"), "The message is wrong. {err}");
    }

    #[test]
    fn validate_returns_an_error_for_a_panel_of_zero_width() {
        let toml = r#"
title = "x"
[[panel]]
title = "flat"
kind = "stat"
grid = { x = 0, y = 0, w = 0, h = 4 }
"#;
        assert!(Dashboard::from_toml(toml).is_err());
    }

    #[test]
    fn validate_returns_an_error_for_an_undeclared_data_source() {
        let toml = r#"
title = "x"
[source.a]
kind = "testdata"
[[panel]]
title = "p"
kind = "stat"
grid = { x = 0, y = 0, w = 4, h = 4 }
[[panel.target]]
source = "b"
expr = "q"
"#;
        let err = Dashboard::from_toml(toml).unwrap_err().to_string();
        assert!(
            err.contains("undeclared source"),
            "The message is wrong. {err}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_an_empty_title() {
        assert!(Dashboard::from_toml("title = \"  \"").is_err());
    }

    #[test]
    fn validate_returns_an_error_for_a_wrong_refresh_duration() {
        assert!(Dashboard::from_toml("title = \"x\"\nrefresh = \"soon\"").is_err());
    }

    /// Returns the text of a dashboard that holds the given `from` value in
    /// the `[time]` table.
    fn dashboard_with_from(from: &str) -> String {
        format!("title = \"x\"\n[time]\nfrom = \"{from}\"\n")
    }

    #[test]
    fn validate_returns_an_error_for_a_refresh_duration_that_does_not_fit() {
        let err = Dashboard::from_toml("title = \"x\"\nrefresh = \"20000000000w\"")
            .expect_err("The reader must not accept a duration that does not fit.")
            .to_string();
        assert!(err.contains("20000000000w"), "The text is {err}");
    }

    #[test]
    fn validate_returns_an_error_for_a_start_that_does_not_fit() {
        let err = Dashboard::from_toml(&dashboard_with_from("now-20000000000w"))
            .expect_err("The reader must not accept a start that does not fit.")
            .to_string();
        assert!(err.contains("20000000000w"), "The text is {err}");
    }

    #[test]
    fn validate_returns_an_error_for_a_range_wider_than_ten_years() {
        let err = Dashboard::from_toml(&dashboard_with_from("now-3651d"))
            .expect_err("The reader must not accept a range above the widest range.")
            .to_string();
        assert!(
            err.contains("`from` field of now-3651d"),
            "The text is {err}"
        );
        assert!(err.contains("wider than 3650 days"), "The text is {err}");
    }

    #[test]
    fn validate_accepts_a_range_of_ten_years() {
        assert!(Dashboard::from_toml(&dashboard_with_from("now-3650d")).is_ok());
    }

    #[test]
    fn validate_returns_an_error_for_a_range_narrower_than_one_second() {
        let err = Dashboard::from_toml(&dashboard_with_from("now-500ms"))
            .expect_err("The reader must not accept a range below the narrowest range.")
            .to_string();
        assert!(err.contains("narrower than 1000 milliseconds"), "{err}");
    }

    #[test]
    fn validate_accepts_a_range_of_one_second() {
        assert!(Dashboard::from_toml(&dashboard_with_from("now-1s")).is_ok());
    }

    /// Returns the text of a dashboard that states this refresh duration.
    fn refresh_text(refresh: &str) -> String {
        format!("title = \"x\"\nrefresh = \"{refresh}\"\n")
    }

    /// A person who writes `0s` asks for the fastest refresh. The runtime would
    /// read the value as no refresh at all, so the check returns an error.
    #[test]
    fn validate_returns_an_error_that_names_refresh_for_a_refresh_of_0() {
        for refresh in ["0s", "0ms", "0m"] {
            let error = Dashboard::from_toml(&refresh_text(refresh))
                .expect_err("A refresh of 0 is a fault.")
                .to_string();
            assert!(
                error.contains("refresh") && error.contains("more than 0"),
                "The message for {refresh} is wrong. {error}"
            );
        }
    }

    #[test]
    fn validate_accepts_a_refresh_above_0_and_a_dashboard_with_no_refresh() {
        for refresh in ["1ms", "1s"] {
            assert!(
                Dashboard::from_toml(&refresh_text(refresh)).is_ok(),
                "The refresh {refresh} is correct."
            );
        }
        assert!(
            Dashboard::from_toml("title = \"x\"\n").is_ok(),
            "A dashboard with no refresh is correct."
        );
    }

    /// Returns the text of a dashboard whose one panel states this unit.
    fn unit_text(unit: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"cpu\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\nunit = \"{unit}\"\n"
        )
    }

    #[test]
    fn validate_accepts_each_unit_of_the_list() {
        for unit in UNITS {
            assert!(
                Dashboard::from_toml(&unit_text(unit)).is_ok(),
                "The unit {unit} is in the list, so it is correct."
            );
        }
    }

    /// A unit that no rule knows would draw no letter of a unit. The match is
    /// exact, so a name that differs in case alone also returns an error.
    #[test]
    fn validate_returns_an_error_that_names_a_unit_that_no_rule_knows() {
        for unit in ["byte", "Percent", "bytes/sec", "", "furlongs"] {
            let error = Dashboard::from_toml(&unit_text(unit))
                .expect_err("A unit that no rule knows is a fault.")
                .to_string();
            assert!(
                error.contains(&format!("{unit:?}")),
                "The message must name the unit {unit:?}. {error}"
            );
            assert!(
                error.contains("\"cpu\""),
                "The message must name the panel. {error}"
            );
            for name in UNITS {
                assert!(
                    error.contains(name),
                    "The message must list the unit {name}. {error}"
                );
            }
        }
    }

    /// Returns the text of a dashboard whose one panel states this unit, and
    /// this extra line.
    fn unit_and_line(unit: Option<&str>, line: &str) -> String {
        let unit = unit
            .map(|u| format!("unit = \"{u}\"\n"))
            .unwrap_or_default();
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\n{unit}{line}\n"
        )
    }

    #[test]
    fn from_toml_reads_the_scale_and_the_short_form_of_a_panel() {
        let text = unit_and_line(Some("bytes"), "scale = \"si\"\nshort = true");
        let dash = Dashboard::from_toml(&text).unwrap();
        assert_eq!(dash.panels[0].scale, Some(Scale::Si));
        assert_eq!(dash.panels[0].short, Some(true));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
        let plain = Dashboard::from_toml(&unit_and_line(Some("bytes"), "")).unwrap();
        assert_eq!((plain.panels[0].scale, plain.panels[0].short), (None, None));
        assert!(!plain.to_toml().unwrap().contains("scale"));
        assert!(!plain.to_toml().unwrap().contains("short"));
    }

    #[test]
    fn validate_accepts_a_scale_and_a_short_form_for_a_count_of_bytes() {
        for unit in [Some("bytes"), Some("bytes/s"), None] {
            for line in [
                "scale = \"iec\"",
                "short = false",
                "scale = \"si\"\nshort = true",
            ] {
                assert!(
                    Dashboard::from_toml(&unit_and_line(unit, line)).is_ok(),
                    "The unit {unit:?} can hold the line {line}."
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_scale_or_a_short_form_on_a_unit_without_bytes() {
        for unit in ["percent", "seconds", "celsius", "duration"] {
            for (field, noun, line) in [
                ("scale", "scale", "scale = \"iec\""),
                ("short", "short form", "short = true"),
            ] {
                let error = Dashboard::from_toml(&unit_and_line(Some(unit), line))
                    .expect_err("A unit that is not a count of bytes has no scale.")
                    .to_string();
                assert!(
                    error.contains(&format!(
                        "panel \"net\" states the field {field}, and its unit is {unit}. \
                         Only a count of bytes has a {noun}"
                    )),
                    "The message is wrong. {error}"
                );
            }
        }
    }

    /// A top panel states a unit for the column that gives the order alone. The
    /// fields `scale` and `short` reach every other column, so no unit of the
    /// panel makes them useless.
    #[test]
    fn validate_accepts_a_scale_and_a_short_form_on_a_top_panel_of_any_unit() {
        for unit in ["percent", "seconds", "celsius", "bytes"] {
            let text = unit_and_line(Some(unit), "scale = \"si\"\nshort = true")
                .replace("kind = \"stat\"", "kind = \"top\"");
            assert!(
                Dashboard::from_toml(&text).is_ok(),
                "A top panel of the unit {unit} can state both fields."
            );
        }
    }

    #[test]
    fn from_toml_reads_the_bits_field_of_a_panel() {
        for (line, expected) in [("bits = true", Some(true)), ("bits = false", Some(false))] {
            let dash = Dashboard::from_toml(&unit_and_line(Some("bytes/s"), line)).unwrap();
            assert_eq!(dash.panels[0].bits, expected, "The line {line}.");
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash);
            assert!(dash.to_toml().unwrap().contains(line));
        }
        let plain = Dashboard::from_toml(&unit_and_line(Some("bytes/s"), "")).unwrap();
        assert_eq!(plain.panels[0].bits, None);
        assert!(!plain.to_toml().unwrap().contains("bits"));
    }

    #[test]
    fn validate_accepts_the_bits_field_for_a_count_of_bytes_and_for_no_unit() {
        for unit in [Some("bytes"), Some("bytes/s"), None] {
            for line in ["bits = true", "bits = false"] {
                assert!(
                    Dashboard::from_toml(&unit_and_line(unit, line)).is_ok(),
                    "The unit {unit:?} can hold the line {line}."
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_the_bits_field_on_a_unit_without_bytes() {
        for unit in ["percent", "seconds", "celsius", "duration"] {
            let error = Dashboard::from_toml(&unit_and_line(Some(unit), "bits = true"))
                .expect_err("A unit that is not a count of bytes has no form in bits.")
                .to_string();
            assert!(
                error.contains(&format!(
                    "panel \"net\" states the field bits, and its unit is {unit}. \
                     Only a count of bytes has a form in bits"
                )),
                "The message is wrong. {error}"
            );
        }
    }

    #[test]
    fn validate_accepts_the_bits_field_on_a_top_panel_of_any_unit() {
        for unit in ["percent", "seconds", "celsius", "bytes"] {
            let text = unit_and_line(Some(unit), "bits = true")
                .replace("kind = \"stat\"", "kind = \"top\"");
            assert!(
                Dashboard::from_toml(&text).is_ok(),
                "A top panel of the unit {unit} can state the field bits."
            );
        }
    }

    #[test]
    fn from_toml_returns_an_error_for_a_scale_that_no_rule_knows() {
        for name in ["binary", "Iec", ""] {
            let text = unit_and_line(Some("bytes"), &format!("scale = \"{name}\""));
            assert!(Dashboard::from_toml(&text).is_err(), "The scale {name:?}.");
        }
    }

    /// Returns the text of a dashboard whose one panel holds one target with
    /// this extra line.
    fn target_with(line: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\n{line}\n"
        )
    }

    #[test]
    fn from_toml_reads_the_input_unit_of_a_target() {
        let dash = Dashboard::from_toml(&target_with("input = \"MiB/s\"")).unwrap();
        assert_eq!(dash.panels[0].targets[0].input.as_deref(), Some("MiB/s"));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
        let plain = Dashboard::from_toml(&target_with("")).unwrap();
        assert_eq!(plain.panels[0].targets[0].input, None);
        assert!(
            !plain.to_toml().unwrap().contains("input"),
            "The writer leaves out a field that the target does not state."
        );
    }

    /// Returns the text of a dashboard whose one panel holds two targets, with
    /// the lines `first` and `second` after the first and the second target.
    fn two_targets(first: &str, second: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\n{first}\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"down\"\n{second}\n"
        )
    }

    #[test]
    fn from_toml_reads_and_writes_the_name_of_a_target() {
        let dash = Dashboard::from_toml(&target_with("name = \"load\"")).unwrap();
        assert_eq!(dash.panels[0].targets[0].name.as_deref(), Some("load"));
        let text = dash.to_toml().unwrap();
        assert!(
            text.contains("name = \"load\""),
            "The writer must write the name of a target."
        );
        assert_eq!(Dashboard::from_toml(&text).unwrap(), dash);
    }

    #[test]
    fn a_target_that_states_no_name_holds_none_and_the_writer_leaves_the_field_out() {
        let dash = Dashboard::from_toml(&target_with("")).unwrap();
        assert_eq!(dash.panels[0].targets[0].name, None);
        assert!(
            !dash.to_toml().unwrap().contains("name ="),
            "The writer leaves out a field that the target does not state."
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_target_with_an_empty_name() {
        let error = Dashboard::from_toml(&target_with("name = \"\""))
            .expect_err("An empty name finds no frame.")
            .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states a target with an empty name"
        );
    }

    #[test]
    fn validate_returns_an_error_for_two_targets_of_one_panel_with_one_name() {
        let error = Dashboard::from_toml(&two_targets("name = \"a\"", "name = \"a\""))
            .expect_err("Two targets of one panel share a name.")
            .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states the target name \"a\" two \
             times. Each target of a panel needs its own name"
        );
    }

    #[test]
    fn validate_accepts_two_names_that_differ_and_two_targets_that_state_no_name() {
        assert!(Dashboard::from_toml(&two_targets("name = \"a\"", "name = \"b\"")).is_ok());
        assert!(Dashboard::from_toml(&two_targets("", "")).is_ok());
        assert!(Dashboard::from_toml(&two_targets("name = \"a\"", "")).is_ok());
    }

    #[test]
    fn validate_accepts_one_name_on_the_targets_of_two_panels() {
        let text = "title = \"x\"\n\
            [[panel]]\ntitle = \"a\"\nkind = \"stat\"\ngrid = { x = 0, y = 0, w = 6, h = 4 }\n\
            [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\nname = \"load\"\n\
            [[panel]]\ntitle = \"b\"\nkind = \"stat\"\ngrid = { x = 6, y = 0, w = 6, h = 4 }\n\
            [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\nname = \"load\"\n";
        assert!(
            Dashboard::from_toml(text).is_ok(),
            "A name needs to be unique inside one panel only."
        );
    }

    #[test]
    fn validate_accepts_each_input_unit_with_and_without_the_suffix_s() {
        for unit in crate::INPUT_UNITS {
            for text in [unit.to_string(), format!("{unit}/s")] {
                assert!(
                    Dashboard::from_toml(&target_with(&format!("input = \"{text}\""))).is_ok(),
                    "The input unit {text} is in the list."
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_that_lists_the_input_units() {
        for text in ["mb", "PB", "bytes", "", "MB/s/s", "MiB ", "Mb", "Mbps"] {
            let error = Dashboard::from_toml(&target_with(&format!("input = \"{text}\"")))
                .expect_err("An input unit that no rule knows is a fault.")
                .to_string();
            assert_eq!(
                error,
                format!(
                    "The dashboard is not correct. panel \"net\" states the input unit \
                     {text:?}. The known input units are B, kB, KB, MB, GB, TB, KiB, MiB, \
                     GiB, TiB, bit, kbit, Kbit, Mbit, Gbit, Tbit, Kibit, Mibit, Gibit, \
                     Tibit, each with or without /s"
                )
            );
        }
    }

    /// Returns the text of a dashboard whose panel states a unit and holds one
    /// target that states the input unit `KiB`.
    fn unit_and_input(unit: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\nunit = \"{unit}\"\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\ninput = \"KiB\"\n"
        )
    }

    #[test]
    fn validate_returns_an_error_for_an_input_unit_on_a_panel_of_percent_or_seconds() {
        for unit in ["percent", "seconds", "duration"] {
            let error = Dashboard::from_toml(&unit_and_input(unit))
                .expect_err("An input unit gives bytes, and the panel states another unit.")
                .to_string();
            assert_eq!(
                error,
                format!(
                    "The dashboard is not correct. panel \"net\" states the unit {unit}, and a \
                     target of it states the input unit \"KiB\". An input unit gives a count \
                     of bytes"
                )
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_an_input_unit_on_a_panel_of_celsius() {
        let error = Dashboard::from_toml(&unit_and_input("celsius"))
            .expect_err("An input unit gives bytes, and the panel states a temperature.")
            .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states the unit celsius, and a \
             target of it states the input unit \"KiB\". An input unit gives a count \
             of bytes"
        );
    }

    #[test]
    fn validate_accepts_an_input_unit_on_a_panel_of_bytes() {
        for unit in ["bytes", "bytes/s"] {
            assert!(
                Dashboard::from_toml(&unit_and_input(unit)).is_ok(),
                "The unit {unit} can hold an input unit."
            );
        }
    }

    /// Returns a dashboard of one panel of the stated kind. The panel holds
    /// the stated lines, and then two targets. The second target holds the
    /// stated line.
    fn two_targets_below(kind: &str, panel_lines: &str, target_line: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"net\"\nkind = \"{kind}\"\n\
             grid = {{ x = 0, y = 0, w = 6, h = 4 }}\n{panel_lines}\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"rx\"\n\
             [[panel.target]]\nsource = \"s\"\nexpr = \"tx\"\n{target_line}\n"
        )
    }

    #[test]
    fn from_toml_reads_the_field_below_of_a_target() {
        let dash =
            Dashboard::from_toml(&two_targets_below("timeseries", "", "below = true")).unwrap();
        let targets = &dash.panels[0].targets;
        assert_eq!((targets[0].below, targets[1].below), (None, Some(true)));
        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
        let plain = Dashboard::from_toml(&two_targets_below("timeseries", "", "")).unwrap();
        assert!(
            !plain.to_toml().unwrap().contains("below"),
            "The writer leaves out a field that the target does not state."
        );
    }

    #[test]
    fn a_panel_diverges_when_one_of_its_targets_draws_below_the_zero_line() {
        let diverges = |line: &str| {
            Dashboard::from_toml(&two_targets_below("timeseries", "", line))
                .unwrap()
                .panels[0]
                .diverges()
        };
        assert!(diverges("below = true"));
        assert!(!diverges("below = false"));
        assert!(!diverges(""));
    }

    #[test]
    fn validate_returns_an_error_for_a_target_below_the_zero_line_on_a_panel_that_is_not_a_chart() {
        for kind in ["stat", "gauge", "bargauge", "table", "top"] {
            let error = Dashboard::from_toml(&two_targets_below(kind, "", "below = true"))
                .expect_err("Only a time series panel holds a zero line.")
                .to_string();
            assert_eq!(
                error,
                "The dashboard is not correct. panel \"net\" states the field below for a \
                 target. Only a panel of the kind timeseries or strip draws a series below a zero line",
                "The kind {kind}."
            );
        }
    }

    #[test]
    fn validate_accepts_a_target_that_states_below_as_false_on_each_kind_of_panel() {
        for kind in ["timeseries", "stat", "gauge", "bargauge", "table", "top"] {
            assert!(
                Dashboard::from_toml(&two_targets_below(kind, "", "below = false")).is_ok(),
                "The kind {kind} draws no series below a zero line, and it states none."
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_min_on_a_panel_that_diverges() {
        let error = Dashboard::from_toml(&two_targets_below(
            "timeseries",
            "min = 5.0",
            "below = true",
        ))
        .expect_err("The zero line is the lower end of each side.")
        .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states the field min, and a target \
             of it draws below the zero line. Each side of that chart starts at the zero line"
        );
        assert!(
            Dashboard::from_toml(&two_targets_below("timeseries", "min = 5.0", "")).is_ok(),
            "A chart that does not diverge keeps its field min."
        );
        assert!(
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                "max = 5.0",
                "below = true"
            ))
            .is_ok(),
            "The field max states the end of each side."
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_on_a_panel_that_diverges() {
        let error = Dashboard::from_toml(&two_targets_below(
            "timeseries",
            "gradient = true",
            "below = true",
        ))
        .expect_err("A chart that diverges keeps the colour of each series.")
        .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states a gradient, and a target of \
             it draws below the zero line. That chart keeps the colour of each series"
        );
        assert!(
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                "gradient = false",
                "below = true"
            ))
            .is_ok(),
            "A gradient that is off draws no gradient."
        );
    }

    #[test]
    fn a_time_series_panel_reads_the_field_stack_series() {
        for (text, want, stacks) in [("true", Some(true), true), ("false", Some(false), false)] {
            let dash =
                Dashboard::from_toml(&one_panel("timeseries", &format!("stack_series = {text}")))
                    .expect("The reader must accept the field stack_series.");
            assert_eq!(dash.panels[0].stack_series, want);
            assert_eq!(dash.panels[0].stacks(), stacks, "{text}");
            let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip.");
        }
    }

    #[test]
    fn a_panel_that_states_no_stack_series_writes_no_field_and_does_not_stack() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.panels[0].stack_series, None);
        assert!(!dash.panels[0].stacks());
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("stack_series"),
            "The writer leaves out a field that the panel does not state. {written}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_stack_series_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            for value in ["true", "false"] {
                let err =
                    Dashboard::from_toml(&one_panel(kind, &format!("stack_series = {value}")))
                        .unwrap_err()
                        .to_string();
                assert_eq!(
                    err,
                    "The dashboard is not correct. panel \"processes\" states the field \
                     stack_series. Only a panel of the kind timeseries or strip reads that field",
                    "{kind} {value}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_stack_series_with_a_target_below_the_zero_line() {
        let error = Dashboard::from_toml(&two_targets_below(
            "timeseries",
            "stack_series = true",
            "below = true",
        ))
        .expect_err("A stack starts at the bottom of the axis, and not at a zero line.")
        .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states the field stack_series, and a \
             target of it draws below the zero line. A stack starts at the bottom of the axis"
        );
        for (panel, target) in [
            ("stack_series = false", "below = true"),
            ("stack_series = true", "below = false"),
            ("stack_series = true", ""),
        ] {
            assert!(
                Dashboard::from_toml(&two_targets_below("timeseries", panel, target)).is_ok(),
                "{panel} and {target} make no stack below a zero line."
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_stack_series_with_a_gradient() {
        let error = Dashboard::from_toml(&two_targets_below(
            "timeseries",
            "stack_series = true\ngradient = true",
            "",
        ))
        .expect_err("Each band of a stack keeps the colour of its series.")
        .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"net\" states the field stack_series and a \
             gradient. Each band of a stack keeps the colour of its series"
        );
        assert!(
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                "stack_series = true\ngradient = false",
                ""
            ))
            .is_ok(),
            "A gradient that is off draws no gradient."
        );
        assert!(
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                "stack_series = false\ngradient = true",
                ""
            ))
            .is_ok(),
            "A panel that does not stack can state a gradient."
        );
    }

    /// ADR 0210 in `docs/contributor/adr` records the rule.
    #[test]
    fn validate_returns_an_error_for_stack_series_with_a_line_marker() {
        for marker in ["line", "heavy line"] {
            let error = Dashboard::from_toml(&two_targets_below(
                "timeseries",
                &format!("stack_series = true\nmarker = \"{marker}\""),
                "",
            ))
            .expect_err("A stacked chart draws with no line marker.")
            .to_string();
            assert_eq!(
                error,
                format!(
                    "The dashboard is not correct. panel \"net\" states the field stack_series \
                     and the marker \"{marker}\". A stacked chart draws with no line marker"
                )
            );
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                &format!("stack_series = false\nmarker = \"{marker}\""),
                "",
            ))
            .expect("A chart that does not stack can state a line marker.");
        }
        for marker in ["braille", "octant", "half block", "block"] {
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                &format!("stack_series = true\nmarker = \"{marker}\""),
                "",
            ))
            .unwrap_or_else(|error| panic!("A stack accepts the marker {marker}. {error}"));
        }
    }

    /// The key `m` changes the marker of the dashboard, so that marker
    /// can be a line marker in a dashboard whose charts all stack.
    #[test]
    fn validate_accepts_a_line_marker_of_the_top_level_with_a_panel_that_stacks() {
        let text = two_targets_below("timeseries", "stack_series = true", "");
        let dash = Dashboard::from_toml(&format!("marker = \"line\"\n{text}"))
            .expect("The marker of the top level belongs to no one panel.");
        assert_eq!(dash.marker_in_effect(), Marker::Line);
    }

    #[test]
    fn validate_accepts_stack_series_with_each_other_field_of_a_chart() {
        let lines = [
            "axis = \"inside\"",
            "axis = \"inside right\"",
            "value_labels = \"left\"",
            "step = \"round\"",
            "min = 0\nmax = 100",
            "unit = \"percent\"",
        ];
        for line in lines {
            Dashboard::from_toml(&two_targets_below(
                "timeseries",
                &format!("stack_series = true\n{line}"),
                "",
            ))
            .unwrap_or_else(|error| panic!("A stack accepts {line}. {error}"));
        }
    }

    #[test]
    fn a_source_keeps_the_options_that_its_own_type_reads() {
        let toml = r#"
title = "x"
[source.prom]
kind = "prometheus"
url = "http://127.0.0.1:9090"
min_step = "15s"
"#;
        let dash = Dashboard::from_toml(toml).unwrap();
        let source = &dash.sources["prom"];
        assert_eq!(source.kind, "prometheus");
        assert_eq!(source.url.as_deref(), Some("http://127.0.0.1:9090"));
        assert_eq!(
            source.options["min_step"].as_str(),
            Some("15s"),
            "Only the data source reads this option, so the dashboard must keep it."
        );
    }

    /// Returns the text of the error that a dashboard of one variable gives.
    ///
    /// The helper writes the title and one data source, so each test below
    /// holds the lines of its own variable alone.
    fn variable_error(body: &str) -> String {
        let text = format!("title = \"x\"\n[source.a]\nkind = \"testdata\"\n{body}");
        Dashboard::from_toml(&text)
            .expect_err("The dashboard must hold a fault.")
            .to_string()
    }

    #[test]
    fn a_dashboard_reads_a_variable_and_the_value_that_it_holds() {
        let toml = r#"
title = "x"
[source.a]
kind = "testdata"

[[variable]]
name = "job"
label = "the job"
options = ["web", "db"]
current = "web"

[[panel]]
title = "p"
kind = "stat"
grid = { x = 0, y = 0, w = 4, h = 4 }
[[panel.target]]
source = "a"
expr = "up{job=\"$job\"}"
"#;
        let dash = Dashboard::from_toml(toml).expect("The dashboard must be correct.");
        assert_eq!(dash.variables.len(), 1);
        assert_eq!(dash.variables[0].name, "job");
        assert_eq!(dash.variables[0].label.as_deref(), Some("the job"));
        assert_eq!(dash.variables[0].options, vec!["web", "db"]);
        assert_eq!(dash.variables[0].current.as_deref(), Some("web"));

        let round = Dashboard::from_toml(&dash.to_toml().unwrap()).unwrap();
        assert_eq!(round, dash);
    }

    #[test]
    fn to_query_puts_the_value_of_a_variable_into_the_text_of_the_query() {
        let target = Target {
            source: "a".into(),
            expr: r#"up{job="$job"}"#.into(),
            name: None,
            legend: None,
            input: None,
            below: None,
        };
        let mut values = BTreeMap::new();
        values.insert("job".to_string(), "web".to_string());
        assert_eq!(target.to_query(&values).expr, r#"up{job="web"}"#);
        assert_eq!(
            target.to_query(&BTreeMap::new()).expr,
            r#"up{job="$job"}"#,
            "The rule keeps a reference that names no value as plain text."
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_variable_that_states_no_choice() {
        let error = variable_error("[[variable]]\nname = \"job\"\n");
        assert!(
            error.contains("no option and no query"),
            "The message is wrong. {error}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_variable_that_states_its_choices_two_times() {
        let error = variable_error(
            "[[variable]]\nname = \"job\"\noptions = [\"web\"]\n\
             query = { source = \"a\", expr = \"job\" }\n",
        );
        assert!(error.contains("one place"), "The message is wrong. {error}");
    }

    #[test]
    fn validate_returns_an_error_for_a_variable_name_that_no_query_can_refer_to() {
        for name in ["", "my job", "2job", "$job"] {
            let error = variable_error(&format!(
                "[[variable]]\nname = \"{name}\"\noptions = [\"a\"]\n"
            ));
            assert!(
                error.contains("no query can refer to"),
                "The name {name:?} must not pass. {error}"
            );
        }
    }

    /// `Snapshot` holds the value of each variable under its name. Two
    /// variables of one name would give one of them no place there.
    #[test]
    fn validate_returns_an_error_for_two_variables_that_carry_one_name() {
        let error = variable_error(
            "[[variable]]\nname = \"job\"\noptions = [\"a\"]\n\
             [[variable]]\nname = \"job\"\noptions = [\"b\"]\n",
        );
        assert!(
            error.contains("two variables"),
            "The message is wrong. {error}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_current_value_that_is_not_an_option() {
        let error =
            variable_error("[[variable]]\nname = \"job\"\noptions = [\"web\"]\ncurrent = \"db\"\n");
        assert!(
            error.contains("not one of its options"),
            "The message is wrong. {error}"
        );
    }

    #[test]
    fn validate_accepts_a_current_value_of_a_variable_that_states_a_query() {
        let toml = "title = \"x\"\n[source.a]\nkind = \"testdata\"\n\
                    [[variable]]\nname = \"job\"\n\
                    query = { source = \"a\", expr = \"job\" }\ncurrent = \"web\"\n";
        let dash = Dashboard::from_toml(toml)
            .expect("Only the data source knows the choices of such a variable.");
        assert_eq!(dash.variables[0].current.as_deref(), Some("web"));
    }

    #[test]
    fn validate_returns_an_error_for_a_variable_that_names_an_undeclared_source() {
        let error = variable_error(
            "[[variable]]\nname = \"job\"\nquery = { source = \"b\", expr = \"job\" }\n",
        );
        assert!(
            error.contains("undeclared source"),
            "A variable and a panel must report this fault with the same words. {error}"
        );
    }

    /// The rule reads the text of a query one time, so one variable cannot
    /// reach another. A dashboard that asks for that must report the fault.
    #[test]
    fn validate_returns_an_error_for_a_variable_query_that_refers_to_a_variable() {
        let error = variable_error(
            "[[variable]]\nname = \"job\"\noptions = [\"web\"]\n\
             [[variable]]\nname = \"host\"\n\
             query = { source = \"a\", expr = \"up{job=\\\"$job\\\"}\" }\n",
        );
        assert!(
            error.contains("refers to no variable"),
            "The message is wrong. {error}"
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_panel_that_refers_to_an_undeclared_variable() {
        let error = variable_error(
            "[[panel]]\ntitle = \"p\"\nkind = \"stat\"\n\
             grid = { x = 0, y = 0, w = 4, h = 4 }\n\
             [[panel.target]]\nsource = \"a\"\nexpr = \"up{job=\\\"$job\\\"}\"\n",
        );
        assert!(
            error.contains("undeclared variable"),
            "The message is wrong. {error}"
        );
    }

    /// A dashboard declares a variable after the panel that refers to it. The
    /// order of the document must not decide whether the dashboard is
    /// correct.
    #[test]
    fn validate_reads_a_variable_that_the_dashboard_declares_after_the_panel() {
        let toml = r#"
title = "x"
[source.a]
kind = "testdata"

[[panel]]
title = "p"
kind = "stat"
grid = { x = 0, y = 0, w = 4, h = 4 }
[[panel.target]]
source = "a"
expr = "$signal"

[[variable]]
name = "signal"
options = ["sine"]
"#;
        assert!(Dashboard::from_toml(toml).is_ok());
    }

    #[test]
    fn from_toml_returns_an_error_for_an_unknown_key() {
        let err = Dashboard::from_toml("title = \"x\"\nnonsense = 1")
            .unwrap_err()
            .to_string();
        assert!(err.contains("nonsense"), "The message is wrong. {err}");
    }

    /// Returns the text of a dashboard with this line before the first panel.
    fn with_padding(line: &str) -> String {
        format!("title = \"x\"\n{line}\n")
    }

    /// Returns the text of the error that a dashboard with this line returns.
    fn padding_error(line: &str) -> String {
        Dashboard::from_toml(&with_padding(line))
            .expect_err("The dashboard holds a fault.")
            .to_string()
    }

    #[test]
    fn a_dashboard_with_no_title_padding_states_none() {
        let dash = Dashboard::from_toml("title = \"x\"").expect("The dashboard is correct.");
        assert_eq!(dash.title_padding, TitlePadding::None);
    }

    #[test]
    fn title_padding_takes_each_of_the_four_names() {
        for (name, want) in [
            ("none", TitlePadding::None),
            ("space", TitlePadding::Space),
            ("corners", TitlePadding::Corners),
            ("square", TitlePadding::Square),
        ] {
            let dash = Dashboard::from_toml(&with_padding(&format!("title_padding = \"{name}\"")))
                .expect("The name is correct.");
            assert_eq!(dash.title_padding, want, "{name}");
        }
    }

    #[test]
    fn title_padding_takes_a_table_with_a_left_text_and_a_right_text() {
        let dash = Dashboard::from_toml(&with_padding(
            "title_padding = { left = \"┤ \", right = \" ├\" }",
        ))
        .expect("The table is correct.");
        assert_eq!(
            dash.title_padding,
            TitlePadding::Text {
                left: "┤ ".to_string(),
                right: " ├".to_string()
            }
        );
    }

    #[test]
    fn title_padding_returns_an_error_for_an_unknown_name() {
        let error = padding_error("title_padding = \"round\"");
        assert!(
            error.contains("round") && error.contains("corners"),
            "{error}"
        );
    }

    #[test]
    fn the_error_for_an_unknown_name_lists_the_four_names() {
        let error = padding_error("title_padding = \"round\"");
        for name in ["none", "space", "corners", "square"] {
            assert!(error.contains(&format!("\"{name}\"")), "{name}: {error}");
        }
    }

    #[test]
    fn the_file_reads_square_and_writes_it_back() {
        let dash = Dashboard::from_toml(&with_padding("title_padding = \"square\""))
            .expect("The name is correct.");
        assert_eq!(dash.title_padding, TitlePadding::Square);
        let text = dash.to_toml().expect("The dashboard can be written.");
        assert!(text.contains("title_padding = \"square\""), "{text}");
    }

    #[test]
    fn title_padding_returns_an_error_for_an_unknown_key_of_the_table() {
        let error = padding_error("title_padding = { left = \"a\", right = \"b\", top = \"c\" }");
        assert!(error.contains("top"), "{error}");
    }

    #[test]
    fn title_padding_returns_an_error_when_the_table_lacks_a_key() {
        for line in [
            "title_padding = { left = \"a\" }",
            "title_padding = { right = \"a\" }",
            "title_padding = {}",
        ] {
            let error = padding_error(line);
            assert!(error.contains("both keys"), "{line} {error}");
        }
    }

    #[test]
    fn title_padding_returns_an_error_for_a_value_that_is_not_a_name_or_a_table() {
        assert!(Dashboard::from_toml(&with_padding("title_padding = 3")).is_err());
        assert!(Dashboard::from_toml(&with_padding("title_padding = true")).is_err());
        assert!(
            Dashboard::from_toml(&with_padding("title_padding = { left = 1, right = 2 }")).is_err()
        );
    }

    #[test]
    fn title_padding_returns_an_error_for_a_text_of_a_wrong_length() {
        for (left, right) in [("", "b"), ("a", ""), ("abcde", "b"), ("a", "abcde")] {
            let line = format!("title_padding = {{ left = \"{left}\", right = \"{right}\" }}");
            let error = padding_error(&line);
            assert!(
                error.contains("title_padding") && error.contains("1 to 4"),
                "{line} {error}"
            );
        }
    }

    #[test]
    fn title_padding_takes_a_text_of_1_to_4_characters() {
        for text in ["a", "abcd", "┤ ├─", "中央"] {
            let line = format!("title_padding = {{ left = \"{text}\", right = \"{text}\" }}");
            assert!(Dashboard::from_toml(&with_padding(&line)).is_ok(), "{text}");
        }
    }

    #[test]
    fn title_padding_returns_an_error_for_a_control_character() {
        let error = padding_error("title_padding = { left = \"a\\tb\", right = \"c\" }");
        assert!(error.contains("control character"), "{error}");
    }

    #[test]
    fn title_padding_survives_a_write_and_a_read() {
        for padding in [
            TitlePadding::None,
            TitlePadding::Space,
            TitlePadding::Corners,
            TitlePadding::Square,
            TitlePadding::Text {
                left: "┤ ".to_string(),
                right: " ├".to_string(),
            },
        ] {
            let dash = Dashboard {
                title: "x".to_string(),
                title_padding: padding.clone(),
                ..Dashboard::default()
            };
            let text = dash.to_toml().expect("The dashboard can be written.");
            let back = Dashboard::from_toml(&text).expect("The text can be read.");
            assert_eq!(back.title_padding, padding, "{text}");
        }
    }

    #[test]
    fn the_writer_leaves_out_a_title_padding_that_is_none() {
        let dash = Dashboard {
            title: "x".to_string(),
            ..Dashboard::default()
        };
        let text = dash.to_toml().expect("The dashboard can be written.");
        assert!(!text.contains("title_padding"), "{text}");
    }

    /// The seven values of the field `title_bar_line`, each with its line of the file.
    fn bar_line_values() -> [(&'static str, TitleBarLine); 7] {
        [
            ("\"none\"", TitleBarLine::None),
            ("\"space\"", TitleBarLine::Space),
            ("\"corners\"", TitleBarLine::Corners),
            ("\"square\"", TitleBarLine::Square),
            ("\"tees\"", TitleBarLine::Tees),
            ("\"vertical\"", TitleBarLine::Vertical),
            (
                "{ left = \"┤ \", right = \" ├\" }",
                TitleBarLine::Text {
                    left: "┤ ".to_string(),
                    right: " ├".to_string(),
                },
            ),
        ]
    }

    #[test]
    fn title_bar_line_takes_each_of_its_seven_values_and_the_file_writes_it_back() {
        for (text, want) in bar_line_values() {
            let line = format!("title_bar_line = {text}");
            let dash = Dashboard::from_toml(&with_padding(&line)).expect("The value is correct.");
            assert_eq!(dash.title_bar_line, Some(want), "{line}");
            let written = dash.to_toml().expect("The dashboard can be written.");
            let back = Dashboard::from_toml(&written).expect("The text can be read.");
            assert_eq!(back, dash, "{written}");
            assert!(written.contains("title_bar_line"), "{written}");
        }
    }

    #[test]
    fn title_bar_line_returns_an_error_for_an_unknown_name_and_lists_the_names() {
        let error = padding_error("title_bar_line = \"round\"");
        assert!(error.contains("round"), "{error}");
        for name in ["none", "space", "corners", "square", "tees", "vertical"] {
            assert!(error.contains(&format!("\"{name}\"")), "{name}: {error}");
        }
    }

    #[test]
    fn title_bar_line_returns_an_error_for_a_table_with_a_bad_text_and_names_the_field() {
        for line in [
            "title_bar_line = { left = \"\", right = \"b\" }",
            "title_bar_line = { left = \"a\", right = \"abcde\" }",
            "title_bar_line = { left = \"a\\tb\", right = \"c\" }",
        ] {
            let error = padding_error(line);
            assert!(error.contains("title_bar_line"), "{line} {error}");
            assert!(!error.contains("title_padding"), "{line} {error}");
        }
    }

    #[test]
    fn title_bar_line_returns_an_error_for_a_table_with_a_wrong_key() {
        let error = padding_error("title_bar_line = { left = \"a\", right = \"b\", top = \"c\" }");
        assert!(error.contains("is not a key of title_bar_line"), "{error}");
        assert!(!error.contains("title_padding"), "{error}");
        let error = padding_error("title_bar_line = { left = \"a\" }");
        assert!(
            error.contains("A table of title_bar_line needs both keys"),
            "{error}"
        );
        assert!(!error.contains("title_padding"), "{error}");
    }

    #[test]
    fn a_dashboard_with_no_title_bar_line_takes_the_form_of_its_title_padding() {
        let pairs = [
            ("none", TitleBarLine::None),
            ("space", TitleBarLine::Space),
            ("corners", TitleBarLine::Corners),
            ("square", TitleBarLine::Square),
        ];
        for (name, want) in pairs {
            let line = format!("title_padding = \"{name}\"");
            let dash = Dashboard::from_toml(&with_padding(&line)).expect("The name is correct.");
            assert_eq!(dash.title_bar_line, None, "{name}");
            assert_eq!(dash.title_bar_line_in_effect(), want, "{name}");
        }
        let dash = Dashboard::from_toml(&with_padding(
            "title_padding = { left = \"┤ \", right = \" ├\" }",
        ))
        .expect("The table is correct.");
        assert_eq!(
            dash.title_bar_line_in_effect(),
            TitleBarLine::Text {
                left: "┤ ".to_string(),
                right: " ├".to_string()
            }
        );
        let dash = Dashboard::from_toml("title = \"x\"").expect("The dashboard is correct.");
        assert_eq!(dash.title_bar_line_in_effect(), TitleBarLine::None);
    }

    #[test]
    fn a_stated_title_bar_line_wins_over_the_title_padding() {
        let text = "title = \"x\"\ntitle_padding = \"corners\"\ntitle_bar_line = \"none\"\n";
        let dash = Dashboard::from_toml(text).expect("The dashboard is correct.");
        assert_eq!(dash.title_bar_line_in_effect(), TitleBarLine::None);
        assert_eq!(dash.title_padding, TitlePadding::Corners);
    }

    #[test]
    fn the_writer_leaves_out_a_title_bar_line_that_the_dashboard_does_not_state() {
        let dash = Dashboard {
            title: "x".to_string(),
            ..Dashboard::default()
        };
        let text = dash.to_toml().expect("The dashboard can be written.");
        assert!(!text.contains("title_bar_line"), "{text}");
    }

    #[test]
    fn the_side_texts_of_each_form_match_the_form() {
        let texts = |line: TitleBarLine| {
            line.side_texts()
                .map(|(l, r)| (l.to_string(), r.to_string()))
        };
        assert_eq!(texts(TitleBarLine::None), None);
        assert_eq!(texts(TitleBarLine::Vertical), None);
        assert_eq!(texts(TitleBarLine::Space), Some((" ".into(), " ".into())));
        assert_eq!(texts(TitleBarLine::Corners), Some(("╮".into(), "╭".into())));
        assert_eq!(texts(TitleBarLine::Square), Some(("┐".into(), "┌".into())));
        assert_eq!(texts(TitleBarLine::Tees), Some(("┤".into(), "├".into())));
    }

    /// The six texts of the field `marker`, each with the marker that it names.
    const MARKER_TEXTS: [(&str, Marker); 6] = [
        ("braille", Marker::Braille),
        ("octant", Marker::Octant),
        ("half block", Marker::HalfBlock),
        ("block", Marker::Block),
        ("line", Marker::Line),
        ("heavy line", Marker::HeavyLine),
    ];

    /// Returns the text of a dashboard that states `marker` at the top level.
    fn marker_dashboard(line: &str) -> String {
        format!(
            "title = \"x\"\n{line}\n[[panel]]\ntitle = \"p\"\nkind = \"timeseries\"\n\
             grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n"
        )
    }

    #[test]
    fn the_top_level_reads_each_text_of_marker_and_writes_it_back() {
        for (text, want) in MARKER_TEXTS {
            let dash = Dashboard::from_toml(&marker_dashboard(&format!("marker = \"{text}\"")))
                .expect("The reader must accept the field marker.");
            assert_eq!(dash.marker, Some(want), "{text}");
            let written = dash.to_toml().unwrap();
            assert!(
                written.contains(&format!("marker = \"{text}\"")),
                "The writer must write the text {text}. {written}"
            );
            let round = Dashboard::from_toml(&written).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip. {text}");
        }
    }

    #[test]
    fn a_time_series_panel_reads_each_text_of_marker_and_writes_it_back() {
        for (text, want) in MARKER_TEXTS {
            let dash =
                Dashboard::from_toml(&one_panel("timeseries", &format!("marker = \"{text}\"")))
                    .expect("The reader must accept the field marker on a panel.");
            assert_eq!(dash.panels[0].marker, Some(want), "{text}");
            assert_eq!(dash.marker, None, "{text}");
            let written = dash.to_toml().unwrap();
            assert!(
                written.contains(&format!("marker = \"{text}\"")),
                "The writer must write the text {text}. {written}"
            );
            let round = Dashboard::from_toml(&written).unwrap();
            assert_eq!(round, dash, "The field must survive a round trip. {text}");
        }
    }

    #[test]
    fn a_dashboard_that_states_no_marker_writes_no_field() {
        let dash = Dashboard::from_toml(&one_panel("timeseries", "")).unwrap();
        assert_eq!(dash.marker, None);
        assert_eq!(dash.panels[0].marker, None);
        let written = dash.to_toml().unwrap();
        assert!(
            !written.contains("marker"),
            "The writer leaves out a field that the file does not state. {written}"
        );
    }

    #[test]
    fn marker_in_effect_returns_the_marker_of_the_top_level_or_braille() {
        let none = Dashboard::from_toml(&marker_dashboard("")).unwrap();
        assert_eq!(none.marker_in_effect(), Marker::Braille);
        for (text, want) in MARKER_TEXTS {
            let dash =
                Dashboard::from_toml(&marker_dashboard(&format!("marker = \"{text}\""))).unwrap();
            assert_eq!(dash.marker_in_effect(), want, "{text}");
        }
    }

    #[test]
    fn the_reader_rejects_a_text_of_marker_that_is_not_one_of_the_six() {
        let top = Dashboard::from_toml(&marker_dashboard("marker = \"swirly\""))
            .unwrap_err()
            .to_string();
        let panel = Dashboard::from_toml(&one_panel("timeseries", "marker = \"swirly\""))
            .unwrap_err()
            .to_string();
        for (place, err) in [("top level", top), ("panel", panel)] {
            assert!(
                err.contains("swirly"),
                "The message names the text. {place} {err}"
            );
            for (text, _) in MARKER_TEXTS {
                assert!(
                    err.contains(&format!("`{text}`")),
                    "The message lists the text {text}. {place} {err}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_marker_on_a_panel_that_is_not_a_time_series() {
        for kind in ["table", "top", "stat", "gauge", "bargauge"] {
            let err = Dashboard::from_toml(&one_panel(kind, "marker = \"line\""))
                .unwrap_err()
                .to_string();
            assert_eq!(
                err,
                "The dashboard is not correct. panel \"processes\" states the field \
                 marker. Only a panel of the kind timeseries or strip reads that field",
                "{kind}"
            );
        }
    }
}

/// Tests for the panel of the kind `grid`, and for the parts of its cells.
#[cfg(test)]
mod grid_tests {
    use super::*;

    /// The grid panel of the example. Its targets are `load` and `heat`.
    const EXAMPLE: &str = r#"
title = "cores"
[source.machine]
kind = "sysinfo"

[[panel]]
title = "core charts"
kind = "grid"
order = "columns"
by = "core"
columns = 3
grid = { x = 0, y = 7, w = 24, h = 4 }

[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.target]]
name = "heat"
source = "machine"
expr = "temperature.cores"

[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
[[panel.part.threshold]]
value = 60.0
color = "warning"
[[panel.part.threshold]]
value = 85.0
color = "critical"
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
[[panel.part]]
kind = "chart"
target = "heat"
min = 30.0
max = 100.0
[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
width = 6
"#;

    /// Returns the text of a dashboard of one grid panel. `panel` holds the
    /// lines that follow the field `by`, and `parts` holds the parts. The panel
    /// holds the targets `load` and `heat`.
    fn grid_text(panel: &str, parts: &str) -> String {
        format!(
            r#"
title = "x"
[[panel]]
title = "cores"
kind = "grid"
by = "core"
{panel}
grid = {{ x = 0, y = 0, w = 24, h = 4 }}
[[panel.target]]
name = "load"
source = "a"
expr = "cpu.cores"
[[panel.target]]
name = "heat"
source = "a"
expr = "temperature.cores"
{parts}
"#
        )
    }

    /// The parts of a correct grid panel.
    const PARTS: &str = "[[panel.part]]\nkind = \"label\"\ntext = \"C{{core}}\"\n";

    #[test]
    fn validate_returns_an_error_for_a_target_below_the_zero_line_on_a_grid_panel() {
        let text = grid_text("", PARTS)
            .replace("expr = \"cpu.cores\"", "expr = \"cpu.cores\"\nbelow = true");
        let error = Dashboard::from_toml(&text)
            .expect_err("A grid panel draws no zero line.")
            .to_string();
        assert_eq!(
            error,
            "The dashboard is not correct. panel \"cores\" states the field below for a \
             target. Only a panel of the kind timeseries or strip draws a series below a zero line"
        );
    }

    /// Returns the message of the error for a dashboard of one grid panel.
    fn error_of(panel: &str, parts: &str) -> String {
        Dashboard::from_toml(&grid_text(panel, parts))
            .expect_err("The test dashboard must hold a fault.")
            .to_string()
    }

    /// Returns the message that the dashboard reports for a fault.
    fn is(fault: &str) -> String {
        format!("The dashboard is not correct. {fault}")
    }

    #[test]
    fn a_grid_panel_reads_each_field_of_the_example() {
        let dashboard = Dashboard::from_toml(EXAMPLE).unwrap();
        let panel = &dashboard.panels[0];
        assert_eq!(panel.kind, PanelKind::Grid);
        assert_eq!(panel.order, Some(GridOrder::Columns));
        assert_eq!(panel.by.as_deref(), Some("core"));
        assert_eq!(panel.columns, Some(Limit::exact(3)));
        assert_eq!(panel.parts.len(), 5);
        assert_eq!(panel.parts[0].kind, PartKind::Label);
        assert_eq!(panel.parts[0].text.as_deref(), Some("C{{core}}"));
        assert_eq!(panel.parts[1].kind, PartKind::Chart);
        assert_eq!(panel.parts[1].target.as_deref(), Some("load"));
        assert_eq!(
            (panel.parts[1].min, panel.parts[1].max),
            (Some(0.0), Some(100.0))
        );
        assert_eq!(panel.parts[1].thresholds.len(), 2);
        assert_eq!(panel.parts[1].thresholds[1].color, "critical");
        assert_eq!(panel.parts[2].kind, PartKind::Value);
        assert_eq!(panel.parts[2].unit.as_deref(), Some("percent"));
        assert_eq!(panel.parts[2].decimals, Some(0));
        assert_eq!(panel.parts[4].width, Some(6));
        assert_eq!(panel.targets[1].name.as_deref(), Some("heat"));
    }

    #[test]
    fn a_grid_panel_that_states_no_order_fills_its_rows_first() {
        let dashboard = Dashboard::from_toml(&grid_text("", PARTS)).unwrap();
        assert_eq!(dashboard.panels[0].order, None);
        assert_eq!(
            dashboard.panels[0].order.unwrap_or_default(),
            GridOrder::Rows
        );
        let rows = Dashboard::from_toml(&grid_text("order = \"rows\"", PARTS)).unwrap();
        assert_eq!(rows.panels[0].order, Some(GridOrder::Rows));
    }

    #[test]
    fn to_toml_and_from_toml_keep_a_grid_panel() {
        let dashboard = Dashboard::from_toml(EXAMPLE).unwrap();
        let again = Dashboard::from_toml(&dashboard.to_toml().unwrap()).unwrap();
        assert_eq!(again, dashboard);
    }

    #[test]
    fn a_panel_that_states_no_grid_field_writes_none() {
        let dashboard = Dashboard::from_toml(&one_panel_of("stat")).unwrap();
        let text = dashboard.to_toml().unwrap();
        for field in ["order", "by", "columns", "rows", "border", "part", "flex"] {
            assert!(!text.contains(field), "The text holds {field}. {text}");
        }
    }

    /// Returns the text of a dashboard of one panel of this kind.
    fn one_panel_of(kind: &str) -> String {
        format!(
            "title = \"x\"\n[[panel]]\ntitle = \"p\"\nkind = \"{kind}\"\n\
             grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n"
        )
    }

    #[test]
    fn the_reader_rejects_a_kind_of_part_that_no_rule_knows() {
        let err = error_of("", "[[panel.part]]\nkind = \"sparkline\"\n");
        assert!(err.contains("sparkline"), "{err}");
    }

    #[test]
    fn the_reader_rejects_a_key_of_a_part_that_no_rule_knows() {
        let err = error_of(
            "",
            "[[panel.part]]\nkind = \"label\"\ntext = \"a\"\nfont = 1\n",
        );
        assert!(err.contains("font"), "{err}");
    }

    #[test]
    fn validate_returns_an_error_for_a_grid_field_on_a_panel_that_is_not_a_grid() {
        for kind in ["timeseries", "stat", "gauge", "bargauge", "table", "top"] {
            for (line, field) in [
                ("order = \"rows\"\n", "order"),
                ("by = \"core\"\n", "by"),
                ("columns = 2\n", "columns"),
                ("rows = { max = 3 }\n", "rows"),
                ("border = { columns = true }\n", "border"),
            ] {
                let text = format!(
                    "title = \"x\"\n[[panel]]\ntitle = \"p\"\nkind = \"{kind}\"\n{line}\
                     grid = {{ x = 0, y = 0, w = 12, h = 8 }}\n"
                );
                assert_eq!(
                    Dashboard::from_toml(&text).unwrap_err().to_string(),
                    is(&format!(
                        "panel \"p\" states the field {field}. Only a panel of the kind \
                         grid reads that field"
                    )),
                    "{kind} {field}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_part_on_a_panel_that_is_not_a_grid() {
        let text = format!("{}{PARTS}", one_panel_of("table"));
        assert_eq!(
            Dashboard::from_toml(&text).unwrap_err().to_string(),
            is(
                "panel \"p\" states the field part. Only a panel of the kind grid reads \
                that field"
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_grid_with_no_part() {
        assert_eq!(
            error_of("", ""),
            is(
                "panel \"cores\" is a grid and holds no part. A grid needs at least one \
                part, as in [[panel.part]]"
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_grid_with_no_by() {
        let text = grid_text("", PARTS).replace("by = \"core\"\n", "");
        assert_eq!(
            Dashboard::from_toml(&text).unwrap_err().to_string(),
            is(
                "panel \"cores\" is a grid and states no field by. A grid needs the name \
                of the label that makes its cells"
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_grid_with_a_by_that_is_empty() {
        let text = grid_text("", PARTS).replace("by = \"core\"", "by = \" \"");
        assert_eq!(
            Dashboard::from_toml(&text).unwrap_err().to_string(),
            is("panel \"cores\" states a field by with an empty name")
        );
    }

    #[test]
    fn validate_returns_an_error_for_columns_that_are_0() {
        assert_eq!(
            error_of("columns = 0", PARTS),
            is("panel \"cores\" states columns = 0. A grid needs 1 column or more")
        );
        assert!(Dashboard::from_toml(&grid_text("columns = 1", PARTS)).is_ok());
    }

    #[test]
    fn a_limit_reads_a_number_or_a_table_with_min_and_max() {
        for (text, expected) in [
            ("columns = 2", Limit::exact(2)),
            (
                "columns = { min = 1, max = 4 }",
                Limit {
                    min: Some(1),
                    max: Some(4),
                },
            ),
            (
                "columns = { max = 4 }",
                Limit {
                    min: None,
                    max: Some(4),
                },
            ),
            (
                "columns = { min = 2 }",
                Limit {
                    min: Some(2),
                    max: None,
                },
            ),
            ("columns = {}", Limit::default()),
        ] {
            let dashboard = Dashboard::from_toml(&grid_text(text, PARTS)).unwrap();
            assert_eq!(dashboard.panels[0].columns, Some(expected), "{text}");
            let again = Dashboard::from_toml(&dashboard.to_toml().unwrap()).unwrap();
            assert_eq!(
                again, dashboard,
                "The limit must survive a round trip. {text}"
            );
        }
        let rows = Dashboard::from_toml(&grid_text("rows = { max = 6 }", PARTS)).unwrap();
        assert_eq!(
            rows.panels[0].rows,
            Some(Limit {
                min: None,
                max: Some(6)
            })
        );
        assert_eq!(rows.panels[0].columns, None);
    }

    #[test]
    fn a_limit_that_has_one_exact_count_writes_a_number() {
        let dashboard =
            Dashboard::from_toml(&grid_text("columns = { min = 2, max = 2 }", PARTS)).unwrap();
        let text = dashboard.to_toml().unwrap();
        assert!(text.contains("columns = 2"), "{text}");
    }

    #[test]
    fn a_grid_border_reads_each_key_and_writes_it_back() {
        for (text, expected) in [
            (
                "border = { columns = true }",
                GridBorder {
                    columns: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { rows = true }",
                GridBorder {
                    rows: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { columns = true, join = true }",
                GridBorder {
                    columns: true,
                    join: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { columns = true, rows = true, join = true }",
                GridBorder {
                    columns: true,
                    rows: true,
                    join: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { outer = true }",
                GridBorder {
                    outer: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { cells = true }",
                GridBorder {
                    cells: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { columns = true, rows = true, outer = true }",
                GridBorder {
                    columns: true,
                    rows: true,
                    outer: true,
                    ..GridBorder::default()
                },
            ),
            (
                "border = { cells = true, outer = true }",
                GridBorder {
                    cells: true,
                    outer: true,
                    ..GridBorder::default()
                },
            ),
        ] {
            let dashboard = Dashboard::from_toml(&grid_text(text, PARTS)).unwrap();
            assert_eq!(dashboard.panels[0].border, Some(expected), "{text}");
            let again = Dashboard::from_toml(&dashboard.to_toml().unwrap()).unwrap();
            assert_eq!(
                again, dashboard,
                "The border must survive a round trip. {text}"
            );
        }
    }

    #[test]
    fn a_grid_panel_that_states_no_border_holds_none() {
        let dashboard = Dashboard::from_toml(&grid_text("", PARTS)).unwrap();
        assert_eq!(dashboard.panels[0].border, None);
        assert!(!dashboard.to_toml().unwrap().contains("border"));
    }

    #[test]
    fn a_border_that_states_no_key_holds_every_key_false() {
        let dashboard = Dashboard::from_toml(&grid_text("border = {}", PARTS)).unwrap();
        assert_eq!(dashboard.panels[0].border, Some(GridBorder::default()));
        assert_eq!(
            GridBorder::default(),
            GridBorder {
                columns: false,
                rows: false,
                join: false,
                outer: false,
                cells: false
            }
        );
    }

    #[test]
    fn a_key_of_a_border_that_is_false_does_not_appear_in_the_output() {
        for (text, stated, absent) in [
            (
                "border = { columns = true }",
                &["columns"][..],
                &["rows", "join"][..],
            ),
            ("border = { rows = true }", &["rows"], &["columns", "join"]),
            (
                "border = { columns = true, join = true }",
                &["columns", "join"],
                &["rows"],
            ),
            (
                "border = { rows = true, join = true }",
                &["rows", "join"],
                &["columns"],
            ),
            (
                "border = { outer = true }",
                &["outer"],
                &["columns", "rows", "join", "cells"],
            ),
            (
                "border = { cells = true }",
                &["cells"],
                &["columns", "rows", "join", "outer"],
            ),
        ] {
            let dashboard = Dashboard::from_toml(&grid_text(text, PARTS)).unwrap();
            let written = dashboard.to_toml().unwrap();
            for key in stated {
                assert!(written.contains(&format!("{key} = true")), "{written}");
            }
            for key in absent {
                assert!(
                    !written.contains(&format!("{key} = ")),
                    "The text holds {key}. {written}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_box_round_each_cell_and_a_line() {
        for (text, key) in [
            ("border = { cells = true, columns = true }", "columns"),
            ("border = { cells = true, rows = true }", "rows"),
            (
                "border = { cells = true, columns = true, rows = true }",
                "columns",
            ),
            (
                "border = { cells = true, rows = true, join = true }",
                "rows",
            ),
        ] {
            assert_eq!(
                error_of(text, PARTS),
                is(&format!(
                    "panel \"cores\" states the keys cells and {key} in the field border. \
                     A box round each cell already separates the cells"
                )),
                "{text}"
            );
        }
        for text in [
            "border = { cells = true }",
            "border = { cells = true, outer = true }",
        ] {
            assert!(
                Dashboard::from_toml(&grid_text(text, PARTS)).is_ok(),
                "{text}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_join_and_a_frame() {
        for text in [
            "border = { join = true, outer = true, columns = true }",
            "border = { join = true, outer = true, rows = true }",
        ] {
            assert_eq!(
                error_of(text, PARTS),
                is(
                    "panel \"cores\" states the keys join and outer in the field border. \
                     The lines join the frame, and they do not reach the border of the panel"
                ),
                "{text}"
            );
        }
        for text in [
            "border = { outer = true, columns = true }",
            "border = { outer = true, columns = true, rows = true }",
        ] {
            assert!(
                Dashboard::from_toml(&grid_text(text, PARTS)).is_ok(),
                "{text}"
            );
        }
    }

    #[test]
    fn the_reader_rejects_a_key_of_a_border_that_no_rule_knows() {
        let err = error_of("border = { corner = true }", PARTS);
        assert!(err.contains("corner"), "{err}");
    }

    #[test]
    fn the_reader_rejects_a_key_of_a_border_that_is_not_true_or_false() {
        let err = error_of("border = { columns = 1 }", PARTS);
        assert!(err.contains("columns"), "{err}");
    }

    #[test]
    fn validate_returns_an_error_for_a_join_that_states_no_line() {
        for text in [
            "border = { join = true }",
            "border = { join = true, rows = false }",
        ] {
            assert_eq!(
                error_of(text, PARTS),
                is(
                    "panel \"cores\" states the key join in the field border, and it states \
                     no line. The key join needs the key columns or the key rows"
                ),
                "{text}"
            );
        }
        for text in [
            "border = { join = true, columns = true }",
            "border = { join = true, rows = true }",
            "border = { columns = true, rows = true }",
        ] {
            assert!(
                Dashboard::from_toml(&grid_text(text, PARTS)).is_ok(),
                "{text}"
            );
        }
    }

    #[test]
    fn the_reader_rejects_a_key_of_a_limit_that_no_rule_knows() {
        let err = error_of("rows = { least = 2 }", PARTS);
        assert!(err.contains("least"), "{err}");
    }

    #[test]
    fn the_reader_rejects_a_limit_that_is_not_a_count() {
        for text in [
            "columns = -1",
            "columns = \"two\"",
            "columns = 70000",
            "columns = 1.5",
        ] {
            assert!(
                Dashboard::from_toml(&grid_text(text, PARTS)).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_limit_of_0() {
        assert_eq!(
            error_of("rows = 0", PARTS),
            is("panel \"cores\" states rows = 0. A grid needs 1 row or more")
        );
        assert_eq!(
            error_of("columns = { min = 0 }", PARTS),
            is("panel \"cores\" states columns.min = 0. A grid needs 1 column or more")
        );
        assert_eq!(
            error_of("rows = { min = 1, max = 0 }", PARTS),
            is("panel \"cores\" states rows.max = 0. A grid needs 1 row or more")
        );
        assert!(Dashboard::from_toml(&grid_text("rows = { min = 1 }", PARTS)).is_ok());
    }

    #[test]
    fn validate_returns_an_error_for_a_min_that_is_above_the_max() {
        assert_eq!(
            error_of("columns = { min = 5, max = 3 }", PARTS),
            is(
                "panel \"cores\" states columns.min = 5 and columns.max = 3. The min \
                 must not be above the max"
            )
        );
        assert_eq!(
            error_of("rows = { min = 2, max = 1 }", PARTS),
            is(
                "panel \"cores\" states rows.min = 2 and rows.max = 1. The min must \
                 not be above the max"
            )
        );
        assert!(Dashboard::from_toml(&grid_text("rows = { min = 3, max = 3 }", PARTS)).is_ok());
    }

    #[test]
    fn a_part_of_each_kind_reads_a_width_or_a_flex() {
        let parts = "[[panel.part]]\nkind = \"label\"\ntext = \"a\"\nwidth = 3\n\
                     [[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nflex = 2\n\
                     [[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nwidth = 8\n\
                     [[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nflex = 1\n";
        let dashboard = Dashboard::from_toml(&grid_text("", parts)).unwrap();
        let panel = &dashboard.panels[0];
        let seen: Vec<(Option<u16>, Option<u16>)> =
            panel.parts.iter().map(|p| (p.width, p.flex)).collect();
        assert_eq!(
            seen,
            vec![
                (Some(3), None),
                (None, Some(2)),
                (Some(8), None),
                (None, Some(1))
            ]
        );
        let again = Dashboard::from_toml(&dashboard.to_toml().unwrap()).unwrap();
        assert_eq!(again, dashboard);
    }

    #[test]
    fn validate_returns_an_error_for_a_part_that_states_width_and_flex() {
        for kind in [
            "label\"\ntext = \"a",
            "chart\"\ntarget = \"load",
            "value\"\ntarget = \"load",
        ] {
            let parts = format!("[[panel.part]]\nkind = \"{kind}\"\nwidth = 4\nflex = 1\n");
            assert_eq!(
                error_of("", &parts),
                is(
                    "part 1 of panel \"cores\" states both width and flex. A part states one of the two"
                ),
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_flex_of_0() {
        let parts = "[[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nflex = 0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" states the flex 0. A flex must be 1 or more")
        );
        let parts = "[[panel.part]]\nkind = \"label\"\ntext = \"a\"\nwidth = 0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" states the width 0. A width must be 1 or more")
        );
    }

    #[test]
    fn a_part_reads_a_min_width_and_writes_it_back() {
        let parts = "[[panel.part]]\nkind = \"label\"\ntext = \"a\"\nflex = 1\nmin_width = 3\n\
                     [[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nflex = 3\nmin_width = 4\n\
                     [[panel.part]]\nkind = \"chart\"\ntarget = \"heat\"\nmin_width = 0\n\
                     [[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nflex = 1\nmin_width = 0\n\
                     [[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\n";
        let dashboard = Dashboard::from_toml(&grid_text("", parts)).unwrap();
        let seen: Vec<Option<u16>> = dashboard.panels[0]
            .parts
            .iter()
            .map(|p| p.min_width)
            .collect();
        assert_eq!(seen, vec![Some(3), Some(4), Some(0), Some(0), None]);
        let text = dashboard.to_toml().unwrap();
        assert_eq!(text.matches("min_width").count(), 4, "{text}");
        assert!(text.contains("min_width = 0"), "{text}");
        let again = Dashboard::from_toml(&text).unwrap();
        assert_eq!(again, dashboard);
    }

    #[test]
    fn validate_returns_an_error_for_a_part_that_states_width_and_min_width() {
        for kind in [
            "label\"\ntext = \"a",
            "chart\"\ntarget = \"load",
            "value\"\ntarget = \"load",
        ] {
            let parts = format!("[[panel.part]]\nkind = \"{kind}\"\nwidth = 4\nmin_width = 0\n");
            assert_eq!(
                error_of("", &parts),
                is(
                    "part 1 of panel \"cores\" states both width and min_width. A part with a fixed \
                     width does not shrink"
                ),
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_label_or_a_value_with_a_min_width_and_no_flex() {
        for (kind, lines) in [("label", "text = \"a\""), ("value", "target = \"load\"")] {
            let parts = format!("[[panel.part]]\nkind = \"{kind}\"\n{lines}\nmin_width = 2\n");
            assert_eq!(
                error_of("", &parts),
                is(&format!(
                    "part 1 of panel \"cores\" is a {kind} and states min_width and no flex. A \
                     {kind} that states no flex takes a fixed width, so it does not shrink"
                ))
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_min_width_that_is_not_a_whole_number_of_0_or_more() {
        for bad in ["-1", "2.5", "\"4\"", "70000"] {
            let parts =
                format!("[[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nmin_width = {bad}\n");
            assert!(
                Dashboard::from_toml(&grid_text("", &parts)).is_err(),
                "{bad}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_label_with_no_text() {
        assert_eq!(
            error_of("", "[[panel.part]]\nkind = \"label\"\n"),
            is(
                "part 1 of panel \"cores\" is a label and states no text. A label needs \
                the field text"
            )
        );
        assert_eq!(
            error_of("", "[[panel.part]]\nkind = \"label\"\ntext = \"\"\n"),
            is("part 1 of panel \"cores\" states a text that is empty")
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_chart_or_a_value_with_no_target() {
        for kind in ["chart", "value"] {
            assert_eq!(
                error_of("", &format!("{PARTS}[[panel.part]]\nkind = \"{kind}\"\n")),
                is(&format!(
                    "part 2 of panel \"cores\" is a {kind} and states no target. A {kind} \
                     needs the name of a target of the panel"
                ))
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_target_that_no_target_of_the_panel_names() {
        let part = "[[panel.part]]\nkind = \"chart\"\ntarget = \"cold\"\n";
        assert_eq!(
            error_of("", part),
            is(
                "part 1 of panel \"cores\" names the target \"cold\", and no target of \
                the panel has that name. The names of the targets are load, heat."
            )
        );
        let text = grid_text("", part)
            .replace("name = \"load\"\n", "")
            .replace("name = \"heat\"\n", "");
        assert_eq!(
            Dashboard::from_toml(&text).unwrap_err().to_string(),
            is(
                "part 1 of panel \"cores\" names the target \"cold\", and no target of \
                the panel has that name. No target of the panel states a name."
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_field_that_the_kind_of_the_part_does_not_read() {
        let label = "kind = \"label\"\ntext = \"a\"\n";
        let chart = "kind = \"chart\"\ntarget = \"load\"\n";
        let value = "kind = \"value\"\ntarget = \"load\"\n";
        for (kind, base, lines) in [
            (
                "label",
                label,
                vec![
                    "target = \"load\"",
                    "min = 0.0",
                    "max = 1.0",
                    "unit = \"percent\"",
                    "decimals = 1",
                    "scale = \"si\"",
                    "short = true",
                    "bits = true",
                    "gradient = true",
                    "[[panel.part.threshold]]\nvalue = 1.0\ncolor = \"warning\"",
                ],
            ),
            (
                "chart",
                chart,
                vec![
                    "text = \"a\"",
                    "unit = \"percent\"",
                    "decimals = 1",
                    "scale = \"si\"",
                    "short = true",
                    "bits = true",
                ],
            ),
            ("value", value, vec!["text = \"a\""]),
        ] {
            for line in lines {
                let field = line
                    .trim_start_matches("[[panel.part.")
                    .split([' ', '=', ']'])
                    .next()
                    .unwrap();
                let parts = format!("[[panel.part]]\n{base}{line}\n");
                assert_eq!(
                    error_of("", &parts),
                    is(&format!(
                        "part 1 of panel \"cores\" is a {kind} and states the field \
                         {field}. A {kind} does not read that field"
                    )),
                    "{kind} {line}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_field_of_a_part_on_the_grid_panel_itself() {
        for (line, field) in [
            ("unit = \"percent\"", "unit"),
            ("decimals = 1", "decimals"),
            ("scale = \"si\"", "scale"),
            ("short = true", "short"),
            ("bits = true", "bits"),
            ("min = 0.0", "min"),
            ("max = 1.0", "max"),
            ("reduce = \"max\"", "reduce"),
        ] {
            assert_eq!(
                error_of(line, PARTS),
                is(&format!(
                    "panel \"cores\" is a grid and states the field {field}. A grid reads \
                     that field in a part, and not on the panel"
                )),
                "{line}"
            );
        }
        let text = grid_text("", PARTS).replace(
            "[[panel.target]]\nname = \"load\"",
            "[[panel.threshold]]\nvalue = 1.0\ncolor = \"warning\"\n[[panel.target]]\nname = \"load\"",
        );
        assert_eq!(
            Dashboard::from_toml(&text).unwrap_err().to_string(),
            is(
                "panel \"cores\" is a grid and states the field threshold. A grid reads \
                that field in a part, and not on the panel"
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_on_the_grid_panel() {
        for line in [
            "gradient = true",
            "gradient = { colors = [\"green\", \"red\"] }",
        ] {
            assert_eq!(
                error_of(line, PARTS),
                is(
                    "panel \"cores\" is a grid and states the field gradient. A part of a \
                    grid states the gradient"
                ),
                "{line}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_chart_whose_min_is_not_smaller_than_its_max() {
        let parts = "[[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\nmin = 5.0\nmax = 5.0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" has min 5 and max 5; min must be smaller than max")
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_value_of_the_width_0() {
        let parts = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nwidth = 0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" states the width 0. A width must be 1 or more")
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_value_with_a_unit_that_no_rule_knows() {
        let parts = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nunit = \"furlongs\"\n";
        let err = error_of("", parts);
        assert!(
            err.starts_with(&is(
                "part 1 of panel \"cores\" states the unit \"furlongs\""
            )),
            "{err}"
        );
        for unit in UNITS {
            assert!(err.contains(unit), "The message must list {unit}. {err}");
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_scale_on_a_value_that_is_not_a_count_of_bytes() {
        for unit in ["percent", "seconds", "celsius", "duration"] {
            for (field, noun) in [
                ("scale = \"si\"", "scale"),
                ("short = true", "short form"),
                ("bits = true", "form in bits"),
            ] {
                let parts = format!(
                    "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nunit = \"{unit}\"\n{field}\n"
                );
                let name = field.split(' ').next().unwrap();
                assert_eq!(
                    error_of("", &parts),
                    is(&format!(
                        "part 1 of panel \"cores\" states the field {name}, and its unit \
                         is {unit}. Only a count of bytes has a {noun}"
                    ))
                );
            }
        }
        let bytes = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nunit = \"bytes/s\"\nbits = true\n";
        assert!(Dashboard::from_toml(&grid_text("", bytes)).is_ok());
    }

    #[test]
    fn validate_returns_an_error_for_an_input_unit_under_a_value_of_a_share_or_a_time() {
        for unit in ["celsius", "duration"] {
            let text = grid_text(
                "",
                &format!(
                    "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nunit = \"{unit}\"\n"
                ),
            )
            .replace(
                "expr = \"cpu.cores\"",
                "expr = \"cpu.cores\"\ninput = \"MiB\"",
            );
            assert_eq!(
                Dashboard::from_toml(&text).unwrap_err().to_string(),
                is(&format!(
                    "part 1 of panel \"cores\" states the unit {unit}, and its target \"load\" \
                    states the input unit \"MiB\". An input unit gives a count of bytes"
                ))
            );
        }
    }

    /// The units that are not a count of bytes follow the list of the known
    /// units. They hold no unit that no rule knows.
    #[test]
    fn each_known_unit_except_a_count_of_bytes_is_not_bytes() {
        for unit in UNITS {
            assert_eq!(
                is_not_bytes(unit),
                !matches!(unit, "bytes" | "bytes/s"),
                "The unit {unit}."
            );
        }
        assert!(!is_not_bytes("furlongs"), "A unit that no rule knows.");
    }

    #[test]
    fn validate_reports_the_number_of_the_part_that_holds_the_fault() {
        let parts = format!("{PARTS}{PARTS}[[panel.part]]\nkind = \"chart\"\n");
        assert!(error_of("", &parts).contains("part 3 of panel"));
    }

    /// Returns the message of the error for one grid panel with a chart part
    /// that holds the lines `lines`.
    fn error_of_chart(lines: &str) -> String {
        error_of(
            "",
            &format!("[[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\n{lines}\n"),
        )
    }

    #[test]
    fn a_chart_part_and_a_value_part_read_the_gradient_in_the_three_forms() {
        let default = Some(Gradient::default());
        for kind in ["chart", "value"] {
            for (lines, want) in [
                ("gradient = true", default.clone()),
                ("gradient = false", None),
                ("", None),
            ] {
                let parts =
                    format!("[[panel.part]]\nkind = \"{kind}\"\ntarget = \"load\"\n{lines}\n");
                let dashboard = Dashboard::from_toml(&grid_text("", &parts)).unwrap();
                assert_eq!(
                    dashboard.panels[0].parts[0].gradient, want,
                    "{kind} {lines}"
                );
            }
            let table = format!(
                "[[panel.part]]\nkind = \"{kind}\"\ntarget = \"load\"\n\
                 [panel.part.gradient]\ncolors = [\"cyan\", \"white\"]\nblend = true\n"
            );
            let dashboard = Dashboard::from_toml(&grid_text("", &table)).unwrap();
            let gradient = dashboard.panels[0].parts[0].gradient.clone().unwrap();
            assert_eq!(
                gradient.colors,
                vec!["cyan".to_string(), "white".to_string()],
                "{kind}"
            );
            assert!(gradient.blend, "{kind}");
        }
    }

    #[test]
    fn a_value_part_reads_min_and_max() {
        let parts = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nmin = 0.0\nmax = 100.0\n";
        let dashboard = Dashboard::from_toml(&grid_text("", parts)).unwrap();
        let part = &dashboard.panels[0].parts[0];
        assert_eq!((part.min, part.max), (Some(0.0), Some(100.0)));
    }

    #[test]
    fn validate_returns_an_error_for_a_value_part_that_has_a_min_that_is_not_below_its_max() {
        let parts = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nmin = 5.0\nmax = 5.0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" has min 5 and max 5; min must be smaller than max")
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_part() {
        let threshold = "[[panel.part.threshold]]\nvalue = 1.0\ncolor = \"warning\"\n";
        for kind in ["chart", "value"] {
            let parts = format!(
                "[[panel.part]]\nkind = \"{kind}\"\ntarget = \"load\"\ngradient = true\n{threshold}"
            );
            assert_eq!(
                error_of("", &parts),
                is(
                    "part 1 of panel \"cores\" states a gradient and a threshold. One of \
                    the two decides the colour of a number"
                ),
                "{kind}"
            );
        }
    }

    #[test]
    fn a_part_that_states_the_gradient_false_can_state_a_threshold() {
        let parts = "[[panel.part]]\nkind = \"chart\"\ntarget = \"load\"\ngradient = false\n\
                     [[panel.part.threshold]]\nvalue = 1.0\ncolor = \"warning\"\n";
        assert!(Dashboard::from_toml(&grid_text("", parts)).is_ok());
    }

    #[test]
    fn validate_returns_an_error_for_a_gradient_of_a_part_that_the_check_rejects() {
        assert_eq!(
            error_of_chart("[panel.part.gradient]\ncolors = [\"red\"]"),
            is(
                "part 1 of panel \"cores\" states a gradient with fewer than 2 colours. A \
                gradient needs 2 colours or more"
            )
        );
    }

    #[test]
    fn the_writer_leaves_out_a_gradient_that_a_part_does_not_state() {
        let dashboard = Dashboard::from_toml(&grid_text("", PARTS)).unwrap();
        let written = toml::to_string(&dashboard).unwrap();
        assert!(!written.contains("gradient"), "{written}");
    }

    #[test]
    fn a_bar_part_reads_each_of_its_fields_and_writes_them_back() {
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nmin = 0.0\nmax = 100.0\n\
                     bar = \"third\"\ngradient = true\nflex = 2\nmin_width = 0\n\
                     [[panel.part]]\nkind = \"bar\"\ntarget = \"heat\"\nwidth = 9\n\
                     [[panel.part.threshold]]\nvalue = 60.0\ncolor = \"warning\"\n";
        let dashboard = Dashboard::from_toml(&grid_text("", parts)).unwrap();
        let bars = &dashboard.panels[0].parts;
        assert_eq!(bars[0].kind, PartKind::Bar);
        assert_eq!(bars[0].target.as_deref(), Some("load"));
        assert_eq!((bars[0].min, bars[0].max), (Some(0.0), Some(100.0)));
        assert_eq!(bars[0].bar, Some(BarHeight::Third));
        assert_eq!(bars[0].gradient, Some(Gradient::default()));
        assert_eq!((bars[0].flex, bars[0].min_width), (Some(2), Some(0)));
        assert_eq!(bars[1].width, Some(9));
        assert_eq!(bars[1].bar, None);
        assert_eq!(bars[1].thresholds.len(), 1);
        let text = dashboard.to_toml().unwrap();
        assert!(text.contains("kind = \"bar\""), "{text}");
        assert_eq!(text.matches("bar = ").count(), 1, "{text}");
        assert_eq!(Dashboard::from_toml(&text).unwrap(), dashboard);
    }

    #[test]
    fn a_bar_part_reads_each_form_of_a_bar() {
        for (text, want) in [
            ("full", BarHeight::Full),
            ("half", BarHeight::Half),
            ("third", BarHeight::Third),
            ("line", BarHeight::Line),
        ] {
            let parts =
                format!("[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nbar = \"{text}\"\n");
            let dashboard = Dashboard::from_toml(&grid_text("", &parts)).unwrap();
            assert_eq!(dashboard.panels[0].parts[0].bar, Some(want), "{text}");
        }
    }

    #[test]
    fn a_bar_part_can_state_a_min_width_with_no_flex() {
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nmin_width = 2\n";
        assert!(Dashboard::from_toml(&grid_text("", parts)).is_ok());
    }

    #[test]
    fn validate_returns_an_error_for_a_bar_part_with_no_target() {
        assert_eq!(
            error_of("", "[[panel.part]]\nkind = \"bar\"\n"),
            is(
                "part 1 of panel \"cores\" is a bar and states no target. A bar needs the name \
                of a target of the panel"
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_bar_part_with_an_unknown_target() {
        assert_eq!(
            error_of("", "[[panel.part]]\nkind = \"bar\"\ntarget = \"cold\"\n"),
            is(
                "part 1 of panel \"cores\" names the target \"cold\", and no target of the panel \
                has that name. The names of the targets are load, heat."
            )
        );
    }

    #[test]
    fn validate_returns_an_error_for_a_field_that_a_bar_part_does_not_read() {
        for (field, line) in [
            ("text", "text = \"a\""),
            ("unit", "unit = \"percent\""),
            ("decimals", "decimals = 1"),
            ("scale", "scale = \"si\""),
            ("short", "short = true"),
            ("bits", "bits = true"),
        ] {
            let parts = format!("[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\n{line}\n");
            assert_eq!(
                error_of("", &parts),
                is(&format!(
                    "part 1 of panel \"cores\" is a bar and states the field {field}. A bar does \
                     not read that field"
                )),
                "{field}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_the_field_bar_on_a_part_that_is_not_a_bar() {
        for (kind, lines) in [
            ("label", "text = \"a\""),
            ("chart", "target = \"load\""),
            ("value", "target = \"load\""),
        ] {
            let parts = format!("[[panel.part]]\nkind = \"{kind}\"\n{lines}\nbar = \"half\"\n");
            assert_eq!(
                error_of("", &parts),
                is(&format!(
                    "part 1 of panel \"cores\" is a {kind} and states the field bar. A {kind} \
                     does not read that field"
                )),
                "{kind}"
            );
        }
    }

    #[test]
    fn validate_returns_an_error_for_a_bar_part_with_an_unknown_form() {
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nbar = \"thick\"\n";
        assert!(Dashboard::from_toml(&grid_text("", parts)).is_err());
    }

    #[test]
    fn validate_returns_an_error_for_a_bar_part_with_a_wrong_range_a_gradient_and_a_threshold() {
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nmin = 5.0\nmax = 5.0\n";
        assert_eq!(
            error_of("", parts),
            is("part 1 of panel \"cores\" has min 5 and max 5; min must be smaller than max")
        );
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\ngradient = true\n\
                     [[panel.part.threshold]]\nvalue = 1.0\ncolor = \"warning\"\n";
        assert_eq!(
            error_of("", parts),
            is(
                "part 1 of panel \"cores\" states a gradient and a threshold. One of the two \
                decides the colour of a number"
            )
        );
        let parts = "[[panel.part]]\nkind = \"bar\"\ntarget = \"load\"\nwidth = 4\nflex = 1\n";
        assert_eq!(
            error_of("", parts),
            is(
                "part 1 of panel \"cores\" states both width and flex. A part states one of the two"
            )
        );
    }

    #[test]
    fn a_value_part_reads_the_field_unit_color() {
        let parts = "[[panel.part]]\nkind = \"value\"\ntarget = \"load\"\nunit_color = true\n";
        let dash = Dashboard::from_toml(&grid_text("", parts)).unwrap();
        assert!(dash.panels[0].parts[0].unit_color);
        let written = dash.to_toml().unwrap();
        assert!(written.contains("unit_color = true"), "{written}");
        assert_eq!(Dashboard::from_toml(&written).unwrap(), dash);
    }

    #[test]
    fn a_part_that_states_no_unit_color_and_a_part_that_states_false_both_give_false() {
        for base in [
            "kind = \"label\"\ntext = \"a\"\n",
            "kind = \"chart\"\ntarget = \"load\"\n",
            "kind = \"value\"\ntarget = \"load\"\n",
        ] {
            for line in ["unit_color = false", ""] {
                let parts = format!("[[panel.part]]\n{base}{line}\n");
                let dash = Dashboard::from_toml(&grid_text("", &parts)).unwrap();
                assert!(!dash.panels[0].parts[0].unit_color, "{base} {line:?}");
                let written = dash.to_toml().unwrap();
                assert!(
                    !written.contains("unit_color"),
                    "The writer leaves out a value false. {written}"
                );
            }
        }
    }

    #[test]
    fn validate_returns_an_error_for_unit_color_on_a_part_that_is_not_a_value() {
        let label = "kind = \"label\"\ntext = \"a\"\n";
        let chart = "kind = \"chart\"\ntarget = \"load\"\n";
        let bar = "kind = \"bar\"\ntarget = \"load\"\n";
        for (kind, base) in [("label", label), ("chart", chart), ("bar", bar)] {
            let parts = format!("[[panel.part]]\n{base}unit_color = true\n");
            assert_eq!(
                error_of("", &parts),
                is(&format!(
                    "part 1 of panel \"cores\" is a {kind} and states the field \
                     unit_color. A {kind} does not read that field"
                )),
                "{kind}"
            );
        }
    }
}

#[cfg(test)]
#[path = "percentile_tests.rs"]
mod percentile_tests;

#[cfg(test)]
#[path = "chart_legend_tests.rs"]
mod chart_legend_tests;

#[cfg(test)]
#[path = "label_width_tests.rs"]
mod label_width_tests;

#[cfg(test)]
#[path = "legend_names_tests.rs"]
mod legend_names_tests;

#[cfg(test)]
#[path = "group_by_tests.rs"]
mod group_by_tests;

#[cfg(test)]
#[path = "range_steps_tests.rs"]
mod range_steps_tests;

#[cfg(test)]
#[path = "range_row_tests.rs"]
mod range_row_tests;

#[cfg(test)]
#[path = "threshold_kinds_tests.rs"]
mod threshold_kinds_tests;

#[cfg(test)]
#[path = "ignored_fields_tests.rs"]
mod ignored_fields_tests;

#[cfg(test)]
#[path = "column_ranges_tests.rs"]
mod column_ranges_tests;
