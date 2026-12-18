# ADR 0198: The data source sysinfo keeps the load average as three series, and the built-in dashboard draws no chart of it

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18. The load average of one machine reached 317 while four programs built and tested code. The owner asked whether the store keeps the load average, and the answer was no. The owner then wrote "just store it, no charts at this stage". |
| Code | `has_load_average` and `machine_load` in `crates/thunderbox-source-sysinfo/src/usage.rs`, and `UsageReader::read` there. `LOAD_SERIES`, `record_load`, `Sampler::read_load`, `Sampler::sample`, and the variants `Load1m`, `Load5m`, and `Load15m` of `Signal` with `Signal::names`, `Signal::parse`, `Signal::key`, and `Signal::unit` in `crates/thunderbox-source-sysinfo/src/sample.rs`. The function `query` in `crates/thunderbox-source-sysinfo/src/lib.rs`, which states the unit of a column. |
| Tests | In `crates/thunderbox-source-sysinfo/src/lib.rs`: `the_three_signals_of_the_load_answer_the_load_average_of_each_sample`, `a_system_with_no_load_average_answers_an_empty_series_for_the_load_and_keeps_no_sample`, `the_list_of_the_queries_holds_the_three_names_of_the_load`, `a_spike_of_the_load_stays_in_a_reduced_answer_of_one_day`, `a_store_file_from_before_the_load_keeps_its_samples_and_the_load_starts_at_the_next_sample`, `a_store_file_with_a_series_that_no_signal_names_keeps_that_series_and_writes_it_again`, and `a_column_of_a_signal_that_returns_one_series_carries_no_label`. In `crates/thunderbox-source-sysinfo/src/usage.rs`: `only_a_system_that_sysinfo_supports_and_that_is_not_windows_has_a_load_average` and `linux_and_macos_give_a_load_average_of_three_finite_values_from_zero`. In `crates/thunderbox-source-sysinfo/src/file.rs`: `the_three_series_of_the_load_of_one_day_add_less_than_256_kib_to_the_store_file`. The file `docs/contributor/mutants/0198-the-load-average.toml` takes each rule out of the code. |
| Related | [ADR 0122](0122-the-title-bar-shows-the-load-average-and-the-usage-of-the-program-for-a-dashboard-that-reads-this-machine.md), [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0189](0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md), [ADR 0192](0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md), [ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md) |

## Context

The load average of a machine is the mean count of the tasks that run or that
wait for a core. The kernel computes three such means, over 1 minute, 5
minutes, and 15 minutes. It computes them each 5 seconds.

ADR 0122 put the load average in the title bar of the program. `UsageReader`
reads it with `System::load_average` of the crate `sysinfo`, at most one time
each second. The title bar shows the value of one moment, and the program kept
no history of it. The data source sysinfo made no series of it, so the store
and the store file held no load average.

The owner asked for the history, and for no chart at this stage.

These facts of the crate `sysinfo` in version 0.38.4 bound the design:

- On macOS, `System::load_average` calls `getloadavg`. On Linux, it reads the
  file `/proc/loadavg`, which writes each value with two decimal places.
- On a system that the crate does not support, the function returns 0 for
  each value. The constant `sysinfo::IS_SUPPORTED_SYSTEM` is then `false`.
- On Windows, the crate starts a counter of the queue of the processor, and it
  computes an estimate each 5 seconds. Its documentation of the function
  states that the function does not work on Windows today. The
  first read gives 0 for each value. The keeper of the store file uses
  `std::os::unix`, so this crate does not build on Windows today.
- On Linux, a read of `/proc/loadavg` that fails also gives 0. This record
  does not separate that case from a machine with no work.

## Decision

1. **Three series.** Each sample of the store adds one sample to each of the
   series `load.1m`, `load.5m`, and `load.15m`. A dashboard file reads them as
   the signals of the same names. The names follow the form of the other
   signals, a group and a part with a dot between them. The part is a duration
   in the form of a dashboard file. A reader therefore sees the 1 minute, the
   5 minutes, and the 15 minutes in the name.
2. **No unit.** No name of `UNITS` fits a count of tasks. `Signal::unit`
   therefore returns `None` for the three signals, and a panel writes each
   value as a number with no unit. The answer states the smallest value 0
   and no largest value. A load average has no upper limit, as the value 317
   shows. A panel that states `decimals = 2` writes the two decimal places of
   the title bar.
