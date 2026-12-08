# ADR 0154: A header of a strip chart that drops its names shows the title and the total

| field | value |
|---|---|
| Status | Accepted. [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) replaces the rule for the forms with the names of the series. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the width of the total. |
| Recorded | 2026-12-04 |
| Source | The owner of the project answered "Title and the total" on 2026-12-03. |
| Code | `header` in `crates/thunderbox-widgets/src/strip.rs`; `TimeSeriesPanel::legend_total` and `LegendTotal` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | `a_header_that_does_not_fit_drops_the_values_then_the_names_then_the_top_then_the_total`, `a_header_with_no_top_goes_from_the_names_to_the_total_alone`, `a_header_with_no_total_goes_from_the_names_to_the_title_alone`, `a_header_with_no_title_starts_with_the_names_or_the_total`, `a_header_never_draws_the_marks_with_no_names`, `the_header_of_a_stacked_chart_with_a_declared_top_shows_the_title_and_the_total`, `the_header_of_a_stacked_chart_with_no_declared_top_shows_no_top`, `the_top_comes_from_the_max_of_the_chart_before_the_max_of_the_columns`, `the_header_of_a_chart_that_does_not_stack_shows_the_first_series_as_the_total`, `the_header_of_a_diverging_chart_shows_the_first_series_above_the_zero_line`, `the_header_of_each_chart_of_the_panel_follows_the_rules_of_the_forms`, `the_total_takes_the_number_format_of_the_chart`, `a_stacked_chart_with_a_hole_in_the_newest_column_adds_the_newest_value_of_each_series`, `a_stacked_chart_adds_a_value_below_zero_as_zero`, and `a_chart_with_no_value_shows_the_title_alone` in `crates/thunderbox-widgets/src/strip_tests.rs`; `the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md), [ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md) |

## Context

[ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md)
makes a header that does not fit drop the values, then the names, then the
marks. The built-in memory panel
([ADR 0152](0152-the-built-in-dashboard-shows-the-memory-in-a-strip-panel.md) and
[ADR 0153](0153-the-built-in-memory-panel-splits-the-memory-in-use-and-it-drops-the-swap-traffic.md))
is about 36 cells wide. The header of its chart `ram` cannot hold the names of
four bands, so it drew `ram` and four coloured squares. The owner saw the
screen and asked what the squares are. Four colours with no names tell a reader
nothing.

The owner chose a header that shows the title and the total in place of the
marks alone.

## Decision

The function `header` draws the first of these forms that fits the row:

1. The full form: `ram ■cache 9.1Gi ■wired 5.5Gi ■apps 20.3Gi`.
2. The names: `ram ■cache ■wired ■apps`.
3. The title, the total, and the top: `ram 34.9Gi of 64Gi`.
4. The title and the total: `ram 34.9Gi`.
5. The title alone: `ram`.
6. The title that the function `clip` cuts, when the title alone does not fit.

The header never draws the marks with no names. The rules of the total:

1. The total of a stacked chart (`stack_series = true`,
   [ADR 0140](0140-a-chart-can-stack-its-series.md)) is the sum of the newest
   values of its series. That sum is the top edge of the stack.
2. The total of a chart that does not stack is the newest value of its first
   series. The total of a diverging chart
   ([ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md)) is the
   newest value of its first series above the zero line.
3. A chart that holds no value has no total. A diverging chart with no series
   above the zero line has no total either. The header of such a chart skips
   the forms 3 and 4, and it takes the form 5.
4. The top is the `max` of the chart, or else the `max` of the panel. That
   value reaches the chart through the field `max` of its options. When neither
   states a `max`, the top is the largest `max` that the columns declare
   ([ADR 0140](0140-a-chart-can-stack-its-series.md)). The top of a diverging
   chart reads the columns above the zero line only, as its upper side does.
   A top that comes only from the round end of the data is not shown, because
   it is not a fact of the machine. A chart with a total and no top skips the
   form 3.
5. The total and the top take the number format of the chart: its unit, its
   scale, its short form, and its decimals. They use the same format as the
   values of the full form.
6. The header of every chart of a strip panel follows these rules, not only
   the first chart.

The owner left one case open: a stacked chart whose series hold a hole in the
newest column. The project decides this rule. Each series adds its newest value
that exists, which is the value that its name shows in the full form. The total
then equals the sum of the numbers that a reader sees in the full form. A value
below 0 adds 0, as the stack does
([ADR 0140](0140-a-chart-can-stack-its-series.md)).

This record replaces the rule of
[ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md)
for the short forms of the header. Each other rule of ADR 0149 holds.

## Consequences

- The built-in memory panel shows `ram 11Gi of 16Gi` in the scene `app`. A
  reader sees how much memory the four bands hold, and how much the machine
  has. The names stay one key press away: the key `z` shows the full form.
- A form can be wider than the form before it. For example `ram 34.9Gi of
  64Gi` holds 18 cells, and `ram ■a ■b` holds 10 cells. The header takes the
  first form that fits, so the names win while they fit.
- The sum of a stacked chart can differ from the top edge that the plot draws at
  the newest column. A hole in the newest column of one series cuts the top edge
  there, and the total keeps the older value of that series.
- The total of a chart that does not stack is the first series alone. A reader
  who needs a sum of several series stacks the chart.
- A change to `TimeSeriesPanel::legend_total` must keep the rule of each
  chart kind. The method reads the same data as `legend_entries`, so the two
  methods give one number for one series.

## Measurements

**The red run.** The tests came first. A stub of `legend_total` that returned
`None` and a `header` that ignored the total let the tests compile. The first
run of `cargo test -p thunderbox-widgets --lib strip` failed 13 of 59 tests. The
test `the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts`
failed with the header `ram ■■■■` against the code of before. After the change
each of them passes.

**The test check.** A reader took each rule out of the code in turn and ran
`cargo test --no-fail-fast` for the library of `thunderbox-widgets` and for the
test target `default_dashboard`. Each rule failed at least one test:

| rule taken out | tests that failed |
|---|---|
| the form of marks alone returns after the other forms | 9 |
| the form 3 (the total and the top) leaves | 8 |
| the form 4 (the total alone) leaves | 8 |
| a chart that does not stack adds all its series | 4 |
| a stacked chart does not add its series | 6 |
| the top comes from the round end of the data | 3 |
| the top ignores the `max` of the chart | 1 |
| a diverging chart takes its first series, below the zero line or not | 2 |
| the total uses a fixed format | 9 |
| a chart with no value gets a total | 1 |
| a series with no value in the newest column adds nothing | 1 |
| only the first chart of the panel shows a total | 1 |
| a value below 0 adds itself | 1 |
| the top of a diverging chart reads every column | 1 |

The first run of the rule "a value below 0 adds itself" failed no test, so the reader added the
test `a_stacked_chart_adds_a_value_below_zero_as_zero`.

**The panel in its place.** The test
`the_panel_memory_shows_the_chart_ram_and_a_note_for_the_other_charts` draws the
built-in dashboard over the data source testdata. That source declares 16 Gi as
the total memory. The test reads the header `ram` followed by a number and
`Gi of 16Gi`. The numbers are invented.

**The pictures.** The scene `app` changes: the header of `ram` reads
`ram 11Gi of 16Gi`. The new `docs/media/demo.gif` holds 202,418 bytes, and the
limit of ADR 0130 is 250,000 bytes. The old picture held 206,720 bytes. The
scene `strip` reads `dashboards/strip.toml`. Each header of that scene shows its
full form, so its picture stays as it is.
