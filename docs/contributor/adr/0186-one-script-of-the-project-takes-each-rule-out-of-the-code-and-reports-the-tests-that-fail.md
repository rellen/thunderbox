# ADR 0186: One script of the project takes each rule out of the code and reports the tests that fail

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. The owner chose Python, nextest as the default test command, a copy of the main tree with a build folder of its own, and the self test as an eleventh check. |
| Code | `scripts/mutate.py`, the files of `docs/contributor/mutants`, the step `Confirm that each check of the mutation tool works` of `.github/workflows/checks.yml`, sections 4 and 4.3 of `CLAUDE.md` |
| Tests | `python3 scripts/mutate.py --selftest`. The file `docs/contributor/mutants/0186-the-script.toml` takes each rule of the script out of the code, and `docs/contributor/mutants/0186-three-results.toml` holds the three mutants of the section "Measurements". |
| Related | [ADR 0032](0032-each-rule-of-the-path-of-an-area-holds-a-test.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0183](0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md) |

## Context

A mutant is a copy of the code with one exact change. Section 4.3 of
`CLAUDE.md` calls such a change "take the rule out of the code". The mutant is
caught when at least one test fails. It is missed when every test runs and
passes. It is unviable when the build returns an error, so no test of the
changed code runs. A file of mutants is a file that lists mutants. The main
tree is the directory of the clone where a person edits the code.
cargo-mutants is a tool that another project publishes, and it writes mutants
itself.

Before this record, each record ran the step of section 4.3 by hand, and no
file kept an exact change:

- The repository held no tool that applies a mutant, runs the tests, and
  reports the result. `git grep` found one line of cargo-mutants, the line
  `**/mutants.out*/` of the template of `.gitignore` in the first commit.
- 58 of the 184 records reported the step of section 4.3, and each record
  stated each mutant in prose. The table of ADR 0157 holds 16 rows, for example
  "the count rule (any count of 1 or more)". A reader who wants the same result
  must write each change again.
- A reader ran the step 47 times by hand for ADR 0157, with
  `cargo test --no-fail-fast` each time. One test failed in 4 runs of 47 under
  mutants with no relation to it, and it passed alone three times. A test of
  `crates/thunderbox/tests/cli.rs` failed in one run while other builds loaded
  the machine. The reader removed both from the table by hand.

These measurements came from a Linux x86_64 virtual machine with 4
processors, kernel 6.18, with release 1.100.1 of Rust:

- One mutant by hand took 91 seconds. The mutant changed `if high > low` to
  `if high >= low` in `apply_limits` of
  `crates/thunderbox-widgets/src/timeseries.rs`. `cargo test --no-fail-fast`
  returned 101, and two tests failed:
  `timeseries::tests::a_limit_of_the_panel_that_is_not_correct_leaves_the_axis_alone`
  and
  `timeseries::line_tests::a_chart_of_one_row_colours_each_cell_of_a_line_by_the_value_of_its_column`.
  The run with no mutant took 148 seconds, and it passed 3510 tests.
- The exit code alone cannot tell a caught mutant from an unviable mutant. The
  mutant `plot.y_bounds = [low, high, low];` of the same function does not
  compile. `cargo test --no-fail-fast` returned 101 after 2 seconds. It wrote
  no line `test result`, and it wrote `could not compile` two times.
- The directory `target` of one clone held 6.2 gigabytes after those builds. A
  gigabyte here holds 1024 times 1024 times 1024 bytes.

Since then, ADR 0184 made `cargo nextest run --workspace` the test command of
section 4. nextest is a test runner that another project publishes. It runs a
test that fails one more time. A test that fails both times gets the mark
`FAIL`. A test that fails the first time and passes the second time gets the
mark `FLAKY`, and the run passes. A test that reaches the limit of 120 seconds
gets the mark `TMT`.

## Decision

1. **One tool.** The script `scripts/mutate.py` reads a file of mutants. For
   each mutant it applies the change, runs a test command, and reports one
   result. It names each test that failed. The text at the start of the script
   states each option and each exit code.
2. **The language.** The script is Python 3.11 or newer, with the standard
   library alone. It reads TOML with the module `tomllib`, which Python holds
   from release 3.11. `scripts/record-demo.py` already imports that module. The
   script runs on Linux and on macOS.
