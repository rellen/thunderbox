# ADR 0123: A chart can draw its line with box drawing characters

| field | value |
|---|---|
| Status | Accepted. [ADR 0138](0138-the-dashboard-file-can-state-the-marker-of-a-chart.md) replaces the rule for the selection of a marker. [ADR 0140](0140-a-chart-can-stack-its-series.md) replaces the rule for the order of the lines of a stacked chart. [ADR 0210](0210-a-stacked-chart-draws-with-braille-in-place-of-a-line-marker.md) replaces the rule for the marker of a stacked chart. [ADR 0212](0212-a-small-chart-draws-a-bar-for-each-number.md) replaces the rule for the bars of a small chart. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `Marker::Line`, `Marker::HeavyLine`, `Marker::is_line`, `Marker::next`, and `Marker::for_small_chart` in `crates/thunderbox-widgets/src/marker.rs`. `line_cell`, `levels`, `draw_line`, and the two sets of characters in `crates/thunderbox-widgets/src/linemarker.rs`. `TimeSeriesPanel::render_line` and `TimeSeriesPanel::legend_datasets` in `crates/thunderbox-widgets/src/timeseries.rs`. The cycle of the key `m` in `crates/thunderbox-dashboard/src/view.rs`. The scene `line_markers` in `scripts/record-demo.py` |
| Tests | `the_arc_line_draws_the_chart_that_a_person_wrote_by_hand`, `the_heavy_line_draws_the_chart_that_a_person_wrote_by_hand`, `a_rise_of_one_row_holds_the_two_corners`, `a_rise_of_several_rows_holds_the_vertical_character_between_the_corners`, `a_fall_holds_the_corner_that_leaves_the_old_row_and_the_corner_of_the_new_row`, `the_first_column_holds_the_horizontal_character_in_its_row`, `a_value_in_the_row_of_the_column_before_holds_the_horizontal_character`, `a_column_after_a_hole_starts_with_the_horizontal_character`, `a_step_with_no_sample_holds_the_row_of_the_sample_before_it`, `no_line_follows_the_newest_sample_of_a_series`, `a_column_that_holds_several_points_takes_the_largest_value`, `the_hold_before_the_plot_reaches_the_first_column`, `where_two_series_share_a_cell_the_later_series_wins_the_cell`, `a_line_marker_draws_no_fill`, `a_legend_keeps_its_text_over_a_line_marker`, `a_chart_of_one_series_colours_each_cell_of_a_line_by_the_height_of_its_row`, `a_chart_of_one_row_colours_each_cell_of_a_line_by_the_value_of_its_column`, `a_chart_of_two_series_takes_no_gradient`, `a_diverging_chart_draws_the_lower_side_as_the_mirror_of_the_upper_side`, `a_line_marker_changes_no_column_but_the_oldest_and_the_newest`, `the_marker_key_reaches_both_line_markers_and_then_returns_to_braille`, `a_line_marker_draws_the_small_chart_as_the_block_marker_does`, `a_line_marker_draws_the_parts_of_a_grid_as_the_block_marker_does` |
| Related | [ADR 0008](0008-draw-each-chart-through-a-wrapper-of-the-project.md), [ADR 0069](0069-a-chart-cuts-its-line-at-each-hole.md), [ADR 0096](0096-a-filled-chart-of-several-series-chooses-one-series-for-each-cell.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0109](0109-a-short-chart-with-a-gradient-keeps-the-hot-colours.md), [ADR 0111](0111-a-chart-can-draw-some-series-below-a-zero-line.md), [ADR 0113](0113-a-chart-puts-each-point-on-a-grid-of-time-that-does-not-move-with-the-window.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md) |

## Context

The user asked for a chart that draws its line with the arc characters. They
are box drawing characters. The user then wrote, on 2026-12-01: `add the line marker to the
queue with rule 1 - but can we also have heavy lines as an option instead of the
arc ones`. Rule 1 is the rule of ADR 0096 for two lines: where two series share
a cell, the later series wins the cell. The user also wrote: `these need to have
no jitter either`.

A box drawing character is a character that holds a part of a line. The marker
of a chart so far was a set of dots (braille, octant, half block) or a block.
ratatui draws such a marker through its canvas, and the canvas draws dots. The
canvas cannot draw a corner.

## Decision

The project has two new markers, and the key `m` visits them after the marker
`Block`.

