//! The tests of the rule that a heading is bold.
//!
//! The title of a panel and the header of a table are headings. The default
//! theme holds the bold modifier of both. A panel adds no modifier of its own,
//! so a program that embeds a panel with its own theme keeps its own styles.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Modifier, Style};
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, Frame};
use thunderbox_widgets::{
    BarGaugePanel, GaugePanel, GridPanel, PanelData, RowPanel, StatPanel, TablePanel, Theme,
    TimeSeriesPanel, TopPanel,
};

/// The title of each panel.
const TITLE: &str = "CPU";

/// Returns one frame that holds two series.
fn two_series() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..20).map(|i| i * 1000).collect();
    let user: Vec<Option<f64>> = (0..20).map(|i| Some(f64::from(i) * 4.0)).collect();
    let system: Vec<Option<f64>> = (0..20).map(|i| Some(80.0 - f64::from(i) * 3.0)).collect();
    vec![Frame::named(
        "cpu",
        vec![
            Field::time("time", stamps),
            Field::f64("user", user),
            Field::f64("system", system),
        ],
    )]
}

/// Draws a widget into a buffer of 40 cells by 10 rows.
fn draw(widget: impl Widget) -> Buffer {
    let area = Rect::new(0, 0, 40, 10);
    let mut buf = Buffer::empty(area);
    widget.render(area, &mut buf);
    buf
}

/// Returns the modifiers of the cells of the top border that hold the title.
fn title_modifiers(buf: &Buffer) -> Vec<Modifier> {
    let row: String = (0..buf.area.width)
        .map(|x| buf[(x, 0)].symbol().to_string())
        .collect();
    let start = row.find(TITLE).expect("The top border holds the title.");
    let start = row[..start].chars().count() as u16;
    (start..start + TITLE.len() as u16)
        .map(|x| buf[(x, 0)].modifier)
        .collect()
}

/// Asserts that each cell of the title is bold.
fn assert_bold_title(buf: &Buffer, what: &str) {
    let mods = title_modifiers(buf);
    assert!(
        mods.iter().all(|m| m.contains(Modifier::BOLD)),
        "The title of {what} must be bold. {mods:?}"
    );
}

/// Returns the cells of one row that hold text.
fn text_cells(buf: &Buffer, y: u16) -> Vec<(String, Modifier)> {
    (0..buf.area.width)
        .map(|x| &buf[(x, y)])
        .filter(|c| c.symbol().trim().chars().any(char::is_alphanumeric))
        .map(|c| (c.symbol().to_string(), c.modifier))
        .collect()
}

#[test]
fn the_default_theme_gives_a_bold_title_and_a_bold_header() {
    let theme = Theme::default();
    assert!(theme.title.add_modifier.contains(Modifier::BOLD));
    assert!(theme.header.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn each_kind_of_panel_draws_a_bold_title() {
    let theme = Theme::default();
    let f = two_series();
    let data = || PanelData::Frames(&f);
    assert_bold_title(
        &draw(TimeSeriesPanel::new(TITLE, data(), &theme)),
        "a time series panel",
    );
    assert_bold_title(&draw(StatPanel::new(TITLE, data(), &theme)), "a stat panel");
    assert_bold_title(
        &draw(GaugePanel::new(TITLE, data(), &theme)),
        "a gauge panel",
    );
    assert_bold_title(
        &draw(BarGaugePanel::new(TITLE, data(), &theme)),
        "a bar gauge panel",
    );
    assert_bold_title(
        &draw(TablePanel::new(TITLE, data(), &theme)),
        "a table panel",
    );
    assert_bold_title(
        &draw(TopPanel::new(TITLE, data(), &theme).sort_by("user")),
        "a top panel",
    );
    assert_bold_title(&draw(GridPanel::new(TITLE, data(), &theme)), "a grid panel");
}

#[test]
fn a_panel_that_shows_a_message_draws_a_bold_title() {
    let theme = Theme::default();
    for (name, data) in [
        ("loading", PanelData::Loading),
        ("an error", PanelData::Error("The data source failed.")),
        ("no data", PanelData::Frames(&[])),
    ] {
        assert_bold_title(
            &draw(TimeSeriesPanel::new(TITLE, data, &theme)),
            &format!("a panel that shows {name}"),
        );
    }
}

#[test]
fn a_panel_that_holds_the_focus_draws_a_bold_title() {
    let theme = Theme::default();
    let f = two_series();
    assert_bold_title(
        &draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme).focused(true)),
        "a focused panel",
    );
    assert_bold_title(
        &draw(StatPanel::new(TITLE, PanelData::Loading, &theme).focused(true)),
        "a focused panel that shows a message",
    );
}

