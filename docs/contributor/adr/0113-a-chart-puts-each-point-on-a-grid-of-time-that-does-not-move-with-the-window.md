# ADR 0113: A chart puts each point on a grid of time that does not move with the window

| field | value |
|---|---|
| Status | Accepted. [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) replaces the rule for the kinds of panel that read the field `step`. [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md) replaces the rule for the small chart of a stat tile and of a grid part. [ADR 0158](0158-a-chart-that-colours-each-cell-by-its-value-moves-by-whole-cells.md) replaces the rule for the move of a plot of one row with a gradient. [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md) replaces the rule for the top of the axis of values of a chart that states the field `max_percentile`. [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) replaces the rule for the width of the column of the value labels. [ADR 0170](0170-the-charts-of-a-strip-panel-move-on-one-grid-of-time.md) replaces the rule for the grid of time of the charts of a strip panel. [ADR 0192](0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md) replaces the rule of the largest sample of a step for a series of a stack group of the data source sysinfo. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `TimeGrid` in `crates/thunderbox-core/src/timegrid.rs`. Stage 1 holds this type. Stage 2 adds the reductions of `History::range` in `crates/thunderbox-source-sysinfo/src/history.rs` and of `TestData::timestamps` in `crates/thunderbox-source-testdata/src/lib.rs`. Stage 3 adds `TimeColumns` in `crates/thunderbox-widgets/src/timecolumns.rs`, `TimeSeriesPanel::settle`, `plot_cells`, and `on_columns` in `crates/thunderbox-widgets/src/timeseries.rs`, the field `step` and the type `StepWidth` in `crates/thunderbox-core/src/dashboard.rs`, and one line of `crates/thunderbox-dashboard/src/view.rs`. Stage 4 adds `axis_ends` in `crates/thunderbox-widgets/src/axis.rs`, `NumberFormat::widest_label` in `crates/thunderbox-widgets/src/value.rs`, `TimeSeriesPanel::measure_label_width_in`, `TimeGrid::round_reach`, and `plot_range` and `PanelQueries::plot_dots` in `crates/thunderbox-dashboard/src/query.rs`. Section "What each stage holds" lists the stages. |
| Tests | `the_cpu_plot_has_a_step_of_909_milliseconds`, `a_moment_keeps_its_step_when_the_window_moves`, `a_moment_on_the_border_of_two_steps_belongs_to_the_later_step`, `a_moment_before_the_epoch_has_a_negative_step`, `the_limits_of_the_number_give_a_step_and_never_panic`, `each_round_step_of_the_list_is_a_step`, `the_reduction_keeps_the_largest_sample_of_a_step`, `the_reduction_gives_the_same_point_for_100_windows_that_move_by_one_sample`, `a_hole_never_wins_over_a_number` in `crates/thunderbox-core/src/timegrid.rs`; `a_moment_that_two_successive_answers_share_holds_the_same_value`, `the_largest_sample_of_the_range_is_in_each_answer` in `crates/thunderbox-source-sysinfo/src/history.rs`; `a_time_that_two_answers_share_holds_the_same_value_in_both`, `each_time_of_an_answer_is_the_first_moment_of_a_step_of_the_grid` in `crates/thunderbox-source-testdata/src/lib.rs`; `a_panel_over_testdata_gets_the_same_value_for_the_same_moment` in `crates/thunderbox-dashboard/tests/runtime.rs`; `a_moment_that_two_successive_windows_share_gets_the_same_time_in_both` in `crates/thunderbox-source-prometheus/src/step.rs`; `a_moment_keeps_its_column_of_dots_while_the_window_moves` and the other tests of `crates/thunderbox-widgets/src/timeseries_steady_tests.rs`; the tests of `crates/thunderbox-widgets/src/timecolumns.rs`; `two_sets_of_queries_give_two_screens_that_differ_by_a_whole_shift` in `crates/thunderbox-dashboard/tests/chart_shape.rs`; `a_time_series_panel_reads_the_field_step` in `crates/thunderbox-core/src/dashboard.rs`; the tests of `crates/thunderbox-widgets/src/axis.rs` and of `crates/thunderbox-widgets/src/timeseries_axis_tests.rs`; `the_widest_label_of_a_unit_holds_the_width_of_the_table` and the other tests of `widest_label` in `crates/thunderbox-widgets/src/value.rs`; `the_reach_of_a_range_of_counts_is_the_largest_reach_of_the_range` in `crates/thunderbox-core/src/timegrid.rs`; `a_panel_with_a_round_step_asks_about_the_time_that_its_plot_shows` in `crates/thunderbox-dashboard/src/query.rs`; `a_chart_with_a_round_step_asks_for_the_columns_of_its_plot` in `crates/thunderbox-dashboard/src/runtime.rs`; `a_chart_with_a_round_step_holds_a_point_in_each_column_of_its_plot`, `a_stack_measures_the_first_label_that_the_plot_of_a_round_step_shows`, `the_small_chart_of_a_stat_tile_keeps_its_shape_while_the_window_moves`, and `the_small_chart_of_a_grid_part_keeps_its_shape_while_the_window_moves` in `crates/thunderbox-dashboard/tests/chart_shape.rs` |
| Related | [ADR 0009](0009-the-data-source-reduces-the-points.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0114](0114-a-refresh-follows-a-fixed-clock.md) |

