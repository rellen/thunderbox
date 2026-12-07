//! The colours that a panel uses.

use ratatui_core::style::{Color, Modifier, Style};
use thunderbox_core::{GradientColor, TitlePadding};

/// The colours that a panel uses.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    /// The border of a panel that a person has not selected.
    pub border: Style,
    /// The border of the panel that a person has selected.
    pub border_focused: Style,
    /// The title in the border of a panel.
    ///
    /// The default theme draws the title in bold, because the title is a
    /// heading.
    pub title: Style,
    /// The padding on each side of the title of a panel.
    ///
    /// The default theme states no padding. A panel that has a border draws the
    /// padding beside its title. A padding character that is not a space takes
    /// the style of the border, and the title keeps the style `title`. ADR 0112
    /// in `docs/contributor/adr` states the reason.
    pub title_padding: TitlePadding,
    /// The header row of a table, which holds the names of the columns.
    ///
    /// The default theme draws the header in bold, because the header is a
    /// heading. The panel adds an underline to the header of the column that
    /// gives the order.
    pub header: Style,
    /// The lines and the labels of an axis.
    pub axis: Style,
    /// Ordinary text inside a panel.
    pub text: Style,
    /// Text that is less important than ordinary text.
    pub muted: Style,
    /// Text that reports an error.
    pub error: Style,
    /// One colour for each series, in order.
    pub series: Vec<Color>,
    /// The colour of a value that reaches the warning threshold.
    pub warning: Color,
    /// The colour of a value that reaches the critical threshold.
    pub critical: Color,
    /// The dark colour of text that stands on the filled part of a bar.
    ///
    /// The gauge panel draws the number of a meter on the bar. A cell of the
    /// number stands on the filled part, and the colour of the bar is light.
    /// The cell then takes this colour as its foreground. It keeps the colour
    /// of the bar as its background. The default is black. The method
    /// [`Theme::bar_text_for`] states which bars count as light. ADR 0145 in
    /// `docs/contributor/adr` states the rule.
    pub bar_text_dark: Color,
    /// The light colour of text that stands on the filled part of a bar.
    ///
    /// A cell of the number takes this colour in the same place as
    /// `bar_text_dark`, where the colour of the bar is dark. The default is
    /// white.
    pub bar_text_light: Color,
    /// The colour of the mark of a value above the top of the axis of a chart.
    ///
    /// A chart whose top follows a percentile draws a value above the top at
    /// the top of its plot. The top cell of the column of such a value takes
    /// this colour in its foreground, and it keeps its glyph. A reader then
    /// does not take the value for a value at the top. The default is white,
    /// which no series and no default gradient takes. ADR 0157 in
    /// `docs/contributor/adr` states the rule.
    pub clipped: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            border: Style::default().fg(Color::DarkGray),
            border_focused: Style::default().fg(Color::Cyan),
            title: Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
            title_padding: TitlePadding::None,
            header: Style::default()
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD),
            axis: Style::default().fg(Color::DarkGray),
            text: Style::default().fg(Color::Gray),
            muted: Style::default().fg(Color::DarkGray),
            error: Style::default().fg(Color::Red),
            series: vec![
                Color::Cyan,
                Color::Magenta,
                Color::Green,
                Color::Yellow,
                Color::Blue,
                Color::LightRed,
            ],
            warning: Color::Yellow,
            critical: Color::Red,
            bar_text_dark: Color::Black,
            bar_text_light: Color::White,
            clipped: Color::White,
        }
    }
}

impl Theme {
    /// Returns the colour of one series.
    ///
    /// The method starts again at the first colour when a chart holds more
    /// series than the theme holds colours. It returns cyan when the theme
    /// holds no colour at all.
    pub fn series_color(&self, n: usize) -> Color {
        if self.series.is_empty() {
            return Color::Cyan;
        }
        self.series[n % self.series.len()]
    }

    /// Returns the colour of text that stands on a bar of this colour.
    ///
    /// The method returns `bar_text_dark` for a bar where black text has the
    /// larger contrast, and `bar_text_light` for any other bar. The method
    /// compares the contrast of black text with the contrast of white text, as
    /// the formula of WCAG 2.1 gives it. A named colour and an indexed colour take the RGB value of the
    /// default palette of the program `xterm`. A terminal can draw a name in
    /// another colour, so the choice is a best guess. The colour `Reset` has no
    /// known value, and it takes the light text. ADR 0145 in
    /// `docs/contributor/adr` states the rule and the contrast of each named
    /// colour.
    pub fn bar_text_for(&self, bar: Color) -> Color {
        if takes_dark_text(bar) {
            self.bar_text_dark
        } else {
            self.bar_text_light
        }
    }

