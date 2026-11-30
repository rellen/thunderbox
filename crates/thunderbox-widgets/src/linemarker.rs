//! The rules of the markers that draw a chart as a line of box drawing
//! characters.
//!
//! The arc line and the heavy line give each column of a plot one level, and
//! each level is one row of the plot. The functions here choose the character
//! of each cell, and they write the cells into a buffer. They run no query and
//! they never call ratatui to draw a point. ADR 0123 in `docs/contributor/adr`
//! records the rules.

use std::ops::Range;

use ratatui_core::buffer::Buffer;
use ratatui_core::style::Color;

use crate::Marker;

/// The six characters of one kind of line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineSet {
    /// The line stays in its row.
    pub(crate) horizontal: char,
    /// The line crosses a row on its way up or down.
    pub(crate) vertical: char,
    /// The line rises. This corner ends the old row: it joins the line on its
    /// left to the line above it.
    pub(crate) rise_from: char,
    /// The line rises. This corner starts the new row: it joins the line below
    /// it to the line on its right.
    pub(crate) rise_to: char,
    /// The line falls. This corner ends the old row: it joins the line on its
    /// left to the line below it.
    pub(crate) fall_from: char,
    /// The line falls. This corner starts the new row: it joins the line above
    /// it to the line on its right.
    pub(crate) fall_to: char,
}

/// The arc line: `─ │ ╯ ╭ ╮ ╰`.
pub(crate) const ARC: LineSet = LineSet {
    horizontal: '─',
    vertical: '│',
    rise_from: '╯',
    rise_to: '╭',
    fall_from: '╮',
    fall_to: '╰',
};

/// The heavy line: `━ ┃ ┛ ┏ ┓ ┗`.
pub(crate) const HEAVY: LineSet = LineSet {
    horizontal: '━',
    vertical: '┃',
    rise_from: '┛',
    rise_to: '┏',
    fall_from: '┓',
    fall_to: '┗',
};

/// Returns the characters of a line marker, or `None` for each other marker.
pub(crate) fn line_set(marker: Marker) -> Option<&'static LineSet> {
    match marker {
        Marker::Line => Some(&ARC),
        Marker::HeavyLine => Some(&HEAVY),
        _ => None,
    }
}

/// Returns the character of one cell of a column, or `None` when the column
/// leaves the cell empty.
///
/// A row counts from the bottom of the plot, so a larger row is higher. The
/// `before` argument holds the row of the column on the left, or `None` when
/// that column holds no value. The `here` argument holds the row of this
/// column, and `row` holds the row of the cell. The result depends on these
/// three numbers alone, so a column keeps its character while the window
/// moves.
///
/// - The value stays in its row, or no column lies on the left: the cell of
///   the row `here` holds the horizontal character.
/// - The value rises. The row `before` holds the corner that ends the old row.
///   The row `here` holds the corner that starts the new row. Each row between
///   them holds the vertical character.
/// - The value falls. The row `before` holds the corner that leaves the old row
///   downward. The row `here` holds the corner that starts the new row. Each
///   row between them holds the vertical character.
pub(crate) fn line_cell(set: &LineSet, before: Option<u16>, here: u16, row: u16) -> Option<char> {
    let Some(before) = before.filter(|&before| before != here) else {
        return (row == here).then_some(set.horizontal);
    };
    let rises = here > before;
    let (low, high) = if rises {
        (before, here)
    } else {
        (here, before)
    };
    if row < low || row > high {
        return None;
    }
    Some(match (rises, row == before, row == here) {
        (true, true, _) => set.rise_from,
        (true, _, true) => set.rise_to,
        (false, true, _) => set.fall_from,
        (false, _, true) => set.fall_to,
        _ => set.vertical,
    })
}

/// The row of one column of a plot, and the value that gave the row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Level {
    /// The row, counted from the bottom of the plot.
    pub(crate) row: u16,
    /// The value of the column. The chart of one row colours a cell by it.
    pub(crate) value: f64,
}

