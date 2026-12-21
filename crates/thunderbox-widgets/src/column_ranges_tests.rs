//! Tests of the range of the gradient for each column of a table panel and a
//! top panel.
//!
//! The method [`SheetPanel::ranges`] gives a column the range of its own. A
//! table panel colours each column of numbers with the gradient. Each column
//! takes the entry of the method first, and then the `min` and the `max` of
//! the panel. It then takes the range of the data source, and then its own
//! numbers. A top panel colours the column of its field `sort`, and each
//! column that the method names, whatever column gives the order. ADR 0208 in
//! `docs/contributor/adr` records the rules.

use std::collections::BTreeMap;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, Frame, Gradient, Values};

use crate::{PanelData, PanelOptions, SheetPanel, TablePanel, Theme, TopPanel};

/// Returns one frame of three processes with two columns of numbers of two
/// units.
///
/// The column `cpu` holds 15, 45, and 60, which are shares of 100. The
/// column `mem` holds 200, 400, and 700, which are counts of up to 800.
fn mixed() -> Vec<Frame> {
    vec![Frame::named(
        "processes",
        vec![
            Field {
                name: "name".into(),
                values: Values::Str(vec![
                    Some("idle".into()),
                    Some("editor".into()),
                    Some("cargo".into()),
                ]),
                ..Default::default()
            },
            Field::f64("cpu", vec![Some(15.0), Some(45.0), Some(60.0)]),
            Field::f64("mem", vec![Some(200.0), Some(400.0), Some(700.0)]),
        ],
    )]
}

/// Returns the table of one range for the header `header`.
fn one_range(header: &str, low: f64, high: f64) -> BTreeMap<String, [f64; 2]> {
    BTreeMap::from([(header.to_string(), [low, high])])
}

/// Returns the options of a panel with the default gradient and the range
/// 0 to 100.
fn percent_gradient(gradient: &Gradient) -> PanelOptions<'_> {
    PanelOptions {
        min: Some(0.0),
        max: Some(100.0),
        gradient: Some(gradient),
        ..Default::default()
    }
}

/// Draws the panel in an area of 40 by 7 cells.
fn draw<K>(panel: &SheetPanel<'_, K>) -> Buffer {
    let area = Rect::new(0, 0, 40, 7);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the lines of the buffer as one text, for the message of a test.
fn text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Checks the colour of each number of the list.
fn assert_colours(buf: &Buffer, wanted: &[(&str, Option<Color>)]) {
    let out = text(buf);
    for (cell, want) in wanted {
        assert_eq!(
            crate::panel::colour_of(buf, cell),
            *want,
            "The number {cell}. {out}"
        );
    }
}

#[test]
fn a_table_gives_the_range_of_the_panel_to_each_column_with_no_range_of_its_own() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .options(percent_gradient(&gradient));
    // The range 0 to 100 fits the column cpu. Each number of the column mem
    // is above 100, so each takes the colour of the top of the range.
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Yellow)),
            ("60", Some(Color::Yellow)),
            ("200", Some(Color::Red)),
            ("400", Some(Color::Red)),
            ("700", Some(Color::Red)),
        ],
    );
}

#[test]
fn a_range_of_a_column_of_a_table_replaces_the_range_of_the_panel_for_that_column() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let ranges = one_range("mem", 0.0, 800.0);
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    // The column mem takes the range 0 to 800. The column cpu names no
    // range, so it keeps the range 0 to 100 of the panel, and not the range
    // 0 to 60 of its own numbers.
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Yellow)),
            ("60", Some(Color::Yellow)),
            ("200", Some(Color::Green)),
            ("400", Some(Color::Yellow)),
            ("700", Some(Color::Red)),
        ],
    );
}

#[test]
fn a_range_of_a_column_of_a_table_replaces_the_numbers_of_the_column() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let ranges = one_range("cpu", 0.0, 50.0);
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .options(PanelOptions {
            gradient: Some(&gradient),
            ..Default::default()
        })
        .ranges(&ranges);
    // The panel states no range. The column cpu takes 0 to 50, so 45 and 60
    // stand in the last third. The column mem takes 0 to 700, the range of
    // its own numbers and zero.
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Red)),
            ("60", Some(Color::Red)),
            ("200", Some(Color::Green)),
            ("400", Some(Color::Yellow)),
            ("700", Some(Color::Red)),
        ],
    );
}

/// A table panel of two frames writes the name of the frame and a full stop
/// before the name of each column. A range names that whole header.
#[test]
fn a_range_of_a_table_names_the_header_with_the_name_of_its_frame() {
    let theme = Theme::default();
    let frames = vec![
        Frame::named("one", vec![Field::f64("load", vec![Some(100.0)])]),
        Frame::named("two", vec![Field::f64("load", vec![Some(200.0)])]),
    ];
    let gradient = Gradient::default();
    let ranges = BTreeMap::from([
        ("one.load".to_string(), [0.0, 120.0]),
        ("load".to_string(), [0.0, 900.0]),
    ]);
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    // The column one.load takes 0 to 120. The column two.load names no
    // range, because the entry load matches no header, so it takes 0 to 100.
    assert_colours(
        &draw(&panel),
        &[("100", Some(Color::Red)), ("200", Some(Color::Red))],
    );
    let ranges = one_range("two.load", 0.0, 900.0);
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    assert_colours(
        &draw(&panel),
        &[("100", Some(Color::Red)), ("200", Some(Color::Green))],
    );
}

