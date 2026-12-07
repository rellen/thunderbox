//! The legend of a chart in the top border of its panel.
//!
//! An entry is a mark in the colour of one series, the name of that series,
//! and its newest value. The header row of a strip chart writes the same
//! entries as the legend in the border. A reader therefore meets one form in
//! both places. ADR 0159 in `docs/contributor/adr` records the rules of the legend
//! in the border. ADR 0149 and ADR 0154 record the rules of the header row.

use ratatui_core::style::Style;
use ratatui_core::text::{Line, Span};

use crate::Theme;
use crate::panel::{cells_of, legend_padding_texts, padding_spans, title_padding_texts};
use crate::timeseries::LegendEntry;

/// The mark that stands before the name of each series in a legend and in
/// the header row of a strip chart.
pub(crate) const MARK: &str = "■";

/// The smallest count of the cells of the border line between the title and
/// the legend.
const GAP: usize = 1;

/// Returns the spans of the entries of a legend.
///
/// Each entry holds the mark in the colour of its series and the name of the
/// series. When `values` is `true`, the name and the newest value follow the
/// mark, with one space between them. One space stands between two entries.
/// The mark takes the colour of its series, and each other span takes the
/// style `text` of the theme.
pub(crate) fn entry_spans(
    entries: &[LegendEntry],
    values: bool,
    theme: &Theme,
) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for entry in entries {
        if !spans.is_empty() {
            spans.push(Span::styled(" ", theme.text));
        }
        spans.push(Span::styled(MARK, Style::default().fg(entry.color)));
        let text = if values {
            format!("{} {}", entry.name, entry.value)
        } else {
            entry.name.clone()
        };
        spans.push(Span::styled(text, theme.text));
    }
    spans
}

