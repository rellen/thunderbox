//! The value of each cell of a chart of one row.
//!
//! A chart of one row colours each of its characters by the value of that
//! character (ADR 0117 in `docs/contributor/adr`). Two charts need that value:
//! the small chart of a grid panel, and the plot of a timeseries panel. This
//! module holds the rule once, and it draws nothing.

/// Returns the value of each cell of a row.
///
/// A cell of the row holds `sub` columns of dots. A braille cell holds 2
/// columns, and a block cell holds 1. The argument `points` lists each point
/// that the chart draws, as the column of dots of the point and the value of the
/// point. The first column of dots is column 0, at the left edge of the row.
///
/// The value of a cell is the largest value of the points in that cell. A cell
/// with no point has the value `None`. The function ignores a value that is not
/// finite, and it ignores a point that lies outside the row. The returned list
/// holds `width` items, one for each cell.
pub(crate) fn values_of_cells(
    width: usize,
    sub: usize,
    points: impl IntoIterator<Item = (usize, f64)>,
) -> Vec<Option<f64>> {
    let sub = sub.max(1);
    let mut cells: Vec<Option<f64>> = vec![None; width];
    for (column, value) in points {
        if !value.is_finite() {
            continue;
        }
        if let Some(cell) = cells.get_mut(column / sub) {
            *cell = Some(cell.map_or(value, |held| held.max(value)));
        }
    }
    cells
}

/// Gives each cell with no value the value of the nearest cell on its left.
///
/// A cell at the left end that has no value takes the value of the nearest cell
/// on its right. The function leaves every cell as it is when no cell holds a
/// value.
pub(crate) fn carry_values(cells: &mut [Option<f64>]) {
    let mut last = None;
    for cell in cells.iter_mut() {
        match cell {
            Some(value) => last = Some(*value),
            None => *cell = last,
        }
    }
    let mut next = None;
    for cell in cells.iter_mut().rev() {
        match cell {
            Some(value) => next = Some(*value),
            None => *cell = next,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_points_in_one_cell_give_the_larger_value() {
        let cells = values_of_cells(3, 2, [(0, 5.0), (1, 9.0), (2, 1.0), (3, 0.5)]);
        assert_eq!(cells, vec![Some(9.0), Some(1.0), None]);
        let reversed = values_of_cells(1, 2, [(1, 9.0), (0, 5.0)]);
        assert_eq!(
            reversed,
            vec![Some(9.0)],
            "The order of the points is free."
        );
    }

    #[test]
    fn a_cell_with_no_point_has_no_value() {
        let cells = values_of_cells(4, 2, [(0, 5.0), (6, 7.0)]);
        assert_eq!(cells, vec![Some(5.0), None, None, Some(7.0)]);
    }

    #[test]
    fn the_last_cell_with_one_point_takes_the_value_of_that_point() {
        let cells = values_of_cells(2, 2, [(0, 1.0), (1, 2.0), (3, 4.0)]);
        assert_eq!(cells, vec![Some(2.0), Some(4.0)]);
    }

    #[test]
    fn a_block_cell_holds_one_point() {
        let cells = values_of_cells(3, 1, [(0, 1.0), (1, 2.0), (2, 3.0)]);
        assert_eq!(cells, vec![Some(1.0), Some(2.0), Some(3.0)]);
    }

    #[test]
    fn a_point_outside_the_row_and_a_value_that_is_not_finite_change_no_cell() {
        let cells = values_of_cells(2, 2, [(4, 9.0), (0, f64::NAN), (1, f64::INFINITY)]);
        assert_eq!(cells, vec![None, None]);
    }

    #[test]
    fn a_negative_value_is_a_value() {
        assert_eq!(
            values_of_cells(1, 2, [(0, -3.0), (1, -5.0)]),
            vec![Some(-3.0)]
        );
    }

    #[test]
    fn the_carry_gives_a_cell_with_no_value_the_value_on_its_left() {
        let mut cells = vec![None, Some(1.0), None, None, Some(2.0), None];
        carry_values(&mut cells);
        assert_eq!(
            cells,
            vec![
                Some(1.0),
                Some(1.0),
                Some(1.0),
                Some(1.0),
                Some(2.0),
                Some(2.0)
            ]
        );
        let mut none: Vec<Option<f64>> = vec![None, None];
        carry_values(&mut none);
        assert_eq!(none, vec![None, None]);
    }
}