3. **The file of mutants.** A file of mutants is a TOML file. Each table
   `[[mutant]]` holds these keys:
   - `file`: the path of the file, from the root of the repository;
   - `find`: the exact text of that file. It must occur exactly one time;
   - `replace`: the text that replaces it;
   - `rule`: the rule that the mutant takes out of the code. This key is
     optional;
   - `expect`: the result that the file expects. This key is optional, and the
     default is `caught`;
   - `reason`: the reason for each value of `expect` other than `caught`.

   The key `command` at the top of the file names the test command of the
   file. The script returns an error for a key that does not exist, so it
   reports a key with a wrong name.
4. **The place of a file of mutants.** The folder `docs/contributor/mutants`
   holds each file. The name of a file starts with the number of its record,
   as `0186-three-results.toml` does. The field `Tests` of the record names
   each file, so a reader runs it again with one command.
5. **The results.** The script reports one of five results for each mutant:
   - caught: at least one test failed;
   - missed: the command returned 0, and no test failed;
   - unviable: the output holds the line `error: could not compile`;
   - timeout: the command reached the limit of time of the mutant;
   - unknown: the command returned an error, and its output names no test
     that failed and no error of the build.

   The script applies the rules in this order: timeout, unviable, caught,
   missed, unknown.
6. **The test command.** The default command is
   `cargo nextest run --workspace`, as section 4.3 states. The option
   `--command` and the key `command` give another command. The shell `/bin/sh`
   runs the command in the copy. The script reads the output of nextest and
   the output of libtest in each run, so it needs no option for the runner.
   libtest is the test runner of `cargo test`.
7. **A copy of the main tree.** The script never writes a file of the main
   tree, and it never writes the index of git. It writes these directories,
   and `.gitignore` names `target`, so git tracks none of them:
   - `target/mutate/tree`: the copy. It holds each file that
     `git ls-files -co --exclude-standard` names, so each change that a person
     did not commit is part of the copy;
   - `target/mutate/target`: the build folder of the copy, through
     `CARGO_TARGET_DIR`. It stays between runs;
   - `target/mutate/logs`: the output of the command with no mutant, and of
     each mutant;
   - `target/mutate/lock`: the lock of one run.
8. **The run with no mutant.** The script first runs the command on the copy
   with no mutant, and each test must pass. That run has no limit of time,
   because the first run builds the whole workspace. The default limit of time
   of each mutant is two times the time of that run, plus 300 seconds. The
   option `--limit` replaces it.
9. **The exit codes.**

   | code | meaning |
   |---|---|
   | 0 | Each mutant gave the result that the file expects. A file with no key `expect` therefore returns 0 only when each mutant was caught. |
   | 1 | A mutant gave a result that the file does not expect. For example, a mutant with no key `expect` was missed, unviable, timeout, or unknown. |
   | 2 | The file of mutants or an argument is not correct. The script found the fault before it copied or built anything. |
   | 3 | The script cannot run: another run holds the lock, git returned an error, the run with no mutant did not pass, or the script met a fault of its own. |
   | 130, 143, 129 | Ctrl+C, the signal `SIGTERM`, or the signal `SIGHUP` stopped the script. The code is 128 plus the number of the signal. |

10. **The eleventh check.** `.github/workflows/checks.yml` runs
    `python3 scripts/mutate.py --selftest` in the newest job, after the self
    test of `scripts/measure.py`, with a limit of 5 minutes. Section 4 of
    `CLAUDE.md` now lists eleven checks. The self test needs git, and no build
    of the workspace.
11. **cargo-mutants.** The project does not take cargo-mutants as a check. The
    section "Designs that the project rejected" gives the measurements.
12. **The older records.** No older record gets a file of mutants. Section 8.2
    of `CLAUDE.md` states that a record never changes. A new record that uses
    the step of section 4.3 gets a file of mutants.

## The answer to each trap

- **The exit code of a build error is the exit code of a failed test.** cargo
  returns 101 for both. The script reads the output. The line
  `error: could not compile` gives the result unviable, also when the output
  names a test that failed. A target that does not compile runs none of its
  tests, so a failed test of another target does not catch the mutant.
