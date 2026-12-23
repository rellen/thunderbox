# ADR 0183: One script of the project measures the frames and the processor time of the program

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. The owner chose Python, the self test as a tenth check, a runner of its own, and a test of `crates/xtask` that compares the two copies of the end of a frame. |
| Code | `scripts/measure.py`, the constant `END_OF_FRAME` and its comment in `crates/thunderbox/tests/cli.rs`, `crates/xtask/src/end_of_frame.rs`, the step `Confirm that each check of the measurement tool works` of `.github/workflows/checks.yml`, the list `fileset` of `default.nix` |
| Tests | `python3 scripts/measure.py --selftest`, and `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes`, `the_test_reads_the_bytes_of_each_form_of_the_constant`, and `a_form_that_the_test_cannot_read_returns_an_error` in `crates/xtask/src/end_of_frame.rs` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0101](0101-the-program-shows-each-frame-at-once-with-a-synchronized-update.md), [ADR 0136](0136-a-refresh-of-a-whole-count-of-seconds-starts-on-the-whole-second.md), [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md), [ADR 0175](0175-a-test-fails-when-a-file-of-the-repository-holds-a-line-of-a-conflict-marker.md) |

## Context

A frame is one complete draw of the cells of the screen. A pseudo-terminal is a
terminal that a program simulates for another program. The processor time of a
program is the sum of its user time and its system time.

Five texts gave a measurement of the program, and the repository held the
method of none of them:

- Section 5.1 of `docs/contributor/architecture.md` gave the frames and the
  processor time of a run. It stated "The measurement uses a script that the
  project does not hold". "A second script" measured the delay from the key
  `Tab`, and from a change of the window size, to the next frame.
- ADR 0094 gave the same frames and processor time. It stated "The command is
  a script that the project does not hold."
- ADR 0136 gave the time from each whole second to each frame, and the rows
  that each frame writes. It stated "The project does not hold the script."
- ADR 0156 stated "A script that the project does not keep ran each scene".
- ADR 0172 stated "Measurements 1 to 4 used two temporary tests that this
  change does not hold."

A runner outside the repository followed the steps of section 5.1 on Linux
x86_64, kernel 6.18, in a virtual machine with 4 processors. It gave the frames of ADR 0094 again, and a different processor time:

| build | frames in 10 seconds | frames that wrote no cell | processor time |
|---|---|---|---|
| `c5efc4c`, the commit before ADR 0094 | 95 to 96 | 85 | 4.25 to 4.85 percent |
| `0207e6c`, the commit of ADR 0094 | 11 | 0 | 0.81 to 0.90 percent |

On the same machine, `ffd3dca` used 1.92 to 2.17 percent, and `0207e6c` used
0.88 to 0.91 percent, with the same input. No text of the repository stated the
processor time of the program of that day. A later change could raise the cost
of the program, and nobody could compare the new cost with a record.

## Decision

1. **One tool.** The script `scripts/measure.py` makes each measurement of
   section 5.1 of `docs/contributor/architecture.md`, of ADR 0094, and of ADR
   0136:
   - the frames that end inside a stated time, and the frames of the whole
     run;
   - the frames among them that wrote no cell, and the frames that wrote a
     cell;
   - the processor time of the program, as a share of the time of the wall
     clock;
   - the delay from a key, and from a change of the window size, to the next
     frame, with the option `--actions`;
   - the time from each whole second of the wall clock to each frame, and the
     rows that each frame writes. The option `--frames` writes each frame.
2. **The input.** The tool takes the path of each program and the arguments
   after `--`. It also takes the size of the pseudo-terminal, the stated time,
   the count of the runs, and the keys. The default input is the input of ADR
   0094: 110 by 32 cells, 10 seconds, 3 runs, and the keys `q` and `y`.
3. **Runs in turns.** The tool runs two programs or more in turns, a stated
   number of runs each. It writes each run, and then the median of each measure
   for each program. The median of an even count of runs is the mean of the
   two middle values.
4. **The language.** The tool is Python 3, and it uses the standard library
   alone. The repository already needs Python 3 for `scripts/ste-lint.py` and
   `scripts/record-demo.py`. The tool runs on Linux and on macOS. It needs no
   valgrind, no strace, and no program of one operating system alone.
5. **The platform.** The tool writes the operating system, the count of
   processors, and the load average at the start. It also writes the release
   of Python, the path of each build, and the load average at the start of
   each run.
6. **The errors.** The tool returns 1 with a message in each of these cases:
   - a program does not start;
   - a program stops before the end of the stated time;
   - a program does not stop in 5 seconds after the keys;
   - the exit code of a program is not 0.

   It returns 2 for an argument that is not correct.
