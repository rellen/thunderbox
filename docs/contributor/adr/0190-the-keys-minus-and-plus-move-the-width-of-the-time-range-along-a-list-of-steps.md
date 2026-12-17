# ADR 0190: The keys `-` and `+` move the width of the time range along a list of steps

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-18 |
| Source | A request of the owner of the project, on 2026-12-18, and the answers of the owner to four questions on the same day. |
| Code | `crates/thunderbox-core/src/range_steps.rs`, the field `range_steps` and `Dashboard::range_steps_in_effect` in `crates/thunderbox-core/src/dashboard.rs`, `duration_text` in `crates/thunderbox-core/src/time.rs`, `time_key` in `crates/thunderbox-dashboard/src/time.rs`, `apply_key` and `HELP` in `crates/thunderbox/src/main.rs`, `crates/thunderbox/src/default.toml`, and `crates/thunderbox-dashboard/examples/full_embed.rs` |
| Tests | The tests of `crates/thunderbox-core/src/range_steps.rs`, of `crates/thunderbox-core/src/range_steps_tests.rs`, and of `crates/thunderbox/src/range_steps_tests.rs`. The tests `the_minus_key_makes_the_range_as_wide_as_the_next_step`, `the_plus_key_makes_the_range_as_narrow_as_the_step_before`, `the_equals_key_makes_the_range_narrower_as_the_plus_key_does`, `a_width_between_two_steps_goes_to_the_next_step_in_the_direction_of_the_key`, `past_the_ends_of_the_steps_the_keys_double_and_halve_the_width`, `many_presses_pass_each_step_in_order`, `the_keys_follow_the_powers_of_two`, `the_keys_follow_a_list_that_the_dashboard_states`, `a_step_keeps_a_held_range_held_and_holds_its_later_end_still`, and `the_minus_and_plus_keys_keep_a_range_that_follows_the_clock_behind` of `crates/thunderbox-dashboard/src/time.rs`. The tests `each_key_of_the_time_range_moves_the_range`, `the_label_names_the_range_after_each_key_that_moves_or_scales_it`, and `the_help_text_lists_every_key_of_the_time_range` of `crates/thunderbox/src/main.rs`. The file `docs/contributor/mutants/0190-the-steps-of-the-range.toml` holds one mutant for each rule. |
| Related | [ADR 0035](0035-the-program-binds-each-key-of-the-time-range.md), [ADR 0074](0074-validate-checks-the-time-range.md), [ADR 0076](0076-a-key-that-would-pass-the-limit-leaves-the-range-as-it-was.md), [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md), [ADR 0128](0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md), [ADR 0137](0137-a-dashboard-can-show-its-clock-times-in-local-time.md) |

## Context

Before this record, the key `-` made the time range twice as wide, and the keys
`+` and `=` made it half as wide. The keys acted on any width, between 1 second
and 3650 days. [ADR 0093](0093-a-person-can-follow-the-clock-behind-the-present.md)
states that rule as "A scale is a factor of two".
[ADR 0128](0128-the-key-equals-makes-the-time-range-half-as-wide-as-the-key-plus-does.md)
gives the key `=` the rule of the key `+`.

A factor of two gives widths that a person does not use. The built-in dashboard
starts at 2 minutes, so the key `-` gave 4 minutes, 8 minutes, and 16 minutes.
The key `+` from 5 minutes gave 150 seconds.

The owner of the project wrote these words:

```text
make a change to use fixed time ranges (for +/-) by default with opt-in
override to powers of 2 min, or a statically defined sequence - the default
sequence should be 1 min, 2 min, 5 min, 10 min, 15min, 20 min, 30min, 60 min,
2h, 4hr, 6hr, 8hr, 12hr, 1day, 2 day, 3 day, 5 day, 7 day
```

The owner then answered four questions:

1. One top-level field of the dashboard file chooses the steps. It takes no
   value, a name for the default steps, a name for the powers of two, or a
   list of widths. No option of the command line and no variable of the
   environment change it.
2. A width that is not a step goes to the next step. From 3 minutes, the key
   `-` goes to 5 minutes, and the key `+` goes to 2 minutes.
3. Past the ends, the keys double and halve the width, as before. From 14
   days, the key `+` goes to 7 days. From 30 seconds, the key `-` goes to 1
   minute.
4. The powers of two are 1 minute times 2 to the power n, up to the widest
   such width that is not wider than 3650 days.

## Decision

