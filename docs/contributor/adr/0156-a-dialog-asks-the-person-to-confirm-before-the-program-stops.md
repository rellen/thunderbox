# ADR 0156: A dialog asks the person to confirm before the program stops

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-07 |
| Source | new |
| Code | `crates/thunderbox/src/dialog.rs`, `apply_key`, `apply_events`, `draw_frame`, `draw_loop`, `KEYS`, `BACK_KEY`, `QUIT_KEY`, `FULL_SCREEN_QUIT_KEY`, `full_screen_keys`, `status_text_of`, and `HELP` in `crates/thunderbox/src/main.rs`, `crates/thunderbox-dashboard/examples/full_embed.rs`, the steps of the scenes in `scripts/record-demo.py` |
| Tests | the module `tests` of `crates/thunderbox/src/dialog.rs`; `the_key_q_opens_the_dialog_and_the_program_still_runs`, `the_key_esc_in_the_dashboard_opens_the_dialog_and_the_program_still_runs`, `the_keys_y_enter_and_q_in_the_dialog_stop_the_program`, `the_keys_n_and_esc_close_the_dialog_and_the_state_before_returns`, `every_other_key_does_nothing_while_the_dialog_shows`, `the_key_esc_on_the_full_screen_shows_every_panel_and_opens_no_dialog`, `the_key_q_on_the_full_screen_opens_the_dialog_and_the_panel_stays`, `the_key_control_c_stops_the_program_at_once_in_each_state`, `a_burst_that_holds_q_and_y_stops_the_loop_at_once`, `the_key_control_c_stops_the_loop_inside_a_burst`, `the_key_esc_opens_the_dialog_inside_a_burst_and_the_key_after_it_moves_nothing`, `the_key_z_shows_the_selected_panel_and_esc_returns_and_a_second_esc_opens_the_dialog`, `the_key_q_opens_the_dialog_and_control_c_stops_the_program_on_the_full_screen`, `the_list_of_the_keys_of_the_dashboard_starts_with_q_esc_quit`, `the_list_of_the_full_screen_starts_with_esc_back_and_q_quit`, `the_help_text_names_the_keys_of_the_full_screen`, `the_help_text_names_the_keys_of_the_dialog_and_the_key_control_c`, and `the_question_of_the_dialog_takes_a_row_at_every_height_of_the_screen` in `crates/thunderbox/src/main.rs`; `the_key_q_opens_the_dialog_n_closes_it_and_q_then_y_stops_the_program_with_the_code_0`, `a_terminal_too_small_for_the_dialog_shows_the_question_in_the_status_row`, `a_screen_of_three_rows_shows_the_question_in_its_last_row`, `a_screen_of_four_rows_and_a_row_of_the_variables_shows_the_question_in_its_last_row`, `the_signal_term_stops_the_program_while_the_dialog_shows_and_returns_143`, `the_key_control_c_stops_the_program_at_once_and_returns_0`, and `the_queries_still_run_and_the_panels_still_change_while_the_dialog_shows` in `crates/thunderbox/tests/cli.rs`; `the_row_of_the_keys_names_esc_back_on_the_full_screen_and_q_esc_quit_in_the_dashboard` in `crates/thunderbox-dashboard/examples/full_embed.rs` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0127](0127-the-status-row-shows-the-footprint-of-the-program-and-the-title-bar-keeps-the-load-average.md), [ADR 0133](0133-the-footprint-of-the-program-takes-a-short-form-on-a-narrow-terminal.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md) |

## Context

The owner of the project asked for this feature. The words of the request
were "create a confirm exit dialog and show esc on the bottom as "q/esc quit"".

This record uses three terms:

- **The dialog** is a small box over the panels. It asks the person to confirm
  before the program stops.
- **The dashboard** is the state in which each panel takes its place on the
  grid.
- **The full screen** is the state in which one panel fills the whole area of
  the panels ([ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)).

These facts held before this record:

- In the dashboard, the keys `q` and `Esc` stopped the program at once. On the
  full screen, the key `Esc` showed every panel again, and the key `q` stopped
  the program.
- Raw mode turns `Ctrl+C` into a key, and that key stopped the program at once
  in each state.
- A stop signal ends the loop through its normal path, and the program returns
  128 plus the number of the signal
  ([ADR 0151](0151-the-program-restores-the-terminal-when-a-signal-stops-it.md)).
