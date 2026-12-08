# ADR 0161: The label column of a chart takes a width that is planned ahead

| field | value |
|---|---|
| Status | Accepted. [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md) replaces the rule for the values of a legend and of a strip header in the list of the places that do not follow the principle yet. |
| Recorded | 2026-12-08 |
| Source | The owner of the project wrote "I feel like we need to always plan ahead and specify a fixed width for numbers" and then "yes, rework the label column with fixed widths" on 2026-12-08. |
| Code | `plan_number_width` and `Known` in `crates/thunderbox-widgets/src/plan.rs`; `TimeSeriesPanel::planned_width`, `TimeSeriesPanel::known_labels`, `TimeSeriesPanel::counts_the_first_time_label`, `TimeSeriesPanel::measure`, `parts_with_labels`, `fit_labels`, and `value_labels_for_rows` in `crates/thunderbox-widgets/src/timeseries.rs`; `StripPanel::layout`, `StripPanel::measure_label_width_in`, `StripPanel::chart`, `widest_in`, and the method `render` in `crates/thunderbox-widgets/src/strip.rs`; the field `Panel::label_width`, `MAX_LABEL_WIDTH`, and `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`; `DashboardView::time_series` and `DashboardView::strip` in `crates/thunderbox-dashboard/src/view.rs`; `DashboardRuntime::plot_dots_of` in `crates/thunderbox-dashboard/src/runtime.rs` |
| Tests | the tests of `crates/thunderbox-widgets/src/plan.rs`, of `crates/thunderbox-widgets/src/timeseries_plan_tests.rs`, and of `crates/thunderbox-core/src/label_width_tests.rs`; the tests of `crates/thunderbox-dashboard/tests/label_width.rs`; the tests of the strip panel in `crates/thunderbox-widgets/src/strip_tests.rs` whose names hold `planned`, `does_not_fit`, `stated_width`, `clock_labels_in_the_line`, or `shown_chart`; `a_chart_with_a_narrow_label_column_holds_a_point_in_each_column_of_its_plot` in `crates/thunderbox-dashboard/tests/chart_shape.rs`; the tests of `plot_dots` in `crates/thunderbox-dashboard/src/runtime.rs`; `the_label_column_of_the_panel_memory_holds_its_widest_label_at_the_size_of_the_scene_app` and `the_label_column_of_the_panel_memory_holds_its_widest_label_when_every_chart_fits` in `crates/thunderbox/tests/default_dashboard.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0039](0039-a-stack-of-charts-can-share-one-width.md), [ADR 0065](0065-no-panel-cuts-a-number.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0126](0126-a-chart-can-draw-the-ends-of-its-range-inside-the-plot-with-no-axis.md), [ADR 0142](0142-a-chart-can-write-its-time-labels-in-the-line-of-the-axis-of-time.md), [ADR 0143](0143-a-short-plot-writes-the-ends-of-its-value-axis.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0154](0154-a-header-of-a-strip-chart-that-drops-its-names-shows-the-title-and-the-total.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md), [ADR 0164](0164-the-field-axis-sets-the-value-axis-alone-and-the-field-time-labels-sets-the-time-axis.md) |

## Context

The owner of the project took a picture of the panel `memory` of the built-in
dashboard in a real terminal. The owner wrote "too much space to the left of
the memory axis labels" beside it. The labels `64Gi`, `32Gi`, `16Gi`, and `0` stood beside 3
empty cells.

The cause was rule 6 of ADR 0113. The label column of every chart took the
width of the widest label that the format of its unit can write. A count of
bytes in the short form can write `999.9Gi`, so the column held 7 cells. A
test drew the built-in dashboard over the data source testdata at the size of
the scene `app`, and the panel `memory` drew `│   16Gi│`: 7 cells for a label
of 4.

A first repair (the branch `strip-label-width`, which never merged) gave each
column the width of the widest label that the chart draws now. The cost: a
chart with automatic ends moved its plot to the side by a cell each time a new
end wrote a label of another width. The owner rejected that design with these
words: "I feel like we need to always plan ahead and specify a fixed width for
numbers". Then: "yes, rework the label column with fixed widths".

Three more facts of the first repair hold here:

- A strip panel measured each chart that holds a series, and also a chart that
  does not fit (rule 11 of ADR 0149).
- A chart that writes its time labels in the line still counted the first time
  label in the column (rule 15 of ADR 0142). A held window writes a clock time
  of 8 characters, so the column of a share held 7 cells for the label `100%`.
- The runtime asks for the time of a round step before the first answer
  arrives. It read a label column of 4 to 12 cells.

## Decision

**The principle.** No width of a number on the screen comes from the value
that the screen shows now. The program plans each width ahead, from facts that
are known before the data arrives. `plan_number_width` in
`crates/thunderbox-widgets/src/plan.rs` is the one place that plans the width
of a number. It takes the format of the number and the fact that the caller
knows (`Known`), and it returns a count of cells. This record applies the
principle to the label column of a chart.

### The planned width of one chart

1. **Stated by the file.** A time series panel and a strip panel accept the
   field `label_width`, a whole count of cells from 1 to 32
   (`MAX_LABEL_WIDTH`). The value labels take that width. A caller that draws
   a stack (`align = "column"`) or a strip panel states a width in the same
   way, through `TimeSeriesPanel::label_width`.
2. **Planned from a known range.** Both ends of the axis can be known before
   the data arrives. The labels then take the width of the widest of the three
   labels that those ends give: the bottom, the middle, and the top.
   - The top is known when the panel or the chart states `max`, or when a
     column declares a largest value (`declared_max`, `FieldConfig::max`). The
     data source `sysinfo` declares the total memory for `memory.apps`,
     `memory.wired`, `memory.compressed`, and `memory.cache`, and the swap
     total for `swap.bytes`.
   - The bottom is known in three cases: the panel or the chart states `min`,
     a column declares the smallest value 0, or the chart stacks its series.
     The axis of a stack starts at 0. A declared smallest value that is not 0
     is no known bottom. `round_ends` takes the smaller of that value and a
     round number below the data.
   - A diverging chart knows the end of a side when the panel states `max`,
     or when the series of that side declare a largest value. It plans the
     texts of the end of each side that holds a series, and of the zero line.
   - A declared limit arrives with the first answer, and it does not change
     while the program runs. The chart therefore plans its width at the first
     answer, and it keeps that width after it. Before the first answer, the
     panel writes `loading…` and draws no label column.
3. **Planned from the format.** When no range is known, the labels take the
   widest label that the format of the unit can write
   (`NumberFormat::widest_label`), as rule 6 of ADR 0113 stated. That width is
   wide, but it never moves.

### The column

4. **The first time label below the line.** ratatui writes the first time
   label below the label column, so the column also holds that label less one
   cell. This label is not a value of the data. The window and the width of
   the plot give it.
5. **The time labels in the line, or no time label.** A chart that writes its
   time labels in the line (ADR 0142) counts no time label in its column. Its
   first time label stands to the right of the corner. `parts_with_labels`
   gives ratatui three blank time labels, so ratatui reserves the row of the
   line and counts no width. A chart with `time_labels = "none"` counts no
   time label either. A chart with no axis of time in a strip panel follows
   the place of the time labels of the panel. It therefore keeps the column of
   the last chart.
6. **A label that does not fit.** A label whose text is wider than the column
   shows the symbol `—` (`MISSING`), padded to the column. ADR 0065 states the
   rule of the panels for a number that does not fit: no panel cuts a number,
   and the table panel and the stat panel draw `—` in its place. The column
   never takes the width of such a label. Such a label appears in three cases:
   - a stated width is too narrow;
   - a value passes a declared limit, and the new end writes a wider label;
   - a format writes a text that is wider than its widest label, as `2000%`
     or a negative number is.
7. **A short plot.** A plot of 1 or 2 rows writes fewer labels (ADR 0143). The
   column keeps its planned width at each height.

### The strip panel

8. A strip panel lays out its charts first. It takes the widest planned width
   of the charts that it draws, and it gives that width to each chart. The set
   of drawn charts depends on the height of the panel, and not on the data. A
   chart that does not fit gives no width. The line of each value axis still
   stands in one column (ADR 0149).
9. A strip panel that states `label_width` gives that width to each chart. Each
   chart still adds the room of the first time label by rules 4 and 5.
10. A chart with no series that stays writes blank labels. It plans no width
    for them, and it counts the first time label by rules 4 and 5.

### The other forms and fields

11. The forms `axis = "inside"` and `axis = "inside right"` (ADR 0126 and
    ADR 0164) have no label column, and they do not change.
    `Dashboard::validate` returns an error for `label_width` on such a panel.
12. A chart whose top follows a percentile (ADR 0157) has no known top, because
    the top follows the data. It takes the width of rule 1 or rule 3. The
    percentile moves the top label, and the column does not move.

### The runtime

13. `DashboardRuntime::plot_dots_of` asks for the time of a round step before
    the chart plans its width. It cannot know a declared limit or the unit of a
    column at that moment. It therefore reads every width that a plan can give,
    and `TimeGrid::round_reach` gives the largest time that any of those widths
    shows. The narrowest column is the stated `label_width`, or 1 cell. A chart
    with the time labels below the line holds 2 cells at least, because its
    first time label holds 3 characters at least. The widest column is 12
    cells, the stated `label_width` when that is wider, and the widest
    `label_width` of the stack under `align = "column"`. The request then
    covers the plot that the chart draws after it plans its width, and the
    request does not change when the plan arrives. The renderer and the runtime
    read one width of the panel (ADR 0023).

### The file

14. `Dashboard::validate` returns an error in each of these conditions:
    - a panel that is not a time series panel or a strip panel states
      `label_width`;
    - a panel states a `label_width` of 0, or a `label_width` above 32;
    - a panel states `label_width` and an `axis` other than `"full"`.

    The field is a whole number. The reader of the file returns its own error
    for a negative number and for a fraction. That error names the field and
    the value. A chart of a strip cannot state the field, because the
    charts of a strip share one column.

### The rules that this record replaces

This record replaces these rules, and each other rule of the four records
holds:

- rule 6 of ADR 0113, the width of the column of the value labels;
- rule 15 of ADR 0142, the label column of a chart with the time labels in the
  line;
- rule 6 of ADR 0143, the width of the column of a short plot;
- rules 9 and 11 of ADR 0149, the label column of a chart with no axis of
  time and the label column of a strip panel.

### The places that do not follow the principle yet

A later change applies `plan_number_width` to each of these places:

- the values in the legend in the top border of a panel (ADR 0159);
- the values in the header of a strip chart (ADR 0154);
- the numbers of the table panel and of the top panel.

## Consequences

- The panel `memory` of the scene `app` draws `│16Gi│`. The widest label
  starts in the first cell inside the border.
- A chart that knows its range never moves its plot to the side, and neither
  does a chart that knows no range. A chart that knows no range keeps the wide
  column of its format, as before.
- A chart that states `max_percentile` takes the wide column of its format,
  even when its columns declare a largest value. The same chart with no
  percentile takes the narrow column of its range.
- A data source that changes a declared limit while the program runs changes
  the plan at that moment. The swap total of macOS can grow while the machine
  runs, and the top of the chart `swap` then changes too.
- A label that does not fit shows `—`. A person who sees `—` beside an axis can
  state a wider `label_width`.
- A chart with the time labels in the line can have more columns than the
  same chart below the line. This happens when its first time label is the
  widest text of the column. Rule 17 of ADR 0142 holds only for a chart whose value labels
  need as many cells as the first time label less one, or more.
- A round step whose labels do not settle still takes the exact step (ADR
  0113). A narrow planned column makes such a step more frequent than the wide
  column of the format did. No dashboard, scene, or page of the project states
  `step = "round"`.
- A strip panel that grows by some rows can show one more chart, and its column
  can then take the width of that chart. This change follows the size, and not
  the data.
- The cut that ratatui makes at a third of the width of a narrow chart does not
  change. A label that fits the planned column and not that third loses its
  last characters.

## Measurements

### The cause

A test drew the built-in dashboard over the data source testdata in an area of
110 by 30 cells. That area is the area of the panels of the scene `app`. With the code
before this record, the panel `memory` drew these rows:

```
╭memory────────────────────────────╮
│       │ram 9.9Gi of 16Gi         │
│   16Gi│⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣶⣾⣷⣶⣶⣶⣶⣶⣶⣶⣶⣶⡆│
│       │swap ■used 1.3Gi          │
│    4Gi│⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤⣤│
│       └ -2m ───── -1m ─────── now│
╰─────────────1 chart does not fit.╯
```

With this record, the label column holds `│    │`, `│16Gi│`, `│    │`,
`│ 4Gi│`, and `│    └`.

### The tests before the code

The tests ran on the code before this record, with the field `label_width` in
`Panel` and no other change. `cargo test --no-fail-fast` reported 3202 passed
and 26 failed. No target failed to compile.

### Each rule taken out of the code

Each run took one rule out of the code, ran `cargo test --no-fail-fast`, and
put the code back. Each run compiled every target.

| the rule taken out | tests that fail |
|---|---|
| `plan_number_width` returns the format width for a stated width | 43 |
| `planned_width` skips the stated width | 48 |
| `plan_number_width` returns the format width for known numbers | 12 |
| `plan_number_width` returns 0 for the format | 74 |
| no declared smallest value of 0 makes a known bottom | 6 |
| each declared smallest value makes a known bottom | 1 |
| a stack makes no known bottom | 1 |
| a top that follows a percentile is a known top | 1 |
| a diverging chart has no known range | 1 |
| the width of the labels that the chart draws now, the design of the first repair | 39, among them the test of 20 steps from `8Gi` to `16Gi` |
| a label that does not fit shows whole | 3 |
| the column counts the first time label in each place | 6 |
| ratatui reads the real time labels in the line | 6 |
| a chart with no series measures 0 | 1 |
| a strip panel measures every chart that stays, shown or not | 5 |
| a strip panel does not give its stated width to each chart | 4 |
| the runtime reads 4 cells as the narrowest column | 7 |
| the runtime reads 1 cell as the narrowest column below the line | 6 |
| the runtime reads no stated width as the widest column | 1 |
| the runtime reads no stated width as the narrowest column | 1 |
| the runtime reads no width of the stack | 1 |
| the view gives no `label_width` to a time series panel | 2 |
| the view gives no `label_width` to a strip panel | 1 |
| each of the three checks of `Dashboard::validate` | 1 each |

## Designs that the project rejected

- **The widest label of the format for every chart.** This was rule 6 of
  ADR 0113. Fault: the column of a count of bytes in the short form holds the 7
  cells of `999.9Gi`, and the panel `memory` drew 3 empty cells beside `16Gi`.
- **The widest label that the chart draws now.** This was the first repair.
  Fault: a chart with automatic ends moves its plot to the side by a cell when
  a new end writes a label of another width. The owner rejected it.
- **A known range for a chart whose top follows a percentile.** The percentile
  lowers the top below the declared limit. Fault: a lowered top can write a
  wider label than the declared top. Take a memory chart that declares `64Gi`
  and lowers its top to `512Mi`. It writes a label of 5 cells in a column of 4,
  and that label would show `—`.
- **A label that does not fit shows whole, and the column takes its width.**
  This was a part of rule 6 of ADR 0113. Fault: the column then follows the
  value on the screen, and the plot moves to the side.
- **A search for a wider column when the labels of a round step do not
  settle.** The first repair held such a search. Fault: the search measures
  the labels of each try, and this record plans the column before the data
  arrives. The exact step of ADR 0113 keeps the column.
