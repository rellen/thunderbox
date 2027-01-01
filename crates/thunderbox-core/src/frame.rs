//! The data frame. A data source returns data in this form.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Error, Reduce, Result, Scale, Timestamp};

/// A set of columns that a data source returns.
///
/// Each data source keeps its own query language. The sources agree only on the
/// form of the result. A panel states the shape of the data that it needs. See
/// [`Frame::time_series`]. A panel never states the data source.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    /// The name of the result set. A table panel that shows several frames
    /// writes this name in front of each column name. No legend shows it.
    pub name: Option<String>,
    /// The name of the target that this frame answers.
    ///
    /// The runtime of `thunderbox-dashboard` writes this field on each frame
    /// of a target that states a name. A data source never sets this field,
    /// and it leaves the field `None`. A panel can use the field to find the
    /// frames of one target. The field is not the same as `name`, which a data
    /// source sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// The columns, in the order that the data source supplied them.
    pub fields: Vec<Field>,
}

impl Frame {
    /// Returns a frame that has no name.
    pub fn new(fields: Vec<Field>) -> Self {
        Self {
            name: None,
            target: None,
            fields,
        }
    }

    /// Returns a frame that has a name.
    pub fn named(name: impl Into<String>, fields: Vec<Field>) -> Self {
        Self {
            name: Some(name.into()),
            target: None,
            fields,
        }
    }

    /// Returns the number of rows. The longest column supplies this number.
    pub fn len(&self) -> usize {
        self.fields.iter().map(Field::len).max().unwrap_or(0)
    }

    /// Returns `true` if the frame holds no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the first column that holds time values.
    pub fn time_field(&self) -> Option<&Field> {
        self.fields
            .iter()
            .find(|f| matches!(f.values, Values::Time(_)))
    }

    /// Returns every column that holds numbers, in the original order.
    pub fn numeric_fields(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|f| f.is_numeric())
    }

    /// Returns the columns that a time series panel needs.
    ///
    /// The frame must hold one column of time values and one or more columns of
    /// numbers. Every number column must hold the same number of rows as the
    /// time column. The method does not check the length of a column of text,
    /// or the length of a column of true and false values. The fifth duty of a
    /// data source covers those columns too, and the runtime of
    /// `thunderbox-dashboard` checks every column before a panel reads the frame.
    /// The method returns the time values together with the number columns. A
    /// caller therefore does not read the frame a second time.
    ///
    /// # Errors
    ///
    /// This method returns an error in each of these conditions:
    ///
    /// - the frame holds no time column;
    /// - the frame holds no number column;
    /// - a number column and the time column hold a different number of rows.
    pub fn time_series(&self) -> Result<(&[Timestamp], Vec<&Field>)> {
        let time = self
            .time_field()
            .ok_or_else(|| Error::FrameShape("no time field".into()))?;
        let Values::Time(stamps) = &time.values else {
            unreachable!("The time_field method returns Values::Time only.")
        };

        let numeric: Vec<&Field> = self.numeric_fields().collect();
        if numeric.is_empty() {
            return Err(Error::FrameShape("no numeric fields".into()));
        }
        if let Some(bad) = numeric.iter().find(|f| f.len() != stamps.len()) {
            return Err(Error::FrameShape(format!(
                "field {:?} has {} values but the time field has {}",
                bad.name,
                bad.len(),
                stamps.len()
            )));
        }
        Ok((stamps, numeric))
    }
}

/// One column of a [`Frame`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// The name of the column.
    pub name: String,
    /// The dimensions that the data source supplied. A Prometheus label is an
    /// example. A legend uses these values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// The hints that control how a panel shows this column.
    #[serde(default)]
    pub config: FieldConfig,
    /// The values in the column.
    pub values: Values,
    /// The one number of the column that the data source calculated from each
    /// of its samples, and the step that gave the number.
    ///
    /// A column can hold fewer values than the data source holds samples. A
    /// step such as [`Reduce::Min`] or [`Reduce::Count`] is then not correct
    /// for the values of the column. A data source therefore writes this field
    /// when [`crate::QueryRequest::reduce`] asks for a step. The value `None`
    /// states no number. [`Field::reduce`] reads this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced: Option<(Reduce, f64)>,
}

impl Field {
    /// Returns a column of time values.
    pub fn time(name: impl Into<String>, values: Vec<Timestamp>) -> Self {
        Self {
            name: name.into(),
            values: Values::Time(values),
            ..Default::default()
        }
    }

