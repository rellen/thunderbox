//! The legend of a chart in the top border of its panel.
//!
//! An entry is a mark in the colour of one series, the name of that series,
//! and its newest value. The header row of a strip chart writes the same
//! entries as the legend in the border. A reader therefore meets one form in
//! both places. ADR 0159 in `docs/contributor/adr` records the rules of the legend
//! in the border. ADR 0149 and ADR 0154 record the rules of the header row.
//! ADR 0165 records the shorter names that both places take before they drop
//! the names. ADR 0166 records the planned width of each value.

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

/// One form of the entries of a legend: one level of the names, with or
/// without the values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Form {
    /// The level of the names. Level 0 holds the name of each series, and each
    /// level after it holds the next shorter name.
    /// [`LegendEntry::name_at`] states the rule.
    pub(crate) level: usize,
    /// States whether each entry holds its newest value.
    pub(crate) values: bool,
}

/// Returns the forms of the entries of a legend, in the order that a legend
/// tries them.
///
/// The legend in the top border of a panel and the header row of a strip
/// chart both take the first form that fits. ADR 0165 in
/// `docs/contributor/adr` states the order:
///
/// 1. each level of the names, from the longest names to the shortest names,
///    with the values;
/// 2. each level of the names in the same order, without the values.
///
/// The count of levels is the length of the longest list of names. A level
/// applies to each entry at once, and an entry whose list is shorter keeps its
/// shortest name. A level that changes no name of the legend gives the form
/// of the level before it, so the function leaves it out.
pub(crate) fn forms(entries: &[LegendEntry]) -> Vec<Form> {
    let count = entries
        .iter()
        .map(|entry| 1 + entry.shorter.len())
        .max()
        .unwrap_or(1);
    let levels: Vec<usize> = (0..count)
        .filter(|&level| {
            level == 0
                || entries
                    .iter()
                    .any(|entry| entry.name_at(level) != entry.name_at(level - 1))
        })
        .collect();
    [true, false]
        .into_iter()
        .flat_map(|values| levels.iter().map(move |&level| Form { level, values }))
        .collect()
}

