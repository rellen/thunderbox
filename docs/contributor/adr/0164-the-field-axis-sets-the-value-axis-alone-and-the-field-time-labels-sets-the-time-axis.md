# ADR 0164: The field axis sets the value axis alone, and the field time_labels sets the time axis

| field | value |
|---|---|
| Status | Accepted. [ADR 0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) replaces the rule for the texts of the field `time_labels`. |
| Recorded | 2026-12-08 |
| Source | new |
| Code | `ChartAxis`, `TimeLabelPlace`, and the field `Panel::axis` and the field `Panel::time_labels` in `crates/thunderbox-core/src/dashboard.rs`; `TimeSeriesPanel::draws_the_axis_of_time`, `parts_with_labels`, `parts_inside`, and `ChartParts::draw_ends` in `crates/thunderbox-widgets/src/timeseries.rs`; `StripPanel::time_rows` in `crates/thunderbox-widgets/src/strip.rs`; the panel `network` in `crates/thunderbox/src/default.toml`; `scripts/record-demo.py`; `dashboards/strip.toml` |
| Tests | `the_axis_inside_draws_the_exact_rows_of_each_text_of_time_labels`, `the_axis_full_draws_the_exact_rows_of_the_texts_below_and_in_the_line`, `the_axis_full_with_no_time_axis_draws_a_value_axis_and_no_time_axis`, `a_chart_that_states_the_axis_inside_and_no_place_draws_the_time_axis_below`, `the_axis_inside_right_draws_the_time_axis_that_time_labels_states`, `a_chart_with_no_time_axis_gives_the_rows_of_that_axis_to_the_plot`, and `the_axis_full_keeps_the_columns_of_the_plot_when_the_chart_draws_no_time_axis` in `crates/thunderbox-widgets/src/timeseries_time_axis_tests.rs`; `a_strip_with_the_time_labels_none_draws_no_time_axis_with_each_value_axis` and `a_strip_with_the_axis_inside_and_no_place_draws_the_time_axis_below` in `crates/thunderbox-widgets/src/strip_tests.rs`; `a_time_series_panel_reads_each_text_of_the_field_axis_and_writes_it_back`, `the_reader_rejects_a_text_of_axis_that_is_not_one_of_the_accepted_texts`, `a_time_series_panel_reads_each_text_of_the_field_time_labels_and_writes_it_back`, `the_reader_rejects_a_text_of_time_labels_that_is_not_one_of_the_three_texts`, `validate_accepts_each_text_of_time_labels_with_each_text_of_axis`, and `a_panel_that_states_the_axis_inside_and_no_time_labels_states_no_place` in `crates/thunderbox-core/src/dashboard.rs`; `validate_accepts_each_text_of_time_labels_with_an_axis_inside_a_strip` in `crates/thunderbox-core/src/strip_tests.rs`; `the_old_name_inside_with_time_draws_the_same_screen_as_the_axis_inside`, `a_file_with_the_axis_inside_and_no_time_labels_draws_the_time_axis`, and `the_place_none_draws_no_time_axis_with_each_value_of_the_axis` in `crates/thunderbox-dashboard/tests/time_labels_in_line.rs`; `only_the_panels_cpu_and_user_and_system_and_memory_state_the_time_labels_in_the_line` and `the_panel_network_draws_no_axis_of_time` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

## Context

The owner said that `axis = "inside"` "seems badly named", and asked how the
field works for the time axis. One field set both axes, and each value named
the value axis only (ADR 0126):

| value | value axis | time axis |
|---|---|---|
| `"full"` (default) | a label column and a line | a line and labels |
| `"inside"` | the two ends inside the plot, at the left | none |
| `"inside right"` | the two ends inside the plot, at the right | none |
| `"inside with time"` | as `"inside"` | a line and labels |

ADR 0142 then added the field `time_labels`, with the values `"below"` and
`"in the line"`. Two fields therefore set the time axis. The name of a value of
`axis` did not tell a reader what the value did to the time axis. The owner saw
a sketch of each design and chose design B on 2026-12-08.

## Decision

1. The field `axis` sets the value axis alone. It holds `"full"` (default),
   `"inside"`, or `"inside right"`.
2. The field `time_labels` sets the time axis alone. It holds `"below"`
   (default), `"in the line"`, or the new value `"none"`. The value `"none"`
   draws no line and no label of the time axis. The plot takes those rows, as
   the plot of `axis = "inside"` did before this record.
3. The default of `time_labels` is `"below"` for every value of `axis`. A file
   that states `axis = "inside"` or `axis = "inside right"` and no
   `time_labels` therefore draws a time axis from now on. That change alters
   the screen, and it returns no error. The owner chose it, so that each field
   means one thing, and no rule links the two defaults.
4. The text `axis = "inside with time"` still loads, as an old name for
   `axis = "inside"`. With rule 3, the old name draws the screen that it drew
   before. `Dashboard::to_toml` writes `"inside"`.
5. Every pair of the two fields is valid. The pair `axis = "full"` and
   `time_labels = "none"` draws a value axis and no time axis.
