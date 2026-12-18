//! The lift, which moves a busy row of a list up to the top.
//!
//! The lazy order of a list of processes puts the rows in order by the share
//! of the processor over the life of each process. That share changes slowly,
//! so the rows stay in place from one refresh to the next. A process that
//! starts to use the processor now has a small share over its life, and it
//! would stay low in that list. The lift therefore moves a row up to the top
//! when its share since the sample before is large.
//!
//! The rule comes from the program btop, by Jakob P. Liljenberg, under the
//! Apache License 2.0. The function `Proc::proc_sorter` in the file
//! `src/btop_shared.cpp` of `https://github.com/aristocratos/btop` holds it.
//! This module copies the rule step by step, also its odd parts. ADR 0195 in
//! `docs/contributor/adr` records the rule and each number.
//!
//! The rule knows nothing of a process. A data source states that one column
//! lifts the rows of another column with [`crate::FieldConfig::lift_by`]. A
//! top panel that puts its rows in order by such a column then applies
//! [`Lift::apply`].

use serde::{Deserialize, Serialize};

/// The high limit of a lift that states no value. btop holds the same number.
pub const DEFAULT_LIFT_HIGH: f64 = 30.0;

/// The low limit of a lift that states no value. btop holds the same number.
pub const DEFAULT_LIFT_LOW: f64 = 10.0;

/// The number of rows at the top of the list that set the target of the lift.
/// btop reads the first six rows.
pub const LIFT_TOP_ROWS: usize = 6;

/// The largest number of rows that one lift moves. btop stops after the
/// eleventh move.
pub const LIFT_MOVES: usize = 11;

/// The two limits of the lift.
///
/// The field `lift` of a top panel holds these limits. Each limit is a value of
/// the column that lifts, such as the share of the processor since the sample
/// before. A limit that the dashboard file does not state takes the value of
/// btop. [`Lift::apply`] states how the rule reads each limit.
///
/// # Examples
///
/// ```
/// use thunderbox_core::Lift;
/// let lift = Lift::default();
/// assert_eq!((lift.high, lift.low), (30.0, 10.0));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lift {
    /// The high limit. A row at the top of the list stays at the top while its
    /// value is above this limit. The target of the lift is this limit for the
    /// first six rows. A busy row in those six rows makes the target larger.
    #[serde(default = "default_high")]
    pub high: f64,
    /// The low limit. The first six rows can all be at the high limit or
    /// below it. A later row then moves up when its value is above this
    /// limit.
    #[serde(default = "default_low")]
    pub low: f64,
}

/// Returns the high limit of a lift that states no value.
fn default_high() -> f64 {
    DEFAULT_LIFT_HIGH
}

/// Returns the low limit of a lift that states no value.
fn default_low() -> f64 {
    DEFAULT_LIFT_LOW
}

impl Default for Lift {
    fn default() -> Self {
        Self {
            high: DEFAULT_LIFT_HIGH,
            low: DEFAULT_LIFT_LOW,
        }
    }
}