## Context

The user wrote these words: `making sure that charts (esp braille) don't change
shape at the same scale (seconds per character width) - it seems a bit janky
that tthe bars of the braille for the same data jumps up and down as things
move sideways`.

An investigation measured the fault on the code of `main` at `21352f7`. A
column of dots is one column of the dot grid of a marker. A braille cell and an
octant cell hold 2 columns of dots. The scale is the time of one column of dots.

1. A chart maps time to a column of dots in proportion to the window. The window
   moves by an amount that is not a whole count of columns. The `cpu` plot holds
   132 columns of dots for 120 seconds, so one column is 0.909 seconds. The
   window moves 1.1 columns in each frame. A sample then moves into another
   column, or beside another neighbour, in each frame.
2. The real `cpu` chart changes 24.7 percent of its columns of dots between two
   frames. The real run of the testdata data source changes 29 to 92 percent.
3. The model of the data path gives these shares for 80 frames: 9.8 percent for
   the wide chart, 57.7 percent for the narrow chart with every sample, and 61.5
   percent when the sysinfo data source reduces the points.
4. The same model with a grid of time that does not move gives 0.1 percent for
   the wide chart and 0.9 percent for the narrow chart. Each column that still
   changes is one of the two oldest or the two newest.
5. A test of the prototype draws a chart of 60 by 12 cells. Today it counts
   1,142 changed columns in 29 frame pairs. With the grid it counts 0.
6. The loop of the runtime finds a due refresh only at a wake, and it wakes each
   100 ms. A refresh of `refresh = "1s"` took 1,032 to 1,060 ms.
7. `History::range` of the sysinfo data source takes samples at an even distance
   in the index. It can drop the largest sample of the window.

## Decision

The scale of a chart is the time of one column of dots. The project puts each
point on a grid of time that does not move with the window.

1. Step `k` of the grid covers the time from `k * step` to `(k + 1) * step`,
   counted from the Unix epoch. A moment has one step for as long as the scale
   stays the same. A resize, a key that scales the range, a new marker, or a new
   width of the labels gives a new scale. The shape can change at that moment
   only.
2. The default step is the exact window: the width of the window divided by the
   columns of dots of the plot. The user decided this in answer 1. A panel field
   selects round steps instead (1 s, 2 s, 5 s, and so on). Then the chart moves
   by the same amount in each frame, and the plot shows a little more than the
   window. The field is `step`, with the values `"exact"` and `"round"`. Only a
   time series panel reads it, and each other kind of panel returns an error at
   load time. With a round step, the labels of the axis of time name the moments
   that the plot shows: the end of the window, and the moment that lies the
   width of the plot before it.
