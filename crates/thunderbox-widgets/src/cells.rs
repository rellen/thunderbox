//! The planner that places equal cells in an area.
//!
//! The planner draws nothing. It takes plain values and it returns plain
//! values, so a unit test calls it with no buffer. The stat panel uses it today.
//! The grid panel uses it later.
//!
//! The planner follows these rules:
//!
//! - Every cell has the same size. The planner plans against the smallest cell,
//!   so two cells never differ by one cell of width.
//! - In row order, the planner takes as many columns as fit, and then as many
//!   rows as the cells need. Cell `i` stands at column `i % columns`.
//! - In column order, the planner uses every row of the area first. Cell `i`
//!   stands at row `i % rows`.
//! - When some cells do not fit, the last row of the area holds a note. The
//!   planner returns the count of the cells that it dropped.

// The grid panel uses the column order, the stated count of columns, and the
// rectangle of each cell. No panel uses them yet.
#![allow(dead_code)]

use ratatui_core::layout::Rect;

/// The order in which the cells fill the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    /// The cells fill a row from left to right. The planner then starts the
    /// next row.
    Rows,
    /// The cells fill a column from top to bottom. The planner then starts the
    /// next column.
    Columns,
}

/// What the planner needs to know about the cells and the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    /// The area that holds the cells.
    pub area: Rect,
    /// The count of the cells that the caller wants.
    pub count: usize,
    /// The smallest width of one cell, in cells of the screen.
    pub min_width: u16,
    /// The height of one cell, in rows of the screen.
    pub height: u16,
    /// The count of empty columns between two cells in one row.
    pub gap: u16,
    /// The order in which the cells fill the area.
    pub order: Order,
    /// The count of columns that the caller states. The planner uses fewer
    /// columns when the stated count does not fit. A stated count of zero
    /// stands for one column.
    pub columns: Option<u16>,
    /// When this field is true, one cell fits in an area that is smaller than
    /// the cell. The stat panel needs this rule, because it draws one tile in
    /// every area.
    pub at_least_one: bool,
}

/// The place of each cell, and the count of the cells that do not fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The part of the area that holds the cells. The note row is not in it.
    pub body: Rect,
    /// The row of the note. The field is `None` when every cell fits, and when
    /// the area has no room for a row of the note.
    pub note: Option<Rect>,
    /// The count of columns that hold a cell.
    pub columns: u16,
    /// The count of rows that hold a cell.
    pub rows: u16,
    /// The rectangle of each cell that fits, in the order of the items.
    pub cells: Vec<Rect>,
    /// The count of the cells that do not fit.
    pub dropped: usize,
}

/// Returns the count of columns and rows that fit in an area.
fn fit(request: &Request, area: Rect) -> (u16, u16) {
    let step = u32::from(request.min_width.max(1)) + u32::from(request.gap);
    let across = (u32::from(area.width) + u32::from(request.gap)) / step;
    let mut columns = u16::try_from(across).unwrap_or(u16::MAX);
    let mut rows = area.height / request.height.max(1);
    if request.at_least_one {
        columns = columns.max(1);
        rows = rows.max(1);
    }
    if let Some(stated) = request.columns {
        columns = columns.min(stated.max(1));
    }
    (columns, rows)
}

