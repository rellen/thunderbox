//! The tests of the rule that a title can have padding on each side.
//!
//! The padding is a field of the theme. The panels draw it in the top border,
//! and the default theme draws the border of the version that had no such field.
//! ADR 0112 in `docs/contributor/adr` states the rules.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier, Style};
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use ratatui_widgets::block::Block;
use ratatui_widgets::borders::BorderType;
use thunderbox_core::{Field, Frame, TitlePadding};
use thunderbox_widgets::{
    BarGaugePanel, GaugePanel, GridPanel, PanelData, RowPanel, StatPanel, TablePanel, Theme,
    TimeSeriesPanel, TopPanel,
};

/// The title of each panel.
const TITLE: &str = "CPU";

/// Returns the theme with this padding.
fn padded(padding: TitlePadding) -> Theme {
    Theme {
        title_padding: padding,
        ..Theme::default()
    }
}

/// Returns a theme whose border, focused border, and title differ in colour.
fn coloured(padding: TitlePadding) -> Theme {
    Theme {
        border: Style::default().fg(Color::Red),
        border_focused: Style::default().fg(Color::Green),
        title: Style::default()
            .fg(Color::Blue)
            .add_modifier(Modifier::BOLD),
        title_padding: padding,
        ..Theme::default()
    }
}

/// Returns one frame that holds two series, and a table can show it.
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

/// Returns the text of the top row.
fn top(buf: &Buffer) -> String {
    (0..buf.area.width)
        .map(|x| buf[(x, 0)].symbol().to_string())
        .collect()
}

/// The top border of a panel of 40 cells, in each form.
fn border(inner: &str) -> String {
    let fill = 38 - inner.chars().count();
    format!("╭{inner}{}╮", "─".repeat(fill))
}

#[test]
fn the_form_none_draws_the_border_of_the_version_that_had_no_padding() {
    let f = two_series();
    let buf = draw(TimeSeriesPanel::new(
        TITLE,
        PanelData::Frames(&f),
        &Theme::default(),
    ));
    assert_eq!(top(&buf), border("CPU"));
}

#[test]
fn the_default_theme_draws_the_top_border_cell_for_cell_as_a_plain_block_does() {
    let theme = Theme::default();
    let f = two_series();
    let area = Rect::new(0, 0, 40, 10);
    let mut old = Buffer::empty(area);
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border)
        .title(Line::from(Span::styled(TITLE, theme.title)))
        .render(area, &mut old);
    let new = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    for x in 0..40 {
        assert_eq!(new[(x, 0)], old[(x, 0)], "The cell {x} of the top row.");
    }
}

#[test]
fn the_default_theme_states_no_padding() {
    assert_eq!(Theme::default().title_padding, TitlePadding::None);
}

#[test]
fn each_form_draws_its_top_border_in_a_panel() {
    let f = two_series();
    let text = |left: &str, right: &str| TitlePadding::Text {
        left: left.to_string(),
        right: right.to_string(),
    };
    for (padding, want) in [
        (TitlePadding::None, border("CPU")),
        (TitlePadding::Space, border(" CPU ")),
        (TitlePadding::Corners, border("─╮CPU╭")),
        (TitlePadding::Square, border("─┐CPU┌")),
        (text("┤ ", " ├"), border("─┤ CPU ├")),
    ] {
        let buf = draw(TimeSeriesPanel::new(
            TITLE,
            PanelData::Frames(&f),
            &padded(padding.clone()),
        ));
        assert_eq!(top(&buf), want, "{padding:?}");
    }
}

#[test]
fn a_padding_character_takes_the_style_of_the_border_and_the_title_keeps_its_own() {
    let f = two_series();
    let theme = coloured(TitlePadding::Corners);
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    // The top row reads `╭─╮CPU╭──`.
    for x in [0, 1, 2, 6] {
        assert_eq!(buf[(x, 0)].fg, Color::Red, "The cell {x} is the border.");
    }
    for x in 3..6 {
        assert_eq!(buf[(x, 0)].fg, Color::Blue, "The cell {x} is the title.");
        assert!(buf[(x, 0)].modifier.contains(Modifier::BOLD));
    }
    for x in [1, 2, 6] {
        assert!(
            !buf[(x, 0)].modifier.contains(Modifier::BOLD),
            "The padding is not bold. {x}"
        );
    }
}

