# ADR 0192: An area fills up to the end of its axis, and sysinfo reduces the parts of one stack from one sample

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A picture of the owner of the project, on 2026-12-18. The panel `user+system` of the built-in dashboard showed no band `system` in many columns, and its legend read `■system  35% ■user  87%`, which is 122%. The owner asked the project to "fix both the clip and the reduce". |
| Code | `Plot::cut_to_the_axis`, `cut_edge`, `TimeSeriesPanel::render_in`, and `TimeSeriesPanel::render_diverging` in `crates/thunderbox-widgets/src/timeseries.rs`. `StackGroup`, `GROUPS`, and `group_of` in `crates/thunderbox-source-sysinfo/src/stack.rs`. `History::range_until`, `History::reduce_group`, and `History::newest` in `crates/thunderbox-source-sysinfo/src/history.rs`. `Store::end_of_group` and `GroupEnd` in `crates/thunderbox-source-sysinfo/src/collect.rs`. The function `query` in `crates/thunderbox-source-sysinfo/src/lib.rs`. |
| Tests | In `crates/thunderbox-widgets/src/timeseries_stack_tests.rs`: `a_band_whose_edge_lies_above_the_top_of_the_axis_fills_up_to_the_top`, `a_band_whose_edge_crosses_the_top_fills_up_to_the_top_from_that_place`, `a_band_whose_edge_lies_below_a_stated_min_draws_no_dot_and_the_band_above_fills_from_the_bottom`, `a_stacked_chart_of_three_series_above_the_top_draws_no_band_that_lies_wholly_above_it`, and the five tests whose names start with `the_cut` or `a_line_that_crosses`. In `crates/thunderbox-widgets/src/timeseries.rs`: `a_filled_chart_of_one_series_above_the_top_fills_each_cell_of_the_plot`, `a_filled_chart_of_two_series_above_the_top_shows_the_lower_series_below_the_higher`, `each_side_of_a_diverging_chart_fills_up_to_its_end_for_a_value_past_the_stated_max`, and `a_chart_that_is_not_filled_draws_no_line_above_the_top`. `a_stacked_strip_chart_whose_sum_passes_the_stated_top_fills_up_to_the_top` in `crates/thunderbox-widgets/src/strip_tests.rs`. The four tests of `crates/thunderbox-source-sysinfo/src/stack.rs`. In `crates/thunderbox-source-sysinfo/src/history.rs`: `each_part_of_a_stack_group_takes_its_value_of_the_sample_with_the_largest_sum`, `the_first_sample_wins_a_tie_of_the_sum_for_each_part_of_the_group`, `each_reduced_step_of_the_group_holds_one_sample_and_the_range_keeps_the_largest_sum`, `the_memory_group_takes_the_sample_with_the_most_memory_that_is_not_free`, `a_series_in_no_group_keeps_the_largest_sample_of_each_step_by_itself`, `a_step_of_a_group_with_no_rank_keeps_the_largest_value_or_the_hole`, `a_hole_of_the_parts_that_rank_a_group_gives_that_sample_no_rank`, `a_range_with_a_last_moment_reads_no_later_sample_and_keeps_the_grid_of_the_window`, and `a_moment_with_two_samples_of_a_group_gives_the_first_sample_to_each_part`. `the_queries_of_one_moment_read_the_same_samples_of_a_stack_group` in `crates/thunderbox-source-sysinfo/src/lib.rs`. The file `docs/contributor/mutants/0192-the-stack-groups-and-the-cut-of-an-edge.toml` takes each rule out of the code. |
| Related | [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0140](0140-a-chart-can-stack-its-series.md), [ADR 0150](0150-the-data-source-sysinfo-reads-the-user-share-and-the-system-share-of-the-processor.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0171](0171-the-data-source-sysinfo-collects-on-its-own-clock-apart-from-the-refresh.md), [ADR 0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md), [ADR 0176](0176-the-allocations-of-a-frame-have-a-budget-that-a-test-holds.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md) |

## Context

