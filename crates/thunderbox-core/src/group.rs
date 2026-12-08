//! The groups of series of a chart.
//!
//! A time series panel can state the field `group_by`, which names a label. The
//! panel then splits the series of its targets by the value of that label. Each
//! value is one group, and the panel draws one group at a time. The person
//! chooses the group. ADR 0169 in `docs/contributor/adr` records the rules.
//!
//! This module holds the rules that read the answer of the panel:
//!
//! - [`values`] returns the value of each group, in the order of the names;
//! - [`compare_names`] states that order;
//! - [`in_effect`] returns the group that the panel draws;
//! - [`frames_of`] returns the series of one group.
//!
//! The list of groups starts with the group [`ALL`]. A caller names that group
//! with `None`, and each other group with its value.

use std::cmp::Ordering;

use crate::{Field, Frame};

/// The name of the first group, which the screen shows.
///
/// The group `all` draws each series that carries no value of the label. When
/// every series carries a value, it draws every series. [`frames_of`] holds
/// the rule.
pub const ALL: &str = "all";

/// Compares two names in the order of the groups.
///
/// The function reads a run of digits as one number, so `en2` comes before
/// `en10`. It compares every other character by its code. Two runs of digits
/// that hold the same number compare by their count of digits, so the order
/// stays total: `en01` comes after `en1`.
pub fn compare_names(a: &str, b: &str) -> Ordering {
    let (mut left, mut right) = (a, b);
    loop {
        let (Some(l), Some(r)) = (left.chars().next(), right.chars().next()) else {
            return left.len().cmp(&right.len());
        };
        if l.is_ascii_digit() && r.is_ascii_digit() {
            let (l_digits, l_rest) = split_digits(left);
            let (r_digits, r_rest) = split_digits(right);
            let order = compare_numbers(l_digits, r_digits);
            if order != Ordering::Equal {
                return order;
            }
            (left, right) = (l_rest, r_rest);
            continue;
        }
        if l != r {
            return l.cmp(&r);
        }
        (left, right) = (&left[l.len_utf8()..], &right[r.len_utf8()..]);
    }
}

/// Returns the run of digits at the start of a text, and the rest of the
/// text.
fn split_digits(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    text.split_at(end)
}

/// Compares two runs of digits by the number that each one holds.
///
/// The function needs no type of number, so a run of any length works. Two
/// runs of the same number compare by their count of digits, so `1` comes
/// before `01`.
fn compare_numbers(a: &str, b: &str) -> Ordering {
    let (a_value, b_value) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
    a_value
        .len()
        .cmp(&b_value.len())
        .then_with(|| a_value.cmp(b_value))
        .then_with(|| a.len().cmp(&b.len()))
}

/// Returns the value of each group of the frames, in the order of
/// [`compare_names`].
///
/// A group is a value of the label `label` on a series. The function reads the
/// labels of each series of each frame. It returns each value one time. It
/// returns an empty list when no series carries the label.
pub fn values(frames: &[Frame], label: &str) -> Vec<String> {
    let mut values: Vec<String> = Vec::new();
    for field in frames.iter().flat_map(Frame::numeric_fields) {
        if let Some(value) = field.labels.get(label)
            && !values.contains(value)
        {
            values.push(value.clone());
        }
    }
    values.sort_by(|a, b| compare_names(a, b));
    values
}

/// Returns the group that a panel draws.
///
/// The argument `chosen` is the group that the person chose, and `None` is the
/// group [`ALL`]. The argument `values` is the list of [`values`].
///
/// The function returns `chosen` when the list holds it. A chosen group that
/// left the data gives the first group whose name comes after it in the order
/// of [`compare_names`]. Past the last group, the function returns `None`, which
/// is the group [`ALL`].
pub fn in_effect<'a>(values: &'a [String], chosen: Option<&str>) -> Option<&'a str> {
    let chosen = chosen?;
    values
        .iter()
        .find(|value| compare_names(value, chosen) != Ordering::Less)
        .map(String::as_str)
}