#[test]
fn a_padding_character_takes_the_style_of_the_border_of_a_panel_that_has_the_focus() {
    let f = two_series();
    let theme = coloured(TitlePadding::Corners);
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme).focused(true));
    for x in [0, 1, 2, 6] {
        assert_eq!(buf[(x, 0)].fg, Color::Green, "The cell {x} is the border.");
    }
    for x in 3..6 {
        assert_eq!(buf[(x, 0)].fg, Color::Blue, "The cell {x} is the title.");
    }
}

#[test]
fn the_characters_of_a_stated_text_that_are_not_spaces_take_the_style_of_the_border() {
    let f = two_series();
    let theme = coloured(TitlePadding::Text {
        left: "┤ ".to_string(),
        right: " ├".to_string(),
    });
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    // The top row reads `╭─┤ CPU ├──`.
    for x in [0, 1, 2, 8] {
        assert_eq!(buf[(x, 0)].fg, Color::Red, "The cell {x} is the border.");
    }
    for x in 4..7 {
        assert_eq!(buf[(x, 0)].fg, Color::Blue, "The cell {x} is the title.");
    }
}

#[test]
fn the_form_space_draws_a_space_in_the_style_of_the_title() {
    let f = two_series();
    let theme = coloured(TitlePadding::Space);
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    assert_eq!(top(&buf).chars().take(7).collect::<String>(), "╭ CPU ─");
    for x in [1, 5] {
        assert_eq!(buf[(x, 0)].symbol(), " ");
        assert_eq!(buf[(x, 0)].fg, Color::Blue);
    }
}

#[test]
fn a_title_that_fits_only_with_no_padding_draws_no_padding_in_a_panel() {
    let f = two_series();
    let theme = padded(TitlePadding::Corners);
    let area = Rect::new(0, 0, 10, 5);
    let mut buf = Buffer::empty(area);
    // The title needs 8 cells. The corners need 11 cells, and the border holds 8.
    TimeSeriesPanel::new("cpu_load", PanelData::Frames(&f), &theme).render(area, &mut buf);
    assert_eq!(top(&buf)[..], *"╭cpu_load╮");
}

#[test]
fn a_title_that_fits_in_no_form_is_cut_in_a_panel() {
    let f = two_series();
    let theme = padded(TitlePadding::Corners);
    let area = Rect::new(0, 0, 8, 5);
    let mut buf = Buffer::empty(area);
    TimeSeriesPanel::new("cpu_load", PanelData::Frames(&f), &theme).render(area, &mut buf);
    assert_eq!(top(&buf), "╭cpu_lo╮");
}

#[test]
fn an_empty_title_takes_no_padding_in_a_panel() {
    let f = two_series();
    let buf = draw(TimeSeriesPanel::new(
        "",
        PanelData::Frames(&f),
        &padded(TitlePadding::Corners),
    ));
    assert_eq!(top(&buf), border(""));
}

#[test]
fn a_title_of_wide_characters_draws_the_padding_by_cells() {
    let f = two_series();
    let buf = draw(TimeSeriesPanel::new(
        "中央",
        PanelData::Frames(&f),
        &padded(TitlePadding::Corners),
    ));
    assert_eq!(buf[(2, 0)].symbol(), "╮");
    assert_eq!(buf[(3, 0)].symbol(), "中");
    assert_eq!(buf[(5, 0)].symbol(), "央");
    assert_eq!(buf[(7, 0)].symbol(), "╭", "The corner follows the 4 cells.");
}

#[test]
fn a_panel_that_shows_a_message_draws_the_padding() {
    let theme = padded(TitlePadding::Corners);
    for (name, data) in [
        ("loading", PanelData::Loading),
        ("an error", PanelData::Error("The data source failed.")),
        ("no data", PanelData::Frames(&[])),
    ] {
        let buf = draw(TimeSeriesPanel::new(TITLE, data, &theme));
        assert_eq!(top(&buf), border("─╮CPU╭"), "A panel that shows {name}.");
    }
}

