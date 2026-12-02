//! The arithmetic of a stacked chart.
//!
//! A stacked chart draws each series on top of the sum of the series before
//! it. The band of a series is the part of the plot between the upper edge of
//! the series below it and its own upper edge. The first series lies at the
//! bottom, and the upper edge of the last band is the sum of all series.
//!
//! This module adds the series, and it chooses the series that owns each dot
//! of a cell. It draws nothing. The time series panel draws with it. ADR 0140
//! in `docs/contributor/adr` records the rules.

use std::ops::Range;
use std::sync::OnceLock;

use ratatui_core::symbols::{block, half_block, pixel::OCTANTS};

use crate::Marker;

/// The points of one series, and its runs.
///
/// A run is a stretch of points with no hole between them. Each run is a
/// range of `points`. The points of a run come in the order of their time.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Runs {
    /// The time and the value of each point.
    pub(crate) points: Vec<(f64, f64)>,
    /// The runs, as ranges of `points`.
    pub(crate) runs: Vec<Range<usize>>,
}

/// Returns the upper edge of each band of a stack.
///
/// Item `k` of the result holds the sum of the series `0` to `k`. The function
/// applies these rules:
///
/// 1. The sum has a point at each moment where one series holds a point.
/// 2. A series with no point at such a moment adds the value of its own line
///    there. That line joins the two points of one run on each side of the
///    moment. A chart draws the same straight line.
/// 3. A moment outside every run of a series is a hole of that series. The
///    sum of that series and of each later series then has a hole there. The
///    sums of the earlier series keep their values.
/// 4. A value below 0 adds nothing. It counts as 0.
/// 5. An edge joins two moments that follow each other only when each series
///    up to its own holds both moments in one run. A hole of a series that
///    falls between two moments therefore cuts each later edge too.
///
/// A series that holds two points at one moment adds the larger value.
pub(crate) fn stack(series: &[Runs]) -> Vec<Runs> {
    let mut moments: Vec<f64> = series
        .iter()
        .flat_map(|s| s.points.iter().map(|point| point.0))
        .collect();
    moments.sort_by(f64::total_cmp);
    moments.dedup();
    let mut sums: Vec<Option<f64>> = vec![Some(0.0); moments.len()];
    // Item `i` states whether each series so far joins moment `i - 1` to
    // moment `i` inside one of its runs.
    let mut joined = vec![true; moments.len()];
    let mut edges = Vec::with_capacity(series.len());
    for one in series {
        let values = values_at(one, &moments);
        for i in 0..moments.len() {
            sums[i] = match (sums[i], values[i]) {
                (Some(sum), Some((value, _))) => Some(sum + value),
                _ => None,
            };
            if i > 0 {
                let same_run = matches!(
                    (values[i - 1], values[i]),
                    (Some((_, before)), Some((_, now))) if before == now
                );
                joined[i] = joined[i] && same_run;
            }
        }
        edges.push(edge_of(&moments, &sums, &joined));
    }
    edges
}

/// Returns the value of a series at each moment, and the run that gives it.
///
/// The value is `None` at a moment outside every run of the series.
fn values_at(series: &Runs, moments: &[f64]) -> Vec<Option<(f64, usize)>> {
    let mut values = vec![None; moments.len()];
    for (index, run) in series.runs.iter().enumerate() {
        let Some(points) = series.points.get(run.clone()) else {
            continue;
        };
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        let from = moments.partition_point(|moment| *moment < first.0);
        let to = moments.partition_point(|moment| *moment <= last.0);
        for (value, moment) in values[from..to.max(from)]
            .iter_mut()
            .zip(&moments[from..to.max(from)])
        {
            *value = value_of(points, *moment).map(|v| (v, index));
        }
    }
    values
}

/// Returns the value of one run at a moment between its first point and its
/// last point. A value below 0 counts as 0.
fn value_of(points: &[(f64, f64)], at: f64) -> Option<f64> {
    let size = |point: &(f64, f64)| point.1.max(0.0);
    let after = points.partition_point(|point| point.0 < at);
    let here = points[after..]
        .iter()
        .take_while(|point| point.0 == at)
        .map(size)
        .reduce(f64::max);
    if here.is_some() {
        return here;
    }
    let before = points.get(after.checked_sub(1)?)?;
    let next = points.get(after)?;
    if next.0 > before.0 {
        let share = (at - before.0) / (next.0 - before.0);
        Some(size(before) + (size(next) - size(before)) * share)
    } else {
        Some(size(before).max(size(next)))
    }
}