- **A test that fails by chance.** nextest tries a test that fails one more
  time. The script reads the summary of nextest. A test with the mark `FAIL`,
  `TMT`, or any other status of a failure catches the mutant. A test with the
  mark `FLAKY` does not catch it. The script names each flaky test apart, so a
  mutant whose only failures are flaky gets the result missed, and the code 1.
  A reader then reads the flaky test, and runs the file again. libtest tries no
  test again. The run with no mutant shows a test that fails with no mutant,
  and the script returns 3 for it.
- **A test that reaches the limit of nextest.** The mark `TMT` catches the
  mutant, because the test did not pass. The table writes the mark beside the
  name of the test.
- **A mutant in the main tree.** The script writes the copy alone. A stop that
  the script cannot catch, such as the signal `SIGKILL`, can leave a mutant in
  the copy. Each run starts with a sync of the copy: the script writes each
  file whose bytes differ from the main tree, and it removes each file that the
  main tree does not hold. The next run therefore repairs the copy. An editor,
  `cargo build`, and `git commit -a` read the main tree, so none of them reads
  a mutant.
- **A person who edits the main tree during a run.** The run tests the copy of
  the moment of its start. The report names the commit, and it states when the
  copy holds a change that no commit holds.
- **The lock of the build folder of Cargo.** The copy has its own build folder.
  A run therefore never waits for the `cargo build` of a person, and a person
  never waits for a run. The first run builds the whole workspace one time. The sync
  writes only a file whose bytes differ, so a later run builds only the crates
  that changed.
- **The time of a restored file.** Cargo compares the time of each source file
  with the time of its last build. The script writes each restored file with
  the time now. Cargo therefore builds that file again before the next
  mutant. A restored file with its old time would let Cargo keep the build of
  the mutant, and the next mutant would test two changes.
- **Two runs in one build folder.** The script takes a lock on
  `target/mutate/lock` with `flock`. A second run returns 3 at once, and it
  names the lock. The system frees the lock when the process ends, also after
  the signal `SIGKILL`. A command that outlives a run after `SIGKILL` holds
  the lock of Cargo on the build folder, so the next run waits for it.
- **The programs that a test starts.** The command runs in a session and a
  process group of its own, so Ctrl+C in a terminal reaches the script alone.
  A test of `crates/thunderbox/tests/cli.rs` starts the program in a
  pseudo-terminal, and that program starts a session of its own, so it leaves
  the group. The script therefore reads the tree of the processes, from
  `/proc` on Linux and from `ps` on macOS. It sends `SIGTERM` to the group and
  to each process below the command. After 5 seconds it sends `SIGKILL`. It
  then restores the file of the copy. After a command that ends by itself, the
  script sends `SIGKILL` to each process that stays in the group.
- **A loop that never ends.** The limit of time of each mutant stops the
  command, and the mutant gets the result timeout. A test that hangs under
  nextest reaches the limit of nextest first, after 120 seconds for each try.
  The default limit adds 300 seconds to two runs with no mutant, so nextest can
  name such a test. cargo-mutants chose a limit of 189 seconds for a run with
  no mutant of 37 seconds.
- **A mutant that changes no result.** A missed mutant can be a mutant that no
  test can catch, because the program does the same thing. A reader judges each
  missed mutant. The key `expect = "missed"` with a `reason` records that
  judgment, and the file then returns 0 again.
- **The filter of a tool selects other code.** A file of mutants names each
  change exactly, so no filter selects a mutant. The option `--list` writes the
  line of each text, the text, and the text that replaces it. It runs nothing.
- **The doctests.** nextest runs no doctest. The default command therefore runs
  none. The option `--command 'cargo test --doc'` runs the doctests of a file
  of mutants, and the script reads the output of libtest. The command
  `cargo test --no-fail-fast` runs the tests and the doctests together.

## Consequences

- A record that takes the step of section 4.3 holds a file of mutants. A
  reader runs the step again with one command, and gets the same table.
- The first run builds the whole workspace in `target/mutate/target`. The
  section "Measurements" gives the space on disk. `cargo clean` removes it with
  the rest of `target`.
- The script names a test by the name that the runner writes. nextest writes
  the binary and the test, as
  `thunderbox-widgets timeseries::tests::a_limit_of_the_panel_that_is_not_correct_leaves_the_axis_alone`.
  libtest writes the test alone.
