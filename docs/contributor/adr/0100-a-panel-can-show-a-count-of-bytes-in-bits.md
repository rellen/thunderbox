# ADR 0100: A panel can show a count of bytes in bits

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | [ADR 0099](0099-a-target-can-state-an-input-unit-of-bits.md) |
| Code | `crates/thunderbox-core/src/input.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-core/src/frame.rs`, `crates/thunderbox-widgets/src/value.rs`, `crates/thunderbox-widgets/src/panel.rs`, `crates/thunderbox-widgets/src/timeseries.rs`, `crates/thunderbox-widgets/src/top.rs` |
| Tests | `a_format_in_bits_multiplies_the_count_of_bytes_by_8_and_writes_bit`, `a_format_in_bits_writes_one_letter_b_in_the_short_form`, `a_format_in_bits_keeps_the_sign_of_a_negative_number`, `a_format_in_bits_takes_the_next_letter_when_the_product_rounds_to_1000`, `a_format_in_bits_keeps_every_place_that_the_caller_asks_for`, `a_number_that_is_not_a_count_of_bytes_ignores_the_bits_field`, `the_panel_wins_over_the_column_for_the_bits_field_in_both_directions`, `format_for_fills_the_bits_field`, `text_ignores_the_bits_field_for_an_identifier`, `bounds_for_divides_the_limits_of_the_panel_by_8_when_the_panel_shows_bits`, `bounds_for_leaves_the_limits_of_the_column_in_bytes_when_the_panel_shows_bits`, `bounds_for_divides_the_limit_of_the_panel_only_for_a_count_of_bytes`, `color_for_compares_a_threshold_of_the_panel_with_the_number_in_bits`, `color_for_compares_a_threshold_of_the_column_with_the_number_in_bytes`, `from_panel_reads_the_bits_field`, `the_axis_of_a_panel_in_bits_ends_at_the_limit_that_the_panel_states_in_bits`, `the_bits_field_of_the_panel_reaches_every_column_of_bytes`, `the_panel_rounds_a_count_of_bytes_in_bits_to_fit_its_column`, `shorter_texts_keep_the_form_in_bits_of_the_format`, `from_toml_reads_the_bits_field_of_a_panel`, `validate_accepts_the_bits_field_for_a_count_of_bytes_and_for_no_unit`, `validate_returns_an_error_for_the_bits_field_on_a_unit_without_bytes`, `validate_accepts_the_bits_field_on_a_top_panel_of_any_unit`, `an_ordinary_configuration_writes_no_bits_key`, `a_bits_field_survives_a_round_trip_through_toml`, `a_panel_in_bits_writes_the_number_that_a_tool_reports_in_mbit_per_second` |
| Related | [ADR 0007](0007-the-settings-of-a-panel-win-over-the-column.md), [ADR 0086](0086-a-table-rounds-a-number-to-fit-its-column.md), [ADR 0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md) |

This record answers the question that ADR 0099 left open. It does not change
ADR 0099.

## Context

ADR 0099 ended with one question: can a panel show a count of bits, for example
`100Mbit/s`? The user answered four questions about it on 2026-11-30. These are
the questions and the answers:

1. Which field makes a panel show bits? The user chose a field `bits = true`.
   The column stays in bytes, and the panel multiplies by 8 when it writes a
   number. The field sits beside `scale` and `short`, and a data source column
   can state it too, as in ADR 0097.
2. Which scale does a count of bits use by default? The user chose IEC, as for
   bytes. There is one default for everything.
3. What does `short = true` write for bits? The user chose `12.3Mb/s`. One small
   letter `b` stays, so a reader can see that the text counts bits, and not bytes.
4. In which unit does a person write `min`, `max`, and the thresholds of a panel
   that shows bits? The user chose bits, as on the screen.

## Decision

1. The struct `Panel` gains the field `bits: Option<bool>`. The dashboard file
   writes it as `bits = true` or `bits = false`, and it leaves the field out
   when the panel states nothing. `FieldConfig` gains the same field, and it
   leaves the field out of its text when the field is `None`. `PanelOptions`
   gains the field `bits` and the method `bits_for`. The panel wins, then the
   column, then `false`. `NumberFormat` gains the field `bits: bool`, and
   `PanelOptions::format_for` fills it.