/// Returns the points and the runs of one edge.
///
/// A moment with no sum ends a run. A moment that the edge does not join to
/// the moment before it starts a new run.
fn edge_of(moments: &[f64], sums: &[Option<f64>], joined: &[bool]) -> Runs {
    let mut points = Vec::new();
    let mut runs = Vec::new();
    let mut start = 0;
    for (i, sum) in sums.iter().enumerate() {
        let Some(sum) = sum else {
            if points.len() > start {
                runs.push(start..points.len());
            }
            start = points.len();
            continue;
        };
        if points.len() > start && !joined[i] {
            runs.push(start..points.len());
            start = points.len();
        }
        points.push((moments[i], *sum));
    }
    if points.len() > start {
        runs.push(start..points.len());
    }
    Runs { points, runs }
}

/// The mask of the upper half of a cell of the marker [`Marker::HalfBlock`].
pub(crate) const UPPER_HALF: u8 = 0b01;

/// The mask of the lower half of a cell of the marker [`Marker::HalfBlock`].
pub(crate) const LOWER_HALF: u8 = 0b10;

/// Returns the dots that the symbol of a cell holds, as a mask of bits.
///
/// Each bit is one dot of the cell, so the union of two masks is the union of
/// the dots. The bits of one marker follow one order, and the masks of two
/// markers do not compare.
///
/// - The marker [`Marker::Braille`] uses the bits of the Unicode character:
///   the character `U+2800` plus the mask.
/// - The marker [`Marker::Octant`] uses the place of the character in the
///   table of ratatui, which is the pattern of its dots.
/// - The marker [`Marker::HalfBlock`] uses [`UPPER_HALF`] and [`LOWER_HALF`].
/// - The marker [`Marker::Block`] uses one bit.
///
/// A symbol that the marker does not draw holds no dot. The two line markers
/// hold no dot, because they draw no dot.
pub(crate) fn dots_of(symbol: &str, marker: Marker) -> u8 {
    let mut chars = symbol.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return 0;
    };
    match marker {
        Marker::Braille => {
            let code = u32::from(c);
            if (0x2800..=0x28FF).contains(&code) {
                (code - 0x2800) as u8
            } else {
                0
            }
        }
        Marker::Octant => octant_dots(c),
        Marker::HalfBlock => match c {
            half_block::UPPER => UPPER_HALF,
            half_block::LOWER => LOWER_HALF,
            half_block::FULL => UPPER_HALF | LOWER_HALF,
            _ => 0,
        },
        Marker::Block => u8::from(symbol == block::FULL),
        Marker::Line | Marker::HeavyLine => 0,
    }
}

/// Returns the symbol of a cell that holds the dots of a mask.
///
/// The function returns `None` for a mask of no dot, and for a marker that
/// draws no dot.
///
/// The function is the inverse of [`dots_of`]: the symbol that it returns
/// gives the mask again.
pub(crate) fn symbol_of(dots: u8, marker: Marker) -> Option<char> {
    if dots == 0 {
        return None;
    }
    match marker {
        Marker::Braille => char::from_u32(0x2800 + u32::from(dots)),
        Marker::Octant => OCTANTS.get(usize::from(dots)).copied(),
        Marker::HalfBlock => Some(match dots & (UPPER_HALF | LOWER_HALF) {
            UPPER_HALF => half_block::UPPER,
            LOWER_HALF => half_block::LOWER,
            _ => half_block::FULL,
        }),
        Marker::Block => block::FULL.chars().next(),
        Marker::Line | Marker::HeavyLine => None,
    }
}