- The script reads the summary of nextest 0.9.151. A new release of nextest can
  change the form of a line. The self test holds the output of that release, so
  it does not show such a change. The run with no mutant shows it: the script
  then names no runner, and it states that a failed test gets the result
  unknown.
- The self test writes its checks in the form of libtest, so the script can
  read its own self test as a test command. The file
  `docs/contributor/mutants/0186-the-script.toml` uses that form.
- The step of the workflow runs on Linux and on macOS. Each run starts a
  process that ignores `SIGTERM`, so the self test waits 5 seconds two times.

## Measurements

The measurements of 2026-12-16 used two platforms:

| platform | operating system | processors | Python | test runner |
|---|---|---|---|---|
| macOS | macOS 26, Darwin 25.6.0, arm64 | 10 | 3.14.10 of `nix develop` | nextest 0.9.151, and libtest of release 1.100.1 |
| Linux | Linux 6.8.0, aarch64, Debian 13 in a container of the image `rust:1.100.1` | 6 | 3.13.5 | libtest of release 1.100.1 |

The Linux machine is a virtual machine of Colima on the same Mac. Colima runs a
Linux virtual machine for containers on macOS. Other builds loaded the Mac
during each run. The load average of one minute on the Mac was 35 to 140, so
each time below is slow and noisy.

**The three mutants.** Each run used this command, from the root of the
repository:

```
python3 scripts/mutate.py docs/contributor/mutants/0186-three-results.toml
```

The runs with libtest added `--command 'cargo test --no-fail-fast'`. Commit
`a60cb6f` holds no `.config/nextest.toml`, so its run used libtest alone. Each
run started with an empty build folder, so the run with no mutant built the
whole workspace.

| platform | code | command | run with no mutant | mutant 1 | mutant 2 | mutant 3 | whole run | load average at the start and at the end |
|---|---|---|---|---|---|---|---|---|
| macOS | this change on `a65db92` | nextest | 190.5 seconds | caught, 124.1 seconds | unviable, 2.1 seconds | missed, 154.9 seconds | 472.8 seconds | 35.5, 51.9 |
| macOS | `a60cb6f` | libtest | 454.7 seconds | caught, 212.0 seconds | unviable, 4.0 seconds | missed, 184.0 seconds | 862.1 seconds | 39.6, 49.3 |
| Linux | this change on `a65db92` | libtest | 488.4 seconds | caught, 821.8 seconds | unviable, 21.0 seconds | missed, 271.8 seconds | 1596 seconds | 0.8, 4.0 in the virtual machine |

Mutant 1 changes `if high > low` to `if high >= low`. Each run named the same
two tests that the section "Context" names, and no other test. nextest wrote
each name with its binary, as
`thunderbox-widgets timeseries::tests::a_limit_of_the_panel_that_is_not_correct_leaves_the_axis_alone`.
Mutant 2 changes `plot.y_bounds = [low, high];` to
`plot.y_bounds = [low, high, low];`. Mutant 3 changes the comment
`// The panel draws inside the buffer only.` to
`// The panel draws inside the buffer alone.` Each run returned 0, because each
mutant gave the result that the file expects. No test was flaky. The run with
no mutant of nextest passed 3450 tests.

**The space on disk.** `du -sh` counted these sizes after each run:

| platform | command | the copy `target/mutate/tree` | the build folder `target/mutate/target` |
|---|---|---|---|
| macOS | nextest | 9.4 mebibytes, 486 files | 2.4 gibibytes |
| macOS | libtest | not measured | 2.4 gibibytes |
| Linux | libtest | 9.7 mebibytes, 488 files | 4.5 gibibytes |

A mebibyte holds 1024 times 1024 bytes, and a gibibyte holds 1024 times 1024
times 1024 bytes. The first sync wrote each file of the copy in 0.2 seconds on
macOS and in 1.3 seconds on Linux.

**The self test.** `python3 scripts/mutate.py --selftest` ran 50 checks, and
each check passed:

| platform | Python | time | load average of one minute at the start |
|---|---|---|---|
| macOS | 3.14.10 of `nix develop` | 16.5 to 20.5 seconds in three runs, with the start of the shell | 21.5 to 22.0 |
| macOS | 3.14.6 of Homebrew | 18.2 seconds | 22.0 |
| Linux | 3.13.5 of the container | 15.6 seconds | 3.2 in the virtual machine |

