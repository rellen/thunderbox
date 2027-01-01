# ADR 0185: The store of sysinfo saves its samples to a file and reads them at the start

| field | value |
|---|---|
| Status | Accepted. [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md) replaces the rule for the part of a write that holds the lock of the store. [ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md) replaces the rules for a file that the program cannot read and for the report of a fault. [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) replaces the rule for the one file and for its whole write. |
| Recorded | 2026-12-16 |
| Source | The owner of the project answered the question of ADR 0182 on 2026-12-16. The owner chose a file, the columns of ADR 0182 in gzip with no `pco`, the default folders of Linux and macOS, a write each 60 seconds and at the exit, a file that is on by default, and three ways to turn it off. |
| Code | `crates/thunderbox-source-sysinfo/src/file.rs`, the format; `crates/thunderbox-source-sysinfo/src/keeper.rs`, the lock, the read, the thread that writes, and the key of the machine; `History::restore`, `History::series`, and the reduced path of `History::range` in `crates/thunderbox-source-sysinfo/src/history.rs`; the option `store` and the methods `open_store_file`, `close_store_file`, `store_file_fault`, and `keeps_store_file` in `crates/thunderbox-source-sysinfo/src/lib.rs`; `crates/thunderbox/src/store_file.rs`, the place and the sentences; `parse_arguments`, `option_value`, `run`, `HELP`, and the field `store` of `StatusFacts` and of `RowFacts` in `crates/thunderbox/src/main.rs`; `build_with_machines` in `crates/thunderbox/src/sources.rs`; the function `program` in `crates/thunderbox/tests/cli.rs`. ADR 0187 replaced `History::series` with `History::snapshot`, and the write of the keeper now calls `file::write`. |
| Tests | The 17 tests of `file.rs`, the 10 tests of `keeper.rs`, and the 19 tests of `store_file.rs`. The tests whose names start with `a_restore_`, and `a_reduced_step_that_holds_only_a_hole_returns_a_hole`, in `history.rs`. `a_chart_draws_a_hole_for_the_time_while_the_program_did_not_run`, `a_second_data_source_on_one_file_keeps_no_file_and_the_drop_lets_the_lock_go`, `the_fault_of_a_write_reaches_the_caller`, and the two tests of the option `store` in `lib.rs`. The tests of the store file in `crates/thunderbox/tests/cli.rs`, the table of `parse_arguments`, and `the_status_row_writes_the_sentence_of_the_store_file_before_the_keys` in `main.rs` |
| Related | [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md), [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0182](0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md), [ADR 0183](0183-one-script-of-the-project-measures-the-frames-and-the-processor-time-of-the-program.md) |

This record supersedes
[ADR 0182](0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md).

## Context

The data source sysinfo reads the machine that runs the program. The machine
keeps no past, so the data source keeps a store of samples in memory. ADR 0160
lets that store keep up to 24 hours. Before this record, a restart of the
program emptied the store. ADR 0182 stated the question of a file, and it
measured the size of the store in many formats.

The owner of the project answered that question on 2026-12-16. These
decisions of the owner are final:

1. The program saves the store to a file, and it reads the file at the start.
2. The format holds the columns of ADR 0182, writes each column once, and
   uses gzip through the crate `flate2`. It uses no `pco`. The whole file is
   one gzip stream, and a read gives each bit of each sample again.
3. The place comes from the command line first, then from the environment,
   and then from the default folder of the operating system.
4. The program writes the file each 60 seconds and at the exit. It writes a
   temporary file in the same folder, and it renames that file over the old
   file.
5. The file is on by default. An option, a variable, and a field of the
   declaration each turn it off.

gzip is a common format of compression, and the command `gzip -d` reads it.
XDG is the X Desktop Group. Its rules name the folders of a user on Linux, and
the variable `XDG_STATE_HOME` comes from them.

## Decision

### The format

