# ADR 0167: The end of an axis that follows a percentile grows at once and shrinks late

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-08 |
| Source | The owner of the project compared five rules with a measurement, and answered "5b for max_percentile only" on 2026-12-08. |
| Code | `HEADROOM`, `SHRINK`, `PercentileRule`, `percentile_top`, `two_digits_up`, and `percentile_ends` in `crates/thunderbox-widgets/src/axis.rs`. `NumberFormat::label_unit`, `scaled_down`, and `automatic_places` in `crates/thunderbox-widgets/src/value.rs`. `KeptEnds`, `TimeSeriesPanel::kept_ends`, `TimeSeriesPanel::ends_to_keep`, `side_value`, `top_value`, `rule_of`, `side_largest`, `Ends::of`, and `round_ends` in `crates/thunderbox-widgets/src/timeseries.rs`. `StripChart::kept_ends` and `StripPanel::ends_to_keep` in `crates/thunderbox-widgets/src/strip.rs`. `KeptAxes`, `Owner::of`, and `Owner::holds` in `crates/thunderbox-dashboard/src/kept.rs`. `DashboardView::render`, `time_series`, `strip_charts`, and `render_panel` in `crates/thunderbox-dashboard/src/view.rs`. The comment of the panel `network` of `crates/thunderbox/src/default.toml`. |
| Tests | The tests of `crates/thunderbox-widgets/src/axis.rs` whose names hold `two_significant_digits`, `the_end_of_a_chart_with_state`, and `a_percentile_of_0_or_less`. `crates/thunderbox-widgets/src/timeseries_kept_tests.rs`. `a_chart_of_a_strip_keeps_its_own_end_from_one_frame_to_the_next` in `crates/thunderbox-widgets/src/strip_tests.rs`. `crates/thunderbox-dashboard/tests/kept_end.rs`. The section Measurements names the tests that fail for each rule. |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0157](0157-the-top-of-a-value-axis-can-follow-a-percentile-of-the-data.md), [ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md) |

## Context

ADR 0157 lets a time series panel and a chart of a strip panel state
`max_percentile`. The end of each side was then the round number above the
percentile `P` of that side in the window. For a count of bytes on the IEC
scale, the round numbers are the powers of 2. The built-in panel `network`
states `max_percentile = 90`.

A measurement replayed the rates of the network of one machine against
several rules. These facts describe it:

- The recorded trace holds 2159 rates of one second, which are 36 minutes.
  The rate received has a median of `12KiB/s` and a 90th percentile of
  `122KiB/s`. The rate sent has a median of `7.5KiB/s` and a 90th
  percentile of `31KiB/s`.
- A second trace of 30 minutes is synthetic. It adds bursts of 10 to 100
  times a base rate. The conclusion rests on the recorded trace.
- The window holds the last 120 rates, and the percentile is the percentile
  90 of ADR 0157.
- A rescale of the chart is a step at which the end of either side changes.

This table holds the numbers of the recorded trace. Each pair names the side
received first and the side sent second. The median jump is the median ratio
of a change of the end. The unused room is the mean share of the plot above
the percentile. The clipped share is the mean share of the window above the
end.

| rule | rescales of the chart per hour | median jump | unused room | clipped share |
|---|---|---|---|---|
| powers of 2 (ADR 0157) | 92.1 | 2.00, 2.00 | 32.8%, 29.4% | 5.34%, 5.85% |
| 1, 2, and 5 times a power of 10 | 103.8 | 2.00, 2.50 | 25.7%, 36.9% | 5.57%, 5.10% |
| a finer ladder of 8 steps | 264.6 | 1.33, 1.33 | 12.6%, 14.8% | 7.39%, 7.79% |
| a band of 10 percent round the percentile of the last change | 351.6 | 1.16, 1.15 | 11.2%, 10.6% | 7.75%, 8.20% |
| a band of 20 percent round the percentile of the last change | 167.4 | 1.29, 1.30 | 20.0%, 18.5% | 6.46%, 7.09% |
| 5a: grow at once to 1.1 P, shrink below 0.5 E | 123.9 | 1.21, 1.20 | 17.7%, 20.0% | 7.10%, 6.93% |
| 5b: grow at once to 1.2 P, shrink below 0.5 E | 93.8 | 1.39, 1.33 | 22.7%, 23.8% | 6.39%, 6.46% |
| 5c: grow at once to 1.2 P, shrink below 0.67 E | 167.4 | 1.26, 1.28 | 17.9%, 16.8% | 6.62%, 7.44% |
| 5d: 5c, and the shrink waits 30 steps | 100.5 | 1.36, 1.33 | 22.3%, 20.6% | 6.26%, 6.93% |