Two checks start a process that ignores `SIGTERM`, and each one waits the 5
seconds before `SIGKILL`. Those two checks take about half of the time.

**The rules of the script.** Section 4.3 of `CLAUDE.md` asks for a check of
each rule. The file `docs/contributor/mutants/0186-the-script.toml` holds one
mutant for each rule of the script. The script ran that file with its own self
test as the command:

```
python3 scripts/mutate.py docs/contributor/mutants/0186-the-script.toml
```

The run with no mutant took 20.2 seconds, and the whole run took 1027.6
seconds. The load average of one minute was 70.4 at the start and 66.1 at the
end. Each of the 34 mutants was caught. Each row below gives the rule, the
change, and the checks of the self test that failed:

| rule | change of the code | checks of the self test that failed |
|---|---|---|
| a build that returns an error is unviable, also beside a failed test | the rule of unviable applies only when no test failed | the build error beside a failed test, the unviable mutant in a run, the code 0, and the code 1 of an unviable mutant |
| the script finds the line of cargo for a crate that does not compile | the pattern looks for `could not build` | the same four checks |
| a failed test catches the mutant | a failed test catches nothing | the failed test of libtest, the caught mutant in a run, the code 0, and the mutant that nextest catches |
| a mutant is missed only when the command returns 0 | each run with no failed test is missed | the two checks of the result unknown |
| a command that reaches the limit gives the result timeout | the result ignores the limit | the two checks of the result timeout |
| a flaky test of nextest does not catch the mutant | the script looks for the mark `FLAKEY` | the flaky test of the summary, the output inside the output of nextest, and the two checks of a flaky test alone |
| each other status of the summary of nextest is a failed test | no status is a failed test | the mark `FAIL`, the mark `TMT`, the output inside the output of nextest, and the mutant that nextest catches |
| the script reads the summary of nextest alone | the script reads each line of the output of nextest | the flaky test of the summary, and the output inside the output of nextest |
| a line of libtest starts the line | the pattern accepts spaces at the start | the same two checks |
| the script removes each sequence of colour | the script reads the colour | the line of libtest with colour |
| the text of a mutant occurs exactly one time | a text that occurs two times is correct | the text that occurs two times. The run then made the folder `target/mutate`, so each later check of a fault of the file failed too |
| a mutant changes its text | a mutant can keep its text | the text that the mutant does not change, and the later checks of a fault of the file |
| a mutant holds no key that does not exist | the script accepts each key | the key that does not exist, and the later checks of a fault of the file |
| a mutant that expects another result than caught states the reason | no reason is necessary | the result with no reason, and the check of `--list` |
| the default expected result is caught | the default is missed | the check of `--list` and each check of the normal run |
| a mutant names a file that the copy holds | the script accepts each file | the file that git ignores, and the later checks of a fault of the file |
| git writes no index for the script | `GIT_OPTIONAL_LOCKS=1` | the index after a run, after the limit, and after Ctrl+C |
| the copy holds each new file that git does not ignore | `git ls-files -c` | the content of the copy |
| the copy holds no file that git ignores | `git ls-files -co` with no `--exclude-standard` | the file that git ignores, the later checks of a fault of the file, and the content of the copy |
| the script writes a file of the copy only when its bytes differ | the script writes each file | the time of a file that does not change |
| the copy holds no file that the main tree does not hold | the script removes no file of the copy | the content of the copy, and the command that fails with no mutant |
| the command builds in the build folder of the copy | the script sets no `CARGO_TARGET_DIR` | the build folder of the copy |
| a second run at the same time returns an error | the script takes no lock | the second run at the same time |
| each test passes with no mutant first | the script ignores the run with no mutant | the command that fails with no mutant |
| the default limit adds 300 seconds | the limit adds 30 seconds | the default limit |
| the script stops a command at the limit | the script never stops a command | the mutant that reaches the limit |
| the command runs in a session and a process group of its own | `start_new_session=False` | the process that the command leaves in its group, and the mutant that reaches the limit |
| the script also ends each process below the command | the script reads no tree of the processes | the end of each process at the limit and after Ctrl+C |
| the signal `SIGKILL` follows the signal `SIGTERM` | no `SIGKILL` | the same two checks |
| a process that the command leaves in its group ends after the command | no signal after the end of the command | the process that the command leaves in its group |
| the copy holds the text of the main tree after each mutant | no restore | seven checks of the normal run and of Ctrl+C |
| a restored file gets the time now | `shutil.copy2` from the main tree, which keeps the old time | the restored file that is newer than the build of the mutant |
| a signal gives the code 128 plus the number of the signal | the code 1 | the code 130 of Ctrl+C |
| a result that the file does not expect gives the code 1 | the code 0 | each check of the code 1 |

