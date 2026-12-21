# ADR 0205: The program rejects a field of a number on a row panel, and the field reduce on a panel that reduces no column

| field | value |
|---|---|
| Status | Accepted. [ADR 0208](0208-a-table-panel-and-a-top-panel-give-each-column-its-own-range-of-the-gradient.md) replaces the rule for `min` and `max` on a table panel or a top panel with no gradient. |
| Recorded | 2026-12-18 |
| Source | [ADR 0201](0201-a-row-panel-and-a-chart-accept-fields-that-they-ignore.md), of the status Proposed, and a request of the owner of the project, on 2026-12-18 |
| Code | `crates/thunderbox-core/src/dashboard.rs` (`Dashboard::validate`, `Dashboard::validate_ignored_fields`, `Panel::reduce`, `Panel::reduce_in_effect`), `crates/thunderbox-core/src/reduce.rs` (`Reduce::is_default`), `crates/thunderbox-widgets/src/panel.rs` (`PanelOptions::from_panel`), `crates/thunderbox-widgets/src/strip.rs` (`StripChart::from_chart`), `scripts/record-demo.py` (the scenes `row_field` and `reduce_chart`) |
| Tests | `ignored_fields_tests.rs` of `thunderbox-core`. The file of mutants is [`0205-ignored-fields.toml`](../mutants/0205-ignored-fields.toml). |
| Related | [ADR 0199](0199-a-gauge-can-hide-its-range-row-and-give-the-row-to-the-bar.md), [ADR 0200](0200-the-program-rejects-a-threshold-on-a-time-series-panel-a-strip-panel-or-a-row-panel.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0149](0149-a-panel-of-the-kind-strip-draws-several-charts-in-one-border-with-one-column-for-each-value-axis.md) |

This record takes the decision that ADR 0201 left open. It answers the three
questions of that record.

## Context

ADR 0201 listed seven fields that a kind of panel accepted with no error, and
that the panel ignored:

- `unit`, `decimals`, `min`, `max`, and `reduce` on a row panel;
- `reduce` on a time series panel;
- `reduce` on a strip panel.

A person who writes such a field sees no change on the screen, and no message
says why. ADR 0200 made the same field `threshold` an error on those kinds.

A probe validated each fact of ADR 0201 again on `main`. It also found five
more pairs of a field and a kind with the same fault:

- `scale`, `short`, and `bits` on a row panel. The check of these three fields
  returns an error only for a unit that is not a count of bytes. A row panel
  that states no unit, or the unit `bytes`, therefore accepted them.
- `reduce` on a table panel and on a top panel. The pages of both panels
  stated that the panel ignores the field.

The section "Measurements" gives the counts of the probe.

The field `reduce` had one more gap. The type `Reduce` gives the step `last`
when a file states no step, so `Panel::reduce` held the same value for
`reduce = "last"` and for no field. No check could therefore see the step
`last` on a panel. The grid panel shows the gap: it rejected
`reduce = "max"` on the panel itself, and it accepted `reduce = "last"`.

## Decision

1. **Question 1: each field takes an error.** `Dashboard::validate` returns an
   error for each field of the table of ADR 0201. It also returns an error for
   the five pairs that the probe found. Each pair is the same fault as a pair
   of that table. The error has the form of the error of ADR 0200:
   - `panel "NAME" states the field FIELD. Only a panel of the kind
     timeseries, stat, gauge, bargauge, table, top, or strip reads that field`
     for the field `unit`, `decimals`, `scale`, `short`, `bits`, `min`, or
     `max` on a row panel;
   - `panel "NAME" states the field reduce. Only a panel of the kind stat,
     gauge, or bargauge reads that field` for the field `reduce` on a panel of
     the kind `timeseries`, `strip`, `table`, `top`, or `row`.
2. **Question 2: the field `reduce` of a strip panel takes the error.** No
   chart reads the field today. A later chart that reads it takes a new
   record, and that record removes the kind from the arm of the error. ADR 0200
   gives the same rule for a threshold on a chart.
3. **Question 3: the new error comes first.** A row panel reads neither `min`
   nor `max`, so the order of the two means nothing there. The new checks
   stand before the check of the order of `min` and `max`. A row panel that
   states `min = 10.0` and `max = 5.0` returns the error of the field `min`.
   The person then removes both fields in one step. A panel of every other
   kind keeps the error of the order.
