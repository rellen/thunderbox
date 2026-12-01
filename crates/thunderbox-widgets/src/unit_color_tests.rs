//! Tests for the colour of the unit of a number.
//!
//! A number and its unit form one text, for example `53°C`. A panel colours the
//! digits by a gradient, by a threshold, or by the series. The unit takes the
//! style of plain text, unless the panel states `unit_color`. Six places draw
//! such a text: the stat panel, the gauge panel, the bar gauge panel, the table
//! panel, the top panel, and the part `value` of a grid panel. ADR 0129 in
//! `docs/contributor/adr` records the rule.

use ratatui_core::buffer::{Buffer, Cell};
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, FieldConfig, Frame, Gradient, Threshold, Values};

use crate::{
    BarGaugePanel, GaugePanel, GridPanel, GridPart, PanelData, PanelOptions, StatPanel, TablePanel,
    Theme, TopPanel,
};

/// The rule that gives the colour of a number.
enum Rule {
    /// The default gradient. The value 53 of the range 0 to 100 is yellow.
    Gradient(Gradient),
    /// One threshold at 50. The value 53 reaches it, so it is critical.
    Threshold(Vec<Threshold>),
    /// No rule. A panel that has a colour of the series uses that colour.
    Series,
}

impl Rule {
    fn gradient() -> Self {
        Self::Gradient(Gradient::default())
    }

    fn threshold() -> Self {
        Self::Threshold(vec![Threshold {
            value: 50.0,
            color: "critical".into(),
        }])
    }

    /// Returns the options of a panel that shows the unit `celsius`.
    fn options(&self, unit_color: bool) -> PanelOptions<'_> {
        let mut options = PanelOptions {
            unit: Some("celsius"),
            min: Some(0.0),
            max: Some(100.0),
            unit_color,
            ..PanelOptions::default()
        };
        match self {
            Self::Gradient(gradient) => options.gradient = Some(gradient),
            Self::Threshold(thresholds) => options.thresholds = thresholds,
            Self::Series => {}
        }
        options
    }

    /// Returns the colour that this rule gives to the value 53, when the rule
    /// can give a colour, and the fallback of the place otherwise.
    fn colour(&self, theme: &Theme, fallback: Color) -> Color {
        match self {
            Self::Gradient(_) => Color::Yellow,
            Self::Threshold(_) => theme.critical,
            Self::Series => fallback,
        }
    }
}

/// Returns one frame that holds the series `temp`, which ends at the value 53.
fn one_temperature() -> Vec<Frame> {
    vec![Frame::named(
        "machine",
        vec![
            Field::time("time", vec![0, 1000]),
            Field::f64("temp", vec![Some(40.0), Some(53.0)]),
        ],
    )]
}

/// Returns one frame for a table: a name column and a column of numbers.
fn two_columns(values: Vec<Option<f64>>, config: FieldConfig) -> Vec<Frame> {
    let names = values
        .iter()
        .enumerate()
        .map(|(i, _)| Some(format!("core{i}")))
        .collect();
    vec![Frame::new(vec![
        Field {
            name: "name".into(),
            values: Values::Str(names),
            ..Default::default()
        },
        Field::f64("temp", values).with_config(config),
    ])]
}

/// Draws a widget into a new buffer.
fn draw(widget: impl Widget, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    buf
}

/// Returns the place of the first run of cells that hold `text`, one character
/// in each cell.
fn find(buf: &Buffer, text: &str) -> Option<(u16, u16)> {
    let wanted: Vec<String> = text.chars().map(String::from).collect();
    let count = u16::try_from(wanted.len()).ok()?;
    for y in buf.area.y..buf.area.bottom() {
        for x in buf.area.x..buf.area.right().saturating_sub(count - 1) {
            if (0..count).all(|k| buf[(x + k, y)].symbol() == wanted[usize::from(k)]) {
                return Some((x, y));
            }
        }
    }
    None
}

/// Returns the cells of the first run that holds `text`.
fn run(buf: &Buffer, text: &str) -> Vec<Cell> {
    let (x, y) = find(buf, text).unwrap_or_else(|| {
        let rows: Vec<String> = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        panic!("The buffer holds no run of {text:?}.\n{}", rows.join("\n"))
    });
    (0..u16::try_from(text.chars().count()).unwrap())
        .map(|k| buf[(x + k, y)].clone())
        .collect()
}