The first run of that file found one fault of the self test. ps of macOS can
write an empty state for a process that it may not read. The function `alive`
then treated a process that still ran as a process that stopped. The mutant
that sends no signal after the end of the command therefore gave the result
missed, and the script returned 1. The function now treats an empty state as a
process that runs. Each later run of the file caught each mutant.

One rule has no check. The script checks again that the copy holds the text of
each mutant exactly one time before it applies the mutant. That check guards
against a change of the main tree between the read of the file of mutants and
the sync of the copy. The self test cannot make that change at the right
moment.

## Designs that the project rejected

- **A mutant in the main tree, with a restore at the end.** A stop by
  `SIGKILL`, or a fault of the machine, leaves the mutant in the main tree. An
  editor, `cargo build`, or `git commit -a` then reads it. A person also cannot
  edit the main tree during the run.
- **A worktree of git as the copy.** `git worktree add` writes into the folder
  `.git` of the repository. A worktree also holds no change that a person did
  not commit, so a person must commit before a run.
- **The build folder of the main tree.** Cargo holds a lock on that folder
  while it builds, so a person and a run wait for each other. Each run also
  builds again each crate that the other changed.
- **The exit code alone.** cargo returns 101 for a build error and for a test
  that fails. A tool that reads the exit code alone counts an unviable mutant
  as caught.
- **The count of the failed tests alone.** A build error runs no test, so such
  a tool counts an unviable mutant as missed.
- **A flaky test as a catch.** A test that fails by chance then catches each
  mutant of its run. ADR 0157 measured such a test in 4 runs of 47.
- **A restored file with its old time.** Cargo then keeps the build of the
  mutant. The mutant `shutil.copy2` of the file
  `0186-the-script.toml` measured the fault: the check "a restored file is
  newer than the build of the mutant before it" failed.
- **An end of the process group alone.** A program in a pseudo-terminal starts
  a session of its own, so the signal of the group does not reach it. The
  mutant `pids = []` of the same file measured the fault.
- **A command of `xtask` in Rust.** Each run would compile the crate `xtask`
  first, and the crate holds no library to read the tree of the processes. The
  owner of the project chose Python.
- **cargo-mutants as a check.** cargo-mutants 27.1.0 writes 6070 mutants for
  the workspace with `cargo mutants --list`:

  | crate | mutants |
  |---|---|
  | `thunderbox-widgets` | 3238 |
  | `thunderbox-core` | 829 |
  | `thunderbox-dashboard` | 560 |
  | `thunderbox-source-sysinfo` | 421 |
  | `thunderbox` | 362 |
  | `thunderbox-source-testdata` | 316 |
  | `xtask` | 218 |
  | `thunderbox-source-prometheus` | 102 |
  | `thunderbox-source` | 24 |

  The command
  `cargo mutants --file crates/thunderbox-widgets/src/timeseries.rs --re 'apply_limits$' --output DIR`
  tested 5 mutants in 275 seconds, on the Linux machine of the section
  "Context". The run with no mutant took 24 seconds to build and 37 seconds to
  test. The tool set a limit of 189 seconds for the tests of each mutant. The
  filter selected the three mutants of `apply_limits`, and two mutants that
  delete the field `height` of a `Rect` in two other functions. The result was
  4 caught and 1 missed. The missed mutant deletes the field `height` in
  `TimeSeriesPanel::moves_by_cells_in`, and nobody checked whether it can
  change a result. At about 43 seconds for each mutant, the 6070 mutants take
  about 72 hours. That time is inferred. cargo-mutants also writes its own
  mutants, and a record states the rule that its own change takes out. A
  person can still run cargo-mutants on a small filter. Read the list of the
  filter first.