The file is one gzip stream at the default level 6 of `flate2`. The bytes
inside the stream hold the layout below. Each number is little-endian, which
puts the lowest byte first.

The header:

| bytes | field |
|---|---|
| 8 | The magic number, the ASCII text `TBXSTORE`. |
| 2 | The version of the format, a `u16`. This record states version 1. |
| 2 | The length `K` of the key of the machine, a `u16`. |
| `K` | The key of the machine, as UTF-8. |
| 4 | The count `S` of the series, a `u32`. |

The header of each of the `S` series follows, in the order of their names:

| bytes | field |
|---|---|
| 2 | The length `N` of the name of the series, a `u16`. |
| `N` | The name of the series, as UTF-8. The name holds the signal and the labels, as the store names it. |
| 4 | The count `C` of the samples of the series, a `u32`. It is 1 or more, because the file holds no empty series. |

The shared time column follows:

| bytes | field |
|---|---|
| 4 | The count `T` of the moments of the column, a `u32`. |
| `8 * T` | The moments in the delta form. |

The delta form writes the first moment as an `i64` count of milliseconds. It
then writes each next moment less the moment before it, as an `i64`, with the
wrap of two's complement. A column of moments one second apart therefore
repeats the number 1000, and gzip stores such a run in a few bytes.

The body of each of the `S` series follows, in the order of the headers:

| bytes | field |
|---|---|
| 1 | The form of the moments: 0 for a run of the shared column, 1 for moments of its own. |
| 4 | Form 0: the index of the first moment of the run in the shared column, a `u32`. The run holds `C` moments. |
| `8 * C` | Form 1: the `C` moments of the series in the delta form. |
| 1 | The form of the values: 0 for the bits of each value, 1 for a copy. |
| `8 * C` | Form 0: the bits of each value, as `u64` numbers. |
| 4 | Form 1: the index of an earlier series that holds the same `C` values with the same bits, a `u32`. |

These rules make the layout:

- The shared column is the union of the moments of each series whose moments
  rise strictly. `Sampler::sample` writes each series of one sample with the
  same moment, so most series are a run of that column. A series that starts
  later, such as the temperature, is a run from a later index.
- A series whose moments do not rise strictly holds its own moments.
  [ADR 0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md)
  allows two samples at one moment, so such a series can occur.
- A series whose values hold the same bits as an earlier series names that
  series. The writer finds a candidate by a hash of the bits, and it then
  compares each bit. Two values that compare equal and hold other bits, such as
  `0.0` and `-0.0`, are not a copy.
- A hole is a number that is not a number, and its bits return as they were.

A read returns an error for each of these faults, and it never panics:

- The stream is not gzip, or it ends before its end mark.
- The bytes inside the stream are more than 1 GiB. A store of 24 hours of 56
  series holds about 38 MiB inside the stream.
- The headers of the series state more than 134,217,728 samples in sum. That
  many samples take 2 GiB of memory. The limit accepts 24 hours of 1,553 series
  at one sample each second, or of 388 series at the shortest step of 250
  milliseconds. Many series can name one run and one copy, so the count of the
  bytes does not limit the count of the samples. A read checks the sum before it
  takes memory for the samples. This limit and the limit of the bytes stop a
  damaged file before it takes all of the memory.
- The bytes do not start with the magic number.
- The version is not 1.
- The key is not the key of this machine.
- A field ends before its last byte.
- A run reaches past the shared column, or a copy names a series that is not
  earlier.
- Bytes follow the last series.

### The place

`store_file::place` in `crates/thunderbox/src/store_file.rs` decides the place.
It takes the arguments of the command line and a function that reads a
variable, so a test passes the variables that it states. No test sets a
variable of its own process. The function takes the first of these:

1. `--no-store` on the command line gives no file.
2. `THUNDERBOX_NO_STORE` with the value `1`, `true`, `yes`, or `on`, in
   uppercase or lowercase letters, gives no file. Each other value turns
   nothing off. Steps 1 and 2 win over every place, at every level.
