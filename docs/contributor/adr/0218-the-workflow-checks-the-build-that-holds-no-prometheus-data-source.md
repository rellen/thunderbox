# ADR 0218: The workflow checks the build that holds no Prometheus data source

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A request of the owner of the project, on 2026-12-26, and an item of `docs/contributor/open-findings.md` |
| Code | The step `Check the build that holds no Prometheus data source` of `.github/workflows/checks.yml`, `crates/thunderbox/src/sources.rs`, section 4.1 of `CLAUDE.md` |
| Tests | `a_build_without_the_feature_prometheus_does_not_list_that_type`. The file `docs/contributor/mutants/0218-no-prometheus.toml` holds the five changes of the section "Measurements". |
| Related | [ADR 0011](0011-add-a-data-source-as-code-behind-a-feature.md), [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |

## Context

A feature is an option of Cargo that adds code to a build. The crate
`thunderbox` holds one feature, `prometheus`, which is on by default. ADR 0011
records it. The page `docs/user/how-to/install-thunderbox.md` offers the build
without that feature to a person.

Before this record, no check compiled that build. The workspace holds one
feature, and it is a default feature. The option `--all-features` therefore
selects the same code as the default build.

The build had no fault on the day of this record. A reader made five changes that
each harm it, and the checks of section 4 of `CLAUDE.md` reported none of them.
One of them, the change D, makes the program state a false fact. The program then
lists `prometheus` as a type that it can make. The section "Measurements" gives
each change.

## Decision

The project checks that build with these two commands:

```
cargo clippy -p thunderbox --no-default-features --all-targets -- -D warnings
cargo nextest run -p thunderbox --no-default-features
```

- **One step of the workflow `checks` runs both commands.** The step runs in the
  newest job of Linux alone. The attribute `cfg(feature = "prometheus")` stands in
  `sources.rs` alone, and no line of that file names an operating system. A macOS
  minute costs about ten times a Linux minute.
- **The commands name the crate with `-p thunderbox`.** The option `--workspace`
  also compiles `thunderbox-source-prometheus`. That crate asks tokio for the
  feature `net`, and Cargo then gives the feature to every crate of the build.
  The change E passes in that case.
- **The check needs both commands.** clippy alone finds the change B. The tests
  alone find the changes C and D.
- **The step runs every test of the crate.** A smaller set costs less, and it
  misses a test that another file adds later.
- **One test holds the list of the types.** The test exists only in the build with
  no feature, so the default build keeps its tests. The test declares the type
  `influxdb`. The error names the unknown type itself, so a test that declares
  `prometheus` finds that word in a correct error too. The test compares the whole
  list with `sysinfo, testdata`, which is the list of the install page.
- **The limit of the step is 10 minutes.** The two commands took 48 seconds on
  Linux with no cache. A test that hangs adds 240 seconds, as ADR 0184 states. The
  sum is 288 seconds, and the limit is 2.1 times that sum.
- **Section 4 of `CLAUDE.md` still lists fourteen commands.** Section 4.1 and the
  guide for contributors give the two commands. They name the changes that need
  them: a change to `crates/thunderbox`, and a change to the dependencies or the
  features of a `Cargo.toml` file.

## Consequences

- A person who does not run the two commands learns of a fault after the push. The
  check of the oldest release has the same cost.
- The step adds its time to the newest job of Linux. Almost every test of the step
  also runs in the default build.
- A new data source without a feature changes the list. The test then fails, and
  the person changes the test and the install page together.
- A second feature needs a decision about the builds that the workflow checks.
- An operating system in the code behind the feature needs a run of the step on
  that system.

## Measurements

The five changes are:

| change | what it does to `crates/thunderbox/src/sources.rs` |
|---|---|
| A | The arm of `one` for Prometheus loses its `cfg` attribute. |
| B | A new function has no `cfg` attribute, and only that arm calls it. |
| C | The test `build_makes_a_prometheus_data_source` loses its `cfg` attribute. |
| D | `KINDS` names `"prometheus"` in every build. |
| E | The code names `tokio::net::TcpStream`. |

### The checks before this record

Each measurement of this section ran on macOS on 2026-12-26, at commit `2ea54a1`,
with release 1.100.1. Each change alone passed the clippy command of section 4 and
the 480 tests of the crate in the default build. The changes A to D together passed
`cargo fmt --check`, clippy, `cargo test --doc`, and `cargo doc --no-deps`. They
also passed `cargo nextest run --workspace`, which wrote
`4021 tests run: 4021 passed (4 slow), 2 skipped`.

`cargo check --workspace --no-default-features --all-targets` passed with the
change E. The same command with `-p thunderbox` returned an error.

### The check of this record

These measurements ran on macOS on 2026-12-26, with the test of this record in the
code. The code with no change passed both commands, and the tests wrote
`478 tests run: 478 passed, 0 skipped`. The default build of the crate still wrote
`480 tests run: 480 passed, 0 skipped`. One more test of the crate exists on Linux
alone, in `crates/thunderbox/tests/cli.rs`.

| change | clippy | tests | result of the mutant |
|---|---|---|---|
| A | returns an error | does not compile | unviable |
| B | returns an error, `function shared is never used` | 478 pass | unviable |
| C | passes | 1 of 479 fails, `build_makes_a_prometheus_data_source` | caught |
| D | passes | 1 of 478 fails, `a_build_without_the_feature_prometheus_does_not_list_that_type` | caught |
| E | returns an error | does not compile | unviable |

Before this record had its test, the change D passed clippy and all 477 tests of
that build. The `command` of the file of mutants holds both commands of the step.
The result unviable therefore states that clippy returned an error.

### The time of the check

On a Linux machine with 4 cores and an empty target directory, clippy took 12
seconds. The tests took 36 seconds with their build, and 22 of those seconds ran
the tests. In the workflow, the step took 38 seconds in the newest job of Linux.

## Designs that the project rejected

- **The two commands in section 4 of `CLAUDE.md`.** Each commit would then pay for
  the check, and most changes cannot reach the code behind the feature.
- **The step in each job of the matrix.** The code behind the feature is the same
  for each operating system. ADR 0095 gives clippy to the newest release alone.
- **The option `--workspace`.** It hides the change E.
- **clippy alone, or the tests alone.** clippy passes with the changes C and D, and
  the tests pass with the change B.
- **The list in the test that already declares the type `influxdb`.** That test
  runs in both builds, and the default build lists `prometheus` correctly.
