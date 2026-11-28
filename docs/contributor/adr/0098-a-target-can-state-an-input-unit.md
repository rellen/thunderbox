# ADR 0098: A target can state an input unit

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-28 |
| Source | new |
| Code | `crates/thunderbox-core/src/input.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-dashboard/src/query.rs` |
| Tests | `parse_reads_the_factor_of_each_input_unit`, `parse_reads_a_rate_with_the_suffix_s`, `parse_returns_none_for_a_text_that_no_rule_knows`, `from_toml_reads_the_input_unit_of_a_target`, `validate_accepts_each_input_unit_with_and_without_the_suffix_s`, `validate_returns_an_error_that_lists_the_input_units`, `a_target_that_states_an_input_unit_gets_each_number_in_bytes`, `a_target_that_states_a_rate_gets_each_number_in_bytes_for_each_second`, `every_input_unit_multiplies_by_its_own_factor`, `the_input_unit_skips_an_identifier_a_time_column_and_a_column_that_holds_no_number`, `the_input_unit_reaches_every_column_of_every_frame_of_its_target`, `the_input_unit_of_one_target_does_not_reach_another_target`, `a_target_that_states_no_input_unit_keeps_the_numbers_and_the_unit`, `a_column_that_holds_a_unit_of_its_own_gives_the_panel_an_error`, `an_identifier_that_holds_a_unit_gives_the_panel_no_error`, `an_input_unit_that_no_rule_knows_gives_the_panel_an_error`, `the_input_unit_and_the_pattern_of_the_legend_both_apply`, `validate_returns_an_error_for_an_input_unit_on_a_panel_of_percent_or_seconds`, `validate_accepts_an_input_unit_on_a_panel_of_bytes`, `a_number_that_does_not_fit_after_the_conversion_gives_the_panel_an_error`, `a_number_that_is_not_finite_before_the_conversion_stays_as_it_is`, `a_panel_writes_the_number_of_a_tool_that_reports_kib_on_the_iec_scale`, `the_panel_chooses_the_scale_and_the_short_form_of_the_converted_number`, `a_target_that_states_no_input_unit_leaves_the_number_as_it_was`, `a_target_that_states_a_rate_gives_the_panel_a_rate` |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0017](0017-the-dashboard-applies-the-pattern-of-a-legend.md), [ADR 0081](0081-the-runtime-returns-an-error-for-a-frame-of-two-lengths.md), [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md) |

## Context

The user asked for two changes that belong together. ADR 0097 records the first
one, the scale and the short form. This record states the second one. The
second change adds the input unit. That unit is the unit that the tool behind a
query reports. The user wrote these words, which this record keeps in a code span: `we need to be able
to set these units on a case by case basis, allowing normalisation of values
from whatever the tool reports into bytes, then let the scaling of the series
in whatever widget/chart etc decide`.

Tools report memory and rates in many units. Some tools report `KiB`, and other
tools report `MB/s`. The panels choose the letter of the scale from a count of
bytes. A panel that gets 1536 from a tool that counts `KiB` would write `1.5KiB`,
and the true number is `1.5MiB`.

The data source cannot know the unit in every case. A Prometheus server holds a
number and a name, and it holds no unit. The metric name can suggest the unit,
but no rule reads that suggestion. The person who writes the dashboard knows the
unit, so the dashboard must hold it.

## Decision

1. A target of a panel (`[[panel.target]]`, the type `Target` of
   `thunderbox-core`) holds the field `input`. The field states the unit that
   the tool behind the query reports. The runtime multiplies each number of the
   answer so that it holds bytes, or bytes for each second. It sets the unit of
   each converted column to `bytes`, or to `bytes/s`. The panels then choose
   the letter, as they do for any other column.
2. The field holds one of these texts: `B`; `kB` and `KB`, which are 1000;
   `MB`, `GB`, and `TB`, which are powers of 1000; `KiB`, `MiB`, `GiB`, and
   `TiB`, which are powers of 1024. Each text can end in `/s`, which states a
   rate. No other text is correct. `InputUnit::parse` in `input.rs` reads the
   text, and the list `INPUT_UNITS` holds the ten texts without the suffix.
   `Dashboard::validate` returns an error for another text. The error lists the
   known texts: `panel "NAME" states the input unit "TEXT". The known input
   units are B, kB, KB, MB, GB, TB, KiB, MiB, GiB, TiB, each with or without
   /s`.
