# ADR 0184: Each test and each step of the workflow has a limit of time

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. The owner chose nextest as the test runner of section 4 of `CLAUDE.md`, the action `taiki-e/install-action` on a whole commit with a fixed release of nextest, and one retry of a test that fails. |
| Code | `.config/nextest.toml`, `.github/workflows/checks.yml`, `.github/workflows/flake.yml`, the shell of `flake.nix`, sections 4 to 4.4 of `CLAUDE.md` |
| Tests | No test of the workspace holds these limits. The section "Measurements" gives the two probes of section 4.3 of `CLAUDE.md`, one for the limit of a test and one for the limit of a step. |
| Related | [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0055](0055-build-the-package-with-a-nix-flake.md), [ADR 0183](0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md) |

## Context

A test hangs when it never ends. A test runner is the program that starts each
test and reports its result. libtest is the test runner of `cargo test`. A step
is one entry of the list `steps` of a job of a workflow.

Before this record, the workflow `checks` gave its job `checks` a limit of 30
minutes, and the workflow `flake` gave its one job the same limit. No step held
a limit. Each test step ran `cargo test`.

libtest names a test that runs longer than 60 seconds, and it never stops that
test. One probe on Linux held three tests. The first slept for one hour, and the
third wrapped a loop that never yields in `tokio::time::timeout` of 1 second.
libtest wrote `test NAME has been running for over 60 seconds` for both, and
neither test ended. The command `timeout 150` stopped each one at 150 seconds.

A limit inside a test therefore does not stop a future that never yields. The
tests of this workspace hold such limits. The function `settle` waits for at
most 5 seconds, and `crates/thunderbox/tests/cli.rs` waits for at most 30
seconds for a program in a process of its own. No limit of a test stops a loop,
or a call that never returns, in the process of the test itself.

A test that hangs therefore held its job until the limit of the job. That time
was 30 minutes, which is 4.3 times the slowest job of the last 74 runs that
passed. A macOS minute costs about ten times a Linux minute. No commit and no
issue of the repository records a test that hung. The limits therefore protect
the workflow from a cost that has not happened yet.

The comment above the limit of the job stated that macOS needs the larger part
of 30 minutes. No job of the last 100 runs took more than 7 minutes, so the
comment was false.

## Decision

The project runs the tests with nextest. nextest is a test runner that another
project publishes. It runs each test in a process of its own, and it stops a
test at a limit of time.

- `.config/nextest.toml` holds one profile, the profile `default`. The workflow
  and a person read the same profile.
- A test gets the mark SLOW after 30 seconds. nextest stops it after 4 such
  periods, so the limit of a test is 120 seconds. The log names the test with
  the mark TIMEOUT, and every other test still runs and reports its result.
- `retries = 1`. nextest runs a test that fails one more time. A pass on the
  second run passes the job, and the log marks the test as FLAKY.
- `fail-fast = false`. nextest runs every test, and it reports each failure.
- The command of section 4 of `CLAUDE.md` is `cargo nextest run --workspace`.
  The oldest job runs `cargo nextest run --locked --workspace`. A machine that
  holds no nextest runs `cargo test --no-fail-fast` in its place.
- nextest runs no doctest. The step `cargo test --doc` stays, and each job now
  runs each doctest one time. Before this record, the step `cargo test` also
  ran each doctest, so each job ran each doctest two times.
- The list of section 4 still holds ten commands. The command `cargo test` of
  that list became `cargo nextest run --workspace`.
- The shell of `flake.nix` holds `cargo-nextest` from nixpkgs.
- The workflow installs nextest with `taiki-e/install-action`. The step names
  the whole commit `796b71f44efba433c90f3fb578eeb2fc2e0c364c`, which the tag
  `v2.91.2` named on 2026-12-16. A comment beside the commit names the tag.
  The step names the release `cargo-nextest@0.9.151`.
- Each step of both workflows holds a limit of its own, and each limit is
  smaller than the limit of its job. The limits of the jobs stay: 30 minutes for
  `checks`, 10 minutes for `deploy`, and 30 minutes for `flake`.
- The build of the package of `flake.nix` keeps `cargo test`. Its tests have no
  limit of their own, and the limit of the step `nix flake check` stops a test
  that hangs.

### The limit of each step

