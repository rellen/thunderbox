# ADR 0169: A chart can show one group of series at a time, and the person chooses it

| field | value |
|---|---|
| Status | Accepted. [ADR 0224](0224-the-sum-of-the-network-adds-the-rate-of-each-interface-that-two-reads-hold.md) replaces the rule for the sum of the interfaces. |
| Recorded | 2026-12-08 |
| Source | new |
| Code | `crates/thunderbox-core/src/group.rs`, the field `Panel::group_by` and its checks in `Dashboard::validate` in `crates/thunderbox-core/src/dashboard.rs`, `crates/thunderbox-widgets/src/menu.rs`, the fields `groups` and `menu`, the type `Menu`, the methods `group`, `set_group`, `menu_is_open`, `selection_has_groups`, `handle_key`, and `render`, the functions `group_of`, `menu_key`, and `cursor_position`, and the variants `Key::Up` and `Key::Down` in `crates/thunderbox-dashboard/src/view.rs`, `KeptAxes::start_group` in `crates/thunderbox-dashboard/src/kept.rs`, `GROUP_KEY`, `MENU_KEYS`, `with_group_key`, `with_full_screen_key`, `status_text_of`, `status_row`, `draw_frame`, `translate`, `apply_key`, and `HELP` in `crates/thunderbox/src/main.rs`, the panel `network` of `crates/thunderbox/src/default.toml`, the signals `network.rx.interfaces` and `network.tx.interfaces` and `Sampler::start_interfaces` and `Sampler::sample_network` in `crates/thunderbox-source-sysinfo/src/sample.rs`, `moments_of` and `values_at` in `crates/thunderbox-source-sysinfo/src/lib.rs`, the queries of the network in `crates/thunderbox-source-testdata/src/lib.rs`, the keys of the menu in `crates/thunderbox-dashboard/examples/full_embed.rs`, and the scene `groups` of `scripts/record-demo.py` |
| Tests | the module `tests` of `group.rs`, the module `group_by_tests` of `dashboard.rs`, the module `tests` of `menu.rs`, the module `group_tests` of `view.rs`, `crates/thunderbox-dashboard/tests/groups.rs`, `another_group_starts_the_end_from_the_first_rule` in `crates/thunderbox-dashboard/tests/kept_end.rs`, the module `group_tests` of `main.rs`, `tab_then_enter_and_the_arrows_choose_a_group_and_the_border_names_it` in `crates/thunderbox/tests/cli.rs`, `only_the_panel_network_states_group_by_interface_and_it_keeps_the_two_sums`, `the_built_in_dashboard_draws_the_screen_of_before_at_the_group_all`, and `the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group` in `crates/thunderbox/tests/default_dashboard.rs`, the tests of the interfaces in `sample.rs` and in `lib.rs` of `thunderbox-source-sysinfo`, and the tests of the network in `lib.rs` of `thunderbox-source-testdata` |
| Related | [ADR 0023](0023-each-panel-asks-for-the-points-of-its-own-width.md), [ADR 0040](0040-a-reference-to-a-variable-reaches-the-query-alone.md), [ADR 0042](0042-the-runtime-asks-for-the-choices-of-a-variable-once.md), [ADR 0043](0043-the-program-binds-each-key-of-a-variable.md), [ADR 0054](0054-the-program-binds-enter-and-space.md), [ADR 0106](0106-a-grid-panel-draws-one-cell-of-small-parts-for-each-value-of-a-label.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0156](0156-a-dialog-asks-the-person-to-confirm-before-the-program-stops.md), [ADR 0159](0159-a-chart-can-write-its-legend-in-the-top-border-of-its-panel.md), [ADR 0165](0165-a-series-can-state-shorter-forms-of-its-legend-name.md), [ADR 0166](0166-the-values-of-a-legend-and-of-a-strip-header-take-a-width-that-is-planned-ahead.md), [ADR 0167](0167-the-end-of-an-axis-that-follows-a-percentile-grows-at-once-and-shrinks-late.md), [ADR 0168](0168-the-time-axis-can-stand-inside-the-plot-on-the-zero-line-of-a-diverging-chart.md) |

## Context

The owner of the project asked for this feature. These were the words of the
request:

> `implement a generic feature where charts can show a list of series at one`
> `time, selecting from a list of list of series - then in the case of network,`
> `the list of lists is each interface, and the series in each are the tx and`
> `rx - allow selecting when the panel is selected in tab order - perhaps then`
> `also behind a menu key`

The owner then chose the keys: "only enter - g is too specific at this stage".

