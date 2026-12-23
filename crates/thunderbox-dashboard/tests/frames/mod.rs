//! The frames that the tests of a whole frame draw.
//!
//! A frame is one complete draw of the cells of the screen. Two test files read
//! this module:
//!
//! - `allocations.rs` counts the allocations of a frame (ADR 0176);
//! - `frame_pins.rs` compares each cell of a frame with a pin (ADR 0215).
//!
//! One copy of a dashboard keeps the two files in step. The allocator that
//! counts stays in `allocations.rs`, so it reaches no other test program. The
//! records are in `docs/contributor/adr`.

use std::sync::Arc;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, PanelKind};
use thunderbox_dashboard::widgets::{LOADING, NO_DATA, Theme};
use thunderbox_dashboard::{DashboardRuntime, DashboardView, PanelState, Snapshot};
use thunderbox_source::Registry;
use thunderbox_source_testdata::TestData;

use crate::common::settle;

/// The window of each frame, in milliseconds since 1970.
///
/// The data of testdata follows the window. A window that follows the clock
/// gives other data on each run. This window is fixed, so each run draws the
/// same data.
pub const FIXED_WINDOW: &str = "from = \"1767225480000\"\nto = \"1767225600000\"";

/// Returns the text with each place of `from` replaced with `to`.
///
/// # Panics
///
/// Panics when `from` is not in the text, because the dashboard then changed
/// under the change.
pub fn replace(text: &str, from: &str, to: &str) -> String {
    assert!(
        text.contains(from),
        "The dashboard does not hold the text {from:?}. Correct the change."
    );
    text.replace(from, to)
}

/// The dashboard that holds one panel of each kind of [`PanelKind`].
///
/// The row panel holds the panels below it, and it draws one line. Each other
/// panel reads the data source testdata. A new panel here changes the budget of
/// the counted frame, so a panel for a pin alone belongs to `frame_pins.rs`.
pub const EVERY_KIND: &str = r#"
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
pub const KINDS: [PanelKind; 9] = [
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
/// therefore stops the build of each test that reads this module. Give the new kind the next place
/// here, and add it to [`KINDS`]. Then add a panel of that kind to a counted
/// frame and to a pinned frame.
pub const fn place_of(kind: PanelKind) -> usize {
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

/// Returns each kind of [`KINDS`] that no panel of the dashboards has.
pub fn missing_kinds(dashboards: &[&str]) -> Vec<PanelKind> {
    let mut found = [false; KINDS.len()];
    for text in dashboards {
        let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        for panel in &dashboard.panels {
            found[place_of(panel.kind)] = true;
        }
    }
    KINDS
        .into_iter()
        .filter(|kind| !found[place_of(*kind)])
        .collect()
}

/// Returns a registry that holds one data source for each declaration.
fn registry_of(dashboard: &Dashboard) -> Registry {
    let mut registry = Registry::new();
    for (uid, declaration) in &dashboard.sources {
        let source = TestData::from_declaration(declaration)
            .expect("Each data source of a frame must be testdata.");
        registry.insert(uid.clone(), Arc::new(source));
    }
    registry
}

/// Returns the view that the program `thunderbox` draws for the dashboard.
///
/// This is a copy of `view_of` in `crates/thunderbox/src/lib.rs`. The title
/// padding and the marker change the count and the cells, so each test draws the
/// view that a person sees.
pub fn view_of(dashboard: &Dashboard) -> DashboardView {
    DashboardView::new()
        .with_theme(Theme {
            title_padding: dashboard.title_padding.clone(),
            ..Theme::default()
        })
        .with_marker(dashboard.marker_in_effect())
}

/// Returns the area of the panels, which is `width` by `height` cells at row 1.
///
/// The program gives the panels that area on a terminal two rows higher, with
/// the title bar above it and the status row below it.
pub fn area_of(width: u16, height: u16) -> Rect {
    Rect::new(0, 1, width, height)
}

/// Returns the area of the whole screen of [`area_of`].
pub fn screen_of(width: u16, height: u16) -> Rect {
    Rect::new(0, 0, width, height + 2)
}

/// Starts the runtime of the dashboard, and waits for the answers of the area.
///
/// The area of the panels is the area of [`area_of`].
pub async fn start(text: &str, width: u16, height: u16) -> DashboardRuntime {
    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    let registry = registry_of(&dashboard);
    let mut runtime = DashboardRuntime::new(dashboard, registry, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    settle(&runtime).await;
    // The program reports the area after its first frame. The data sources
    // then answer with one point for each column of each panel.
    runtime.set_panel_area(area_of(width, height).as_size());
    settle(&runtime).await;
    runtime
}

/// Returns the text that the buffer holds.
fn text_of(buf: &Buffer) -> String {
    buf.content().iter().map(|cell| cell.symbol()).collect()
}

/// Checks that each panel of the frame stands on the screen and shows data.
///
/// A panel that shows no data makes fewer allocations, and it draws fewer
/// parts. A panel that the renderer drops does the same. A test of a frame with
/// such a panel would hold less than a frame of the program. A row panel shows
/// no data, so the function reads only its title.
///
/// # Errors
///
/// Returns an error in each of these conditions:
///
/// - the snapshot does not hold one state for each panel;
/// - the buffer does not hold the title of a panel;
/// - a panel waits for its first answer;
/// - a panel holds an error;
/// - the buffer holds [`LOADING`] or [`NO_DATA`].
pub fn check_data(
    name: &str,
    dashboard: &Dashboard,
    snapshot: &Snapshot,
    buf: &Buffer,
) -> Result<(), String> {
    let text = text_of(buf);
    if dashboard.panels.len() != snapshot.panels.len() {
        return Err(format!(
            "The snapshot of the frame {name:?} must hold one state for each panel."
        ));
    }
    for (panel, state) in dashboard.panels.iter().zip(&snapshot.panels) {
        let title = &panel.title;
        if !text.contains(title) {
            return Err(format!(
                "The panel {title:?} of the frame {name:?} must stand on the screen."
            ));
        }
        if panel.kind != PanelKind::Row && !matches!(state, PanelState::Ready(_)) {
            return Err(format!(
                "The panel {title:?} of the frame {name:?} must show data. Its state is {state:?}."
            ));
        }
    }
    if text.contains(LOADING) {
        return Err(format!(
            "The frame {name:?} must show no panel that waits for data."
        ));
    }
    if text.contains(NO_DATA) {
        return Err(format!(
            "The frame {name:?} must show no panel without data."
        ));
    }
    Ok(())
}
