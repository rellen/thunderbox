//! The test that no file of the repository holds a line of a conflict marker.
//!
//! git writes a conflict marker into a file when a merge or a rebase cannot
//! join two changes. A person then removes each marker line by hand. Before
//! this test, no check of the project read a Markdown file for such a line.
//! One marker line reached `main` in `docs/contributor/adr/README.md`, and
//! every check passed.
//!
//! The test reads each file under the root of the repository. It is a test of
//! the crate `xtask`, so each job of the workflow runs it, and each run of
//! `nix flake check` runs it too. ADR 0175 in `docs/contributor/adr` records
//! the decision.

use std::path::Path;

/// The first seven characters of each marker line that the test finds.
///
/// git also writes a line of seven equal signs between the two sides. The test
/// does not look for that line, because a Markdown heading can stand above
/// such a line. A conflict always holds a line of the first marker and a line
/// of the last marker too.
const MARKERS: [&str; 3] = ["<<<<<<<", "|||||||", ">>>>>>>"];

/// The directories that the test does not read, by name.
///
/// `target` holds the output of Cargo. `.git` holds the history. `.direnv`
/// holds the files that direnv writes, and `__pycache__` holds the byte code
/// of Python. None of them is a file of the repository.
const SKIPPED_NAMES: [&str; 4] = [".git", "target", ".direnv", "__pycache__"];

/// The directory that holds the other checkouts of Claude Code, from the root.
///
/// A checkout there can hold a conflict that a person still resolves.
const WORKTREES: &str = ".claude/worktrees";

/// Returns `true` when `line` is a line of a conflict marker.
///
/// A marker line starts with one of [`MARKERS`]. The end of the line or a
/// space follows the marker. git writes a name or a commit after that space.
fn is_marker(line: &str) -> bool {
    MARKERS.iter().any(|marker| {
        line.strip_prefix(marker)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// Returns one text for each marker line under `root`, in sorted order.
///
/// Each text holds the path from `root`, the number of the line, and the line.
/// The function reads no symbolic link. It reads no file that is not UTF-8
/// text, because a picture is not such a file.
///
/// # Errors
///
/// Returns an error when a directory or a file is not readable.
fn marker_lines(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    read_dir(root, root, &mut found)?;
    Ok(found)
}

/// Adds the marker lines of each file under `dir` to `found`.
fn read_dir(root: &Path, dir: &Path, found: &mut Vec<String>) -> Result<(), String> {
    let error =
        |e: std::io::Error| format!("The directory {} is not readable: {e}.", dir.display());
    let mut entries = std::fs::read_dir(dir)
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    entries.sort_by_key(std::fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type().map_err(error)?;
        let relative = path.strip_prefix(root).unwrap_or(&path);
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            let name = entry.file_name();
            let skipped =
                SKIPPED_NAMES.iter().any(|skip| name == *skip) || relative == Path::new(WORKTREES);
            if !skipped {
                read_dir(root, &path, found)?;
            }
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => continue,
            Err(e) => return Err(format!("The file {} is not readable: {e}.", path.display())),
        };
        for (index, line) in text.lines().enumerate() {
            if is_marker(line) {
                found.push(format!("{}:{}: {line}", relative.display(), index + 1));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_of_each_marker_is_a_marker() {
        for line in [
            "<<<<<<< HEAD",
            "||||||| parent of 7a38d18 (Show each frame at once)",
            ">>>>>>> 27dd189 (Show each frame at once)",
            "<<<<<<<",
            "|||||||",
            ">>>>>>>",
        ] {
            assert!(is_marker(line), "The line {line:?} must be a marker.");
        }
    }

    #[test]
    fn a_line_that_only_holds_a_marker_inside_it_is_not_a_marker() {
        for line in [
            " <<<<<<< HEAD",
            "text <<<<<<< HEAD",
            "<<<<<<<< HEAD",
            "|||||||| a row",
            ">>>>>>>>",
            "<<<<<<<HEAD",
            "=======",
            "",
        ] {
            assert!(!is_marker(line), "The line {line:?} must not be a marker.");
        }
    }

    #[test]
    fn the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo() {
        let root = std::env::temp_dir().join(format!("xtask-conflicts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, bytes: &[u8]| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("A test path must have a parent."))
                .expect("The test must make its directories.");
            std::fs::write(path, bytes).expect("The test must write its files.");
        };
        write("docs/a.md", b"one\ntwo\n||||||| parent of abc\nfour\n");
        write("docs/b.md", b"Title\n=======\n");
        write("target/c.md", b"<<<<<<< HEAD\n");
        write(".claude/worktrees/d/e.md", b"<<<<<<< HEAD\n");
        write(".claude/settings.json", b">>>>>>> theirs\n");
        write("docs/f.gif", b"GIF89a\xff\xfe\n<<<<<<< HEAD\n");
        let found = marker_lines(&root);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            found.expect("Each test file must be readable."),
            vec![
                format!(
                    "{}:1: >>>>>>> theirs",
                    Path::new(".claude/settings.json").display()
                ),
                format!(
                    "{}:3: ||||||| parent of abc",
                    Path::new("docs/a.md").display()
                ),
            ],
            "The scan must report the two marker lines of the files of the repository alone."
        );
    }

    #[test]
    fn the_repository_holds_no_line_of_a_conflict_marker() {
        let root = crate::repo_root().expect("The root of the repository must exist.");
        let found = marker_lines(&root).expect("Each file of the repository must be readable.");
        assert!(
            found.is_empty(),
            "These lines hold a conflict marker. Remove each one:\n{}",
            found.join("\n")
        );
    }
}