/// Returns the row of a value on an axis.
///
/// The lower end of the axis is row 0, and the upper end is the last row. A
/// value outside the axis takes the nearest row. An axis with no height, and
/// a plot of one row, give row 0.
fn row_of(value: f64, bounds: [f64; 2], rows: u16) -> u16 {
    let last = f64::from(rows.saturating_sub(1));
    let span = bounds[1] - bounds[0];
    if last <= 0.0 || span.is_nan() || span <= 0.0 {
        return 0;
    }
    ((value - bounds[0]) / span * last).round().clamp(0.0, last) as u16
}

/// Returns the level of each column of one series.
///
/// The list holds `columns + 1` items. Item 0 is the column before the plot,
/// and item `i + 1` is column `i` of the plot. The column before the plot lets
/// the oldest column of the plot draw the character that it draws inside a
/// longer plot.
///
/// Each run holds its points as pairs of a column and a value, in the order of
/// the column. The function applies these rules:
///
/// - A column that holds several points takes the largest value.
/// - A column between two points of one run holds the level of the earlier
///   point. A gap in time is not a hole (ADR 0069 in `docs/contributor/adr`).
/// - A column that no run reaches has no level. A hole, and the time after the
///   newest point, give such a column.
///
/// The level of a column therefore depends on the points of its own column. It
/// also depends on the last point before it, and on no later point.
pub(crate) fn levels(
    runs: &[Vec<(i64, f64)>],
    columns: usize,
    rows: u16,
    bounds: [f64; 2],
) -> Vec<Option<Level>> {
    let mut out: Vec<Option<Level>> = vec![None; columns + 1];
    let level_of = |value: f64| Level {
        row: row_of(value, bounds, rows),
        value,
    };
    // Item `i` of `out` is column `i - 1`.
    let slot = |column: i64| usize::try_from(column.saturating_add(1)).ok();
    let put = |out: &mut Vec<Option<Level>>, column: i64, level: Level| {
        if let Some(item) = slot(column).and_then(|at| out.get_mut(at))
            && item.is_none_or(|old| level.value > old.value)
        {
            *item = Some(level);
        }
    };
    let lowest = -1_i64;
    let end = i64::try_from(columns).unwrap_or(i64::MAX);
    for run in runs {
        let mut groups: Vec<(i64, f64)> = Vec::with_capacity(run.len());
        for &(column, value) in run {
            match groups.last_mut() {
                Some(last) if last.0 == column => last.1 = last.1.max(value),
                _ => groups.push((column, value)),
            }
        }
        for (k, &(column, value)) in groups.iter().enumerate() {
            let level = level_of(value);
            put(&mut out, column, level);
            if let Some(&(next, _)) = groups.get(k + 1) {
                let from = column.saturating_add(1).max(lowest);
                for held in from..next.min(end) {
                    put(&mut out, held, level);
                }
            }
        }
    }
    out
}