    /// Returns a column of numbers. A `None` value is a hole in the data.
    pub fn f64(name: impl Into<String>, values: Vec<Option<f64>>) -> Self {
        Self {
            name: name.into(),
            values: Values::F64(values),
            ..Default::default()
        }
    }

    /// Attaches presentation hints to the column and returns the column.
    pub fn with_config(mut self, config: FieldConfig) -> Self {
        self.config = config;
        self
    }

    /// Adds one label to the column and returns the column.
    pub fn with_label(mut self, k: impl Into<String>, v: impl Into<String>) -> Self {
        self.labels.insert(k.into(), v.into());
        self
    }

    /// Returns the number of values in the column.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if the column holds no values.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` if the column is a series.
    ///
    /// A series is a column of numbers that is not an identifier. An
    /// identifier names a thing, so the method returns `false` for a column
    /// whose configuration sets [`FieldConfig::identifier`]. To read the type
    /// of the values, match on [`Field::values`]. [`Frame::numeric_fields`]
    /// and [`crate::legend::apply`] both call this method, so one method
    /// decides what a series is.
    pub fn is_numeric(&self) -> bool {
        matches!(self.values, Values::F64(_)) && !self.config.identifier
    }

    /// Returns the name that a legend shows.
    ///
    /// The method uses the first of these that is available:
    ///
    /// - the display name in the column configuration;
    /// - the column name and the labels, in the Prometheus form;
    /// - the column name alone.
    ///
    /// [`crate::legend::apply`] writes the display name from the pattern of a
    /// target. That step runs before a panel calls this method.
    pub fn display_name(&self) -> String {
        if let Some(n) = &self.config.display_name {
            return n.clone();
        }
        if self.labels.is_empty() {
            return self.name.clone();
        }
        let inner = self
            .labels
            .iter()
            .map(|(k, v)| format!("{k}={v:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}{{{}}}", self.name, inner)
    }

    /// Returns the one number of the column for a step.
    ///
    /// The method returns the number of [`Field::reduced`] when the data source
    /// calculated it with the same step. It applies the step to the values of
    /// the column in each other case, as [`Reduce::apply`] does. It returns
    /// `None` for a column that holds no numbers. ADR 0223 in
    /// `docs/contributor/adr` records the rule.
    pub fn reduce(&self, step: Reduce) -> Option<f64> {
        let values = self.values.as_f64()?;
        match self.reduced {
            Some((stated, number)) if stated == step => Some(number),
            _ => step.apply(values),
        }
    }

    /// Returns the smallest and the largest number in the column.
    ///
    /// The method ignores a hole in the data. It also ignores a value that is
    /// not finite. The method returns `None` if the column holds no numbers, or
    /// if the column holds a different type.
    pub fn numeric_bounds(&self) -> Option<(f64, f64)> {
        let Values::F64(vs) = &self.values else {
            return None;
        };
        let mut bounds: Option<(f64, f64)> = None;
        for v in vs.iter().flatten() {
            if !v.is_finite() {
                continue;
            }
            bounds = Some(match bounds {
                None => (*v, *v),
                Some((lo, hi)) => (lo.min(*v), hi.max(*v)),
            });
        }
        bounds
    }
}

/// The hints that a data source can attach to a column.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldConfig {
    /// The name that a legend shows in place of the column name.
    pub display_name: Option<String>,
    /// The shorter forms of the name of the column, from the longest to the
    /// shortest.
    ///
    /// Two places take a shorter form when the name does not fit: the legend
    /// in the top border of a time series panel, and the header of a chart of
    /// a strip panel. [`crate::legend::apply_names`] writes this list from
    /// the field `legend` of a target. An empty list holds no shorter form.
    /// ADR 0165 in `docs/contributor/adr` states the rules.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub short_names: Vec<String>,
    /// The name of the unit. The values `percent`, `bytes`, and `bytes/s` are
    /// examples.
    pub unit: Option<String>,
    /// The number of decimal places that a panel shows.
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes. A panel that states a scale
    /// wins over this field. A column that states no scale takes
    /// [`Scale::Iec`]. Only a count of bytes has a scale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<Scale>,
    /// States whether a count of bytes takes the short form, which leaves out
    /// the letter `B`. A panel that states this field wins over this field. A
    /// column that states no value takes the long form. Only a count of bytes
    /// has a short form.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<bool>,
    /// States whether a panel shows a count of bytes in bits. A panel that
    /// states this field wins over this field. A column that states no value
    /// stays in bytes. Only a count of bytes has a form in bits. The column
    /// holds bytes in both cases, and the panel multiplies each number by 8
    /// when it writes the number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits: Option<bool>,
    /// States whether a diverging chart draws this column below its zero
    /// line.
    ///
    /// A diverging chart holds a zero line inside its plot. A column that
    /// states `true` here grows down from that line, and each other column
    /// grows up from it. The numbers of the column do not change. The runtime
    /// of a dashboard writes this value from the field `below` of a target. A
    /// program that gives frames to a time series panel directly can state
    /// it too. Every other kind of panel ignores this field. ADR 0111 in
    /// `docs/contributor/adr` states the rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<bool>,
    /// The smallest value that an axis shows.
    pub min: Option<f64>,
    /// The largest value that an axis shows.
    pub max: Option<f64>,
    /// The thresholds that change the colour of a value.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub thresholds: Vec<Threshold>,
    /// Whether the column is an identifier.
    ///
    /// An identifier is a column of numbers that names a thing and does not
    /// measure it. The number of a process is an example. These rules apply to
    /// an identifier:
    ///
    /// - The column is not a series. [`Field::is_numeric`] returns `false`
    ///   for it, so a legend pattern, a reduction, and a chart skip it.
    /// - A panel writes every digit of each number. It writes no letter of the
    ///   scale, such as `K`, and it writes no unit.
    /// - The `unit`, the `decimals`, the `scale`, the `short` field, the
    ///   `bits` field, and the thresholds of a panel never apply to it. The `decimals` of this
    ///   configuration applies when the data source states it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub identifier: bool,
    /// The number of cells that the column takes in a table panel or a top
    /// panel.
    ///
    /// A column that states a width is a fixed column. The panel gives it
    /// exactly that width. The other columns share the rest of the panel in
    /// equal shares, unless a column states a weight with `flex`. The `widths`
    /// field of the panel replaces this width. Every other kind of panel
    /// ignores this field.
    pub width: Option<u16>,
    /// The weight of the column when it shares the free room of a table panel
    /// or a top panel.
    ///
    /// The free room is the room that the fixed columns and the gaps leave. A
    /// column that states no weight has the weight 1. A column of the weight 3
    /// therefore takes three times the share of a column of the weight 1. A
    /// weight of 0 counts as the weight 1, because a column of no share would
    /// show nothing. A fixed column ignores its weight. Every other kind of
    /// panel ignores this field.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex: Option<u32>,
    /// Whether a table panel or a top panel puts a column of text at the right
    /// of its cells.
    ///
    /// A column of numbers always stands at the right, and this field changes
    /// nothing for it. A column of text stands at the left, unless it states
    /// this field. The header stands at the same side as the values. The field
    /// `left` of the panel still keeps a column at the left. Every other kind
    /// of panel ignores this field. ADR 0181 in `docs/contributor/adr` records
    /// the decision.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub align_right: bool,
    /// The header of the column whose values lift the rows when a top panel
    /// puts its rows in order by this column.
    ///
    /// The column `lazy` of the list of the processes holds the share of the
    /// processor over the life of each process. It names the column `cpu`
    /// here. A top panel in the order of `lazy` then moves a busy row up to
    /// the top, by the rule of [`crate::Lift`].
    /// A header that no column of the panel shows has no effect. The table
    /// panel and every other kind of panel ignore this field. ADR 0195 in
    /// `docs/contributor/adr` records the decision.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lift_by: Option<String>,
}