This record uses four terms:

- **A group** is the set of the series of a chart that carry one value of a
  label. The label `interface` with the value `eth0` gives the group `eth0`.
- **The group `all`** is the first group of each chart. It draws what the chart
  drew before this record.
- **The menu** is a small box over a panel that lists its groups.
- **A key reaches a panel** when the key acts on that panel: the panel of the
  full screen while one panel fills the area, and the selected panel at every
  other time.

These facts held before this record:

- The panel `network` of the built-in dashboard drew the queries `network.rx`
  and `network.tx` of the data source `sysinfo`. The function `sample_network`
  of `crates/thunderbox-source-sysinfo/src/sample.rs` gave the sum of every
  interface that the crate `sysinfo` reports. That list holds the real links,
  the loopback interface, each tunnel of a private network, and each bridge.
  The sum therefore counted local traffic, and it counted the bytes of a tunnel
  two times: one time in the tunnel and one time in the link under it.
- A dashboard variable (ADR 0040 to ADR 0044) gives a choice for the whole
  dashboard. Its value reaches the text of a query, and a new value starts a
  set of queries.
- The grid panel (ADR 0106) names a label with its field `by`, and it draws one
  cell for each value of that label, all at once.
- The program bound the keys `q`, `Esc`, `Ctrl+C`, `Tab`, `Shift+Tab`, `m`,
  `r`, `-`, `+`, `=`, `0`, `f`, `v`, `[`, `]`, `Enter`, `Space`, and `z`. It
  also bound the left and right arrows, and `y` and `n` in the dialog. The key
  `Enter` folded a selected row panel, and it did nothing on each other panel.
  The up and down arrows did nothing.

## Decision

A time series panel can state the field `group_by`, which names a label. The
panel then draws one group of its series at a time, and the person chooses the
group from a menu. The decision holds these rules.

### The field

1. `group_by` is a text, the name of a label. `Dashboard::validate` rejects the
   field on each kind of panel except `timeseries`, and it rejects a name that
   is empty.
2. The field and the field `by` of a grid each name a label. A grid draws every
   value at once. A chart of groups draws one value at a time. The name
   `group_by` keeps the word `by` that the grid made known. It does not give
   the field `by` a second rule that depends on the kind of the panel.
3. A group is not a variable. It reaches no query, and the panel takes it from
   the answer that the panel already holds.

### The list of groups

4. The groups are the values of the label in the answer of the panel. Each
   value is one group, and the list holds it one time.
5. The list comes in the order of the names. A run of digits counts as one
   number, so `eth2` comes before `eth10`. The function `compare_names` of
   `crates/thunderbox-core/src/group.rs` holds the order.
6. The list starts with the group `all`. That group draws each series that
   carries no value of the label. When every series carries a value, it draws
   every series. A panel cannot remove the group `all`.
7. The panel builds no sum. A target of its own gives a sum, and the data
   source builds it. That target carries no label, so it falls in the group
   `all`.
8. The view keeps the name of the group that the person chose. A group that
   leaves the answer gives the next group in the order of the names. Past the
   last group, the panel draws the group `all`. The group of the person
   returns when its value returns.
9. A panel that holds no answer, or that holds an error, names the group that
   the person chose. No answer states that the group left.

### The data of the panel network

10. The data source `sysinfo` gains the queries `network.rx.interfaces` and
    `network.tx.interfaces`. Each returns one series for each interface that
    has carried a byte since the machine started. Each series carries the label
    `interface`, whose value is the name of the interface. The queries
    `network.rx` and `network.tx` keep their answers: the sum of every
    interface.
11. The sampler records the series of each interface only after a query asked
    for one, as it does for the sensors. A dashboard that never asks keeps no
    such series in its store.
12. An interface that has no sample inside the window leaves the answer. The
    time column of the answer holds each moment of each interface. A series
    holds a hole at a moment that it has no sample of.
13. An interface that leaves the list of the machine loses its last totals. Its
    return gives no rate from the totals of before.
14. The data source testdata gains `network.rx`, `network.tx`,
    `network.rx.interfaces`, and `network.tx.interfaces`. The last two hold
    three made-up interfaces: `eth0`, `tun0`, and `wlan0`. The first two hold
    the sum of the three at each point.

### The keys

15. The key `Enter` opens the menu of the panel that the key reaches, when that
    panel states `group_by`. The cursor starts on the group that the panel
    draws.
