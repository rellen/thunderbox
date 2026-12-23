//! The pin of a frame: a text that holds each cell, and the comparison.
//!
//! A pin holds the size of the frame, and then two parts. The first part holds
//! the characters of each row, between two bars. The second part holds the
//! styles of each row, as a list of runs. A run is a group of cells that stand
//! side by side and have one style. Each run gives its first column and its
//! style. This is the pin of a frame of 4 by 2 cells:
//!
//! ```text
//! size 4 by 2
//!
//! characters
//!   0 |cpu |
//!   1 | 5% |
//!
//! styles
//!   0: 0 gray+bold, 3 reset
//!   1: 0 reset, 1 black on cyan, 3 reset
//! ```
//!
//! The name of a style starts with the colour of the text. The word `on` and the
//! colour of the background follow, unless that colour is `reset`. The sign
//! `+` stands before each modifier. This module gives each colour and each
//! modifier its own name. It reads no `Debug` text and no `Display` text of
//! ratatui, because a new release can change such a text.
//!
//! ADR 0215 in `docs/contributor/adr` records the form.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ratatui_core::buffer::{Buffer, Cell};
use ratatui_core::style::{Color, Modifier};

/// The largest number of cells that one failure names.
const NAMED_CELLS: usize = 20;

/// Each modifier, with its name in a pin.
const MODIFIERS: [(Modifier, &str); 9] = [
    (Modifier::BOLD, "bold"),
    (Modifier::DIM, "dim"),
    (Modifier::ITALIC, "italic"),
    (Modifier::UNDERLINED, "underlined"),
    (Modifier::SLOW_BLINK, "slow-blink"),
    (Modifier::RAPID_BLINK, "rapid-blink"),
    (Modifier::REVERSED, "reversed"),
    (Modifier::HIDDEN, "hidden"),
    (Modifier::CROSSED_OUT, "crossed-out"),
];

/// Returns the name of a colour in a pin.
fn color_name(color: Color) -> String {
    let name = match color {
        Color::Reset => "reset",
        Color::Black => "black",
        Color::Red => "red",
        Color::Green => "green",
        Color::Yellow => "yellow",
        Color::Blue => "blue",
        Color::Magenta => "magenta",
        Color::Cyan => "cyan",
        Color::Gray => "gray",
        Color::DarkGray => "dark-gray",
        Color::LightRed => "light-red",
        Color::LightGreen => "light-green",
        Color::LightYellow => "light-yellow",
        Color::LightBlue => "light-blue",
        Color::LightMagenta => "light-magenta",
        Color::LightCyan => "light-cyan",
        Color::White => "white",
        Color::Rgb(red, green, blue) => return format!("#{red:02x}{green:02x}{blue:02x}"),
        Color::Indexed(index) => return format!("index-{index}"),
    };
    name.to_string()
}

/// Returns the name of the style of a cell: the two colours and the modifier.
fn style_name(cell: &Cell) -> String {
    let mut name = color_name(cell.fg);
    if cell.bg != Color::Reset {
        name.push_str(" on ");
        name.push_str(&color_name(cell.bg));
    }
    for (modifier, text) in MODIFIERS {
        if cell.modifier.contains(modifier) {
            name.push('+');
            name.push_str(text);
        }
    }
    name
}

/// One cell of a pin.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PinnedCell {
    /// The text of the cell. A pin that a test reads holds one character here.
    symbol: String,
    /// The name of the style, as [`style_name`] writes it.
    style: String,
}

/// The stored form of each cell of one frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    width: usize,
    height: usize,
    /// The cells, row by row.
    cells: Vec<PinnedCell>,
}

impl Pin {
    /// Returns the pin of the cells of a buffer.
    pub fn of(buf: &Buffer) -> Self {
        Self {
            width: usize::from(buf.area.width),
            height: usize::from(buf.area.height),
            cells: buf
                .content()
                .iter()
                .map(|cell| PinnedCell {
                    symbol: cell.symbol().to_string(),
                    style: style_name(cell),
                })
                .collect(),
        }
    }

