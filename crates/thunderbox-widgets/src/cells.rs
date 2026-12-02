//! The planner that places equal cells in an area.
//!
//! The planner draws nothing. It takes plain values and it returns plain
//! values, so a unit test calls it with no buffer. The stat panel and the grid
//! panel use it.
//!
//! The planner follows these rules:
//!
//! - Every cell has the same size. The planner plans against the smallest cell,
//!   so two cells never differ by one cell of width.
//! - A count of columns is possible when it lies inside the limits of the
//!   columns. A cell of that count must not be narrower than the smallest
//!   cell. The planner can use the rows of the area. It uses no more rows than
//!   the largest count of rows.
//! - With the choice [`Choice::Fewest`], the planner takes the smallest
//!   possible count of columns whose rows hold every cell. Each cell is then as
//!   wide as possible. The planner adds a column only when the rows cannot hold every cell.
//! - With the choice [`Choice::Widest`], the planner takes the largest possible
//!   count of columns.
//! - When no possible count holds every cell, the planner takes the largest
//!   possible count of columns. That count shows the most cells.
//! - The planner ignores a smallest count that does not fit. It then takes the
//!   largest possible count of columns.
//! - A request can state a gap of rows. The planner counts that gap when it
//!   counts the rows that fit, so `n` rows of cells need `n` heights and
//!   `n - 1` gaps.
//! - In row order, cell `i` stands at column `i % columns`. In column order,
//!   cell `i` stands at row `i % rows`.
//! - In column order with the choice [`Choice::Fewest`], the planner balances
//!   the columns when every cell fits. It uses the fewest rows that hold every
//!   cell in the chosen count of columns, so 10 cells in 2 columns fill 5 rows
//!   and 5 rows. A stated smallest count of rows still holds. ADR 0132 in
//!   `docs/contributor/adr` records this rule.
//! - In column order, when some cells do not fit, or with the choice
//!   [`Choice::Widest`], the planner uses every row of the area first.
//! - When some cells do not fit, the last row of the area holds a note. The
//!   planner returns the count of the cells that it dropped.

use ratatui_core::layout::Rect;
use thunderbox_core::Limit;

/// The order in which the cells fill the area.
///
/// The type is [`thunderbox_core::GridOrder`], so the dashboard file and the
/// planner use one type.
pub use thunderbox_core::GridOrder as Order;

/// The rule that chooses the count of columns from the possible counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The smallest count whose rows hold every cell. The grid panel uses this
    /// rule, so each cell is as wide as possible.
    Fewest,
    /// The largest count. The stat panel uses this rule, so its tiles fill
    /// as many columns as fit.
    Widest,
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
    /// The count of empty rows between two rows of cells. The grid panel
    /// uses one row for a line between two rows of cells. The stat panel uses
    /// none.
    pub row_gap: u16,
    /// The order in which the cells fill the area.
    pub order: Order,
    /// The rule that chooses the count of columns.
    pub choice: Choice,
    /// The limits of the count of columns. A limit of zero stands for one.
    pub columns: Limit,
    /// The limits of the count of rows. A limit of zero stands for one.
    pub rows: Limit,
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

/// The count of columns that the planner takes, and the rows that it can use.
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// The count of columns. The count is 0 when no cell fits.
    columns: u16,
    /// The count of rows that the area and the limits allow.
    rows: u16,
    /// States whether the rows of that many columns hold every cell.
    holds: bool,
}

/// Returns the count of columns and rows that fit in an area, before the
/// limits apply.
fn fit(request: &Request, area: Rect) -> (u16, u16) {
    let step = u32::from(request.min_width.max(1)) + u32::from(request.gap);
    let across = (u32::from(area.width) + u32::from(request.gap)) / step;
    let mut columns = u16::try_from(across).unwrap_or(u16::MAX);
    // A count of `n` rows of cells holds `n - 1` gaps.
    let tall = u32::from(request.height.max(1)) + u32::from(request.row_gap);
    let down = (u32::from(area.height) + u32::from(request.row_gap)) / tall;
    let mut rows = u16::try_from(down).unwrap_or(u16::MAX);
    if request.at_least_one {
        columns = columns.max(1);
        rows = rows.max(1);
    }
    (columns, rows)
}

