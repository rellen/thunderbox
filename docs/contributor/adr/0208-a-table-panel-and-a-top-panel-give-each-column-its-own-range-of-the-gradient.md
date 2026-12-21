# ADR 0208: A table panel and a top panel give each column its own range of the gradient

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-21 |
| Source | The section "Fields that stay" of [ADR 0205](0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md), and a request of the owner of the project, on 2026-12-21. The owner chose the design of the top panel on the same day. |
| Code | `crates/thunderbox-core/src/dashboard.rs` (`Panel::ranges`, `Dashboard::validate_ignored_fields`, `Dashboard::validate_ranges`), `crates/thunderbox-widgets/src/table.rs` (`with_range`, `collect`), `crates/thunderbox-widgets/src/top.rs` (`rank`), `crates/thunderbox-widgets/src/sheet_panel.rs` (`SheetPanel::ranges`), `crates/thunderbox-dashboard/src/view.rs` (`sheet`), `scripts/record-demo.py` (the scene `column_ranges`) |
| Tests | `column_ranges_tests.rs` of `thunderbox-core` and of `thunderbox-widgets`, and `the_view_gives_the_ranges_of_the_panel_to_the_table_panel_and_the_top_panel` in `crates/thunderbox-dashboard/tests/panels.rs`. The file of mutants is [`0208-column-ranges.toml`](../mutants/0208-column-ranges.toml). |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0108](0108-a-gradient-can-colour-a-number-by-its-value.md), [ADR 0188](0188-the-keys-of-the-sort-put-the-rows-of-a-table-panel-or-a-top-panel-in-order-by-another-column.md), [ADR 0195](0195-the-list-of-the-processes-shows-the-share-over-the-life-and-sorts-by-the-lazy-order-of-btop.md), [ADR 0199](0199-a-gauge-can-hide-its-range-row-and-give-the-row-to-the-bar.md), [ADR 0200](0200-the-program-rejects-a-threshold-on-a-time-series-panel-a-strip-panel-or-a-row-panel.md), [ADR 0205](0205-the-program-rejects-a-field-of-a-number-on-a-row-panel-and-the-field-reduce-on-a-panel-that-reduces-no-column.md) |

This record decides the question that ADR 0205 left open in its section
"Fields that stay". Each other rule of ADR 0205 holds. Each rule of ADR 0188
holds: a key of the sort moves the order of a top panel. The key moves no
field of the panel and no colour.

## Context

A gradient colours a number by its value, and it divides a range of values
(ADR 0108). On a table panel and on a top panel the fields `min` and `max` set
that range alone. A reader checked each fact of the request on `main`, at the
commit `cbaaea0`:

1. **A table panel gives one range to each column.** `collect` of `table.rs`
   gives the same `PanelOptions` to each column, and
   `PanelOptions::bounds_for` reads the `min` and the `max` of the panel
   first. Take a table with a share of the processor and a count of bytes.
   A range of 0 to 100 then gives each count of bytes the colour of the top
   of the range. A panel with no `min` and no `max` gives each column the
   range that its data source attached. A column with no such range takes its
   own smallest and largest number, plus zero. The page of the table panel
   states that rule. The fact holds.
2. **A top panel colours one column.** `rank` of `top.rs` gives the settings
   of the panel, the gradient among them, to the column of the field `sort`
   alone. The fact of the request, "the keys `,` and `.` change that column",
   does not hold. A key moves the order, and the gradient stays with the column
   of `sort`. Rule 4 of ADR 0188 states that rule on purpose, and that record
   rejects the design "the settings of a top panel move with the order".

   The page of the top panel gave the column of `sort` the name "the column
   that gives the order". The page states that the settings stay with it. A
   range of 0 to 100 on the column `cpu` therefore stays correct after a sort
   by `MemB` today. The column `MemB` then takes no gradient.
3. **No dashboard of the repository states `min` or `max` on a table panel or
   a top panel with no gradient.** The section "Measurements" gives the scan.
   One page states `min` and `max` on a table panel with a gradient.

The request asks for a range for each column, and the header of the column
is the key. It also asks for a top panel whose gradient follows the column that
gives the order, with the range of that column. The request states: "a sort by
`MemB` uses the range of `MemB`, and a sort by `cpu` the range of `cpu`". Fact
2 shows that this part is a new rule, and not the rule of today. The owner
then chose to keep rule 4 of ADR 0188, and to colour each column that
`ranges` names in the pattern of the field `threshold_columns` (ADR 0195).

