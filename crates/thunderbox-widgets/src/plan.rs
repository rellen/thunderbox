//! The width of a number, planned before the data arrives.
//!
//! A panel gives each number a width that it plans from facts that are known
//! before the data arrives. The width never comes from the value that the
//! panel shows now, so the text around the number never moves while the
//! value changes. ADR 0161 in `docs/contributor/adr` records the principle.
//!
//! [`plan_number_width`] is the one place that plans the width of a number.
//! The label column of a chart reads it. Two more places read it: the values
//! of the legend in the top border of a panel (ADR 0159), and the values of
//! the header of a strip chart (ADR 0154). [`fit_number`] writes each of those
//! values in its planned width. ADR 0166 records that rule.

use crate::panel::cells_of;
use crate::{MISSING, NumberFormat};

/// What a panel knows about its numbers before the data arrives.
///
/// The variants stand in the order of the rules of ADR 0161. A caller passes
/// the first variant that it knows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Known<'a> {
    /// A width in cells that the dashboard file or a caller states. The
    /// field `label_width` of a panel is such a width.
    Stated(u16),
    /// The numbers that the panel writes, when each of them is known before
    /// the data arrives. The caller passes the numbers in the unit of the
    /// data, as the frames hold them, and the format writes each one.
    ///
    /// The label column of a chart passes the bottom, the middle, and the top
    /// of an axis whose two ends are known: a stated `min` and `max`, or a
    /// declared largest value and a known bottom. A diverging chart passes the
    /// end of each side and 0.
    Numbers(&'a [f64]),
    /// The two ends of the range of the numbers that the panel writes, when
    /// each end is known before the data arrives. The panel can write any
    /// number between the two ends, and not only the ends. The caller passes
    /// the ends in the unit of the data, as the frames hold them.
    ///
    /// The legend in the top border of a panel passes the range of the values
    /// of its chart. The header of a strip chart does too (ADR 0166 in
    /// `docs/contributor/adr`).
    Range(f64, f64),
    /// No fact beyond the format of the number.
    Format,
}

/// Returns the width in cells that a number takes, planned before the data
/// arrives.
///
/// The argument `format` is the format of the number, as
/// [`crate::PanelOptions::format_for`] returns it. The argument `known` holds
/// the facts that the caller knows. The function applies the rule of the
/// variant:
///
/// 1. [`Known::Stated`] gives the stated width.
/// 2. [`Known::Numbers`] gives the width of the widest text that the format
///    writes for those numbers. A list with no number gives 0.
/// 3. [`Known::Range`] gives the width of the widest text that the format
///    writes for any number from one end to the other. [`widest_in_range`]
///    states the rule. A range with an end that is not finite gives the width
///    of [`Known::Format`].
/// 4. [`Known::Format`] gives the widest text that the format can write
///    ([`NumberFormat::widest_label`]).
///
/// The function reads no value of the data, so the width stays the same while
/// the data changes. A number whose text is wider than the width shows the
/// symbol [`crate::MISSING`] in place of its text. No panel cuts a number
/// (ADR 0065 in `docs/contributor/adr`). The caller holds that rule.
pub(crate) fn plan_number_width(format: &NumberFormat<'_>, known: Known<'_>) -> u16 {
    match known {
        Known::Stated(width) => width,
        Known::Numbers(numbers) => numbers
            .iter()
            .map(|number| cells_of(&format.text(*number)))
            .max()
            .map_or(0, |width| u16::try_from(width).unwrap_or(u16::MAX)),
        Known::Range(low, high) => widest_in_range(format, low, high),
        Known::Format => format.widest_label(),
    }
}

