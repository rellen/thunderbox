# Testdata data source

The data source `testdata` makes values of its own. It needs no server, and it
reads nothing of the machine. Most pictures of this project show the values of
this data source.

The example below is a part of a dashboard file, and it does not load alone.
The file also needs a `title`.

```toml
[source.test]
kind = "testdata"
series = 3
```

The data source has two properties:

- The data does not change between two runs. One window and one seed always
  give the same values.
- Each value of a query depends on its own moment alone. The query `processes` is
  the exception, because it reads the end of the window. A wider panel therefore
  shows the same shape at a higher resolution. The same moment keeps its value
  while the window moves.

## Options

| option | type | default | what it states |
|---|---|---|---|
| `seed` | whole number, 0 or more | `195939070` | A number that selects one set of signals. Two data sources that have a different seed make a different signal. |
| `series` | whole number from 0 to 1000 | `1` | The number of series that one query returns. The data source raises 0 to 1. |
| `efficiency_cores` | whole number, 0 or more | none | The count of the efficiency cores of the queries `cpu.cores` and `temperature.cores`. These cores come first, and each other core is a performance core. With no option, the cores have no known type. |

- The data source ignores the field `url`.
- Any other field gives the error
  `The dashboard is not correct. a testdata source has no option "NAME"; it takes seed, series, and efficiency_cores`.
- A value that is not a whole number of 0 or more gives the error
  `The dashboard is not correct. the NAME of a testdata source must be a whole number that is 0 or more`.
- A `series` above 1000 gives the error
  `The dashboard is not correct. the series of a testdata source must be 1000 or less`.
- The program writes each of these errors under the line
  `The program cannot make the data sources of the dashboard.`

## Queries

The `expr` field of a target holds the name of one query. The data source
ignores the spaces around the name.

