//! The place of the rows that a table panel or a top panel shows, and the
//! scroll bar of such a panel.
//!
//! A panel that holds more rows than it can show draws a view of them. The
//! view starts at its default place:
//!
//! - A table panel in the order of the data shows its last rows, so the newest
//!   row stands at the bottom.
//! - A top panel, and a table panel in the order of a column, shows the first
//!   rows of the order.
//!
//! A person can move the view with a key, with the wheel of the mouse, or with
//! the scroll bar. [`RowPlace`] holds the place of the view, and the program
//! keeps one place for each panel. ADR 0194 in `docs/contributor/adr` records
//! the rules.

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Style;

/// The place of the view of a table panel or a top panel.
///
/// The view follows the data at its default place. A place that a person
/// chose holds the view where it is when new rows arrive. The counts of the
/// rows above and below the view then change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowPlace {
    /// The view stands at its default place, and it follows the data. A table
    /// panel in the order of the data shows its last rows. A top panel, and a
    /// table panel in the order of a column, shows the first rows of the
    /// order.
    #[default]
    Follow,
    /// The view holds a place that a person chose.
    Held {
        /// The position of the first row of the view in the order of the
        /// panel, from 0.
        first: usize,
        /// The time of the first row of the view, in milliseconds since 1970.
        ///
        /// A table panel in the order of the data sets this value when a
        /// frame that holds every row holds a time column. The view then starts
        /// at a row of this time, which `same_time` selects. When no row holds
        /// this time, the view starts at the first row of a later time. The view
        /// therefore keeps its rows while the oldest rows leave the data. A top panel,
        /// a sorted order, and a table with no time column hold `None`, and
        /// they hold the position `first`.
        time: Option<i64>,
        /// The number of rows of the time `time` that stand above the first row
        /// of the view.
        ///
        /// Several rows can hold one time. This number keeps the place of the
        /// view among them. When fewer rows hold the time, the view starts at
        /// the last of them. The number is 0 when `time` is `None`.
        same_time: usize,
    },
}

/// One move of the view of a table panel or a top panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// Move the view up by this number of rows.
    Up(usize),
    /// Move the view down by this number of rows.
    Down(usize),
    /// Move the view up by one page. A page is the number of rows that the
    /// view shows.
    PageUp,
    /// Move the view down by one page.
    PageDown,
    /// Show the first rows.
    First,
    /// Show the last rows.
    Last,
    /// Put the thumb of the scroll bar under the pointer.
    Thumb {
        /// The row of the screen that the pointer stands on.
        row: u16,
        /// The cell of the thumb that the press of the button took, from 0
        /// at the top of the thumb. [`BarPart::Thumb`] gives it.
        grab: u16,
    },
}

/// The part of the scroll bar under one cell of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPart {
    /// The button `▲` at the top of the bar. A click moves the view up by one
    /// row.
    Up,
    /// The button `▼` at the bottom of the bar. A click moves the view down
    /// by one row.
    Down,
    /// The track above the thumb. A click moves the view up by one page.
    Above,
    /// The track below the thumb. A click moves the view down by one page.
    Below,
    /// The thumb. A press starts a drag of the thumb.
    Thumb {
        /// The cell of the thumb under the pointer, from 0 at the top of the
        /// thumb.
        grab: u16,
    },
}

/// The number of rows that one step of the wheel of the mouse moves.
pub const WHEEL_ROWS: usize = 3;

/// The button at the top of the scroll bar.
pub(crate) const UP_BUTTON: &str = "\u{25b2}";

/// The button at the bottom of the scroll bar.
pub(crate) const DOWN_BUTTON: &str = "\u{25bc}";

/// The cell of the track of the scroll bar, which is the light shade.
pub(crate) const TRACK: &str = "\u{2591}";

/// The cell of the thumb of the scroll bar, which is the full block.
pub(crate) const THUMB: &str = "\u{2588}";

/// The rows of a sheet and the place of its view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extent {
    /// The number of rows that the frames hold.
    pub(crate) total: usize,
    /// The number of rows that the view shows.
    pub(crate) shown: usize,
    /// The position of the first row of the view.
    pub(crate) first: usize,
}

impl Extent {
    /// Returns the position of the first row of the last page.
    pub(crate) fn last(self) -> usize {
        self.total - self.shown
    }
}