#[test]
fn a_row_panel_draws_a_bold_title_open_and_collapsed() {
    let theme = Theme::default();
    for collapsed in [false, true] {
        let buf = draw(RowPanel::new(TITLE, &theme).collapsed(collapsed));
        assert_bold_title(&buf, &format!("a row panel, collapsed {collapsed}"));
    }
}

#[test]
fn the_header_of_a_table_is_bold_and_the_body_is_not() {
    let theme = Theme::default();
    let f = two_series();
    let buf = draw(TablePanel::new(TITLE, PanelData::Frames(&f), &theme));
    let header = text_cells(&buf, 1);
    assert!(!header.is_empty(), "The header holds text.");
    assert!(
        header.iter().all(|(_, m)| m.contains(Modifier::BOLD)),
        "Each cell of the header must be bold. {header:?}"
    );
    for y in 2..9 {
        let body = text_cells(&buf, y);
        assert!(
            body.iter().all(|(_, m)| !m.contains(Modifier::BOLD)),
            "The body must not be bold. Row {y}: {body:?}"
        );
    }
}

#[test]
fn the_header_of_a_top_panel_is_bold_and_the_body_is_not() {
    let theme = Theme::default();
    let f = two_series();
    let buf = draw(TopPanel::new(TITLE, PanelData::Frames(&f), &theme).sort_by("user"));
    let header = text_cells(&buf, 1);
    assert!(!header.is_empty(), "The header holds text.");
    assert!(
        header.iter().all(|(_, m)| m.contains(Modifier::BOLD)),
        "Each cell of the header must be bold. {header:?}"
    );
    for y in 2..9 {
        let body = text_cells(&buf, y);
        assert!(
            body.iter().all(|(_, m)| !m.contains(Modifier::BOLD)),
            "The body must not be bold. Row {y}: {body:?}"
        );
    }
}

#[test]
fn the_header_of_the_column_that_gives_the_order_is_bold_and_underlined() {
    let theme = Theme::default();
    let f = two_series();
    let buf = draw(TopPanel::new(TITLE, PanelData::Frames(&f), &theme).sort_by("user"));
    let marked: Vec<Modifier> = (0..buf.area.width)
        .map(|x| buf[(x, 1)].modifier)
        .filter(|m| m.contains(Modifier::UNDERLINED))
        .collect();
    assert!(!marked.is_empty(), "The underline stays.");
    assert!(
        marked.iter().all(|m| m.contains(Modifier::BOLD)),
        "The underlined header is bold too. {marked:?}"
    );
}

#[test]
fn a_theme_with_a_plain_title_gives_a_plain_title_and_a_plain_header() {
    let theme = Theme {
        title: Style::default(),
        header: Style::default(),
        ..Theme::default()
    };
    let f = two_series();
    let data = || PanelData::Frames(&f);
    for buf in [
        draw(TimeSeriesPanel::new(TITLE, data(), &theme)),
        draw(TablePanel::new(TITLE, data(), &theme)),
        draw(RowPanel::new(TITLE, &theme)),
    ] {
        let mods = title_modifiers(&buf);
        assert!(
            mods.iter().all(|m| !m.contains(Modifier::BOLD)),
            "A panel adds no modifier of its own. {mods:?}"
        );
    }
    let buf = draw(TablePanel::new(TITLE, data(), &theme));
    assert!(
        text_cells(&buf, 1)
            .iter()
            .all(|(_, m)| !m.contains(Modifier::BOLD)),
        "A table adds no modifier to its header."
    );
}

#[test]
fn the_labels_of_an_axis_and_of_a_legend_are_not_bold() {
    let theme = Theme::default();
    let f = two_series();
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    for y in 1..10 {
        let cells = text_cells(&buf, y);
        assert!(
            cells.iter().all(|(_, m)| !m.contains(Modifier::BOLD)),
            "Row {y} holds an axis label or a legend. It must not be bold. {cells:?}"
        );
    }
}