/// Returns the symbol of each cell of the buffer.
fn symbols(buf: &Buffer) -> Vec<String> {
    buf.content
        .iter()
        .map(|cell| cell.symbol().to_string())
        .collect()
}

/// Checks that the digits hold `colour` and the unit holds the style of plain
/// text. The text `53°C` holds the digits `53` and the unit `°C`.
fn assert_unit_is_plain(buf: &Buffer, theme: &Theme, colour: Color, place: &str) {
    let cells = run(buf, "53°C");
    for cell in &cells[..2] {
        assert_eq!(
            cell.fg,
            colour,
            "The digit {:?} of {place} holds the colour of the number.",
            cell.symbol()
        );
    }
    for cell in &cells[2..] {
        assert_eq!(
            Some(cell.fg),
            theme.text.fg,
            "The unit cell {:?} of {place} holds the style of plain text.",
            cell.symbol()
        );
    }
}

/// Checks that the whole text `53°C` holds `colour`.
fn assert_unit_has_colour(buf: &Buffer, colour: Color, place: &str) {
    for cell in run(buf, "53°C") {
        assert_eq!(
            cell.fg,
            colour,
            "The cell {:?} of {place} holds the colour of the number.",
            cell.symbol()
        );
    }
}

/// Checks that two buffers differ in the style of the unit cells alone. The
/// first buffer holds a text `53°C`, and the last two cells of that text are
/// the unit.
fn assert_only_the_unit_differs(plain: &Buffer, coloured: &Buffer, place: &str) {
    assert_eq!(
        symbols(plain),
        symbols(coloured),
        "The option changes no symbol of {place}."
    );
    let (x, y) = find(plain, "53°C").expect("The text of the number must stand in the buffer.");
    let unit = [(x + 2, y), (x + 3, y)];
    for (index, (before, after)) in plain.content.iter().zip(&coloured.content).enumerate() {
        let at = (
            plain.area.x + (index as u16 % plain.area.width),
            plain.area.y + (index as u16 / plain.area.width),
        );
        if unit.contains(&at) {
            continue;
        }
        assert_eq!(
            before.style(),
            after.style(),
            "The option changes the style of the cell {at:?} of {place}."
        );
    }
}

/// The three rules, with the fallback that the place uses when a rule gives no
/// colour.
fn all_rules() -> [Rule; 3] {
    [Rule::gradient(), Rule::threshold(), Rule::Series]
}

// The stat panel.

/// Draws a stat panel of one tile. The border takes 2 rows. A panel of 5 rows
/// holds the large digits and no small chart. A panel of 3 rows holds the small
/// form.
fn stat(options: PanelOptions<'_>, theme: &Theme, width: u16, height: u16) -> Buffer {
    let frames = one_temperature();
    let panel = StatPanel::new("temp", PanelData::Frames(&frames), theme).options(options);
    draw(panel, width, height)
}

/// Returns the cells that the large digits fill: each cell inside the border
/// that holds a character and is not part of the unit.
fn large_digits(buf: &Buffer) -> Vec<Cell> {
    let (tail_x, tail_y) = find(buf, "°C").expect("The tail must stand in the buffer.");
    let mut cells = Vec::new();
    for y in 1..buf.area.height - 1 {
        for x in 1..buf.area.width - 1 {
            let in_the_tail = y == tail_y && (x == tail_x || x == tail_x + 1);
            if buf[(x, y)].symbol() != " " && !in_the_tail {
                cells.push(buf[(x, y)].clone());
            }
        }
    }
    cells
}

#[test]
fn a_stat_tile_draws_the_large_digits_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    for rule in all_rules() {
        let colour = rule.colour(&theme, theme.series_color(0));
        let buf = stat(rule.options(false), &theme, 20, 5);
        let digits = large_digits(&buf);
        assert!(!digits.is_empty(), "The tile must draw the large digits.");
        for cell in &digits {
            assert_eq!(cell.fg, colour, "A cell of a large digit.");
        }
        for cell in run(&buf, "°C") {
            assert_eq!(Some(cell.fg), theme.text.fg, "A cell of the unit.");
        }
    }
}

#[test]
fn a_stat_tile_draws_the_small_form_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    for rule in all_rules() {
        let colour = rule.colour(&theme, theme.series_color(0));
        let buf = stat(rule.options(false), &theme, 10, 3);
        assert_unit_is_plain(&buf, &theme, colour, "the small form of a tile");
    }
}

