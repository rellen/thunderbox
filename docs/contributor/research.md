# Libraries that this project examined

This document records the evidence for the choices of [the
architecture](architecture.md) and of [the decision records](adr/README.md).
Each download count is the count for 90 days, from crates.io, on 26 August
2026. The section of the time zone library and the section of the width of a
text state their own dates.

---

## Terminal user interface library: ratatui

| crate | latest version | release date | downloads in 90 days |
|---|---|---|---|
| **ratatui** | 0.30.2 | 2026-06-19 | 16,749,238 |
| cursive | 0.21.1 | 2024-08-03 | 433,409 |
| iocraft | 0.8.5 | 2026-08-20 | 51,728 |
| tuie | 0.2.4 | 2026-06-25 | 444 |

The choice is clear, and the reason belongs to this project. ratatui is the only
Rust library of this type that supplies charts. It has a `Chart` type, a
`Dataset` type, an `Axis` type, a `Sparkline`, a `BarChart`, and a `Canvas` that
can draw inside one terminal cell. Every other library supplies boxes and text,
and a project must then write its own charts.

- **cursive** supplies no chart, and it made no release in two years.
- **iocraft** has a pleasant design, but it writes text to a command line. It
  supplies no chart, and it cannot draw inside one terminal cell.
- **tuie** appears in several lists of good libraries for 2026, and it offers a
  flexible layout, pictures, and a window outside the terminal. At 444 downloads
  in 90 days it is the work of one person. It is not a base for a project.

### What version 0.30 added for this project

Version 0.30.0 arrived on 26 December 2025. It is the largest release in the
history of the project, and it added the parts that this project needs.

- `GraphType::Area` and `Dataset::fill_to_y(f64)` fill the area below a line.
- The markers `Octant`, `Sextant`, `Quadrant`, and `Custom(char)` join
  `Braille`. An octant character divides a cell in the same way as a braille
  character, but no space separates one cell from the next. That space makes a
  chart of braille characters look rougher.
- A braille character now draws above a block character. A chart can therefore
  put one series above another, and it can put text above a chart.
- The project divided itself into `ratatui-core`, `ratatui-widgets`, and
  `ratatui-macros`, and it moved each terminal backend into its own crate.
  **This change is the reason why a program can hold a thunderbox panel.**
- The `Canvas` type now rounds a position correctly. It also cuts a line that
  starts outside the visible area, and it accepts a grid that is larger than
  `u16::MAX`.

### Which part of ratatui each panel uses

The project built the five panels of version 1 against ratatui alone. No panel
needed another library, and no panel needed a copy of a ratatui file.

| panel | the part that it uses | the part that it draws itself |
|---|---|---|
| TimeSeries | `Chart`, with `GraphType::Area` and `Dataset::fill_to_y` | nothing |
| Stat | `Sparkline`, for the small chart under the number | the large digits, as a table of block characters |
| Gauge | `Gauge`, for the bar and its label | the shade that marks the whole range |
| BarGauge | nothing | the bar, from the characters that divide a cell into eighths |
| Table | `Table`, with `Row` and `Cell` | nothing |

Two notes come from that work.

**`Gauge::ratio` stops the program for an argument outside 0.0 to 1.0.** A
value that a data source returns can sit outside the range of a meter. A data
source can also return a value that is not a number. The gauge panel therefore
computes the ratio itself and clamps it. Read `ratio_of` in
`thunderbox-widgets/src/gauge.rs`.

**A `BarChart` does not fit a bar gauge.** `BarChart` draws a bar for each
column of a group, and it scales every bar against the largest value. A bar
gauge scales each bar against a range that a person states, and it draws one
horizontal bar for each series. The panel therefore draws its own bars, and it
uses a part of a cell to separate two values that lie close together.

### What ratatui cannot do

- A `Dataset` holds one `Style` for a whole series. A point therefore cannot
  have its own colour, and a gradient needs a `Canvas` or a second pass over the
  `Buffer`.