16. In the menu, the up and down arrows move the cursor, and the cursor stops
    at each end of the list. `Enter` chooses the group under the cursor and
    closes the menu. `Esc` closes the menu with no change.
17. Every other key does nothing while the menu is open. `Ctrl+C` still stops
    the program. The program reads `Ctrl+C` and the dialog first, and it then
    gives every key to the view while the menu is open.
18. The key `Enter` on a row panel still folds it. The program passes `Enter`
    to `row_key` before the view, and a row panel cannot state `group_by`.
19. The key `Space` does not open the menu. The owner named one key.

### The state

20. `DashboardView` holds the group of each panel, by the position of the
    panel, beside the selection. It also holds the menu. The group changes
    nothing that the runtime asks, so the view owns it, as it owns the marker.
    `DashboardView::handle_key` opens the menu and takes each key while the
    menu is open.
21. The full screen draws the panel of the same position, so it draws the same
    group.
22. A new view starts each panel at the group `all`. A program can call
    `DashboardView::set_group` to start a panel at another group.
23. A chart that states `max_percentile` keeps the end of its axis from one
    frame to the next (ADR 0167). A panel of groups keeps the ends of the group
    that it draws. When the panel draws another group, each of its charts
    starts from the first rule of ADR 0167 again. A choice of the person and a
    group that leaves the answer both change the group that the panel draws.
    The series of another group can lie in another range. Take an end that a
    fast link set. Without this rule, that end stays over the plot of a slow
    tunnel until the percentile of the tunnel falls below half of the end. A refresh of the
    same group keeps the ends, and so does the full screen.
    `KeptAxes::start_group` in `crates/thunderbox-dashboard/src/kept.rs` holds
    the rule.

### What the runtime asks

24. The runtime asks for every target of the panel at each refresh, whatever
    group the panel draws. The view picks the group from the answer when it
    draws. A choice therefore starts no set of queries, and it reaches the
    screen in the next frame.
25. The point limit of the panel does not change with the group. The renderer
    and the runtime still read one width (ADR 0023).

### What the person sees

26. The top border names the group in the form `network · eth0`: the title, a
    space, a middle dot, a space, and the name. The panel draws that form when
    it fits the top border. It draws the name alone at every other width. The
    group `all` keeps the title alone, so a panel keeps its screen until the
    person chooses another group. Section 1.5 of `CLAUDE.md` lists both forms.
27. The name of the group and the legend in the border (ADR 0159) share one
    top border, and the title wins. The legend takes the room that the title
    and its padding leave. As the panel narrows, the parts drop in this order:
    1. the legend drops its values;
    2. the legend takes the shorter names of its targets (ADR 0165);
    3. the legend leaves the border;
    4. the title drops its padding;
    5. the title takes the name of the group alone, and the padding returns
       when it fits;
    6. the terminal cuts the end of the name of the group.

    The group is the fact that the person chose, and the legend names series
    that the colours already separate. The order also keeps the one rule of
    ADR 0159: the legend never cuts the title. Each value of the legend keeps
    the planned width of ADR 0166. The legend of a group therefore stands in
    the cells of the legend of the group `all`. The time axis of ADR 0168 stays on the
    zero line, because the series of a group keep the field `below`.
28. The menu is a box with a round border, in the style of the selected panel,
    as the dialog of ADR 0156 is. It stands over the panel, one cell to the
    right of and one row below the top left corner of the panel. The title of
    the panel therefore stays in view. The box is as wide as the longest name
    and 4 cells, and as high as the list and 2 rows. It moves left and up to
    stay inside the area of the panels. The row of the cursor is reversed. A
    list that does not fit the box shows the rows round the cursor. The box
    clears its cells first.
29. The status row adds the hint `enter group` while the panel that a key
    reaches states `group_by`, and while the row holds it. The order of the
    hints is `enter fold`, `enter group`, and `z full screen`. Each hint is
    longer than the hint before it, so a row too narrow for one hint is too
    narrow for each later hint. On the full screen, the hint follows the list
    of the full screen.
30. While the menu is open, the list of the keys is
    `arrows move  enter choose  esc close`, and the row shows no hint. The list
    of the dashboard names keys that do nothing at that time.
31. The help text states the new work of `Enter`, and a block `Menu:` states
    the keys of the menu. The row of `Space` now states its own work, because
    `Space` does not do all that `Enter` does.

### The built-in dashboard

32. The panel `network` keeps its two sum targets, and it gains a target of
    `network.rx.interfaces` and a target of `network.tx.interfaces`. It states
    `group_by = "interface"`. The group `all` draws the two sums. Each target
    of the interfaces states the names of its sum, `["in", "▼"]` and
    `["out", "▲"]`, so the legend of each group reads `■in ■out` or `■▼ ■▲`.