The column "slowest time" holds the slowest time of the step in the 74 runs of
`checks` or the 16 runs of `flake` that passed between 2026-11-27 and
2026-12-16. Some of those runs found no cache. The probes are runs of this
change with no cache. The section "Measurements" gives each run.

| step | limit | slowest time that the limit covers | ratio |
|---|---|---|---|
| `Run the tests` | 15 minutes | 386 seconds, the probe on macOS with a test that hangs | 2.3 |
| `Run the tests with the oldest release` | 15 minutes | 364 seconds, the probe on macOS with a test that hangs | 2.5 |
| `Run clippy` | 5 minutes | 94 seconds, macOS | 3.2 |
| `Check that the oldest release compiles the workspace` | 5 minutes | 93 seconds, macOS | 3.2 |
| each other step of `checks` | 5 minutes | 39 seconds, `actions/deploy-pages` | 7.7 |
| `Build the package and the shell, and run the tests` | 15 minutes | 237 seconds | 3.8 |
| each other step of `flake` | 5 minutes | 5 seconds | 60 |

A test that hangs must reach its own limit before the step reaches its limit.
nextest then names the test before the limit of the step ends the job. A test
that hangs takes two limits of 120 seconds, because of the retry. The slowest
test step that passed took 252 seconds, and 252 plus 240 is 492 seconds. The
limit of 15 minutes is 1.8 times that sum.

Each other step takes 5 minutes, and no step of the two workflows gets less. A
smaller limit would save little, because GitHub rounds the time of a job up to
a whole minute. It would also stop a slow runner that works correctly.

### The limit of a test

The slowest test on a runner of GitHub took 43.3 seconds. That test is
`timeseries::inside_tests::no_form_writes_a_cell_outside_its_area_or_panics_at_any_size_up_to_120_by_12`
of `thunderbox-widgets`, in the Linux job with the oldest release. The limit of
120 seconds is 2.8 times that test. The same test was the slowest test of each
job in the table below.

| runner | the probe of a test, with no cache | the clean run |
|---|---|---|
| Linux, newest release | 28.0 seconds | 20.0 seconds |
| Linux, oldest release | 39.6 seconds | 43.3 seconds |
| macOS, newest release | 23.8 seconds | 30.0 seconds |
| macOS, oldest release | 26.3 seconds | 28.9 seconds |

The same test took 35.2 seconds on one macOS machine of a person, with 10
processors. The section "Measurements" names each run.

## The answers to the traps of the change

- **nextest runs no doctest.** The step `cargo test --doc` runs each doctest
  one time in each job. The count of 65 doctests of section 4 of `CLAUDE.md`
  did not fall. A doctest has no limit of time. The slowest step of the
  doctests took 10 seconds, and the limit of its step is 5 minutes.
- **A limit inside a test does not stop a future that never yields.** nextest
  stops the process of the test, so its limit stops such a future too. A new
  test needs no limit of its own.
- **The command `timeout` around `cargo test` ends every test together.** The
  project does not use that command. nextest ends the one test that hangs.
- **The first failure.** `fail-fast = false` makes nextest run every test. The
  log of a job holds the result of each test. The matrix keeps its `fail-fast`
  default, so a failure on Linux still cancels the macOS jobs.
- **A retry turns a test that fails by chance into a pass.** The owner chose
  one retry. The log still names such a test with the mark FLAKY, and the
  summary at the end of the step lists it. The cost: a reader must read the
  summary to see such a test, because the job passes. A test that hangs takes
  two limits, or 240 seconds, before the step fails.
- **Each test runs in a process of its own.** The workflow `checks` runs the
  tests with nextest alone. The build of the package in the workflow `flake`
  runs them with libtest, and so does a person with no nextest. In libtest, the
  tests of one target share one process. A test that reads the state of
  another test can therefore pass in one runner and fail in the other. The
  workflow `flake` starts only for a change to a file that its list `paths`
  names. Before this
  change, each test of the workspace passed in each runner.
- **The action of another project.** Issue #195 names the actions of other
  projects on tags that can move. The new step names a whole commit, so it does
  not widen that issue. The step `Install mdBook` keeps `@v2`, and issue #195
  stays open for it. The manifest of the action at that commit holds a hash of
  each file of nextest 0.9.151.