3. A chart of one series moves by one column of dots. A filled chart of several
   series moves by one whole cell, because of the compositor of ADR 0096. This
   is answer 2. The code holds this rule in a wider form: a chart that holds
   two series or more on one side of its plot moves by whole cells, with a fill
   and with no fill. Two lines of two series can also draw in one cell, and the
   later series then replaces the cell. A diverging chart (ADR 0111) with one
   series on each side shares no cell, so it moves by one column of dots. A
   diverging chart with two series on one side moves by whole cells.
4. When one step holds several samples, a data source keeps the largest. The
   sysinfo data source and the testdata data source reduce on the grid, and the
   history of sysinfo never drops the largest sample. This is answer 3.
5. A chart with no stated limits takes the next round number above the data as
   its top: 1, 2, 5, or 10 times a power of ten, or of 1024 for a count of bytes
   on the IEC scale. This is answer 4. The code holds the rule in `axis_ends` of
   `crates/thunderbox-widgets/src/axis.rs`, which draws nothing:
   - The round numbers of a count of bytes on the IEC scale are the powers of 2.
     They are 1, 2, 4, 8, 16, 32, 64, 128, 256, and 512 times a power of 1024.
     A label reads `16Mi/s` and not `15.3Mi/s`.
   - Each other value takes 1, 2, and 5 times a power of 10. A share of use
     stops at 100 while the data does not pass 100.
   - A panel in bits takes the round number of the bits, because the labels
     show bits. The function computes in the unit of the screen.
   - The bottom is 0 when the smallest value is 0 or more and lies near 0. The
     data lies near 0 by the rule of 5 percent of padding that the chart used
     before. Otherwise the bottom is the largest round number that lies below
     the smallest value by 1 percent or more. A value of 0 or more that has
     no height gets a bottom of 0 and the round number after its top.
   - A limit that a data source declares wins over the data until a value
     passes it. A field `min` or `max` of the panel wins over everything.
   - A diverging chart applies the rule to each side (`diverging::side_end`
     takes the function that rounds as an argument).
   - The axis changes only when the data passes a round number. A change of
     the axis still changes the whole shape one time, as a change of the scale
     does.
6. The column of the value labels has one width that depends on the unit and the
   form, as the columns of a table have (ADR 0087). This is answer 5. The code
   holds the table in `NumberFormat::widest_label`, beside the format code:
   - `percent` takes 4 cells, `celsius` 5, `seconds` 6, and a number with no
     unit 6.
   - A count of bytes takes four parts. The number takes 5 cells, as `999.9`
     does. The letter of the scale takes 2 cells on the IEC scale and 1 cell on
     the SI scale. The unit is `B`, `bit`, `b`, or none. The suffix `/s` takes
     2 cells. The text `999.9Mi/s` takes 9 cells.
   - A panel that states `decimals` takes 3 whole digits and the stated places.
   - `parts_with_labels` pads each label to that width, at the side that
     `value_labels` states (ADR 0089). A width that a caller states wins.
   - A label that is wider than the width shows whole, and the column takes the
     width of that label (ADR 0065 forbids a cut label). This happens for a
     share of use above 999, for a number of seconds from 100, and for a
     negative number. The plot then has another width for as long as the label
     stays.
   - `measure_label_width` reads the same width, so the stack rule `align`
     gives the charts of one column one plot width with no measure of each
     frame.
7. The chart draws the newest step at once. The last column of dots can grow one
   time while its step fills. This is answer 6.
8. The runtime schedules each refresh against a fixed clock, so that
   `refresh = "1s"` draws a frame each second. The user asked for this repair in
   this work, and it takes one more stage with a record of its own. This is
   answer 7.
9. The work starts after the grid panel and the bold headings merged. This is
   answer 8.
