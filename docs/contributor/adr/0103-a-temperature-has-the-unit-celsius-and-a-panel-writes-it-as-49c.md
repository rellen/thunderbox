# ADR 0103: A temperature has the unit celsius, and a panel writes it as 49°C

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-widgets/src/value.rs` |
| Tests | `format_value_writes_a_temperature_as_a_number_and_the_degree_sign_and_c`, `validate_accepts_each_unit_of_the_list`, `validate_returns_an_error_that_names_a_unit_that_no_rule_knows`, `validate_returns_an_error_for_an_input_unit_on_a_panel_of_celsius`, `validate_returns_an_error_for_a_scale_or_a_short_form_on_a_unit_without_bytes`, `validate_returns_an_error_for_the_bits_field_on_a_unit_without_bytes`, `a_column_that_holds_a_unit_of_its_own_gives_the_panel_an_error`, `a_number_that_is_not_a_count_of_bytes_ignores_the_scale_and_the_short_form`, `a_number_that_is_not_a_count_of_bytes_ignores_the_bits_field` |
| Related | [ADR 0080](0080-a-dashboard-states-a-refresh-above-0-and-a-known-unit.md), [ADR 0097](0097-a-count-of-bytes-uses-the-iec-scale-and-a-panel-can-choose-the-scale-and-the-short-form.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md), [ADR 0100](0100-a-panel-can-show-a-count-of-bytes-in-bits.md) |

## Context

The user asked for a grid that shows the temperature of each core. A cell of
that grid shows a number such as `49°C`. No unit of the project writes a
temperature. A panel would write `49` with no sign of the unit. It could also
write `49K` with the letter of the SI scale.

## Decision

1. `UNITS` of `thunderbox-core` holds the name `celsius`. A panel that states
   `unit = "celsius"` passes `Dashboard::validate`.
2. `NumberFormat::text` writes a number of that unit as the number, the degree
   sign U+00B0, and the letter `C`. It writes no space. The number takes 0
   decimal places by default, and it takes the places of `decimals` when the
   panel states them. Examples: `49°C`, `-4°C`, and `48.6°C` with
   `decimals = 1`. The unit has no letter of a scale.
3. The unit `celsius` follows the rules of `percent` and `seconds`:
   - A panel that states `scale`, `short`, or `bits` with this unit gets an
     error at load time. The check reads the list of the two units that are a
     count of bytes, so it needed no new code.
   - A panel of this unit that holds a target with `input` gets an error. The
     check lists the three units.
   - A target that states `input` gets an error for a column that holds this
     unit. The check reads any unit that a column holds.

## Consequences

- A data source that reports a temperature sets the unit `celsius` on the
  column. A panel of the project then writes the sign of the degree.
- The unit does not convert a number. A data source that reports kelvin or
  degrees Fahrenheit must convert the number first.
- The error that lists the known units now lists five names.
- The picture `docs/media/wrong_unit.gif` showed the old list of four names. A
  later change recorded that scene again, and the picture now shows five names.

## Designs that the project rejected

- **The text `49C`.** A reader can take the letter for another unit, for
  example a coulomb or a count.
- **The text `49degC`.** It needs 2 more cells in each cell of a grid than the
  form `49°C` needs.
- **A unit `fahrenheit` with a conversion.** Nobody asked for it, and a
  conversion needs a rule for the choice of the scale.
