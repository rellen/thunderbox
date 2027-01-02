# ADR 0244: A time with no sample gets a hole

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-02 |
| Source | A report of the owner of the project, on 2027-01-02. |
| Code | `crates/thunderbox-source-sysinfo/src/gaps.rs`; `Store::add` of `collect.rs`; `prepare` of `keeper.rs` |
| Tests | The tests of `gaps.rs`, `collect.rs`, and `keeper.rs`, the test `a_chart_draws_a_hole_for_a_sleep_of_the_machine_at_each_point_limit` of `lib.rs`, and the state model of ADR 0232. The file `docs/contributor/mutants/0244-gaps.toml` takes each rule out of the code. |
| Related | [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md), [ADR 0227](0227-a-hole-that-leaves-no-column-empty-draws-no-gap.md), [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) |

This record replaces one consequence of ADR 0219: the store now gets a hole for the
time while the machine sleeps. Each other rule of that record holds.

## Context

A chart joins two samples across a gap in time. ADR 0069 therefore asks the data
source to send a hole for a time with no value. The data source sysinfo added a hole
between two runs of the program, and it added none inside a run.

A machine that sleeps takes no sample. The program runs on after the sleep. The
chart therefore drew a straight line from the last sample before the sleep to the first
one after it. That line shows values that nobody measured.

## Decision

A hole states that no sample exists for a time. It does not state the reason.

### The limit

A gap is the time between two samples that follow each other. It gets a hole when it is
longer than 3 intervals of the collector and longer than 10 seconds. An interval of 1
second gives a limit of 10 seconds, and an interval of 60 seconds gives a limit of 3
minutes. One late sample therefore breaks no line.

### The collector

- The collector knows its interval. Before it adds a sample, it compares the moment of
  that sample with the moment of its last one.
- Each series that holds a sample of that last moment gets the hole. The hole goes into
  the store and into the queue of ADR 0232, so the day files hold it too.
- The hole starts a new chunk. A chunk replaces the older samples up to its last sample, and
  a hole at its end would hide saved samples. A clock that moved back leaves such samples.
  The long run of the state model found this fault in the first form of the change.
- The collector compares with the last moment of the run, and it reads no series for it.
  A logger holds one sample of each series, and the rule works there too.
- In the mode `query`, no interval exists. The rule then takes the middle one of the last
  30 spaces between the samples, and 60 seconds or more. A person can send many queries
  in a short time, and the next slow refresh must not break the line.

### The samples in the files

- The files of an older release hold gaps with no hole. The start adds a hole to each of
  them in the memory. It changes no file.
- The files do not state the interval. The rule takes the middle one of the 30 spaces
  before the gap and the 30 spaces after it. It reads no space beyond a hole, because a
  hole separates two runs, and each run can have its own interval. With no other space,
  the rule takes 60 seconds, which is the longest interval.
- The series `cpu` gives the moments, because each sample writes a number to it.

### The place of the hole

The hole stands halfway between the two samples. A wide window divides its time into
steps, and a step with a number drops its hole. When a gap leaves one step or more with no
sample, the moment halfway always lies in such a step. The hole then stays, as ADR 0227
asks.

A gap can hold a whole day of UTC. A hole in that day would make a file that holds no
sample, and that file would count among the 8 files of ADR 0232. The hole then stands at
the start of the day of the second sample.

### The clock

The moments come from the wall clock, because a chart draws that time.

- A clock that moves forward by more than the limit gives a hole. It is no sleep, but no
  sample carries a moment of that time. A line there would be as false as the line of a
  sleep.
- A clock that moves back gives no hole.

### A series that is absent

A network interface can go away and return while the machine runs. Its series gets no hole
of its own. An answer with several interfaces already holds a hole at each moment that
one of them has no sample of. A hole at a moment of its own would cut the lines of the
other interfaces.

An interface that comes after the sleep gets no hole for the sleep.

## Consequences

- A chart shows an empty part for a sleep. Old samples show it too, after the next start.
- A machine that is too busy for a sample during 10 seconds also gives an empty part. That
  is correct, because no sample exists.
- A gap that is shorter than the limit still shows a line. A sleep of a few seconds is such a
  gap.
- A chart cannot tell a sleep from a stop of the program. A mark for the reason needs
  another source than the hole.
- A short part of a chunk that damage removed from a file also gives an empty part.
- The format of the files does not change. An older release reads the new holes, and it
  draws the empty part.
- A rule of the files can be wrong in two rare cases. A night can hold many wakes of one
  sample each, and a slow run can hold a few samples near many fast queries.

## Measurements

The machine was a Mac with 10 cores, on 2027-01-02. A probe ran the collector with an
interval of 1 second beside threads that never wait. Each run took 2 minutes.

| busy threads | load average of 1 minute at the end | samples | longest time between two samples |
|---|---|---|---|
| 80 | 154 | 120 | 1,000 ms |
| 200 | 263 | 119 | 1,000 ms |

No sample was late, and no hole appeared. The load came from the processor alone. Nobody
measured a machine that has too little memory.

## Designs that the project rejected

- **A clock that counts the time of a sleep.** It gives no hole when the wall clock moves
  forward, and the next start would add that hole from the files. One chart would then
  change at a restart.
- **A hole for each series that has its own gap.** The section on absent series states the
  fault.
- **A limit of 3 intervals alone.** With the shortest interval of 250 milliseconds, a busy
  machine would break its charts after 750 milliseconds.
- **The start writes the holes into the old files.** A day file only grows, and a write
  that changes an old part can lose samples.
- **The chart finds the gaps.** A panel does not know the interval of a data source, and ADR
  0069 already rejected that rule.
