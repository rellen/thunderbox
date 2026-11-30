# ADR 0105: A target can state a name, and the runtime writes it on each frame

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-11-30 |
| Source | new |
| Code | `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-core/src/frame.rs`, `crates/thunderbox-dashboard/src/query.rs` |
| Tests | `from_toml_reads_and_writes_the_name_of_a_target`, `validate_returns_an_error_for_a_target_with_an_empty_name`, `validate_returns_an_error_for_two_targets_of_one_panel_with_one_name`, `a_named_target_writes_its_name_on_a_frame`, `a_named_target_writes_its_name_on_each_frame_of_a_long_answer`, `a_target_with_no_name_leaves_the_field_target_empty`, `two_targets_of_one_panel_write_two_names_in_the_order_of_the_targets`, `the_name_of_a_target_reaches_the_snapshot_that_a_panel_reads` |
| Related | [ADR 0017](0017-the-dashboard-applies-the-pattern-of-a-legend.md), [ADR 0098](0098-a-target-can-state-an-input-unit.md) |

## Context

A panel that holds several targets receives one list of frames. The list holds
no mark of the target that gave each frame. A grid panel must join the answers
of several targets, for example the load and the temperature of each core. It
must know which frame belongs to which target.

## Decision

1. `Target` holds the optional field `name`. The TOML key is `name`. The writer
   leaves the field out when the target states no name.
2. `Frame` holds the optional field `target`. It holds the name of the target
   that the frame answers. serde leaves it out when it is `None`.
   `Frame::new` and `Frame::named` give `None`.
3. A data source never sets `Frame::target`. The runtime writes it in
   `run_panel`, in the place where it applies the legend pattern and the input
   unit. The function `name_frames` writes the name on each frame of the answer
   of one target. A target that states no name leaves the field `None`.
4. `Dashboard::validate` returns an error for an empty name. It also returns an
   error when two targets of one panel state the same name. Two panels can
   state the same name.
5. No panel reads the field yet.

## Consequences

- A panel finds the frames of one target by the name of the target.
- Each data source and each test that builds a `Frame` with `Frame::new` or
  `Frame::named` compiles with no change.
- The field adds one `Option<String>` to each frame. The runtime clones the
  name once for each frame.

## Designs that the project rejected

- **The index of the target.** A reader of the dashboard file must count the
  targets to learn which one a part names. A change of the order then changes
  the part that another part names.
- **`Frame::name`.** A data source already sets that field, and a legend can
  show it. The runtime would overwrite the name of the data source.
