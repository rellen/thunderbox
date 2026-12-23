# ADR 0216: The rows of a chart that remain go to the hottest colours

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-24 |
| Source | A request of the owner of the project, on 2026-12-24 |
| Code | `AxisGradient::color_of_shared_rows` in `crates/thunderbox-core/src/gradient.rs`, and `row_colour` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | `the_rows_that_remain_go_to_the_hottest_colours`, `a_hotter_colour_never_has_fewer_rows_and_two_colours_differ_by_one_row_at_most`, `the_last_colour_is_the_hottest_on_an_axis_of_negative_values`, `stated_levels_a_blend_and_a_short_plot_share_no_rows`, and `a_row_for_each_colour_continues_the_rule_of_a_short_plot` in `gradient.rs`. `the_rows_that_remain_go_to_the_hottest_colours_of_a_chart`, `levels_that_a_file_states_keep_the_colour_at_the_middle_of_each_row`, `a_blend_keeps_the_colour_at_the_middle_of_each_row`, `a_chart_whose_axis_comes_from_the_data_gives_the_rows_that_remain_to_the_hot_colours`, and `the_mark_of_a_value_keeps_the_colour_of_that_value` in `timeseries.rs`. `a_chart_of_four_rows_gives_the_fourth_row_to_the_hottest_colour_of_its_gradient` in `strip_tests.rs`. `a_chart_of_the_panel_cpu_with_seven_rows_gives_two_rows_to_the_two_hottest_colours` in `crates/thunderbox/tests/default_dashboard.rs`. The file `docs/contributor/mutants/0216-hot-rows.toml` holds the mutants. |
| Related | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0211](0211-floc-colours-the-processor-and-each-core-with-five-colours.md) |

This record replaces rule 7 of ADR 0102 for a gradient of steps that states no
level. It replaces rule 1 of ADR 0109 for the same gradient. Each other rule of
the two records holds.

## Context

The plot of a chart is the part between the axes. ADR 0102 gives each row of
cells of the plot the colour of the value at the middle of that row. A gradient
that states no level divides the axis into equal parts. The rows of the plot do
not always divide equally between the colours. The rule of the middle then
gives the rows that remain to colours in the middle or at both ends.

The panel `cpu` of floc has five colours. With 7 rows, its colours had 1, 2, 1,
2, and 1 rows. The bands looked unequal for no reason that a reader could see.
The owner of the project asked that the colour nearest to zero loses its row
first.

## Decision

1. The rule of this record applies to a gradient of steps that states no level.
   The plot must hold a row for each colour, or more rows.
2. Each colour takes the same count of rows, which is the count of the rows
   divided by the count of the colours, rounded down. The rows that remain go to
   the hottest colours, one row each. The hottest colour is the last colour of
   the list. The colours keep their order, with the hottest colour at the top.
3. A hotter colour thus never has fewer rows than a colder colour. Two colours
   differ by one row at most.
4. A gradient that states its levels keeps the rule of ADR 0102, because the
   file states where each colour starts. A blend also keeps that rule.
5. A plot with fewer rows than colours keeps the rule of ADR 0109, and a plot of
   one row keeps the rule of ADR 0117.
6. The value `gradient = true` follows the rule, with its three colours.
7. The rule reads the count of the rows, and it reads no value of the axis. It
   therefore applies to an axis that takes its ends from the data, and to an
   axis of negative values. The hottest colour is at the top of the axis, and not
   at the largest distance from zero.
8. A value that takes a colour by itself does not change. The section "The
   charts that follow the rule" names each one.
9. `AxisGradient::color_of_shared_rows` in `thunderbox-core` holds rule 2. It
   returns `None` where the rule does not apply. `row_colour` in `timeseries.rs`
   then takes the colour of the value at the middle of the row.

The table shows the count of the rows of each colour, from the coldest colour to
the hottest colour:

| rows, 5 colours | before this record | after this record |
|---|---|---|
| 5 | 1, 1, 1, 1, 1 | 1, 1, 1, 1, 1 |
| 6 | 1, 1, 2, 1, 1 | 1, 1, 1, 1, 2 |
| 7 | 1, 2, 1, 2, 1 | 1, 1, 1, 2, 2 |
| 8 | 2, 1, 2, 1, 2 | 1, 1, 2, 2, 2 |
| 9 | 2, 2, 1, 2, 2 | 1, 2, 2, 2, 2 |
| 10 | 2, 2, 2, 2, 2 | 2, 2, 2, 2, 2 |

The rule agrees with ADR 0109 where the two meet. A plot with one row for each
colour has no row that remains. The top row takes the last colour, and each row
below it takes the colour before.

### The charts that follow the rule

`row_colour` is the one function that gives a row its colour.

| what a person sees | the rule of this record |
|---|---|
| a chart of one series in a time series panel, with each marker, with a fill and with no fill | applies |
| a chart of one series in a strip panel, which draws through the time series panel | applies |
| a chart with several series, a stack, or a zero line inside the plot | does not apply, because such a chart draws no gradient |
| a plot of one row | does not apply (ADR 0117) |
| a small chart of a grid panel or a stat panel, of any height | does not apply, because its colour is the colour of a value |
| a number, a bar, a gauge, and the mark of a series in a legend | does not apply, because its colour is the colour of a value |

## Consequences

- **The chart looks hotter than the load.** A hot colour can start below its
  equal part of the axis. With 7 rows and five colours, the fourth colour starts
  at 43 percent of the axis in place of 60 percent. The fifth colour starts at 71
  percent in place of 80 percent. The owner of the project accepted this cost.
- **A chart and a number can show two colours for one value.** A load of 50
  percent reaches the fourth colour in the panel `cpu` with 7 rows. The number of
  the same load in the panel `core charts` has the third colour. The mark in the
  legend of the chart also has the colour of the value.
- The start of a colour moves with the height of the panel. A person who needs a
  colour at an exact value states `levels`.
- A gradient in equal parts and a gradient that states the same levels can now
  show different rows. The first follows this record, and the second follows the
  middle of each row.
- A chart that states `time_labels = "inside"` draws the axis of time over its
  last row. That row has the coldest colour. When the coldest colour has one row,
  the axis hides it. With five colours, this now also occurs with 8 and 9 rows.

## Measurements

- A test drew a plot of 6 to 10 rows with five colours, before the change of the
  code. It gave the middle column of the table above.
  `levels_that_a_file_states_keep_the_colour_at_the_middle_of_each_row` still
  holds those counts, for levels that equal the equal parts.
- Before the change of the code, 11 tests failed. Nine of them were new, and two
  were older tests whose plot of 4 rows changes on purpose.
- `scripts/mutate.py` gave the result caught for each of the 10 mutants of
  `0216-hot-rows.toml`.
- No pin of ADR 0215 changed. The chart with a gradient of the frame `options`
  has 5 rows and five colours, so no row remains.
- The scene `gradient` draws a chart of 7 rows with three colours. From the
  coldest to the hottest colour, it had 2, 3, and 2 rows, and it now has 2, 2,
  and 3 rows. The scene `line_markers` draws a chart of 8 rows, which had 3, 2,
  and 3 rows, and now has 2, 3, and 3 rows.
- The scene `app` has 5 rows for five colours, and the scene `built_in` has 6
  rows for three colours. No row remains there, so the two pictures stay.

## Designs that the project rejected

- **The colour at the middle of each row, for each gradient.** This is the rule
  of ADR 0102. The bands of 7 rows then have 1, 2, 1, 2, and 1 rows.
- **The rule for stated levels too.** The dashboard file names the value where
  each colour starts. A chart that moves that value shows a wrong colour.
- **The colour of a number from the rows of a chart.** A number has no rows, and
  the panels of one dashboard have different heights. The same load would then
  have different colours in two numbers.