    /// Returns the colour that has this name.
    ///
    /// The method returns `None` when the theme does not define the name. The
    /// caller then uses the colour of the series.
    pub fn threshold_color(&self, name: &str) -> Option<Color> {
        match name {
            "warning" => Some(self.warning),
            "critical" => Some(self.critical),
            _ => None,
        }
    }
}

/// Returns the colour that a terminal draws for one colour of a gradient.
///
/// A name stays the colour of that name, so the theme of the terminal decides
/// its shade. Every other colour is a 24-bit colour. A chart and a number both
/// read this function, so one gradient gives one colour in every panel.
pub(crate) fn terminal_color(color: GradientColor) -> Color {
    match color.name() {
        Some("black") => Color::Black,
        Some("red") => Color::Red,
        Some("green") => Color::Green,
        Some("yellow") => Color::Yellow,
        Some("blue") => Color::Blue,
        Some("magenta") => Color::Magenta,
        Some("cyan") => Color::Cyan,
        Some("gray") => Color::Gray,
        Some("darkgray") => Color::DarkGray,
        Some("lightred") => Color::LightRed,
        Some("lightgreen") => Color::LightGreen,
        Some("lightyellow") => Color::LightYellow,
        Some("lightblue") => Color::LightBlue,
        Some("lightmagenta") => Color::LightMagenta,
        Some("lightcyan") => Color::LightCyan,
        Some("white") => Color::White,
        _ => {
            let (red, green, blue) = color.rgb();
            Color::Rgb(red, green, blue)
        }
    }
}

/// The relative luminance where black text and white text have the same
/// contrast. The formula of WCAG 2.1 gives the contrast of black text as
/// `(L + 0.05) / 0.05`, and the contrast of white text as `1.05 / (L + 0.05)`.
/// The two are equal at `L = sqrt(0.0525) - 0.05`, which is 0.1791. The
/// constant rounds that value to 0.179.
const LUMINANCE_THRESHOLD: f64 = 0.179;

