//! The way that a chart draws with each marker.
//!
//! The type [`Marker`] lives in `thunderbox-core`, because the dashboard file
//! states it. This module exports the type again, so a program that reads the
//! widgets finds it here. The module also adds the two rules that only the
//! code that draws a chart needs.

use ratatui_core::symbols;

pub use thunderbox_core::Marker;

/// The two rules for the code that draws a chart. A [`Marker`] cannot hold them.
///
/// The type lives in another crate, so the rules cannot be methods of the
/// type. This trait is private to the crate.
pub(crate) trait MarkerDraw: Sized {
    /// Returns the marker that a small chart draws with.
    ///
    /// A small chart is the chart of a stat tile or of a part of a grid. It
    /// draws bars and no line. A line marker holds one point in each cell, as
    /// the block marker does, so a small chart draws it as the block marker.
    fn for_small_chart(self) -> Self;

    /// Returns the marker of the library that draws the terminal.
    fn to_symbol(self) -> symbols::Marker;
}

impl MarkerDraw for Marker {
    fn for_small_chart(self) -> Self {
        if self.is_line() { Self::Block } else { self }
    }

    fn to_symbol(self) -> symbols::Marker {
        match self {
            Self::Braille => symbols::Marker::Braille,
            Self::Octant => symbols::Marker::Octant,
            Self::HalfBlock => symbols::Marker::HalfBlock,
            // A line marker draws through its own code. The block marker is
            // the marker that the other charts use in its place.
            Self::Block | Self::Line | Self::HeavyLine => symbols::Marker::Block,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_chart_draws_a_line_marker_as_the_block_marker() {
        for marker in [Marker::Line, Marker::HeavyLine] {
            assert_eq!(marker.for_small_chart(), Marker::Block);
        }
        assert_eq!(Marker::Braille.for_small_chart(), Marker::Braille);
    }

    #[test]
    fn the_library_that_draws_the_terminal_gets_a_marker_of_its_own() {
        assert_eq!(Marker::Braille.to_symbol(), symbols::Marker::Braille);
        assert_eq!(Marker::Octant.to_symbol(), symbols::Marker::Octant);
        assert_eq!(Marker::HalfBlock.to_symbol(), symbols::Marker::HalfBlock);
        for marker in [Marker::Block, Marker::Line, Marker::HeavyLine] {
            assert_eq!(marker.to_symbol(), symbols::Marker::Block);
        }
    }
}