impl FieldConfig {
    /// Returns the threshold that applies to `value`.
    ///
    /// The method selects the threshold that has the largest bound that
    /// `value` reaches.
    pub fn threshold_at(&self, value: f64) -> Option<&Threshold> {
        Threshold::at(&self.thresholds, value)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// A bound and the colour that a panel uses above that bound.
pub struct Threshold {
    /// The smallest value that this threshold applies to.
    pub value: f64,
    /// The name of the colour. The theme reads this name. The values `warning`
    /// and `critical` are examples.
    pub color: String,
}

impl Threshold {
    /// Returns the threshold in `list` that applies to `value`.
    ///
    /// The function selects the threshold that has the largest bound that
    /// `value` reaches. It returns `None` when `value` reaches no bound.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Threshold;
    /// let list = [Threshold { value: 80.0, color: "critical".into() }];
    /// assert_eq!(Threshold::at(&list, 90.0).unwrap().color, "critical");
    /// assert!(Threshold::at(&list, 10.0).is_none());
    /// ```
    pub fn at(list: &[Self], value: f64) -> Option<&Self> {
        list.iter()
            .filter(|t| value >= t.value)
            .max_by(|a, b| a.value.total_cmp(&b.value))
    }
}

/// A column of values. Each variant holds one type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "values", rename_all = "lowercase")]
pub enum Values {
    /// A column of time values.
    Time(Vec<Timestamp>),
    /// A column of numbers. A `None` value is a hole in the data.
    F64(Vec<Option<f64>>),
    /// A column of text. A `None` value is a hole in the data.
    Str(Vec<Option<String>>),
    /// A column of true and false values. A `None` value is a hole in the data.
    Bool(Vec<Option<bool>>),
}

impl Default for Values {
    fn default() -> Self {
        Self::F64(Vec::new())
    }
}

impl Values {
    /// Returns the number of values in the column.
    pub fn len(&self) -> usize {
        match self {
            Self::Time(v) => v.len(),
            Self::F64(v) => v.len(),
            Self::Str(v) => v.len(),
            Self::Bool(v) => v.len(),
        }
    }

    /// Returns `true` if the column holds no values.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the time values, or `None` if the column holds another type.
    pub fn as_time(&self) -> Option<&[Timestamp]> {
        match self {
            Self::Time(v) => Some(v),
            _ => None,
        }
    }

    /// Returns the numbers, or `None` if the column holds another type.
    pub fn as_f64(&self) -> Option<&[Option<f64>]> {
        match self {
            Self::F64(v) => Some(v),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series() -> Frame {
        Frame::named(
            "cpu",
            vec![
                Field::time("time", vec![0, 1000, 2000]),
                Field::f64("usage", vec![Some(1.0), None, Some(3.0)]),
            ],
        )
    }

    #[test]
    fn a_column_gives_the_number_of_the_data_source_for_the_same_step_alone() {
        let column = Field {
            reduced: Some((Reduce::Min, 1.0)),
            ..Field::f64("cpu", vec![Some(40.0), Some(90.0)])
        };
        assert_eq!(column.reduce(Reduce::Min), Some(1.0));
        assert_eq!(column.reduce(Reduce::Max), Some(90.0));
        assert_eq!(Field::f64("a", vec![]).reduce(Reduce::Count), Some(0.0));
        assert_eq!(Field::time("time", vec![1]).reduce(Reduce::Last), None);
    }

    #[test]
    fn time_series_returns_the_columns_of_a_correct_frame() {
        let f = series();
        let (stamps, numeric) = f.time_series().unwrap();
        assert_eq!(stamps, &[0, 1000, 2000]);
        assert_eq!(numeric.len(), 1);
        assert_eq!(f.len(), 3);
    }

    #[test]
    fn time_series_returns_an_error_without_a_time_column() {
        let f = Frame::new(vec![Field::f64("usage", vec![Some(1.0)])]);
        assert!(f.time_series().is_err());
    }

    #[test]
    fn time_series_returns_an_error_without_a_number_column() {
        let f = Frame::new(vec![Field::time("time", vec![0])]);
        assert!(f.time_series().is_err());
    }

    #[test]
    fn time_series_returns_an_error_for_columns_of_different_length() {
        let f = Frame::new(vec![
            Field::time("time", vec![0, 1000, 2000]),
            Field::f64("usage", vec![Some(1.0)]),
        ]);
        let err = f.time_series().unwrap_err().to_string();
        assert!(err.contains("1 values"), "The message is wrong. {err}");
    }

    #[test]
    fn numeric_bounds_ignores_a_hole_in_the_data() {
        let f = series();
        let usage = &f.fields[1];
        assert_eq!(usage.numeric_bounds(), Some((1.0, 3.0)));
    }

    #[test]
    fn numeric_bounds_returns_none_for_a_column_of_holes() {
        let f = Field::f64("empty", vec![None, None]);
        assert_eq!(f.numeric_bounds(), None);
    }

    #[test]
    fn numeric_bounds_ignores_a_value_that_is_not_finite() {
        let f = Field::f64("x", vec![Some(1.0), Some(f64::NAN), Some(f64::INFINITY)]);
        assert_eq!(f.numeric_bounds(), Some((1.0, 1.0)));
    }

    #[test]
    fn display_name_adds_the_labels_to_the_column_name() {
        let f = Field::f64("up", vec![]).with_label("job", "api");
        assert_eq!(f.display_name(), r#"up{job="api"}"#);
    }

    #[test]
    fn display_name_returns_the_name_from_the_configuration_first() {
        let f = Field::f64("up", vec![])
            .with_label("job", "api")
            .with_config(FieldConfig {
                display_name: Some("API".into()),
                ..Default::default()
            });
        assert_eq!(f.display_name(), "API");
    }

    #[test]
    fn threshold_at_returns_the_threshold_with_the_largest_bound() {
        let cfg = FieldConfig {
            thresholds: vec![
                Threshold {
                    value: 80.0,
                    color: "critical".into(),
                },
                Threshold {
                    value: 50.0,
                    color: "warning".into(),
                },
            ],
            ..Default::default()
        };
        assert!(cfg.threshold_at(10.0).is_none());
        assert_eq!(cfg.threshold_at(60.0).unwrap().color, "warning");
        assert_eq!(cfg.threshold_at(90.0).unwrap().color, "critical");
    }

    #[test]
    fn is_numeric_is_false_for_an_identifier() {
        let ordinary = Field::f64("cpu", vec![Some(1.0)]);
        let identifier = Field::f64("pid", vec![Some(1234.0)]).with_config(FieldConfig {
            identifier: true,
            ..Default::default()
        });
        assert!(ordinary.is_numeric());
        assert!(
            !identifier.is_numeric(),
            "An identifier names a thing, so it is not a series."
        );
        let frame = Frame::new(vec![ordinary, identifier]);
        assert_eq!(frame.numeric_fields().count(), 1);
    }

    #[test]
    fn an_ordinary_configuration_writes_no_identifier_key() {
        let text = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!text.contains("identifier"), "The form changed. {text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert!(!back.identifier);
    }

    #[test]
    fn an_identifier_survives_a_round_trip_through_toml() {
        let config = FieldConfig {
            identifier: true,
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("identifier = true"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn an_ordinary_configuration_writes_no_width_key() {
        let text = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!text.contains("width"), "The form changed. {text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.width, None);
    }

    #[test]
    fn a_width_survives_a_round_trip_through_toml() {
        let config = FieldConfig {
            width: Some(6),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("width = 6"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn an_ordinary_configuration_writes_no_flex_key() {
        let text = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!text.contains("flex"), "The form changed. {text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.flex, None);
    }

    #[test]
    fn a_weight_survives_a_round_trip_through_toml() {
        let config = FieldConfig {
            flex: Some(3),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("flex = 3"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn an_ordinary_configuration_writes_no_bits_key() {
        let text = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!text.contains("bits"), "The form changed. {text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back.bits, None);
    }

    #[test]
    fn a_bits_field_survives_a_round_trip_through_toml() {
        let config = FieldConfig {
            bits: Some(true),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("bits = true"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn the_field_below_survives_a_round_trip_and_an_ordinary_configuration_writes_no_such_key() {
        let config = FieldConfig {
            below: Some(true),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("below = true"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
        let plain = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!plain.contains("below"), "The form changed. {plain}");
    }

    #[test]
    fn an_ordinary_configuration_writes_no_scale_key_and_no_short_key() {
        let text = toml::to_string(&FieldConfig::default()).unwrap();
        assert!(!text.contains("scale"), "The form changed. {text}");
        assert!(!text.contains("short"), "The form changed. {text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!((back.scale, back.short), (None, None));
    }

    #[test]
    fn a_scale_and_a_short_form_survive_a_round_trip_through_toml() {
        let config = FieldConfig {
            scale: Some(Scale::Si),
            short: Some(true),
            ..Default::default()
        };
        let text = toml::to_string(&config).unwrap();
        assert!(text.contains("scale = \"si\""), "{text}");
        assert!(text.contains("short = true"), "{text}");
        let back: FieldConfig = toml::from_str(&text).unwrap();
        assert_eq!(back, config);
    }

    #[test]
    fn a_new_frame_and_a_named_frame_hold_no_target() {
        assert_eq!(Frame::new(Vec::new()).target, None);
        assert_eq!(Frame::named("a", Vec::new()).target, None);
    }

    #[test]
    fn the_target_of_a_frame_survives_the_toml_form_and_a_frame_with_none_leaves_it_out() {
        let mut frame = Frame::new(Vec::new());
        let plain = toml::to_string(&frame).unwrap();
        assert!(
            !plain.contains("target"),
            "The writer leaves out a target that is None."
        );
        frame.target = Some("load".into());
        let text = toml::to_string(&frame).unwrap();
        let back: Frame = toml::from_str(&text).unwrap();
        assert_eq!(back.target.as_deref(), Some("load"));
    }
}