10. A window that holds the points of the grid has this edge rule. The axis of the
    chart holds the window, and a point outside the window does not widen the
    axis. This changes the rule of `cover_window` and its test
    `a_point_outside_the_window_still_widens_the_axis_of_time`. The new test is
    `a_point_outside_the_window_does_not_widen_the_axis_of_time`. The function
    `cover_window` stays for a chart that takes no grid, and its test now has
    the name `a_point_outside_the_window_widens_the_axis_of_a_chart_with_no_grid`.
11. One column of a chart can hold several samples. The line of the chart then
    covers each of their values in that column. The fill of a filled chart
    reaches the largest of them. A step with no sample between two samples is
    not a hole, and the line joins the two samples (ADR 0069).

### The chart on the grid

`TimeSeriesPanel` takes the grid when its caller states a window. A panel with
no window draws as it did before this record.

- The panel needs the count of the columns of its plot, and ratatui tells no
  caller where the plot lies. `plot_cells` draws a probe into a scratch buffer:
  one line of blocks in a colour of its own, down the first column of the plot
  and along its last row. The cells that hold such a block are the cells of the
  plot. The same probe gives the rows that the gradient and the diverging chart
  need.
- `TimeColumns::of` builds the `TimeGrid` from the width of the window and the
  count of the columns of dots. One step is always one column of dots. The step
  that holds the end of the window is the last column of the plot.
- A chart that moves by whole cells keeps the same grid. Its last column is the
  last column of dots of a cell, so a moment keeps its place inside its cell.
- `on_columns` replaces the time of each point with the number of its column.
  The axis of time of the chart runs from column 0 to the last column. ratatui
  then puts each point in its own column, and the line between two columns
  depends on those two points alone. The panel keeps `Chart` of ratatui.
- The labels of the axis of time name the two ends of the window. The chart
  that finds the cells and the chart that draws hold the same labels, so both
  give the plot the same cells.
- A round step names another moment at the start of the axis, and a wider label
  can take a column from the plot. The panel then reads the cells again, three
  times at most. A round step whose labels do not settle takes the exact step.
- The chart takes no grid in three conditions: the plot holds fewer than 2
  columns of dots, the window has no width, or one exact step is shorter than 1
  millisecond. The axis of time then covers the window and each point.

### The type of the grid

`TimeGrid` of `thunderbox-core` is the one place that holds the rules of the
step. A panel and a data source both use it, so they cannot differ.

- `TimeGrid::exact(width_ms, columns)` builds the exact window. The grid keeps
  the width and the count as two whole numbers. The step of the moment `t` is
  `floor(t * columns / width)`. The arithmetic uses `i128`, so it cannot
  overflow or panic for any `i64` time.
- `TimeGrid::round(width_ms, columns)` builds the round step: the smallest round
  time that is not less than `width / columns`. One list holds the round times.
- A width of 0 or less, a count of 0, and an exact step shorter than one
  millisecond give `None`. A caller of the later stages has no text to show for
  such a grid. A panel that is too small draws a message of its own. A moment
  holds a whole count of milliseconds. The rule on the shortest step also
  keeps every step number inside the type `i64`.
- A moment on the border of two steps belongs to the later step. A moment before
  the epoch gives a negative step.
- `reduce_to_largest` keeps the largest sample of a step. It puts the point at
  the first moment of the step, and not at the moment of the sample. The moment
  of a point is then a function of the step alone, so the same samples give the
  same point while the window moves. A hole never wins over a number. A step that
  holds holes alone stays a hole.
- Two grids are equal when a moment has the same step in both. Their steps are
  then the same fraction.

### What each stage holds