| query | what it returns |
|---|---|
| `random_walk` | A signal that moves slowly between 0 and 100. Each series moves in its own way. |
| `sine` | A smooth wave between 5 and 95. One period lasts 30 seconds. Each series starts at a different point of the wave. |
| `ramp` | A straight rise from 0 to 100 in each period of 60 seconds. The value falls to 0 at the start of the next period. The periods follow the clock, and not the window. |
| `gappy` | A signal that moves slowly between 0 and 100, with a hole of 10 seconds in each minute. The hole covers the seconds from 30 to 40 of each minute of the clock. |
| `cpu.cores` | A load that moves slowly between 0 and 100 percent. Each series moves in its own way, and it stands for one core. The series have the label `core`, as the series of the sysinfo query `cpu.cores` have. |
| `cpu.user` | A share of the processor that user code takes. It moves slowly between 5 and 65 percent. |
| `cpu.system` | A share of the processor that system code takes. It moves slowly between 2 and 27 percent, and it does not follow `cpu.user`. The sum of the two shares stays between 7 and 92 percent, so a stacked chart of the two stays inside 0 to 100. |
| `temperature.cores` | A temperature that moves slowly between 35 and 95 degrees Celsius. Each series moves in its own way, and it stands for one core. |
| `memory.bytes` | The memory in use of an invented machine that has 16 Gi of memory. It moves slowly between 30 and 65 percent of the total. The section [The queries of the memory](#the-queries-of-the-memory) states the rules. |
| `memory.cache` | The cache of the same machine. It moves slowly between 10 and 30 percent of the total. |
| `memory.free` | The free memory of the same machine. It is what `memory.bytes` and `memory.cache` leave of the total. |
| `memory.apps` | The memory of programs of the same machine. It is a part of `memory.bytes`, and it moves slowly between 45 and 65 percent of that memory. |
| `memory.wired` | The wired memory of the same machine. It is what `memory.apps` and `memory.compressed` leave of `memory.bytes`. |
| `memory.compressed` | The compressed memory of the same machine. It is a part of `memory.bytes`, and it moves slowly between 3 and 15 percent of that memory. |
| `swap.bytes` | The swap area in use of an invented machine that has 4 Gi of swap. It moves slowly between 5 and 55 percent of the swap total. |
| `swap.in` | The bytes in each second that move into memory from the swap area. It rests at 0 for long stretches, and it rises in bursts to 20 Mi each second. |
| `swap.out` | The bytes in each second that move out of memory into the swap area. It follows the same rule as `swap.in`, with its own bursts. |
| `memory.pressure` | The share of time in which a task waits for memory. It rests at 0, and it rises in bursts to 30 percent. |
| `network.rx` | The bytes that an invented machine received in each second. It is the sum of the three interfaces of `network.rx.interfaces` at each point. |
| `network.tx` | The bytes that the same machine sent in each second. It is the sum of the three interfaces of `network.tx.interfaces` at each point. |
| `network.rx.interfaces` | The bytes that each of three invented interfaces received in each second: `eth0`, `tun0`, and `wlan0`. The section [The queries of the network](#the-queries-of-the-network) states the rules. |
| `network.tx.interfaces` | The bytes that each of the same three interfaces sent in each second. |
| `processes` | A list of 12 invented processes. The section [List of the processes](#list-of-the-processes) states the list. |

A query of another name gives this error in the panel:

```
The data source returned an error. The data source testdata knows no query "NAME". The known queries are random_walk, sine, ramp, gappy, cpu.cores, cpu.user, cpu.system, temperature.cores, memory.bytes, memory.cache, memory.free, memory.apps, memory.wired, memory.compressed, swap.bytes, swap.in, swap.out, memory.pressure, network.rx, network.tx, network.rx.interfaces, network.tx.interfaces, and processes.
```

## Answer of a signal

A frame is a table of columns, and each column holds one value for each row.
Each query except `processes` is a signal. The answer of a signal holds one
frame:

- The name of the frame is the text of the query.
- The first column holds the time of each point, and its name is `time`.
- The frame holds one column for each series. The `series` option sets the
  number of series.
- The name of each such column is the text of the query. Every series of one
  answer therefore carries the same name.
- Each such column carries the label `series`. The label holds `0` for the first
  series, `1` for the second series, and so on. Write `{{series}}` in the
  `legend` field to give each series a different name. The page
  [Legend patterns](../legend-patterns.md) states the rule.
- Each such column carries the unit `percent` and the range 0 to 100.
- The queries `cpu.cores` and `temperature.cores` are the exceptions. Each of
  their columns carries the label `core` in place of the label `series`. The
  label holds `0` for the first core and `1` for the second core, as in the data
  source `sysinfo`. Write `{{core}}` in the `legend` field of such a query. The
  query `temperature.cores` has the unit `celsius`.
- Each column of `cpu.cores` and of `temperature.cores` also carries the label
  `core_type`, as in the data source `sysinfo`. The label holds `E` for an
  efficiency core, `P` for a performance core, and `C` with no option
  `efficiency_cores`.
- The queries of the memory and of the network are exceptions too. The sections
  [The queries of the memory](#the-queries-of-the-memory) and
  [The queries of the network](#the-queries-of-the-network) state their columns.
- The answer holds exactly the point limit of the panel. The window is divided
  into steps of one width: the width of the window divided by the point limit.
  The steps count from the Unix epoch, and they do not move with the window.
  Each point stands on the first moment of one step, so the same moment keeps
  its time and its value while the window moves. The first point is never before
  the start of the window.
- A window has no such steps in three cases: it is not wider than 0, its width
  does not fit in a 64-bit whole number of milliseconds, or its step is shorter
  than one millisecond. The points then stand at an even distance apart, from the start of
  the window.

## The queries of the memory

The ten queries of the memory have the names, the units, and the limits of the
queries of the data source `sysinfo`. A panel that reads them from `sysinfo`
can read them from this data source instead. The picture then shows nothing of
the machine that draws it.

| query | unit | the largest value that its column declares |
|---|---|---|
| `memory.bytes`, `memory.cache`, `memory.free`, `memory.apps`, `memory.wired`, `memory.compressed` | `bytes` | 16 Gi, the total memory |
| `swap.bytes` | `bytes` | 4 Gi, the swap total |
| `swap.in`, `swap.out` | `bytes/s` | none |
| `memory.pressure` | `percent` | 100 |

- Every column declares 0 as its smallest value.
- The three layers add up to 16 Gi at each point, and each layer holds whole
  bytes. The free memory is never 0, because the memory in use and the cache
  together stay under 95 percent of the total.
- The three parts `memory.apps`, `memory.wired`, and `memory.compressed` add up
  to `memory.bytes` at each point. Each part holds whole bytes, and no part is
  0. The share of each part moves with a series of numbers of its own. The
  bands of a stacked chart then keep no fixed ratio.
- Each query of the memory returns one series with no label, whatever the option
  `series` states. The queries of the data source `sysinfo` do the same.
- The values depend on the seed, as the other signals do. Two data sources with
  one seed give the same values.
- The invented numbers hold no data of a machine.
- The data source `sysinfo` answers an empty series for `memory.pressure` on a
  system that is not Linux. On a system that is neither Linux nor macOS, it
  answers an empty series for `swap.in`, `swap.out`, `memory.apps`,
  `memory.wired`, and `memory.compressed` too. This data source always
  answers numbers, so a scene can draw those charts on every system.

## The queries of the network

The four queries of the network have the names, the unit, and the label of the
queries of the data source `sysinfo`. A panel that reads them from `sysinfo`
can read them from this data source instead. A scene can then show a panel of
groups with no data of the machine that draws it.

- `network.rx.interfaces` and `network.tx.interfaces` return three series:
  `eth0`, `tun0`, and `wlan0`, in that order. Each column takes the name of its
  interface, and it carries the label `interface` with the same name. The
  names are common names of interfaces, and no machine gave them.
- `network.rx` and `network.tx` return one series with no label. At each point,
  its value is the sum of the three interfaces.
- Each column carries the unit `bytes/s`, the smallest value 0, and no largest
  value.
- The interface `eth0` receives up to 2 Mi each second, `wlan0` up to 512 Ki,
  and `tun0` up to 128 Ki. Each interface sends a quarter of that rate at most.
  Each rate moves slowly in its own way, and it holds whole bytes. The sum is
  therefore exact.
- Each query of the network returns the same series, whatever the option
  `series` states.

A time series panel that states `group_by = "interface"` draws one interface at
a time. The page
[Show one network interface at a time](../../how-to/show-one-network-interface-at-a-time.md)
holds such a panel.

## List of the processes

The query `processes` returns one frame, named `processes`. The frame has the
shape of the list of the data source `sysinfo`, so a top panel can draw it.

| column | what it holds | the type of the column | unit | width |
|---|---|---|---|---|
| `pid` | An invented number of the process. | numbers, and an identifier | none | 6 cells |
| `name` | The name of the process. | text | none, weight 3 | none |
| `user` | An invented name of the user who owns the process. | text | none | none, weight 1 |
| `cpu` | A share of the processor that moves slowly. | numbers | `percent` | 4 cells |
| `lazy` | The share of the processor over the life of the process. The column lifts its busy rows by the column `cpu`, as in the list of the data source `sysinfo`. | numbers | `percent` | 5 cells |
| `cputime` | An invented CPU time that grows during the day. | numbers, in whole seconds | `duration` | 9 cells |
| `MemB` | An amount of memory that moves slowly, in bytes. | numbers | `bytes`, in the short form | 5 cells |

The list holds these processes, in this order:

| `name` | `pid` | `user` | the largest share of the processor | the mean memory | the age at the start of the day |
|---|---|---|---|---|---|
| `init` | `1` | `root` | 2 | 12 million bytes | 30 days |
| `shell` | `212` | `guest` | 4 | 6 million bytes | 1 day |
| `editor` | `423` | `build` | 25 | 180 million bytes | 8 hours |
| `compiler` | `634` | `build` | 190 | 900 million bytes | 2 days |
| `browser` | `845` | `guest` | 60 | 2100 million bytes | 14 days |
| `database` | `1056` | `daemon` | 45 | 1400 million bytes | 100 days |
| `server` | `1267` | `web` | 35 | 350 million bytes | 10 days |
| `indexer` | `1478` | `daemon` | 80 | 260 million bytes | 30 days |
| `backup` | `1689` | `root` | 30 | 120 million bytes | 2 hours |
| `logger` | `1900` | `daemon` | 6 | 40 million bytes | 30 days |
| `player` | `2111` | `guest` | 15 | 210 million bytes | 10 minutes |
| `terminal` | `2322` | `guest` | 8 | 90 million bytes | 2 minutes |

- The names of the users come from a fixed list of five invented names. The
  list is `root`, `daemon`, `build`, `web`, and `guest`. The column shows no
  name of a person or of this machine.
- A share of 100 is one whole core. The process `compiler` therefore reaches
  almost two cores.
- The column `cputime` has the unit `duration` and the width of the list of
  the data source `sysinfo`. A panel writes it in the form `H:MM:SS`, as in
  `0:03:07`. The column holds whole seconds, and it drops the part of a second.
  Each process starts the day with an invented CPU time, and
  it adds half of its largest share of the processor. The CPU time returns to
  its start at the end of the day of the invented machine. The process
  `database` shows more than 1000 hours, as in `1027h`.
- The column `lazy` is the CPU time of the process over its age, in percent.
  The age of each process grows with the day, as the CPU time does. The
  process `compiler` holds about 90 percent over its life. The process
  `indexer` is old, and it used little CPU time in its life, so it holds about
  1 percent. Its share now reaches 80 percent, so the lift of the lazy order
  moves it up to the top at some moments. The section
  [Lift of the lazy order](../panels/top.md#lift-of-the-lazy-order) states the
  rule.
- The column `MemB` holds bytes in the short form, as in the list of the data
  source `sysinfo`. A panel writes the letter of the scale alone, as in `855Mi`.
  The column states no scale, so the panel chooses it.
- The memory of each process moves between 0.8 and 1.2 times its mean.
- Each value depends on the seed and on the end of the window alone. A window
  in the past therefore shows the list of that moment.

## A variable of this data source

The data source offers no choice to a variable. A variable that states a
`query` on this data source holds no choice. The status row then writes this
sentence:

```
The variable "NAME" has no choice. The data source "SOURCE" returns no choice for a variable.
```

Give such a variable fixed `options` instead. The dashboard
`dashboards/variables.toml` holds an example.

## The longest wait

The data source states no longest wait. thunderbox therefore waits 60 seconds.

## Pages that give the reason

- [Architecture decision record 0144](../../../contributor/adr/0144-the-data-sources-give-the-categories-of-the-memory-for-each-system.md)
  states why the queries of the memory exist.
- [Architecture decision record 0169](../../../contributor/adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
  states why the queries of the network exist.
- [Write your first dashboard](../../tutorials/write-your-first-dashboard.md)
  reads this data source.
- [How thunderbox works](../../explanation/how-thunderbox-works.md) explains a
  frame.
