# ADR 0166: The values of a legend and of a strip header take a width that is planned ahead

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-08 |
| Source | The owner of the project saw the legend in the top border of the panels `user+system` and `network`, and wrote "we need to fix widths of the numbers to avoid the jank". The principle of [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) is the owner's: "I feel like we need to always plan ahead and specify a fixed width for numbers". |
| Code | `Known::Range`, `widest_in_range`, `sizes_to_write`, and `fit_number` in `crates/thunderbox-widgets/src/plan.rs`; `NumberFormat::letters` in `crates/thunderbox-widgets/src/value.rs`; `TimeSeriesPanel::value_width`, `TimeSeriesPanel::known_values`, `TimeSeriesPanel::legend_entries`, and `TimeSeriesPanel::legend_total` in `crates/thunderbox-widgets/src/timeseries.rs` |
| Tests | The tests of `crates/thunderbox-widgets/src/plan.rs` whose names hold `range` or `number`; `the_top_border_of_user_and_system_keeps_its_form_over_20_frames_from_5_to_100_percent`, `the_top_border_of_network_keeps_its_form_over_20_frames_of_bytes_per_second`, and the eight tests after them in `crates/thunderbox-widgets/src/timeseries_legend_tests.rs`; `the_header_of_the_chart_ram_keeps_its_form_while_its_values_change_width` and `a_header_takes_the_same_form_for_a_short_value_and_for_a_long_value` in `crates/thunderbox-widgets/src/strip_tests.rs`; the tests of `crates/thunderbox-dashboard/tests/legend_width.rs`; `the_legends_and_the_header_of_ram_keep_their_form_at_each_moment_of_the_scene_app` in `crates/thunderbox/tests/default_dashboard.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0065](0065-no-panel-cuts-a-number.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md), [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) |

## Context

[ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md)
writes the legend of a chart in the top border of its panel, and
[ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md) gives
it shorter levels of the names. The header row of a strip chart writes the
same entries, and it adds a total and a top
([ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md)).
The owner saw the legend move from one refresh to the next, and called that
motion "the jank". Two faults made it:

1. A value took the width of its text now. When `5%` became `12%`, each entry
   after it moved by one cell.
2. The legend and the header chose their form from the width of the texts
   now. A form could therefore change from one refresh to the next: a level of
   the names, or the form with the values.

The red run of this record measured both faults on the code of before. A
panel `user+system` of 37 cells, the width that the scene `app` gives it, drew
`╭─╮user+system╭──╮■sys 5% ■usr 95%╭─╮` for the shares 5 and 95. For the
shares 100 and 0 it drew `╭─╮user+system╭─╮■sys 100% ■usr 0%╭─╮`. The first
mark stood in the cell 18, and then in the cell 17.

[ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md)
states the principle: no width of a number on the screen comes from the value
that the screen shows now. It applied the principle to the label column, and
it named the legend and the strip header as the next places. Its agent also
noted that the numbers of an axis are not enough for a legend. A legend can
write any value of the range, such as `15.9Gi` under a top of `16Gi`.

## Decision

### The width of the values of one chart

1. Each value of the legend in the top border takes a width that the chart
   plans before the data arrives. Each value of the header of a strip chart
   does too.
   `TimeSeriesPanel::value_width` plans it with `plan_number_width`, in the
   order of ADR 0161:
   - a known range of the values (`Known::Range`);
   - else the widest text of the format (`Known::Format`).

   All the values of one chart take one width, because they share one format
   and one range.
2. No field of the file states this width. The field `label_width` does not
   serve, because it states the width of the label column. A strip panel and a
   stack under `align = "column"` give each chart one such width, so that the
   plots start at one cell. A value of a range can need more cells than the
   three labels of its axis: `15.9Gi` takes 6 cells, and `16Gi` takes 4. The
   variant `Known::Stated` stays ready for a later field.

### The known range of the values

3. `TimeSeriesPanel::known_values` reads the fields of the panel and the limits
   that the columns declare, and it reads no value of the data:
   - A chart that does not diverge takes the facts of the label column of
     ADR 0161. The top is the stated `max`, or else the largest value that a
     column declares. The bottom is the stated `min`, or else a declared
     smallest value of 0, or else 0 for a stacked chart. The top must lie above
     the bottom.
   - A diverging chart starts each side at 0. Each side that holds a series
     needs its end: the stated `max`, or else the largest value that the series
     of that side declare. The range runs from 0 to the larger end.
   - A top that follows a percentile (ADR 0157) does not matter here. The
     percentile moves the top of the axis, and the values still lie between the
     limits that the columns declare. The label column of ADR 0161 keeps its
     own rule for the percentile.

### The widest text of a range

4. `plan_number_width(format, Known::Range(low, high))` gives the width of the
   widest text that the format writes from `low` to `high`. That text can
   belong to any value of the range, and not only to the two ends. `widest_in_range` of `plan.rs` holds the rule. It
   writes each value of this list that lies inside the range with
   `NumberFormat::text`, and it takes the widest text:
   - the two ends;
   - for each letter of the scale, each count of whole digits, and 0, 1, and 2
     decimal places, the largest number that writes every digit: `9`, `9.9`,
     `99.9`, and `999`, with no letter, with `Ki`, and with each other letter;
   - for each letter and each count of places, the number one step of the
     last place below the top end, as `15.9Gi` below `16Gi`.

   Take one letter, one count of whole digits, and one count of places. Inside
   that part, a number that writes each digit as `9` writes the widest text,
   because the format removes no 0 at the end of it. The list then holds one
   of three things for each such part of the range:
   - its largest number;
   - or the top end and the number one step below it;
   - or the texts of the two ends, when the part is narrower than one step.

   A format that states its places writes each of them, so its width follows
   the count of whole digits alone. A number below 0 writes the sign and the
   text of its size. The rule therefore writes the sizes of the part below 0
   with the sign.
5. `NumberFormat::letters` of `value.rs` gives the rule the factor of the bits
   and the size of each letter of the scale. The method stands beside
   `NumberFormat::parts`, so the rule of each unit stays in one file. An end
   that is not finite gives the width of the format.

### The padding

6. `fit_number` of `plan.rs` writes each value in its planned width. A shorter
   value takes spaces at its left, inside its entry, so the mark and the name
   of the next entry never move. A wider value shows the symbol `—` with spaces
   at its left, because no panel cuts a number (ADR 0065). A value with no
   number gives the width in spaces.
7. `legend_entries` writes each value with `fit_number`. `legend_total` writes
   the total with the same width, because the total of a stack lies in the
   range of the axis. The top of a strip header (`of 16Gi`) is one number that
   a limit states. It takes the width of its own text through
   `Known::Numbers`, so it never takes spaces.

### The choice of the form

8. `forms`, `border_legend`, and `header` do not change. Each form now holds
   texts of planned widths, so the width of each form does not change with the
   data. For one width of the panel, the legend and the header therefore take
   the same form at each refresh. The levels of ADR 0165 and the forms of the
   total of ADR 0154 keep their order.
9. Before the first answer the panel writes `loading…` and no legend. The names
   of the series and the declared limits arrive with the answer, as rule 2 of
   ADR 0161 states for the label column. The first legend that the panel writes
   therefore already takes its planned form. A hole in the newest column gives
   the newest value that exists, as ADR 0154 states, in the planned width.

### The places that this record does not change

10. The box of ratatui (`legend = "box"`) writes the names alone and no value,
    so it has no width to plan.
11. The table panel and the top panel keep their numbers as they are. ADR 0161
    lists them among the places that do not follow the principle yet.

### The rules that this record replaces

- the rule of ADR 0159 that a value takes the width of its text;
- the paragraph "The limit of this record" of ADR 0165, the width of a value in
  the choice of a form;
- the rule 5 of ADR 0154 for the width of the total;
- the first two items of the list of ADR 0161 "The places that do not follow
  the principle yet".

Each other rule of the four records holds.

## Consequences

- The scene `app` gives the panel `user+system` 37 cells. Its legend now reads
  `■s  11% ■u  37%` at each refresh, in place of `■sys 19% ■usr 28%` with a
  form that could change. The level `sys` with the values needs 39 cells.
- The panel `network` of the built-in dashboard reads the data source sysinfo,
  which declares no largest rate. Each value then takes the 9 cells of
  `999.9Mi/s`, and a terminal of 110 columns shows `■in ■out`. The key `z`
  shows the values. The scene `app` reads testdata, which declares 100 as the
  largest value of each column, so its picture shows `■in  30/s ■out  25/s`.
- The header of the chart `ram` reads `ram  9.4Gi of 16Gi`. The total takes the
  6 cells of `15.9Gi`.
- A total of a strip header can now be wider than the form of the names. A
  chart whose names are short can then skip the form of the total and the
  top. The chart `disk` of the tests met that case, and a third series made
  its names wider again.
- A panel of 33 or 34 cells now shows `■system ■user` with no values. That
  form comes before `■sys ■usr` in the order of ADR 0165, and the forms with
  the values no longer fit there.
- `NumberFormat::widest_label` gives one cell more than the widest text of an
  automatic number with a letter: it counts `999.9Mi/s`, and the format writes
  `99.9Mi/s` at most. A legend with no known range inherits that cell. A change
  to `widest_label` changes the label column of ADR 0161 too, so this record
  leaves it.
- A value outside its known range can write a wider text. It then shows `—`. An
  example is `1234%` in a range from 0 to 100.
- A series with no value in the window has no entry, because the plot draws no
  such series. A series that gains its first value adds an entry, and the form
  can change at that moment. The rule of before holds there.
- The rule writes at most 104 texts for a range of bytes up to 16 Gi, and at
  most 14 for a share from 0 to 100. A strip header asks for the width two times, one time for
  the entries and one time for the total.
- A change to the rule of a unit in `NumberFormat::parts` must change
  `NumberFormat::letters` too. The test
  `no_value_inside_a_range_writes_a_text_wider_than_the_plan` then fails for a
  rule that only one of the two methods holds.

## Measurements

### The tests before the code

A stub gave `Known::Range` the width of the format, and it gave a `fit_number`
that returned the text as it was. On that stub, 26 of the 27 new tests and 2
changed tests failed:

| target | tests that failed |
|---|---|
| `thunderbox-widgets`, `plan::tests` | 11 of 12 |
| `thunderbox-widgets`, `timeseries::legend_tests` | 10 of 10 |
| `thunderbox-widgets`, `strip::tests` | 2 of 2 |
| `thunderbox-dashboard`, `tests/legend_width.rs` | 2 of 2 |
| `thunderbox`, `tests/default_dashboard.rs` | 1 new test of 1, and 2 changed tests |

The test that passed on the stub is
`a_range_with_an_end_that_is_not_finite_gives_the_widest_text_of_the_format`,
because the stub gave the width of the format for every range. The changed
tests expect `s` and `u` on 110 columns in place of `sys` and `usr`.

After the code, 27 tests of before failed, because each one compared against
the width of a value now. Each of them now holds the planned width.

### Each rule taken out of the code

Each run took one rule out of the code, ran `cargo test --no-fail-fast` for the
whole workspace, and put the code back. No run had a compile error. The first
five rows ran before two tests grew: the test of the bits and the test of many
values. Their counts are therefore the counts of fewer tests.

| rule taken out | tests that fail |
|---|---|
| the largest number of each count of digits | 5 |
| the number one step below the top end | 4 |
| the part of a range below 0 | 2 |
| the order of the two ends | 1 |
| the width of the format for an end that is not finite | 1 |
| the factor of the bits | 2 |
| the letters of a count of bytes | 4 |
| the numbers of 2 places | 2 |
| the numbers of 1 place | 4 |
| the spaces stand at the left | 44 |
| a wider value shows `—` | 2 |
| a value with no number gives spaces | 1 |
| each value takes its planned width (the width now, the jank) | 41 |
| the total takes the planned width | 9 |
| a known range before the format | 14 |
| the stated `min` and `max` | 2 |
| a declared smallest value of 0 | 3 |
| a stack starts at 0 | 6 |
| a diverging chart takes the ends of its sides | 2 |
| a side with no declared end gives no range | 1 |
| the percentile does not hide the range | 2 |
| the top takes the width of its own text | 10 |

The first run without the factor of the bits failed no test. A search over
80,000 ranges then found a range where the factor matters: a rate from 99 to
120 kibibits each second writes `99.5Kib/s`, and both ends write fewer cells.
The test `a_range_of_bytes_in_bits_counts_the_text_of_the_bits` now holds that
range, and the test of many values holds 300 more ranges. The first version of the
rule also wrote the numbers of the places that a format states. That line
failed no test, and the reason of rule 4 shows that it holds nothing, so it
left the code.

### The pictures

| scene | picture | bytes before | bytes after |
|---|---|---|---|
| `app` | `docs/media/demo.gif` | 224,431 | 221,831 |
| `short_names` | `docs/media/short_names.gif` | 20,014 | 19,946 |
| `strip` | `docs/media/strip.gif` | 79,493 | 81,326 |

Each picture is under the limit of 250,000 bytes of
[ADR 0130](0130-a-picture-stays-under-250-kilobytes.md). Two frames of the
scene `app`, 4 seconds apart, read `■s  11% ■u  37%` and `■s  10% ■u  38%`, and
`■in  30/s ■out  25/s` and `■in  35/s ■out   7/s`. Each mark stands in the same
cell in both frames. The scene `short_names` now shows `■in ■out` in its third
panel of the bottom row, in place of `■▼ 0/s ■▲ 50/s`. The values with the
triangles need more cells than that panel holds.

## Designs that the project rejected

- **The width of the value now.** This was the code of before. Fault: the
  measurement of the section Context. An entry moves by one cell when a value
  gains a digit, and the form can change at that refresh.
- **The widest value seen so far.** Fault: the width grows and never shrinks.
  One spike fixes a wide form for the rest of the run, and two runs of one
  dashboard draw different forms after a restart.
- **The texts of the two ends alone.** Fault: a value between the ends can
  write a wider text. `1.5Gi` lies between `1Gi` and `2Gi`, and it takes 5
  cells against 3.
- **The numbers of the axis, as the label column plans them.** Fault: the
  same. The axis writes `16Gi` in 4 cells, and the values below it write
  `15.9Gi` and `99.9Mi` in 6 cells.
- **The field `label_width` as the stated width of a value.** Fault: a strip
  panel gives each chart the width of its label column. The chart `ram` of the
  built-in dashboard would then give its values 4 cells, and most of them would
  show `—`.
- **No range for a chart whose top follows a percentile, as the label column
  does.** Fault: the panel `network` of the scene `app` would take 9 cells for
  each value in place of 5, and its values would leave the border of 110
  columns. The declared limit still bounds the values.
- **A new field for the width of a value.** The project did not add one.
  Fault: it changes no screen of the project. The widest rate that the format
  writes takes 8 cells. At that width, the values of the panel `network` of a
  real machine still do not fit a terminal of 110 columns.
