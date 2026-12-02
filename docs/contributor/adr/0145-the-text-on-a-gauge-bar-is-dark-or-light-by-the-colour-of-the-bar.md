# ADR 0145: The text on a gauge bar is dark or light by the colour of the bar

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `Theme::bar_text_for`, `takes_dark_text`, `relative_luminance`, and `indexed_rgb` in `crates/thunderbox-widgets/src/theme.rs`, `GaugePanel::restyle_label` in `crates/thunderbox-widgets/src/gauge.rs` |
| Tests | `a_light_named_colour_takes_dark_text`, `a_dark_named_colour_takes_light_text`, `a_colour_by_rgb_value_takes_dark_text_above_the_threshold_of_luminance`, `a_colour_by_rgb_value_takes_text_by_the_weight_of_each_channel`, `an_indexed_colour_takes_the_text_of_its_rgb_value`, `an_indexed_colour_below_16_takes_the_text_of_the_named_colour`, and `the_theme_decides_the_two_text_colours` in `crates/thunderbox-widgets/src/theme.rs`, and `the_gauge_of_a_gradient_draws_light_text_on_a_red_bar`, `the_gauge_of_a_gradient_draws_dark_text_on_a_green_bar`, `the_gauge_of_a_threshold_draws_light_text_on_the_critical_bar_and_dark_text_on_the_series_bar`, `the_gauge_of_a_series_takes_the_text_colour_of_the_colour_of_that_series`, `each_cell_of_the_number_on_the_filled_part_takes_the_text_colour_of_the_bar`, `the_default_theme_holds_a_dark_colour_and_a_light_colour_for_text_on_a_bar`, and `the_theme_decides_the_dark_colour_and_the_light_colour` in `crates/thunderbox-widgets/tests/gauge_text.rs`, and `a_gauge_over_its_filled_bar_draws_every_cell_of_the_label_in_the_text_colour_of_the_bar` in `crates/thunderbox-widgets/src/unit_color_tests.rs` |
| Related | [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md), [ADR 0134](0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md) |

## Context

[ADR 0134](0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md)
gave each cell of the number of a gauge on the filled part of the bar one dark
colour, black. Its table of contrast shows that black reads well on `Yellow`
(12.3) and on `Green` (9.7). It reads worse than the light grey of before on
`Red` (3.6 against 4.6) and on `Blue` (2.2 against 7.5). The owner of the
project answered on 2026-12-03 with the words "Dark or light by bar colour".

ADR 0134 rejected a text colour that follows the brightness of the bar. Its
reason was that a terminal can map a named colour to any colour, so the program
cannot know the brightness of `Yellow` with certainty. The owner chose that
design anyway. This record keeps the fault that ADR 0134 named. It answers the
fault with a stated palette, and with a stated exception where the palettes of
common terminals disagree.

## Decision

1. `Theme` holds two fields where it held `bar_text`. The field `bar_text_dark`
   has the default black. The field `bar_text_light` has the default white. The
   method `Theme::bar_text_for` takes the colour of a bar and returns one of the
   two.
2. A cell of the number of a gauge that stands on the filled part of the bar
   takes `bar_text_for(bar)` as its foreground. It keeps the colour of the bar
   as its background. This rule replaces the one dark colour of ADR 0134 for
   each such cell. The digits and the unit both take it.
3. The method returns `bar_text_dark` when black text has a larger contrast than
   white text on the bar. It returns `bar_text_light` in every other case.
4. The method measures the contrast with the formula of WCAG 2.1. The relative
   luminance `L` of a colour is `0.2126 R + 0.7152 G + 0.0722 B`. Each channel
   first takes the curve of sRGB: a level `c` from 0 to 1 becomes `c / 12.92`
   when it is 0.04045 or less, and `((c + 0.055) / 1.055) ^ 2.4` in every other
   case. The contrast of black text is `(L + 0.05) / 0.05`. The contrast of white
   text is `1.05 / (L + 0.05)`. The two are equal at `L = 0.1791`. The program
   uses the threshold 0.179. A bar with a luminance above the threshold takes
   dark text.
