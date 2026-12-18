//! The order of the rows of a sheet, by one column.
//!
//! The top panel puts its rows in order by one column. The table panel does
//! the same after a person presses a key of the sort. Both panels call the
//! functions of this module, so one rule gives the order of both. ADR 0188 in
//! `docs/contributor/adr` records the rule.
//!
//! Each column has one direction:
//!
//! - A column of numbers puts the largest number first. An identifier is a
//!   column of numbers, so it follows the same rule.
//! - A time column puts the newest time first.
//! - Every other column puts its text in the order from A to Z. The order compares
//!   the Unicode code points of the two texts, one at a time. The text `B`
//!   therefore comes before the text `a`. A column of `true` and `false`
//!   compares those two words.
//!
//! Two rows that hold the same value keep the order of the data, because the
//! caller uses a stable sort. A row that holds no value in the column comes
//! last.

use std::cmp::Ordering;

use thunderbox_core::{Field, Values};

/// The value of one row in the column that gives the order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SortKey<'f> {
    /// A finite number of a column of numbers.
    Number(f64),
    /// A time of a time column, in milliseconds.
    Time(i64),
    /// A text of a column of text, or the word of a value `true` or `false`.
    Text(&'f str),
    /// A row that holds no value of the direction of the column. A hole, a
    /// value that is not finite, and a short column give this key.
    Missing,
}

/// Returns `true` when a column of these values puts its largest value first.
///
/// A column of numbers and a time column put the largest value first. A
/// column of text and a column of `true` and `false` put their text in
/// the order from A to Z.
pub(crate) fn largest_first(values: &Values) -> bool {
    matches!(values, Values::F64(_) | Values::Time(_))
}

/// Returns the key of one row of one field.
///
/// The argument `largest_first` states the direction of the column, which
/// [`largest_first`] returns. The top panel joins the fields of several frames
/// into one column, so a field can hold another type than the column. Such a
/// field gives [`SortKey::Missing`], and its rows come last.
pub(crate) fn key_of(field: Option<&Field>, row: usize, largest_first: bool) -> SortKey<'_> {
    let Some(field) = field else {
        return SortKey::Missing;
    };
    match (&field.values, largest_first) {
        (Values::F64(values), true) => values
            .get(row)
            .copied()
            .flatten()
            .filter(|v| v.is_finite())
            .map_or(SortKey::Missing, SortKey::Number),
        (Values::Time(values), true) => values
            .get(row)
            .copied()
            .map_or(SortKey::Missing, SortKey::Time),
        (Values::Str(values), false) => values
            .get(row)
            .and_then(Option::as_deref)
            .map_or(SortKey::Missing, SortKey::Text),
        (Values::Bool(values), false) => match values.get(row).copied().flatten() {
            Some(true) => SortKey::Text("true"),
            Some(false) => SortKey::Text("false"),
            None => SortKey::Missing,
        },
        _ => SortKey::Missing,
    }
}

/// Compares the keys of two rows.
///
/// A larger number and a newer time come first. A text comes before a text
/// that is larger in the order of the Unicode code points. A key with no value comes
/// last. Two equal keys compare as equal, so a stable sort keeps the order of
/// the data for those two rows.
pub(crate) fn compare(a: &SortKey<'_>, b: &SortKey<'_>) -> Ordering {
    match (a, b) {
        (SortKey::Number(a), SortKey::Number(b)) => b.partial_cmp(a).unwrap_or(Ordering::Equal),
        (SortKey::Time(a), SortKey::Time(b)) => b.cmp(a),
        // The order of `str` compares the bytes of UTF-8. That order is the
        // order of the code points.
        (SortKey::Text(a), SortKey::Text(b)) => a.cmp(b),
        (SortKey::Missing, SortKey::Missing) => Ordering::Equal,
        (SortKey::Missing, _) => Ordering::Greater,
        (_, SortKey::Missing) => Ordering::Less,
        // One column has one direction, so it never holds a number beside a
        // text. The two rows then keep the order of the data.
        _ => Ordering::Equal,
    }
}

