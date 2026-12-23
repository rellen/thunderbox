//! The gradient that colours a chart by the height of each cell, or a number
//! by its value.

use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// The names that a gradient can state for a colour.
///
/// The names are the 16 colours of a terminal. A gradient can also state a
/// 24-bit colour in the form `#rrggbb`. [`GradientColor::parse`] reads both
/// forms.
///
/// # Examples
///
/// ```
/// use thunderbox_core::COLOR_NAMES;
/// assert!(COLOR_NAMES.contains(&"lightred"));
/// assert!(!COLOR_NAMES.contains(&"orange"));
/// ```
pub const COLOR_NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "gray",
    "darkgray",
    "lightred",
    "lightgreen",
    "lightyellow",
    "lightblue",
    "lightmagenta",
    "lightcyan",
    "white",
];

/// The red, green, and blue parts that a blend uses for each name of
/// [`COLOR_NAMES`], in the same order.
///
/// A terminal decides the exact colour of a name, so a name alone has no red,
/// green, and blue parts. A blend needs those parts. This table gives each
/// name one fixed set.
const NAME_RGB: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

/// One colour of a gradient.
///
/// The colour is a name of [`COLOR_NAMES`], or it is a 24-bit colour. This
/// type holds no type of a terminal. `thunderbox-widgets` turns the value into
/// a colour that a terminal draws.
///
/// # Examples
///
/// ```
/// use thunderbox_core::GradientColor;
/// let green = GradientColor::parse("green").unwrap();
/// assert_eq!(green.name(), Some("green"));
/// let orange = GradientColor::parse("#ff8800").unwrap();
/// assert_eq!(orange.name(), None);
/// assert_eq!(orange.rgb(), (255, 136, 0));
/// assert!(GradientColor::parse("orange").is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GradientColor {
    /// The place of the name in [`COLOR_NAMES`], or `None` for a 24-bit colour.
    name: Option<usize>,
    /// The red, green, and blue parts of the colour.
    rgb: (u8, u8, u8),
}

impl GradientColor {
    /// Reads the text of a colour.
    ///
    /// The text is a name of [`COLOR_NAMES`], or it is `#` and six hexadecimal
    /// digits. The match of a name is exact, so `Green` returns `None`. The
    /// method also returns `None` for the short form `#fff`.
    pub fn parse(text: &str) -> Option<Self> {
        if let Some(place) = COLOR_NAMES.iter().position(|name| *name == text) {
            return Some(Self {
                name: Some(place),
                rgb: NAME_RGB[place],
            });
        }
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        Some(Self::from_rgb(part(0)?, part(2)?, part(4)?))
    }

    /// Returns a 24-bit colour.
    pub fn from_rgb(red: u8, green: u8, blue: u8) -> Self {
        Self {
            name: None,
            rgb: (red, green, blue),
        }
    }

    /// Returns the name of the colour, or `None` for a 24-bit colour.
    pub fn name(self) -> Option<&'static str> {
        self.name.map(|place| COLOR_NAMES[place])
    }

    /// Returns the red, green, and blue parts of the colour.
    ///
    /// A name has the parts of a fixed table. A terminal can draw the name in
    /// another shade.
    pub fn rgb(self) -> (u8, u8, u8) {
        self.rgb
    }

    /// Returns the 24-bit colour that holds the same red, green, and blue
    /// parts, and no name.
    fn without_name(self) -> Self {
        Self::from_rgb(self.rgb.0, self.rgb.1, self.rgb.2)
    }

    /// Returns the 24-bit colour that lies between this colour and `other`.
    ///
    /// The `share` argument is the share of `other`, from 0 to 1. The method
    /// mixes the red, green, and blue parts in a straight line.
    fn mix(self, other: Self, share: f64) -> Self {
        let share = share.clamp(0.0, 1.0);
        let part =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * share).round() as u8;
        let (a, b) = (self.rgb, other.rgb);
        Self::from_rgb(part(a.0, b.0), part(a.1, b.1), part(a.2, b.2))
    }
}

