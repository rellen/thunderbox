# Show one row of small charts for each core

This guide adds a grid panel to a dashboard file. The panel draws one cell for
each core of this machine. A cell holds the name of the core, a small chart of
its load, the load, a small chart of its temperature, and the temperature.
The built-in dashboard of the program holds the same panel, so the command
`cargo run -p thunderbox` shows it with no file.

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
   gradient = true
   flex = 3
   [[panel.part]]
   kind = "value"
   target = "load"
   unit = "percent"
   decimals = 0
   min = 0.0
   max = 100.0
   gradient = true
   [[panel.part]]
   kind = "chart"
   target = "heat"
   min = 40.0
   max = 100.0
   gradient = true
   flex = 1
   min_width = 0
   [[panel.part]]
   kind = "value"
   target = "heat"
   unit = "celsius"
   min = 40.0
   max = 100.0
   gradient = true
   ```

   The repository holds the same file as `dashboards/grid.toml`.

2. Run the program with the file:

   ```
   thunderbox grid.toml
   ```

The panel shows one cell for each core. A cell holds these parts, in this
order:

1. The label `C0`, `C1`, and so on. The pattern `C{{core}}` builds the text.
2. A chart of the load of the core. The chart is green for a low load, yellow
   for a middle load, and red for a high load.
3. The load, as a whole number with the sign `%`, in the same colour.
4. A chart of the temperature of the core, in a colour that follows the
   temperature.
5. The temperature, as in `49°C`, in the same colour.

![The panel core charts holds ten cells in two columns. Each cell shows the name of a core, a chart and the load in percent, and a chart and the temperature in degrees Celsius. Each number is green, yellow, or red. Each chart changes colour along its length, because each character takes the colour of its own value.](../../media/grid.gif)

Look at one cell of the picture. Each cell holds the five parts in the order of the list above. A chart shows green, yellow, and red where its own values reach those bands. The number beside it shows the colour of the newest value. The picture shows the test data of this project, so its numbers are not the numbers of your machine. The grid takes two columns, because ten cells do not fit in the seven rows of the panel.

## How the panel joins the two queries

The two targets of the panel carry the names `load` and `heat`. A part names
the target that it reads, so the chart and the value of the load read `load`.
The query `cpu.cores` and the query `temperature.cores` both give one series for
each core, with the label `core`. The field `by = "core"` tells the panel to make
one cell for each value of that label.

## Colour a part by its number

Each chart and each value of the file above states `gradient = true`. A part
that states a gradient takes the colour of the gradient at its last number. A
chart takes the colour of the gradient at the value of each character, so a
past peak shows its colour. The keys `min` and `max` give
the range. The load runs from 0 to 100 percent, and the temperature runs from 40
to 100 degrees.

1. Replace `gradient = true` with a table to choose the colours. Write the table
   after the plain keys of the part:

   ```toml
   [panel.part.gradient]
   colors = ["cyan", "white"]
   levels = [60.0]
   ```

2. Remove each `[[panel.part.threshold]]` table of that part. A part states a
   gradient or a threshold, and not both.

A part that states `gradient` and no `min` and `max` takes the smallest and the
largest last number of all the cells. The colours then move with the data, so
state both keys. The page
[Colour a number by its value](colour-a-number-by-its-value.md) states the
rules of a gradient.

## Choose the count of columns

The panel takes the fewest columns that show every core. Each cell is then as
wide as the panel allows. The panel adds a column only when the rows cannot hold every cell.
A panel of 4 rows inside the border and 8 cores gives 2 columns. A panel of 2
rows and 8 cores gives 4 columns.

## Fill the panel by columns

1. Change the field `order` to `"columns"`.

The panel now uses every row of the panel before it starts the next column. A
panel of 4 rows inside the border and 8 cores gives two columns. The first
column holds `C0` to `C3`, and the second column holds `C4` to `C7`. The order
`"rows"` gives the same two columns, with `C0 C1` in the first row.

## Set limits for the columns and the rows

1. Add the fields `columns` and `rows` after the field `by`:

   ```toml
   columns = { min = 1, max = 4 }
   rows = { max = 6 }
   ```

The panel uses 4 columns at the most, and 6 rows at the most. A number states an
exact count, as in `columns = 2`. The panel draws a note in its last row when
the limits leave no room for a core.

## Give the parts a width or a flex

A chart takes `flex = 1`, and the charts share the room that stays. A part can
state a fixed width, or a share of that room:

1. Add the key `flex = 2` to the chart of the load.
2. Add the key `width = 6` to the label.

The chart of the load now takes twice the room of the chart of the temperature.
The label takes exactly 6 cells.

## Let a chart shrink to nothing

A flex part takes 4 cells at the least. A chart of the temperature can be a flat
line, because a machine can report one temperature for every core. You can let
that chart leave its room to the other chart:

1. Add the key `min_width = 0` to the chart of the temperature.
2. Add the key `flex = 3` to the chart of the load.

The file of step 1 in this guide holds both keys. The chart of the load now takes
three quarters of the room of the two charts. A cell that is too narrow for both
charts draws the chart of the temperature at the width 0, which means that it
draws nothing. The chart of the load keeps its room. The cell drops the chart of
the load only when the label, the values, and that chart do not fit. The section
[The smallest width of a part](../reference/panels/grid.md#the-smallest-width-of-a-part)
states the order.

## Draw a bar in place of a chart

A part of the kind `bar` draws the last number of a series as a bar of one row.
The built-in panel `cores` is a grid of bars. You can write such a panel in a
dashboard file:

1. Add this panel to the dashboard file of step 1. It stands under the panel
   `core charts`.

   ```toml
   [[panel]]
   title = "cores"
   kind = "grid"
   by = "core"
   order = "columns"
   columns = { max = 3 }
   grid = { x = 0, y = 6, w = 12, h = 6 }

   [[panel.target]]
   name = "load"
   source = "machine"
   expr = "cpu.cores"

   [[panel.part]]
   kind = "label"
   text = "C{{core}}"
   [[panel.part]]
   kind = "bar"
   target = "load"
   min = 0.0
   max = 100.0
   gradient = true
   [[panel.part]]
   kind = "value"
   target = "load"
   unit = "percent"
   decimals = 0
   min = 0.0
   max = 100.0
   gradient = true
   ```

The panel shows one cell for each core. A cell holds the label, a bar that is
green for a low load and red for a high load, and the load. The order
`"columns"` fills a column from the top before it starts the next column. A
panel of 5 rows inside the border and 10 cores gives two columns. The first
column holds `C0` to `C4`, and the second column holds `C5` to `C9`. The field
`columns = { max = 3 }` lets the panel take a third column for a machine of
more cores.

A bar takes the form `"full"` in the example. The key `bar` selects another
form, as in `bar = "half"`. The page
[Grid panel](../reference/panels/grid.md#bar) states the keys of a bar.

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
