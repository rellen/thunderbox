# ADR 0125: A grid panel can draw lines between its cells, a frame, and a box round each cell

| field | value |
|---|---|
| Status | Accepted. [ADR 0131](0131-a-line-between-two-columns-of-a-grid-stops-after-the-last-row-of-cells.md) replaces the rule for the rows of a line between two columns. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `GridBorder` and the field `Panel::border` in `crates/thunderbox-core/src/dashboard.rs`, `Request::row_gap` in `crates/thunderbox-widgets/src/cells.rs`, `GridPanel::border`, `Geometry`, `geometry`, `effective`, `column_lines`, `row_lines`, `draw_lines`, `draw_joins`, `draw_frame`, and `put_tee` in `crates/thunderbox-widgets/src/grid.rs`, `crates/thunderbox-dashboard/src/view.rs`, `crates/thunderbox/src/default.toml`, `scripts/record-demo.py`, `CLAUDE.md` |
| Tests | `a_grid_border_reads_each_key_and_writes_it_back`, `a_key_of_a_border_that_is_false_does_not_appear_in_the_output`, `the_reader_rejects_a_key_of_a_border_that_no_rule_knows`, `validate_returns_an_error_for_a_join_that_states_no_line`, `validate_returns_an_error_for_a_box_round_each_cell_and_a_line`, `validate_returns_an_error_for_a_join_and_a_frame`, `the_sketch_a_draws_a_line_between_the_columns`, `the_sketch_b_joins_the_lines_between_the_columns_to_the_border`, `the_sketch_c_draws_a_line_between_the_rows`, `the_sketch_d_draws_a_line_between_the_columns_and_between_the_rows`, `the_sketch_e_draws_a_frame_round_the_grid`, `the_sketch_f_draws_a_box_round_each_cell`, `the_sketch_g_draws_the_lines_and_a_frame_with_a_space_inside_the_frame`, `a_border_with_every_key_false_draws_the_panel_of_today`, `a_tee_does_not_replace_a_cell_of_the_title_or_of_its_padding`, `the_frame_keeps_its_line_where_the_row_of_the_note_stands`, `an_area_that_is_too_small_for_the_frame_and_one_cell_draws_the_note_alone`, `a_box_wins_over_a_line_that_a_dashboard_file_would_reject`, `each_form_draws_a_panel_in_every_size_inside_its_own_area`, `each_form_with_a_frame_or_boxes_draws_a_panel_in_every_size_inside_its_own_area`, `a_row_gap_stands_between_two_rows_of_cells`, `the_rows_that_fit_count_the_row_gap`, `the_field_border_draws_a_line_between_the_columns_of_the_cells`, `only_the_grid_of_the_core_charts_draws_a_line_between_its_columns`, `the_grid_of_the_core_charts_draws_a_line_between_two_columns_of_cells`, `the_load_chart_takes_three_quarters_of_the_charts_and_the_temperature_chart_leaves_first` |
| Related | [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0118](0118-a-part-of-a-grid-can-state-its-smallest-width.md), [ADR 0121](0121-a-part-of-a-grid-can-draw-a-bar-and-the-built-in-panel-cores-is-a-grid.md) |

## Context

The user wrote these words: `can we add optional borders on grids and grid
cells - off by default for all - set to true for the between column character
on the "core charts" grid`. The user then saw seven sketches, named A to G, and
answered `I want A to G all as options - names suit me`.

ADR 0106 and ADR 0121 gave the grid panel two empty cells between two cells of
one row, and no row between two rows of cells. A reader of the panel `core
charts` could not see where the cells of one core ended. The border of the
panel is the only line that the panel drew.

## Decision

The field `border` of a grid panel is a table of five keys. Each key is false
when the file does not state it. A panel that states no `border`, and a panel
that states every key as false, draw the panel of ADR 0106 cell for cell.

| key | what the panel draws |
|---|---|
| `columns` | A line between two columns of cells. |
| `rows` | A line between two rows of cells. |
| `join` | A tee where a line reaches the border of the panel. |
| `outer` | A frame round the grid, inside the border of the panel. |
| `cells` | A box round each cell. |

The seven sketches of the user are these sets of true keys:

| sketch | the keys that are true |
|---|---|
| A | `columns` |
| B | `columns`, `join` |
| C | `rows` |
| D | `columns`, `rows` |
| E | `outer` |
| F | `cells` |
| G | `columns`, `rows`, `outer` |

`thunderbox-core` holds the type `GridBorder`, and `Panel` holds the field
`border`. `Dashboard::validate` returns an error in each of these cases:

1. A panel that is not a grid states `border`.
2. `cells` is true, and `columns` or `rows` is true. A box round each cell
   already separates the cells.