4. **The place of the checks.** The function `validate_ignored_fields` holds
   the new checks. `validate` calls it for each panel after the checks of the
   extent and of the right edge of the grid. The call comes before each other
   check of a field. The earlier check wins, so these results follow:
   - A row panel that states a field of a number and a target returns the
     error of the target. `validate_rows` runs before the loop of the panels.
   - A row panel that states a unit that no rule knows returns the error of
     the field `unit`. A row panel that states `unit = "percent"` and
     `scale = "si"` returns the same error.
   - A panel that states a new field and the field `range_row`, a gradient,
     or a threshold returns the error of the new field.
   - The checks of `range_row` (ADR 0199) and of the threshold (ADR 0200) keep
     their errors and their order for each file that states no new field.
5. **The order inside the function.** The function checks the fields of a
   number of a row panel first, in the order `unit`, `decimals`, `scale`,
   `short`, `bits`, `min`, and `max`. It then checks `reduce`.
6. **The list of kinds.** Each check is a `match` that names each of the nine
   kinds, with no `_` arm, as the checks of ADR 0200 are. The arm of the kinds
   that read the field also holds `grid`, because `validate_grid_fields`
   returns the error of a grid panel later.
7. **The field `Panel::reduce` is an `Option<Reduce>`.** The value `None`
   states that the file names no step. The check then sees
   `reduce = "last"`, and it returns the error for that step too. The method
   `Panel::reduce_in_effect` returns the step, or `Reduce::Last` for `None`.
   `PanelOptions::from_panel` and `StripChart::from_chart` read that method,
   so each panel draws as before. The writer keeps `reduce = "last"` when the
   file states it, and it writes no field when the file states none. The
   check of a grid panel now reads `is_some`, so a grid panel that states
   `reduce = "last"` returns the error of a grid panel.
8. **The widget.** `StripChart::from_chart` still passes the step of the strip
   to each chart, as ADR 0200 decision 6 keeps the thresholds. A strip of a
   file that `validate` accepts states no step, so each chart gets
   `Reduce::Last`.

ADR 0201 takes the status Superseded, and its row in the table of
[the records](README.md) names this record.

## Consequences

- A dashboard file that states one of these fields stops the program. The
  scan of the section "Measurements" found no such file in the repository. A
  file of a person outside the repository can hold one. The error names the
  panel, the field, and the kinds that read it.
- The type of the public field `Panel::reduce` changes from `Reduce` to
  `Option<Reduce>`. A program that reads the field reads
  `Panel::reduce_in_effect` in its place. The version of the workspace is
  `0.0.0`, and no crate of the workspace has a release.
- A later change can let a chart or a table read the field `reduce`. That
  change removes the kind from the arm of the error, and it takes a new
  record.
- A table panel and a top panel still accept `min` and `max` with no gradient.
  The panel then ignores both fields. That is a different rule, because the
  fields take effect when the panel states a gradient. The section "Fields
  that stay" states it.

## Fields that stay

The probe found one more pair of fields that a panel can ignore. This record
does not decide it, because the rule differs:

- `min` and `max` on a table panel or a top panel that states no gradient. The
  two fields set the range of the gradient alone. The pages of both panels
  state that rule. An error would need a check of two fields, and a person can
  add the gradient later.

## Measurements

Each measurement ran on macOS on 2026-12-18, at the base commit `6f010ea`,
with the dev profile, unless the item names another commit.

