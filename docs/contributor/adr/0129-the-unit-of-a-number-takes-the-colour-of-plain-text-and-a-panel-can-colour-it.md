# ADR 0129: The unit of a number takes the colour of plain text, and a panel can colour it

| field | value |
|---|---|
| Status | Accepted. [ADR 0134](0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md) replaces the rule for the unit of a gauge on the filled part of the bar. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `crates/thunderbox-widgets/src/value.rs` (`NumberFormat::parts`), `crates/thunderbox-widgets/src/panel.rs` (`PanelOptions::unit_color`, `unit_style`), `stat.rs`, `gauge.rs`, `bargauge.rs`, `table.rs`, `grid.rs` of the same folder, `crates/thunderbox-core/src/dashboard.rs` |
| Tests | `unit_color_tests.rs` of `thunderbox-widgets`, `parts_write_*` in `value.rs`, `validate_returns_an_error_for_unit_color_*` in `dashboard.rs`, `tests/unit_color.rs` of `thunderbox-dashboard` |
| Related | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0086](0086-a-table-rounds-a-number-to-fit-its-column.md) |

## Context

A number and its unit were one text, such as `53°C`. A gradient, a threshold,
or the colour of the series coloured the whole text, so the unit took the
colour of the digits. The owner of the project looked at the panel `core charts`.
It showed each temperature, such as `53°C`, in one colour. The owner asked for "an option to make the unit follow the value colour, default to not".
The owner added: "by default the degC would be black, not green".

A column of numbers in one colour also gives the unit as much weight as the
digits. A reader compares the digits, so the unit only adds colour that means
nothing.

Six places draw a number in a colour that comes from the value or from the
series: the stat panel, the gauge panel, the bar gauge panel, the table panel,
the top panel, and the part `value` of a grid panel.

## Decision

The project gives each of the six places one rule.

1. A panel and a part of a grid of the kind `value` state the field
   `unit_color`. The value is `true` or `false`, and the default is `false`.
   `PanelOptions` carries the value for the five panels, and the part carries
   it for the grid.
2. `NumberFormat::parts` returns the number and the unit of a value as two
   texts. Their join is the text that `NumberFormat::text` returns. The number
   holds the sign, the digits, and the decimal point. The unit holds every
   other character. The symbol `—` is a number with no unit.
3. With `unit_color = false`, a place draws the number in the colour of today,
   and it draws the unit in the style of plain text. That style is the style
   that the same place gives to a number that has no colour of its own.
4. With `unit_color = true`, the unit takes the colour of the number, so the
   place draws the cells that it drew before this record.
5. The stat panel follows the rule in the large form and in the small form. Its
   small chart does not change.
6. These parts do not change: the width of each text, the place of each text,
   and the rule that shortens a number to fit a column (ADR 0086). The colour
   of a bar, a chart, a label of an axis, a legend, a header, and the title
   bar does not change either.
7. `Dashboard::validate` returns an error for `unit_color = true` on these
   items: a time series panel, a row panel, a grid panel, and a part that is
   not a value. The value `false` is not an error on any panel, as `gradient = false`
   is not. A panel that states no value gives `false`.
8. The built-in dashboard states no `unit_color`, so each unit takes the style
   of plain text.

`PanelOptions::unit_style` holds rule 3 and rule 4 for every place that can
pass a style. The gauge panel cannot, because its widget draws the whole label
in one style. The gauge panel therefore asks `unit_follows_number`, and it
gives the cells of the unit the style of plain text after the widget drew them.

## Consequences

- Every panel that coloured a unit changes its look with no change to its file.
  A person who wants the look of before adds `unit_color = true`.
- A program that embeds a panel sets the field `unit_color` of `PanelOptions`
  to `true` to get the look of before.
- On a gauge, a unit on the filled part of the bar takes the colour of plain
  text on the colour of the bar. The digits there keep the swapped
  colours that the gauge widget gives to its label. The scene `app` shows the
  case, with the memory gauge above 50 percent. The unit and the digits are
  both light grey on a yellow bar there. The digits looked the same before this
  record, so the record adds no fault, and it does not repair that fault. A
  later change can give the label of a gauge a dark text colour on a light bar.
- The table panel and the grid panel keep the split of a number when they drop
  decimal places. Each shorter form of a number holds its own number and unit.
- Ten tests of before read the colour of the unit sign `%` as the colour of
  the number. Those tests now read the last digit.
- The scene `app` shortens two pauses, the pause before the key `-` and the
  pause before the key `q`, from 1.0 seconds to 0.5 seconds. Three of five
  recordings of the picture `demo.gif` were larger than 200,000 bytes before
  this change. The shorter pauses give a smaller picture.
- The eight pictures that draw a number with a unit in a colour are recorded
  again: `demo.gif`, `grid.gif`, `grid_borders.gif`, `variables.gif`,
  `title_padding.gif`, `rows.gif`, `panel_embed.gif`, and `full_embed.gif`.

## Measurements

- The tests of this record fail against the code of before. The first run, with
  the field in place and no rule, reported 22 failed tests in
  `thunderbox-widgets`, 3 in `thunderbox-core`, and 2 in `thunderbox-dashboard`.
- 22 mutations of the code each failed at least one test. Each of the six
  places failed a test when the unit took the style of the number (rule 3), and
  when the option was ignored (rule 4). The text of a value written with the
  unit inside the number failed 12 tests, and a `text` method that dropped the
  unit failed 58 tests.
- `cargo test --no-fail-fast` reported no failed test on the newest release and
  on release 1.88.
- The picture sizes, in bytes: `demo.gif` 197,548, `grid.gif` 13,596,
  `grid_borders.gif` 21,237, `variables.gif` 130,477, `title_padding.gif`
  15,925, `rows.gif` 138,277, `panel_embed.gif` 60,567, `full_embed.gif` 58,038.
  Five recordings of `app` gave 200,141, 201,188, 197,548, 197,909, and
  198,461 bytes. The smallest one that stays under the limit is the picture of
  this record.

## Designs that the project rejected

- **The unit in the muted colour of an axis label.** The owner asked for the
  colour of plain text, and the muted colour is dark grey.
- **The default `true`.** The owner asked for the default `false`.
- **A field of the theme.** One dashboard can want both forms, so a field of
  the panel gives more than a field of the theme does.