/// Returns the pattern of the dots of an octant character.
///
/// The table of ratatui holds each character at the place of its pattern. The
/// function searches a copy of that table that it sorts one time.
fn octant_dots(c: char) -> u8 {
    static SORTED: OnceLock<Vec<(char, u8)>> = OnceLock::new();
    let sorted = SORTED.get_or_init(|| {
        let mut table: Vec<(char, u8)> = OCTANTS
            .iter()
            .enumerate()
            .map(|(pattern, symbol)| (*symbol, pattern as u8))
            .collect();
        table.sort_unstable();
        table
    });
    sorted
        .binary_search_by(|(symbol, _)| symbol.cmp(&c))
        .map_or(0, |at| sorted[at].1)
}

/// Returns the series that owns each dot of a cell.
///
/// The list `dots` holds one mask for each series, in the order of the series.
/// The mask of series `k` holds the dots of the cell that the area of series
/// `k` holds. The area of a series goes from the base of the stack up to the
/// upper edge of its band. The areas therefore lie one inside the other. A dot
/// therefore belongs to the band of the first series whose area holds it.
///
/// Item `b` of the result names the owner of bit `b`, or `None` for a bit that
/// no area holds.
pub(crate) fn dot_owners(dots: &[u8]) -> [Option<usize>; 8] {
    let mut owners = [None; 8];
    for (bit, owner) in owners.iter_mut().enumerate() {
        *owner = dots.iter().position(|mask| mask & (1 << bit) != 0);
    }
    owners
}

/// Returns the series whose colour a cell takes, or `None` for a cell that
/// holds no dot.
///
/// The cell takes the colour of the series that owns the most of its dots
/// ([`dot_owners`]). A tie goes to the later series, as ADR 0096 in
/// `docs/contributor/adr` gives a tie to the later series.
pub(crate) fn colour_owner(dots: &[u8]) -> Option<usize> {
    let mut counts = vec![0_u32; dots.len()];
    for owner in dot_owners(dots).into_iter().flatten() {
        counts[owner] += 1;
    }
    counts
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .max_by_key(|(k, count)| (**count, *k))
        .map(|(k, _)| k)
}

/// Returns the series whose colour each cell of one column of cells takes.
///
/// The list `cells` holds the cells of one column of the plot, from the top
/// row down. Item `y` holds one mask for each series, as [`colour_owner`]
/// takes them. The argument `row` holds the count of the dots in one row of a
/// cell: 2 for the markers [`Marker::Braille`] and [`Marker::Octant`]. A cell
/// of these markers holds one colour, so it can show one band alone.
///
/// The function applies these rules. ADR 0140 in `docs/contributor/adr`
/// records them.
///
/// 1. Each cell takes the colour of [`colour_owner`]: the series that owns
///    the most of its dots, and on a tie the later series.
/// 2. A series that owns `row` dots or more in the column needs a cell of its
///    own colour there. A series that owns fewer dots, which is a band
///    thinner than one row of dots, needs no cell.
/// 3. A series that needs a cell and has none takes a cell where it owns
///    dots. It takes that cell from a series that keeps another cell of its
///    own colour in the column. The function can also move the one cell of
///    another series to a further cell where that series owns dots. It moves
///    the cells as far as it must. It tries the cells where the series owns
///    the most dots first.
/// 4. A series that finds no such cell shows no colour in the column. The
///    bands of two series or more then lie inside the same cells. Each of
///    those cells already holds the one cell of another series.
///    The series that rule 1 chose keeps such a cell.
///
/// Item `y` of the result names the series of cell `y`, or `None` for a cell
/// that holds no dot.
pub(crate) fn column_owners(cells: &[Vec<u8>], row: u32) -> Vec<Option<usize>> {
    let count = cells.iter().map(Vec::len).max().unwrap_or(0);
    let first: Vec<Option<usize>> = cells.iter().map(|masks| colour_owner(masks)).collect();
    // Item `y` holds the count of the dots of cell `y` that each series owns.
    let own: Vec<Vec<u32>> = cells
        .iter()
        .map(|masks| {
            let mut counts = vec![0_u32; count];
            for owner in dot_owners(masks).into_iter().flatten() {
                counts[owner] += 1;
            }
            counts
        })
        .collect();
    // Each series that rule 1 gives a cell holds one of those cells as its
    // own: the cell where it owns the most dots. Every other cell is free.
    let mut cells_of = Cells {
        own: &own,
        holder: vec![None; cells.len()],
    };
    let mut best: Vec<Option<usize>> = vec![None; count];
    for (y, owner) in first.iter().enumerate() {
        let Some(k) = *owner else {
            continue;
        };
        if best[k].is_none_or(|held| own[y][k] > own[held][k]) {
            best[k] = Some(y);
        }
    }
    for (k, cell) in best.into_iter().enumerate() {
        if let Some(y) = cell {
            cells_of.holder[y] = Some(k);
        }
    }
    for k in 0..count {
        let dots: u32 = own.iter().map(|counts| counts[k]).sum();
        let holds = cells_of.holder.contains(&Some(k));
        if dots >= row.max(1) && !holds {
            let mut seen = vec![false; cells.len()];
            cells_of.take(k, &mut seen);
        }
    }
    cells_of
        .holder
        .iter()
        .zip(first)
        .map(|(held, first)| held.or(first))
        .collect()
}

