# ADR 0128: The key `=` makes the time range half as wide, as the key `+` does

| field | value |
|---|---|
| Status | Accepted. [ADR 0190](0190-the-keys-minus-and-plus-move-the-width-of-the-time-range-along-a-list-of-steps.md) replaces the width that the keys `+` and `=` give. The key `=` still does what the key `+` does. |
| Recorded | 2026-12-01 |
| Source | new |
| Code | `crates/thunderbox-dashboard/src/time.rs` |
| Tests | `the_equals_key_makes_the_range_half_as_wide_as_the_plus_key_does`, `the_zero_key_returns_the_range_that_the_dashboard_states`, `a_key_that_changes_nothing_asks_for_no_range`, `each_key_of_the_time_range_moves_the_range`. ADR 0190 renamed `the_equals_key_makes_the_range_half_as_wide_as_the_plus_key_does` to `the_equals_key_makes_the_range_narrower_as_the_plus_key_does`. |
| Related | [ADR 0035](0035-the-program-binds-each-key-of-the-time-range.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md) |

## Context

ADR 0093 gives the time range seven keys. The key `-` makes the range twice as
wide, and the key `+` makes it half as wide. The keys `0` and `=` return the
range that the dashboard states.

On many keyboards, one key holds `=` and `+`. That key sends `=` when a person
does not hold the shift key, and it stands beside the key `-`. A person who
presses `-` and then the key beside it expects the opposite change. The key
returned the declared range in place of that change. The owner of the project
met this fault, and asked: "make = zoom in as + does".

## Decision

The function `time_key` gives the key `=` the work of the key `+`. Each of the
two keys makes the time range half as wide. The key `0` alone returns the range
that the dashboard states.

This record replaces one rule of ADR 0093: the work of the key `=`. Each other
rule of ADR 0093 holds as that record states it.

## Consequences

- A person makes the range wider and narrower with two keys that stand side by
  side, and neither key needs the shift key.
- One key returns the declared range, and no longer two keys. A person who
  learned `=` for that work must learn `0`.
- The key `=` follows each rule of the key `+`. It keeps the mode of the range,
  and it asks for nothing when the range is as narrow as the project permits.
- The status row names the keys as `-+ width` and `0 range`, as before. It never
  named the key `=`, so no screen changes and no picture changes.
- The example `full_embed.rs` calls `time_key`, so it takes the new rule with no
  change to its code.

## Measurements

- The two changed tests and the new test fail against the code of before. The
  command `cargo test -p thunderbox-dashboard --lib time::` reported 2 tests
  that failed and 44 that passed.
- With the key `=` back in the arm of the key `0`, the same tests fail again.

## Designs that the project rejected

- **The key `=` keeps its work, and the status row names it.** The row would
  state the fault, and it would not repair it. A person still presses the key
  beside `-` to reverse `-`.
- **The key `=` does both: it makes the range narrower, and a second press
  returns the declared range.** One key with two results is hard to learn, and
  the key `0` already returns the range.