/// Returns the first column and the line of the legend in the top border of
/// a panel, or `None` when the border draws no legend.
///
/// The column counts the cells from the left edge of the panel. `width` is
/// the width of the panel in cells, and `border` is the style of its border.
/// The function draws nothing.
///
/// ADR 0159 in `docs/contributor/adr` states the rules:
///
/// - The title and its padding take the left part of the border, as
///   [`title_padding_texts`] states. The legend never changes that part.
/// - At least one cell of the border line stands between the title part and
///   the legend. The legend ends at the cell before the right corner.
/// - The legend takes the padding of [`legend_padding_texts`]. A padding
///   character takes the style of the border.
/// - The panel writes each span over the cells of the border, as ratatui
///   writes the title. Each cell then keeps each part of the style of the
///   border that its span does not state, such as a background.
/// - The legend takes the first of two forms that fits. The first form holds
///   each entry with its value. The second form holds each entry with no
///   value. When neither form fits, the border draws no legend.
/// - The legend never drops one entry alone, never cuts a name, and never
///   draws a mark with no name.
pub(crate) fn border_legend(
    title: &str,
    entries: &[LegendEntry],
    width: u16,
    theme: &Theme,
    border: Style,
) -> Option<(u16, Line<'static>)> {
    if entries.is_empty() {
        return None;
    }
    let inner = usize::from(width).saturating_sub(2);
    let (left, right) = title_padding_texts(title, &theme.title_padding, inner);
    let title_part = cells_of(&left) + cells_of(title) + cells_of(&right);
    let (before, after) = legend_padding_texts(&theme.title_padding);
    for values in [true, false] {
        let mut spans = padding_spans(before.clone(), border, theme.title);
        spans.extend(entry_spans(entries, values, theme));
        spans.extend(padding_spans(after.clone(), border, theme.title));
        let line = Line::from(spans);
        let cells = line.width();
        if title_part + GAP + cells <= inner {
            // The left corner takes the first column, and the legend ends at
            // the cell before the right corner.
            let column = u16::try_from(1 + inner - cells).ok()?;
            return Some((column, line));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui_core::style::Color;
    use thunderbox_core::TitlePadding;

    /// Returns one entry of a legend.
    fn entry(name: &str, color: Color, value: &str) -> LegendEntry {
        LegendEntry {
            name: name.into(),
            color,
            value: value.into(),
        }
    }

    /// Returns the entries of a stacked chart of two bands, top band first.
    fn bands() -> [LegendEntry; 2] {
        [
            entry("system", Color::Magenta, "5%"),
            entry("user", Color::Cyan, "12%"),
        ]
    }

    /// Returns the default theme with the padding `padding`.
    fn theme_with(padding: TitlePadding) -> Theme {
        Theme {
            title_padding: padding,
            ..Theme::default()
        }
    }

    /// Returns each form of the padding of a title.
    fn paddings() -> Vec<TitlePadding> {
        vec![
            TitlePadding::None,
            TitlePadding::Space,
            TitlePadding::Corners,
            TitlePadding::Square,
            TitlePadding::Text {
                left: "┤ ".into(),
                right: " ├".into(),
            },
            TitlePadding::Text {
                left: " ┤".into(),
                right: "├ ".into(),
            },
        ]
    }

    /// Returns the column and the text of the legend of a panel of the width
    /// `width`.
    fn legend_of(
        title: &str,
        entries: &[LegendEntry],
        padding: TitlePadding,
        width: u16,
    ) -> Option<(u16, String)> {
        let theme = theme_with(padding);
        border_legend(title, entries, width, &theme, theme.border)
            .map(|(column, line)| (column, line.to_string()))
    }

    #[test]
    fn the_legend_drops_the_values_and_then_leaves_with_no_padding() {
        let at = |width| legend_of("cpu", &bands(), TitlePadding::None, width);
        let full = "■system 5% ■user 12%";
        let names = "■system ■user";
        assert_eq!(at(60), Some((39, full.into())));
        assert_eq!(at(26), Some((5, full.into())));
        assert_eq!(at(25), Some((11, names.into())));
        assert_eq!(at(19), Some((5, names.into())));
        assert_eq!(at(18), None);
        assert_eq!(at(0), None);
    }

    #[test]
    fn the_legend_drops_the_values_and_then_leaves_with_the_padding_corners() {
        let at = |width| legend_of("cpu", &bands(), TitlePadding::Corners, width);
        let full = "╮■system 5% ■user 12%╭─";
        let names = "╮■system ■user╭─";
        assert_eq!(at(32), Some((8, full.into())));
        assert_eq!(at(31), Some((14, names.into())));
        assert_eq!(at(25), Some((8, names.into())));
        assert_eq!(at(24), None);
    }

    #[test]
    fn the_legend_never_draws_a_mark_with_no_name() {
        let entries = bands();
        for padding in paddings() {
            for width in 0..=80 {
                let Some((_, text)) = legend_of("cpu", &entries, padding.clone(), width) else {
                    continue;
                };
                assert_eq!(
                    text.matches(MARK).count(),
                    entries.len(),
                    "The legend draws every entry or none. {padding:?} {width}: {text:?}"
                );
                for entry in &entries {
                    assert!(
                        text.contains(&format!("{MARK}{}", entry.name)),
                        "A name follows each mark. {padding:?} {width}: {text:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_legend_stands_after_the_title_and_one_cell_of_the_line_and_ends_before_the_corner() {
        let entries = bands();
        for padding in paddings() {
            for title in ["", "cpu", "a long title of a panel", "中央処理"] {
                for width in 0..=80_u16 {
                    let inner = usize::from(width).saturating_sub(2);
                    let (left, right) = title_padding_texts(title, &padding, inner);
                    let title_part = cells_of(&left) + cells_of(title) + cells_of(&right);
                    let theme = theme_with(padding.clone());
                    let Some((column, line)) =
                        border_legend(title, &entries, width, &theme, theme.border)
                    else {
                        continue;
                    };
                    let column = usize::from(column);
                    assert!(
                        column > title_part + 1,
                        "The title and one cell of the line come first. \
                         {padding:?} {title:?} {width}: {column}"
                    );
                    assert_eq!(
                        column + line.width(),
                        usize::from(width) - 1,
                        "The legend ends before the right corner. {padding:?} {title:?} {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_title_that_the_border_cuts_leaves_no_room_for_a_legend() {
        for padding in paddings() {
            for width in 0..=24 {
                assert_eq!(
                    legend_of("a long title of a panel", &bands(), padding.clone(), width),
                    None,
                    "{padding:?} {width}"
                );
            }
        }
    }

    #[test]
    fn a_legend_with_no_entry_draws_nothing() {
        for padding in paddings() {
            assert_eq!(legend_of("cpu", &[], padding, 80), None);
        }
    }

    #[test]
    fn the_width_of_a_name_counts_cells_and_not_characters() {
        let entries = [entry("中央", Color::Cyan, "5%")];
        let at = |width| legend_of("cpu", &entries, TitlePadding::None, width);
        assert_eq!(at(14), Some((5, "■中央 5%".into())));
        assert_eq!(at(13), Some((7, "■中央".into())));
        assert_eq!(at(11), Some((5, "■中央".into())));
        assert_eq!(at(10), None);
    }

    #[test]
    fn the_padding_of_the_legend_mirrors_the_padding_of_the_title() {
        let texts: Vec<(String, String)> = paddings().iter().map(legend_padding_texts).collect();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            texts,
            vec![
                pair("", ""),
                pair(" ", " "),
                pair("╮", "╭─"),
                pair("┐", "┌─"),
                pair("┤ ", " ├─"),
                pair(" ┤", "├ "),
            ]
        );
    }

    #[test]
    fn each_mark_takes_the_colour_of_its_series_and_the_padding_takes_the_style_of_the_border() {
        let theme = theme_with(TitlePadding::Corners);
        let border = Style::default().fg(Color::LightYellow);
        let (_, line) = border_legend("cpu", &bands(), 60, &theme, border)
            .expect("A panel of 60 cells holds the legend.");
        let styled: Vec<(String, Style)> = line
            .spans
            .iter()
            .map(|span| (span.content.to_string(), span.style))
            .collect();
        let mark = |color| (MARK.to_string(), Style::default().fg(color));
        let text = |content: &str| (content.to_string(), theme.text);
        let line_cell = |content: &str| (content.to_string(), border);
        assert_eq!(
            styled,
            vec![
                line_cell("╮"),
                mark(Color::Magenta),
                text("system 5%"),
                text(" "),
                mark(Color::Cyan),
                text("user 12%"),
                line_cell("╭"),
                line_cell("─"),
            ]
        );
    }
}