/// Returns the width of the widest text that `format` writes for a number
/// from `low` to `high`. The ends can stand in either order.
///
/// The function writes a short list of numbers with [`NumberFormat::text`],
/// and it returns the width of the widest text. The list holds each of these
/// numbers that lies inside the range, and no other number:
///
/// 1. the two ends;
/// 2. for each letter of the scale, each count of whole digits, and each
///    count of decimal places, the largest number that writes every digit:
///    `9`, `9.9`, `99.9`, and `999`, with no letter, with `Ki`, with `Mi`,
///    and with each other letter;
/// 3. for each letter and each count of places, the number one step of the
///    last place below the top end: `15.9Gi` below `16Gi`.
///
/// The counts of places are 0, 1, and 2. A format that chooses its own
/// places writes one of those counts, and it removes each 0 at the end. A
/// format that states its places writes each of them, so the width of its text
/// follows the count of whole digits alone.
///
/// Inside one letter, one count of whole digits, and one count of places, a
/// number that writes each digit as `9` writes the widest text. The format
/// removes no 0 at the end of such a text. Each such part of the range either
/// holds its largest number (step 2), or it holds the top end. In the second
/// case the list holds the top end and the number one step below it (steps 1
/// and 3). The last digit of one of them is not 0. A range that is
/// narrower than one step holds the texts of its two ends alone (step 1).
///
/// A number below 0 writes the sign and then the text of its size. The
/// function therefore measures the sizes of the part below 0, and it writes
/// each of them with the sign. A range with an end that is not finite gives
/// [`NumberFormat::widest_label`]. ADR 0166 in `docs/contributor/adr` records
/// the rule.
fn widest_in_range(format: &NumberFormat<'_>, low: f64, high: f64) -> u16 {
    if !low.is_finite() || !high.is_finite() {
        return format.widest_label();
    }
    let (low, high) = (low.min(high), low.max(high));
    let mut numbers = Vec::new();
    if high >= 0.0 {
        numbers.extend(sizes_to_write(format, low.max(0.0), high));
    }
    if low < 0.0 {
        let sizes = sizes_to_write(format, (-high).max(0.0), -low);
        numbers.extend(sizes.into_iter().map(|size| -size));
    }
    numbers
        .iter()
        .map(|number| cells_of(&format.text(*number)))
        .max()
        .map_or(0, |width| u16::try_from(width).unwrap_or(u16::MAX))
}

/// Returns the sizes from `low` to `high` that [`widest_in_range`] writes.
/// Both ends are 0 or more, and `low` is not more than `high`.
fn sizes_to_write(format: &NumberFormat<'_>, low: f64, high: f64) -> Vec<f64> {
    let (factor, letters) = format.letters();
    let places = [0, 1, 2];
    let mut sizes = vec![low, high];
    for letter in letters {
        // The size of one unit of this letter, in the unit of the data.
        let unit = letter / factor;
        let top = high / unit;
        // The count of whole digits of the top end at this letter. The top of a
        // count of bits can be infinite.
        let digits = if top >= 1.0 {
            (top.log10().floor() as i32).saturating_add(1)
        } else {
            1
        };
        for place in places {
            let last = 10_f64.powi(-place);
            for whole in 1..=digits.min(f64::MAX_10_EXP) {
                sizes.push((10_f64.powi(whole) - last) * unit);
            }
            sizes.push(high - last * unit);
        }
    }
    sizes.retain(|size| (low..=high).contains(size));
    sizes
}