3. **One rule for a system with no load average.** `has_load_average` is
   `true` only when `sysinfo::IS_SUPPORTED_SYSTEM` is `true` and the system
   is not Windows. `machine_load` returns `None` on each other system. The
   sampler then adds no sample to the three series. A query returns an empty
   series and no error, so a chart draws a gap and never the value 0. This is
   the rule of `swap.in`, `swap.out`, and `memory.pressure`. `UsageReader`
   calls the same function, and it gives `NaN` for each value on such a
   system. The title bar then writes the symbol `—`.
4. **The largest sample of a step.** Each series of the load is a level, and
   not a part of a whole. It stays in no stack group, so a reduced step keeps
   its largest sample, as each other series in no group does. A spike of the
   load that lasts a few seconds stays in a chart of a whole day.
5. **The store file keeps version 1.** The format names each series, and the
   read takes each series of the file. A new series therefore needs no new
   version.
6. **No chart.** The built-in dashboard does not change. No scene and no
   picture changes.

## Consequences

- The program of the owner runs with a store file of version 1 that holds no
  series of the load. The new program reads that file, and it keeps each
  sample. The three series start at the first sample of the new program, with
  no hole and no older sample. The next write of the file holds them.
- A program before this record that reads a file of the new program also
  reads the three series. It has no signal of those names, so a query of
  them returns the error of an unknown signal. The store keeps the samples,
  and each write of the file holds them again, until they are older than the
  history. No sample of another series changes, and the read returns no
  fault. A file never needs the version of the format to change for a new
  series.
- The store holds three more series. On a machine of 10 cores that runs macOS,
  the built-in dashboard keeps 59 series in place of 56. A full day of the
  three series takes 1.33 MiB to 1.34 MiB of memory each, which is about 4 MiB.
  The section "Measurements" gives the bytes in the store file.
- Each sample calls `System::load_average` one time more. The section
  "Measurements" gives the cost.
- The count of allocations of a frame does not change, because a frame reads
  no machine. The three budgets of ADR 0176 stay as they are.
- A dashboard file can chart the load.
  `docs/user/how-to/chart-the-load-average-of-this-machine.md` holds an
  example.
- The data source testdata gives no series of the load. No scene draws the
  load, so the scenes need no such series.

## Measurements

### The bytes in the store file

The test `the_three_series_of_the_load_of_one_day_add_less_than_256_kib_to_the_store_file`
in `crates/thunderbox-source-sysinfo/src/file.rs` makes a day of data. No
data of a real machine is in it. The day holds one series `cpu` of values at
random, with 86,400 samples one second apart. The three series of the load
follow a count of tasks that moves at random from 0 to 12. The count rises to
300 for 10 minutes two times in the day. The test computes the three averages
each 5 seconds with the factors of the kernel. It writes the file with and
without the three series, through gzip at the default level.

| form of the values | the file with `cpu` alone | the bytes that the three series add, one sample each second | the bytes that the three series add, one sample each 5 seconds |
|---|---|---|---|
| macOS, a multiple of 1/2048 | 250,772 | 131,139, which is 128 KiB | 125,090, which is 122 KiB |
| Linux, two decimal places | 250,772 | 138,728, which is 135 KiB | 93,163, which is 91 KiB |

The command was
`cargo nextest run -p thunderbox-source-sysinfo --no-capture -E 'test(the_three_series_of_the_load_of_one_day)'`,
on 2026-12-18. The three series share the time column of the other series, so
they add no moment. Five samples in a row hold the same values. The last
column takes each fifth sample of the same day, which is one sample for each
value of the kernel. Such series hold moments of their own in the file.

The kernel changes the load average each 5 seconds. On this Mac, a read of
`os.getloadavg()` each 50 milliseconds for 31 seconds saw changes 5.03, 4.96,
5.03, 4.99, and 5.04 seconds apart. Linux states the period as
`LOAD_FREQ (5*HZ+1)` in `include/linux/sched/loadavg.h`. Nobody read that
header on this machine, so that fact is INFERRED from the source of the
kernel. At a collection of 1 second, 4 of each 5 samples therefore repeat the
sample before.

gzip makes a repeat cheap. The 4 repeats of each value cost 6,049 bytes for a
day of macOS values, which is 5 percent of the three series. They cost 45,565
bytes for a day of Linux values, which is 33 percent, or 45 KiB. A day of 59
series takes about 6 MiB, so the repeats cost less than 1 percent of the file. ADR 0185 measured about 6.0 MiB for a full
day of 56 series, so the load adds about 2 percent to such a file.