#[test]
fn a_stat_tile_with_unit_color_draws_the_large_unit_in_the_colour_of_the_digits() {
    let theme = Theme::default();
    for rule in all_rules() {
        let colour = rule.colour(&theme, theme.series_color(0));
        let buf = stat(rule.options(true), &theme, 20, 5);
        for cell in large_digits(&buf) {
            assert_eq!(cell.fg, colour, "A cell of a large digit.");
        }
        for cell in run(&buf, "°C") {
            assert_eq!(cell.fg, colour, "A cell of the unit.");
        }
    }
}

#[test]
fn a_stat_tile_with_unit_color_draws_the_small_unit_in_the_colour_of_the_digits() {
    let theme = Theme::default();
    for rule in all_rules() {
        let colour = rule.colour(&theme, theme.series_color(0));
        let buf = stat(rule.options(true), &theme, 10, 3);
        assert_unit_has_colour(&buf, colour, "the small form of a tile");
    }
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_stat_tile_alone() {
    let theme = Theme::default();
    for rule in all_rules() {
        let small_plain = stat(rule.options(false), &theme, 10, 3);
        let small_coloured = stat(rule.options(true), &theme, 10, 3);
        assert_only_the_unit_differs(&small_plain, &small_coloured, "the small form");
        let large_plain = stat(rule.options(false), &theme, 20, 5);
        let large_coloured = stat(rule.options(true), &theme, 20, 5);
        assert_eq!(
            symbols(&large_plain),
            symbols(&large_coloured),
            "The option changes no symbol of the large form."
        );
    }
}

#[test]
fn the_small_chart_of_a_tile_keeps_its_colour_for_each_value_of_unit_color() {
    let theme = Theme::default();
    let rule = Rule::gradient();
    let plain = stat(rule.options(false), &theme, 20, 10);
    let coloured = stat(rule.options(true), &theme, 20, 10);
    assert_eq!(symbols(&plain), symbols(&coloured));
    // The two rows at the bottom hold the small chart.
    for y in 8..10 {
        for x in 0..20 {
            assert_eq!(
                plain[(x, y)].style(),
                coloured[(x, y)].style(),
                "The chart cell {x},{y}."
            );
        }
    }
}

// The gauge panel.

/// Draws a gauge panel of one meter in a panel of 40 columns. The bar takes 38
/// columns, and the label stands in the middle of the bar. The range of the
/// panel decides which cells of the label stand on the filled part of the bar.
fn gauge(options: PanelOptions<'_>, theme: &Theme) -> Buffer {
    let frames = one_temperature();
    let panel = GaugePanel::new("temp", PanelData::Frames(&frames), theme).options(options);
    draw(panel, 40, 3)
}

/// Returns the options of a gauge whose range ends at `max`.
fn gauge_options(rule: &Rule, unit_color: bool, max: f64) -> PanelOptions<'_> {
    PanelOptions {
        max: Some(max),
        ..rule.options(unit_color)
    }
}

/// Returns the colour that the gauge draws for the value 53 in the range 0 to
/// `max`.
fn gauge_colour(rule: &Rule, theme: &Theme, max: f64) -> Color {
    match rule {
        // The default gradient has three equal parts.
        Rule::Gradient(_) if 53.0 / max < 1.0 / 3.0 => Color::Green,
        Rule::Gradient(_) if 53.0 / max < 2.0 / 3.0 => Color::Yellow,
        Rule::Gradient(_) => Color::Red,
        Rule::Threshold(_) => theme.critical,
        Rule::Series => theme.series_color(0),
    }
}

#[test]
fn a_gauge_over_its_track_draws_the_digits_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    for rule in all_rules() {
        // The range 0 to 1000 leaves the label over the track of the bar.
        let colour = gauge_colour(&rule, &theme, 1000.0);
        let buf = gauge(gauge_options(&rule, false, 1000.0), &theme);
        assert_unit_is_plain(&buf, &theme, colour, "a gauge");
    }
}