- Unicode added the octant and sextant characters recently, and the ratatui
  documentation warns that a terminal may show a replacement character in their
  place. Braille stays the default value.
- A chart can need four parts that `Chart` does not hold:
  - a time axis that ends at the right;
  - a type for the bound of an axis;
  - a legend in a chosen place;
  - a logarithmic axis.

  A program that needs them writes its own chart.
- The features `unstable-rendered-line-info` and `layout-cache` reach past the
  stable interface, and serious work on a chart can need them.

### Chart crates that this project rejected

| crate | latest version | downloads in 90 days |
|---|---|---|
| tui-piechart | 1.0.2 | 4,439 |
| chandelier (charts for money) | 0.4.0 | 210 |
| ratatui-plt | 0.0.2 | 179 |
| malevich | 1.17.0 | 596 in total. Its first release was in August 2026. |
| ratatui-stacked-bar, waveformchart, trazo, tuika-charts | — | 20 to 110 |

None of these is worth a dependency here. `malevich` deserves attention later.
It draws a box plot, a violin plot, a density, and a two-dimensional histogram.
It holds real statistics code, it works with `ratatui-core`, and the
awesome-ratatui list already holds it. It is also a few weeks old.

Note that `ratatui-chart`, `ratatui-barchart`, `ratatui-sparkline`, and
`ratatui-treemap` all sit at version `0.0.0`. A person reserved each name. None
of them holds any code.

### How to draw a chart in true pixels

`ratatui-image` 11.0.6 arrived on 25 June 2026 and has 318,349 downloads in 90
days. It draws a picture with the sixel format, the Kitty format, or the iTerm2
format. It asks the terminal which format it supports, and it falls back to half
block characters. Together with `plotters` it draws a chart in true pixels on
Kitty, WezTerm, and Ghostty. That is the only way past the limit of 8 sub-cells
in one terminal cell. It is also a second path through the code that draws, so this
work comes later.

---

## SSH server: russh

| crate | latest version | release date | downloads in 90 days |
|---|---|---|---|
| **russh** | 0.63.1 | 2026-08-23 | 2,480,749 |
| thrussh (the crate that came before) | 0.48.0 | 2026-08-21 | 6,563 |

`russh` is an SSH client and an SSH server, it is written in Rust alone, and it
runs on tokio. The `russh-keys` crate joined `russh` as `russh::keys` at version
0.50. The repository holds two examples that draw with ratatui:
`russh/examples/ratatui_app.rs` gives one dashboard to each person, and
`ratatui_shared_app.rs` gives one dashboard to everybody.

The method is simple. A ratatui backend writes to any object that implements
`io::Write`. The program supplies an object that collects the bytes and sends
them into the SSH channel. It sends one message for each picture, and not one
message for each control sequence. The size arrives in `pty_request` and in
`window_change_request`, and the program calls `terminal.resize()`. The viewport
is `Viewport::Fixed`, because no real terminal exists to ask.

**The parts that need care:**

- `crossterm::event::read()` reads standard input, and it is of no use here. The
  `data()` method delivers raw bytes. Read them with
  `termwiz::input::InputParser`. The example matches whole bytes, as in
  `match data { b"q" => ... }`, and that method fails at the first arrow key.
- The terminal of the person who connects holds the terminal mode. The program
  writes the control sequences for the second screen, for the cursor, and for
  the mouse into the channel itself.
- Turn on `unstable-backend-writer` in ratatui.
- Answer `shell_request`. The example does not, and a strict client waits for
  that answer.
- Keep one host key in a file. `PrivateKey::random()` makes a new key at each
  start, and every client then reports that the host key changed.

**A program that people use today:** `rebels-in-the-sky` sets
`ratatui = "=0.30.2"` with `unstable-backend-writer`, and it puts its SSH code
in `frittura-ssh-core`, which uses russh, crossterm, and tokio. The same person
wrote the ratatui examples in the russh repository, so the example is the method
that the program uses.