7. **No file.** The tool builds nothing, and it writes no file. A person builds
   each program and gives its path. The tool writes its result to the standard
   output, as Markdown tables.
8. **The tenth check.** `.github/workflows/checks.yml` runs
   `python3 scripts/measure.py --selftest` in the newest job, after the two
   commands of `scripts/ste-lint.py`. Section 4 of `CLAUDE.md` now lists ten
   checks. The self test needs no program of the workspace. It starts `/bin/sh`
   of the operating system in a pseudo-terminal.

## The answer to each trap

- **The rule of a frame that wrote no cell.** Section 5.1 named the sequence
  that resets the colours, the command that hides the cursor, and a command
  that moves the cursor. ADR 0101 added `ESC [?2026h` and `ESC [?2026l` to each
  frame. The tool splits the output at the end of each frame, so a frame never
  holds the sequence that resets the colours. A frame wrote no cell when it
  holds only `ESC [?2026h`, `ESC [?2026l`, `ESC [?25l`, and moves of the cursor
  of the form `ESC [ ROW ; COLUMN H`. Any other byte is a cell. A frame that
  clears the screen therefore wrote a cell. Section 5.1 now states the same
  rule. The comment of `END_OF_FRAME` in `crates/thunderbox/tests/cli.rs` also
  names the two sequences now.
- **Two copies of the end of a frame.** The tool holds its own copy of
  `END_OF_FRAME`. The test `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes`
  of `crates/xtask/src/end_of_frame.rs` reads the copy of
  `crates/thunderbox/tests/cli.rs` and the copy of the script. It returns an
  error when the bytes differ, and its message names both files. Each copy
  stands on one line, as printable characters and escapes of the form `\xNN`
  between two double quotes. A comment beside each copy states that form. The
  test returns an error for any other form. A later change therefore cannot
  hide a difference in a form that the test does not read. The test is part of
  `cargo test`, so each job of the workflow and the check phase of the flake
  run it. The list `fileset` of `default.nix` therefore holds
  `scripts/measure.py`.
- **The processor time of each child.** `getrusage(RUSAGE_CHILDREN)` adds the
  time of each child that stopped. The tool reads the time of each program
  alone with `os.wait4`, which returns the use of that one child.
- **Issue #189.** A failed `execv` in the child of `scripts/record-demo.py`
  runs the rest of the code of the parent, and that script returns 0. The
  runner of the tool catches each error in the child. The child writes the
  error into a pipe, and it then ends at once with `os._exit(127)`. The pipe
  closes when `execv` succeeds, so the parent reads no byte then. When the
  parent reads an error, it waits one second for the child. It then returns an
  error that names the program and the exit code of the child. A child that
  does not end in that second gets the signal `SIGKILL`, and the error states
  that fault. The parent closes the terminal after that wait, because the close
  sends the signal `SIGHUP` to a child that still runs. `scripts/record-demo.py`
  does not change, and issue #189 stays open.
- **The dialog of ADR 0156.** The key `q` opens the dialog, and the key `y`
  stops the program. The dialog draws frames after the stated time. The tool
  counts the frames inside the stated time, and it also writes the frames of
  the whole run. It sends the keys of `--quit` with a pause of 0.3 seconds
  between two keys. It sends no more keys after the program stops, so an older
  build that stops after `q` alone gets no error.
- **A processor time of another machine.** The tool writes the platform with
  each result. Section 5.1, the guide, and this record state that a processor
  time compares only with a processor time of the same machine.
- **A third runner.** The repository held two runners in a pseudo-terminal:
  `record` in `scripts/record-demo.py`, and the struct `Screen` in
  `crates/thunderbox/tests/cli.rs`. The tool holds a third. The section
  "Designs that the project rejected" states why the tool does not use the
  other two.

## Consequences

- A person runs the method of each measurement of section 5.1 again with one
  command, on Linux and on macOS.
- `docs/contributor/guide.md` has no section about the cost of the program.
  The section `## Check a change` names the tool, because a person reads that
  section before each commit.
- The older records keep their text. ADR 0094, ADR 0136, ADR 0156, and ADR
  0172 get no link to the tool, and no number of them changes. Each record
  states the measurement of its day, with the method of its day. A link in an
  older record would suggest that the tool made its numbers. Section 5.1 of
  `docs/contributor/architecture.md` names the tool. ADR 0094 points at that
  section for its method, and ADR 0136 points at the method of ADR 0094.
- Section 5.1 keeps the numbers of ADR 0094, and it adds the measurements of
  2026-12-16 with their platform. Section 5.2 adds the times of ADR 0136 for the
  head of `main` on that day.
