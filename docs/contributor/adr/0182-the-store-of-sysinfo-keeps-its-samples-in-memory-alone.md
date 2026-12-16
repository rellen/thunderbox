# ADR 0182: The store of the data source sysinfo keeps its samples in memory alone

| field | value |
|---|---|
| Status | Superseded by [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md) |
| Recorded | 2026-12-16 |
| Source | The owner of the project asked "if I wanted to save the time series data from the default to disk for later retrieval if the program comes back, what should the format be?" on 2026-12-07. The owner then wrote "build the size prototype first, then write the ADR" on 2026-12-16. On the same day, the owner asked for a check of a Rust crate that compresses the samples better than pco, and then asked to add that research to this record. |
| Code | `History` in `crates/thunderbox-source-sysinfo/src/history.rs`; `Sampler::sample` in `crates/thunderbox-source-sysinfo/src/sample.rs`; the prototype `prototypes/store-size/src/main.rs`, which holds the measurements |
| Tests | No test holds the question. The prototype checks that each format returns each sample with the same bits. |
| Related | [ADR 0010](0010-the-program-that-runs-alone-is-a-dashboard-over-sysinfo.md), [ADR 0038](0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md), [ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md), [ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) |

## Context

The data source sysinfo reads the machine that runs the program. The machine
keeps no past, so the data source keeps a store of samples in memory.
[ADR 0160](0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md)
lets a dashboard state how long the store keeps each sample, from one minute to
24 hours.
[ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md)
lets the store take its samples on its own clock, one each second by default.

A restart of the program empties the store. A dashboard that keeps 24 hours of
history therefore loses up to 24 hours of samples at each restart. The owner of
the project asked for a file that keeps the samples after a restart. The owner
asked for a format that is fast, and that takes little room on a disk.

Three texts of the project state that no such file exists:

- `README.md` states "thunderbox stores a dashboard. It never stores a
  measurement."
- Section 9 of [the architecture](../architecture.md) states that the store
  "writes no sample to a disk".
- [How thunderbox works](../../user/explanation/how-thunderbox-works.md) states
  that the store writes nothing to a disk.

Four facts of the store decide the shape of a file:

1. One sample takes 16 bytes in memory: a moment of 8 bytes and a value of 8
   bytes. ADR 0160 counts 33 series on a machine of 8 cores that runs Linux.
   That machine holds 45,619,728 bytes of samples for 24 hours at one sample
   each second.
2. `Sampler::sample` writes every series of one sample with the same moment.
   One time column can therefore serve every series. A series that starts
   later, such as the temperature, starts at a later index of that column.
3. The store writes a hole as a number that is not a number. A file must keep
   that value.
4. The list of the processes keeps no past
   ([ADR 0047](0047-the-process-list-of-sysinfo-keeps-no-past.md)). A file
   therefore holds no list of the processes.

## Decision

The project takes no decision. The store keeps its samples in memory alone,
and a restart of the program empties it.

## Consequences

A person who needs the samples after a restart has one way today. That person
runs Prometheus and the program `node_exporter`, which reads a machine for
Prometheus. The person then points a dashboard at the data source prometheus.
Prometheus keeps the samples on its own disk. The
sentence "It never stores a measurement" of `README.md` then stays true.

The prototype `prototypes/store-size` stands outside the workspace. The checks
of section 4 of `CLAUDE.md` do not build it, so a change to the crate
`thunderbox-source-sysinfo` can break it. A person who runs it again must first
make it compile.

## Measurements

The prototype `prototypes/store-size/src/main.rs` measures seven formats. It
takes these steps:

1. It makes a data source with `SysinfoSource::new()`. The store of that data
   source takes one sample each second.
2. It asks for each signal one time. The first query starts the thread of the
   store, and the query of the temperature starts the series of the
   temperature.
3. A thread changes the load each 30 seconds. It keeps from 0 to 4 processors
   busy, and it holds 32 MiB of memory for each busy processor.
4. After the collection, it reads each series with one query. The point limit
   of the query is 10,000,000, so the store returns each sample as it is.
5. It writes all series in each format, and it reads each result back. It
   checks that each moment and each value returns with the same bits. A format
   of text returns a hole as one fixed number that is not a number, and the
   check accepts that number for a hole.
6. It runs each encoder and each decoder 21 times, and it states the median
   time.

These are the seven formats:

| format | what the file holds |
|---|---|
| pairs | The file holds the moment and the value of each sample in 16 bytes. The store holds this form in memory. |
| columns | The file holds one time column for every series, and one column of values for each series. It compresses nothing. |
| columns, gzip | gzip compresses the columns at its default level. The crate `flate2` does the work. |
| OpenMetrics text | The file holds one line of text for each sample, with a timestamp. The command `promtool tsdb create-blocks-from openmetrics` of Prometheus reads this form. |
| OpenMetrics text, gzip | gzip compresses the text at its default level. |
| columns, pco | The crate `pco` compresses each column of the columns without loss. |
| Gorilla, tsz | The file holds one stream for each series, in the form of the Gorilla paper of Facebook. The crate `tsz` does the work. A stream stores the difference of two successive differences of the moments. It also stores the bits that differ between two successive values. |

The command, from the root of the repository:

```
cargo run --release --manifest-path prototypes/store-size/Cargo.toml -- 15m
```

The input is one run of 900 seconds on 2026-12-16. The machine was a Linux
container with 4 processors and no sensor of temperature. A container is a
group of processes that the kernel keeps apart from the rest of the machine. Release
1.100.1 of Rust built the prototype. The run gave these facts:

- The store held 27 series, with 899 to 901 samples in each series, and
  24,309 samples in all.
- The 4 series of the temperature held only holes, which is 3,600 holes.
- Each series was one run of the shared time column, which held 901 moments.
- 24,269 gaps between two samples were 1,000 milliseconds long. 13 gaps were
  616 milliseconds long, one after the first sample of each of 13 series. The
  constructor takes that first sample, before the clock of the collector
  starts.

The result is the two tables that the program writes. This record shows the
second table first, because that table leaves out the 4 series that hold only
holes. The last two columns multiply the bytes of one sample by 33 series, and
by the count of samples of one hour or of 24 hours.

| format | bytes | bytes of one sample | share of pairs | encode, nanoseconds for one sample | decode, nanoseconds for one sample | round trip | one hour, 33 series | 24 hours, 33 series |
|---|---|---|---|---|---|---|---|---|
| pairs | 331793 | 16.022 | 100.0% | 2 | 2 | exact | 1.82 MiB | 43.56 MiB |
| columns | 173377 | 8.372 | 52.3% | 11 | 1 | exact | 971.3 KiB | 22.76 MiB |
| columns, gzip | 17474 | 0.844 | 5.3% | 101 | 8 | exact | 97.9 KiB | 2.29 MiB |
| OpenMetrics text | 1039530 | 50.197 | 313.3% | 103 | 52 | exact | 5.69 MiB | 136.49 MiB |
| OpenMetrics text, gzip | 81118 | 3.917 | 24.4% | 506 | 84 | exact | 454.4 KiB | 10.65 MiB |
| columns, pco | 14615 | 0.706 | 4.4% | 72 | 7 | exact | 81.9 KiB | 1.92 MiB |
| Gorilla, tsz | 35366 | 1.708 | 10.7% | 18 | 9 | exact | 198.1 KiB | 4.64 MiB |

The first table of the program holds every series:

| format | bytes | bytes of one sample | share of pairs | encode, nanoseconds for one sample | decode, nanoseconds for one sample | round trip | one hour, 33 series | 24 hours, 33 series |
|---|---|---|---|---|---|---|---|---|
| pairs | 389505 | 16.023 | 100.0% | 1 | 2 | exact | 1.82 MiB | 43.57 MiB |
| columns | 202297 | 8.322 | 51.9% | 11 | 1 | exact | 965.5 KiB | 22.63 MiB |
| columns, gzip | 17629 | 0.725 | 4.5% | 92 | 8 | exact | 84.1 KiB | 1.97 MiB |
| OpenMetrics text | 1248372 | 51.354 | 320.5% | 96 | 49 | exact | 5.82 MiB | 139.64 MiB |
| OpenMetrics text, gzip | 92169 | 3.792 | 23.7% | 471 | 84 | exact | 439.9 KiB | 10.31 MiB |
| columns, pco | 14851 | 0.611 | 3.8% | 65 | 6 | exact | 70.9 KiB | 1.66 MiB |
| Gorilla, tsz | 36482 | 1.501 | 9.4% | 16 | 8 | exact | 174.1 KiB | 4.08 MiB |

The pairs of this run take 16.02 bytes for one sample, and ADR 0160 counts 16
bytes. The column "24 hours" of the pairs therefore agrees with the 45,619,728
bytes of ADR 0160, which are 43.51 MiB.

The measurement has these limits:

- It holds one run on one machine. The processors of that machine stay idle
  apart from the load thread, and the swap area and the network change little.
  A series that repeats one value costs a compressed format a few bits for
  each sample. The numbers of a desktop change more, so each compressed format
  costs more there. The order of the formats can change too.