#[test]
fn a_gauge_over_its_filled_bar_draws_the_unit_with_the_text_colour_on_the_bar() {
    let theme = Theme::default();
    for rule in all_rules() {
        // The range 0 to 60 fills the bar under the whole label.
        let colour = gauge_colour(&rule, &theme, 60.0);
        let buf = gauge(gauge_options(&rule, false, 60.0), &theme);
        let cells = run(&buf, "53°C");
        for cell in &cells {
            assert_eq!(cell.bg, colour, "The label stands on the bar.");
        }
        for cell in &cells[..2] {
            assert_eq!(
                cell.fg,
                Color::Reset,
                "The digit {:?} keeps the cell colours that the gauge gives it.",
                cell.symbol()
            );
        }
        for cell in &cells[2..] {
            assert_eq!(
                Some(cell.fg),
                theme.text.fg,
                "The unit cell {:?} holds the text colour.",
                cell.symbol()
            );
        }
    }
}

/// Checks that a cell of the label has the colours that the gauge widget gives
/// it. A cell on the filled part holds the colour of the bar as its background
/// and the reset colour as its foreground. Any other cell holds the colour of
/// the bar as its foreground.
fn assert_widget_colours(cell: &Cell, colour: Color) {
    if cell.bg == colour {
        assert_eq!(cell.fg, Color::Reset, "The cell {:?}.", cell.symbol());
    } else {
        assert_eq!(cell.fg, colour, "The cell {:?}.", cell.symbol());
        assert_eq!(cell.bg, Color::Reset, "The cell {:?}.", cell.symbol());
    }
}

#[test]
fn a_gauge_with_unit_color_draws_every_cell_of_the_label_as_the_widget_does() {
    let theme = Theme::default();
    for rule in all_rules() {
        // The range 0 to 100 puts the end of the filled bar inside the label.
        for max in [60.0, 100.0, 1000.0] {
            let colour = gauge_colour(&rule, &theme, max);
            let buf = gauge(gauge_options(&rule, true, max), &theme);
            for cell in run(&buf, "53°C") {
                assert_widget_colours(&cell, colour);
            }
        }
    }
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_gauge_alone() {
    let theme = Theme::default();
    for rule in all_rules() {
        for max in [60.0, 100.0, 1000.0] {
            let plain = gauge(gauge_options(&rule, false, max), &theme);
            let coloured = gauge(gauge_options(&rule, true, max), &theme);
            assert_only_the_unit_differs(&plain, &coloured, "a gauge");
        }
    }
}

// The bar gauge panel.

/// Draws a bar gauge panel of one bar.
fn bar_gauge(options: PanelOptions<'_>, theme: &Theme) -> Buffer {
    let frames = one_temperature();
    let panel = BarGaugePanel::new("temp", PanelData::Frames(&frames), theme).options(options);
    draw(panel, 40, 3)
}

#[test]
fn a_bar_gauge_draws_the_number_in_the_colour_of_the_gradient_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    let buf = bar_gauge(Rule::gradient().options(false), &theme);
    assert_unit_is_plain(&buf, &theme, Color::Yellow, "a bar gauge");
}

#[test]
fn a_bar_gauge_that_has_no_gradient_draws_the_number_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    for rule in [Rule::threshold(), Rule::Series] {
        let buf = bar_gauge(rule.options(false), &theme);
        for cell in run(&buf, "53°C") {
            assert_eq!(
                Some(cell.fg),
                theme.text.fg,
                "The cell {:?}.",
                cell.symbol()
            );
        }
    }
}

