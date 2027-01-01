//! The ends of the axis of values of a chart.
//!
//! A chart that states no limit takes the next round number above its data as
//! the top of its axis. The axis then changes only when the data passes a round
//! number, and not each time a new largest value arrives. This module holds
//! that rule. It draws nothing. ADR 0113 in `docs/contributor/adr` records the
//! decision.
//!
//! The round numbers depend on the unit and on the scale:
//!
//! - A count of bytes on the IEC scale takes 1, 2, 4, 8, 16, 32, 64, 128, 256,
//!   and 512 times a power of 1024. A label then reads `16Mi/s` and not
//!   `15.3Mi/s`. These numbers are the powers of 2.
//! - Every other value takes 1, 2, and 5 times a power of 10. This holds for
//!   `percent`, for `seconds`, for `celsius`, for a number with no unit, and for
//!   a count of bytes on the SI scale.
//!
//! A panel that shows a count of bytes in bits writes `8` times the number. The
//! round number is a round number of the text that the screen shows. The
//! functions here therefore compute in the unit of the screen, and they give the
//! result back in the unit of the data.

use thunderbox_core::{BITS_IN_A_BYTE, Scale};

use crate::NumberFormat;

/// The relative error that the comparison of two round numbers accepts.
const TOLERANCE: f64 = 1e-12;

/// The share of the range that a chart added above the largest value and below
/// the smallest value before the round ends. The rule for the place of 0 keeps
/// this share.
const PADDING: f64 = 0.05;

/// The share of the smallest value that lies between that value and a bottom
/// that is not 0.
const MARGIN: f64 = 0.01;

/// The largest number, above 0 or below 0, that a chart of ratatui takes as an
/// end of its axis of values.
///
/// ratatui multiplies the height of the axis by the count of the rows of dots.
/// A product that is not finite gives a dot the row 2 to the power 64. The draw
/// of a line to that row does not end.
pub(crate) const LARGEST_END: f64 = 1e300;

/// Returns the ends of an axis of values, moved inside [`LARGEST_END`].
///
/// A chart whose two ends lie outside that limit on one side takes 0 as its
/// other end, so its axis keeps a height.
pub(crate) fn drawable_ends(ends: [f64; 2]) -> [f64; 2] {
    let [bottom, top] = ends.map(|end| end.clamp(-LARGEST_END, LARGEST_END));
    if bottom < top {
        [bottom, top]
    } else {
        [bottom.min(0.0), top.max(0.0)]
    }
}

/// The largest power of 2 that fits in a number, which is 2 to the power 1023.
/// The search for a round number stops here, because the next round number is
/// infinite.
const LARGEST_ROUND: f64 = 8.988_465_674_311_58e307;

/// The round numbers of one unit, and the factor from the data to the screen.
struct Rule {
    /// The number that the data takes before the screen writes it. The factor
    /// is 8 for a count of bytes that the screen shows in bits, and 1 for
    /// each other value.
    factor: f64,
    /// States whether the round numbers are the powers of 2.
    binary: bool,
}

impl Rule {
    /// Returns the rule of a format.
    fn of(format: &NumberFormat<'_>) -> Self {
        let bytes = matches!(format.unit, Some("bytes" | "bytes/s"));
        Self {
            factor: if bytes && format.bits {
                BITS_IN_A_BYTE
            } else {
                1.0
            },
            binary: bytes && format.scale == Scale::Iec,
        }
    }