3. The runtime applies the factor to every column of numbers of every frame of
   the target. `convert_input` in `crates/thunderbox-dashboard/src/query.rs`
   does that work. `run_panel` calls it on the answer of one target, in the
   place where it applies the legend pattern of the target. The factor of a
   target therefore never reaches the answer of another target. The function
   skips these columns:
   - an identifier (ADR 0083);
   - a time column;
   - a column of text;
   - a column of true and false values.

   A hole stays a hole.
4. The function returns the error of a panel for a column that already holds a
   unit. The text reads `The target states the input unit "TEXT", and the
   column "NAME" holds UNIT.` The error covers `percent` and `seconds`, which
   are never bytes. It also covers `bytes` and `bytes/s`. A data source that
   reports bytes needs no `input`, and a second factor would count the number
   twice. The function also returns an error for a text that no rule knows,
   because a program that embeds thunderbox can skip `Dashboard::validate`.
5. A data source that already reports bytes needs no `input`. No dashboard of
   the repository needs one. The reference page
   `docs/user/reference/numbers-and-units.md` holds one example with a
   Prometheus source, and the tests use a test source. The sources `sysinfo` and
   `testdata` state the unit of each column, so they cannot serve as an example.
6. `Dashboard::validate` returns an error for a panel that states the unit
   `percent` or the unit `seconds` when one of its targets states `input`. The
   text reads `panel "NAME" states the unit UNIT, and a target of it states
   the input unit "TEXT". An input unit gives a count of bytes`. The converted
   column would otherwise draw bytes as a share. The unit of a panel wins over
   the unit of a column (ADR 0007). A top panel has no exception here.
   Its unit describes the column that gives the order, and that column can be a
   converted column.
7. `convert_input` returns the error of a panel for a number that is finite
   before the factor and is not finite after it. The text reads `The target
   states the input unit "TEXT", and a number of the column "NAME" does not fit
   after the conversion.` The product passes the largest number of the type
   `f64` in that case. A panel would otherwise draw `no data` for a chart, and
   `—` in a table, with no sign of the cause. A number that is not finite before
   the factor stays as it is, because the data source gave that number.

## Consequences

- A dashboard that holds `input` converts the numbers before any panel reads
  them. The `unit`, the `scale`, and the `short` of a panel still follow ADR
  0007 and ADR 0097. The `min`, the `max`, and the thresholds of a panel
  compare with the number after the conversion, which holds bytes.
- The factor does not change the `min`, the `max`, and the thresholds that a
  data source attaches to a column. A data source that attaches such a hint and
  states no unit would need a change of its own. No data source of the
  repository does that.
- The factor of `KiB` is 1024, and the factor of `KB` is 1000. A tool that writes
  `KB` and means 1024 needs the text `KiB`. The two texts `kB` and `KB` both
  mean 1000, because tools write both forms.
- A number of type `f64` holds the product. The product keeps 53 bits, and no
  more. A panel that states no `decimals` writes about three digits, so the loss
  does not show. A panel that states many decimal places can show it.
- The error of a column that holds a unit names the column, so a person finds
  the target that holds a wrong `input`. The person removes the field.
- The converted columns hold the unit `bytes` or `bytes/s`, so the panel needs
  no `unit` field.

## Measurements

The author removed each rule from the code in turn, and ran
`cargo test --no-fail-fast`. Each row names one rule and the tests that failed.
A rule that no test reports would be a rule that the next change breaks.

