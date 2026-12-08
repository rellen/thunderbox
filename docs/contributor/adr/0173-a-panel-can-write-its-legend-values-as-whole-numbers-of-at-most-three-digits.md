# ADR 0173: A panel can write its legend values as whole numbers of at most three digits

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-08 |
| Source | The owner of the project saw the top border of the panel `network`, which read `■in   9.2Ki/s ■out   6.9Ki/s`, and wrote "round the network in and out to whole number, three sig figs, so the number is max 3 characters wide" on 2026-12-08. |
| Code | The field `legend_decimals` of `Panel` and its two checks in `crates/thunderbox-core/src/dashboard.rs`; `TimeSeriesPanel::legend_decimals`, `TimeSeriesPanel::legend_format`, `TimeSeriesPanel::legend_entries`, `TimeSeriesPanel::legend_total`, and `TimeSeriesPanel::value_width` in `crates/thunderbox-widgets/src/timeseries.rs`; `scaled_down` and `NumberFormat::widest_label` in `crates/thunderbox-widgets/src/value.rs`; `time_series` in `crates/thunderbox-dashboard/src/view.rs`; the panel `network` in `crates/thunderbox/src/default.toml` |
| Tests | The tests of `crates/thunderbox-core/src/chart_legend_tests.rs` whose names hold `legend_decimals`; the tests of `crates/thunderbox-widgets/src/timeseries_legend_tests.rs` whose names hold `whole_numbers` or `legend_decimals`; `a_format_with_no_decimal_place_writes_at_most_three_digits_with_the_next_letter`, `a_format_with_no_decimal_place_writes_the_missing_symbol_for_a_value_that_is_not_finite`, `the_automatic_form_writes_no_four_digits_from_1000_to_1023`, and `the_widest_label_of_a_count_of_bytes_with_no_decimal_place_holds_three_digits` in `crates/thunderbox-widgets/src/value.rs`; `a_rate_with_no_decimal_place_plans_the_width_of_three_digits` in `crates/thunderbox-widgets/src/plan.rs`; `only_the_panel_network_states_legend_decimals_0` and `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app` in `crates/thunderbox/tests/default_dashboard.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0065](0065-no-panel-cuts-a-number.md), [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md), [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md), [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md), [ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md) |

## Context

[ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)
gives each value of a legend in the border the format of the axis of values.
A rate in the short form then reads `9.2Ki/s`, and
[ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)
plans 9 cells for it, the width of `999.9Mi/s`. The owner wants a whole number
of at most three digits: `9Ki/s`, `92Ki/s`, `920Ki/s`, and `1Mi/s`.

A reader checked four facts of the code before the change:

1. A format that states `decimals = Some(0)` already writes that form.
   `scaled_down` of `value.rs` takes the next letter when the rounded number
   reaches 1000. The values 999.6 Ki/s, 1000 Ki/s, and 1023.9 Ki/s all read
   `1Mi/s`.
2. `NumberFormat::widest_label` plans 3 digits for such a format, so a rate in
   the short form plans the 7 cells of `999Ki/s`.
3. The automatic form never writes four digits either. A value from 1000 to
   1023 of one letter takes the next letter, on both scales. The test
   `the_iec_scale_keeps_three_digits_in_the_whole_part` holds that fact for
   bytes, and the test `the_automatic_form_writes_no_four_digits_from_1000_to_1023`
   holds it for a rate. Only the letter `P` keeps four digits, because no larger
   letter exists. The 1000 rule therefore needs no change of the automatic form.
4. The field `decimals` of a panel reaches every number of the panel. The
   labels of the axis of values read it. The function `two_digits_up` of
   `axis.rs` reads it too. That function rounds the end of an axis that follows
   a percentile by the number that the label writes
   ([ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md)).

The owner asked for the legend alone. The field `decimals` therefore changes
more than the owner asked for. The section Measurements gives the change.

## Decision

1. The field `legend_decimals` of a time series panel states the number of
   decimal places of the values in the legend in the border. The type is the
   type of `decimals`. A panel that states no value writes the legend values in
   the format of the axis of values, as before.
2. The value `0` writes each legend value as a whole number of at most three
   digits, with the letter of its scale. This rule is the rule of
   `NumberFormat` for `decimals = Some(0)`, and it stays in `value.rs`, so any
   panel can state it with the field `decimals`. The rule holds these cases:
   - A number that rounds to 1000 takes the next letter: 1000 Ki/s and
     1023.9 Ki/s read `1Mi/s`.
   - A value below 1 of the base unit reads `0/s`.
   - A value that is not finite reads the symbol `—`
     ([ADR 0065](0065-no-panel-cuts-a-number.md)).
3. `TimeSeriesPanel::legend_format` takes the format of the axis of values and
   replaces its `decimals`. `legend_entries`, `legend_total`, and `value_width`
   read it. Each legend value and its planned width therefore agree. The label
   column and the labels of the axis keep the format of the axis, so
   `planned_width` does not read the field.
4. The planned width follows the form. A rate in the short form with
   `legend_decimals = 0` plans the 7 cells of `999Ki/s`. A known range plans
   the widest text of the range, as [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)
   states. A legend with the whole numbers needs 40 cells for the names with
   the values, and 37 cells for the triangles with the values. The legend
   without the field needs 44 cells and 41 cells.
5. `Dashboard::validate` returns an error in two cases. The first case is a
   panel of another kind that states the field. The second case is a time series
   panel whose legend is not `"border"`, because only that legend shows values.
   A person who writes the field there expects a change that the panel never
   draws.
6. The panel `network` of the built-in dashboard states `legend_decimals = 0`.
   The panel `user+system` states no field, because a share holds whole
   numbers already.
7. A strip panel states no field, so the header row of a strip chart keeps the
   format of its chart. `legend_total` reads `legend_format` too, so that the
   sum and the values of one chart agree.

### The result on the screen

The scene `app` draws the panel `network` in 37 cells. The legend there now
shows the triangles with the values, `■▼   9Ki/s ■▲   7Ki/s`, and it showed the
names alone, `■in ■out`, before. The key `z` shows the names with the values,
`■in   9Ki/s ■out   7Ki/s`. Each value keeps 7 cells, so a value of one digit
takes spaces at its left, and no mark moves while a value changes
([ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)).
The legend does not show `■in 9Ki/s ■out 7Ki/s` with one space. A value that
takes one space would move the next mark each time a value changes width.

### The rules of older records that this record changes

- The rule of ADR 0159 that each legend value takes the format of the axis of
  values holds only for a panel that states no `legend_decimals`.
- Each other rule of ADR 0159, ADR 0161, ADR 0165, ADR 0166, and ADR 0167
  holds. The width of a value still follows its format. The labels of the axis
  and the ends of an axis that follows a percentile keep their form.

## Consequences

- A person can write whole numbers in the legend, and keep the decimal places
  on the axis. A person who wants whole numbers everywhere states `decimals`
  too.
- Only the value `0` gives the rule of three digits. The value `1` writes
  `9.2Ki/s`, and it plans the width of `999.9Mi/s`.
- A value below 0 writes a sign, and the sign needs one cell more than the
  planned width. A series below the zero line holds positive values, so the
  panel `network` writes no sign. A legend value that is wider than its width
  shows the symbol `—`, as [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md)
  states for each value.
- The number of the legend and the number of the axis can differ. The legend
  reads `7Ki/s` where the axis reads `6.9Ki/s`. A reader sees the difference
  as the price of the short number.
- A new kind of panel that writes a legend in the border calls
  `TimeSeriesPanel::legend_format`, and not `format_for` alone, so that the
  field applies.

## Measurements

The scene `app` draws the panel `network` in 110 columns of the built-in
dashboard. The measured panel holds 37 cells.

The test `the_panel_network_draws_its_time_axis_on_its_zero_line_at_the_size_of_the_scene_app`
shows the effect of the field `decimals = 0` on the same panel. A reader took
the line `legend_decimals = 0` out of the panel and wrote `decimals = 0` in its
place. The label at the bottom of the lower side then read `2Ki/s`, and it read
`1.3Ki/s` with the field of this record. The end of that side takes the number
that the label writes. It rose from 1.3 Ki/s to 2 Ki/s, and the cells of the
plot changed. The legend field changes none of those rows. The test
`the_field_legend_decimals_changes_the_legend_and_no_other_row` compares every
row except the top border.

A reader took each rule out of the code in turn, as section 4.3 of CLAUDE.md
asks, and ran `cargo test --no-fail-fast`. The first column names the rule that
the reader took out:

| rule taken out | the tests that fail |
|---|---|
| `legend_format` ignores the field | 6 tests of `timeseries_legend_tests.rs`, and `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app` |
| `view.rs` does not pass the field | `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app` |
| `value_width` ignores the field | the same 7 tests as the first row |
| `legend_total` ignores the field | `the_total_of_a_chart_takes_the_form_of_the_legend_decimals` |
| the label column reads the field | `the_field_legend_decimals_changes_the_legend_and_no_other_row` |
| `Dashboard::validate` does not check the kind | `validate_returns_an_error_for_legend_decimals_on_a_panel_that_is_not_a_time_series` |
| `Dashboard::validate` does not check the border | `validate_returns_an_error_for_legend_decimals_when_the_legend_is_not_in_the_border` |
| `scaled_down` does not take the next letter | 9 tests, among them `a_format_with_no_decimal_place_writes_at_most_three_digits_with_the_next_letter` and `a_legend_with_whole_numbers_writes_at_most_three_digits_for_each_value` |
| `widest_label` plans 4 digits for a format that states no place | 41 tests, among them `a_rate_with_no_decimal_place_plans_the_width_of_three_digits` and `the_top_border_of_network_with_whole_numbers_takes_each_form_at_its_width` |
| the built-in dashboard states no field | `only_the_panel_network_states_legend_decimals_0` and `the_panel_network_writes_whole_numbers_in_its_legend_at_the_size_of_the_scene_app` |

## Designs that the project rejected

- **The field `decimals = 0` on the panel `network`.** The field works with no
  new code. It also changes the labels of the axis and the ends of an axis that
  follows a percentile. The measurement above shows that the lower end
  changes from `1.3Ki/s` to `2Ki/s`. The owner asked for the legend alone.
- **A field that states the significant digits, as `legend_digits = 3`.** A
  number of three significant digits reads `9.20Ki/s`, `92.0Ki/s`, and
  `920Ki/s`. Its width is 9 cells for a number below 100, so it does not give
  the width that the owner wants.
- **A change of the automatic format for every panel.** The panels `stat`,
  `gauge`, and the table panel need the decimal places that they write today.
  The change would alter each of them for one legend.
- **A shorter planned width without a field.** A legend that plans 7 cells for
  a format that writes decimal places would show `—` for a value such as
  `15.9Ki/s`. [ADR 0065](0065-no-panel-cuts-a-number.md) forbids that cut.