The panel `user+system` of the built-in dashboard stacks the series
`cpu.user` and `cpu.system`, and it states `max = 100`. The owner of the
project saw that panel on the full screen with the range `now-128m`, while
the load of the machine was about 40. Two faults acted together.

### The first fault: the clip of an area

The time series panel draws each area with the chart of ratatui. A layer of
the type `Area` draws each pair of points with `FilledLine`, in
`ratatui-widgets-0.3.2/src/canvas/line.rs`. `FilledLine` first cuts the
segment to the bounds of the plot. It draws nothing when the whole segment
lies above the top of the plot. A band whose upper edge lies above the top
therefore drew no dot at all in that part. The band `system` left the plot,
and the band `user` stood alone below it.

The fault reaches each chart that draws an area:

- a stacked chart, whose sum passes a stated `max`;
- a filled chart with no stack, whose value passes a stated `max`;
- a diverging chart, whose value passes the end of its side. The field `max`
  gives each side one end;
- a chart of a strip panel, which draws with the same code;
- a chart whose edge lies below a stated `min` above 0. The chart of ratatui
  also draws a dot for each point. A point below the bottom therefore drew a
  dot in the row under the plot.

A chart with no fill and a chart of the glyph `line` draw no area. Each one
draws a line, and a line that leaves the plot leaves no gap of colour.

### The second fault: the reduce of each part by itself

A range of 128 minutes holds 7,680 samples of each series at one sample each
second. The panel asks for about 200 points. ADR 0113 divides the range into
steps of one width, and each step of the data source sysinfo keeps its
largest sample. The data source took that largest sample for each series by
itself. The largest `cpu.user` of a step and the largest `cpu.system` of the
same step can come from two samples. Their sum can then pass 100%, although
no sample passes 100%. `cpu_shares` in `cpu_times.rs` returns no sample when
the user time and the system time grow more than the total time.

The same fault reaches each stack whose parts one sample records together.
The chart `ram` of the built-in dashboard stacks `memory.apps`,
`memory.wired`, `memory.compressed`, and `memory.cache`.

### A third fault: two queries of one panel

The runtime runs the targets of one panel one after the other, with one
moment `now`. Each query takes the lock of the store by itself. The collector
can push a sample between the query of `cpu.user` and the query of
`cpu.system`. The collector reads the machine 200 milliseconds before each
moment of its grid (ADR 0171), so that the sample is in the store when a
refresh starts. A read of the machine can take longer than that under a high
load. The newest step of the two series then holds a different count of
samples. A short range returns each sample with no reduce. The newest point
of one part then comes from a sample that the other part does not hold. The
legend reads the newest point of each series, so its sum can pass 100% in
that case too.

## Decision

The project takes three rules.

### An area fills up to the end of its axis

The time series panel cuts the upper edge of each area to the ends of the
axis of values. It does so before it gives the points to ratatui.
`Plot::cut_to_the_axis` applies `cut_edge` to each series:

1. A point past an end moves onto that end.
2. A line between two points that crosses an end gets a new point where it
   crosses. A line that crosses both ends gets two points, in the order of
   time.
3. The end that the base of the series lies on keeps each point past it. The
   base is the line that the area fills from. The edge of a stack below the
   bottom then lies under the band above it, and that band fills from the
   bottom of the plot. The edge of a band that lies wholly below the bottom
   draws no dot.
4. Each run of points stays a run. A hole between two runs stays a hole.
5. A series with no point past an end keeps its points, and the cut makes no
   copy.

The panel cuts each area of a stacked chart, of a filled chart, and of a
filled diverging chart. It cuts no line: a chart with no fill, and each
chart of the glyph `line` or `heavy line`. The cut runs after the percentile
clip of ADR 0157, which moves each value above the top of the percentile onto
that top and marks it. The cut then finds no point past the top in such a
chart, and the marks stay as they were.

### Each part of a stack group comes from one sample

`crates/thunderbox-source-sysinfo/src/stack.rs` names each stack group. A
stack group is a set of series that one sample records together, and whose
values a panel adds as the parts of one whole. The data source holds two
groups:

