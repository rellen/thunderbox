# ADR 0217: Tests compare the help text with the keys that the program reads

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A request of the owner of the project, on 2026-12-26. It also takes `docs/contributor/open-findings.md` item 6.3 and a part of item 1.10. |
| Code | `crates/thunderbox/src/help_tests.rs`; the constants `HELP` and `KEYS` of `crates/thunderbox/src/lib.rs`; the list `fileset` of `default.nix` |
| Tests | Each test of `crates/thunderbox/src/help_tests.rs`. The file `docs/contributor/mutants/0217-help-keys.toml` makes each text false and takes each rule out of the code. |
| Related | [ADR 0072](0072-the-program-reads-its-command-line-from-left-to-right.md), [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md), [ADR 0202](0202-the-key-i-reverses-the-order-of-a-table-panel-or-a-top-panel.md) |

## Context

Four texts name the keys of the programs `thunderbox` and `floc`:

- the constant `HELP`, which the option `--help` writes;
- the constant `KEYS` and the other hints, which the status row draws;
- the tables of the keys in `docs/user/reference/command-line.md`;
- a copy of `KEYS` in `crates/thunderbox-dashboard/examples/full_embed.rs`.

A person kept these texts equal to the code by hand. Each test of `HELP` compared
it with a text that the test held itself. Such a test shows that a row did not
change. It does not show that the row is true. The section "Measurements" gives
seven changes that made a text false while every test passed.

`HELP` and the code differed in three places:

- The key `I` does the same as the key `i` (ADR 0202), and `HELP` named `i` alone.
- The program reads the variables `HOME` and `TZ`, and `HELP` named neither one.
- The section `Dialog` stated that every other key does nothing. The key `Ctrl+C`
  still stops the program while the dialog shows (ADR 0156).

## Decision

1. `HELP` is the text that the tests compare each other text with. The tests take
   the names from `HELP`, and they hold no list of the keys of `HELP`.
2. Each key that the section `Keys` of `HELP` names must act in one state of the
   program or more. A test presses the key and reads a change.
3. A key that `HELP` does not name must not act. A test presses each other
   printable character of ASCII, and the other keys of a keyboard. It presses
   each one alone, and with the key Shift, Alt, or Ctrl.
4. The keys that act in the dialog and in the menu of the groups must be the
   keys that the sections `Dialog` and `Menu` name.
5. Each key of a hint of the status row must stand in `HELP`.
6. The options of `HELP` must be the options that `parse_arguments` accepts. The
   test gives each option of `HELP` to that function. It also reads the code of
   the crate, and it finds each option that stands in a string of its own.
7. The variables of `HELP` must be the variables that the code reads. The
   functions `place` and `captures_mouse` read a variable through an argument, so
   the test records each name. The test also reads the code of each crate for a
   call of `std::env::var` or `std::env::var_os`.
8. The tables of the page must name the same keys as `HELP`.
9. The two lists of the keys in `full_embed.rs` must equal the lists of the
   program, character for character.
10. A failure names the key, the option, or the variable. It also names the two
    places.
11. `HELP` names the keys `i` and `I`, and the variables `HOME` and `TZ`. Its section
    `Dialog` names `Ctrl+C`.

### The answers to the traps

- **A key that acts in one state alone.** The constant `STATES` holds 11 states of
  one dashboard. That dashboard holds a row panel, a table panel, a top panel, a
  chart with groups, a stat panel, and two variables. The test presses a key in
  each state until the key acts.
- **A key whose effect is hard to read.** The test uses an async runtime of one
  thread, which works only while the test waits on it. A set of queries that the
  key `r` starts therefore cannot end before the test reads the state. Each write
  of the dashboard runtime puts a new snapshot into its channel. The test reads
  that the snapshot is another one.
- **A key that a view uses with no effect.** The test does not read the answer of
  `DashboardView::handle_key`. It compares the view, the dialog, the time range,
  the variables, and the snapshot before and after the key.