    /// Returns the smallest round number that is not below `value`, for a
    /// `value` of 0 or more. A `value` above [`LARGEST_ROUND`] gives the
    /// largest finite number.
    fn up(&self, value: f64) -> f64 {
        if value <= 0.0 {
            return 0.0;
        }
        if value > LARGEST_ROUND {
            return f64::MAX;
        }
        if self.binary && value >= 1.0 {
            let mut round = 2_f64.powf(value.log2().ceil());
            while round / 2.0 >= value * (1.0 - TOLERANCE) {
                round /= 2.0;
            }
            while round < value * (1.0 - TOLERANCE) {
                round *= 2.0;
            }
            return round;
        }
        let base = power_of_ten(value);
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|multiple| base * multiple)
            .find(|round| *round >= value * (1.0 - TOLERANCE))
            .unwrap_or(base * 10.0)
    }

    /// Returns the largest round number that is not above `value`, for a
    /// `value` of 0 or more. A `value` above [`LARGEST_ROUND`] gives the
    /// round number of that limit.
    fn down(&self, value: f64) -> f64 {
        if value <= 0.0 {
            return 0.0;
        }
        let value = value.min(LARGEST_ROUND);
        if self.binary && value >= 1.0 {
            let mut round = 2_f64.powf(value.log2().floor());
            while round * 2.0 <= value * (1.0 + TOLERANCE) {
                round *= 2.0;
            }
            while round > value * (1.0 + TOLERANCE) {
                round /= 2.0;
            }
            return round;
        }
        let base = power_of_ten(value);
        [10.0, 5.0, 2.0, 1.0]
            .into_iter()
            .map(|multiple| base * multiple)
            .find(|round| *round <= value * (1.0 + TOLERANCE))
            .unwrap_or(base)
    }

    /// Returns the round number that lies below a `value` of the data, with a
    /// margin. A line on the lower border has no fill and no room. The result
    /// therefore lies below `value` by the share [`MARGIN`] or more. The
    /// `value` is not 0.
    fn below(&self, value: f64) -> f64 {
        if value > 0.0 {
            let round = self.down(value);
            if round > value * (1.0 - MARGIN) {
                self.down(round * (1.0 - MARGIN))
            } else {
                round
            }
        } else {
            let size = -value;
            let round = self.up(size);
            -if round < size * (1.0 + MARGIN) {
                self.up(size * (1.0 + MARGIN))
            } else {
                round
            }
        }
    }

    /// Returns the round number after `value`, which is a round number.
    /// The result is 1 for a `value` of 0. The largest finite number has no
    /// round number after it, so the result is that number.
    fn above(&self, value: f64) -> f64 {
        let next = self.up(value * 1.5);
        if next > value {
            next
        } else if value > 0.0 {
            value
        } else {
            1.0
        }
    }
}

/// Returns the power of 10 that is not above `value`, for a `value` above 0.
fn power_of_ten(value: f64) -> f64 {
    let mut power = 10_f64.powi(value.log10().floor() as i32);
    // The logarithm can round to the wrong side of a power of 10.
    if power > value * (1.0 + TOLERANCE) {
        power /= 10.0;
    } else if power * 10.0 <= value * (1.0 + TOLERANCE) {
        power *= 10.0;
    }
    power
}

/// Returns the smallest round number that is not below `value`.
///
/// A `value` of 0 or less returns 0. The round numbers are those of the unit
/// and the scale of `format`. A count of bytes in bits takes the round
/// numbers of the bits.
pub(crate) fn round_up(value: f64, format: &NumberFormat<'_>) -> f64 {
    let rule = Rule::of(format);
    rule.up(value * rule.factor) / rule.factor
}

/// Returns the two ends of the axis of values for the ends of the data.
///
/// The argument `data` holds the smallest value and the largest value. The
/// function applies these rules:
///
/// 1. The top is the smallest round number that is not below the largest value.
/// 2. The bottom is 0 when the smallest value is 0 or more and lies near 0.
///    The data lies near 0 when the rule of the 5 percent of padding
///    before this module placed the bottom at 0.
/// 3. The bottom is the largest round number that lies below the smallest
///    value by 1 percent or more, in every other case. The line of the
///    smallest value then does not lie on the lower border. A negative value
///    takes the round number away from 0 on both ends.
/// 4. Data of one value, 0 or more, takes a bottom of 0. Its top is the round
///    number after the round number above that value. The line then lies
///    inside the chart.
///
/// The ends depend on the data through its round numbers alone. A chart
/// whose data stays inside the same pair of round numbers keeps its axis.
pub(crate) fn axis_ends(data: [f64; 2], format: &NumberFormat<'_>) -> [f64; 2] {
    let rule = Rule::of(format);
    let (low, high) = (data[0] * rule.factor, data[1] * rule.factor);
    let up = |v: f64| {
        if v >= 0.0 { rule.up(v) } else { -rule.down(-v) }
    };
    let padded_top = high + PADDING * (high - low);
    let near_zero = low >= 0.0 && low - PADDING * (padded_top - low) <= 0.0;
    let (mut bottom, mut top) = if near_zero {
        (0.0, up(high))
    } else {
        (rule.below(low), up(high))
    };
    if low == high && low >= 0.0 {
        // A line of one value lies in the middle of the chart, and not on a
        // border.
        (bottom, top) = (0.0, rule.above(top));
    } else if top <= bottom {
        top = rule.above(top.max(bottom));
    }
    [bottom / rule.factor, top / rule.factor]
}

