# ADR 0102: A chart of one series can colour its cells by their height

| field | value |
|---|---|
| Status | Accepted. [ADR 0211](0211-floc-colours-the-processor-and-each-core-with-five-colours.md) replaces the rule for the gradient of the panel `cpu` of the built-in dashboard. [ADR 0216](0216-the-rows-of-a-chart-that-remain-go-to-the-hottest-colours.md) replaces the rule for the colour of a row of a gradient of steps that states no level. |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-core/src/gradient.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox/src/default.toml` |
| Tests | `three_colours_with_no_level_divide_the_axis_into_thirds`, `stated_levels_replace_the_equal_parts`, `a_value_on_a_level_takes_the_higher_colour`, `a_blend_shows_the_pure_colour_at_each_anchor`, `a_blend_mixes_the_two_colours_between_two_anchors`, `a_blend_returns_a_24_bit_colour_for_every_value`, `parse_reads_each_of_the_16_names`, `parse_returns_none_for_a_text_that_is_not_a_colour`, `validate_returns_an_error_for_a_gradient_on_a_panel_that_is_not_a_time_series`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel`, `the_value_false_and_no_field_both_give_no_gradient`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_chart_with_stated_levels_starts_each_colour_at_its_level`, `a_gradient_changes_the_colour_of_a_cell_and_not_its_symbol`, `a_gradient_changes_no_cell_of_the_border_the_axes_and_the_labels`, `a_gradient_leaves_a_chart_of_two_series_as_it_is`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, `a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient`, `the_rows_of_the_plot_lie_between_the_top_border_and_the_axis_of_time`, `the_value_of_a_row_is_the_value_at_the_middle_of_that_row`, `a_name_of_a_gradient_stays_the_colour_of_that_name_in_the_terminal`, `a_panel_that_states_gradient_true_draws_green_yellow_and_red`, `only_the_panel_of_the_processor_states_a_gradient_and_its_axis_runs_from_0_to_100` |
| Related | [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md) |

## Context

A chart of the kind `timeseries` drew each series in one colour. The panel
`cpu` of the built-in dashboard therefore showed a high load and a low load in
the same colour.

A user asked for a gradient. The user wrote these words: `implement gradients
on the braille chart (like in "cpu") as an option - turn it on for the "cpu"
panel - the levels and colours should be configurable, defaulting to thirds of
the range, starting from a "cool" colour to a "hot" color`.

The user then answered seven questions on 2026-11-30:

1. The colour of a cell follows the height of the cell. Each level is a band
   across the chart, and a tall peak shows each colour, one above the other.
2. Steps are the default, and a field selects a blend.
3. The thirds divide the range of the axis of values that the chart shows. The
   panel `cpu` of the built-in dashboard also states `min = 0` and `max = 100`,
   so the last colour means a load near 100 percent.
4. The gradient colours a chart of one series alone. A chart of two series or
   more keeps the colour of each series.
5. The default colours are green, yellow, and red.
6. A colour is one of the 16 colour names of a terminal, or a 24-bit colour
   such as `#ff8800`. A blend gives each name one fixed set of red, green, and
   blue parts.
7. The dashboard file states the gradient in one table. `gradient = true`
   selects the default gradient, and a table `[panel.gradient]` states the
   details.

A `Dataset` of ratatui holds one style for all of its points. A point cannot
take a colour of its own, so one `Chart` cannot draw a gradient.

## Decision

1. **The field.** A panel gains the field `gradient`. It accepts `true`,
   `false`, or a table with the keys `colors`, `levels`, and `blend`. Each key
   is optional. `false` and a panel with no field draw as before. `true` equals
   a table with no key. The reader rejects a key that it does not know.
   `Panel::gradient` holds the value as `Option<Gradient>`.
2. **The defaults.** `colors` is `["green", "yellow", "red"]`. `levels` is
   empty, which divides the axis of values into equal parts. `blend` is
   `false`.
3. **A colour.** A colour is one of the 16 names of `COLOR_NAMES`, or a text of
   the form `#rrggbb` with six hexadecimal digits. The match of a name is
   exact. `thunderbox-core` holds the list and the reader
   `GradientColor::parse`, and it holds no type of a terminal.
   `thunderbox-widgets` turns the value into a colour of ratatui, in the
   function `terminal_color`.
