# ADR 0213: The data source sysinfo gives each core the letter of its type, and floc shows it

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-23 |
| Source | A request of the owner of the project, on 2026-12-23. The owner asked for a probe first, and then for the types of the cores in the panel `core charts` of floc. |
| Code | `crates/thunderbox-source-sysinfo/src/core_types.rs`, `crates/thunderbox-source-sysinfo/src/macos_cores.rs`, `CORE_TYPE_LABEL`, `Signal::series_labels`, and `Sampler::core_numbers` in `crates/thunderbox-source-sysinfo/src/sample.rs`, the field `core_types` of `SysinfoSource` in `crates/thunderbox-source-sysinfo/src/lib.rs`, `TestData::with_efficiency_cores` in `crates/thunderbox-source-testdata/src/lib.rs`, and the panel `core charts` of `crates/thunderbox/src/floc.toml` |
| Tests | Each test of `core_types.rs` and of `macos_cores.rs`; `each_core_carries_the_letter_of_its_own_type` and `the_sampler_gives_one_number_for_each_core` in `sample.rs`; `each_column_of_a_core_carries_the_letter_of_its_type` and `a_new_data_source_holds_one_type_for_each_core` in `lib.rs`; `a_core_has_no_known_type_when_the_declaration_states_none`, `the_first_cores_are_the_efficiency_cores_of_the_option`, `the_type_of_a_core_changes_no_name_of_a_series`, and `a_series_that_is_no_core_has_no_type` in `crates/thunderbox-source-testdata/src/lib.rs`; `the_grid_of_the_cores_names_each_core_by_its_type_and_its_number` in `crates/thunderbox/tests/default_dashboard.rs`; the mutants of `docs/contributor/mutants/0213-core-types.toml` |
| Related | [ADR 0104](0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0207](0207-on-macos-the-data-source-sysinfo-reads-the-network-with-its-own-code.md) |

## Context

Some processors hold two types of cores. A performance core is fast, and an
efficiency core uses little power. The panel `core charts` of floc named the
cores `C0`, `C1`, and so on. A reader could not tell a busy efficiency core from
a busy performance core. The two mean different things: macOS keeps background
work on the efficiency cores.

The crate `sysinfo` 0.38.4 gives no type of a core. Each system gives the type
in its own way, and some systems give none:

- On macOS with Apple Silicon, the device tree holds one entry for each core.
  The entry holds the property `logical-cpu-id`, which is the number of the core,
  and the property `cluster-type`, which is the letter `E` or `P`.
- On Linux, a hybrid processor of Intel has one unit that counts events for each
  type of its cores. The document `tools/perf/Documentation/intel-hybrid.txt` of
  the kernel states the files `cpu_core/cpus` and `cpu_atom/cpus` in the folder
  `/sys/bus/event_source/devices`. Each file lists the numbers of the cores of
  one type, as in `0-15`. The source file `arch/x86/events/intel/core.c` of the
  kernel names a third unit, `cpu_lowpower`, for the low-power cores of some
  processors. Each list holds the cores that are on.
- On Linux with an ARM processor, the file `cpu_capacity` of a core gives its
  strength as a number. The kernel gives no name of a type.

A wrong type is worse than no type, because a reader cannot see the fault.

## Decision

The project makes these rules:

1. The data source sysinfo reads the type of each core one time, in its
   constructor. The type is not a sample. The store and the store file do not
   hold it, and the format of the store file does not change.
2. Each series of `cpu.cores` and of `temperature.cores` carries the label
   `core_type` beside the label `core`. The value is one letter:

   | letter | the type of the core |
   |---|---|
   | `P` | a performance core |
   | `E` | an efficiency core, also a low-power one |
   | `C` | no known type |

3. The label `core` keeps its value. The name of each series stays as it was, and
   so does the order of the series.
4. The panel `core charts` of floc writes `{{core_type}}{{core}}`, as in `P0` and
   `E1`. A core with no known type reads `C0`, as before. The letter takes one
   cell always, so the width of the name does not change.
5. The data source never guesses. On macOS, the entries of the device tree must
   hold each number from 0 to the count of the cores one time. Otherwise no core
   has a type. A letter other than `P` and `E` gives that core no type.
6. On Linux, the data source reads the lists of `cpu_core`, `cpu_atom`, and
   `cpu_lowpower`. The cores of the last two are efficiency cores. The lists
   must name exactly the cores that the machine reports, and no core can stand
   in the lists of both types. Otherwise no core has a type. A core takes the
   type of its number, and not of its position.
7. A read that fails gives cores with no type. It gives no error, and it does
   not stop the program.