/// The relative error that the count rule of [`percentile`] accepts. The
/// difference `100 - percent` of a percent such as 99.9 is not exact in a
/// binary number.
const COUNT_TOLERANCE: f64 = 1e-9;

/// Returns the value at the percentile `percent` of `values`, or `None` when
/// the percentile has no effect on these values.
///
/// A percentile is the value below which that percent of the values lie. The
/// function sorts the values, and it counts the rank of each value from 0 for
/// the smallest. The percentile lies at rank `percent / 100 * (n - 1)` of
/// `n` values. A rank between two whole ranks takes the value on the straight
/// line between the values of those two ranks. The function `quantile` of
/// PromQL uses the same rule, so a chart and a query of Prometheus give the
/// same number. ADR 0157 in `docs/contributor/adr` records the rule.
///
/// The function returns `None` in each of these conditions:
///
/// - `percent` is not more than 0, is more than 100, or is not a number;
/// - the values are too few. The share of the values above the percentile
///   must hold one whole value: `n * (100 - percent) / 100` must be 1 or more.
///   The percentile 90 therefore needs 10 values, and the percentile 99 needs
///   100 values. The percentile 100 never has an effect.
///
/// The caller passes finite values. A hole is no value.
pub(crate) fn percentile(mut values: Vec<f64>, percent: f64) -> Option<f64> {
    if !(percent > 0.0 && percent <= 100.0) {
        return None;
    }
    let count = values.len() as f64;
    if count * (100.0 - percent) < 100.0 * (1.0 - COUNT_TOLERANCE) {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let rank = percent / 100.0 * (count - 1.0);
    let below = rank.floor();
    let low = values[below as usize];
    let high = values[(below as usize + 1).min(values.len() - 1)];
    Some(low + (high - low) * (rank - below))
}

/// The factor from the percentile to a new end of a chart with state. The end
/// is 1.2 times the percentile, so the plot holds 20 percent of the
/// percentile above it. ADR 0167 in `docs/contributor/adr` records the value.
const HEADROOM: f64 = 1.2;

/// The share of the end of a chart with state below which the percentile
/// makes the end shrink. ADR 0167 in `docs/contributor/adr` records the value.
const SHRINK: f64 = 0.5;

/// The rule that turns the value at a percentile into the end of an axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum PercentileRule {
    /// The end is the round number above the percentile (ADR 0157). A chart
    /// with no state takes this rule, so its end does not change at each
    /// frame.
    Round,
    /// The end grows at once and shrinks late (ADR 0167). The value holds the
    /// end of the frame before, or `None` when the chart starts from the
    /// first rule.
    Band(Option<f64>),
}

/// Returns the end of an axis for the value `at` at the percentile, by the
/// rule `rule`.
///
/// The rule [`PercentileRule::Round`] gives the smallest round number that is
/// not below `at`. A negative value takes the round number nearer to 0, as
/// the top of [`axis_ends`] does.
///
/// The rule [`PercentileRule::Band`] follows these steps (ADR 0167 in
/// `docs/contributor/adr`):
///
/// 1. A value `at` of 0 or less takes the end of [`PercentileRule::Round`].
///    1.2 times such a value is not above it.
/// 2. A kept end stays while `at` lies from half the end to the end.
/// 3. Each other value gives a new end: 1.2 times `at`, rounded up by
///    [`two_digits_up`]. This step holds the first frame, the growth when
///    `at` passes the end, and the shrink when `at` falls below half of it.
///
/// The result is in the unit of the data.
pub(crate) fn percentile_top(at: f64, rule: PercentileRule, format: &NumberFormat<'_>) -> f64 {
    if let PercentileRule::Band(kept) = rule
        && at > 0.0
    {
        return match kept.filter(|end| SHRINK * end <= at && at <= *end) {
            Some(end) => end,
            None => two_digits_up((HEADROOM * at).min(f64::MAX), format),
        };
    }
    let rule = Rule::of(format);
    let value = at * rule.factor;
    let top = if value >= 0.0 {
        rule.up(value)
    } else {
        -rule.down(-value)
    };
    top / rule.factor
}

