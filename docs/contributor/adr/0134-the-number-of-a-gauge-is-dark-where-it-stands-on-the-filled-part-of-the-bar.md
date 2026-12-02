# ADR 0134: The number of a gauge is dark where it stands on the filled part of the bar

| field | value |
|---|---|
| Status | Accepted. [ADR 0145](0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md) replaces the rule for the colour of the number on the filled part of the bar. |
| Recorded | 2026-12-03 |
| Source | new |
| Code | `crates/thunderbox-widgets/src/gauge.rs` (`GaugePanel::restyle_label`), `crates/thunderbox-widgets/src/theme.rs` (`Theme::bar_text`) |
| Tests | `crates/thunderbox-widgets/tests/gauge_text.rs`, `a_gauge_over_its_filled_bar_draws_every_cell_of_the_label_in_the_dark_colour` and `a_gauge_with_unit_color_draws_every_cell_of_the_label_on_the_bar_or_on_the_track` in `unit_color_tests.rs`, `a_gradient_colours_the_number_of_a_gauge_by_its_value` in `gauge.rs` |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md) |

## Context

The gauge panel draws its number in the middle of the bar. The Gauge widget of
the library `ratatui` gives each cell of the number on the filled part the
colour of the bar as its background. It gives those cells the reset colour as
their foreground, so a terminal draws them in its own text colour.

On a light bar this text is hard to read. The scene `app` draws the gauge
`memory` above 50 percent on a yellow bar, and the digits there are light grey.
ADR 0129 records this fault, and it leaves the fault in place. The owner of the
project answered on 2026-12-03 with the words "Dark text on the bar".

## Decision

1. `Theme` holds one more field, `bar_text`, of the type `Color`. The default is
   black.
2. A cell of the number of a gauge that stands on the filled part of the bar
   takes `bar_text` as its foreground. It keeps the colour of the bar as its
   background. The digits and the unit are both such cells.
3. A number can stand over the edge of the filled part. The rule holds for each
   cell by itself. A cell is on the filled part when its column is left of the
   end of the bar. The gauge panel finds that end with the rule of the widget,
   which rounds the length of the bar to the nearest cell.
4. A cell of the number that stands on the empty part keeps the style of before.
   The digits take the colour of the bar as their foreground, and the unit
   takes the style of plain text unless the panel states `unit_color = true`.
5. On the filled part, the field `unit_color` changes nothing. The digits and the
   unit both take `bar_text`. ADR 0129 gave the unit of a gauge on the filled
   part the style of plain text. This record replaces that rule. Each other rule
   of ADR 0129 holds.
6. The symbols, the width, and the place of the number do not change. The
   record changes the colour of a cell and nothing else.
7. Only the gauge panel changes. The last item of the measurements names the
   other panels that draw a number and a bar.

## Consequences

- A person who embeds `GaugePanel` with a theme that states every field must
  state `bar_text`. A theme that ends in `..Theme::default()` needs no change.
- The colour of the bar does not change. The colour that a gradient or a
  threshold gives to the number still reaches the bar, as ADR 0108 states. The
  digits on the filled part do not show that colour any more. The bar shows it.
- The digits on the empty part still show the colour of the bar, because no bar
  stands behind them.
- A dashboard that wants another colour on a dark bar sets `bar_text` in the
  theme of the program that embeds the panel. The dashboard file has no field
  for it.
- Four tests of before failed and changed. Two tests of `unit_color_tests.rs`
  held the old rule for the digits and the unit on the filled part, and they now
  hold the new rule. Two tests of `gauge.rs` read the colour of the number
  through a helper. The helper now reads the background of a cell that has one.

## Measurements

The contrast of black text on each default colour of a bar. The ratio follows
the formula of WCAG 2.1, where 1 is the lowest ratio and 21 is the highest. The
RGB values are the default palette of the terminal program `xterm`. A terminal
can map a name to any colour, so the table gives the order of size and not a
promise. The last column holds the contrast of the light grey `229 229 229`,
which a terminal commonly draws for the reset foreground. That text is the text
of before.

| bar colour | where a bar takes it | RGB of the bar | contrast of black (this record) | contrast of light grey (before) |
|---|---|---|---|---|
| `Cyan` | the first series of the theme | 0 205 205 | 10.6 | 1.6 |
| `Magenta` | the second series | 205 0 205 | 4.5 | 3.7 |
| `Green` | the third series, and the low part of the default gradient | 0 205 0 | 9.7 | 1.7 |
| `Yellow` | the fourth series, the middle part of the default gradient, and the warning threshold | 205 205 0 | 12.3 | 1.4 |
| `Blue` | the fifth series | 0 0 238 | 2.2 | 7.5 |
| `LightRed` | the sixth series | 255 0 0 | 5.3 | 3.2 |
| `Red` | the high part of the default gradient, and the critical threshold | 205 0 0 | 3.6 | 4.6 |

- Black text reads better than light grey text on 5 of the 7 colours. It reads
  worse on `Blue` and on `Red`.
- The ratio 3 is the lowest ratio that WCAG gives to large text. Black text
  stays above 3 on every colour except `Blue`, where it reaches 2.2. Only the
  fifth series of a gauge takes `Blue` among the default bars. A panel with
  five series or more meets this bar. A person who needs more contrast sets
  `bar_text` in the theme.
- No dark colour does better on `Blue` or on `Red` than black does. Black has
  the largest contrast that a dark colour can have.
- The tests of this record fail against the code of before. The first run, with
  the field in place and no rule, reported 5 failed tests in
  `tests/gauge_text.rs`.
- Eight mutations of `restyle_label` each failed at least one test. The counts
  of the failed tests were 7, 2, 3, 5, 2, 6, 3, and 7. The mutation that drew no
  cell in the dark colour failed 7 tests. The mutation that drew each cell by
  the first cell of the number failed 2 tests.
- The bar gauge panel and the part `bar` of the grid panel draw the number
  beside the bar. The stat panel draws the number beside a small chart. No
  other panel draws a number on a filled bar.

## Designs that the project rejected

- **A small dark box behind the number.** The box hides a part of the bar, so a
  reader sees a shorter bar than the number states.
- **A colour of the number that follows the brightness of the bar.** A terminal
  can map a named colour to any colour. The program cannot know the brightness
  of `Yellow` on a given terminal, so it cannot choose between a dark and a
  light colour with certainty.
