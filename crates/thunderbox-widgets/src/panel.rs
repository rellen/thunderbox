//! The parts that every panel shares.
//!
//! Every panel draws the same border, and every panel reports the same three
//! states: the data source has not answered, the data source returned an
//! error, and the result holds no value. This module holds those parts once,
//! so that six panels agree.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Alignment, Rect, Size};
use ratatui_core::style::{Color, Style};
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use ratatui_widgets::block::Block;
use ratatui_widgets::borders::BorderType;
use thunderbox_core::{
    AxisGradient, BITS_IN_A_BYTE, FieldConfig, Frame, Gradient, Panel, Reduce, Scale, Threshold,
    TitlePadding,
};

use crate::theme::terminal_color;
use crate::{NumberFormat, PanelData, Theme};

/// The text that a panel shows before the data source answers.
///
/// CLAUDE.md section 1.5 keeps this string. A panel can be eight cells wide,
/// and a whole sentence does not fit.
pub const LOADING: &str = "loading…";

/// The text that a panel shows for a result that holds no value.
///
/// CLAUDE.md section 1.5 keeps this string. The same width problem applies.
pub const NO_DATA: &str = "no data";

/// The smallest panel that this crate draws, in terminal cells.
///
/// Every panel of this crate draws a border on each of its four sides. A panel
/// of this size in both directions therefore holds one cell for the data.
const MIN_CELLS: u16 = 3;

/// Returns `true` when a panel of this size holds a cell for its data.
///
/// Every panel of this crate draws nothing at all at a smaller size, in either
/// direction. A caller reads this function before it gives such a size to a
/// panel. `thunderbox_dashboard` reads it for the place of each panel, and also
/// for the point limit of each panel. It then asks a data source for nothing
/// for a panel that this function rejects.
///
/// This function is the one place that holds the smallest size. A caller and a
/// panel therefore never disagree.
///
/// A panel asks this function about the intersection of its area and the
/// buffer. A caller whose area reaches past the buffer must ask about the same
/// intersection.
///
/// # Examples
///
/// ```
/// use thunderbox_widgets::draws_a_panel;
/// use thunderbox_widgets::ratatui_core::layout::Size;
/// assert!(draws_a_panel(Size::new(3, 3)));
/// assert!(!draws_a_panel(Size::new(2, 3)));
/// ```
pub fn draws_a_panel(size: Size) -> bool {
    size.width >= MIN_CELLS && size.height >= MIN_CELLS
}

/// The settings that a panel uses to show a number.
///
/// These settings repeat the fields of [`FieldConfig`]. A data source fills the
/// column configuration, and a person writes the panel. The panel therefore
/// wins where the two disagree.
///
/// Every field is public, so a caller builds the value in the usual way:
///
/// ```
/// use thunderbox_widgets::PanelOptions;
/// let options = PanelOptions {
///     unit: Some("percent"),
///     max: Some(100.0),
///     ..Default::default()
/// };
/// assert_eq!(options.unit, Some("percent"));
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PanelOptions<'a> {
    /// The name of the unit. The values `percent`, `bytes`, and `bytes/s` are
    /// examples.
    pub unit: Option<&'a str>,
    /// The number of decimal places that the panel shows.
    pub decimals: Option<u8>,
    /// The scale that writes a count of bytes. A panel that states no scale
    /// uses the scale of the column, and then [`Scale::Iec`].
    pub scale: Option<Scale>,
    /// States whether a count of bytes leaves out the letter `B`. A panel that
    /// states no value uses the form of the column, and then the long form.
    pub short: Option<bool>,
    /// States whether a count of bytes shows in bits. A panel that states no
    /// value uses the form of the column, and then bytes. The `min`, the `max`,
    /// and the `thresholds` of the panel then count bits.
    pub bits: Option<bool>,
    /// The smallest value that a meter shows. The value counts bits when the
    /// panel shows a count of bytes in bits.
    pub min: Option<f64>,
    /// The largest value that a meter shows. The value counts bits when the
    /// panel shows a count of bytes in bits.
    pub max: Option<f64>,
    /// The step that turns a column of numbers into one number.
    pub reduce: Reduce,
    /// The thresholds that change the colour of a value. A threshold counts
    /// bits when the panel shows a count of bytes in bits.
    pub thresholds: &'a [Threshold],
    /// The gradient that colours a number by its value.
    ///
    /// A panel that states a gradient reads no threshold, of the panel or of
    /// the column. [`PanelOptions::color_for`] holds the rule. A time series
    /// panel colours its chart with this gradient, by the height of each cell.
    /// The value `None` is the default, and it gives no gradient.
    pub gradient: Option<&'a Gradient>,
    /// States whether the unit of a number takes the colour of the number.
    ///
    /// A number and its unit form one text, for example `53°C`. The colour of a
    /// gradient, of a threshold, or of the series applies to the digits. The
    /// unit takes the style of plain text, unless this field is `true`. The
    /// default is `false`. ADR 0129 in `docs/contributor/adr` records the rule.
    pub unit_color: bool,
}

impl<'a> PanelOptions<'a> {
    /// Returns the settings that a dashboard panel states.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Dashboard;
    /// use thunderbox_widgets::PanelOptions;
    /// let text = r#"
    /// title = "board"
    /// [[panel]]
    /// title = "load"
    /// kind = "gauge"
    /// unit = "percent"
    /// max = 100.0
    /// grid = { x = 0, y = 0, w = 6, h = 4 }
    /// "#;
    /// let dashboard = Dashboard::from_toml(text).unwrap();
    /// let options = PanelOptions::from_panel(&dashboard.panels[0]);
    /// assert_eq!(options.unit, Some("percent"));
    /// assert_eq!(options.max, Some(100.0));
    /// ```
    pub fn from_panel(panel: &'a Panel) -> Self {
        Self {
            unit: panel.unit.as_deref(),
            decimals: panel.decimals,
            scale: panel.scale,
            short: panel.short,
            bits: panel.bits,
            min: panel.min,
            max: panel.max,
            reduce: panel.reduce_in_effect(),
            thresholds: &panel.thresholds,
            gradient: panel.gradient.as_ref(),
            unit_color: panel.unit_color,
        }
    }

    /// Returns the unit of the panel, or the unit of the column.
    pub fn unit_for<'b>(&'b self, config: &'b FieldConfig) -> Option<&'b str> {
        self.unit.or(config.unit.as_deref())
    }

    /// Returns the number of decimal places of the panel, or of the column.
    pub fn decimals_for(&self, config: &FieldConfig) -> Option<u8> {
        self.decimals.or(config.decimals)
    }

    /// Returns the scale of the panel, or the scale of the column.
    ///
    /// The method returns [`Scale::Iec`] when neither states a scale.
    pub fn scale_for(&self, config: &FieldConfig) -> Scale {
        self.scale.or(config.scale).unwrap_or_default()
    }

    /// Returns `true` when the panel, or the column, asks for the short form
    /// of a count of bytes.
    ///
    /// The method returns `false` when neither states the form.
    pub fn short_for(&self, config: &FieldConfig) -> bool {
        self.short.or(config.short).unwrap_or_default()
    }

    /// Returns `true` when the panel, or the column, asks for a count of bytes
    /// in bits.
    ///
    /// The method returns `false` when neither states the field.
    pub fn bits_for(&self, config: &FieldConfig) -> bool {
        self.bits.or(config.bits).unwrap_or_default()
    }

    /// Returns `true` when the panel writes the numbers of this column in bits.
    ///
    /// Only a count of bytes has a form in bits. The method therefore returns
    /// `false` for an identifier, and for a column whose unit is not `bytes`
    /// and not `bytes/s`. The format and the limits of the panel both read this
    /// method, so a limit counts bits only where the text shows bits.
    fn shows_bits(&self, config: &FieldConfig) -> bool {
        !config.identifier
            && matches!(self.unit_for(config), Some("bytes" | "bytes/s"))
            && self.bits_for(config)
    }