3. `--store-file PATH` gives PATH.
4. `--state-dir DIR` gives the default name in DIR.
5. `THUNDERBOX_STORE_FILE` gives its path.
6. `THUNDERBOX_STATE_DIR` gives the default name in its folder.
7. On Linux, `$XDG_STATE_HOME/thunderbox`, or `$HOME/.local/state/thunderbox`
   when `XDG_STATE_HOME` is not set, is empty, or holds a relative path.
8. On macOS, `$HOME/Library/Application Support/thunderbox`.
9. No folder, on another system or with no `HOME`.

An empty variable counts as a variable that is not set. A relative path of the
command line stays relative to the folder of the program.

`--store-file` together with `--state-dir` returns an error before the program
reads the dashboard. The first option names the whole path, so the second
option would do nothing, and a person who writes both expects both to act. In
the environment, `THUNDERBOX_STORE_FILE` wins over `THUNDERBOX_STATE_DIR`. A
person sets a variable for many runs, so the program does not stop for that
pair.

The key of the machine is its host name, from `uname`. The key keeps each
ASCII letter, each digit, `.`, `-`, and `_`, and it writes `_` for each other
byte. It keeps the first 64 bytes, and an empty name gives `unknown`. The
default name of the file is `sysinfo-KEY.bin.gz`. The file also holds the key,
so a file that a person copies to another machine gives no samples there.

### The files

| file | what it holds |
|---|---|
| `NAME` | The store. Mode `0600`. |
| `NAME.lock` | An empty file. The program holds an exclusive `flock` on it for the whole run, and it never deletes it. Mode `0600`. |
| `NAME.tmp` | The next store, while the thread writes it. The rename removes it. |
| `NAME.bad` | A store file that the program could not read. |

The program makes each folder that does not exist, with the mode `0700`. A
store file shows how a person uses the machine, so only the owner reads it.

### The lock, and two programs

The program takes the lock before it reads the file. A second program that
names the same file finds the lock taken. It then runs with no file, shows the
samples of its own run, and writes no file. Its status row reads
`Another program writes the store file, so this program saves no samples.`

The status row is the place where this program reports a fact of a run. The
program writes no log, and a panel belongs to the dashboard. The row already
writes the sentence of a variable with no choice in the same way.

A `flock` lock belongs to the open file. The system releases it when the
process ends, also after `SIGKILL`. A lock file with the number of a process
can outlive its process, and the next program must then guess.

### Two declarations, and two dashboards

All declarations of sysinfo on one machine share one file, because the key of
the file is the machine and not the dashboard.

- In one dashboard, the first declaration in the order of the names that does
  not state `store = false` takes the file. Each other declaration keeps its
  samples in memory alone. Two declarations of one machine read the same
  signals, so a second file would hold the same samples.
- Two programs on one machine follow the lock above.
- Each run keeps the samples that its own `history` allows. A run with a
  history of 1 hour after a run of 24 hours drops the older samples at its
  start, and its next write holds 1 hour.

### The start

`History::restore` reads the samples of the file into the store when the data
source opens the file:

1. It drops each saved sample that is older than the history, and each saved
   sample that is later than the time now. The clock of the machine can move
   back between two runs.
2. It adds a hole to each series halfway between its last saved sample and its
   first new sample. A series with no new sample takes the time now in place
   of the first new sample. A gap of 1 millisecond or less has no room for a
   hole, so it gets none.
3. It moves the new samples after the saved samples.

A chart joins two points across a gap in time by default. The hole stops that
line, so a chart draws a gap for the time while the program did not run. The
reduced path of `History::range` before this record dropped a step that held
holes alone. A wide window then reduced the hole away, and the chart joined
the line again. That step now returns a hole. The test
`a_chart_draws_a_hole_for_the_time_while_the_program_did_not_run` holds both
rules with a window of one hour and a point limit of 200.

### A file that the program cannot read

