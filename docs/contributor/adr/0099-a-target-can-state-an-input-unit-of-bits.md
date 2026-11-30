# ADR 0099: A target can state an input unit of bits

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | [ADR 0098](0098-a-target-can-state-an-input-unit.md) |
| Code | `crates/thunderbox-core/src/input.rs`, `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-dashboard/src/query.rs` |
| Tests | `parse_reads_the_factor_of_each_input_unit`, `parse_reads_a_rate_with_the_suffix_s`, `parse_returns_none_for_a_text_that_no_rule_knows`, `a_rate_in_megabits_is_one_eighth_of_a_rate_in_megabytes`, `input_units_holds_twenty_texts_and_the_ten_bit_texts_come_last`, `validate_accepts_each_input_unit_with_and_without_the_suffix_s`, `validate_returns_an_error_that_lists_the_input_units`, `every_input_unit_multiplies_by_its_own_factor`, `a_target_that_states_a_rate_in_bits_gets_each_number_in_bytes_for_each_second`, `an_input_unit_that_no_rule_knows_gives_the_panel_an_error`, `a_panel_writes_the_number_of_a_tool_that_reports_mibit_in_bytes` |
| Related | [ADR 0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md) |

This record adds to ADR 0098. It does not supersede ADR 0098.

## Context

The user asked for bits as an input unit. The user wrote these words: `add
bits as an input unit`.

A network tool often reports a rate in bits for each second, for example
`Mbit/s`. ADR 0098 took the units of bytes alone. No text of the list
`INPUT_UNITS` reads such a number, so a person could not state the unit of that
tool.

## Decision

1. The list `INPUT_UNITS` gains ten texts after the ten that it holds, in this
   order: `bit`, `kbit`, `Kbit`, `Mbit`, `Gbit`, `Tbit`, `Kibit`, `Mibit`,
   `Gibit`, and `Tibit`. The list then holds twenty texts. Each text can end in
   `/s`.
2. One byte holds 8 bits. The factor of a bit unit is the number of bytes in
   one of that unit:

   | text | factor |
   |---|---|
   | `bit` | 0.125 |
   | `kbit`, `Kbit` | 125 |
   | `Mbit` | 125000 |
   | `Gbit` | 125000000 |
   | `Tbit` | 125000000000 |
   | `Kibit` | 128 |
   | `Mibit` | 131072 |
   | `Gibit` | 134217728 |
   | `Tibit` | 137438953472 |

3. The unit of the column after the conversion does not change. It is `bytes`,
   or `bytes/s` for a text that ends in `/s`. A panel therefore shows a count
   of bytes, on its scale, also for a number that arrived in bits. No panel
   shows bits.
4. The match stays exact. These texts stay unknown: `b`, `kb`, `Kb`, `Mb`,
   `Gb`, `Mbps`, `mbit`, `MBIT`, `bits`, `Bit`, `Pbit`, and `Pibit`.
5. Every other rule of ADR 0098 holds for a bit unit with no change. These
   rules stay:
   - the columns that the runtime skips;
   - a hole stays a hole;
   - the error for a column of `percent` or `seconds`;
   - the error for a panel of `percent` or `seconds`;
   - the error for a number that does not fit.
6. Both errors that list the known input units now list all twenty texts,
   because both join `INPUT_UNITS`. The code holds the list one time.

## Consequences

- A panel shows bytes for a number that arrived in bits. A rate of 100 Mbit/s
  reads `11.9MiB/s`.
- A person who wants the screen to read bits has no field for that.
- The two error texts grow by ten names.
- The factor of `bit` is 0.125. The type `f64` holds the factor of each bit
  text exactly, because 8 is a power of 2.

## Measurements

The author removed each rule from the code in turn, and ran
`nix develop -c cargo test --no-fail-fast`. Each row names one rule and the
tests that failed.

| rule | rule taken out | the tests that failed |
|---|---|---|
| 2 | the division by 8 for `Mbit` | `parse_reads_the_factor_of_each_input_unit`, `a_rate_in_megabits_is_one_eighth_of_a_rate_in_megabytes`, `a_target_that_states_a_rate_in_bits_gets_each_number_in_bytes_for_each_second`, `every_input_unit_multiplies_by_its_own_factor` |
| 1 | `parse` does not read `Gibit` | `validate_accepts_each_input_unit_with_and_without_the_suffix_s`, `parse_reads_a_rate_with_the_suffix_s`, `parse_reads_the_factor_of_each_input_unit`, `every_input_unit_multiplies_by_its_own_factor` |
| 1 | `INPUT_UNITS` does not hold `Tibit` | `validate_returns_an_error_that_lists_the_input_units`, `input_units_holds_twenty_texts_and_the_ten_bit_texts_come_last`, `an_input_unit_that_no_rule_knows_gives_the_panel_an_error` |
| 4 | `parse` accepts `Mb` as `Mbit` | `validate_returns_an_error_that_lists_the_input_units`, `parse_returns_none_for_a_text_that_no_rule_knows` |

## Designs that the project rejected

- **The short texts `b`, `kb`, and `Mb`.** They differ from `B`, `kB`, and `MB`
  by the case of one letter. A wrong case would then change a number by a
  factor of 8, and no error would show it.
- **The text `Mbps`.** It is a second form for one unit, and the suffix `/s`
  already states a rate.
- **A unit `bits/s` that a panel shows.** The request was an input unit. A
  second family of units for the screen is a separate decision.

## The question that remains

This record is Accepted. One question stays open. Can a panel show a count of
bits, for example `100Mbit/s`? The next design must state which field of a
panel chooses bits, and how that field meets the units of ADR 0097.