#[test]
fn a_bar_gauge_with_unit_color_draws_the_unit_in_the_colour_of_the_gradient() {
    let theme = Theme::default();
    let buf = bar_gauge(Rule::gradient().options(true), &theme);
    assert_unit_has_colour(&buf, Color::Yellow, "a bar gauge");
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_bar_gauge_alone() {
    let theme = Theme::default();
    let rule = Rule::gradient();
    let plain = bar_gauge(rule.options(false), &theme);
    let coloured = bar_gauge(rule.options(true), &theme);
    assert_only_the_unit_differs(&plain, &coloured, "a bar gauge");
}

#[test]
fn a_bar_gauge_keeps_the_colour_of_the_pad_before_the_number() {
    let theme = Theme::default();
    let frames = vec![Frame::named(
        "machine",
        vec![
            Field::time("time", vec![0, 1000]),
            Field::f64("a", vec![Some(5.0), Some(5.0)]),
            Field::f64("b", vec![Some(53.0), Some(53.0)]),
        ],
    )];
    let rule = Rule::gradient();
    let draw_with = |unit_color| {
        let panel = BarGaugePanel::new("temp", PanelData::Frames(&frames), &theme)
            .options(rule.options(unit_color));
        draw(panel, 40, 4)
    };
    let plain = draw_with(false);
    let coloured = draw_with(true);
    assert_eq!(symbols(&plain), symbols(&coloured));
    // The text 5°C is one cell shorter than the text 53°C, so it holds a pad
    // of one cell. The pad keeps its style for each value of `unit_color`.
    let (x, y) = find(&plain, "5°C").expect("The row of the series a.");
    assert_eq!(
        plain[(x - 1, y)].style(),
        coloured[(x - 1, y)].style(),
        "The pad cell."
    );
}

// The table panel.

/// Draws a table panel.
fn table(options: PanelOptions<'_>, theme: &Theme, frames: &[Frame], width: u16) -> Buffer {
    let panel = TablePanel::new("temp", PanelData::Frames(frames), theme).options(options);
    draw(panel, width, 5)
}

/// The rules that colour the number of a table or of a top panel.
fn coloured_rules() -> [Rule; 2] {
    [Rule::gradient(), Rule::threshold()]
}

#[test]
fn a_table_draws_the_digits_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = table(rule.options(false), &theme, &frames, 30);
        assert_unit_is_plain(&buf, &theme, colour, "a table");
    }
}

#[test]
fn a_table_that_states_the_colour_of_no_rule_draws_the_unit_as_the_number() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    let buf = table(Rule::Series.options(false), &theme, &frames, 30);
    for cell in run(&buf, "53°C") {
        assert_eq!(
            Some(cell.fg),
            theme.text.fg,
            "The cell {:?}.",
            cell.symbol()
        );
    }
}

#[test]
fn a_table_with_unit_color_draws_the_unit_in_the_colour_of_the_digits() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = table(rule.options(true), &theme, &frames, 30);
        assert_unit_has_colour(&buf, colour, "a table");
    }
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_table_alone() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let plain = table(rule.options(false), &theme, &frames, 30);
        let coloured = table(rule.options(true), &theme, &frames, 30);
        assert_only_the_unit_differs(&plain, &coloured, "a table");
    }
}

#[test]
fn a_table_column_that_shortens_its_numbers_keeps_its_width_and_the_split() {
    let theme = Theme::default();
    let config = FieldConfig {
        width: Some(5),
        ..FieldConfig::default()
    };
    let frames = two_columns(vec![Some(12.34567)], config);
    let rule = Rule::gradient();
    let options = |unit_color| PanelOptions {
        unit: Some("seconds"),
        ..rule.options(unit_color)
    };
    let plain = table(options(false), &theme, &frames, 30);
    let coloured = table(options(true), &theme, &frames, 30);
    assert_eq!(
        symbols(&plain),
        symbols(&coloured),
        "The option changes no symbol, and the column keeps its width."
    );
    // The text 12.35s needs 6 cells, so the column draws 12.3s in 5 cells.
    let cells = run(&plain, "12.3s");
    for cell in &cells[..4] {
        assert_eq!(cell.fg, Color::Green, "The digit {:?}.", cell.symbol());
    }
    assert_eq!(Some(cells[4].fg), theme.text.fg, "The unit s.");
    for cell in run(&coloured, "12.3s") {
        assert_eq!(cell.fg, Color::Green, "The cell {:?}.", cell.symbol());
    }
}

#[test]
fn a_table_keeps_the_symbol_of_a_number_that_does_not_fit_for_each_unit_color() {
    let theme = Theme::default();
    let config = FieldConfig {
        width: Some(2),
        ..FieldConfig::default()
    };
    let frames = two_columns(vec![Some(53.0)], config);
    let rule = Rule::gradient();
    let plain = table(rule.options(false), &theme, &frames, 30);
    let coloured = table(rule.options(true), &theme, &frames, 30);
    assert_eq!(symbols(&plain), symbols(&coloured));
    let cell = run(&plain, "—");
    assert_eq!(cell[0].style(), run(&coloured, "—")[0].style());
}

// The top panel.

/// Draws a top panel.
fn top(options: PanelOptions<'_>, theme: &Theme, frames: &[Frame]) -> Buffer {
    let panel = TopPanel::new("temp", PanelData::Frames(frames), theme)
        .sort_by("temp")
        .options(options);
    draw(panel, 30, 5)
}