- The list of the keys started with `q quit`, and it took 75 cells. It did not
  name the key `Esc`.
- A person often watches a dashboard for hours. One key press stopped it. Many
  other programs use `Esc` to close a menu or a search, so a person can press
  `Esc` from habit.

## Decision

The program asks the person to confirm before it stops. The module `dialog`
in `crates/thunderbox/src/dialog.rs` holds the dialog. The decision holds these
rules.

### Keys

1. In the dashboard, the keys `q` and `Esc` open the dialog. On the full
   screen, the key `q` opens the dialog, and the key `Esc` shows every panel
   again, as ADR 0139 states.
2. The dialog takes each key while it shows:
   - The keys `y`, `Enter`, and `q` stop the program. The program then returns
     the code 0.
   - The keys `n` and `Esc` close the dialog. The selection, the full screen,
     the time range, the marker, and the value of each variable stay as they
     were.
   - Every other key does nothing. No key reaches the dashboard.
3. The key `Ctrl+C` stops the program at once in every state, and it opens no
   dialog. A person expects this key to stop a program in every state, and it
   is the one key that always works. The program reads it before the dialog.
4. A stop signal asks nothing. Each rule of ADR 0151 holds while the dialog
   shows as well. A script, a tool that restarts the program, and a terminal
   that closes cannot answer a dialog.
5. The program reads a burst of keys in one wake
   ([ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md)).
   The state of the dialog lasts across the keys of a burst and across the
   wakes. The keys `q` and `y` in one burst therefore stop the program, and the
   program draws no frame of the dialog.

### Look

6. The dialog is a box of 35 by 4 cells in the middle of the area of the
   panels, over the panels. When the spare cells make an odd count, the extra
   cell goes to the right or below. The dialog clears its own cells first, so
   no cell of a panel shows through it.
7. The border is round, as the border of a panel is. It takes the style of the
   selected panel, `Theme::border_focused`. The title bar and the status row
   stay.
8. The dialog holds two complete sentences, each in the middle of its row:
   `Do you want to quit thunderbox?` and `Press y to quit, or n to stay.` The
   rule of a short label in section 1 of `CLAUDE.md` draws the complete
   sentence when it fits. The box holds the longer sentence, one space at each
   side, and the border, so the sentences always fit it.
9. The screen names this action with the word `quit`, which is the word of the
   list of the keys. The question, the sentence of the keys, and the hint
   `q/esc quit` then use one term. The help text and the documents keep the
   verb `stop`, as they used it before.

### Small terminal

10. An area of the panels that is narrower than 35 cells or lower than 4 rows
    cannot hold the dialog. The status row then shows the question in place of
    its whole text, its hints, and the footprint. The question is the one fact
    that the person must answer.
11. The layout of the screen gives the panels three rows before it gives the
    status row one. A screen of 3 rows or fewer, or of 4 rows or fewer with a
    row of the variables, therefore holds no status row. The program then
    draws the question in the last row of the screen, over the panels. It
    clears the cells of the panels in that row first. The function
    `question_row` of the module `dialog` holds the rule. Without that rule,
    the program opens the dialog and shows no sign of it. Each key other than
    `y`, `Enter`, `q`, `n`, `Esc`, and `Ctrl+C` then does nothing, and the
    person cannot see the reason.
12. The row writes `Do you want to quit thunderbox? Press y to quit, or n to
    stay.`, which takes 62 cells, when that text fits. It writes the short form
    `Quit thunderbox? y quit  n stay`, which takes 31 cells, at every other
    width. A terminal under 31 columns cuts the end of the short form. Section
    1.5 of `CLAUDE.md` lists the short form.

### Data

13. The queries still run while the dialog shows. The loop drives the runtime
    on each wake, and the dialog changes no part of that work. Each panel
    behind the dialog keeps its answer and draws the next answer.
14. The dialog opens and closes only with a key. The count of the applied
    events of ADR 0094 therefore draws the frame of each change, and the facts
    of a frame need no new fact.

### Status row

15. In the dashboard, the list of the keys starts with `q/esc quit` in place of
    `q quit`. The list takes 79 cells, so it still fits a terminal of 80
    columns. Section 1.5 of `CLAUDE.md` lists the form.