2. The field reaches a count of bytes alone: the unit `bytes` and the unit
   `bytes/s`. The unit `percent`, the unit `seconds`, a number with no unit,
   and an identifier (ADR 0083) ignore it, as they ignore `scale` and `short`.
3. A format with `bits: true` multiplies the number by 8. It then applies the
   rules of ADR 0097 to the product with no change. These rules stay:
   - the scale: IEC by default, and `scale = "si"` selects steps of 1000;
   - one automatic decimal place below 100 when the number has a letter;
   - the next letter when the rounded number reaches 1000;
   - the last letter `P` or `Pi`;
   - the sign of a negative number;
   - the field `decimals`.
4. The long form writes the letter of the scale, and then `bit`. The short form
   writes the letter of the scale, and then `b`. A rate adds `/s`. Each row of
   this table holds a column with the stated number of bytes:

   | bytes in the column | settings | text |
   |---|---|---|
   | 64 | `bits` | `512bit` |
   | 64 | `bits`, `short` | `512b` |
   | 12500000 (`bytes/s`) | `bits` | `95.4Mibit/s` |
   | 12500000 (`bytes/s`) | `bits`, `scale = "si"` | `100Mbit/s` |
   | 12500000 (`bytes/s`) | `bits`, `short` | `95.4Mib/s` |
   | 12500000 (`bytes/s`) | `bits`, `short`, `scale = "si"` | `100Mb/s` |

5. The shorter texts of a table panel and of a top panel (ADR 0086) use the same
   format. A cell in bits therefore also drops decimal places to fit.
6. The limits of the dashboard file use the unit that the screen shows. This
   rule holds for a column that the panel writes in bits:
   - `PanelOptions::limits_of_panel` returns the `min` and the `max` of the
     panel, and it divides each by 8. `bounds_for` and the chart of a time
     series both read it.
   - `color_for` compares a threshold of the panel with the number times 8.
   - A limit that a data source attaches to the column (`FieldConfig::min`,
     `max`, and `thresholds`) stays in the unit of the column, which is bytes.
   - The constant `BITS_IN_A_BYTE` of `thunderbox-core` holds the factor 8. The
     input unit, the format, and the limits all read it.
   - A limit counts bits only where the text shows bits. These columns show
     no bits: the unit `percent`, the unit `seconds`, an identifier, and a
     column with no unit. A limit of the panel stays as it is for them.
7. `Dashboard::validate` returns an error for a panel that states `bits` with
   the unit `percent` or `seconds`. The check stands in the loop of `scale` and
   `short`, and it has the same form: `panel "NAME" states the field bits, and
   its unit is UNIT. Only a count of bytes has a form in bits`. A panel that
   states no unit can state `bits`. A top panel can state it too, because the
   field reaches each column of bytes of that panel.
8. No dashboard of the repository changes. The built-in dashboard keeps bytes.
   No data source sets `FieldConfig::bits`.
9. `format_value(v, unit, decimals)` keeps its defaults: the IEC scale, the long
   form, and bytes.

## Consequences

- A link of 100 Mbit/s reads `95.4Mibit/s` by default, and `100Mbit/s` with
  `scale = "si"`. A reader who expects the network scale must state `scale`.
- A panel can hold two units. The `min`, the `max`, and the thresholds of the
  panel count bits, and the limits that a data source attaches to a column
  count bytes. A person who writes both kinds of limit must know the unit of each.
- The short form of bits, `Mb/s`, differs from the short form of megabytes,
  `M/s`, by one letter.
- The column, the runtime, and each data source stay in bytes. Only the text
  and the limits of a panel change.
- A later change to the factor needs one edit, in `BITS_IN_A_BYTE`.

## Measurements

The author removed each rule from the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one rule and the
tests that failed. A test of a doctest or of a file in `tests` is named by its
function.

