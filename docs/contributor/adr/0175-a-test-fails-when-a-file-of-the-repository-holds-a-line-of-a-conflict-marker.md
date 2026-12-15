# ADR 0175: A test fails when a file of the repository holds a line of a conflict marker

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | The owner of the project wrote "yes, fix them with the conflict marker check too" on 2026-12-16. |
| Code | `crates/xtask/src/conflicts.rs`, the function `marker_lines` and the constants `MARKERS`, `SKIPPED_NAMES`, and `WORKTREES` |
| Tests | `the_repository_holds_no_line_of_a_conflict_marker`, `a_line_of_each_marker_is_a_marker`, `a_line_that_only_holds_a_marker_inside_it_is_not_a_marker`, and `the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo`, all in `crates/xtask/src/conflicts.rs` |
| Related | [ADR 0066](0066-the-documentation-is-one-mdbook-site.md), [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md) |

## Context

git writes a conflict marker into a file when a merge or a rebase cannot join
two changes. A rebase of a branch here uses the conflict style `diff3`. That
style also writes the text of the common base, so a conflict holds four marker
lines. Three of them start with seven like characters:
the less-than sign, the vertical bar, and the greater-than sign. The fourth
line holds seven equal signs. A person removes each marker line by hand.

Commit `27dd189` of 2026-11-30 added ADR 0101. It also added one marker line
to `docs/contributor/adr/README.md`, below the last row of the table. That
line was the line of the vertical bars, with the text `parent of 7a38d18`
after it. All four jobs of the workflow passed on that commit. Commit
`477966a` removed the line 31 minutes later.

No check read the line:

- The compiler reads no Markdown file.
- `scripts/ste-lint.py` reads each line that starts with a vertical bar as a
  row of a table, and it drops each such line.
- `cargo xtask site check` and `cargo xtask site build` read the links and
  the generated parts. A line of text with no link breaks neither.

## Decision

1. A test of the crate `xtask` reads each file under the root of the
   repository. It fails when a line of a file starts with one of three
   markers: seven less-than signs, seven vertical bars, or seven greater-than
   signs. The end of the line or a space follows the marker.
2. The failure names the path, the number of the line, and the line.
3. The test does not look for the line of seven equal signs. Such a line can
   stand below the title of a Markdown heading. Each conflict also holds a
   line of the first marker and a line of the last marker, so the test still
   finds each whole conflict.
4. The test reads no file in a directory with the name `.git`, `target`,
   `.direnv`, or `__pycache__`. It also reads no file under
   `.claude/worktrees`, because each checkout there can hold a conflict that
   a person still resolves. It follows no symbolic link, and it reads no file
   that is not UTF-8 text.
5. The test walks the directories. It does not ask git for the list of the
   files, because the sandbox of `nix flake check` holds no `.git`.
6. The test is part of `cargo test`. Each job of the workflow runs it, with
   the newest release and with the oldest release. The check phase of the
   flake runs it too. The nine checks of section 4 of `CLAUDE.md` stay nine.

## Consequences

- A marker line in any text file of the repository fails `cargo test`. Each
  job of the workflow then fails.
- The test also reads a file that git does not track. A file that a tool of
  a merge leaves behind, such as a file that ends in `.orig`, can hold marker
  lines. The test then fails on that machine until a person removes the file.
- A new directory of generated output needs a row in `SKIPPED_NAMES` when its
  files can hold such a line.
- A conflict that git writes with a marker of another length passes the test.
  The attribute `conflict-marker-size` sets that length, and this repository
  does not set it.
- The source of the test holds each marker inside a string. No such line of
  the source starts with a marker, so the test does not find its own text.

## Measurements

All measurements ran on macOS arm64, in a checkout of `main` at `7c5b94e`
with the change of this record. Each one used release 1.100.0, unless its line
names another release.

- `find` with the rules of the test counts 467 files in the checkout.
- `nix flake check` ran the four tests in its sandbox, which holds no `.git`.
  All four passed.
- Release 1.88.0 compiled the workspace with
  `cargo check --locked --workspace --all-features --all-targets`.
- `cargo test -p xtask the_repository_holds_no` reported `finished in 0.04s`.
- A copy of `docs/contributor/adr/README.md` from `27dd189`, beside the real
  file, failed the test with this line:
  `docs/contributor/adr/README.md.bad:146: ||||||| parent of 7a38d18 (Show each frame at once with a synchronized update)`.

The test of the rules of section 4.3 of `CLAUDE.md` gave these results:

| change | tests that failed |
|---|---|
| `is_marker` returns `false` for each line | `a_line_of_each_marker_is_a_marker` and `the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo` |
| `is_marker` does not read the character after the marker | `a_line_that_only_holds_a_marker_inside_it_is_not_a_marker` |
| the scan reads `target` | `the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo` |
| the scan reads `.claude/worktrees` | `the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo` |
| the scan returns an error for a file that is not UTF-8 text | `the_scan_names_the_file_and_the_line_of_each_marker_and_skips_the_output_of_cargo` and `the_repository_holds_no_line_of_a_conflict_marker` |

## Designs that the project rejected

- A check in `scripts/ste-lint.py`. The script checks the standard of the
  text. It reads only files that end in `.rs` and `.md`, and it drops each line
  of a table. The marker line of `27dd189` looked like a line of a table.
- A tenth step of the workflow that runs `git grep`. A person who runs the
  nine checks by hand does not run a tenth step, and the sandbox of the flake
  holds no `.git`.
- A hook of git. A hook lives outside the repository, so each clone must
  install it. The workflow does not run it.
- A test that also finds the line of seven equal signs. A Markdown heading
  can use such a line, and the other two markers already find each conflict.