## Decision

1. **The field.** A table panel and a top panel can state the field `ranges`.
   The field is a table from the text of a header to an array of two numbers:
   `ranges = { cpu = [0, 100], "cpu.usage" = [0, 100] }`. The first number is
   the low end of the range, and the second number is the high end.
   `thunderbox-core` holds it as `Panel::ranges`, a
   `BTreeMap<String, [f64; 2]>`, and the writer leaves out an empty table.
   The numbers count bits when the panel shows the column in bits, as `min`
   and `max` do. A name that no header shows has no effect, as for the fields
   `left` and `widths`.
2. **The order of the sources of the range of one column of a table panel.**
   - the entry of `ranges` for the header of the column;
   - the `min` and the `max` of the panel;
   - the range that the data source attached to the column;
   - the smallest and the largest number of the column, plus zero.

   The entry replaces both ends of the panel. `with_range` of `table.rs`
   copies the options of the panel for one column, with the two numbers of the
   entry as `min` and `max`. `PanelOptions::bounds_for` then reads the usual
   order. A file that states no `ranges` therefore draws as before.
3. **The top panel.** The gradient colours the column of the field `sort`,
   as rule 4 of ADR 0188 states. It also colours each other column that
   `ranges` names, whatever column gives the order. A key of the sort
   therefore moves the order, and no colour. Each such column takes its range
   in this order:
   - the entry of `ranges` for its header;
   - the `min` and the `max` of the panel, for the column of the field `sort`
     alone;
   - the range that the data source attached to the column;
   - its own smallest and largest number, plus zero.

   The `min` and the `max` of a top panel describe the column of `sort`, as
   its `unit` does (ADR 0007). Another column that `ranges` names takes the
   colours and the blend of the gradient. It takes no stated level, because
   each level holds a value in the unit of the column of `sort`.

   The field follows the pattern of `threshold_columns` (ADR 0195): a list of
   headers that take one colour field of the panel, and no other field.
   The unit, the decimal places, the field `unit_color`, and the thresholds of
   the panel stay with the column of `sort`. A panel that states no `ranges`
   therefore draws each screen as before.
4. **The checks.** `Dashboard::validate` returns an error in each of these
   conditions:
   - a panel of the kind `timeseries`, `stat`, `gauge`, `bargauge`, `strip`,
     `row`, or `grid` states `ranges`:
     `panel "NAME" states the field ranges. Only a panel of the kind table or
     top reads that field`;
   - a table panel or a top panel that states no gradient states `min`,
     `max`, or `ranges`:
     `panel "NAME" states the field FIELD, and it states no gradient. A panel
     of the kind table or top reads that field for the range of the gradient
     alone`;
   - a panel states a range for a column with an empty name:
     `panel "NAME" states a range for a column with an empty name`;
   - a range holds a number that is not finite:
     `panel "NAME" states the range [LOW, HIGH] for the column "COLUMN". Each
     number of a range must be finite`;
   - the first number of a range is not smaller than the second number:
     `panel "NAME" states the range [LOW, HIGH] for the column "COLUMN". The
     first number must be smaller than the second number`.
5. **The open question of ADR 0205.** The second check of decision 4 decides
   it. On a table panel and a top panel, `min`, `max`, and `ranges` set the
   range of the gradient alone. A panel with no gradient ignores all three, and
   the person who wrote them sees no change and no message. The scan found no
   such file in the repository. ADR 0200 and ADR 0205 return an error for each
   other field that a kind ignores, and this check takes the same rule.
6. **The order of the checks.** The check of the kind is a `match` that names
   each of the nine kinds, with no `_` arm. The checks of ADR 0200 and ADR
   0205 take the same form. `validate_ignored_fields` holds the first two
   checks, after the check of `reduce`. The earlier check wins, so these
   results follow:
   - A row panel that states `min` and `ranges` returns the error of the
     field `min` of ADR 0205.
   - A panel that states `reduce` and `ranges` returns the error of `reduce`.
   - A panel that states `ranges` and `range_row`, a gradient, or a threshold
     returns the error of `ranges`.
   - A table panel or a top panel with no gradient takes the fields in the
     order `min`, `max`, and `ranges`. It returns that error before the check
     of the order of `min` and `max`, and before each check of an entry of
     `ranges`. The person then adds a gradient, or removes the fields, in one
     step.
   - `validate_ranges` holds the last three checks. `validate` calls it after
     the check of the order of `min` and `max`. A panel with a gradient whose
     `min` is above its `max` returns the error of the order first. An empty
     name comes before the numbers of each entry.

