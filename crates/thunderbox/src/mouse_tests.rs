//! Tests of the mouse in the program: the option `--no-mouse`, its variable,
//! the sequences that start and end the capture, and the path of an event
//! from the terminal to the view.
//!
//! ADR 0194 in `docs/contributor/adr` records the rules.

use super::*;
use ratatui::buffer::Buffer;
use thunderbox_core::Dashboard;

/// Returns a runtime for the dashboard `text`, and the async runtime that
/// serves it. The test must keep the async runtime alive.
fn runtime_of(text: &str) -> (tokio::runtime::Runtime, DashboardRuntime) {
    let async_runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("The test must be able to start the async runtime.");
    let dashboard = Dashboard::from_toml(text).expect("The dashboard must be correct.");
    let sources = sources::build(&dashboard).expect("The data sources must start.");
    let dash = DashboardRuntime::new(dashboard, sources, async_runtime.handle().clone())
        .expect("The runtime must start.");
    (async_runtime, dash)
}

/// A dashboard of two stat panels side by side. On 40 by 10 cells, the
/// first panel takes the cells 0 to 19, and the second takes the cells 20 to
/// 39.
const TWO_PANELS: &str = r#"
title = "two"
[source.test]
kind = "testdata"
[[panel]]
title = "left"
kind = "stat"
grid = { x = 0, y = 0, w = 12, h = 4 }
[[panel.target]]
source = "test"
expr = "ramp"
[[panel]]
title = "right"
kind = "stat"
grid = { x = 12, y = 0, w = 12, h = 4 }
[[panel.target]]
source = "test"
expr = "ramp"
"#;

/// Returns an event of the mouse of the terminal.
fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
    Event::Mouse(MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    })
}

/// Returns the runtime of [`TWO_PANELS`] and a view that drew one frame of
/// 40 by 8 cells. The rows 8 and 9 of the screen hold no panel.
fn drawn() -> (tokio::runtime::Runtime, DashboardRuntime, DashboardView) {
    let (async_runtime, dash) = runtime_of(TWO_PANELS);
    let view = DashboardView::new();
    let area = Rect::new(0, 0, 40, 8);
    let mut buf = Buffer::empty(area);
    view.render(dash.dashboard(), &dash.snapshot(), area, &mut buf);
    (async_runtime, dash, view)
}

#[test]
fn the_option_no_mouse_turns_the_capture_off() {
    assert_eq!(
        parse_arguments(Program::Thunderbox, vec!["--no-mouse".into()]),
        Ok(Command::Run(Run {
            no_mouse: true,
            ..Run::default()
        }))
    );
    assert_eq!(
        parse_arguments(Program::Thunderbox, vec!["board.toml".into()]),
        Ok(Command::Run(Run {
            file: Some(PathBuf::from("board.toml")),
            ..Run::default()
        })),
        "A command line with no such option keeps the capture on."
    );
}

#[test]
fn the_program_captures_the_mouse_by_default() {
    assert!(captures_mouse(false, |_| None));
    assert!(!captures_mouse(true, |_| None));
}

#[test]
fn the_variable_no_mouse_turns_the_capture_off_for_the_values_of_the_store() {
    for value in ["1", "true", "YES", "on"] {
        assert!(
            !captures_mouse(false, |name| (name == NO_MOUSE_VARIABLE)
                .then(|| value.into())),
            "The value {value} turns the capture off."
        );
    }
    for value in ["0", "no", ""] {
        assert!(
            captures_mouse(false, |name| (name == NO_MOUSE_VARIABLE)
                .then(|| value.into())),
            "The value {value:?} keeps the capture on."
        );
    }
    assert_eq!(NO_MOUSE_VARIABLE, "THUNDERBOX_NO_MOUSE");
}

#[test]
fn the_capture_reports_the_buttons_the_drags_and_the_sgr_form_and_no_plain_move() {
    let mut bytes = Vec::new();
    start_mouse(&mut bytes).expect("A vector takes every write.");
    assert_eq!(bytes, b"\x1b[?1000h\x1b[?1002h\x1b[?1006h");
    let mut bytes = Vec::new();
    end_mouse(&mut bytes).expect("A vector takes every write.");
    assert_eq!(bytes, b"\x1b[?1006l\x1b[?1002l\x1b[?1000l");
}