/// Returns the position of the first row of the view.
///
/// `total` is the number of rows, and `shown` is the number of rows that the
/// view shows. `data_order` is `true` for a table panel in the order of the
/// data, whose default place is the last page. `times` holds the time of each
/// row for such a panel, when a frame that holds every row holds a time
/// column. The function never returns a place after the first row of the last
/// page.
pub(crate) fn first_row(
    place: RowPlace,
    total: usize,
    shown: usize,
    data_order: bool,
    times: Option<&[i64]>,
) -> usize {
    let last = total.saturating_sub(shown);
    match place {
        RowPlace::Follow if data_order => last,
        RowPlace::Follow => 0,
        RowPlace::Held {
            first,
            time,
            same_time,
        } => {
            let at = match (data_order, time, times) {
                // A row of that time, or the first row of a later time. When
                // every row is older, the view stands at the last page.
                (true, Some(time), Some(times)) => row_of_time(times, time, same_time)
                    .unwrap_or_else(|| times.iter().position(|t| *t >= time).unwrap_or(last)),
                _ => first,
            };
            at.min(last)
        }
    }
}

/// Returns the position of the row of the time `time` that has `above` rows of
/// the same time above it.
///
/// The function returns the last row of that time when fewer rows hold it, and
/// `None` when no row holds it.
fn row_of_time(times: &[i64], time: i64, above: usize) -> Option<usize> {
    times
        .iter()
        .enumerate()
        .filter(|(_, t)| **t == time)
        .map(|(row, _)| row)
        .take(above.saturating_add(1))
        .last()
}

/// Returns the place after one move of the view.
///
/// The argument `bar` is the scroll bar of the panel, which a move of the
/// thumb reads. A move that reaches the default place returns
/// [`RowPlace::Follow`], so the view follows the data again. A move to any
/// other place returns [`RowPlace::Held`]. For a table panel in the order of the
/// data, that place holds the time of its first row. It also holds the number of
/// the rows of the same time above that row.
pub(crate) fn place_after(
    extent: Extent,
    scroll: Scroll,
    bar: Option<Bar>,
    data_order: bool,
    times: Option<&[i64]>,
) -> RowPlace {
    let last = extent.last();
    let first = extent.first;
    let target = match scroll {
        Scroll::Up(rows) => first.saturating_sub(rows),
        Scroll::Down(rows) => first.saturating_add(rows).min(last),
        Scroll::PageUp => first.saturating_sub(extent.shown.max(1)),
        Scroll::PageDown => first.saturating_add(extent.shown.max(1)).min(last),
        Scroll::First => 0,
        Scroll::Last => last,
        Scroll::Thumb { row, grab } => match bar {
            Some(bar) => bar.first_at(row, grab, last),
            None => first,
        },
    };
    let home = if data_order { last } else { 0 };
    if target == home {
        return RowPlace::Follow;
    }
    let time = if data_order {
        times.and_then(|times| times.get(target).copied())
    } else {
        None
    };
    let same_time = times.zip(time).map_or(0, |(times, time)| {
        times[..target].iter().filter(|t| **t == time).count()
    });
    RowPlace::Held {
        first: target,
        time,
        same_time,
    }
}

/// The scroll bar of one panel, in the cells of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bar {
    /// The column of the bar, which is the right border of the panel.
    pub(crate) x: u16,
    /// The row of the button `▲`.
    pub(crate) up: u16,
    /// The row of the button `▼`.
    pub(crate) down: u16,
    /// The first row of the thumb.
    pub(crate) thumb: u16,
    /// The number of rows of the thumb. It is 0 when the bar holds no track.
    pub(crate) size: u16,
}

impl Bar {
    /// Returns the scroll bar of a panel in this area, or `None` when the
    /// panel draws no bar.
    ///
    /// The panel draws a bar when it shows one row or more and fewer rows
    /// than it holds. The bar takes the right border, in the rows inside the
    /// border. The first of those rows holds `▲`, the last holds `▼`, and the
    /// rows between them hold the track. A panel that shows one row draws
    /// the two buttons and no track.
    pub(crate) fn of(area: Rect, extent: Extent) -> Option<Self> {
        if extent.shown == 0 || extent.total <= extent.shown || area.width < 3 || area.height < 4 {
            return None;
        }
        let up = area.y + 1;
        let down = area.bottom() - 2;
        let track = usize::from(down - up - 1);
        let (thumb, size) = if track == 0 {
            (down, 0)
        } else {
            let size = (track * extent.shown + extent.total / 2) / extent.total;
            let size = size.clamp(1, track);
            let room = track - size;
            let last = extent.last();
            let offset = (room * extent.first + last / 2) / last;
            (
                up + 1 + u16::try_from(offset).unwrap_or(0),
                u16::try_from(size).unwrap_or(1),
            )
        };
        Some(Self {
            x: area.right() - 1,
            up,
            down,
            thumb,
            size,
        })
    }

