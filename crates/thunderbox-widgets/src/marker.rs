//! The way that a chart draws with each marker.
//!
//! The type [`Marker`] lives in `thunderbox-core`, because the dashboard file
//! states it. This module exports the type again, so a program that reads the
//! widgets finds it here. The module also adds the rule that only the code that
//! draws a chart needs.

use ratatui_core::symbols;

pub use thunderbox_core::Marker;

/// The rule for the code that draws a chart. A [`Marker`] cannot hold it.
///
/// The type lives in another crate, so the rule cannot be a method of the
/// type. This trait is private to the crate.
pub(crate) trait MarkerDraw: Sized {
    /// Returns the marker of the library that draws the terminal.
    fn to_symbol(self) -> symbols::Marker;
}

impl MarkerDraw for Marker {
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
    fn the_library_that_draws_the_terminal_gets_a_marker_of_its_own() {
        assert_eq!(Marker::Braille.to_symbol(), symbols::Marker::Braille);
        assert_eq!(Marker::Octant.to_symbol(), symbols::Marker::Octant);
        assert_eq!(Marker::HalfBlock.to_symbol(), symbols::Marker::HalfBlock);
        for marker in [Marker::Block, Marker::Line, Marker::HeavyLine] {
            assert_eq!(marker.to_symbol(), symbols::Marker::Block);
        }
    }
}