/// Returns the plan for a request.
///
/// The function returns no cell for a count of zero, for an area of zero width,
/// and for an area of zero height. It reserves the last row of the area for a
/// note. It does so when some cells do not fit, and when the area holds at
/// least two rows.
pub(crate) fn plan(request: &Request) -> Plan {
    let area = request.area;
    let (columns, rows) = fit(request, area);
    let room = usize::from(columns) * usize::from(rows);
    let (body, note) = if request.count > room && area.height >= 2 && area.width > 0 {
        (
            Rect {
                height: area.height - 1,
                ..area
            },
            Some(Rect {
                y: area.y + area.height - 1,
                height: 1,
                ..area
            }),
        )
    } else {
        (area, None)
    };
    let (max_columns, max_rows) = fit(request, body);
    let room = usize::from(max_columns) * usize::from(max_rows);
    let shown = request.count.min(room);
    if shown == 0 {
        return Plan {
            body,
            note,
            columns: 0,
            rows: 0,
            cells: Vec::new(),
            dropped: request.count,
        };
    }
    let (columns, rows) = match request.order {
        Order::Rows => {
            let columns = max_columns.min(u16::try_from(shown).unwrap_or(u16::MAX));
            let rows = shown.div_ceil(usize::from(columns));
            (columns, u16::try_from(rows).unwrap_or(max_rows))
        }
        Order::Columns => {
            let rows = max_rows.min(u16::try_from(shown).unwrap_or(u16::MAX));
            let columns = shown.div_ceil(usize::from(rows));
            (u16::try_from(columns).unwrap_or(max_columns), rows)
        }
    };
    let gaps = u32::from(request.gap) * u32::from(columns - 1);
    let width = (u32::from(body.width).saturating_sub(gaps) / u32::from(columns)) as u16;
    let height = request.height.min(body.height);
    let cells = (0..shown)
        .map(|index| {
            let (column, row) = match request.order {
                Order::Rows => (index % usize::from(columns), index / usize::from(columns)),
                Order::Columns => (index / usize::from(rows), index % usize::from(rows)),
            };
            let x = column as u32 * (u32::from(width) + u32::from(request.gap));
            let y = row as u32 * u32::from(height);
            Rect {
                x: body.x.saturating_add(x as u16),
                y: body.y.saturating_add(y as u16),
                width,
                height,
            }
        })
        .collect();
    Plan {
        body,
        note,
        columns,
        rows,
        cells,
        dropped: request.count - shown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a request for a cell of 8 columns and 1 row, with a gap of 2.
    fn request(area: Rect, count: usize, order: Order) -> Request {
        Request {
            area,
            count,
            min_width: 8,
            height: 1,
            gap: 2,
            order,
            columns: None,
            at_least_one: false,
        }
    }

    #[test]
    fn row_order_fills_a_row_before_it_starts_the_next_row() {
        let plan = plan(&request(Rect::new(0, 0, 38, 4), 8, Order::Rows));
        // Four cells of 8 columns and three gaps of 2 columns need 38 columns.
        assert_eq!((plan.columns, plan.rows), (4, 2));
        let places: Vec<(u16, u16)> = plan.cells.iter().map(|c| (c.x, c.y)).collect();
        assert_eq!(
            places,
            vec![
                (0, 0),
                (10, 0),
                (20, 0),
                (30, 0),
                (0, 1),
                (10, 1),
                (20, 1),
                (30, 1)
            ]
        );
    }

    #[test]
    fn column_order_fills_every_row_before_it_starts_the_next_column() {
        let plan = plan(&request(Rect::new(0, 0, 38, 4), 8, Order::Columns));
        assert_eq!((plan.columns, plan.rows), (2, 4));
        for (index, cell) in plan.cells.iter().enumerate() {
            assert_eq!(usize::from(cell.y), index % 4, "Cell {index} row.");
            assert_eq!(usize::from(cell.x) > 0, index >= 4, "Cell {index} column.");
        }
    }

    #[test]
    fn column_order_shares_the_width_in_equal_parts() {
        let plan = plan(&request(Rect::new(0, 0, 38, 4), 8, Order::Columns));
        // Two columns and one gap of 2 columns leave 36 columns for the cells.
        assert!(plan.cells.iter().all(|c| c.width == 18));
        assert_eq!(plan.cells[4].x, 20);
    }

    #[test]
    fn column_order_needs_only_the_columns_that_the_cells_use() {
        let plan = plan(&request(Rect::new(0, 0, 100, 4), 3, Order::Columns));
        assert_eq!((plan.columns, plan.rows), (1, 3));
    }

    #[test]
    fn column_order_stops_at_the_columns_that_fit() {
        // Two columns of 8 columns and a gap fit in 20 columns. The note takes
        // one of the four rows, so the cells fill two columns of three rows.
        let plan = plan(&request(Rect::new(0, 0, 20, 4), 10, Order::Columns));
        assert_eq!((plan.columns, plan.rows), (2, 3));
        assert_eq!(plan.cells.len(), 6);
        assert_eq!(plan.dropped, 4);
    }

    #[test]
    fn row_order_gives_every_cell_the_same_width() {
        // 41 columns do not divide into four equal parts.
        let plan = plan(&request(Rect::new(0, 0, 41, 2), 4, Order::Rows));
        assert_eq!(plan.columns, 4);
        let first = plan.cells[0].width;
        assert!(plan.cells.iter().all(|c| c.width == first));
        let last = plan.cells[3];
        assert!(last.x + last.width <= 41, "A cell stays inside the area.");
    }

    #[test]
    fn a_stated_count_of_columns_sets_the_columns_when_it_fits() {
        let mut ask = request(Rect::new(0, 0, 100, 4), 8, Order::Rows);
        ask.columns = Some(3);
        let plan = plan(&ask);
        assert_eq!((plan.columns, plan.rows), (3, 3));
        assert_eq!(plan.cells[3].x, plan.cells[0].x);
    }

    #[test]
    fn a_stated_count_of_columns_gives_way_when_it_does_not_fit() {
        let mut ask = request(Rect::new(0, 0, 20, 4), 8, Order::Rows);
        ask.columns = Some(9);
        let plan = plan(&ask);
        assert_eq!(plan.columns, 2);
    }

    #[test]
    fn a_stated_count_of_columns_limits_column_order() {
        let mut ask = request(Rect::new(0, 0, 100, 3), 8, Order::Columns);
        ask.columns = Some(2);
        let plan = plan(&ask);
        // The note takes one row. Two columns of two rows hold four cells.
        assert_eq!((plan.columns, plan.rows), (2, 2));
        assert_eq!((plan.cells.len(), plan.dropped), (4, 4));
    }

    #[test]
    fn a_stated_count_of_zero_columns_stands_for_one_column() {
        let mut ask = request(Rect::new(0, 0, 100, 4), 2, Order::Rows);
        ask.columns = Some(0);
        assert_eq!(plan(&ask).columns, 1);
    }

    #[test]
    fn cells_that_do_not_fit_leave_the_last_row_for_the_note() {
        let plan = plan(&request(Rect::new(2, 3, 20, 3), 10, Order::Rows));
        // Two columns fit. The note takes one of the three rows.
        assert_eq!(plan.body, Rect::new(2, 3, 20, 2));
        assert_eq!(plan.note, Some(Rect::new(2, 5, 20, 1)));
        assert_eq!(plan.cells.len(), 4);
        assert_eq!(plan.dropped, 6);
    }

    #[test]
    fn the_count_of_cells_that_fit_and_the_count_that_do_not_fit_add_up() {
        for order in [Order::Rows, Order::Columns] {
            for count in 0..40 {
                let plan = plan(&request(Rect::new(0, 0, 30, 4), count, order));
                assert_eq!(plan.cells.len() + plan.dropped, count);
            }
        }
    }

    #[test]
    fn the_note_is_absent_when_every_cell_fits() {
        let plan = plan(&request(Rect::new(0, 0, 38, 4), 8, Order::Rows));
        assert_eq!(plan.note, None);
        assert_eq!(plan.dropped, 0);
    }

    #[test]
    fn an_area_of_one_row_holds_no_note() {
        let plan = plan(&request(Rect::new(0, 0, 20, 1), 10, Order::Rows));
        assert_eq!(plan.note, None);
        assert_eq!((plan.cells.len(), plan.dropped), (2, 8));
    }

    #[test]
    fn no_cell_fits_in_an_area_that_is_narrower_than_one_cell() {
        let plan = plan(&request(Rect::new(0, 0, 7, 4), 3, Order::Rows));
        assert!(plan.cells.is_empty());
        assert_eq!((plan.columns, plan.rows, plan.dropped), (0, 0, 3));
        assert!(plan.note.is_some(), "The note states the dropped cells.");
    }

    #[test]
    fn an_area_of_zero_width_holds_no_cell_and_no_note() {
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&request(Rect::new(0, 0, 0, 4), 3, order));
            assert!(plan.cells.is_empty());
            assert_eq!(plan.note, None);
            assert_eq!(plan.dropped, 3);
        }
    }

    #[test]
    fn an_area_of_zero_height_holds_no_cell_and_no_note() {
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&request(Rect::new(0, 0, 40, 0), 3, order));
            assert!(plan.cells.is_empty());
            assert_eq!(plan.note, None);
            assert_eq!(plan.dropped, 3);
        }
    }

    #[test]
    fn a_count_of_zero_holds_no_cell_and_no_note() {
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&request(Rect::new(0, 0, 40, 4), 0, order));
            assert!(plan.cells.is_empty());
            assert_eq!((plan.columns, plan.rows, plan.dropped), (0, 0, 0));
            assert_eq!(plan.note, None);
        }
    }

    #[test]
    fn at_least_one_keeps_one_cell_in_an_area_that_is_smaller_than_a_cell() {
        let mut ask = request(Rect::new(0, 0, 5, 1), 3, Order::Rows);
        ask.at_least_one = true;
        let plan = plan(&ask);
        assert_eq!((plan.columns, plan.rows), (1, 1));
        assert_eq!(plan.cells.len(), 1);
        assert_eq!(plan.dropped, 2);
        assert_eq!(plan.cells[0].width, 5);
    }

    #[test]
    fn a_cell_of_two_rows_stands_two_rows_below_the_cell_above_it() {
        let mut ask = request(Rect::new(0, 0, 20, 5), 4, Order::Rows);
        ask.height = 2;
        let plan = plan(&ask);
        assert_eq!((plan.columns, plan.rows), (2, 2));
        assert_eq!(plan.cells[2].y, 2);
        assert!(plan.cells.iter().all(|c| c.height == 2));
    }

    #[test]
    fn a_wide_area_does_not_overflow_the_arithmetic() {
        let ask = request(Rect::new(0, 0, u16::MAX, u16::MAX), 100_000, Order::Columns);
        let plan = plan(&ask);
        assert_eq!(plan.cells.len() + plan.dropped, 100_000);
    }
}