    /// Returns the part of the bar under one cell of the screen, or `None`
    /// for a cell outside the bar.
    pub(crate) fn part(self, column: u16, row: u16) -> Option<BarPart> {
        if column != self.x || row < self.up || row > self.down {
            return None;
        }
        Some(if row == self.up {
            BarPart::Up
        } else if row == self.down {
            BarPart::Down
        } else if row < self.thumb {
            BarPart::Above
        } else if row >= self.thumb + self.size {
            BarPart::Below
        } else {
            BarPart::Thumb {
                grab: row - self.thumb,
            }
        })
    }

    /// Returns the first row of the view for a thumb under the pointer.
    ///
    /// The pointer stands at the row `row`, over the cell `grab` of the
    /// thumb.
    ///
    /// `last` is the first row of the last page. The thumb stays inside the
    /// track, so a pointer above the track gives the first row and a pointer
    /// below it gives the last page.
    fn first_at(self, row: u16, grab: u16, last: usize) -> usize {
        let track = i64::from(self.down) - i64::from(self.up) - 1;
        let room = track - i64::from(self.size);
        if room <= 0 {
            return 0;
        }
        let top = (i64::from(row) - i64::from(grab) - i64::from(self.up) - 1).clamp(0, room);
        let last = i64::try_from(last).unwrap_or(i64::MAX);
        let first = (top * last + room / 2) / room;
        usize::try_from(first).unwrap_or(0)
    }