In memory, a full day of one series at one sample each second takes 1.33 MiB
to 1.34 MiB (ADR 0187). The three series take about 4 MiB.

### The cost of the read

A short program outside the repository called `System::load_average`
200,000 times in a loop, five times, in a release build of `sysinfo` 0.38.4.
The machine was a Mac with 10 cores of arm64 that ran macOS. Other programs
built code on the machine at the same time. Each call took 0.404 to 0.565
microseconds, and the best run gave 0.404 microseconds. The sampler adds one
call to each sample. At the default collection of 1 second, the cost is about
0.4 microseconds of each second, or 0.00004 percent of one core. A Python loop
of `os.getloadavg`, which calls the same function of the C library, took 1.8
microseconds for each call, with the cost of Python included.

On macOS, `sysinfo` makes one allocation of three numbers for each call. On
Linux, it reads `/proc/loadavg` into a new text. Nobody measured the call on
Linux. The read of a small file of the kernel costs some microseconds, which is
INFERRED and not measured. `UsageReader` keeps its own call of at most one
each second, so the two calls cost less than 0.01 percent of one core on both
systems. The profile tool of ADR 0193 was therefore not needed.

### The budgets of the allocations

The three budgets of ADR 0176 count the allocations of a frame of a dashboard
that reads testdata alone. A frame reads no machine and takes no sample, so
this record changes no budget. The run of `cargo nextest run --workspace` of
the twelve checks gave each test of `crates/thunderbox-dashboard/tests/allocations.rs`
a pass with the budgets as they were.

## Designs that the project rejected

- **A chart in the built-in dashboard.** The owner said "no charts at this
  stage". A later record can add a chart.
- **A step of 5 seconds for the three series.** One sample for each value of
  the kernel would save 6,049 bytes of a day of the store file on macOS and
  45,565 bytes on Linux. It would also save about 3.2 MiB of memory for a full
  day, because each series would hold 17,281 samples in place of 86,401. The
  design needs a second clock in the sampler, or a count of the samples. The
  three series would then hold moments of their own and no run of the shared
  column. The sampler does not know the moment when the kernel changes the
  value. A sample each 5 seconds therefore shows a value up to 5 seconds late.
  A sample each second shows it up to 1 second late. The saving is less than 1 percent of the file
  and about 4 percent of the memory of a full day. The simpler design wins:
  the three series follow the schedule `collect`, as each other series does.
- **A sample only when the value changes.** A series would then hold no sample
  for a long time on a machine whose load does not change. The age of a sample
  counts from the newest sample of its series, so such a series would keep old
  samples longer than the history. A chart would also draw no newest point at
  its right edge. The repeats cost less than 1 percent of the file.
- **A new version of the format.** Section 5 of the decision states that the
  file names each series. A new version would make each older program refuse
  each newer file, and the person would then lose the history of the older
  program. Version 1 loses nothing in either direction.
- **The mean of each step.** The load average is already a mean over at least
  1 minute, so a second mean smooths the curve twice. A mean of a step of 432
  samples turns one sample of 317 among samples of 0.5 into 1.23. The mutant
  `a reduced step of the load keeps its largest sample, and not the mean`
  measured that loss.
- **The value 0 on a system with no load average.** A chart would then draw a
  machine with no work. A gap tells the reader that the machine gave no value.
- **A sample of a hole on a system with no load average.** A series of holes
  costs 16 bytes for each sample in memory, and the chart draws the same gap
  as an empty series.
- **A unit `load` in `UNITS`.** A new unit would change the error that lists
  the six units, and the scene `wrong_unit` that draws that error. The unit
  would write the same text as no unit. ADR 0189 added `duration` because
  that unit writes a new form. A count of tasks needs no new form.
- **`UsageReader` reads the newest sample of the store.** One read of the
  machine would then serve both. `UsageReader` is a public type that a
  program can use with no data source, and a store with `collect = "query"`
  takes no sample between two refreshes. The second call costs too little to
  matter, as the section "Measurements" shows.
- **The names `load.one`, `load.five`, and `load.fifteen`.** These names
  follow the fields of `sysinfo::LoadAvg`. A reader of a dashboard file reads
  a duration in the form `1m` more quickly, and the other durations of the
  file take that form.