6. An unknown text of either field returns an error when the file loads. The
   error names each text that the field accepts. The error of `axis` lists
   `full`, `inside`, `inside with time`, and `inside right`, because the old
   name is an accepted text. The error of `time_labels` lists `below`,
   `in the line`, and `none`.
7. The split holds for each kind of panel that reads the two fields:
   - A time series panel draws the time axis that `time_labels` states, for
     every value of `axis`.
   - A strip panel passes both fields to each chart. ADR 0149 states that only
     the last chart draws the time axis. The field `time_labels` of the strip
     panel sets the axis under that chart. The value `"none"` gives that axis
     0 rows, so each chart of the strip draws no time axis.
8. The public types of `thunderbox-core` change, so this record changes the
   public API of that crate:
   - `ChartAxis` loses the variant `InsideWithTime`. The function
     `ChartAxis::draws_the_axis_of_time` goes with it.
   - `TimeLabelPlace` gains the variant `Hidden`, which the file writes as
     `"none"`.
   - The widgets read the time axis from `TimeLabelPlace` alone.
   - The compiler returns an error for a program that matches `ChartAxis` with no
     wildcard arm.
9. `Dashboard::validate` no longer returns an error for `time_labels` on a
   panel that states `axis = "inside"` or `axis = "inside right"`. Both
   fields are valid together.

This record replaces rule 2 of ADR 0126 and the value `"inside with time"`.
This record also replaces rules 1, 2, and 3 of ADR 0142, which tie the field
`time_labels` to the value of `axis`. Each other rule of ADR 0126 and of
ADR 0142 holds.

## Consequences

- A file that states `axis = "inside"` or `axis = "inside right"` and no
  `time_labels` changes its screen. Its plot loses the rows of the time axis.
  The author adds `time_labels = "none"` to keep the old screen.
- This repository kept each screen. The panel `network` of the built-in
  dashboard states `time_labels = "none"`. `scripts/record-demo.py` and
  `dashboards/strip.toml` state it beside each `"inside"` and `"inside right"`
  that drew no time axis, and they write `"inside"` where they wrote
  `"inside with time"`. The pages of `docs/user` state the new default.
- A file with `axis = "inside with time"` draws the same screen as before, and
  the program writes it back as `"inside"`.
- The error text of `axis` lists four texts, and one of them is the old name.
- The widgets hold one rule for the time axis. `draws_the_axis_of_time` reads
  the place of the labels, and it ignores the value of `axis`.
- A later change that adds a value to `axis` adds no rule for the time axis.

## Measurements

- The red run: the stage that wrote the tests first added the variant
  `TimeLabelPlace::Hidden` as a stub that drew the labels below the line. 15
  tests failed: 3 of the core, 7 of the widgets, 3 of `time_labels_in_line.rs`,
  and 2 of the built-in dashboard.
- The 4.3 mutations of CLAUDE.md: a reader took each rule out in turn and ran
  `cargo test --no-fail-fast`:

  | mutation | tests that failed |
  |---|---|
  | `"none"` draws a time axis | 19 |
  | the default place is `"none"` | 186 |
  | the old name `"inside with time"` does not load | 7 |
  | the writer writes the old name | 1 |
  | a strip gives 2 rows to a time axis that `"none"` removes | 0, then 1 |
  | an `inside` chart draws no time axis | 29 |
  | the chart `full` with `"none"` pads no label column | 0, then 1 |
  | the panel `network` states no `time_labels` | 2 |
  | the chart `full` with `"none"` gives ratatui the time labels | 2 |
  | an `inside right` chart draws no time axis | 5 |
  | `"none"` is not a text of `time_labels` | 65 |
  | a strip draws the time axis under every chart | 14 |

  Two mutations failed no test at first. A strip that gave 2 rows to a time
  axis that `"none"` removes still drew no time axis, because the last chart
  took those rows. Only the split of the rows between the charts changed, and
  no test read that split. The test `a_strip_with_the_time_labels_none_draws_no_time_axis_with_each_value_axis`
  now compares the rows that the three charts take. The other mutation was a
  chart `full` with the place `"none"` that padded no label column. No test
  failed, because the value labels were as wide as the first time label. The
  test
  `the_axis_full_keeps_the_columns_of_the_plot_when_the_chart_draws_no_time_axis`
  now uses a clock label that is wider than the value labels.
- The scenes `axis_inside`, `strip`, and `app` draw the same screen as the
  pictures of `docs/media`, apart from the clock and the data. The project
  kept the three pictures.

## Designs that the project rejected

- One field for both axes, which is the design of today. The name of each
  value hides what the value does to the time axis, and a reader cannot learn
  that from the name.
- Design A: the default of `time_labels` depends on `axis`. The default would
  be `"none"` for `"inside"` and `"inside right"`, and `"below"` for the other
  values. No file would change its screen. The fault is that the link between
  the two axes stays hidden in a rule about defaults. A reader of a file that
  states `axis = "inside"` cannot see whether it draws a time axis.

## The question that remains

The value `"none"` removes the line of the time axis as well as the labels. The
name `time_labels` then fits the value badly. A later record can rename the
field to `time_axis`, and the old name could still load. The owner has not
decided this, and this record does not build it.
