//! The count of the allocations of one frame, held to a budget.
//!
//! An allocation is one request for memory on the heap. A frame is one
//! complete draw of the cells of the screen. Each test here draws the panels of
//! one dashboard with [`DashboardView::render`], and it counts the allocations
//! of one draw. The count must equal the budget of that frame. A count above
//! the budget returns an error, and so does a count below it.
//!
//! The test counts allocations, and it measures no bytes and no time. The bytes
//! change with the release of Rust, and the time changes with the machine.
//!
//! Cargo builds each file under `tests` as a program of its own. The allocator
//! of this file counts, and it replaces the allocator of this program alone. No
//! other test reads it.
//!
//! ADR 0176 in `docs/contributor/adr` records the decision.

#![deny(clippy::undocumented_unsafe_blocks)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, PanelKind};
use thunderbox_dashboard::widgets::{LOADING, NO_DATA, Theme};
use thunderbox_dashboard::{DashboardRuntime, DashboardView, PanelState, Snapshot};
use thunderbox_source::Registry;
use thunderbox_source_testdata::TestData;

mod common;

/// The budget of the dashboard of the scene `app` on a terminal of 110 by 32
/// cells.
const APP_BUDGET: u64 = 8_110;

/// The budget of the dashboard of the scene `app` on a terminal of 200 by 60
/// cells.
const APP_LARGE_BUDGET: u64 = 15_089;

/// The budget of the dashboard that holds a panel of each kind.
const EVERY_KIND_BUDGET: u64 = 3_521;

