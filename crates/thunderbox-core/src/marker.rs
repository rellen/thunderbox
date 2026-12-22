//! The glyph that a chart uses to draw a point.
//!
//! The dashboard file states a marker in the field `marker`, so this crate
//! holds the type. The crate `thunderbox-widgets` draws with the type, and it
//! exports the type again.

use serde::{Deserialize, Serialize};

/// The set of glyphs that a chart uses to draw a point.
///
/// A terminal cell holds one character. Some characters divide the cell into
/// smaller parts. A chart that uses such a character can therefore draw more
/// points than the terminal has cells. This crate calls each such part a
/// sub-cell.
///
/// Braille is the default value, because more fonts hold the braille
/// characters than hold any other set. The octant characters look better, but
/// fewer fonts hold them.
///
/// The dashboard file writes a marker as a text: `braille`, `octant`,
/// `half block`, `block`, `line`, or `heavy line`. ADR 0138 in
/// `docs/contributor/adr` states the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Marker {
    /// The Unicode Braille Patterns characters. Each cell holds 2 sub-cells
    /// across and 4 sub-cells down. More fonts hold these characters than hold
    /// any other set.
    #[default]
    #[serde(rename = "braille")]
    Braille,
    /// The Unicode octant characters. Each cell holds 2 sub-cells across and 4
    /// sub-cells down, and no space separates one cell from the next. Unicode
    /// added these characters recently, so fewer fonts hold them.
    #[serde(rename = "octant")]
    Octant,
    /// The Unicode half block characters. Each cell holds 1 sub-cell across and
    /// 2 sub-cells down. Every font holds these characters.
    #[serde(rename = "half block")]
    HalfBlock,
    /// The Unicode full block character. Each cell holds one point. A plain
    /// terminal can always show this character.
    #[serde(rename = "block")]
    Block,
    /// The arc line. A chart draws its line with the box drawing characters
    /// `─`, `│`, `╭`, `╮`, `╯`, and `╰`. Each cell holds one point. A chart that
    /// holds two series or more draws no fill, and the later series wins each
    /// cell that two series share (ADR 0123 in `docs/contributor/adr`). A
    /// stacked chart draws with braille in place of this marker
    /// ([`Marker::for_chart`]).
    #[serde(rename = "line")]
    Line,
    /// The heavy line. A chart draws its line with the box drawing characters
    /// `━`, `┃`, `┏`, `┓`, `┛`, and `┗`. The rules of [`Marker::Line`] apply.
    #[serde(rename = "heavy line")]
    HeavyLine,
}

impl Marker {
    /// Returns the number of sub-cells across one terminal cell.
    ///
    /// The function [`crate::max_data_points`] uses this number to decide how
    /// many points a panel asks for.
    pub fn horizontal_subcells(self) -> u16 {
        match self {
            Self::Braille | Self::Octant => 2,
            Self::HalfBlock | Self::Block | Self::Line | Self::HeavyLine => 1,
        }
    }

    /// Returns the number of sub-cells down one terminal cell.
    pub fn vertical_subcells(self) -> u16 {
        match self {
            Self::Braille | Self::Octant => 4,
            Self::HalfBlock => 2,
            Self::Block | Self::Line | Self::HeavyLine => 1,
        }
    }

    /// Returns `true` for a marker that draws a chart as a line of box drawing
    /// characters, which are [`Marker::Line`] and [`Marker::HeavyLine`].
    pub fn is_line(self) -> bool {
        matches!(self, Self::Line | Self::HeavyLine)
    }

    /// Returns the marker that a chart draws with, when the chart gets this
    /// marker.
    ///
    /// The argument `stacks` states whether the chart stacks its series. One
    /// row of a line marker holds one level. The edges of two bands of a stack
    /// can therefore share a row, and one band then does not show. For this
    /// reason, a stacked chart draws with [`Marker::Braille`] in place of a line
    /// marker. Each other chart keeps its marker, and each other marker stays
    /// the same for a stacked chart. ADR 0210 in `docs/contributor/adr` records
    /// the rule.
    ///
    /// The code that draws a chart, and the code that asks a data source for
    /// the points of a chart, both read this method.
    pub fn for_chart(self, stacks: bool) -> Self {
        if stacks && self.is_line() {
            Self::Braille
        } else {
            self
        }
    }

