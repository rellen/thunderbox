# Keep the list of the processes still

This guide puts a list of the processes in the lazy order of the program btop.
The rows of that order stay in their places from one refresh to the next. A
process that is busy now still moves up to the top, so you do not miss it.

The built-in dashboard of floc already uses this order. Follow this guide for your own
dashboard file.

## Put the list in the lazy order

1. Declare the data source `sysinfo`, if the dashboard file does not declare it:

   ```toml
   [source.machine]
   kind = "sysinfo"
   history = "24h"
   ```

2. Add a panel of the kind `top` that asks for the query `processes`, with the
   field `sort = "lazy"`:

   ```toml
   [[panel]]
   title = "processes"
   kind = "top"
   sort = "lazy"
   grid = { x = 0, y = 0, w = 24, h = 12 }

   [[panel.target]]
   source = "machine"
   expr = "processes"
   ```

3. Change the field `grid` to the place that the panel needs on your grid.
4. Run the program with your dashboard file:

   ```
   thunderbox my-dashboard.toml
   ```

The column `lazy` holds the share of the processor over the life of each
process. That share changes slowly, so the rows keep their order. The column
`cpu` holds the share since the list before. A process with more than 30
percent there stays at the top. When the first six rows are calm, a process
with more than 10 percent there moves up to the top.

![A top panel in the lazy order. The processes indexer and player stand at the top, above the process compiler.](../../media/lazy.gif)

In the picture, the processes `indexer` and `player` stand above the process
`compiler`. Each of them holds a small share over its life, and a share above
10 percent now. The list of processes is invented, so the picture shows no data
of a real machine.

## Change the limits of the lift

The lift has two limits, `high` and `low`. The panel takes 30 and 10, the
limits of btop, when it states no limit. To move fewer processes up, raise the
limits with the field `lift`:

```toml
[[panel]]
title = "processes"
kind = "top"
sort = "lazy"
lift = { high = 50, low = 25 }
grid = { x = 0, y = 0, w = 24, h = 12 }

[[panel.target]]
source = "machine"
expr = "processes"
```

- A row at the top of the list stays there while its share now is above
  `high`.
- A row of the first six rows can be above `high`. A later row then moves up
  only when its share now is above the largest share of those six rows.
- When the first six rows are calm, a later row moves up when its share now is
  above `low`.
- The panel moves eleven rows at most.

A limit that the field does not state keeps the value of btop. Each limit must
be a number of 0 or more. The program writes an error for a negative limit,
and for the field `lift` on a panel that is not a top panel.

## Return to the order of the share now

Press `Tab` until the cyan border reaches the panel, and then press `,`. The
rows go in order by the column `cpu`, which moves at each refresh. The guide
[Sort the processes by memory](sort-the-processes-by-memory.md) states the keys
of the sort.

The key `i` reverses the lazy order, so the process with the smallest share
over its life comes first. A reversed list moves no busy process up to the
top, as in btop. Press `i` again for the lazy order with its lift.

## Pages for the facts and the reasons

- [The top panel](../reference/panels/top.md#lift-of-the-lazy-order) states
  each step of the lift and the field `lift`.
- [The data source sysinfo](../reference/data-sources/sysinfo.md#list-of-the-processes)
  states the column `lazy`.
- [Architecture decision record 0195](../../contributor/adr/0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md)
  records why the list takes this order, and it credits btop.