/// Returns the frames that one group draws.
///
/// The argument `group` is a value of the label `label`, or `None` for the
/// group [`ALL`]. Each frame keeps its time column, its columns of text, and
/// each series of the group. A series is a column of numbers that
/// [`crate::Field::is_numeric`] accepts.
///
/// - A group of a value keeps each series that carries that value.
/// - The group [`ALL`] keeps each series that carries no value of the label.
///   When every series of the frames carries a value, it keeps every series.
///
/// The function drops a frame that keeps no series, so the panel never reads
/// a frame with no series in it.
pub fn frames_of(frames: &[Frame], label: &str, group: Option<&str>) -> Vec<Frame> {
    // The group all keeps every series when no series lacks the label.
    let every = group.is_none()
        && frames
            .iter()
            .flat_map(Frame::numeric_fields)
            .all(|field| field.labels.contains_key(label));
    let keeps = |field: &Field| every || field.labels.get(label).map(String::as_str) == group;
    frames
        .iter()
        .filter(|frame| frame.numeric_fields().any(keeps))
        .map(|frame| Frame {
            fields: frame
                .fields
                .iter()
                .filter(|field| !field.is_numeric() || keeps(field))
                .cloned()
                .collect(),
            ..frame.clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns a series that carries the value of the label `interface`.
    fn of(name: &str, interface: &str) -> Field {
        Field::f64(name, vec![Some(1.0)]).with_label("interface", interface)
    }

    /// Returns a frame of a time column and these series.
    fn frame(series: Vec<Field>) -> Frame {
        let mut fields = vec![Field::time("time", vec![0])];
        fields.extend(series);
        Frame::new(fields)
    }

    /// Returns the names of the series of the frames, in order.
    fn names(frames: &[Frame]) -> Vec<String> {
        frames
            .iter()
            .flat_map(|frame| frame.numeric_fields().map(|field| field.name.clone()))
            .collect()
    }

    #[test]
    fn the_order_of_the_names_reads_a_run_of_digits_as_one_number() {
        assert_eq!(compare_names("en2", "en10"), Ordering::Less);
        assert_eq!(compare_names("en10", "en2"), Ordering::Greater);
        assert_eq!(compare_names("en0", "lo0"), Ordering::Less);
        assert_eq!(compare_names("utun3", "utun3"), Ordering::Equal);
        assert_eq!(compare_names("eth", "eth0"), Ordering::Less);
        assert_eq!(
            compare_names("en1", "en01"),
            Ordering::Less,
            "Two runs of the same number compare by their count of digits."
        );
        assert_eq!(compare_names("a9b", "a10a"), Ordering::Less);
    }

    #[test]
    fn values_lists_each_value_of_the_label_one_time_in_the_order_of_the_names() {
        let frames = [
            frame(vec![of("in", "lo0"), of("in", "en10"), of("in", "en2")]),
            frame(vec![of("out", "en2"), of("out", "lo0")]),
            frame(vec![Field::f64("sum", vec![Some(3.0)])]),
        ];
        assert_eq!(values(&frames, "interface"), vec!["en2", "en10", "lo0"]);
        assert!(
            values(&frames, "core").is_empty(),
            "No series carries the label core."
        );
    }

    #[test]
    fn a_chosen_group_that_the_data_holds_is_in_effect() {
        let list = ["en0".to_string(), "lo0".to_string()];
        assert_eq!(in_effect(&list, Some("lo0")), Some("lo0"));
        assert_eq!(in_effect(&list, None), None, "The group all stays.");
    }

    #[test]
    fn a_group_that_leaves_the_data_gives_the_next_group() {
        let list = ["en0".to_string(), "en10".to_string(), "utun3".to_string()];
        assert_eq!(in_effect(&list, Some("en2")), Some("en10"));
        assert_eq!(in_effect(&list, Some("lo0")), Some("utun3"));
        assert_eq!(
            in_effect(&list, Some("wlan0")),
            None,
            "Past the last group, the panel draws the group all."
        );
        assert_eq!(in_effect(&[], Some("en0")), None);
    }

    #[test]
    fn a_group_of_a_value_keeps_the_series_of_that_value() {
        let frames = [
            frame(vec![Field::f64("sum in", vec![Some(3.0)])]),
            frame(vec![of("en0 in", "en0"), of("lo0 in", "lo0")]),
            frame(vec![of("en0 out", "en0"), of("lo0 out", "lo0")]),
        ];
        assert_eq!(
            names(&frames_of(&frames, "interface", Some("lo0"))),
            vec!["lo0 in", "lo0 out"]
        );
    }

    #[test]
    fn a_group_drops_each_frame_that_keeps_no_series() {
        let frames = [
            frame(vec![Field::f64("sum in", vec![Some(3.0)])]),
            frame(vec![of("en0 in", "en0"), of("lo0 in", "lo0")]),
        ];
        let kept = frames_of(&frames, "interface", Some("en0"));
        assert_eq!(kept.len(), 1, "The frame of the sum keeps no series.");
        assert!(
            kept[0].time_field().is_some(),
            "A kept frame keeps its time column."
        );
    }

    #[test]
    fn the_group_all_keeps_each_series_that_carries_no_value_of_the_label() {
        let frames = [
            frame(vec![Field::f64("sum in", vec![Some(3.0)])]),
            frame(vec![of("en0 in", "en0"), of("lo0 in", "lo0")]),
            frame(vec![Field::f64("sum out", vec![Some(1.0)])]),
        ];
        assert_eq!(
            names(&frames_of(&frames, "interface", None)),
            vec!["sum in", "sum out"]
        );
    }

    #[test]
    fn the_group_all_keeps_every_series_when_each_series_carries_a_value() {
        let frames = [
            frame(vec![of("en0 in", "en0"), of("lo0 in", "lo0")]),
            frame(vec![of("en0 out", "en0")]),
        ];
        assert_eq!(
            names(&frames_of(&frames, "interface", None)),
            vec!["en0 in", "lo0 in", "en0 out"]
        );
    }

    #[test]
    fn a_group_keeps_a_column_of_text_and_the_name_and_the_target_of_a_frame() {
        let mut source = frame(vec![of("en0 in", "en0"), of("lo0 in", "lo0")]);
        source.fields.push(Field {
            name: "note".into(),
            values: crate::Values::Str(vec![Some("a".into())]),
            ..Field::default()
        });
        source.name = Some("rx".into());
        source.target = Some("in".into());
        let kept = frames_of(&[source], "interface", Some("en0"));
        let fields: Vec<&str> = kept[0].fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(fields, vec!["time", "en0 in", "note"]);
        assert_eq!(kept[0].name.as_deref(), Some("rx"));
        assert_eq!(kept[0].target.as_deref(), Some("in"));
    }
}
