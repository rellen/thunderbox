//! Tests of the reverse order of a sheet panel, and of the columns that take
//! the thresholds of a top panel.
//!
//! ADR 0202 in `docs/contributor/adr` records the reverse order. ADR 0195
//! records the field `threshold_columns`.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, FieldConfig, Frame, Threshold, Values};

use crate::{PanelData, PanelOptions, SheetPanel, TablePanel, Theme, TopPanel};

/// The names of the five processes of [`processes`], in the order of the
/// data.
const NAMES: [&str; 5] = ["alpha", "bravo", "charlie", "delta", "echo"];

/// Returns one frame that holds five processes.
///
/// The column `lazy` holds 80, 60, 40, 20, and no value, in the order of
/// [`NAMES`]. It names the column `cpu` in its field `lift_by`. The column
/// `cpu` holds 1 for each process, except the process `alpha`, which holds 50.
fn processes() -> Vec<Frame> {
    vec![Frame::named(
        "processes",
        vec![
            Field {
                name: "name".into(),
                values: Values::Str(NAMES.iter().map(|n| Some((*n).to_string())).collect()),
                ..Default::default()
            },
            Field::f64(
                "cpu",
                vec![Some(50.0), Some(1.0), Some(1.0), Some(1.0), Some(1.0)],
            ),
            Field::f64(
                "lazy",
                vec![Some(80.0), Some(60.0), Some(40.0), Some(20.0), None],
            )
            .with_config(FieldConfig {
                lift_by: Some("cpu".to_string()),
                ..Default::default()
            }),
        ],
    )]
}

/// Draws the panel, and returns its lines.
fn lines<K>(panel: &SheetPanel<'_, K>) -> (Buffer, Vec<String>) {
    let area = Rect::new(0, 0, 40, 8);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    let lines = (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect();
    (buf, lines)
}

/// Returns the names of the processes in the order that the panel drew them.
fn names_in_order<K>(panel: &SheetPanel<'_, K>) -> Vec<&'static str> {
    let (_, lines) = lines(panel);
    lines
        .iter()
        .filter_map(|line| NAMES.iter().copied().find(|name| line.contains(name)))
        .collect()
}

/// Returns the colour of the text `value` in the row of the process `name`.
/// The value must stand at the right of the name.
///
/// A border character takes more than one byte of UTF-8, so the function
/// counts the characters before the value to find its cell.
fn colour_of<K>(panel: &SheetPanel<'_, K>, name: &str, value: &str) -> Option<Color> {
    let (buf, lines) = lines(panel);
    let (y, line) = lines.iter().enumerate().find(|(_, l)| l.contains(name))?;
    let start = line.find(name)? + name.len();
    let byte = start + line[start..].find(value)?;
    let x = line[..byte].chars().count();
    buf[(u16::try_from(x).ok()?, u16::try_from(y).ok()?)]
        .fg
        .into()
}

#[test]
fn the_reverse_order_puts_the_smallest_number_first_and_a_row_with_no_value_last() {
    let theme = Theme::default();
    let frames = processes();
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .reverse(true);
    assert_eq!(
        names_in_order(&panel),
        vec!["delta", "charlie", "bravo", "alpha", "echo"],
        "The row echo holds no value, so it stays last."
    );
}

#[test]
fn a_reversed_order_lifts_no_row() {
    let theme = Theme::default();
    let frames = processes();
    let plain = TopPanel::new("processes", PanelData::Frames(&frames), &theme).sort_by("lazy");
    assert_eq!(names_in_order(&plain)[0], "alpha");
    // In the reverse order, alpha comes fourth. Its share 50 now is above the
    // high limit 30, so a lift would move it to the top.
    let reversed = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .reverse(true);
    assert_eq!(
        names_in_order(&reversed),
        vec!["delta", "charlie", "bravo", "alpha", "echo"],
        "A reversed order lifts no row, as in btop."
    );
}

#[test]
fn the_arrow_of_a_reversed_column_points_the_other_way() {
    let theme = Theme::default();
    let frames = processes();
    let header = |reversed: bool| {
        let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
            .sort_by("lazy")
            .reverse(reversed);
        lines(&panel).1[1].clone()
    };
    assert!(header(false).contains("▼lazy"), "{}", header(false));
    assert!(header(true).contains("▲lazy"), "{}", header(true));
    let name = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("name")
        .reverse(true);
    let line = lines(&name).1[1].clone();
    assert!(line.contains("name▼"), "{line}");
    assert_eq!(
        names_in_order(&name),
        vec!["echo", "delta", "charlie", "bravo", "alpha"],
        "A reversed column of text puts its text from Z to A."
    );
}

#[test]
fn a_table_panel_reverses_the_order_of_a_column_and_not_the_order_of_the_data() {
    let theme = Theme::default();
    let frames = processes();
    let by_column = TablePanel::new("processes", PanelData::Frames(&frames), &theme)
        .choose_sort("lazy")
        .reverse(true);
    assert_eq!(
        names_in_order(&by_column),
        vec!["delta", "charlie", "bravo", "alpha", "echo"]
    );
    let header = lines(&by_column).1[1].clone();
    assert!(
        header.contains("▲lazy"),
        "The arrow of a reversed column of numbers points up: {header}"
    );
    let by_data = TablePanel::new("processes", PanelData::Frames(&frames), &theme).reverse(true);
    assert_eq!(
        names_in_order(&by_data),
        NAMES.to_vec(),
        "The order of the data has no reverse order."
    );
}

/// The thresholds of the two tests below give the colour `critical` to each
/// value of 45 or more.
#[test]
fn a_threshold_column_keeps_its_colour_while_the_column_of_the_dashboard_sorts() {
    let theme = Theme::default();
    let frames = processes();
    let list = [Threshold {
        value: 45.0,
        color: "critical".to_string(),
    }];
    let named = vec!["cpu".to_string()];
    let options = || PanelOptions {
        thresholds: &list,
        ..PanelOptions::default()
    };
    let with = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .options(options())
        .threshold_columns(&named);
    assert_eq!(
        colour_of(&with, "alpha", "50"),
        Some(theme.critical),
        "The column cpu takes the thresholds of the panel."
    );
    assert_eq!(
        colour_of(&with, "alpha", "80"),
        Some(theme.critical),
        "The column lazy of the field sort keeps them."
    );
    let without = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .options(options());
    assert_ne!(
        colour_of(&without, "alpha", "50"),
        Some(theme.critical),
        "With no field, the thresholds colour the column of the field sort alone."
    );
}

#[test]
fn the_column_of_the_dashboard_keeps_its_colour_while_a_threshold_column_sorts() {
    let theme = Theme::default();
    let frames = processes();
    let list = [Threshold {
        value: 45.0,
        color: "critical".to_string(),
    }];
    let named = vec!["cpu".to_string()];
    let panel = TopPanel::new("processes", PanelData::Frames(&frames), &theme)
        .sort_by("lazy")
        .choose_sort("cpu")
        .options(PanelOptions {
            thresholds: &list,
            ..PanelOptions::default()
        })
        .threshold_columns(&named);
    assert_eq!(colour_of(&panel, "alpha", "50"), Some(theme.critical));
    assert_eq!(colour_of(&panel, "alpha", "80"), Some(theme.critical));
    assert_ne!(
        colour_of(&panel, "bravo", "1"),
        Some(theme.critical),
        "The share 1 of bravo is below the threshold 45."
    );
}