The program starts with an empty store, and it does not stop. It renames the
file to `NAME.bad`, over any older `.bad` file, and it writes a new file at the
next interval. The status row reads
`The program cannot read the old store file, so it starts with no saved samples.`

The rename keeps the bytes for a person who wants to know the fault. A write
over the file would destroy them. A file that stays in place would stop each
later run in the same way, and the program would never save a sample again.
One `.bad` file limits the room that faults can take.

### A folder that the program cannot write

The program runs with no file. The status row reads
`The program cannot write the store file, so it saves no samples.`

A fault of a later write leaves the store file as it was. The program renames
only a complete temporary file. The status row then reads
`The last write of the store file returned an error.` until a later write
succeeds. A system with no default folder gives
`The program finds no folder for the store file, so it saves no samples.`

### The exit

| way that the program stops | writes the file |
|---|---|
| the keys `q` and `y`, or `q` and `Enter` | yes |
| the key Ctrl+C | yes |
| `SIGHUP`, `SIGINT`, `SIGQUIT`, or `SIGTERM` | yes. ADR 0151 ends the loop, and `run` writes after the restore of the terminal. |
| an error of the loop | yes. `run` writes before it returns the error. |
| an error after the open and before the loop | yes. The drop of the data source writes. |
| an error before the check of the terminal | no file opens, so nothing writes |
| a second stop signal | no. ADR 0151 ends the process at once. |
| `SIGKILL` | no. The file keeps the last write of the interval. |
| a panic | No test holds this case. The unwind drops the data source, and the drop writes. |

The program opens the file after it checks that its standard output is a
terminal. A run that returns an error before that point reads no file, makes no
folder, and takes no lock. The last write comes after `ratatui::restore`, so
the terminal is free while the program writes.

### The thread of the write

The write runs on a thread of its own, `thunderbox-store-file`. It waits with
`recv_timeout` on a channel for 60 seconds. A drop of the data source drops the
sender, so the wait ends at once. The thread then writes one last time, and the
drop joins it.

The thread takes the lock of the shared store, encodes the bytes inside the
stream, and releases the lock. It then runs gzip, writes the temporary file,
calls `sync_all`, and renames the file, all with no lock. The collector thread
of ADR 0171 and a query wait only for the encode. Neither the draw loop nor a
refresh waits for gzip or for the disk.

### The memory and the allocations

The allocation budgets of ADR 0176 count one call of `DashboardView::render`
with the data source testdata. The change adds no code to that path, and the
counts of `crates/thunderbox-dashboard/tests/allocations.rs` stay the same. The
field `store` of `StatusFacts` and of `RowFacts` holds a reference to a
constant sentence, and it allocates nothing.

A write allocates the bytes inside the stream and the compressed bytes for a
short time. A store of 1 hour of 56 series holds about 1.6 MiB inside the
stream. A store of 24 hours of 56 series holds about 38 MiB.

### The ways to turn the file off

- The option `--no-store`.
- The variable `THUNDERBOX_NO_STORE` with one of the four values above.
- The field `store = false` of a declaration. The field takes the value
  `true` or `false` of TOML, and any other value returns an error.

## Consequences

- A restart keeps the samples, up to the history of the dashboard. A stop of
  the process loses 60 seconds of samples at most.
- `README.md` no longer states "It never stores a measurement". The data
  source sysinfo is the one data source that keeps samples, and now it also
  keeps them on a disk.
- A test that starts the program with a dashboard that declares sysinfo must
  keep the file out of the home folder. The function `program` of
  `crates/thunderbox/tests/cli.rs` sets `THUNDERBOX_NO_STORE=1`, sets `HOME` to
  a folder under the temporary folder, and removes the other variables of the
  store. A test of the file sets its own folder after that.
- A format change takes a new version. Version 1 reads version 1 alone, so a
  newer program must still read version 1, or a person loses the history once.
- The picture `docs/media/help.gif` changes, because the help text holds the
  new options. No scene declares sysinfo, so no other picture changes.
