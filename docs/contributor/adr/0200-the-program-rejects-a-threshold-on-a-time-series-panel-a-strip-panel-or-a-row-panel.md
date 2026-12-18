# ADR 0200: The program rejects a threshold on a time series panel, a strip panel, or a row panel

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), rule 5 |
| Code | `crates/thunderbox-core/src/dashboard.rs` (`Dashboard::validate`, `Panel::thresholds`), `crates/thunderbox-widgets/examples/panel_embed.rs`, `scripts/record-demo.py` (the scene `threshold_chart`) |
| Tests | `threshold_kinds_tests.rs` of `thunderbox-core`, `validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_time_series_panel` in `dashboard.rs`, `validate_returns_an_error_for_a_gradient_and_a_threshold_on_a_strip_panel` in `strip_tests.rs`. The file of mutants is [`0200-a-threshold-on-a-chart.toml`](../mutants/0200-a-threshold-on-a-chart.toml). |
| Related | [ADR 0199](0199-a-gauge-can-hide-its-range-row-and-give-the-row-to-the-bar.md), [ADR 0102](0102-a-chart-of-one-series-can-colour-its-cells-by-their-height.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0129](0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md), [ADR 0201](0201-a-row-panel-and-a-chart-accept-fields-that-they-ignore.md) |

This record replaces one rule of ADR 0108: the sentence of rule 5 that lets a
time series panel state a gradient and a threshold. Every other rule of ADR
0108 holds with no change.

## Context

A panel can state `[[panel.threshold]]` tables. Each table holds a bound and a
colour, and a value that reaches the bound takes that colour. Five kinds of
panel read the field: `stat`, `gauge`, `bargauge`, `table`, and `top`. A grid
panel reads its thresholds in its parts, and `Dashboard::validate` returns an
error for a threshold on the grid panel itself.

Three kinds accepted a threshold with no error, and they drew no colour of it:
`timeseries`, `strip`, and `row`. A person wrote three lines, and the screen
said nothing about them. `validate` already returns an error for many other
fields that a kind does not read. The field `axis` on a gauge and the field
`unit_color` on a chart are two examples.

Rule 5 of ADR 0108 states: "A time series panel reads no threshold, so it can
state both, as it did before." That sentence kept an old behaviour. It decided
nothing about a threshold alone.

The comment of `main` in `crates/thunderbox-widgets/examples/panel_embed.rs`
stated that a time series panel reads the same list of thresholds. Issue #116
names that fault. The doc of `TimeSeriesPanel::options` states the opposite,
and the code agrees with the doc.

## Decision

1. **The rule.** `Dashboard::validate` returns an error for a panel of the
   kind `timeseries`, `strip`, or `row` that states one `[[panel.threshold]]`
   table or more. `Dashboard::from_toml` therefore returns the same error, and
   the program writes it and stops, as for each other error of `validate`.
2. **The text.** The error has the form of the other errors of a field that a
   kind does not read:
   `panel "NAME" states the field threshold. Only a panel of the kind stat,
   gauge, bargauge, table, or top reads that field`. The text names the field
   of the panel, and it says nothing about a chart. A chart part of a grid
   reads its own field `[[panel.part.threshold]]`, and the test
   `a_small_chart_with_two_thresholds_shows_the_series_colour_and_then_each_threshold`
   of `grid.rs` holds that rule. A text such as "a chart reads no threshold"
   would therefore be false.
3. **The list of kinds.** The check is a `match` that names each of the nine
   kinds, with no `_` arm, as the checks of `gradient` and `unit_color` are.
   The compiler then asks for a decision when a new kind arrives. The arm of
   the five kinds also holds `grid`, because `validate_grid_fields` returns the
   error of a grid panel later.
4. **The order of the checks.** The check stands after the check of the
   gradient, and before the check of `unit_color` and `validate_grid_fields`.
   These results follow:
   - A row panel that states a gradient and a threshold returns the error of
     the gradient, as before.
   - A grid panel that states a gradient and a threshold returns the error of
     a gradient on a grid panel, as before.
   - A grid panel that states a threshold returns the error of a grid panel,
     which tells the person to put the threshold in a part.
   - A time series panel or a strip panel that states a gradient and a
     threshold returns the new error. The check of the gradient returns no
     error for those two kinds.
   - A time series panel, a strip panel, or a row panel that states a
     threshold and `unit_color = true` returns the new error.
   - A time series panel, a strip panel, or a row panel that states a
     threshold and the field `range_row` returns the error of `range_row`.
     ADR 0199 added that check, and it stands before the check of the
     gradient.
5. **A threshold of a column.** A threshold that a data source attaches to a
   column is not a field of the dashboard file. `validate` never reads it, and
   it stays as it is.
