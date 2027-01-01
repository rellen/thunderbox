# ADR 0233: The start copies the store file of an older release into the day files

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-01 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | The methods `import`, `import_day`, and `retire` of `crates/thunderbox-source-sysinfo/src/day_files.rs`; the function `prepare` of `crates/thunderbox-source-sysinfo/src/keeper.rs`; the constant `NOT_COPIED` of `crates/thunderbox/src/store_file.rs` |
| Tests | The tests of `day_files_tests.rs` with the word import in their names, the tests of `keeper.rs`, and the state model of ADR 0232. The file `docs/contributor/mutants/0233-import.toml` takes each rule out of the code. |
| Related | [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0222](0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md), [ADR 0231](0231-the-start-joins-the-store-file-with-one-file-for-each-utc-day.md), [ADR 0232](0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md) |

## Context

An older release keeps its samples in the store file `sysinfo-KEY.bin.gz`. This
release writes one file for each UTC day, as ADR 0232 states. The samples of the store
file must not be lost. A logger of an older release can also run beside a new
dashboard, so a store file can come again at any time.

## Decision

Each start that finds a store file takes these steps, while it holds the lock:

1. It divides the samples of the store file by UTC day.
2. For each day, it reads the day file and joins the two with the rules of ADR 0231.
   It changes nothing when the day file holds each sample already.
3. It writes the joined day to a temporary file, and waits until the bytes reach the
   disk. It reads that file again, and it compares each sample.
4. It renames the temporary file to the name of the day file.
5. After the last day, it waits until the names reach the disk.
6. It renames the store file to `sysinfo-KEY.bin.gz.imported`. When that name holds a
   file, it deletes the store file instead. It waits again until the names reach the
   disk.

A stop at any step loses no sample. The store file keeps its name until step 6, and the
next start takes the steps again with the same result.

The start of the day gets a hole when the samples of the store file follow the file of
an earlier day. A chart then draws a gap there.

A day file can refuse the samples. It can hold a higher version or belong to another
program, or the system can return an error. The store file then keeps its name while it
holds samples of such a day. The other days get their samples. The chart still shows the
samples of the store file, and the status row reports the fault. The next start tries
again.

The program deletes the file `.imported` 8 days after the import. A person who returns to
an older release can rename it to the name of the store file before that.

A damaged store file follows the rules of ADR 0222. The day files still give their
samples.

## Consequences

- The first start after an update takes longer. The section "Measurements" states the
  time.
- A new dashboard can take the files from a logger of an older release. That logger then
  writes a store file again, and the next start of this release copies it.
- While such an older logger runs, its store file wins at a moment that both files hold.
- The older release shows no sample of a day file. It shows them again only when its own
  store file holds them.

## Measurements

The machine and the made-up values are those of ADR 0232. The store file held 24 hours that
touched two UTC days. Each row is the range of three first starts with the import.

| data | size of the store file | time of the start | highest memory |
|---|---|---|---|
| no hole | 3.71 MB | 1,347 ms to 1,355 ms | 389 MiB to 405 MiB |
| a stop of 20 seconds with a hole in each series, each 10 minutes | 3.62 MB | 1,292 ms to 1,323 ms | 366 MiB to 367 MiB |
| the same, and a hole in place of 3 of 10 samples of each temperature | 3.88 MB | 1,351 ms to 1,367 ms | 371 MiB to 411 MiB |

Only the first start after an update pays this cost. A later start took about 0.5 seconds.

## Designs that the project rejected

- **The store file stays, and each start joins it.** Each start would then read a file
  that changes no more, and the samples would stand in two places for 8 days.
- **A deletion of the store file at once.** A person who returns to an older release
  would have no history.
- **A chunk at the end of each day file with the samples of the store file.** The chunk
  would replace the newer samples of its time, and a second import would add it again.
- **The store file keeps only the days that no file took.** This needs one more write of
  that file, and a fault there can lose samples.
