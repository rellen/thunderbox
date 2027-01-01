# Colour a value that reaches a bound

This guide adds thresholds to a panel. A threshold holds a bound and a colour. A
value that reaches the bound takes that colour.

## Add the thresholds

1. Add one `[[panel.threshold]]` table for each bound, below the `[[panel]]`
   table of the panel:

   ```toml
   [[panel]]
   title = "now"
   kind = "stat"
   unit = "percent"
   grid = { x = 0, y = 0, w = 8, h = 8 }

   [[panel.threshold]]
   value = 50.0
   color = "warning"

   [[panel.threshold]]
   value = 80.0
   color = "critical"

   [[panel.target]]
   source = "test"
   expr = "sine"
   ```

2. Write the bound in the field `value`, in the unit of the value. Write `80.0`
   for 80 percent, and `1000000000.0` for a thousand million bytes.
3. Write `warning` or `critical` in the field `color`.
4. Run the program with your dashboard file.

The value takes the colour of the largest bound that it reaches. The colour
`warning` is yellow, and the colour `critical` is red. A value that reaches no
bound keeps its usual colour. The unit of the value takes the colour of
plain text, unless the panel states `unit_color = true`. The section
[Thresholds](../reference/numbers-and-units.md#thresholds) lists the usual
colour of each kind of panel.

## Select a panel that shows the colour

These kinds of panel colour a value:

- `stat`, which colours the number;
- `gauge`, which colours the meter;
- `bargauge`, which colours the bar;
- `table`, which colours each cell;
- `top`, which colours the column that its field `sort` names, and each
  column that its field `threshold_columns` names.

A chart part, a bar part, or a value part of a grid panel also colours a value.
Write the table as `[[panel.part.threshold]]`, below the keys of that part.

A panel of the kind `timeseries` or `strip` draws no colour of a threshold,
and the program rejects a threshold on it. The guide
[Colour a chart by its height](colour-a-chart-by-its-height.md) gives a time
series panel a gradient. A chart of a strip panel can state a gradient too.

## Select a threshold or a gradient

A threshold gives one colour to each value above a bound. A gradient gives a
colour to every value of a range, from a low colour to a high colour. Each of
the five kinds above can state a gradient in place of its thresholds. The
program rejects a panel that states both, because one rule decides the colour.
The guide [Colour a number by its value](colour-a-number-by-its-value.md) adds
a gradient to a panel.

## Pages for the facts and the reasons

- [Numbers and units](../reference/numbers-and-units.md) states the rule of the
  thresholds, and the colours that the theme knows.
- [The dashboard file](../reference/dashboard-file.md#table-panel) states the
  kinds of panel that read each field.