3. `join` is true, and `columns` and `rows` are both false. The key has no line
   to join.
4. `join` is true, and `outer` is true. The lines join the frame, and they do not
   reach the border of the panel.

The panel follows these rules:

1. With `columns`, the gap between two cells of one row is 3 cells: one space,
   the character `│`, and one space. The line stands in each row of the grid, also
   in a row that holds no cell. The row of the note holds no line. No line stands
   after the last column that holds a cell.
2. With `rows`, one row stands between two rows of cells. It holds `─` in each
   cell of the width of the grid, and `┼` where it meets a line between two
   columns. No line stands after the last row of cells, and none stands before
   the row of the note. The planner counts that row, through the field
   `Request::row_gap`. The stat panel passes 0.
3. With `join`, a line that reaches the border of the panel gives that cell of
   the border a tee: `┬`, `┴`, `├`, or `┤`. A tee replaces only a cell that holds
   the plain line character, so the title and its padding stay. A line that the
   note stops gets no tee at the bottom border. A tee keeps the style of the
   cell that it replaces.
4. With `outer`, a frame with round corners stands in the outermost cells of the
   area inside the border. With `columns` also, one space stands inside the left
   line of the frame, and one space stands inside the right line. Each cell then
   has the same room on both sides. A line joins the frame with a tee. With `columns` and `outer`,
   a line between two rows crosses that space, so that it reaches the frame and
   joins it. The frame keeps its line where the row of the note stands. When the
   area inside the frame holds no cell, the panel draws no frame, and the note
   stands alone.
5. With `cells`, a box with round corners stands round each cell. A box is 3 rows
   high, and it is 2 cells wider than its cell. One empty cell stands between two
   boxes of one row, and no row stands between two rows of boxes. A place that
   holds no cell draws no box. With `outer`, the frame stands round the boxes,
   and nothing joins it. A panel that gets `cells` and a line key draws the boxes
   only.
6. Each character of a line, of a frame, and of a box takes the style of the
   border of the panel: `Theme::border_focused` for a selected panel, and
   `Theme::border` for another panel.
7. The rules of ADR 0106 stay. They are the fewest columns, the limits `columns`
   and `rows`, the order, the drop of the charts, and the note. The planner
   measures each rule with the new gaps.

The function `geometry` in `grid.rs` is the one place that chooses the gaps and
the grid area from the border. The planner and the code that draws the lines read
its answer.

The built-in dashboard states `border = { columns = true }` for the panel
`core charts`. The panel `cores` states no `border`.

## Consequences

- A line between two columns takes 1 more cell for each gap. A line between two
  rows takes 1 more row for each gap. A box takes 3 rows for each cell.
- The panel takes the fewest columns that show every cell with the new gaps. A
  panel with a `border` can therefore show fewer cells than before, and its note
  then counts the cells that do not fit.
- The panel `core charts` of the built-in dashboard loses 1 cell of chart for each
  gap. On a terminal 110 cells wide, the load chart of a cell was 29 cells wide,
  and it is now 28 cells wide.
- Each key of the field is a rule that a later change must keep. A change to the
  function `geometry` must change the planner request and the code that draws the
  lines together.
- The scene `app` draws the line between the columns of `core charts`, and its
  picture then passed the limit of 200 kilobytes. Three pauses of the scene are
  therefore 1.0 seconds long, and no longer 1.5 seconds. The scene shows the
  same keys in the same order.

## Measurements

- The first part of the change held 26 mutations of the rules for `columns`,
  `rows`, and `join`. The tests failed for each of them. One mutation first passed, because the test
  checked two of the three keys. The test now checks each key.
- The second part held 22 mutations of the rules for `outer` and `cells` and of
  the two validation errors. The tests failed for each of them. One first
  mutation of the frame changed no behaviour. The project replaced it with a
  mutation that places the frame in the branch of the note.
- The command `cargo test --no-fail-fast` ran 2233 tests with no failure, on the
  newest release and on release 1.88. The count of the doctests stays at 52.
- The new picture `docs/media/grid_borders.gif` holds 20,187 bytes.
- Five pictures of the scene `app` with the pauses of before held 204,706,
  201,977, 204,685, 202,826, and 204,673 bytes. The limit is 200,000 bytes.
- Three pictures of the scene with the shorter pauses held 194,651, 197,499, and
  194,745 bytes. `docs/media/demo.gif` is the first of them.

## Designs that the project rejected

- One name in place of the table, as in `border = "columns"`. A person cannot put
  two lines together with one name, and the user asked for all seven sketches.
- A part `label` that holds the text `│`. The part draws the text after the last
  column too, it cannot join the border, and it gives no line between two rows.
- A line that always joins the border of the panel. The user wanted the form that
  stays inside the panel too, so the key `join` states the choice.