On the synthetic trace, form 5d fell in one step after a burst. The ratio
of that fall was 46 for the side received and 43 for the side sent.

The owner compared the rules and chose form 5b for a chart that states
`max_percentile`, and for no other chart.

## Decision

1. **The rule.** A chart that states `max_percentile` and that has state
   follows these steps for the end `E` of its axis. A diverging chart applies
   them to each side by itself.
   1. The first frame takes `E = 1.2 * P`, rounded up to two significant
      digits.
   2. A percentile above `E` gives `E = 1.2 * P` at once, rounded up in the
      same way.
   3. A percentile below `0.5 * E` gives `E = 1.2 * P`, rounded up in the
      same way.
   4. Each other percentile keeps `E`.
   5. The end is never above the end that the chart takes with no field. A
      limit that the frames declare therefore still wins, as it does in
      ADR 0157. `round_ends` and `Ends::of` apply this rule.
2. **Two significant digits.** `two_digits_up` rounds the number that the
   label writes, and not the number of the data:
   - A panel that shows bits rounds the bits, by the factor of `Rule::of`.
   - A number with a letter of the scale rounds the number before the letter.
     The label `520Ki/s` is the number 520 and the letter `Ki`.
   - The end holds no decimal place that the label does not write. A share in
     percent writes a whole number, so `1.2 * 8 = 9.6` gives 10.
   - An end that moves the label to the next letter takes the rule again in
     that letter. 994 bytes round up to 1000 bytes, which the label writes as
     `1Ki`. The second pass gives 1024 bytes.

   The reason for the last two rules: the label states the end. A label
   `10%` over an end of 9.6 would state a number that the plot does not use.
   `NumberFormat::label_unit` gives the size of one unit of the written
   number and its count of places, by the rules of `NumberFormat::parts`.
3. **A percentile of 0 or less** takes the round end of ADR 0157. The value
   `1.2 * P` is not above such a percentile. A side whose values are 0 in more
   than 90 percent of the window therefore still ends at 1.
4. **A frame with no effect.** A side keeps the end of the frame before in a
   frame in which its percentile has no effect. Those frames hold too few
   values, a percentile that is not below the largest value, a `max` of the
   panel, or no data. The chart draws the axis of a chart with no field in
   such a frame. The reason: the window of the program holds too few values
   in its first seconds. A stored end of a chart with no field would then
   hold the axis of a power of 2 until the percentile left its band.
5. **The kept end is the drawn end**, after step 5 of decision 1. The reader
   then sees the number that steps 2 and 3 compare with `P`. A spike that
   enters the window raises the end of a chart with no field. It does not
   raise the kept end.
6. **The widgets.** The public type `KeptEnds` holds the end of the axis, or
   of each side of a diverging chart. `TimeSeriesPanel::kept_ends` takes the
   ends of the frame before, and `TimeSeriesPanel::ends_to_keep` returns the
   ends of this frame. `StripChart::kept_ends` and
   `StripPanel::ends_to_keep` do the same for each chart of a strip panel.
7. **A widget with no state.** `TimeSeriesPanel` and `StripPanel` stay
   widgets that a program can draw with no state. The value `None` of
   `kept_ends` is the default. Such a chart keeps the round end of ADR 0157,
   so its end does not change at each frame. The rustdoc of
   `TimeSeriesPanel::kept_ends` and of `KeptEnds` states this rule.
8. **The state lives in `DashboardView`.** The private type `KeptAxes` of
   `crates/thunderbox-dashboard/src/kept.rs` holds a map from the index of
   the panel and the index of the chart to `KeptEnds`. A time series panel
   takes the chart index 0. The reasons:
   - The view already holds what lasts as long as the screen: the selection
     and the marker. Only the renderer reads the ends.
   - The runtime replaces the snapshot at each set of queries, and the ends
     are not a fact of a query.
   - The full screen draws the same panel index through the same view, so it
     reads and writes the same end (ADR 0139).
   - The widgets stay free of state, as decision 7 states.