- The machine holds no sensor of temperature, so 4 series hold only holes. A
  hole costs almost nothing in a compressed format, so the first table above
  leaves those series out.
- The first run measured no machine that runs macOS. The section
  "A second run on macOS" below measures one.
- The sizes for one hour and for 24 hours multiply the bytes of one sample by
  33 series and by the count of samples. The cost of one sample in a compressed
  format can change with a longer series.

## A second run on macOS

The second run answers one question: does a crate of Rust compress these
samples to fewer bytes than pco, with no loss? The prototype gained 45 more
formats for that question, so it now measures 52 formats.

### The method

The prototype has three new options and one variable:

- `--save FILE` writes the collected samples into a file in the format
  `pairs`.
- `--load FILE` reads such a file and measures it again, with no collection.
  Each measurement of this section reads one file of samples.
- `--columns`, together with `--load`, compresses each column alone in several
  codecs, and it prints the size of each column.
- The variable `STORE_SIZE_ONLY` keeps only the formats whose name holds its
  text.

These are the commands, from the root of the repository:

```
cargo build --release --manifest-path prototypes/store-size/Cargo.toml
prototypes/store-size/target/release/store-size 15m --save samples.bin
prototypes/store-size/target/release/store-size --load samples.bin
prototypes/store-size/target/release/store-size --load samples.bin --columns
```

The collection ran for 15 minutes on 2026-12-16, on a Mac with an M1 Max
processor of 10 cores and macOS 26.6.2. Release 1.100.1 of Rust built the
prototype. The store held 56 series and 50,400 samples. No series held a hole,
so the first table and the second table of the prototype are equal.

These terms name the steps of a format:

- A **general compressor** compresses any bytes and knows nothing of numbers.
  gzip, zstd, brotli, and xz are general compressors.
- **One file** of pco holds one header and one chunk for each column. The
  format "columns, pco" of the first run writes a separate file of pco for
  each column.
- **Each column once** means that a column whose bits equal the bits of an
  earlier column holds only the index of that earlier column.
- **Best of 7** means that the encoder tries seven configurations of pco on
  each column, and it keeps the smallest chunk.

### The measurements

The prototype also writes a third table. That table leaves out the 23 series
that repeat an earlier series, so 33 series and 29,714 samples remain. The
column "no copies" below comes from that table. It is a model of a machine
that has fewer copies. Each round trip was exact. Each time is the median of 21
runs, divided by the count of samples.

| format | bytes of one sample | bytes of one sample, no copies | encode, nanoseconds for one sample | decode, nanoseconds for one sample | crates | the crates hold Rust alone |
|---|---|---|---|---|---|---|
| columns, pco (the format of the first run) | 1.372 | 1.900 | 64 | 5 | `pco` 1.1.0 | yes |
| columns, gzip (the format of the first run) | 1.387 | 2.294 | 162 | 12 | `flate2` 1.1.11 | yes |
| Gorilla, tsz (the format of the first run) | 2.083 | 2.847 | 15 | 8 | `tsz` 0.1.4 | yes |
| columns, pco level 12, one file | 1.355 | 1.880 | 128 | 7 | `pco` | yes |
| columns, pco level 12, one file, each column once | 1.126 | 1.880 | 120 | 6 | `pco` | yes |
| columns, pco level 8, one file, each column once, gzip 9 | 1.025 | 1.735 | 85 | 7 | `pco`, `flate2` | yes |
| columns, pco level 8, one file, each column once, zstd 3 | 1.039 | 1.761 | 63 | 4 | `pco`, `zstd` 0.14.5 | no |
| columns, pco best of 7, each column once, gzip 9 | 0.987 | 1.671 | 555 | 9 | `pco`, `flate2` | yes |
| columns, pco best of 7, each column once, brotli 11 | 0.975 | 1.651 | 1397 | 12 | `pco`, `brotli` 9.1.5 | yes |
| columns, brotli 11 | 1.047 | 1.768 | 4351 | 13 | `brotli` | yes |
| columns, xz 9 | 1.047 | 1.779 | 875 | 62 | `liblzma` 0.4.9 | no |
| columns, zstd 19 | 1.143 | 1.947 | 839 | 8 | `zstd` | no |
| columns, q_compress | 1.493 | 2.091 | 98 | 13 | `q_compress` 0.11.7 | yes |
| columns, ALP, pco for the integers | 1.525 | 2.044 | 99 | 7 | `alp` 0.0.6, `pco` | yes |
| the best of Gorilla, Chimp, Chimp128, Elf, and a decimal form | 1.904 | 2.611 | 71 | 12 | `graupel` 0.1.0 | yes |

