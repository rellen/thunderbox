# ADR 0176: The allocations of a frame have a budget that a test holds

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-16 |
| Source | A request of the owner of the project, on 2026-12-16. The owner then chose "Own unsafe impl", "Shared TOML file", "Program's view", and "PR for each" from the questions of the agent. |
| Code | `crates/thunderbox-dashboard/tests/allocations.rs`, the allocator `Counting`, the functions `note`, `count`, `count_frame`, `check_data`, `check_budget`, `app_dashboard`, `view_of`, and `place_of`, and the constants `APP_BUDGET`, `APP_LARGE_BUDGET`, `EVERY_KIND_BUDGET`, `EVERY_KIND`, `KINDS`, and `FIXED_WINDOW`; `crates/thunderbox-dashboard/tests/app_scene.toml`; the function `apply_changes` and the constant `APP_DASHBOARD` in `scripts/record-demo.py` |
| Tests | `a_frame_of_the_scene_app_on_110_by_32_cells_keeps_its_budget`, `a_frame_of_the_scene_app_on_200_by_60_cells_keeps_its_budget`, `a_frame_with_a_panel_of_each_kind_keeps_its_budget`, `each_kind_of_panel_has_its_own_place_in_the_list`, `a_counted_frame_holds_a_panel_of_each_kind`, and `the_app_dashboard_reads_testdata_alone_and_a_fixed_window`, all in `crates/thunderbox-dashboard/tests/allocations.rs` |
| Related | [ADR 0094](0094-the-program-draws-a-frame-only-when-the-screen-can-change.md), [ADR 0148](0148-a-module-of-the-data-source-sysinfo-reads-the-memory-statistics-of-macos-with-unsafe-code.md) |

## Context

A frame is one complete draw of the cells of the screen. An allocation is one
request for memory on the heap. The heap is the memory that a program asks for
while it runs. Each such request goes through the global allocator, and the
trait `std::alloc::GlobalAlloc` describes that allocator.

ADR 0094 made the program draw a frame only when the screen can change. No
test measured the cost of the frame that it does draw. A change that added one
allocation for each cell of the panels passed every check. The panels of the
scene `app` hold 3,300 cells, so such a change adds about 40 percent to the
count of a frame. That is INFERRED from the counts below.

The cost of a frame is low today. The request measured a later draw at 1.7 to
2.7 milliseconds in a release build, on Linux x86_64. The whole program used
about 0.1 seconds of processor time in 20 seconds of a release build.

## Decision

1. A test file of the crate `thunderbox-dashboard`,
   `tests/allocations.rs`, installs an allocator that counts. It counts the
   allocations of one call of `DashboardView::render`. A frame of the panels
   has one budget, and its count must equal that budget.
2. The test counts three frames:
   - the dashboard of the scene `app` on a terminal of 110 by 32 cells, with
     the panels in 110 by 30 cells at row 1;
   - the same dashboard on a terminal of 200 by 60 cells, so that a cost that
     grows with the area shows;
   - a dashboard that holds one panel of each of the nine kinds of
     `PanelKind`, on 110 by 32 cells.
3. A count above its budget returns an error, and so does a count below it.
   The message names the frame, the count, and the budget. It also tells the
   person to write the new count as the budget. The commit message then gives
   the old count and the new count.
4. Each panel of a counted frame must stand on the screen and show data. The
   test returns an error in each of these conditions:
   - a panel waits for its first answer;
   - a panel holds an error;
   - the buffer holds `loading…` or `no data`.

   A row panel shows no data, so the test reads only its title.
5. The test draws the view of the program: the title padding and the marker
   of the dashboard. The function `view_of` of the test is a copy of `view_of`
   in `crates/thunderbox/src/main.rs`.
6. The test counts allocations alone. It states no budget of bytes and no
   limit of time.
7. The match of the function `place_of` holds no arm for every other kind. A
   new kind of `PanelKind` therefore stops the build of the test. The test
   `a_counted_frame_holds_a_panel_of_each_kind` then fails until a counted
   frame holds the new kind.
8. The file `crates/thunderbox-dashboard/tests/app_scene.toml` holds the
   changes that make the dashboard of the scene `app` from
   `crates/thunderbox/src/default.toml`. Each change replaces each place of a
   text with another text. `scripts/record-demo.py` and the test both read
   that file. Each reader returns an error when a text of a change is not in
   the dashboard.

### The answers to the traps

- **The threads of one process.** `cargo test` runs the tests of one file on
  several threads, and the runtime of the dashboard runs threads of tokio. The
  allocator counts only while a thread-local switch of the thread is on. The
  function `count` turns the switch on for the draw alone, and a thread-local
  counter holds the count. The allocations of every other thread therefore
  reach no count.
- **One allocator for a whole test program.** Cargo builds each file under
  `tests` as a program of its own. The allocator that counts therefore
  replaces the allocator of `tests/allocations.rs` alone. A module of the library would
  share one program with every unit test of the crate.
- **Unsafe code.** The owner chose an `unsafe impl GlobalAlloc` in the test
  file, and no new crate. ADR 0148 limits the `unsafe` code of the product to
  one module, and the tests already hold `unsafe` code of their own. Each
  method passes its request to `System` with no change. A `// SAFETY:` comment
  stands before each `unsafe` block and before the `unsafe impl`. The file
  turns on the lint `clippy::undocumented_unsafe_blocks` with `#![deny(...)]`.
  The function `note` allocates nothing, because each thread-local cell holds a
  `Copy` value with no destructor.