    /// Returns the format that writes a number of this column.
    ///
    /// The panel wins over the column for each of the five fields. The
    /// default value serves a field that neither states. This method is the
    /// one place that holds that rule, so that every panel writes a number in
    /// the same way. A caller passes the column of the number, or the column
    /// of the first series of a chart.
    pub fn format_for<'b>(&'b self, config: &'b FieldConfig) -> NumberFormat<'b> {
        NumberFormat {
            unit: self.unit_for(config),
            decimals: self.decimals_for(config),
            scale: self.scale_for(config),
            short: self.short_for(config),
            bits: self.bits_for(config),
        }
    }

    /// Returns the text of one value.
    ///
    /// A column that is an identifier is an exception to the rule that the
    /// panel wins over the column. The method writes every digit of the
    /// number, with no letter of the scale and with no unit. It ignores the
    /// `unit`, the `decimals`, the `scale`, the `short`, and the `bits` of the
    /// panel. It also ignores the `unit`, the `scale`, the `short`, and the
    /// `bits` of the column. It
    /// applies the `decimals` of the column when the column states them. A
    /// whole number holds no decimal point when the column states no
    /// `decimals`.
    pub fn text(&self, value: f64, config: &FieldConfig) -> String {
        let (number, unit) = self.text_parts(value, config);
        format!("{number}{unit}")
    }

    /// Returns the number and the unit of one value, as two texts.
    ///
    /// The join of the two texts is exactly the text that
    /// [`PanelOptions::text`] returns. An identifier has no unit, so its unit
    /// text is empty. [`NumberFormat::parts`] states how a number and a unit
    /// divide for every other column.
    pub fn text_parts(&self, value: f64, config: &FieldConfig) -> (String, String) {
        if config.identifier {
            let text = match config.decimals {
                Some(places) => format!("{value:.*}", usize::from(places)),
                None => format!("{value}"),
            };
            return (text, String::new());
        }
        self.format_for(config).parts(value)
    }

    /// Returns the style that a panel gives to the unit of a number.
    ///
    /// This method is the one place that holds the rule of the field
    /// `unit_color`. The unit takes the style of the number when the field is
    /// `true`. The unit takes `plain`, the style that the place gives to a
    /// number that has no colour of its own, when the field is `false`. Each
    /// place that draws a number with a colour calls this method. ADR 0129 in
    /// `docs/contributor/adr` records the rule.
    pub(crate) fn unit_style(&self, number: Style, plain: Style) -> Style {
        if self.unit_follows_number() {
            number
        } else {
            plain
        }
    }

    /// Returns `true` when the unit of a number takes the style of the number.
    ///
    /// A place that cannot pass a style to [`PanelOptions::unit_style`] asks
    /// this question. The gauge panel is such a place, because its widget draws
    /// the whole label in one style.
    pub(crate) fn unit_follows_number(&self) -> bool {
        self.unit_color
    }

    /// Returns the `min` and the `max` of the panel, in the unit of the column.
    ///
    /// A limit of the panel counts bits when the panel shows the column in
    /// bits. The method then divides it by [`BITS_IN_A_BYTE`], so that it
    /// holds bytes, as the data and the limits of the column do. A chart reads
    /// this method too, so that every panel reads a limit in one way.
    pub(crate) fn limits_of_panel(&self, config: &FieldConfig) -> (Option<f64>, Option<f64>) {
        let own = if self.shows_bits(config) {
            BITS_IN_A_BYTE
        } else {
            1.0
        };
        (self.min.map(|v| v / own), self.max.map(|v| v / own))
    }

    /// Returns the stated levels of a gradient, in the unit of the column.
    ///
    /// A level of a gradient counts bits when the panel shows the column in
    /// bits. The method then divides each level by [`BITS_IN_A_BYTE`], so that
    /// the levels hold bytes, as the axis of the chart does. The method uses
    /// the same rule as [`PanelOptions::limits_of_panel`]. A panel that does
    /// not show bits keeps its levels as they are.
    pub(crate) fn levels_of_panel(&self, config: &FieldConfig, levels: &[f64]) -> Vec<f64> {
        let own = if self.shows_bits(config) {
            BITS_IN_A_BYTE
        } else {
            1.0
        };
        levels.iter().map(|level| level / own).collect()
    }

    /// Returns a gradient on a range of values of one column.
    ///
    /// The `bounds` argument holds the two ends of the range, in the unit of
    /// the column. A chart passes the ends of its axis of values. The method
    /// reads the stated levels through [`PanelOptions::levels_of_panel`], so a
    /// level counts bits where the panel shows bits. It returns `None` for a
    /// gradient that [`Gradient::check`] rejects.
    pub(crate) fn gradient_on(
        &self,
        gradient: &Gradient,
        config: &FieldConfig,
        bounds: [f64; 2],
    ) -> Option<AxisGradient> {
        if gradient.levels.is_empty() {
            return gradient.on_axis(bounds);
        }
        Gradient {
            colors: gradient.colors.clone(),
            levels: self.levels_of_panel(config, &gradient.levels),
            blend: gradient.blend,
        }
        .on_axis(bounds)
    }

    /// Returns the smallest and the largest value that a meter shows.
    ///
    /// The method reads the panel first, then the column configuration, and
    /// then `data`, which holds the smallest and the largest value in the
    /// result. The data and the column hold bytes.
    ///
    /// The `min` and the `max` of the panel hold bits when the panel shows
    /// bits. The method then divides each of them by [`BITS_IN_A_BYTE`]. The
    /// limits of the column stay as they are.
    ///
    /// The method adds zero to the range that `data` gives, so that a bar
    /// starts from a fixed point. It widens a range that has no width, because
    /// a meter would otherwise divide by zero.
    pub fn bounds_for(&self, config: &FieldConfig, data: Option<(f64, f64)>) -> (f64, f64) {
        let (low, high) = data.unwrap_or((0.0, 1.0));
        let (own_min, own_max) = self.limits_of_panel(config);
        let mut min = own_min.or(config.min).unwrap_or(low.min(0.0));
        let mut max = own_max.or(config.max).unwrap_or(high.max(0.0));
        if !min.is_finite() {
            min = 0.0;
        }
        if !max.is_finite() || max <= min {
            max = min + 1.0;
        }
        (min, max)
    }

    /// Returns the thresholds of the panel, or the thresholds of the column.
    pub fn thresholds_for<'b>(&'b self, config: &'b FieldConfig) -> &'b [Threshold] {
        if self.thresholds.is_empty() {
            &config.thresholds
        } else {
            self.thresholds
        }
    }

    /// Returns the colour of one value.
    ///
    /// The `data` argument holds the smallest and the largest value of the
    /// data of the column, as [`PanelOptions::bounds_for`] takes it. Only a
    /// gradient reads it.
    ///
    /// **A panel that states a gradient.** The method returns the colour of
    /// the gradient at the value. The gradient divides the range that
    /// [`PanelOptions::bounds_for`] returns: the `min` and the `max` of the
    /// panel, then of the column, then of `data`. The stated levels count
    /// bits where the panel shows bits. The gradient wins over each
    /// threshold, of the panel and of the column, because one rule decides
    /// the colour. The method returns `fallback` for a value that is not
    /// finite, which has no place in the range. ADR 0108 in
    /// `docs/contributor/adr` records the decision.
    ///
    /// **A panel that states no gradient.** The method returns the colour of
    /// the threshold that the value reaches. A gradient that
    /// [`Gradient::check`] rejects also takes this path. The `value` holds
    /// bytes when the column is a count of bytes. The thresholds of the panel
    /// hold bits when the panel shows bits, so the method compares them with
    /// the value times [`BITS_IN_A_BYTE`]. The thresholds of the column stay
    /// in bytes. The method returns `fallback` when the value reaches no
    /// threshold, and when the theme does not define the colour of the
    /// threshold.
    ///
    /// The method returns `fallback` for an identifier in both conditions,
    /// because a colour of a value means nothing for a name.
    pub fn color_for(
        &self,
        value: f64,
        config: &FieldConfig,
        data: Option<(f64, f64)>,
        theme: &Theme,
        fallback: Color,
    ) -> Color {
        if config.identifier {
            return fallback;
        }
        if let Some(gradient) = self.gradient_for(config, data) {
            return if value.is_finite() {
                terminal_color(gradient.color_at(value))
            } else {
                fallback
            };
        }
        let compared = if !self.thresholds.is_empty() && self.shows_bits(config) {
            value * BITS_IN_A_BYTE
        } else {
            value
        };
        Threshold::at(self.thresholds_for(config), compared)
            .and_then(|t| theme.threshold_color(&t.color))
            .unwrap_or(fallback)
    }