ADR 0205 takes a status that names this record, in the form of ADR 0093, in
the record and in the table of [the records](README.md). ADR 0188 keeps its
status, because each of its rules holds.

## Consequences

- A table panel or a top panel that states `min` or `max` and no gradient
  stops the program. The scan found no such file in the repository. A file of
  a person outside the repository can hold one, and a file that is half done
  stops the program too: a person who writes the range first and the
  gradient later meets the error between the two steps. The error names the
  panel and the field, and it states that the panel holds no gradient. The
  person then adds `gradient = true` or removes the field.
- A key of the sort changes no colour of a top panel, as before. The range of
  a column that `ranges` names therefore does not follow the sort. The request
  asked for a range that follows the sort, and the owner chose this design in
  its place. A person who wants the colours of `MemB` names
  `MemB` in `ranges`, and the column keeps the colours in each order.
- A top panel with a gradient that states levels colours another column that
  `ranges` names in equal parts of its range. A person cannot give such a
  column levels of its own. A later change can add levels for each column, and
  it takes a new record.
- The pages of `docs/user` called the column of `sort` "the column that
  gives the order" in the rules of the colours. That name reads as if the
  colours follow a key. Those pages now name the column that `sort` names.
- The levels of a gradient on a table panel apply to each column, as before.
  The field `ranges` changes no level.
- `SheetPanel` holds one more field, and `collect` and `rank` take one more
  argument. `PanelOptions` keeps its fields, so a program that builds it with
  a struct literal compiles as before.
- A header of a table panel of two frames holds the name of the frame and a
  full stop, as in `"cpu.usage"`. A key of `ranges` names that whole header.

## Measurements

Each measurement ran on macOS on 2026-12-21, at the base commit `cbaaea0`,
with the dev profile, unless the item names another commit.

1. **The scan.** A script parsed the texts of TOML of the repository:
   - each `toml` fence of `README.md` and of each page under `docs`;
   - each file that ends in `.toml` under `crates` and `dashboards`;
   - each string of `scripts/record-demo.py` that holds `[[panel]]`;
   - the dashboard of each scene.

   Before the change the script found 183 texts, and it parsed 176 of them. The
   other 7 are parts of a dashboard and not whole files: three fences of
   `dashboard-file.md` that each show several values of one field, and four
   strings of `record-demo.py` that a function completes before it uses them.

   Before the change no text stated `min` or `max` on a table panel or a top
   panel with no gradient. One text stated both on a table panel with a
   gradient. After the change the script found 187 texts and parsed 180, with
   the same 7 parts. Five texts state `min`, `max`, or `ranges` on six table
   panels or top panels, and each of those panels states a gradient. No text
   of the repository therefore returns the new error.
2. **The tests before the rule.** The tests of this record ran before the
   code of the rules, with `cargo nextest run -p thunderbox-core -p
   thunderbox-widgets -p thunderbox-dashboard --no-fail-fast`. The run
   reported 2871 tests: 2848 passed and 23 failed. The 23 are the 11 new
   tests of `thunderbox-core`, the 11 new tests of `thunderbox-widgets`, and
   the new test of the view. Each test of this record that returns no error
   passed before the rule too, because the field already loaded.

   One of the 23 failed for a fault of the test itself. The test
   `a_table_with_no_gradient_draws_no_colour_of_a_range` looked for the text
   `1000`, and the panel writes that number as `1K`. The tests of
   `thunderbox-widgets` then took numbers below 1000. That test holds a rule
   that the code kept before this change too, so it guards the rule and was
   not red for it.

   After the code of the rules, the same command reported 2871 tests and 1
   fault: the old test of `number_gradient.rs` that states `min` and `max` on
   a table panel with no gradient. Three old tests changed for the new error:
   - `each_kind_that_reads_a_number_loads_each_field_of_a_number` of
     `ignored_fields_tests.rs` gives a table panel and a top panel a
     gradient for `min` and `max`;
   - `dashboard_of` of `tests/panels.rs` states no `min` and no `max` for a
     table panel and a top panel;
   - `a_panel_of_numbers_that_states_no_gradient_draws_no_colour_of_the_gradient`
     of `tests/number_gradient.rs` states no `min` and no `max` for a table
     panel.

   Each old test keeps its assertion.

   The first code of the top panel moved the gradient with the key of the
   sort. The owner then chose the design of decision 3. Four new tests of
   that design ran against the first code, with `cargo nextest run -p
   thunderbox-widgets -p thunderbox-dashboard --no-fail-fast`: 2232 tests,
   2228 passed and 4 failed. The 4 are the tests of decision 3 that a moved
   gradient breaks. With the code of decision 3, the run of the three crates
   reported 2871 tests, and each passed.

   `cargo nextest run --workspace` then
   reported 3914 tests: 3914 passed and 1 skipped. `cargo test --doc`
   reported 70 doctests, as before.