#[test]
fn each_kind_of_panel_draws_the_padding() {
    let theme = padded(TitlePadding::Corners);
    let f = two_series();
    let data = || PanelData::Frames(&f);
    let want = border("─╮CPU╭");
    assert_eq!(
        top(&draw(TimeSeriesPanel::new(TITLE, data(), &theme))),
        want,
        "a time series panel"
    );
    assert_eq!(
        top(&draw(StatPanel::new(TITLE, data(), &theme))),
        want,
        "a stat panel"
    );
    assert_eq!(
        top(&draw(GaugePanel::new(TITLE, data(), &theme))),
        want,
        "a gauge panel"
    );
    assert_eq!(
        top(&draw(BarGaugePanel::new(TITLE, data(), &theme))),
        want,
        "a bar gauge panel"
    );
    // The table panel shows its last rows, so its top border also counts the
    // rows above the view (ADR 0194 in docs/contributor/adr). The count stands
    // at the right, and the padding of the title stays as it is.
    assert_eq!(
        top(&draw(TablePanel::new(TITLE, data(), &theme))),
        "╭─╮CPU╭──────────────13 rows are above.╮",
        "a table panel"
    );
    assert_eq!(
        top(&draw(TopPanel::new(TITLE, data(), &theme).sort_by("user"))),
        want,
        "a top panel"
    );
    assert_eq!(
        top(&draw(GridPanel::new(TITLE, data(), &theme))),
        want,
        "a grid panel"
    );
}

#[test]
fn a_row_panel_draws_the_same_cells_with_and_without_padding() {
    for collapsed in [false, true] {
        let plain = draw(RowPanel::new(TITLE, &Theme::default()).collapsed(collapsed));
        for padding in [TitlePadding::Space, TitlePadding::Corners] {
            let theme = padded(padding);
            let buf = draw(RowPanel::new(TITLE, &theme).collapsed(collapsed));
            assert_eq!(buf, plain, "A row panel, collapsed {collapsed}.");
        }
    }
}

#[test]
fn the_two_characters_of_the_form_square_take_the_style_of_the_border() {
    let f = two_series();
    let theme = coloured(TitlePadding::Square);
    let buf = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme));
    // The top row reads `╭─┐CPU┌──`.
    assert_eq!(buf[(2, 0)].symbol(), "┐");
    assert_eq!(buf[(6, 0)].symbol(), "┌");
    for x in [0, 1, 2, 6] {
        assert_eq!(buf[(x, 0)].fg, Color::Red, "The cell {x} is the border.");
    }
    for x in 3..6 {
        assert_eq!(buf[(x, 0)].fg, Color::Blue, "The cell {x} is the title.");
    }
    let focused = draw(TimeSeriesPanel::new(TITLE, PanelData::Frames(&f), &theme).focused(true));
    for x in [0, 1, 2, 6] {
        assert_eq!(
            focused[(x, 0)].fg,
            Color::Green,
            "The cell {x} is the focused border."
        );
    }
}

#[test]
fn the_form_square_draws_no_padding_for_a_title_that_does_not_fit_with_it() {
    let f = two_series();
    let theme = padded(TitlePadding::Square);
    let area = Rect::new(0, 0, 10, 5);
    let mut buf = Buffer::empty(area);
    TimeSeriesPanel::new("cpu_load", PanelData::Frames(&f), &theme).render(area, &mut buf);
    assert_eq!(top(&buf)[..], *"╭cpu_load╮");
}

#[test]
fn the_form_square_draws_the_same_cells_for_a_row_panel_and_for_an_empty_title() {
    let f = two_series();
    let plain = draw(RowPanel::new(TITLE, &Theme::default()));
    let buf = draw(RowPanel::new(TITLE, &padded(TitlePadding::Square)));
    assert_eq!(buf, plain);
    let empty = draw(TimeSeriesPanel::new(
        "",
        PanelData::Frames(&f),
        &padded(TitlePadding::Square),
    ));
    assert_eq!(top(&empty), border(""));
}