#[test]
fn the_program_translates_the_four_keys_of_the_page() {
    assert_eq!(translate(KeyCode::PageUp), Key::PageUp);
    assert_eq!(translate(KeyCode::PageDown), Key::PageDown);
    assert_eq!(translate(KeyCode::Home), Key::Home);
    assert_eq!(translate(KeyCode::End), Key::End);
}

#[test]
fn the_program_translates_the_left_button_and_the_wheel() {
    let kind = |kind| match mouse(kind, 3, 4) {
        Event::Mouse(event) => translate_mouse(event),
        _ => unreachable!("The test builds an event of the mouse."),
    };
    for (from, to) in [
        (MouseEventKind::Down(MouseButton::Left), MouseKind::Press),
        (MouseEventKind::Drag(MouseButton::Left), MouseKind::Drag),
        (MouseEventKind::Up(MouseButton::Left), MouseKind::Release),
        (MouseEventKind::ScrollUp, MouseKind::WheelUp),
        (MouseEventKind::ScrollDown, MouseKind::WheelDown),
        (MouseEventKind::Down(MouseButton::Right), MouseKind::Other),
        (MouseEventKind::Moved, MouseKind::Other),
        (MouseEventKind::ScrollLeft, MouseKind::Other),
    ] {
        assert_eq!(
            kind(from),
            Mouse {
                kind: to,
                column: 3,
                row: 4
            },
            "{from:?}"
        );
    }
}

#[test]
fn a_click_that_selects_a_panel_counts_as_an_applied_event() {
    let (_async_runtime, mut dash, mut view) = drawn();
    let events = vec![mouse(MouseEventKind::Down(MouseButton::Left), 30, 2)];
    let outcome = apply_events(events, &mut dash, &mut view, &mut Dialog::Closed);
    assert_eq!(outcome, Outcome::Applied(1));
    assert_eq!(view.selected(), 1);
}

#[test]
fn an_event_of_the_mouse_with_no_effect_draws_no_frame() {
    let (_async_runtime, mut dash, mut view) = drawn();
    let events = vec![
        mouse(MouseEventKind::Moved, 30, 2),
        mouse(MouseEventKind::Down(MouseButton::Left), 5, 2),
        mouse(MouseEventKind::Up(MouseButton::Left), 5, 2),
        mouse(MouseEventKind::ScrollUp, 30, 2),
        mouse(MouseEventKind::Down(MouseButton::Left), 30, 9),
    ];
    let outcome = apply_events(events, &mut dash, &mut view, &mut Dialog::Closed);
    assert_eq!(
        outcome,
        Outcome::Applied(0),
        "A move, a click on the selected panel, a release, the wheel over a stat panel, and a \
         click outside every panel change nothing."
    );
    assert_eq!(view.selected(), 0);
}

#[test]
fn the_dialog_takes_no_event_of_the_mouse() {
    let (_async_runtime, mut dash, mut view) = drawn();
    let mut dialog = Dialog::Open;
    let events = vec![mouse(MouseEventKind::Down(MouseButton::Left), 30, 2)];
    let outcome = apply_events(events, &mut dash, &mut view, &mut dialog);
    assert_eq!(outcome, Outcome::Applied(0));
    assert_eq!(view.selected(), 0);
    assert_eq!(dialog, Dialog::Open);
}

#[test]
fn the_help_text_names_the_mouse_the_option_and_the_keys_of_the_page() {
    for text in [
        "--no-mouse",
        "THUNDERBOX_NO_MOUSE",
        "PgUp      Move the rows",
        "PgDn      Move the rows",
        "Home      Show the first rows",
        "End       Show the last rows",
        "Mouse:\n",
        "by 3 rows",
    ] {
        assert!(HELP.contains(text), "The help text must hold {text:?}.");
    }
}