impl Lift {
    /// Checks that each limit is a finite number of 0 or more.
    ///
    /// # Errors
    ///
    /// The method returns the text of an error that names the first limit
    /// that is negative or that is not finite.
    pub fn check(&self) -> Result<(), String> {
        for (name, value) in [("high", self.high), ("low", self.low)] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!(
                    "states the lift limit {name} = {value}. A limit of the lift must be a \
                     finite number of 0 or more"
                ));
            }
        }
        Ok(())
    }

    /// Moves the busy rows of a sorted list up to the top.
    ///
    /// The caller puts the list in order first, with the largest value of the
    /// order column first. The function `value` returns the value of the
    /// column that lifts, for one row. A row with no value never moves, and
    /// it never changes the target. The rule takes one pass from the top of
    /// the list to the end:
    ///
    /// 1. The largest value starts at the low limit. Each of the first six
    ///    rows that holds a larger value makes it that value.
    /// 2. The target starts at the high limit. At the seventh row, the target
    ///    becomes the largest value when that value is above the high limit,
    ///    and the low limit otherwise. A list of six rows or fewer therefore
    ///    keeps the high limit as its target.
    /// 3. The offset is the place where a lifted row goes, and it starts at
    ///    the first row. A row at the offset with a value above the high limit
    ///    stays where it is, and the offset moves down by one row.
    /// 4. Each other row with a value above the target moves up to the offset.
    ///    The rows from the offset down to that row each move down by one
    ///    place. The offset does not move, so a row that moves later stands
    ///    above a row that moved before it.
    /// 5. The pass stops after the eleventh move.
    ///
    /// btop starts the largest value at 10, which is also its low limit. This
    /// function starts it at the low limit, so a dashboard that states a high
    /// limit below 10 keeps the low limit as its target. ADR 0195 in
    /// `docs/contributor/adr` records why.
    pub fn apply<T>(&self, rows: &mut [T], value: impl Fn(&T) -> Option<f64>) {
        // A row with no value compares as smaller than every number, so it
        // never moves and it never changes the largest value.
        let value_of = |row: &T| {
            value(row)
                .filter(|v| v.is_finite())
                .unwrap_or(f64::NEG_INFINITY)
        };
        let mut largest = self.low;
        let mut target = self.high;
        let mut offset = 0;
        let mut moves = 0;
        for index in 0..rows.len() {
            let current = value_of(&rows[index]);
            if index < LIFT_TOP_ROWS && current > largest {
                largest = current;
            } else if index == LIFT_TOP_ROWS {
                target = if largest > self.high {
                    largest
                } else {
                    self.low
                };
            }
            if index == offset && current > self.high {
                offset += 1;
            } else if current > target {
                rows[offset..=index].rotate_right(1);
                moves += 1;
                if moves >= LIFT_MOVES {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Applies the default lift to rows that each hold a name and a value,
    /// and returns the names in their new order.
    fn lifted(rows: &[(&'static str, f64)]) -> Vec<&'static str> {
        lifted_with(Lift::default(), rows)
    }

    /// Applies `lift` to rows that each hold a name and a value, and returns
    /// the names in their new order.
    fn lifted_with(lift: Lift, rows: &[(&'static str, f64)]) -> Vec<&'static str> {
        let mut rows = rows.to_vec();
        lift.apply(&mut rows, |row| Some(row.1));
        rows.into_iter().map(|row| row.0).collect()
    }

    #[test]
    fn a_calm_list_keeps_its_order() {
        let rows = [("a", 9.0), ("b", 8.0), ("c", 30.0), ("d", 1.0), ("e", 0.0)];
        assert_eq!(
            lifted(&rows),
            vec!["a", "b", "c", "d", "e"],
            "No value is above the high limit 30, so no row moves."
        );
    }

    #[test]
    fn a_busy_row_at_the_top_stays_and_moves_the_offset_down() {
        let rows = [("a", 40.0), ("b", 35.0), ("c", 5.0), ("d", 50.0)];
        assert_eq!(
            lifted(&rows),
            vec!["a", "b", "d", "c"],
            "The rows a and b stay at the top, so the row d moves up to the third place."
        );
    }

    #[test]
    fn a_busy_row_below_the_top_moves_up_to_the_offset() {
        let rows = [("a", 1.0), ("b", 1.0), ("c", 1.0), ("d", 31.0)];
        assert_eq!(lifted(&rows), vec!["d", "a", "b", "c"]);
    }

    #[test]
    fn a_list_of_six_rows_or_fewer_keeps_the_high_limit_as_its_target() {
        let rows = [
            ("a", 1.0),
            ("b", 1.0),
            ("c", 1.0),
            ("d", 1.0),
            ("e", 25.0),
            ("f", 35.0),
        ];
        assert_eq!(
            lifted(&rows),
            vec!["f", "a", "b", "c", "d", "e"],
            "The row e is above the low limit 10 and not above 30, so it stays."
        );
    }

    #[test]
    fn the_sixth_row_counts_as_a_top_row() {
        let rows = [
            ("a", 1.0),
            ("b", 1.0),
            ("c", 1.0),
            ("d", 1.0),
            ("e", 1.0),
            ("f", 20.0),
        ];
        assert_eq!(
            lifted(&rows),
            vec!["a", "b", "c", "d", "e", "f"],
            "The row f is one of the six top rows, so its target is the high limit 30."
        );
    }

    #[test]
    fn a_calm_top_makes_the_low_limit_the_target_from_the_seventh_row() {
        let mut rows = vec![("top", 1.0); 6];
        rows.push(("seventh", 15.0));
        rows.push(("eighth", 9.0));
        let order = lifted(&rows);
        assert_eq!(
            order[0], "seventh",
            "The share 15 is above the low limit 10. {order:?}"
        );
        assert_eq!(
            order.last(),
            Some(&"eighth"),
            "The share 9 is not above 10."
        );
    }

    #[test]
    fn a_busy_top_makes_its_largest_value_the_target_from_the_seventh_row() {
        let rows = [
            ("a", 1.0),
            ("b", 50.0),
            ("c", 1.0),
            ("d", 1.0),
            ("e", 1.0),
            ("f", 1.0),
            ("g", 45.0),
            ("h", 55.0),
        ];
        assert_eq!(
            lifted(&rows),
            vec!["h", "b", "a", "c", "d", "e", "f", "g"],
            "The row b sets the target 50. The row g is below it, and the row h is above it."
        );
    }

    #[test]
    fn a_row_that_moves_later_stands_above_a_row_that_moved_before_it() {
        let mut rows = vec![("top", 1.0); 7];
        rows.push(("first", 20.0));
        rows.push(("second", 15.0));
        let order = lifted(&rows);
        assert_eq!(&order[..2], &["second", "first"]);
    }

    #[test]
    fn the_lift_stops_after_the_eleventh_move() {
        let names = [
            "m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7", "m8", "m9", "m10", "m11", "m12",
        ];
        let mut rows = vec![("top", 1.0); 7];
        rows.extend(names.iter().map(|name| (*name, 20.0)));
        let order = lifted(&rows);
        let mut expected: Vec<&str> = names[..11].iter().rev().copied().collect();
        expected.extend(["top"; 7]);
        expected.extend(["m11", "m12"]);
        assert_eq!(
            order, expected,
            "Eleven rows move up, and the twelfth and thirteenth rows stay at the end."
        );
    }

    #[test]
    fn a_row_with_no_value_never_moves() {
        let mut rows = vec![("top", Some(1.0)); 7];
        rows.push(("none", None));
        rows.push(("nan", Some(f64::NAN)));
        rows.push(("inf", Some(f64::INFINITY)));
        rows.push(("busy", Some(20.0)));
        Lift::default().apply(&mut rows, |row| row.1);
        let order: Vec<&str> = rows.iter().map(|row| row.0).collect();
        assert_eq!(order[0], "busy");
        assert_eq!(&order[8..], &["none", "nan", "inf"]);
    }

    #[test]
    fn the_largest_value_starts_at_the_low_limit() {
        // The high limit 5 is below the 10 of btop. The top rows hold 4, so
        // the largest value stays at the low limit 2, and the target is 2.
        let lift = Lift {
            high: 5.0,
            low: 2.0,
        };
        let mut rows = vec![("top", 4.0); 6];
        rows.push(("seventh", 3.0));
        let order = lifted_with(lift, &rows);
        assert_eq!(
            order[0], "seventh",
            "A start of 10 would make the target 10, and the row would stay. {order:?}"
        );
    }

    #[test]
    fn the_limits_of_the_dashboard_replace_the_limits_of_btop() {
        let mut rows = vec![("top", 1.0); 7];
        rows.push(("busy", 15.0));
        let lift = Lift {
            high: 30.0,
            low: 20.0,
        };
        assert_eq!(
            lifted_with(lift, &rows).last(),
            Some(&"busy"),
            "The share 15 is not above the low limit 20."
        );
        let lift = Lift {
            high: 12.0,
            low: 10.0,
        };
        let mut rows = vec![("a", 1.0), ("b", 13.0)];
        rows.extend(vec![("c", 1.0); 5]);
        assert_eq!(
            lifted_with(lift, &rows)[0],
            "b",
            "The share 13 is above the high limit 12 in the first six rows."
        );
    }

    /// The list is in the lazy order. The expected order comes from the code of
    /// btop, by hand, one row at a time:
    ///
    /// - Row 1, b 45: the largest value becomes 45. The offset is 0, and 45 is
    ///   above the target 30, so b moves to the top.
    /// - Row 4, e 31: 31 is above the target 30, so e moves to the top.
    /// - Row 6, g 50: the target becomes 45. 50 is above it, so g moves to the
    ///   top.
    /// - Row 8, i 60: 60 is above 45, so i moves to the top.
    /// - No other row is above its target.
    #[test]
    fn the_lift_gives_the_order_that_the_code_of_btop_gives() {
        let rows = [
            ("a", 5.0),
            ("b", 45.0),
            ("c", 2.0),
            ("d", 3.0),
            ("e", 31.0),
            ("f", 1.0),
            ("g", 50.0),
            ("h", 12.0),
            ("i", 60.0),
            ("j", 0.0),
            ("k", 25.0),
            ("l", 8.0),
        ];
        assert_eq!(
            lifted(&rows),
            vec!["i", "g", "e", "b", "a", "c", "d", "f", "h", "j", "k", "l"]
        );
    }

    #[test]
    fn check_accepts_zero_and_the_defaults() {
        assert_eq!(Lift::default().check(), Ok(()));
        assert_eq!(
            Lift {
                high: 0.0,
                low: 0.0
            }
            .check(),
            Ok(())
        );
    }

    #[test]
    fn check_returns_an_error_for_a_negative_limit_or_a_limit_that_is_not_finite() {
        for (lift, name) in [
            (
                Lift {
                    high: -1.0,
                    low: 10.0,
                },
                "high = -1",
            ),
            (
                Lift {
                    high: 30.0,
                    low: -0.5,
                },
                "low = -0.5",
            ),
            (
                Lift {
                    high: f64::INFINITY,
                    low: 10.0,
                },
                "high = inf",
            ),
            (
                Lift {
                    high: 30.0,
                    low: f64::NAN,
                },
                "low = NaN",
            ),
        ] {
            let err = lift.check().expect_err("The limit must be an error.");
            assert!(err.contains(name), "{err}");
        }
    }
}