/// Writes the line of one series into the plot of a buffer.
///
/// The `columns` argument holds the columns of the buffer that hold the plot,
/// and the `rows` argument holds its rows. The `levels` argument is the result
/// of [`levels`] for that plot. The function writes a cell only where
/// `writable` returns `true`, so a legend that lies over the plot stays whole.
/// The `colour` function returns the colour of a cell from its row in the
/// buffer and its level. The function replaces the symbol and the foreground
/// of a cell, and it keeps the background.
pub(crate) fn draw_line(
    buf: &mut Buffer,
    columns: &Range<u16>,
    rows: &Range<u16>,
    levels: &[Option<Level>],
    set: &LineSet,
    writable: &dyn Fn(u16, u16) -> bool,
    colour: &dyn Fn(u16, Level) -> Color,
) {
    let height = rows.end.saturating_sub(rows.start);
    for (i, x) in columns.clone().enumerate() {
        let Some(here) = levels.get(i + 1).copied().flatten() else {
            continue;
        };
        let before = levels.get(i).copied().flatten().map(|level| level.row);
        let (low, high) = match before {
            Some(before) => (before.min(here.row), before.max(here.row)),
            None => (here.row, here.row),
        };
        for row in low..=high.min(height.saturating_sub(1)) {
            let Some(character) = line_cell(set, before, here.row, row) else {
                continue;
            };
            let y = rows.end - 1 - row;
            if !writable(x, y) {
                continue;
            }
            let mut utf8 = [0_u8; 4];
            let cell = &mut buf[(x, y)];
            cell.set_symbol(character.encode_utf8(&mut utf8));
            cell.set_fg(colour(y, here));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns the cells of one column as text, from the top row to row 0.
    /// The plot holds `height` rows.
    fn column(set: &LineSet, before: Option<u16>, here: u16, height: u16) -> String {
        (0..height)
            .rev()
            .map(|row| line_cell(set, before, here, row).unwrap_or(' '))
            .collect()
    }

    #[test]
    fn the_first_column_holds_the_horizontal_character_in_its_row() {
        assert_eq!(column(&ARC, None, 2, 5), "  ─  ");
        assert_eq!(column(&HEAVY, None, 0, 3), "  ━");
    }

    #[test]
    fn a_value_in_the_row_of_the_column_before_holds_the_horizontal_character() {
        assert_eq!(column(&ARC, Some(3), 3, 5), " ─   ");
        assert_eq!(column(&HEAVY, Some(3), 3, 5), " ━   ");
    }

    #[test]
    fn a_rise_of_one_row_holds_the_two_corners() {
        assert_eq!(column(&ARC, Some(1), 2, 4), " ╭╯ ");
        assert_eq!(column(&HEAVY, Some(1), 2, 4), " ┏┛ ");
    }

    #[test]
    fn a_rise_of_several_rows_holds_the_vertical_character_between_the_corners() {
        assert_eq!(column(&ARC, Some(0), 3, 5), " ╭││╯");
        assert_eq!(column(&HEAVY, Some(0), 3, 5), " ┏┃┃┛");
    }

    #[test]
    fn a_fall_holds_the_corner_that_leaves_the_old_row_and_the_corner_of_the_new_row() {
        assert_eq!(column(&ARC, Some(2), 1, 4), " ╮╰ ");
        assert_eq!(column(&ARC, Some(4), 1, 5), "╮││╰ ");
        assert_eq!(column(&HEAVY, Some(4), 1, 5), "┓┃┃┗ ");
    }

    #[test]
    fn a_column_after_a_hole_starts_with_the_horizontal_character() {
        // The column before a hole holds no level, so the call passes `None`.
        assert_eq!(column(&ARC, None, 4, 5), "─    ");
    }

    #[test]
    fn each_set_holds_six_different_characters() {
        for set in [ARC, HEAVY] {
            let mut all = vec![
                set.horizontal,
                set.vertical,
                set.rise_from,
                set.rise_to,
                set.fall_from,
                set.fall_to,
            ];
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), 6);
        }
        let arc: String = [
            ARC.horizontal,
            ARC.vertical,
            ARC.rise_to,
            ARC.fall_from,
            ARC.rise_from,
            ARC.fall_to,
        ]
        .iter()
        .collect();
        assert_eq!(arc, "─│╭╮╯╰");
        let heavy: String = [
            HEAVY.horizontal,
            HEAVY.vertical,
            HEAVY.rise_to,
            HEAVY.fall_from,
            HEAVY.rise_from,
            HEAVY.fall_to,
        ]
        .iter()
        .collect();
        assert_eq!(heavy, "━┃┏┓┛┗");
    }

    #[test]
    fn only_the_two_line_markers_have_a_set() {
        assert_eq!(line_set(Marker::Line), Some(&ARC));
        assert_eq!(line_set(Marker::HeavyLine), Some(&HEAVY));
        assert_eq!(line_set(Marker::Braille), None);
        assert_eq!(line_set(Marker::Block), None);
    }

    fn rows_of(levels: &[Option<Level>]) -> Vec<Option<u16>> {
        levels.iter().map(|l| l.map(|l| l.row)).collect()
    }

    #[test]
    fn a_value_takes_the_nearest_row_of_the_axis() {
        assert_eq!(row_of(0.0, [0.0, 100.0], 11), 0);
        assert_eq!(row_of(100.0, [0.0, 100.0], 11), 10);
        assert_eq!(row_of(44.0, [0.0, 100.0], 11), 4);
        assert_eq!(row_of(46.0, [0.0, 100.0], 11), 5);
        assert_eq!(row_of(500.0, [0.0, 100.0], 11), 10);
        assert_eq!(row_of(-5.0, [0.0, 100.0], 11), 0);
        assert_eq!(row_of(50.0, [0.0, 100.0], 1), 0);
        assert_eq!(row_of(50.0, [10.0, 10.0], 5), 0);
    }

    #[test]
    fn the_levels_hold_one_item_before_the_first_column() {
        let run = vec![(-1, 0.0), (0, 10.0), (1, 20.0)];
        let found = levels(&[run], 3, 3, [0.0, 20.0]);
        assert_eq!(rows_of(&found), [Some(0), Some(1), Some(2), None]);
    }

    #[test]
    fn a_column_that_holds_several_points_takes_the_largest_value() {
        let run = vec![(0, 5.0), (0, 20.0), (0, 10.0), (1, 0.0)];
        let found = levels(&[run], 2, 3, [0.0, 20.0]);
        assert_eq!(rows_of(&found), [None, Some(2), Some(0)]);
    }

    #[test]
    fn a_column_between_two_points_of_one_run_holds_the_earlier_level() {
        let run = vec![(0, 20.0), (3, 0.0)];
        let found = levels(&[run], 5, 3, [0.0, 20.0]);
        assert_eq!(
            rows_of(&found),
            [None, Some(2), Some(2), Some(2), Some(0), None]
        );
    }

    #[test]
    fn a_hole_leaves_its_columns_with_no_level() {
        let one = vec![(0, 10.0), (1, 10.0)];
        let two = vec![(4, 20.0)];
        let found = levels(&[one, two], 6, 3, [0.0, 20.0]);
        assert_eq!(
            rows_of(&found),
            [None, Some(1), Some(1), None, None, Some(2), None]
        );
    }

    #[test]
    fn the_hold_before_the_plot_reaches_the_first_column() {
        // The point at column -5 lies far before the plot.
        let run = vec![(-5, 20.0), (2, 0.0)];
        let found = levels(&[run], 4, 3, [0.0, 20.0]);
        assert_eq!(rows_of(&found), [Some(2), Some(2), Some(2), Some(0), None]);
    }

    #[test]
    fn a_point_far_outside_the_plot_gives_no_panic() {
        let run = vec![(i64::MIN, 1.0), (i64::MAX, 2.0)];
        let found = levels(&[run], 4, 3, [0.0, 20.0]);
        assert_eq!(found.len(), 5);
    }

    #[test]
    fn draw_line_writes_the_cells_of_a_rise_and_leaves_a_blocked_cell() {
        let area = ratatui_core::layout::Rect::new(0, 0, 3, 3);
        let mut buf = Buffer::empty(area);
        let found = levels(&[vec![(0, 0.0), (1, 20.0), (2, 20.0)]], 3, 3, [0.0, 20.0]);
        let colour = |_: u16, _: Level| Color::Red;
        draw_line(
            &mut buf,
            &(0..3),
            &(0..3),
            &found,
            &ARC,
            &|x, y| !(x == 1 && y == 1),
            &colour,
        );
        let text: Vec<String> = (0..3)
            .map(|y| (0..3).map(|x| buf[(x, y)].symbol().to_string()).collect())
            .collect();
        // Column 1 holds `╭`, `│`, and `╯` from the top. The blocked cell
        // stays blank.
        assert_eq!(text, [" ╭─", "   ", "─╯ "]);
    }
}
