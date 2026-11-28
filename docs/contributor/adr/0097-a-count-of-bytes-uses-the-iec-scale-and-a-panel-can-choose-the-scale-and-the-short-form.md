# ADR 0097: A count of bytes uses the IEC scale, and a panel can choose the scale and the short form

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-27 |
| Source | new |
| Code | `crates/thunderbox-core/src/scale.rs`, `crates/thunderbox-core/src/frame.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-widgets/src/value.rs`, `crates/thunderbox-widgets/src/panel.rs`, `crates/thunderbox-widgets/src/table.rs`, `crates/thunderbox-widgets/src/top.rs`, `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-source-sysinfo/src/process.rs`, `crates/thunderbox-source-testdata/src/lib.rs`, `crates/thunderbox/src/default.toml` |
| Tests | `the_default_scale_is_the_iec_scale`, `a_scale_reads_and_writes_a_lowercase_name`, `a_scale_and_a_short_form_survive_a_round_trip_through_toml`, `from_toml_reads_the_scale_and_the_short_form_of_a_panel`, `validate_accepts_a_scale_and_a_short_form_for_a_count_of_bytes`, `validate_returns_an_error_for_a_scale_or_a_short_form_on_a_unit_without_bytes`, `the_iec_scale_counts_in_steps_of_1024`, `the_iec_scale_keeps_three_digits_in_the_whole_part`, `the_si_scale_counts_in_steps_of_1000`, `the_short_form_leaves_out_the_letter_b`, `a_rate_of_bytes_keeps_its_suffix_in_both_forms`, `a_number_that_is_not_a_count_of_bytes_ignores_the_scale_and_the_short_form`, `the_default_format_is_the_iec_scale_and_the_long_form`, `the_panel_wins_over_the_column_for_the_scale_and_the_short_form`, `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, `format_for_resolves_the_four_fields`, `from_panel_reads_the_scale_and_the_short_form`, `text_ignores_the_scale_and_the_short_form_for_an_identifier`, `the_labels_follow_the_scale_and_the_short_form_of_the_first_column`, `the_scale_and_the_short_form_of_the_panel_reach_every_column`, `shorter_texts_keep_the_scale_and_the_short_form_of_the_format`, `the_panel_drops_decimal_places_of_a_count_of_bytes_in_the_short_form`, `every_column_holds_one_value_for_each_process`, `processes_returns_the_columns_of_the_sysinfo_list`, `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states`, `only_the_panel_of_the_network_states_the_short_form_of_a_count_of_bytes` |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0080](0080-a-dashboard-states-a-refresh-above-0-and-a-known-unit.md), [ADR 0083](0083-a-column-can-hold-identifiers.md), [ADR 0086](0086-a-table-rounds-a-number-to-fit-its-column.md), [ADR 0087](0087-a-column-can-take-a-fixed-width-and-the-other-columns-share-the-rest.md), [ADR 0088](0088-the-process-list-names-its-memory-column-memb-and-states-no-unit.md) |

## Context

The user asked for three changes. A person must set the unit of a count of
bytes case by case. The panel or the chart must choose the scale. The IEC scale
must be the default, and its short form must use `Ki` and `Mi`, so the width of
a column must grow. The user wrote these words, which this record keeps in a
code span: `we need to be able to set these units on a case by case basis,
allowing normalisation of values from whatever the tool reports into bytes,
then let the scaling of the series in whatever widget/chart etc decide - my
preference is to default to IEC - and yes, short form of IEC should be Ki, Mi,
etc, so widths need to be adjusted`.

Two terms. The SI scale counts in steps of 1000, with the letters `K`, `M`, `G`,
`T`, and `P`. The IEC scale counts in steps of 1024, with the letters `Ki`, `Mi`,
`Gi`, `Ti`, and `Pi`.

Before this record, a count of bytes used the SI scale only. Tools report
memory with a scale of 1024. The program `top` shows 1.0G for a process that
holds 1073741824 bytes, and thunderbox showed 1.1G for the same number. A
reader who compares the two numbers saw a difference that no process caused.

The letters of the IEC scale hold two characters. The memory column `MemB` of
ADR 0088 held 4 cells, and `855Mi` needs 5.

This record is the first part of a request that has two parts. The second part
lets a target state the unit that its query reports, so that the runtime can
convert the numbers into bytes. A later record states that part.

## Decision

1. `thunderbox-core` holds `Scale`, an enum with the variants `Iec` and `Si`.
   The file writes each variant in lower case, as `iec` and `si`. The default
   is `Iec`.
2. The scale applies to a count of bytes: the units `bytes` and `bytes/s`. A
   number with no unit keeps the SI scale. A unit that no rule knows also keeps
   it, because a count of things has no scale of 1024. The units `percent`
   and `seconds` have no scale.
3. A count of bytes has two forms. The long form writes the letter of the scale
   and then `B`, as in `512B`, `1.5KiB`, and `12.3MiB/s`. The short form writes
   the letter of the scale alone, as in `512`, `1.5Ki`, and `12.3Mi/s`. The long
   form is the default.
4. The rules of the number stay for both scales:
   - the number has one automatic decimal place when it is under 100 and it has
     a letter;
   - the number takes the next letter when it reaches 1000 after the round. The
     whole part holds three digits at most on the IEC scale as well, so 1010 `KiB`
     reads `1MiB`;
   - the letter `P` and the letter `Pi` are the last letters;
   - a negative number keeps its sign;
   - the field `decimals` keeps every place that a caller asks for.
5. The values come from the sources that ADR 0007 names. The panel wins, then
   the column, then the default:
   - `FieldConfig` holds `scale: Option<Scale>` and `short: Option<bool>`. The
     serialiser leaves out a field that is `None`;
   - a panel of the dashboard file holds the fields `scale` and `short`, which
     are `Option` values. `PanelOptions` holds both;
   - `Dashboard::validate` returns an error when a panel that is not a top
     panel states `scale` or `short` and its unit is `percent` or `seconds`.
     The text reads `panel "NAME" states the field scale, and its unit is
     UNIT. Only a count of bytes has a scale`. The text for `short` ends with
     `has a short form`. A panel that states no unit can state both fields,
     because its columns can hold bytes. A top panel can state both fields
     with any unit, because its unit describes one column and the two fields
     reach every other column;
   - an identifier ignores all of this, as it ignores the unit (ADR 0083).
6. `NumberFormat` in `value.rs` holds the four values that write a number: the
   unit, the decimal places, the scale, and the form. `NumberFormat::text`
   writes the number. `format_value(v, unit, decimals)` stays, and it uses the
   defaults, which are the IEC scale and the long form.
   `PanelOptions::format_for` is the one place that resolves the panel, the
   column, and the default. The stat panel, the gauge panel, the bar gauge
   panel, the chart axis, the table panel, and the top panel all call it. The
   shorter texts of ADR 0086 use the same format.
7. The data sources and the built-in dashboard change in this way:
   - the memory column of the process list of `sysinfo` keeps the header
     `MemB`. It takes the unit `bytes` again, with `short: Some(true)`, and the
     width 5. The columns `pid` and `cpu` keep their widths. `testdata` writes
     the same shape;
   - the panel `network` of the built-in dashboard states `short = true`, so
     its labels read `12.3Mi/s`. No other panel of that dashboard changes its
     fields.

## Consequences

- ADR 0088 does not hold for the unit of `MemB` and for its width. These parts
  of ADR 0088 still hold:
  - the header is `MemB`, and the values stay bytes;
  - `pid` is an identifier with the width 6, and `cpu` has the unit `percent`
    and the width 4;
  - `testdata` writes the `processes` frame in the shape of `sysinfo`;
  - a field `sort = "memory"` returns the error `No column of numbers shows the
    header "memory".`;
  - the unit and the decimal places of a top panel describe the column that
    gives the order. The threshold of a top panel still compares bytes.
- A top panel applies `scale` and `short` to every column, and not to the column
  that gives the order alone. Only a column of bytes reads them, and a column of
  another unit ignores them. A person who writes `scale = "si"` on a top panel
  that sorts by `cpu` then changes the memory column as well.
- A chart reads the scale and the form from the column of its first series. It
  does so when the panel states none, as it reads the unit.
- A number on the IEC scale can be under 1 after the step. The number 1010 `KiB`
  divides to 0.986 `MiB`, which rounds to `1MiB`. A panel that states
  `decimals = 2` writes `0.99MiB` for the same count. Both texts are correct.
- Each expected text of a test, of a doctest, and of a page that showed a
  count of bytes now uses the IEC scale. A test about the SI scale states
  `Scale::Si`.
- A reader who prefers the SI scale writes `scale = "si"` on the panel, or a
  data source attaches `scale: Some(Scale::Si)` to its column.
- The letter `B` leaves the short form, so a number that has no letter holds no
  unit. The header of the column or the title of the panel must name the unit.

## Measurements

The author took each rule out of the code in turn, and ran
`cargo test --no-fail-fast`. Each row names one rule and the tests that
failed. A rule that no test reports would be a rule that the next change breaks.

| rule | rule taken out | the tests that failed |
|---|---|---|
| 1 | default scale is IEC | `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `a_panel_and_a_column_that_state_nothing_take_the_iec_scale_and_the_long_form`, and 11 more (14 in all) |
| 2 | a number with no unit keeps the SI scale | `the_panel_draws_a_number_that_fills_the_tile_exactly`, `shorter_texts_round_with_the_format_and_never_cut_a_digit`, `the_panel_drops_decimal_places_of_a_number_that_does_not_fit_its_column`, and 14 more (17 in all) |
| 3a | the short form leaves out B | `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, `the_panel_can_state_one_field_and_leave_the_other_to_the_column`, `shorter_texts_keep_the_scale_and_the_short_form_of_the_format`, and 7 more (10 in all) |
| 3b | the long form is the default | `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `a_panel_and_a_column_that_state_nothing_take_the_iec_scale_and_the_long_form`, and 3 more (6 in all) |
| 4a | the next letter at 1000 on both scales | No test fails. The step at 1000 and the carry after the round give the same text for each number from 1000 to 1023. The mutation is equivalent. |
| 4b | the carry after the round | `shorter_texts_round_with_the_format_and_never_cut_a_digit`, `the_panel_takes_the_next_letter_when_a_rounded_number_reaches_1000`, `format_value_takes_the_next_letter_when_the_rounded_number_reaches_1000`, and 1 more (4 in all) |
| 4c | the sign of a negative number | `format_value_keeps_the_sign_of_a_negative_number`, `format_value_takes_the_next_letter_when_the_rounded_number_reaches_1000`, `the_short_form_leaves_out_the_letter_b` |
| 4d | every place that decimals asks for | `a_panel_and_a_column_that_state_nothing_take_the_iec_scale_and_the_long_form`, `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, `the_panel_can_state_one_field_and_leave_the_other_to_the_column`, and 12 more (15 in all) |
| 4e | one automatic decimal below 100 | `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, and 14 more (17 in all) |
| 4f | the carry reads the rounded number with stated decimals | `format_value_keeps_the_letter_of_a_number_that_rounds_below_1000` |
| 5a | the column gives the scale | `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, `the_labels_follow_the_scale_and_the_short_form_of_the_first_column` |
| 5b | the column gives the short form | `format_for_resolves_the_four_fields`, `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, `the_panel_can_state_one_field_and_leave_the_other_to_the_column`, and 2 more (5 in all) |
| 5c | the panel wins over the column for the scale | `the_panel_wins_over_the_column_for_the_scale_and_the_short_form`, `the_labels_follow_the_scale_and_the_short_form_of_the_first_column` |
| 5d | the panel reads scale from the file | `from_panel_reads_the_scale_and_the_short_form` |
| 5e | the panel reads short from the file | `from_panel_reads_the_scale_and_the_short_form` |
| 5f | validate rejects a scale on percent or seconds | `validate_returns_an_error_for_a_scale_or_a_short_form_on_a_unit_without_bytes` |
| 5g | validate rejects a short form on percent or seconds | `validate_returns_an_error_for_a_scale_or_a_short_form_on_a_unit_without_bytes` |
| 5h | validate accepts a panel with no unit | `validate_accepts_a_scale_and_a_short_form_for_a_count_of_bytes` |
| 5i | an identifier ignores the scale | `a_table_panel_and_a_top_panel_of_a_dashboard_keep_the_columns_that_the_dashboard_names_at_the_left`, `text_applies_the_decimals_of_the_column_to_an_identifier_and_not_those_of_the_panel`, `text_ignores_the_scale_and_the_short_form_for_an_identifier`, and 6 more (9 in all) |
| 5j | validate accepts the fields on a top panel of any unit | `validate_accepts_a_scale_and_a_short_form_on_a_top_panel_of_any_unit` |
| 6a | the chart axis reads the config of the first series | `the_labels_follow_the_scale_and_the_short_form_of_the_first_column` |
| 6f | the width of the labels that a stack measures follows the scale and the form | `the_measured_label_width_follows_the_short_form_of_the_panel` |
| 6b | the shorter texts of a table keep the scale and the form | `shorter_texts_keep_the_scale_and_the_short_form_of_the_format` |
| 6c | the top panel gives the scale to every column | `the_scale_and_the_short_form_of_the_panel_reach_every_column` |
| 6d | PanelOptions::text uses the format | `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_panel_writes_a_count_of_bytes_with_the_scale_and_the_form_that_the_caller_states`, `the_column_serves_a_panel_that_states_no_scale_and_no_short_form`, and 4 more (7 in all) |
| 6e | a table cell uses the format | No test failed at first. The test `the_panel_drops_decimal_places_of_a_count_of_bytes_in_the_short_form` now fails. |
| 7a | sysinfo MemB states the unit bytes | `every_column_holds_one_value_for_each_process` |
| 7b | sysinfo MemB states the short form | `every_column_holds_one_value_for_each_process` |
| 7c | sysinfo MemB takes 5 cells | `the_columns_state_the_widths_of_the_process_list` |
| 7d | testdata MemB states the unit bytes | `processes_returns_the_columns_of_the_sysinfo_list` |
| 7e | testdata MemB states the short form | `processes_returns_the_columns_of_the_sysinfo_list` |
| 7f | testdata MemB takes 5 cells | `a_top_panel_gives_the_columns_of_the_process_list_the_widths_that_the_data_source_states`, `processes_returns_the_columns_of_the_sysinfo_list` |
| 7g | the built-in dashboard states short on network | `only_the_panel_of_the_network_states_the_short_form_of_a_count_of_bytes` |

## Designs that the project rejected

- **Keep the SI scale as the default.** A reader compares the numbers of
  thunderbox with the numbers of `top`, and `top` counts in steps of 1024. The
  SI scale shows 1.1G where `top` shows 1.0G. The user asked for the IEC scale
  as the default.
- **Use the step of 1024 with the letters `K`, `M`, and `G`.** A letter would
  then mean two things: 1000 on the SI scale, and 1024 here. A reader could not
  tell from the text which count the panel wrote. The letters `Ki`, `Mi`, and
  `Gi` state the scale in the text.
- **Name each combination as a unit, such as `bytes-si-short`.** One text would
  then hold three values: the unit, the scale, and the form. The list `UNITS`
  would hold eight names for two units, and every new field would double it.
  Separate fields keep each value in one place and let the rule of ADR 0007
  apply to each one.