thread_local! {
    /// `true` while this thread draws a frame that a test counts.
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    /// The allocations that this thread made while it counted.
    static COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Adds one allocation to the count, when this thread counts.
///
/// The count holds the allocations of the thread of the draw alone. The data
/// sources answer on the threads of tokio, and `cargo test` runs the other
/// tests of this file on threads of their own. A count of every thread would
/// therefore change from one run to the next.
///
/// The function allocates nothing. Each cell holds a value of a `Copy` type and
/// needs no destructor.
fn note() {
    let _ = COUNTING.try_with(|counting| {
        if counting.get() {
            let _ = COUNT.try_with(|count| count.set(count.get() + 1));
        }
    });
}

/// The allocator of this test program.
///
/// It passes each request to the allocator of the system, and it calls
/// [`note`] for each request of new memory: `alloc`, `alloc_zeroed`, and
/// `realloc`. A request to free memory is not an allocation, so `dealloc`
/// counts nothing.
struct Counting;

// SAFETY: Each method passes its arguments to `System` with no change, and it
// returns the result of `System` with no change. Each method therefore keeps
// the contract of `GlobalAlloc` that `System` keeps. The function `note`
// allocates nothing, so no method calls the allocator again.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: The caller keeps the contract of `GlobalAlloc::alloc`, and
        // this call passes the same layout.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note();
        // SAFETY: The caller keeps the contract of
        // `GlobalAlloc::alloc_zeroed`, and this call passes the same layout.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note();
        // SAFETY: The caller keeps the contract of `GlobalAlloc::realloc`.
        // `System` allocated `ptr`, because this allocator passes each request
        // to `System`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: The caller keeps the contract of `GlobalAlloc::dealloc`.
        // `System` allocated `ptr`, because this allocator passes each request
        // to `System`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs `work` on this thread, and returns the count of its allocations.
fn count(work: impl FnOnce()) -> u64 {
    COUNT.with(|count| count.set(0));
    COUNTING.with(|counting| counting.set(true));
    work();
    COUNTING.with(|counting| counting.set(false));
    COUNT.with(Cell::get)
}

/// The window of each counted frame, in milliseconds since 1970.
///
/// The data of testdata follows the window. A window that follows the clock
/// gives other data on each run, and a different count. This window is fixed,
/// so each run counts the same data.
const FIXED_WINDOW: &str = "from = \"1767225480000\"\nto = \"1767225600000\"";

/// The window of the dashboard inside the program.
const CLOCK_WINDOW: &str = "from = \"now-2m\"\nto = \"now\"";

/// Returns the text with each place of `from` replaced with `to`.
///
/// # Panics
///
/// Panics when `from` is not in the text, because the dashboard then changed
/// under the change.
fn replace(text: &str, from: &str, to: &str) -> String {
    assert!(
        text.contains(from),
        "The dashboard does not hold the text {from:?}. Correct the change."
    );
    text.replace(from, to)
}

/// Returns the dashboard of the scene `app`, with the fixed window.
///
/// The file `app_scene.toml` holds the changes from the dashboard inside the
/// program. `scripts/record-demo.py` reads the same file, so the scene and this
/// test draw the same dashboard.
fn app_dashboard() -> String {
    let changes: toml::Table = toml::from_str(include_str!("app_scene.toml"))
        .expect("The file app_scene.toml must be correct TOML.");
    let list = changes["replace"]
        .as_array()
        .expect("The file app_scene.toml must hold a list `replace`.");
    let mut text = include_str!("../../thunderbox/src/default.toml").to_string();
    for change in list {
        let text_of = |key: &str| {
            change[key]
                .as_str()
                .expect("Each change must hold the texts `from` and `to`.")
                .to_string()
        };
        text = replace(&text, &text_of("from"), &text_of("to"));
    }
    replace(&text, CLOCK_WINDOW, FIXED_WINDOW)
}

/// The dashboard that holds one panel of each kind of [`PanelKind`].
///
/// The row panel holds the panels below it, and it draws one line. Each other
/// panel reads the data source testdata.
const EVERY_KIND: &str = r#"
title = "every kind"
title_padding = "corners"

[time]
from = "1767225480000"
to = "1767225600000"

[source.test]
kind = "testdata"
seed = 7
series = 3

[[panel]]
title = "a row"
kind = "row"
grid = { x = 0, y = 0, w = 24, h = 1 }

[[panel]]
title = "a chart"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 1, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "random_walk"

[[panel]]
title = "a number"
kind = "stat"
unit = "percent"
grid = { x = 8, y = 1, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "a gauge"
kind = "gauge"
unit = "percent"
min = 0
max = 100
grid = { x = 16, y = 1, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "random_walk"

[[panel]]
title = "bars"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 8, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "random_walk"

[[panel]]
title = "a table"
kind = "table"
unit = "percent"
decimals = 0
grid = { x = 8, y = 8, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "cpu.cores"
legend = "C{{core}}"

[[panel]]
title = "processes"
kind = "top"
sort = "cpu"
grid = { x = 16, y = 8, w = 8, h = 7 }
[[panel.target]]
source = "test"
expr = "processes"

[[panel]]
title = "cores"
kind = "grid"
by = "core"
grid = { x = 0, y = 15, w = 12, h = 7 }
[[panel.target]]
name = "load"
source = "test"
expr = "cpu.cores"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0

[[panel]]
title = "a strip"
kind = "strip"
grid = { x = 12, y = 15, w = 12, h = 7 }
[[panel.target]]
name = "walk"
source = "test"
expr = "random_walk"
[[panel.target]]
name = "wave"
source = "test"
expr = "sine"
[[panel.chart]]
title = "walk"
targets = ["walk"]
unit = "percent"
[[panel.chart]]
title = "wave"
targets = ["wave"]
unit = "percent"
"#;

/// Each kind of [`PanelKind`], in the order of [`place_of`].
const KINDS: [PanelKind; 9] = [
    PanelKind::TimeSeries,
    PanelKind::Stat,
    PanelKind::Gauge,
    PanelKind::BarGauge,
    PanelKind::Table,
    PanelKind::Top,
    PanelKind::Row,
    PanelKind::Grid,
    PanelKind::Strip,
];

/// Returns the place of a kind in [`KINDS`].
///
/// The match holds no arm for every other kind. A new kind of [`PanelKind`]
/// therefore stops the build of this test. Give the new kind the next place
/// here, add it to [`KINDS`], and add a panel of that kind to a counted frame.
const fn place_of(kind: PanelKind) -> usize {
    match kind {
        PanelKind::TimeSeries => 0,
        PanelKind::Stat => 1,
        PanelKind::Gauge => 2,
        PanelKind::BarGauge => 3,
        PanelKind::Table => 4,
        PanelKind::Top => 5,
        PanelKind::Row => 6,
        PanelKind::Grid => 7,
        PanelKind::Strip => 8,
    }
}

/// Returns a registry that holds one data source for each declaration.
fn registry_of(dashboard: &Dashboard) -> Registry {
    let mut registry = Registry::new();
    for (uid, declaration) in &dashboard.sources {
        let source = TestData::from_declaration(declaration)
            .expect("Each data source of a counted frame must be testdata.");
        registry.insert(uid.clone(), Arc::new(source));
    }
    registry
}

/// Returns the view that the program `thunderbox` draws for the dashboard.
///
/// This is a copy of `view_of` in `crates/thunderbox/src/main.rs`. The title
/// padding and the marker change the count, so the test draws the view that a
/// person sees.
fn view_of(dashboard: &Dashboard) -> DashboardView {
    DashboardView::new()
        .with_theme(Theme {
            title_padding: dashboard.title_padding.clone(),
            ..Theme::default()
        })
        .with_marker(dashboard.marker_in_effect())
}

/// Returns the text that the buffer holds.
fn text_of(buf: &Buffer) -> String {
    buf.content().iter().map(|cell| cell.symbol()).collect()
}

/// Checks that each panel of the frame stands on the screen and shows data.
///
/// A panel that shows no data makes fewer allocations, so a frame with such a
/// panel would count less than a frame of the program. So does a panel that
/// the renderer drops. A row panel shows no data, so the function reads only
/// its title.
///
/// # Panics
///
/// Panics in each of these conditions:
///
/// - the buffer does not hold the title of a panel;
/// - a panel waits for its first answer;
/// - a panel holds an error;
/// - the buffer holds [`LOADING`] or [`NO_DATA`].
fn check_data(name: &str, dashboard: &Dashboard, snapshot: &Snapshot, buf: &Buffer) {
    let text = text_of(buf);
    assert_eq!(
        dashboard.panels.len(),
        snapshot.panels.len(),
        "The snapshot of the frame {name:?} must hold one state for each panel."
    );
    for (panel, state) in dashboard.panels.iter().zip(&snapshot.panels) {
        assert!(
            text.contains(&panel.title),
            "The panel {:?} of the frame {name:?} must stand on the screen.",
            panel.title
        );
        if panel.kind == PanelKind::Row {
            continue;
        }
        assert!(
            matches!(state, PanelState::Ready(_)),
            "The panel {:?} of the frame {name:?} must show data. Its state is {state:?}.",
            panel.title
        );
    }
    assert!(
        !text.contains(LOADING),
        "The frame {name:?} must show no panel that waits for data."
    );
    assert!(
        !text.contains(NO_DATA),
        "The frame {name:?} must show no panel without data."
    );
}

/// Draws one frame of the dashboard, and returns the count of its allocations.
///
/// The area of the panels is `width` by `height` cells, at row 1. The program
/// gives the panels that area on a terminal two rows higher, with the title
/// bar above it and the status row below it. The count does not hold the
/// title bar, the row of the variables, or the status row.
///
/// The function first waits for the answers of the area. It then draws the
/// frame three times. The first draw of a new view gives a different count on
/// each run, so the function returns the count of the second draw. The third
/// draw must give the same count.
async fn count_frame(name: &str, text: &str, width: u16, height: u16) -> u64 {
    let dashboard = Dashboard::from_toml(text).expect("A counted dashboard must be correct.");
    let registry = registry_of(&dashboard);
    let mut runtime = DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    common::settle(&runtime).await;
    let area = Rect::new(0, 1, width, height);
    // The program reports the area after its first frame. The data sources
    // then answer with one point for each column of each panel.
    runtime.set_panel_area(area.as_size());
    common::settle(&runtime).await;

    let snapshot = runtime.snapshot();
    let dashboard = runtime.dashboard();
    let view = view_of(dashboard);
    let screen = Rect::new(0, 0, width, height + 2);
    let draw = || {
        let mut buf = Buffer::empty(screen);
        let allocations = count(|| view.render(dashboard, &snapshot, area, &mut buf));
        (allocations, buf)
    };
    let _ = draw();
    let (second, buf) = draw();
    let (third, _) = draw();
    check_data(name, dashboard, &snapshot, &buf);
    assert_eq!(
        second, third,
        "Two draws of the frame {name:?} with the same data must make the same \
         count. The second draw made {second} allocations, and the third draw \
         made {third}."
    );
    second
}

/// Checks that the count of a frame equals its budget.
///
/// # Panics
///
/// Panics when the count differs from the budget. The message names the
/// frame, the count, and the budget.
fn check_budget(name: &str, allocations: u64, budget: u64) {
    assert!(
        allocations == budget,
        "The frame {name:?} made {allocations} allocations, and its budget is \
         {budget}. A change that means this cost writes {allocations} as the \
         budget in crates/thunderbox-dashboard/tests/allocations.rs. Its commit \
         message gives the old count {budget} and the new count {allocations}."
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_of_the_scene_app_on_110_by_32_cells_keeps_its_budget() {
    let name = "app, 110 by 32 cells";
    let allocations = count_frame(name, &app_dashboard(), 110, 30).await;
    check_budget(name, allocations, APP_BUDGET);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_of_the_scene_app_on_200_by_60_cells_keeps_its_budget() {
    let name = "app, 200 by 60 cells";
    let allocations = count_frame(name, &app_dashboard(), 200, 58).await;
    check_budget(name, allocations, APP_LARGE_BUDGET);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_with_a_panel_of_each_kind_keeps_its_budget() {
    let name = "every kind, 110 by 32 cells";
    let allocations = count_frame(name, EVERY_KIND, 110, 30).await;
    check_budget(name, allocations, EVERY_KIND_BUDGET);
}

#[test]
fn each_kind_of_panel_has_its_own_place_in_the_list() {
    for (place, kind) in KINDS.iter().enumerate() {
        assert_eq!(
            place_of(*kind),
            place,
            "The kind {kind:?} must stand at its own place in KINDS."
        );
    }
}

#[test]
fn a_counted_frame_holds_a_panel_of_each_kind() {
    let mut found = [false; KINDS.len()];
    for text in [app_dashboard().as_str(), EVERY_KIND] {
        let dashboard = Dashboard::from_toml(text).expect("A counted dashboard must be correct.");
        for panel in &dashboard.panels {
            found[place_of(panel.kind)] = true;
        }
    }
    for (kind, found) in KINDS.iter().zip(found) {
        assert!(
            found,
            "No counted frame holds a panel of the kind {kind:?}."
        );
    }
}

#[test]
fn the_app_dashboard_reads_testdata_alone_and_a_fixed_window() {
    let text = app_dashboard();
    let dashboard = Dashboard::from_toml(&text).expect("The app dashboard must be correct.");
    assert!(
        dashboard
            .sources
            .values()
            .all(|declaration| declaration.kind == thunderbox_source_testdata::KIND),
        "The app dashboard must read testdata alone."
    );
    assert!(
        text.contains(FIXED_WINDOW) && !text.contains(CLOCK_WINDOW),
        "The app dashboard must read the fixed window."
    );
}