1. **The two markers.** `Marker::Line` is the arc line, and its characters are
   `─` (U+2500), `│` (U+2502), `╭` (U+256D), `╮` (U+256E), `╯` (U+256F), and
   `╰` (U+2570). `Marker::HeavyLine` is the heavy line, and its characters are
   `━` (U+2501), `┃` (U+2503), `┏` (U+250F), `┓` (U+2513), `┛` (U+251B), and
   `┗` (U+2517). The names for a person are `line` and `heavy line`. The method
   `FromStr` reads `line`, `heavyline`, `heavy_line`, `heavy line`, and
   `heavy`. The dashboard file holds no field for a marker. A person selects the
   two markers with the key `m`. A program selects them with `with_marker` or
   `marker`. The cycle is braille, octant, half block, block,
   line, heavy line, and then braille. `Marker::next` holds that order, so
   `view.rs` and the example `panel_embed` share it.
2. **One value for each column and one level for each row.** Each marker
   holds 1 point across and 1 point down in each cell. The chart holds one
   column of the plot for each column of cells. With the grid of time of ADR
   0113, one step is one cell. `levels` rounds each value to a row of the plot.
   A value outside the axis takes the nearest row.
3. **The characters of a column.** `line_cell` chooses the character of one cell
   from the row of the column before, the row of this column, and the row of
   the cell. It draws nothing. A row counts from the bottom.
   - The value stays in the row of the column before, or no column lies on the
     left: the cell in that row holds the horizontal character.
   - The value rises. The row of the column before holds the corner that ends
     the old row (`╯` or `┛`). The new row holds the corner that starts it (`╭`
     or `┏`). Each row between them holds the vertical character.
   - The value falls. The old row holds `╮` or `┓`. The new row holds `╰` or
     `┗`. Each row between them holds the vertical character.
   - A hole ends the line (ADR 0069). The column of a hole stays empty, and the
     column after a hole starts with the horizontal character.
4. **The value of a column.** `levels` builds one level for each column of one
   series. A column that holds several samples takes the largest value, the
   rule of the data sources in ADR 0113. A column between two samples of one run
   holds the row of the earlier sample. The line joins the two samples (ADR
   0069), and the character of a column must depend on no later column. No
   column after the newest sample holds a level. The list holds one item more
   than the plot has columns. Item 0 is the column before the plot.
5. **Several series: rule 1.** `draw_line` writes the series in order, and each
   series writes its characters in its own colour. The later series therefore
   replaces each cell that an earlier series wrote. A reader loses the earlier
   series in the shared cells. The reference page says that these markers suit
   series that lie far from each other, because a row holds one level.
6. **No fill.** A chart with a line marker draws the line alone. The marker
   ignores the method `filled` of the panel, with one series and with several.
   The chart of several series draws no scratch buffer for each series, and it
   does not choose one series for each cell with `Drawn`.
7. **The legend and the frame.** `Chart` of ratatui draws the border, the
   axes, the labels, and the legend, as ADR 0008 asks. `render_line` draws that
   chart with datasets that hold a name and no point. It then writes the
   characters of the series into the cells of the plot. It skips each cell that
   differs between the chart with the legend and the chart with no legend.
8. **The gradient.** A chart of one series with a gradient colours each cell of
   the line by the height of its row (ADR 0102 and ADR 0109). A plot of one row
   colours each cell by the value of its column (ADR 0117). A chart of two
   series or more draws no gradient, as before.
9. **The diverging chart.** `render_diverging` mirrors the series below the zero
   line (ADR 0111) and passes the result to `render_line`. A row is one level,
   so the lower side uses the same rules. A larger value is a fall on the
   screen, and the corners face the other way. A diverging chart draws no
   gradient, as before.
10. **The small charts keep their forms.** The chart of a stat tile and the
    small chart of a grid part draw bars. `Marker::for_small_chart` returns the
    marker `Block` for a line marker, because a line marker holds one point in
    each cell, as `Block` does. The two charts therefore draw as they draw with
    the marker `Block`.
11. **No jitter.** Each column of cells is one step of the grid of time. The
    character of a column depends on the level of its own step. It also depends
    on the level of the step before it, and on nothing else. A column therefore keeps its
    character while the window moves, until it leaves the plot. Two columns
    can differ:
    - The newest column can change one time while its step fills.
    - The oldest column has no column before it in the plot. `levels` reads the
      point that lies before the plot, so the oldest column keeps its character
      when the data holds that point. It otherwise starts with the horizontal
      character, and it can change one time when the data source sends the
      point.
12. **The point limit.** A line marker has `horizontal_subcells` of 1, so a panel
    asks a data source for one point for each cell of its width.

## Consequences

