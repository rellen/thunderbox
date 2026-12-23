# ADR 0215: A test compares each cell of two whole frames with a pin

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-24 |
| Source | A request of the owner of the project, on 2026-12-24. The request left the form of the pin, the frames, and the step that writes a pin to the author of the change. |
| Code | `crates/thunderbox-dashboard/tests/frame_pins.rs`, the type `Pin` in `crates/thunderbox-dashboard/tests/pin/mod.rs`, the pins `every-kind.txt` and `options.txt` in `crates/thunderbox-dashboard/tests/pin`, and the module `crates/thunderbox-dashboard/tests/frames/mod.rs`, which `allocations.rs` reads too |
| Tests | Each test of `crates/thunderbox-dashboard/tests/frame_pins.rs`. The file `docs/contributor/mutants/0215-frame-pins.toml` takes each rule out of the code. |
| Related | [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |

## Context

A frame is one complete draw of the cells of the screen. Each cell holds a
character, a colour of the text, a colour of the background, and a modifier. A
modifier is a style of the text, such as bold.

Before this record, each test read the cells of one rule. No test read a whole
frame, so a change could alter a cell that no test named. One probe made these
three changes together:

- the name of each tile of a stat panel takes the style `text` in place of
  `muted`;
- the scroll bar of a table panel or a top panel that is not selected takes the
  style `text` in place of `border`;
- the range row of a gauge takes the style `text` in place of `muted`.

A person can see each change. All 3,937 tests of the workspace passed with the
three changes.

ADR 0176 counts the allocations of three whole frames. It compares no cell, and a
new colour changes no allocation.

## Decision

1. A pin is a stored form of each cell of one frame. The test file
   `tests/frame_pins.rs` of the crate `thunderbox-dashboard` draws two frames
   with `DashboardView::render`. It compares the size of each frame, and the
   character, the two colours, and the modifier of each cell, with the pin.
2. Each pinned frame has 110 by 32 cells. The panels take 110 by 30 cells at row
   1, as in ADR 0176. The pin also holds the empty row above the panels and the
   empty row below them. A panel that draws outside its area therefore fails the
   test.
3. The two frames are these:
   - `every-kind` is the dashboard of ADR 0176 that holds a panel of each kind,
     with the query `ramp` in place of `sine`. A chart is the selected panel.
   - `options` holds the parts that the first frame does not draw. Examples are
     the range row of a gauge, a gradient, a stacked chart, a diverging chart,
     and a legend in the border. A top panel is the selected panel.
4. A pin is a text file of 69 lines. The first part holds the characters of each
   row, so a person sees the screen. The second part holds the styles of each
   row as a list of runs. A run is a group of cells that stand side by side and
   have one style. The test gives each colour and each modifier its own name.
5. Each panel must stand on the screen and show data. The function `check_data`
   returns an error for any other frame, before the comparison.
6. A failure gives the count of the cells that differ, the count in each row, and
   the first 20 cells. Each of those cells has its place, its old value, and its
   new value. The failure also gives the command that writes a pin, and it states
   when that command is correct.
7. No run of the tests writes a pin by itself. The test `write_each_pin` writes
   the pins. It has the attribute `ignore`, and it writes only when the variable
   `THUNDERBOX_WRITE_PINS` is set. The option `--include-ignored` alone writes
   nothing, and the variable alone writes nothing.
8. A new kind of `PanelKind` stops the build of the two test files, because the
   match of `place_of` has no arm for every other kind. The test
   `a_pinned_frame_holds_a_panel_of_each_kind` then fails until a pinned frame
   holds the new kind.
9. The pins do not cover the title bar, the row of the variables, the status row,
   or a dialog. The program draws those parts, and `DashboardView::render` does
   not.

### The answers to the traps

- **A name that moves.** `DefaultHasher` can give another number in a new release
  of Rust, and the `Debug` text of a colour can change with ratatui. The test
  reads neither. A `match` gives the name of each colour. A test fails when
  ratatui adds a modifier that has no name here.
- **A pin that nobody reads.** Six commits changed a budget of ADR 0176 between
  2026-12-16 and 2026-12-22. The project therefore pins two frames alone. No
  pinned frame reads `floc.toml`, because nine commits changed that dashboard or
  its changes for the scene `app` in the same time.
- **The clock.** Each frame has the fixed window of ADR 0176.
- **The arithmetic of two systems.** No pinned frame reads the query `sine`,
  because the last bit of the function `sin` can change with the system. A test
  holds this rule. testdata makes each other signal with whole numbers and the
  four basic operations. Those operations give the same bits on each system. The
  code that draws still calls `log10`, `log2`, and `powf`, for example for the end
  of an axis. A small risk therefore remains for a new frame. The two frames of
  today are equal on Linux and on macOS, as the section "Measurements" states.
- **One copy of each dashboard.** The module `tests/frames/mod.rs` holds the
  dashboard with a panel of each kind and the code that starts it. The two test
  files read the module. The allocator that counts stays in `allocations.rs`.
- **The budgets of ADR 0176.** The change adds no panel to a counted frame, and
  the three budgets hold the same numbers.
- **The place of a file.** The build of the flake copies the folder `crates`, so
  its check phase finds the pins.

## Consequences

- A change that alters a cell of a pinned frame writes the new pin in the same
  commit, and its commit message gives the reason.
  `docs/contributor/guide.md` states the steps.
- Two branches that each alter a pin need a new draw after the rebase. A merge of
  the two texts is not enough. A merge can give a text that is not a pin, and the
  test then returns an error. A merge can also give a pin with wrong cells, and
  the comparison then fails.
- A pin that changes is a sign that a person sees a different screen. Section 6
  of `CLAUDE.md` then asks for a picture.
- A new release of ratatui can alter a cell. The pin then changes with no change
  of this project.
- A pin holds one character for each cell. A frame with a cell of two characters
  cannot have a pin, and the test then names that cell.
- The pins hold testdata alone, and no data of a machine.

## Measurements

Each measurement ran on macOS arm64, on 2026-12-24, with release 1.100.1 and the
dev profile, unless its line states another.

The three changes of the section "Context", one at a time:

| change | tests that failed before the pins | cells that differ | the first cell that the failure names |
|---|---|---|---|
| the name of a tile | none | 30, in `every-kind` | column 37, row 3 |
| the scroll bar | none | 16, in `every-kind` | column 72, row 12 |
| the range row of a gauge | none | 25, in `options` | column 56, row 14 |

- `scripts/mutate.py` gave the result caught for each of the 18 mutants of
  `0215-frame-pins.toml`.
- The pin `every-kind.txt` holds 11,998 bytes, and `options.txt` holds 11,520
  bytes. The longest line holds 392 characters. The change of the name of a tile
  alters one line of a pin.
- The same pins passed with the time zones of the machine, of Tokyo, and of Los
  Angeles, and with the release profile. They also passed with release 1.88.0.
- The two tests that compare a frame with its pin took 0.14 seconds each. The 22
  tests of `frame_pins.rs` and `allocations.rs` together took 0.4 seconds.
- The cells of Linux are equal to the cells of macOS. The run 51372055457 of the
  workflow `checks` read the same two pins on Linux x86_64 and on macOS arm64.
  Both tests passed on each system, with the newest release and with release
  1.88.0.

## Designs that the project rejected

- **A digest.** A digest is one number that a function computes from every cell.
  Two numbers do not show which cell changed, and a person cannot read the
  difference in a pull request.
- **A map of letters.** Each style takes one letter, and a second picture of the
  frame holds the letters. A new style near the top then gives each later style
  another letter, and one changed cell alters many lines.
- **A pin of the scene `app`.** That dashboard is the dashboard of floc. Each
  change of it would move many cells, and a person would stop to read the pin.
- **The variable alone, or the attribute `ignore` alone.** A person can leave a
  variable set in a shell. A person can also run every ignored test for another
  reason. Each one would write new pins without a decision.
- **A crate for snapshots of tests.** One module of about 300 lines holds the
  pin and its comparison, and a new crate adds packages to `Cargo.lock`.