16. On the full screen, the list starts with `esc back  q quit`, as before. The
    function `full_screen_keys` builds it from `BACK_KEY`, `q quit`, and the
    hints of the list of the dashboard after `q/esc quit`. The list still takes
    85 cells. Rule 15 of ADR 0139 states that this list is `esc back`, two
    spaces, and the list of the dashboard. That rule is no longer true, because
    the list of the dashboard starts with `q/esc quit`.
17. Each hint and the footprint keep their rules (ADR 0127, ADR 0133, and
    ADR 0139). The section "Consequences" states the new widths.

### Help text

18. The help text states the new work of `q` and `Esc`, and it states that
    `Ctrl+C` opens no dialog. A block `Dialog:` names the keys of the dialog.
    The help text grows from 42 lines to 48 lines.

### Example full_embed

19. The example `full_embed.rs` takes no dialog. The example teaches how a
    program uses the crate `thunderbox-dashboard`. That crate holds no dialog,
    and a dialog is a choice of the program that holds the crate. ADR 0151 left
    the handler of a signal out of the example for the same reason.
20. The key `q` stops the example at once in each state. The key `Esc` stops it
    at once while the screen shows every panel. On the full screen, the key
    `Esc` shows every panel again. The row of the keys of the example therefore
    follows the state of the screen, as the status row of the program does:
    - While the screen shows every panel, the row is a copy of `KEYS`,
      character for character. It starts with `q/esc quit`.
    - On the full screen, the row is a copy of the list that
      `full_screen_keys` builds, character for character. It starts with
      `esc back  q quit`.

    The function `keys_text` of the example holds the rule. Before this
    record, the row of the example said `q quit` in both states, and that hint
    was true in both.

### Tests and scenes

21. Each place that stopped the program with `q` now sends `q` and then `y`.
    The function `Screen::stop` of `crates/thunderbox/tests/cli.rs` sends both
    keys in one write. Each scene of `scripts/record-demo.py` that runs
    `thunderbox` ends with a step that sends `q` and a step that sends `y`. The
    scenes `panel_embed` and `full_embed` run an example, so they keep the step
    `q` alone.
22. A script that restarts the program each time the branch `main` moves reads
    the code 0 after a stop by a key. The keys `q` and `y` return 0, so such a
    script keeps its work.

This record replaces two rules of ADR 0139:

- rule 6, the keys that stop the program;
- rule 15, the list of the keys of the full screen.

Each other rule of ADR 0139 holds. Each rule of ADR 0151 holds. ADR 0151 names
the keys `q` and `Esc` as keys that stop the program. A person now presses one
of those keys and then `y`.

## Consequences

**A person needs a second key to stop the program.** The key `q` twice stops
it. The key `Esc` twice returns the dashboard as it was, because the second
`Esc` closes the dialog.

**The program tests no modifier of `q`, `y`, or `n`.** The key `Ctrl+Q` opens
the dialog as `q` does. In the dialog, `Ctrl+Q` and `Ctrl+Y` stop the program.
The capital letters `Y` and `N` do nothing.

**The widths of the status row.** The list of the keys grows from 75 cells to
79 cells. The hint `z full screen` and its two spaces take 15 cells:

| status text | cells | the hint `z full screen` shows from |
|---|---|---|
| the list of the keys | 79 | 94 |
| the list and the hint `enter fold` | 91 | 106 |
| the list of the full screen | 85 | never |

The footprint of ADR 0127 and ADR 0133 takes the room that stays. The values
`cpu 0.8%` and `mem 24Mi` are invented:

| status text | the short form shows from | the whole footprint shows from |
|---|---|---|
| the list of the keys, which takes the hint at these widths | 114 | 136 |
| the list and both hints, for a dashboard with a row panel | 126 | 148 |
| the list of the full screen | 105 | 127 |
| the sentence of a held window, which takes no hint | 113 | 135 |

Before this record, the first two rows were 110 and 132, and 122 and 144.
Beside the complete sentence of a held window on a local clock, the hint
`z full screen` now needs 194 columns in the dashboard. It needed 190 columns
before.

**The scenes.** A scene of 90 columns no longer holds the hint
`z full screen`. The scenes `stack_none` and `stack_column` lose it. Each scene
of 100 columns or more without a row panel keeps it. The dialog shows for 0.4
seconds at the end of each scene that runs `thunderbox` with a dashboard.

**The help scene.** The help text holds 48 lines. The row of the key `f`
takes two rows of a terminal of 82 columns, and the cursor takes one more row.
The scene `help` of `scripts/record-demo.py` therefore takes a terminal of 50
rows. A terminal of 44 rows, which the scene took before, does not show the
first 6 rows of the help text.