6. **The widget.** `StripChart::from_chart` in
   `crates/thunderbox-widgets/src/strip.rs` still passes the thresholds of the
   strip panel to each chart. A strip of a file that `validate` accepts now
   holds no threshold, so the list is empty. A program that builds a `Panel`
   itself and skips `validate` reaches a chart, which reads no threshold of
   its options. The call keeps one source for the whole `PanelOptions` of a
   chart, so it stays. No code of a widget changes.
7. **The comment of `panel_embed`.** The comment states that the stat panel
   turns red at the bound and above. It also states that the time series
   panel reads no threshold of the same options.

## Consequences

- A dashboard file that states a threshold on a chart, a strip, or a row stops
  the program. The scan of the measurements found no such file in the
  repository. A file of a person outside the repository can hold one. The
  error names the panel and the kinds that read the field. The person then
  removes the table, or moves it to a panel that reads it.
- A later change can let a chart colour a line by a threshold. That change
  removes the kind from the arm of the error, and it takes a new record.
- The rule of ADR 0108 for the five kinds that colour a number stays: such a
  panel states a gradient or a threshold, and not both.

## Measurements

Each measurement ran on macOS on 2026-12-18, at the base commit `c21f4d5`,
with the dev profile, unless the item names another commit.

1. **No colour of a threshold.** A probe test drew a panel of each kind
   through `DashboardView::render` in an area of 60 cells by 14 rows. It drew
   each panel with and without one threshold of the bound 50 and the colour
   `critical`. The data
   rose from 0 to 100, so it crossed the bound. The probe counted the cells
   that differ, and the braille cells of the panel without the threshold:

   | kind | cells that differ | braille cells |
   |---|---|---|
   | `timeseries` | 0 | 297 |
   | `strip` | 0 | 270 |
   | `row` | 0 | 0 |
   | `stat` | 254 | 0 |
   | `gauge` | 638 | 0 |
   | `bargauge` | 52 | 0 |
   | `table` | 23 | 0 |
   | `top` | 23 | 0 |

   The chart and the strip drew a line, so the zero does not come from an
   empty panel. The task that asked for this change measured 48 cells for
   `bargauge` on Linux. Each other count is the same.
2. **The tests of the old behaviour.** Before the rule, with the new tests,
   `cargo nextest run -p thunderbox-core --no-fail-fast` reported
   `574 tests run: 570 passed, 4 failed`. The four tests that failed: the two
   renamed tests of the old behaviour,
   `each_kind_of_panel_takes_its_own_result_for_a_threshold`, and
   `a_chart_that_states_a_threshold_and_unit_color_returns_the_error_of_the_threshold`.
   The last one returned the error of `unit_color`.
3. **No dashboard of the repository holds such a threshold.** A script parsed
   156 texts of TOML:
   - each `toml` fence of `README.md` and of each page under `docs`;
   - each file that ends in `.toml` under `crates` and `dashboards`;
   - each string of `scripts/record-demo.py` that holds `[[panel]]`;
   - the dashboard of each scene.

   149 texts parsed. No panel of the kind `timeseries`, `strip`,
   or `row` stated a threshold. The 7 texts that did not parse hold a part of a
   file, or a mark that the script replaces. After this change the scene
   `threshold_chart` holds one such threshold on purpose.
4. **The mutants.** `python3 scripts/mutate.py
   docs/contributor/mutants/0200-a-threshold-on-a-chart.toml` ran 5 mutants
   with the command `cargo nextest run -p thunderbox-core`. Each mutant gave
   the result caught:

   | mutant | tests that failed |
   |---|---|
   | `validate` with no new rule | 4 |
   | `strip` in the list of the kinds that read a threshold | 3 |
   | `row` in that list | 2 |
   | `timeseries` in that list | 3 |
   | `grid` in the arm of the new error | 2 |
5. **The picture.** The scene `threshold_chart` of `scripts/record-demo.py`
   writes `docs/media/threshold_chart.gif`. The picture holds 1 frame and
   2,758 bytes. The longest line of the message holds 152 characters.

## Designs that the project rejected

- **An error that states "a chart reads no threshold".** A chart part of a
  grid reads a threshold, so the text would be false for that part.
- **The check before the check of the gradient.** A row panel that states a
  gradient and a threshold would then return the error of the threshold. The
  error of the gradient names the larger fault, because a row panel shows no
  data, and that error was the result before this change.
- **A check with a `_` arm, or with `matches!`.** A new kind of panel would
  then take a result with no decision. The checks of `gradient` and
  `unit_color` name each kind for the same reason.
- **An empty list in `StripChart::from_chart`.** The call would then differ
  from the other fields of `PanelOptions`, and it would change no cell of the
  screen.