- **The time of a test on a runner.** libtest wrote no time for a test. nextest
  writes the time of each test, and the first run of this change gave the table
  above.
- **A run with no cache.** Each probe found no cache. The limits cover the
  times of the probes.
- **The oldest release.** The step `Install the release that Cargo.toml
  declares` writes `RUSTUP_TOOLCHAIN` to `GITHUB_ENV`. rustup reads that
  variable for the command `cargo` of every later step. nextest therefore
  builds and runs the tests with the release that the guard checked. One
  measurement on Linux ran
  `RUSTUP_TOOLCHAIN=1.88.0 cargo nextest run --locked --workspace`.
  It gave `3442 tests run: 3442 passed, 1 skipped`, and `cargo --version` with
  the same variable gave `cargo 1.88.0 (873a06493 2025-05-10)`.
- **The release of nextest in the workflow and in nixpkgs.** The workflow names
  0.9.151, and the nixpkgs of `flake.lock` holds 0.9.151 today. A command of
  `nix flake update` can give the shell a newer release. The workflow then
  keeps 0.9.151 until a person changes the line `cargo-nextest@0.9.151`.
  Dependabot raises the commit of the action, and it does not raise that
  number. A difference of the two releases can change the form of the log, or
  a default that `.config/nextest.toml` does not set. A test can then pass in
  the shell and fail in the workflow. Raise both places together, as section
  9.3 of `CLAUDE.md` states for mdBook.
- **`nix flake check`.** The build of the package keeps `cargo test`, so its
  tests have no limit of their own. nixpkgs has an option that runs nextest in
  the check phase. nextest runs no doctest, so the build would then lose 65
  doctests. The
  limit of 15 minutes of the step stops a test that hangs.

## Consequences

- A test that hangs costs at most 240 seconds of its step, and the log names
  it. Before this record, it cost 30 minutes of the job.
- The first run on macOS took more time than the median before the change.
  The step of the tests with the newest release took 181 seconds, and the
  median of `cargo test` was 112 seconds. Read the times of the next runs
  before a person decides on more work.
- Each job runs each doctest one time.
- A person who works on the code needs nextest. The shell of the flake holds
  it. A machine that holds no nextest runs `cargo test --no-fail-fast`, which
  has no limit for a test.
- A test that takes more than 120 seconds fails. Make such a test do less
  work. Or give it an override in `.config/nextest.toml`, and write the
  measurement of the test beside the override.
- A change to the release of nextest changes two places: the line
  `cargo-nextest@0.9.151` of `checks.yml`, and `flake.lock`.
- A new step of a workflow takes a limit of its own, from a measurement.

## Measurements

### The jobs before the change

The calls `gh api 'repos/rellen/thunderbox/actions/runs?per_page=100'` and
`gh api 'repos/rellen/thunderbox/actions/runs/ID/jobs'` read the last 100 runs,
from 2026-11-27 to 2026-12-16. The table holds the jobs that passed:

| job | runs | median | slowest |
|---|---|---|---|
| Linux, newest release | 74 | 2.1 minutes | 3.5 minutes |
| Linux, oldest release | 74 | 2.6 minutes | 4.8 minutes |
| macOS, newest release | 74 | 2.8 minutes | 6.8 minutes |
| macOS, oldest release | 74 | 3.0 minutes | 6.9 minutes |
| the flake on Linux | 16 | 3.1 minutes | 4.1 minutes |

The slowest test step was `Run the tests with the oldest release` on macOS,
with 252 seconds.

### The probe of the limit of a test

Run 49718486648, on 2026-12-16, of a branch that held this change and one more
commit. That commit added a test that sleeps for one hour, set `fail-fast:
false` on the matrix, and gave the action of the cache a new key. No job
therefore found a cache. Each of the four jobs wrote these lines:

```
   TRY 1 TMT [ 120.017s] (─────────) thunderbox-core::zz_probe_of_the_limit a_test_that_sleeps_past_the_limit_of_a_test
   TRY 2 TMT [ 120.014s] (3451/3451) thunderbox-core::zz_probe_of_the_limit a_test_that_sleeps_past_the_limit_of_a_test
     Summary [ 274.419s] 3451 tests run: 3450 passed, 1 timed out, 0 skipped
```

Those lines come from the macOS job with the newest release. The other jobs
gave these summaries:

| job | summary | time of the step |
|---|---|---|
| Linux, newest release | `3446 tests run: 3445 passed, 1 timed out, 1 skipped` | 313 seconds |
| Linux, oldest release | `3446 tests run: 3445 passed (1 slow), 1 timed out, 1 skipped` | 347 seconds |
| macOS, newest release | `3451 tests run: 3450 passed, 1 timed out, 0 skipped` | 386 seconds |
| macOS, oldest release | `3451 tests run: 3450 passed, 1 timed out, 0 skipped` | 364 seconds |

Each log wrote a `PASS` line for each other test, and each step returned the
code 100. The test that Linux skips is
`tests::a_client_on_a_machine_that_holds_no_certificate` of
`thunderbox-source-prometheus`, which exists on Linux alone. A few tests of
`thunderbox-source-sysinfo` exist on macOS alone.

### The probe of the limit of a step

Run 49720109955, on 2026-12-16, of a branch that held this change and one more
commit. That commit kept the Linux job with the newest release alone, and it
gave the action of the cache a new key. It also added `sleep 400` to the step
`Build the site`, which has a limit of 5 minutes. The log wrote:

```
The probe sleeps for 400 seconds.
##[error]The action 'Build the site' has timed out after 5 minutes.
```

The same job found no cache. Its steps took these times: `Run clippy` 47
seconds, `Run the tests` 129 seconds, `Run the doc tests` 1 second, and
`Build the documentation` 3 seconds. nextest wrote
`3445 tests run: 3445 passed, 1 skipped` after 74.7 seconds. The step of the
doctests wrote `31 passed`, `2 passed`, `1 passed`, `1 passed`, and
`30 passed`, which is 65 doctests.

### The jobs after the change

Run 49722258259, on 2026-12-16, of a branch that held this change alone. Each
job found the cache of `main`, and each job passed. The table compares each
job with the 74 runs before the change:

| job | before, median | before, slowest | after | the step of nextest | nextest summary |
|---|---|---|---|---|---|
| Linux, newest release | 2.1 minutes | 3.5 minutes | 2.1 minutes | 91 seconds | `3445 tests run: 3445 passed, 1 skipped`, 66.5 seconds |
| Linux, oldest release | 2.6 minutes | 4.8 minutes | 3.3 minutes | 162 seconds | `3445 tests run: 3445 passed (2 slow), 1 skipped`, 114.7 seconds |
| macOS, newest release | 2.8 minutes | 6.8 minutes | 4.4 minutes | 181 seconds | `3450 tests run: 3450 passed, 0 skipped`, 127.0 seconds |
| macOS, oldest release | 3.0 minutes | 6.9 minutes | 3.8 minutes | 176 seconds | `3450 tests run: 3450 passed, 0 skipped`, 129.3 seconds |

The step of the doctests of each job wrote `31 passed`, `2 passed`,
`1 passed`, `1 passed`, and `30 passed`, which is 65 doctests. No job wrote a
FLAKY line or a TIMEOUT line.

The step of the tests on macOS took 181 seconds with the newest release. The
median of the step `cargo test` before the change was 112 seconds. One run
cannot give a median, so the cost of nextest on macOS is not confirmed. A
probable cause is the start of one process for each test, which costs more on
macOS than on Linux.

## Designs that the project rejected

- **The limit of the job alone.** A test that hangs then holds the job for 30
  minutes. The log names no test, because libtest names a slow test and never
  stops it.
- **The command `timeout` around `cargo test`.** The command ends every test of
  the step together. The tests after the test that hangs then report no result.
- **A limit inside each test.** A limit of tokio did not stop a loop that never
  yields, in the probe of the section "Context". A new test can also omit the
  limit, and no check finds that omission.
- **nextest in the check phase of the package.** nextest runs no doctest, so the
  build would lose 65 doctests. The
  package also builds for a person who takes the overlay, with the nixpkgs of
  that person.
- **Two profiles, one for the workflow and one for a person.** A test would
  then meet one limit on the runner and another limit on the machine of a
  person. One profile keeps the two equal.
- **No retry.** The owner chose one retry. The log still names a test that
  fails by chance, and the job does not fail for it.
- **The action on the tag `@v2`.** A tag can move to another commit. Issue #195
  names that fault.