/// A table panel with no gradient reads no range. Each number keeps the
/// colour of the text.
#[test]
fn a_table_with_no_gradient_draws_no_colour_of_a_range() {
    let theme = Theme::default();
    let frames = mixed();
    let ranges = one_range("mem", 0.0, 800.0);
    let panel = TablePanel::new("processes", PanelData::Frames(&frames), &theme).ranges(&ranges);
    assert_colours(
        &draw(&panel),
        &[("200", theme.text.fg), ("700", theme.text.fg)],
    );
}

#[test]
fn a_top_panel_colours_the_column_of_the_dashboard_with_its_own_range() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let ranges = one_range("cpu", 0.0, 50.0);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("cpu")
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    // The entry 0 to 50 wins over the range 0 to 100 of the panel. The column
    // mem does not give the order, so it keeps the colour of the text.
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Red)),
            ("60", Some(Color::Red)),
            ("200", theme.text.fg),
            ("700", theme.text.fg),
        ],
    );
}

/// A top panel colours each column that `ranges` names with the gradient, and
/// with the range of its entry. The column of the dashboard keeps the range of
/// the panel.
#[test]
fn a_top_panel_colours_each_column_that_ranges_names_with_its_own_range() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let ranges = one_range("mem", 0.0, 800.0);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("cpu")
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Yellow)),
            ("60", Some(Color::Yellow)),
            ("200", Some(Color::Green)),
            ("400", Some(Color::Yellow)),
            ("700", Some(Color::Red)),
        ],
    );
}

/// A key of the sort moves the order and no colour. The column of the
/// dashboard and each column that `ranges` names keep the gradient, as rule 4
/// of ADR 0188 states for each field of the panel.
#[test]
fn a_key_of_the_sort_changes_no_colour_of_a_top_panel() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let ranges = one_range("mem", 0.0, 800.0);
    for chosen in ["mem", "cpu", "name"] {
        let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
            .sort_by("cpu")
            .choose_sort(chosen)
            .options(percent_gradient(&gradient))
            .ranges(&ranges);
        let buf = draw(&panel);
        assert_colours(
            &buf,
            &[
                ("15", Some(Color::Green)),
                ("45", Some(Color::Yellow)),
                ("60", Some(Color::Yellow)),
                ("200", Some(Color::Green)),
                ("400", Some(Color::Yellow)),
                ("700", Some(Color::Red)),
            ],
        );
    }
}

/// A column that `ranges` does not name takes no gradient, also when a key
/// chose that column. The `min` and the `max` of the panel therefore reach
/// the column of the dashboard alone.
#[test]
fn a_column_that_ranges_does_not_name_takes_no_gradient_after_a_key_of_the_sort() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient::default();
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("cpu")
        .choose_sort("mem")
        .options(percent_gradient(&gradient));
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("60", Some(Color::Yellow)),
            ("200", theme.text.fg),
            ("700", theme.text.fg),
        ],
    );
}

/// The levels of a gradient hold values in the unit of the column of the
/// dashboard. Another column that `ranges` names takes the colours of the
/// gradient in equal parts of its own range.
#[test]
fn a_column_that_ranges_names_takes_no_level_of_the_gradient() {
    let theme = Theme::default();
    let frames = mixed();
    let gradient = Gradient {
        levels: vec![20.0, 40.0],
        ..Gradient::default()
    };
    let ranges = one_range("mem", 0.0, 800.0);
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("cpu")
        .options(percent_gradient(&gradient))
        .ranges(&ranges);
    // The levels 20 and 40 divide the column cpu. They would give each number
    // of mem the colour red.
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(Color::Green)),
            ("45", Some(Color::Red)),
            ("60", Some(Color::Red)),
            ("200", Some(Color::Green)),
            ("400", Some(Color::Yellow)),
            ("700", Some(Color::Red)),
        ],
    );
}

/// A top panel with no gradient keeps the rule of ADR 0188: the settings stay
/// with the column of the dashboard, and a key moves no colour.
#[test]
fn a_top_panel_with_no_gradient_keeps_its_thresholds_on_its_own_column() {
    let theme = Theme::default();
    let frames = mixed();
    let thresholds = [thunderbox_core::Threshold {
        value: 0.0,
        color: "critical".into(),
    }];
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("cpu")
        .choose_sort("mem")
        .options(PanelOptions {
            thresholds: &thresholds,
            ..Default::default()
        });
    assert_colours(
        &draw(&panel),
        &[
            ("15", Some(theme.critical)),
            ("60", Some(theme.critical)),
            ("200", theme.text.fg),
            ("700", theme.text.fg),
        ],
    );
}