| stage | what it holds | state |
|---|---|---|
| 1 | The type `TimeGrid`, its tests, and this record (decisions 1, 2, and 4 in the form of the type) | in the code |
| 2 | The sysinfo data source and the testdata data source reduce on the grid (decision 4). The Prometheus data source already puts both ends of its range on whole steps, and stage 2 adds one test of that rule. | in the code |
| 3 | `TimeSeriesPanel` on the grid, the moves of decision 3, the edges, and the panel field of decision 2 (decisions 1, 2, 3, 7, 10, and 11) | in the code |
| 4 | The axis of values and the width of the labels (decisions 5 and 6), and the request for the time that a round step shows | in the code (parts A, B, and C) |
| 5 | Tests that the stat tile chart and the small chart of the grid panel move as one shape | in the code (part D). The tests found no fault, so no code of the two charts changed. |
| 6 | The documents and the pictures of each chart that moves | later |
| 7 | The refresh against a fixed clock (decision 8) | in the code; ADR 0114 records it |

A later stage changes this table when it merges.

## Consequences

- No panel uses `TimeGrid` after stage 1. The data sources `sysinfo` and
  `testdata` use it after stage 2. The time series panel uses it after stage 3.
- A chart with a window draws one probe chart more than before. The section
  "Measurements" gives the time.
- A plot with a round step is wider than the window. The runtime therefore
  asks the data source for the time that the plot shows (part C of stage 4).
  `PanelQueries::plot_dots` in `crates/thunderbox-dashboard/src/query.rs` holds
  the least and the most columns of dots of the plot. `plot_range` makes a
  longer range that ends at the same moment. The runtime
  cannot know the width of the label column before the data source answers,
  because that width depends on the unit. It therefore reads both ends of the
  range of widths (4 to 12 cells), and `TimeGrid::round_reach` returns the
  largest time that any count in that range shows. The point limit grows with
  the range, so the distance between two points stays as it is for the exact
  step. A panel with the exact step asks as it did before. The request can ask
  for more time than the plot shows (up to 2.5 times the window). When the
  label column is wider than that range, a column at the old edge can still
  hold no point.
- A program that draws a stack of charts measures the label column with the
  area of each chart. `TimeSeriesPanel::measure_label_width_in` finds the first
  label that the plot of a round step shows. `measure_label_width` reads no area,
  and it names the two ends of the window.
- A chart of two series with no fill moves by whole cells, as a filled chart of
  two series does.
- Three charts take no grid of the chart: the stat tile, the small chart of a
  grid panel, and a panel that a program draws with no window. Stage 5 holds
  the first two with tests in `crates/thunderbox-dashboard/tests/chart_shape.rs`.
  The tests found no fault, so no code of the two charts changed. A tile and a
  part need a fixed `min` and `max` for a shape that stands still.
- Stage 2 changes the values of testdata. The times of its points lie on the grid.
  The query `ramp` rises in each period of 60 seconds, and no longer across the
  window, because a value must depend on its moment alone. A chart over testdata
  therefore draws another shape. Stage 6 records each such picture again.
- A reduced answer of sysinfo holds the first moment of a step, and not the moment
  of a sample. It can hold one point more than the point limit.
- A change of the scale can change the whole shape one time. A resize, a new
  marker, and a new width of the labels each change the scale. Before this work,
  the real `network.rx` changed the width of its plot in 16 of 79 frames. With the
  reduction on a grid it changed in 2 of 79.
- The motion is not even. A chart moves 1 or 2 columns of dots in a frame, or 0
  or 1 cells.
- Two reductions in a row can hide a sample: the grid of the data source, and then
  the grid of the chart. Decision 4 states that each keeps the largest.
- Both ends of a window belong to it. A window of the width that built an exact
  grid therefore covers one step more than the count of columns.
- The oldest and the newest column can change one time. The newest column grows
  while its step fills. The oldest column changes when a point leaves the answer.
- A change to the rules of the step changes `TimeGrid` alone.

## Measurements

### The measure

The measure takes two frames in a row. It decodes the dots of the plot, takes
out the best whole shift, and counts the columns whose set of dots differs. A
chart that moves as one rigid shape gives 0 percent.

The investigation wrote a program for this measure on the branch
`jitter-probe`, which no merge brought into `main`:

```
nix develop -c cargo run -p thunderbox-dashboard --example jitter_probe -- sim
```

Stage 3 ran a copy of that program two times: against `main` at `88355ac`, and
against the code of stage 3. Both runs used a release build on one machine
(macOS, arm64). The copy
draws each chart through the code of its checkout, and it holds no switch for
the grid. No file of the repository holds the copy.

### The model: 80 frames, the window moves by one sample for each frame

Each row gives the mean share of the columns of dots that change between two
frames.

| chart | `main` | stage 3 |
|---|---|---|
| wide chart, 132 columns of dots, 120 seconds, 1 sample for each second | 9.8% | 0.1% |
| the same, samples 1,000 to 1,100 ms apart | 14.9% | 0.1% |
| the same, a line with no fill | 12.3% | 0.3% |
| the same, octant | 9.8% | 0.1% |
| the same, half block (66 columns) | 44.3% | 0.4% |
| the same, block (66 columns) | 23.2% | 0.2% |
| the same, two filled series | 20.0% | 0.5% |
| wide chart, a window of 10 minutes, the data source reduces | 70.2% | 0.6% |
| narrow chart, 60 columns of dots, the data source reduces | 61.5% | 1.1% |
| narrow chart, bursts, an axis of values from the data | 68.8% | 1.7% |

Each column that still changes in the rows of stage 3 is one of the oldest or
the newest columns of the plot, with one exception. The last row scales its
axis of values again in 1 pair of frames of 79, and the whole chart then
changes one time. Stage 4 holds that axis.

### The real runtime and the real data sources

A dashboard of four charts ran for 170 seconds at 110 by 32 cells, with a
window of 60 seconds and `refresh = "1s"`.

| chart | `main` | stage 3 |
|---|---|---|
| sysinfo, `cpu`, 132 columns of dots | 20.7% | 0.7% |
| sysinfo, `network.rx`, 50 columns of dots, an axis from the data | 28.3% | 5.3% |
| sysinfo, `cpu`, 22 columns of dots | 74.2% | 3.2% |
| sysinfo, `memory`, 170 columns of dots | 1.7% | 0.5% |
| testdata, `random_walk`, 132 columns of dots | 23.8% | 0.4% |
| testdata, `sine`, 56 columns of dots | 67.8% | 2.1% |
| testdata, `random_walk`, 22 columns of dots | 71.2% | 2.6% |
| testdata, `random_walk`, 170 columns of dots | 15.3% | 0.3% |

The chart of `network.rx` takes its axis of values from the data. Its axis
scaled again in 5 pairs of frames of 101, and each such pair changed most of
the chart. Stage 4 holds that axis and the width of its labels.

### The test of the goal

`a_moment_keeps_its_column_of_dots_while_the_window_moves` draws 30 frames of
a chart of 60 by 14 cells, while a window of 90 seconds moves by one sample
for each frame. It leaves out the 2 oldest and the 2 newest columns of dots.
On the code before stage 3 it counted 1,096 changed columns in 29 pairs of
frames. With stage 3 it counts 0. The same test passes for each of these charts:

- each marker;
- a chart with no fill;
- a chart of two series;
- a diverging chart;
- samples at an uneven distance;
- a series with holes.

### The time of one draw

A release build, a chart of one series with a window, the mean of 400 draws,
three runs:

| chart | `main` | stage 3 |
|---|---|---|
| 73 by 9 cells | 21 microseconds | 36 microseconds |
| 110 by 32 cells | 158 microseconds | 216 microseconds |

The chart draws one probe chart more than before. The first form of stage 3
drew two more (the chart with no dataset, and the probe), and it took 49 and
273 microseconds. A probe in a colour of its own needs no chart to compare
with.

### The test of each rule of stage 3

The author took each rule out of the code in turn and ran
`nix develop -c cargo test --no-fail-fast --lib --tests --bins`. Each row names
one rule and the count of the tests that failed.

