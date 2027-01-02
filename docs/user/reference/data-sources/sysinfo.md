# Sysinfo data source

The data source `sysinfo` reads the machine that the program runs on. It reads
the processor, the load average, the memory, the swap area, the network, and
the processes. The
swap area is a part of a disk that the operating system uses as more memory. The
dashboard inside the program floc reads this data source.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`.

```toml
[source.machine]
kind = "sysinfo"
```

## Options

| option | type | default | what it states |
|---|---|---|---|
| `history` | a duration from `"1m"` to `"24h"` | `"1h"` | The data source keeps each sample for this time. The built-in dashboard of floc states `"24h"`. The section [Store of samples](#store-of-samples) states the rules. |
| `collect` | `"query"`, or a duration from `"250ms"` to `"1m"` | `"1s"` | When the store takes its samples of the machine. A duration is the time between two samples, on a clock of the data source, apart from the field `refresh` of the dashboard. The text `"query"` takes a sample when a panel asks. The section [Collector](#collector) states the rules. |
| `processes` | `"query"`, or a duration from `"250ms"` to `"1m"` | `"2s"` | When the data source takes the list of the processes, with the same two modes. The section [List of the processes](#list-of-the-processes) states the rules. |
| `store` | `true` or `false` | `true` | `false` keeps the samples in memory alone. `true` saves them to the store file, and the next run reads them. The section [Store file](#store-file) states the rules. |

The example below keeps 4 hours of samples. It is a part of a dashboard file,
and it does not load alone. The file also needs a `title`.

```toml
[source.machine]
kind = "sysinfo"
history = "4h"
```

The example below takes a sample each 5 seconds and keeps 24 hours of
samples. It is a part of a dashboard file, and it does not load alone. The file
also needs a `title`.

```toml
[source.machine]
kind = "sysinfo"
collect = "5s"
history = "24h"
```

The example below keeps the samples in memory alone, so the program writes no
store file for this machine. It is a part of a dashboard file, and it does not
load alone. The file also needs a `title`.

```toml
[source.machine]
kind = "sysinfo"
store = false
```

The example below takes each sample only when a panel asks. It is a part of a
dashboard file, and it does not load alone. The file also needs a `title`.

```toml
[source.machine]
kind = "sysinfo"
collect = "query"
processes = "query"
```

- The data source ignores the field `url`.
- The options `history`, `collect`, and `processes` take the form of the other
  durations of a dashboard file, for example `"500ms"`, `"30m"`, `"4h"`, or
  `"1d"`. The page [Time ranges](../time-ranges.md#form-of-a-duration) states
  that form. The options `collect` and `processes` also take the text
  `"query"`, in lowercase letters.
- Each range holds both of its ends. `"24h"` and `"1d"` state the same
  duration, and so do `"1m"` and `"60s"`.
- The range of `history` stops at 24 hours, because the store lives in memory.
  The section [Memory of the store](#memory-of-the-store) states the cost.
- The option `store` takes the value `true` or `false` of TOML, and not a text.
- The range of `collect` and of `processes` starts at 250 milliseconds. The
  data source takes no two samples closer together than that. The range stops
  at 1 minute, which is the shortest `history`. The store therefore always
  holds at least two samples of a series.

### Errors of the options

| fault | the text of the error |
|---|---|
| The table holds another option. | `a sysinfo source has no option "NAME"; it takes history, collect, processes, and store` |
| The option `history` holds a value that is not text. | `the option history of a sysinfo source holds 60, and the value must be a duration from 1m to 24h` |
| The option `history` holds a text that is not a duration. | `the option history of a sysinfo source holds "soon", and the value must be a duration from 1m to 24h.` and the reason |
| The option `history` holds a duration outside the range. | `the option history of a sysinfo source holds "25h", and the value must be a duration from 1m to 24h` |
| The option `collect` holds a value that is not text. | `the option collect of a sysinfo source holds 1, and the value must be "query" or a duration from 250ms to 1m` |
| The option `collect` holds a text that is neither `"query"` nor a duration. | `the option collect of a sysinfo source holds "often", and the value must be "query" or a duration from 250ms to 1m.` and the reason |
| The option `collect` holds a duration outside the range. | `the option collect of a sysinfo source holds "100ms", and the value must be "query" or a duration from 250ms to 1m` |
| The option `processes` holds a value that is not text. | `the option processes of a sysinfo source holds 2, and the value must be "query" or a duration from 250ms to 1m` |
| The option `processes` holds a text that is neither `"query"` nor a duration. | `the option processes of a sysinfo source holds "often", and the value must be "query" or a duration from 250ms to 1m.` and the reason |
| The option `processes` holds a duration outside the range. | `the option processes of a sysinfo source holds "60001ms", and the value must be "query" or a duration from 250ms to 1m` |
| The option `store` holds a value that is not `true` or `false`. | `the option store of a sysinfo source holds "no", and the value must be true or false` |

The program writes `The dashboard is not correct.` before each text of the
table. The message of each of these errors starts with the line
`Error: The program cannot make the data sources of the dashboard.` The program
writes the error before it opens the terminal.

Each text names the value that the file holds. The reason of a text that is not
a duration comes from the reader of durations. The text `"soon"` gives the
reason `The text does not start with a whole number.` The text `"Query"` gives
the same reason, because the mode takes the text in lowercase letters alone.

## Queries

The `expr` field of a target holds the name of one query. The data source
ignores the spaces around the name.

| query | what it reports | unit | range | label |
|---|---|---|---|---|
| `cpu` | The share of the processor in use, across every core. | `percent` | 0 to 100 | none |
| `cpu.cores` | The share of each core in use. The data source returns one series for each core that the machine reports. The section [Answer of a signal](#answer-of-a-signal) states the order and the names, and the section [The type of a core](#the-type-of-a-core) states the label `core_type`. | `percent` | 0 to 100 | `core` and `core_type` |
| `cpu.user` | The share of the processor in user code, in percent of the whole machine. The section [The user share and the system share](#the-user-share-and-the-system-share) states the rule. | `percent` | 0 to 100 | none |
| `cpu.system` | The share of the processor in system code, in percent of the whole machine. The [same section](#the-user-share-and-the-system-share) states the rule. | `percent` | 0 to 100 | none |
| `load.1m` | The load average of the machine for 1 minute. Linux and macOS. The section [The load average](#the-load-average) states the rule. | none | 0 and more | none |
| `load.5m` | The load average of the machine for 5 minutes. Linux and macOS. The [same section](#the-load-average) states the rule. | none | 0 and more | none |
| `load.15m` | The load average of the machine for 15 minutes. Linux and macOS. The [same section](#the-load-average) states the rule. | none | 0 and more | none |
| `temperature.cores` | The temperature of each core. The section [The temperature of a core](#the-temperature-of-a-core) states the rule. The data source returns one series for each core that `cpu.cores` returns. | `celsius` | 0 to 100 | `core` and `core_type` |
| `memory` | The share of the memory in use. | `percent` | 0 to 100 | none |
| `memory.bytes` | The memory in use. The section [The layers of the memory](#the-layers-of-the-memory) states the rule. | `bytes` | 0 to the total memory | none |
| `memory.cache` | The memory that holds data of files and that the system can take back. The [same section](#the-layers-of-the-memory) states the rule. | `bytes` | 0 to the total memory | none |
| `memory.free` | The memory that holds nothing. The [same section](#the-layers-of-the-memory) states the rule. | `bytes` | 0 to the total memory | none |
| `swap` | The share of the swap area in use. | `percent` | 0 to 100 | none |
| `swap.bytes` | The swap area in use. The section [The layers of the memory](#the-layers-of-the-memory) states the largest value. | `bytes` | 0 to the swap total | none |
| `memory.apps` | The memory of programs. Linux and macOS. The section [The parts of the memory in use](#the-parts-of-the-memory-in-use) states the rule. | `bytes` | 0 to the total memory | none |
| `memory.wired` | The memory in use that the programs and the compressed memory leave. Linux and macOS. The [same section](#the-parts-of-the-memory-in-use) states the rule. | `bytes` | 0 to the total memory | none |
| `memory.compressed` | The memory that the compressor occupies. Linux and macOS. The [same section](#the-parts-of-the-memory-in-use) states the rule. | `bytes` | 0 to the total memory | none |
| `swap.in` | The bytes in each second that moved into memory from the swap area. Linux and macOS. The section [The swap traffic and the pressure](#the-swap-traffic-and-the-pressure) states the rule. | `bytes/s` | 0 and more | none |
| `swap.out` | The bytes in each second that moved out of memory into the swap area. Linux and macOS. The [same section](#the-swap-traffic-and-the-pressure) states the rule. | `bytes/s` | 0 and more | none |
| `memory.pressure` | The share of time in which at least one task waited for memory. Linux only. The [same section](#the-swap-traffic-and-the-pressure) states the rule. | `percent` | 0 to 100 | none |
| `network.rx` | The sum of the bytes that each network interface received in one second. The section [The network interfaces](#the-network-interfaces) states what the sum counts. | `bytes/s` | 0 and more | none |
| `network.tx` | The sum of the bytes that each network interface sent in one second. The [same section](#the-network-interfaces) states what the sum counts. | `bytes/s` | 0 and more | none |
| `network.rx.interfaces` | The bytes that each network interface received in one second. The data source returns one series for each interface that has carried a byte since the machine started. The section [The network interfaces](#the-network-interfaces) states the rules. | `bytes/s` | 0 and more | `interface` |
| `network.tx.interfaces` | The bytes that each network interface sent in one second. The data source returns one series for each interface that has carried a byte since the machine started. The section [The network interfaces](#the-network-interfaces) states the rules. | `bytes/s` | 0 and more | `interface` |
| `processes` | One row for each process of the machine. The section [List of the processes](#list-of-the-processes) states the columns. | `percent` and `bytes` | 0 and more | none |

A query of another name gives this error in the panel:

```
The data source returned an error. The sysinfo data source does not hold a signal named "NAME". It holds cpu, cpu.cores, cpu.user, cpu.system, load.1m, load.5m, load.15m, temperature.cores, memory, memory.bytes, memory.cache, memory.free, memory.apps, memory.wired, memory.compressed, swap, swap.bytes, swap.in, swap.out, memory.pressure, network.rx, network.tx, network.rx.interfaces, network.tx.interfaces, processes.
```

## Answer of a signal

A frame is a table of columns, and each column holds one value for each row.
Each query except `processes` is a signal. The answer of a signal holds one
frame:

- The name of the frame is the text of the query.
- The first column holds the time of each sample, and its name is `time`.
  Each moment stands in one row. The section
  [Store of samples](#store-of-samples) states the value of a moment that holds
  two samples.
- Each other column holds one series. The name of the column is the name of the
  signal. The signal `cpu.cores` is the one exception.
- The signal `cpu.cores` names each column after the position of its core: `0`,
  `1`, `2`, and so on. Each such column carries the label `core`, and the label
  holds the same position.
- The series of `cpu.cores` come in the order of that position.
- The signal `temperature.cores` names each column and each label in the same
  way. A target of `temperature.cores` and a target of `cpu.cores` therefore
  hold the same values of the label `core`.
- Each column of `cpu.cores` and of `temperature.cores` also carries the label
  `core_type`. It holds the letter of the type of the core. The section
  [The type of a core](#the-type-of-a-core) states the letters.
- The signals `network.rx.interfaces` and `network.tx.interfaces` name each
  column after its interface, such as `eth0`. Each such column carries the
  label `interface`, and the label holds the same name. The section
  [The network interfaces](#the-network-interfaces) states the rules.

The machine decides what the list of the cores holds. It reports one entry for
each stream of instructions that it can run. A machine that runs two streams on
one piece of hardware therefore reports two entries for that piece.

### Signals that need two samples

Some signals need two samples:

- The first sample of `cpu` and of `cpu.cores` reports a share of 0. The
  machine needs two samples to measure a share.
- The first sample adds no point to `network.rx` and `network.tx`. A rate needs
  two totals. The first sample that holds an interface adds no point to the
  series of that interface, for the same reason.
- The first sample adds no point to `swap.in` and `swap.out`. A rate needs two
  counters.
- A machine that holds no swap area adds no point to `swap` and to
  `swap.bytes`. The answer holds a time column and an empty column of numbers,
  and it holds no error. A panel of that signal then shows `no data`.

## The network interfaces

The data source reports every network interface of the machine. On macOS it
reads the list from the kernel with its own calls. On Linux the crate `sysinfo`
reads the list. That list holds the real links, the loopback interface, each tunnel of a private
network, and each bridge. The queries `network.rx` and `network.tx` give the
sum of every interface of that list. The sum therefore counts the local traffic of
the loopback interface. It also counts the bytes of a tunnel two times: one
time in the tunnel, and one time in the link that carries the tunnel.

Each interface gives the sum its own rate. These rules apply to that rate:

- The rate needs two samples in turn that both hold the interface. An interface
  that joins the list adds nothing to the sum at its first sample.
- An interface that leaves the list changes no rate of another interface. When
  it returns, it adds nothing to the sum at its first sample.
- A total can go back, for example when an interface starts again. That
  interface then adds 0 to the sum.

The queries `network.rx.interfaces` and `network.tx.interfaces` give one series
for each interface. These rules apply to them:

- An interface that has carried no byte since the machine started gets no
  series. Many virtual interfaces of a machine never carry a byte.
- The series come in the order of the names of the interfaces. A run of digits
  counts as one number, so `eth2` comes before `eth10`.
- An interface that has no sample inside the window leaves the answer.
- An interface can start or stop inside the window. The time column holds each
  moment of each interface, and a series holds a hole at each moment that its
  interface has no sample of.
- The [collector](#collector) records the series of each interface only after
  the first query of one of the two signals. A dashboard that never asks for
  them keeps no such series. The query takes no sample. Each interface
  therefore appears at the next sample of the collector after that query, when
  the collector took a sample before it.
- At each sample after that query, the series of the interfaces add up to
  `network.rx` and `network.tx`.
- An interface that leaves the list of the machine loses its last totals. When
  it returns, its next sample gives no rate, because one total gives no rate.

A time series panel that states `group_by = "interface"` draws one interface at
a time. The page
[Show one network interface at a time](../../how-to/show-one-network-interface-at-a-time.md)
states how.

## The user share and the system share

The queries `cpu.user` and `cpu.system` split the share of the processor in use
into two parts. A chart can stack them. The data source reads the ticks of the
processor. A share is the difference of two reads, divided by the difference of
the total ticks. The first sample adds no point, because one read gives no
share.

| share | Linux, from `/proc/stat` | macOS, from `host_processor_info` |
|---|---|---|
| `cpu.user` | `user + nice` | the user ticks and the nice ticks |
| `cpu.system` | `system + irq + softirq` | the system ticks |
| the total | `user + nice + system + idle + iowait + irq + softirq + steal` | the user, system, idle, and nice ticks |

- The Linux kernel counts `guest` in `user`, and `guest_nice` in `nice`. The
  total therefore leaves them out.
- Each share is a part of the whole machine. A machine of 8 cores that runs one
  core in user code shows 12.5 percent.
- A step that goes back adds no point. A restart of the machine does it, and on
  macOS the counter of one core wraps. The next step uses the new read as its
  start.
- A system that is neither Linux nor macOS, and a read that fails, add no point.
  The answer then holds an empty series and no error.
- The sum of the two shares can be a little smaller than the query `cpu`, and it
  never exceeds 100. On Linux, the crate `sysinfo` also counts the steal time as
  busy time, so the difference there is about the share of steal time.
- Nobody measured the Linux rule. The section
  [Rules that no measurement confirms](#rules-that-no-measurement-confirms)
  states what you can report.
- The built-in dashboard of floc stacks the two shares in its panel `user+system`.
- The two shares form a stack group. A long window therefore gives both shares
  of each step from one sample, and their sum never exceeds 100 there either.
  The section [Stack groups](#stack-groups) states the rule.
- On macOS, the call needs `unsafe` code. The same module as the memory
  statistics holds it, and [architecture decision record 0150](../../../contributor/adr/0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md)
  states the rule.

## The load average

The queries `load.1m`, `load.5m`, and `load.15m` give the load average of the
machine. The load average is the mean count of the tasks that run or that wait
for a core, over 1 minute, 5 minutes, or 15 minutes. A value of 1 means that
one task wants a core at each moment. A machine with 10 cores is full at a
load of 10.

- Each sample of the collector reads the load average one time, and it adds
  one sample to each of the three series. The kernel computes the three values
  each 5 seconds, so about 5 samples in a row hold the same values at a
  collection of 1 second.
- On Linux, the crate `sysinfo` reads the file `/proc/loadavg`, which writes
  each value with two decimal places. On macOS, it calls `getloadavg`.
- The values have no unit. The answer states no unit, a smallest value of 0,
  and no largest value. A panel writes each value as a plain number. State
  `decimals = 2` to write two decimal places, as the title bar does.
- A system that gives no load average adds no sample to the three series. The
  answer then holds an empty series and no error, so a chart draws a gap and
  never a value of 0. The crate `sysinfo` gives the value 0 on a system that it
  does not support. On Windows, it gives an estimate, and its own
  documentation states that the estimate does not work. The data source
  therefore takes no load average from either.
- Each series is a level, and not a part of a whole. A long window therefore
  keeps the largest sample of each step, as for each series in no stack group.
  A spike of the load that lasts a few seconds stays in the chart of a whole
  day. The section [Store of samples](#store-of-samples) states the steps.
- The store file keeps the three series, as it keeps each other series. A
  store file from a release before the load average holds no such series. The
  three series then start at the first sample of the new program, and every
  other series keeps its samples.
- The built-in dashboard of floc draws no chart of the load. The title bar of the
  program shows the newest values. The guide
  [Chart the load average of this machine](../../how-to/chart-the-load-average-of-this-machine.md)
  adds a chart to a dashboard file of your own.

[ADR 0198](../../../contributor/adr/0198-the-data-source-sysinfo-keeps-the-load-average-as-three-series-and-the-built-in-dashboard-draws-no-chart-of-it.md)
records the rules.

## The layers of the memory

The queries `memory.bytes`, `memory.cache`, and `memory.free` split the memory
into three layers. The three layers add up to the total memory at each sample.
A chart can stack them, and the empty space above the stack does not exist.

The data source takes the total from the crate `sysinfo`. On Linux it takes the
memory in use and the free memory from that crate too. On macOS it takes the
memory in use and the cache from the memory statistics. The section
[The parts of the memory in use](#the-parts-of-the-memory-in-use) splits the
memory in use. The rule is different on each system.

| layer | Linux | macOS |
|---|---|---|
| total | `MemTotal` | `hw.memsize` |
| `memory.bytes` | `MemTotal - MemAvailable` | App Memory + Wired + Compressed, which is the rule of Activity Monitor |
| `memory.cache` | the total less the two other layers. It holds the page cache and the memory of the kernel that the system can take back. | the external pages and the purgeable pages, which is the rule of Cached Files of Activity Monitor |
| `memory.free` | `MemFree` | the total less the two other layers. It holds the free pages, the speculative pages, and the pages that stand in no category. |

The data source also holds a rule for a sample where the memory in use and the
free memory together are larger than the total. The data source keeps the memory
in use. It cuts the free memory, so that the cache is 0 and the sum stays equal
to the total. It never writes a layer that is below 0.

- Each answer of `memory.bytes`, `memory.cache`, and `memory.free` declares the
  total memory as the largest value of its column. A chart can use that value as
  the top of its axis.
- The answer of `swap.bytes` declares the swap total as the largest value of its
  column. The swap total is not the memory total.
- A column declares no largest value when its total is 0.
- On macOS the swap total grows when the system adds a swap file. The answer
  declares the total of the last sample, also for a point from before the growth.

Nobody measured the Linux rule, and the macOS rule of the cache is INFERRED. The
section
[Rules that no measurement confirms](#rules-that-no-measurement-confirms) states
both facts.

The data source does not give the available memory as a query. On macOS the
crate `sysinfo` computes it so that it overlaps the memory in use.

## The parts of the memory in use

The queries `memory.apps`, `memory.wired`, and `memory.compressed` split the
memory in use into three parts. The three parts add up to `memory.bytes` at
each sample. A chart can stack the three parts and `memory.cache`. No byte then
stands in two bands, and the top of the stack is the memory in use plus the
cache.

| query | Linux | macOS |
|---|---|---|
| `memory.apps` | The field `AnonPages` of the file `/proc/meminfo`. It holds the memory of programs that no file backs. | The internal pages less the purgeable pages. The crate `sysinfo` and the program `htop` use the same rule. |
| `memory.wired` | What the two other parts leave of the memory in use. It holds the memory of the kernel, the shared memory, and each other page that the system cannot take back. | The wired pages. |
| `memory.compressed` | The field `Zswap` of the same file. A kernel that holds no zswap gives 0. | The pages that the compressor occupies. |

On Linux, the data source cuts the memory of programs to the memory in use. It
cuts the compressed memory to what the programs leave. No part is below 0. The
name `wired` is the name of the macOS band, and on Linux it holds the rest.

On macOS, the data source reads the three parts with one call to the kernel at
each sample. The call counts pages, and the data source multiplies each count by
the size of a page. The data source cuts the parts in the order apps, wired, and
compressed, so that they never add up to more than `memory.bytes`.

- A part stays under the total memory, and its answer declares the total memory as
  its largest value.
- A system that is neither Linux nor macOS answers an empty series and no error.
  The same holds on Linux when the file `/proc/meminfo` has no line
  `AnonPages`, and on macOS when the call fails. A panel then shows `no data`.
- The data source reads the file `/proc/meminfo` one time at each sample.
- The query `memory.pressure` stays empty on macOS, because macOS has no number
  that measures the same thing.
- On macOS, the call needs `unsafe` code. One module of the data source holds that code,
  and [architecture decision record 0148](../../../contributor/adr/0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) states the rule.
- The swap traffic of macOS comes from the same call. The counters `swapins` and
  `swapouts` give `swap.in` and `swap.out` with the rule of the section
  [The swap traffic and the pressure](#the-swap-traffic-and-the-pressure).
- Nobody ran the Linux rules on a Linux machine. The section
  [Rules that no measurement confirms](#rules-that-no-measurement-confirms)
  states what you can report.

[Architecture decision record 0144](../../../contributor/adr/0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md)
states the reason for each rule of the layers.
[Architecture decision record 0153](../../../contributor/adr/0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md)
states the reason for the Linux rule of the three parts.

## The swap traffic and the pressure

The queries `swap.in`, `swap.out`, and `memory.pressure` read the kernel of
Linux. A system gives only the numbers that it holds. macOS gives `swap.in` and
`swap.out` and no pressure. A system that is neither Linux nor macOS gives none.
A query of such a number returns an empty series and no error, so a panel that
draws it shows `no data`.

- `swap.in` and `swap.out` read the counters `pswpin` and `pswpout` of the file
  `/proc/vmstat`. A counter holds the pages that moved since the machine
  started. The data source takes the difference between two samples. It
  multiplies the difference by the size of a page, and it divides the result by
  the seconds between the samples. The unit is `bytes/s`.
- The first sample adds no point, because one counter gives no rate.
- A counter that goes back adds no point. A restart of the machine makes a
  counter go back. The next step uses the new counter as its start.
- `memory.pressure` reads the value `avg10` of the line `some` in the file
  `/proc/pressure/memory`. The line `some` states the share of time in which at
  least one task waited for memory. The value `avg10` is the mean of the last 10
  seconds, in percent. The data source cuts it to the range 0 to 100. The
  kernel computes it, so the first sample already gives a point.
- A kernel before version 4.20, and a kernel built without the pressure files,
  give no pressure. The query then returns an empty series.
- The built-in dashboard of floc draws the pressure and the swap area in use. It draws
  no swap traffic, because the pressure shows a shortage of memory more
  directly. Another dashboard can read `swap.in` and `swap.out`.

The size of a page comes from the system, and the data source reads it one
time. It is 4096 bytes on most machines.

Nobody measured these rules on a Linux machine. The section
[Rules that no measurement confirms](#rules-that-no-measurement-confirms) states
what you can report.

On macOS the crate `sysinfo` gives neither number, so the data source reads the
swap counters with its own call. The section
[The parts of the memory in use](#the-parts-of-the-memory-in-use) states that
call.

## The temperature of a core

The query `temperature.cores` gives each core one number. The rule has three
steps. A core takes the first step that gives it a number.

1. **The sensor of the core.** On Linux, a sensor with the label
   `coretemp Core N` belongs to physical core `N`. A core that sits on that
   physical core takes the sensor. Two cores of one physical core share one
   sensor.
2. **The average of the processor sensors.** A core with no sensor of its own
   takes the average of the processor sensors. These are the sensors with a
   label that starts with `pACC` or `eACC`. When no such sensor exists, they
   are the sensors with a label that starts with `PMU tdie`. When no such
   sensor exists, they are the sensors with a label that starts with `k10temp`,
   `zenpower`, `cpu_thermal`, or `coretemp Package`. Every such core then shows
   the same number.
3. **No number.** A core that no step covers gets a hole in its series. A panel
   shows the symbol `—` for a hole.

Only one Mac measured the rule, and its sensors reach step 2 alone. The section
[Rules that no measurement confirms](#rules-that-no-measurement-confirms) names
the labels that nobody measured.

[Architecture decision record 0104](../../../contributor/adr/0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md)
states the reason for each step.

The sensors cost time. One read took 61 ms on that Mac, and one sample without
the sensors took less than 1 ms. The data source therefore reads the sensors
only after a query of `temperature.cores` asked for them. A dashboard with no
such query never reads a sensor.

After the first query, the data source reads the sensors one time each 5
seconds. A sample in between writes the last temperature again, so the history
holds a number for each sample and a chart has no hole. A query takes no sample,
so the first answer of `temperature.cores` holds no point. The next sample of
the [collector](#collector) reads the sensors, and the next refresh shows the
temperature. No field of the dashboard file sets the interval of 5 seconds. The
reason is cost. A read at each sample of a collection of 1 second would spend 6
percent of one core. On that Mac, the mean of 10 samples, one each second, fell
from 68 ms to between 14 ms and 22 ms.

## The type of a core

Some processors hold two types of cores. A performance core is fast, and an
efficiency core uses little power. The label `core_type` holds one letter:

| letter | the type of the core |
|---|---|
| `P` | A performance core. |
| `E` | An efficiency core. A low-power efficiency core has this letter too. |
| `C` | The system does not give the type. |

The pattern `{{core_type}}{{core}}` gives each core a name such as `P0`, `E1`, or
`C2`. The panel `core charts` of floc uses that pattern.

The data source reads the types one time, when it starts. The store file does not
hold them. A read that fails gives each core the letter `C`, and it gives no
error. These systems give the types:

| system | where the type comes from |
|---|---|
| macOS with Apple Silicon | The property `cluster-type` of each core in the device tree. |
| Linux with a hybrid processor of Intel | The files `cpu_core/cpus`, `cpu_atom/cpus`, and `cpu_lowpower/cpus` in the folder `/sys/bus/event_source/devices`. |
| each other system | It gives no type, so each core has the letter `C`. An Intel Mac, an ARM processor on Linux, and an AMD processor are examples. |

The data source never guesses a type. When the lists of Linux do not name exactly
the cores of the machine, each core has the letter `C`. A container can cause that
result.

No Linux machine measured the rule of Linux. The section
[Rules that no measurement confirms](#rules-that-no-measurement-confirms) states
its origin.
[ADR 0213](../../../contributor/adr/0213-the-data-source-sysinfo-gives-each-core-the-letter-of-its-type-and-floc-shows-it.md)
states the reason for each rule.

## Collector

The option `collect` selects one of two modes for the store:

- A duration selects the mode of an interval, which is the default with 1
  second. The data source takes its samples on its own clock, apart from the
  field `refresh` of the dashboard. The field `refresh` states when the panels
  ask for the samples and draw them.
- The text `"query"` selects the mode `query`. A query takes a sample when a
  panel asks, and it takes no sample within 250 milliseconds of the sample
  before. The panels of one refresh therefore share one sample. No thread runs
  for the store, and the distance between two samples is the field `refresh`.
  The first query of `temperature.cores` takes a sample at once, so that its
  answer holds a point.

These rules hold in the mode of an interval:

- The data source takes the first sample when the program makes it. The first
  query of the program then gets a point.
- The first query of a signal starts a thread of the program, which is the
  collector. The thread then takes a sample at each interval, whether a query
  asks or not. A dashboard that refreshes each 2 seconds and collects each
  second therefore holds one sample for each second.
- The thread keeps its clock while no panel asks. A panel that the program
  does not draw asks no query, for example a panel inside a collapsed row. The
  history of that panel stays whole, and the panel shows it when it returns.
- A dashboard that declares the data source and shows no panel of it starts no
  thread. The query `processes` starts no thread of the store, because the list
  of the processes reads no store. The section
  [List of the processes](#list-of-the-processes) states the thread of the
  list.
- A query reads the store, and it takes no sample. The thread reads the
  machine first, and it then moves the new sample into the store. A query
  therefore never waits for a read of the machine.
- The samples lie on the whole multiples of the interval on the clock of the
  machine. The default interval gives each whole second. The thread reads the
  machine 200 milliseconds before each such moment, and the sample carries
  that moment. A refresh of a whole count of seconds starts on the whole
  second, so it finds the sample of that second. The newest point of a chart
  then stands at the right edge of the chart.
- A read that starts late carries the moment of the read. A wake that comes
  late, for example after the machine slept, takes one sample. It takes no
  sample for each interval that passed.
- A time with no sample gives a hole, as the section
  [Time with no sample](#time-with-no-sample) states.
- The thread starts no program. It stops when the program stops.
- A panic is a stop of the code on a fault that the code did not expect. A
  panic ends the thread, and the program does not start the thread again. Each
  later query of a signal then gives this error in its panel:

  ```
  The data source returned an error. The thread thunderbox-sysinfo stopped after a panic, and it takes no more samples. Start the program again.
  ```

  A panel writes one line, and it cuts both ends of a text that does not fit.
  The query `processes` still answers, because its list has a thread of its own.
  [ADR 0225](../../../contributor/adr/0225-a-query-of-sysinfo-returns-an-error-after-its-collector-panicked.md)
  records the rule.
- A refresh that is faster than the collection draws the same newest sample
  more than one time. Such a dashboard can state a `collect` that is not
  longer than its `refresh`, or `collect = "query"`.

[ADR 0171](../../../contributor/adr/0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md) records the rules.

## Store of samples

The machine reports its state at one moment. A panel draws values against time,
so this data source keeps a store of samples.

- The [collector](#collector) fills the store, and the option `collect` states
  the distance between two samples.
- The store lives in memory. The program also saves it to the
  [store file](#store-file), and it reads that file at the start. The store
  then holds the samples of the earlier runs that are not older than the
  history. A window that ends before the first sample shows `no data`.
- The option `history` states how long the store keeps each sample. The
  default is 1 hour. The built-in dashboard of floc states `history = "24h"`, so it
  keeps one day. Two rules limit each series:
  - The rule of time. A series keeps each sample whose age is from 0 to the
    history, and it drops each other sample. The age of a sample is the time
    from that sample to the newest sample of the series. The newest sample is
    the sample that arrived last. A sample has an age below 0 when it is later
    than the newest sample. That case occurs after the clock of the machine
    moves to an earlier time. The samples of each series therefore stay in the
    order of time.
  - The rule of count. A series holds the history divided by 250
    milliseconds, plus one, samples or fewer. A full series drops its oldest
    sample for each new sample. A history of 1 hour holds 14,401 samples or
    fewer.
- The rule of count drops a sample only when two samples arrive closer
  together than 250 milliseconds. The collector keeps that distance, so the
  rule of count guards against a clock that gives two samples one moment.
- The rule of time does not depend on the option `collect` or on the field
  `refresh`. A history of 1 hour keeps 3,601 samples at a collection of 1
  second, and 361 samples at a collection of 10 seconds.
- A time range that is wider than the history draws the part of the range that
  the store holds. The rest of each chart stays empty. The program writes no
  error and no warning for such a range. A series that gets a sample at each
  interval of the collector keeps one hour with the default history. A range
  of `now-6h` therefore draws such a series in one hour or less at the right
  edge of each chart.
- A query reads only the samples of its window. A query of a window of 2
  minutes therefore takes about the same time with a history of 1 hour and
  with a history of 24 hours.
- The age counts from the newest sample of the same series. A series that gets
  no new sample keeps its last samples until it gets a new sample, or until the
  program stops. A chart of such a series then draws no sample near its right
  edge. The signals `swap` and `swap.bytes` are an example. A sample writes
  them only while the machine has a swap area.
- A window can hold more samples than the point limit of the panel. The data
  source then divides the window into steps. The width of a step is the width
  of the window divided by the point limit. The steps do not move with the
  window, and a moment keeps its step while the window moves. The query
  returns one point for each step that holds a sample. The value of the point
  is the largest sample of the step, and its time is the first moment of the
  step. The largest sample of the window is therefore always in the answer. The
  answer can hold one point more than the point limit, because both ends of the
  window belong to it. A step that holds no sample gives no point. A step that
  holds holes alone gives a hole, so a chart draws a gap there.
- A series of a stack group takes another rule for each step. The section
  [Stack groups](#stack-groups) states it.
- A panel of the kind `stat`, `gauge`, or `bargauge` shows one number for each
  series. The query calculates that number from each sample of the window, and
  not from the points of the answer. The step `min` therefore gives the smallest
  sample, and the step `last` gives the newest sample. The width of the panel
  does not change the number. The small chart of a stat panel still draws the
  points, so its bars can show a larger number. A moment that holds two samples
  counts as one value.
  [ADR 0223](../../../contributor/adr/0223-the-data-source-sysinfo-reduces-a-panel-of-one-number-from-each-sample-of-the-window.md)
  records the rule.
- A window can hold no more samples than the point limit. The query then
  returns each sample with its own time.
- A series can hold two samples at one moment, for example when a program passes
  one moment to two queries with `collect = "query"`. The answer holds one row
  for that moment, and the row holds the largest of the samples, as a step does.
  A hole never wins over a number. Each later row keeps its own value.
  [ADR 0172](../../../contributor/adr/0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md)
  records the rule. A series of a stack group gives the first sample of such a
  moment in place of the largest.

### Time with no sample

The collector takes no sample while the machine sleeps. The store then gets a hole, so
a chart draws an empty part and no line across that time. These rules apply:

- A hole needs a time of more than 3 intervals of the option `collect`, and of more than
  10 seconds. With the default interval, one late sample therefore breaks no line.
- The store file holds the hole too. A logger follows the same rules.
- The files of an older release hold no hole for a sleep. The program adds it when it
  reads the files, and it does not change them. It takes the interval from the samples
  near the gap.
- With `collect = "query"`, the program takes the usual time between the last samples as
  the interval, and 60 seconds or more.
- A clock of the machine that moves forward by more than the limit also gives a hole. A
  clock that moves back gives none.
- The hole does not state its reason. A machine that was too busy for a sample also gives
  an empty part.

[ADR 0244](../../../contributor/adr/0244-a-time-with-no-sample-gets-a-hole.md)
records the rules.

### Stack groups

A stack group is a set of series that one sample records together. A panel
adds the values of a group as the parts of one whole. The data source holds
two groups:

| group | series | the series that rank a sample |
|---|---|---|
| `cpu` | `cpu.user`, `cpu.system` | `cpu.user`, `cpu.system` |
| `memory` | `memory.apps`, `memory.wired`, `memory.compressed`, `memory.bytes`, `memory.cache`, `memory.free` | `memory.bytes`, `memory.cache` |

A series of a group follows these rules:

- A window that holds more samples than the point limit divides into steps,
  as for each other series. Each step takes the sample of the step where the
  sum of the series that rank the group is the largest. Each series of the
  group takes its own value of that sample. The first sample wins a tie.
- The sum of the parts of a step is therefore the sum of one sample. A stack
  of `cpu.user` and `cpu.system` never passes 100%, and a stack of the memory
  never passes the whole memory of the machine.
- A step keeps the peak of the sum of the group. The peak of one part by
  itself can leave the answer. For example, a short peak of the user share
  stays in the answer only when its sample holds the largest sum of the step.
- A hole adds nothing to the sum. A step can hold no value of a series that
  ranks the group. That step takes its largest value, as a series in no group
  does.
- The queries of one moment read the same samples of a group. A panel with
  one target for `cpu.user` and one for `cpu.system` runs two queries. The
  collector can store a new sample between them. The second query then reads
  no sample after the newest sample of the group at the first query. The
  newest value of each part in the legend therefore comes from one sample.

The memory group ranks a sample by the memory in use and the cache, which is
the memory that is not free. The series `memory.bytes`, `memory.cache`, and
`memory.free` add up to the whole memory in each sample. A rank of the three
would therefore give each sample the same rank.

Each other series stays in no group, and each step keeps its largest sample.
The series `swap.in` and `swap.out`, and `network.rx` and `network.tx`, are two
directions and not the parts of one whole. The three series of the load average
are three means of one count over three times, and not parts of one whole
either. A diverging chart draws each of them
on its own side, so each side keeps its own peak.
[ADR 0192](../../../contributor/adr/0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md)
records the rules.

## Store file

The program saves the samples to a disk, and it reads them at the start. A
restart of the program then keeps the samples. The store file is on by default.

The **store file** is the samples that the program keeps on the disk. They lie
in one **day file** for each day of UTC. The name of a day file ends in its
date.

- **When the program writes.** The program adds the new samples to the day file
  each 60 seconds, and one more time when it stops. It waits until they reach
  the disk. A stop of the process or of the power therefore loses 60 seconds of
  samples at most.
- **A write that did not end.** A stop can leave a part of a write at the end of
  a day file. The next program removes that part, and it keeps each earlier
  sample.
- **The write and the collector.** A thread of the program writes the files.
  It stops the collector and each query only while it takes the new samples. A
  sample that arrives during the write goes into the next write. A write of one
  minute of 59 series took about 6 milliseconds on a machine of 10 cores.
- **How many days stay.** The program keeps 8 day files: the present day and the
  newest 7 before it. The count is a count of files. A machine that did not run
  for a month therefore keeps its files. The option `history` does not change the
  count. It states only how much of the files a dashboard shows.
- **A clock that was wrong.** A file with a later date than today does not count
  among the 8. The program keeps 8 of those files at most, and the latest go
  first. New samples replace the saved samples of the same time, and the other
  saved samples stay. While a program runs, a clock that moves back also hides the
  later samples of its charts. The next start shows them again after the clock
  reaches their time.
- **Which stops write.** The keys `q` and `y`, the key Ctrl+C, and the
  signals `SIGHUP`, `SIGINT`, `SIGQUIT`, and `SIGTERM` all write the samples. An
  error of the program after the start also writes it. A second stop signal
  ends the program at once, and that stop writes nothing. `SIGKILL` writes
  nothing either. Each of those two stops loses the samples after the last
  write of the interval.
- **At the start.** The program reads the day files that hold the time of the
  option `history`. The store takes no sample that is older, and none that is
  later than the time now. The program then adds a hole between the last saved
  sample and the first new sample. A chart therefore draws a gap for the time while the program did
  not run, and it draws no line across that time.
- **The first frame waits for the read.** The program reads the files before
  it draws the first frame. The read of a history of 24 hours of 59 series took
  about 0.5 seconds on a machine of 10 cores.
- **A run with no terminal.** The program checks the terminal before it opens
  the file. A run that stops before the first frame therefore reads no file
  and makes no folder.
- **A machine with very many series.** One day file holds 134 million samples at
  most. That is one sample each second of 1,553 series for the whole day. The
  program saves no more samples of a day that reaches the limit, and the status
  row then reports the write. Such a machine has hundreds of cores or network
  interfaces.

[ADR 0232](../../../contributor/adr/0232-the-program-appends-the-new-samples-to-the-file-of-each-utc-day-and-keeps-eight-files.md)
records the rules.

### The store file of an older release

An older release keeps its samples in one file, `sysinfo-HOST.bin.gz`. The first
start of this release copies them into the day files. It compares the copy with the
old file, and it then gives the old file the name `sysinfo-HOST.bin.gz.imported`.

- The first start therefore takes longer. A full day of 59 series took about 1.4
  seconds, and up to 411 MiB of memory for a short time.
- The program deletes the file `.imported` after 8 days. To return to an older
  release before that, stop each program and rename the file to
  `sysinfo-HOST.bin.gz`. The older release then shows the samples from before the
  update.
- A logger or a dashboard of an older release can still run beside this release. Its
  file comes again, and the next start of this release copies it.
- The old file keeps its name while a day file cannot take its samples. A later
  release can have written that day file, for example. A chart still shows the
  samples of the old file, and the status row reports the fault.

[ADR 0233](../../../contributor/adr/0233-the-start-copies-the-store-file-of-an-older-release-into-the-day-files.md)
records the rules.

### Place of the store file

The program takes the first of these rules that applies:

1. the option `--no-store`, or the variable `THUNDERBOX_NO_STORE` with the
   value `1`, `true`, `yes`, or `on`, in uppercase or lowercase letters. Each
   of the two turns the file off;
2. the option `--store-file PATH`, which names the whole path of the file;
3. the option `--state-dir DIR`, which names the folder of the file;
4. the variable `THUNDERBOX_STORE_FILE`, which names the whole path of the
   file;
5. the variable `THUNDERBOX_STATE_DIR`, which names the folder of the file;
6. the default folder.

The default folder depends on the operating system:

| operating system | default folder |
|---|---|
| Linux | `thunderbox` in the folder of the variable `XDG_STATE_HOME`. When that variable is not set, is empty, or holds a relative path, the folder is `~/.local/state/thunderbox`. |
| macOS | `~/Library/Application Support/thunderbox` |
| another system | none. The program saves no samples, and the status row says so. |

XDG is the X Desktop Group, which wrote the rules of the folders of a user on
Linux. The variable `XDG_STATE_HOME` comes from those rules.

The name of the file in a folder is `sysinfo-HOST.bin.gz`. HOST is the host
name of the machine. The program keeps each letter, each digit, `.`, `-`, and
`_` of that name, and it writes `_` for each other byte. It keeps the first 64
bytes. A machine with no host name takes the name `unknown`. A machine named
`host-a` therefore takes `sysinfo-host-a.bin.gz`. That name also starts the name
of each day file, for example `sysinfo-host-a.bin.gz.2026-12-31`. A copy of a home folder on
another machine then shows no samples of the first machine.

Each of these rules also applies:

- The options `--store-file` and `--state-dir` together return an error.
- An empty variable counts as a variable that is not set.
- The program makes a folder that does not exist, with the mode `0700`. Only
  the owner can then read the folder. The file takes the mode `0600`.

### Files beside the store file

The folder holds these files for one machine:

| file | what it holds |
|---|---|
| `sysinfo-HOST.bin.gz.DATE` | A day file. It holds the samples of one day of UTC. DATE is that day, for example `2026-12-31`. |
| `sysinfo-HOST.bin.gz` | The samples of an older release. The next start copies them into the day files. |
| `sysinfo-HOST.bin.gz.imported` | The file of the row above, after the copy. The program deletes it after 8 days. |
| `sysinfo-HOST.bin.gz.lock` | An empty file. The program that writes the store file holds a lock on it while it runs, and it never deletes it. |
| `sysinfo-HOST.bin.gz.tmp` | A day file, while the program writes it again after an import or after damage. The rename removes it. |
| `sysinfo-HOST.bin.gz.bad` | A file of an older release that the program could not use, or a copy of a damaged day file. The program still shows each sample of the day files that it can read. The next such files take the names that end in `.bad.2`, `.bad.3`, `.bad.4`, and `.bad.5`. The program never writes over one of the five files, and it never deletes one. |
| `sysinfo-HOST.bin.gz.logger` | An empty file. A logger holds a lock on it while it holds the store file. Only a logger makes this file. |
| `sysinfo-HOST.bin.gz.request` | An empty file. A dashboard program holds a lock on it while it waits for the store file. A logger makes this file, and so does a dashboard program that finds the store file taken. |

The section [Logger](#logger) states the rules of the last two files. No
program deletes a lock file. You can delete each one while no program runs.

### Two programs and two declarations

- **Two programs on one machine.** The first program takes the lock of the
  file. A second program that names the same file writes no store file. Its
  status row then reads `Another program writes the store file, so this
  program saves no samples.` The second program shows its own samples, and it
  saves none of them. The programs floc and thunderbox use the same folder,
  so floc and a thunderbox that shows a dashboard over sysinfo name the same
  file. Give one of them `--store-file` or `--state-dir`, so that each
  program saves its own samples.
- **A logger and a dashboard program.** A logger gives the store file to
  a dashboard program that starts, and it takes the file again after that
  program stops. The section [Logger](#logger) states the rules.
- **Two declarations in one dashboard.** The first declaration in the order of
  the names that does not state `store = false` takes the file. Each other
  declaration keeps its samples in memory alone. Each declaration still keeps
  its own `history`.
- **Two dashboards with a different `history`.** Each run shows the samples that
  its own history holds. Both add their samples to the same day files. A run with
  a short history removes no sample from them.

### Logger

A logger is the program `floc` or `thunderbox` with the option `--log`.
It keeps the store file while no dashboard runs, so a dashboard that starts
later shows the samples of that time. It holds no dashboard, no query, and no
list of the processes. Nothing starts a logger until a person runs that option, or the
option `--install-logger`. The guide
[Log this machine while no dashboard runs](../../how-to/log-this-machine-while-no-dashboard-runs.md)
gives the steps, and [The command line](../command-line.md#logger) lists
each line and each error of the logger.

- **What it keeps.** The logger takes one sample each second, and it keeps
  8 days on the disk. Its memory holds only the samples that it did not write
  yet. When a write returns an error, they wait for one hour at most. The logger keeps
  each signal of the store, with the temperature of each core and the two
  rates of each network interface. A dashboard keeps the last two sets only
  after a query asked for them.
- **The first sample.** The logger takes its first sample 450 ms or more
  after its start. The share of the processor is then a true value, and not
  0.
- **When it writes.** The logger writes its new samples each 60 seconds, one
  more time when it stops, and one time for a dashboard program that asks. A
  stop of the power therefore loses 60 seconds of samples at most.
- **A dashboard program takes the file.** A dashboard program that finds the
  store file taken asks for it, with a lock on the file
  `sysinfo-HOST.bin.gz.request`. The logger reads that lock four times each
  second. It stops its samples, writes the store file, and lets the file go.
  The dashboard program then reads the file, and it writes the file as it
  does with no logger.
- **The logger takes the file again.** While a dashboard program holds the
  store file, the logger takes no sample. It tries the
  lock four times each second. After the dashboard program stops, the
  logger reads the file of the present day, and it logs again.
- **How long a dashboard waits.** The start of a dashboard waits up to 0.25
  seconds, and then for one write of the file. A dashboard program that gets
  no file within 5 seconds runs with no store file, and its status row reads
  `Another program writes the store file, so this program saves no samples.`
- **What a change loses.** Each change between the two programs loses 0 to 2
  samples. The read of the file also adds a hole at the change, so a chart
  draws a gap of 1 to 3 seconds there. A chart whose columns of dots are wider
  than that time shows no gap. A dashboard that starts and stops makes two
  changes.
- **Two dashboard programs.** A second dashboard program does not wait. It
  runs with no store file at once, as it does with no logger.
- **Two loggers.** A second logger of one store file waits, and it takes
  no sample. It logs after the first one stops.
- **An older release.** A release of floc from before the logger does not
  ask for the file. While a logger runs, it shows the sentence above, and
  it saves no samples. It damages nothing. Stop the logger, or install the
  new release.
- **The stop.** Each of the signals `SIGHUP`, `SIGINT`, `SIGQUIT`, and
  `SIGTERM` makes the logger write the file and return 0. A second signal of
  the same kind ends it at once, and that stop writes nothing.
- **A logger that gets no sample.** The logger reads the moment of its
  newest sample four times each second. After 240 reads in a row with no new
  sample, which is 60 seconds, it writes the file and returns 1. A service
  manager then starts it again. A sleep of the machine does not count, because
  the logger does not read while the machine sleeps.
- **Sleep.** The logger takes no sample while the machine sleeps. It saves a hole
  for that time, as the section [Time with no sample](#time-with-no-sample) states.

The project measured both costs with made-up values of 59 series, on a Mac with 10
cores:

| cost | value |
|---|---|
| memory | 9 MiB after a full day, without the thread that takes the samples. A whole logger took 3.4 MiB after two minutes. |
| writes to the disk | 1,440 writes each day, which are about 27 MiB. |

[ADR 0219](../../../contributor/adr/0219-a-logger-keeps-the-store-file-of-sysinfo-while-no-dashboard-runs.md)
records each rule of the logger, and
[ADR 0234](../../../contributor/adr/0234-a-logger-holds-only-the-samples-that-no-write-saved.md)
records what it holds in its memory.

### Faults of the store file

The program never stops for a fault of the store file. It shows the dashboard,
and the status row holds one of these sentences. The sentence of a write stays
until a later write succeeds. Each other sentence stays for the whole run. The
status row draws a short form of the sentence when the sentence does not fit.

| fault | the sentence of the status row | the short form |
|---|---|---|
| Another program holds the lock. | `Another program writes the store file, so this program saves no samples.` | `No samples saved: file in use.` |
| The program cannot make the folder, or it cannot open the lock file. | `The program cannot write the store file, so it saves no samples.` | `No samples saved: write error.` |
| No option and no variable names a place, and the program finds no default folder. The system is then not Linux or macOS, or the variable `HOME` is not set. | `The program finds no folder for the store file, so it saves no samples.` | `No samples saved: no folder.` |
| The path names a file that is no store file, a folder, a pipe, or a device. | `The store path does not name a store file, so the program saves no samples.` The program changes nothing at the path. | `No samples saved: wrong path.` |
| The system returns an error for the read of the file, for example because the account has no right to read it. | `The program cannot read the store file, so it saves no samples.` The file stays in its place, because it can be a good store file. | `No samples saved: read error.` |
| The file of an older release holds a newer version, the key of another machine, a wrong field, or a cut stream. | `The program cannot read the old store file, so some samples are missing.` The program renames the file to the first free `.bad` name. It still shows the samples of the day files. | `Old store file not read.` |
| The store file holds a fault of the row above, and the program cannot rename it. Each of the five `.bad` names holds a file, or the system refuses the rename. | `The program cannot move the old store file, so it saves no samples.` The file stays in its place. Delete the `.bad` files that you do not need. | `No samples saved: old file.` |
| A part of a day file is damaged. The start or a write finds the damage. | `A part of a day file is damaged, so some samples are missing.` The program copies the damaged file to the first free `.bad` name. It then keeps each sample that it can read in the day file. | `Part of a day file not read.` |
| The program cannot copy the samples of an older release into a day file. | `The program cannot copy the old store file into the day files.` The old file stays, and a chart still shows its samples. The next start tries again. | `Old store file not copied.` |
| A write returned an error, for example because the disk is full. A day file that a later release or another program wrote also takes no samples. | `The last write of the store file returned an error.` The program tries again at the next write, and the sentence leaves after a write that succeeds. The samples wait for one hour at most. | `Store file write error.` |

A file is a store file when it is a gzip stream whose content starts with the
magic number `TBXSTORE`. An empty file holds no fault and no sample.

A store file with a declaration of `store = false` holds no fault, and the
status row says nothing.

The program also writes one line to the standard error when it stops, after it
restores the terminal. The line names the path and the reason. The exit code
does not change.

| fact | the line |
|---|---|
| The run saved no samples because of a fault. | `The program saved no samples, because REASON` |
| The program renamed the old store file. | `The program could not read the old store file PATH, so it moved that file to NEW. REASON` |
| A day file was damaged. | `The program found damage in the day file FILE, and it kept each sample that it could read. It copied the damaged file to NEW.` or `The program found damage in the day file FILE, and it kept each sample that it could read. It could not write a copy of the damaged file.` |
| The program could not copy the samples of an older release. | `The program could not copy the samples of the store file PATH into the day files, so that file stays. The fault is at FILE. REASON` |
| The last write returned an error. | `The last write of the store file PATH returned an error, so the newest samples are lost. REASON` |

The program writes no such line for `--no-store`. It also writes none when
another program holds the lock, because that program saves the samples of the
same machine.
[ADR 0222](../../../contributor/adr/0222-the-program-moves-only-a-damaged-store-file-and-the-exit-names-each-fault-of-the-file.md)
records the rules.

### Format of the store file

A day file is a sequence of gzip streams, and each write adds one. gzip is a
common format of compression, and the command `gzip -dc` reads the whole file. The
file of an older release is one such stream. Each stream holds a record of columns with these
parts, and each number is little-endian:

1. the magic number `TBXSTORE` and the version 1;
2. the key of the machine, which is the HOST of the file name;
3. the name and the count of samples of each series;
4. one time column that all the series share, as differences from the
   moment before;
5. for each series, the place of its moments in the shared column, or its own
   moments, and then its values as the bits of `f64`. A series whose values
   equal the values of an earlier series names that series.

The program writes each value with its exact bits, holes included. A copy of
the files on a second machine of the same name gives the same samples.
[ADR 0185](../../../contributor/adr/0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
states the layout byte by byte.

### Size of the store file

The size of a day file depends on the count of the series and on how often a
value changes. It does not depend on the option `history`. The table gives the size
for a collection of 1 second. The sizes come from a machine of 10 cores with made-up
values and a part of 20 percent for the noise of a real machine.

| what | series | size |
|---|---|---|
| one day file of a full day | 59 | about 7 MB |
| the 8 day files | 59 | about 56 MB |

A dashboard with `history = "1h"` also keeps 8 day files. It adds only the samples of
the time while it runs, so its files are smaller when it does not run all day.

The three series of the load average add about 130 KiB to 140 KiB to the file
of a full day. A made-up day gave 131,139 bytes for the values of macOS, and
138,728 bytes for the values of Linux. The kernel changes the load average each
5 seconds, so 5 samples in a row hold the same values. gzip keeps each repeat
in few bytes. The repeats cost less than 1 percent of the file of a full day.

### Memory of the store

One sample takes 16 bytes. A series keeps its samples in blocks of 1,024
samples, and one block takes 16 KiB. A series takes the blocks that hold its
samples, and at most one block more. The first block can still hold samples
that the series dropped, and the last block can have room for more samples.
A new series reserves no room before its first sample.

| history | collect | samples of one series | blocks of one series |
|---|---|---|---|
| `"1h"`, the default | `"1s"` | 3,601 | 64 KiB to 80 KiB |
| `"1h"`, the default | `"250ms"` | 14,401 | 240 KiB to 256 KiB |
| `"24h"`, the built-in dashboard of floc | `"1s"` | 86,401 | 1.33 MiB to 1.34 MiB |
| `"24h"` | `"250ms"` | 345,601 | 5.28 MiB to 5.30 MiB |

The store holds one series for each signal that a sample writes. A sample
writes each signal except the temperature and the series of each interface. It
writes the temperature of each core only after a query of
`temperature.cores`. It writes two series for each interface that carried a
byte only after a query of `network.rx.interfaces` or `network.tx.interfaces`.
The built-in dashboard of floc asks for both. It then keeps 20 series, two series for
each core, and two series for each such interface on Linux. It keeps 19 series
and the same series of the cores and of the interfaces on macOS, because macOS
gives no pressure. The count is lower on a machine with no swap area. The 20
series hold the three series of the load average, which each sample writes
since
[ADR 0198](../../../contributor/adr/0198-the-data-source-sysinfo-keeps-the-load-average-as-three-series-and-the-built-in-dashboard-draws-no-chart-of-it.md).

On a machine with 8 cores, 3 interfaces that carried a byte, and a swap area
that runs Linux, the store therefore holds 42 series. At a collection of 1
second, the store then takes these blocks:

- 2.6 MiB to 3.3 MiB with the default history of 1 hour;
- about 56 MiB with the history of 24 hours of the built-in dashboard of floc.

The same machine at a collection of 250 milliseconds and a history of 24 hours
takes about 222 MiB. A collection of 1 minute and a history of 24 hours keep
1,441 samples of each series, and the blocks of the 42 series then take
1.3 MiB to 2.0 MiB. A longer history costs more in proportion, so the range
of the option `history` stops at 24 hours.

A machine of 10 cores that runs macOS gave the built-in dashboard of floc 56 series. A
full day of those series took 74 MiB. The three series of the load average
make 59 series on that machine. Each of them takes 1.33 MiB to 1.34 MiB for a
full day, so a full day now takes about 78 MiB. Nobody measured the 59 series. The store fills over the first day after
a start with no store file, so the memory of the program grows over that day.
The footprint at the right end of the status row shows that memory. On that
machine, the program held 14 MiB after a start with no store file. After a
start with a store file of a full day, it held 90 MiB to 200 MiB. The read of
the file uses about 150 MiB for a short time, and the system does not always
take that memory back at once.

## List of the processes

The query `processes` reads no store. Its answer holds one frame, named
`processes`, with one row for each process and these seven columns:

| column | what it holds | the type of the column | unit | width |
|---|---|---|---|---|
| `pid` | The number of the process. | numbers, and an identifier | none | 6 cells |
| `name` | The short name of the program that the process runs. | text | none, weight 3 | none |
| `user` | The name of the effective user of the process. | text | none | none, weight 1 |
| `cpu` | The share of the processor since the list before. That time is 2 seconds by default. A value of 100 is one whole core, as in the program `top`. | numbers | `percent` | 4 cells |
| `lazy` | The share of the processor over the life of the process: the CPU time over the age of the process. A value of 100 is one whole core. The column lifts its busy rows by the column `cpu`. | numbers | `percent` | 5 cells |
| `cputime` | The CPU time that the process used since it started, summed over all cores. | numbers, in whole seconds | `duration` | 9 cells |
| `MemB` | The memory that the process holds in physical memory, in bytes. | numbers | `bytes`, in the short form | 5 cells |

The frame holds no time column, because a row describes a process and not a
moment.

### Rows of the list

- The rows come in the order of the number of each process. A top panel puts
  them in its own order.
- The list holds each process one time. It holds no thread of a process as a row
  of its own.
- On macOS, the data source reads the list of the processes from the kernel with
  its own code. The list gives the number of the effective user and the start of
  each process, also of a process of another user. The column `user` therefore
  shows a name for each process there, such as `root`. Linux also gives the
  number of the user of each process.
- On macOS, a program with no root rights gets no share, no CPU time, and no
  memory of a process of another user. Such a row shows 0 in the columns `cpu`,
  `lazy`, `cputime`, and `MemB`. It comes last in the order of each of these
  columns.
- The data source only reads the processes. It sends no signal to a process, it
  does not end one, and it does not change its priority. The program `id` is the
  one program that the data source starts. The options `--install-logger` and
  `--remove-logger` of the command line start `launchctl` or `systemctl`. No
  dashboard does so.

### Column `pid`

The column `pid` holds numbers, and it is an identifier. A panel writes the
process 1234 as `1234`, and never as `1.2K`. A top panel that states no `sort`
field does not take this column for its order. The field `sort = "pid"` and the
keys of the sort put the largest number first. The page
[Numbers and units](../numbers-and-units.md) states the rules for an identifier.

### Column `user`

- The column holds the name of the effective user of the process. The effective
  user decides the rights of the process. A program with the bit `setuid` runs
  with the user of its file, and not with the user who started it. The column
  then shows that user, for example `root` for `sudo`. The programs `btop` and
  `bottom` show the same user.
- The data source reads the list of the users of the machine at the first
  sample. The list holds no name for some accounts. An example is an account
  whose shell is `false`. A system user of macOS is such an account.
- The data source then asks the operating system for the name of each number
  that the list does not hold. It starts the program `id` for this, one time for
  each number, and it keeps the answer.
- A process whose user has no name at all shows the number of the user, for
  example `241`. A process that has no number of a user shows an empty cell.
- The field `sort = "user"` and the keys of the sort put the names in the order
  from A to Z. The page [The top panel](../panels/top.md) states that order.

### Column `cputime`

- Each number is the CPU time that the process used since it started, in whole
  seconds, summed over all cores. A process that runs on two cores for one
  second adds two seconds. The data source drops the part of a second, as the
  program `ps` does.
- The column states the unit `duration`. A panel writes the form `H:MM:SS`, with
  two digits for the minutes and for the seconds, as in `0:03:07` and
  `12:41:09`. A value of 1000 hours or more shows the whole hours and the letter
  `h`, as in `1234h`. A value above 99999999 hours shows `99999999h`. The page
  [Numbers and units](../numbers-and-units.md#duration) states the rules of the
  unit.
- Each time takes the 9 cells of the column at each refresh, with spaces at its
  left. The column and its header stand at the right, as each column of numbers
  does. The field `left` of a panel still keeps the column at the left.
- The field `sort = "cputime"` and the keys of the sort put the largest CPU
  time first, with the arrow `▼`, as for each column of numbers. A top panel
  that states no `sort` field still takes the column `cpu` for its order. The
  column `cpu` is its first column of numbers that is not an identifier.

### Column `lazy`

- The column holds the CPU time of the process divided by the age of the
  process, in percent. A process that ran on one core for half of its life
  shows `50%`. A process that ran on two cores for its whole life shows `200%`.
  A process with no CPU time shows `0%`.
- The column changes slowly, so a top panel in its order keeps its rows in
  place from one refresh to the next.
- The data source reads the start of each process in whole seconds, and it
  reads the age on the clock of the machine. A process that started in this
  second takes an age of one second.
- The column states the hint `lift_by = "cpu"`. A top panel in the order of
  `lazy` therefore moves each busy process up to the top, by the rule of the
  program btop. The section
  [Lift of the lazy order](../panels/top.md#lift-of-the-lazy-order) states the
  rule. The built-in dashboard of floc puts its processes in this order.

### Column `MemB`

The column holds bytes. It states the unit `bytes` and the short form. A panel
writes the letter of the scale alone, as in `855Mi` and `2.1Gi`. The column
states no scale, so the panel chooses it, and the default is the IEC scale. The
field `scale = "si"` of a panel gives `900M` in place of `858Mi` for 900 million
bytes. The header `MemB` states that the values are bytes.

### Width of each column

- The data source states a width for five columns. A table panel or a top panel
  gives each of them exactly that many cells. The field `widths` of a panel
  replaces a width.
- The columns `name` and `user` share the free room of a panel in the ratio 3
  to 1, by their weights. A panel cuts a name that does not fit, and it ends the
  cut text with a full stop.
- A number of 7 digits in the column `pid` shows `—` in 6 cells. A share above
  999 in the column `cpu` shows `—` in 4 cells.
- The header `lazy` takes four cells of its column, and the cell of the arrow of
  the order takes one more. A share of four digits, such as `1250%`, fits too.
- A table panel or a top panel rounds a number that does not fit the 5 cells of
  the column `MemB`, so `12.3Mi` shows `12Mi`.

### Moment of the list

- The data source takes no sample of the processes for a dashboard that asks
  for no list of the processes.
- The first list reports a share of 0 for each process.
- The data source keeps no list from the past. The list carries the moment of
  its read. A window that does not hold that moment returns the seven columns
  and no row. The panel then shows `no data`.
- The option `processes` selects one of two modes for the list, as the option
  `collect` does for the store. The section [Collector](#collector) states
  both modes.

These rules hold in the mode of an interval, which is the default with 2
seconds:

- A thread of the program takes a list at each interval. The first query of
  `processes` starts that thread, and no query takes a list. A query reads the
  last list, so it waits for no read of the processes.
- The share in the column `cpu` covers one interval, whatever the refresh of the
  dashboard is.
- The first answer of `processes` holds no row, because the thread has taken no
  list yet. The thread takes its first list 250 milliseconds or more after that
  query, on the next whole multiple of the interval on the clock. The list after
  the first list reports the shares.
- The thread keeps its clock while no panel asks, until the program stops. A
  panel inside a collapsed row then finds a list of the last interval when it
  returns.
- A panic ends the thread of the list, as the section [Collector](#collector)
  states for the thread of the store. Each later query of `processes` then
  gives the same error, with the name `thunderbox-processes`. The queries of the
  signals still answer.

These rules hold in the mode `query`:

- A query of `processes` takes the list when the panel asks. It takes no list
  within 250 milliseconds of the list before, so the panels of one refresh share
  one list. Each refresh waits for that read before it shows its answers.
- The share in the column `cpu` covers the time since the query before, which is
  the field `refresh`.

One list of 1,015 processes took 13.6 ms on one machine, through the crate
`sysinfo`. On macOS, the data source reads the list with its own calls to the
kernel. One list there takes about a tenth of that time.

## Rules that no measurement confirms

A fact is INFERRED when it comes from a document or from source code, and nobody
measured it. Only one Mac and one release of macOS ran the rules of macOS. No
Linux machine measured the rules of Linux. You can help with a report in an
issue of the project.

- **The user share and the system share.** Nobody measured the Linux rule, or
  the difference that the steal time makes. Report the first line of
  `/proc/stat` when a chart looks wrong.
- **The layers of the memory.** The cache of Linux is INFERRED from the kernel
  documentation. The macOS rule of the cache is INFERRED, because Apple does not
  publish the formulas. On one Mac, the free memory held between 0.9 GiB and
  1.1 GiB of speculative pages and of pages that stand in no category. Report
  the fields `MemTotal`, `MemFree`, and `MemAvailable` of the file
  `/proc/meminfo` when a layer looks wrong.
- **The parts of the memory in use.** It is INFERRED that `memory.compressed` of
  macOS equals the line Compressed of Activity Monitor. For Linux, report the
  lines `MemTotal`, `MemAvailable`, `AnonPages`, and `Zswap` of
  `/proc/meminfo` when a number looks wrong.
- **The swap traffic and the pressure.** The format of the pressure file comes
  from the kernel documentation. No document lists the fields of `/proc/vmstat`,
  so it is INFERRED that `pswpin` and `pswpout` count pages. It is also INFERRED
  that the counters `swapins` and `swapouts` of macOS count pages. Report the
  first lines of `/proc/pressure/memory`, and the lines `pswpin` and `pswpout`
  of `/proc/vmstat`, when a chart looks wrong.
- **The temperature of a core.** The one machine is a Mac with an M1 Max
  processor. It has 10 cores and 28 sensors, and no label names a core. Its
  sensors `PMU tdie0` to `PMU tdie10` give each core the average. These facts
  are INFERRED:
  - the label `coretemp Core N`, and the file that holds the number of the
    physical core;
  - the names `pACC` and `eACC`;
  - each label of step 2 that starts with `k10temp`, `zenpower`, `cpu_thermal`,
    or `coretemp Package`.

  Report the label of each sensor that your Linux machine holds, and the file
  `topology/core_id` of each core.
- **The type of a core.** The same Mac measured the rule of macOS. The rule of
  Linux comes from the documents and the source code of the kernel.

## A variable of this data source

A variable that states a `query` on this data source takes the name of each
query as its choices. The list ends with `processes`. The data source ignores
the text of the query of the variable.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`, and a table `[source.machine]` of the kind
`sysinfo`.

