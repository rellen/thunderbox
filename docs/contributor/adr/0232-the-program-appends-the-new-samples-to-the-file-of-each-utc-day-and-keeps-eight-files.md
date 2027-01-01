# ADR 0232: The program appends the new samples to the file of each UTC day, and keeps eight files

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-01 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | `crates/thunderbox-source-sysinfo/src/day_files.rs`, `days.rs`, `unsaved.rs`, `disk.rs`, and `keeper.rs`; the method `Store::take_from` of `collect.rs`; the constants `DAY_DAMAGED` and `WRITE_FAULT` and the function `day_line` of `crates/thunderbox/src/store_file.rs` |
| Tests | The tests of `day_files_tests.rs`, `days_tests.rs`, `unsaved.rs`, and `keeper.rs`. The state model in `keeper/tests/model.rs`. The file `docs/contributor/mutants/0232-day-file-writes.toml` takes each rule out of the code. |
| Related | [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md), [ADR 0220](0220-the-logger-holds-a-whole-store-and-writes-a-whole-file.md), [ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md), [ADR 0230](0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md), [ADR 0231](0231-the-start-joins-the-store-file-with-one-file-for-each-utc-day.md), [ADR 0233](0233-the-start-copies-the-store-file-of-an-older-release-into-the-day-files.md) |

## Context

The program wrote the whole store into one file at each write. A dashboard did so
each 60 seconds, and a logger each 5 minutes. The owner of the project asked for 7
days of samples. Seven days in that one file would multiply the bytes of each
write.

ADR 0231 added the reader of one file for each UTC day. This record adds the
writer. ADR 0233 states what happens to the store file of an older release.

## Decision

### The write

- The collector puts each new sample into the store and into a queue. A write
  takes the queue, and it holds the lock of the store only for that step.
- A write appends one chunk to the file of the day of the samples. It then waits
  until the bytes reach the disk. After the first write into a file, it also waits
  until the name of the file reaches the disk. ADR 0231 defines a chunk.
- A dashboard and a logger write each 60 seconds and at their stop.
- A write compares the length of the file with the length after the write before
  it. When the two differ, it reads the file again.
- When a write finds an incomplete chunk at the end of the file, it cuts that
  chunk first. A stop of the program or of the machine leaves such an end. It is no
  damage, and the program reports nothing.
- When the write of a day returns an error, the samples of that day wait for the
  next write. They wait for 60 such writes, which is one hour. The status row then
  shows the sentence of a write that returned an error. Each other day still gets
  its samples.

### The clock that moves back

A chunk replaces, for each series, the samples of the file from the first value of
the chunk to its last sample. The samples after that time stay. This rule replaces
the rule of ADR 0231, where a chunk also replaced each later sample.

The memory of a program that runs still follows the older rule, so its chart drops the
samples that are later than the clock. The next start reads the files, and it shows
each sample up to the present moment again.

### The holes

A hole is a sample that is not a number. It stands between the samples of two runs,
so a chart draws a gap. The first write of a run adds the hole to the file:

- A series with a sample in the file of the present day gets its hole halfway
  between that sample and the first new one.
- Another series gets its hole at the start of the present day, when the folder holds
  the file of an earlier day. The program therefore reads no older file for a hole.

### The files that the program keeps

- The program keeps 8 day files. They are the present day and the newest 7 before
  it that have a file. The count is a count of files, and not of dates. A machine
  that did not run for a month therefore loses no file by its date.
- A file with a later date than today does not count among the 8. The program keeps
  at most 8 of those files too, and the latest go first.
- The program deletes a file only when it holds a chunk of this machine, or when it
  is empty. The name must have the exact form of ADR 0231.
- The deletion runs at each start, and after the write that makes a new day file.

The option `history` of a dashboard does not change this count. It limits only the
samples in the memory.

### A file that the program cannot use

- **A damaged file.** The program writes a copy of the whole file to the first free
  name of the 5 names with `.bad` of ADR 0222. It then leaves only the whole chunks in
  the file. The status row and the exit report it. When no name is free, the damaged
  bytes stay in the file, and the program still appends to it.
- **A file with a higher version, over a limit of ADR 0185, or of another program.**
  The program never changes it. The samples of that day wait, as for a write that
  returns an error.