/// Returns the shape that the planner takes for an area.
fn shape(request: &Request, area: Rect) -> Shape {
    let (across, down) = fit(request, area);
    let largest = across.min(request.columns.max.map_or(u16::MAX, |m| m.max(1)));
    let rows = down.min(request.rows.max.map_or(u16::MAX, |m| m.max(1)));
    if largest == 0 || rows == 0 {
        return Shape {
            columns: 0,
            rows,
            holds: request.count == 0,
        };
    }
    // A smallest count that does not fit has no effect. The count that fits applies.
    let smallest = request.columns.min.map_or(1, |m| m.max(1)).min(largest);
    let needed = request.count.div_ceil(usize::from(rows));
    let holds = needed <= usize::from(largest);
    let columns = match request.choice {
        Choice::Widest => largest,
        Choice::Fewest if holds => {
            // `needed` is not above `largest`, so the conversion cannot fail.
            smallest.max(u16::try_from(needed).unwrap_or(largest))
        }
        Choice::Fewest => largest,
    };
    Shape {
        columns,
        rows,
        holds,
    }
}

/// Returns the count of rows of a grid in column order that holds every cell.
///
/// The count is the fewest rows that hold every cell in the chosen count of
/// columns. A stated smallest count of rows raises the count, but never above
/// `every_row`, which is the most rows that the area and the cells allow.
fn balanced_rows(request: &Request, shape: Shape, every_row: u16) -> u16 {
    let columns = usize::from(shape.columns.max(1));
    let fewest = request.count.div_ceil(columns);
    let floor = request.rows.min.map_or(1, |m| m.max(1));
    u16::try_from(fewest)
        .unwrap_or(every_row)
        .max(floor)
        .min(every_row)
}

