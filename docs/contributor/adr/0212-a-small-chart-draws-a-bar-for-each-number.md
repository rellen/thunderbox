# ADR 0212: A small chart draws a bar for each number

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-22 |
| Source | A decision of the owner of the project, on 2026-12-22. |
| Code | `smallest_height`, `bar_set`, `draw_bars`, and the method `render` of `SmallChart` in `crates/thunderbox-widgets/src/smallchart.rs`. `StatPanel::draw_chart` in `crates/thunderbox-widgets/src/stat.rs` and `GridPanel::draw_chart` in `crates/thunderbox-widgets/src/grid.rs` call that code. The scene `small_bars` in `scripts/record-demo.py`. |
| Tests | `a_chart_of_one_row_draws_each_number_with_each_marker`, `the_bars_of_a_stat_tile_of_one_row_draw_each_number_with_each_marker`, `the_smallest_bar_of_several_rows_draws_in_the_lowest_row_alone`, `a_bar_of_a_range_of_no_width_draws_the_smallest_bar`, `a_cell_with_no_number_stays_blank_and_a_hole_keeps_the_light_shade`, `a_chart_of_any_height_draws_the_lowest_row_of_each_cell_with_a_small_number`, `a_chart_with_a_window_draws_a_cell_for_each_cell_that_shows_a_number`, and `bar_set_reads_the_marker` in `smallchart.rs`. `a_line_marker_draws_the_small_chart_with_the_bars_of_braille` and `the_small_chart_draws_a_bar_for_the_smallest_value` in `stat.rs`. `a_chart_part_draws_a_bar_for_each_number` in `grid.rs`. `docs/contributor/mutants/0212-small-bars.toml` holds one mutant for each rule. |
| Related | [ADR 0008](0008-draw-each-chart-through-a-wrapper-of-the-project.md), [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0123](0123-a-chart-can-draw-its-line-with-box-drawing-characters.md), [ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md), [ADR 0155](0155-a-small-chart-draws-the-whole-window-across-its-width.md) |

## Context

A small chart is the chart of a part of a grid panel, or the chart under the
number of a stat tile. The owner of the project looked at the small charts of the
cores with a marker that draws bars. The charts held blank cells between the bars,
and the owner asked why.

The blank cells held numbers. A chart of one row with the marker `Block` draws with
the set `THREE_LEVELS` of ratatui. That set draws a blank for a height below 2
eighths of a row, which is 25 percent of the range. ADR 0123 gave the two line
markers the same bars. A stat tile draws with the set `NINE_LEVELS` for the marker
braille, and that set draws a blank for a height below 1 eighth.

A blank cell also means that the window holds no data there (ADR 0155). A reader
therefore could not tell a low number from a moment with no number.

## Decision

The project draws a bar for each number of a small chart. The decision holds these
rules.

1. A cell that shows a number is never blank, with each marker. The smallest
   number of the range draws the smallest bar of the marker. So does a number
   below the range, and so does each number of a range that has no width.
2. A cell that shows no number stays blank, and a hole keeps its light shade.
3. The markers `Line` and `HeavyLine` draw a small chart with the eight bars
   `▁▂▃▄▅▆▇█`. The smallest bar is `▁`.
4. The marker `Block` draws with `▄` and `█` alone, because a plain terminal can
   show them. The smallest bar is `▄`.
5. The rules hold for a chart of several rows. The smallest bar stands in the
   lowest row, and the rows above it stay blank.

`draw_bars` holds rules 1, 2, and 5 for the two panels, and `smallest_height` gives
the height of the smallest bar. A chart of several rows of the type `SmallChart`
draws a line marker as the marker `Block`, as before. No panel draws such a chart
today.

This decision replaces rule 10 of ADR 0123, which gave a line marker the bars of
the marker `Block`. Each other rule of ADR 0123 holds. The colours, the gradient,
the place of each moment, and the count of the points do not change.

## Consequences

- A blank cell of a small chart holds no data. A reader needs no second fact to
  read it.
- A chart cannot show the difference between 0 and a number just above 0. With the
  marker `Block`, each number below 87.5 percent of the range draws `▄` in a chart
  of one row. The colour of the cell and the number beside the chart hold the
  rest.
- A font that holds no eighth of a block draws a box for a line marker in a small
  chart. The marker `Block` is the marker for such a font.
- The tests `a_line_marker_draws_the_small_chart_as_the_block_marker_does` and
  `a_line_marker_draws_the_parts_of_a_grid_as_the_block_marker_does` of ADR 0123
  held the rule that this record replaces. The tests of this record stand in
  their place.
- A later change that draws a bar for a number must keep the smallest height of
  `smallest_height`.

## Measurements

A test drew one cell for each of eight numbers, on a range from 0 to 100, before
and after the change. A dot in the table stands for a blank cell. The eight numbers
are 0, 10, 24, 25, 50, 87, 88, and 100, from the left.

| chart of one row | marker | before | after |
|---|---|---|---|
| a part of a grid | braille | `⣀⣀⣤⣤⣤⣿⣿⣿` | the same |
| a part of a grid | octant | `▂▂▄▄▄███` | the same |
| a part of a grid | half block | `▄▄▄▄▄███` | the same |
| a part of a grid | block | `...▄▄▄██` | `▄▄▄▄▄▄██` |
| a part of a grid | line and heavy line | `...▄▄▄██` | `▁▁▁▂▄▆▇█` |
| the bars of a stat tile | braille, octant, and half block | `..▁▂▄▆▇█` | `▁▁▁▂▄▆▇█` |
| the bars of a stat tile | block | `...▄▄▄██` | `▄▄▄▄▄▄██` |
| the bars of a stat tile | line and heavy line | `...▄▄▄██` | `▁▁▁▂▄▆▇█` |

A stat tile draws its chart in 3 or 4 rows. The smallest number left the lowest row
blank there with each marker, and it now draws the smallest bar.

Braille, octant, and half block needed no change in a grid panel. ratatui draws the
lowest dots of a cell for the smallest number. The test
`a_chart_of_any_height_draws_the_lowest_row_of_each_cell_with_a_small_number` draws
each marker in 1 to 5 rows, and it holds that fact.

## Designs that the project rejected

- **The marker `Block` with the eight bars.** The chart would then show the height
  of each number. The marker is for a plain terminal, and such a terminal can lack
  the characters of the other heights.
- **A set of bars whose empty character is the smallest bar.** `Sparkline` writes the
  empty character into each row above a bar. A chart of several rows would then draw
  the smallest bar in each of those rows.
