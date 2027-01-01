//! The property of each dashboard that the parser accepts: it draws.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random. ADR 0230 in `docs/contributor/adr`
//! records the rules for the seed and for a failure, and ADR 0239 in
//! `docs/contributor/adr` records the properties of this file.
//!
//! The comment of `Dashboard::validate` states the rule: the method checks that
//! the renderer can show the dashboard. Each test drives a whole
//! [`DashboardRuntime`] with the data source `testdata`.

use std::sync::Arc;

use proptest::prelude::*;
use proptest::test_runner::{RngSeed, contextualize_config};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::{Rect, Size};
use thunderbox_core::Dashboard;
use thunderbox_dashboard::{DashboardRuntime, DashboardView, Snapshot};
use thunderbox_source::Registry;
use thunderbox_source_testdata::TestData;

// The tests of `thunderbox-core` use each part of this module.
#[allow(dead_code)]
#[path = "../../thunderbox-core/src/dashboard_cases.rs"]
mod cases;
mod common;

/// The start of the error of a panel whose query ended with a panic.
const NO_ANSWER: &str = "ended with no answer";

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 96,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// Returns the data sources of a dashboard. A source with an option that
/// `testdata` does not accept takes the default options. A source gives at most
/// 16 series, because each series of the limit of 1,000 takes time.
fn sources(dashboard: &Dashboard) -> Registry {
    ["test", "other"]
        .into_iter()
        .fold(Registry::new(), |registry, name| {
            let declared = dashboard.sources.get(name);
            let source = declared.and_then(|source| TestData::from_declaration(source).ok());
            let series = declared.and_then(|source| source.options.get("series")?.as_integer());
            let mut source = source.unwrap_or_default();
            if series.is_some_and(|series| series > 16) {
                source = source.with_series(16);
            }
            registry.with(name, Arc::new(source))
        })
}

/// Runs the queries of a dashboard, draws the dashboard, and draws each panel
/// on the full screen. Returns the answer of the queries.
fn draw(dashboard: Dashboard, size: Size) -> Arc<Snapshot> {
    let tokio = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("The async runtime must start.");
    let snapshot = tokio.block_on(async {
        let sources = sources(&dashboard);
        let handle = tokio::runtime::Handle::current();
        let mut runtime = DashboardRuntime::new(dashboard.clone(), sources, handle)
            .expect("The runtime must accept each dashboard of the parser.");
        runtime.set_panel_area(size);
        common::settle(&runtime).await;
        runtime.snapshot()
    });
    let view = DashboardView::new().with_marker(dashboard.marker_in_effect());
    let area = Rect::from((ratatui_core::layout::Position::ORIGIN, size));
    let mut shown = Snapshot::clone(&snapshot);
    let screens = (0..dashboard.panels.len()).map(Some);
    for screen in std::iter::once(None).chain(screens) {
        shown.full_screen = screen;
        view.render(&dashboard, &shown, area, &mut Buffer::empty(area));
    }
    snapshot
}

/// Returns `true` when a file holds a number that the draw does not support.
///
/// - A chart with an end of its axis above 1e300 or below -1e300 does not end
///   its draw. ratatui multiplies the height of the axis by the count of the
///   rows of dots, and the product is then not finite.
/// - A width of a part near 65535 leaves no room for the frame of a cell. The
///   sum of the two does not fit in its type.
fn holds_a_huge_number(file: &toml::Table) -> bool {
    let mut file = file.clone();
    cases::paths(&file).iter().any(|path| {
        let value = cases::at(&mut file, path);
        let number = value.as_ref().and_then(|value| value.as_float());
        let count = value.as_ref().and_then(|value| value.as_integer());
        match cases::key_of(path) {
            "width" | "min_width" => count.is_some_and(|count| count > 60_000),
            _ => number.is_some_and(|number| number.is_finite() && number.abs() > 1.0e300),
        }
    })
}

/// Returns the size of a terminal: a small one, or a usual one.
fn size() -> impl Strategy<Value = Size> {
    let size = prop_oneof![(0..30_u16, 0..12_u16), (30..130_u16, 12..50_u16)];
    size.prop_map(|(width, height)| Size::new(width, height))
}

proptest! {
    #![proptest_config(settings())]

    /// A file that follows the page draws on each size of the terminal. The
    /// data source knows each query of the file. One error remains: a target
    /// states an input unit, and the answer holds a share or a time.
    #[test]
    fn a_file_that_follows_the_page_draws(file in cases::dashboard(), size in size()) {
        prop_assume!(!holds_a_huge_number(&file.0));
        let dashboard = Dashboard::from_toml(&file.text()).expect("The file follows the page.");
        let snapshot = draw(dashboard, size);
        for error in snapshot.panels.iter().filter_map(|panel| panel.error()) {
            prop_assert!(error.starts_with("The target states the input unit"), "{error}");
        }
    }

    /// Each changed file that the parser accepts draws too. A panel can hold an
    /// error, such as the error of a query that the data source does not know.
    #[test]
    fn a_changed_file_that_the_parser_accepts_draws(file in cases::changed(), size in size()) {
        let Ok(dashboard) = Dashboard::from_toml(&file.text()) else { return Ok(()) };
        if holds_a_huge_number(&file.0) {
            return Ok(());
        }
        let snapshot = draw(dashboard, size);
        for panel in &snapshot.panels {
            let error = panel.error().unwrap_or_default();
            prop_assert!(!error.contains(NO_ANSWER), "{error}");
        }
    }
}