/// Returns the plan for a request.
///
/// The function returns no cell for a count of zero, for an area of zero width,
/// and for an area of zero height. It reserves the last row of the area for a
/// note. It does so when some cells do not fit, and when the area holds at
/// least two rows.
pub(crate) fn plan(request: &Request) -> Plan {
    let area = request.area;
    let mut shape_of = shape(request, area);
    let (body, note) = if !shape_of.holds && area.height >= 2 && area.width > 0 {
        let body = Rect {
            height: area.height - 1,
            ..area
        };
        shape_of = shape(request, body);
        (
            body,
            Some(Rect {
                y: area.y + area.height - 1,
                height: 1,
                ..area
            }),
        )
    } else {
        (area, None)
    };
    let room = usize::from(shape_of.columns) * usize::from(shape_of.rows);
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
            let columns = shape_of
                .columns
                .min(u16::try_from(shown).unwrap_or(u16::MAX));
            let rows = shown.div_ceil(usize::from(columns));
            (columns, u16::try_from(rows).unwrap_or(shape_of.rows))
        }
        Order::Columns => {
            let every_row = shape_of.rows.min(u16::try_from(shown).unwrap_or(u16::MAX));
            let rows = if request.choice == Choice::Fewest && shown == request.count {
                balanced_rows(request, shape_of, every_row)
            } else {
                every_row
            };
            let columns = shown.div_ceil(usize::from(rows));
            (u16::try_from(columns).unwrap_or(shape_of.columns), rows)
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
            let y = row as u32 * (u32::from(height) + u32::from(request.row_gap));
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
            row_gap: 0,
            order,
            choice: Choice::Widest,
            columns: Limit::default(),
            rows: Limit::default(),
            at_least_one: false,
        }
    }

    /// Returns a request that takes the fewest columns, as the grid panel does.
    fn fewest(area: Rect, count: usize, order: Order) -> Request {
        Request {
            choice: Choice::Fewest,
            ..request(area, count, order)
        }
    }

    /// Returns a limit that states a smallest and a largest count.
    fn limit(min: Option<u16>, max: Option<u16>) -> Limit {
        Limit { min, max }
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
        ask.columns = Limit::exact(3);
        let plan = plan(&ask);
        assert_eq!((plan.columns, plan.rows), (3, 3));
        assert_eq!(plan.cells[3].x, plan.cells[0].x);
    }

    #[test]
    fn a_stated_count_of_columns_gives_way_when_it_does_not_fit() {
        let mut ask = request(Rect::new(0, 0, 20, 4), 8, Order::Rows);
        ask.columns = Limit::exact(9);
        let plan = plan(&ask);
        assert_eq!(plan.columns, 2);
    }

    #[test]
    fn a_stated_count_of_columns_limits_column_order() {
        let mut ask = request(Rect::new(0, 0, 100, 3), 8, Order::Columns);
        ask.columns = Limit::exact(2);
        let plan = plan(&ask);
        // The note takes one row. Two columns of two rows hold four cells.
        assert_eq!((plan.columns, plan.rows), (2, 2));
        assert_eq!((plan.cells.len(), plan.dropped), (4, 4));
    }

    #[test]
    fn a_stated_count_of_zero_columns_stands_for_one_column() {
        let mut ask = request(Rect::new(0, 0, 100, 4), 2, Order::Rows);
        ask.columns = Limit::exact(0);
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

    // The tests below hold the rules of the choice. A cell has 8 columns and a
    // gap of 2, so 4 columns of cells need 38 columns of the area.

    /// Returns the columns and the rows of a plan.
    fn shape_of(plan: &Plan) -> (u16, u16) {
        (plan.columns, plan.rows)
    }

    #[test]
    fn eight_cells_in_four_rows_take_two_columns_in_both_orders() {
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&fewest(Rect::new(0, 0, 100, 4), 8, order));
            assert_eq!(shape_of(&plan), (2, 4), "{order:?}");
            assert_eq!((plan.cells.len(), plan.dropped), (8, 0), "{order:?}");
        }
    }

    #[test]
    fn eight_cells_in_two_rows_take_four_columns_in_both_orders() {
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&fewest(Rect::new(0, 0, 100, 2), 8, order));
            assert_eq!(shape_of(&plan), (4, 2), "{order:?}");
            assert_eq!((plan.cells.len(), plan.dropped), (8, 0), "{order:?}");
        }
    }

    #[test]
    fn the_order_decides_only_the_place_of_the_cell() {
        let places = |order| {
            plan(&fewest(Rect::new(0, 0, 100, 4), 8, order))
                .cells
                .iter()
                .map(|c| (c.x > 0, c.y))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            places(Order::Rows),
            vec![
                (false, 0),
                (true, 0),
                (false, 1),
                (true, 1),
                (false, 2),
                (true, 2),
                (false, 3),
                (true, 3)
            ]
        );
        assert_eq!(
            places(Order::Columns),
            vec![
                (false, 0),
                (false, 1),
                (false, 2),
                (false, 3),
                (true, 0),
                (true, 1),
                (true, 2),
                (true, 3)
            ]
        );
    }

    #[test]
    fn the_choice_fewest_takes_one_column_when_the_rows_hold_every_cell() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 4), 3, Order::Rows));
        assert_eq!(shape_of(&plan), (1, 3));
        assert!(plan.cells.iter().all(|c| c.width == 100));
    }

    #[test]
    fn the_choice_fewest_adds_a_column_only_when_the_rows_cannot_hold_every_cell() {
        // Two rows hold 2, 4, and 6 cells in 1, 2, and 3 columns.
        for (count, columns) in [(2, 1), (3, 2), (4, 2), (5, 3), (6, 3), (7, 4)] {
            let plan = plan(&fewest(Rect::new(0, 0, 100, 2), count, Order::Rows));
            assert_eq!(plan.columns, columns, "{count} cells");
        }
    }

    #[test]
    fn the_choice_fewest_makes_each_cell_as_wide_as_possible() {
        let plan = plan(&fewest(Rect::new(0, 0, 38, 4), 8, Order::Rows));
        // Two columns and one gap of 2 columns leave 36 columns for the cells.
        assert_eq!(plan.columns, 2);
        assert!(plan.cells.iter().all(|c| c.width == 18));
    }

    #[test]
    fn a_count_of_columns_needs_a_cell_that_is_not_narrower_than_the_smallest_cell() {
        // Two columns of 8 columns and a gap need 18 columns. Four rows would
        // hold 8 cells in 2 columns, but 17 columns hold one column only.
        let plan = plan(&fewest(Rect::new(0, 0, 17, 4), 8, Order::Rows));
        assert_eq!(plan.columns, 1);
        assert_eq!(plan.cells.len(), 3, "The note takes the fourth row.");
        assert_eq!(plan.dropped, 5);
    }

    #[test]
    fn when_no_count_holds_every_cell_the_grid_takes_the_count_that_shows_the_most() {
        // Two columns fit. The note takes one of four rows, so 6 cells show.
        for order in [Order::Rows, Order::Columns] {
            let plan = plan(&fewest(Rect::new(0, 0, 20, 4), 20, order));
            assert_eq!(shape_of(&plan), (2, 3), "{order:?}");
            assert_eq!((plan.cells.len(), plan.dropped), (6, 14), "{order:?}");
            assert_eq!(plan.note, Some(Rect::new(0, 3, 20, 1)));
        }
    }

    #[test]
    fn a_largest_count_of_columns_that_cannot_hold_every_cell_forces_the_note() {
        let mut ask = fewest(Rect::new(0, 0, 100, 4), 10, Order::Rows);
        ask.columns = limit(None, Some(2));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (2, 3));
        assert_eq!((plan.cells.len(), plan.dropped), (6, 4));
        assert!(plan.note.is_some());
    }

    #[test]
    fn a_largest_count_of_columns_that_holds_every_cell_forces_no_note() {
        let mut ask = fewest(Rect::new(0, 0, 100, 4), 8, Order::Rows);
        ask.columns = limit(None, Some(2));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (2, 4));
        assert_eq!((plan.dropped, plan.note), (0, None));
    }

    #[test]
    fn a_smallest_count_of_columns_raises_the_count_when_it_fits() {
        let mut ask = fewest(Rect::new(0, 0, 100, 8), 4, Order::Rows);
        ask.columns = limit(Some(3), None);
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (3, 2));
        assert!(
            plan.cells[2].x > plan.cells[1].x,
            "The third cell stands in a new column."
        );
        assert_eq!(
            plan.cells[3].x, plan.cells[0].x,
            "The fourth cell starts a row."
        );
    }

    #[test]
    fn a_smallest_count_of_columns_that_does_not_fit_has_no_effect() {
        let mut ask = fewest(Rect::new(0, 0, 20, 8), 4, Order::Rows);
        ask.columns = limit(Some(5), None);
        // Two columns fit in 20 columns.
        assert_eq!(plan(&ask).columns, 2);
    }

    #[test]
    fn a_largest_count_of_rows_gives_more_columns() {
        let mut ask = fewest(Rect::new(0, 0, 100, 8), 8, Order::Rows);
        ask.rows = limit(None, Some(2));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (4, 2));
        assert_eq!(plan.dropped, 0);
    }

    #[test]
    fn a_largest_count_of_rows_forces_the_note_in_the_last_row_of_the_area() {
        let mut ask = fewest(Rect::new(0, 0, 20, 8), 10, Order::Rows);
        ask.rows = limit(None, Some(2));
        let plan = plan(&ask);
        // Two columns fit, and two rows are the most. Four cells show.
        assert_eq!(shape_of(&plan), (2, 2));
        assert_eq!((plan.cells.len(), plan.dropped), (4, 6));
        assert_eq!(plan.note, Some(Rect::new(0, 7, 20, 1)));
    }

    #[test]
    fn a_smallest_count_of_rows_does_not_raise_the_count_of_columns() {
        // Four rows hold 8 cells in 2 columns. A floor of 3 rows keeps them.
        for floor in [1, 3, 4] {
            let mut ask = fewest(Rect::new(0, 0, 100, 4), 8, Order::Rows);
            ask.rows = limit(Some(floor), None);
            assert_eq!(plan(&ask).columns, 2, "floor {floor}");
        }
    }

    #[test]
    fn a_limit_of_zero_stands_for_one() {
        let mut ask = fewest(Rect::new(0, 0, 100, 4), 8, Order::Rows);
        ask.columns = limit(Some(0), Some(0));
        ask.rows = limit(Some(0), Some(0));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (1, 1));
        assert_eq!(plan.cells.len(), 1);
    }

    #[test]
    fn the_choice_widest_ignores_the_rows_and_takes_every_column_that_fits() {
        let plan = plan(&request(Rect::new(0, 0, 100, 4), 3, Order::Rows));
        assert_eq!(plan.columns, 3);
    }

    #[test]
    fn the_choice_widest_obeys_the_largest_count_of_columns() {
        let mut ask = request(Rect::new(0, 0, 100, 4), 8, Order::Rows);
        ask.columns = limit(None, Some(2));
        assert_eq!(plan(&ask).columns, 2);
    }

    // The tests below hold ADR 0132. A grid in column order balances its
    // columns when every cell fits. A cell has 8 columns and a gap of 2.

    /// Returns the count of cells in each column of a plan, from the left.
    fn column_counts(plan: &Plan) -> Vec<usize> {
        let mut xs: Vec<u16> = plan.cells.iter().map(|c| c.x).collect();
        xs.dedup();
        xs.iter()
            .map(|x| plan.cells.iter().filter(|c| c.x == *x).count())
            .collect()
    }

    #[test]
    fn ten_cells_in_column_order_take_two_columns_of_five_cells() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 6), 10, Order::Columns));
        assert_eq!(shape_of(&plan), (2, 5));
        assert_eq!(column_counts(&plan), [5, 5]);
        assert_eq!((plan.cells.len(), plan.dropped, plan.note), (10, 0, None));
    }

    #[test]
    fn sixteen_cells_in_column_order_take_three_columns_of_six_six_and_four_cells() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 7), 16, Order::Columns));
        assert_eq!(shape_of(&plan), (3, 6));
        assert_eq!(column_counts(&plan), [6, 6, 4]);
        assert_eq!(plan.dropped, 0);
    }

    #[test]
    fn seven_cells_in_column_order_take_two_columns_of_four_and_three_cells() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 6), 7, Order::Columns));
        assert_eq!(shape_of(&plan), (2, 4));
        assert_eq!(column_counts(&plan), [4, 3]);
    }

    #[test]
    fn one_cell_in_column_order_takes_one_column_and_one_row() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 6), 1, Order::Columns));
        assert_eq!(shape_of(&plan), (1, 1));
        assert_eq!(column_counts(&plan), [1]);
    }

    #[test]
    fn a_column_that_holds_fewer_cells_is_the_last_column() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 6), 7, Order::Columns));
        for (index, cell) in plan.cells.iter().enumerate() {
            assert_eq!(usize::from(cell.y), index % 4, "Cell {index} row.");
        }
        assert_eq!(plan.cells[4].x, plan.cells[6].x);
        assert!(plan.cells[3].x < plan.cells[4].x);
    }

    #[test]
    fn cells_that_do_not_fit_still_use_every_row_in_column_order() {
        // Two columns fit, and the note takes one of four rows. The columns hold 3 cells.
        let mut ask = fewest(Rect::new(0, 0, 100, 4), 10, Order::Columns);
        ask.columns = limit(None, Some(2));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (2, 3));
        assert_eq!(column_counts(&plan), [3, 3]);
        assert_eq!((plan.cells.len(), plan.dropped), (6, 4));
        assert!(plan.note.is_some());
    }

    #[test]
    fn a_largest_count_of_rows_holds_in_column_order() {
        // Four rows are the most, so 10 cells need 3 columns, and they fill 4, 4, and 2.
        let mut ask = fewest(Rect::new(0, 0, 100, 8), 10, Order::Columns);
        ask.rows = limit(None, Some(4));
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (3, 4));
        assert_eq!(column_counts(&plan), [4, 4, 2]);
    }

    #[test]
    fn a_smallest_count_of_rows_holds_in_column_order() {
        // Two columns hold 10 cells in 5 rows. The floor of 6 rows keeps 6 and 4.
        let mut ask = fewest(Rect::new(0, 0, 100, 8), 10, Order::Columns);
        ask.rows = limit(Some(6), None);
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (2, 6));
        assert_eq!(column_counts(&plan), [6, 4]);
    }

    #[test]
    fn a_smallest_count_of_rows_above_the_area_does_not_raise_the_rows_above_the_area() {
        // Four rows fit. The floor of 6 rows cannot raise the count above 4.
        let mut ask = fewest(Rect::new(0, 0, 100, 4), 10, Order::Columns);
        ask.rows = limit(Some(6), None);
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (3, 4));
        assert_eq!(column_counts(&plan), [4, 4, 2]);
        assert!(plan.cells.iter().all(|c| c.bottom() <= 4));
    }

    #[test]
    fn a_smallest_count_of_columns_holds_in_column_order() {
        let mut ask = fewest(Rect::new(0, 0, 100, 8), 10, Order::Columns);
        ask.columns = limit(Some(3), None);
        let plan = plan(&ask);
        assert_eq!(shape_of(&plan), (3, 4));
        assert_eq!(column_counts(&plan), [4, 4, 2]);
    }

    #[test]
    fn the_choice_widest_in_column_order_still_uses_every_row() {
        // The stat panel uses the choice widest, and its tiles do not change.
        let plan = plan(&request(Rect::new(0, 0, 100, 6), 10, Order::Columns));
        assert_eq!(shape_of(&plan), (2, 6));
        assert_eq!(column_counts(&plan), [6, 4]);
    }

    #[test]
    fn row_order_does_not_change_with_the_choice_fewest() {
        let plan = plan(&fewest(Rect::new(0, 0, 100, 6), 10, Order::Rows));
        assert_eq!(shape_of(&plan), (2, 5));
        let places: Vec<(bool, u16)> = plan.cells.iter().map(|c| (c.x > 0, c.y)).collect();
        assert_eq!(places[0], (false, 0));
        assert_eq!(places[1], (true, 0));
        assert_eq!(places[9], (true, 4));
    }

    #[test]
    fn balanced_columns_hold_every_cell_inside_the_area_for_each_size() {
        for count in 0..40 {
            for width in 0..60 {
                for height in 0..9 {
                    let area = Rect::new(1, 2, width, height);
                    let plan = plan(&fewest(area, count, Order::Columns));
                    assert_eq!(plan.cells.len() + plan.dropped, count);
                    for cell in &plan.cells {
                        assert!(
                            area.contains(cell.as_position())
                                && cell.right() <= area.right()
                                && cell.bottom() <= area.bottom(),
                            "{count} cells in {width} by {height}: {cell:?}"
                        );
                    }
                    if plan.dropped == 0 && plan.cells.len() > 1 {
                        let counts = column_counts(&plan);
                        // Only the last column holds fewer cells.
                        let first = counts[0];
                        assert!(counts.iter().all(|c| *c <= first), "{counts:?}");
                        assert!(counts[..counts.len() - 1].iter().all(|c| *c == first));
                    }
                }
            }
        }
    }

    #[test]
    fn a_count_of_zero_in_a_narrow_area_holds_no_note() {
        let plan = plan(&fewest(Rect::new(0, 0, 3, 4), 0, Order::Rows));
        assert_eq!(plan.note, None);
    }

    #[test]
    fn the_cells_and_the_dropped_cells_add_up_with_every_limit() {
        for order in [Order::Rows, Order::Columns] {
            for count in 0..30 {
                for (cmax, rmax) in [
                    (None, None),
                    (Some(2), None),
                    (None, Some(2)),
                    (Some(3), Some(3)),
                ] {
                    let mut ask = fewest(Rect::new(0, 0, 40, 5), count, order);
                    ask.columns = limit(None, cmax);
                    ask.rows = limit(None, rmax);
                    let plan = plan(&ask);
                    assert_eq!(plan.cells.len() + plan.dropped, count);
                    if let Some(cmax) = cmax {
                        assert!(plan.columns <= cmax);
                    }
                    if let Some(rmax) = rmax {
                        assert!(plan.rows <= rmax);
                    }
                }
            }
        }
    }

    #[test]
    fn a_row_gap_stands_between_two_rows_of_cells() {
        let request = Request {
            row_gap: 1,
            ..request(Rect::new(0, 0, 18, 5), 4, Order::Rows)
        };
        let plan = plan(&request);
        let places: Vec<(u16, u16)> = plan.cells.iter().map(|c| (c.x, c.y)).collect();
        assert_eq!(places, vec![(0, 0), (10, 0), (0, 2), (10, 2)]);
        assert_eq!(plan.dropped, 0);
    }

    #[test]
    fn the_rows_that_fit_count_the_row_gap() {
        let rows_of = |height: u16, row_gap: u16| {
            let request = Request {
                row_gap,
                columns: limit(None, Some(1)),
                ..request(Rect::new(0, 0, 8, height), 2, Order::Rows)
            };
            plan(&request)
        };
        // Two rows of cells and one row gap need 3 rows.
        assert_eq!(rows_of(4, 1).rows, 2);
        assert_eq!(rows_of(3, 1).rows, 2);
        assert_eq!(rows_of(3, 1).dropped, 0);
        // One row of the 2 rows holds the note, so one row of cells remains.
        let short = rows_of(2, 1);
        assert_eq!((short.rows, short.dropped), (1, 1));
        // With no row gap, 2 rows hold 2 rows of cells.
        assert_eq!(rows_of(2, 0).rows, 2);
    }

    #[test]
    fn a_gap_of_3_columns_stands_between_two_cells() {
        let request = Request {
            gap: 3,
            ..request(Rect::new(0, 0, 19, 1), 2, Order::Rows)
        };
        let plan = plan(&request);
        assert_eq!(plan.cells.len(), 2);
        assert_eq!(plan.cells[1].x - plan.cells[0].right(), 3);
    }
}