3. **The mutants.** `python3 scripts/mutate.py
   docs/contributor/mutants/0208-column-ranges.toml` ran 23 mutants. Each
   mutant gave the result that the file expects: 23 caught, 0 missed, and 0
   unviable. The command with no mutant passed in 99.1 seconds, and each
   mutant took 93 to 100 seconds. Mutants 19 to 22 hold the rules of decision
   3 for the top panel.
4. **The allocations.** `tests/allocations.rs` of `thunderbox-dashboard`
   passed with no change to a budget. The function `with_range` copies a
   `PanelOptions`, which allocates nothing. A top panel allocates one list of
   colours for each draw only when it states `ranges` and a gradient with
   levels.
5. **The picture.** The scene `column_ranges` of `scripts/record-demo.py`
   wrote `docs/media/column_ranges.gif`, 37548 bytes in 15 frames. A reader
   looked at each frame. The table panel draws `cpu` and `lazy` in the colours
   of the range 0 to 100, and `cputime` and `MemB` in the colours of their own
   ranges. The top panel colours `cpu` with the range 0 to 100 and `MemB` with
   its own range. The key `.` puts the rows in order by `MemB`, and the second
   key `.` puts them in order by `cpu` again. Each column keeps its colours in
   both orders.

## Designs that the project rejected

- **An inline table for each column, `{ min = 0, max = 100 }`.** It is longer
  for each column, and it lets a person state one end alone. A column with one
  end would need one more rule: which source gives the other end. An array of
  two numbers states the whole range, and the checks of the order and of a
  finite number then cover each entry.
- **The gradient moves to the column that gives the order now.** A key of the
  sort then moves the gradient, with the range of the column that it chose.
  The column of `sort` loses its colour. This design follows the words of
  the request. It replaces rule 4 of ADR 0188 for the gradient alone, so the
  gradient and the unit of the column of `sort` part at each key. A colour
  that moves at each key also hides the numbers that the person read a moment
  before. The owner chose the design of `threshold_columns`, which changes no
  accepted rule, so a key of the sort never moves a colour.
- **The column of `sort` keeps the gradient, and the column that a key chose
  takes it too.** Two columns then hold the gradient while a key gives the
  order, and one column when the panel returns to its own order. A key then
  adds a colour and removes it again, which a person reads as a change of the
  data. The owner chose the design of `threshold_columns`, so a key of the
  sort never moves a colour.
- **The `min` and the `max` of a top panel reach each column that `ranges`
  names.** A range of 0 to 100 on the share of the processor then gives each
  count of bytes the colour of the top of the range. ADR 0188 names that fault
  for a threshold. An entry of `ranges` gives both ends, so such a column
  never needs the `min` and the `max` of the panel.
- **A column that `ranges` names keeps the levels of the gradient.** A level
  of 60 on the share of the processor then gives each count of bytes the last
  colour, the same fault.
- **No error for `min` and `max` on a table panel or a top panel with no
  gradient.** The fields then do nothing, with no message. A person can add
  the gradient later, so ADR 0205 left this open. No file of the repository
  states such a field, and ADR 0200 and ADR 0205 return an error for each
  other field that a kind ignores.
- **The error of the order of the numbers before the error of no gradient.**
  The person would correct the numbers and then meet the error of the
  gradient. The error of no gradient names the larger fault, as the error of
  a field on a row panel does in ADR 0205.