1. **The type.** `RangeSteps` of `crates/thunderbox-core/src/range_steps.rs`
   holds the steps. It has three values: `Default`, `PowersOfTwo`, and
   `List`, which holds the widths in milliseconds. `RangeSteps::widths`
   returns the widths from the narrowest to the widest.
2. **The default steps.** `DEFAULT_RANGE_STEPS` holds the 18 widths of the
   owner: 1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 2d, 3d,
   5d, and 7d.
3. **The powers of two.** The steps are 1 minute, and each step is two times
   the step before it. The last step is 2 to the power 22 minutes, which is
   4194304 minutes or about 2913 days. The next power is wider than 3650 days.
   The list holds 23 steps.
4. **The rule of the key `-`.** `RangeSteps::wider` returns the narrowest step
   that is wider than the width now. A width at the widest step or wider has no
   such step, and the method then returns two times the width.
5. **The rule of the keys `+` and `=`.** `RangeSteps::narrower` returns the
   widest step that is narrower than the width now. A width at the narrowest
   step or narrower has no such step, and the method then returns half of the
   width. A width past an end is therefore not a step, and the key in the
   other direction goes to the step at that end. From 28 days, the key `+`
   goes to 7 days, and not to 14 days.
6. **The rules that stay.** `time_key` passes the width of a step to
   `TimeRange::with_span_ms`, as before. That method keeps the width between 1
   second and 3650 days, holds the later end still, and keeps the mode of the
   range. `time_key` still returns `None` when the new range is the range of
   now. The key `=` still does what the key `+` does.
7. **The field.** The top-level field `range_steps` of the dashboard file
   takes the name `"default"` or the name `"powers_of_two"`. It also takes a
   list of durations in the form of the table `[time]`, such as
   `["1m", "5m", "1h"]`.
   A dashboard with no field takes the default steps.
   `Dashboard::range_steps_in_effect` returns the steps that apply.
8. **The checks of a name.** The reader of the file returns an error for an
   unknown name, and the error names both names. It returns an error for a
   duration that it cannot read, with the text of every other duration. These
   errors are faults of the first step, the TOML text.
9. **The checks of a list.** `RangeSteps::check` returns an error for each of
   these faults, and `Dashboard::validate` writes the error after the words
   `The field range_steps is wrong.`:
   - an empty list: `The list holds no width. The list must hold one width or
     more.`;
   - a width below 1 second, also a width of 0: `The width WIDTH is narrower
     than 1 second. Each width must be 1 second or more.`;
   - a width above 3650 days: `The width WIDTH is wider than 3650 days. Each
     width must be 3650 days or less.`;
   - two equal widths: `The width WIDTH appears two times. Each width must
     appear one time only.`;
   - a width after a wider width: `The width WIDTH follows the width BEFORE.
     The widths must go from the narrowest to the widest.`

   The text `WIDTH` is the width in the largest unit that divides it exactly.
   A list that holds `"60m"` and `"1h"` therefore names `1h` two times.
10. **The round trip.** The writer writes the field as the file stated it: a
    name as that name, and a list as a list. Each width of a list takes the
    largest unit that divides it exactly, so `"60m"` writes `"1h"` and `"7d"`
    writes `"1w"`. A dashboard with no field writes no field. The type
    `Option<RangeSteps>` holds that difference, so a file that states
    `"default"` keeps the field.
11. **The function `time_key`.** The function takes the steps as a new
    parameter, after the range of the dashboard. The program passes
    `Dashboard::range_steps_in_effect`. The example `full_embed.rs` and the
    tutorial "Put a dashboard inside your program" do the same. A program that
    holds a dashboard therefore follows the steps of that dashboard.
12. **The built-in dashboard.** `crates/thunderbox/src/default.toml` states
    `range_steps = "default"`, with a comment that names the other values. The
    line changes nothing, because the default is the same steps. A person
    copies that file to start a dashboard of their own, and the line shows the
    field there.
13. **The help text.** `HELP` names the steps in the sentence of each key:
    - the key `-`: `Make the time range wider, to the next step.`
    - the keys `+` and `=`: `Make the time range narrower, to the step before.`

    A section `Steps` names the default steps, the rule past each end, and the
    field `range_steps`.

This record replaces one rule of ADR 0093: "A scale is a factor of two". Each
other rule of ADR 0093 holds. This record also replaces the width that the keys
`+` and `=` give in ADR 0128. The rule that the key `=` does what the key `+`
does holds.

## Consequences

- The keys of the built-in dashboard give the widths 2m, 5m, 10m, 15m, 20m,
  30m, 1h, and so on. Before this record they gave 2m, 4m, 8m, 16m, and so on.
