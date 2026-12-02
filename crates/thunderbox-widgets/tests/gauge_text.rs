//! The tests of the colour of the number of a gauge.
//!
//! The gauge panel draws its number on the bar. A cell of the number on the
//! filled part of the bar takes a dark or a light foreground, by the colour of
//! the bar. It keeps the colour of the bar as its background. A cell on the
//! empty part keeps the colours that it had before ADR 0134 in
//! `docs/contributor/adr`. ADR 0145 in the same folder states the choice of the
//! foreground.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, Frame, Gradient, Threshold};
use thunderbox_widgets::{GaugePanel, PanelData, PanelOptions, Theme};

/// The width of the panel. The border takes 2 columns, so the bar is 38 cells
/// wide, and it starts at column 1.
const WIDTH: u16 = 40;

/// The column where the bar starts.
const BAR_X: u16 = 1;

/// The width of the bar.
const BAR_WIDTH: u16 = 38;

/// The values that the tests draw. Each one is a percentage of the range 0
/// to 100.
const VALUES: [f64; 6] = [0.0, 10.0, 49.0, 51.0, 79.0, 100.0];

/// The rule that gives the colour of the bar.
#[derive(Clone, Copy, Debug)]
enum Rule {
    Gradient,
    Threshold,
    Series,
}

const RULES: [Rule; 3] = [Rule::Gradient, Rule::Threshold, Rule::Series];

/// Returns the colour that a rule gives to a bar of this value.
fn bar_colour(rule: Rule, theme: &Theme, value: f64) -> Color {
    match rule {
        // The default gradient has three equal parts.
        Rule::Gradient if value < 100.0 / 3.0 => Color::Green,
        Rule::Gradient if value < 200.0 / 3.0 => Color::Yellow,
        Rule::Gradient => Color::Red,
        // The one threshold stands at 50.
        Rule::Threshold if value >= 50.0 => theme.critical,
        Rule::Threshold | Rule::Series => theme.series_color(0),
    }
}

/// Returns the colour of text that the gauge draws on a bar of this colour. The
/// function names the three colours of the default gradient and the series that
/// the tests use. It does not use the rule of the theme.
fn text_on(bar: Color) -> Color {
    match bar {
        Color::Green | Color::Yellow | Color::Cyan => Color::Black,
        Color::Red | Color::Magenta | Color::Blue => Color::White,
        other => panic!("The test holds no text colour for {other:?}."),
    }
}

/// Returns the frames of the series with these values, one value each.
fn frames(values: &[(&str, f64)]) -> Vec<Frame> {
    let fields = values
        .iter()
        .map(|(name, value)| Field::f64(*name, vec![Some(*value)]))
        .collect();
    vec![Frame::named("host", fields)]
}