    /// Returns `true` when [`PanelOptions::color_for`] returns the colour of
    /// the gradient for this value.
    ///
    /// A panel whose number keeps the colour of the text under a threshold
    /// asks this question first. The method returns `false` for a panel with
    /// no gradient, for an identifier, and for a value that is not finite.
    pub fn colours_by_gradient(
        &self,
        value: f64,
        config: &FieldConfig,
        data: Option<(f64, f64)>,
    ) -> bool {
        !config.identifier && value.is_finite() && self.gradient_for(config, data).is_some()
    }

    /// Returns the gradient of the panel on the range of one column, or
    /// `None` when the panel states no gradient that it can use.
    fn gradient_for(&self, config: &FieldConfig, data: Option<(f64, f64)>) -> Option<AxisGradient> {
        let gradient = self.gradient?;
        let (min, max) = self.bounds_for(config, data);
        self.gradient_on(gradient, config, [min, max])
    }
}

/// One series, and the one number that a panel shows for it.
#[derive(Debug, Clone)]
pub(crate) struct Reduced<'a> {
    /// The name that the panel shows for the series.
    pub name: String,
    /// The one number.
    pub value: f64,
    /// The hints that the data source attached to the column.
    pub config: &'a FieldConfig,
}

/// Returns one number for each series in the frames.
///
/// The function reads every column of numbers, in the order of the frames. It
/// drops a column that holds no value that the step can use. A panel that shows
/// one number for each series calls this function.
pub(crate) fn reduce_frames(frames: &[Frame], reduce: Reduce) -> Vec<Reduced<'_>> {
    let mut out = Vec::new();
    for frame in frames {
        for field in frame.numeric_fields() {
            let values = field.values.as_f64().unwrap_or(&[]);
            let Some(value) = reduce.apply(values) else {
                continue;
            };
            out.push(Reduced {
                name: field.display_name(),
                value,
                config: &field.config,
            });
        }
    }
    out
}

/// Returns the smallest and the largest number across every series.
pub(crate) fn spread(series: &[Reduced<'_>]) -> Option<(f64, f64)> {
    series
        .iter()
        .map(|s| s.value)
        .filter(|v| v.is_finite())
        .fold(None, |acc, v| match acc {
            None => Some((v, v)),
            Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
        })
}

/// Returns the text that stands on each side of a title.
///
/// The function returns the text of the left side and the text of the right
/// side. It returns two empty texts when the title is empty, and when the
/// title with its padding does not fit in `inner` cells. `inner` is the width
/// of the top border, without the two corners of the panel. The title then has
/// no padding, and the panel cuts it as before.
///
/// The left text of the forms `corners` and `square`, and the left text that a dashboard states,
/// start with one cell of the border line. A left text that starts with a space
/// has no such cell.
pub(crate) fn title_padding_texts(
    title: &str,
    padding: &TitlePadding,
    inner: usize,
) -> (String, String) {
    let (left, right) = match padding {
        TitlePadding::None => return (String::new(), String::new()),
        TitlePadding::Space => (" ".to_string(), " ".to_string()),
        TitlePadding::Corners => (
            format!("{}{}", BORDER.horizontal_top, BORDER.top_right),
            BORDER.top_left.to_string(),
        ),
        TitlePadding::Square => (
            format!("{}{}", BORDER.horizontal_top, SQUARE.top_right),
            SQUARE.top_left.to_string(),
        ),
        TitlePadding::Text { left, right } => {
            let left = if left.starts_with(' ') {
                left.clone()
            } else {
                format!("{}{left}", BORDER.horizontal_top)
            };
            (left, right.clone())
        }
    };
    if title.is_empty() || cells_of(&left) + cells_of(title) + cells_of(&right) > inner {
        return (String::new(), String::new());
    }
    (left, right)
}

/// Returns the text that stands on each side of a legend in the top border.
///
/// The function returns the text before the legend and the text after it.
/// The legend stands at the right end of the border, so its padding mirrors
/// the padding of the title of [`title_padding_texts`]:
///
/// - The forms `none` and `space` take the same texts as the title.
/// - The forms `corners` and `square` put the corner of the right side of the
///   title before the legend. They put the corner of the left side and one
///   cell of the border line after it, so the border reads
///   `╭─╮cpu╭───╮■a 1╭─╮`.
/// - A dashboard that states two texts puts the left text before the legend
///   and the right text after it. One cell of the border line follows the
///   right text, unless that text ends with a space.
///
/// ADR 0159 in `docs/contributor/adr` records the rule.
pub(crate) fn legend_padding_texts(padding: &TitlePadding) -> (String, String) {
    match padding {
        TitlePadding::None => (String::new(), String::new()),
        TitlePadding::Space => (" ".to_string(), " ".to_string()),
        TitlePadding::Corners => (
            BORDER.top_right.to_string(),
            format!("{}{}", BORDER.top_left, BORDER.horizontal_top),
        ),
        TitlePadding::Square => (
            SQUARE.top_right.to_string(),
            format!("{}{}", SQUARE.top_left, BORDER.horizontal_top),
        ),
        TitlePadding::Text { left, right } => {
            let right = if right.ends_with(' ') {
                right.clone()
            } else {
                format!("{right}{}", BORDER.horizontal_top)
            };
            (left.clone(), right)
        }
    }
}

/// The characters of a plain border. The form `square` of the title padding
/// takes its two corners from this set.
const SQUARE: ratatui_core::symbols::border::Set<'static> = ratatui_core::symbols::border::PLAIN;

/// The characters of the border of a panel.
const BORDER: ratatui_core::symbols::border::Set<'static> = ratatui_core::symbols::border::ROUNDED;

/// Returns the text of the top border of a panel, as the panel draws it.
///
/// The function draws nothing. A test calls it with plain values, and a second
/// test holds it equal to the cells that [`panel_block`] draws. `width` is the width of the panel in cells. A title
/// that does not fit is cut at the right corner, with no mark.
#[cfg(test)]
fn top_border_text(title: &str, padding: &TitlePadding, width: usize) -> String {
    let inner = width.saturating_sub(2);
    let (left, right) = title_padding_texts(title, padding, inner);
    let mut text = String::new();
    let mut used = 0;
    for part in [left.as_str(), title, right.as_str()] {
        for c in part.chars() {
            let cells = cells_of(c.encode_utf8(&mut [0; 4]));
            if used + cells > inner {
                break;
            }
            text.push(c);
            used += cells;
        }
    }
    let mut line = String::from(BORDER.top_left);
    line.push_str(&text);
    for _ in used..inner {
        line.push_str(BORDER.horizontal_top);
    }
    line.push_str(BORDER.top_right);
    line
}

/// Returns the spans of one side of the padding of a title or of a legend in
/// the top border.
///
/// A space takes the style of the title. Each other character takes the style of
/// the border, so a corner stays part of the border.
pub(crate) fn padding_spans(text: String, border: Style, title: Style) -> Vec<Span<'static>> {
    text.chars()
        .map(|c| Span::styled(c.to_string(), if c == ' ' { title } else { border }))
        .collect()
}

/// Returns the border of a panel.
///
/// `width` is the width of the area of the panel, in cells. The border draws the
/// padding of the title that `theme` states, when the title and the padding fit.
pub(crate) fn panel_block<'a>(
    title: &'a str,
    theme: &Theme,
    focused: bool,
    width: u16,
) -> Block<'a> {
    let border = if focused {
        theme.border_focused
    } else {
        theme.border
    };
    let inner = usize::from(width).saturating_sub(2);
    let (left, right) = title_padding_texts(title, &theme.title_padding, inner);
    let mut spans = padding_spans(left, border, theme.title);
    spans.push(Span::styled(title, theme.title));
    spans.extend(padding_spans(right, border, theme.title));
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(Line::from(spans))
}