/// The cells of one column, and the one cell that each series holds.
struct Cells<'a> {
    /// Item `y` holds the count of the dots of cell `y` that each series owns.
    own: &'a [Vec<u32>],
    /// Item `y` names the series that holds cell `y` as its one cell, or
    /// `None` for a free cell.
    holder: Vec<Option<usize>>,
}

impl Cells<'_> {
    /// Gives series `k` a cell where it owns dots, and returns `true` when it
    /// finds one.
    ///
    /// A free cell goes to `k` at once. A cell that another series holds goes
    /// to `k` when that series can take a further cell in the same way. The
    /// list `seen` holds the cells that the search already tried, so each cell
    /// takes one try and the search ends.
    fn take(&mut self, k: usize, seen: &mut [bool]) -> bool {
        let mut places: Vec<usize> = (0..self.own.len())
            .filter(|&y| self.own[y][k] > 0)
            .collect();
        places.sort_by_key(|&y| (std::cmp::Reverse(self.own[y][k]), y));
        for y in places {
            if seen[y] {
                continue;
            }
            seen[y] = true;
            let free = match self.holder[y] {
                None => true,
                Some(other) => self.take(other, seen),
            };
            if free {
                self.holder[y] = Some(k);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a series of one run.
    fn run(points: &[(f64, f64)]) -> Runs {
        runs(&[points])
    }

    /// Returns a series whose runs hold the stated points.
    fn runs(parts: &[&[(f64, f64)]]) -> Runs {
        let mut series = Runs::default();
        for part in parts {
            let start = series.points.len();
            series.points.extend_from_slice(part);
            series.runs.push(start..series.points.len());
        }
        series
    }

    #[test]
    fn each_edge_adds_its_series_to_the_edge_below_it() {
        let lower = run(&[(0.0, 30.0), (1.0, 40.0), (2.0, 20.0)]);
        let upper = run(&[(0.0, 10.0), (1.0, 5.0), (2.0, 25.0)]);
        let edges = stack(&[lower.clone(), upper]);
        assert_eq!(edges[0], lower, "The first edge is the first series.");
        assert_eq!(
            edges[1],
            run(&[(0.0, 40.0), (1.0, 45.0), (2.0, 45.0)]),
            "The second edge is the sum of the two series."
        );
    }

    #[test]
    fn the_last_edge_of_three_series_is_the_sum_of_all_three() {
        let a = run(&[(0.0, 1.0), (1.0, 2.0)]);
        let b = run(&[(0.0, 10.0), (1.0, 20.0)]);
        let c = run(&[(0.0, 100.0), (1.0, 200.0)]);
        let edges = stack(&[a, b, c]);
        assert_eq!(edges.len(), 3);
        assert_eq!(edges[1], run(&[(0.0, 11.0), (1.0, 22.0)]));
        assert_eq!(edges[2], run(&[(0.0, 111.0), (1.0, 222.0)]));
    }

    #[test]
    fn a_hole_of_a_series_is_a_hole_of_its_edge_and_of_each_later_edge() {
        // The middle series holds a hole at the moment 2.
        let a = run(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (4.0, 1.0)]);
        let b = runs(&[&[(0.0, 2.0), (1.0, 2.0)], &[(3.0, 2.0), (4.0, 2.0)]]);
        let c = run(&[(0.0, 4.0), (1.0, 4.0), (2.0, 4.0), (3.0, 4.0), (4.0, 4.0)]);
        let edges = stack(&[a.clone(), b, c]);
        assert_eq!(edges[0], a, "The edge below the hole keeps each value.");
        let cut = runs(&[&[(0.0, 3.0), (1.0, 3.0)], &[(3.0, 3.0), (4.0, 3.0)]]);
        assert_eq!(
            edges[1], cut,
            "The edge of the series with the hole has the hole."
        );
        let above = runs(&[&[(0.0, 7.0), (1.0, 7.0)], &[(3.0, 7.0), (4.0, 7.0)]]);
        assert_eq!(edges[2], above, "Each later edge has the hole too.");
    }

    #[test]
    fn a_hole_between_two_shared_moments_cuts_each_later_edge() {
        // The first series holds two runs that meet no moment of a hole: its
        // hole lies between the moments 1 and 2, where no series holds a
        // point. The edge must not join the moments 1 and 2.
        let a = runs(&[&[(0.0, 1.0), (1.0, 1.0)], &[(2.0, 1.0), (3.0, 1.0)]]);
        let b = run(&[(0.0, 2.0), (1.0, 2.0), (2.0, 2.0), (3.0, 2.0)]);
        let edges = stack(&[a.clone(), b]);
        assert_eq!(edges[0], a);
        assert_eq!(
            edges[1],
            runs(&[&[(0.0, 3.0), (1.0, 3.0)], &[(2.0, 3.0), (3.0, 3.0)]]),
            "The second edge breaks where the first series breaks."
        );
    }

    #[test]
    fn a_series_adds_the_value_of_its_line_at_a_moment_of_another_series() {
        // The second series holds points at the half seconds alone.
        let a = run(&[(0.0, 10.0), (1000.0, 20.0), (2000.0, 30.0)]);
        let b = run(&[(500.0, 4.0), (1500.0, 8.0)]);
        let edges = stack(&[a, b]);
        // The moment 0 lies before the first point of the second series, and
        // the moment 2000 lies after its last point.
        assert_eq!(
            edges[1],
            run(&[(500.0, 19.0), (1000.0, 26.0), (1500.0, 33.0)]),
            "Each sum holds the line of the other series at that moment."
        );
        assert_eq!(
            edges[0],
            run(&[
                (0.0, 10.0),
                (500.0, 15.0),
                (1000.0, 20.0),
                (1500.0, 25.0),
                (2000.0, 30.0)
            ]),
            "The first edge also holds a point at each moment of the stack."
        );
    }

    #[test]
    fn a_moment_outside_every_run_of_a_series_is_a_hole_of_its_edge() {
        let a = run(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]);
        let b = run(&[(1.0, 5.0), (2.0, 5.0)]);
        let edges = stack(&[a, b]);
        assert_eq!(edges[1], run(&[(1.0, 6.0), (2.0, 6.0)]));
    }

    #[test]
    fn a_value_below_0_adds_nothing() {
        let a = run(&[(0.0, -20.0), (1.0, 10.0)]);
        let b = run(&[(0.0, 5.0), (1.0, -3.0)]);
        let edges = stack(&[a, b]);
        assert_eq!(edges[0], run(&[(0.0, 0.0), (1.0, 10.0)]));
        assert_eq!(edges[1], run(&[(0.0, 5.0), (1.0, 10.0)]));
    }

    #[test]
    fn a_series_with_two_points_at_one_moment_adds_the_larger_value() {
        let a = run(&[(0.0, 1.0), (1.0, 3.0), (1.0, 7.0), (2.0, 1.0)]);
        let b = run(&[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0)]);
        let edges = stack(&[a, b]);
        assert_eq!(edges[1], run(&[(0.0, 2.0), (1.0, 8.0), (2.0, 2.0)]));
    }

    #[test]
    fn a_stack_of_no_series_has_no_edge_and_a_series_of_no_point_has_an_empty_edge() {
        assert!(stack(&[]).is_empty());
        let edges = stack(&[Runs::default(), run(&[(0.0, 1.0)])]);
        assert_eq!(edges[0], Runs::default());
        assert_eq!(
            edges[1],
            Runs::default(),
            "A series of no point is a hole at each moment."
        );
    }

    #[test]
    fn the_dots_of_each_symbol_give_the_symbol_again() {
        for marker in [Marker::Braille, Marker::Octant] {
            for dots in 1..=255_u8 {
                let symbol = symbol_of(dots, marker).expect("Each mask has a symbol.");
                assert_eq!(
                    dots_of(&symbol.to_string(), marker),
                    dots,
                    "{marker:?} {dots}"
                );
            }
        }
        for dots in [UPPER_HALF, LOWER_HALF, UPPER_HALF | LOWER_HALF] {
            let symbol = symbol_of(dots, Marker::HalfBlock).expect("Each half has a symbol.");
            assert_eq!(dots_of(&symbol.to_string(), Marker::HalfBlock), dots);
        }
        assert_eq!(symbol_of(1, Marker::Block), Some('█'));
        assert_eq!(dots_of("█", Marker::Block), 1);
    }

    #[test]
    fn the_dots_of_a_symbol_are_the_dots_of_the_table_of_ratatui() {
        use ratatui_core::symbols::braille::BRAILLE;
        // ratatui gives bit `x + 2 * y` to the dot of column `x` and row `y`.
        // The count of the dots is the count of the bits in both orders.
        for (pattern, symbol) in BRAILLE.iter().enumerate() {
            let dots = dots_of(&symbol.to_string(), Marker::Braille);
            assert_eq!(dots.count_ones(), (pattern as u8).count_ones(), "{symbol}");
        }
        for (pattern, symbol) in OCTANTS.iter().enumerate().skip(1) {
            assert_eq!(dots_of(&symbol.to_string(), Marker::Octant), pattern as u8);
        }
        assert_eq!(dots_of("▀", Marker::HalfBlock), UPPER_HALF);
        assert_eq!(dots_of("▄", Marker::HalfBlock), LOWER_HALF);
        assert_eq!(dots_of("█", Marker::HalfBlock), UPPER_HALF | LOWER_HALF);
    }

    #[test]
    fn a_symbol_that_the_marker_does_not_draw_holds_no_dot() {
        assert_eq!(dots_of(" ", Marker::Braille), 0);
        assert_eq!(dots_of("x", Marker::Braille), 0);
        assert_eq!(dots_of("─", Marker::Line), 0);
        assert_eq!(dots_of("▀", Marker::Block), 0);
        assert_eq!(dots_of("⣿⣿", Marker::Braille), 0);
        assert_eq!(symbol_of(0, Marker::Braille), None);
        assert_eq!(symbol_of(3, Marker::HeavyLine), None);
    }

    #[test]
    fn each_dot_belongs_to_the_first_series_whose_area_holds_it() {
        // The first area holds the two lower rows of a braille cell. The
        // second area holds the whole cell.
        let owners = dot_owners(&[0b1111_0000, 0b1111_1111]);
        assert_eq!(owners[..4], [Some(1); 4]);
        assert_eq!(owners[4..], [Some(0); 4]);
        assert_eq!(dot_owners(&[0, 0b0000_0001])[0], Some(1));
        assert_eq!(dot_owners(&[0b1, 0b1])[0], Some(0));
        assert_eq!(dot_owners(&[0b1])[1], None);
    }

    #[test]
    fn a_cell_takes_the_colour_of_the_series_that_owns_the_most_dots() {
        // The first series owns 6 dots, and the second series owns 2.
        assert_eq!(colour_owner(&[0b1111_1100, 0b1111_1111]), Some(0));
        // The first series owns 2 dots, and the second series owns 6.
        assert_eq!(colour_owner(&[0b1100_0000, 0b1111_1111]), Some(1));
        // A thin top series owns 2 dots, and the middle series owns 4.
        assert_eq!(
            colour_owner(&[0, 0b0011_1100, 0b0011_1111]),
            Some(1),
            "The middle series owns the most dots."
        );
    }

    #[test]
    fn a_tie_of_the_dots_goes_to_the_later_series() {
        assert_eq!(colour_owner(&[0b1111_0000, 0b1111_1111]), Some(1));
        assert_eq!(colour_owner(&[0b0001, 0b0011, 0b0111, 0b1111]), Some(3));
    }

    #[test]
    fn a_series_that_adds_no_dot_owns_no_cell() {
        // The second series adds nothing to the first: its value is 0.
        assert_eq!(colour_owner(&[0b1111_1111, 0b1111_1111]), Some(0));
        assert_eq!(colour_owner(&[0b0011, 0b0011, 0b1111]), Some(2));
    }

    /// Returns the mask of the rows of a braille cell, counted from the top
    /// row of the cell. Each row holds 2 dots.
    fn rows(rows: &[u8]) -> u8 {
        const ROW: [u8; 4] = [0x01 | 0x08, 0x02 | 0x10, 0x04 | 0x20, 0x40 | 0x80];
        rows.iter()
            .fold(0, |mask, row| mask | ROW[usize::from(*row)])
    }

    #[test]
    fn each_cell_keeps_its_owner_when_each_band_already_holds_a_cell() {
        // Two bands: the first fills the lower cell and one row of the upper
        // cell. The second band owns three rows of the upper cell.
        let cells = vec![
            vec![rows(&[3]), rows(&[0, 1, 2, 3])],
            vec![rows(&[0, 1, 2, 3]), rows(&[0, 1, 2, 3])],
        ];
        assert_eq!(column_owners(&cells, 2), [Some(1), Some(0)]);
    }

    #[test]
    fn a_band_of_one_row_takes_the_edge_cell_of_a_band_that_keeps_another_cell() {
        // The first band fills the lower cell and three rows of the upper
        // cell. The second band owns the top row of the upper cell. The first
        // band keeps the lower cell, so the second band takes the upper cell.
        let cells = vec![
            vec![rows(&[1, 2, 3]), rows(&[0, 1, 2, 3])],
            vec![rows(&[0, 1, 2, 3]), rows(&[0, 1, 2, 3])],
        ];
        assert_eq!(column_owners(&cells, 2), [Some(1), Some(0)]);
    }

    #[test]
    fn a_band_moves_the_one_cell_of_another_band_when_it_must() {
        // From the top: the third band owns one row and the second band three
        // rows of the top cell. The second band also owns one row of the
        // middle cell, and the first band owns three. The first band fills the
        // bottom cell. The third band takes the top cell, and the second band
        // moves to the middle cell.
        let all = rows(&[0, 1, 2, 3]);
        let cells = vec![
            vec![0, rows(&[1, 2, 3]), all],
            vec![rows(&[1, 2, 3]), all, all],
            vec![all, all, all],
        ];
        assert_eq!(column_owners(&cells, 2), [Some(2), Some(1), Some(0)]);
    }

    #[test]
    fn a_band_thinner_than_one_row_of_dots_takes_no_cell() {
        // The second band owns one dot of the upper cell.
        let cells = vec![
            vec![rows(&[1, 2, 3]), rows(&[1, 2, 3]) | 0x08],
            vec![rows(&[0, 1, 2, 3]), rows(&[0, 1, 2, 3])],
        ];
        assert_eq!(column_owners(&cells, 2), [Some(0), Some(0)]);
    }

    #[test]
    fn a_band_inside_the_only_cell_of_another_band_shows_no_colour_there() {
        // A plot of 2 rows. The upper cell holds one row of the first band, two
        // rows of the second band, and one row of the third band. The first
        // band keeps the lower cell, and the second band owns the most dots
        // of the upper cell. The third band finds no cell.
        let all = rows(&[0, 1, 2, 3]);
        let cells = vec![vec![rows(&[3]), rows(&[1, 2, 3]), all], vec![all, all, all]];
        assert_eq!(column_owners(&cells, 2), [Some(1), Some(0)]);
    }

    #[test]
    fn a_column_with_no_dot_has_no_owner() {
        assert_eq!(column_owners(&[vec![0, 0], vec![0, 0]], 2), [None, None]);
        assert!(column_owners(&[], 2).is_empty());
    }

    #[test]
    fn a_cell_that_holds_no_dot_has_no_owner() {
        assert_eq!(colour_owner(&[0, 0, 0]), None);
        assert_eq!(colour_owner(&[]), None);
        assert_eq!(dot_owners(&[0, 0]), [None; 8]);
    }
}
