# Name each series

This guide gives each series of a panel a short name. A panel shows that name in
its legend, beside a bar, or above a number. The name comes from a pattern,
which reads the labels of the series. A label is a pair of a name and a value
that a data source attaches to a series.

Two more sections hold tasks for a time series panel with little room:

- [Show the names in the top border](#show-the-names-in-the-top-border).
- [Give each name a shorter form](#give-each-name-a-shorter-form).

## Write a pattern

1. Find the label that separates one series from another. The table below
   names that label for each data source.
2. Add the field `legend` to the target.
3. In that field, write the name of the label between two pairs of brace
   brackets:

   ```toml
   [[panel.target]]
   source = "machine"
   expr = "cpu.cores"
   legend = "core {{core}}"
   ```

4. Run the program with your dashboard file.

This target shows the names `core 0`, `core 1`, and one name for each other core
of the machine.

| data source | the query | the pattern |
|---|---|---|
| `sysinfo` | `cpu.cores` | `core {{core}}`, or `{{core_type}}{{core}}` for a name such as `P0` |
| `testdata` | any signal, with the option `series` above 1 | `series {{series}}` |
| `prometheus` | a query that keeps the label `instance` | `{{instance}}` |

## Use the name of the column

1. Write the reserved word `{{__name__}}` in the pattern:

   ```toml
   [[panel.target]]
   source = "prom"
   expr = "up"
   legend = "{{__name__}} on {{job}}"
   ```

A data source returns each series as a column of numbers, and each column has
a name. The reserved word reads that name. A metric is a measurement that a
Prometheus server collects and names. The data source `prometheus` puts the
name of the metric in the name of the column. This target therefore shows
names such as `up on prometheus`.

A query such as `rate(x[5m])` or `sum by (instance) (up)` drops the name of the
metric. The column then takes the text of the query as its name, and
`{{__name__}}` gives one name to every series of that query. Write the name of a
label for such a query.

The data source `testdata` gives every column the text of the query as its name.
Write `{{series}}` for that data source.

## Show the names in the top border

A short panel has no room for the box of a legend. It can write its legend in
its top border.

1. Find the panel of the kind `timeseries` in your dashboard file.
2. Add the line `legend = "border"` to the table `[[panel]]`.
3. In each table `[[panel.target]]`, write a name in the field `legend`. That
   field is the pattern of the section [Write a pattern](#write-a-pattern).
4. Run the program with your dashboard file.

This dashboard file reads the network cards of the machine:

```toml
title = "network"
refresh = "1s"

[source.machine]
kind = "sysinfo"
history = "24h"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
legend = "border"
grid = { x = 0, y = 0, w = 12, h = 6 }

[[panel.target]]
source = "machine"
expr = "network.rx"
legend = "in"

[[panel.target]]
source = "machine"
expr = "network.tx"
legend = "out"
below = true
```

The top border of the panel then ends with a text such as
`■in   1.2Mi/s ■out    40Ki/s╮`. Each mark `■` has the colour of its series, and
each number is the newest value of that series.

- A border that is too narrow for the values shows the names alone, and then it
  shows no legend. Make the panel wider, or give each name a shorter form, as the
  next section shows.
- To make each value narrower, add the line `legend_decimals = 0` to the table
  `[[panel]]`. The legend then writes whole numbers, such as `9Ki/s`. The labels
  of the axis keep their decimal places.
- To remove the legend, write the line `legend = "none"` in the table
  `[[panel]]`.

The section [Field `legend`](../reference/panels/timeseries.md#field-legend)
states each rule.

## Give each name a shorter form

A narrow panel has little room in its top border. Each target can state
shorter forms of its name, and the legend takes them before it drops the
values or the names.

1. Find each table `[[panel.target]]` of the panel.
2. Replace the text of the field `legend` with a list. Start the list with the
   name, and then write each shorter form. Each form must take fewer cells than
   the form before it:

   ```toml
   [[panel.target]]
   source = "machine"
   expr = "network.rx"
   legend = ["in", "▼"]

   [[panel.target]]
   source = "machine"
   expr = "network.tx"
   legend = ["out", "▲"]
   below = true
   ```

3. Run the program with your dashboard file.

The legend now takes the first form that fits the border. It tries the forms
with the values first, such as `■▼   1.2Mi/s ■▲    40Ki/s`. It then tries the
forms with no values, such as `■▼ ■▲`.

A list can hold more than two forms, as `["system", "sys", "s"]`, and each form
can be a pattern. The section
[Shorter names](../reference/legend-patterns.md#shorter-names) states each rule.

## Pages for the facts and the reasons

- [Legend patterns](../reference/legend-patterns.md) states the whole form of a
  pattern, and the rules of a list of shorter names.
- [Time series panel](../reference/panels/timeseries.md#field-legend) states
  each rule of the legend in the top border.
- [The data sources](../reference/data-sources/README.md) states the labels of
  each data source.
