# ADR 0203: The program floc shows this machine, and thunderbox with no file shows test data

| field | value |
|---|---|
| Status | Accepted. [ADR 0204](0204-the-dashboard-inside-thunderbox-shows-each-kind-of-panel.md) replaces the rule for the types of panel of the dashboard inside thunderbox. |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18 |
| Code | `crates/thunderbox/src/lib.rs`, `crates/thunderbox/src/main.rs`, `crates/thunderbox/src/bin/floc.rs`, `crates/thunderbox/src/floc.toml`, `crates/thunderbox/src/thunderbox.toml`, `crates/thunderbox/src/dialog.rs`, `crates/thunderbox/Cargo.toml`, `default.nix`, `flake.nix`, `scripts/record-demo.py` |
| Tests | `docs/contributor/mutants/0203-the-program-floc.toml`, `each_program_writes_its_own_name_and_the_version`, `the_help_of_each_program_names_that_program_and_its_own_dashboard`, `the_dashboard_inside_thunderbox_reads_test_data_alone`, `floc_with_no_file_starts_its_title_bar_with_floc`, `thunderbox_with_no_file_shows_no_data_of_this_machine`, and the self test of `scripts/record-demo.py` |
| Related | [ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md), [ADR 0055](0055-build-the-package-with-a-nix-flake.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md), [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md) |

## Context

[ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md)
made the program that runs alone a dashboard over the data source `sysinfo`.
The workspace built one program for a person, `thunderbox`, and that program
held two roles: the dashboard platform, and the monitor of this machine.

The owner of the project asked for a second program, `floc`. It is the
monitor of this machine, in the place of programs such as `top`, `btop`, and
`btm`.
`floc` with no file shows the dashboard that `thunderbox` showed. `thunderbox`
with no file then shows a dashboard over the data source `testdata` alone.

Cargo compiles each binary target as a crate of its own, so two binaries share
no module through `mod`. `crates/thunderbox/src/main.rs` held 8090 lines and
348 unit tests.

## Decision

**One library, two programs.** The package `thunderbox` holds a library
target, `src/lib.rs`, and two binary targets:

- `src/main.rs`, the program `thunderbox`;
- `src/bin/floc.rs`, the program `floc`.

The file `src/main.rs` of the earlier program became `src/lib.rs`, with each
module and each unit test. The library exports two items alone: the enum
`Program`, with the variants `Thunderbox` and `Floc`, and the function `main`.
Each binary holds one call, `thunderbox::main(Program::...)`. The two
programs therefore run the same code, with the same options, keys, panels,
data sources, and rules of a dashboard file. The rule of ADR 0010 holds: the
program that runs alone is not a separate path through the code.

**The dashboard with no file.** `Program::dashboard` gives each program its
built-in dashboard:

- floc reads `src/floc.toml`, the dashboard over `sysinfo` that ADR 0010
  describes. Its title is `floc`. The file was `src/default.toml`.
- thunderbox reads `src/thunderbox.toml`, which declares data sources of the
  kind `testdata` alone. Each panel title is the kind of the panel and the
  query of its first target. A person thus reads the types of panel that a
  file can hold. The dashboard holds seven panels of six types: two time series
  panels, a stat panel, a gauge, a bar gauge, a top panel, and a grid panel.
  It reads no data of this machine.

**The texts that name the program.** These texts take the name of the program
that runs:

- the help, and the line of `--version`;
- the message of an unknown option, and the message of an option with no
  value;
- the label of the footprint;
- the question of the dialog, and its short form.
 Each text of `thunderbox` stays byte for byte
as it was. The help holds the text of the program first: its first lines,
`Usage`, and `Arguments`. One shared constant `HELP` then holds the options,
the store file, the variables, and every key. The two help texts therefore
hold one list of the keys.

**The store file.** The owner of the project chose one folder: "Keep
thunderbox folder". floc keeps the folder `thunderbox` of the store file, and
the four variables `THUNDERBOX_STORE_FILE`, `THUNDERBOX_STATE_DIR`,
`THUNDERBOX_NO_STORE`, and `THUNDERBOX_NO_MOUSE`. floc therefore continues
the history that thunderbox saved. The rules of
[ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md) hold for
both programs.

