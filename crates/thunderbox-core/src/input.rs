//! The unit that the tool behind a query reports.

/// The texts that a target can state as its input unit.
///
/// The list holds ten texts that count bytes, and then ten texts that count
/// bits. Each text can also end in `/s`, which states a rate. `MB`, `MB/s`,
/// `Mbit`, and `Mbit/s` are examples.
pub const INPUT_UNITS: [&str; 20] = [
    "B", "kB", "KB", "MB", "GB", "TB", "KiB", "MiB", "GiB", "TiB", "bit", "kbit", "Kbit", "Mbit",
    "Gbit", "Tbit", "Kibit", "Mibit", "Gibit", "Tibit",
];

/// The number of bits in one byte.
///
/// A target that states a unit of bits uses this factor to write the number in
/// bytes. A panel that shows bits uses the same factor to write the number
/// again in bits, and to read a limit of the dashboard file.
pub const BITS_IN_A_BYTE: f64 = 8.0;

/// The unit that the tool behind a query reports.
///
/// A target states this unit in its `input` field. The unit can count bytes or
/// bits. The runtime multiplies each number of the answer by
/// [`InputUnit::factor`], so that the number holds bytes. The panels then
/// choose the letter of the scale, as for any other count of bytes. A panel
/// writes bits only when its field `bits` asks for them. ADR 0098, ADR 0099,
/// and ADR 0100 in `docs/contributor/adr` state the rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InputUnit {
    /// The number of bytes in one of this unit.
    factor: f64,
    /// States whether the unit counts bytes for each second.
    per_second: bool,
}

impl InputUnit {
    /// Reads the text of an input unit.
    ///
    /// The method returns `None` for a text that [`INPUT_UNITS`] does not
    /// hold, with or without the suffix `/s`. The match is exact, so `mb`
    /// returns `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let (name, per_second) = match text.strip_suffix("/s") {
            Some(name) => (name, true),
            None => (text, false),
        };
        let factor = match name {
            "B" => 1.0,
            "kB" | "KB" => 1e3,
            "MB" => 1e6,
            "GB" => 1e9,
            "TB" => 1e12,
            "KiB" => 1024.0,
            "MiB" => 1024.0 * 1024.0,
            "GiB" => 1024.0 * 1024.0 * 1024.0,
            "TiB" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
            "bit" => 1.0 / BITS_IN_A_BYTE,
            "kbit" | "Kbit" => 1e3 / BITS_IN_A_BYTE,
            "Mbit" => 1e6 / BITS_IN_A_BYTE,
            "Gbit" => 1e9 / BITS_IN_A_BYTE,
            "Tbit" => 1e12 / BITS_IN_A_BYTE,
            "Kibit" => 1024.0 / BITS_IN_A_BYTE,
            "Mibit" => 1024.0 * 1024.0 / BITS_IN_A_BYTE,
            "Gibit" => 1024.0 * 1024.0 * 1024.0 / BITS_IN_A_BYTE,
            "Tibit" => 1024.0 * 1024.0 * 1024.0 * 1024.0 / BITS_IN_A_BYTE,
            _ => return None,
        };
        Some(Self { factor, per_second })
    }

    /// Returns the number of bytes in one of this unit.
    pub fn factor(self) -> f64 {
        self.factor
    }

    /// Returns the name of the unit that the converted column holds.
    ///
    /// The name is `bytes/s` for a rate, and `bytes` for every other unit.
    pub fn unit(self) -> &'static str {
        if self.per_second { "bytes/s" } else { "bytes" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_reads_the_factor_of_each_input_unit() {
        let want = [
            ("B", 1.0),
            ("kB", 1e3),
            ("KB", 1e3),
            ("MB", 1e6),
            ("GB", 1e9),
            ("TB", 1e12),
            ("KiB", 1024.0),
            ("MiB", 1_048_576.0),
            ("GiB", 1_073_741_824.0),
            ("TiB", 1_099_511_627_776.0),
            ("bit", 0.125),
            ("kbit", 125.0),
            ("Kbit", 125.0),
            ("Mbit", 125_000.0),
            ("Gbit", 125_000_000.0),
            ("Tbit", 125_000_000_000.0),
            ("Kibit", 128.0),
            ("Mibit", 131_072.0),
            ("Gibit", 134_217_728.0),
            ("Tibit", 137_438_953_472.0),
        ];
        for (text, factor) in want {
            let unit = InputUnit::parse(text).unwrap_or_else(|| panic!("{text} is a unit."));
            assert_eq!(unit.factor(), factor, "{text}");
            assert_eq!(unit.unit(), "bytes", "{text}");
        }
    }

    #[test]
    fn parse_reads_a_rate_with_the_suffix_s() {
        for text in INPUT_UNITS {
            let plain = InputUnit::parse(text).unwrap();
            let rate = InputUnit::parse(&format!("{text}/s")).unwrap();
            assert_eq!(rate.factor(), plain.factor(), "{text}/s");
            assert_eq!(rate.unit(), "bytes/s", "{text}/s");
        }
    }

    #[test]
    fn a_rate_in_megabits_is_one_eighth_of_a_rate_in_megabytes() {
        let bits = InputUnit::parse("Mbit/s").unwrap();
        let bytes = InputUnit::parse("MB/s").unwrap();
        assert_eq!(bits.factor() * 8.0, bytes.factor(), "Mbit/s against MB/s");
        assert_eq!(bits.unit(), "bytes/s");
    }

    #[test]
    fn input_units_holds_twenty_texts_and_the_ten_bit_texts_come_last() {
        assert_eq!(INPUT_UNITS.len(), 20);
        assert_eq!(
            INPUT_UNITS[10..],
            [
                "bit", "kbit", "Kbit", "Mbit", "Gbit", "Tbit", "Kibit", "Mibit", "Gibit", "Tibit"
            ]
        );
    }

    #[test]
    fn parse_returns_none_for_a_text_that_no_rule_knows() {
        for text in [
            "", "b", "mb", "Kb", "kb", "KIB", "kiB", "MiB/", "/s", "B/S", "bytes", "MB/s/s", " MB",
            "MB ", "PB", "PiB", "Mb", "Gb", "Mbps", "mbit", "MBIT", "bits", "Bit", "Pbit", "Pibit",
        ] {
            assert!(InputUnit::parse(text).is_none(), "{text:?}");
        }
    }
}