/// Draws a gauge that shows these series in a panel of this height.
fn draw(
    rule: Rule,
    unit_color: bool,
    theme: &Theme,
    values: &[(&str, f64)],
    height: u16,
) -> Buffer {
    let data = frames(values);
    let gradient = Gradient::default();
    let thresholds = vec![Threshold {
        value: 50.0,
        color: "critical".into(),
    }];
    let mut options = PanelOptions {
        unit: Some("percent"),
        min: Some(0.0),
        max: Some(100.0),
        unit_color,
        ..PanelOptions::default()
    };
    match rule {
        Rule::Gradient => options.gradient = Some(&gradient),
        Rule::Threshold => options.thresholds = &thresholds,
        Rule::Series => {}
    }
    let panel = GaugePanel::new("load", PanelData::Frames(&data), theme).options(options);
    let area = Rect::new(0, 0, WIDTH, height);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Draws a gauge that shows one value, in a panel of 8 rows.
fn draw_one(rule: Rule, unit_color: bool, theme: &Theme, value: f64) -> Buffer {
    draw(rule, unit_color, theme, &[("usage", value)], 8)
}

/// Returns the number of cells that the bar fills for a value.
fn filled(value: f64) -> u16 {
    (f64::from(BAR_WIDTH) * value / 100.0).round() as u16
}

/// Returns the place of the first cell of the first run of cells that hold
/// `text`, one character in each cell.
fn find(buf: &Buffer, text: &str, from_row: u16) -> (u16, u16) {
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let count = wanted.len() as u16;
    for y in from_row..buf.area.height {
        for x in 0..buf.area.width.saturating_sub(count - 1) {
            if (0..count).all(|k| buf[(x + k, y)].symbol() == wanted[usize::from(k)]) {
                return (x, y);
            }
        }
    }
    panic!("The text {text:?} does not stand in the buffer.");
}

/// Returns the text of the number of a value, as the gauge writes it.
fn label(value: f64) -> String {
    format!("{value:.0}%")
}

#[test]
fn the_default_theme_holds_a_dark_colour_and_a_light_colour_for_text_on_a_bar() {
    assert_eq!(Theme::default().bar_text_dark, Color::Black);
    assert_eq!(Theme::default().bar_text_light, Color::White);
}

#[test]
fn each_cell_of_the_number_on_the_filled_part_takes_the_text_colour_of_the_bar() {
    let theme = Theme::default();
    for rule in RULES {
        for unit_color in [false, true] {
            for value in VALUES {
                let buf = draw_one(rule, unit_color, &theme, value);
                let colour = bar_colour(rule, &theme, value);
                let text = label(value);
                let (x, y) = find(&buf, &text, 0);
                for (k, symbol) in text.chars().enumerate() {
                    let at = x + k as u16;
                    if at - BAR_X >= filled(value) {
                        continue;
                    }
                    let cell = &buf[(at, y)];
                    assert_eq!(
                        cell.fg,
                        text_on(colour),
                        "The cell {symbol:?} of {text} ({rule:?}, {unit_color}) is on the bar."
                    );
                    assert_eq!(
                        cell.bg, colour,
                        "The cell {symbol:?} of {text} ({rule:?}, {unit_color}) keeps the bar."
                    );
                }
            }
        }
    }
}

#[test]
fn each_cell_of_the_number_on_the_empty_part_keeps_the_colours_of_before() {
    let theme = Theme::default();
    for rule in RULES {
        for value in VALUES {
            let text = label(value);
            // The unit is the last character of the text.
            let last = text.chars().count() - 1;
            for unit_color in [false, true] {
                let buf = draw_one(rule, unit_color, &theme, value);
                let colour = bar_colour(rule, &theme, value);
                let (x, y) = find(&buf, &text, 0);
                for k in 0..=last {
                    let at = x + k as u16;
                    if at - BAR_X < filled(value) {
                        continue;
                    }
                    let cell = &buf[(at, y)];
                    let want = if k == last && !unit_color {
                        theme.text.fg.expect("The text style holds a colour.")
                    } else {
                        colour
                    };
                    assert_eq!(
                        cell.fg, want,
                        "The cell {k} of {text} ({rule:?}, {unit_color}) is on the track."
                    );
                    assert_eq!(cell.bg, Color::Reset, "The cell {k} of {text} has no bar.");
                }
            }
        }
    }
}

#[test]
fn a_number_over_the_edge_of_the_filled_part_takes_the_rule_for_each_cell() {
    // The bar fills 19 cells at 49 percent. The text 49% stands on the
    // columns 18 to 20, so the digits stand on the bar and the unit does not.
    let theme = Theme::default();
    for unit_color in [false, true] {
        let buf = draw_one(Rule::Series, unit_color, &theme, 49.0);
        let (x, y) = find(&buf, "49%", 0);
        assert_eq!(
            x - BAR_X + 3,
            20,
            "The test needs the number over the edge."
        );
        let colour = theme.series_color(0);
        for k in 0..2 {
            assert_eq!(buf[(x + k, y)].fg, theme.bar_text_dark, "The digit {k}.");
            assert_eq!(buf[(x + k, y)].bg, colour, "The digit {k}.");
        }
        let unit = &buf[(x + 2, y)];
        assert_ne!(
            unit.fg, theme.bar_text_dark,
            "The unit stands on the track."
        );
        assert_eq!(unit.bg, Color::Reset, "The unit stands on the track.");
    }
}

#[test]
fn the_field_unit_color_changes_nothing_on_the_filled_part() {
    let theme = Theme::default();
    for rule in RULES {
        for value in [79.0, 100.0] {
            let off = draw_one(rule, false, &theme, value);
            let on = draw_one(rule, true, &theme, value);
            assert_eq!(
                off, on,
                "A number on the filled part ignores the field ({rule:?}, {value})."
            );
        }
    }
}

#[test]
fn the_field_unit_color_still_colours_the_unit_on_the_empty_part() {
    let theme = Theme::default();
    let off = draw_one(Rule::Series, false, &theme, 10.0);
    let on = draw_one(Rule::Series, true, &theme, 10.0);
    let (x, y) = find(&off, "10%", 0);
    assert_eq!(off[(x + 2, y)].fg, theme.text.fg.expect("A colour."));
    assert_eq!(on[(x + 2, y)].fg, theme.series_color(0));
}

#[test]
fn the_theme_decides_the_dark_colour_and_the_light_colour() {
    let theme = Theme {
        bar_text_dark: Color::Rgb(10, 20, 30),
        bar_text_light: Color::Rgb(240, 230, 220),
        ..Theme::default()
    };
    // The series colour 0 is cyan, which takes the dark colour.
    let buf = draw_one(Rule::Series, false, &theme, 79.0);
    let (x, y) = find(&buf, "79%", 0);
    for k in 0..3 {
        assert_eq!(buf[(x + k, y)].fg, Color::Rgb(10, 20, 30), "The cell {k}.");
    }
    // The gradient colour of 79 percent is red, which takes the light colour.
    let buf = draw_one(Rule::Gradient, false, &theme, 79.0);
    let (x, y) = find(&buf, "79%", 0);
    for k in 0..3 {
        assert_eq!(
            buf[(x + k, y)].fg,
            Color::Rgb(240, 230, 220),
            "The cell {k}."
        );
    }
}

/// Draws a gauge with this gradient that shows one value in the range 0 to 100.
fn draw_gradient(gradient: &Gradient, value: f64) -> Buffer {
    let data = frames(&[("usage", value)]);
    let theme = Theme::default();
    let options = PanelOptions {
        unit: Some("percent"),
        min: Some(0.0),
        max: Some(100.0),
        gradient: Some(gradient),
        ..PanelOptions::default()
    };
    let panel = GaugePanel::new("load", PanelData::Frames(&data), &theme).options(options);
    let area = Rect::new(0, 0, WIDTH, 8);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

#[test]
fn the_gauge_of_a_gradient_draws_light_text_on_a_red_bar() {
    let theme = Theme::default();
    for value in [79.0, 100.0] {
        let buf = draw_one(Rule::Gradient, false, &theme, value);
        let (x, y) = find(&buf, &label(value), 0);
        assert_eq!(buf[(x, y)].bg, Color::Red, "The bar at {value}.");
        assert_eq!(buf[(x, y)].fg, Color::White, "The text at {value}.");
    }
}

#[test]
fn the_gauge_of_a_gradient_draws_dark_text_on_a_green_bar() {
    // The levels 90 and 95 make the bar green at 79 percent. The bar then
    // fills the cells under the number.
    let gradient = Gradient {
        levels: vec![90.0, 95.0],
        ..Gradient::default()
    };
    let buf = draw_gradient(&gradient, 79.0);
    let (x, y) = find(&buf, "79%", 0);
    assert_eq!(buf[(x, y)].bg, Color::Green);
    assert_eq!(buf[(x, y)].fg, Color::Black);
    let buf = draw_gradient(&gradient, 92.0);
    let (x, y) = find(&buf, "92%", 0);
    assert_eq!(buf[(x, y)].bg, Color::Yellow);
    assert_eq!(buf[(x, y)].fg, Color::Black);
}

#[test]
fn the_gauge_of_a_threshold_draws_light_text_on_the_critical_bar_and_dark_text_on_the_series_bar() {
    let theme = Theme::default();
    // The critical colour is red. The series colour 0 is cyan.
    let buf = draw_one(Rule::Threshold, false, &theme, 79.0);
    let (x, y) = find(&buf, "79%", 0);
    assert_eq!(buf[(x, y)].bg, Color::Red);
    assert_eq!(buf[(x, y)].fg, Color::White);
    let buf = draw_one(Rule::Threshold, false, &theme, 100.0);
    let (x, y) = find(&buf, "100%", 0);
    assert_eq!(buf[(x, y)].fg, Color::White);
}

#[test]
fn the_gauge_of_a_series_takes_the_text_colour_of_the_colour_of_that_series() {
    // The series colours of the default theme are cyan, magenta, green, yellow,
    // blue, and light red. Six meters need a tall panel, so each test draws
    // the meter that it reads next to meters that fill the panel.
    let theme = Theme::default();
    let values: Vec<(&str, f64)> = vec![
        ("a", 90.0),
        ("b", 90.0),
        ("c", 90.0),
        ("d", 90.0),
        ("e", 90.0),
        ("f", 90.0),
    ];
    let buf = draw(Rule::Series, false, &theme, &values, 60);
    let want = [
        (Color::Cyan, Color::Black),
        (Color::Magenta, Color::White),
        (Color::Green, Color::Black),
        (Color::Yellow, Color::Black),
        (Color::Blue, Color::White),
        (Color::LightRed, Color::Black),
    ];
    let mut row = 0;
    for (n, (bar, text)) in want.into_iter().enumerate() {
        let (x, y) = find(&buf, "90%", row);
        let cell = &buf[(x, y)];
        assert_eq!(cell.bg, bar, "The bar of the meter {n}.");
        assert_eq!(cell.fg, text, "The text of the meter {n}.");
        row = y + 1;
    }
}

#[test]
fn the_symbols_of_the_number_and_the_bar_stay_as_they_were() {
    let theme = Theme::default();
    for rule in RULES {
        for value in VALUES {
            let buf = draw_one(rule, false, &theme, value);
            let text = label(value);
            let (x, y) = find(&buf, &text, 0);
            let width = text.chars().count() as u16;
            // The text stands in the middle of the bar.
            assert_eq!(x - BAR_X, (BAR_WIDTH - width) / 2, "The place of {text}.");
            // The rows 1 to 5 hold the bar, and the row 6 holds the range.
            for row in 1..6 {
                for column in BAR_X..BAR_X + BAR_WIDTH {
                    let symbol = buf[(column, row)].symbol();
                    if row == y && column >= x && column < x + width {
                        let k = usize::from(column - x);
                        let want = text.chars().nth(k).expect("A character.").to_string();
                        assert_eq!(symbol, want);
                    } else if row == y && column == x + width && column - BAR_X < filled(value) {
                        assert_eq!(symbol, " ", "The cell after {text}.");
                    } else if column - BAR_X < filled(value) {
                        assert_eq!(symbol, "█", "A cell of the bar at {value}.");
                    } else {
                        assert_eq!(symbol, "░", "A cell of the track at {value}.");
                    }
                }
            }
        }
    }
}

#[test]
fn each_meter_of_one_panel_follows_the_rule_by_itself() {
    let theme = Theme::default();
    let buf = draw(
        Rule::Series,
        false,
        &theme,
        &[("first", 79.0), ("second", 20.0)],
        // The panel is tall, so it draws the meters one above the other.
        20,
    );
    let (x, y) = find(&buf, "79%", 0);
    for k in 0..3 {
        assert_eq!(
            buf[(x + k, y)].fg,
            theme.bar_text_dark,
            "The first meter, cell {k}."
        );
        assert_eq!(buf[(x + k, y)].bg, theme.series_color(0));
    }
    let (x, y) = find(&buf, "20%", y + 1);
    for k in 0..2 {
        let cell = &buf[(x + k, y)];
        assert_eq!(
            cell.fg,
            theme.series_color(1),
            "The second meter, cell {k}."
        );
        assert_eq!(cell.bg, Color::Reset);
    }
}