- **A window that follows the clock, and the first draw.** The test replaces
  the window `now-2m` to `now` with a fixed window, because the data of
  testdata follows the window. It draws each frame three times. It counts the
  second draw, and the third draw must give the same count. The first draw of
  a new view gives a different count on each run. Nobody has measured the
  cause.
- **The bytes change with the release.** The test holds no budget of bytes.
- **macOS and Linux.** The counts of the program view come from macOS arm64.
  On this Mac, the plain view gave the counts that the request measured on
  Linux x86_64. The first run of the workflow then passed the same budgets on
  Linux x86_64. The counts of the program view are therefore the same there.
- **A second copy of the changes of the scene `app`.** The file
  `app_scene.toml` holds the one copy. It stands under `crates`, because the
  build of the flake copies only `Cargo.toml`, `Cargo.lock`, `crates`, and
  `dashboards`, and its check phase runs `cargo test`.

## Consequences

- A change to the code that draws a panel can change a count. The change then
  writes the new budget in the same commit, and its commit message gives the
  old count and the new count. `docs/contributor/guide.md` states that step.
- Two branches that each change the code that draws both change a budget. The second
  rebase must count again. A merge of the two texts of a budget is not
  enough.
- A new release of ratatui or of the standard library can change a count with
  no change of this project.
- The count holds no title bar, no row of the variables, no status row, and
  no bytes that ratatui writes to the terminal.
- A count measures allocations, not time. A change can lower the count and
  still take more time.
- `toml` is a new dev-dependency of the crate `thunderbox-dashboard`.
  `thunderbox-core` already uses it, so `Cargo.lock` gains one line and no
  package.
- `scripts/record-demo.py` needs Python 3.11 or later, because it reads TOML
  with the module `tomllib`. The shell of the flake holds Python 3.14.
- `view_of` of the test is a copy. A change to `view_of` of the program must
  reach the copy too.

## Measurements

All measurements ran on macOS arm64, on 2026-12-16, in a checkout of `main` at
`7c5b94e` with this change. Each one used release 1.100.1 in a debug build,
unless its line states another build or another release.

| frame | allocations | bytes, release 1.100.1 | bytes, release 1.88.0 |
|---|---|---|---|
| the scene `app`, 110 by 30 cells of panels | 8,481 | 1,624,375 | 1,624,447 |
| the scene `app`, 200 by 58 cells of panels | 15,406 | 4,107,971 | 4,108,043 |
| a panel of each kind, 110 by 30 cells of panels | 3,521 | 631,059 | 634,299 |

- A release build gave the same three counts, and so did release 1.88.0.
- The test file passed in 20 runs of 20.
- The workflow run 49656995251 of pull request 223 passed the three budgets
  in each of its four jobs: Linux x86_64 and macOS, each with release 1.100.1
  and with release 1.88.0.
- A probe drew the first frame of the scene `app` before it reported the
  area. The first draw of a new view made 11,783, 11,782, and 11,820
  allocations in three runs. Each later draw made 8,439 in each run.
- A probe drew the plain view of `DashboardView::new`, with no title padding
  and no marker. It counted 8,240 and 15,189 allocations for the two frames of
  the scene `app`. The request counted the same two numbers on Linux x86_64
  with release 1.100.1 and release 1.88.0.
- The same probe, with the window `now-2m` to `now`, counted 8,449 and 8,441
  in two runs.

The test of the rules of section 4.3 of `CLAUDE.md` gave these results:

| change | tests that failed |
|---|---|
| `render` keeps a `Vec` with a capacity of one until it returns | the three tests of a budget: 8,482 for 8,481, 15,407 for 15,406, and 3,522 for 3,521 |
| `APP_BUDGET` is 8,480 | `a_frame_of_the_scene_app_on_110_by_32_cells_keeps_its_budget` |
| `APP_BUDGET` is 8,482 | `a_frame_of_the_scene_app_on_110_by_32_cells_keeps_its_budget` |
| the test draws before the first answer | the three tests of a budget, each with a panel in the state `Loading` |
| the allocator counts on every thread while any test counts | In 20 runs, 59 of 60 tests of a budget failed. The counts of one frame of the scene `app` on 110 by 32 cells were 9,961 to 27,735. |

## Designs that the project rejected

- **A budget of bytes.** The bytes changed with the release: 1,624,375 with
  release 1.100.1 and 1,624,447 with release 1.88.0. The workflow runs both
  releases, so one budget of bytes fails in one of them.
- **A limit of time.** A time changes with the machine and with its load. A
  limit that passes on a slow runner of the workflow does not see a change
  that doubles the time on a fast machine.
- **A budget that a count can stay below.** A budget above its count lets a
  later change add that many allocations with no error. The test then guards
  less with each change that lowers a count.
- **A count of every thread.** The data sources and the other tests allocate
  at the same time. The section 4.3 run above gave a different count on each
  run.
- **A test inside the library.** A `#[global_allocator]` in a module of unit
  tests replaces the allocator of every unit test of the crate.
- **The crate `allocation-counter`.** It counts on each thread, and it has no
  dependencies. It adds one package to `Cargo.lock`, and it still holds
  `unsafe` code. The owner chose the code of the project instead, as in ADR
  0148.
- **The crate `stats_alloc`.** It counts every thread in one global counter.
- **The crate `dhat`.** It counts every thread, and it has eight direct
  dependencies.
- **The plain view of `DashboardView::new`.** It draws no title padding and no
  marker, so it counts a frame that no person sees. The owner chose the view of
  the program.
- **A second copy of the changes of the scene `app` in the test.** A change to
  one copy then leaves the other copy as it was.
