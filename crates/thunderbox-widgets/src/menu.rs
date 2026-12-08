//! The menu of the groups of a chart, and the title that names a group.
//!
//! A time series panel can split its series into groups, and it draws one group
//! at a time. The person chooses the group from a menu: a small box over the
//! panel that lists the groups. The top border of the panel names the group
//! that the panel draws. ADR 0169 in `docs/contributor/adr` records the rules.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Modifier;
use ratatui_core::text::{Line, Span};
use ratatui_core::widgets::Widget;
use ratatui_widgets::block::Block;
use ratatui_widgets::borders::BorderType;
use ratatui_widgets::clear::Clear;

use crate::Theme;
use crate::panel::{cells_of, clip};

/// The text between the title of a panel and the name of its group.
const GROUP_GAP: &str = " · ";

/// Returns the title that the top border of a panel draws for a group.
///
/// The complete form is the title, a middle dot, and the name of the group, as
/// in `network · en0`. The function returns that form when it fits the top
/// border of a panel of `width` cells. The top border holds `width` less the
/// two corners. The function returns the name of the group alone at every
/// other width, because the group is the part of the title that changes. A
/// panel with an empty title also takes the name alone.
///
/// The function counts cells, and it does not count characters. The padding of
/// the title keeps its own rule: the border drops the padding when the title
/// and its padding do not fit. `CLAUDE.md` lists both forms in section 1.5.
pub fn group_title(title: &str, group: &str, width: u16) -> String {
    let complete = format!("{title}{GROUP_GAP}{group}");
    let border = usize::from(width).saturating_sub(2);
    if title.is_empty() || cells_of(&complete) > border {
        return group.to_string();
    }
    complete
}

/// A box that lists the groups of a chart, over the panel of that chart.
///
/// The box has a round border in the style of the selected panel. It holds one
/// row for each group, with one space at each side of the name. The row of the
/// cursor takes the style of the text, reversed. A list that does not fit the
/// box shows the rows round the cursor. The box clears its own cells first, so
/// no cell of a panel shows through it.
///
/// [`GroupMenu::place`] returns the place of the box. The caller draws the box
/// in that place.
pub struct GroupMenu<'a> {
    /// The names of the groups, in the order of the menu.
    names: &'a [String],
    /// The position of the cursor in `names`.
    cursor: usize,
    /// The colours that the box uses.
    theme: &'a Theme,
}

impl<'a> GroupMenu<'a> {
    /// Returns a menu of these names, with the cursor on the name at the
    /// position `cursor`.
    pub fn new(names: &'a [String], cursor: usize, theme: &'a Theme) -> Self {
        Self {
            names,
            cursor,
            theme,
        }
    }

    /// Returns the place of the box inside `area`, which is the area of the
    /// panels.
    ///
    /// The box is as wide as the longest name and 4 cells, and as high as the
    /// count of the names and 2 rows. Its top left corner stands one cell to
    /// the right of the top left corner of `panel`, and one row below it. The
    /// title of the panel therefore stays in view. A `panel` of `None` puts that corner
    /// at the top left corner of `area`. The box moves left and up to stay
    /// inside `area`, and it takes at most the width and the height of `area`.
    ///
    /// The function returns `None` for an area narrower than 5 cells or lower
    /// than 3 rows. Such an area cannot hold a border round one row.
    pub fn place(&self, panel: Option<Rect>, area: Rect) -> Option<Rect> {
        if area.width < 5 || area.height < 3 {
            return None;
        }
        let longest = self
            .names
            .iter()
            .map(|name| cells_of(name))
            .max()
            .unwrap_or(0);
        let width = u16::try_from(longest.saturating_add(4))
            .unwrap_or(u16::MAX)
            .min(area.width);
        let rows = u16::try_from(self.names.len()).unwrap_or(u16::MAX);
        let height = rows.saturating_add(2).min(area.height);
        let (x, y) = match panel {
            Some(panel) => (panel.x.saturating_add(1), panel.y.saturating_add(1)),
            None => (area.x, area.y),
        };
        // The box moves left and up to stay inside the area, and it never
        // starts before the area.
        let x = x.min(area.right() - width).max(area.x);
        let y = y.min(area.bottom() - height).max(area.y);
        Some(Rect::new(x, y, width, height))
    }
}