**These tests of before changed:**

| the name before | the name now | the reason |
|---|---|---|
| `a_burst_that_holds_q_stops_the_loop_at_once` | `a_burst_that_holds_q_and_y_stops_the_loop_at_once` | The key `q` alone no longer stops the loop. ADR 0094 names the old name. |
| `the_keys_esc_and_control_c_stop_the_loop_inside_a_burst` | `the_key_control_c_stops_the_loop_inside_a_burst` | The key `Esc` opens the dialog. ADR 0094 names the old name. |
| `the_key_z_shows_the_selected_panel_and_esc_returns_and_a_second_esc_stops` | `the_key_z_shows_the_selected_panel_and_esc_returns_and_a_second_esc_opens_the_dialog` | The second `Esc` opens the dialog. ADR 0139 names the old name. |
| `the_keys_q_and_control_c_stop_the_program_on_the_full_screen` | `the_key_q_opens_the_dialog_and_control_c_stops_the_program_on_the_full_screen` | The key `q` opens the dialog. |
| `the_form_of_the_footprint_changes_at_110_and_132_cells_and_at_122_and_144_with_a_row_panel` | `the_form_of_the_footprint_changes_at_114_and_136_cells_and_at_126_and_148_with_a_row_panel` | The name states the widths. ADR 0139 names the old name. |
| `a_terminal_of_115_columns_shows_the_short_form_of_the_footprint_with_no_label` | `a_terminal_of_119_columns_shows_the_short_form_of_the_footprint_with_no_label` | The values of the machine need more cells than the invented values. ADR 0139 names the old name. |

Other tests of before keep their names. They take the new widths, the new
texts, or the state of the dialog as one more argument of `apply_events`. They
are in the modules `tests`, `footprint_tests`, `full_screen_row_tests`, and
`clock_tests` of `main.rs`, and in `cli.rs`.

The dashboard of the two tests of the footprint in `cli.rs` now refreshes each
second. For a dashboard with no refresh, the program adds the sentence of the
age of the numbers to the status row after 5 seconds. On a slow machine that
sentence took the room of the footprint before a test read the screen, and the
test failed. That fault came before this record, and the longer list of the
keys took 4 more cells of the same room.

## Measurements

**The tests before the code.** The tests ran before the code of this record.
29 tests of `main.rs` and `dialog.rs` failed, and 8 tests of `cli.rs` failed.
The same tests passed after the code.

**The step of `CLAUDE.md` section 4.3.** The writer took 30 rules out of the
code, one at a time, and ran `cargo test -p thunderbox --no-fail-fast`. No test
of another crate reads the program. Each change made one test or more fail. The
change that moves `Ctrl+C` after the dialog made one test fail:
`the_key_control_c_stops_the_program_at_once_in_each_state`. The change that
stops the refresh while the dialog shows made one test fail:
`the_queries_still_run_and_the_panels_still_change_while_the_dialog_shows`. The
steps of `scripts/record-demo.py` make no test fail, because no test reads
them.

A review of this change found the gaps that rule 11 and rule 20 close. The
writer then made five more changes of that kind, one at a time. Four changes
took out a part of rule 11, and one change took out rule 20. Each change made
one test or more fail.

**The scenes.** A script that the project does not keep ran each scene of
`thunderbox` with its own dashboard and size, and it read the screen. Each scene
drew the dialog after `q`. The status row of each scene except `too_small`
started with `q/esc quit`. The scene `too_small` shows the sentence of the
dropped panel, and its row has no room for the list of the keys.

## Designs that the project rejected

- **No dialog.** This was the design before this record. One key press stops
  a program that a person watches for hours. The key `Esc` stops it as well,
  and a person presses that key from habit in other programs.
- **A second press of `q` within a short time.** A person cannot see that the
  first press did anything. A person who presses `q` once and waits sees no
  change, and then cannot tell whether the program read the key.
- **A dialog for `Ctrl+C` too.** The person loses the one key that always
  works. A person who presses `Ctrl+C` expects the program to stop at once.
- **The short form inside the box.** A box of 20 cells with
  `Quit thunderbox?` and `y quit  n stay` fits an area from 20 to 34 cells
  wide. That third form serves only those widths, and the status row already
  holds the short form there. The rule of a short label also asks for the
  complete sentence wherever it fits.