```toml
[[variable]]
name = "signal"
query = { source = "machine", expr = "any text" }
```

## The load average and the usage of the program

A program that embeds this crate can read the load average of the machine and
the usage of its own process. The section
[Types `UsageReader` and `Usage`](../crates.md#types-usagereader-and-usage)
states the types for that work.

## The longest wait

The data source states no longest wait. thunderbox therefore waits 60 seconds.

## Pages that give the reason

- [Watch this machine](../../tutorials/watch-this-machine.md) reads this data
  source for the first time.
- [Architecture decision record 0038](../../../contributor/adr/0038-a-sysinfo-sample-carries-the-moment-of-the-machine.md)
  states why a sample carries the moment of the machine.
- [Architecture decision record 0047](../../../contributor/adr/0047-the-process-list-of-sysinfo-keeps-no-past.md)
  states why the list of the processes keeps no past.
- [Architecture decision record 0104](../../../contributor/adr/0104-the-temperature-of-a-core-is-its-own-sensor-or-the-average-of-the-processor-sensors.md)
  states why a core takes its own sensor or the average of the processor
  sensors.
- [Architecture decision record 0144](../../../contributor/adr/0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md)
  states why the data source gives the layers of the memory and the swap area
  in bytes.
- [Architecture decision record 0150](../../../contributor/adr/0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md)
  states why the data source gives the user share and the system share of the
  processor.
- [Architecture decision record 0148](../../../contributor/adr/0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md)
  states why one module of the data source holds `unsafe` code for macOS.
- [Architecture decision record 0197](../../../contributor/adr/0197-on-macos-the-process-list-reads-the-kernel-with-its-own-code.md)
  states why the data source reads the processes of macOS with its own code.
  It also states why a second module holds `unsafe` code.
- [Architecture decision record 0083](../../../contributor/adr/0083-a-column-can-hold-identifiers.md)
  states why the number of a process is an identifier.
- [Architecture decision record 0169](../../../contributor/adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
  states why the data source gives one series for each interface, and why the
  sum stays.
- [Architecture decision record 0224](../../../contributor/adr/0224-the-sum-of-the-network-adds-the-rate-of-each-interface-that-two-reads-hold.md)
  states how the data source builds the sum from the rate of each interface.
- [Architecture decision record 0160](../../../contributor/adr/0160-the-data-source-sysinfo-can-state-how-long-it-keeps-its-history.md)
  states why the option `history` states a duration, and why its range stops
  at 24 hours.
