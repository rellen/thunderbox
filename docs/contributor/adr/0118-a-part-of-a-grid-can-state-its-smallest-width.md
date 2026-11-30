# ADR 0118: A part of a grid can state its smallest width

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) |
| Code | `share_with_minimums` and `room_needed_with` in `crates/thunderbox-widgets/src/table.rs`, the field `min_width` of `GridPart`, the type `Slot`, `needed_width`, and `spread_widths` in `crates/thunderbox-widgets/src/grid.rs`, the field `Part::min_width` and the method `validate_parts` in `crates/thunderbox-core/src/dashboard.rs`, and the panel `core charts` in `crates/thunderbox/src/default.toml` and `dashboards/grid.toml` |
| Tests | the tests `share_with_minimums_*` and `room_needed_with_*` in `table.rs`, the tests of the module `grid` in `grid.rs` that name a smallest width, the tests `a_part_reads_a_min_width_and_writes_it_back` and `validate_returns_an_error_for_*min_width*` in `dashboard.rs`, the tests `the_grid_of_the_cores_lets_the_temperature_chart_shrink_for_the_load_chart` and `the_load_chart_takes_three_quarters_of_the_charts_and_the_temperature_chart_leaves_first` in `crates/thunderbox/tests/default_dashboard.rs`, and `a_chart_with_the_smallest_width_0_lets_the_other_chart_stay_in_a_narrow_cell` in `crates/thunderbox-dashboard/tests/grid.rs` |
| Related | [ADR 0087](0087-a-column-can-take-a-fixed-width-and-the-other-columns-share-the-rest.md) |

## Context

A person said: "on the core charts panel, the temperature chart can have a
minimum width of 0 so that the cpu chart gets more of the flex".

ADR 0106 gives each flex part of a cell the smallest width 4. A chart takes
`flex = 1` by default. The panel `core charts` of the built-in dashboard holds a
chart of the load and a chart of the temperature, and both take `flex = 1`. They
therefore share the room in equal parts. On a Mac, every core reports the same
temperature. The chart of the temperature is then a flat line, and it takes half
of the room of the charts.

ADR 0106 has no way to make one chart smaller than 4 cells. The flex alone cannot
do it, because the floor of 4 cells stays whatever the flex is.

## Decision

The project adds the field `min_width` to a part of a grid. It is the smallest
number of cells that a flex part takes.

- The field holds a whole number of 0 or more. A part that states no
  `min_width` takes 4. That is the floor of ADR 0106, so no screen changes.
- A part that states `width` and `min_width` is an error at load time. A fixed
  part does not shrink.
- A chart can state `min_width` with no `flex`, because a chart takes
  `flex = 1`. A label and a value take a fixed width when they state no `flex`.
  A label or a value that states `min_width` and no `flex` is therefore an
  error at load time. The default of the smallest width is 4 for all three
  kinds, as it is today.
- The flex parts share the free room in the ratio of their `flex`. A part whose
  share is under its `min_width` takes its `min_width`, and the other flex
  parts share the rest again. This is the rule of ADR 0106 with the floor of
  each part in place of one floor.
- A part with `min_width = 0` can take 0 cells. A part of the width 0 draws
  nothing, and it takes no gap. The gap is the one empty cell between two parts
  that draw. The function `share_with_minimums` removes such a part and shares
  the room again, so the gap of that part leaves with it.
- A cell narrower than the room that all parts need shrinks in this order:
  each part loses room down to its `min_width`, and a part with
  `min_width = 0` leaves the cell first. The part with the lowest flex leaves
  first, and of two parts with the same flex the part at the right leaves first.
  Each cell drops its charts only when the room is less than the smallest
  widths of the parts that cannot take 0 cells need.
- The smallest cell of the planner counts a part with `min_width = 0` as 0 cells
  with no gap. The rule "the fewest columns that show every cell" does not
  change. The grid can take more columns, and it can show every cell on a
  narrower panel, than before.
- The embed API of `GridPart` gains the field `min_width` on each variant. A
  fixed part ignores it.
- The function `share_weighted` of the table keeps its signature. It calls
  `share_with_minimums` with the smallest width 4 for each column, so no screen
  of a table or of a top panel changes.
- In the built-in dashboard, the chart of the load states `flex = 3`. The chart
  of the temperature states `flex = 1` and `min_width = 0`. The chart of the
  load takes three quarters of the room of the two charts. On a narrow panel
  the chart of the temperature leaves first.

## Consequences

- Each `GridPart` that a program builds by hand states the new field. A program
  that embeds the panel needs this one change when it moves to this release.
- Two charts at the same flex with `min_width = 0` leave in the order of their
  place, from the right. A person who wants the other order states a lower
  `flex` for the chart that must leave first.
- A chart of the width 1 can appear. It takes 2 cells with its gap. The rule
  gives it that room because a part with `min_width = 0` has no other floor.
  A person who wants a larger smallest chart states `min_width = 4`, which is the
  default.
- The scenes `grid` and `app` draw the panel `core charts`. Their pictures
  change. A later change records them after the merges.

## Designs that the project rejected

- A fixed small width for the chart of the temperature, for example
  `width = 6`. The chart does not grow on a wide panel, so the room goes to the
  empty space at the right of the cell.
- No chart of the temperature in the built-in dashboard. A machine that has a
  sensor for each core then shows less than it can.
- A largest width (`max_width`) in the same change. Nobody asked for it, and the
  smallest width alone gives the screen that the person asked for.