    /// Returns the text of the pin, which a file holds.
    ///
    /// # Errors
    ///
    /// Returns an error for a cell that does not hold one printable character.
    /// The text gives each cell one character, so it cannot hold such a cell.
    pub fn to_text(&self) -> Result<String, String> {
        let mut characters = String::new();
        let mut styles = String::new();
        for (y, row) in self.cells.chunks(self.width.max(1)).enumerate() {
            let _ = write!(characters, "{y:>3} |");
            let _ = write!(styles, "{y:>3}:");
            let mut last: Option<&str> = None;
            for (x, cell) in row.iter().enumerate() {
                let mut chars = cell.symbol.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) if !c.is_control() => characters.push(c),
                    _ => {
                        return Err(format!(
                            "The cell at column {x}, row {y} holds {:?}. A pin holds one \
                             printable character for each cell.",
                            cell.symbol
                        ));
                    }
                }
                if last != Some(&cell.style) {
                    let comma = if last.is_some() { "," } else { "" };
                    let _ = write!(styles, "{comma} {x} {}", cell.style);
                    last = Some(&cell.style);
                }
            }
            characters.push_str("|\n");
            styles.push('\n');
        }
        Ok(format!(
            "size {} by {}\n\ncharacters\n{characters}\nstyles\n{styles}",
            self.width, self.height
        ))
    }

    /// Reads a pin from its text.
    ///
    /// # Errors
    ///
    /// Returns an error for a text that [`Pin::to_text`] does not write. A merge
    /// of two pins can make such a text.
    pub fn parse(text: &str) -> Result<Self, String> {
        let pin = Self::read(text)
            .ok_or("The pin does not hold a size, the characters of each row, and the styles.")?;
        if pin.to_text()? == text {
            Ok(pin)
        } else {
            Err("The pin does not have the form that the test writes.".to_string())
        }
    }

    /// Reads the parts of a pin, or returns `None` when it finds no such part.
    ///
    /// The caller writes the pin again and compares the two texts, so this
    /// function does not check each detail of the form.
    fn read(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let (width, height) = lines.next()?.strip_prefix("size ")?.split_once(" by ")?;
        let width: usize = width.parse().ok()?;
        let height: usize = height.parse().ok()?;
        let mut lines = lines.skip_while(|line| *line != "characters").skip(1);
        let mut cells = Vec::new();
        for _ in 0..height {
            let row = lines.next()?.split_once('|')?.1.strip_suffix('|')?;
            if row.chars().count() != width {
                return None;
            }
            cells.extend(row.chars().map(|c| PinnedCell {
                symbol: c.to_string(),
                style: String::new(),
            }));
        }
        let mut lines = lines.skip_while(|line| *line != "styles").skip(1);
        for y in 0..height {
            let row = cells.get_mut(y * width..(y + 1) * width)?;
            for run in lines.next()?.split_once(": ")?.1.split(", ") {
                let (start, style) = run.split_once(' ')?;
                for cell in row.get_mut(start.parse::<usize>().ok()?..)? {
                    cell.style = style.to_string();
                }
            }
        }
        Some(Self {
            width,
            height,
            cells,
        })
    }

    /// Compares each cell of a new frame with this pin.
    ///
    /// # Errors
    ///
    /// Returns an error when the size, a character, a colour, or a modifier
    /// differs. The text gives the count of the cells that differ, the count in
    /// each row, and the first cells. Each such cell has its place, its old
    /// value, and its new value.
    pub fn compare(&self, new: &Self) -> Result<(), String> {
        if (self.width, self.height) != (new.width, new.height) {
            return Err(format!(
                "The size changed. The pin holds {} by {} cells, and the frame holds {} by {} \
                 cells.",
                self.width, self.height, new.width, new.height
            ));
        }
        let differ: Vec<(usize, usize, &PinnedCell, &PinnedCell)> = self
            .cells
            .iter()
            .zip(&new.cells)
            .enumerate()
            .filter(|(_, (old, new))| old != new)
            .map(|(at, (old, new))| (at % self.width, at / self.width, old, new))
            .collect();
        if differ.is_empty() {
            return Ok(());
        }
        let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
        for (_, y, _, _) in &differ {
            *rows.entry(*y).or_default() += 1;
        }
        let rows: Vec<String> = rows
            .iter()
            .map(|(y, count)| format!("row {y}: {count}"))
            .collect();
        let mut text = format!(
            "{} of {} cells differ. The count in each row is {}. These are the first cells that \
             differ:",
            differ.len(),
            self.cells.len(),
            rows.join(", ")
        );
        for (x, y, old, new) in differ.iter().take(NAMED_CELLS) {
            let _ = write!(
                text,
                "\n  column {x}, row {y}: the old value is {:?} in {}, and the new value is {:?} \
                 in {}",
                old.symbol, old.style, new.symbol, new.style
            );
        }
        Err(text)
    }
}

/// Returns each modifier of ratatui that a pin cannot name.
///
/// A new release of ratatui can add a modifier. A pin would then lose it, so a
/// test reads this list.
pub fn modifiers_without_a_name() -> Modifier {
    MODIFIERS
        .iter()
        .fold(Modifier::all(), |rest, (modifier, _)| rest - *modifier)
}