- The key `+` from the declared range of 5 minutes gives 2 minutes, and not 150
  seconds.
- From the narrowest width, the key `-` needs one press to reach 1 minute. From
  the widest width, the key `+` needs one press to reach the widest step.
- The picture `docs/media/demo.gif` changes. The scene `app` presses `-` from 2
  minutes, so the title bar now reads `now-5m to now` and not `now-4m to now`.
  The held window after the key `Left` is 5 minutes wide.
- The picture `docs/media/help.gif` changes, because the help text holds 8 more
  lines. The scene `help` holds 103 rows.
- The new scene `range_steps` records a dashboard that states five steps. Its
  picture `docs/media/range_steps.gif` shows each step in the title bar, and the
  double and the half past each end. The how-to guide "Choose the steps of the
  keys - and +" shows it.
- The scene `full_embed` presses no key of the width, and the text of its
  example does not change. Its picture stays.
- `time_key` takes one more parameter. A program that calls it must pass the
  steps. The version of each crate is `0.0.0`, and the project holds no promise
  of a stable API.
- This record renamed three tests that older records name.
  `the_minus_key_makes_the_range_twice_as_wide` is now
  `the_minus_key_makes_the_range_as_wide_as_the_next_step`.
  `the_plus_key_makes_the_range_half_as_wide` is now
  `the_plus_key_makes_the_range_as_narrow_as_the_step_before`.
  `the_equals_key_makes_the_range_half_as_wide_as_the_plus_key_does` is now
  `the_equals_key_makes_the_range_narrower_as_the_plus_key_does`.
- The title bar writes a width of 7 days as `now-1w`, because
  `RelativeTime` writes the largest unit that divides the offset exactly. That
  rule is older than this record.

## Measurements

- The command `python3 scripts/mutate.py docs/contributor/mutants/0190-the-steps-of-the-range.toml`
  ran 19 mutants on 2026-12-18. The result of each mutant was caught. Each
  mutant took 222 to 372 seconds.
- The scene `range_steps` drew these texts in its title bar, in this order:
  `now-5m`, `now-15m`, `now-1h`, `now-1d`, `now-2d`, `now-1d`, `now-1h`,
  `now-15m`, `now-5m`, `now-1m`, and `now-30s`.
- The scene `app` drew `now-5m to now` after the key `-`.
- The pictures hold 184435 bytes for `demo.gif`, 41013 bytes for `help.gif`,
  and 67889 bytes for `range_steps.gif`. Each is under the limit of 250000
  bytes of [ADR 0130](0130-a-picture-stays-under-250-kilobytes.md).

## Designs that the project rejected

- **An option of the command line, or a variable of the environment.** The
  owner chose a field of the dashboard file alone. The steps belong to the
  dashboard, as its time range does. A person who shows two dashboards then
  gets the steps of each dashboard, and the file states them for a reader.
- **Wrap around at the ends.** The key `-` at the widest step would go to the
  narrowest step. With the default steps, one press of the wrong key would then
  make the width 10080 times narrower. Every panel would also start a new set
  of queries. A person who holds the key down would pass the whole list again
  and again.
- **Stop at the ends.** The key `-` at the widest step of the default list
  would do nothing. A person could then not reach a width of 14 days or of 30
  days with the keys, and the default list ends at 7 days. The limits of 1
  second and 3650 days already stop the keys, so the project keeps one kind of
  stop.
- **Go back along the doubled widths.** From 28 days, the key `+` could go to
  14 days, the width before the last press. The owner chose rule 2 for every
  width that is not a step: the key goes to the next step. The rule needs no
  memory of the presses before, so `time_key` stays a function of the range and
  the steps alone.
- **Sort the list.** The reader could put a list in order by itself. A list out
  of order is often a mistake, such as `"1h"` for `"1m"`. The error names
  the two widths, and the file then states each step in the order that the
  keys reach it.
- **Merge equal widths.** The reader could drop the second of two equal widths.
  Two equal widths are a fault of the same kind as a list out of order, so the
  reader returns an error.
- **Keep the texts of the list.** The type could keep each text as the file
  wrote it, so `"60m"` writes `"60m"` again. A program that builds a dashboard
  would then state texts in place of numbers, and each key press would read
  the texts again. The type keeps milliseconds, as the table `[time]` does.
- **A field of the table `[time]`.** The table `[time]` ignores each field that
  it does not know, so a field with a wrong name there would do nothing. The
  top level rejects an unknown field, so a wrong name of `range_steps` returns
  an error.
