# ADR 0109: A short chart with a gradient keeps the hot colours

| field | value |
|---|---|
| Status | Accepted. [ADR 0216](0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md) replaces the rule for a plot with a row for each colour, for a gradient of steps that states no level. |
| Recorded | 2026-11-30 |
| Source | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |
| Code | `AxisGradient::color_of_short_plot` in `crates/thunderbox-core/src/gradient.rs`, `row_colour` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | `a_plot_of_two_rows_loses_the_first_colour_and_keeps_the_last_two`, `a_plot_of_one_row_takes_the_last_colour`, `each_marker_keeps_the_last_two_colours_on_a_plot_of_two_rows`, `a_gradient_of_two_colours_loses_its_first_colour_on_a_plot_of_one_row`, `a_gradient_of_five_colours_keeps_one_hot_colour_for_each_row`, `a_blend_on_a_plot_with_few_rows_takes_the_last_colours_with_no_mix`, `stated_levels_do_not_change_the_rule_of_a_plot_with_few_rows`, `a_plot_with_a_row_for_each_colour_takes_the_colour_at_the_middle_of_each_row`, `equal_parts_lose_no_colour_on_a_plot_with_a_row_for_each_colour`, `a_plot_with_fewer_rows_than_colours_takes_the_last_colours_from_the_top_down`, `a_plot_with_a_row_for_each_colour_has_no_rule_of_a_short_plot`, `a_row_outside_a_short_plot_has_no_colour`, `a_blend_on_a_short_plot_gives_the_same_colours_with_no_name` |
| Related | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |

This record adds to ADR 0102. It does not supersede ADR 0102.

ADR 0117 supersedes the rule of this record for a plot of one row.

## Context

The plot of a chart is the part between the axes. ADR 0102 gives each row of
cells of the plot the colour of the value at the middle of that row. A plot
with fewer rows than the gradient holds colours cannot show each colour. The
rule of the middle then selects the colours that stay, and the plot loses a
colour from the middle of the list.

The table shows the colour of each row, from the top row down, for the default
gradient of `green`, `yellow`, and `red`, before this record:

| rows of the plot | steps | blend |
|---|---|---|
| 1 | yellow | yellow |
| 2 | red, green | a mix near red, a mix near green |
| 3 | red, yellow, green | red, yellow, green |

A plot of 2 rows showed no yellow. A plot of 1 row showed yellow at each value,
also at 100 percent.

The user saw such a chart and wrote these words: `when the braille chart is too
short, we loose the bottom colour (green out of green, yellow, red) rather than
the middle`. The user then wrote: `I mean we need to loose green instead of
loosing yellow`.

The last colour of a gradient is the colour of a high value. This record
names the colours of the high values the hot colours. A high value is the
value that a reader must see.

## Decision

1. A plot that holds a row for each colour of the gradient, or more rows,
   keeps the rule of ADR 0102 with no change. Each row takes the colour of the
   value at the middle of that row.
2. A plot that holds fewer rows than the gradient holds colours keeps the hot
   colours. The top row takes the last colour. Each row below it takes the
   colour before the colour of the row above it. The plot thus loses the
   colours of the low values first.
3. A plot of 1 row takes the last colour.
4. Rule 2 counts the rows and the colours, and it reads no level. A gradient
   that states its levels follows it too.
5. A blend follows rule 2. It writes each colour as a 24-bit colour, as each
   blend does. Such a plot holds no row between two anchors, so it shows no
   mix.
6. `AxisGradient::color_of_short_plot` in `thunderbox-core` holds rule 2. It
   returns `None` for a plot that holds a row for each colour. `row_colour` in
   `timeseries.rs` then takes `AxisGradient::color_at` for the value at the
   middle of the row.
7. The rule reaches the rows of a chart alone. It does not reach a number that
   a gradient colours in another panel.

The table shows the colour of each row, from the top row down, after this
record:

| colours of the gradient | rows of the plot | steps and blend |
|---|---|---|
| green, yellow, red | 1 | red |
| green, yellow, red | 2 | red, yellow |
| green, yellow, red | 3 | red, yellow, green |
| blue, cyan, green, yellow, red | 1 | red |
| blue, cyan, green, yellow, red | 2 | red, yellow |
| blue, cyan, green, yellow, red | 3 | red, yellow, green |
| blue, cyan, green, yellow, red | 4 | red, yellow, green, cyan |
| blue, cyan, green, yellow, red | 5 | red, yellow, green, cyan, blue |

## Consequences

- A plot of 2 rows with the default gradient shows yellow below red, and it
  shows no green.
- On a plot with fewer rows than colours, the colour of a row does not follow
  the value of the axis at that row. A plot of 1 row shows the last colour at
  each value, also at a low value. A reader of such a chart reads the height of
  the dots, and not the colour.
- The colours of a plot change when the plot gains the row that gives it a row
  for each colour. A plot of 2 rows shows red and yellow, and a plot of 3 rows
  shows red, yellow, and green.
- A gradient in equal parts loses no colour on a plot that holds a row for each
  colour. Each band is then as tall as a row or taller, so it holds the middle
  of a row. The test `equal_parts_lose_no_colour_on_a_plot_with_a_row_for_each_colour`
  holds this for 2 to 6 colours on up to 40 rows.
- A gradient that states its levels can still lose a colour on a plot with
  enough rows. A band that is less tall than a row can hold the middle of no
  row. The plot then shows no row of that colour. The levels `40` and `44`
  on an axis from 0 to 90 with 3 rows give red, red, and green. This record
  keeps that rule of ADR 0102, because the file states those levels. The test
  `a_narrow_band_of_stated_levels_can_hold_no_row_on_a_plot_with_enough_rows`
  holds it.

## Measurements

The colours of the two tables come from one test. It drew a rise from 0 to 90
on an axis from 0 to 90, filled, with the marker braille. The chart was 60
cells wide, and its height was the count of the rows of the plot and 4 more.
The same test gave these colours before this record for the gradient of five
colours, in steps, from the top row down:

| rows of the plot | colours before this record |
|---|---|
| 1 | green |
| 2 | yellow, cyan |
| 3 | red, green, blue |
| 4 | red, yellow, cyan, blue |
| 5 | red, yellow, green, cyan, blue |

The author removed each rule from the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one change and the
count of the tests that failed.

| change | tests that failed |
|---|---|
| `color_of_short_plot` always returns `None` | 9 |
| the check `rows >= count` leaves the code, so each plot takes the last colours | 10 |
| the top row takes the first of the colours that stay | 7 |
| a blend keeps the name of a colour | 2 |
| the check `from_top >= rows` leaves the code | 1 |
| `row_colour` does not call `color_of_short_plot` | 7 |

The scene `gradient` of `scripts/record-demo.py` holds a third panel, whose
chart holds 2 rows of cells. The picture `docs/media/gradient.gif` shows yellow
below red there. The picture holds 22,546 bytes.

## Designs that the project rejected

- **The colour at the middle of each row, for each height.** This is the rule
  of ADR 0102 alone. A plot of 2 rows then shows red and green, and it loses
  the colour in the middle. A plot of 1 row shows the middle colour at each
  value.
- **Keep the cool colours, and lose the hot colours.** The hot colour is the
  colour that a reader must see. A plot of 1 row would then show green at a
  load of 100 percent.
- **The rule of the middle on the upper part of the axis alone.** The plot
  would take the colour at the middle of each row of a shorter axis. A gradient
  that states its levels could then still lose a hot colour in a narrow band.