A crate that does not hold Rust alone links a library of C. Chimp, Chimp128,
Elf, and ALP are codecs of numbers of the type `f64`, as Gorilla is.

The option `--columns` compressed each of the 56 columns alone, with no time
column and no header. The sums of the columns are 67,149 bytes in pco at level
12, 67,556 bytes in xz 9, 67,864 bytes in zstd 19, and 65,646 bytes in brotli
11. One column therefore costs about the same in each codec.

### What the second run found

- **No crate compresses one column clearly better than pco.** A second step
  after pco makes the file smaller. Write every column into one file of pco,
  write each column once, and give the result to gzip. That format takes 1.025
  bytes for one sample, and pco alone takes 1.372 bytes. That is 25 percent
  fewer bytes. The encoder takes 1.3 times the time of pco, and the decoder
  takes 1.4 times the time. Both crates hold Rust alone, and the prototype
  already used both.
- **Most of the gain comes from copies.** All 10 series of the temperature of
  the cores hold the same 900 values. 14 series of the network hold only zeros,
  and the series of `lo0` that receives equals the series that sends. That is
  23 copies in 56 series. pco compresses each column alone, so it pays for each
  copy. The cause of the copies of the temperature is not confirmed.
- **The rest of the gain comes from runs of one value.** The collector reads
  the sensors each 5 seconds, so a column of a temperature changes one time in
  5 samples. pco holds no code for a run. A general compressor over the chunks
  of pco takes about 6 percent off. Without the copies, the format with gzip
  takes 1.735 bytes against 1.900 bytes of pco, which is 9 percent fewer bytes.
- **Brotli at quality 11 gives the smallest file, at a high cost.** After pco,
  brotli takes 0.975 bytes for one sample, 29 percent fewer than pco alone. Its
  encoder takes 22 times the time of pco. An encode of a store of 24 hours each
  minute then takes about 7 percent of one processor, against about 0.4 percent
  for the format with gzip.
- **Three tries gave no gain.** The options level 12 and lookback of pco gave
  almost nothing. An XOR of each value with the value before it, or a shuffle of
  the bytes, before zstd, brotli, or xz made each file larger. The crate
  `lzma-rs` wrote no match, so it compressed nothing.
- **The delta mode Conv1 of pco 1.1.0 rejects 64-bit numbers.** It returned the
  error `Conv1 delta encoding is only supported for types with 32 or fewer
  bits`.
- **The codecs of numbers of the type `f64` lose to pco.** ALP stores a value as a
  decimal integer. Many values here are results of a division, such as
  90.19178009033203 percent. Nobody measured why ALP loses on such values.

The search also found these crates, and the run did not measure them: `xz2`,
`vortex-alp`, `fastlanes`, `bitpacking`, `tsz-compress`, `gorilla`, `gortsz`,
`rusty-chunkenc`, `zstd-pure-rs`, `zopfli`, `blosc`, `blosc2`, `zfp-sys`,
`zfp_nrp`, `sz3`, `numpress-rs`, `buff-rs`, `shrewd-rs`, `entropack-alp`, `lz4`,
and `compressed_vec`. Each one has one of these faults: it is old, it is
lossy, or it is a part of a codec. Some are a copy of a codec in the table, or
a library of C with a Rust copy in the table. `zopfli` writes
gzip that is a few percent smaller, at a slower encoder. It is a candidate for
the second step, and nobody measured it.

### The limits of the second run

- **One run on one Mac.** Nobody measured Linux in this run. The column "no
  copies" is a model, and it does not replace a run on Linux.
- **The times hold noise.** Other programs ran on the Mac during the
  measurement, and the load average was 11.7 to 13.6 on 10 cores. A second
  run of the same binary gave times within about 10 percent of the first run.
  Read the order of the encoders, and not the last digit.
- **Nobody measured 24 hours.** One column of 24 hours takes about 160 KiB in
  pco, and the window of gzip is 32 KiB. gzip alone therefore cannot find a copy
  of a whole column in such a file. The step "each column once" finds a copy at
  any size.
- **"Each column once" finds an exact copy alone.** Two columns that differ in
  one sample are two columns.

## Designs that the project rejected

The measurements rule out three designs. Each number comes from the first
table above.

