# Show one row of small charts for each core

This guide adds a grid panel to a dashboard file. The panel draws one cell for
each core of this machine. A cell holds the name of the core, a small chart of
its load, the load, a small chart of its temperature, and the temperature.

## Add the panel

1. Write this dashboard file. It declares the data source `sysinfo`, and it
   holds one grid panel:

   ```toml
   title = "cores"
   refresh = "1s"

   [source.machine]
   kind = "sysinfo"

   [[panel]]
   title = "core charts"
   kind = "grid"
   order = "rows"
   by = "core"
   grid = { x = 0, y = 0, w = 24, h = 6 }

   [[panel.target]]
   name = "load"
   source = "machine"
   expr = "cpu.cores"
   [[panel.target]]
   name = "heat"
   source = "machine"
   expr = "temperature.cores"

   [[panel.part]]
   kind = "label"
   text = "C{{core}}"
   [[panel.part]]
   kind = "chart"
   target = "load"
   min = 0.0
   max = 100.0
   [[panel.part.threshold]]
   value = 60.0
   color = "warning"
   [[panel.part.threshold]]
   value = 85.0
   color = "critical"
   [[panel.part]]
   kind = "value"
   target = "load"
   unit = "percent"
   decimals = 0
   [[panel.part]]
   kind = "chart"
   target = "heat"
   min = 30.0
   max = 100.0
   [[panel.part]]
   kind = "value"
   target = "heat"
   unit = "celsius"
   ```

   The repository holds the same file as `dashboards/grid.toml`.

2. Run the program with the file:

   ```
   thunderbox grid.toml
   ```

The panel shows one cell for each core. A cell holds these parts, in this
order:

1. The label `C0`, `C1`, and so on. The pattern `C{{core}}` builds the text.
2. A chart of the load of the core. The chart is red when the load is 85 or
   more, and yellow when the load is 60 or more.
3. The load, as a whole number with the sign `%`.
4. A chart of the temperature of the core.
5. The temperature, as in `49°C`.

## How the panel joins the two queries

The two targets of the panel carry the names `load` and `heat`. A part names
the target that it reads, so the chart and the value of the load read `load`.
The query `cpu.cores` and the query `temperature.cores` both give one series for
each core, with the label `core`. The field `by = "core"` tells the panel to make
one cell for each value of that label.

## Fill the panel by columns

1. Change the field `order` to `"columns"`.

The panel now uses every row of the panel before it starts the next column. A
panel of 4 rows inside the border and 8 cores gives two columns. The first
column holds `C0` to `C3`, and the second column holds `C4` to `C7`.

## Set the count of columns

1. Add the field `columns` after the field `by`:

   ```toml
   columns = 2
   ```

The panel uses 2 columns when they fit. It uses fewer columns when 2 columns do
not fit.

## A machine that has no temperature sensor

The data source `sysinfo` reads the sensors of the machine. A core that has no
sensor takes the average of the sensors of the processor. A machine that has
none of these sensors shows `—` in place of a temperature. The page
[The data source sysinfo](../reference/data-sources/sysinfo.md#the-temperature-of-a-core)
states the rule.

To try the panel with no data of the machine, change the data source:

1. Change the field `kind` of `[source.machine]` to `"testdata"`.
2. Add the field `series = 8` to that table. One series stands for one core.
3. Change the query `cpu.cores` to `temperature.cores`. The data source
   `testdata` holds no query `cpu.cores`.

The panel then shows invented numbers. Both charts show a temperature.

[The grid panel](../reference/panels/grid.md) states every field and every rule
of the panel.