| rule | rule taken out | the tests that failed |
|---|---|---|
| 9a | the runtime multiplies each number | `a_panel_writes_the_number_of_a_tool_that_reports_kib_on_the_iec_scale`, `a_target_that_states_a_rate_gives_the_panel_a_rate`, `a_target_that_states_a_rate_gets_each_number_in_bytes_for_each_second`, and 7 more (10 in all) |
| 9b | the runtime sets the unit of the column | `a_panel_writes_the_number_of_a_tool_that_reports_kib_on_the_iec_scale`, `a_target_that_states_a_rate_gives_the_panel_a_rate`, `a_target_that_states_a_rate_gets_each_number_in_bytes_for_each_second`, and 2 more (5 in all) |
| 9c | run_panel calls the conversion | `a_panel_writes_the_number_of_a_tool_that_reports_kib_on_the_iec_scale`, `a_target_that_states_a_rate_gives_the_panel_a_rate`, `a_column_that_holds_a_unit_of_its_own_gives_the_panel_an_error`, and 9 more (12 in all) |
| 9d | the writer leaves out an input that is not stated | No test fails. The toml writer leaves out a field that is `None`, so the mutation is equivalent. |
| 10a | the factor of `kB` and `KB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor`, `the_input_unit_and_the_pattern_of_the_legend_both_apply`, and 3 more (6 in all) |
| 10b | the factor of `MB` | `parse_reads_the_factor_of_each_input_unit`, `a_target_that_states_a_rate_gets_each_number_in_bytes_for_each_second`, `every_input_unit_multiplies_by_its_own_factor` |
| 10c | the factor of `GB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 10d | the factor of `TB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 10e | the factor of `KiB` | `parse_reads_the_factor_of_each_input_unit`, `a_target_that_states_an_input_unit_gets_each_number_in_bytes`, `every_input_unit_multiplies_by_its_own_factor`, and 1 more (4 in all) |
| 10f | the factor of `MiB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 10g | the factor of `GiB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 10h | the factor of `TiB` | `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 10i | the text `KB` is not known | `validate_accepts_each_input_unit_with_and_without_the_suffix_s`, `parse_reads_a_rate_with_the_suffix_s`, `parse_reads_the_factor_of_each_input_unit`, and 5 more (8 in all) |
| 10j | the suffix /s states a rate | `a_target_that_states_a_rate_gives_the_panel_a_rate`, `parse_reads_a_rate_with_the_suffix_s`, `a_target_that_states_a_rate_gets_each_number_in_bytes_for_each_second` |
| 10k | validate rejects a text that no rule knows | `validate_returns_an_error_that_lists_the_input_units` |
| 10l | the error of validate lists the forms | `validate_returns_an_error_that_lists_the_input_units` |
| 11a | the runtime skips a column that is not a series | `an_identifier_that_holds_a_unit_gives_the_panel_no_error`, `the_input_unit_skips_an_identifier_a_time_column_and_a_column_that_holds_no_number` |
| 11b | the runtime skips an identifier | `an_identifier_that_holds_a_unit_gives_the_panel_no_error`, `the_input_unit_skips_an_identifier_a_time_column_and_a_column_that_holds_no_number` |
| 11c | a column that holds a unit gives an error | `a_column_that_holds_a_unit_of_its_own_gives_the_panel_an_error` |
| 11d | the runtime returns an error for an unknown text | `an_input_unit_that_no_rule_knows_gives_the_panel_an_error` |
| 11e | the unit of one target stays with that target | `the_input_unit_of_one_target_does_not_reach_another_target` |
| 11f | a hole stays a hole | `a_target_that_states_an_input_unit_gets_each_number_in_bytes` |
| 13a | validate rejects an input unit on a panel of percent or seconds | `validate_returns_an_error_for_an_input_unit_on_a_panel_of_percent_or_seconds` |
| 13b | validate accepts an input unit on a panel of bytes | `validate_accepts_an_input_unit_on_a_panel_of_bytes` |
| 14a | a product that is not finite gives an error | `a_number_that_does_not_fit_after_the_conversion_gives_the_panel_an_error` |
| 14b | a number that is not finite before the factor stays | `a_number_that_is_not_finite_before_the_conversion_stays_as_it_is` |

Rule 12 holds documentation and an example. No mutation applies to it. The
rows 13 and 14 hold the decisions 6 and 7.

## Designs that the project rejected

- **A factor as a number, such as `multiply = 1024`.** A reader must calculate
  the unit from the factor, and a rate needs the same calculation. The reader of
  `multiply = 1048576` cannot tell whether the tool counts `MiB` or `MB` of a
  different scale. The text `MiB` states the unit, and the program holds the
  factor.
- **Let each data source convert.** The data source prometheus cannot know the
  unit of a metric. It holds a number and a name. Each data source would also
  need the same list of units and the same rule, so the rule would live in
  every crate. The runtime applies the rule one time, for every data source,
  in the place where it applies the legend pattern.