9. **A lock.** `DashboardView::render` takes `&self`. `DashboardView` is
   `Clone`, `Send`, and `Sync`. A `Mutex` holds the ends, so the view keeps
   each of these properties. A clone of the view copies the ends.
10. **A new start.** `KeptAxes::start_frame` runs at the start of `render`. It
    forgets every end when the dashboard, `Snapshot::range`, or
    `Snapshot::variables` differs from the frame before. A new time range, a
    new dashboard file, and a change of a variable therefore start each chart
    from step 1. The panel of the full screen is not one of these facts, and
    a refresh of the same range keeps the ends.

    The file reader accepts `nan` in the `value` of a threshold, and such a
    number never equals itself. The fields `min` and `max` cannot hold `nan`,
    because the reader rejects an end that is not finite (ADR 0239).
    `==` then finds a dashboard different from its own copy.
    `Owner::holds` therefore compares the texts of `Debug` of the two
    dashboards when `==` finds a difference. Each such text writes `nan` as
    `NaN`, so a dashboard with `nan` keeps its ends. A dashboard with no such
    number never builds a text after the first frame.
11. **The update.** `render_panel` builds each chart with its kept ends. It
    stores `ends_to_keep`, and it draws. `ends_to_keep` returns at once for a
    chart that follows no percentile, and for a chart whose `max` wins over
    its percentile. It builds no plot for such a chart. A panel that the method does not
    draw keeps its ends. The measurement of the label column of
    `label_widths` runs first, with the same kept ends. Both passes give the
    same end: a new end `E` holds `E >= 1.2 P > P` and `0.5 E <= P`, and a
    kept end already holds `0.5 E <= P <= E`. Step 5 lowers `E` to a value
    that is still at or above `P`.
12. **ADR 0023 holds.** The runtime never reads the view. The point limit of
    a panel depends on its area and on a fixed label column of 4 to 12 cells,
    in `DashboardRuntime::plot_dots_of`. The ends change no query.
13. **The label column.** A chart that follows a percentile has no known top.
    Its label column therefore takes the width of its format, or the width
    that the panel states
    ([ADR 0161](0161-the-label-column-of-a-chart-takes-a-width-that-is-planned-ahead.md),
    decision 12). The plan never reads the kept end. Each label of a kept end fits the width of
    its format:
    - An end writes two significant digits and no other place, so its number
      holds 3 characters at most, as `520` or `8.3`. The format plans 5, as
      `999.9`.
    - A middle label writes half of the end, by the rule of the format. Half
      of `99Ki/s` is `49.5Ki/s`.
    - A unit with no letter of the scale, such as `percent`, plans three whole
      digits. Its end is never above the end with no field (step 5), so the
      end writes no more digits than that end.

    For the format of the panel `network`, the widest end takes 7 cells, as
    `8.3Mi/s`. The widest label takes 8 cells, as `49.5Ki/s`. The plan holds 9
    cells, as `999.9Mi/s`. The test
    `each_label_of_a_kept_end_fits_the_planned_width_of_its_format` checks
    eight formats over 761 percentiles from 0.0001 to 10^15.

    A plan from the numbers of a declared range would not hold a kept end. A
    range of 0 to 100 seconds writes `100s` in 4 cells, and a kept end of
    0.84 seconds writes `0.84s` in 5 cells. The test
    `a_small_kept_end_under_a_declared_range_shows_its_label` holds that
    case.

Every other automatic axis keeps the round ends of ADR 0113. The bottom of
the axis keeps its rule. The percentile, its rank, and the count of values
below which it has no effect keep the rules of ADR 0157.

This record replaces rule 1 of decision 5 of ADR 0157, the round top, for a
chart with state. Each other rule of ADR 0157 holds.

## Consequences

- A label of a kept end states two significant digits, as `520Ki/s`,
  `63Ki/s`, or `1.3Mi/s`. It is not a round number. Decision 13 states why
  each such label fits the label column.
- A label of a kept end can need more cells than a round end. The end
  `8.3Mi/s` takes 7 cells, and the round end `8Mi/s` takes 5. A width that a
  panel states with `label_width` holds (ADR 0161). A label that is wider
  than that width shows the symbol `—`.
- The first frame after the start of the program, after a new time range,
  and after a change of a variable takes `1.2 * P`. The end of the frame
  before such a change does not survive it.