- The file holds the host name and the use of the machine. A person who shares
  a home folder shares that history. The mode `0600` keeps other users out.

## Measurements

### The size of the file

The input is 15 minutes of the built-in dashboard on a Mac with 10 cores: 56
series and 50,400 samples. The bytes inside the stream are 246,988.

| form | gzip level | bytes | bytes of one sample | time of gzip |
|---|---|---|---|---|
| delta form of the moments | 1 | 74,920 | 1.487 | 0.8 ms |
| delta form of the moments | 6 | 65,717 | 1.304 | 7.4 ms |
| delta form of the moments | 9 | 65,216 | 1.294 | 26.8 ms |
| moments as written | 6 | 68,263 | 1.354 | about the same |

The delta form saves 3.7 percent with this input. The test
`a_column_of_one_second_takes_few_bytes_after_gzip` holds a column of 24 hours
under 4,000 bytes. Level 9 saves 0.8 percent for 3.6 times the time, so the
program keeps level 6. On the same input, the columns with gzip of ADR 0182
took 1.387 bytes for one sample, and this format takes 6 percent fewer.

The encode inside the stream took 0.3 ms, about 6 ns for one sample. The read
of the stream and the decode took 0.5 ms to 0.7 ms. Each round trip gave each
bit again. The load average of the machine was about 30, so each time is an
upper bound.

After three runs of 75 seconds of the built-in dashboard, the file held 18,894
bytes: 56 series, 12,600 samples, and 112 holes. That is 1.500 bytes for one
sample. A short file holds more bytes for one sample, because the header and
the names of the series take a fixed room.

### A model for 24 hours

The model multiplies the bytes of one sample of the 15 minutes, 1.304, by the
count of samples. A tiled copy of the 15 minutes is no model, because gzip
finds the exact copies, and the file then takes 0.042 bytes for one sample.

| series | samples in 24 hours | size of the file |
|---|---|---|
| 33, the machine of ADR 0160 | 2,851,200 | about 3.55 MiB |
| 56, the Mac of the measurement | 4,838,400 | about 6.0 MiB |

### The time of one write

A probe wrote a store that tiles the samples of the file of the three runs.
Each time is the median of 11 writes, on a Mac with a load average of 34 to 59.

| store | samples | encode with the lock | gzip and write | `sync_all` and rename | sum |
|---|---|---|---|---|---|
| 1 hour, 56 series | 201,600 | 2.5 ms | 5.5 ms | 7.2 ms | 15.3 ms |
| 24 hours, 56 series | 4,838,400 | 67.1 ms | 183.3 ms | 11.8 ms | 262.2 ms |

The tiled input gives gzip an easy task, so the time of gzip for a real store
of 24 hours is larger. The model of 15 minutes repeated with a small change of
each value took 445 ms for gzip, 126 ms for the encode, and 101 ms for the
decode. That model holds more noise than a real store. A write each 60 seconds
of a real store of 24 hours therefore takes 0.4 to 1 percent of one
processor. A store of 1 hour, the default, takes about 0.03 percent.

The encode holds the lock of the store. With a store of 24 hours, a query or a
sample of the collector can wait about 70 ms to 130 ms once each minute.

### The processor time

`scripts/measure.py` ran the build of `a65db92`, the commit before this record,
and the build of this record in turns. Each program drew the built-in
dashboard for 75 seconds in a pseudo-terminal of 110 by 32 cells, three runs
each. Both builds were release builds. The variable `THUNDERBOX_STATE_DIR`
pointed to a scratch folder, and the older build ignores it. The machine was a
Mac with 10 processors and a load average of 30 to 105.

```
THUNDERBOX_STATE_DIR=/scratch/state python3 scripts/measure.py --runs 3 \
    --seconds 75 old/thunderbox new/thunderbox
```