- A chart with a line marker draws no chart for each series. It draws the frame
  chart and the probe of the cells of the plot. A chart that shows a legend
  also draws two scratch charts, which find the cells of the legend.
- A line marker shows a flat steady line where the data source holds fewer
  points than the chart holds columns. The line then has long horizontal runs
  and one corner for each sample.
- A line marker has one level for each row, so a plot of few rows shows a coarse
  line. A plot of one row shows a horizontal line, which the gradient colours by
  value.
- The key `m` has six steps. Four of the six steps ask each data source again
  for the same budget of points, as the open findings state for the old cycle.
  The guard of `set_panel_area` still holds.
- Only one scene presses the key `m`, and that scene is `line_markers`. It
  presses the key four times in one step, so the program never draws the octant
  marker, which few fonts hold. No other scene changed.
- Unifont holds the box drawing characters. A terminal font that lacks them draws
  a box, as the guide `change-the-glyph-of-a-chart.md` states for the other
  markers.
- A later change to the chart of several series must keep rule 1 for lines: the
  later series wins a shared cell.

## Measurements

**The share of the columns that change.** The probe of the chart shape work
builds a table of dots for each marker, so it cannot read a box drawing
character. The test
`a_line_marker_changes_no_column_but_the_oldest_and_the_newest` replaces it. It
draws 30 frames of fixed samples on a terminal of 60 by 14 cells. The window of
90 seconds moves by one sample for each frame. The test compares each column
of a frame with the column that holds the same step in the frame before, after
the best whole shift. It leaves out the oldest column of the later frame and
the newest column of the earlier frame. Each count is the count of the columns
that differ, out of the columns that the test compared:

| case | `line` | `heavy line` |
|---|---|---|
| one series | 0 of 1405 | 0 of 1405 |
| two series under rule 1 | 0 of 1405 | 0 of 1405 |
| a diverging chart, one series on each side | 0 of 1405 | 0 of 1405 |
| a diverging chart, two series on one side | 0 of 1405 | 0 of 1405 |
| samples 1,000 to 1,100 milliseconds apart | 0 of 1403 | 0 of 1403 |
| a series with holes | 0 of 1405 | 0 of 1405 |

The share is 0 percent outside the two edge columns. The older tests of
`timeseries_steady_tests.rs` also pass for both markers: the list `MARKERS` now
holds six markers, and the tests loop over it.

**The test check.** A reader removed each rule from the code in turn, as section
4.3 of `CLAUDE.md` states. Each run was `cargo test --no-fail-fast` for the
libraries of the crates `thunderbox-widgets` and `thunderbox-dashboard`, and for
the tests of `runtime.rs`. The table gives the count of the tests that failed.

| rule that the test check removed from the code | tests that failed |
|---|---|
| a rise holds the two corners the wrong way round | 7 |
| a fall holds a corner of a rise | 5 |
| a column after a hole joins the old level | 6 |
| a column takes the last value, and not the largest | 1 |
| no column between two samples holds the earlier level | 3 |
| the hold ends one column early | 3 |
| the hold runs to the right edge | 6 |
| the column before the plot is not read | 1 |
| the earlier series wins a shared cell | 1 |
| a chart with a line marker draws through the filled chart | 10 |
| the line replaces the cells of the legend | 1 |
| the gradient colours by value on every plot | 1 |
| the chart reads no gradient | 2 |
| a chart of two series takes the gradient | 2 |
| the diverging chart ignores the line marker | 1 |
| the key `m` skips the heavy line | 2 |
| a small chart keeps the line marker | 3 |
| a line marker holds two points in a cell | 5 |
| a value is not rounded to the nearest row | 1 |
| the column of a point shifts by one | 14 |
| the column of a point depends on the window | 10 |

## Designs that the project rejected

- **A cross in a shared cell.** A cell that two lines share would hold a
  character that joins four lines, such as `┼`. The cell holds one colour, so
  that character needs a neutral colour. Three lines in one cell then need a
  rule of their own. The character of a column would also depend on the series
  that the other columns hold. Rule 1, which the user named, needs no such rule.
- **The double line characters.** The characters `═ ║ ╔ ╗ ╝ ╚` hold no round
  corner, and the user asked for the heavy characters.
- **A chart that goes through the canvas of ratatui.** The canvas draws dots,
  and it has no corner. The project draws the characters itself and keeps
  `Chart` for the frame, as ADR 0008 asks.
- **A line that joins two samples with a slope.** A column between two samples
  would hold a value from both samples. That value depends on a later sample, so
  a column could change when the newest sample arrives. The project holds the
  earlier level instead.