impl Widget for GroupMenu<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        Clear.render(area, buf);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(self.theme.border_focused);
        let inner = block.inner(area);
        block.render(area, buf);
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        // A list longer than the box shows the rows that end at the cursor,
        // so the cursor stays in view.
        let rows = usize::from(inner.height);
        let first = (self.cursor + 1).saturating_sub(rows);
        let room = usize::from(inner.width).saturating_sub(2);
        for (row, (index, name)) in self
            .names
            .iter()
            .enumerate()
            .skip(first)
            .take(rows)
            .enumerate()
        {
            let text = clip(name, room);
            let fill = " ".repeat(room.saturating_sub(cells_of(&text)));
            let style = if index == self.cursor {
                self.theme.text.add_modifier(Modifier::REVERSED)
            } else {
                self.theme.text
            };
            let line = Line::from(Span::styled(format!(" {text}{fill} "), style));
            let y = inner.y + u16::try_from(row).unwrap_or(u16::MAX);
            line.render(Rect::new(inner.x, y, inner.width, 1), buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui_core::buffer::Cell;

    /// Returns the text of one row of a buffer.
    fn row_of(buf: &Buffer, y: u16) -> String {
        (buf.area.left()..buf.area.right())
            .map(|x| buf[(x, y)].symbol().to_string())
            .collect()
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_string()).collect()
    }

    #[test]
    fn the_title_names_the_group_after_a_middle_dot_when_it_fits() {
        assert_eq!(group_title("network", "en0", 40), "network · en0");
        assert_eq!(
            group_title("network", "en0", 15),
            "network · en0",
            "The complete form takes 13 cells, and the border holds 13."
        );
    }

    #[test]
    fn the_title_names_the_group_alone_when_the_complete_form_does_not_fit() {
        assert_eq!(group_title("network", "en0", 14), "en0");
        assert_eq!(group_title("network", "en0", 6), "en0");
        assert_eq!(group_title("network", "en0", 0), "en0");
        assert_eq!(group_title("", "en0", 40), "en0", "No title gives no dot.");
    }

    /// Each character of the name of the group takes two cells. The complete
    /// form takes 10 cells and 6 characters.
    #[test]
    fn the_title_counts_cells_and_not_characters() {
        assert_eq!(group_title("net", "网络", 12), "net · 网络");
        assert_eq!(group_title("net", "网络", 11), "网络");
    }

    #[test]
    fn the_box_stands_one_cell_inside_the_corner_of_the_panel() {
        let list = names(&["all", "eth0", "wlan0"]);
        let theme = Theme::default();
        let menu = GroupMenu::new(&list, 0, &theme);
        let area = Rect::new(0, 1, 100, 30);
        assert_eq!(
            menu.place(Some(Rect::new(40, 10, 30, 8)), area),
            Some(Rect::new(41, 11, 9, 5)),
            "The box is 5 cells and 4 cells wide, and 3 rows and 2 rows high."
        );
        assert_eq!(
            menu.place(None, area),
            Some(Rect::new(0, 1, 9, 5)),
            "A panel with no place puts the box at the corner of the area."
        );
    }

    #[test]
    fn the_box_moves_left_and_up_to_stay_inside_the_area() {
        let list = names(&["all", "eth0", "wlan0"]);
        let theme = Theme::default();
        let menu = GroupMenu::new(&list, 0, &theme);
        let area = Rect::new(0, 1, 50, 20);
        assert_eq!(
            menu.place(Some(Rect::new(45, 18, 5, 3)), area),
            Some(Rect::new(41, 16, 9, 5))
        );
    }

    #[test]
    fn the_box_takes_at_most_the_area_and_needs_room_for_one_row() {
        let list: Vec<String> = (0..40).map(|n| format!("utun{n}")).collect();
        let theme = Theme::default();
        let menu = GroupMenu::new(&list, 0, &theme);
        assert_eq!(
            menu.place(Some(Rect::new(0, 0, 20, 6)), Rect::new(0, 0, 6, 10)),
            Some(Rect::new(0, 0, 6, 10))
        );
        assert_eq!(menu.place(None, Rect::new(0, 0, 4, 10)), None);
        assert_eq!(menu.place(None, Rect::new(0, 0, 40, 2)), None);
    }

    #[test]
    fn the_box_draws_a_round_border_round_one_row_for_each_group() {
        let list = names(&["all", "eth0", "wlan0"]);
        let theme = Theme::default();
        let area = Rect::new(0, 0, 9, 5);
        let mut buf = Buffer::empty(area);
        GroupMenu::new(&list, 1, &theme).render(area, &mut buf);
        assert_eq!(row_of(&buf, 0), "╭───────╮");
        assert_eq!(row_of(&buf, 1), "│ all   │");
        assert_eq!(row_of(&buf, 2), "│ eth0  │");
        assert_eq!(row_of(&buf, 3), "│ wlan0 │");
        assert_eq!(row_of(&buf, 4), "╰───────╯");
        assert_eq!(buf[(0, 0)].style().fg, theme.border_focused.fg);
    }

    #[test]
    fn the_row_of_the_cursor_is_reversed_from_border_to_border() {
        let list = names(&["all", "eth0", "wlan0"]);
        let theme = Theme::default();
        let area = Rect::new(0, 0, 9, 5);
        let mut buf = Buffer::empty(area);
        GroupMenu::new(&list, 1, &theme).render(area, &mut buf);
        for x in 1..8 {
            assert!(
                buf[(x, 2)]
                    .style()
                    .add_modifier
                    .contains(Modifier::REVERSED),
                "The cell {x} of the row of the cursor must be reversed."
            );
            assert!(
                !buf[(x, 1)]
                    .style()
                    .add_modifier
                    .contains(Modifier::REVERSED),
                "The cell {x} of another row must not be reversed."
            );
        }
    }

    /// Each cell of the area starts as `#` in bold on a blue background, as a
    /// cell of a panel can. The box must take the symbol and the style of
    /// each cell that it covers, so no part of a panel shows through it. It
    /// must leave each other cell.
    #[test]
    fn the_box_covers_each_cell_that_it_takes() {
        let list = names(&["all", "eth0"]);
        let theme = Theme::default();
        let area = Rect::new(0, 0, 12, 6);
        let mut panel = Cell::new("#");
        panel.set_style(
            ratatui_core::style::Style::default()
                .bg(ratatui_core::style::Color::Blue)
                .add_modifier(Modifier::BOLD),
        );
        let mut buf = Buffer::filled(area, panel.clone());
        let place = Rect::new(1, 1, 8, 4);
        GroupMenu::new(&list, 0, &theme).render(place, &mut buf);
        for y in 0..6 {
            for x in 0..12 {
                let inside = place.contains(ratatui_core::layout::Position::new(x, y));
                let cell = &buf[(x, y)];
                assert_eq!(
                    *cell == panel,
                    !inside,
                    "The cell ({x}, {y}) is inside the box: {inside}."
                );
                if inside {
                    assert_ne!(
                        cell.bg,
                        ratatui_core::style::Color::Blue,
                        "The cell ({x}, {y}) keeps the background of the panel."
                    );
                    assert!(
                        !cell.modifier.contains(Modifier::BOLD),
                        "The cell ({x}, {y}) keeps the bold of the panel."
                    );
                }
            }
        }
    }

    /// The box holds three rows of names, and the cursor stands on the fifth
    /// name. The box shows the third name to the fifth name.
    #[test]
    fn a_list_longer_than_the_box_shows_the_rows_round_the_cursor() {
        let list = names(&["all", "eth0", "eth1", "eth2", "wlan0"]);
        let theme = Theme::default();
        let area = Rect::new(0, 0, 9, 5);
        let mut buf = Buffer::empty(area);
        GroupMenu::new(&list, 4, &theme).render(area, &mut buf);
        assert_eq!(row_of(&buf, 1), "│ eth1  │");
        assert_eq!(row_of(&buf, 2), "│ eth2  │");
        assert_eq!(row_of(&buf, 3), "│ wlan0 │");
        assert!(
            buf[(2, 3)]
                .style()
                .add_modifier
                .contains(Modifier::REVERSED)
        );
        let mut top = Buffer::empty(area);
        GroupMenu::new(&list, 0, &theme).render(area, &mut top);
        assert_eq!(
            row_of(&top, 1),
            "│ all   │",
            "The cursor at the top shows the top."
        );
    }

    #[test]
    fn a_name_wider_than_the_box_ends_with_a_full_stop() {
        let list = names(&["all", "bridge100"]);
        let theme = Theme::default();
        let area = Rect::new(0, 0, 8, 4);
        let mut buf = Buffer::empty(area);
        GroupMenu::new(&list, 0, &theme).render(area, &mut buf);
        assert_eq!(row_of(&buf, 2), "│ bri. │");
    }
}
