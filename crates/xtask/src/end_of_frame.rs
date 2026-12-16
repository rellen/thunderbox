//! The test that the two copies of the end of a frame hold the same bytes.
//!
//! A frame is one complete draw of the cells of the screen. The backend of
//! ratatui writes the same bytes at the end of each draw. Two files of the
//! repository split the output of the program at those bytes. Each file holds
//! its own copy of them in a constant `END_OF_FRAME`:
//!
//! - `crates/thunderbox/tests/cli.rs`, the tests of the program in a
//!   pseudo-terminal;
//! - `scripts/measure.py`, the tool that measures the frames and the processor
//!   time of the program.
//!
//! A change to one copy alone makes the other file count no frame. This test
//! reads both copies, and it returns an error when the bytes differ. ADR 0183
//! in `docs/contributor/adr` records the decision.

use std::path::Path;

/// The two files, from the root of the repository, and the start of the line
/// that holds the constant in each.
///
/// Each line ends with the bytes between two double quotes. The bytes are
/// printable characters and escapes of the form `\xNN`.
const COPIES: [(&str, &str); 2] = [
    (
        "crates/thunderbox/tests/cli.rs",
        "const END_OF_FRAME: &[u8] = b\"",
    ),
    ("scripts/measure.py", "END_OF_FRAME = b\""),
];

/// Returns the bytes of the constant that starts with `start` inside `text`.
///
/// # Errors
///
/// Returns an error in each of these cases:
///
/// - no line starts with `start`, or more than one line does;
/// - the line holds no second quote;
/// - the bytes hold an escape that is not of the form `\xNN`.
fn bytes_of(text: &str, start: &str) -> Result<Vec<u8>, String> {
    let lines: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix(start))
        .collect();
    let [rest] = lines.as_slice() else {
        return Err(format!(
            "{} lines start with {start:?}. The test needs one line.",
            lines.len()
        ));
    };
    let Some(end) = rest.find('"') else {
        return Err(format!("The line {start}{rest} holds no second quote."));
    };
    let literal = &rest[..end];
    let mut bytes = Vec::new();
    let mut chars = literal.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            if !c.is_ascii() {
                return Err(format!(
                    "The bytes {literal:?} hold a character that is not ASCII."
                ));
            }
            bytes.push(c as u8);
            continue;
        }
        let escape: String = chars.by_ref().take(3).collect();
        let hex = escape
            .strip_prefix('x')
            .filter(|hex| hex.len() == 2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        let Some(byte) = hex else {
            return Err(format!(
                "The bytes {literal:?} hold the escape \\{escape}. The test reads only \\xNN."
            ));
        };
        bytes.push(byte);
    }
    Ok(bytes)
}

/// Returns the bytes of the constant of each file of [`COPIES`] under `root`.
///
/// # Errors
///
/// Returns an error when a file is not readable, and when [`bytes_of`] returns
/// an error for a file.
fn copies(root: &Path) -> Result<Vec<Vec<u8>>, String> {
    COPIES
        .iter()
        .map(|(path, start)| {
            let text = std::fs::read_to_string(root.join(path))
                .map_err(|e| format!("The file {path} is not readable: {e}."))?;
            bytes_of(&text, start).map_err(|e| format!("{path}: {e}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_test_reads_the_bytes_of_each_form_of_the_constant() {
        let rust = "/// A comment.\nconst END_OF_FRAME: &[u8] = b\"\\x1b[0m\";\n";
        let python = "# A comment.\nEND_OF_FRAME = b\"\\x1b[39mA\"\n";
        assert_eq!(
            bytes_of(rust, COPIES[0].1),
            Ok(b"\x1b[0m".to_vec()),
            "The test must read the form of the Rust file."
        );
        assert_eq!(
            bytes_of(python, COPIES[1].1),
            Ok(b"\x1b[39mA".to_vec()),
            "The test must read the form of the Python file."
        );
    }

    #[test]
    fn a_form_that_the_test_cannot_read_returns_an_error() {
        for text in [
            "no constant here\n",
            "END_OF_FRAME = b\"\\x1b\"\nEND_OF_FRAME = b\"\\x1b\"\n",
            "END_OF_FRAME = b\"\\x1b\n",
            "END_OF_FRAME = b\"\\033\"\n",
            "END_OF_FRAME = b\"\\x1\"\n",
        ] {
            assert!(
                bytes_of(text, COPIES[1].1).is_err(),
                "The text {text:?} must return an error."
            );
        }
    }

    #[test]
    fn the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes() {
        let root = crate::repo_root().expect("The root of the repository must exist.");
        let found = copies(&root).expect("Each copy of the constant must be readable.");
        assert!(
            found[0] == found[1],
            "The constant END_OF_FRAME of {} holds {:?}, and the constant of {} holds {:?}. \
             Make the two copies equal.",
            COPIES[0].0,
            String::from_utf8_lossy(&found[0]),
            COPIES[1].0,
            String::from_utf8_lossy(&found[1]),
        );
    }
}
