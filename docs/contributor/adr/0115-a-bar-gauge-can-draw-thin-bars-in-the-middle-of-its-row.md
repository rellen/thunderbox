# ADR 0115: A bar gauge can draw thin bars in the middle of its row

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `BarHeight` and `Panel::bar` in `crates/thunderbox-core/src/dashboard.rs`, the table of `Thin` forms, `thin_of`, `thin_bar_text`, and `BarGaugePanel::bar` in `crates/thunderbox-widgets/src/bargauge.rs`, the bar gauge arm of `crates/thunderbox-dashboard/src/view.rs` |
| Tests | `the_form_half_sets_the_two_middle_rows_of_four_in_the_octant_table`, `the_form_third_sets_the_middle_row_of_three_in_the_sextant_table`, `the_form_line_is_the_heavy_line_and_its_left_half`, `thin_of_returns_no_characters_for_the_full_bar_and_a_table_row_for_each_other_form`, `thin_bar_text_ends_a_bar_on_one_half_of_a_cell`, `thin_bar_text_rounds_the_length_to_the_nearest_half_cell`, `thin_bar_text_never_draws_more_cells_than_the_width`, `a_thin_bar_draws_the_bar_in_its_colour_then_the_track_in_the_muted_style`, `a_thin_bar_that_ends_in_a_cell_draws_one_end_and_no_track_in_that_cell`, `a_thin_bar_draws_no_block_character_and_no_light_shade`, `the_default_height_draws_the_cells_of_the_full_bar`, `a_threshold_colours_a_thin_bar`, `a_gradient_colours_a_thin_bar_and_its_number`, `a_bar_gauge_panel_reads_the_field_bar`, `validate_returns_an_error_for_bar_on_a_panel_that_is_not_a_bar_gauge`, `the_reader_rejects_a_value_of_bar_that_is_not_full_half_third_or_line` in the library of each crate, and `a_bar_gauge_panel_that_states_a_thin_form_draws_its_character_and_no_block` in `crates/thunderbox-dashboard/tests/half_bars.rs` |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md) |

## Context

The user wrote these words: `there should be bar widgets that are half-height
(middle of the character height)`.

A bar of the bar gauge panel fills the whole height of its row. Two bars in two
rows therefore touch, and a reader cannot see where one bar ends and the next
bar starts.

The first design drew a heavy line, `━`, in the middle of the row. The user
then wrote these words: `The half-bar looks too narrow - is there something
between that and the full?` The heavy line is thinner than half of a cell, so
it did not meet the request. This record states the second design. The heavy
line stays as one of the four forms.

## Decision

1. A bar gauge panel can state the field `bar`. The field has four values:
   - `"full"` is the default value. It fills the whole height of the row, and
     it draws the screen of today;
   - `"half"` draws a bar of exactly half the height of a cell, in the middle;
   - `"third"` draws a bar of one third of the height of a cell, in the middle;
   - `"line"` draws the heavy line of the first design, in the middle.

   Another value is an error at load time. The field on a panel of another kind
   is also an error at load time. That error has the form of the errors for the
   fields `value_labels` and `widths`.
2. Each form except `"full"` stands in the middle of the height of its row,
   with empty space above it and below it. Each form ends a bar on one half of
   a cell. Each form holds two characters:

   | form | a whole cell | the left half of a cell |
   |---|---|---|
   | `"half"` | U+1CD33, BLOCK OCTANT-3456 | U+1FBE6, MIDDLE LEFT ONE QUARTER BLOCK |
   | `"third"` | U+1FB0B, BLOCK SEXTANT-34 | U+1FB03, BLOCK SEXTANT-3 |
   | `"line"` | U+2501, a heavy horizontal line | U+2578, the left half of that line |

   An octant divides a cell into 4 rows and 2 columns. The form `"half"` sets
   the two middle rows. A sextant divides a cell into 3 rows and 2 columns.
   The form `"third"` sets the middle row. The table `OCTANTS` and the table
   `SEXTANTS` of `ratatui-core` 0.1.2 hold the characters. The index of a
   character in a table is the bit pattern of the cells that it sets. The bit 0
   is the top left cell, and the bits follow the rows. The octants 60 and 20 give the
   two characters of `"half"`. The sextants 12 and 4 give the two characters of
   `"third"`. A test of each form states each code point and its pattern.
3. The track holds the whole character of the form in the muted style, from the
   end of the bar to the end of the row. The cell that holds the character of
   the left half holds no track. The value of a bar rounds to the nearest half
   cell. A value that rounds to no half cell draws no bar, as `bar_text` does.
4. A thin bar follows the rules of a full bar for everything else:
   - the width of the name and of the number;
   - the colour;
   - the limits `min` and `max`;
   - a value that is not finite;
   - a ratio outside 0 to 1;
   - the note for the series that do not fit;
   - the messages `loading…`, `no data`, and the text of an error.
5. `thunderbox-core` holds the enum `BarHeight` with the values `Full`, `Half`,
   `Third`, and `Line`. `BarGaugePanel` holds the method `bar`, which takes a
   `BarHeight`. One table holds the two characters of each thin form, and the
   function `thin_bar_text` serves all three forms. The rule therefore exists
   one time.
6. The other panels do not change. The gauge panel, the small chart of a stat
   panel, and each chart keep their forms. The key that chooses the marker does
   not change the form of a bar.
7. The built-in dashboard does not change. The default is `"full"`, so no
   screen of today changes.

## Consequences

- A thin bar ends on one half of a cell, and a full bar ends on one eighth of a
  cell. A thin bar is therefore less exact.
- A sextant needs a font or a terminal that knows Unicode 13. An octant needs
  Unicode 16. A terminal that does not know a character draws a box in place of
  it. A person can select `"third"` or `"line"` on such a terminal.
- The characters of `"line"` belong to the Unicode block U+2500 to U+257F. Every
  font that holds that block draws them. A font that does not hold the block
  draws a box, as it does for each braille point of a chart.
- A change to the default value changes each picture of a bar gauge. The tests
  `the_default_height_draws_the_cells_of_the_full_bar` and
  `a_bar_gauge_panel_that_states_no_bar_and_one_that_states_full_draw_the_same_screen`
  hold the default.
- The picture of the scene `half_bars` shows the four forms. Unifont, the font
  of the recorder, draws the octant and the sextant characters.

## Designs that the project rejected

- **The heavy line alone.** This was the first design. The user found it too
  narrow, because the line is thinner than half of a cell. It stays as the
  value `"line"`.
- **The half blocks `▄` and `▀`.** These characters stand at the bottom or at
  the top of a cell, and not in the middle.
- **The character `▬`.** No character draws a half of it, so a bar would end on
  whole cells only. The size of `▬` also differs between fonts.
- **A thin bar as the default.** Each picture of a bar gauge would change, and
  the user asked for an option.
- **The same forms for the gauge panel.** A gauge is one large meter. A thin
  line in a tall area reads as a rule, and not as a meter.