| program | frames in 75 seconds | frames that wrote a cell | processor time, median |
|---|---|---|---|
| `a65db92` | 144 | 91 | 1.36 percent |
| this record | 143 | 92 | 1.44 percent |

The runs of this record held 1.43 to 1.50 percent, and the runs of `a65db92`
held 1.30 to 1.40 percent. The second and third runs of this record started
with the samples of the runs before them, so their charts held more points.
The difference of the medians is 0.08 points, and it is smaller than the
spread of the runs of one program.

A second run of the tool compared the build of this record with itself. The
first program was a script that ran it with `--no-store`. The second program
was a script that removed a scratch folder and then ran it with that folder.
Each run of the second program therefore started with no file, wrote the file
at 60 seconds, and wrote it again at the exit.

| program | frames in 75 seconds | frames that wrote a cell | processor time, median | each run |
|---|---|---|---|---|
| `--no-store` | 143 | 91 | 1.66 percent | 1.55, 1.66, 2.03 |
| a store file | 144 | 90 | 1.99 percent | 1.57, 2.01, 1.99 |

The load average of the machine was 50 to 93 in this run, and one program
moved from 1.55 to 2.03 percent between its own runs. The tool cannot resolve
the cost of the file on this machine at this load. The time of one write above
gives the cost. Two writes of a store of 75 seconds take less than two writes
of 1 hour, 31 ms. That is less than 0.05 percent of a run of 75 seconds.

## Designs that the project rejected

- **The columns with `pco`.** ADR 0182 measured 16 percent fewer bytes than
  the columns with gzip on Linux. The crate holds the licence Apache-2.0
  alone, and this project offers MIT or Apache-2.0. gzip is a format that a
  person can open with common tools. The owner chose gzip.
- **The Gorilla form of `tsz`.** ADR 0182 measured 2.4 times the room of
  `pco`. The crate made no release after 2023-03-04.
- **OpenMetrics text, the pairs of memory, and the columns with no
  compression.** ADR 0182 measured 3.9, 16.0, and 8.4 bytes for one sample.
- **The moments as written, with no delta form.** It took 3.7 percent more
  bytes on the 15 minutes, and it is no simpler.
- **gzip level 1 or level 9.** Level 1 took 14 percent more bytes. Level 9
  saved 0.8 percent for 3.6 times the time.
- **A log that grows at its end.** It loses no sample at a stop, but each
  record needs a checksum and a rule for a cut record. A loss of 60 seconds
  at most is the cost that the owner chose.
- **SQLite, Parquet, Arrow, and the block format of Prometheus.** ADR 0182
  states the cost of each one. Each brings a C library, many crates, or a
  format that no maintained Rust crate writes.
- **One file for each declaration, or for each dashboard.** Two declarations
  of one machine read the same signals, so the files would hold the same
  samples. A file for each dashboard would lose the history when a person
  changes the dashboard.
- **A lock file with the number of a process.** Such a file stays after
  `SIGKILL`, and the next program must guess whether the process still runs.
  `flock` ends with the process.
- **A second program that waits for the lock, or that stops.** A wait shows
  no dashboard, and a stop takes the dashboard away from a person who only
  wants to look. The second program runs with no file and says so.
- **A write over an unreadable file.** It destroys the bytes that show the
  fault. A file that stays in place stops each later run from saving.
- **The write on the thread of the collector, or on the draw loop.** gzip of
  a store of 24 hours takes about 0.2 to 0.45 seconds. On the collector, the
  next sample would come late. On the draw loop, the screen would stop.
- **A copy of the whole store under the lock, and the encode after it.** The
  copy of 24 hours of 56 series takes about 77 MB for a short time. The encode
  under the lock allocates only its output, which is half of that size.
- **A message on the standard error for a fault of the file.** The terminal
  shows the alternate screen, so the message would be lost, or it would break
  the screen. The status row shows it.
- **An empty HOME that counts as the root folder.** The program would then
  write `/.local/state`. It finds no folder instead, and it says so.