1. **The probe.** A probe test drew a dashboard of one panel through
   `DashboardView::render`, in an area of 60 cells by 14 rows. It drew each
   kind with and without one field, and it counted the cells that differ. One
   series rose from 0 to 9,500,000 in 20 steps. The fields took these values:
   `unit = "percent"`, `decimals = 4`, `scale = "si"`, `short = true`,
   `bits = true`, `min = -5000000.0`, `max = 50000000.0`, and
   `reduce = "min"`. The probe gave `scale`, `short`, and `bits` the unit
   `bytes` in both drawings. Each dashboard of the table loaded with no error:

   | kind | `unit` | `decimals` | `scale` | `short` | `bits` | `min` | `max` | `reduce` |
   |---|---|---|---|---|---|---|---|---|
   | `timeseries` | 89 | 101 | 176 | 50 | 73 | 132 | 230 | 0 |
   | `stat` | 47 | 48 | 21 | 22 | 30 | 29 | 47 | 27 |
   | `gauge` | 18 | 19 | 9 | 9 | 21 | 3 | 520 | 642 |
   | `bargauge` | 9 | 7 | 6 | 7 | 9 | 0 | 42 | 56 |
   | `table` | 88 | 66 | 55 | 66 | 82 | 0 | 0 | 0 |
   | `top` | 88 | 66 | 55 | 66 | 82 | 0 | 0 | 0 |
   | `strip` | 96 | 111 | 174 | 59 | 86 | 126 | 214 | 0 |
   | `row` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

   The grid panel returned the error of a grid panel for each field. The chart
   and the strip drew 269 and 244 braille cells, so a zero does not come from
   an empty panel. The `0` of `min` on a bar gauge panel comes from the data:
   the panel states no `max`, so the top of its range is the last value, and
   the bar is full with each `min`. `PanelOptions::bounds_for` holds that
   rule. A table panel and a top panel give `0` for `min` and `max`, because
   of the rule of the section "Fields that stay".
2. **The scan.** A script parsed the texts of TOML of the repository:
   - each `toml` fence of `README.md` and of each page under `docs`;
   - each file that ends in `.toml` under `crates` and `dashboards`;
   - each string of `scripts/record-demo.py` that holds `[[panel]]`;
   - the dashboard of each scene.

   Before the change, 137 of 143 texts parsed, and no panel stated a field
   that this record rejects. After the change, 139 of 145 texts parsed. The new
   scenes `reduce_chart` and `row_unit` hold one such field each, on purpose. The 6 texts that did not parse hold
   a list of choices for one field, or a mark that the script replaces. None
   of them holds a panel of a kind that this record names.
3. **The tests before the rule.** The tests of `ignored_fields_tests.rs` ran
   with the type `Option<Reduce>` and with no new check.
   `cargo nextest run -p thunderbox-core -p thunderbox-widgets --no-fail-fast`
   reported `2274 tests run: 2267 passed, 7 failed`. The 7 tests that failed
   are the tests of each error and of each order of this record.
4. **The mutants.** `python3 scripts/mutate.py
   docs/contributor/mutants/0205-ignored-fields.toml` ran 13 mutants with the
   command `cargo nextest run -p thunderbox-core`. Each mutant gave the result
   caught:

   | mutant | tests that failed |
   |---|---|
   | no check of a field of a number on a row panel | 5 |
   | `row` in the arm of the kinds that read a field of a number | 5 |
   | `grid` in the arm of the error of a field of a number | 2 |
   | no check of `reduce` | 3 |
   | the check of `reduce` reads `Reduce::is_default` | 1 |
   | the check of a grid panel reads `Reduce::is_default` | 1 |
   | `timeseries` in the arm of the kinds that read `reduce` | 3 |
   | `strip` in that arm | 3 |
   | `table` in that arm | 3 |
   | `top` in that arm | 3 |
   | `row` in that arm | 3 |
   | `grid` in the arm of the error of `reduce` | 3 |
   | the call after the check of the order of `min` and `max` | 2 |
5. **The pictures.** The scene `reduce_chart` writes
   `docs/media/reduce_chart.gif`, which holds 1 frame and 2,551 bytes. The
   scene `row_unit` writes `docs/media/row_unit.gif`, which holds 1 frame and
   2,910 bytes.

## Designs that the project rejected

- **The new checks after the check of the threshold.** A row panel that
  states a `min` above its `max` would then return the error of the order. The
  person would swap the two values, and then meet the error of the field. The
  error of the field names the larger fault, because a row panel shows no
  data. ADR 0200 put the error of a gradient on a row panel first for the same
  reason.
- **A check of `reduce` that reads `Reduce::is_default`, as the grid check
  did.** The file `reduce = "last"` on a row panel would then load with no
  error, and the field would still do nothing.
- **The message `A row panel shows no data` for each field of a number.** The
  errors of a gradient and of a target on a row panel use it. The request of
  this change asked for the form of ADR 0200, which names the kinds that read
  the field. The threshold on a row panel already returns that form, and the
  new errors take it too.
- **A field `reduce` that stays on a strip panel for a later chart.** No chart
  reads it today, so the field does nothing. A later chart that reads it can
  remove the kind from the arm of the error in one line.