/// The gradient of a chart, or of a number.
///
/// A gradient is a list of colours, from the colour of a low value to the
/// colour of a high value. A chart that states a gradient colours each cell by
/// the height of that cell on the axis of values. Each colour therefore makes
/// a band across the chart. ADR 0102 in `docs/contributor/adr` states the
/// rule.
///
/// A panel that shows a number colours that number by its value. The range of
/// the gradient is then the range of the panel, of the column, or of the data.
/// ADR 0108 states that rule.
///
/// The dashboard file states the gradient in the `gradient` field of a panel.
/// The value `true` gives the default gradient, and a table states each part:
///
/// ```toml
/// [panel.gradient]
/// colors = ["green", "yellow", "red"]
/// levels = [60, 85]
/// blend = true
/// ```
///
/// # Examples
///
/// ```
/// use thunderbox_core::Gradient;
/// let gradient = Gradient::default();
/// assert_eq!(gradient.colors, ["green", "yellow", "red"]);
/// assert!(gradient.levels.is_empty());
/// assert!(!gradient.blend);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    /// The colours, from the colour of a low value to the colour of a high
    /// value. Each text is a name of [`COLOR_NAMES`] or a text of the form
    /// `#rrggbb`. The default is `green`, `yellow`, and `red`.
    #[serde(default = "default_colors")]
    pub colors: Vec<String>,
    /// The values where one colour ends and the next colour starts, in the
    /// unit of the axis of values. A gradient of `n` colours holds `n - 1`
    /// levels. An empty list divides the axis into equal parts. A chart of
    /// steps then gives each colour the same count of rows, and the rows that
    /// remain go to the hottest colours
    /// ([`AxisGradient::color_of_shared_rows`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<f64>,
    /// States whether each colour changes into the next colour without a
    /// step. The default is `false`, which draws each band in one colour.
    #[serde(default, skip_serializing_if = "is_false")]
    pub blend: bool,
}

/// Returns the colours of the default gradient.
fn default_colors() -> Vec<String> {
    vec!["green".into(), "yellow".into(), "red".into()]
}

/// Returns `true` for the value `false`. The writer leaves out such a field.
fn is_false(value: &bool) -> bool {
    !*value
}

impl Default for Gradient {
    fn default() -> Self {
        Self {
            colors: default_colors(),
            levels: Vec::new(),
            blend: false,
        }
    }
}

impl Gradient {
    /// Checks the gradient.
    ///
    /// [`crate::Dashboard::validate`] calls this method, and it puts the title
    /// of the panel before the text of the error.
    ///
    /// # Errors
    ///
    /// The method returns the text of the fault in each of these conditions:
    ///
    /// - the gradient holds fewer than two colours;
    /// - a colour is not a name of [`COLOR_NAMES`] and not a text of the form
    ///   `#rrggbb`;
    /// - the gradient states levels, and their count is not the count of the
    ///   colours minus 1;
    /// - a level is not a finite number;
    /// - a level is not larger than the level before it.
    pub fn check(&self) -> std::result::Result<(), String> {
        if self.colors.len() < 2 {
            return Err(
                "a gradient with fewer than 2 colours. A gradient needs 2 colours or more".into(),
            );
        }
        if let Some(text) = self
            .colors
            .iter()
            .find(|text| GradientColor::parse(text).is_none())
        {
            return Err(format!(
                "the gradient colour {text:?}. The known colours are {}, and a text of the \
                 form #rrggbb",
                COLOR_NAMES.join(", ")
            ));
        }
        if self.levels.is_empty() {
            return Ok(());
        }
        if self.levels.len() != self.colors.len() - 1 {
            return Err(format!(
                "a gradient of {} colours, and the count of its levels is {}. The count must \
                 be {}, or the list must be empty",
                self.colors.len(),
                self.levels.len(),
                self.colors.len() - 1
            ));
        }
        if self.levels.iter().any(|level| !level.is_finite()) {
            return Err("a gradient level that is not a finite number".into());
        }
        if let Some(pair) = self.levels.windows(2).find(|pair| pair[1] <= pair[0]) {
            return Err(format!(
                "the gradient levels {} and {} in that order. Each level must be larger than \
                 the level before it",
                pair[0], pair[1]
            ));
        }
        Ok(())
    }

    /// Returns the gradient on an axis of values.
    ///
    /// The `bounds` argument holds the two ends of the axis that the chart
    /// shows. A gradient that states no level takes its levels from those
    /// ends. The method returns `None` for a gradient that
    /// [`Gradient::check`] rejects, and for an axis that has no height.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Gradient;
    /// let on_axis = Gradient::default().on_axis([0.0, 90.0]).unwrap();
    /// assert_eq!(on_axis.levels(), [30.0, 60.0]);
    /// assert_eq!(on_axis.color_at(10.0).name(), Some("green"));
    /// assert_eq!(on_axis.color_at(45.0).name(), Some("yellow"));
    /// assert_eq!(on_axis.color_at(80.0).name(), Some("red"));
    /// ```
    pub fn on_axis(&self, bounds: [f64; 2]) -> Option<AxisGradient> {
        self.check().ok()?;
        let [low, high] = bounds;
        if !low.is_finite() || !high.is_finite() || high <= low {
            return None;
        }
        // The list takes its whole room at once. A list that grows takes room
        // for four colours first, so a fifth colour would ask for memory again.
        // A small chart calls this method for each character that it draws. ADR
        // 0211 in docs/contributor/adr records the count.
        let mut colors: Vec<GradientColor> = Vec::with_capacity(self.colors.len());
        colors.extend(
            self.colors
                .iter()
                .filter_map(|text| GradientColor::parse(text)),
        );
        let count = colors.len();
        let levels = if self.levels.is_empty() {
            (1..count)
                .map(|k| low + (high - low) * k as f64 / count as f64)
                .collect()
        } else {
            self.levels.clone()
        };
        Some(AxisGradient {
            colors,
            levels,
            equal_parts: self.levels.is_empty(),
            blend: self.blend,
            bounds,
        })
    }
}

