# ADR 0187: The built-in dashboard keeps one day, and the write of the store file holds the lock only for a snapshot

| field | value |
|---|---|
| Status | Accepted. [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) replaces the rule for the whole write. |
| Recorded | 2026-12-17 |
| Source | The owner of the project asked "can we change the default history to 1 day" on 2026-12-16. The owner then chose the built-in dashboard alone, and a write that holds the lock of the store only to copy the samples. |
| Code | The table `[source.machine]` of `crates/thunderbox/src/default.toml`; the first change of `crates/thunderbox-dashboard/tests/app_scene.toml`; `Samples`, `BLOCK`, `History::snapshot`, `History::push`, `History::take_from`, and `History::range` in `crates/thunderbox-source-sysinfo/src/history.rs`; `write` and `encode_into` in `crates/thunderbox-source-sysinfo/src/file.rs`; `write_store` and `Paths::save` in `crates/thunderbox-source-sysinfo/src/keeper.rs` |
| Tests | `the_dashboard_inside_the_program_keeps_24_hours_of_history` in `crates/thunderbox/src/sources.rs`. In `crates/thunderbox-source-sysinfo/src/history.rs`: `a_snapshot_shares_each_block_and_copies_no_sample`, `a_snapshot_keeps_its_samples_while_the_store_changes`, `a_block_that_the_store_copies_has_the_room_of_one_block`, `a_series_gives_each_sample_again_across_the_ends_of_its_blocks`, `a_range_holds_the_samples_of_a_filter_of_the_whole_series`, `a_full_day_of_one_series_takes_little_more_room_than_its_samples`, `a_full_series_does_not_grow_its_blocks_past_the_limit_of_count`, `a_move_from_the_staging_keeps_the_block_of_the_staging`, and `a_snapshot_returns_each_series_in_the_order_of_the_names`. `the_write_gives_gzip_the_bytes_of_the_encode` and `a_series_of_several_blocks_returns_with_the_same_bits` in `file.rs`. `the_write_holds_the_lock_of_the_store_only_to_take_the_snapshot` in `keeper.rs`. The file `docs/contributor/mutants/0187-the-blocks-of-the-store.toml` takes each rule out of the code. |
| Related | [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |

## Context

The data source sysinfo keeps a store of samples in memory. The option
`history` of ADR 0160 states how long the store keeps each sample, from 1
minute to 24 hours, and the default is 1 hour. ADR 0185 saves the store to a
file each 60 seconds and reads that file at the start. Before this record, the
built-in dashboard stated no `history`, so it kept 1 hour.

The owner of the project asked for one day on 2026-12-16. The owner then
answered two questions that decide the work:

1. **The scope is the built-in dashboard alone.** The constant
   `DEFAULT_HISTORY_MS` of the crate stays at 1 hour. A program that embeds the
   crate therefore does not get a large store unless it asks for it.
   `MIN_HISTORY_MS` and `MAX_HISTORY_MS` stay as they are.
2. **The write copies under the lock, and it encodes after the lock.** ADR 0185
   measured that the write held the lock of the store while it encoded the
   bytes inside the gzip stream. The collector of ADR 0171 and each query wait
   for that lock. A store of 24 hours made that wait 70 ms to 130 ms once each
   minute.

A probe of this record measured the code before the change with a full store
of 24 hours of 56 series. The section "Measurements" gives the method. The
probe found three more facts:

- **The store took 112 MiB, and not 74 MiB.** Each series held a `VecDeque`
  whose buffer doubles as it fills. A series of 86,401 samples had room for
  131,072 samples. One sample therefore took 24.3 bytes of memory, and not 16.
  ADR 0160 states this rule, and it gives 2 MiB for each series.
- **A write took 113 MiB more memory for a short time.** `file::encode` reserved
  room for the moments and the values, and not for the names and the forms of
  the series. The buffer of 37.6 MiB then doubled to 75 MiB near its end, and
  both buffers lived for a moment.
- **Each refresh read each sample of each series under the lock.**
  `History::range` filtered the whole series. A query of a window of 2 minutes
  for each of the 56 series took 1.91 ms with a store of 24 hours.

A full store of 24 hours of 56 series holds 56 times 86,401 samples of 16
bytes, which is about 74 MiB. A plain copy of that store each minute would
double the memory for a moment, and the copy itself takes time under the lock.

## Decision

### The built-in dashboard keeps 24 hours

The table `[source.machine]` of `crates/thunderbox/src/default.toml` states
`history = "24h"`. The comment above the table states the reason, the memory,
and the size of the file. `DEFAULT_HISTORY_MS`, `MIN_HISTORY_MS`, and
`MAX_HISTORY_MS` do not change.

The scene `app` of `scripts/record-demo.py` and the test of ADR 0176 make
their dashboard from that file. The first change of
`crates/thunderbox-dashboard/tests/app_scene.toml` now replaces the line
`history = "24h"` together with the line `kind = "sysinfo"`, because the data
source testdata takes no option `history`.

### A series keeps its samples in blocks

The type `Samples` of `crates/thunderbox-source-sysinfo/src/history.rs` holds
one series. It replaces the `VecDeque` of ADR 0160. It follows these rules:

1. The samples sit in blocks of `BLOCK`, which is 1,024 samples or 16 KiB.
   Each block sits behind an `Arc`, which is a pointer that counts its owners.
2. A new sample goes into the newest block while that block holds fewer than
   `BLOCK` samples. Otherwise the series starts a new block. A new block starts
   empty, and its buffer doubles up to `BLOCK` samples.
3. The series changes a block only while it is the one owner of the block. A
   clone can share a block. The series then copies that block before it adds a
   sample to it, or before it removes a sample from its end. The copy has room
   for `BLOCK` samples.
4. The series drops a sample at its start with a count of the dropped samples
   of the first block. It changes no block for that drop. It drops the first
   block when it dropped each sample of that block.
5. A clone of a series clones the `Arc` of each block, so it copies no sample.
6. `Samples::between` finds the first block of a range with a binary search on
   the newest moment of each block. It then reads the samples of the range
   alone. `History::range` takes its samples from that method.

The rule of time and the rule of count of ADR 0160 do not change. A full series
of `n` samples has room for fewer than `n + 2 * BLOCK` samples: the samples, the
dropped part of the first block, and the free room of the newest block. A full
day of one series at one sample each second takes 85 or 86 blocks, which is
about 1.33 MiB.

### The write holds the lock only for a snapshot

`write_store` in `crates/thunderbox-source-sysinfo/src/keeper.rs` takes these
steps:

1. It takes the lock of the store, and it calls `History::snapshot`. The method
   returns a clone of each series that holds a sample, with its name, in the
   order of the names. The clone shares the blocks, so the method copies no
   sample.
2. It lets the lock go.
3. It calls `file::write` with the snapshot. That function encodes the bytes
   of the format of ADR 0185 into a buffer of 64 KiB, and it gives each full
   buffer to gzip. No step holds all of the bytes inside the stream.

A sample that arrives during the write goes into the store, and the snapshot
does not hold it. The next write holds it. The snapshot can still share the
newest block of a series. The store then copies that block by rule 3 above, so
the snapshot keeps each sample of its own moment. The file therefore holds the
store of one moment, and a sample never breaks it.

The format of the file does not change. The version stays 1. The test
`the_write_gives_gzip_the_bytes_of_the_encode` holds that the stream holds the
bytes of the layout of ADR 0185.

### The rules of older records that this record replaces

- **ADR 0160.** Its decision 6 states that the buffer of a series doubles as it
  fills. Its detail 3 states that the buffer never doubles past the limit of
  count. The blocks above replace both rules. Each other rule of ADR 0160
  holds: the option, its default, its range, the rule of time, the rule of
  count, and the drop before the add.
- **ADR 0185.** Its section "The thread of the write" states that the thread
  encodes the bytes inside the stream under the lock of the store. The
  snapshot above replaces that rule. Each other rule of ADR 0185 holds. These
  rules are the thread `thunderbox-store-file`, the interval of 60 seconds, the
  write at the exit, and the temporary file. They are also `sync_all`, the
  rename, the lock file, the format, and the read at the start.

## Consequences

- **The memory grows over the first day.** The store of the built-in dashboard
  fills over 24 hours after a start with no store file. A machine of 10 cores
  that runs macOS gave 56 series, and a full day of them takes 74 MiB. The
  footprint at the right end of the status row shows the resident memory of
  the program, so its value grows over that day. The program held 14 MiB after
  a start with no store file. Five pages state the growth:

  - the reference of the data source sysinfo;
  - the reference of the command line;
  - the tutorial "Watch this machine";
  - the explanation "How thunderbox works";
  - the how-to guide "Keep, move, or turn off the history".
- **A start with a full day.** The program reads the store file before it draws
  the first frame. With a file of a full day, the first frame came 0.4
  seconds after the start. With no file, it came 0.02 seconds after the start.
  The read of a full day uses about 152 MiB of memory for a short time: the
  bytes inside the stream, and the decoded series. The system does not always
  take that memory back at once. The resident memory 70 seconds after such a
  start was therefore 89 MiB to 169 MiB in three runs. This record does not
  change the read.
- **The cost of a write.** The write of a full day runs on its own thread for
  about 1.6 seconds of one core each minute with the values of the probe. That
  is about 2.7 percent of one core. ADR 0185 gives 0.26 to 0.6 seconds for
  values with less noise. The write holds the lock for less than 0.1 ms, so
  neither the collector nor a refresh waits for it.
- **The copy after a write.** The next sample of the collector after a
  snapshot copies the newest block of each series that the snapshot still
  shares. That copy is 16 KiB at most for each series, or 0.9 MiB for 56
  series, one time for each write.
- **The queries.** A query reads the samples of its window alone. A query of 2
  minutes for each of 56 series of 24 hours took 0.04 ms, and it took 1.91 ms
  before this record.
- **The allocations of a frame.** The budgets of ADR 0176 count one frame with
  the data source testdata. This record changes no code of that path, and the
  test `crates/thunderbox-dashboard/tests/allocations.rs` passes with the same
  numbers. The collector allocates one block for each series each 1,024
  samples, which is each 17 minutes at one sample each second.
- **A program that embeds the crate** keeps 1 hour by default, as before. Its
  store takes the blocks too, so a series of 1 hour takes 4 or 5 blocks, 64 KiB
  to 80 KiB. The `VecDeque` of before took 64 KiB.
- **The pictures.** No scene declares the data source sysinfo, so no picture
  shows the store. The scene `app` reads the built-in dashboard with testdata
  in place of sysinfo, and its screen does not change.

## Measurements

### The probe

A probe of this record ran as a test of the crate, inside the module `keeper`.
It used an allocator that counts each byte that the heap holds. The change
removed the probe after the runs. The probe took these steps:

1. It read the names of the series of the machine with `Sampler`, with the
   sensors and the interfaces on. The machine gave 56 series.
2. It filled a store of 24 hours with one sample each second for each series:
   86,401 samples for each series, 4,838,456 in all. The values follow four
   models, by the index of the series. The first is a share in percent from an
   `f32`, as sysinfo gives it. The second is a count of bytes that moves in
   steps of 16 KiB. The third is a rate that is 0 for 7 samples of 10. The
   fourth is a temperature from an `f32`. Each model draws from a fixed
   generator, so each run gives the same values.
3. It wrote the store file 11 times with `Paths::save`. A second thread took the
   lock of the store each millisecond, and it recorded its longest wait.
4. It timed the part under the lock 11 times apart from the write.
5. It timed a query of a window of 2 minutes for each series, 11 times.
6. It read the file 5 times with `read` and `History::restore`.

This command ran the probe, with the folder of the file in a scratch folder:

```
PROBE_DIR=/scratch/day nix develop -c cargo test --release \
    -p thunderbox-source-sysinfo --lib probe -- --ignored --nocapture --test-threads 1
```

The machine was a Mac with 10 cores. The load average of one minute was 4 to
7. Each number is the median of the runs of one probe. The table gives the
medians of two probes, or of more, as a range.

| measure | before this record | after this record |
|---|---|---|
| the heap of the full store | 112.0 MiB, 24.27 bytes for one sample | 74.2 MiB, 16.08 bytes for one sample |
| the part under the lock | 34.8 ms to 34.9 ms | 0.024 ms to 0.033 ms |
| the longest wait of the second thread | 33.6 ms to 34.3 ms | 0.01 ms or less |
| the whole write | 1,560 ms to 1,565 ms | 1,597 ms to 1,603 ms |
| more heap during the write | 113.4 MiB | 1.1 MiB |
| the file | 12,581,450 bytes | 12,581,456 bytes |
| a query of 2 minutes for each of 56 series | 1.91 ms | 0.04 ms |
| the read and the decode of the file | 91.4 ms to 96.8 ms | 90.3 ms to 96.8 ms |
| `History::restore` of the file | 255 ms to 272 ms | 289 ms to 304 ms |
| the most heap during the read and the restore | 151.8 MiB | 151.8 MiB |

The file holds 2.6 bytes for one sample, because the values of the probe hold
more noise than the values of a machine. ADR 0185 measured 1.304 bytes for one
sample on the built-in dashboard, which gives about 6 MiB for a full day. The
two files differ by 6 bytes, because gzip got the bytes in other pieces. The
bytes inside the two streams are the same, and the tests of `file.rs` hold
that rule.

### The size of a block

The probe ran with three sizes of a block on the same machine:

| `BLOCK` | heap of the full store | part under the lock | whole write |
|---|---|---|---|
| 256 | 74.9 MiB | 0.081 ms | 1,625 ms |
| 1,024 | 74.2 MiB | 0.026 ms | 1,600 ms |
| 4,096 | 74.0 MiB | 0.014 ms | 1,608 ms |

Each size keeps the lock far under one millisecond. A larger block gives each
series more free room, and the copy after a write copies more. A block of
4,096 samples takes 64 KiB, so 56 series would copy 3.5 MiB after each write.
The project took 1,024 samples, which copies 0.9 MiB at most.

### The program

A script started the release build in a pseudo-terminal of 110 or 200 by 32
cells, with `--state-dir` in a scratch folder. It copied the file of the probe
into that folder first. It read the resident memory of the process with
`ps -o rss=` at 20, 70, and 75 seconds. It then sent `q` and `y`. The build
before this record ran a copy of the new `default.toml`, so both builds kept 24
hours. The load average of one minute was 8 to 36.

| build | store file | first frame after the start | resident memory at 70 seconds | stop after `y` |
|---|---|---|---|---|
| this record | none | 0.024 s | 14.1 MiB | 0.014 s |
| this record | a full day | 0.406 s, 0.433 s, 0.449 s | 89.2 MiB, 168.6 MiB, 165.7 MiB | 1.77 s, 1.74 s, 1.81 s |
| before this record | a full day | 0.944 s, 0.409 s, 0.388 s | 202.4 MiB, 273.4 MiB, 203.2 MiB | 1.69 s, 1.70 s, 1.68 s |

The write at 60 seconds raised the memory of the build before this record by
about 50 MiB to 100 MiB. The memory of this record did not rise at that write. The
stop after `y` holds the last write of the file, which takes about 1.7 seconds
for a full day with the values of the probe.

### The tests that held each rule

The file `docs/contributor/mutants/0187-the-blocks-of-the-store.toml` holds one
mutant for each rule. This command ran it:

```
python3 scripts/mutate.py docs/contributor/mutants/0187-the-blocks-of-the-store.toml
```

The run of 2026-12-17 used nextest on the Mac above. The command with no
mutant passed in 195.2 seconds, and the load average of one minute was 11 to
17. Each mutant gave the result that the file expects:

| mutant | rule | result | tests that failed |
|---|---|---|---|
| 1 | the built-in dashboard keeps 24 hours | caught | `the_dashboard_inside_the_program_keeps_24_hours_of_history`, and 4 tests of `allocations.rs`, because the first change of `app_scene.toml` then finds no text |
| 2 | a snapshot copies no sample | caught | `a_snapshot_shares_each_block_and_copies_no_sample` |
| 3 | the write holds the lock only for the snapshot | caught | `the_write_holds_the_lock_of_the_store_only_to_take_the_snapshot` |
| 4 | a copy of a shared block has the room of one block | caught | `a_block_that_the_store_copies_has_the_room_of_one_block` |
| 5 | a block holds `BLOCK` samples or fewer | caught | 5 tests of `history.rs` |
| 6 | the series drops a block when it dropped each sample of the block | caught | 5 tests of `history.rs` |
| 7 | the series drops an empty block at its end | caught | `a_series_gives_each_sample_again_across_the_ends_of_its_blocks` |
| 8 | the oldest sample comes after the dropped samples | caught | 8 tests of `history.rs` and `file.rs` |
| 9 | the samples start after the dropped samples | caught | 4 tests of `history.rs` and `file.rs` |
| 10 | the staging keeps its block | caught | `a_move_from_the_staging_keeps_the_block_of_the_staging` |
| 11 | a range holds its last moment | caught | 26 tests of the crate |
| 12 | a range starts at its first moment | caught | 4 tests of `history.rs` |
| 13 | a range of the first block starts after the dropped samples | caught | 8 tests of `history.rs` |
| 14 | a range skips each block before its first moment | missed | none |

Mutant 14 changes the binary search so that it starts at the first block. The
range then reads each block, and it returns the same samples. The rule is a
rule of speed alone, so no test of a result can hold it. The probe measured
the cost. A query of 2 minutes for each of 56 series took 0.04 ms with the
binary search. A first form of the blocks read each sample of each block, as
mutant 14 does, and the same query took 3.66 ms. The code before this record
took 1.91 ms.

## Designs that the project rejected

- **A history of 24 hours as the default of the crate.** The owner chose the
  built-in dashboard alone. A program that embeds the crate would otherwise
  hold about 74 MiB after one day with no request.
- **A copy of the whole store under the lock.** Each write would then hold a
  second copy of each sample, 74 MiB for a full day of 56 series, until the
  encode ends. ADR 0185 rejected that copy for 77 MB. The probe did not time
  the copy itself. The snapshot gives the same consistent store for 1.1 MiB.
- **A copy of one series at a time, with the lock taken for each series.**
  Each wait for the lock would be short. The format of ADR 0185 shares one
  time column between the series, so the encode needs every series at once,
  and the copies still take 74 MiB. The series would also come from different
  moments, so the file would not hold the store of one moment.
- **A second store that takes only the new samples at each write.** The second
  store would hold a copy of each sample for the whole run. A full day of 56
  series would then take 74 MiB more, for as long as the program runs.
- **An `Arc` around each whole series, with a copy when the series changes.**
  The snapshot would then be cheap, but the next sample of the collector would
  copy each whole series under the lock. That copy is the copy of the whole
  store above, on the collector.
- **The encode into one buffer, and gzip after it.** The buffer of a full day
  holds 37.6 MiB, and the old estimate of its size made it double to 75 MiB.
  The write in pieces of 64 KiB took 1.1 MiB in all.
- **The `VecDeque` of ADR 0160.** It took 112 MiB for a full day, and it gives
  no clone that copies no sample.
- **A new format of the file.** The snapshot and the blocks needed no change of
  the format, so the file stays at version 1.