### Example full_embed

33. The example passes every key to the view first while the menu is open. Its
    dashboard states no `group_by`, so its screen does not change.

This record replaces one rule of ADR 0054: the view consumes the key `Enter`
on a panel that states `group_by`. Each other rule of ADR 0054 holds. The
program still passes `Enter` and `Space` to `row_key` first.

## Consequences

**Two changes break a program that embeds thunderbox.** Every crate holds the
version 0.0.0, so the project took both:

- `Key` gains the variants `Up` and `Down`. An exhaustive `match` of a program
  no longer compiles.
- `Panel` gains the public field `group_by`. A struct literal without `..` no
  longer compiles.

**A program that embeds the view must route the keys of the menu.** The
program reads its own keys first, as ADR 0015 states. While the menu is open,
such a program must pass each key to `DashboardView::handle_key` before it
reads the key itself. A program that skips that step stops on `q` or `Esc`
while the menu shows. The example `full_embed.rs` holds the step.

**The cost of the answer.** Each answer of the panel `network` holds every
interface. Take a machine of 8 interfaces that carried bytes, and a panel of 37
cells that draws with braille. That panel asks for 74 points of 2 sums and of
16 series of the interfaces: 1,332 values at each refresh. The store keeps 16 more series,
of 16 bytes for each sample: 57,600 bytes for each series in one hour at one
sample each second.

**The widths of the status row.** The list of the keys takes 79 cells. The
hint `enter group` and its two spaces take 13 cells:

| status text, while the selected panel holds groups | the hint `enter group` shows from | the hint `z full screen` shows from |
|---|---|---|
| the list of the keys | 92 | 107 |
| the list and the hint `enter fold` | 104 | 119 |
| the list of the full screen | 98 | never |

A dashboard whose selected panel holds no groups draws the widths of ADR 0156.

**The scenes.** No scene of before states `group_by`, so no status row of a
scene of before changes. The help text grows from 48 lines to 56 lines, so the
scene `help` takes 58 rows. The new scene `groups` records the menu.

**These tests of before changed:**

| test | the change | the reason |
|---|---|---|
| `the_default_dashboard_names_each_core_by_its_position` | The test reads the first two names of the panel `network`, and it checks that each other name is `in` or `out`. | The panel holds one more series for each direction of each interface, and the count of interfaces depends on the machine. |
| `only_the_network_diverges_with_the_way_out_below_the_zero_line` | The list of the targets holds four entries. | The panel gains two targets. |
| `only_the_panels_user_and_system_and_network_write_their_legend_in_the_border` | The list of the targets holds four entries. | The panel gains two targets. |
| `the_built_in_dashboard_states_shorter_legend_names_for_user_and_system_and_network` | The list of the panel `network` holds four entries. | The two targets of the interfaces state the names of the two sums. |
| `rows_of_the_panel_network`, a helper of `crates/thunderbox/tests/default_dashboard.rs` | It calls `rows_of_the_panel_network_in_group`, which takes the frames and the group, and it finds the panel by the start `╮network`. | A test of a group draws the same panel with the name of a group in its title. |
| `a_number_that_is_not_a_number_becomes_a_hole_of_the_answer` | The test calls `values_at` with the moments of the points. | The function `values_of` became `values_at`, which also reads the moments of the answer. |

## Measurements

**The tests before the code.** The tests ran before the code of this record,
with each new function in place and a body that returned a wrong value. 69
tests failed:

| target | tests that failed |
|---|---|
| the library of `thunderbox-core` | 10 |
| the library of `thunderbox-widgets` | 10 |
| the library of `thunderbox-dashboard` | 16 |
| `crates/thunderbox-dashboard/tests/groups.rs` | 3 |
| the library of `thunderbox-source-sysinfo` | 11 |
| the library of `thunderbox-source-testdata` | 7 |
| the program `thunderbox` | 9 |
| `crates/thunderbox/tests/cli.rs` | 1 |
| `crates/thunderbox/tests/default_dashboard.rs` | 2 |

The same tests passed after the code. Three tests came after the code:
`a_stack_of_charts_measures_the_series_of_the_group_alone`, and the stronger
forms of `the_box_covers_each_cell_that_it_takes` and of
`the_query_of_the_interfaces_holds_one_series_for_each_interface_and_a_hole_before_its_first_sample`.
The next paragraph states why.

