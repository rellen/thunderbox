# Crates

This page lists the library crates of thunderbox. A program uses them to hold a
thunderbox panel or a whole thunderbox dashboard. The page names what each crate
exports for that use.

The page
[Two ways into another program](../explanation/two-ways-into-another-program.md)
explains when a program uses each way.

## Crates of the workspace

<!-- crates:begin -->

| crate | what it holds | the crates of thunderbox that it depends on |
|---|---|---|
| [`thunderbox`](https://rellen.github.io/thunderbox/api/thunderbox/index.html) | The programs thunderbox and floc. thunderbox is a dashboard platform for the terminal, and floc shows the state of this machine. | `thunderbox-core`, `thunderbox-dashboard`, `thunderbox-source`, `thunderbox-source-prometheus`, `thunderbox-source-sysinfo`, `thunderbox-source-testdata`, `thunderbox-widgets` |
| [`thunderbox-core`](https://rellen.github.io/thunderbox/api/thunderbox_core/index.html) | The core types of thunderbox. This crate holds data frames, queries, and dashboards. | none |
| [`thunderbox-dashboard`](https://rellen.github.io/thunderbox/api/thunderbox_dashboard/index.html) | The dashboard runtime of thunderbox. It runs the queries and holds the state. | `thunderbox-core`, `thunderbox-source`, `thunderbox-widgets` |
| [`thunderbox-source`](https://rellen.github.io/thunderbox/api/thunderbox_source/index.html) | The data source trait and the data source registry of thunderbox. | `thunderbox-core` |
| [`thunderbox-source-prometheus`](https://rellen.github.io/thunderbox/api/thunderbox_source_prometheus/index.html) | The Prometheus data source of thunderbox. It reads a Prometheus server with a range query. | `thunderbox-core`, `thunderbox-source` |
| [`thunderbox-source-sysinfo`](https://rellen.github.io/thunderbox/api/thunderbox_source_sysinfo/index.html) | A data source that reads the processor, the memory, the network, and the processes of this machine. | `thunderbox-core`, `thunderbox-source` |
| [`thunderbox-source-testdata`](https://rellen.github.io/thunderbox/api/thunderbox_source_testdata/index.html) | A data source that makes test data for thunderbox. The data does not change between two runs. | `thunderbox-core`, `thunderbox-source` |
| [`thunderbox-widgets`](https://rellen.github.io/thunderbox/api/thunderbox_widgets/index.html) | The panel renderers of thunderbox. These widgets need no terminal backend and no async runtime. | `thunderbox-core` |

<!-- crates:end -->

- Each crate holds the version `0.0.0`.
- Each crate needs release 1.88 of Rust or a later release.
- Each crate is free software. A person can use it under the licence of the
  file `LICENSE-MIT`, or under the licence of the file `LICENSE-APACHE`.
- The crate `thunderbox` holds the two programs `thunderbox` and `floc`. Its
  library holds the code of both programs, and it exports the function `main`
  and the enum `Program` alone. A program of yours uses the two crates of the
  ways below, and not this crate. ADR 0203 in `docs/contributor/adr` records
  the decision.
- The workspace holds one more crate, `xtask`, and it exports no library. It
  holds the tasks of this repository, and it builds the documentation site.

## Full interface

Run this command from the root of the workspace. It builds the documentation of
every crate, and it opens that documentation in a browser:

```
cargo doc --no-deps --open
```

The documentation names every item, every field, and every error.

## First way: `thunderbox-widgets`

A program that holds its own data uses this crate alone. The crate needs no
terminal backend and no async runtime. An async runtime is a library that runs
concurrent tasks. The crate depends on `ratatui-core` and `ratatui-widgets`, and
on `thunderbox-core`.

| item | what it is |
|---|---|
| `TimeSeriesPanel` | The panel of the kind `timeseries`. Its method `diverging` states that the chart holds a zero line, and a column that states `FieldConfig::below` draws below that line. Its method `window` states the window of the chart. A chart that holds a window puts each point on a grid of time that does not move with the window, and its method `step` selects the width of one step. Its methods `border` and `time_axis` take the border and the axis of time away, so a program can stack charts of its own. |
| `TimeLabels` | The choice of the labels of the axis of time of a `TimeSeriesPanel`: the distance from the present moment, or the clock time of each place. |
| `ClockZone` | The clock that writes each time of day: `Utc`, which is the default, or `Local` with a `Zone`. The method `clock` of `TimeSeriesPanel`, of `StripPanel`, of `TablePanel`, and of `TopPanel` takes it. Its methods write a time of day, a label of an axis, the name of the clock, the two ends of a window, and the sentence of a held window. |
| `Zone` | The trait that gives the offset of a time zone from Coordinated Universal Time at one moment, in seconds. A program implements it to show a local time. A zone must be `Send` and `Sync`. This crate reads no zone of a machine. |
| `FixedZone` | A `Zone` that holds one offset at every moment. |
| `StripPanel` | The panel of the kind `strip`, which draws several charts inside one border. A program lists the charts with `StripChart`, which states the title, the names of the targets, the weight, and the options of one chart. `StripChart::from_chart` reads a chart of a dashboard. The field `target` of each frame gives the name of its target. `EmptyChart` states what a chart with no series does. |
| `StatPanel` | The panel of the kind `stat`. |
| `GaugePanel` | The panel of the kind `gauge`. |
| `BarGaugePanel` | The panel of the kind `bargauge`. |
| `GridPanel` | The panel that draws one cell of small parts for each value of a label. A program that embeds it lists the parts with `GridPart`, which states the `width`, the `flex`, and the `min_width` of each part. Its variant `Bar` draws a bar of one row for the last number of a series, in the form that its field `height` holds. It states the order with `GridOrder`, and the limits of the columns and of the rows with `GridLimit`. `GridPart::from_part` reads a `Part` of a dashboard, and the field `target` of each frame gives the name of its target. |
| `SheetPanel` | The one panel type of the kinds `table` and `top`. Its type parameter is the row rule, `Recent` or `Ranked`. Its method `choose_sort` takes the column that a person chose with a key of the sort, and its method `sortable` limits the columns that a key can select. Its method `order_after` takes a `SortStep` and returns the `RowOrder` that the next key chooses. |
| `SortStep` | The way that a key of the sort moves: `Left` for the keys `,` and `<`, and `Right` for the keys `.` and `>`. |
| `RowOrder` | The order that a key of the sort chose: `Data`, which only a table panel has, or `Column` with the header of a column. |
| `TablePanel` | The panel of the kind `table`. It is a `SheetPanel` with the row rule `Recent`. |
| `TopPanel` | The panel of the kind `top`. It is a `SheetPanel` with the row rule `Ranked`, and it alone holds the method `sort_by`. |
| `RowPanel` | The line of a row panel. |
| `PanelData` | The data that a panel shows: `Loading`, `Frames`, or `Error`. |
| `PanelOptions` | The unit, the decimal places, the scale, the short form, the form in bits, the range, the step of `reduce`, the thresholds, and the gradient of a panel. |
| `Theme` | The colours and the styles that a panel uses. The default theme draws a title and a table header in bold. Its field `title_padding` states the padding on each side of the title of a panel, and its default is none. The type `TitlePadding` holds the forms `None`, `Space`, `Corners`, `Square`, and `Text`. Its fields `bar_text_dark` and `bar_text_light` state the colours of the number of a gauge where it stands on the filled part of the bar. The method `bar_text_for` picks one of the two colours by the colour of the bar. The defaults are black and white. Its field `clipped` states the colour of the top cell of a column whose value passes the top of the axis of a chart. The default is white. A program that builds a `Theme` with every field written out must state each field. |
| `Marker` | The glyph that a chart draws a point with. The crate `thunderbox-core` holds the type, and this crate exports it again as `thunderbox_widgets::Marker`. The crate `thunderbox-dashboard` offers it as `thunderbox_dashboard::widgets::Marker`. |
| `draws_a_panel` | The function that states whether a panel of one size holds a cell for its data. |
| `NumberFormat` | The value that states how to write a number: the unit, the decimal places, the scale, the short form, and the form in bits. `NumberFormat::text` writes the number. |
| `format_value`, `format_time`, `format_clock`, `format_from_now`, `format_window`, `format_held_window`, `format_held_window_short` | The functions that write a number, a time of day, a time of day with a date for a long span, a label of the axis of time, the sentence of a window, the sentence of a held window, and the short form of that sentence. |
| `last_value` | The function that returns the most recent value of some frames. |
| `LOADING`, `NO_DATA`, `MISSING` | The texts `loading…`, `no data`, and `—`. |
| `ratatui_core` | A second name for the crate `ratatui-core`, in the version that thunderbox uses. |

Each panel implements the trait `Widget` of `ratatui-core`. A program draws a
panel with `Widget::render`.

A program can pass any area to `render`. The area can reach past the buffer, and
the buffer can start away from the origin. Each panel draws only inside the
intersection of the area and the buffer, and it does not panic. The
intersection is the part that both share.

A program sets the glyph of a panel with `.marker(Marker::Block)` on a
`TimeSeriesPanel` or a `StatPanel`. A `TimeSeriesPanel` that stacks its series
draws with braille in place of a line glyph. Such a program calls
`marker.for_chart(true)` before it counts the points that it asks for.

This command runs a short example of this way:

```
cargo run -p thunderbox-widgets --example panel_embed
```

## Second way: `thunderbox-dashboard`

A program that wants thunderbox to run the queries uses this crate. The program
keeps its terminal and its event loop, and it binds its own keys.

| item | what it is |
|---|---|
| `DashboardRuntime` | The dashboard runtime. It runs the queries of a dashboard, it refreshes them, and it holds the time range and the state of each panel. |
| `DashboardView` | The view. It draws a dashboard from a snapshot, and it reads the keys and the events of the mouse that the program passes to it. The section [Methods of `DashboardView`](#methods-of-dashboardview) lists its methods. |
| `LocalZone` | The time zone of this machine, which is the default zone of a `DashboardView`. `LocalZone::from_tz` returns the zone that a text of the variable `TZ` names. The crate `tz-rs` reads the rules of the zone. |
| `Snapshot` | The state of every panel at one moment. Its field `full_screen` names the panel that fills the whole area of the panels, or holds `None`. |
| `PanelState` | The state of one panel: `Loading`, `Ready`, or `Error`. |
| `Key` | A key that a program passes to thunderbox. The variant `Esc` names the key `Esc`. |
| `Consumed` | The answer of the view to a key or to an event of the mouse: `Yes` or `No`. |
| `Mouse`, `MouseKind` | An event of the mouse that a program passes to `DashboardView::handle_mouse`: its kind, its column, and its row. The kinds are `Press`, `Drag`, and `Release` of the left button, `WheelUp`, `WheelDown`, and `Other`. |
| `Variables`, `VariableState` | The value and the choices of each variable. |
| `CollapsedRows` | The row panels that are collapsed. |
| `time_key` | The function that maps a key to a new time range. It takes the steps of the keys `-` and `+` from its parameter `steps`. |
| `variable_key` | The function that maps a key to a new choice of a variable. |
| `row_key` | The function that maps a key to the row panel that it collapses or expands. |
| `full_screen_key` | The function that maps a key to the full screen: the panel that fills the whole area of the panels, or every panel again. The program passes the answer to `DashboardRuntime::set_full_screen`. |
| `DEFAULT_ANSWER_LIMIT` | The longest wait for a data source that states no wait of its own: 60 seconds. |
| `AREA_QUIET_TIME`, `AREA_MAX_HOLD` | An area is the part of the terminal that holds the panels. A new area must stand still for 250 milliseconds before the dashboard runtime takes it. The dashboard runtime holds a new area for 1000 milliseconds or less. |
| `widgets` | A second name for the crate `thunderbox-widgets`. |

### Methods of `DashboardView`

| method | what it does |
|---|---|
| `new` | It returns a view with the default theme and the default marker. |
| `with_theme` | It sets the theme. |
| `with_marker`, `marker` | They set and read the marker of the dashboard. |
| `with_zone`, `clock_zone` | The first gives the zone of a local clock. The second returns the clock of a dashboard, which its field `clock` states, for a row that the program writes itself. |
| `render` | It draws the dashboard inside an area. On the full screen, it draws one panel on the whole area. |
| `dropped_panels` | It returns the number of panels that the renderer drops in an area. |
| `handle_key` | It reads a key, and it returns `Consumed`. |
| `handle_mouse` | It reads an event of the mouse, and it returns `Consumed`. |
| `selected`, `select` | They read and set the selected panel. |
| `set_focused`, `is_focused` | They set and read whether the dashboard has the focus of the person. A view with no focus uses no key. |
| `group`, `set_group` | They read and set the group of a panel. |
| `selection_has_groups`, `menu_is_open` | The first reports whether the panel that a key reaches states `group_by`. The second reports whether the menu of the groups is open. |
| `sort`, `set_sort` | They read and set the column that a key of the sort chose for a panel. |
| `reversed`, `set_reversed` | They read and set the reverse order of the rows of a panel. |
| `selection_sorts` | It reports whether the keys of the sort reach the selected panel. |
| `row_place`, `set_row_place` | They read and set the place of the rows of a panel. |

The method `handle_key` uses these keys:

- `Tab`, `Shift+Tab`, and `m`;
- `Enter` on a panel that states `group_by`, and every key while the menu of
  the groups is open;
- `,`, `<`, `.`, `>`, `i`, and `I` on a table panel or a top panel whose keys
  of the sort are on;
- `PgUp`, `PgDn`, `Home`, and `End` on a table panel or a top panel.

[The command line](command-line.md#the-keys-that-the-crate-thunderbox-dashboard-binds)
states what each key does.

### Rules of a program that holds a dashboard

These rules apply to the async runtime:

- The program gives `DashboardRuntime::new` a `Handle` of its own async runtime
  of tokio.
- That async runtime must hold the timer of tokio. `#[tokio::main]` and
  `Runtime::new` each build such a runtime.
- That async runtime must run a task on a thread other than the thread that
  draws. `Builder::new_multi_thread` builds such a runtime. With a runtime of
  one thread, every panel shows `loading…` for ever, and no error reaches the
  screen.

These rules apply to each wake. A wake is one pass of the loop of the program:

- The program drives the refresh. It calls `DashboardRuntime::tick` from its own
  event loop, because thunderbox starts no timer of its own.
- The program calls `tick` at least ten times each second. It can also wait
  for no longer than the time that `DashboardRuntime::time_until_refresh`
  returns. Each refresh then starts when it is due. A program that ignores that
  time starts each refresh late by a part of its own wait. That error does not
  add up, because the refreshes follow a clock that a late wake does not move.
- A refresh interval that is a whole count of seconds follows the clock of the
  machine. Each refresh is due at a whole multiple of the interval after the
  start of the year 1970 in UTC. It therefore starts on a whole second. Each
  other interval counts from the start of the runtime.
- The program reports the area of the panels with
  `DashboardRuntime::set_panel_area`. It reports the marker with
  `DashboardRuntime::set_marker`, which takes the answer of
  `DashboardView::marker`. The program can call both methods on each wake,
  because the runtime ignores a value that did not change.
- The program changes the time range only after a key press. Each change starts
  a new set of queries, which is the whole group of queries of one refresh. A
  change on each wake stops each set before it answers.

These rules apply to a dashboard and to its data:

- The program starts its view with the marker of the dashboard file. It calls
  `DashboardView::with_marker` with `Dashboard::marker_in_effect`. A panel that
  states its own `marker` keeps it, and the runtime and the view both read that
  field.
- A dashboard that declares no data source accepts any name of a data source. A
  wrong name then appears as an error in each panel, and not as an error before
  the program draws.
- A receiver of `DashboardRuntime::subscribe` reports each new set of answers. A
  receiver that outlives its runtime can report a refresh for ever. A program
  that makes a new runtime must also take a new receiver.

These rules apply to the keys and the mouse:

- thunderbox consumes no key of these four groups: the time range, a variable,
  a row panel, and the full screen. The program passes such a key to
  `time_key`, `variable_key`, `row_key`, or `full_screen_key`. A program
  that wants another map ignores those functions.
- The program passes each key to `full_screen_key` before it passes the key to
  the view. The section
  [Order of the functions that read a key](#order-of-the-functions-that-read-a-key)
  states the whole order.
- While `DashboardView::menu_is_open` returns `true`, the program passes each
  key to `DashboardView::handle_key` before it reads the key itself. The menu
  of the groups takes every key at that time. A program that skips this step
  stops on `q` or `Esc` while the menu shows.
- A program that captures the mouse passes each event to
  `DashboardView::handle_mouse`. The method returns `Consumed::Yes` only when
  the event changed the screen, so the program draws a frame for that event
  alone. The program ends the capture before it restores the terminal, also
  after a panic. The example `full_embed` shows this way.

[Two ways into another program](../explanation/two-ways-into-another-program.md)
gives the reasons.
[ADR 0016](../../contributor/adr/0016-a-program-that-holds-a-dashboard-holds-four-rules.md)
records four of the rules with their measurements.

### Order of the functions that read a key

The keys `q` and `r` belong to the program. The program `thunderbox` reads a key
in this order, and it stops at the first step that takes the key:

1. The program reads `Ctrl+C`, and it stops.
2. The dialog that confirms the stop takes each key while it shows.
3. `DashboardView::handle_key` takes each key while the menu of the groups is
   open.
4. The program takes `q`, which opens the dialog, and `r`, which calls
   `DashboardRuntime::refresh`.
5. `full_screen_key` takes `z`. On the full screen, it also takes `Esc`, `Tab`,
   and `Shift+Tab`.
6. The program takes `Esc`, which opens the dialog.
7. `time_key`, `variable_key`, and `row_key` read the key, in that order.
8. `DashboardView::handle_key` reads each key that no earlier step takes.

The function `full_screen_key` comes before the view, because the view would
move the selection with `Tab` and `Shift+Tab`. Pass the answer of the function
to the runtime, and pass a new panel to the view:

```rust
let snapshot = dash.snapshot();
if let Some(full) = full_screen_key(key, view.selected(), dash.dashboard(), &snapshot) {
    dash.set_full_screen(full);
    if let Some(panel) = full {
        view.select(panel);
    }
}
```

The selection then follows the panel on the screen. While the screen shows every
panel, the function asks for nothing when the key is `Esc`. Your program can
therefore stop on that key there. The example
`crates/thunderbox-dashboard/examples/full_embed.rs` holds this step and the
step of the menu of the groups.

### Example of the second way

This command runs a short example of this way:

```
cargo run -p thunderbox-dashboard --example full_embed
```

This command runs an example that holds a data source of its own:

```
cargo run -p thunderbox-dashboard --example own_source
```

## Crate `thunderbox-core`

| item | what it is |
|---|---|
| `Dashboard` | The dashboard document. `Dashboard::from_toml` reads it, and `Dashboard::validate` checks it. |
| `Panel`, `PanelKind`, `GridPos`, `Target`, `Variable`, `SourceDecl`, `Align` | The parts of a dashboard. `Target::below` states that a chart draws the series of a target below its zero line, and `Panel::diverges` tells if a panel holds such a target. `Panel::reduce` holds `None` when the file names no step, and `Panel::reduce_in_effect` returns the step or `Reduce::Last`. |
| `Part`, `PartKind`, `GridOrder`, `Limit` | The parts of a cell (`label`, `chart`, `bar`, and `value`) of a grid panel, the order in which the cells fill the panel, and the smallest and the largest count of columns or of rows. A `Panel` holds its parts in the field `parts`. |
| `GRID_COLUMNS` | The width of the grid: 24 columns. |
| `Frame`, `Field`, `FieldConfig`, `Values`, `Threshold` | The answer of a data source, and the configuration of a column. A `Frame` holds the field `target`, which the runtime sets to the name of the target that the frame answers. A data source never sets that field. `FieldConfig` holds the unit, the decimal places, the scale, the short form, the form in bits, the range, the thresholds, the width, and the weight of a column. `FieldConfig::flex` states the weight of the column in the share of the free room of a table panel or a top panel. A column that states no weight has the weight 1. `FieldConfig::below` states that a diverging chart draws the column below its zero line. |
| `Query`, `QueryRequest`, `SourceUid` | A query, and the context that a data source needs to answer it. The section [Fields of `QueryRequest`](#fields-of-queryrequest) lists the context. |
| `max_data_points` | The function that returns the point limit of a panel. |
| `Reduce` | The step that reduces a column of numbers to one number. |
| `Scale` | The scale that writes a count of bytes: `Iec` or `Si`. |
| `BarHeight` | The height of the bars of a bar gauge panel: `Full`, `Half`, `Third`, or `Line`. The field `bar` of a panel and of a part holds it. |
| `BITS_IN_A_BYTE` | The number of bits in one byte: 8. The input unit and the form in bits use it. |
| `Gradient`, `AxisGradient` | The gradient of a chart or of a number: the colours, the levels, and the blend. `AxisGradient` is a gradient that knows the two ends of its range, and it returns the colour of one value. |
| `GradientColor`, `COLOR_NAMES` | One colour of a gradient, and the list of the 16 names that a gradient can state. |
| `InputUnit`, `INPUT_UNITS` | The input unit of a target, with its factor, and the list of the twenty texts that a target can state. |
| `TimeGrid` | A grid of time that does not move with a window. `TimeGrid::exact` and `TimeGrid::round` build it. `step_of` returns the step that holds a moment, and `reduce_to_largest` keeps the largest sample of each step. `largest_of_each_step` applies the same rule to an iterator, and it copies no sample. The data sources `sysinfo` and `testdata` use it to reduce their points, and `sysinfo` reduces a stack group by the largest sum of one sample on the same grid, and the time series panel uses it to put each point on a column. |
| `StepWidth` | The width of one step of the grid of time of a chart: the exact step, or a round step. The field `step` of a `Panel` holds it. |
| `Marker` | The glyph that a chart draws a point with. The field `marker` of a `Dashboard` and the field `marker` of a time series `Panel` hold it, and `Dashboard::marker_in_effect` returns the marker that the dashboard starts with. The crate `thunderbox-widgets` exports the type again. |
| `TimeRange`, `RelativeTime`, `TimeWindow`, `Timestamp` | The time range, a moment, a window, and a count of milliseconds after the Unix epoch. |
| `MIN_SPAN_MS`, `MAX_SPAN_MS` | The narrowest and the widest time range that the keys give, and that `TimeRange::validate` accepts. |
| `RangeSteps`, `DEFAULT_RANGE_STEPS` | The steps of the width that the keys `-` and `+` move the time range along: `Default`, `PowersOfTwo`, or `List`. The field `range_steps` of a dashboard states them, and `Dashboard::range_steps_in_effect` returns the steps that apply. The methods `wider` and `narrower` hold the rule of the keys. |
| `now_ms`, `parse_duration_ms` | The functions that read the clock, and that read a duration. `parse_duration_ms` returns an error for a duration that does not fit. |
| `legend` | The module that applies a pattern. |
| `variable` | The module that puts the value of a variable into a query. |
| `Error`, `Result` | The error of this crate. A data source returns the variant `Error::Query` with a text. The panel writes `The data source returned an error.` before that text. |

### Fields of `QueryRequest`

| field | what it holds |
|---|---|
| `query` | The query. Its field `expr` holds the text of the target, with the value of each variable in its place. Its field `source` holds the name of the data source. |
| `from`, `to` | The two ends of the window, in milliseconds after the Unix epoch. |
| `now` | The present moment. It is not equal to `to` when a person moved the window. A data source that measures a value gives the new sample this time. |
| `max_data_points` | The [point limit](data-sources/README.md#the-point-limit), which is 1 or more. |
| `step_ms` | The width of the window divided by the point limit, in milliseconds. It is rounded down, and it is 1 or more. Points at this distance can therefore pass the limit. |
| `reduce` | The step of a panel that shows one number for each series, or `None`. A data source can write the number of that step into `Field::reduced`, and `Field::reduce` returns it to the panel. |

## Crate `thunderbox-source`

| item | what it is |
|---|---|
| `DataSource` | The trait that every data source implements. |
| `SourceDescriptor` | The name of a data source, and the operations that it supports. |
| `Registry` | The data sources of a dashboard, by name. |

A program that holds a dashboard can supply a data source of its own. It
implements `DataSource`, and it adds the data source to a `Registry`. The guide
[Write a data source of your own](../how-to/write-a-data-source-of-your-own.md)
gives the steps.

### Methods of a data source

These are the methods of the trait `DataSource`. The trait needs the macro of the
crate `async-trait`.

| method | what it does |
|---|---|
| `descriptor` | It returns a `SourceDescriptor`. The dashboard runtime calls it for each query, so it must be fast. |
| `query` | It takes a `QueryRequest`, and it returns a list of frames or an error. An empty list makes the panel show `no data`. |
| `label_values` | It takes the text `expr` of the query of a variable as a `&str`, and it returns the choices as a `Vec<String>` or an error. The default returns an empty list. The dashboard runtime calls it only when the descriptor states `with_label_values`. |

These are the methods that make a `SourceDescriptor`:

| method | what it states |
|---|---|
| `new` | The kind and the name of the data source. |
| `with_answer_limit` | The [longest wait](data-sources/README.md#the-longest-wait) for one query. |
| `with_label_values` | The data source returns choices for a variable. |
| `downsampling` | The data source reduces its points to the point limit. thunderbox reduces no points itself, with this statement or without it. |

A `Registry` starts empty with `new`. The methods `with` and `insert` each add one
data source under a name. A second data source of the same name replaces the first
one.

### Duties of a data source

A data source has five duties:

1. It gives each column a name that is different from the name of every other
   column of the answer.
2. It attaches one label to the column for each property that separates one
   series from another. The host and the job are two examples. When the names of
   the columns already separate the series, it also states a short name in
   `FieldConfig::display_name`. A legend otherwise writes the labels after the name
   of the column.
3. It ends every query in a limited time, and it returns an error when it cannot
   answer. A data source that reads another machine states its longest time in
   `SourceDescriptor::answer_limit`.
4. It returns the moments of the time column in order, from the oldest to the
   newest.
5. It gives every column of one `Frame` the same number of rows.

The dashboard runtime checks the fifth duty, and it applies the limit of the third
duty. It checks no other duty, so a fault there can give a wrong screen with no error.

The dashboard runtime can stop a query only at an await point, which is a place
where an `async` function waits. A query that blocks its thread runs to its end, and
the limit does not stop it. Such a query also stops each other query of that thread.
The function `tokio::task::spawn_blocking` moves such work to another thread. The
limit ends the wait of the panel, and that work still runs to its end. A program that
drops its async runtime also waits for that work.

A data source applies no pattern of the field `legend`. The crate
`thunderbox-dashboard` applies the pattern after the answer.
[ADR 0012](../../contributor/adr/0012-the-five-duties-of-a-data-source.md)
states the reason for each duty.

## Crates of the data sources

| crate | items | options |
|---|---|---|
| `thunderbox-source-sysinfo` | `SysinfoSource`, `KIND`, which holds `"sysinfo"`, `UsageReader`, and `Usage`. | [Options of sysinfo](data-sources/sysinfo.md#options) |
| `thunderbox-source-testdata` | `TestData`, and `KIND`, which holds `"testdata"`. | [Options of testdata](data-sources/testdata.md#options) |
| `thunderbox-source-prometheus` | `Prometheus`, `Settings`, `KIND`, which holds `"prometheus"`, and `DEFAULT_URL`, which holds `"http://127.0.0.1:9090"`. | [Options of prometheus](data-sources/prometheus.md#fields-and-the-options) |

Each data source offers the function `from_declaration`. That function makes the
data source from a `[source.NAME]` table of a dashboard.

### Types `UsageReader` and `Usage`

A program that embeds the crate `thunderbox-source-sysinfo` can read the load
average of the machine and the usage of its own process. The type `UsageReader`
reads them with its method `read`, and the type `Usage` holds the numbers of one
read:

| field of `Usage` | what it holds |
|---|---|
| `load` | The load average for 1, 5, and 15 minutes. |
| `cpu` | The share of the processor that the process used since the read before. A value of 100 is one whole core, as in the column `cpu` of the query `processes`. |
| `memory` | The memory of the process in physical memory, in bytes. |

- A number that the machine does not give is `NaN`.
- `UsageReader::new` refreshes the process one time, so the first read reports
  the share since that call.
- Each read refreshes the process of the caller alone. It never lists the
  processes of the machine.

The program `thunderbox` uses these types for the load average of its
[title bar](command-line.md#title-bar). It also uses them for the
[footprint](command-line.md#footprint-of-the-program) of its status row.

## Pages that give the reason

- [Put a panel inside your program](../tutorials/put-a-panel-inside-your-program.md)
  uses the first way.
- [Put a dashboard inside your program](../tutorials/put-a-dashboard-inside-your-program.md)
  uses the second way.
- [Architecture decision record 0004](../../contributor/adr/0004-design-for-the-way-inside-another-program-first.md)
  states why the design starts from the way inside another program.
- [Architecture decision record 0016](../../contributor/adr/0016-a-program-that-holds-a-dashboard-holds-four-rules.md)
  states the four rules of a program that holds a dashboard.