/// Compares the keys of two rows, in the order of the column or in the
/// reverse order.
///
/// The value `reversed = false` gives the order of [`compare`]. The value
/// `reversed = true` puts the smallest number, the oldest time, and the text
/// from Z to A first. A key with no value still comes last in both orders,
/// and two equal keys still compare as equal. The key `i` reverses the order
/// of a panel. ADR 0202 in `docs/contributor/adr` records the rule.
pub(crate) fn compare_in(a: &SortKey<'_>, b: &SortKey<'_>, reversed: bool) -> Ordering {
    let order = compare(a, b);
    let missing = matches!(a, SortKey::Missing) || matches!(b, SortKey::Missing);
    if reversed && !missing {
        order.reverse()
    } else {
        order
    }
}

/// The way that a key moves the column that gives the order.
///
/// The key `,` and the key `<` move to the left. The key `.` and the key `>`
/// move to the right. ADR 0188 in `docs/contributor/adr` records the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortStep {
    /// Move to the sortable column at the left of the column that gives the
    /// order.
    Left,
    /// Move to the sortable column at the right of the column that gives the
    /// order.
    Right,
}

/// The order that a key chose for the rows of a sheet panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowOrder {
    /// The order of the data. Only the table panel has this order.
    Data,
    /// The order of the column that shows this header.
    Column(String),
}