5. A colour by RGB value takes the rule of item 4 with its own channels.
6. An indexed colour of the 256 palette takes the RGB value of the standard
   rule of `xterm`, and then the rule of item 4:
   - The indexes 0 to 15 are the 16 named colours of the table below.
   - The indexes 16 to 231 are a cube. Write the index minus 16 as `36 r + 6 g
     + b`, where `r`, `g`, and `b` run from 0 to 5. Each channel takes the level
     0, 95, 135, 175, 215, or 255 for the value 0 to 5.
   - The indexes 232 to 255 are grey. The level is `8 + 10 (index - 232)`.
7. A named colour takes the RGB value of the default palette of `xterm`. The
   table below holds the 16 values and the result.
8. The colour `DarkGray`, and the index 8, take light text. This is the one
   exception to the rule of item 4. The reason is in the measurements.
9. The colour `Reset` takes light text. A bar of this colour has the background
   of the terminal, and most terminals have a dark background.
10. The symbols, the width, and the place of the number do not change. Each other
    rule of ADR 0134 holds. These rules stay as they are:
    - the cells on the empty part;
    - the rule for a cell that stands over the end of the bar;
    - the limit to the gauge panel.

    The field `unit_color` still changes nothing on the filled part.

## Consequences

- A person who embeds `GaugePanel` with a theme that states every field must
  state `bar_text_dark` and `bar_text_light`. The field `bar_text` no longer
  exists. A theme that ends in `..Theme::default()` needs one change at most: the
  rename of `bar_text`.
- A dashboard file has no field for the two colours, as before.
- A bar that takes dark text keeps the contrast of ADR 0134. A bar that takes
  light text gains contrast, as the table shows.
- The scenes `app` and `full_embed` draw the gauge `memory` on a yellow bar, and
  the colour of the bar there keeps dark text. The pictures show that bar only
  where the number stands on the filled part. The report of the change names the
  pictures that changed.
- Seven tests of before changed, because the field `bar_text` no longer exists
  and because a red bar now takes light text:
  - `the_default_theme_holds_a_dark_colour_for_text_on_a_bar`, which now names
    both colours;
  - `each_cell_of_the_number_on_the_filled_part_takes_the_dark_colour_on_the_colour_of_the_bar`,
    which now expects the text colour of the bar;
  - `the_theme_decides_the_dark_colour`, which now sets both colours;
  - `a_number_over_the_edge_of_the_filled_part_takes_the_rule_for_each_cell` and
    `each_meter_of_one_panel_follows_the_rule_by_itself`, which read the new
    field name, because the series colour 0 is cyan and takes dark text;
  - `a_gauge_over_its_filled_bar_draws_every_cell_of_the_label_in_the_dark_colour`
    and `a_gauge_with_unit_color_draws_every_cell_of_the_label_on_the_bar_or_on_the_track`
    in `unit_color_tests.rs`, which now read `Theme::bar_text_for` for the bar.

## Measurements

The RGB values are the default palette of `xterm`, as in ADR 0134. A terminal
can draw a name in another colour, so the table gives the order of size, and it
does not give a promise. Contrast follows the formula of item 4, and each
figure rounds to one place.