/// Returns the relative luminance of a colour, from 0 to 1, as WCAG 2.1 gives
/// it. Each channel takes the curve of the sRGB standard first. The weights of
/// red, green, and blue are 0.2126, 0.7152, and 0.0722.
fn relative_luminance(red: u8, green: u8, blue: u8) -> f64 {
    let linear = |channel: u8| {
        let level = f64::from(channel) / 255.0;
        if level <= 0.04045 {
            level / 12.92
        } else {
            ((level + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

/// Returns the RGB value of an indexed colour of the 256 palette, by the
/// standard rule of the program `xterm`.
///
/// The indexes 0 to 15 are the 16 named colours. The indexes 16 to 231 are a
/// cube of 6 levels for each channel. The levels are 0, 95, 135, 175, 215, and
/// 255. The indexes 232 to 255 are 24 greys. They start at 8 and rise by 10.
fn indexed_rgb(index: u8) -> (u8, u8, u8) {
    const NAMED: [(u8, u8, u8); 16] = [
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
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    match index {
        0..=15 => NAMED[usize::from(index)],
        16..=231 => {
            let n = usize::from(index - 16);
            (LEVELS[n / 36], LEVELS[(n / 6) % 6], LEVELS[n % 6])
        }
        _ => {
            let grey = 8 + 10 * (index - 232);
            (grey, grey, grey)
        }
    }
}

/// Returns `true` when black text reads better than white text on a bar of
/// this colour.
///
/// The colour `DarkGray` is the one exception to the rule of the luminance. Its
/// value in `xterm` is 127 127 127, which has a luminance of 0.212. Most other
/// terminals draw it darker, between 85 and 102 for each channel, and the
/// luminance there is 0.09 to 0.13. The colour therefore takes light text, as
/// ADR 0145 in `docs/contributor/adr` states.
fn takes_dark_text(bar: Color) -> bool {
    match bar {
        Color::Reset | Color::DarkGray | Color::Indexed(8) => false,
        Color::Black => false,
        Color::Rgb(red, green, blue) => relative_luminance(red, green, blue) > LUMINANCE_THRESHOLD,
        Color::Indexed(index) => {
            let (red, green, blue) = indexed_rgb(index);
            relative_luminance(red, green, blue) > LUMINANCE_THRESHOLD
        }
        named => {
            let (red, green, blue) = match named {
                Color::Red => indexed_rgb(1),
                Color::Green => indexed_rgb(2),
                Color::Yellow => indexed_rgb(3),
                Color::Blue => indexed_rgb(4),
                Color::Magenta => indexed_rgb(5),
                Color::Cyan => indexed_rgb(6),
                Color::Gray => indexed_rgb(7),
                Color::LightRed => indexed_rgb(9),
                Color::LightGreen => indexed_rgb(10),
                Color::LightYellow => indexed_rgb(11),
                Color::LightBlue => indexed_rgb(12),
                Color::LightMagenta => indexed_rgb(13),
                Color::LightCyan => indexed_rgb(14),
                _ => indexed_rgb(15),
            };
            relative_luminance(red, green, blue) > LUMINANCE_THRESHOLD
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_of_a_clipped_value_differs_from_each_colour_of_a_chart() {
        let theme = Theme::default();
        assert!(!theme.series.contains(&theme.clipped), "{:?}", theme.series);
        for colour in [
            Color::Green,
            Color::Yellow,
            Color::Red,
            theme.warning,
            theme.critical,
        ] {
            assert_ne!(theme.clipped, colour);
        }
        for style in [
            theme.text,
            theme.muted,
            theme.axis,
            theme.border,
            theme.border_focused,
            theme.title,
        ] {
            assert_ne!(style.fg, Some(theme.clipped));
        }
    }

    #[test]
    fn series_color_starts_again_at_the_first_colour() {
        let t = Theme::default();
        let n = t.series.len();
        assert_eq!(t.series_color(0), t.series_color(n));
        assert_eq!(t.series_color(1), t.series_color(n + 1));
    }

    #[test]
    fn series_color_returns_cyan_for_an_empty_list() {
        let t = Theme {
            series: vec![],
            ..Default::default()
        };
        assert_eq!(t.series_color(3), Color::Cyan);
    }

    #[test]
    fn threshold_color_returns_a_colour_for_a_known_name() {
        let t = Theme::default();
        assert_eq!(t.threshold_color("critical"), Some(Color::Red));
        assert_eq!(t.threshold_color("mauve"), None);
    }

    #[test]
    fn a_name_of_a_gradient_stays_the_colour_of_that_name_in_the_terminal() {
        let want = [
            Color::Black,
            Color::Red,
            Color::Green,
            Color::Yellow,
            Color::Blue,
            Color::Magenta,
            Color::Cyan,
            Color::Gray,
            Color::DarkGray,
            Color::LightRed,
            Color::LightGreen,
            Color::LightYellow,
            Color::LightBlue,
            Color::LightMagenta,
            Color::LightCyan,
            Color::White,
        ];
        for (name, colour) in thunderbox_core::COLOR_NAMES.iter().zip(want) {
            let read = GradientColor::parse(name).expect("The text is a name.");
            assert_eq!(terminal_color(read), colour, "{name}");
        }
        assert_eq!(
            terminal_color(GradientColor::from_rgb(255, 136, 0)),
            Color::Rgb(255, 136, 0)
        );
    }

    /// The colours that take dark text. ADR 0145 in `docs/contributor/adr`
    /// holds the contrast of each one.
    const DARK_TEXT_ON: [Color; 9] = [
        Color::Green,
        Color::Yellow,
        Color::Cyan,
        Color::Gray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightMagenta,
        Color::LightCyan,
    ];
    /// The colours that take light text.
    const LIGHT_TEXT_ON: [Color; 7] = [
        Color::Black,
        Color::Red,
        Color::Blue,
        Color::Magenta,
        Color::DarkGray,
        Color::LightBlue,
        Color::Reset,
    ];

    #[test]
    fn the_default_theme_holds_a_dark_text_colour_and_a_light_text_colour() {
        let t = Theme::default();
        assert_eq!(t.bar_text_dark, Color::Black);
        assert_eq!(t.bar_text_light, Color::White);
    }

    #[test]
    fn a_light_named_colour_takes_dark_text() {
        let t = Theme::default();
        for colour in DARK_TEXT_ON {
            assert_eq!(t.bar_text_for(colour), Color::Black, "{colour:?}");
        }
        assert_eq!(t.bar_text_for(Color::White), Color::Black);
    }

    #[test]
    fn a_dark_named_colour_takes_light_text() {
        let t = Theme::default();
        for colour in LIGHT_TEXT_ON {
            assert_eq!(t.bar_text_for(colour), Color::White, "{colour:?}");
        }
    }

    #[test]
    fn a_colour_by_rgb_value_takes_dark_text_above_the_threshold_of_luminance() {
        let t = Theme::default();
        // The grey 118 has a relative luminance of 0.181, above 0.179.
        assert_eq!(t.bar_text_for(Color::Rgb(118, 118, 118)), Color::Black);
        // The grey 117 has a relative luminance of 0.178, below 0.179.
        assert_eq!(t.bar_text_for(Color::Rgb(117, 117, 117)), Color::White);
    }

    #[test]
    fn a_colour_by_rgb_value_takes_text_by_the_weight_of_each_channel() {
        let t = Theme::default();
        // Green has the weight 0.7152, so a green of level 160 has a
        // luminance of 0.251.
        assert_eq!(t.bar_text_for(Color::Rgb(0, 160, 0)), Color::Black);
        // Blue has the weight 0.0722, so a blue of level 255 has a luminance
        // of 0.072.
        assert_eq!(t.bar_text_for(Color::Rgb(0, 0, 255)), Color::White);
        assert_eq!(t.bar_text_for(Color::Rgb(255, 255, 255)), Color::Black);
        assert_eq!(t.bar_text_for(Color::Rgb(0, 0, 0)), Color::White);
    }

    #[test]
    fn an_indexed_colour_takes_the_text_of_its_rgb_value() {
        let t = Theme::default();
        // The cube of 6 levels starts at index 16. Index 196 is 255 0 0.
        assert_eq!(t.bar_text_for(Color::Indexed(196)), Color::Black);
        // Index 21 is 0 0 255.
        assert_eq!(t.bar_text_for(Color::Indexed(21)), Color::White);
        // Index 16 is 0 0 0, and index 231 is 255 255 255.
        assert_eq!(t.bar_text_for(Color::Indexed(16)), Color::White);
        assert_eq!(t.bar_text_for(Color::Indexed(231)), Color::Black);
        // The grey ramp starts at index 232 with 8, and adds 10 for each step.
        assert_eq!(t.bar_text_for(Color::Indexed(240)), Color::White);
        assert_eq!(t.bar_text_for(Color::Indexed(244)), Color::Black);
        // The grey 118 is index 243, and the grey 108 is index 242.
        assert_eq!(t.bar_text_for(Color::Indexed(243)), Color::Black);
        assert_eq!(t.bar_text_for(Color::Indexed(242)), Color::White);
        // Index 100 is 135 135 0, and the levels of the cube are not equal
        // steps.
        assert_eq!(t.bar_text_for(Color::Indexed(100)), Color::Black);
    }

    #[test]
    fn an_indexed_colour_below_16_takes_the_text_of_the_named_colour() {
        let t = Theme::default();
        let named = [
            Color::Black,
            Color::Red,
            Color::Green,
            Color::Yellow,
            Color::Blue,
            Color::Magenta,
            Color::Cyan,
            Color::Gray,
            Color::DarkGray,
            Color::LightRed,
            Color::LightGreen,
            Color::LightYellow,
            Color::LightBlue,
            Color::LightMagenta,
            Color::LightCyan,
            Color::White,
        ];
        for (n, colour) in (0u8..).zip(named) {
            assert_eq!(
                t.bar_text_for(Color::Indexed(n)),
                t.bar_text_for(colour),
                "Index {n}."
            );
        }
    }

    #[test]
    fn the_theme_decides_the_two_text_colours() {
        let t = Theme {
            bar_text_dark: Color::Rgb(1, 2, 3),
            bar_text_light: Color::Rgb(250, 251, 252),
            ..Theme::default()
        };
        assert_eq!(t.bar_text_for(Color::Yellow), Color::Rgb(1, 2, 3));
        assert_eq!(t.bar_text_for(Color::Red), Color::Rgb(250, 251, 252));
    }
}