| rule taken out | tests that failed |
|---|---|
| the grid moves with the window again | 11 |
| the column of a point holds no floor | 7 |
| the last step counts from the start of the window | 5 |
| a chart of several series moves by one column of dots | 2 |
| a chart of one series moves by whole cells | 5 |
| a point outside the window widens the axis | 12 |
| a line crosses a hole | 2 |
| a column keeps its largest point alone | 2 |
| the round step names the two ends of the window | 2 |
| the code reads the round step as the exact step | 4 |
| the view passes no step to the panel | 1 |
| no check of the kind of the panel for the field `step` | 1 |
| the measurement of the label column reads the covered axis | 1 |
| a chart with a window takes no grid | 16 |
| the labels of a chart on the grid name other moments | 7 |
| a diverging chart with two series on one side moves by dots | 1 |
| a diverging chart with one series on each side moves by cells | 1 |
| the end of the window lies before the last cell of a chart that moves by cells | 1 |

Two rules had no test at first. The test of the screen moved its window by a
whole count of steps, which hid the first rule from it. That test now moves
its window by 1,130 ms. A diverging chart with one series on each side had no
test of its move. Its test now asks for an odd shift.

One more rule left the code. The first form of stage 3 kept the largest
sample of each column of a filled chart before the draw. No test failed with
that rule out, because the fill of ratatui already reaches the largest sample
of a column. The code now gives each point to ratatui.

### Stage 4: the axis, the label column, the round step, and the small charts

The same probe ran on the code of stage 3 (`ca8f0a1`) and on the code of stage
4. The share is the mean share of the columns of dots that change between two
frames. The real runs lasted 150 seconds, and the probe ran the real runtime
and the real data sources.

| chart | stage 3 | stage 4 |
|---|---|---|
| real `network.rx`, sysinfo, narrow, axis from the data | 4.6% (worst 84%, 1 pair of 23 over 10%) | 1.1% (worst 4.3%, 0 pairs over 10%) |
| real `cpu`, sysinfo, wide | 0.3% | 0.1% |
| real `cpu`, sysinfo, 18 cells | 1.8% | 0.8% |
| real `memory`, sysinfo, widest | 0.0% | 0.2% |
| testdata, four charts | 0.3% to 1.2% | 0.3% to 1.4% |
| model, bursts, axis from the data, source returns every sample | 1.5% (worst 100%) | 0.2% (worst 2.1%) |

The stage 3 report measured 5.3 percent for the real `network.rx` over a longer
run. The run of stage 4 was shorter, so the two numbers are not one
measurement.

Before part C, a chart with a round step in a panel of 100 cells left 59 of
186 columns of dots with no point. It leaves none now (`a_chart_with_a_round_step_holds_a_point_in_each_column_of_its_plot`).

The chart of `network.rx` holds 48 columns of dots in place of 50. The label
column of the unit `bytes/s` holds 10 cells now, and its labels needed 5.

The time of one draw, in a release build, for a chart of 110 by 32 cells: 209
microseconds before stage 4, and 213 after it. A chart of 73 by 9 cells took 38
microseconds in both runs.

The author took each rule of stage 4 out of the code in turn and ran the tests
of the crate that holds the rule. Each row names one rule and the count of the
tests that failed.

