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

use ratatui_core::buffer::Buffer;
use thunderbox_core::Dashboard;

mod common;
mod frames;

use frames::{
    EVERY_KIND, FIXED_WINDOW, KINDS, area_of, check_data, missing_kinds, place_of, replace,
    screen_of, start, view_of,
};

/// The budget of the dashboard of the scene `app` on a terminal of 110 by 32
/// cells.
const APP_BUDGET: u64 = 8_217;

/// The budget of the dashboard of the scene `app` on a terminal of 200 by 60
/// cells.
const APP_LARGE_BUDGET: u64 = 15_350;

/// The budget of the dashboard that holds a panel of each kind.
const EVERY_KIND_BUDGET: u64 = 3_625;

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

/// The window of the dashboard inside the program.
const CLOCK_WINDOW: &str = "from = \"now-2m\"\nto = \"now\"";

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
    let mut text = include_str!("../../thunderbox/src/floc.toml").to_string();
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

/// Draws one frame of the dashboard, and returns the count of its allocations.
///
/// The area of the panels is the area of [`area_of`]. The count does not hold
/// the title bar, the row of the variables, or the status row.
///
/// The function first waits for the answers of the area. It then draws the
/// frame three times. The first draw of a new view gives a different count on
/// each run, so the function returns the count of the second draw. The third
/// draw must give the same count.
async fn count_frame(name: &str, text: &str, width: u16, height: u16) -> u64 {
    let runtime = start(text, width, height).await;
    let snapshot = runtime.snapshot();
    let dashboard = runtime.dashboard();
    let view = view_of(dashboard);
    let area = area_of(width, height);
    let screen = screen_of(width, height);
    let draw = || {
        let mut buf = Buffer::empty(screen);
        let allocations = count(|| view.render(dashboard, &snapshot, area, &mut buf));
        (allocations, buf)
    };
    let _ = draw();
    let (second, buf) = draw();
    let (third, _) = draw();
    if let Err(error) = check_data(name, dashboard, &snapshot, &buf) {
        panic!("{error}");
    }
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
    let missing = missing_kinds(&[app_dashboard().as_str(), EVERY_KIND]);
    assert!(
        missing.is_empty(),
        "No counted frame holds a panel of these kinds: {missing:?}."
    );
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
