# ADR 0234: A logger holds only the samples that no write saved

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-02 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | The constant `HISTORY_MS` of `crates/thunderbox-source-sysinfo/src/logger.rs`; `scan_chunks`, `scan`, and `holds` of `days.rs`; `DayFiles::take_faults` of `day_files.rs`; the type `Report` of `keeper.rs`; `Files::note` and `Files::close` of `crates/thunderbox/src/store_file.rs`; `log_damage` of `crates/thunderbox/src/logger.rs` |
| Tests | The tests of `logger.rs`, `keeper.rs`, `day_files_tests.rs`, and `days_tests.rs`, and the state model of ADR 0232. The tests of `store_file.rs` and `logger.rs` of `crates/thunderbox`. The file `docs/contributor/mutants/0234-small-logger.toml` takes each rule out of the code. |
| Related | [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md), [ADR 0220](0220-the-logger-holds-a-whole-store-and-writes-a-whole-file.md), [ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md), [ADR 0231](0231-the-start-joins-the-store-file-with-one-file-for-each-utc-day.md), [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md), [ADR 0233](0233-the-start-copies-the-store-file-of-an-older-release-into-the-day-files.md) |

## Context

A logger answers no query. It held the samples of 24 hours in its memory, because each
write of an older release needed the whole store. ADR 0220 asked whether the cost of
that store justifies a second format. ADR 0232 then gave each write only the new
samples, so a logger needs no store for its writes.

Two more questions came with that change:

- The reader of a day file joined the samples of all chunks before it returned. A
  logger reads the file of the present day at its start, and it uses only the newest
  sample of each series.
- A write reads the file again when the length of the file changed. It repaired damage
  that it found there, and it told nobody.

## Decision

### What a logger holds

- The store of a logger has a history of 0 milliseconds. It therefore keeps the newest
  sample of each series alone. The logger reads the moment of that sample to know that
  its collector works, as ADR 0219 states.
- The queue of ADR 0232 holds the samples that no write saved. A write without an error
  drops them. After an error, they wait for 60 writes, which is one hour.
- A logger reads the store file of an older release and copies it into the day files, as
  ADR 0233 states. Of the day files, it reads only the file of the present day.

The line of the logger about its start named the count of the samples that it read. A
logger keeps none of them now, so the line names the files alone.

### The reader of one chunk at a time

The function `scan_chunks` gives each chunk to its caller, and then drops it. The
caller decides what stays in the memory:

- The function `scan` joins the samples of the wanted time. A logger wants none of them,
  so it holds one chunk.
- The function `holds` compares a new file of an import with the samples that it must
  hold. It makes no second copy of them.

The reader holds the compressed bytes of one day file in its memory while it reads that
file.

The joined samples lie in the blocks of the store, and not in a list that grows. A list
that grows takes up to two times its room. The store then takes one series at a time.

### The damage that a write finds

The thread of the writes reports damage that a write finds. ADR 0222 and ADR 0232 hold
the sentences, and no sentence is new:

- The status row shows the sentence of a damaged day file until the end of the run. The
  sentence of a write with an error comes first. The sentence of the open comes second.
- The exit writes the line of a damaged day file. It also does so for the last write.
- The logger writes that same line into its log one time.

Damage that the program cannot copy stays in the file, and a later write can find it
again. The thread gives no second report of the same fault.

The state model of ADR 0232 runs a logger with this small store. It also checks that a
write reports each damage that it repairs, and that it reports no damage that nobody
made.

## Consequences

- The memory of a logger does not grow with the day.
- A logger finds damage in the file of the present day alone. The next dashboard finds
  damage in an older file of its history.
- A dashboard that takes the files from a logger reads all samples from the disk, as
  before.
- The import still reads the whole store file into the memory, because that file is one
  chunk.

## Measurements

The machine, the made-up values, and the rows are those of ADR 0232. Two full days of 59
series stood on the disk. The memory is the physical footprint of the process. The load
average was 4 to 6.

| measure | before this record | now |
|---|---|---|
| a logger after its start | the store of 24 hours, 206 MiB to 238 MiB (ADR 0219) | 7.6 MiB to 7.9 MiB |
| a logger after one more full day | the same | 9.0 MiB to 9.3 MiB |
| the files at the start of a logger | not measured | 90 ms to 95 ms |
| the start of a dashboard, time | 493 ms to 526 ms | 370 ms to 395 ms |
| the start of a dashboard, highest memory | 192 MiB to 199 MiB | 87 MiB to 88 MiB |
| the first start with the import, time | 1,292 ms to 1,367 ms | 1,228 ms to 1,269 ms |
| the first start with the import, highest memory | 366 MiB to 411 MiB | 270 MiB to 279 MiB |
| a write of one minute, median | 5.8 ms | 5.5 ms to 5.6 ms |

The rows about a logger are of a probe that runs the code of the files and holds no
collector. A real logger with its collector held 3.4 MiB after two minutes, with no
older file.

The first form of this change copied each series into a list for the store. Its start of a
dashboard took 605 ms to 641 ms. The store now takes the blocks of the reader one after
the other, and it looks for the name of a series one time.

## Designs that the project rejected

- **A logger with no store at all.** The collector writes into the store and into the queue
  in one step. A second way for a logger would need its own tests, and it would save the
  memory of one block for each series.
- **The log beside the store file of ADR 0220.** A day file is such a log, and every program
  of this release reads it. A second file has no more use.
- **A reader that takes the compressed bytes in parts.** The search for the next chunk after
  damage goes back in the file. A file of one day takes about 7 MB, so the gain is small.
- **A new sentence for damage that a write finds.** The sentence of ADR 0232 is true there
  too, because the file misses some samples.
