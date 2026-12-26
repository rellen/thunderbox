# ADR 0207: On macOS the data source sysinfo reads the network with its own code

| field | value |
|---|---|
| Status | Accepted. [ADR 0213](0213-the-data-source-sysinfo-gives-each-core-the-letter-of-its-type-and-floc-shows-it.md) replaces the list of the modules that hold `unsafe` code. [ADR 0224](0224-the-sum-of-the-network-adds-the-rate-of-each-interface-that-two-reads-hold.md) replaces the rule for the sum of the interfaces. |
| Recorded | 2026-12-21 |
| Source | A request of the owner of the project, on 2026-12-21. The owner asked for a probe first, and for own code only if the probe showed a clear gain: at most half of the processor time of the crate `sysinfo`, with ranges that do not overlap. |
| Code | `crates/thunderbox-source-sysinfo/src/macos_net.rs`, `crates/thunderbox-source-sysinfo/src/network_table.rs`, `refresh_networks`, `read_networks`, and `machine_networks` of `Sampler` in `crates/thunderbox-source-sysinfo/src/sample.rs`, and the comment of `#![deny(clippy::undocumented_unsafe_blocks)]` in `crates/thunderbox-source-sysinfo/src/lib.rs` |
| Tests | Each test of `crates/thunderbox-source-sysinfo/src/network_table.rs` and of `crates/thunderbox-source-sysinfo/src/macos_net.rs`; `on_macos_the_sampler_reads_the_interfaces_and_the_totals_that_the_crate_sysinfo_reads` in `crates/thunderbox-source-sysinfo/src/sample.rs`; the 17 mutants of `docs/contributor/mutants/0207-the-reader-of-the-network-of-macos.toml` |
| Related | [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md), [ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md) |

## Context

A profile of floc with the tool of
[ADR 0193](0193-one-script-of-the-project-tells-where-the-program-spends-its-processor-time.md)
found the second largest part of its processor time in the network. That part
was 15 to 18 percent of the program, after the change of
[ADR 0197](0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md).
Most of it was in the system call `__sysctl`, under the function
`NetworksInner::refresh` of the crate `sysinfo` 0.38.4. The `Sampler` calls
`Networks::refresh(true)` once for each sample, and floc samples each second.

The cause is in the file `src/unix/apple/network.rs` of the crate. One refresh
makes these calls:

1. two calls `sysctl` with `NET_RT_IFLIST2`, the size and then the list of the
   interfaces. The crate reserves a new buffer for the list at each refresh;
2. for each interface of the list, one call `if_indextoname`, for the name;
3. for each interface of the list, one call `sysctl` with `IFMIB_IFDATA`, for
   the totals in 64 bits;
4. two calls `getifaddrs`, for the addresses and for the hardware address of
   each interface. The data source shows neither address.

A probe timed one call `if_indextoname` against one call `getifaddrs`. The two
calls took nearly the same processor time. Each call `getifaddrs` reads the
whole list of the kernel. The source code of `if_indextoname` was not read, so
the cause of its cost is not confirmed. The calls of step 2 held about four
fifths of the time of one refresh.

The data source reads three values of each interface: the name, the bytes
received, and the bytes sent. The kernel gives them in three ways:

- The list of `NET_RT_IFLIST2` holds the totals of each interface. The probe
  found each total of the list cut to 32 bits and rounded down to a multiple
  of 1024. A total of more than 4 GiB then goes back to a small number. The
  cause of the cut is not confirmed.
- `getifaddrs` gives the same cut totals.
- The call `sysctl` with `IFMIB_IFDATA` gives the name and the exact totals of
  one interface in 64 bits. The crate `sysinfo` takes its totals from this
  call.

The call `sysctl` with `IFMIB_IFCOUNT` gives the largest number that the
kernel gave to an interface. An interface that left the machine keeps its
number, and the call `IFMIB_IFDATA` then returns an error for that number.

## Decision

The project makes these rules:

1. On macOS the `Sampler` reads the network through the function
   `read_interfaces` of the module `network_table` and the calls of the module
   `macos_net`. Every other system keeps the crate `sysinfo`, as before. The
   compiler makes the choice with `#[cfg(target_os = "macos")]`. No option and
   no test at run time selects the reader.
2. Each sample makes one call `sysctl` with `IFMIB_IFCOUNT`, for the largest
   number of an interface. It then makes one call `sysctl` with `IFMIB_IFDATA`
   for each number from 1 to that number.
3. The reader skips a number for which the call returns an error. It also skips
   an entry with an empty name. An interface that left the machine therefore
   leaves the list, as it did with the crate `sysinfo`.
4. The reader asks for no number above 65,535. The kernel keeps the number of
   an interface in 16 bits.
5. The list holds each name one time, in the order of the names. When two
   entries hold one name, the entry with the larger number stays.
6. A failure of the call `IFMIB_IFCOUNT` gives an empty list. A failure of the
   crate `sysinfo` also gave an empty list.
7. The module `network_table` reads an entry as bytes, at fixed places: the
   name in the first 16 bytes, the bytes received at byte 116, and the bytes
   sent at byte 124. Each total is a number of 8 bytes in the byte order of
   the machine. Checks at compile time in the module `macos_net` hold those
   places against the structure `ifmibdata` of the crate `libc` 0.2.189.
