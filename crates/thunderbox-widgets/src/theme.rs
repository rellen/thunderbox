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
    /// The colour of text that stands on the filled part of a bar.
    ///
    /// The gauge panel draws the number of a meter on the bar. A cell of the
    /// number takes this colour as its foreground where it stands on the filled
    /// part. It keeps the colour of the bar as its background. The default is
    /// black, which a reader can read on the light colours that a bar takes.
    /// ADR 0134 in `docs/contributor/adr` states the reason.
    pub bar_text: Color,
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
            bar_text: Color::Black,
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