#[test]
fn a_top_panel_draws_the_digits_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = top(rule.options(false), &theme, &frames);
        assert_unit_is_plain(&buf, &theme, colour, "a top panel");
    }
}

#[test]
fn a_top_panel_with_unit_color_draws_the_unit_in_the_colour_of_the_digits() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = top(rule.options(true), &theme, &frames);
        assert_unit_has_colour(&buf, colour, "a top panel");
    }
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_top_panel_alone() {
    let theme = Theme::default();
    let frames = two_columns(vec![Some(53.0)], FieldConfig::default());
    for rule in coloured_rules() {
        let plain = top(rule.options(false), &theme, &frames);
        let coloured = top(rule.options(true), &theme, &frames);
        assert_only_the_unit_differs(&plain, &coloured, "a top panel");
    }
}

// The part `value` of a grid panel.

/// The name of the one target of the grid.
const TARGETS: [Option<&str>; 1] = [Some("heat")];

/// Returns one frame of the target `heat` that holds the series of core 0.
fn heat() -> Vec<Frame> {
    let mut frame = Frame::new(vec![
        Field::time("time", vec![0, 1000]),
        Field::f64("cpu", vec![Some(40.0), Some(53.0)]).with_label("core", "0"),
    ]);
    frame.target = Some("heat".into());
    vec![frame]
}

/// Draws a grid panel that holds a label and a value.
fn grid(options: PanelOptions<'_>, theme: &Theme) -> Buffer {
    let frames = heat();
    let parts = [
        GridPart::Label {
            pattern: "C{{core}}",
            width: None,
            flex: None,
            min_width: None,
        },
        GridPart::Value {
            target: "heat",
            options,
            width: None,
            flex: None,
            min_width: None,
        },
    ];
    let panel = GridPanel::new("cores", PanelData::Frames(&frames), theme)
        .by("core")
        .parts(&parts)
        .targets(&TARGETS);
    draw(panel, 30, 3)
}

#[test]
fn a_grid_value_draws_the_digits_in_the_colour_and_the_unit_in_plain_text() {
    let theme = Theme::default();
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = grid(rule.options(false), &theme);
        assert_unit_is_plain(&buf, &theme, colour, "a grid value");
    }
}

#[test]
fn a_grid_value_with_unit_color_draws_the_unit_in_the_colour_of_the_digits() {
    let theme = Theme::default();
    for rule in coloured_rules() {
        let colour = rule.colour(&theme, Color::Reset);
        let buf = grid(rule.options(true), &theme);
        assert_unit_has_colour(&buf, colour, "a grid value");
    }
}

#[test]
fn the_option_unit_color_changes_the_style_of_the_unit_of_a_grid_value_alone() {
    let theme = Theme::default();
    for rule in coloured_rules() {
        let plain = grid(rule.options(false), &theme);
        let coloured = grid(rule.options(true), &theme);
        assert_only_the_unit_differs(&plain, &coloured, "a grid value");
    }
}

#[test]
fn a_grid_value_keeps_the_split_when_a_shorter_text_of_the_number_fits() {
    let theme = Theme::default();
    let frames = vec![{
        let mut frame = Frame::new(vec![
            Field::time("time", vec![0, 1000]),
            Field::f64("cpu", vec![Some(1.0), Some(12.34567)]).with_label("core", "0"),
        ]);
        frame.target = Some("heat".into());
        frame
    }];
    let rule = Rule::gradient();
    let draw_with = |unit_color| {
        let options = PanelOptions {
            unit: Some("seconds"),
            ..rule.options(unit_color)
        };
        let parts = [GridPart::Value {
            target: "heat",
            options,
            width: Some(5),
            flex: None,
            min_width: None,
        }];
        let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
            .by("core")
            .parts(&parts)
            .targets(&TARGETS);
        draw(panel, 20, 3)
    };
    let plain = draw_with(false);
    let coloured = draw_with(true);
    assert_eq!(symbols(&plain), symbols(&coloured));
    let cells = run(&plain, "12.3s");
    assert_eq!(cells[0].fg, Color::Green);
    assert_eq!(Some(cells[4].fg), theme.text.fg, "The unit s.");
    assert_eq!(run(&coloured, "12.3s")[4].fg, Color::Green);
}