8. The module `macos_net` holds `unsafe` code. The rules of
   [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
   apply to it, as they apply to the module `macos_procs`:
   - each `unsafe` block holds one call, and a `// SAFETY:` comment before it
     states why the call is sound;
   - the lint `clippy::undocumented_unsafe_blocks` stops a block with no
     comment;
   - no type of `libc` leaves the module. The module returns plain values, and
     the module `network_table` holds every rule;
   - the module compiles on macOS alone.

   The modules `macos_vm`, `macos_procs`, and `macos_net` are now the only
   modules of the product code that hold `unsafe` code.
9. The rules of the series stay as they were. The `Sampler` adds the totals of
   each interface for `network.rx` and `network.tx`. It records each interface
   that has carried a byte, and it forgets the last totals of an interface that
   leaves the list. A total that falls gives a rate of 0.
   [ADR 0169](0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
   holds those rules.

## Consequences

- A sample of the network on macOS makes one call for the largest number and
  one call for each number. The crate `sysinfo` made two calls for the list,
  one call `if_indextoname` and one call `sysctl` for each interface, and two
  calls `getifaddrs`.
- Each series and each value stays as it was. The reader takes the same names
  and the same totals from the same call of the kernel. The test
  `on_macos_the_sampler_reads_the_interfaces_and_the_totals_that_the_crate_sysinfo_reads`
  reads the crate before and after the own read. Each total of the own read
  must lie between the two totals of the crate.
- The reader asks for each number up to the largest, also for each gap. A call
  for a gap returns an error at once.
- The kernel can change the structure `ifmibdata` in a later release of macOS.
  The checks at compile time hold only the Rust side. The test against the
  crate `sysinfo` reads the real kernel.
- A later release of macOS can change the number that `IFMIB_IFCOUNT` gives.
  The test
  `the_largest_number_covers_each_interface_that_the_crate_sysinfo_names` then
  fails.
- The module compiles on macOS alone, so the Linux job of the workflow cannot
  check it. The macOS jobs of the matrix check it. The rules of the module
  `network_table` compile on every system, and their tests run on every system.
- On Linux the crate `sysinfo` still reads the network.
- The screen does not change, so this record needs no picture.

## Measurements

These measurements give relative values alone. The report of the work holds
the values of the machine.

- The method of the probe: a release program outside the repository, on one
  Mac with Apple Silicon. Each candidate ran 1,000 calls in each of 15 rounds,
  and the candidates took turns in each round. The probe measured the
  processor time of its thread with `CLOCK_THREAD_CPUTIME_ID`. The value of a
  round is the mean of its 1,000 calls. The median and the range below are of
  the 15 rounds. The owner ran floc on the same machine at the same time.
- One `Networks::refresh(true)` of the crate took about thirty times the
  processor time of the own read of rule 2. The slowest round of the own read
  took less than a twentieth of the fastest round of the crate.
- The two calls of `NET_RT_IFLIST2` alone took about a sixteenth of the time
  of the crate. With one call into a buffer that the program keeps, they took
  about a thirty second part.
- One call `if_indextoname` took about a thirty fourth part of the time of
  the crate. The crate makes one such call for each interface.
- The method of the profile: a release build of floc with the tables of the
  source lines, before and after the change. One run of
  `python3 scripts/profile.py --backend xctrace --seconds 60` for each build,
  with `--no-store`. Before the change, the stacks under
  `NetworksInner::refresh` held about 18 percent of the processor time in the
  samples. After the change, the stacks under `read_interfaces` held about 1.5
  percent. The time of the network fell to less than a tenth. The thread
  `thunderbox-sysinfo` spent more than half of its time in the network before.
- The method of the share: four runs of 60 seconds of each build with
  `python3 scripts/measure.py --runs 1 --seconds 60`, on a pseudo-terminal of
  110 by 32 cells, with `--no-store`. The runs of the two builds took turns.
  The median share of the processor fell by about 3 percent of its value. The
  runs of each build spread over more than 15 percent, so this measurement
  shows no clear change. The profile above gives the part of the network
  alone.
- The test
  `a_read_of_the_interfaces_takes_less_than_half_the_time_of_a_refresh_of_the_crate_sysinfo`
  takes the median of 21 reads of each reader. It fails when the own read takes
  half the time of the crate or more.

## Designs that the project rejected

- **The totals of `NET_RT_IFLIST2`.** One call gives every name and every
  total. The kernel cuts each total to 32 bits, and it rounds it down to a
  multiple of 1024. The probe read each total of more than 4 GiB as a total of
  less than 4 GiB.
- **`getifaddrs` with the field `ifa_data`.** It took about the time of the
  own read, and it gives the same cut totals.
- **The list of `NET_RT_IFLIST2`, and then one call `IFMIB_IFDATA` for each
  interface of the list.** It gives the same values as rule 2. It took about
  two times the processor time of rule 2. The call for the list alone took
  about the time of the whole read of rule 2.
- **A read of the network less often.** The owner did not choose it, because
  it changes what a person sees.
- **A patch for the crate `sysinfo`.** The project does not post a patch to
  another repository. ADR 0197 holds the same choice.