4. **The levels.** `levels` holds the values where one colour ends and the next
   colour starts, in the unit of the axis of values. A gradient of `n` colours
   has `n - 1` levels. With no stated level, level `k` is
   `y0 + (y1 - y0) * k / n`. The values `y0` and `y1` are the ends of the axis
   that the chart shows. `Gradient::on_axis` holds that rule.
5. **The check at load time.** `Dashboard::validate` returns an error in each
   of these conditions, with the title of the panel:
   - a panel whose kind is not `timeseries` states a gradient;
   - the gradient holds fewer than two colours;
   - a colour is not a known name, and it does not have the form `#rrggbb`;
   - the gradient states levels, and their count is not the count of the
     colours minus 1;
   - a level is not a finite number;
   - a level is not larger than the level before it.
   `Gradient::check` holds the last five conditions.
6. **One series only.** The gradient colours a chart that draws exactly one
   series. A chart that draws two series or more keeps the colour of each
   series, and it draws each cell as before.
7. **The colour of a cell follows its height.** Each row of cells of the plot
   has one value: the value of the axis at the middle of that row. Each data
   cell of that row takes the colour of that value. A data cell is a cell of
   the line or of the fill. The rule holds for a filled chart, for a chart
   with no fill, and for each marker. `AxisGradient::color_at` selects the
   colour, and it draws nothing:
   - **Steps.** A value below the first level takes the first colour. A value
     that is at a level, or above it, takes the colour above that level. A
     name stays the named colour of the terminal, and a `#rrggbb` colour is a
     24-bit colour.
   - **Blend.** Each colour has an anchor at the middle of its band. The bands
     end at `y0`, at each level, and at `y1`. A value at or below the first
     anchor takes the first colour, and a value at or above the last anchor
     takes the last colour. A value between two anchors takes the mix of the
     two colours, in a straight line of the red, green, and blue parts. A
     blend always writes a 24-bit colour. Each name has one fixed set of
     parts in the table `NAME_RGB`.
8. **What the gradient does not colour.** The border, the axes, and the labels
   keep their cells. The gradient changes the colour of a data cell, and it
   never changes a symbol.
9. **The way of the draw.** The panel draws the chart into the real buffer
   through one `Chart` of ratatui, as a chart with no gradient does. It also
   draws three charts into scratch buffers: the chart with no dataset, the
   same chart with the series, and a probe. A cell that differs between the
   first two is a data cell, which is the way of
   [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md).
   The probe is one line of blocks from `y0` to `y1`. Its cells give the rows
   of the plot, because ratatui tells no caller where the plot lies.
   `ChartParts::scratch` draws each scratch buffer, for the gradient and for
   the chart of several series.
10. **The built-in dashboard.** The panel `cpu` of
    `crates/thunderbox/src/default.toml` states `gradient = true`, `min = 0`,
    and `max = 100`.
11. The stat panel, the gauge, the bar gauge, the table, and the top panel do
    not change. The small chart of a stat tile does not change.

## Consequences

- A chart of one series that states a gradient draws 4 charts for each frame,
  and not 1. The section Measurements gives the time. ADR 0094 keeps the count
  of the frames low.
- A chart of one series draws no legend, so the gradient meets no cell of a
  legend. The user's answers gave no rule for a legend. A later change that
  shows a legend for one series must state the colour of its name.
- The levels follow the axis that the chart shows. An axis that takes its ends
  from the data moves each band when the data changes. A panel that states
  `min` and `max` keeps each band at one place.
- A level can lie outside the axis. The outer band of a blend then ends at
  that level, so the anchors stay in order.
- A panel that embeds `TimeSeriesPanel` can pass a gradient that
  `Gradient::check` rejects. The panel then draws no gradient.
- A blend and a `#rrggbb` colour write 24-bit colours. A terminal that holds
  16 colours alone can draw such a colour in another colour. No reader
  measured such a terminal.
- A marker of half blocks holds two halves in one cell. Both halves take the
  colour of the row of cells, so that marker shows no finer step than the
  other markers.
- The scene `app` draws the built-in dashboard over the data source testdata,
  so its picture changed. The new scene `gradient` shows the steps and the
  blend side by side.