/// Returns the spans of the entries of a legend in the form `form`.
///
/// Each entry holds the mark in the colour of its series and the name of the
/// level of the form. When the form holds the values, the name and the newest
/// value follow the mark, with one space between them. One space stands
/// between two entries. The mark takes the colour of its series, and each
/// other span takes the style `text` of the theme.
pub(crate) fn entry_spans(
    entries: &[LegendEntry],
    form: Form,
    theme: &Theme,
) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    for entry in entries {
        if !spans.is_empty() {
            spans.push(Span::styled(" ", theme.text));
        }
        spans.push(Span::styled(MARK, Style::default().fg(entry.color)));
        let name = entry.name_at(form.level);
        let text = if form.values {
            format!("{name} {}", entry.value)
        } else {
            name.to_string()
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
/// - The legend takes the first form of [`forms`] that fits: each level of
///   the names with the values, and then each level without the values. When
///   no form fits, the border draws no legend.
/// - Each value of `entries` holds the width that the chart plans for its
///   values ([`crate::plan::fit_number`]). The width of each form therefore
///   does not change with the data. A panel of one width takes the same form
///   at each refresh (ADR 0166 in `docs/contributor/adr`).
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
    for form in forms(entries) {
        let mut spans = padding_spans(before.clone(), border, theme.title);
        spans.extend(entry_spans(entries, form, theme));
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
            shorter: Vec::new(),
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

    /// Returns one entry of a legend. The first name of `names` is the name of
    /// the series, and each other name is a shorter form of it.
    fn named(names: &[&str], color: Color, value: &str) -> LegendEntry {
        LegendEntry {
            name: names[0].into(),
            shorter: names[1..].iter().map(|name| (*name).to_string()).collect(),
            color,
            value: value.into(),
        }
    }

    /// Returns the entries of the stacked chart `user+system`, top band first,
    /// with the shorter names of the built-in dashboard.
    fn short_bands() -> [LegendEntry; 2] {
        [
            named(&["system", "sys", "s"], Color::Magenta, "5%"),
            named(&["user", "usr", "u"], Color::Cyan, "12%"),
        ]
    }

    /// Returns the form of the level `level`, with or without the values.
    fn form(level: usize, values: bool) -> Form {
        Form { level, values }
    }

    /// Returns the text of the entries of each form of `forms`, in their order.
    fn texts_of(entries: &[LegendEntry]) -> Vec<String> {
        let theme = Theme::default();
        forms(entries)
            .into_iter()
            .map(|form| Line::from(entry_spans(entries, form, &theme)).to_string())
            .collect()
    }

    #[test]
    fn the_forms_take_each_level_with_the_values_and_then_each_level_without_the_values() {
        assert_eq!(
            forms(&short_bands()),
            vec![
                form(0, true),
                form(1, true),
                form(2, true),
                form(0, false),
                form(1, false),
                form(2, false),
            ]
        );
        assert_eq!(
            forms(&bands()),
            vec![form(0, true), form(0, false)],
            "A legend whose names have no shorter form keeps the two forms of before."
        );
        assert_eq!(forms(&[]), vec![form(0, true), form(0, false)]);
    }

    #[test]
    fn the_count_of_levels_is_the_longest_list_and_a_shorter_list_keeps_its_last_name() {
        let entries = [
            named(&["total"], Color::White, "9"),
            named(&["in", "▼"], Color::Green, "4/s"),
            named(&["system", "sys", "s"], Color::Magenta, "5%"),
        ];
        assert_eq!(
            texts_of(&entries),
            vec![
                "■total 9 ■in 4/s ■system 5%",
                "■total 9 ■▼ 4/s ■sys 5%",
                "■total 9 ■▼ 4/s ■s 5%",
                "■total ■in ■system",
                "■total ■▼ ■sys",
                "■total ■▼ ■s",
            ]
        );
    }

    #[test]
    fn a_level_that_changes_no_name_gives_no_form_of_its_own() {
        // A pattern that builds no name takes the name of the level before it,
        // so the second level repeats the first level here.
        let entries = [
            named(&["core 3", "core 3", "3"], Color::Green, "1%"),
            named(&["core 4", "core 4", "4"], Color::Blue, "2%"),
        ];
        assert_eq!(
            forms(&entries),
            vec![form(0, true), form(2, true), form(0, false), form(2, false)]
        );
        assert_eq!(
            texts_of(&entries),
            vec![
                "■core 3 1% ■core 4 2%",
                "■3 1% ■4 2%",
                "■core 3 ■core 4",
                "■3 ■4"
            ]
        );
    }

    #[test]
    fn a_level_that_changes_one_name_of_the_legend_gives_a_form() {
        let entries = [
            named(&["cache"], Color::Blue, "9.1Gi"),
            named(&["compressed", "comp"], Color::Green, "1.0Gi"),
        ];
        assert_eq!(
            texts_of(&entries),
            vec![
                "■cache 9.1Gi ■compressed 1.0Gi",
                "■cache 9.1Gi ■comp 1.0Gi",
                "■cache ■compressed",
                "■cache ■comp",
            ]
        );
    }

    #[test]
    fn the_legend_of_user_and_system_takes_each_level_at_each_width_with_the_padding_corners() {
        let at = |width| legend_of("user+system", &short_bands(), TitlePadding::Corners, width);
        let some = |column: u16, text: &str| Some((column, text.to_string()));
        assert_eq!(at(60), some(36, "╮■system 5% ■user 12%╭─"));
        assert_eq!(at(40), some(16, "╮■system 5% ■user 12%╭─"));
        assert_eq!(at(39), some(19, "╮■sys 5% ■usr 12%╭─"));
        assert_eq!(at(36), some(16, "╮■sys 5% ■usr 12%╭─"));
        assert_eq!(at(35), some(19, "╮■s 5% ■u 12%╭─"));
        assert_eq!(at(32), some(16, "╮■s 5% ■u 12%╭─"));
        assert_eq!(at(31), some(18, "╮■sys ■usr╭─"));
        assert_eq!(at(29), some(16, "╮■sys ■usr╭─"));
        assert_eq!(at(28), some(19, "╮■s ■u╭─"));
        assert_eq!(at(25), some(16, "╮■s ■u╭─"));
        assert_eq!(at(24), None);
    }

    #[test]
    fn the_legend_takes_the_shorter_names_with_the_values_before_the_longest_names_without_them() {
        let at = |width| legend_of("cpu", &short_bands(), TitlePadding::None, width);
        // The title part holds 3 cells and one cell of the line follows it. A
        // panel of 22 cells therefore holds 16 cells for the legend. Both
        // "■sys 5% ■usr 12%" and "■system ■user" fit in 16 cells.
        assert_eq!(at(22), Some((5, "■sys 5% ■usr 12%".into())));
        let at_wide_values = |width| {
            let entries = [
                named(&["system", "sys", "s"], Color::Magenta, "100.0%"),
                named(&["user", "usr", "u"], Color::Cyan, "100.0%"),
            ];
            legend_of("cpu", &entries, TitlePadding::None, width)
        };
        // "■s 100.0% ■u 100.0%" holds 19 cells. A narrower legend drops the
        // values, and it takes the longest names again.
        assert_eq!(at_wide_values(25), Some((5, "■s 100.0% ■u 100.0%".into())));
        assert_eq!(at_wide_values(24), Some((10, "■system ■user".into())));
        assert_eq!(at_wide_values(19), Some((5, "■system ■user".into())));
        assert_eq!(at_wide_values(18), Some((8, "■sys ■usr".into())));
        assert_eq!(at_wide_values(15), Some((5, "■sys ■usr".into())));
        assert_eq!(at_wide_values(14), Some((8, "■s ■u".into())));
        assert_eq!(at_wide_values(11), Some((5, "■s ■u".into())));
        assert_eq!(at_wide_values(10), None);
    }

    #[test]
    fn a_legend_with_shorter_names_never_draws_a_mark_with_no_name() {
        let entries = [
            named(&["total"], Color::White, "9"),
            named(&["in", "▼"], Color::Green, "4/s"),
            named(&["system", "sys", "s"], Color::Magenta, "5%"),
        ];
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
                    let names: Vec<&str> = std::iter::once(entry.name.as_str())
                        .chain(entry.shorter.iter().map(String::as_str))
                        .collect();
                    assert!(
                        names
                            .iter()
                            .any(|name| text.contains(&format!("{MARK}{name}"))),
                        "A name of its list follows each mark. {padding:?} {width}: {text:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_triangle_takes_one_cell() {
        assert_eq!(cells_of("▼"), 1);
        assert_eq!(cells_of("▲"), 1);
        assert_eq!(cells_of("■▼ ■▲"), 5);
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