| named colour | RGB | luminance | contrast of black | contrast of white | text |
|---|---|---|---|---|---|
| `Black` | 0 0 0 | 0.000 | 1.0 | 21.0 | light |
| `Red` | 205 0 0 | 0.130 | 3.6 | 5.8 | light |
| `Green` | 0 205 0 | 0.437 | 9.7 | 2.2 | dark |
| `Yellow` | 205 205 0 | 0.566 | 12.3 | 1.7 | dark |
| `Blue` | 0 0 238 | 0.062 | 2.2 | 9.4 | light |
| `Magenta` | 205 0 205 | 0.174 | 4.5 | 4.7 | light |
| `Cyan` | 0 205 205 | 0.481 | 10.6 | 2.0 | dark |
| `Gray` | 229 229 229 | 0.784 | 16.7 | 1.3 | dark |
| `DarkGray` | 127 127 127 | 0.212 | 5.2 | 4.0 | light (the exception of item 8) |
| `LightRed` | 255 0 0 | 0.213 | 5.3 | 4.0 | dark |
| `LightGreen` | 0 255 0 | 0.715 | 15.3 | 1.4 | dark |
| `LightYellow` | 255 255 0 | 0.928 | 19.6 | 1.1 | dark |
| `LightBlue` | 92 92 255 | 0.171 | 4.4 | 4.7 | light |
| `LightMagenta` | 255 0 255 | 0.285 | 6.7 | 3.1 | dark |
| `LightCyan` | 0 255 255 | 0.787 | 16.7 | 1.3 | dark |
| `White` | 255 255 255 | 1.000 | 21.0 | 1.0 | dark |

- A bar takes one of these default colours:
  - a series colour (`Cyan`, `Magenta`, `Green`, `Yellow`, `Blue`, `LightRed`);
  - a colour of the default gradient (`Green`, `Yellow`, `Red`);
  - the critical colour (`Red`).

  Each of them now has a contrast of 4.7 or more. The lowest contrast of the old
  rule on these colours was 2.2, on `Blue`.
- The colours `Magenta` and `LightBlue` lie near the threshold. Their contrasts
  differ by 0.2 and by 0.3, so the choice has little effect there.
- `DarkGray` lies above the threshold in `xterm` (luminance 0.212), and the rule
  alone would give it dark text. Other terminals draw index 8 darker. The Linux
  console draws it as 85 85 85 (luminance 0.091). Terminal.app and Visual Studio
  Code draw it as 102 102 102 (luminance 0.133). Three of the four palettes lie
  below the threshold, so the record gives `DarkGray` light text. The owner named
  this choice in the answer to the question.
- The grey 118 has a luminance of 0.181 and takes dark text. The grey 117 has a
  luminance of 0.178 and takes light text.
- The tests of this record fail against a stub that returns `bar_text_dark` for
  each bar. The first run, with the two fields in place and no rule, reported 5
  failed tests in the library and 5 in `tests/gauge_text.rs`.
- Thirteen mutations each failed at least one test. The counts of failed tests
  in `cargo test -p thunderbox-widgets --no-fail-fast` were:
  - the method that always returns the dark colour: 12;
  - the method that always returns the light colour: 13;
  - the threshold 0.1 in place of 0.179: 10;
  - the threshold 0.3 in place of 0.179: 7;
  - no exception for `DarkGray`: 2;
  - the weights of red and blue swapped: 7;
  - `Reset` takes dark text: 2;
  - the panel that gives the filled part `bar_text_dark` and ignores the bar: 9;
  - the panel that gives the filled part `bar_text_light` and ignores the bar:
    10;
  - the grey ramp that starts at 0 in place of 8: 2;
  - a cube with equal steps in place of the levels of `xterm`: 2;
  - the comparison `<` in place of `>` for a colour by RGB value: 3;
  - an indexed colour that reads the RGB value of the index before it: 3.
  The first run of the two mutations of the grey ramp and of the cube failed no
  test. The project then added the indexes 242, 243, and 100 to the test of the
  indexed colours. The counts above are the counts after that change.

## Designs that the project rejected

- **A fixed pair of dark text on `Yellow`, `Green`, and `Cyan`, and light text on
  every other colour, with no formula.** The rule would give no answer for a
  colour by RGB value or for an indexed colour. A gradient can hold such a
  colour, so the rule needs the formula.
- **A threshold that follows the luminance of the colour that the terminal
  draws.** The program cannot read that colour from a terminal. The table of
  `xterm` is the best stated guess.
