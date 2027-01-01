# Sort the processes by memory

This guide puts the list of the processes in order by another column while the
program runs. The list then shows the process that holds the most memory
first. The same keys work on each table panel and on each top panel.

## Put the process with the most memory first

1. Run the program:

   ```
   floc
   ```

2. Press `Tab` until the cyan border reaches the panel `processes`. The status
   row then ends with `,.i sort`.
3. Press `.` two times.

The first `.` puts the rows in order by `cputime`, so the process that used the
most CPU time comes first. The second `.` puts the rows in order by `MemB`, so
the process that holds the most memory comes first. The
header `MemB` then carries a line and the arrow `▼`.

In a dashboard file of your own, the columns or the first order can differ.
Press `.` until the arrow stands beside `MemB`.

![The panel processes over invented processes. The key Tab selects the panel, and the status row ends with ,.i sort. The key . moves the arrow from lazy to cputime and then to MemB. The key i turns the arrow of MemB to the other direction, and the key , moves it back to cputime and to lazy.](../../media/sort.gif)

In the picture, the arrow moves to each header in turn, and no header moves.
The key `i` then puts the process with the least memory first, and the arrow
beside `MemB` points up.
The list of processes is invented, so the picture shows no data of a real
machine.

## Put the process with the least memory first

1. Put the rows in order by `MemB`, as the steps above show.
2. Press `i`.

The key `i` reverses the order of the column, so the smallest number comes
first. The arrow beside the header then points the other way. Press `i` again
for the largest number first. A key of the sort that selects another column
starts that column in its own direction. A reversed list moves no busy
process up to the top.

## Return to the share of the processor

1. Press `,` two times.

The rows return to the lazy order of the column `lazy`. That order puts the
process with the largest share over its life first. It also moves each busy
process up to the top. The guide
[Keep the list of the processes still](keep-the-list-of-the-processes-still.md)
states that order. Press `,` one more time for the order by `cpu`, which is the
share since the list before. The keys `<` and `>` do the same as `,`
and `.`, so a key with the shift key also works.

This count holds for floc. In a dashboard file of your own, press `,` until the
arrow stands beside `lazy`.

## Read the order of each column

- A column of numbers puts the largest number first. The columns `pid`, `cpu`,
  `lazy`, `cputime`, and `MemB` are such columns. The column `cputime` holds seconds,
  and the panel writes them in the form `H:MM:SS`.
- A column of text puts its text in the order from A to Z. The columns `name` and
  `user` are such columns, and a capital letter comes before each small letter.
- The arrow `▼` marks the largest value first, and the arrow `▲` marks text in
  the order from A to Z. In the reverse order of the key `i`, each arrow
  points the other way.

After the last column, the key `.` returns to the first column. The thresholds
of the panel still colour the columns `lazy` and `cpu`. The built-in
dashboard of floc states `sort = "lazy"`, and the thresholds belong to the column of
that field. Its field `threshold_columns = ["cpu"]` gives them to the column
`cpu` too.

## Keep the order for the next start

The program keeps the order in memory until it stops. The keys `0` and `r`
keep the order. To start each time in the order by memory, write your own
dashboard file. The guide [Show the busiest processes](show-the-busiest-processes.md#put-the-process-with-the-most-memory-first)
states the field `sort = "MemB"`.

## Limit the columns that the keys select

Add the field `sortable` to the panel. It names the headers of the columns that
the keys select:

```toml
[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
sortable = ["cpu", "MemB"]
grid = { x = 0, y = 0, w = 24, h = 12 }

[[panel.target]]
source = "machine"
expr = "processes"
```

The keys then move between `cpu` and `MemB` alone. The field `sortable = []`
turns the keys off for the panel.

## Pages for the facts and the reasons

- [The top panel](../reference/panels/top.md#keys-of-the-sort) states the keys,
  the arrow, and the field `sortable`.
- [The table panel](../reference/panels/table.md#keys-of-the-sort) states the
  order of the data, which a table panel also holds.
- [The command line](../reference/command-line.md#rules-of-the-keys-of-the-sort)
  states each key of the program.