- The tool sends each action of `--actions` at the middle of a second of the
  wall clock. The frame of a new second then does not meet the action. The
  first action comes 2.5 to 3.5 seconds after the start, and one action
  follows each second. The stated time must therefore be at least 3.5 seconds
  plus 2 seconds for each count of `--actions`. The tool returns an error for a
  shorter time. An action moves the selection, so a run with actions draws
  more frames. Its time to a frame of a panel row then measures nothing of use.
- The step of the workflow runs on Linux and on macOS. Each self test takes
  about 1.5 seconds.
- A change to the bytes at the end of a frame changes both copies. The test of
  `crates/xtask` names both files.

## Measurements

Each measurement used a debug build of `cargo build -p thunderbox`, with the
release of Rust that `rust-toolchain.toml` of each commit names. That release
is 1.100.0 for `c5efc4c` and `0207e6c`, and 1.100.1 for `1489331`, the head of
`main` on 2026-12-16. The code of the program at the head of this change is the
code of `1489331`.

The two platforms:

| platform | operating system | processors | Python | build |
|---|---|---|---|---|
| macOS | macOS 26, Darwin 25.6.0, arm64 | 10 | 3.14.6 | `nix develop -c cargo build -p thunderbox` |
| Linux | Linux 6.8.0, aarch64, Debian 13 in a container of the image `rust:1.100.0` | 6 | 3.13.5 | `cargo build --locked -p thunderbox` in the container, with the folder `target` in a volume of its own |

The Linux machine is a virtual machine of Colima on the same Mac. Colima runs a
Linux virtual machine for containers on macOS.

The first command ran three runs of each of the three builds, in turns:

```
python3 scripts/measure.py --runs 3 \
    ../c5efc4c/target/debug/thunderbox ../0207e6c/target/debug/thunderbox \
    target/debug/thunderbox -- dashboards/variables.toml
```

The medians, with the range of the processor time of the three runs, follow.
Each load average is the load average of one minute at the start of a run.

| platform | build | frames in 10 seconds | frames that wrote no cell | frames that wrote a cell | frames of the whole run | processor time | range of the processor time |
|---|---|---|---|---|---|---|---|
| macOS, load average 2.18 to 3.53 | `c5efc4c` | 93 | 82 | 11 | 94 | 5.70 percent | 5.53 to 5.87 percent |
| macOS | `0207e6c` | 11 | 0 | 11 | 11 | 1.18 percent | 1.06 to 1.22 percent |
| macOS | `1489331` | 11 | 0 | 11 | 13 | 2.23 percent | 2.13 to 2.41 percent |
| Linux, load average 0.46 to 1.77 | `c5efc4c` | 92 | 81 | 11 | 92 | 5.78 percent | 4.66 to 6.08 percent |
| Linux | `0207e6c` | 11 | 0 | 11 | 11 | 1.06 percent | 1.01 to 1.32 percent |
| Linux | `1489331` | 12 | 0 | 12 | 13 | 2.42 percent | 2.16 to 2.49 percent |

The result shows the change of ADR 0094 on both platforms. Before the change
the program drew more than 90 frames, and more than 80 of them wrote no cell.
After the change it drew 11 frames, and each of them wrote a cell. `1489331`
drew 11 or 12 frames in the 10 seconds, and 13 or 14 frames in the whole run.
It used about twice the processor time of `0207e6c` on both platforms. Nobody
measured the cause.

The same runs gave the times of ADR 0136 for `1489331`:

| platform | time from the whole second to the frame of the time now | time from the whole second to the frame of the new numbers |
|---|---|---|
| macOS | 21.1 milliseconds | 21.8 milliseconds |
| Linux | 20.8 milliseconds | 21.9 milliseconds |

The second command measured the delay on `1489331`, three runs on each
platform:

```
python3 scripts/measure.py --runs 3 --seconds 15 --actions 5 \
    target/debug/thunderbox -- dashboards/variables.toml
```

| platform | action | shortest delay | median delay | longest delay |
|---|---|---|---|---|
| macOS, load average 2.68 to 6.92 | the key `Tab` | 7.2 milliseconds | 7.6 milliseconds | 20.3 milliseconds |
| macOS | a change of the window size | 7.6 milliseconds | 9.1 milliseconds | 23.8 milliseconds |
| Linux, load average 0.28 to 0.47 | the key `Tab` | 7.9 milliseconds | 12.0 milliseconds | 24.1 milliseconds |
| Linux | a change of the window size | 8.0 milliseconds | 13.5 milliseconds | 24.9 milliseconds |

Each change of the window size drew a frame. The kernel of each platform
therefore sent `SIGWINCH` after the request `TIOCSWINSZ` of the tool.