8. Each other processor gives no type: an Intel Mac, an ARM processor on Linux,
   and an AMD processor.
9. The module `macos_cores` holds `unsafe` code. It calls five functions of
   IOKit, which is the library of macOS that gives the tree of the devices. The
   rules of
   [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
   apply to it. The modules `macos_vm`, `macos_procs`, `macos_net`, and
   `macos_cores` are now the only modules of the product code that hold `unsafe`
   code. That sentence replaces the list of the modules in rule 8 of
   [ADR 0207](0207-on-macos-the-data-source-sysinfo-reads-the-network-with-its-own-code.md).
   Each other rule of the two records holds.
10. The data source testdata takes the option `efficiency_cores`. The first cores
    up to that count have the letter `E`, and each other core has the letter `P`.
    With no option, each core has the letter `C`.

## Consequences

- A pattern can write the letter in any panel. A dashboard file that writes
  `C{{core}}` keeps its text.
- A dashboard file can state `by = "core_type"` or `group_by = "core_type"`. A
  grid with `by = "core_type"` shows only the first core of each letter.
- `Cargo.lock` gains no package. The crate `sysinfo` already links IOKit.
- A core that starts or stops while the program runs keeps the types of the
  start. The crate `sysinfo` also keeps its list of the cores.
- A container can give the cores new numbers. The lists then name other cores,
  so rule 6 gives no type. A container that shows the same numbers for other
  cores would give a wrong type. Nobody saw such a container.
- A later Mac can use another letter. Its cores of that letter read `C` until a
  record adds the letter.
- The module `macos_cores` compiles on macOS alone, so only the macOS jobs of the
  workflow check it. The rules of `core_types` compile on every system, and
  their tests run on every system.

## Measurements

The method: a release program outside the repository, on one Mac with an M1 Max
processor. The device tree of that Mac gives the letter `E` to the cores 0 and 1
and the letter `P` to the cores 2 to 9.

- **The numbers match.** One thread kept a core busy for 250 ms, in 30 rounds for
  each class of work. The thread read the number of its core with
  `pthread_cpu_number_np`. The program read the ticks of each position of
  `host_processor_info` before and after each round. The crate `sysinfo` takes
  the load of each core from that call, in the same order.
  - A thread of the background class ran on the cores 0 and 1 alone, for 6.6
    seconds. macOS keeps that class on the efficiency cores. The positions 0 and
    1 held enough busy time in each of the 44 rounds that counted. No other
    position did.
  - The thread did about 6.8 million steps in each second on the cores 0 and 1,
    and about 17.9 million on the cores 2 to 9.
  - A thread of the interactive class ran on the cores 2 to 9 for 99 percent of
    its time or more. The positions 3, 4, and 5 each held enough busy time in
    each round of the core with the same number. No other position did so for the
    core 3.
- **What the measurement does not prove.** It does not tell the core 0 from the
  core 1, and it holds no round for some of the performance cores. The type of
  each position is certain, because the two positions of the efficiency cores
  are certain. No other Mac was measured.
- **A first run gave a wrong result.** The parent of the thread waited with a
  join, and the background thread then ran on the performance cores. The cause is
  INFERRED: the join lends the priority of the parent to the thread. The parent
  now sleeps while the thread runs.
- **The time of one read.** 200 reads of the ten cores took 45 microseconds each
  at the median, and 153 microseconds at most.
- **Linux.** No Linux machine with two types of cores was measured. The rules come
  from the documents and the source code of the kernel, release 7.4.

## Designs that the project rejected

- **The counts of the levels of macOS.** The kernel gives `hw.perflevel0` with 8
  cores and `hw.perflevel1` with 2 cores on the Mac above. The level 0 is the
  fast one, and the first core numbers are the slow ones. A type from the order
  of the levels is therefore wrong for four cores of that Mac.
- **The file `cpu_capacity` of Linux.** It gives a strength and no type. Three
  strengths exist on some processors. The kernel can also take the strength from
  the firmware. INFERRED: two equal cores can then differ a little. A limit
  between the two types would be a guess.
- **The largest frequency of each core.** INFERRED: two equal cores can
  have different frequencies. An AMD processor with two sizes of cores gives no list.
- **The program `ioreg`.** The data source starts no program (ADR 0135).
- **The crate `objc2-io-kit`.** `Cargo.lock` holds it, and its functions are
  `unsafe` too. The five declarations are shorter than the use of its types.
- **No label for a core with no known type.** A pattern puts an empty text in the
  place of an absent label. The name would then read `0`, and not `C0`.
- **A label with the whole name, such as `P0`.** A pattern could not write the
  letter alone, or a word before the number.
