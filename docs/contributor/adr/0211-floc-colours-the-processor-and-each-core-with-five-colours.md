# ADR 0211: floc colours the processor and each core with five colours

| field | value |
|---|---|
| Status | Accepted. [ADR 0216](0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md) replaces the rule for the part of the axis that each colour of the chart `cpu` takes. |
| Recorded | 2026-12-22 |
| Source | A request of the owner of the project, on 2026-12-22 |
| Code | The panels `cpu` and `core charts` of `crates/thunderbox/src/floc.toml`. `Gradient::on_axis` in `crates/thunderbox-core/src/gradient.rs`. |
| Tests | `the_panel_of_the_processor_states_a_gradient_over_0_to_100`, `the_chart_of_the_panel_cpu_shows_five_colours_from_the_bottom_to_the_top`, `a_short_chart_of_the_panel_cpu_keeps_the_last_colours`, `the_grid_of_the_cores_colours_each_part_with_a_gradient_over_its_own_range`, and `each_number_of_the_core_charts_takes_the_colour_of_its_fifth_of_the_range` in `crates/thunderbox/tests/default_dashboard.rs`. `a_frame_of_the_scene_app_on_110_by_32_cells_keeps_its_budget` and `a_frame_of_the_scene_app_on_200_by_60_cells_keeps_its_budget` in `crates/thunderbox-dashboard/tests/allocations.rs`. The file `docs/contributor/mutants/0211-five-colours.toml` holds the mutants. |
| Related | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md) |

This record replaces rule 10 of ADR 0102, which gave the panel `cpu` the value
`gradient = true`. Each other rule of ADR 0102 holds.

## Context

The built-in dashboard of floc stated `gradient = true` for the panel `cpu`. It
stated the same value for each chart and each value of the panel `core charts`.
That value gives the colours `green`, `yellow`, and `red`, so each colour took one
third of the range. A load of 5 percent and a load of 30 percent had the same
colour.

The owner of the project asked for a gradient of five colours in these places.

## Decision

1. The panel `cpu` states the colours `magenta`, `blue`, `green`, `yellow`, and
   `red`, from low to high. The owner chose this order. Red stays the colour of
   the limit, and the order goes from cool to hot in the usual themes. The two
   charts and the two values of the panel `core charts` state the same list.
2. The five places state no level and no blend. Each colour therefore takes one
   fifth of the range: 20 percentage points of a load, and 12 degrees of a
   temperature.
3. The value `gradient = true` still gives `green`, `yellow`, and `red`. The
   dashboard of a user does not change.
4. Each other panel of floc, and the dashboard inside thunderbox, do not change.
5. `Gradient::on_axis` takes the whole room of its list of colours at once. The
   section Measurements gives the reason.

## Consequences

- The colours are names, so the theme of the terminal decides the shade of each
  one.
- **A short chart does not show the low colours.** ADR 0109 gives a chart with
  fewer rows than colours the last colours of the list. The panel `cpu` needs a
  terminal of 31 rows to show all five. On a terminal of 24 rows, the chart is
  green, yellow, and red, as it was with three colours. The section Measurements
  gives each height. The charts of the panel `core charts` hold one row, and
  they follow ADR 0117, so they can show each colour at every height.
- **The colour of the mark of ADR 0157 stays free.** That record gives a value
  above the top the colour white, and the list does not hold white. The panel
  `cpu` states no `max_percentile`, so it draws no such mark.
- **Magenta has a second use on the screen.** It is the second colour of the
  series of the theme. The band `system`, the band `wired`, and the series `out`
  of the panel `network` take it. The bottom row of the panel `cpu` is magenta
  too, on a terminal of 31 rows or more. The band `system` stands beside that
  panel. The legend of `user+system`, of `memory`, and of `network` names the
  colour of each series. No panel of floc draws a series in blue.
- **Red starts at two values on the screen.** Yellow starts at 60 percent in the
  panel `processes` and in the panel `core charts`. Red starts at 85 percent in
  the panel `processes`, and at 80 percent in the panel `core charts`.
- **Blue is the darkest colour of the list.** In the palette of the program
  `xterm`, blue on black has a contrast of 2.2 to 1 by the formula of WCAG 2.1.
  The contrast of red is 3.6 to 1, and the contrast of green is 9.7 to 1. The
  digits of a load from 20 to 40 percent are blue. A theme can draw a lighter
  blue.
- The list stands in five places of `floc.toml`, because a dashboard file has no
  name for a gradient. A change to the list changes all five.

## Measurements

A test drew the panel `cpu` with a load that rises from 0 to 100 percent, on
terminals of 80 and of 110 columns. Both widths gave the same rows. The title
bar and the status row take 2 rows of each terminal.

| rows of the terminal | rows of the chart | colours, from the bottom to the top |
|---|---|---|
| 20 to 23 | 2 | yellow, red |
| 24 to 26 | 3 | green, yellow, red |
| 27 to 30 | 4 | blue, green, yellow, red |
| 31 to 34 | 5 | magenta, blue, green, yellow, red |

A taller terminal gives the chart more rows, and the chart shows all five
colours.

The five colours first raised the count of the allocations of a frame. A list
that grows takes room for four colours, and it asks for memory again at the
fifth colour. A small chart makes that list for each character that it draws.
`Gradient::on_axis` now takes the whole room at once, and each count is the
count of before:

| frame of the scene `app` | three colours | five colours, a list that grows | five colours, the whole room at once |
|---|---|---|---|
| 110 by 32 cells | 8,217 | 8,530 | 8,217 |
| 200 by 60 cells | 15,350 | 16,831 | 15,350 |

The scene `app` draws the two panels on a terminal of 110 columns and 32 rows. Its
picture `docs/media/demo.gif` holds 182,608 bytes, and the picture of before held
183,112 bytes. The limit of ADR 0130 is 250,000 bytes.

## Designs that the project rejected

- **Five colours for `gradient = true`.** The dashboard of each user would then
  change its colours with no change of its file.
- **`magenta` above `red`.** Magenta looks calmer than red in some themes, and a
  person reads red as the limit. A short chart would also lose blue and green
  first, so a load near 0 percent would be yellow on a terminal of 24 rows.
- **Six names, with `cyan` between `yellow` and `red`.** Cyan is a cool colour in
  most themes, which breaks the order from cool to hot.
- **`cyan` as a cool colour of the list.** Some themes give this name a reddish
  colour, which also breaks the order.
- **`lightred` above `red`.** Some themes give this name the colour of
  `red`, and the two highest fifths then look the same.
- **Colours of the form `#rrggbb`.** Such a colour does not follow the theme of
  the terminal.
- **A larger budget of allocations.** The larger list costs no request for
  memory when it takes its room at once.
