# ADR 0223: The data source sysinfo reduces a panel of one number from each sample of the window

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-26 |
| Source | A review of the code of the project, on 2026-12-26. |
| Code | `QueryRequest::reduce` in `crates/thunderbox-core/src/query.rs`, `Field::reduced` and `Field::reduce` in `crates/thunderbox-core/src/frame.rs`, `Reduce::apply_to` in `crates/thunderbox-core/src/reduce.rs`, `Panel::reduce_of_queries` in `crates/thunderbox-core/src/dashboard.rs`, and `TimeGrid::largest_of_each_step` in `crates/thunderbox-core/src/timegrid.rs`. `run_panel` and `convert_input` in `crates/thunderbox-dashboard/src/query.rs`. `reduce_frames` in `crates/thunderbox-widgets/src/panel.rs`. `History::reduce`, `History::range_until`, and `Samples::count_between` in `crates/thunderbox-source-sysinfo/src/history.rs`, and the function `query` in `crates/thunderbox-source-sysinfo/src/lib.rs`. |
| Tests | `a_reduction_reads_each_sample_of_the_window_at_each_point_limit`, `a_reduction_leaves_the_points_of_the_answer_as_they_are`, and `a_reduction_of_a_stack_group_reads_the_samples_of_the_first_query_of_the_moment` in `crates/thunderbox-source-sysinfo/src/lib.rs`. `a_query_returns_the_bits_that_the_rule_with_copies_returns_for_each_window` and `the_count_of_a_range_is_the_count_of_the_samples_that_the_range_returns` in `crates/thunderbox-source-sysinfo/src/history.rs`. `a_column_gives_the_number_of_the_data_source_for_the_same_step_alone` in `crates/thunderbox-core/src/frame.rs`. `the_input_unit_reaches_the_reduced_number_and_never_a_count` in `crates/thunderbox-dashboard/src/query.rs`. The two tests of `crates/thunderbox-dashboard/tests/reduce.rs`. The file `docs/contributor/mutants/0223-reduce-each-sample.toml` takes each rule out of the code. |
| Related | [ADR 0009](0009-the-data-source-reduces-the-points.md), [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0062](0062-downsamples-promises-a-step-that-no-code-takes.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md), [ADR 0172](0172-a-moment-of-the-data-source-sysinfo-that-holds-several-samples-gives-the-largest-of-them.md), [ADR 0187](0187-the-built-in-dashboard-keeps-one-day-and-the-write-of-the-store-file-holds-the-lock-only-for-a-snapshot.md), [ADR 0192](0192-an-area-fills-up-to-the-end-of-its-axis-and-sysinfo-reduces-the-parts-of-one-stack-from-one-sample.md), [ADR 0205](0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md) |

## Context

A stat panel, a gauge panel, and a bar gauge panel reduce each series to one
number. The field `reduce` names the step, such as `min` or `mean`.

The data source sysinfo returns the largest sample of each step of time when the
window holds more samples than the point limit (ADR 0113). That rule keeps each
peak of a chart. The three panels applied their step to the same points. The step
`min` then gave the smallest of the peaks, and the step `count` gave the count of
the points. The step `last` gave the peak of the newest step of time. The point
limit follows the width of the panel and the marker, so each number changed with
them.

The section "Measurements" shows the fault on a store of one hour.

## Decision

1. A query states the step of its panel. The field `reduce` of `QueryRequest`
   holds the step of a stat panel, a gauge panel, or a bar gauge panel. It holds
   `None` for each other kind of panel.
2. A data source can calculate the number of that step from more values than it
   returns. It writes the step and the number into the field `reduced` of the
   column. The points of the answer do not change.
3. A panel takes that number when its own step is the same step. It reduces the
   points of the column in each other case.
4. The data source sysinfo calculates the number from each sample of the window.
   The number equals the number of an answer that has no limit of points. A
   moment with two samples therefore counts as one value (ADR 0172 and ADR 0192).
5. A series of a stack group calculates its number from its own samples. The sum of
   the largest numbers of two parts can pass the whole, because each number can
   come from another moment. The rule of ADR 0192 stays for the points alone.
   The number reads no sample after the end that the first query of the moment
   set.
6. The input unit of a target (ADR 0098) multiplies the number too. It never
   multiplies a count.
7. The store reduces the points in one pass over its blocks. It copies no sample,
   and it calculates a step of time one time for each step. The points are the same
   as before, bit for bit.

## Consequences

- The number of the three panels over sysinfo does not change with the width of
  the panel or with the key `m`.
- The colour of a threshold follows the correct number.
- The number and the small chart of a stat panel can differ. The newest bar shows
  the peak of its step of time, and the step `last` shows the newest sample.
- A data source that ignores the field `reduce` stays correct. The data sources
  prometheus and testdata ignore it, so their numbers still follow the point
  limit. The reference states this.
- A query of one of the three panels reads the samples of the window two times:
  one time for the points, and one time for the number.
- `QueryRequest` and `Field` each have one more public field. A program that
  builds one of them with each field must add it.
- The value part of a grid panel and the legend of a chart still show the newest
  point of the answer. That point is the largest sample of the newest step of time.

## Measurements

A test filled a store with one hour of the series `cpu`, one sample each second.
Each minute holds one sample of 1 and one peak of 90, and each other sample lies
between 10 and 16. The table gives the number of each step before this change, at two
point limits, and the correct number. The number is now the correct number at each
point limit.

| step | before, 40 points | before, 80 points | correct |
|---|---|---|---|
| `last` | 16 | 16 | 12 |
| `first` | 90 | 16 | 10 |
| `min` | 16 | 16 | 1 |
| `max` | 90 | 90 | 90 |
| `mean` | 88.2 | 70.8 | 14.1 |
| `sum` | 3,616 | 5,736 | 50,702 |
| `count` | 41 | 81 | 3,601 |

A second test measured the queries of a store of 45 series, with one sample each
second for 24 hours. Seven of the series are in a stack group. Each time is the
median of 21 rounds of all 45 series with 200 points, in a release build on macOS
arm64. A second run of each version gave the same times within 2 percent.

| window | before | after |
|---|---|---|
| 24 hours | 78.7 ms | 19.0 ms |
| 2 minutes | 0.032 ms | 0.039 ms |

The number of a panel for 24 hours costs 20.0 ms more for all 45 series, which is
0.44 ms for one series. The count of the samples of a range makes the short window
a little slower, by less than 0.0002 ms for each series.

## Designs that the project rejected

- **A panel of one number asks for no point limit.** The change is one line. The
  answer for one series and 24 hours then holds 86,400 points, and the panel
  copies and reads each one. Prometheus would get the largest query that its server
  accepts for each stat panel. The limit of a data source belongs to the data
  source, and a rule for one of them would change each of them.
- **The answer holds one point, which is the number.** A stat panel draws a small
  chart of the window beside its number (ADR 0155), so it needs the points too. The
  step `count` of one point is 1.
- **The store keeps the smallest, the largest, the sum, and the count of each step
  of time.** The points of the answer would hold four numbers in place of one, and
  each panel would need a rule for each step.
- **The reference states the fault and the code stays.** A smallest value that is
  not the smallest value stays wrong after a person reads the reference.
- **The number goes into `FieldConfig`.** That type holds the hints of the
  presentation. The number is data, and it belongs beside the values.