/// Returns the smallest number that is not below `value`, and that the label
/// of `format` writes with two significant digits.
///
/// The function rounds the number that the label writes, and not the number
/// of the data:
///
/// - A count of bytes that the screen shows in bits rounds the bits.
/// - A number that the label writes with a letter of the scale rounds the
///   number before the letter. The text `520Ki` is the number 520, and the
///   letter `Ki` is 1024.
/// - The result holds no decimal place that the label does not write. A
///   share in percent writes a whole number, so 9.6 takes 10.
///
/// A result that the label writes with the next letter takes the rule again
/// in that letter. 1010Ki is 0.99Mi, and the label writes one decimal place,
/// so the result is 1Mi. A `value` of 0 or less, and a value that is not
/// finite, give 0. A finite `value` above [`LARGEST_END`] gives the largest
/// finite number, because no chart draws an end there. ADR 0167 in
/// `docs/contributor/adr` records the rule.
pub(crate) fn two_digits_up(value: f64, format: &NumberFormat<'_>) -> f64 {
    if !(value > 0.0 && value.is_finite()) {
        return 0.0;
    }
    if value > LARGEST_END {
        return f64::MAX;
    }
    let mut value = value;
    // Each pass can move the label to the next letter. The second pass then
    // gives a number below 1000 in that letter, so a third pass changes
    // nothing.
    for _ in 0..3 {
        let (size, places) = format.label_unit(value);
        let number = value / size;
        // The place of the second significant digit, as a power of 10. A
        // label that writes fewer places takes its last place.
        // The power of a number next to 0 is 0, and its logarithm gives the
        // smallest `i32`.
        let power = power_of_ten(number).log10().round() as i32;
        let exponent = power.saturating_sub(1).max(-places);
        let rounded = if exponent >= 0 {
            let digit = 10_f64.powi(exponent);
            (number / digit * (1.0 - TOLERANCE)).ceil() * digit
        } else {
            // A division by a whole power of 10 gives the nearest binary
            // number to a decimal such as 4.1.
            let digits = 10_f64.powi(-exponent);
            (number * digits * (1.0 - TOLERANCE)).ceil() / digits
        };
        let end = rounded * size;
        if format.label_unit(end).0 == size {
            return end;
        }
        value = end;
    }
    value
}

