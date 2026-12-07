//! The width of a number, planned before the data arrives.
//!
//! A panel gives each number a width that it plans from facts that are known
//! before the data arrives. The width never comes from the value that the
//! panel shows now, so the text around the number never moves while the
//! value changes. ADR 0161 in `docs/contributor/adr` records the principle.
//!
//! [`plan_number_width`] is the one place that plans the width of a number.
//! The label column of a chart reads it today. Other places that write a
//! number can read it too. The legend in the top border of a panel
//! (ADR 0159) and the header of a strip chart (ADR 0154) are two of them.

use ratatui_core::text::Line;

use crate::NumberFormat;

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
/// 3. [`Known::Format`] gives the widest text that the format can write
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
            .map(|number| Line::from(format.text(*number)).width())
            .max()
            .map_or(0, |width| u16::try_from(width).unwrap_or(u16::MAX)),
        Known::Format => format.widest_label(),
    }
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