/// A gradient that knows the two ends of its axis of values.
///
/// [`Gradient::on_axis`] returns this value. The method
/// [`AxisGradient::color_at`] holds the rule that selects the colour of one
/// value. It draws nothing, so a test can call it with plain numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisGradient {
    /// The colours, from the colour of a low value to the colour of a high
    /// value. The list holds two colours or more.
    colors: Vec<GradientColor>,
    /// The values where one colour ends and the next colour starts. The list
    /// holds one level less than `colors`.
    levels: Vec<f64>,
    /// States whether the gradient states no level. The levels then divide the
    /// axis into equal parts.
    equal_parts: bool,
    /// States whether each colour changes into the next colour without a step.
    blend: bool,
    /// The two ends of the axis of values.
    bounds: [f64; 2],
}

impl AxisGradient {
    /// Returns the values where one colour ends and the next colour starts.
    pub fn levels(&self) -> &[f64] {
        &self.levels
    }

    /// Returns the colour of one value of the axis.
    ///
    /// A gradient of steps follows these rules:
    ///
    /// - A value below the first level takes the first colour.
    /// - A value that is at a level, or above it, takes the colour above that
    ///   level.
    /// - A value at or above the last level takes the last colour.
    ///
    /// A blend gives each colour an anchor. An anchor is the value where the
    /// blend shows that colour alone. The anchor of a colour is the middle of
    /// its band. The bands end at the lower end of the axis, at each level,
    /// and at the upper end of the axis. A level that lies outside the axis
    /// moves that end of the outer band to the level. The blend follows these
    /// rules:
    ///
    /// - A value at or below the first anchor takes the first colour.
    /// - A value at or above the last anchor takes the last colour.
    /// - A value between two anchors takes the mix of their two colours, in a
    ///   straight line of the red, green, and blue parts.
    ///
    /// A blend always returns a 24-bit colour, also for a name. A name takes
    /// the red, green, and blue parts of a fixed table, because a terminal
    /// cannot mix two of its own names.
    pub fn color_at(&self, value: f64) -> GradientColor {
        if self.blend {
            self.blend_at(value)
        } else {
            self.colors[self.step_of(value)]
        }
    }

    /// Returns the colour of one row of a plot that holds fewer rows than the
    /// gradient holds colours.
    ///
    /// The `from_top` argument counts the rows from the top row, which is row
    /// 0. The `rows` argument is the count of the rows of the plot.
    ///
    /// A plot with few rows cannot show each colour. It keeps the hot end of
    /// the gradient, because a high value is the value that a reader must
    /// see. The top row takes the last colour, the row below it takes the
    /// colour before that colour, and so on. The plot thus loses the colours
    /// of the low values first.
    ///
    /// A blend follows the same rule, and it returns a 24-bit colour. Such a
    /// plot has no row between two anchors, so it shows no mix.
    ///
    /// The method returns `None` when the plot holds a row for each colour.
    /// [`AxisGradient::color_of_shared_rows`] then gives the colour of the row
    /// for a gradient of steps that states no level. For every other gradient,
    /// [`AxisGradient::color_at`] gives the colour of the value at the middle
    /// of the row. The method also returns `None` for a row that is
    /// not a row of the plot. It returns `None` for a plot of one row too,
    /// because that plot colours each cell by its own value. ADR 0109 and ADR
    /// 0117 in `docs/contributor/adr` record the decisions.
    pub fn color_of_short_plot(&self, from_top: usize, rows: usize) -> Option<GradientColor> {
        let count = self.colors.len();
        if rows < 2 || rows >= count || from_top >= rows {
            return None;
        }
        let color = self.colors[count - 1 - from_top];
        Some(if self.blend {
            color.without_name()
        } else {
            color
        })
    }