    /// Draws the bar over the right border, in the style of the border.
    pub(crate) fn render(self, style: Style, buf: &mut Buffer) {
        let mut put = |y: u16, symbol: &str| {
            if let Some(cell) = buf.cell_mut((self.x, y)) {
                cell.set_symbol(symbol).set_style(style);
            }
        };
        put(self.up, UP_BUTTON);
        put(self.down, DOWN_BUTTON);
        for y in self.up + 1..self.down {
            let inside = y >= self.thumb && y < self.thumb + self.size;
            put(y, if inside { THUMB } else { TRACK });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(total: usize, shown: usize, first: usize) -> Extent {
        Extent {
            total,
            shown,
            first,
        }
    }

    #[test]
    fn the_default_place_of_the_order_of_the_data_is_the_last_page() {
        assert_eq!(first_row(RowPlace::Follow, 10, 4, true, None), 6);
        assert_eq!(first_row(RowPlace::Follow, 10, 4, false, None), 0);
        assert_eq!(first_row(RowPlace::Follow, 3, 4, true, None), 0);
    }

    #[test]
    fn a_held_place_stays_inside_the_rows() {
        let held = RowPlace::Held {
            first: 8,
            time: None,
            same_time: 0,
        };
        assert_eq!(first_row(held, 10, 4, false, None), 6);
        assert_eq!(first_row(held, 20, 4, false, None), 8);
    }

    #[test]
    fn a_held_table_finds_the_row_of_its_time() {
        let held = RowPlace::Held {
            first: 2,
            time: Some(300),
            same_time: 0,
        };
        // The oldest row left the data, so the row of the time 300 is now
        // the second row.
        let times = [200, 300, 400, 500, 600, 700];
        assert_eq!(first_row(held, 6, 2, true, Some(&times)), 1);
        // The row of that time left the data too.
        let later = [400, 500, 600, 700, 800, 900];
        assert_eq!(first_row(held, 6, 2, true, Some(&later)), 0);
        // A top panel holds the position.
        assert_eq!(first_row(held, 6, 2, false, Some(&times)), 2);
    }

    #[test]
    fn a_held_table_stays_at_the_last_row_of_its_time_when_that_time_lost_rows() {
        let held = RowPlace::Held {
            first: 4,
            time: Some(300),
            same_time: 4,
        };
        let times = [300, 300, 400, 400, 400, 400];
        assert_eq!(first_row(held, 6, 2, true, Some(&times)), 1);
    }

    #[test]
    fn a_move_to_the_default_place_follows_the_data_again() {
        let table = place_after(extent(10, 4, 3), Scroll::Last, None, true, None);
        assert_eq!(table, RowPlace::Follow);
        let top = place_after(extent(10, 4, 3), Scroll::First, None, false, None);
        assert_eq!(top, RowPlace::Follow);
        let down = place_after(extent(10, 4, 3), Scroll::Down(9), None, true, None);
        assert_eq!(down, RowPlace::Follow);
    }

    #[test]
    fn a_move_away_from_the_default_place_holds_the_time_of_its_first_row() {
        let times = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
        let held = place_after(extent(10, 4, 6), Scroll::Up(3), None, true, Some(&times));
        assert_eq!(
            held,
            RowPlace::Held {
                first: 3,
                time: Some(40),
                same_time: 0,
            }
        );
        let page = place_after(extent(10, 4, 0), Scroll::PageDown, None, false, None);
        assert_eq!(
            page,
            RowPlace::Held {
                first: 4,
                time: None,
                same_time: 0,
            }
        );
        let up = place_after(extent(10, 4, 5), Scroll::PageUp, None, false, None);
        assert_eq!(
            up,
            RowPlace::Held {
                first: 1,
                time: None,
                same_time: 0,
            }
        );
    }

    #[test]
    fn the_bar_takes_the_right_border_inside_the_corners() {
        // A panel of 8 rows shows a header and 5 rows of 20.
        let bar = Bar::of(Rect::new(2, 1, 10, 8), extent(20, 5, 0)).expect("The panel scrolls.");
        assert_eq!((bar.x, bar.up, bar.down), (11, 2, 7));
        // The track holds 4 cells, and the thumb takes 1 of them at the top.
        assert_eq!((bar.thumb, bar.size), (3, 1));
        let end = Bar::of(Rect::new(2, 1, 10, 8), extent(20, 5, 15)).expect("The panel scrolls.");
        assert_eq!((end.thumb, end.size), (6, 1));
    }

    #[test]
    fn a_panel_that_shows_every_row_or_no_row_draws_no_bar() {
        assert_eq!(Bar::of(Rect::new(0, 0, 10, 8), extent(5, 5, 0)), None);
        assert_eq!(Bar::of(Rect::new(0, 0, 10, 3), extent(5, 0, 0)), None);
    }

    #[test]
    fn a_panel_that_shows_one_row_draws_the_buttons_alone() {
        let bar = Bar::of(Rect::new(0, 0, 10, 4), extent(5, 1, 0)).expect("The panel scrolls.");
        assert_eq!((bar.up, bar.down, bar.size), (1, 2, 0));
        assert_eq!(bar.part(9, 1), Some(BarPart::Up));
        assert_eq!(bar.part(9, 2), Some(BarPart::Down));
    }

    #[test]
    fn each_cell_of_the_bar_names_its_part() {
        let bar = Bar::of(Rect::new(0, 0, 10, 10), extent(14, 7, 4)).expect("The panel scrolls.");
        // The track holds 6 cells, from row 2 to row 7, and the thumb takes 3.
        assert_eq!((bar.thumb, bar.size), (4, 3));
        assert_eq!(bar.part(9, 1), Some(BarPart::Up));
        assert_eq!(bar.part(9, 2), Some(BarPart::Above));
        assert_eq!(bar.part(9, 3), Some(BarPart::Above));
        assert_eq!(bar.part(9, 4), Some(BarPart::Thumb { grab: 0 }));
        assert_eq!(bar.part(9, 6), Some(BarPart::Thumb { grab: 2 }));
        assert_eq!(bar.part(9, 7), Some(BarPart::Below));
        assert_eq!(bar.part(9, 8), Some(BarPart::Down));
        assert_eq!(bar.part(8, 4), None);
        assert_eq!(bar.part(9, 0), None);
        assert_eq!(bar.part(9, 9), None);
    }

    #[test]
    fn a_drag_of_the_thumb_puts_the_view_under_the_pointer() {
        let bar = Bar::of(Rect::new(0, 0, 10, 10), extent(14, 7, 0)).expect("The panel scrolls.");
        // The thumb takes 3 of 6 cells, so it has 3 cells of room, and the
        // last page starts at row 7.
        assert_eq!(bar.first_at(2, 0, 7), 0);
        assert_eq!(bar.first_at(5, 0, 7), 7);
        assert_eq!(bar.first_at(4, 1, 7), 2);
        assert_eq!(bar.first_at(0, 0, 7), 0, "A pointer above the track.");
        assert_eq!(bar.first_at(9, 0, 7), 7, "A pointer below the track.");
    }
}