/// Returns the two ends of the axis of values when a percentile sets the top.
///
/// The argument `data` holds the smallest value and the largest value of the
/// data, and `at` holds the value at the percentile ([`percentile`]). The
/// function applies these rules:
///
/// 1. The bottom is the bottom that [`axis_ends`] gives for `data`. The bottom
///    therefore keeps its rule, and it does not follow the percentile.
/// 2. The top is the end that [`percentile_top`] gives for `at` and `rule`.
/// 3. A top that is not above the bottom takes the round number after the
///    bottom.
/// 4. A value `at` that is not below the largest value gives the ends of
///    [`axis_ends`]. No value is then above the top.
///
/// ADR 0157 and ADR 0167 in `docs/contributor/adr` record the rules.
pub(crate) fn percentile_ends(
    data: [f64; 2],
    at: f64,
    rule: PercentileRule,
    format: &NumberFormat<'_>,
) -> [f64; 2] {
    let ends = axis_ends(data, format);
    if at >= data[1] {
        return ends;
    }
    let unit = Rule::of(format);
    let bottom = ends[0] * unit.factor;
    let mut top = percentile_top(at, rule, format) * unit.factor;
    if top <= bottom {
        top = unit.above(top.max(bottom));
    }
    // The top in bits can be infinite, so the end stops at the largest number.
    [ends[0], (top / unit.factor).min(f64::MAX)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal() -> NumberFormat<'static> {
        NumberFormat::default()
    }

    fn bytes(scale: Scale, bits: bool) -> NumberFormat<'static> {
        NumberFormat {
            unit: Some("bytes/s"),
            scale,
            bits,
            ..NumberFormat::default()
        }
    }

    const MI: f64 = 1024.0 * 1024.0;

    #[test]
    fn the_round_numbers_of_a_value_are_1_2_and_5_times_a_power_of_ten() {
        for (value, top) in [
            (0.9, 1.0),
            (1.0, 1.0),
            (1.1, 2.0),
            (2.0, 2.0),
            (2.1, 5.0),
            (5.0, 5.0),
            (5.1, 10.0),
            (63.0, 100.0),
            (101.0, 200.0),
            (4_300.0, 5_000.0),
        ] {
            assert_eq!(round_up(value, &decimal()), top, "The value is {value}.");
        }
    }

    #[test]
    fn two_digits_up_takes_the_smallest_number_above_zero() {
        // No power of 10 of the type lies below this number.
        for format in [decimal(), bytes(Scale::Iec, false)] {
            let end = two_digits_up(5e-324, &format);
            assert!(end.is_finite() && end > 0.0, "{end}");
        }
    }

    #[test]
    fn the_end_above_the_largest_percentile_is_the_largest_number() {
        // 1.2 times the value is not finite. 8 times the value is not finite.
        for format in [decimal(), bytes(Scale::Iec, false), bytes(Scale::Iec, true)] {
            let end = percentile_top(f64::MAX, PercentileRule::Band(None), &format);
            assert_eq!(end, f64::MAX);
            assert_eq!(two_digits_up(1.6e308, &format), f64::MAX);
        }
    }

    #[test]
    fn the_axis_of_the_largest_numbers_has_two_finite_ends() {
        let largest = f64::MAX;
        for format in [decimal(), bytes(Scale::Iec, false)] {
            assert_eq!(axis_ends([0.0, largest], &format), [0.0, largest]);
            assert_eq!(axis_ends([largest, largest], &format), [0.0, largest]);
            let [bottom, top] = axis_ends([-largest, -largest], &format);
            assert!(bottom == -largest && bottom < top && top < 0.0, "{top}");
        }
        // A count of bytes in bits writes 8 times the number, and 8 times this
        // number is not finite.
        let bits = bytes(Scale::Iec, true);
        assert_eq!(axis_ends([0.0, largest], &bits), [0.0, largest / 8.0]);
    }

    #[test]
    fn the_round_numbers_of_a_small_value_follow_the_powers_of_ten_below_1() {
        assert_eq!(round_up(0.03, &decimal()), 0.05);
        assert_eq!(round_up(0.02, &decimal()), 0.02);
    }

    #[test]
    fn a_count_of_bytes_on_the_iec_scale_takes_the_powers_of_2() {
        let format = bytes(Scale::Iec, false);
        for (value, top) in [
            (15.3 * MI, 16.0 * MI),
            (16.0 * MI, 16.0 * MI),
            (17.0 * MI, 32.0 * MI),
            (3.0, 4.0),
            (600.0, 1024.0),
            (1025.0, 2048.0),
        ] {
            assert_eq!(round_up(value, &format), top, "The value is {value}.");
        }
    }

    #[test]
    fn a_count_of_bytes_on_the_si_scale_takes_the_numbers_of_a_decimal_value() {
        let format = bytes(Scale::Si, false);
        assert_eq!(round_up(15.3e6, &format), 20e6);
    }

    #[test]
    fn a_count_of_bytes_in_bits_takes_the_round_number_of_the_bits() {
        // 3 bytes are 24 bits. The next round number of the bits is 32.
        assert_eq!(round_up(3.0, &bytes(Scale::Iec, true)), 4.0);
        // 3 bytes are 24 bits. The decimal scale takes 50 bits.
        assert_eq!(round_up(3.0, &bytes(Scale::Si, true)), 6.25);
    }

    #[test]
    fn percent_stops_at_100_for_data_that_does_not_pass_100() {
        let format = NumberFormat {
            unit: Some("percent"),
            ..NumberFormat::default()
        };
        assert_eq!(axis_ends([0.0, 63.0], &format), [0.0, 100.0]);
        assert_eq!(axis_ends([0.0, 100.0], &format), [0.0, 100.0]);
        assert_eq!(axis_ends([0.0, 101.0], &format), [0.0, 200.0]);
    }

    #[test]
    fn the_top_is_never_below_the_largest_value() {
        for value in [0.7, 1.0, 3.3, 7.0, 99.0, 1_234.0, 3.0e9] {
            for format in [decimal(), bytes(Scale::Iec, false), bytes(Scale::Iec, true)] {
                let [_, top] = axis_ends([0.0, value], &format);
                assert!(top >= value, "The top {top} is below {value}.");
            }
        }
    }

    #[test]
    fn data_that_stays_between_two_round_numbers_keeps_the_axis() {
        let format = bytes(Scale::Iec, false);
        let first = axis_ends([0.0, 9.0 * MI], &format);
        for peak in [9.1, 12.0, 15.9, 16.0] {
            assert_eq!(axis_ends([0.0, peak * MI], &format), first);
        }
        assert_ne!(axis_ends([0.0, 16.1 * MI], &format), first);
    }

    #[test]
    fn the_bottom_is_0_for_data_near_0() {
        assert_eq!(axis_ends([0.0, 80.0], &decimal())[0], 0.0);
        assert_eq!(axis_ends([3.0, 80.0], &decimal())[0], 0.0);
    }

    #[test]
    fn the_bottom_is_a_round_number_below_data_that_lies_far_from_0() {
        assert_eq!(axis_ends([53.0, 57.0], &decimal()), [50.0, 100.0]);
    }

    #[test]
    fn a_negative_value_takes_the_round_number_away_from_0() {
        assert_eq!(axis_ends([-3.0, 40.0], &decimal()), [-5.0, 50.0]);
        assert_eq!(axis_ends([-30.0, -3.0], &decimal()), [-50.0, -2.0]);
    }

    #[test]
    fn data_with_no_height_gets_an_axis_with_a_height() {
        assert_eq!(axis_ends([0.0, 0.0], &decimal()), [0.0, 1.0]);
        assert_eq!(axis_ends([5.0, 5.0], &decimal()), [0.0, 10.0]);
        assert_eq!(axis_ends([3.0, 3.0], &decimal()), [0.0, 10.0]);
    }

    /// Returns the whole numbers from 1 to `n`, in an order that is not
    /// sorted.
    fn one_to(n: u32) -> Vec<f64> {
        let mut values: Vec<f64> = (1..=n).map(f64::from).collect();
        values.reverse();
        values.swap(0, (n / 2) as usize);
        values
    }

    #[test]
    fn the_percentile_takes_the_value_on_the_line_between_the_two_nearest_ranks() {
        // Ten values: rank 0.9 * 9 = 8.1 lies between the values 9 and 10.
        let at = percentile(one_to(10), 90.0).expect("Ten values give the percentile 90.");
        assert!((at - 9.1).abs() < 1e-9, "The percentile 90 is {at}.");
        // Rank 0.5 * 9 = 4.5 lies between the values 5 and 6.
        let at = percentile(one_to(10), 50.0).expect("Ten values give the percentile 50.");
        assert!((at - 5.5).abs() < 1e-9, "The percentile 50 is {at}.");
        // A whole rank takes its own value: rank 0.75 * 100 = 75.
        let at = percentile(one_to(101), 75.0).expect("101 values give the percentile 75.");
        assert!((at - 76.0).abs() < 1e-9, "The percentile 75 is {at}.");
    }

    #[test]
    fn the_percentile_of_values_with_a_spike_lies_below_the_spike() {
        let mut values = vec![8.0; 39];
        values.push(1000.0);
        assert_eq!(percentile(values, 90.0), Some(8.0));
    }

    #[test]
    fn the_percentile_needs_one_whole_value_above_it() {
        assert_eq!(percentile(one_to(9), 90.0), None, "9 values are too few.");
        assert!(
            percentile(one_to(10), 90.0).is_some(),
            "10 values are enough."
        );
        assert_eq!(percentile(one_to(99), 99.0), None, "99 values are too few.");
        assert!(
            percentile(one_to(100), 99.0).is_some(),
            "100 values are enough."
        );
        assert_eq!(percentile(one_to(1), 50.0), None, "1 value is too few.");
        assert!(
            percentile(one_to(2), 50.0).is_some(),
            "2 values are enough."
        );
        assert!(
            percentile(one_to(1000), 99.9).is_some(),
            "1000 values are enough for the percentile 99.9."
        );
        assert_eq!(
            percentile(Vec::new(), 50.0),
            None,
            "An empty list gives no percentile."
        );
    }

    #[test]
    fn the_percentile_100_and_a_percent_outside_the_range_have_no_effect() {
        for percent in [100.0, 0.0, -5.0, 100.5, f64::NAN, f64::INFINITY] {
            assert_eq!(percentile(one_to(1000), percent), None, "{percent}");
        }
    }

    #[test]
    fn the_top_of_a_percentile_is_the_round_number_above_it_and_the_bottom_keeps_its_rule() {
        // The bottom of the data 3 to 80 is 0, as the axis of a chart with no
        // field states.
        assert_eq!(axis_ends([3.0, 80.0], &decimal()), [0.0, 100.0]);
        assert_eq!(
            percentile_ends([3.0, 80.0], 12.0, PercentileRule::Round, &decimal()),
            [0.0, 20.0]
        );
        // The pair of the smallest value and the percentile would give the
        // bottom 2, because 12 lies near 3.
        assert_eq!(axis_ends([3.0, 12.0], &decimal())[0], 2.0);
        // The bottom of data far from 0 is the bottom of the axis of a chart
        // with no field.
        assert_eq!(axis_ends([53.0, 400.0], &decimal()), [50.0, 500.0]);
        assert_eq!(
            percentile_ends([53.0, 400.0], 57.0, PercentileRule::Round, &decimal()),
            [50.0, 100.0]
        );
        assert_eq!(axis_ends([53.0, 57.0], &decimal()), [50.0, 100.0]);
        assert_eq!(
            percentile_ends([53.0, 57.0], 56.0, PercentileRule::Round, &decimal()),
            [50.0, 100.0]
        );
        // A count of bytes on the IEC scale takes the powers of 2.
        let format = bytes(Scale::Iec, false);
        assert_eq!(
            percentile_ends([0.0, 900.0 * MI], 15.3 * MI, PercentileRule::Round, &format),
            [0.0, 16.0 * MI]
        );
        // A count of bytes in bits takes the round number of the bits: 3 bytes
        // are 24 bits, and the decimal scale takes 50 bits.
        assert_eq!(
            percentile_ends(
                [0.0, 900.0],
                3.0,
                PercentileRule::Round,
                &bytes(Scale::Iec, true)
            ),
            [0.0, 4.0]
        );
        assert_eq!(
            percentile_ends(
                [0.0, 900.0],
                3.0,
                PercentileRule::Round,
                &bytes(Scale::Si, true)
            ),
            [0.0, 6.25]
        );
    }

    #[test]
    fn a_percentile_at_the_largest_value_gives_the_axis_of_a_chart_with_no_field() {
        for (data, at) in [([3.0, 80.0], 80.0), ([5.0, 5.0], 5.0), ([0.0, 63.0], 70.0)] {
            assert_eq!(
                percentile_ends(data, at, PercentileRule::Round, &decimal()),
                axis_ends(data, &decimal()),
                "{data:?} {at}"
            );
        }
    }

    #[test]
    fn a_top_of_a_percentile_on_the_bottom_takes_the_round_number_after_the_bottom() {
        // Nine values of ten are 0, so the percentile 90 is 0.
        assert_eq!(
            percentile_ends([0.0, 50.0], 0.0, PercentileRule::Round, &decimal()),
            [0.0, 1.0]
        );
    }

    const KI: f64 = 1024.0;

    /// Returns `true` when two numbers differ by less than one part in a
    /// million million.
    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * a.abs().max(b.abs())
    }

    #[test]
    fn two_significant_digits_round_the_number_that_the_label_writes() {
        let iec = bytes(Scale::Iec, false);
        // 519.6Ki takes the letter Ki, and two significant digits give 520Ki.
        assert_eq!(two_digits_up(519.6 * KI, &iec), 520.0 * KI);
        // 4156.8Ki bits are 4.06Mi bits. Two significant digits give 4.1Mi
        // bits.
        let end = two_digits_up(4156.8 * KI / 8.0, &bytes(Scale::Iec, true));
        assert!(near(end * 8.0, 4.1 * MI), "{} bits", end * 8.0);
        // The SI scale takes the letter K of 1000.
        assert_eq!(
            two_digits_up(532_000.0, &bytes(Scale::Si, false)),
            540_000.0
        );
        // A number with no unit takes the letters of the SI scale.
        assert_eq!(two_digits_up(105.3, &decimal()), 110.0);
        assert_eq!(two_digits_up(73.2, &decimal()), 74.0);
        assert_eq!(two_digits_up(60.0, &decimal()), 60.0);
        assert_eq!(two_digits_up(4_321.0, &decimal()), 4_400.0);
        // A number below 10 under a letter keeps one decimal place: 5.31Mi
        // takes 5.4Mi.
        assert!(near(two_digits_up(5.31 * MI, &iec), 5.4 * MI));
    }

    #[test]
    fn two_significant_digits_write_no_place_that_the_label_does_not_write() {
        let percent = NumberFormat {
            unit: Some("percent"),
            ..NumberFormat::default()
        };
        // A label of a share in percent writes a whole number, so 9.6 takes
        // 10.
        assert_eq!(two_digits_up(9.6, &percent), 10.0);
        // A label that states one decimal place keeps 9.6.
        let one_place = NumberFormat {
            decimals: Some(1),
            ..percent
        };
        assert!(near(two_digits_up(9.6, &one_place), 9.6));
        // A count of bytes below 1000 has no letter, and its label writes a
        // whole number: 7.2 takes 8.
        assert_eq!(two_digits_up(7.2, &bytes(Scale::Iec, false)), 8.0);
        // A count of seconds writes two places: 0.0123 takes 0.02.
        let seconds = NumberFormat {
            unit: Some("seconds"),
            ..NumberFormat::default()
        };
        assert!(near(two_digits_up(0.0123, &seconds), 0.02));
    }

    #[test]
    fn two_significant_digits_that_reach_the_next_letter_take_that_letter() {
        let iec = bytes(Scale::Iec, false);
        // 1010Ki is 0.99Mi, and the label writes one decimal place: 1Mi.
        assert_eq!(two_digits_up(1010.0 * KI, &iec), MI);
        // 994 bytes round up to 1000 bytes, which the label writes as 1Ki.
        // The second pass rounds again in the letter Ki, so the end is 1Ki.
        assert_eq!(two_digits_up(994.0, &iec), KI);
        assert_eq!(two_digits_up(994.0 * KI, &iec), MI);
        // On the SI scale, 995 rounds up to 1000, which the label writes as
        // 1K.
        assert_eq!(two_digits_up(995.0, &decimal()), 1000.0);
        // A value of 0 has no digit.
        assert_eq!(two_digits_up(0.0, &iec), 0.0);
    }

    #[test]
    fn the_end_of_a_chart_with_state_follows_the_four_rules_of_the_band() {
        let format = decimal();
        let band =
            |kept: Option<f64>, at: f64| percentile_top(at, PercentileRule::Band(kept), &format);
        // Rule 1: the first frame takes 1.2 times the percentile.
        assert_eq!(band(None, 50.0), 60.0);
        // Rule 4: a percentile from half the end to the end keeps the end.
        for at in [30.0, 45.0, 60.0] {
            assert_eq!(band(Some(60.0), at), 60.0, "{at}");
        }
        // Rule 2: a percentile above the end grows it at once.
        assert_eq!(band(Some(60.0), 61.0), 74.0);
        // Rule 3: a percentile below half the end shrinks it.
        assert_eq!(band(Some(60.0), 29.0), 35.0);
        // A chart with no state takes the round number above the percentile.
        assert_eq!(percentile_top(50.0, PercentileRule::Round, &format), 50.0);
        assert_eq!(percentile_top(61.0, PercentileRule::Round, &format), 100.0);
    }

    #[test]
    fn a_percentile_of_0_or_less_takes_the_round_end_under_the_band() {
        let format = decimal();
        for kept in [None, Some(60.0)] {
            assert_eq!(
                percentile_ends([0.0, 50.0], 0.0, PercentileRule::Band(kept), &format),
                [0.0, 1.0],
                "An idle side ends at 1, as ADR 0157 states."
            );
            assert_eq!(
                percentile_top(-4.0, PercentileRule::Band(kept), &format),
                percentile_top(-4.0, PercentileRule::Round, &format),
                "A negative percentile takes the round number nearer to 0."
            );
        }
    }
}