    /// Returns the next marker in the order of the marker key.
    ///
    /// The order is braille, octant, half block, block, line, heavy line, and
    /// then braille again. The key `m` of the program thunderbox follows it.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Marker;
    ///
    /// assert_eq!(Marker::Block.next(), Marker::Line);
    /// assert_eq!(Marker::Line.next(), Marker::HeavyLine);
    /// assert_eq!(Marker::HeavyLine.next(), Marker::Braille);
    /// ```
    pub fn next(self) -> Self {
        match self {
            Self::Braille => Self::Octant,
            Self::Octant => Self::HalfBlock,
            Self::HalfBlock => Self::Block,
            Self::Block => Self::Line,
            Self::Line => Self::HeavyLine,
            Self::HeavyLine => Self::Braille,
        }
    }
}

impl std::str::FromStr for Marker {
    type Err = crate::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "braille" => Ok(Self::Braille),
            "octant" => Ok(Self::Octant),
            "halfblock" | "half_block" | "half block" => Ok(Self::HalfBlock),
            "block" | "tty" => Ok(Self::Block),
            "line" => Ok(Self::Line),
            "heavyline" | "heavy_line" | "heavy line" | "heavy" => Ok(Self::HeavyLine),
            other => Err(crate::Error::Dashboard(format!(
                "unknown marker {other:?}; expected braille, octant, halfblock, block, line or heavyline"
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braille_and_octant_divide_a_cell_in_the_same_way() {
        assert_eq!(Marker::Braille.horizontal_subcells(), 2);
        assert_eq!(Marker::Octant.horizontal_subcells(), 2);
        assert_eq!(Marker::Braille.vertical_subcells(), 4);
        assert_eq!(Marker::Octant.vertical_subcells(), 4);
    }

    #[test]
    fn block_gives_one_point_for_each_cell() {
        assert_eq!(Marker::Block.horizontal_subcells(), 1);
        assert_eq!(Marker::Block.vertical_subcells(), 1);
    }

    #[test]
    fn from_str_reads_each_name_and_the_name_tty() {
        assert_eq!("braille".parse::<Marker>().unwrap(), Marker::Braille);
        assert_eq!("OCTANT".parse::<Marker>().unwrap(), Marker::Octant);
        assert_eq!("tty".parse::<Marker>().unwrap(), Marker::Block);
        assert!("swirly".parse::<Marker>().is_err());
    }

    #[test]
    fn from_str_reads_the_names_of_the_two_line_markers() {
        assert_eq!("line".parse::<Marker>().unwrap(), Marker::Line);
        assert_eq!("heavyline".parse::<Marker>().unwrap(), Marker::HeavyLine);
        assert_eq!("heavy_line".parse::<Marker>().unwrap(), Marker::HeavyLine);
        assert_eq!("Heavy Line".parse::<Marker>().unwrap(), Marker::HeavyLine);
    }

    #[test]
    fn from_str_reads_the_text_half_block_of_the_file() {
        assert_eq!("half block".parse::<Marker>().unwrap(), Marker::HalfBlock);
        assert_eq!("halfblock".parse::<Marker>().unwrap(), Marker::HalfBlock);
    }

    #[test]
    fn a_line_marker_holds_one_point_in_each_cell() {
        for marker in [Marker::Line, Marker::HeavyLine] {
            assert!(marker.is_line());
            assert_eq!(marker.horizontal_subcells(), 1);
            assert_eq!(marker.vertical_subcells(), 1);
        }
        assert!(!Marker::Block.is_line());
    }

    #[test]
    fn the_marker_key_visits_each_marker_once_and_then_returns() {
        let mut marker = Marker::Braille;
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(marker);
            marker = marker.next();
        }
        assert_eq!(marker, Marker::Braille);
        assert_eq!(
            seen,
            [
                Marker::Braille,
                Marker::Octant,
                Marker::HalfBlock,
                Marker::Block,
                Marker::Line,
                Marker::HeavyLine,
            ]
        );
    }

    #[test]
    fn a_stacked_chart_takes_braille_in_place_of_each_line_marker_and_no_other_change() {
        for marker in [
            Marker::Braille,
            Marker::Octant,
            Marker::HalfBlock,
            Marker::Block,
            Marker::Line,
            Marker::HeavyLine,
        ] {
            assert_eq!(marker.for_chart(false), marker);
            let stacked = if marker.is_line() {
                Marker::Braille
            } else {
                marker
            };
            assert_eq!(marker.for_chart(true), stacked, "{marker:?}");
        }
    }
}
