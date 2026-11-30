# ADR 0113: A chart puts each point on a grid of time that does not move with the window

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `TimeGrid` in `crates/thunderbox-core/src/timegrid.rs`. Stage 1 holds this type. Stage 2 adds the reductions of `History::range` in `crates/thunderbox-source-sysinfo/src/history.rs` and of `TestData::timestamps` in `crates/thunderbox-source-testdata/src/lib.rs`. Section "What each stage holds" lists the later stages. |
| Tests | `the_cpu_plot_has_a_step_of_909_milliseconds`, `a_moment_keeps_its_step_when_the_window_moves`, `a_moment_on_the_border_of_two_steps_belongs_to_the_later_step`, `a_moment_before_the_epoch_has_a_negative_step`, `the_limits_of_the_number_give_a_step_and_never_panic`, `each_round_step_of_the_list_is_a_step`, `the_reduction_keeps_the_largest_sample_of_a_step`, `the_reduction_gives_the_same_point_for_100_windows_that_move_by_one_sample`, `a_hole_never_wins_over_a_number` in `crates/thunderbox-core/src/timegrid.rs`; `a_moment_that_two_successive_answers_share_holds_the_same_value`, `the_largest_sample_of_the_range_is_in_each_answer` in `crates/thunderbox-source-sysinfo/src/history.rs`; `a_time_that_two_answers_share_holds_the_same_value_in_both`, `each_time_of_an_answer_is_the_first_moment_of_a_step_of_the_grid` in `crates/thunderbox-source-testdata/src/lib.rs`; `a_panel_over_testdata_gets_the_same_value_for_the_same_moment` in `crates/thunderbox-dashboard/tests/runtime.rs`; `a_moment_that_two_successive_windows_share_gets_the_same_time_in_both` in `crates/thunderbox-source-prometheus/src/step.rs` |
| Related | [ADR 0009](0009-the-data-source-reduces-the-points.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md) |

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
   window.
3. A chart of one series moves by one column of dots. A filled chart of several
   series moves by one whole cell, because of the compositor of ADR 0096. This
   is answer 2.
4. When one step holds several samples, a data source keeps the largest. The
   sysinfo data source and the testdata data source reduce on the grid, and the
   history of sysinfo never drops the largest sample. This is answer 3.
5. A chart with no stated limits takes the next round number above the data as
   its top: 1, 2, 5, or 10 times a power of ten, or of 1024 for a count of bytes
   on the IEC scale. This is answer 4.
6. The column of the value labels has one width that depends on the unit and the
   form, as the columns of a table have (ADR 0087). This is answer 5.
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
    `a_point_outside_the_window_still_widens_the_axis_of_time`.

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
| 3 | `TimeSeriesPanel` on the grid, the moves of decision 3, the edges, and the panel field of decision 2 (decisions 1, 2, 3, 7, and 10) | later |
| 4 | The axis of values and the width of the labels (decisions 5 and 6) | later |
| 5 | Tests that the stat tile chart and the small chart of the grid panel move as one shape | later |
| 6 | The documents and the pictures of each chart that moves | later |
| 7 | The refresh against a fixed clock (decision 8) | later |

A later stage changes this table when it merges.

## Consequences

- No panel uses `TimeGrid` after stage 1. The data sources `sysinfo` and
  `testdata` use it after stage 2.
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

The command that measures the shape:

```
nix develop -c cargo run -p thunderbox-dashboard --example jitter_probe -- sim
```

It runs on the branch `jitter-probe`, which no merge brought into `main`. The
measure takes two frames in a row. It decodes the dots of the plot, takes out
the best whole shift of 0 to 6 columns, and counts the columns whose set of dots
differs. A chart that moves as one rigid shape gives 0 percent. The results are
in the section "Context".

## Designs that the project rejected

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