| rule | rule taken out | the tests that failed |
|---|---|---|
| 3 | the format does not multiply by 8 | 9 tests and the doctest of `NumberFormat`: `a_format_in_bits_multiplies_the_count_of_bytes_by_8_and_writes_bit`, `a_format_in_bits_writes_one_letter_b_in_the_short_form`, `a_format_in_bits_keeps_the_sign_of_a_negative_number`, `a_format_in_bits_takes_the_next_letter_when_the_product_rounds_to_1000`, `a_format_in_bits_keeps_every_place_that_the_caller_asks_for`, `text_writes_a_count_of_bytes_in_bits_when_the_panel_asks`, `the_panel_rounds_a_count_of_bytes_in_bits_to_fit_its_column`, `shorter_texts_keep_the_form_in_bits_of_the_format`, `a_panel_in_bits_writes_the_number_that_a_tool_reports_in_mbit_per_second` |
| 4 | the long form writes `B` in place of `bit` | 6 tests, among them `a_format_in_bits_multiplies_the_count_of_bytes_by_8_and_writes_bit`, and the doctest of `NumberFormat` |
| 4 | the short form writes no letter in place of `b` | `a_format_in_bits_writes_one_letter_b_in_the_short_form`, `a_format_in_bits_keeps_the_sign_of_a_negative_number`, `the_panel_rounds_a_count_of_bytes_in_bits_to_fit_its_column`, `shorter_texts_keep_the_form_in_bits_of_the_format` |
| 1 | the column wins over the panel | `the_panel_wins_over_the_column_for_the_bits_field_in_both_directions`, `format_for_fills_the_bits_field` |
| 6 | `bounds_for` does not divide `min` and `max` of the panel | `bounds_for_divides_the_limits_of_the_panel_by_8_when_the_panel_shows_bits` |
| 6 | `color_for` does not multiply the value for a threshold of the panel | `color_for_compares_a_threshold_of_the_panel_with_the_number_in_bits` |
| 6 | `bounds_for` divides a limit of the column by 8 | `bounds_for_leaves_the_limits_of_the_column_in_bytes_when_the_panel_shows_bits` |
| 6 | `color_for` multiplies the value for a threshold of the column | `color_for_compares_a_threshold_of_the_column_with_the_number_in_bytes` |
| 7 | `validate` reads no `bits` field | `validate_returns_an_error_for_the_bits_field_on_a_unit_without_bytes` |
| 2 | `PanelOptions::text` writes an identifier as a number in bits | 10 tests, among them `text_ignores_the_bits_field_for_an_identifier` |
| 2 and 6 | `limits_of_panel` divides a limit for an identifier | `bounds_for_divides_the_limit_of_the_panel_only_for_a_count_of_bytes` |
| 6 | the chart of a time series does not divide the limit of the panel | `the_axis_of_a_panel_in_bits_ends_at_the_limit_that_the_panel_states_in_bits` |
| 2 | the top panel does not give `bits` to its other columns | `the_bits_field_of_the_panel_reaches_every_column_of_bytes` |

The first run of the rule "an identifier ignores the field", for the limits,
reported no failed test. The test
`bounds_for_divides_the_limit_of_the_panel_only_for_a_count_of_bytes` then
gained a panel with the unit `bytes` and an identifier column, and the row
above holds the result.

## Designs that the project rejected

- **The unit names `bits` and `bits/s`.** The field `unit` names a unit, and it
  never converts a number. These names would give it a second task. A panel
  would then hold a unit that no column holds.
- **Bits in the column.** The column would hold bits, and each data source would
  state them. That design reverses ADR 0099, and it ends the rule that every
  count of data is in bytes.
- **The SI scale as the default for bits.** A link of 100 Mbit/s would read
  `100Mbit/s` with no field. The user chose one default for everything, so bits
  take the IEC scale as bytes do.
- **The short form `12.3M/s`.** A reader cannot see in that text whether it
  counts bits or bytes. The user chose `12.3Mb/s`.
- **Limits in bytes.** A threshold would be 8 times less than the number on the
  screen. A person who reads `800Mbit/s` would write the bound 100000000.
