# ADR 0227: A hole that leaves no column empty draws no gap

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-29 |
| Source | A report of the owner of the project, on 2026-12-29. |
| Code | `join_runs`, `on_columns`, and `TimeSeriesPanel::with_no_grid` of `crates/thunderbox-widgets/src/timeseries.rs`; `SmallChart::draw_filled` of `crates/thunderbox-widgets/src/smallchart.rs` |
| Tests | The tests of `crates/thunderbox-widgets/src/timeseries_runs_tests.rs`. The tests `a_hole_that_leaves_no_column_empty_draws_no_gap` and `a_hole_of_one_column_of_dots_stays_empty` of `smallchart.rs`. The file `docs/contributor/mutants/0227-close-runs.toml` takes each rule out of the code. `scripts/mutate.py` caught each of its 10 mutants. |
| Related | [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md) |

This record replaces one rule of ADR 0069: the line no longer stops at a hole
that leaves no column of dots empty. Each other rule of that record holds.

## Context

A chart cuts each series into runs at its holes, and it gives ratatui one
`Dataset` for each run (ADR 0069). ratatui draws each `Dataset` as a layer. A
later layer replaces each whole cell that it paints.

A cell of the markers braille and octant holds two columns of dots. When a run
ended in the left column of a cell, the next run could start in the right column
of the same cell. The second layer then deleted the dots of the first run. The
chart showed an empty column, although a sample stood there.

The window moves by a count of columns that is often odd. The two columns
therefore shared a cell in some frames alone, and the gap appeared and
disappeared. The data source sysinfo adds a hole at each read of its store file
(ADR 0185), so a person often sees such a hole.

The first test of this change compared charts with a hole against the same
charts with no hole. These charts lost dots:

- the time series panel with the markers braille, octant, and half block, in each
  form: filled, lines, a gradient, two series, a stack, and a diverging chart;
- the small chart of a grid part, with the same three markers.

The marker half block holds one column of dots in a cell. Two runs that shared
that column lost dots there. The marker block lost nothing, because each layer
fills the whole cell. The line markers lost nothing, because their own code
reads every run of a series before it draws (ADR 0123). The bars of the stat
panel draw through no layer, so they lost nothing either.

## Decision

A chart joins two runs of one series when no column of dots between them is
empty. The two points beside the hole then stand in one column of dots, or in two
neighbour columns. The joined run is one
`Dataset`, so it is one layer.

The rule has these parts:

1. **The rule reads columns of dots, and not cells.** Two runs in neighbour
   columns join also when the border of a cell lies between them. The chart then
   keeps its shape while the window moves (ADR 0113).
2. **The line continues across the joined hole.** The two points stand in
   neighbour columns, and the line between them crosses no other column. The
   chart draws the same cells as a chart of the same samples with no hole.
3. **A hole that leaves one column or more with no sample keeps its gap.** Each
   such column stays empty, and no line and no fill crosses it.
4. **The rule applies to one series.** A cell where two series meet keeps the
   rule of ADR 0096.
5. **A line marker needs no change.** Its cell holds one column, and one
   character. Two runs in one cell draw the largest value of that cell. Two runs
   in neighbour cells draw one line.

Two runs share a cell only when they obey this rule, because a cell holds two
columns of dots at most.

`on_columns` joins the runs of a chart on the grid of time. A chart with no such
grid joins them in `TimeSeriesPanel::with_no_grid`. The small chart joins them
while it builds its runs.

## Consequences

A line chart can now draw a line between two values that a short hole
separates. Before this record, it drew the two points and no line between them.

A short stop of a program can leave no gap in a chart. A wide window has wide
columns, so it hides longer holes than a narrow window does. The samples of the
data source still hold the hole.

A chart with no hole draws the same cells as before. A chart that has a hole
and no window draws one probe more, because it needs the count of its columns.

A marker with more than two columns of dots in a cell would break the statement
that two runs of one cell always join. A later change that adds such a marker
must read this record again.

## Designs that the project rejected

- **One `Dataset` for all runs of a series.** ratatui joins each point to the next
  point of a `Dataset`, and it has no mark for a hole. The line and the fill
  would then cross every hole, which is the fault that ADR 0069 removed.
- **A join only where two runs share a cell.** The join would come and go while
  the window moves, because the place of a cell border moves over the samples. A
  line chart would then change its shape, against ADR 0113.
- **A scratch buffer for each run, and the union of the dots.** The panel would
  draw one more chart for each run, and it would then write each cell itself. The
  chosen design draws no chart more on the grid of time.