**The step of `CLAUDE.md` section 4.3.** The writer took 58 rules out of the
code, one at a time. For each change, a script ran
`cargo test --no-fail-fast` for the crate of the change and for each crate whose
tests can read the change. It then put the rule back. Each change made one test
or more fail. Two changes made no test fail at their first run:

- The box of the menu with no `Clear`. Each row of the box writes a space in
  each cell, so the symbols of the panel left. The style of a cell stayed,
  because a span sets no background and adds its modifiers. The test now fills
  the area with a bold cell on a blue background.
- The moments of an answer of the interfaces from the first series alone. The
  first series of the test held each moment. The test now starts `eth0` after
  `wlan0`, and `eth0` comes first in the answer.

Each of the two changes now makes its test fail. The program test in a pseudo-
terminal failed for 11 of the 58 changes. No test reads the keys of the example
`full_embed.rs`, as ADR 0139 and ADR 0156 state for its other keys.

**The step after the rebase onto ADR 0165 to ADR 0168.** The writer took six
more rules out of the code, one at a time:

- The targets of the interfaces state plain names. Three tests of the built-in
  dashboard failed.
- The title of a group leaves room for the legend. Two tests of `menu.rs` and
  `the_legend_leaves_the_top_border_before_the_title_drops_the_name_of_the_panel`
  failed.
- A group drops the unit of its series. The test
  `a_stack_of_charts_measures_the_series_of_the_group_alone` failed. The test
  `a_group_keeps_the_planned_width_of_each_value_of_the_legend` passed,
  because its panel states the unit itself.
- A group drops the field `below` of its series. Five tests failed, and one of
  them was `the_panel_network_keeps_its_time_axis_on_its_zero_line_while_it_shows_a_group`.
  That test compared the rows of the group with the rows of the group `all`
  at first, and it passed. It now compares them with the fixed rows of the
  plot, and it fails.
- Another group keeps the ends of the axis (rule 23). The test
  `another_group_starts_the_end_from_the_first_rule` failed.
- Each frame forgets the ends of a panel of groups. The same test failed,
  because a refresh of one group must keep its end.

**The help text.** The help text holds 56 lines. The row of the key `f` takes
two rows of a terminal of 82 columns, so the scene `help` holds 58 rows.

## Designs that the project rejected

- **A dashboard variable.** A variable is a choice for the whole dashboard, and
  its value reaches the query. The owner asked for a choice in the selected
  panel. Each new value would also start a set of queries, and each panel
  would show `loading…` until the answer (ADR 0043).
- **One panel for each interface.** The count of the interfaces changes from
  machine to machine, and on one machine while the program runs. A tunnel
  starts and stops. A file cannot name them.
- **A filter of interfaces in the data source alone.** An option of the data
  source could skip the loopback interface and the tunnels. The person cannot
  change such a filter while the program runs, and each machine names its
  interfaces in its own way.
- **The keys `g` and `G`.** The key `g` would select the next group, and the
  key `G` the group before. The owner wrote "only enter - g is too specific at
  this stage". The key `Enter` and the menu serve the same need, and the menu
  shows the whole list.
- **The runtime asks for the group on the screen alone.** Each data source
  would need a filter in its own language, such as a label matcher of
  Prometheus. The panel would then hold no list of the other groups, and it
  would need a second question for that list. ADR 0042 asks such a question one
  time, at the start, so a tunnel that starts later would never reach the
  list. Each choice would also start a set of queries, and the panel would show
  `loading…` until the answer.
- **The panel builds the sum of a group.** A sum needs the same moments in each
  series, and two series of Prometheus can hold other moments. A sum of shares
  in percent is not a share, and a sum of temperatures means nothing. The data
  source knows its unit, so a target of the data source gives the sum.
- **A field that removes the group `all`.** The first group in the order of
  the names is an accident of the machine. A field that names a start group
  names an interface that another machine does not hold. A new dashboard file
  starts at `all`, and `all` is the one group that every machine holds.
- **A strip panel takes the field.** One key reaches one panel, and a strip
  holds several charts with a header row each. The group would need a place in
  each header, and no strip of today holds a label to split by. A later record
  can extend the rule.
- **The group under the cursor follows the position in the list.** A new
  answer can add or drop a group while the menu is open. A cursor that holds a
  position then moves to another name with no key. The menu holds the name
  under the cursor instead.
- **The key `Space` opens the menu.** The help text stated that `Space` does
  what `Enter` does. The owner named one key, so the help text of `Space` now
  names its own work.
