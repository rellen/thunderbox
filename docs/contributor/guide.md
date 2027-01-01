# Contributor guide

This guide is for a person who changes thunderbox. It names the documents to
read, the tools to install, and the rules that each change follows.
[CLAUDE.md](../../CLAUDE.md) holds the full rules. Claude reads that file
before each change, and the rules in it bind every contributor.

## Read these documents first

1. [The architecture](architecture.md) describes the parts of the program.
2. [The decision records](adr/README.md) state each decision, and the reason
   for it. Read the records that govern the part that you change.
3. Section 1 of [CLAUDE.md](../../CLAUDE.md#1-the-documentation-standard) states the style of every
   document. [ADR 0002](adr/0002-write-every-document-in-simplified-technical-english.md)
   states why the project keeps that style.

## Prepare the tools

The shell of the flake holds each tool that this project needs. Run this command
from the root of the workspace:

```
nix develop
```

The shell holds these tools:

- the release of Rust that `rust-toolchain.toml` names, with `rustfmt` and
  `clippy`;
- `rust-analyzer`, which is the program that reads the code for an editor;
- `python3`, which runs the scripts of the folder `scripts`;
- `agg`, together with the font Unifont;
- `mdbook`, which builds the documentation site. Section 9 of
  [CLAUDE.md](../../CLAUDE.md#9-the-documentation-site) states the commands and the rules of the site.

direnv is a program that loads a shell when a person enters a directory. The
file `.envrc` tells direnv to load the shell of the flake. Run `direnv allow`
once to permit that.

### Release of Rust

This project uses two releases of Rust. The newest release is the release that
`rust-toolchain.toml` names. The project keeps that pin at the newest stable
release, and Dependabot opens a pull request each week for a new release. The
oldest release is the release that the field `rust-version` of `Cargo.toml`
names.

Run every cargo command with the newest release. rustup reads
`rust-toolchain.toml`, and it then uses the newest release for every cargo
command inside this directory tree. The pin holds the output of clippy and of
`cargo fmt` still, for a person and for the checks that GitHub runs. A plain
`cargo` of another package manager ignores the pin. Run `nix develop -c cargo
test` instead, or use a shell that direnv loaded.

The workflow `checks` runs two jobs for each operating system. The newest job
runs the first thirteen commands of section 4 of [CLAUDE.md](../../CLAUDE.md#4-the-commands-that-check-the-code). The
oldest job compiles the workspace and runs the tests with the oldest release. It
runs nothing else. One more job, `advisories`, runs the last command of that
section one time, on Linux. Section 4.1 of [CLAUDE.md](../../CLAUDE.md#41-the-checks-that-run-with-the-oldest-release) gives the command that
runs the oldest check on a machine that holds no rustup.

rustup installs the release by itself when the machine does not hold it. A
person who turned that behaviour off runs this command once:

```
rustup toolchain install
```

The command reads `rust-toolchain.toml`. It installs the release, the profile,
and the components that the file names.

rustup reads this file, and the flake of this project reads it also. A `rustc`
that another package manager installed ignores the file, and it reports
nothing. Install rustup from https://rustup.rs to get the newest release, or
use the shell of the flake.

The flake takes each release of Rust from its input `rust-overlay`, and
`flake.lock` pins one commit of that input. That commit does not hold a release
that is newer than itself. Run this command when you raise the release and Nix
then reports that it does not hold it:

```
nix flake update rust-overlay
```

## Each feature holds its documentation

A change that adds a feature, or that changes what a person sees or does,
holds its documentation in the same pull request. Section 8 of
[CLAUDE.md](../../CLAUDE.md#8-each-feature-holds-its-documentation)
states this rule in full. Follow these steps:

1. Search [docs/user](../user/README.md) for each name that the change touches.
   Correct each page that states the old fact.
2. Change the reference first. Then write or change each guide, explanation, and
   tutorial that the feature reaches. Section 8.1 states when a feature needs each
   kind.
3. Add a row for each new page to a table of `docs/user/README.md`, in the group
   that fits.
4. Load each dashboard file that a page holds.
5. Write a [decision record](adr/README.md) for each decision, each open question,
   and each design that you examined and did not take. Section 8.2 states the
   status of each record.
6. Change [the architecture](architecture.md) when the parts or the way between
   them change. Add a row to its table of the features for a new feature.
7. Run `cargo xtask site generate`, which adds each new page to the sidebar of the
   site.

Every page follows the style of section 1 of [CLAUDE.md](../../CLAUDE.md#1-the-documentation-standard).

## Check a change

Run the fourteen commands of section 4 of [CLAUDE.md](../../CLAUDE.md#4-the-commands-that-check-the-code) before each
commit. The newest job of the workflow `checks` runs the first thirteen commands in
the same order. It runs the two commands of the site on Linux alone. The job
`advisories` runs the last command. The oldest job runs the tests with the oldest
release.

The newest job of Linux also checks the build that holds no Prometheus data
source. The commands of section 4 cannot see a fault of that build, because they
compile the default features. Run these two commands before you commit a change
to `crates/thunderbox`, or a change to the dependencies or the features of a
`Cargo.toml` file:

```
cargo clippy -p thunderbox --no-default-features --all-targets -- -D warnings
cargo nextest run -p thunderbox --no-default-features
```

[ADR 0218](adr/0218-the-workflow-checks-the-build-that-holds-no-prometheus-data-source.md)
records the decision.

The command `cargo nextest run --workspace` runs the tests. nextest is a test
runner that the shell of the flake holds. It stops a test that runs longer than
its limit of time, and it names that test. A machine that holds no nextest runs
`cargo test --no-fail-fast` in its place. Section 4 of
[CLAUDE.md](../../CLAUDE.md#4-the-commands-that-check-the-code) states both commands, and
[ADR 0184](adr/0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md)
records each limit.

A test that passes states nothing by itself. Take each rule that the change
adds out of the code, run `cargo nextest run --workspace`, and read which tests
fail. Section 4.3 of [CLAUDE.md](../../CLAUDE.md#43-the-check-that-a-test-really-holds-a-rule) states that step. The script
`scripts/mutate.py` takes that step for each mutant of a file of mutants. A
mutant is one exact change of the code. The script tests each mutant in a copy
of the repository under `target/mutate`, and it reports the tests that failed.
Put the file of mutants of a record in the folder `docs/contributor/mutants`,
and name the file in the record.
[The file of ADR 0186](mutants/0186-three-results.toml) is an example.
[ADR 0186](adr/0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md)
records the decision.

The tests also compare the help text with the keys that the program reads. They
compare the page of the command line and the hints of the status row with the
help text. The next section gives the steps for a new key.

The tests also fail when a file of the repository holds a line of a
conflict marker. Section 7.1 of [CLAUDE.md](../../CLAUDE.md#71-a-line-of-a-conflict-marker) states the rule.

The test file `crates/thunderbox-dashboard/tests/allocations.rs` holds a
budget of allocations for each counted frame. A change to the code that draws
a panel can change a count. The test then returns an error that names the
frame, the count, and the budget. Write the new count as the budget in the same
commit. The commit message gives the old count and the new count.

The test file `crates/thunderbox-dashboard/tests/frame_pins.rs` compares each cell
of two whole frames with a pin. A pin is a stored form of each cell of one frame,
and the folder `crates/thunderbox-dashboard/tests/pin` holds the two pins. A
failure names the frame and the first cells that differ. Write a new pin only
when the change alters the screen on purpose. Repair the code in every other
case. Follow these steps to write a new pin:

1. Run this command, which writes each pin:

   ```
   THUNDERBOX_WRITE_PINS=1 cargo test -p thunderbox-dashboard --test frame_pins write_each_pin -- --ignored
   ```

2. Read `git diff crates/thunderbox-dashboard/tests/pin`. Each cell that differs
   must be a cell that the change alters on purpose.
3. Commit the new pin with the change. Give the reason in the commit message.
4. Record a picture when section 6 of [CLAUDE.md](../../CLAUDE.md#6-the-picture-in-a-pull-request) asks for one.

After a rebase over a commit that also changed a pin, run the command again. Do
not merge the two texts of a pin.
[ADR 0215](adr/0215-a-test-compares-each-cell-of-two-whole-frames-with-a-pin.md) records the
decision.

A change to the loop of the program can change the cost of the program while
nobody acts. A change to the code that draws a frame can do the same. The tool
`scripts/measure.py` measures the frames and the processor time of a build. It
also measures the delay from a key to the next frame. Build the program before
and after the change. Then run the tool on the two builds, in turns, on one
machine. A processor time compares only with a processor time of the same
machine. Section 5.1 of [the architecture](architecture.md) gives the command
and the measurements of 2026-12-16. Write the result into the description of the
pull request.

The tool `scripts/profile.py` tells which function of the program uses the
processor time. It runs xctrace or samply on macOS, and perf or samply on
Linux. [Find where the program spends its processor time](processor-time.md)
gives the commands.

A change to a Nix file, to `flake.lock`, to `Cargo.lock`, or to
`rust-toolchain.toml` also runs `nix flake check`. Section 4.4 of
[CLAUDE.md](../../CLAUDE.md#44-the-flake) states why.

## Run the property tests with other inputs

A property test makes many inputs and checks one rule for each of them. The
files with a name that ends in `_properties.rs` hold such tests. The usual run takes a fixed seed, so one commit always tests
the same inputs.

Run more inputs with another seed after a change to one of these parts: the store
file, the layout, the panels, the parser of a dashboard file, the time range, or
the grid of time. This command tests the store file and the layout:

```
PROPTEST_RNG_SEED=1 PROPTEST_CASES=20000 cargo test --no-fail-fast -p thunderbox-source-sysinfo -p thunderbox-dashboard --lib properties
```

For the parser, the time range, and the grid of time, name the package
`thunderbox-core`. For the panels, name `thunderbox-widgets`.

Each number for the seed gives other inputs. The command takes about one minute.
nextest can stop such a long run at its limit of time, so the command uses
`cargo test`.

The state model tests the writes of the samples, the copy of an old store file, and
the locks. Run it with other sequences after a change to one of them:

```
PROPTEST_RNG_SEED=1 PROPTEST_CASES=500000 cargo test --release -p thunderbox-source-sysinfo --lib no_sequence_of_actions
```

The command takes about 12 minutes. The usual run tests 512 sequences.
[ADR 0232](adr/0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) records what the model tests and what it cannot prove.

A failure prints the smallest input that the library found, and it writes no
file. First decide whether the rule or the code is wrong. For a fault of the code,
write a named test that holds that input, and repair the code.
[ADR 0230](adr/0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md) and
[ADR 0239](adr/0239-the-panels-the-parser-and-the-time-take-property-tests-and-extreme-numbers-have-limits.md) record the decisions.

## Add a key, an option, or a variable

The tests of `crates/thunderbox/src/help_tests.rs` compare the help text with the
program and with the page of the command line.
[ADR 0217](adr/0217-tests-compare-the-help-text-with-the-keys-that-the-program-reads.md)
records the rules.

Follow these steps for a new key:

1. Bind the key. `apply_key` of `crates/thunderbox/src/lib.rs` binds the keys of
   the program, and `DashboardView::handle_key` binds the keys of the crate
   `thunderbox-dashboard`.
2. Add a row to the section `Keys` of the constant `HELP`. The names of the row
   start at column 4, and the sentence starts at column 14.
3. Add a row to a table of the keys in
   [the command line](../user/reference/command-line.md).
4. Read the constant `STATES` of `help_tests.rs`. Add a state when the key acts
   in no state of that list. Add the panel to `EVERYTHING` when the key needs a
   new kind of panel.
5. Change `KEYS` only when the status row must name the key. Then change the
   copy in `crates/thunderbox-dashboard/examples/full_embed.rs` too.
6. Record the scene `help` again. Section 6 of [CLAUDE.md](../../CLAUDE.md#6-the-picture-in-a-pull-request) names
   the other scenes that the change can reach.

A key can act only together with a condition that no state holds. No test then
reports the key, so step 4 needs a reader.

Follow these steps for a new option:

1. Read the option in `parse_arguments`. Write its whole name as one string, as
   `"--no-store"` is.
2. Add a row to the section `Options` of `HELP`. Write the name of the value in
   capitals after an option that takes a value.
3. Add a row to the table of the options in
   [the command line](../user/reference/command-line.md). No test compares that
   table.
4. Record the scene `help` again.

Add a row to the section `Environment` of `HELP` for a new variable. Write the
name of the variable as a string in the call of `std::env::var_os`. A function
that reads a variable through an argument needs a call in
`variables_that_the_functions_read` of `help_tests.rs`. Then add the variable to
the page, and record the scene `help` again.

## Repair an error of the check of the advisories

An advisory is a report of a fault in some releases of one crate. The command
`cargo deny --locked check advisories` returns an error when an advisory names a
crate of `Cargo.lock`. A new advisory arrives with no change of this repository,
so the error can have no relation to your change. Follow these steps:

1. Read the output. It gives the identifier of each advisory, the crate, and the
   releases that repair the fault. The text `failed to fetch advisory database`
   names a fault of the network. Run the command again after that text.
2. Run `cargo update -p NAME` with the name of the crate.
3. Read `git diff Cargo.lock`. The command returns 0 also when it moves no crate.
   A second crate can stop the first one. Then name both crates in one command.
   On 2026-12-22, `cargo update -p url` moved nothing, and
   `cargo update -p url -p form_urlencoded` moved both.
4. Run the commands of section 4 of [CLAUDE.md](../../CLAUDE.md#4-the-commands-that-check-the-code), the commands of
   its section 4.1, and `nix flake check`.
5. Commit `Cargo.lock` in a commit of its own.

Some advisories name no release that repairs the fault. Read such an advisory, and
find out whether thunderbox reaches the fault. When it does not, a person can accept the
advisory on purpose. Add an entry to the list `ignore` of `deny.toml`. The entry
names the advisory and states the reason.

Dependabot opens one pull request each month that raises the crates of
`Cargo.lock`. It does not change a requirement of a `Cargo.toml` file.
[ADR 0209](adr/0209-the-workflow-checks-cargo-lock-against-the-advisories-of-rustsec.md)
records these decisions.

## Show the change in a pull request

- A change that alters the screen holds a picture. [Make the pictures
  again](pictures.md) states how, and section 6 of [CLAUDE.md](../../CLAUDE.md#6-the-picture-in-a-pull-request)
  states where the picture goes.
- A pull request of more than one commit takes a title that covers every
  commit. Section 5 of [CLAUDE.md](../../CLAUDE.md#5-the-title-of-a-pull-request) states the steps.
- The repository merges a pull request with a rebase. Section 7 of
  [CLAUDE.md](../../CLAUDE.md#7-the-merge-rewrites-a-commit) states what follows from that.

## The licence of a contribution

thunderbox is free software under the MIT License or the Apache License,
version 2.0. [ADR 0057](adr/0057-license-under-mit-or-apache.md) records that
decision.

Unless you state otherwise, you license each contribution that you submit to
this project under both licences, with no other terms. The Apache License,
version 2.0, defines a contribution.