/// Returns the text of a number in a field of `width` cells, with spaces at
/// its left.
///
/// A text of `width` cells or fewer takes spaces at its left, so it ends at
/// the last cell of the field. A text that is wider than `width` shows the
/// symbol [`MISSING`] in its place, with spaces at its left. No panel cuts a
/// number (ADR 0065 in `docs/contributor/adr`). A field of 0 cells holds no
/// symbol, so such a text is empty. An empty text holds no number, and it
/// gives `width` spaces.
///
/// The legend in the top border of a panel writes each value with this
/// function, and so does the header of a strip chart. The width comes from
/// [`plan_number_width`] (ADR 0166 in `docs/contributor/adr`).
pub(crate) fn fit_number(text: &str, width: u16) -> String {
    let width = usize::from(width);
    let shown = if cells_of(text) <= width {
        text
    } else if width > 0 {
        MISSING
    } else {
        ""
    };
    format!("{}{shown}", " ".repeat(width - cells_of(shown)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::Scale;

    /// One gibibyte.
    const GI: f64 = 1024.0 * 1024.0 * 1024.0;

    /// Returns the format of a count of bytes in the short form.
    fn short_bytes() -> NumberFormat<'static> {
        NumberFormat {
            unit: Some("bytes"),
            short: true,
            ..NumberFormat::default()
        }
    }

    #[test]
    fn the_width_of_a_range_up_to_the_largest_number_holds_a_count_of_bits() {
        let format = NumberFormat {
            unit: Some("bytes"),
            bits: true,
            ..NumberFormat::default()
        };
        let width = plan_number_width(&format, Known::Range(0.0, f64::MAX));
        assert!(
            usize::from(width) >= cells_of(&format.text(1e300)),
            "{width}"
        );
    }

    #[test]
    fn a_stated_width_wins_over_each_other_fact() {
        let format = short_bytes();
        assert_eq!(plan_number_width(&format, Known::Stated(9)), 9);
        assert_eq!(plan_number_width(&format, Known::Stated(1)), 1);
    }

    #[test]
    fn known_numbers_give_the_width_of_their_widest_text() {
        let format = short_bytes();
        // The texts are `0`, `8Gi`, and `16Gi`.
        let numbers = [0.0, 8.0 * GI, 16.0 * GI];
        assert_eq!(plan_number_width(&format, Known::Numbers(&numbers)), 4);
        let percent = NumberFormat {
            unit: Some("percent"),
            ..NumberFormat::default()
        };
        // The texts are `0%`, `25%`, and `50%`.
        let numbers = [0.0, 25.0, 50.0];
        assert_eq!(plan_number_width(&percent, Known::Numbers(&numbers)), 3);
        assert_eq!(plan_number_width(&percent, Known::Numbers(&[])), 0);
    }

    /// The format writes each number in the unit of the screen. A count of
    /// bytes that the screen shows in bits takes the text of the bits.
    #[test]
    fn known_numbers_take_the_text_of_the_format() {
        let bits = NumberFormat {
            bits: true,
            ..short_bytes()
        };
        // 16 gibibytes are 128 gibibits: `128Gib`.
        assert_eq!(plan_number_width(&bits, Known::Numbers(&[16.0 * GI])), 6);
        let si = NumberFormat {
            scale: Scale::Si,
            ..short_bytes()
        };
        // 16 gibibytes are 17.2 gigabytes: `17.2G`.
        assert_eq!(plan_number_width(&si, Known::Numbers(&[16.0 * GI])), 5);
    }

    /// A rate with no decimal place plans the 7 cells of `999Ki/s`. The
    /// automatic form plans the 9 cells of `999.9Mi/s`. ADR 0173 in
    /// `docs/contributor/adr` records the rule.
    #[test]
    fn a_rate_with_no_decimal_place_plans_the_width_of_three_digits() {
        let automatic = NumberFormat {
            unit: Some("bytes/s"),
            short: true,
            ..NumberFormat::default()
        };
        let whole = NumberFormat {
            decimals: Some(0),
            ..automatic
        };
        assert_eq!(plan_number_width(&automatic, Known::Format), 9);
        assert_eq!(plan_number_width(&whole, Known::Format), 7);
        // The range of a rate gives the same width, for a range that holds a
        // value of three digits.
        assert_eq!(range(&whole, 0.0, 2.0 * GI), 7);
    }

    /// Returns the format of the unit `unit`, with no other field.
    fn of_unit(unit: &'static str) -> NumberFormat<'static> {
        NumberFormat {
            unit: Some(unit),
            ..NumberFormat::default()
        }
    }

    /// Returns the planned width of the range from `low` to `high`.
    fn range(format: &NumberFormat<'_>, low: f64, high: f64) -> u16 {
        plan_number_width(format, Known::Range(low, high))
    }

    #[test]
    fn a_range_of_percent_gives_the_widest_text_between_its_ends() {
        let percent = of_unit("percent");
        // The texts `100%`, `50%`, and `9%` are the widest of each range.
        assert_eq!(range(&percent, 0.0, 100.0), 4);
        assert_eq!(range(&percent, 0.0, 50.0), 3);
        assert_eq!(range(&percent, 0.0, 9.4), 2);
        // The top end 9.6 writes `10%`.
        assert_eq!(range(&percent, 0.0, 9.6), 3);
        let places = NumberFormat {
            decimals: Some(1),
            ..percent
        };
        assert_eq!(range(&places, 0.0, 100.0), 6, "100.0%");
        assert_eq!(range(&places, 0.0, 99.9), 5, "99.9%");
    }

    #[test]
    fn a_range_of_bytes_on_the_iec_scale_counts_the_widest_text_below_each_letter() {
        let short = short_bytes();
        // `99.9Mi` and `15.9Gi` hold 6 cells, and the top end `16Gi` holds 4.
        assert_eq!(range(&short, 0.0, 16.0 * GI), 6);
        // `99.9Mi` lies below the top end `1Gi`, and neither end writes it.
        assert_eq!(range(&short, 0.0, GI), 6);
        // `1.5Gi` lies between `1Gi` and `2Gi`.
        assert_eq!(range(&short, GI, 2.0 * GI), 5);
        // The format writes 1000 bytes as `1Ki`, so `999` is the widest text.
        assert_eq!(range(&short, 0.0, 1000.0), 3);
        let long = NumberFormat {
            short: false,
            ..short
        };
        assert_eq!(range(&long, 0.0, 16.0 * GI), 7, "15.9GiB");
        let places = NumberFormat {
            decimals: Some(3),
            ..short
        };
        assert_eq!(range(&places, 0.0, 16.0 * GI), 9, "999.999Mi");
    }

    #[test]
    fn a_range_of_bytes_on_the_si_scale_counts_the_widest_text_below_each_letter() {
        let si = NumberFormat {
            scale: Scale::Si,
            ..short_bytes()
        };
        // `99.9M` and `15.9G` hold 5 cells.
        assert_eq!(range(&si, 0.0, 16e9), 5);
        // `1.5G` lies between `1G` and `2G`.
        assert_eq!(range(&si, 1e9, 2e9), 4);
    }

    #[test]
    fn a_range_of_bytes_in_bits_counts_the_text_of_the_bits() {
        let rate = NumberFormat {
            unit: Some("bytes/s"),
            short: true,
            bits: true,
            scale: Scale::Si,
            ..NumberFormat::default()
        };
        // 125 million bytes are 1000 million bits. `99.9Mb/s` holds 8 cells.
        assert_eq!(range(&rate, 0.0, 125e6), 8);
        let iec = NumberFormat {
            bits: true,
            ..short_bytes()
        };
        // 16 mebibytes are 128 mebibits. `99.9Mib` holds 7 cells.
        assert_eq!(range(&iec, 0.0, 16.0 * 1024.0 * 1024.0), 7);
        // 99 kibibits are 99 times 128 bytes. A rate from 99 to 120 kibibits
        // each second writes `99.5Kib/s`, of 9 cells, inside the range. The
        // two ends write `99Kib/s` and `120Kib/s`. The rule finds `99.9Kib/s`
        // only when it counts the factor of the bits.
        let rate = NumberFormat {
            unit: Some("bytes/s"),
            ..iec
        };
        assert_eq!(range(&rate, 99.0 * 128.0, 120.0 * 128.0), 9);
    }

    #[test]
    fn a_range_that_holds_negative_values_counts_the_sign() {
        let percent = of_unit("percent");
        assert_eq!(range(&percent, -50.0, 50.0), 4, "-50%");
        assert_eq!(range(&percent, -5.0, -1.0), 3, "-5%");
        assert_eq!(range(&percent, -1.0, 100.0), 4, "100%");
        assert_eq!(range(&short_bytes(), -16.0 * GI, 16.0 * GI), 7, "-15.9Gi");
    }

    #[test]
    fn a_range_of_seconds_and_of_a_number_with_no_unit_follows_the_places_of_the_format() {
        // A number of seconds holds 2 places: `59.99s`.
        assert_eq!(range(&of_unit("seconds"), 0.0, 60.0), 6);
        // The degree sign takes one cell: `100°C`.
        assert_eq!(range(&of_unit("celsius"), 40.0, 100.0), 5);
        // A number with no unit takes the letters of the SI scale: `1.5K`.
        assert_eq!(range(&NumberFormat::default(), 0.0, 1500.0), 4);
    }

    /// The width of a duration grows with the count of the digits of the
    /// hours. The plan finds the widest text of the range through the sizes 1
    /// and 3600 of [`NumberFormat::letters`].
    #[test]
    fn a_range_of_durations_follows_the_digits_of_the_hours() {
        let duration = of_unit("duration");
        assert_eq!(range(&duration, 0.0, 400.0), 7, "0:06:40");
        assert_eq!(range(&duration, 0.0, 40_000.0), 8, "11:06:40");
        assert_eq!(
            range(&duration, 0.0, 400_000.0),
            9,
            "99:00:00 and 111:06:40"
        );
        assert_eq!(range(&duration, 0.0, 7_200_000.0), 9, "999:00:00");
        assert_eq!(range(&duration, 3_600_000.0, 36_000_000.0), 6, "10000h");
        assert_eq!(range(&duration, -400.0, 0.0), 8, "-0:06:39");
    }

    #[test]
    fn the_ends_of_a_range_can_stand_in_either_order() {
        let percent = of_unit("percent");
        assert_eq!(range(&percent, 100.0, 0.0), range(&percent, 0.0, 100.0));
        assert_eq!(range(&percent, 7.0, 7.0), 2, "7%");
    }

    #[test]
    fn a_range_with_an_end_that_is_not_finite_gives_the_widest_text_of_the_format() {
        let format = short_bytes();
        let widest = plan_number_width(&format, Known::Format);
        assert_eq!(range(&format, 0.0, f64::INFINITY), widest);
        assert_eq!(range(&format, f64::NAN, GI), widest);
    }

    /// Returns a number from 0 to 1 for each step of a fixed sequence. The
    /// sequence is the same on each run.
    fn fractions(count: usize) -> impl Iterator<Item = f64> {
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        (0..count).map(move |_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 11) as f64 / (1_u64 << 53) as f64
        })
    }

    /// The planned width of a range holds the text of each value inside it.
    /// The test reads many values of each range, in many formats, and none of
    /// them writes a wider text than the plan.
    #[test]
    fn no_value_inside_a_range_writes_a_text_wider_than_the_plan() {
        let formats = [
            of_unit("percent"),
            NumberFormat {
                decimals: Some(1),
                ..of_unit("percent")
            },
            of_unit("seconds"),
            of_unit("celsius"),
            short_bytes(),
            NumberFormat {
                short: false,
                ..short_bytes()
            },
            NumberFormat {
                scale: Scale::Si,
                ..short_bytes()
            },
            NumberFormat {
                decimals: Some(2),
                ..short_bytes()
            },
            NumberFormat {
                decimals: Some(3),
                ..short_bytes()
            },
            NumberFormat {
                decimals: Some(0),
                ..short_bytes()
            },
            NumberFormat {
                unit: Some("bytes/s"),
                bits: true,
                ..short_bytes()
            },
            NumberFormat {
                unit: Some("bytes/s"),
                bits: true,
                scale: Scale::Si,
                ..NumberFormat::default()
            },
            NumberFormat::default(),
            NumberFormat {
                decimals: Some(2),
                ..NumberFormat::default()
            },
        ];
        let ranges = [
            (0.0, 100.0),
            (0.0, 9.6),
            (0.0, GI),
            (0.0, 16.0 * GI),
            (GI, 2.0 * GI),
            (-50.0, 50.0),
            (-16.0 * GI, 16.0 * GI),
            (0.0, 125e6),
            (3.3, 7.7),
            (0.0, 1e18),
            (0.0, 1023.0),
            (999.0, 1025.0),
            (0.001, 0.05),
            (-1e6, -1e3),
        ];
        // The test reads the fixed ranges, and then 300 ranges that the
        // sequence of [`fractions`] gives. Each such range has a top end from 1
        // to 10 to the power 12, and a low end below it.
        let mut picks = fractions(3 * 300);
        let random: Vec<(f64, f64)> = (0..300)
            .map(|_| {
                let mut next = || picks.next().unwrap_or(0.5);
                let top = 10_f64.powf(12.0 * next());
                let low = top * next();
                (low, low + (top - low) * next())
            })
            .collect();
        for format in &formats {
            for (index, (low, high)) in ranges.into_iter().chain(random.iter().copied()).enumerate()
            {
                let plan = usize::from(range(format, low, high));
                // The test reads more values of each fixed range.
                let count = if index < ranges.len() { 2000 } else { 200 };
                let even = fractions(count).map(|f| low + (high - low) * f);
                // A wide range holds most of its values near the top end, so the
                // test also reads values spread over each power of ten.
                let spread = fractions(count).map(|f| {
                    let top = high.abs().max(low.abs()).max(1.0);
                    let size = top.powf(f).min(top);
                    if low < 0.0 && f < 0.5 { -size } else { size }
                });
                for value in even.chain(spread).filter(|v| (low..=high).contains(v)) {
                    let text = format.text(value);
                    assert!(
                        cells_of(&text) <= plan,
                        "{format:?} from {low} to {high}: {value} writes {text:?}, wider than {plan}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_number_takes_spaces_at_its_left_up_to_its_planned_width() {
        assert_eq!(fit_number("5%", 4), "  5%");
        assert_eq!(fit_number("12%", 4), " 12%");
        assert_eq!(fit_number("100%", 4), "100%");
        // The degree sign takes one cell.
        assert_eq!(fit_number("49°C", 5), " 49°C");
    }

    #[test]
    fn a_number_wider_than_its_planned_width_shows_the_missing_symbol() {
        assert_eq!(fit_number("1000%", 4), format!("   {MISSING}"));
        assert_eq!(fit_number("1000%", 1), MISSING);
        assert_eq!(fit_number("1000%", 0), "");
    }

    #[test]
    fn a_text_with_no_number_gives_the_planned_width_in_spaces() {
        assert_eq!(fit_number("", 4), "    ");
        assert_eq!(fit_number("", 0), "");
    }

    #[test]
    fn no_known_fact_gives_the_widest_text_of_the_format() {
        assert_eq!(plan_number_width(&short_bytes(), Known::Format), 7);
        let percent = NumberFormat {
            unit: Some("percent"),
            ..NumberFormat::default()
        };
        assert_eq!(plan_number_width(&percent, Known::Format), 4);
    }
}
