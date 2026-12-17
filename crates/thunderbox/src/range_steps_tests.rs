//! Tests of the steps of the keys `-` and `+` in the program: the help text,
//! and the path of a key from the terminal to the time range.
//!
//! The field `range_steps` of a dashboard states the steps. ADR 0190 in
//! `docs/contributor/adr` records the rules.

use super::*;

/// Returns the runtime of a dashboard that holds the line `line` at the top
/// level, a view, and a closed dialog.
///
/// The dashboard declares no data source and no panel, so no query runs. The
/// time range of the dashboard is 5 minutes wide.
fn on_dashboard(
    line: &str,
) -> (
    tokio::runtime::Runtime,
    DashboardRuntime,
    DashboardView,
    Dialog,
) {
    let async_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("The test must be able to start the async runtime.");
    let text = format!("title = \"steps\"\n{line}\n[time]\nfrom = \"now-5m\"\nto = \"now\"\n");
    let dashboard = Dashboard::from_toml(&text).expect("The dashboard must be correct.");
    let sources = sources::build(&dashboard).expect("The data sources must start.");
    let dash = DashboardRuntime::new(dashboard, sources, async_runtime.handle().clone())
        .expect("The runtime must start.");
    (async_runtime, dash, DashboardView::new(), Dialog::Closed)
}

/// Returns the width of the time range after each press of the keys `keys`.
fn widths_after(line: &str, keys: &[char]) -> Vec<i64> {
    let (_async_runtime, mut dash, mut view, mut dialog) = on_dashboard(line);
    keys.iter()
        .map(|c| {
            let key = KeyEvent::new(KeyCode::Char(*c), KeyModifiers::NONE);
            assert!(!apply_key(key, &mut dash, &mut view, &mut dialog));
            dash.time_range().span_ms(now_ms())
        })
        .collect()
}

#[test]
fn the_keys_of_the_program_follow_the_default_steps_of_a_dashboard_with_no_field() {
    assert_eq!(
        widths_after("", &['-', '-', '+', '+', '=']),
        [600_000, 900_000, 600_000, 300_000, 120_000]
    );
}

#[test]
fn the_keys_of_the_program_follow_the_steps_that_the_dashboard_states() {
    assert_eq!(
        widths_after(
            "range_steps = [\"1m\", \"7m\", \"1h\"]",
            &['-', '-', '-', '+', '+']
        ),
        [420_000, 3_600_000, 7_200_000, 3_600_000, 420_000]
    );
    assert_eq!(
        widths_after("range_steps = \"powers_of_two\"", &['-', '+', '+']),
        [480_000, 240_000, 120_000]
    );
}

#[test]
fn the_help_text_states_the_steps_and_the_field_that_changes_them() {
    let text = "\nSteps:\n    \
        The keys - and + move the width of the time range along these steps:\n    \
        1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 2d, 3d,\n    \
        5d, and 7d. A width between two steps goes to the next step. After the\n    \
        last step, - doubles the width, up to 3650 days. Before the first step,\n    \
        + halves the width, down to 1 second. The field range_steps of a\n    \
        dashboard file can state other steps.\n";
    assert!(
        HELP.contains(text),
        "The help text must hold this text. {text}"
    );
}

/// The help text names each default step. A change to the steps changes the
/// help text with it.
#[test]
fn the_help_text_names_each_default_step() {
    let start = HELP
        .find("\nSteps:\n")
        .expect("The help text holds the steps.");
    let section = &HELP[start..];
    let names = [
        "1m", "2m", "5m", "10m", "15m", "20m", "30m", "1h", "2h", "4h", "6h", "8h", "12h", "1d",
        "2d", "3d", "5d", "7d",
    ];
    assert_eq!(names.len(), thunderbox_core::DEFAULT_RANGE_STEPS.len());
    for (name, width) in names.iter().zip(thunderbox_core::DEFAULT_RANGE_STEPS) {
        assert_eq!(
            thunderbox_core::parse_duration_ms(name).ok(),
            Some(width),
            "The help text names {name} in the place of the width {width}."
        );
        assert!(section.contains(name), "The help text must name {name}.");
    }
}