- A burst still makes the end fall in one step when the burst leaves the
  window. The test of a burst measures a fall from `600Ki/s` to `63Ki/s`, a
  ratio of 9.5.
- A program that embeds the view gets the rule with no change. A program that
  draws a widget alone keeps the rule of ADR 0157, unless it holds a
  `KeptEnds` for each chart.
- A program that makes a new view for each frame starts each end again at
  each frame. The tutorial that embeds a dashboard makes one view before its
  loop, and it says why.
- The view compares the dashboard with its copy at each frame. A dashboard is
  small, so the cost is a few comparisons of texts and numbers. A dashboard
  that holds `nan` also builds its text of `Debug` at each frame.
- The scene `app` keeps `100/s` at each end of the panel `network`. Its
  queries declare the range 0 to 100, so step 5 of decision 1 holds the end.
  The scene `max_percentile` draws a new end, because its window stands still
  and the first frame takes `1.2 * P`.
- A later change of the rule of the label of a number can change the end,
  because `NumberFormat::label_unit` follows `NumberFormat::parts`. Such a
  change must keep the tests of `two_digits_up`.

## Measurements

**The red runs.** The tests came before the code. The first run did not
compile: the library tests of `thunderbox-widgets` held 77 errors, and each
named a type, a method, or a function that did not exist yet. The 6 tests of
`crates/thunderbox-dashboard/tests/kept_end.rs` compiled, and each failed:
the panel drew the round end `50%`. The second run held stubs with no
behaviour, and 20 tests failed: 14 of the widgets and the 6 of the view.
Four tests passed with the stubs, because a stub with no behaviour keeps
their rule. The test check below shows each of them red. Three parts of the
tests came after the code. Each came from a rule of the test check that no
test held:

- the test `a_side_whose_percentile_has_no_effect_keeps_its_end`;
- the case of a diverging chart in
  `the_kept_end_never_lies_above_the_end_of_a_chart_with_no_field`;
- the second chart with a percentile in
  `a_chart_of_a_strip_panel_keeps_its_end_through_the_view`.

**The test check.** A reader took each rule out of the code in turn, as
section 4.3 of `CLAUDE.md` states. Each run was
`nix develop -c cargo test --no-fail-fast` on the whole workspace. Each count
is the count of the last run of its rule.

| rule taken out | tests that failed |
|---|---|
| the factor 1.2 (1.0 in its place) | 21 |
| the shrink below half the end (no shrink) | 5 |
| the kept end inside the band (a new end at each frame) | 13 |
| the growth when the percentile passes the end (no growth) | 5 |
| a percentile of 0 or less takes the round end | 1 |
| the letter of the scale (the number of the data) | 6 |
| no place that the label does not write | 2 |
| the second pass in the next letter | 1 |
| two significant digits (three in their place) | 4 |
| the bits in `label_unit` (the bytes in their place) | 2 |
| each side reads its own kept end (the sides swapped) | 13 |
| the upper side keeps its end in a frame with no effect | 1 |
| the lower side keeps its end in a frame with no effect | 1 |
| a chart that does not diverge keeps its end in a frame with no effect | 3 |
| the lower side stores its end | 1 |
| a chart with no state takes the round end (the band in its place) | 9 |
| step 5 in `round_ends` | 3 |
| step 5 in `Ends::of` | 2 |
| a chart of a strip passes its kept ends to its chart | 2 |
| `StripPanel::ends_to_keep` asks each chart | 2 |
| a new time range starts from step 1 | 1 |
| a new value of a variable starts from step 1 | 1 |
| a new dashboard starts from step 1 | 1 |
| a refresh of the same range keeps the ends | 1 |
| the full screen is not part of the new start | 1 |
| the view stores the ends of a time series panel | 4 |
| the view stores the ends of each chart of a strip | 1 |
| the view passes the kept ends to a time series panel | 6 |
| each chart of a strip reads the ends of its own index | 1 |
| each chart of a strip stores the ends at its own index | 1 |
| `ends_to_keep` returns before the plot for a chart with no percentile | 1 |
| a dashboard with `nan` compares the texts of `Debug` | 1 |
| a chart with a percentile has no known top in the plan of ADR 0161 | 2 |

**The repairs after the rebase on ADR 0161.** Four tests came before the
three repairs of decisions 10, 11, and 13. The first run had these results:

- `a_chart_with_no_percentile_builds_no_plot_for_its_kept_ends` failed:
  `ends_to_keep` built 1 plot for a chart with no percentile.
- `a_number_that_is_not_a_number_in_the_file_keeps_the_ends` failed: the
  second frame showed `48%`, because each frame started from step 1.
- `each_label_of_a_kept_end_fits_the_planned_width_of_its_format` failed on
  its own claim. It expected a widest label of 7 cells, and the widest label
  is the middle label `49.5Ki/s` of 8 cells. The test now states 7 cells for
  an end and 8 cells for a label. Each label fits the plan.
- `a_small_kept_end_under_a_declared_range_shows_its_label` passed, because
  decision 12 of ADR 0161 already gives a chart with a percentile no known
  top. The test check above shows it red.

**The time of a frame.** A probe that the repository does not keep drew the
built-in dashboard on 110 by 30 cells. The dashboard read the data source
testdata, with the replacements of the scene `app`. The probe ran
`cargo test --release` in the shell of the flake, on a machine where other
builds ran. Each figure is the best of 10 batches of 500 frames:

| code | one frame, in microseconds | `ends_to_keep` of the panel `cpu`, in nanoseconds |
|---|---|---|
| no return before the plot | 668 to 698 | 722 to 743 |
| a return before the plot | 659 to 665 | 3 |

The return saves about 0.7 microseconds for each of the 4 charts that follow
no percentile: `cpu`, `user+system`, and the two charts of `memory`. That is
about 3 microseconds of a frame, which is less than the spread between two
runs. The panel `network` follows a percentile. Its `ends_to_keep` takes 4.7
microseconds, and its draw alone takes 57 microseconds. Its second plot is
therefore about 8 percent of that panel and 0.7 percent of the frame. The
second plot does not matter.

**The burst.** The test
`a_burst_of_30_frames_at_50_times_the_base_changes_the_end_5_times` moves a
window of 120 samples by one second at each of 262 frames. The base rate is
`10Ki/s` times a factor from 0.8 to 1.2. The burst holds 30 samples at 50
times the base. The window starts full of the base. The window then moves
until the burst leaves it. The kept end changed 5 times: `14Ki/s`, `63Ki/s`,
`490Ki/s`, `600Ki/s`, `63Ki/s`, and `15Ki/s`. The round end of a chart with
no state changed 6 times: `16Ki/s`, `64Ki/s`, `512Ki/s`, `1024Ki/s`,
`512Ki/s`, `64Ki/s`, and `16Ki/s`. A model of the rule in Python, which
shares no code with the program, gave the same ends before the code existed.

## Designs that the project rejected

- **The powers of 2 (ADR 0157).** Each change of the end is a jump by a
  factor of 2. The plot leaves 29 to 33 percent of its height above the
  percentile empty.
- **1, 2, and 5 times a power of 10.** The chart rescales 104 times per
  hour, against 92 for the powers of 2. Its median jump is 2.0 and 2.5, and
  its unused room is 26 and 37 percent. It is no better.
- **Any whole number as the end.** The percentile changes at almost each
  refresh, so the end would change with it. A chart that changes its axis at
  almost each refresh moves each line on the screen.
- **A symmetric band of 10 or 20 percent round the percentile of the last
  change.** The chart
  rescales 352 and 167 times per hour, which is 2 to 4 times the rescales of
  the powers of 2.
- **Form 5d, a shrink that waits 30 steps.** On the synthetic trace, the end
  fell in one step by a ratio of 43 to 46 after a burst.
- **A `render` that takes `&mut self`.** It breaks each program that embeds
  the view, the tutorial, and 38 calls in the tests.
- **A `RefCell` in the view.** It removes `Sync` from `DashboardView`.
- **The state in the snapshot or in the runtime.** The runtime replaces the
  snapshot at each set of queries. The runtime would also then hold a fact of
  the screen, and ADR 0023 keeps the queries free of the screen.
- **The state inside the widget, behind a lock.** A widget is a value that a
  program builds for each frame. A program that draws a widget alone would
  then need to keep the widget, and not a small value.
- **The band end before step 5 as the kept end.** The reader would see the
  end of a chart with no field. Steps 2 and 3 would then compare `P` with a
  number that the screen does not show.
- **Two significant digits of the number of the data.** The measurement used
  this form. A label then reads `527Ki/s` for an end of 540,000 bytes, which
  is three significant digits.