- **The levels of a panel in bits count bits.** [ADR 0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md)
  states that a limit of the dashboard file uses the unit that the screen
  shows. The stated levels of a gradient follow that rule. A panel that shows
  bits reads each stated level as a count of bits. The chart divides each
  level by 8 before it compares the level with the axis, which holds bytes.
  Levels that the file does not state are equal parts of the axis, and they
  do not change. A panel that shows no bits reads its levels as before.

## Measurements

The author removed each rule from the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one rule and the
tests that failed.

| rule taken out | the tests that failed |
|---|---|
| `color_at` returns the first colour for each value | `three_colours_with_no_level_divide_the_axis_into_thirds`, `stated_levels_replace_the_equal_parts`, `a_value_on_a_level_takes_the_higher_colour`, `two_colours_divide_the_axis_into_halves`, `five_colours_divide_the_axis_into_fifths`, `the_thirds_follow_an_axis_that_does_not_start_at_zero`, `a_step_of_a_24_bit_colour_keeps_that_colour`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_chart_with_stated_levels_starts_each_colour_at_its_level`, `a_panel_that_states_gradient_true_draws_green_yellow_and_red`, `a_gradient_table_draws_the_colours_that_it_states`, and the doctest of `Gradient::on_axis` |
| the equal parts divide the axis by `n + 1` | `three_colours_with_no_level_divide_the_axis_into_thirds`, `two_colours_divide_the_axis_into_halves`, `five_colours_divide_the_axis_into_fifths`, `the_thirds_follow_an_axis_that_does_not_start_at_zero`, `a_blend_shows_the_pure_colour_at_each_anchor`, `a_blend_mixes_the_two_colours_between_two_anchors`, `a_blend_of_a_name_uses_the_fixed_parts_of_that_name`, `a_blend_returns_a_24_bit_colour_for_every_value`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, and the doctest of `Gradient::on_axis` |
| a value on a level takes the lower colour | `a_value_on_a_level_takes_the_higher_colour`, `two_colours_divide_the_axis_into_halves`, `a_chart_with_stated_levels_starts_each_colour_at_its_level` |
| the gradient also colours a chart of two series | `a_gradient_leaves_a_chart_of_two_series_as_it_is` |
| the gradient sets the colour of each cell of a row of the plot | `a_gradient_changes_no_cell_of_the_border_the_axes_and_the_labels` |
| a blend returns the colour of the step | `a_blend_mixes_the_two_colours_between_two_anchors`, `a_blend_of_a_name_uses_the_fixed_parts_of_that_name`, `a_blend_puts_each_anchor_in_the_middle_of_a_stated_band`, `a_blend_returns_a_24_bit_colour_for_every_value`, `a_level_outside_the_axis_keeps_a_blend_in_order`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, `a_blend_draws_more_colours_than_the_gradient_states` |
| the mix of a blend stays at the lower colour | `a_blend_mixes_the_two_colours_between_two_anchors`, `a_blend_of_a_name_uses_the_fixed_parts_of_that_name`, `a_blend_puts_each_anchor_in_the_middle_of_a_stated_band`, `a_level_outside_the_axis_keeps_a_blend_in_order`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, `a_blend_draws_more_colours_than_the_gradient_states` |
| a blend keeps the name of a colour at an anchor | `a_blend_returns_a_24_bit_colour_for_every_value`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, `a_blend_draws_more_colours_than_the_gradient_states` |
| no error for a gradient on a panel of another kind | `validate_returns_an_error_for_a_gradient_on_a_panel_that_is_not_a_time_series` |
| no error for fewer than two colours | `check_returns_an_error_for_fewer_than_two_colours`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel`, `on_axis_returns_none_for_a_gradient_that_is_not_correct`, `a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient` |
| no error for a colour that no rule knows | `check_returns_an_error_that_lists_the_colours`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel`, `on_axis_returns_none_for_a_gradient_that_is_not_correct`, `a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient` |
| no error for a wrong count of levels | `check_returns_an_error_for_a_wrong_count_of_levels`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel`, `on_axis_returns_none_for_a_gradient_that_is_not_correct`, `a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient` |
| no error for a level that is not finite | `check_returns_an_error_for_a_level_that_is_not_finite`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel` |
| no error for levels that do not rise | `check_returns_an_error_for_levels_that_do_not_rise`, `validate_returns_each_error_of_a_gradient_with_the_title_of_the_panel` |
| `on_axis` does not call `check` | `on_axis_returns_none_for_a_gradient_that_is_not_correct`, `a_gradient_that_is_not_correct_draws_the_chart_with_no_gradient` |
| the short form `#fff` is a colour | `parse_returns_none_for_a_text_that_is_not_a_colour` |
| the value `false` gives the default gradient | `the_value_false_and_no_field_both_give_no_gradient`, `a_panel_that_states_no_gradient_draws_the_colour_of_the_series` |
| the value of a row is the value at the top of the row | `the_value_of_a_row_is_the_value_at_the_middle_of_that_row`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_chart_with_stated_levels_starts_each_colour_at_its_level`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band` |
| the rows of the plot lose their last row | `the_rows_of_the_plot_lie_between_the_top_border_and_the_axis_of_time`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_chart_with_stated_levels_starts_each_colour_at_its_level`, `a_blend_writes_a_different_colour_in_two_rows_of_one_band`, `a_series_that_stays_low_shows_the_first_colour_of_the_gradient_alone`, `a_panel_that_states_gradient_true_draws_green_yellow_and_red`, `a_gradient_table_draws_the_colours_that_it_states`, `a_blend_draws_more_colours_than_the_gradient_states` |
| the background of a half block keeps its colour | `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band` |
| a name becomes a 24-bit colour in a gradient of steps | `a_name_of_a_gradient_stays_the_colour_of_that_name_in_the_terminal`, `a_chart_of_one_series_shows_each_colour_of_the_gradient_in_a_band`, `a_chart_with_stated_levels_starts_each_colour_at_its_level`, `a_series_that_stays_low_shows_the_first_colour_of_the_gradient_alone`, `a_panel_that_states_gradient_true_draws_green_yellow_and_red`, `a_gradient_table_draws_the_colours_that_it_states` |
| the view gives no gradient to the chart | `a_panel_that_states_gradient_true_draws_green_yellow_and_red`, `a_gradient_table_draws_the_colours_that_it_states`, `a_blend_draws_more_colours_than_the_gradient_states` |
| the panel `cpu` states no gradient | `only_the_panel_of_the_processor_states_a_gradient_and_its_axis_runs_from_0_to_100` |
| the panel `cpu` states no `min` and no `max` | `only_the_panel_of_the_processor_states_a_gradient_and_its_axis_runs_from_0_to_100` |

The time of one draw, on macOS arm64, with release 1.100.0 and a release
build. The chart holds one series of 300 points on a panel of 110 by 32 cells,
with the braille marker. Each number is the mean of 2000 draws, and the table
gives the result of two runs.

| chart | time for one draw |
|---|---|
| no gradient | 161 to 166 microseconds |
| a gradient of steps | 437 to 441 microseconds |
| a blend | 440 to 448 microseconds |

The picture `docs/media/gradient.gif` holds 20,085 bytes, and
`docs/media/demo.gif` holds 197,409 bytes. Both are under the limit of 200
kilobytes.

## Designs that the project rejected

- **The colour follows the value at that time.** The whole column below the
  line then takes the colour of the value at that moment. The user chose bands
  across the chart, which show the height of each part of a peak.
- **Every series uses the gradient.** A reader then cannot tell two series
  apart by colour, and the legend names each series in one plain colour.
- **Flat fields such as `gradient_colors`.** The panel would gain four fields
  for one feature. The user chose one table.
- **A list of levels in the style of `[[panel.threshold]]`.** Each entry would
  state a value and a colour. Equal parts of the axis then need a second form,
  because an entry must state a value.
- **The theme names `warning` and `critical` as colour values.** A gradient
  needs a cool colour too, and the theme holds no such name. Two kinds of name
  for one field are also a second thing to document and test.
- **Cyan as the cool colour.** Cyan is the colour of the first series of the
  theme, so a calm chart would look as before. The user chose green, yellow,
  and red, which agree with the colours of the stat panel `cpu now`.
- **A canvas of the project that paints each dot in its own colour.** It would
  copy the layout, the axes, and the marker code of ratatui. ADR 0096 rejected
  the same design for the same reason.
- **The rows of the plot from the layout rules of ratatui.** The panel would
  copy the arithmetic that places the axes and the labels, and a new release
  of ratatui could change it with no error. The probe reads the place from
  ratatui itself.