| group | series | the series that rank a sample |
|---|---|---|
| `cpu` | `cpu.user`, `cpu.system` | `cpu.user`, `cpu.system` |
| `memory` | `memory.apps`, `memory.wired`, `memory.compressed`, `memory.bytes`, `memory.cache`, `memory.free` | `memory.bytes`, `memory.cache` |

A range can hold more samples than the budget. Each step of a series of a
group then takes the sample of the step with the largest rank. The rank of a
sample is the sum of the values that the ranked series hold at its moment.
Each part takes its own value of that sample. The first sample wins a tie. A
hole adds nothing to the rank, and a sample whose moment holds no finite
value of a ranked series has no rank. A step whose samples hold no rank
keeps the rule of a series in no group: the largest value, or a hole.

The memory group ranks by the memory in use and the cache, which is the
memory that is not free. The series `memory.bytes`, `memory.cache`, and
`memory.free` add up to the whole memory of the machine in each sample. A
rank that adds `memory.free` would therefore give each sample the same rank.
The parts `memory.apps`, `memory.wired`, and `memory.compressed` lie inside
`memory.bytes`, so they add nothing new to the rank.

Each other series keeps the rule of ADR 0113: the largest sample of the step,
by itself. These series stay in no group:

- `cpu`, `cpu.cores`, and `memory` are each one value, and not a part of a
  whole that a sample records with other parts;
- `temperature` and `temperature.cores` are no parts of a whole;
- `swap` and `swap.bytes` are each one value of a whole with no other part;
- `swap.in` and `swap.out`, and `network.rx` and `network.tx`, are two
  directions. The built-in dashboard draws them on the two sides of a
  diverging chart, and each side keeps its own peak;
- the series of each network interface take a name that changes with the
  machine, and a stack of them has no declared top;
- `memory.pressure` is one value.

A moment can hold two samples of one series (ADR 0172). A series of a group
gives the first sample of such a moment, in both cases: with a reduce and
with no reduce. Each part of the moment then comes from one sample. A series
in no group keeps the rule of ADR 0172.

### The queries of one moment read the same samples of a group

`Store::end_of_group` keeps, for each group, the newest sample of the group at
the first query of a moment `now`. Each later query of the same moment reads
no sample after that end. The grid of the steps keeps the whole width of the
range, so the end changes no step. The first query of a later moment takes a
new end. The two queries of the panel `user+system` therefore read the same
samples, also when the collector pushes a sample between them.

## Consequences

- A band of a stacked chart never leaves the plot. A sum past the top fills
  the plot up to the top, and the legend still states each true value. A band
  that lies wholly above the top draws no dot, because the plot holds no room
  for it.
- A filled chart and a diverging chart fill up to the end of the axis for a
  value past that end. The new scene `past_the_top` records the three cases.
- The sum of the parts of a step of a group is the sum of one sample. A stack
  of `cpu.user` and `cpu.system` therefore never passes 100% in the data, and
  the newest values of the legend come from one sample.
- The peak of a part by itself can leave the answer. For example, the user
  time of a step can have its peak in one sample, and the sum can have its
  peak in another sample. The step then shows the user time of the second
  sample. The peak of the sum stays in
  the answer. ADR 0113 promises that the largest sample of a window stays in
  the answer. For a series of a group, this record replaces that promise with
  the sample of the largest sum.
- The store file of ADR 0185 and ADR 0187 holds samples, and not reduced
  points. The reduce runs at each query. The file therefore keeps its format,
  and an old file gives the new rule at once.
- A new stack of the data source must take a row of `GROUPS` when one sample
  records its parts. A test of `stack.rs` checks that each name is a signal of
  the data source, and that no series belongs to two groups. No test finds a
  stack that the table does not name.
- The data source testdata makes each point from its moment alone, so the two
  parts of one moment come from one point already. It needs no group.
- The end of a group holds the store for one moment only. A query that runs
  with an older `now` than the end of the group, after a later query, takes a
  new end. A clock that moves back therefore costs one new end, and it reads
  no wrong sample.

## Measurements

### The cost of a query