- **OpenMetrics text as the file of the store.** One sample takes 50.2 bytes,
  which is 3.1 times the pairs of memory. 24 hours of the machine of ADR 0160
  take 136.49 MiB. gzip makes one sample 3.9 bytes. That is still 5.5 times
  the size of the columns with pco. The encoder then takes 506 nanoseconds for
  one sample, which is 7 times the time of the encoder of pco. The text still suits an export for
  Prometheus, and the next design can add such an export.
- **The pairs of memory.** One sample takes 16.0 bytes, and 24 hours take
  43.56 MiB. The columns hold the same samples in half of that room.
- **The columns with no compression.** One sample takes 8.4 bytes, and 24
  hours take 22.76 MiB. That is half of the pairs. Each of the three
  candidates below takes 8 to 20 percent of that size.

Nobody measured these designs:

- **The block format of Prometheus.** A block holds an index, a file of chunks,
  and a file `meta.json`. Prometheus could then read the file directly. The
  project knows no maintained writer in Rust, so the work writes that format
  itself.
- **A log that grows at its end.** The program adds each sample to the end of
  the log at the moment of the sample. At an interval, it copies the log into
  a file of columns, and it empties the log. A stop of the process then loses
  no sample. Each record of the log needs a checksum, which is a number that
  shows whether a byte of the record changed. The log also needs a rule for a
  record that a stop cut in half.
- **SQLite.** A person could read the file with SQL. The crate that reads SQLite
  brings the library of SQLite, which is written in C.
- **Parquet or Arrow.** Both formats store columns, and both compress them. The
  crates of both formats bring many other crates, and neither format suits a
  file that grows at its end.

## The question that remains

The work saves the store to a file at an interval and at the exit of the
program. At the start, the program reads that file. The work is worth a
history that stays after a restart. ADR 0160 lets that history reach 24 hours.

The work holds these parts:

- a format from the three candidates below;
- a place for the file. On Linux that place is the folder `thunderbox` in
  `$XDG_STATE_HOME`, which is `~/.local/state` by default. On macOS it is the
  folder `thunderbox` in `~/Library/Application Support`;
- a write of the whole file at an interval and at the exit. The program writes
  a temporary file, and it then renames that file over the old file. A stop of
  the process then loses one interval of samples at most;
- a key of the machine, so that a copy of a home folder shows no samples of
  another machine;
- a lock, so that two programs do not write one file;
- an option of the declaration of the data source that turns the file off, for
  a person who wants no measurement on a disk;
- a check that a chart draws a hole for the time while the program did not
  run;
- a new record that supersedes the texts of the context above, and a change to
  each page that states them.

Three formats remain candidates. The table below takes its numbers from the
first table of the measurements. A store of 24 hours of the machine of ADR
0160 holds 2,851,200 samples, which is 33 series of 86,400 samples. The time
for the whole store multiplies the time of one sample by that count.

| candidate | 24 hours on a disk | encode the store of 24 hours | decode the store of 24 hours | crate | licence of the crate | last release of the crate |
|---|---|---|---|---|---|---|
| columns, pco | 1.92 MiB | 0.21 seconds | 0.02 seconds | `pco` 1.1.0 | Apache-2.0 | 2026-11-03 |
| columns, gzip | 2.29 MiB | 0.29 seconds | 0.02 seconds | `flate2` 1.1.11 | MIT or Apache-2.0 | 2026-11-06 |
| Gorilla, tsz | 4.64 MiB | 0.05 seconds | 0.03 seconds | `tsz` 0.1.4 | MIT | 2023-03-04 |

Each crate holds Rust code alone with its default features. Each candidate has
one strength and one cost:

- The columns with pco take the least room. An encode of the whole store each
  minute takes about 0.3 percent of one processor. The crate holds the licence
  Apache-2.0 alone, and this project offers the choice of MIT or Apache-2.0.
- The columns with gzip take 19 percent more room than pco. gzip is a format
  that many other tools read.
- The Gorilla form takes 2.4 times the room of pco, and its encoder runs 4
  times as fast. It writes one sample at a time, so it suits the log of the
  designs above. The crate `tsz` made no release after 2023-03-04.

The second run on macOS adds one variant of the first candidate. The variant
writes every column into one file of pco, writes each column once, and gives
the result to gzip. On that Mac it took 25 percent fewer bytes than pco alone,
and its encoder took 1.3 times the time. It needs no crate apart from `pco`
and `flate2`. Nobody measured the variant on Linux or over 24 hours.

The next design answers two questions. Does the program save the store, or
does a person who needs a past run Prometheus? When the program saves the
store, which of the three candidates does the file take?
