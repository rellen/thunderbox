# Colour a number by its value

This guide gives a panel of numbers a gradient. A gradient is a list of
colours, from the colour of a low value to the colour of a high value. The
panel then draws the digits of each number, or the bar of each number, in the
colour of its value. The unit takes the colour of plain text, unless you state
the field `unit_color`.

## Use the default gradient

1. Find the panel in your dashboard file. The kind of the panel must be `stat`,
   `gauge`, `bargauge`, `table`, or `top`.
2. Add the field `gradient = true` to the panel.
3. Add the fields `min` and `max`. The gradient divides the range between
   them, so two fixed ends keep each colour at one place.
4. Remove each `[[panel.threshold]]` table of the panel. One rule decides the
   colour of a number, and the program rejects a panel that states both.
5. Run the program with your dashboard file.

This dashboard file reads the test data, so it needs no server:

```toml
title = "gradient"
refresh = "1s"

[source.test]
kind = "testdata"
series = 4

[[panel]]
title = "load"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"

[[panel]]
title = "rows"
kind = "table"
unit = "percent"
decimals = 0
min = 0
max = 100
gradient = true
grid = { x = 12, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
```

The lowest third of the range is green, the middle third is yellow, and the
highest third is red. A bar of 20 percent is therefore green, and a bar of 90
percent is red. Each number of the table takes the colour of its own value.

## State the colours, the levels, and the blend

1. Replace the field `gradient = true` with a table `[panel.gradient]`. Write
   the table below the plain fields of the panel, because each line below the
   name of a table belongs to that table.
2. Write the colours in the key `colors`, from the colour of a low value to
   the colour of a high value. A colour is one of the 16 colour names of a
   terminal, or a 24-bit colour such as `#ff8800`.
3. Write the values where one colour ends and the next colour starts in the
   key `levels`. Write one level less than the number of colours. Leave the
   key out to divide the range into equal parts.
4. Write `blend = true` to mix each colour into the next colour.

This dashboard file states all three keys:

```toml
title = "gradient"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "now"
kind = "stat"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 24, h = 8 }

[panel.gradient]
colors = ["blue", "cyan", "#ff8800", "red"]
levels = [40, 60, 85]
blend = true

[[panel.target]]
source = "test"
expr = "sine"
```

## Give each column a range of its own

The fields `min` and `max` set the range of a panel, and a top panel gives them
to the column of its field `sort` alone. A table panel or a top panel can hold
numbers of two units, such as a share of the processor and a count of bytes. The
field `ranges` gives a column a range of its own:

1. Add the field `ranges` to the panel. Write the header of each column of the
   second unit in it.
2. Give each header two numbers in the unit of its column: the low end and the
   high end. Write the numbers in bits for a panel that states `bits = true`.
3. Run the program with your dashboard file.

This dashboard file gives the columns `cputime` and `MemB` a range each. The
other columns of numbers take the range from 0 to 100:

```toml
title = "processes"

[source.machine]
kind = "testdata"

[[panel]]
title = "processes"
kind = "table"
gradient = true
min = 0
max = 100
ranges = { cputime = [0, 1000000], MemB = [0, 4000000000] }
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "machine"
expr = "processes"
```

On a table panel and a top panel the three fields set the range of the
gradient alone. The program therefore rejects `min`, `max`, and `ranges` on
such a panel with no gradient.

The section
[Gradient of a number](../reference/numbers-and-units.md#gradient-of-a-number)
states the order of the rules for a range. It also states the part of each kind
of panel that takes the colour.

## Colour the unit too

A number such as `53°C` holds digits and a unit. The gradient colours the digits.
The unit, here `°C`, takes the colour of plain text.

1. Find the panel, or the part `value` of a grid panel.
2. Add the field `unit_color = true`.
3. Run the program. The unit now takes the colour of the digits.

The field changes no symbol, no width, and no colour of a bar. A gauge panel
draws the number in a dark or light colour on the filled part of the bar, so the
field changes nothing there. A time series panel, a row panel, and a grid panel
itself reject the value `true`. The page
[Numbers and units](../reference/numbers-and-units.md#colour-of-the-unit) states
the rule.

## Colour the parts of a grid panel

A chart part and a value part of a grid panel state `gradient` in the same
three forms. The guide
[Show one row of small charts for each core](show-one-row-of-small-charts-for-each-core.md#colour-a-part-by-its-number)
shows how.

## When a number shows an unexpected colour

- The panel states no `min` and no `max`. The range can then follow the data, so
  a number changes its colour while its value stays the same. State `min` and
  `max` to keep each colour at one place.
- The values stay inside one part of the range. A value between 5 and 20 in a
  range from 0 to 100 stays in the first third, so it shows the first colour
  alone.
- The panel is a top panel, and the number stands in a column that neither
  `sort` nor `ranges` names. The gradient colours those columns alone. Add
  the header of the column to `ranges` to colour it too.
- The panel is a table panel or a top panel, and the range of `min` and `max`
  does not fit the unit of the column. Give the column its own range with the
  field `ranges`.
- The data source attaches thresholds to the column. The gradient of the panel
  wins over them. The column `cpu` of the list of the processes is an example,
  because it carries two thresholds.
- The cell holds no number that the gradient colours. A time, a text, and an
  identifier such as the number of a process keep their colour. The symbol `—`
  of a value that is not there also keeps its colour.

## Pages for the facts and the reasons

- [The dashboard file](../reference/dashboard-file.md#field-gradient) lists
  the keys of the table, the colour names, and each fault that the program
  rejects.
- [Colour a chart by its height](colour-a-chart-by-its-height.md) gives a
  gradient to a time series panel.
- [Colour a value that reaches a bound](colour-a-value-that-reaches-a-bound.md)
  adds thresholds to a panel.
- [Architecture decision record 0108](../../contributor/adr/0108-a-gradient-can-colour-a-number-by-its-value.md)
  states why a panel states a gradient or a threshold, and not both.