A probe in the tests of `history.rs` filled a store with one sample each
second for 24 hours and one second: 86,401 samples of each of 10 series. The
series were `cpu`, `cpu.user`, `cpu.system`, the six series of the memory
group, and `memory`. It timed `History::range` with a budget of 200 points,
11 times, and it gave the median. The probe ran three times with this
command, and the project did not keep it:

```
nix develop -c cargo test --release -p thunderbox-source-sysinfo --lib probe -- --ignored --nocapture --test-threads 1
```

The machine was a Mac with 10 cores. The load average of one minute was 122
to 140, because other builds ran at the same time. The table gives the range
of the three medians.

| window | `cpu`, in no group | `cpu.user`, in a group of two ranked series | `memory`, in no group | `memory.apps`, in a group of two ranked series |
|---|---|---|---|---|
| 2 minutes | 0.0007 ms to 0.0008 ms | 0.0008 ms | 0.0007 ms | 0.0007 ms to 0.0008 ms |
| 2 hours and 8 minutes | 0.19 ms to 0.20 ms | 0.12 ms to 0.38 ms | 0.19 ms to 0.47 ms | 0.12 ms |
| 24 hours | 1.94 ms to 6.16 ms | 1.26 ms to 1.70 ms | 1.93 ms to 13.1 ms | 1.27 ms to 3.35 ms |

A series in no group runs the code of ADR 0113 with no change, so its column
gives the cost before this record. The reduce of a group reads each ranked
series once, beside the series itself, and it builds no list of `Option`
values. It took less time than the old reduce in each run of 24 hours. The
largest numbers of the table came from single runs under the load of the
other builds. The query holds the lock of the store for the reduce of each of
its series, as it did before this record. ADR 0187 measured 0.04 ms for a
query of 2 minutes of each of 56 series, and 56 times 0.0008 ms gives
0.045 ms here.

### The allocations of a frame

The test `crates/thunderbox-dashboard/tests/allocations.rs` passed with no
change of a budget: `APP_BUDGET` stays 8,141, `APP_LARGE_BUDGET` stays 15,162,
and `EVERY_KIND_BUDGET` stays 3,527. `cut_edge` returns before it allocates
when no point of a series passes an end, and no chart of those tests passes
an end.

### The scenes

A probe build wrote one line to a file each time that `cut_edge` moved a
point. Each scene of `scripts/record-demo.py` that draws a dashboard ran
with that build. Only the new scene `past_the_top` wrote lines. No other
scene holds a value past an end of its axis, so no other picture changes.

## Designs that the project rejected

- **The mean of each step.** Each part takes the mean of its samples in the
  step. The sum of the means is the mean of the sums, so the stack never
  passes the whole. But a short peak of the processor vanishes in a long
  range, and ADR 0113 chose the largest sample for that reason: a person
  looks at a long range to find the peak.
- **The largest sample of each part by itself.** This was the rule before
  this record. It keeps the peak of each part, but the sum of two samples can
  pass the whole, as the picture of the owner showed with 122%.
- **A rank of the memory group that adds the free memory.** The series
  `memory.bytes`, `memory.cache`, and `memory.free` add up to the whole memory
  of the machine in each sample, so each sample has the same rank. The rank
  then chooses the first sample of each step, which is no peak. The mutant
  `the memory group ranks by the memory that is not free` takes this design,
  and a test fails.
- **A fix in ratatui.** `FilledLine` belongs to another project. The panel
  gives ratatui points that lie inside the plot, so the fix needs no change
  of a dependency.
- **The cut of each line.** A line chart that leaves the plot draws no gap of
  colour. A cut would draw a flat line on the top, which shows a value that
  the data does not hold.
- **A clamp of each point with no new point where the edge crosses the
  end.** The edge then runs from the last point inside the plot to the next
  point on the top. The fill then misses a part of the band before the place
  where the edge crosses.
- **One lock of the store for the queries of one panel.** The runtime would
  need to know which queries belong together, and the trait of a data source
  holds no such call. The end of a group gives the same result inside the
  data source.