/// Returns the frames of the panel, or the text that stands in their place.
///
/// A panel draws the text when the data source has not answered, and when the
/// data source returned an error. The style comes with the text.
pub(crate) fn frames_or_message<'a>(
    data: PanelData<'a>,
    theme: &Theme,
) -> Result<&'a [Frame], (&'a str, Style)> {
    match data {
        PanelData::Loading => Err((LOADING, theme.muted)),
        PanelData::Error(text) => Err((text, theme.error)),
        PanelData::Frames(frames) => Ok(frames),
    }
}

/// Draws the border, and one line of text in the middle of the panel.
///
/// A panel uses this function when it has nothing else to draw.
pub(crate) fn render_message(
    block: Block<'_>,
    message: &str,
    style: Style,
    area: Rect,
    buf: &mut Buffer,
) {
    let inner = block.inner(area);
    block.render(area, buf);
    if inner.height == 0 || inner.width == 0 {
        return;
    }
    let y = inner.y + inner.height / 2;
    Line::from(Span::styled(message, style))
        .alignment(Alignment::Center)
        .render(
            Rect {
                y,
                height: 1,
                ..inner
            },
            buf,
        );
}

/// Returns the text that states the number of series that a panel dropped.
///
/// A panel that cannot draw every series states the number that it left out. A
/// reader then knows that the panel holds more. The function returns a whole
/// sentence when the width holds one. It returns a short form in a narrow
/// panel, because no sentence fits in eight cells. CLAUDE.md section 1.5
/// records the same reason for the other short labels of this crate.
///
/// Three panels show one number for each series, and all three call this
/// function. A reader therefore meets the same words everywhere.
pub(crate) fn dropped_text(dropped: usize, width: usize) -> String {
    let long = if dropped == 1 {
        "1 series does not fit.".to_string()
    } else {
        format!("{dropped} series do not fit.")
    };
    if long.chars().count() <= width {
        return long;
    }
    clip(&format!("+{dropped}"), width)
}

/// Returns the number of cells that a text takes on a terminal.
///
/// One character of a Chinese script or a Japanese script takes two cells. A
/// mark that a writer adds to a letter takes no cell of its own. A count of the
/// characters is therefore not a count of the cells.
pub(crate) fn cells_of(text: &str) -> usize {
    Span::raw(text).width()
}

/// Returns the text, cut to `width` cells.
///
/// The function counts cells, and it does not count characters. A name of a
/// Chinese script that passes a count of characters still holds too many cells
/// for the row. A [`Line`] that does not fit its area drops the end of the
/// text, and it marks nothing. Two names that differ would then draw one
/// picture.
///
/// The function puts one full stop at the end of a text that it cut. A reader
/// therefore sees that the name goes on.
pub(crate) fn clip(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if cells_of(text) <= width {
        return text.to_string();
    }
    if width == 1 {
        return ".".to_string();
    }
    // The full stop takes the last cell. The name takes the cells that remain.
    let room = width - 1;
    let mut kept = String::new();
    for c in text.chars() {
        kept.push(c);
        if cells_of(&kept) > room {
            kept.pop();
            break;
        }
    }
    kept.push('.');
    kept
}