The self test passed on both platforms. On macOS it passed with three
releases of Python: 3.9.6 of the operating system, 3.14.6 of Homebrew, and
3.14.10 of `nix develop`. On Linux it passed with 3.13.5 of the container.

Section 4.3 of `CLAUDE.md` asks for a check of each rule. Each change below
went into a copy of the script, and `python3 scripts/measure.py --selftest`
then returned 1:

| change of the code | checks of the self test that failed |
|---|---|
| a frame holds its own end | the split, and the program that stops after the keys |
| the part after the last end is a frame | the split |
| the sequences of ADR 0101 leave the list `NO_CELL` | the frame of all four sequences, and each frame of one sequence of ADR 0101 |
| the hidden cursor leaves the list | the frame of all four sequences, the frame of `ESC [?25l`, and the program that stops after the keys |
| the move of the cursor leaves the list | the frame of all four sequences, and the frame of one move |
| one character is not a cell | the two frames of one character, and the program that stops after the keys |
| the median takes the upper middle value | the median of an even count of runs |
| the median takes the lower middle value | the median of an even count of runs |
| the child does not call `os._exit(127)`, the fault of issue #189 | the program that cannot start |
| the parent ignores the error of the child | the program that cannot start |
| the parent closes the terminal before it waits for the child | the slow end of a failed start |
| a stop before the end of the stated time is no error | the program that stops early |
| an exit code that is not 0 is no error | the exit code that is not 0 |
| the processor time comes from `getrusage(RUSAGE_CHILDREN)` | the processor time of each program alone |

The row of the terminal records a fault that a later change repaired. The first
form of the script closed the terminal before the wait. On macOS, 8 of 1,345
failed starts then gave the code -1, which is the signal `SIGHUP`, in place of
127. With the wait first, 0 of 1,169 starts did so.

Each change below then ran `cargo test --no-fail-fast -p xtask`. No other
crate depends on `xtask`.

| change of the code | tests that failed |
|---|---|
| the copy of the script holds `ESC [1m` in place of `ESC [0m` | `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes` |
| the copy of `cli.rs` holds a second `ESC [0m` | `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes` |
| the reader drops each escape | `the_test_reads_the_bytes_of_each_form_of_the_constant` |
| the reader takes the first of two lines | `a_form_that_the_test_cannot_read_returns_an_error` |
| the reader accepts an escape that is not `\xNN` | `a_form_that_the_test_cannot_read_returns_an_error` |
| the reader accepts a line with no second quote | `a_form_that_the_test_cannot_read_returns_an_error` |

The message of the first row was this text:
`The constant END_OF_FRAME of crates/thunderbox/tests/cli.rs holds "\u{1b}[39m\u{1b}[49m\u{1b}[59m\u{1b}[0m", and the constant of scripts/measure.py holds "\u{1b}[39m\u{1b}[49m\u{1b}[59m\u{1b}[1m". Make the two copies equal.`

## Designs that the project rejected

- **A command of `xtask` in Rust.** `cargo xtask` already runs on both
  platforms. The crate `xtask` holds no library for a pseudo-terminal. The
  read of the time of one child needs `wait4`, through a new dependency or
  through `unsafe` code. Each run of the tool would also compile the crate
  first. The owner of the project chose Python.
- **The function `record` of `scripts/record-demo.py`.** That function writes a
  cast file, and it reads the output as text. The tool needs the bytes and the
  time of each read. The function also holds the fault of issue #189, and it
  kills the program with `SIGKILL`, so it reads no exit code. The owner of the
  project chose to leave that script as it is.
- **The struct `Screen` of `crates/thunderbox/tests/cli.rs`.** That struct
  lives in a test of the program, and it starts the build of the same
  workspace. It cannot run an older build, and it cannot run two builds in
  turns.
- **`getrusage(RUSAGE_CHILDREN)`.** The call adds the time of each child that
  stopped. The self test measured the fault: with that call, a program that
  waited for a line used 0.409 seconds, and the program before it used 0.404
  seconds. With `os.wait4`, the program that waited used less than half of the
  time of the program before it.
- **A frame with no character after the removal of each escape sequence.** The
  runner outside the repository used that rule. A frame that only clears the
  screen holds no character, and it still changes each cell. The tool therefore
  names each sequence that a frame of no cell can hold.
- **The list of section 5.1 as it stood.** That list did not name the two
  sequences of ADR 0101. Each frame of today holds them, so the list counted
  each frame as a frame that wrote a cell.
- **A second copy of `END_OF_FRAME` with no test.** The two copies could then
  differ, and the tool would count no frame. Nothing would report the fault.
