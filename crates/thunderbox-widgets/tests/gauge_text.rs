//! The tests of the colour of the number of a gauge.
//!
//! The gauge panel draws its number on the bar. A cell of the number on the
//! filled part of the bar takes a dark foreground. It keeps the colour of the
//! bar as its background. A cell on the empty part keeps the colours that it
//! had before ADR 0134 in `docs/contributor/adr`.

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
fn the_default_theme_holds_a_dark_colour_for_text_on_a_bar() {
    assert_eq!(Theme::default().bar_text, Color::Black);
}

#[test]
fn each_cell_of_the_number_on_the_filled_part_takes_the_dark_colour_on_the_colour_of_the_bar() {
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
                        cell.fg, theme.bar_text,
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
            assert_eq!(buf[(x + k, y)].fg, theme.bar_text, "The digit {k}.");
            assert_eq!(buf[(x + k, y)].bg, colour, "The digit {k}.");
        }
        let unit = &buf[(x + 2, y)];
        assert_ne!(unit.fg, theme.bar_text, "The unit stands on the track.");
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
fn the_theme_decides_the_dark_colour() {
    let theme = Theme {
        bar_text: Color::Rgb(10, 20, 30),
        ..Theme::default()
    };
    let buf = draw_one(Rule::Series, false, &theme, 79.0);
    let (x, y) = find(&buf, "79%", 0);
    for k in 0..3 {
        assert_eq!(buf[(x + k, y)].fg, Color::Rgb(10, 20, 30), "The cell {k}.");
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
            theme.bar_text,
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