/// Returns the colour of the first cell of a text in a buffer of a test.
///
/// The function finds the text as a whole number: the cell before it and the
/// cell after it hold no digit and no decimal point. A search for `11`
/// therefore does not find `111`. It returns `None` when no row holds the
/// text.
#[cfg(test)]
pub(crate) fn colour_of(buf: &Buffer, text: &str) -> Option<Color> {
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let part_of_a_number = |x: u16, y: u16| {
        buf[(x, y)]
            .symbol()
            .chars()
            .any(|c| c.is_ascii_digit() || c == '.')
    };
    let area = buf.area;
    let count = u16::try_from(wanted.len()).ok()?;
    for y in area.y..area.bottom() {
        for x in area.x..area.right().saturating_sub(count.saturating_sub(1)) {
            let found = (0..count).all(|k| buf[(x + k, y)].symbol() == wanted[usize::from(k)]);
            let before = x > area.x && part_of_a_number(x - 1, y);
            let after = x + count < area.right() && part_of_a_number(x + count, y);
            if found && !before && !after {
                return Some(buf[(x, y)].fg);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::{Field, Frame};

    fn config() -> FieldConfig {
        FieldConfig {
            unit: Some("bytes".into()),
            decimals: Some(2),
            min: Some(1.0),
            max: Some(9.0),
            thresholds: vec![Threshold {
                value: 5.0,
                color: "critical".into(),
            }],
            ..Default::default()
        }
    }

    #[test]
    fn the_panel_wins_over_the_column_configuration() {
        let options = PanelOptions {
            unit: Some("percent"),
            decimals: Some(0),
            min: Some(0.0),
            max: Some(100.0),
            ..Default::default()
        };
        let config = config();
        assert_eq!(options.unit_for(&config), Some("percent"));
        assert_eq!(options.decimals_for(&config), Some(0));
        assert_eq!(options.bounds_for(&config, None), (0.0, 100.0));
        assert_eq!(options.text(42.4, &config), "42%");
    }

    #[test]
    fn the_column_configuration_serves_a_panel_that_states_nothing() {
        let options = PanelOptions::default();
        let config = config();
        assert_eq!(options.unit_for(&config), Some("bytes"));
        assert_eq!(options.decimals_for(&config), Some(2));
        assert_eq!(options.bounds_for(&config, None), (1.0, 9.0));
    }

    #[test]
    fn the_panel_wins_over_the_column_for_the_scale_and_the_short_form() {
        let column = FieldConfig {
            scale: Some(Scale::Si),
            short: Some(true),
            ..config()
        };
        let panel = PanelOptions {
            scale: Some(Scale::Iec),
            short: Some(false),
            ..Default::default()
        };
        assert_eq!(panel.scale_for(&column), Scale::Iec);
        assert!(!panel.short_for(&column));
        assert_eq!(panel.text(1_536.0, &column), "1.50KiB");
    }

    #[test]
    fn the_column_serves_a_panel_that_states_no_scale_and_no_short_form() {
        let column = FieldConfig {
            scale: Some(Scale::Si),
            short: Some(true),
            ..config()
        };
        let options = PanelOptions::default();
        assert_eq!(options.scale_for(&column), Scale::Si);
        assert!(options.short_for(&column));
        assert_eq!(options.text(1_500.0, &column), "1.50K");
    }

    #[test]
    fn a_panel_and_a_column_that_state_nothing_take_the_iec_scale_and_the_long_form() {
        let options = PanelOptions::default();
        let column = config();
        assert_eq!(options.scale_for(&column), Scale::Iec);
        assert!(!options.short_for(&column));
        assert_eq!(options.text(1_536.0, &column), "1.50KiB");
    }

    #[test]
    fn the_panel_can_state_one_field_and_leave_the_other_to_the_column() {
        let column = FieldConfig {
            short: Some(true),
            ..config()
        };
        let options = PanelOptions {
            scale: Some(Scale::Si),
            ..Default::default()
        };
        assert_eq!(options.text(1_500.0, &column), "1.50K");
    }

    #[test]
    fn format_for_resolves_the_four_fields() {
        let column = FieldConfig {
            short: Some(true),
            ..config()
        };
        let options = PanelOptions {
            unit: Some("bytes/s"),
            scale: Some(Scale::Si),
            ..Default::default()
        };
        assert_eq!(
            options.format_for(&column),
            NumberFormat {
                unit: Some("bytes/s"),
                decimals: Some(2),
                scale: Scale::Si,
                short: true,
                bits: false,
            }
        );
    }

    #[test]
    fn the_panel_wins_over_the_column_for_the_bits_field_in_both_directions() {
        let column = |bits| FieldConfig { bits, ..config() };
        let panel = |bits| PanelOptions {
            bits,
            ..Default::default()
        };
        assert!(!panel(Some(false)).bits_for(&column(Some(true))));
        assert!(panel(Some(true)).bits_for(&column(Some(false))));
        assert!(panel(None).bits_for(&column(Some(true))));
        assert!(!panel(None).bits_for(&column(Some(false))));
        assert!(!panel(None).bits_for(&column(None)));
        assert!(panel(Some(true)).bits_for(&column(None)));
    }

    #[test]
    fn format_for_fills_the_bits_field() {
        let column = FieldConfig {
            bits: Some(true),
            ..config()
        };
        let options = PanelOptions::default();
        assert!(options.format_for(&column).bits);
        let off = PanelOptions {
            bits: Some(false),
            ..Default::default()
        };
        assert!(!off.format_for(&column).bits);
        assert!(!options.format_for(&config()).bits);
    }

    #[test]
    fn text_writes_a_count_of_bytes_in_bits_when_the_panel_asks() {
        let options = PanelOptions {
            unit: Some("bytes/s"),
            scale: Some(Scale::Si),
            bits: Some(true),
            ..Default::default()
        };
        let column = FieldConfig {
            decimals: None,
            ..config()
        };
        assert_eq!(options.text(12_500_000.0, &column), "100Mbit/s");
    }

    #[test]
    fn text_ignores_the_bits_field_for_an_identifier() {
        let options = PanelOptions {
            unit: Some("bytes"),
            bits: Some(true),
            ..Default::default()
        };
        let column = FieldConfig {
            bits: Some(true),
            ..identifier_config()
        };
        assert_eq!(options.text(1_234_567.0, &column), "1234567");
    }

    #[test]
    fn bounds_for_divides_the_limits_of_the_panel_by_8_when_the_panel_shows_bits() {
        let options = PanelOptions {
            bits: Some(true),
            min: Some(80.0),
            max: Some(800.0),
            ..Default::default()
        };
        // The limits of the column stay in bytes, and the panel wins.
        assert_eq!(options.bounds_for(&config(), None), (10.0, 100.0));
        let off = PanelOptions {
            bits: Some(false),
            ..options
        };
        assert_eq!(off.bounds_for(&config(), None), (80.0, 800.0));
    }

    #[test]
    fn bounds_for_leaves_the_limits_of_the_column_in_bytes_when_the_panel_shows_bits() {
        let options = PanelOptions {
            bits: Some(true),
            ..Default::default()
        };
        assert_eq!(options.bounds_for(&config(), None), (1.0, 9.0));
        let column = FieldConfig {
            bits: Some(true),
            ..config()
        };
        let plain = PanelOptions::default();
        assert_eq!(plain.bounds_for(&column, None), (1.0, 9.0));
    }

    #[test]
    fn bounds_for_divides_the_limit_of_the_panel_only_for_a_count_of_bytes() {
        let options = PanelOptions {
            bits: Some(true),
            unit: Some("percent"),
            max: Some(80.0),
            ..Default::default()
        };
        assert_eq!(
            options.bounds_for(&FieldConfig::default(), None),
            (0.0, 80.0)
        );
        let bytes = PanelOptions {
            unit: Some("bytes"),
            ..options
        };
        // The same limit of the panel divides by 8 for a count of bytes, and
        // it stays as it is for an identifier.
        assert_eq!(bytes.bounds_for(&FieldConfig::default(), None).1, 10.0);
        assert_eq!(bytes.bounds_for(&identifier_config(), None).1, 80.0);
    }

    #[test]
    fn color_for_compares_a_threshold_of_the_panel_with_the_number_in_bits() {
        let theme = Theme::default();
        let list = [Threshold {
            value: 80.0,
            color: "warning".into(),
        }];
        let options = PanelOptions {
            bits: Some(true),
            thresholds: &list,
            ..Default::default()
        };
        // The value holds bytes. 10 bytes are 80 bits, and 9 bytes are 72 bits.
        assert_eq!(
            options.color_for(10.0, &config(), None, &theme, Color::Cyan),
            theme.warning
        );
        assert_eq!(
            options.color_for(9.0, &config(), None, &theme, Color::Cyan),
            Color::Cyan
        );
        let bytes = PanelOptions {
            bits: Some(false),
            ..options
        };
        assert_eq!(
            bytes.color_for(10.0, &config(), None, &theme, Color::Cyan),
            Color::Cyan
        );
    }

    #[test]
    fn color_for_compares_a_threshold_of_the_column_with_the_number_in_bytes() {
        let theme = Theme::default();
        let options = PanelOptions {
            bits: Some(true),
            ..Default::default()
        };
        // The threshold of the column is 5.0 bytes. The value 5.0 reaches it,
        // and the value 4.0 does not, although 4.0 bytes are 32 bits.
        assert_eq!(
            options.color_for(5.0, &config(), None, &theme, Color::Cyan),
            theme.critical
        );
        assert_eq!(
            options.color_for(4.0, &config(), None, &theme, Color::Cyan),
            Color::Cyan
        );
    }

    #[test]
    fn color_for_reads_the_threshold_of_the_panel_in_bytes_for_a_unit_without_bytes() {
        let theme = Theme::default();
        let list = [Threshold {
            value: 80.0,
            color: "warning".into(),
        }];
        let options = PanelOptions {
            unit: Some("percent"),
            bits: Some(true),
            thresholds: &list,
            ..Default::default()
        };
        assert_eq!(
            options.color_for(10.0, &FieldConfig::default(), None, &theme, Color::Cyan),
            Color::Cyan
        );
        assert_eq!(
            options.color_for(80.0, &FieldConfig::default(), None, &theme, Color::Cyan),
            theme.warning
        );
    }

    #[test]
    fn from_panel_reads_the_bits_field() {
        let text = r#"
title = "board"
[[panel]]
title = "net"
kind = "stat"
unit = "bytes/s"
bits = true
grid = { x = 0, y = 0, w = 6, h = 4 }
"#;
        let dashboard = thunderbox_core::Dashboard::from_toml(text).unwrap();
        let options = PanelOptions::from_panel(&dashboard.panels[0]);
        assert_eq!(options.bits, Some(true));
    }

    #[test]
    fn from_panel_reads_the_scale_and_the_short_form() {
        let text = r#"
title = "board"
[[panel]]
title = "net"
kind = "stat"
unit = "bytes/s"
scale = "si"
short = true
grid = { x = 0, y = 0, w = 6, h = 4 }
"#;
        let dashboard = thunderbox_core::Dashboard::from_toml(text).unwrap();
        let options = PanelOptions::from_panel(&dashboard.panels[0]);
        assert_eq!(options.scale, Some(Scale::Si));
        assert_eq!(options.short, Some(true));
    }

    #[test]
    fn text_ignores_the_scale_and_the_short_form_for_an_identifier() {
        let options = PanelOptions {
            unit: Some("bytes"),
            scale: Some(Scale::Iec),
            short: Some(true),
            ..Default::default()
        };
        assert_eq!(options.text(1_234_567.0, &identifier_config()), "1234567");
    }

    #[test]
    fn bounds_for_reads_the_data_when_nothing_else_states_a_range() {
        let options = PanelOptions::default();
        let empty = FieldConfig::default();
        assert_eq!(options.bounds_for(&empty, Some((10.0, 40.0))), (0.0, 40.0));
        assert_eq!(
            options.bounds_for(&empty, Some((-30.0, -10.0))),
            (-30.0, 0.0)
        );
    }

    #[test]
    fn bounds_for_widens_a_range_that_has_no_width() {
        let options = PanelOptions::default();
        let empty = FieldConfig::default();
        let (min, max) = options.bounds_for(&empty, Some((7.0, 7.0)));
        assert!(max > min, "A meter would divide by zero. {min} {max}");
        let (min, max) = options.bounds_for(&empty, None);
        assert!(max > min, "{min} {max}");
    }

    #[test]
    fn bounds_for_repairs_a_value_that_is_not_finite() {
        let options = PanelOptions {
            min: Some(f64::NAN),
            max: Some(f64::INFINITY),
            ..Default::default()
        };
        let (min, max) = options.bounds_for(&FieldConfig::default(), None);
        assert!(min.is_finite() && max.is_finite() && max > min);
    }

    #[test]
    fn color_for_reads_the_thresholds_of_the_panel_first() {
        let theme = Theme::default();
        let list = [Threshold {
            value: 90.0,
            color: "warning".into(),
        }];
        let options = PanelOptions {
            thresholds: &list,
            ..Default::default()
        };
        let config = config();
        // The column would call 6.0 critical. The panel wins, and 6.0 reaches
        // no threshold of the panel.
        assert_eq!(
            options.color_for(6.0, &config, None, &theme, Color::Cyan),
            Color::Cyan
        );
        assert_eq!(
            options.color_for(95.0, &config, None, &theme, Color::Cyan),
            theme.warning
        );
    }

    #[test]
    fn color_for_reads_the_thresholds_of_the_column_when_the_panel_has_none() {
        let theme = Theme::default();
        let options = PanelOptions::default();
        assert_eq!(
            options.color_for(6.0, &config(), None, &theme, Color::Cyan),
            theme.critical
        );
    }

    #[test]
    fn color_for_returns_the_fallback_for_a_colour_that_the_theme_does_not_define() {
        let theme = Theme::default();
        let list = [Threshold {
            value: 0.0,
            color: "mauve".into(),
        }];
        let options = PanelOptions {
            thresholds: &list,
            ..Default::default()
        };
        let empty = FieldConfig::default();
        assert_eq!(
            options.color_for(1.0, &empty, None, &theme, Color::Green),
            Color::Green
        );
    }

    fn frames() -> Vec<Frame> {
        vec![Frame::named(
            "f",
            vec![
                Field::time("time", vec![0, 1000, 2000]),
                Field::f64("a", vec![Some(1.0), Some(5.0), Some(3.0)]),
                Field::f64("b", vec![None, None, None]),
                Field::f64("c", vec![Some(8.0)]),
            ],
        )]
    }

    #[test]
    fn reduce_frames_returns_one_number_for_each_series() {
        let f = frames();
        let out = reduce_frames(&f, Reduce::Last);
        assert_eq!(out.len(), 2, "The column of holes must not appear.");
        assert_eq!(out[0].name, "a");
        assert_eq!(out[0].value, 3.0);
        assert_eq!(out[1].value, 8.0);
    }

    #[test]
    fn reduce_frames_reads_the_step_that_the_caller_names() {
        let f = frames();
        let out = reduce_frames(&f, Reduce::Max);
        assert_eq!(out[0].value, 5.0);
    }

    #[test]
    fn reduce_frames_returns_nothing_for_frames_that_hold_no_number() {
        assert!(reduce_frames(&[], Reduce::Last).is_empty());
        let f = vec![Frame::new(vec![Field::time("time", vec![0])])];
        assert!(reduce_frames(&f, Reduce::Last).is_empty());
    }

    #[test]
    fn spread_returns_the_smallest_and_the_largest_number() {
        let f = frames();
        let out = reduce_frames(&f, Reduce::Last);
        assert_eq!(spread(&out), Some((3.0, 8.0)));
        assert_eq!(spread(&[]), None);
    }

    #[test]
    fn dropped_text_states_the_number_as_a_whole_sentence() {
        assert_eq!(dropped_text(1, 30), "1 series does not fit.");
        assert_eq!(dropped_text(4, 30), "4 series do not fit.");
        assert_eq!(dropped_text(4, 20), "4 series do not fit.");
    }

    #[test]
    fn dropped_text_returns_a_short_form_in_a_narrow_panel() {
        assert_eq!(dropped_text(4, 19), "+4");
        assert_eq!(dropped_text(12, 3), "+12");
        assert_eq!(dropped_text(12, 2), "+.");
        assert_eq!(dropped_text(4, 0), "");
    }

    #[test]
    fn cells_of_counts_the_cells_and_not_the_characters() {
        assert_eq!(cells_of("cpu"), 3);
        // Each of these characters takes two cells on a terminal.
        assert_eq!(cells_of("中央処理"), 8);
        assert_eq!(cells_of(""), 0);
    }

    #[test]
    fn clip_cuts_a_name_by_the_cells_that_it_takes() {
        let name = "中央処理装置";
        assert_eq!(cells_of(name), 12);
        assert_eq!(clip(name, 8), "中央処.");
        assert_eq!(clip("中央", 4), "中央");
        assert_eq!(clip("中央", 3), "中.");
        assert_eq!(clip("中", 1), ".");
        assert_eq!(clip("中", 0), "");
    }

    #[test]
    fn clip_never_returns_a_text_that_is_wider_than_the_width() {
        for text in ["cpu", "throughput", "中央処理装置", "a中b央c", ""] {
            for width in 0..14 {
                let out = clip(text, width);
                assert!(
                    cells_of(&out) <= width,
                    "The text {out:?} takes more than {width} cells."
                );
            }
        }
    }

    #[test]
    fn clip_keeps_a_text_that_fits() {
        assert_eq!(clip("cpu", 3), "cpu");
        assert_eq!(clip("cpu", 8), "cpu");
    }

    #[test]
    fn clip_marks_a_text_that_it_cut() {
        assert_eq!(clip("throughput", 5), "thro.");
        assert_eq!(clip("throughput", 1), ".");
        assert_eq!(clip("throughput", 0), "");
    }

    /// A panel of two cells holds a border and nothing else. Every panel of
    /// this crate draws nothing at such a size, and a caller reads this
    /// function before it gives that size to a panel.
    #[test]
    fn a_panel_under_three_cells_holds_no_cell_for_its_data() {
        assert!(
            draws_a_panel(Size::new(3, 3)),
            "A panel of 3 by 3 cells holds one cell for its data."
        );
        assert!(
            !draws_a_panel(Size::new(2, 20)),
            "A panel of 2 cells wide holds no cell for its data."
        );
        assert!(
            !draws_a_panel(Size::new(20, 2)),
            "A panel of 2 cells high holds no cell for its data."
        );
        assert!(
            !draws_a_panel(Size::new(0, 0)),
            "A panel of no cell holds no cell for its data."
        );
    }

    /// Returns the configuration of a column of identifiers.
    fn identifier_config() -> FieldConfig {
        FieldConfig {
            decimals: None,
            identifier: true,
            ..config()
        }
    }

    #[test]
    fn text_writes_every_digit_of_an_identifier_under_a_panel_that_states_a_unit() {
        let options = PanelOptions {
            unit: Some("bytes"),
            decimals: Some(2),
            ..Default::default()
        };
        assert_eq!(options.text(1234.0, &identifier_config()), "1234");
        assert_eq!(options.text(1_234_567.0, &identifier_config()), "1234567");
    }

    #[test]
    fn text_applies_the_decimals_of_the_column_to_an_identifier_and_not_those_of_the_panel() {
        let options = PanelOptions {
            decimals: Some(0),
            ..Default::default()
        };
        let stated = FieldConfig {
            decimals: Some(2),
            ..identifier_config()
        };
        assert_eq!(options.text(1234.0, &stated), "1234.00");
        assert_eq!(options.text(1234.0, &identifier_config()), "1234");
    }

    #[test]
    fn color_for_returns_the_fallback_for_an_identifier_that_reaches_a_threshold() {
        let theme = Theme::default();
        let fallback = Color::Rgb(1, 2, 3);
        let list = [Threshold {
            value: 5.0,
            color: "critical".into(),
        }];
        let options = PanelOptions {
            thresholds: &list,
            ..Default::default()
        };
        assert_eq!(
            options.color_for(9.0, &config(), None, &theme, fallback),
            theme.critical,
            "A measure that reaches the threshold takes its colour."
        );
        assert_eq!(
            options.color_for(9.0, &identifier_config(), None, &theme, fallback),
            fallback,
            "An identifier takes no threshold."
        );
    }

    #[test]
    fn reduce_frames_never_reduces_an_identifier() {
        let frames = vec![Frame::new(vec![
            Field::f64("pid", vec![Some(7.0)]).with_config(identifier_config()),
            Field::f64("cpu", vec![Some(3.0)]),
        ])];
        let out = reduce_frames(&frames, Reduce::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "cpu");
    }

    /// Returns the colour of `value` under a gradient, for a panel whose range
    /// is 0 to 90 and a column that states nothing.
    fn gradient_colour(gradient: &Gradient, value: f64) -> Color {
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(90.0),
            gradient: Some(gradient),
            ..Default::default()
        };
        options.color_for(
            value,
            &FieldConfig::default(),
            None,
            &Theme::default(),
            Color::Cyan,
        )
    }

    #[test]
    fn color_for_divides_the_range_of_the_panel_into_equal_parts_for_a_gradient() {
        let gradient = Gradient::default();
        for (value, want) in [
            (0.0, Color::Green),
            (29.9, Color::Green),
            (45.0, Color::Yellow),
            (59.9, Color::Yellow),
            (75.0, Color::Red),
            (90.0, Color::Red),
        ] {
            assert_eq!(
                gradient_colour(&gradient, value),
                want,
                "The value {value}."
            );
        }
    }

    #[test]
    fn color_for_gives_a_value_on_a_level_the_colour_above_that_level() {
        let gradient = Gradient::default();
        assert_eq!(gradient_colour(&gradient, 30.0), Color::Yellow);
        assert_eq!(gradient_colour(&gradient, 60.0), Color::Red);
    }

    #[test]
    fn color_for_gives_a_value_outside_the_range_the_colour_of_the_nearest_end() {
        let gradient = Gradient::default();
        assert_eq!(gradient_colour(&gradient, -5.0), Color::Green);
        assert_eq!(gradient_colour(&gradient, 500.0), Color::Red);
    }

    #[test]
    fn color_for_reads_the_levels_that_a_gradient_states() {
        let gradient = Gradient {
            levels: vec![10.0, 80.0],
            ..Gradient::default()
        };
        assert_eq!(gradient_colour(&gradient, 9.0), Color::Green);
        assert_eq!(gradient_colour(&gradient, 10.0), Color::Yellow);
        assert_eq!(gradient_colour(&gradient, 79.0), Color::Yellow);
        assert_eq!(gradient_colour(&gradient, 80.0), Color::Red);
    }

    #[test]
    fn color_for_reads_the_colours_that_a_gradient_states() {
        let gradient = Gradient {
            colors: vec!["blue".into(), "#ff8800".into()],
            ..Gradient::default()
        };
        assert_eq!(gradient_colour(&gradient, 10.0), Color::Blue);
        assert_eq!(gradient_colour(&gradient, 80.0), Color::Rgb(255, 136, 0));
    }

    #[test]
    fn color_for_mixes_two_colours_of_a_blend_between_their_anchors() {
        let gradient = Gradient {
            blend: true,
            ..Gradient::default()
        };
        // The anchors of the three colours are 15, 45, and 75.
        assert_eq!(gradient_colour(&gradient, 15.0), Color::Rgb(0, 205, 0));
        assert_eq!(gradient_colour(&gradient, 45.0), Color::Rgb(205, 205, 0));
        assert_eq!(gradient_colour(&gradient, 75.0), Color::Rgb(205, 0, 0));
        let between = gradient_colour(&gradient, 30.0);
        assert_ne!(between, Color::Rgb(0, 205, 0));
        assert_ne!(between, Color::Rgb(205, 205, 0));
        assert!(matches!(between, Color::Rgb(_, 205, 0)), "{between:?}");
    }

    #[test]
    fn color_for_reads_the_range_of_the_panel_then_of_the_column_then_of_the_data() {
        let gradient = Gradient::default();
        let theme = Theme::default();
        let column = FieldConfig {
            min: Some(0.0),
            max: Some(9.0),
            ..Default::default()
        };
        let panel = PanelOptions {
            min: Some(0.0),
            max: Some(900.0),
            gradient: Some(&gradient),
            ..Default::default()
        };
        // The panel states 0 to 900, so 8 is low. The column states 0 to 9.
        assert_eq!(
            panel.color_for(8.0, &column, Some((0.0, 30.0)), &theme, Color::Cyan),
            Color::Green
        );
        let plain = PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        };
        // The column states 0 to 9, so 8 is high.
        assert_eq!(
            plain.color_for(8.0, &column, Some((0.0, 30.0)), &theme, Color::Cyan),
            Color::Red
        );
        // No limit is stated, so the data gives 0 to 30, and 8 is low.
        let empty = FieldConfig::default();
        assert_eq!(
            plain.color_for(8.0, &empty, Some((2.0, 30.0)), &theme, Color::Cyan),
            Color::Green
        );
        assert_eq!(
            plain.color_for(25.0, &empty, Some((2.0, 30.0)), &theme, Color::Cyan),
            Color::Red
        );
    }

    #[test]
    fn color_for_reads_the_levels_of_a_gradient_in_bits_on_a_panel_that_shows_bits() {
        let gradient = Gradient {
            levels: vec![400.0, 800.0],
            ..Gradient::default()
        };
        let theme = Theme::default();
        let options = |bits| PanelOptions {
            unit: Some("bytes/s"),
            bits: Some(bits),
            gradient: Some(&gradient),
            ..Default::default()
        };
        let column = FieldConfig::default();
        // The value holds bytes. 60 bytes are 480 bits, which is above the
        // first level of 400 bits.
        assert_eq!(
            options(true).color_for(60.0, &column, None, &theme, Color::Cyan),
            Color::Yellow
        );
        assert_eq!(
            options(true).color_for(100.0, &column, None, &theme, Color::Cyan),
            Color::Red
        );
        // The same levels count bytes on a panel that shows bytes.
        assert_eq!(
            options(false).color_for(60.0, &column, None, &theme, Color::Cyan),
            Color::Green
        );
    }

    #[test]
    fn color_for_with_no_gradient_returns_the_colour_of_the_threshold() {
        let theme = Theme::default();
        let options = PanelOptions::default();
        // The column of `config` states one threshold at 5.
        assert_eq!(
            options.color_for(6.0, &config(), Some((0.0, 9.0)), &theme, Color::Cyan),
            theme.critical
        );
        assert_eq!(
            options.color_for(4.0, &config(), Some((0.0, 9.0)), &theme, Color::Cyan),
            Color::Cyan
        );
    }

    #[test]
    fn a_gradient_of_the_panel_wins_over_the_thresholds_of_the_column() {
        let gradient = Gradient::default();
        let theme = Theme::default();
        let options = PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        };
        // The column states the range 1 to 9, and one threshold at 5. The
        // value 2 reaches no threshold, and the value 6 reaches it.
        assert_eq!(
            options.color_for(2.0, &config(), None, &theme, Color::Cyan),
            Color::Green
        );
        assert_eq!(
            options.color_for(6.0, &config(), None, &theme, Color::Cyan),
            Color::Yellow
        );
        assert_eq!(
            options.color_for(8.5, &config(), None, &theme, Color::Cyan),
            Color::Red
        );
    }

    #[test]
    fn a_gradient_wins_over_the_thresholds_of_the_panel_in_a_program_that_states_both() {
        let gradient = Gradient::default();
        let theme = Theme::default();
        let list = [Threshold {
            value: 1.0,
            color: "warning".into(),
        }];
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(90.0),
            thresholds: &list,
            gradient: Some(&gradient),
            ..Default::default()
        };
        assert_eq!(
            options.color_for(80.0, &FieldConfig::default(), None, &theme, Color::Cyan),
            Color::Red
        );
    }

    #[test]
    fn color_for_returns_the_fallback_for_an_identifier_under_a_gradient() {
        let gradient = Gradient::default();
        let options = PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        };
        let fallback = Color::Rgb(1, 2, 3);
        assert_eq!(
            options.color_for(8.0, &identifier_config(), None, &Theme::default(), fallback),
            fallback
        );
    }

    #[test]
    fn color_for_returns_the_fallback_for_a_value_that_is_not_finite_under_a_gradient() {
        let gradient = Gradient::default();
        let fallback = Color::Rgb(1, 2, 3);
        let options = PanelOptions {
            min: Some(0.0),
            max: Some(90.0),
            gradient: Some(&gradient),
            ..Default::default()
        };
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(
                options.color_for(
                    value,
                    &FieldConfig::default(),
                    None,
                    &Theme::default(),
                    fallback
                ),
                fallback,
                "The value {value}."
            );
        }
    }

    #[test]
    fn a_gradient_that_the_check_rejects_leaves_the_colour_of_the_threshold() {
        let gradient = Gradient {
            colors: vec!["green".into()],
            ..Gradient::default()
        };
        let theme = Theme::default();
        let options = PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        };
        assert_eq!(
            options.color_for(6.0, &config(), None, &theme, Color::Cyan),
            theme.critical
        );
    }

    #[test]
    fn from_panel_reads_the_gradient_field() {
        let text = r#"
title = "board"
[[panel]]
title = "load"
kind = "bargauge"
gradient = true
grid = { x = 0, y = 0, w = 6, h = 4 }
"#;
        let dashboard = thunderbox_core::Dashboard::from_toml(text).unwrap();
        let options = PanelOptions::from_panel(&dashboard.panels[0]);
        assert_eq!(options.gradient, Some(&Gradient::default()));
        let plain = text.replace("gradient = true\n", "");
        let dashboard = thunderbox_core::Dashboard::from_toml(&plain).unwrap();
        assert_eq!(
            PanelOptions::from_panel(&dashboard.panels[0]).gradient,
            None
        );
    }

    #[test]
    fn colours_by_gradient_is_true_for_a_finite_number_under_a_gradient_only() {
        let gradient = Gradient::default();
        let with = PanelOptions {
            min: Some(0.0),
            max: Some(90.0),
            gradient: Some(&gradient),
            ..Default::default()
        };
        let none = PanelOptions::default();
        let plain = FieldConfig::default();
        let identifier = FieldConfig {
            identifier: true,
            ..Default::default()
        };
        assert!(with.colours_by_gradient(40.0, &plain, None));
        assert!(!with.colours_by_gradient(f64::NAN, &plain, None));
        assert!(!with.colours_by_gradient(40.0, &identifier, None));
        assert!(!none.colours_by_gradient(40.0, &plain, None));
    }

    /// Returns the padding that a dashboard states with two texts.
    fn text(left: &str, right: &str) -> TitlePadding {
        TitlePadding::Text {
            left: left.to_string(),
            right: right.to_string(),
        }
    }

    #[test]
    fn the_text_of_the_top_border_is_the_text_that_panel_block_draws() {
        let theme = Theme::default();
        for padding in [
            TitlePadding::None,
            TitlePadding::Space,
            TitlePadding::Corners,
            TitlePadding::Square,
            text("┤ ", " ├"),
            text(" ┤", "├ "),
        ] {
            for title in ["", "cpu", "cpuabcdefg", "a"] {
                for width in 2..30_u16 {
                    let theme = Theme {
                        title_padding: padding.clone(),
                        ..theme.clone()
                    };
                    let area = Rect::new(0, 0, width, 3);
                    let mut buf = Buffer::empty(area);
                    panel_block(title, &theme, false, width).render(area, &mut buf);
                    let drawn: String = (0..width).map(|x| buf[(x, 0)].symbol()).collect();
                    assert_eq!(
                        drawn,
                        top_border_text(title, &padding, usize::from(width)),
                        "{title:?} {padding:?} {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_form_none_draws_the_title_next_to_the_corner() {
        assert_eq!(
            top_border_text("cpu", &TitlePadding::None, 12),
            "╭cpu───────╮"
        );
    }

    #[test]
    fn the_form_space_puts_one_space_on_each_side_of_the_title() {
        assert_eq!(
            top_border_text("cpu", &TitlePadding::Space, 12),
            "╭ cpu ─────╮"
        );
    }

    #[test]
    fn the_form_corners_steps_the_border_round_the_title() {
        assert_eq!(
            top_border_text("cpu", &TitlePadding::Corners, 12),
            "╭─╮cpu╭────╮"
        );
    }

    #[test]
    fn the_form_square_puts_a_square_corner_on_each_side_of_the_title() {
        assert_eq!(
            top_border_text("cpu", &TitlePadding::Square, 12),
            "╭─┐cpu┌────╮"
        );
    }

    #[test]
    fn the_form_corners_still_draws_the_round_corners() {
        let text = top_border_text("cpu", &TitlePadding::Corners, 12);
        assert!(text.contains("╮cpu╭"), "{text}");
    }

    #[test]
    fn the_form_square_follows_the_fit_rule_of_the_form_corners() {
        assert_eq!(
            top_border_text("cpuabc", &TitlePadding::Square, 9),
            "╭cpuabc─╮"
        );
        assert_eq!(top_border_text("cpu", &TitlePadding::Square, 8), "╭─┐cpu┌╮");
        assert_eq!(top_border_text("", &TitlePadding::Square, 6), "╭────╮");
    }

    #[test]
    fn a_stated_text_keeps_one_cell_of_the_border_before_it() {
        assert_eq!(
            top_border_text("cpu", &text("┤ ", " ├"), 12),
            "╭─┤ cpu ├──╮"
        );
    }

    #[test]
    fn a_stated_text_that_starts_with_a_space_keeps_no_cell_of_the_border() {
        assert_eq!(
            top_border_text("cpu", &text(" ┤", "├ "), 12),
            "╭ ┤cpu├ ───╮"
        );
    }

    #[test]
    fn a_title_that_fits_only_with_no_padding_draws_no_padding() {
        // The corners need 9 cells, the spaces need 8, and the border holds 7.
        assert_eq!(
            top_border_text("cpuabc", &TitlePadding::Corners, 9),
            "╭cpuabc─╮"
        );
        assert_eq!(
            top_border_text("cpuabc", &TitlePadding::Space, 9),
            "╭cpuabc─╮"
        );
    }

    #[test]
    fn a_title_that_fits_with_the_padding_exactly_keeps_the_padding() {
        assert_eq!(
            top_border_text("cpu", &TitlePadding::Corners, 8),
            "╭─╮cpu╭╮"
        );
    }

    #[test]
    fn a_title_that_fits_in_no_form_is_cut_as_before() {
        for padding in [
            TitlePadding::None,
            TitlePadding::Space,
            TitlePadding::Corners,
        ] {
            assert_eq!(top_border_text("cpuabcdefg", &padding, 8), "╭cpuabc╮");
        }
    }

    #[test]
    fn an_empty_title_takes_no_padding() {
        for padding in [TitlePadding::Space, TitlePadding::Corners, text("┤ ", " ├")] {
            assert_eq!(top_border_text("", &padding, 6), "╭────╮");
        }
    }

    #[test]
    fn the_width_of_the_title_counts_cells_and_not_characters() {
        // The title takes 4 cells and holds 2 characters.
        assert_eq!(
            top_border_text("中央", &TitlePadding::Corners, 11),
            "╭─╮中央╭──╮"
        );
        // The corners need 9 cells, and the border holds 7.
        assert_eq!(
            top_border_text("中央処", &TitlePadding::Corners, 9),
            "╭中央処─╮"
        );
    }

    #[test]
    fn the_text_of_the_top_border_is_as_wide_as_the_panel() {
        for width in 2..30 {
            for padding in [
                TitlePadding::None,
                TitlePadding::Space,
                TitlePadding::Corners,
            ] {
                for title in ["", "cpu", "中央処理"] {
                    assert_eq!(
                        cells_of(&top_border_text(title, &padding, width)),
                        width,
                        "{title:?} {padding:?} {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn text_parts_join_to_the_text_of_the_panel_for_a_number_and_for_an_identifier() {
        let options = PanelOptions {
            unit: Some("celsius"),
            ..Default::default()
        };
        let plain = FieldConfig::default();
        assert_eq!(
            options.text_parts(53.0, &plain),
            ("53".to_string(), "°C".to_string())
        );
        let identifier = FieldConfig {
            identifier: true,
            ..Default::default()
        };
        // An identifier has no unit, so its unit text is empty.
        assert_eq!(
            options.text_parts(1234.0, &identifier),
            ("1234".to_string(), String::new())
        );
        for config in [&plain, &identifier] {
            for value in [0.0, 53.0, -4.5, 1.0e9, f64::NAN] {
                let (number, unit) = options.text_parts(value, config);
                assert_eq!(format!("{number}{unit}"), options.text(value, config));
            }
        }
    }

    #[test]
    fn unit_style_returns_the_plain_style_unless_the_panel_states_unit_color() {
        let number = Style::default().fg(Color::Red);
        let plain = Style::default().fg(Color::Gray);
        let off = PanelOptions::default();
        assert_eq!(off.unit_style(number, plain), plain);
        assert!(!off.unit_follows_number());
        let on = PanelOptions {
            unit_color: true,
            ..Default::default()
        };
        assert_eq!(on.unit_style(number, plain), number);
        assert!(on.unit_follows_number());
    }
}