- **The time.** A key that changes nothing leaves the state as it was. The test
  therefore starts the program again only after a key that acts.
- **The form of a row.** The reader reads the forms `+, =` and `,  <`. A comma at
  the end of a longer word separates two names, and a comma alone is a key.
- **A reader that reads nothing.** The reader returns an error for an empty
  section and for each line of another form. It therefore loses no row, and the
  tests hold no count of the rows.
- **The place of the page.** `fileset` of `default.nix` holds the one page
  `command-line.md`, as it holds the file `scripts/measure.py`.

## Consequences

- A person who adds a key adds a row to `HELP` and a row to the page.
  `docs/contributor/guide.md` gives the steps.
- A key that acts only in a state that `STATES` does not hold escapes rule 3. The
  person who adds such a key adds the state.
- A key that changes a new kind of state escapes rule 3 when the change reaches
  none of the five things that the test compares.
- The tests do not press a key of `HELP` together with Shift, Alt, or Ctrl. The
  function `apply_key` reads no modifier except for `Ctrl+C`, so `Ctrl+Q` does what
  `q` does.
- The tests compare names alone. No test reads whether a sentence of `HELP` or of
  the page is true. No test compares the tables of the options and of the
  variables of the page.
- The test of the code finds an option only when one string holds its whole name.
- The tests do not read a variable that a dependency reads.
- A change to the page `command-line.md` starts a new build of the package of the
  flake.

## Measurements

Each measurement ran on macOS arm64, on 2026-12-26, with release 1.100.1 and the
dev profile.

The first probe made these seven changes together, before the tests existed. The
command `cargo nextest run --workspace` then wrote
`4021 tests run: 4021 passed (2 slow), 2 skipped`:

- `HELP` lost the row of the key `m`;
- `HELP` named the key `R` in place of `r`;
- `HELP` gained a row that states that the key `x` closes a panel;
- `HELP` named the option `--nostore` in place of `--no-store`;
- `apply_key` bound the key `x` to a refresh, which no text states;
- the page `command-line.md` lost its row of the key `m`;
- the page named the key `R` in place of `r`.

The second probe made these four other changes together, before the tests
existed. 10 tests failed:

- `HELP` lost the row of the key `i`;
- `HELP` named a false variable in place of `THUNDERBOX_NO_MOUSE`;
- `KEYS` named the key `g` in place of `m`;
- the copy in `full_embed.rs` named the key `9` in place of `0`.

`scripts/mutate.py` then made each of the 11 changes alone, with the new tests. It
gave the result caught for each one. It also gave the result caught for each of
the 20 other mutants of `0217-help-keys.toml`.

Three of the new tests failed on the text of before. The failures named the key
`I`, and the variables `HOME` and `TZ`. No other key acted without a row.

| test | time in seconds |
|---|---|
| `each_key_that_the_help_text_names_acts_in_a_state` | 0.6 |
| `no_key_that_the_help_text_does_not_name_acts` | 0.5 |
| `the_help_text_names_each_key_that_the_dialog_and_the_menu_read` | 0.4 |
| each other new test | 0.2 or less |

The 14 new tests ran 30 times on a machine under load, and no run failed.

## Designs that the project rejected

- **A check in `cargo xtask site check`.** That command runs on Linux with the
  newest release alone. It would also need a second reader of the rows of `HELP`,
  because ADR 0214 forbids a module path that leaves the crate.
- **A table of the keys that the code and `HELP` both read.** Five functions of
  `thunderbox-dashboard` and two of the program read the keys, and the effect of
  a key depends on the state. A table states the names, and it does not show that
  a key acts.
- **Each key in a program of its own for each state.** A probe with that shape
  pressed each key in 25 states, and it took 35 to 43 seconds on Linux.
- **A fixed count of the rows of `HELP`.** Each new key would change the count, and
  a wrong count does not name the row that the reader lost.