    /// Returns the colour of one row of a plot whose rows a gradient of steps
    /// shares between its colours.
    ///
    /// The `from_top` argument counts the rows from the top row, which is row
    /// 0. The `rows` argument is the count of the rows of the plot.
    ///
    /// Each colour takes the same count of rows. Some rows can remain. The
    /// hottest colours then take one more row each, and the hottest colour is
    /// the last colour of the list. A hotter colour thus never has fewer rows
    /// than a colder colour. Two colours differ by one row at most.
    ///
    /// The method returns `None` in each of these conditions:
    ///
    /// - the gradient states its levels, because each colour then starts at the
    ///   value that the dashboard file states;
    /// - the gradient is a blend, because each row then shows a mix;
    /// - the plot holds fewer rows than the gradient holds colours.
    ///   [`AxisGradient::color_of_short_plot`] holds the rule of that plot;
    /// - the row is not a row of the plot.
    ///
    /// [`AxisGradient::color_at`] does not follow this rule, because it colours
    /// one value and it knows no row. ADR 0216 in `docs/contributor/adr`
    /// records the decision.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Gradient;
    /// let on_axis = Gradient::default().on_axis([0.0, 100.0]).unwrap();
    /// let names: Vec<_> = (0..5)
    ///     .map(|from_top| on_axis.color_of_shared_rows(from_top, 5).unwrap().name().unwrap())
    ///     .collect();
    /// assert_eq!(names, ["red", "red", "yellow", "yellow", "green"]);
    /// ```
    pub fn color_of_shared_rows(&self, from_top: usize, rows: usize) -> Option<GradientColor> {
        let count = self.colors.len();
        if !self.equal_parts || self.blend || rows < count || from_top >= rows {
            return None;
        }
        let (each, remain) = (rows / count, rows % count);
        // The hottest colours stand at the top, and each of them has one row
        // more than each other colour.
        let hot_rows = remain * (each + 1);
        let below_the_hottest = if from_top < hot_rows {
            from_top / (each + 1)
        } else {
            remain + (from_top - hot_rows) / each
        };
        Some(self.colors[count - 1 - below_the_hottest])
    }

    /// Returns the place of the colour of a value in a gradient of steps.
    fn step_of(&self, value: f64) -> usize {
        self.levels.iter().filter(|level| value >= **level).count()
    }

    /// Returns the anchor of each colour of a blend.
    fn anchors(&self) -> Vec<f64> {
        let first = self.levels.first().copied().unwrap_or(self.bounds[0]);
        let last = self.levels.last().copied().unwrap_or(self.bounds[1]);
        let mut edges = Vec::with_capacity(self.levels.len() + 2);
        edges.push(self.bounds[0].min(first));
        edges.extend_from_slice(&self.levels);
        edges.push(self.bounds[1].max(last));
        edges
            .windows(2)
            .map(|pair| (pair[0] + pair[1]) / 2.0)
            .collect()
    }

    /// Returns the colour of a value in a blend.
    fn blend_at(&self, value: f64) -> GradientColor {
        let anchors = self.anchors();
        let last = self.colors.len() - 1;
        if value <= anchors[0] {
            return self.colors[0].without_name();
        }
        if value >= anchors[last] {
            return self.colors[last].without_name();
        }
        // The value lies between the anchor before `upper` and the anchor of
        // `upper`.
        let upper = anchors
            .iter()
            .position(|anchor| value < *anchor)
            .unwrap_or(last);
        let (low, high) = (anchors[upper - 1], anchors[upper]);
        let share = (value - low) / (high - low);
        self.colors[upper - 1].mix(self.colors[upper], share)
    }
}

