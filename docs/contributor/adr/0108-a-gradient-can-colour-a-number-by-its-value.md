# ADR 0108: A gradient can colour a number by its value

| field | value |
|---|---|
| Status | Accepted. [ADR 0200](0200-the-program-rejects-a-threshold-on-a-time-series-panel-a-strip-panel-or-a-row-panel.md) replaces the rule for a threshold on a time series panel. |
| Recorded | 2026-11-30 |
| Source | [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |
| Code | `crates/thunderbox-widgets/src/panel.rs`, `crates/thunderbox-widgets/src/theme.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox/src/default.toml` |
| Tests | `color_for_divides_the_range_of_the_panel_into_equal_parts_for_a_gradient`, `colours_by_gradient_is_true_for_a_finite_number_under_a_gradient_only`, `a_gradient_colours_the_number_of_a_bar_by_its_value`, `a_panel_with_no_gradient_writes_the_number_of_a_bar_in_the_colour_of_the_text`, `a_gradient_colours_the_number_of_a_gauge_by_its_value`, `a_panel_with_no_gradient_writes_the_number_of_a_gauge_in_the_colour_of_the_series`, `a_panel_with_no_gradient_writes_the_number_of_a_tile_in_the_colour_of_the_series`, `a_panel_with_no_gradient_writes_each_number_of_a_table_in_the_colour_of_the_text`, `a_gradient_colours_the_number_of_the_column_that_gives_the_order_by_its_value`, `a_panel_with_no_gradient_writes_the_number_of_a_top_panel_in_the_colour_of_the_text`, `color_for_gives_a_value_on_a_level_the_colour_above_that_level`, `color_for_reads_the_range_of_the_panel_then_of_the_column_then_of_the_data`, `color_for_reads_the_levels_of_a_gradient_in_bits_on_a_panel_that_shows_bits`, `a_gradient_of_the_panel_wins_over_the_thresholds_of_the_column`, `color_for_returns_the_fallback_for_an_identifier_under_a_gradient`, `color_for_returns_the_fallback_for_a_value_that_is_not_finite_under_a_gradient`, `color_for_with_no_gradient_returns_the_colour_of_the_threshold`, `from_panel_reads_the_gradient_field`, `a_gradient_colours_each_bar_by_its_value_in_the_range_of_the_panel`, `a_gradient_colours_the_bar_of_a_gauge_by_its_value`, `a_gradient_colours_the_number_and_the_small_chart_of_a_tile_by_the_value`, `a_gradient_colours_each_cell_of_a_table_by_its_own_value`, `a_gradient_of_a_top_panel_wins_over_the_thresholds_of_the_column_that_gives_the_order`, `a_gradient_of_a_top_panel_leaves_each_other_column_to_its_data_source`, `a_chart_reads_the_gradient_that_its_options_state`, `validate_accepts_a_gradient_on_each_panel_that_shows_a_chart_or_a_number`, `validate_returns_an_error_for_a_gradient_on_a_row_panel`, `validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_panel_that_shows_a_number`, `validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_time_series_panel` (the name since ADR 0200), `the_panel_of_the_processor_states_a_gradient_over_0_to_100` (the name since ADR 0177), and the tests of `crates/thunderbox-dashboard/tests/number_gradient.rs` |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |

This record adds to ADR 0102. It replaces one rule of that record: the first
condition of item 5, which rejects a gradient on each panel that is not a time
series panel. Every other rule of ADR 0102 holds with no change.

## Context

ADR 0102 gave a time series panel the field `gradient`. The chart of one series
then takes a colour for each row of cells. The colours run from the colour of
a low value to the colour of a high value. Each other kind of panel coloured a
number through a threshold alone. A threshold gives one colour to each value
above a bound. A panel therefore showed two or three colours, with a step at
each bound.

A user asked for the gradient on a number. The user wrote these words: `add
gradients any number (opt-in) - set gradients for the "cores" and "most recent
rows for each core" panels`.

Each panel that shows a number takes its colour from one method,
`PanelOptions::color_for`. The method read the thresholds of the panel, and
then the thresholds of the column. The method `PanelOptions::bounds_for`
returns the range of a meter: the `min` and the `max` of the panel, then of the
column, then the smallest and the largest value of the data.

## Decision

1. **The same field, on each panel that shows a number.** The field `gradient`
   keeps its three forms and its defaults. A panel of the kind `stat`, `gauge`,
   `bargauge`, `table`, or `top` can state it. A time series panel keeps the
   rule of ADR 0102. `Dashboard::validate` returns an error for a gradient on a
   row panel, which shows no data. The check names each kind of panel in one
   `match`, so the compiler asks for a decision when a new kind arrives.
2. **The colour of a number follows its value.** On such a panel, each part
   that took the colour of a threshold takes the colour of the gradient at the
   value. `PanelOptions::color_for` holds that rule, and each of the five
   panels calls it. `PanelOptions` holds the gradient in its field `gradient`,
   and `PanelOptions::from_panel` fills it. The parts are:
   - the number and the small chart of a stat tile;
   - the bar of a gauge, and the text of its number. The bar paints the
     colour under that text, and the text shows the colour;
   - the bar of a bar gauge, and the text of the number beside the bar. A
     threshold colours the bar alone, and the text of the number keeps the
     colour of the text on a panel with no gradient. The method
     `PanelOptions::colours_by_gradient` tells the bar gauge whether
     `color_for` returns the colour of a gradient for a value;
   - the text of each number of a table;
   - the text of each number of the column that gives the order of a top
     panel. The settings of a top panel describe that column alone, and the
     gradient follows the same rule. Every other column of a top panel keeps
     the colour that its data source gives.
3. **The range.** The gradient divides the range that
   `PanelOptions::bounds_for` returns for the column. `color_for` therefore
   takes one more argument, which holds the smallest and the largest value of
   the data. The stat panel passes the range of the points of the series. The
   gauge and the bar gauge pass the range across the series. The table passes
   the range of the column, and it finds that range only for a panel that
   states a gradient. A stated level counts in the unit that the screen shows:
   `PanelOptions::gradient_on` reads the levels through `levels_of_panel`, so
   a level counts bits on a panel that shows bits. A chart reads the same
   method.
4. **What a gradient does not colour.** An identifier keeps its colour, as it
   does under a threshold. A value that is not finite keeps its colour, because
   it has no place in the range. A time, a text, a header, and a label never
   reach `color_for`.
5. **A gradient and thresholds.** `Dashboard::validate` returns an error for a
   panel of one of the five kinds that states a gradient and a threshold:
   `panel "NAME" states a gradient and a threshold. One of the two decides the
   colour of a number`. A time series panel reads no threshold, so it can
   state both, as it did before. A gradient of the panel wins over each
   threshold that a data source attached to a column, because the panel wins
   over the column. A program that builds `PanelOptions` itself can state a
   gradient and thresholds together. The gradient then wins.
6. **An option.** A panel that states no gradient draws each cell as before. A
   gradient that `Gradient::check` rejects gives no colour, and the thresholds
   then decide.
7. **The built-in dashboard.** The bar gauge `cores` states `gradient = true`,
   and its one threshold left the file. The table `the most recent rows for
   each core` states `gradient = true`, `min = 0.0`, and `max = 100.0`.
8. **The colours.** Steps keep a named colour of the terminal, and a blend
   writes a 24-bit colour, as ADR 0102 states. The function `terminal_color`
   moved from the chart to `theme.rs`, so a chart and a number share it.
9. **A chart reads the options too.** A time series panel reads the gradient of
   its builder `TimeSeriesPanel::gradient`, and then the field `gradient` of
   its `PanelOptions`. A program that passes `PanelOptions::from_panel` to each
   kind of panel then draws each gradient of the file.

## Consequences

- The method `PanelOptions::color_for` takes five arguments. A program that
  embeds a panel and calls the method must pass the range of the data, or
  `None`.
- A table panel and a top panel now read the fields `min` and `max`, for the
  range of a gradient alone. A panel with no gradient ignores both, as before.
- A panel with a gradient and no stated range takes the range of its data.
  That range changes with the data, so a number can change its colour while
  its value stays the same. The documents ask for `min` and `max`.
- A table with no stated range gives each column a range of its own. Two equal
  numbers of two columns can then show two colours.
- The bar gauge `cores` no longer shows red from 80 percent. It shows yellow
  from about 33 percent and red from about 67 percent.
- The numbers of the bar gauge `cores` take the colour of the bar. The
  picture of the scene `app` shows that colour.
- The table finds the range of a column for each cell of a panel that states a
  gradient and no range. The section Measurements gives the time.
- A dashboard file that stated a gradient on a row panel got an error before,
  and it gets an error now. The text of that error changed.
- The grid panel of the branches `grid-data` and `grid-widget` adds a kind of
  panel. The `match` of item 1 then does not compile until that work names the
  kind.

## Measurements

**The check of each rule.** A reader took each rule out of the code in turn,
and ran `nix develop -c cargo test --no-fail-fast` for the four crates that the
change reaches: `thunderbox-core`, `thunderbox-widgets`, `thunderbox-dashboard`,
and `thunderbox`. Each row names one rule and the count of the tests that then
failed. Every rule made a test fail.

| item | the rule that the reader took out | tests that failed |
|---|---|---|
| 1 | A stat panel can state a gradient. | 5 |
| 1 | A row panel cannot state a gradient. | 1 |
| 2 | `color_for` reads the gradient. | 25 |
| 2 | `PanelOptions::from_panel` reads the gradient. | 5 |
| 3 | The gradient reads the limits of the panel and of the column. | 11 |
| 3 | The gradient reads the range of the data. | 5 |
| 3 | The bar gauge passes the range of the data. | 1 |
| 3 | The gauge passes the range of the data. | 1 |
| 3 | The stat panel passes the range of the data. | 1 |
| 3 | The table passes the range of the data. | 1 |
| 3 | A level counts bits on a panel that shows bits. | 2 |
| 4 | An identifier keeps its colour. | 2 |
| 4 | A value that is not finite keeps its colour. | 1 |
| 5 | A gradient and a threshold give an error. | 1 |
| 5 | A time series panel can state both. | 1 |
| 5 | The gradient wins over a threshold of the column. | 3 |
| 2 | The gradient of a top panel stays with the column that gives the order. | 2 |
| 6 | A panel with no gradient takes no gradient. | 16 |
| 7 | The bar gauge `cores` states the gradient. | 1 |
| 7 | The table of the cores states the gradient. | 1 |
| 7 | The table of the cores states its range. | 1 |
| 7 | The bar gauge `cores` states no threshold. | 9 |
| 2 | The bar gauge colours the text of its number with the gradient. | 1 |
| 2 | The gauge draws the bar and its number with the colour of `color_for`. | 7 |
| 2 | The stat panel draws its number with the colour of `color_for`. | 6 |
| 2 | The table draws each number with the colour of `color_for`. | 13 |
| 2 | The top panel gives its gradient to the column that gives the order. | 5 |
| 9 | A chart reads the gradient of its options. | 1 |
| 9 | The builder of a chart wins over its options. | 1 |

**The time of one draw.** A scratch program drew one panel 2000 times into a
buffer of 110 by 32 cells. It was a release build, on one machine with an Apple
M1 Max processor. The data held 8 columns of 120 numbers. Each number below is
the time of one draw.

| panel | no gradient | a gradient |
|---|---|---|
| table | 237 microseconds | 283 microseconds |
| bar gauge | 53 microseconds | 54 microseconds |

A table that states a range and a table that takes the range of its data took
the same time.

**The pictures.** The scene `app` draws the built-in dashboard over the data
source testdata, so its screen changed. The colours of the gradient made the
picture larger: three recordings held 202,526 to 203,459 bytes, over the limit
of 200 kilobytes. The scene now waits 0.5 seconds before each key that selects
a panel, in place of 0.6 seconds. Three recordings then held 196,805 to
198,355 bytes, and the smallest one is the picture of the repository.

## Designs that the project rejected

- **A new field such as `value_gradient`.** A panel would hold two fields for
  one idea, and a reader of a dashboard file would learn two names for the
  same table.
- **A gradient together with thresholds, where one of them wins with no
  report.** A reader of the screen cannot tell which rule gave a number its
  colour. The program therefore rejects the panel at load time.
- **The range of the data alone.** The colours move when the largest value
  changes. The range of the panel comes first, and the documents ask for it.
- **A gradient as the default of a panel.** The user asked for an option. A
  panel that states no field draws as before.
- **The gradient on every column of a top panel.** The fields `min` and `max`
  of the panel give one range. A list of processes holds a share of the
  processor beside a count of bytes, and one range cannot describe both.