**The packages.** `cargo install --path crates/thunderbox` installs both
programs. `default.nix` builds one package that holds both programs, and its
`meta.mainProgram` stays `thunderbox`. `flake.nix` adds the app `floc`, so
`nix run .#floc` starts floc and `nix run` starts thunderbox.

**The guard of the pictures.** `machine_fault` of `scripts/record-demo.py`
reads the program that runs. That program is the program of the scene, or the
program of the option `--program`. The earlier guard read the program of the
scene alone. A scene
with no dashboard takes the built-in dashboard of its program, and the guard
applies the rule of `sysinfo` to that text. floc with no dashboard therefore
stops, thunderbox with no dashboard passes, and a program that the guard does
not know stops. The new command `python3 scripts/record-demo.py --selftest`
checks the guard, and it is the sixth check of section 4 of `CLAUDE.md`.

## Consequences

ADR 0010 holds, except for one rule: the program `thunderbox` with no file
shows a dashboard over `sysinfo`. This record replaces that rule. floc now
holds it.

**The cost of one folder.** floc and a thunderbox that shows a dashboard over
`sysinfo` use one store file. The name of the file names the machine, and not
the program. The program that starts second gets no lock, so it saves
no samples. Its status row writes `Another program writes the store file, so
this program saves no samples.`, and that sentence is correct for both
programs. A person who runs both programs at the same time gives one of them
`--store-file`, `--state-dir`, or `--no-store`.

**The cost of the library.** `cargo doc` documents a binary with its private
items, and it documents a library without them. rustdoc therefore no longer
reads the links of the private comments of `lib.rs`, `dialog.rs`,
`sources.rs`, `stop.rs`, and `store_file.rs`. The other library crates of the
workspace hold the same limit, and section 2.1 of `CLAUDE.md` states it. The
section Measurements holds the probe.

**The paths.** Each file outside `docs/contributor/adr` that named
`crates/thunderbox/src/main.rs` or `crates/thunderbox/src/default.toml` now
names `lib.rs` or `floc.toml`. Each earlier record keeps its text. Read
`crates/thunderbox/src/main.rs` of an earlier record as
`crates/thunderbox/src/lib.rs`, and `crates/thunderbox/src/default.toml` as
`crates/thunderbox/src/floc.toml`.

**The pictures.** The scene `app` runs floc with the dashboard of `floc.toml`
and the changes of `app_scene.toml`, so its title bar starts with `floc`. The
new scene `built_in` records thunderbox with no file. Each other scene of
thunderbox keeps its picture, because each text of thunderbox stays as it was.

A later change keeps these rules:

- Each text that names the program takes the name from `Program`.
- `thunderbox.toml` declares no data source of the kind `sysinfo`. The test
  `the_dashboard_inside_thunderbox_reads_test_data_alone` holds the rule, and
  the guard of the pictures depends on it.
- The help of each program holds the shared constant `HELP` at its end.

## Measurements

The command `cargo nextest list --workspace --message-format oneline` ran on
macOS. Before the change, it listed 3838 tests, and the binary
`thunderbox::bin/thunderbox` held 348 of them. After the move of the code, the
library `thunderbox` held the same 348 tests.

The probe of the private links: a link to an item that does not exist, in the
comment of the private function `full_screen_keys` of `lib.rs`.
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p thunderbox` returned 0.
`cargo rustdoc -p thunderbox --lib -- --document-private-items -D warnings`
returned 101 and wrote `unresolved link to`.

## Designs that the project rejected

- **One binary that reads its own name from the first argument of the
  process.** A renamed file or a link gives a wrong name, and `cargo install`
  and the flake install one file. The second name would need a way of its
  own.
- **The same module in two binaries through `#[path]`.** The compiler then
  builds 16,000 lines two times, and the second binary needs `test = false`
  so that no unit test runs two times.
- **A crate `floc`.** Its tests reach neither `CARGO_BIN_EXE_thunderbox` nor
  the harness `Screen` of `tests/cli.rs`.
- **The dashboard of the scene `app` as the built-in dashboard of
  thunderbox.** That dashboard copies the monitor over `testdata`. Its list of
  invented processes and its memory look like this machine. A person who runs
  `thunderbox` then reads invented numbers as the numbers of the machine.
- **A folder `floc` for the store file.** It avoids the lock between the two
  programs, and floc then starts with no history. The owner of the project
  chose one folder.