| rule taken out | tests that failed |
|---|---|
| the axis has round ends | 7 |
| a limit that a data source declares wins over the round end (top and bottom) | 1 each |
| the round numbers of a count of bytes on the IEC scale are the powers of 2 | 6 |
| a panel in bits takes the round number of the bits | 2 |
| a diverging chart rounds each side | 1 |
| the bottom keeps a margin below the smallest value | 1 |
| the bottom is 0 for data near 0 | 2 |
| data of one value gets an axis with a height | 1 |
| a column of the label width of the unit (draw, and measure) | 6 each |
| the width of `percent`, `celsius`, or `seconds` | 7, 5, and 3 |
| the width follows the decimals, the letter of the scale, the unit, and the suffix | 1, 4, 2, and 5 |
| a label that is wider than the column shows whole | 9 |
| the runtime asks for the time that the plot shows | 4 |
| the point limit grows with the range | 1 |
| the range starts at the start of the plot | 4 |
| the range ends at the end of the range of the dashboard | 2 |
| only a chart with a round step carries `plot_dots` | 3 and 12 |
| the largest width of the label column is part of the range of counts | 1 |
| the reach is the largest reach of the range | 3 |
| `measure_label_width_in` reads the plot, and the view uses it | 2 and 1 |
| the stat tile and the grid part read the `min` and the `max` | 1 each |
| the data source `testdata` puts its points on the grid | 4 |

One mutation left no failure: a small chart that draws the oldest points in
place of the newest. The test of the small charts draws a chart that holds as
many points as its width, so both forms draw the same points. Another
mutation was equivalent to the code: `round_reach` never returns less than the
window, because a round step is never less than the exact step.

## Designs that the project rejected

- **Measure the widest label of each frame, and keep the largest width ever
  seen.** The column would only grow, and a chart would keep a wide column
  after a short peak. Fault: the width would then depend on the history of
  the panel, and two runs of one dashboard would draw two charts.
- **Cut a label to the fixed width.** A label that is wider than the width
  would lose its last characters. ADR 0065 forbids a cut label.

- **A bottom that is a round number that is not above the smallest value, with
  no margin.** A series that stays at a round value (20, for example) then lies
  on the lower border. A filled chart draws no fill there, and a line has no
  room. The test `a_filled_chart_of_one_series_draws_a_fill_below_its_line_in_the_bottom_row`
  found this fault. The chosen rule keeps 1 percent between the smallest value
  and the bottom.
- **A bottom of 0 for all data of 0 or more.** A chart of a temperature of 45
  to 60 degrees would then use the lower half of its height for nothing. The
  chosen rule keeps the rule of the 5 percent of padding for the place of 0.
- **A round number from the height of the data, as a classic axis does.** The
  step would follow the range of the data, so the ends would change each time
  the range changes. Fault: the axis would scale again in most frames, which is
  the fault that this decision removes.

- **Snap the window in the runtime.** The runtime would round `to` to a whole
  step. Fault: the runtime does not know the count of columns of dots. The
  widget chooses the width of the plot from the labels, and the labels follow the
  data. A sample between two steps still needs a rule.
- **One value for each step, by a rule, in the widget.** The widget would make
  buckets, take the largest, the mean, or the last value, and fill an empty step
  from its neighbours. Fault: it needs more code than the chosen design for the
  same result. A line chart also loses the range of a step. The data source
  still needs one rule.
- **Paint the dots without `Chart`.** The panel would paint each column itself.
  Fault: it copies the layout, the axes, and the marker code of ratatui. ADR 0096
  rejected this design, and ADR 0008 asks for a wrapper.
- **A round scale as the only choice.** The plot would show `dots * step`, which
  is not the stated window (132 s for `2m` on the `cpu` plot). Fault: a person
  does not get the exact window. The decision keeps this form as a panel field.
- **A fixed or stepped axis of values alone.** Fault: it does not touch the main
  cause, which is the phase of the column. It joins the chosen design as
  decision 5.
- **One step for each cell of a chart that moves by cells.** The grid of such a
  chart would hold one step for each cell. Fault: ratatui maps a point to a
  column of dots in proportion to the axis. A point would then take the left
  or the right column of its cell by a round of a number. That side would
  change from one cell to the next. The chosen design keeps one step for each
  column of dots, and it ends the plot at the end of a cell.
- **The chart with no dataset as the reference of the probe.** The panel would
  draw the chart with no dataset and the probe, and it would compare the two.
  Fault: two charts for one answer. Measured: 273 microseconds for one draw of
  110 by 32 cells, against 216 with a probe in a colour of its own.
