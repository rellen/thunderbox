# ADR 0231: The start joins the store file with one file for each UTC day

| field | value |
|---|---|
| Status | Accepted. [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) replaces the rule for a clock that moves back, and the rule that the start changes no day file. |
| Recorded | 2027-01-01 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | `crates/thunderbox-source-sysinfo/src/days.rs`; the type `Limits` and the functions `decode_at_most` and `decompress_first` of `crates/thunderbox-source-sysinfo/src/file.rs`; the function `open_with` of `crates/thunderbox-source-sysinfo/src/keeper.rs` |
| Tests | The tests of `crates/thunderbox-source-sysinfo/src/days_tests.rs`, and the tests of `keeper.rs` that write a day file. The tests of `file.rs` and of `file_properties.rs` that state a limit of the samples. The file `docs/contributor/mutants/0231-day-files.toml` takes each rule out of the code. |
| Related | [ADR 0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0219](0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md), [ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md), [ADR 0230](0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md) |

## Context

The owner of the project asked for 7 days of samples, with a file for each day.
The program writes the whole store file each 60 seconds, as
[ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md)
states. Seven days in that one file would multiply the bytes of each write.

A program that appends the new samples to the file of the present day writes far
fewer bytes. An older release does not know such a file. A person can install a
new release and then return to the release before it. That release must not lose
the samples of the new files.

The project therefore adds the reader of the new files before the writer. This
record states the files and the read. No release writes such a file yet.

## Decision

### The files

A **day file** holds the samples of one UTC day. Its name is the name of the
store file, a full stop, and the date, for example
`sysinfo-build-01.bin.gz.2026-12-31`. It stands in the folder of the store file.
Each UTC day has 24 hours, so a time zone and daylight saving change no file.

A day file is a sequence of chunks. A **chunk** is one whole gzip stream in the
format of
[ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md).
The checksum of gzip covers each chunk. The command `gzip -dc` reads the whole
file.

### The read of one file

- The chunks give their samples in the order of the file. For each series, a
  chunk replaces the older samples that are not before its first sample. A clock
  that moves back leaves such samples. A chunk that stands twice in the file
  counts once.
- A chunk that is damaged costs that chunk alone. The reader looks for the next
  place that starts as a chunk does, and it continues there.
- A chunk that is not complete at the end of the file gives no sample. A stop of
  the power leaves such an end.
- A chunk of another machine gives no sample.
- A file with a chunk of a higher version of the format gives no sample at all. A
  later release wrote that file. Only that release knows what such a chunk says
  about the others.
- The two limits of ADR 0185 apply to the sum of all chunks of one file. The
  reader stops at the chunk that passes a limit, and it keeps the samples before
  that chunk.
- A sample outside the day of the name does not count.

### The start

The start reads the store file first, with the rules of ADR 0185 and of
[ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md).
It then reads the day files from the start of the history to the present moment.
It reads no file of a later date, because a wrong clock can leave such a file.

The join of the two holds each moment of both:

- At a moment that both hold, the join takes the samples of the store file. A
  sample therefore never counts twice.
- At such a moment, a value of the day file wins over a hole of the store file. A
  hole is a sample that is not a number.
- When the store file starts after the last sample of the day file, the join adds
  a hole halfway between the two. An older release does not know the day file, so
  it writes no such hole. The join adds none when both hold the first moment of
  the store file, or when the store file starts with a hole.

The start changes, moves, and deletes no day file. It reports no fault of a day
file. The thread still writes the store file alone, with the whole store.

## Consequences

- A person sees no change, because no day file exists yet.
- A person can return from the next release to this one. This release then shows
  the samples of the day files inside its history. It also saves them in the
  store file.
- A store file can hold samples of a day whose file has a higher version. This
  release then shows the samples of the store file, and it leaves the day file as
  it is. It joins nothing into that file, so no sample counts twice there.
- The change that adds the writer must report a damaged day file to the person,
  because the writer changes that file. It must also state when the program
  deletes a day file, and what happens to a file of a later date.
- After damage, the search can find the first bytes of a chunk inside the damaged
  chunk. The read there returns an error, and the search continues. The limit of
  the bytes also bounds this work.
- The other rules of ADR 0185 and of ADR 0222 still hold.

## Measurements

The machine was a Mac with 10 cores and a load average of 5.0. A probe compiled
the modules `days`, `file`, and `history` in a release build. It made two full days
of 59 series at one sample each second, with made-up values. Each day file held
1,440 chunks. Each row is the middle of three runs of the start, which filled a
store of 24 hours with 5.1 million samples.

| files | time of the start | memory of the process |
|---|---|---|
| a full store file, and no day file | 355 ms | 191 MiB |
| a full store file, and two day files | 583 ms | 314 MiB |
| no store file, and two day files | 482 ms | 198 MiB |

The second row is rare. It needs a full store file and the full day files of a later
release. The files were in the cache of the system, so a first read takes longer.

## Designs that the project rejected

- **Chunks at the end of the store file.** The reader of the release before this
  one stops after the first gzip stream. It took such a file of 1,440 chunks and
  returned 60 samples of 86,400, with no error. Its next write would then replace
  the file, and the other samples would be lost.
- **Days of local time.** A change of the time zone gives two files that overlap,
  and daylight saving gives days of 23 and of 25 hours.
- **The writer and the reader in one release.** A person who returns to the release
  before it would then see an empty history.
- **A read of the good part of a file with a higher version.** The reader cannot
  know whether a later chunk replaces a chunk that it reads. A sample could then
  count twice.