/// Returns the column that the next key gives the order to.
///
/// The list `sortable` holds the position of each column that a key can
/// select, from the left to the right. The argument `current` is the position
/// of the column that gives the order now, or `None` for the order of the
/// data. The argument `data` is `true` for a panel that has the order of the
/// data, which is the table panel.
///
/// The rule has these parts:
///
/// - From the order of the data, [`SortStep::Right`] selects the first
///   sortable column, and [`SortStep::Left`] selects the last.
/// - From a column, the key selects the next sortable column in its
///   direction. A column that the list does not hold also has a place, so a
///   key from that column selects its nearest sortable neighbour.
/// - Past the last column or before the first column, the table panel returns
///   to the order of the data. The top panel has no such order, so it selects
///   the column at the other end.
///
/// The function returns `Some(None)` for the order of the data, and `None`
/// when the list is empty.
pub(crate) fn step_from(
    sortable: &[usize],
    current: Option<usize>,
    data: bool,
    step: SortStep,
) -> Option<Option<usize>> {
    let first = *sortable.first()?;
    let last = *sortable.last()?;
    let Some(current) = current else {
        return Some(Some(match step {
            SortStep::Right => first,
            SortStep::Left => last,
        }));
    };
    let next = match step {
        SortStep::Right => sortable.iter().copied().find(|i| *i > current),
        SortStep::Left => sortable.iter().rev().copied().find(|i| *i < current),
    };
    Some(match next {
        Some(next) => Some(next),
        None if data => None,
        None => Some(match step {
            SortStep::Right => first,
            SortStep::Left => last,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_puts_the_larger_number_first_and_a_missing_key_last() {
        let mut keys = vec![
            SortKey::Number(1.0),
            SortKey::Missing,
            SortKey::Number(9.0),
            SortKey::Number(5.0),
        ];
        keys.sort_by(compare);
        assert_eq!(
            keys,
            vec![
                SortKey::Number(9.0),
                SortKey::Number(5.0),
                SortKey::Number(1.0),
                SortKey::Missing
            ]
        );
    }

    #[test]
    fn compare_puts_the_newest_time_first() {
        let mut keys = vec![SortKey::Time(1_000), SortKey::Missing, SortKey::Time(3_000)];
        keys.sort_by(compare);
        assert_eq!(
            keys,
            vec![SortKey::Time(3_000), SortKey::Time(1_000), SortKey::Missing]
        );
    }

    #[test]
    fn compare_puts_a_text_in_the_order_of_the_code_points() {
        let mut keys = vec![
            SortKey::Text("apple"),
            SortKey::Missing,
            SortKey::Text("Zed"),
            SortKey::Text("Äpfel"),
            SortKey::Text("banana"),
        ];
        keys.sort_by(compare);
        assert_eq!(
            keys,
            vec![
                SortKey::Text("Zed"),
                SortKey::Text("apple"),
                SortKey::Text("banana"),
                SortKey::Text("Äpfel"),
                SortKey::Missing
            ],
            "An upper case letter of ASCII comes before a lower case letter, and a letter \
             outside ASCII comes after both."
        );
    }

    #[test]
    fn key_of_gives_the_words_of_a_column_of_true_and_false() {
        let field = Field {
            name: "up".into(),
            values: Values::Bool(vec![Some(true), Some(false), None]),
            ..Default::default()
        };
        assert_eq!(key_of(Some(&field), 0, false), SortKey::Text("true"));
        assert_eq!(key_of(Some(&field), 1, false), SortKey::Text("false"));
        assert_eq!(key_of(Some(&field), 2, false), SortKey::Missing);
    }

    #[test]
    fn key_of_gives_no_key_for_a_value_that_is_not_finite_or_of_another_type() {
        let numbers = Field::f64("cpu", vec![Some(f64::NAN), Some(2.0)]);
        assert_eq!(key_of(Some(&numbers), 0, true), SortKey::Missing);
        assert_eq!(key_of(Some(&numbers), 1, true), SortKey::Number(2.0));
        assert_eq!(
            key_of(Some(&numbers), 1, false),
            SortKey::Missing,
            "A column of text reads no number."
        );
        assert_eq!(key_of(None, 0, true), SortKey::Missing);
    }

    #[test]
    fn step_from_moves_to_the_next_sortable_column_in_each_direction() {
        let sortable = [0, 2, 3];
        assert_eq!(
            step_from(&sortable, Some(0), false, SortStep::Right),
            Some(Some(2))
        );
        assert_eq!(
            step_from(&sortable, Some(2), false, SortStep::Left),
            Some(Some(0))
        );
        assert_eq!(
            step_from(&sortable, Some(1), false, SortStep::Right),
            Some(Some(2)),
            "A column outside the list moves to its nearest sortable neighbour."
        );
        assert_eq!(
            step_from(&sortable, Some(1), false, SortStep::Left),
            Some(Some(0))
        );
    }

    #[test]
    fn step_from_wraps_at_each_end_of_a_top_panel() {
        let sortable = [0, 2, 3];
        assert_eq!(
            step_from(&sortable, Some(3), false, SortStep::Right),
            Some(Some(0))
        );
        assert_eq!(
            step_from(&sortable, Some(0), false, SortStep::Left),
            Some(Some(3))
        );
    }

    #[test]
    fn step_from_passes_through_the_order_of_the_data_of_a_table_panel() {
        let sortable = [0, 2, 3];
        assert_eq!(
            step_from(&sortable, Some(3), true, SortStep::Right),
            Some(None)
        );
        assert_eq!(
            step_from(&sortable, Some(0), true, SortStep::Left),
            Some(None)
        );
        assert_eq!(
            step_from(&sortable, None, true, SortStep::Right),
            Some(Some(0))
        );
        assert_eq!(
            step_from(&sortable, None, true, SortStep::Left),
            Some(Some(3))
        );
    }

    #[test]
    fn step_from_returns_nothing_when_no_column_is_sortable() {
        assert_eq!(step_from(&[], Some(0), true, SortStep::Right), None);
        assert_eq!(step_from(&[], None, false, SortStep::Left), None);
    }

    #[test]
    fn compare_in_reverses_the_order_and_keeps_a_missing_key_last() {
        let mut keys = vec![
            SortKey::Number(1.0),
            SortKey::Missing,
            SortKey::Number(9.0),
            SortKey::Number(5.0),
        ];
        keys.sort_by(|a, b| compare_in(a, b, true));
        assert_eq!(
            keys,
            vec![
                SortKey::Number(1.0),
                SortKey::Number(5.0),
                SortKey::Number(9.0),
                SortKey::Missing
            ]
        );
        keys.sort_by(|a, b| compare_in(a, b, false));
        assert_eq!(keys[0], SortKey::Number(9.0));
        assert_eq!(keys[3], SortKey::Missing);
    }

    #[test]
    fn compare_in_keeps_two_missing_keys_equal_in_the_reverse_order() {
        assert_eq!(
            compare_in(&SortKey::Missing, &SortKey::Missing, true),
            Ordering::Equal
        );
        assert_eq!(
            compare_in(&SortKey::Missing, &SortKey::Number(1.0), true),
            Ordering::Greater
        );
        assert_eq!(
            compare_in(&SortKey::Number(1.0), &SortKey::Missing, true),
            Ordering::Less
        );
    }
}