/// Reads the `gradient` field of a panel.
///
/// The field accepts `true`, `false`, or a table. The value `true` gives the
/// default gradient, and the value `false` gives no gradient. A table states
/// the parts of the gradient, and a part that the table leaves out takes its
/// default.
pub(crate) fn read_field<'de, D>(deserializer: D) -> Result<Option<Gradient>, D::Error>
where
    D: Deserializer<'de>,
{
    struct Field;

    impl<'de> Visitor<'de> for Field {
        type Value = Option<Gradient>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("true, false, or a table that states a gradient")
        }

        fn visit_bool<E>(self, on: bool) -> Result<Self::Value, E> {
            Ok(on.then(Gradient::default))
        }

        fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            Gradient::deserialize(MapAccessDeserializer::new(map)).map(Some)
        }
    }

    deserializer.deserialize_any(Field)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a gradient of steps with the stated colours and levels.
    fn gradient(colors: &[&str], levels: &[f64]) -> Gradient {
        Gradient {
            colors: colors.iter().map(|c| (*c).to_string()).collect(),
            levels: levels.to_vec(),
            blend: false,
        }
    }

    /// Returns the names of the colours of each value.
    fn names(on_axis: &AxisGradient, values: &[f64]) -> Vec<&'static str> {
        values
            .iter()
            .map(|v| on_axis.color_at(*v).name().expect("A step keeps its name."))
            .collect()
    }

    // The four tests below hold the rule of ADR 0109 in docs/contributor/adr.

    #[test]
    fn a_plot_with_fewer_rows_than_colours_takes_the_last_colours_from_the_top_down() {
        let on_axis = Gradient::default().on_axis([0.0, 90.0]).unwrap();
        let name = |from_top, rows| {
            on_axis
                .color_of_short_plot(from_top, rows)
                .map(|color| color.name().expect("A step keeps its name."))
        };
        assert_eq!(name(0, 1), None, "A plot of one row has its own rule.");
        assert_eq!(name(0, 2), Some("red"));
        assert_eq!(name(1, 2), Some("yellow"));
        let five = gradient(&["blue", "cyan", "green", "yellow", "red"], &[])
            .on_axis([0.0, 90.0])
            .unwrap();
        let names: Vec<_> = (0..4)
            .map(|from_top| five.color_of_short_plot(from_top, 4).unwrap().name())
            .collect();
        assert_eq!(
            names,
            [Some("red"), Some("yellow"), Some("green"), Some("cyan")]
        );
    }

    #[test]
    fn a_plot_with_a_row_for_each_colour_has_no_rule_of_a_short_plot() {
        let on_axis = Gradient::default().on_axis([0.0, 90.0]).unwrap();
        for rows in 3..10 {
            for from_top in 0..rows {
                assert_eq!(on_axis.color_of_short_plot(from_top, rows), None, "{rows}");
            }
        }
    }

    /// Returns five colours, from the coldest to the hottest.
    fn five() -> [&'static str; 5] {
        ["magenta", "blue", "green", "yellow", "red"]
    }

    /// Returns the count of the rows of each colour of `colors`, from the
    /// coldest colour to the hottest colour. The function also checks that the
    /// colours stand in their order, with the hottest colour at the top.
    fn shared_rows(colors: &[&str], bounds: [f64; 2], rows: usize) -> Vec<usize> {
        let on_axis = gradient(colors, &[]).on_axis(bounds).unwrap();
        let places: Vec<usize> = (0..rows)
            .map(|from_top| {
                let color = on_axis
                    .color_of_shared_rows(from_top, rows)
                    .expect("Each row of the plot has a colour.");
                colors
                    .iter()
                    .position(|name| Some(*name) == color.name())
                    .expect("The colour is a colour of the gradient.")
            })
            .collect();
        assert!(places.is_sorted_by(|a, b| a >= b), "{places:?}");
        (0..colors.len())
            .map(|place| places.iter().filter(|p| **p == place).count())
            .collect()
    }

    #[test]
    fn the_rows_that_remain_go_to_the_hottest_colours() {
        for (rows, want) in [
            (5, [1, 1, 1, 1, 1]),
            (6, [1, 1, 1, 1, 2]),
            (7, [1, 1, 1, 2, 2]),
            (8, [1, 1, 2, 2, 2]),
            (9, [1, 2, 2, 2, 2]),
            (10, [2, 2, 2, 2, 2]),
            (11, [2, 2, 2, 2, 3]),
        ] {
            assert_eq!(shared_rows(&five(), [0.0, 100.0], rows), want, "{rows}");
        }
    }

    #[test]
    fn a_hotter_colour_never_has_fewer_rows_and_two_colours_differ_by_one_row_at_most() {
        let names = &COLOR_NAMES[1..8];
        for count in 2..=names.len() {
            for rows in count..=60 {
                let shares = shared_rows(&names[..count], [0.0, 1.0], rows);
                assert_eq!(shares.iter().sum::<usize>(), rows);
                assert!(
                    shares.is_sorted(),
                    "{count} colours, {rows} rows. {shares:?}"
                );
                assert!(shares[count - 1] - shares[0] <= 1, "{shares:?}");
            }
        }
    }

    #[test]
    fn the_last_colour_is_the_hottest_on_an_axis_of_negative_values() {
        for bounds in [[-100.0, 0.0], [-30.0, 70.0], [-90.0, -10.0]] {
            assert_eq!(shared_rows(&five(), bounds, 7), [1, 1, 1, 2, 2]);
        }
    }

    #[test]
    fn stated_levels_a_blend_and_a_short_plot_share_no_rows() {
        let stated = gradient(&["green", "yellow", "red"], &[30.0, 60.0]);
        let blend = Gradient {
            blend: true,
            ..Gradient::default()
        };
        for gradient in [stated, blend] {
            let on_axis = gradient.on_axis([0.0, 90.0]).unwrap();
            for from_top in 0..4 {
                assert_eq!(on_axis.color_of_shared_rows(from_top, 4), None);
            }
        }
        let steps = Gradient::default().on_axis([0.0, 90.0]).unwrap();
        for rows in 0..3 {
            assert_eq!(steps.color_of_shared_rows(0, rows), None, "{rows}");
        }
        assert_eq!(steps.color_of_shared_rows(4, 4), None);
        assert_eq!(steps.color_of_shared_rows(9, 4), None);
    }

    #[test]
    fn a_row_for_each_colour_continues_the_rule_of_a_short_plot() {
        // The top row takes the last colour, and each row below it takes the
        // colour before. ADR 0109 states that order for fewer rows.
        let on_axis = gradient(&five(), &[]).on_axis([0.0, 100.0]).unwrap();
        for from_top in 0..5 {
            let color = on_axis.color_of_shared_rows(from_top, 5);
            assert_eq!(color.unwrap().name(), Some(five()[4 - from_top]));
            if from_top < 4 {
                assert_eq!(color, on_axis.color_of_short_plot(from_top, 4));
            }
        }
    }

    #[test]
    fn a_row_outside_a_short_plot_has_no_colour() {
        let on_axis = Gradient::default().on_axis([0.0, 90.0]).unwrap();
        assert_eq!(on_axis.color_of_short_plot(0, 0), None);
        assert_eq!(on_axis.color_of_short_plot(2, 2), None);
        assert_eq!(on_axis.color_of_short_plot(7, 1), None);
        assert_eq!(on_axis.color_of_short_plot(0, 1), None);
    }

    #[test]
    fn a_blend_on_a_short_plot_gives_the_same_colours_with_no_name() {
        let blend = Gradient {
            blend: true,
            ..Gradient::default()
        }
        .on_axis([0.0, 90.0])
        .unwrap();
        let top = blend.color_of_short_plot(0, 2).unwrap();
        let bottom = blend.color_of_short_plot(1, 2).unwrap();
        assert_eq!((top.name(), top.rgb()), (None, (205, 0, 0)));
        assert_eq!((bottom.name(), bottom.rgb()), (None, (205, 205, 0)));
    }

    #[test]
    fn parse_reads_each_of_the_16_names() {
        for (place, name) in COLOR_NAMES.iter().enumerate() {
            let color = GradientColor::parse(name).unwrap_or_else(|| panic!("{name} is a name."));
            assert_eq!(color.name(), Some(*name));
            assert_eq!(color.rgb(), NAME_RGB[place], "{name}");
        }
    }

    #[test]
    fn parse_reads_a_24_bit_colour() {
        let color = GradientColor::parse("#ff8800").expect("The text is a colour.");
        assert_eq!(color.name(), None);
        assert_eq!(color.rgb(), (255, 136, 0));
        assert_eq!(
            GradientColor::parse("#0A0b0C").map(GradientColor::rgb),
            Some((10, 11, 12)),
            "A digit can be a capital letter or a small letter."
        );
    }

    #[test]
    fn parse_returns_none_for_a_text_that_is_not_a_colour() {
        for text in [
            "", "Green", "GREEN", "orange", "#fff", "#gggggg", "#ff88000", "ff8800", "# ff880",
            " green", "green ", "grey", "#+f8800",
        ] {
            assert!(GradientColor::parse(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn three_colours_with_no_level_divide_the_axis_into_thirds() {
        let on_axis = Gradient::default().on_axis([0.0, 90.0]).unwrap();
        assert_eq!(on_axis.levels(), [30.0, 60.0]);
        assert_eq!(
            names(&on_axis, &[0.0, 29.9, 30.1, 59.9, 60.1, 90.0]),
            ["green", "green", "yellow", "yellow", "red", "red"]
        );
    }

    #[test]
    fn the_thirds_follow_an_axis_that_does_not_start_at_zero() {
        let on_axis = Gradient::default().on_axis([-30.0, 30.0]).unwrap();
        assert_eq!(on_axis.levels(), [-10.0, 10.0]);
        assert_eq!(
            names(&on_axis, &[-11.0, 0.0, 11.0]),
            ["green", "yellow", "red"]
        );
    }

    #[test]
    fn stated_levels_replace_the_equal_parts() {
        let on_axis = gradient(&["green", "yellow", "red"], &[60.0, 85.0])
            .on_axis([0.0, 100.0])
            .unwrap();
        assert_eq!(on_axis.levels(), [60.0, 85.0]);
        assert_eq!(
            names(&on_axis, &[10.0, 59.0, 61.0, 84.0, 86.0]),
            ["green", "green", "yellow", "yellow", "red"]
        );
    }

    #[test]
    fn a_value_on_a_level_takes_the_higher_colour() {
        let on_axis = gradient(&["green", "yellow", "red"], &[60.0, 85.0])
            .on_axis([0.0, 100.0])
            .unwrap();
        assert_eq!(names(&on_axis, &[60.0, 85.0]), ["yellow", "red"]);
    }

    #[test]
    fn two_colours_divide_the_axis_into_halves() {
        let on_axis = gradient(&["blue", "red"], &[])
            .on_axis([0.0, 10.0])
            .unwrap();
        assert_eq!(on_axis.levels(), [5.0]);
        assert_eq!(names(&on_axis, &[4.9, 5.0]), ["blue", "red"]);
    }

    #[test]
    fn five_colours_divide_the_axis_into_fifths() {
        let colors = ["blue", "cyan", "green", "yellow", "red"];
        let on_axis = gradient(&colors, &[]).on_axis([0.0, 100.0]).unwrap();
        assert_eq!(on_axis.levels(), [20.0, 40.0, 60.0, 80.0]);
        assert_eq!(names(&on_axis, &[10.0, 30.0, 50.0, 70.0, 90.0]), colors);
    }

    #[test]
    fn a_step_of_a_24_bit_colour_keeps_that_colour() {
        let on_axis = gradient(&["#001122", "#ff8800"], &[])
            .on_axis([0.0, 10.0])
            .unwrap();
        assert_eq!(on_axis.color_at(1.0), GradientColor::from_rgb(0, 17, 34));
        assert_eq!(on_axis.color_at(9.0), GradientColor::from_rgb(255, 136, 0));
    }

    /// Returns a blend from black to white on an axis from 0 to 100.
    fn black_to_white() -> AxisGradient {
        Gradient {
            colors: vec!["#000000".into(), "#ffffff".into()],
            levels: Vec::new(),
            blend: true,
        }
        .on_axis([0.0, 100.0])
        .unwrap()
    }

    #[test]
    fn a_blend_shows_the_pure_colour_at_each_anchor() {
        // The bands are 0 to 50 and 50 to 100, so the anchors are 25 and 75.
        let blend = black_to_white();
        assert_eq!(blend.color_at(25.0).rgb(), (0, 0, 0));
        assert_eq!(blend.color_at(75.0).rgb(), (255, 255, 255));
    }

    #[test]
    fn a_blend_mixes_the_two_colours_between_two_anchors() {
        let blend = black_to_white();
        assert_eq!(blend.color_at(50.0).rgb(), (128, 128, 128));
        assert_eq!(blend.color_at(37.5).rgb(), (64, 64, 64));
        assert_eq!(blend.color_at(50.0).name(), None, "A mix has no name.");
    }

    #[test]
    fn a_blend_keeps_the_end_colour_outside_the_first_and_the_last_anchor() {
        let blend = black_to_white();
        assert_eq!(blend.color_at(0.0).rgb(), (0, 0, 0));
        assert_eq!(blend.color_at(-40.0).rgb(), (0, 0, 0));
        assert_eq!(blend.color_at(100.0).rgb(), (255, 255, 255));
        assert_eq!(blend.color_at(400.0).rgb(), (255, 255, 255));
    }

    #[test]
    fn a_blend_puts_each_anchor_in_the_middle_of_a_stated_band() {
        // The bands are 0 to 60, 60 to 80, and 80 to 100. The anchors are 30,
        // 70, and 90.
        let blend = Gradient {
            colors: vec!["#000000".into(), "#646464".into(), "#c8c8c8".into()],
            levels: vec![60.0, 80.0],
            blend: true,
        }
        .on_axis([0.0, 100.0])
        .unwrap();
        assert_eq!(blend.color_at(30.0).rgb(), (0, 0, 0));
        assert_eq!(blend.color_at(50.0).rgb(), (50, 50, 50));
        assert_eq!(blend.color_at(70.0).rgb(), (100, 100, 100));
        assert_eq!(blend.color_at(80.0).rgb(), (150, 150, 150));
        assert_eq!(blend.color_at(90.0).rgb(), (200, 200, 200));
    }

    #[test]
    fn a_blend_of_a_name_uses_the_fixed_parts_of_that_name() {
        let blend = Gradient {
            colors: vec!["green".into(), "red".into()],
            levels: Vec::new(),
            blend: true,
        }
        .on_axis([0.0, 100.0])
        .unwrap();
        assert_eq!(blend.color_at(50.0).rgb(), (103, 103, 0));
    }

    #[test]
    fn a_blend_returns_a_24_bit_colour_for_every_value() {
        let blend = Gradient {
            blend: true,
            ..Gradient::default()
        }
        .on_axis([0.0, 90.0])
        .unwrap();
        for value in [-5.0, 0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0, 95.0] {
            assert_eq!(blend.color_at(value).name(), None, "{value}");
        }
        assert_eq!(blend.color_at(15.0).rgb(), (0, 205, 0));
        assert_eq!(blend.color_at(45.0).rgb(), (205, 205, 0));
        assert_eq!(blend.color_at(75.0).rgb(), (205, 0, 0));
    }

    #[test]
    fn a_level_outside_the_axis_keeps_a_blend_in_order() {
        let blend = Gradient {
            colors: vec!["#000000".into(), "#ffffff".into()],
            levels: vec![200.0],
            blend: true,
        }
        .on_axis([0.0, 100.0])
        .unwrap();
        // The bands are 0 to 200 and 200 to 200, so the anchors are 100 and
        // 200.
        assert_eq!(blend.color_at(100.0).rgb(), (0, 0, 0));
        assert_eq!(blend.color_at(150.0).rgb(), (128, 128, 128));
    }

    #[test]
    fn on_axis_returns_none_for_an_axis_with_no_height() {
        let gradient = Gradient::default();
        assert!(gradient.on_axis([5.0, 5.0]).is_none());
        assert!(gradient.on_axis([5.0, 1.0]).is_none());
        assert!(gradient.on_axis([0.0, f64::NAN]).is_none());
        assert!(gradient.on_axis([0.0, f64::INFINITY]).is_none());
    }

    #[test]
    fn on_axis_returns_none_for_a_gradient_that_is_not_correct() {
        assert!(gradient(&["green"], &[]).on_axis([0.0, 1.0]).is_none());
        assert!(
            gradient(&["green", "orange"], &[])
                .on_axis([0.0, 1.0])
                .is_none()
        );
        assert!(
            gradient(&["green", "red"], &[1.0, 2.0])
                .on_axis([0.0, 1.0])
                .is_none()
        );
    }

    #[test]
    fn check_accepts_the_default_gradient() {
        assert_eq!(Gradient::default().check(), Ok(()));
    }

    #[test]
    fn check_returns_an_error_for_fewer_than_two_colours() {
        for colors in [&[][..], &["green"][..]] {
            assert_eq!(
                gradient(colors, &[]).check(),
                Err(
                    "a gradient with fewer than 2 colours. A gradient needs 2 colours or more"
                        .to_string()
                )
            );
        }
    }

    #[test]
    fn check_returns_an_error_that_lists_the_colours() {
        assert_eq!(
            gradient(&["green", "orange"], &[]).check(),
            Err(
                "the gradient colour \"orange\". The known colours are black, red, green, \
                 yellow, blue, magenta, cyan, gray, darkgray, lightred, lightgreen, \
                 lightyellow, lightblue, lightmagenta, lightcyan, white, and a text of the \
                 form #rrggbb"
                    .to_string()
            )
        );
    }

    #[test]
    fn check_returns_an_error_for_a_wrong_count_of_levels() {
        for levels in [&[50.0][..], &[1.0, 2.0, 3.0][..]] {
            assert_eq!(
                gradient(&["green", "yellow", "red"], levels).check(),
                Err(format!(
                    "a gradient of 3 colours, and the count of its levels is {}. The count \
                     must be 2, or the list must be empty",
                    levels.len()
                ))
            );
        }
    }

    #[test]
    fn check_returns_an_error_for_a_level_that_is_not_finite() {
        for level in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                gradient(&["green", "red"], &[level]).check(),
                Err("a gradient level that is not a finite number".to_string())
            );
        }
    }

    #[test]
    fn check_returns_an_error_for_levels_that_do_not_rise() {
        for (levels, text) in [([85.0, 60.0], "85 and 60"), ([60.0, 60.0], "60 and 60")] {
            assert_eq!(
                gradient(&["green", "yellow", "red"], &levels).check(),
                Err(format!(
                    "the gradient levels {text} in that order. Each level must be larger \
                     than the level before it"
                ))
            );
        }
    }
}