### The interface to the disk

Each step on the disk goes through the trait `Disk` of `disk.rs`. The program uses
the system. A test uses a disk in memory. That disk can stop or return an error at
each step, also after a part of the bytes. At a stop of the power it loses bytes and
names that no sync covered.

### The state model

A state model is a test that runs the program and a simple model side by side. The
test `no_sequence_of_actions_loses_a_saved_sample` makes sequences of actions at
random. Four programs act on one folder: a dashboard and a logger of this release, and
a dashboard and a logger of an older one. The model is a plain map of the samples, and
it calls no code of the writer. After each action, the test checks these rules:

1. Each sample that a write reported as saved is in the files with the same value.
   Three things can remove it: the count of 8 files, damage by the test, and a later
   chunk that covers its moment.
2. No sample stands in the files that no program took.
3. No sample counts twice at one moment.
4. Only one program writes at a time, and a logger lets a dashboard have the files.
5. A start shows each saved sample of the history.
6. A file that is not of this program stays as it is, and the other counts of files
   hold.

The actions include a stop at each step of a write, of an import, and of a deletion. They
also include a jump of the clock in both directions, a new day, a damaged byte, and a cut
end.

The test uses proptest alone, with a fixed seed, as ADR 0230 states. The crate
`proptest-state-machine` 0.9.0 takes the licence MIT OR Apache-2.0, asks for Rust 1.88,
and adds one package. Its model moves before the program does, and it does not see the
result of the program. This model needs that result, because a sample counts as saved
only when the program reported so. A list of actions needs no new package.

The test cannot prove these things:

- that the system and the disk obey a sync;
- that the programs of an older release act as the test does, because the test holds
  their rules and not their code;
- that two threads of one program take their steps in each order, because one action ends
  before the next one starts.

## Consequences

- A write costs the samples of one minute, and not of the whole store.
- A stop that writes nothing loses 60 seconds of a logger, and not 5 minutes.
- A start of a person who used thunderbox for 8 days finds 8 files. The dashboard still
  shows its history alone.
- An older release does not read the day files. ADR 0231 names the one release that
  reads them and writes the store file.
- A file of one day of a very large machine can pass the limit of samples of ADR 0185.
  That limit is 134 million samples for each file, which is one sample each second of
  1,553 series. The program then saves no more samples of that day, and it reports the
  write.
- A logger still holds the whole store in its memory. ADR 0220 holds that question.

## Measurements

The machine was a Mac with 10 cores and a load average of 3 to 7. A release build wrote
two full days of 59 series at one sample each second, with made-up values. Each write
held one minute and went to the real disk.

| data | size of a day file | time of one write, median and 99 percent | written at the disk each day |
|---|---|---|---|
| no hole | 5.82 MB | 5.8 ms and 9.4 ms | 27.3 MiB |
| a stop of 20 seconds with a hole in each series, each 10 minutes | 5.68 MB | 5.8 ms and 9.8 ms | 27.1 MiB |
| the same, and a hole in place of 3 of 10 samples of each temperature | 5.96 MB | 5.8 ms and 9.4 ms | 27.4 MiB |

A start with two full day files and a history of 24 hours took 493 ms to 526 ms for all
three rows. The process then held 192 MiB to 199 MiB. Holes therefore change no cost by
more than 3 percent.

The values of a real machine hold more noise. In the older format, the file of a real day
was about 20 percent larger than a file of made-up values. A real day file therefore takes
about 7 MB, and 8 of them take about 56 MB. These two numbers are a calculation.

A probe also killed a real process that wrote day files, 2,800 times at a moment at random.
Each sample that the process reported as saved was in the files after the kill.

## Designs that the project rejected

- **The rule of ADR 0231 for a clock that moves back.** One wrong clock of some minutes
  would hide hours of good samples, because the next chunk would replace each later
  sample.
- **No write while the clock is behind the newest sample.** A clock that was one day
  ahead would stop each write for one day. A stop of the program then loses that day.
- **A chunk with the whole span of its samples, from a hole.** The hole stands halfway to
  the samples before it. It would replace samples of another run between the two.
- **The crate `proptest-state-machine`.** The section "The state model" states the reason.
- **A count of dates.** A wrong clock or a long stop of the machine would then delete good
  files.
