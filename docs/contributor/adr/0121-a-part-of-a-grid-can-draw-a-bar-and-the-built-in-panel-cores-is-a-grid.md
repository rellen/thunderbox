# ADR 0121: A part of a grid can draw a bar, and the built-in panel cores is a grid

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md) and [ADR 0115](0115-a-bar-gauge-can-draw-thin-bars-in-the-middle-of-its-row.md) |
| Code | the variant `GridPart::Bar`, `GridPanel::draw_bar`, and the field `Texts::ranges` in `crates/thunderbox-widgets/src/grid.rs`, the functions `bar_and_track`, `bar_text`, `thin_bar_text`, `thin_of`, and `ratio_of` in `crates/thunderbox-widgets/src/bar.rs`, the variant `PartKind::Bar`, the field `Part::bar`, and the method `validate_parts` in `crates/thunderbox-core/src/dashboard.rs`, the panel `cores` in `crates/thunderbox/src/default.toml` |
| Tests | the tests `a_bar_part_*` and `from_part_reads_each_field_of_a_bar_part` in `grid.rs`, the tests `a_bar_part_*` and `validate_returns_an_error_for_*bar*` in `dashboard.rs`, the tests `ten_cores_in_a_grid_of_5_rows_*`, `sixteen_cores_in_a_grid_of_5_rows_*`, `four_cores_in_a_grid_of_5_rows_*`, `a_cell_of_the_grid_cores_*`, and `the_grid_of_the_cores_holds_a_label_a_bar_and_a_number_*` in `crates/thunderbox/tests/default_dashboard.rs` |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0117](0117-a-chart-of-one-row-colours-each-character-by-its-own-value.md), [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md) |

## Context

The user wrote these words: `the "cores" panel, like the "core charts" panel,
should be a grid, so that cores c5-c9 are in a second column (the panel can
have up to three columns if need be)`.

The panel `cores` of the built-in dashboard is a bar gauge panel. It draws one
column of rows, one row for each core. A machine with more cores than the panel
has rows shows a note for the cores that do not fit. The grid panel of ADR 0106
already places cells in the columns that the width allows, and it fills them in
the order of columns. The grid panel has no part that draws a bar, so it cannot
draw the bars of the panel `cores`.

## Decision

1. A grid part can have the kind `bar`. A bar part draws one bar for the last
   number of its target that is not a hole. The bar stands in one row of cells,
   and it starts at the left of the part. The track fills the rest of the part.
2. A bar part reads these fields: `target` (necessary), `min`, `max`, `bar`,
   `threshold`, `gradient`, `width`, `flex`, and `min_width`. Each other field
   of a part is an error at load time, as it is for the other kinds.
   - The field `bar` holds one of the four forms of ADR 0115: `full`, `half`,
     `third`, or `line`. The default is `full`. A value that is not one of the
     four is an error at load time.
   - A bar that states neither `width` nor `flex` takes `flex = 1`. A bar that
     states no `min_width` takes the smallest width of a chart, which is 4
     cells. A bar can state `min_width` with no `flex`, as a chart can.
   - A narrow cell drops its bars with its charts, as ADR 0106 states.
3. The ends of the bar are `min` and `max`. A bar that states none reads the
   range of the last numbers of its target in all the cells. A value part with a
   gradient does the same. The range includes 0, as it does for the bar gauge
   panel, because `PanelOptions::bounds_for` states that rule.
4. The bar and its track come from functions that both the bar gauge panel and
   the grid panel call. These items moved from `bargauge.rs` to the new file
   `bar.rs`:
   - the text of a full bar and the text of a thin bar;
   - the table of the thin forms;
   - the place of a number in a range.

   The function `bar_and_track` returns the filled part and the track as two
   texts. The two panels therefore draw the same cells for the same number and
   the same width, and no test of the bar gauge panel changes.
5. The bar takes the colour that `PanelOptions::color_for` gives for the last
   number: the colour of the gradient, or the colour of the threshold that the
   number reaches. A bar that reaches neither takes series colour `k` of the
   theme. The number `k` is the place of the bar among the bar parts of the
   cell. The
   track takes the muted style. A series that holds no number, and a cell that
   has no series for the target, draw the track alone.
6. The built-in panel `cores` is a grid panel. It states `by = "core"`,
   `order = "columns"`, and `columns = { max = 3 }`. It holds one target with
   the name `load`, and three parts:
   - the label `C{{core}}`;
   - a bar with the range 0 to 100 and a gradient;
   - a value in percent with no decimal place, the range 0 to 100, and a
     gradient. It keeps its title, its place, and its size.
   On a machine of 4 cores it shows the name, the bar, and the number of each
   core, as the bar gauge panel did.
7. The embed API of `GridPanel` gains the variant `GridPart::Bar`, and the
   doctest of `GridPanel` draws one bar part.
8. The bar gauge panel kind stays, and its screen does not change.

## Consequences

- A program that matches on `GridPart` needs an arm for the variant `Bar`. A
  program that matches on `PartKind` needs an arm for the variant `Bar`.
- The names of the series that the panel `cores` reads are the short names `0`,
  `1`, and so on. The label part builds the text `C0`, `C1`, and so on, so the
  target states no `legend`. The test
  `the_default_dashboard_names_each_core_by_its_position` reads the short names
  for this panel.
- With the order of columns, a machine of 10 cores in a panel of 5 rows shows
  two columns. `C0` to `C4` stand in the first column, and `C5` to `C9` stand in
  the second column. The panel takes a third column only when the width allows it. A cell needs 13
  cells at the least: a label of 3, a bar of 4, a value of 4, and two gaps. The
  panel `cores` at 110 cells wide has an inner width of 33 cells, so it takes two
  columns at the most. A wider panel takes the third column.
- When the cells do not fit, the last row holds the note, as ADR 0106 states.
  A machine of 16 cores in a grid of 5 rows and three columns shows 12 cells and
  the note for 4 cells.
- A value part for the unit `percent` takes a fixed width of 4 cells. A number
  of two digits and the sign `%` takes 3 cells, so one empty cell stands before
  it. The bar is therefore one cell shorter than the bar of the bar gauge
  panel.
- The `app` scene of `scripts/record-demo.py` draws the panel `cores`, so the
  picture `docs/media/demo.gif` changes. The scene reads the data source `grid`
  with 8 series for this panel, so the picture shows two columns.

## Designs that the project rejected

- **Columns inside the bar gauge panel.** This design adds a second planner of
  cells to a second panel. The grid panel already holds that rule, with the
  limits of the columns and of the rows, the order, and the note. Two planners
  would drift apart.
- **A new panel kind for a grid of bars.** The grid panel with one more kind of
  part gives the same screen. A new panel kind would repeat the join of the
  series by a label, the widths of the parts, and the dashboard fields.
- **The order of rows for the panel `cores`.** The order of rows puts `C0` and
  `C1` in the first row. The user asked for `C5` to `C9` in a second column, and
  only the order of columns gives that.