**The wrapper crates that this project rejected.** Each is the work of one
person, and few people use any of them: frittura-ssh-core 326, chai-framework
212, charmed-wish 79, sshui 74, sshdance 19, tuihost 14. The russh example is
about 270 lines, and that number includes its demonstration program. Copy it.

**The other method:** OpenSSH with `ForceCommand` supplies these parts:

- the key management;
- the password check;
- the record of each login;
- the limit on how often a person can try a password;
- PAM, which is the system that Linux uses to check a password.

The program then stays an ordinary terminal program. Choose russh in one of
these conditions:

- one process must serve many people from shared state;
- thunderbox must check the password itself;
- the project must ship one file.

A dashboard meets those conditions.

---

## Data sources

| crate | latest version | release date | downloads in 90 days |
|---|---|---|---|
| prometheus-http-query | 0.9.0 | 2026-05-09 | 751,285 |
| promql-parser | 0.10.0 | 2026-06-08 | 223,363 |
| influx_db_client | 0.7.0 | 2026-06-08 | 44,431 |
| influxdb3-client | 0.2.0 | 2026-06-16 | 1,111 |

### The memory statistics of macOS

An agent examined the ways to read the counts of `host_statistics64` on
2026-12-03. The owner chose a direct call in one module with `unsafe` code.
[ADR 0148](adr/0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
records the decision.

| way | evidence |
|---|---|
| `system-memory` 0.2.1 | One author. 44,397 downloads in 90 days for the crate, and 166 for release 0.2.1. A wrapper of 113 lines. It adds `system-memory` and `mach2` 0.6.0 to `Cargo.lock`. |
| `systemstat` 0.2.8 | 1,279,114 downloads in 90 days. It gives no swap counter, it adds 9 entries to `Cargo.lock`, and it does not release the port of `mach_host_self`. |
| `vm_stat` each 5 seconds | No new entry. It starts a program, and it parses text. The chart moves in steps of 5 seconds. |
| `libc` 0.2.189 | Already in `Cargo.lock`. It declares `host_statistics64`, `vm_statistics64`, and `HOST_VM_INFO64`. It marks `mach_host_self` as deprecated, and it declares no `mach_port_deallocate`. |

One call took 965 ns on one Mac, and the counts matched `vm_stat`.

---

## Time zone library: tz-rs

A dashboard that states `clock = "local"` shows each time of day in the local
time of the machine.
[ADR 0137](adr/0137-a-dashboard-can-show-its-clock-times-in-local-time.md)
records that decision. A time zone is the set of rules that gives a place its
local time. The offset of a local time is its difference from Coordinated
Universal Time (UTC), and it belongs to each moment. The program therefore
needs the rules of the zone, and not one number. Each number of this section
comes from crates.io, from `Cargo.lock`, or from the source of the crate, on 3
December 2026.

| crate | latest version | release date | downloads in 90 days | oldest release of Rust |
|---|---|---|---|---|
| **tz-rs** | 0.7.3 | 2026-01-29 | 10,119,587 | 1.85 |
| jiff | 1.1.0 | 2026-12-02 | 144,927,568 | 1.85 |
| chrono | 0.4.45 | 2026-06-04 | 266,675,910 | 1.62 |
| time | 0.3.55 | 2026-08-01 | 273,588,780 | 1.88 |

The workspace compiles with release 1.88 of Rust and with each later release,
so each crate of the table passes that rule.

This table holds what each choice adds to the program. The command
`cargo add -p thunderbox-dashboard` added each crate in turn, and a comparison
of `Cargo.lock` gave the packages. The count of lines is the count of the files
under `src` of the crate. The last column is the count of those lines that hold
the word `unsafe`, outside a comment line.

| choice | new packages in `Cargo.lock` | lines of Rust | lines with `unsafe` |
|---|---|---|---|
| **tz-rs** | 1: `tz-rs` | 5,566 | 0. The crate states `#![forbid(unsafe_code)]`. |
| jiff, with its default features | 6: `jiff`, `jiff-core`, `jiff-static`, `jiff-tzdb`, `jiff-tzdb-platform`, `portable-atomic-util` | 97,097 in `jiff`, and 15,422 in `jiff-core` | 79 in `jiff`, and 2 in `jiff-core` |
| jiff, with the features `std`, `tz-system`, and `tzdb-zoneinfo` alone | 4: `jiff`, `jiff-core`, `jiff-static`, `portable-atomic-util` | the same | the same |
| chrono, with the feature `clock` alone | 4: `chrono`, `iana-time-zone`, `iana-time-zone-haiku`, `android_system_properties` | 33,951 in `chrono`, and 3,055 in `iana-time-zone` | 11 in `chrono`, and 212 in `iana-time-zone` |
| time, with the feature `local-offset` | 0. `ratatui-widgets` and `prometheus-http-query` already bring the crate, and `ratatui-widgets` already turns the feature on. | 33,184 | 272 |
| a call of the function `localtime_r` of the C library, through the crate `libc` | 0. `Cargo.lock` already holds `libc`. | none | The call itself is `unsafe` code of this project. |

**tz-rs is the smallest choice that is sound under every condition.** It holds
no dependency and no `unsafe` code. It reads a zone file, which is a file in
the format of the files under `/usr/share/zoneinfo` and of `/etc/localtime`. It
also reads the rules that the environment variable `TZ` can hold, as in
`AAA-10BBB,M10.1.0,M4.1.0/3`. The function
`TimeZone::find_local_time_type` returns the offset of one moment. Linux and
macOS both hold `/etc/localtime`, so one path serves both. The documentation of
chrono states that chrono copied its reader of zone files from tz-rs.

The measurement: a program of ten lines read these texts with
`TimeZone::from_posix_tz`. No text needs a file of the machine.

| text | offset on 2026-01-15 | offset on 2026-07-15 |
|---|---|---|
| `XXX-11` | 39,600 seconds | 39,600 seconds |
| `XXX3:30` | -12,600 seconds | -12,600 seconds |
| `AAA-10BBB,M10.1.0,M4.1.0/3` | 39,600 seconds | 36,000 seconds |
| `No/Such_Zone` | an error | an error |

**The parts of tz-rs that need care:**

- `TimeZone::local` reads `/etc/localtime` alone. It does not read the variable
  `TZ`. `thunderbox-dashboard` reads that variable with `std::env::var_os`, and
  it gives the text to `TimeZone::from_posix_tz`.
- `TimeZone::local` parses the file on each call, and it keeps nothing.
  `LocalZone` keeps the rules, so the program reads the file one time.
- `find_local_time_type` counts in seconds, and it returns an error for a
  moment that its arithmetic cannot hold. The moments `i64::MIN` and `i64::MAX`
  are examples. A timestamp of thunderbox counts in milliseconds, so such a
  moment lies past the largest timestamp. The measurement: the rules
  `AAA-10BBB,M10.1.0,M4.1.0/3` gave the offset 36,000 seconds for the first
  and for the last timestamp, after the division by 1000. `LocalZone` still
  takes the offset 0 for an error.
- On a system that is not Unix, `TimeZone::local` returns the clock of UTC. The
  workflow builds for Linux and for macOS alone.
- One person maintains the crate. The download count and the copy in chrono
  are the evidence that other projects depend on it.

**The crates that this project rejected:**

- **time, with the feature `local-offset`.** This choice adds no package, and
  that fact makes it the smallest. The function `UtcOffset::local_offset_at`
  calls `localtime_r` of the C library, in `src/sys/local_offset_at/unix.rs`.
  The security advisory RUSTSEC-2020-0071 records the fault of that call. The C
  function reads the variable `TZ`, and a thread that writes the environment at
  the same moment causes undefined behaviour. Before release 0.3.37, the crate
  returned an error in a process of more than one thread. The change log of
  release 0.3.37 states that the call now succeeds in such a process. The
  measurement: a program that started a second thread got an offset from
  `local_offset_at` on macOS, with no error. The documentation of
  `time::util::refresh_tz_unchecked` still states the condition. No other
  thread must change the environment while a call reads the local offset. That
  documentation also states that a library cannot check the condition, because
  it binds every crate of the program. `thunderbox-dashboard` is a library that
  another program embeds. Edition 2024 of Rust makes `std::env::set_var` an
  `unsafe` function for this reason, but a crate of an earlier edition calls it
  as a safe function.
- **A call of `localtime_r` through `libc`.** It holds the same fault, and it
  puts `unsafe` code into `thunderbox-dashboard`, which forbids such code. Outside
  the tests, only modules of the data source `sysinfo` hold `unsafe` code.
- **jiff.** It is sound, and it reads no C function for the zone. It reads the
  zone of the machine again after 5 minutes, so it follows a person who gives
  the machine another zone. It adds four packages or more to `Cargo.lock`, and
  about 112,000 lines of Rust to the build of each program that embeds a
  dashboard. A date library of that size is more than one offset needs.
- **chrono.** It is sound since release 0.4.20, which took its reader of zone
  files from tz-rs. It adds four packages to `Cargo.lock`. Its crate
  `iana-time-zone` finds the name of the zone, and this project needs no name.
- **A reader of zone files inside this project.** The format of a zone file
  holds more than one version, and the rules of the variable `TZ` hold their
  own grammar. tz-rs
  holds 5,566 lines for that work. A copy of a part of it would be code that
  this project must then maintain.
- **The program `date`.** A program that starts another program for each
  moment is slow, and the project decided against that design on 2026-12-03.

---

## Width of a text: unicode-width

A target can state shorter forms of its legend name, and each form must take
fewer cells of the terminal than the form before it.
[ADR 0165](adr/0165-a-series-can-state-shorter-forms-of-its-legend-name.md)
records that decision. `Dashboard::validate` in `thunderbox-core` checks the
rule when the file loads, so `thunderbox-core` needs the count of cells of a
text. One character of a Chinese script or a Japanese script takes two cells,
so a count of the characters is not that count. Each fact of this section comes
from `Cargo.lock` and from the source of the crate in the registry of Cargo,
on 8 December 2026.

- **The crate.** `unicode-width` 0.2.2 of the project `unicode-rs` holds the
  tables of the Unicode standard for the width of each character. Its licence
  is MIT or Apache 2.0, as the licence of this project is. Its field
  `rust-version` names release 1.66.
- **The same rule as the panels.** `ratatui-core` 0.1.2 measures each span with
  `UnicodeWidthStr::width` of this crate. `cells_of` of `panel.rs` and
  `display_width` of `table.rs` call `Span::width`, so the check of the file
  and the legend on the screen count with one rule.
- **No new package.** `ratatui-core` already depends on the crate, so
  `Cargo.lock` held version 0.2.2 before this change. The change adds one line
  to the entry of `thunderbox-core` in `Cargo.lock`, and no package.
- **No `unsafe` code.** The file `src/lib.rs` of the crate states
  `#![forbid(unsafe_code)]` and `#![no_std]`. The crate holds no required
  dependency.

The project examined a count of the characters, which needs no library. That
count rejects `["メモリ", "mem"]`, because both names hold 3 characters, and the
first name takes 6 cells.

---

## Storage: examined, then dropped

This project examined these crates while its aim was still a store for
measurements. This section records the result, so that nobody repeats the work.

`redb` 4.2.0 has 4,307,664 downloads in 90 days and is written in Rust alone.
That last point matters for a program that holds a thunderbox panel. Both
`rusqlite` with its bundled option and `duckdb` add a C compiler or a C++
compiler to the build of every program below them. `fjall` 3.1.9 has 437,264
downloads, and it suits a load of many writes. `pco` 1.0.3 has 714,194 downloads and makes a
column of numbers smaller. `sled` made its last release in 2024, so avoid it.

A dashboard platform stores no measurement. What remains is a cache of limited
size in memory, and the dashboard documents on disk. The data source sysinfo
is the one exception. Its store file holds the samples of one machine, and the
next section records its library.

### The store file of sysinfo: flate2

The data source sysinfo saves its store to a file of columns inside a gzip
stream. gzip is a common format of compression, and many tools read it.
[ADR 0182](adr/0182-the-store-of-sysinfo-keeps-its-samples-in-memory-alone.md)
measured the candidates, and the owner chose gzip and no `pco` on 2026-12-16.
[ADR 0185](adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
records the decision.

| crate | version in `Cargo.lock` | release date | licence | what it adds to `Cargo.lock` |
|---|---|---|---|---|
| `flate2` | 1.1.11 | 2026-11-06 | MIT or Apache-2.0 | `flate2`, `miniz_oxide` 0.9.1, `crc32fast` 1.5.6, `adler2` 2.0.1, `simd-adler32` 0.3.10, and `zlib-rs` 0.6.10 |

- The default features of `flate2` take the backend `miniz_oxide`, which holds
  Rust code alone. The build therefore needs no C compiler.
- `zlib-rs` stands in `Cargo.lock`, and no build of this project compiles it.
  The command `cargo tree -e normal -i zlib-rs` prints nothing for the crate
  `thunderbox-source-sysinfo`.
- On Linux, ADR 0182 measured 16 percent fewer bytes for the columns with
  `pco` than for the columns with gzip. `pco` holds the licence Apache-2.0
  alone. ADR 0185 states why the project did not take it.

---

## Inputs of the property tests: proptest

A property test makes many inputs and checks one rule for each of them.
[ADR 0230](adr/0230-the-property-tests-of-the-store-file-and-of-the-layout-use-proptest-with-a-fixed-seed.md)
records the decision and the measurements. Each fact of this section comes from
the index of crates.io and from the source of each crate, on 31 December 2026.

| crate | version | release date | licence | oldest release of Rust | what it adds to `Cargo.lock` |
|---|---|---|---|---|---|
| `proptest` | 1.12.0 | 2026-10-10 | MIT or Apache-2.0 | 1.88 | `proptest`, `core_detect` 1.0.0, `rand_xorshift` 0.5.0, `regex-syntax` 0.8.12, and `unarray` 0.1.4 |
| `quickcheck` | 1.1.0 | 2026-02-10 | Unlicense or MIT | 1.85 | `quickcheck` |

- Each package that `proptest` adds holds the licence MIT or Apache-2.0.
- The project takes the feature `std` alone. The function that reads the
  variables of the seed and of the count needs that feature.
- `proptest` makes a failed input smaller through the functions that built it.
  `quickcheck` asks the writer of the test for that code.

---

## How to reduce the number of points

`minmaxlttb` 0.1.4 has 1,471 downloads in 90 days. It first selects the smallest
and the largest value in each group, and it then runs the LTTB algorithm. It is
much faster than `lttb` 0.2.0 at the sizes that matter here. That older crate
made its last release in 2020, and it has 10,595 downloads in 90 days. It is
small enough to copy.

No code of thunderbox reduces the number of points that a data source returns, and
`Cargo.lock` holds no crate that reduces a series. Every read of the field
`SourceDescriptor::downsamples` sits inside a test module.
[ADR 0062](adr/0062-downsamples-promises-a-step-that-no-code-takes.md) records
that absence. The design that takes the
reduction uses this code only when a data source cannot reduce the points
itself. The data source does that work first.
