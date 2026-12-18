//! An example of a program that holds a whole thunderbox dashboard.
//!
//! The program owns the terminal, the event loop, and its own key bindings.
//! thunderbox runs the queries and holds the state of each panel.
//!
//! Note what the program keeps. It makes the async runtime, and it passes a
//! `Handle` to thunderbox. It reads every key first, and it passes to thunderbox
//! only the keys that it does not want. ADR 0015 in `docs/contributor/adr` states this
//! promise.
//!
//! The program also binds four groups of keys:
//!
//! - the keys of the time range;
//! - the keys of a variable;
//! - the keys of a row panel;
//! - the keys of the full screen.
//!
//! The full screen is the state in which one panel fills the whole area of the
//! panels. thunderbox consumes none of these keys.
//! `thunderbox_dashboard::time_key`, `thunderbox_dashboard::variable_key`,
//! `thunderbox_dashboard::row_key`, and `thunderbox_dashboard::full_screen_key`
//! hold the rules that map such a key, and the program decides which key
//! reaches each rule.
//!
//! The dashboard of this example declares no variable, so the row of the
//! variables holds nothing and takes no line. A person who adds a
//! `[[variable]]` table to the text below reads that row, and the three keys
//! then work.
//!
//! thunderbox reads the keys of the menu of the groups itself. A time series
//! panel that states `group_by` draws one group of its series at a time. The
//! key `Enter` opens a menu of those groups. The menu takes every key while it
//! is open, so the program passes each key to the view first at that time. The dashboard of this example states no `group_by`, so the menu never
//! opens here. A person who adds the field to a panel below reads the menu.
//! ADR 0169 in `docs/contributor/adr` states the rule.
//!
//! The example holds no dialog that asks a person to confirm before it stops.
//! The key `q` stops it at once in each state. The key `Esc` stops it at once
//! while the screen shows every panel. The program `thunderbox` opens such a
//! dialog, and ADR 0156 in `docs/contributor/adr` states why the example does
//! not.
//!
//! The example holds no handler for a signal. A stop signal belongs to the
//! process, and a program that embeds the crate decides what it does with a
//! signal. The program `thunderbox` registers a handler for `SIGTERM`, `SIGHUP`,
//! `SIGINT`, and `SIGQUIT`, and it restores the terminal after each of them.
//! ADR 0151 in `docs/contributor/adr` states the rule. A program that needs the
//! same rule copies `crates/thunderbox/src/stop.rs`.
//!
//! The program captures the mouse, and it passes each event of the mouse to
//! `DashboardView::handle_mouse`. A click then selects a panel, and the wheel
//! and the scroll bar move the rows of a table panel or a top panel. The
//! program counts an event of the mouse only when the view reports that it
//! changed the screen. A move of the pointer therefore draws no frame. The program
//! ends the capture before it restores the terminal, also after a panic. ADR
//! 0194 in `docs/contributor/adr` states the rules.
//!
//! Run the example with this command:
//!
//!     cargo run -p thunderbox-dashboard --example full_embed

use std::borrow::Cow;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use ratatui::Frame;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseButton,
    MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::queue;
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use ratatui::layout::{Constraint, Layout, Size};
use ratatui::widgets::{Block, Paragraph};
use thunderbox_core::{Dashboard, now_ms};
use thunderbox_dashboard::widgets::Theme;
use thunderbox_dashboard::{
    Consumed, DashboardRuntime, DashboardView, Key, Mouse, MouseKind, Variables, full_screen_key,
    row_key, time_key, variable_key,
};
use thunderbox_source::Registry;
use thunderbox_source_testdata::TestData;

const DASHBOARD: &str = r#"
title = "system"
refresh = "1s"

[source.test]
kind = "testdata"

[time]
from = "now-5m"
to = "now"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 16, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "core {{series}}"

[[panel]]
title = "cpu now"
kind = "stat"
unit = "percent"
grid = { x = 16, y = 0, w = 8, h = 8 }
[[panel.threshold]]
value = 70.0
color = "warning"
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "core {{series}}"

[[panel]]
title = "memory"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 0, y = 8, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
legend = "bank {{series}}"

[[panel]]
title = "peak by core"
kind = "bargauge"
unit = "percent"
min = 0.0
max = 100.0
reduce = "max"
grid = { x = 8, y = 8, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "core {{series}}"

[[panel]]
title = "disk, with holes in the data"
kind = "timeseries"
unit = "percent"
grid = { x = 16, y = 8, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "gappy"
legend = "disk {{series}}"
"#;

/// The longest time that the loop waits for an event.
///
/// The loop wakes at least once in this time, so a key reaches the program at
/// once. A wake that finds no change draws no frame. The loop waits for a
/// shorter time when a refresh is due sooner.
const WAKE: Duration = Duration::from_millis(100);

/// The row of the keys while the screen shows every panel.
///
/// This text is a copy of `KEYS` of `crates/thunderbox/src/main.rs`, character
/// for character. In this state the keys `q` and `Esc` stop the example at
/// once, so the hint `q/esc quit` is true here as well.
const KEYS: &str =
    "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range";

/// The row of the keys while one panel fills the whole area of thunderbox.
///
/// This text is a copy of the list that `full_screen_keys` of
/// `crates/thunderbox/src/main.rs` builds, character for character. In this
/// state the key `Esc` shows every panel again, and only the key `q` stops the
/// example. The row therefore starts with `esc back`, as the row of the
/// program `thunderbox` does.
const FULL_SCREEN_KEYS: &str =
    "esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range";

/// Returns the row of the keys for the state of the screen.
///
/// This crate cannot depend on the crate that holds the two lists of the
/// program `thunderbox`, so no test compares the copies with them. Change the
/// copies and the lists together.
fn keys_text(full_screen: bool) -> &'static str {
    if full_screen { FULL_SCREEN_KEYS } else { KEYS }
}

/// Returns the time that the loop waits for its first event.
///
/// The function returns the smaller of [`WAKE`] and `until_refresh`, which
/// [`DashboardRuntime::time_until_refresh`] gives. The loop then wakes at the
/// due moment of a refresh. The function never returns zero, so the loop never
/// spins.
fn wait_of(until_refresh: Option<Duration>) -> Duration {
    until_refresh
        .map_or(WAKE, |until| until.min(WAKE))
        .max(Duration::from_millis(1))
}

/// The facts that decide whether a wake draws a frame.
///
/// The loop reads these facts on each wake, and it draws a frame only when
/// they differ from the facts of the last frame. A frame that shows the same
/// facts as the frame before it shows the same screen, and ratatui would write
/// no cell for it.
///
/// A program that holds a thunderbox dashboard needs one fact for each input
/// of its own frame. This program has one input besides the dashboard, which
/// is its own line of text.
#[derive(Debug, Clone, PartialEq)]
struct Facts<'a> {
    /// The number of new snapshots that the loop has read.
    snapshots: u64,
    /// The size of the terminal on this wake.
    size: Size,
    /// The number of events that the loop has applied.
    events: u64,
    /// The line of text that the program owns. A program that builds its text
    /// at run time holds a `String` here.
    own_message: &'static str,
    /// The variables that the row of the variables shows. A wake that draws no
    /// frame borrows them. The copy of the last frame owns them.
    variables: Cow<'a, Variables>,
}

impl Facts<'_> {
    /// Returns the same facts with a copy of the variables.
    fn into_owned(self) -> Facts<'static> {
        Facts {
            snapshots: self.snapshots,
            size: self.size,
            events: self.events,
            own_message: self.own_message,
            variables: Cow::Owned(self.variables.into_owned()),
        }
    }
}

/// A synchronized update of the terminal, which lasts as long as the guard.
///
/// A synchronized update is a mode of a terminal. The sequence `ESC [?2026h`
/// starts the mode, and `ESC [?2026l` ends it. A terminal that knows the mode
/// keeps the last complete screen while the mode is on. It shows the new
/// screen when the mode ends. A terminal that does not know the mode ignores
/// both sequences.
///
/// A program that embeds the dashboard copies this type. It is a copy of
/// `SynchronizedUpdate` in `crates/thunderbox/src/main.rs`. The libraries hold
/// no code that controls a terminal, so no library exports the type. Change
/// both copies together. ADR 0101 in `docs/contributor/adr` records the
/// decision.
///
/// [`SynchronizedUpdate::begin`] queues the start. The end follows in `Drop`,
/// so it reaches the writer when a draw returns, when a draw returns an error,
/// and when a draw panics. The function `sync_update` of crossterm takes a
/// closure and skips the end when that closure panics, so this example does
/// not use it.
struct SynchronizedUpdate<W: Write> {
    writer: W,
}

impl<W: Write> SynchronizedUpdate<W> {
    /// Queues the start of a synchronized update, and returns the guard.
    ///
    /// # Errors
    ///
    /// Returns an error when the writer cannot take the start.
    fn begin(mut writer: W) -> io::Result<Self> {
        queue!(writer, BeginSynchronizedUpdate)?;
        Ok(Self { writer })
    }
}

impl<W: Write> Drop for SynchronizedUpdate<W> {
    /// Writes the end of the update, and flushes the writer.
    ///
    /// The function ignores an error of the write. A drop cannot return an
    /// error, and a panic inside a drop that runs in an unwind stops the
    /// program.
    fn drop(&mut self) {
        let _ = queue!(self.writer, EndSynchronizedUpdate);
        let _ = self.writer.flush();
    }
}

/// Returns `true` when the wake must draw a frame.
///
/// The wake must draw when no frame exists yet, and when a fact differs from
/// the fact of the last frame.
fn must_draw(last: Option<&Facts<'_>>, now: &Facts<'_>) -> bool {
    last != Some(now)
}

/// Draws a frame when the wake must draw one, and returns `true` when it drew.
///
/// The frame lies between the start and the end of a synchronized update. The
/// function makes the guard only after [`must_draw`] returns `true`, so a wake
/// that draws no frame writes no byte. The program gives `io::stdout()` as
/// `writer`. That handle shares one buffer with the backend of the terminal,
/// so the bytes keep their order. ADR 0101 in `docs/contributor/adr` records
/// the decision.
///
/// The loop of the program calls this function, and the tests call it too.
/// The function `draw` writes the cells of the frame. After a frame, `last`
/// holds the facts of that frame.
///
/// # Errors
///
/// Returns an error when the writer cannot take the start, and when the draw
/// returns an error. After an error of the draw, the end of the update still
/// reaches the writer.
fn draw_wake<W: Write, T: Write>(
    writer: W,
    terminal: &mut Terminal<CrosstermBackend<T>>,
    last: &mut Option<Facts<'static>>,
    facts: Facts<'_>,
    draw: impl FnOnce(&mut Frame<'_>, &Facts<'_>),
) -> io::Result<bool> {
    if !must_draw(last.as_ref(), &facts) {
        return Ok(false);
    }
    let update = SynchronizedUpdate::begin(writer)?;
    terminal.draw(|frame| draw(frame, &facts))?;
    drop(update);
    *last = Some(facts.into_owned());
    Ok(true)
}

/// Reads the events that wait, and returns them.
///
/// The function asks `poll` whether an event waits, and it passes the time
/// that `poll` may wait. The first call waits for `first_wait`. Each later call
/// waits for no time, so the function returns when the queue holds no more
/// events. A burst of keys therefore reaches the loop in one wake.
fn read_burst(
    first_wait: Duration,
    mut poll: impl FnMut(Duration) -> io::Result<bool>,
    mut read: impl FnMut() -> io::Result<Event>,
) -> io::Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut wait = first_wait;
    while poll(wait)? {
        events.push(read()?);
        wait = Duration::ZERO;
    }
    Ok(events)
}

/// The program makes the async runtime. thunderbox never does.
fn main() -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(run());
    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

/// Adds a step to the panic hook that ends the capture of the mouse.
///
/// The hook of ratatui restores the terminal after a panic, and it knows
/// nothing of the mouse. The new hook ends the capture first, and it then
/// calls the hook of ratatui.
fn end_mouse_on_panic() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(io::stdout(), DisableMouseCapture);
        hook(info);
    }));
}

async fn run() -> io::Result<()> {
    let dashboard = Dashboard::from_toml(DASHBOARD).expect("The dashboard must be correct.");
    let sources = Registry::new().with("test", Arc::new(TestData::new().with_series(2)));

    let mut dash = DashboardRuntime::new(dashboard, sources, tokio::runtime::Handle::current())
        .expect("The runtime must start.");
    let theme = Theme {
        title_padding: dash.dashboard().title_padding.clone(),
        ..Theme::default()
    };
    let mut view = DashboardView::new()
        .with_theme(theme)
        .with_marker(dash.dashboard().marker_in_effect());
    let mut terminal = ratatui::init();
    execute!(io::stdout(), EnableMouseCapture)?;
    end_mouse_on_panic();
    let mut own_message = "The program owns this line.";
    // The receiver reports each change of the snapshot. A comparison of the
    // `Arc` would miss a change that edits the value in place.
    let mut snapshots = dash.subscribe();
    let mut last: Option<Facts<'static>> = None;
    let mut panel_area = Size::new(0, 0);
    let mut snapshot_count = 0_u64;
    let mut event_count = 0_u64;

    loop {
        {
            let size = terminal.size()?;
            let new_snapshot = snapshots.has_changed().unwrap_or(true);
            // The loop marks the change as seen only when it also reads the
            // snapshot that holds the change.
            let snapshot = if new_snapshot {
                snapshots.borrow_and_update().clone()
            } else {
                snapshots.borrow().clone()
            };
            snapshot_count += u64::from(new_snapshot);
            let facts = Facts {
                snapshots: snapshot_count,
                size,
                events: event_count,
                own_message,
                variables: Cow::Borrowed(dash.variables()),
            };
            // The runtime holds the dashboard, and the program borrows it.
            // The frame needs no copy of the dashboard.
            let dashboard = dash.dashboard();
            draw_wake(
                io::stdout(),
                &mut terminal,
                &mut last,
                facts,
                |frame, facts| {
                    // A dashboard that declares no variable draws no row for
                    // one.
                    let variable_height = u16::from(!facts.variables.is_empty());
                    let [top, row, middle, bottom] = Layout::vertical([
                        Constraint::Length(3),
                        Constraint::Length(variable_height),
                        Constraint::Min(10),
                        Constraint::Length(1),
                    ])
                    .areas(frame.area());

                    // The program draws its own parts.
                    frame.render_widget(
                        Paragraph::new(facts.own_message)
                            .block(Block::bordered().title("the program")),
                        top,
                    );

                    // thunderbox writes the row of the variables, and the
                    // program decides where that row sits.
                    if variable_height > 0 {
                        frame.render_widget(Paragraph::new(facts.variables.row_text()), row);
                    }

                    // thunderbox draws the dashboard inside the area that the
                    // program gives it.
                    let buf = frame.buffer_mut();
                    view.render(dashboard, &snapshot, middle, buf);
                    panel_area = middle.as_size();

                    // The row of the keys follows the state of the screen,
                    // because the key `Esc` does other work on the full screen.
                    frame.render_widget(
                        Paragraph::new(keys_text(snapshot.full_screen.is_some())),
                        bottom,
                    );
                },
            )?;
        }

        // The program reports the whole area that thunderbox holds. thunderbox
        // divides that area onto the panels, and each panel then asks its data
        // source for the points of its own width. thunderbox asks for nothing at
        // all for a panel that it draws no picture of. A wake that draws no
        // frame reports the area of the last frame.
        dash.set_panel_area(panel_area);
        dash.set_marker(view.marker());
        // The program drives the refresh from its own event loop.
        dash.tick();

        // The loop waits for the first event, and then it applies each event
        // that waits. A burst of keys therefore costs one frame.
        let wait = wait_of(dash.time_until_refresh());
        for event in read_burst(wait, event::poll, event::read)? {
            // thunderbox reads each event of the mouse. The program draws a
            // frame only for an event that changed the view.
            if let Event::Mouse(event) = event {
                let kind = match event.kind {
                    MouseEventKind::Down(MouseButton::Left) => MouseKind::Press,
                    MouseEventKind::Drag(MouseButton::Left) => MouseKind::Drag,
                    MouseEventKind::Up(MouseButton::Left) => MouseKind::Release,
                    MouseEventKind::ScrollUp => MouseKind::WheelUp,
                    MouseEventKind::ScrollDown => MouseKind::WheelDown,
                    _ => MouseKind::Other,
                };
                let mouse = Mouse {
                    kind,
                    column: event.column,
                    row: event.row,
                };
                let snapshot = dash.snapshot();
                if view.handle_mouse(mouse, dash.dashboard(), &snapshot) == Consumed::Yes {
                    own_message = "thunderbox used that event of the mouse.";
                    event_count += 1;
                }
                continue;
            }
            let Event::Key(key) = event else {
                event_count += 1;
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            event_count += 1;
            let translated = match key.code {
                KeyCode::Tab => Key::Tab,
                KeyCode::BackTab => Key::BackTab,
                KeyCode::Left => Key::Left,
                KeyCode::Right => Key::Right,
                KeyCode::Up => Key::Up,
                KeyCode::Down => Key::Down,
                KeyCode::Enter => Key::Enter,
                KeyCode::Esc => Key::Esc,
                KeyCode::PageUp => Key::PageUp,
                KeyCode::PageDown => Key::PageDown,
                KeyCode::Home => Key::Home,
                KeyCode::End => Key::End,
                KeyCode::Char(c) => Key::Char(c),
                _ => Key::Other,
            };
            // The menu of the groups takes every key while it is open. The
            // program therefore passes the key to thunderbox before it reads
            // the key itself. The key `Esc` then closes the menu, and it does
            // not stop the program.
            if view.menu_is_open() {
                let snapshot = dash.snapshot();
                view.handle_key(translated, dash.dashboard(), &snapshot);
                own_message = "thunderbox used that key in the menu of the groups.";
                continue;
            }
            // The program reads each key first, and it keeps the keys that it
            // wants. thunderbox never sees them.
            match key.code {
                KeyCode::Char('q') => return Ok(()),
                KeyCode::Char('r') => {
                    own_message = "The program asked thunderbox to run the queries again.";
                    dash.refresh();
                    continue;
                }
                _ => {}
            }
            // The program binds the keys of the full screen itself, and
            // `full_screen_key` holds that rule alone. The key `z` shows the
            // selected panel alone, and the key `z` or `Esc` shows every panel
            // again. On the full screen, the function takes `Tab` and
            // `BackTab` before the view can read them, so it comes before the
            // view. The selection follows the panel on the screen.
            let snapshot = dash.snapshot();
            if let Some(full) =
                full_screen_key(translated, view.selected(), dash.dashboard(), &snapshot)
            {
                own_message = if full.is_some() {
                    "The program showed one panel on the whole area of thunderbox."
                } else {
                    "The program showed every panel again."
                };
                dash.set_full_screen(full);
                if let Some(panel) = full {
                    view.select(panel);
                }
                continue;
            }
            // The key `Esc` stops the program while the screen shows every
            // panel. The rule of the full screen took it in the other state.
            if key.code == KeyCode::Esc {
                return Ok(());
            }
            // The program binds the keys of the time range itself. thunderbox
            // consumes none of them, and `time_key` holds the rule alone. That
            // function asks for no range when the key changes nothing.
            let asked = time_key(
                translated,
                dash.time_range(),
                &dash.dashboard().time,
                dash.dashboard().range_steps_in_effect(),
                now_ms(),
            );
            if let Some(range) = asked {
                own_message = "The program changed the time range.";
                dash.set_time_range(range);
                continue;
            }
            // The program binds the keys of a variable itself, and
            // `variable_key` holds that rule alone.
            if let Some(selection) = variable_key(translated, dash.variables()) {
                own_message = "The program changed the selection of a variable.";
                dash.set_variables(selection);
                continue;
            }
            // The program binds the keys of a row panel itself, and `row_key`
            // holds that rule alone. The function answers only while a person
            // has selected a row panel, so the program keeps the key at every
            // other time.
            if let Some(row) = row_key(translated, view.selected(), dash.dashboard()) {
                own_message = "The program collapsed or expanded a row panel.";
                dash.toggle_row(row);
                continue;
            }
            // thunderbox reads the rest, and it reports what it used. The
            // loop reads the snapshot again for each key, because an earlier
            // key of the same burst can change it.
            let snapshot = dash.snapshot();
            if view.handle_key(translated, dash.dashboard(), &snapshot) == Consumed::No {
                own_message = "thunderbox did not use that key, so the program keeps it.";
            } else {
                own_message = "thunderbox used that key.";
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// What a writer of the tests holds: the bytes, and the bytes that a flush
    /// has already passed on.
    ///
    /// When `fail_next` is `true`, the next write returns an error, and the
    /// writes after it work again.
    #[derive(Default)]
    struct Record {
        bytes: Vec<u8>,
        flushed: usize,
        fail_next: bool,
    }

    /// A writer that many owners share, so a test can write a draw and a guard
    /// into one record, as `io::stdout()` does for the program.
    #[derive(Clone, Default)]
    struct Shared(std::rc::Rc<std::cell::RefCell<Record>>);

    impl Write for Shared {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            let mut record = self.0.borrow_mut();
            if record.fail_next {
                record.fail_next = false;
                return Err(io::Error::other("The test writer returns an error once."));
            }
            record.bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            let mut record = self.0.borrow_mut();
            record.flushed = record.bytes.len();
            Ok(())
        }
    }

    const START: &[u8] = b"\x1b[?2026h";
    const END: &[u8] = b"\x1b[?2026l";

    /// Runs `draw` between the start and the end of an update, as `draw_frame`
    /// does, and returns the record and the result of the draw.
    fn update_around<T>(draw: impl FnOnce(&mut Shared) -> T) -> (Shared, T) {
        let shared = Shared::default();
        let result = {
            let _update = SynchronizedUpdate::begin(shared.clone())
                .expect("The test writer must take the start.");
            let mut writer = shared.clone();
            draw(&mut writer)
        };
        (shared, result)
    }

    #[test]
    fn the_guard_writes_the_start_before_the_draw_and_the_end_after_it() {
        let (shared, ()) = update_around(|writer| {
            writer.write_all(b"frame").expect("The write must work.");
        });
        let mut expected = START.to_vec();
        expected.extend_from_slice(b"frame");
        expected.extend_from_slice(END);
        assert_eq!(
            shared.0.borrow().bytes,
            expected,
            "The bytes must read start, frame, end."
        );
    }

    #[test]
    fn the_guard_flushes_the_writer_when_the_draw_returns() {
        let (shared, ()) = update_around(|writer| {
            writer.write_all(b"frame").expect("The write must work.");
        });
        let record = shared.0.borrow();
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The guard must flush every byte, the end included."
        );
    }

    #[test]
    fn the_guard_writes_the_end_when_the_draw_returns_an_error() {
        let (shared, result) = update_around(|writer| -> io::Result<()> {
            writer.write_all(b"half").expect("The write must work.");
            Err(io::Error::other("The draw returned an error."))
        });
        assert!(result.is_err(), "The draw must return its error.");
        let record = shared.0.borrow();
        assert!(
            record.bytes.ends_with(END),
            "The end must follow a draw that returns an error."
        );
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The guard must flush the end after an error."
        );
    }

    #[test]
    fn the_guard_writes_the_end_when_the_draw_panics() {
        let shared = Shared::default();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _update = SynchronizedUpdate::begin(shared.clone())
                .expect("The test writer must take the start.");
            let mut writer = shared.clone();
            writer.write_all(b"half").expect("The write must work.");
            panic!("The draw panics on purpose.");
        }));
        assert!(outcome.is_err(), "The draw must panic.");
        let record = shared.0.borrow();
        assert!(
            record.bytes.ends_with(END),
            "The end must follow a draw that panics."
        );
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The guard must flush the end after a panic."
        );
    }

    use super::*;
    use ratatui::layout::Rect;
    use ratatui::{TerminalOptions, Viewport};

    /// Returns a terminal of 20 by 4 cells that writes into `shared`.
    ///
    /// The viewport has a fixed area, so the terminal never asks a real
    /// terminal for its size.
    fn terminal_of(shared: &Shared) -> Terminal<CrosstermBackend<Shared>> {
        Terminal::with_options(
            CrosstermBackend::new(shared.clone()),
            TerminalOptions {
                viewport: Viewport::Fixed(Rect::new(0, 0, 20, 4)),
            },
        )
        .expect("A terminal with a fixed area must need no real terminal.")
    }

    /// Writes the word `frame` into the cells of a frame.
    fn draw_word(frame: &mut Frame<'_>, _: &Facts<'_>) {
        frame.render_widget(Paragraph::new("frame"), frame.area());
    }

    /// Returns `true` when `needle` lies inside `haystack`.
    fn holds(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn a_wake_that_draws_writes_the_frame_between_the_start_and_the_end() {
        let shared = Shared::default();
        let mut terminal = terminal_of(&shared);
        let variables = Variables::default();
        let mut last = None;
        let drew = draw_wake(
            shared.clone(),
            &mut terminal,
            &mut last,
            facts(&variables),
            draw_word,
        )
        .expect("The draw must work.");
        assert!(drew, "The first wake must draw a frame.");
        assert!(last.is_some(), "The wake must keep the facts of its frame.");
        let record = shared.0.borrow();
        assert!(
            record.bytes.starts_with(START),
            "The start must come before the frame."
        );
        assert!(
            holds(&record.bytes, b"frame"),
            "The bytes must hold the frame."
        );
        assert!(
            record.bytes.ends_with(END),
            "The end must come after the frame."
        );
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The end must reach the terminal."
        );
    }

    #[test]
    fn a_wake_with_no_change_writes_no_byte() {
        let shared = Shared::default();
        let mut terminal = terminal_of(&shared);
        let variables = Variables::default();
        let mut last = Some(facts(&variables).into_owned());
        let drew = draw_wake(
            shared.clone(),
            &mut terminal,
            &mut last,
            facts(&variables),
            draw_word,
        )
        .expect("A wake that draws nothing must work.");
        assert!(!drew, "A wake with the same facts must draw no frame.");
        assert!(
            shared.0.borrow().bytes.is_empty(),
            "A wake that draws no frame must write no byte."
        );
    }

    #[test]
    fn a_wake_whose_draw_returns_an_error_writes_the_end() {
        let shared = Shared::default();
        let mut terminal = terminal_of(&shared);
        let variables = Variables::default();
        let mut last = None;
        let fail = shared.clone();
        let result = draw_wake(
            shared.clone(),
            &mut terminal,
            &mut last,
            facts(&variables),
            |frame, facts| {
                draw_word(frame, facts);
                // The first write of the cells then returns an error.
                fail.0.borrow_mut().fail_next = true;
            },
        );
        assert!(result.is_err(), "The draw must return its error.");
        assert!(
            last.is_none(),
            "A draw that returns an error must keep no facts."
        );
        let record = shared.0.borrow();
        assert!(
            record.bytes.starts_with(START),
            "The start must come before the draw."
        );
        assert!(
            record.bytes.ends_with(END),
            "The end must follow a draw that returns an error."
        );
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The end must reach the terminal after an error."
        );
    }

    #[test]
    fn a_wake_whose_draw_panics_writes_the_end() {
        let shared = Shared::default();
        let mut terminal = terminal_of(&shared);
        let variables = Variables::default();
        let mut last = None;
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            draw_wake(
                shared.clone(),
                &mut terminal,
                &mut last,
                facts(&variables),
                |_, _| panic!("The draw panics on purpose."),
            )
        }));
        assert!(outcome.is_err(), "The draw must panic.");
        let record = shared.0.borrow();
        assert!(
            record.bytes.starts_with(START),
            "The start must come before the draw."
        );
        assert!(
            record.bytes.ends_with(END),
            "The end must follow a draw that panics."
        );
        assert_eq!(
            record.flushed,
            record.bytes.len(),
            "The end must reach the terminal after a panic."
        );
    }

    /// Returns the facts of a wake with no change.
    fn facts(variables: &Variables) -> Facts<'_> {
        Facts {
            snapshots: 1,
            size: Size::new(80, 24),
            events: 0,
            own_message: "The program owns this line.",
            variables: Cow::Borrowed(variables),
        }
    }

    #[test]
    fn the_first_wake_draws_a_frame() {
        let variables = Variables::default();
        assert!(
            must_draw(None, &facts(&variables)),
            "No frame exists yet, so the loop must draw one."
        );
    }

    #[test]
    fn a_wake_with_no_change_draws_no_frame() {
        let variables = Variables::default();
        let last = facts(&variables).into_owned();
        assert!(
            !must_draw(Some(&last), &facts(&variables)),
            "A wake with the same facts must draw no frame."
        );
    }

    #[test]
    fn each_fact_alone_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables).into_owned();

        let mut snapshot = facts(&variables);
        snapshot.snapshots += 1;
        assert!(
            must_draw(Some(&last), &snapshot),
            "A new snapshot must draw a frame."
        );

        let mut size = facts(&variables);
        size.size = Size::new(81, 24);
        assert!(
            must_draw(Some(&last), &size),
            "A new size must draw a frame."
        );

        let mut event = facts(&variables);
        event.events += 1;
        assert!(
            must_draw(Some(&last), &event),
            "An applied event must draw a frame."
        );

        let mut text = facts(&variables);
        text.own_message = "The program changed the time range.";
        assert!(
            must_draw(Some(&last), &text),
            "A new line of text of the program must draw a frame."
        );
    }

    /// The loop asks the runtime for its wait, and it never waits for zero.
    #[test]
    fn the_wait_of_the_loop_is_the_smaller_of_one_wake_and_the_time_until_a_refresh() {
        let ms = Duration::from_millis;
        assert_eq!(wait_of(None), WAKE);
        assert_eq!(wait_of(Some(ms(1_000))), WAKE);
        assert_eq!(wait_of(Some(ms(37))), ms(37));
        for millis in 0..=150 {
            assert!(
                wait_of(Some(ms(millis))) > Duration::ZERO,
                "The wait must stay above zero."
            );
        }
    }

    #[test]
    fn the_loop_waits_for_the_first_event_and_reads_the_rest_with_no_wait() {
        let mut waits = Vec::new();
        let queued = std::cell::Cell::new(3_u32);
        let events = read_burst(
            WAKE,
            |wait| {
                waits.push(wait);
                Ok(queued.get() > 0)
            },
            || {
                queued.set(queued.get() - 1);
                Ok(Event::Key(KeyCode::Tab.into()))
            },
        )
        .expect("The queue must not fail.");
        assert_eq!(
            events.len(),
            3,
            "One wake must read the whole burst, and not one key."
        );
        assert_eq!(
            waits,
            vec![WAKE, Duration::ZERO, Duration::ZERO, Duration::ZERO],
            "Only the first call waits."
        );
    }

    /// On the full screen, the key `Esc` shows every panel again, and only the
    /// key `q` stops the example. The row of that screen must therefore start
    /// with `esc back  q quit`, as the row of the program `thunderbox` does.
    /// The row of the dashboard names both keys that stop the example. ADR
    /// 0156 in `docs/contributor/adr` records the rule.
    #[test]
    fn the_row_of_the_keys_names_esc_back_on_the_full_screen_and_q_esc_quit_in_the_dashboard() {
        let (dashboard, full) = (keys_text(false), keys_text(true));
        assert!(
            dashboard.starts_with("q/esc quit  "),
            "The row of the dashboard must start with q/esc quit. Row: {dashboard:?}"
        );
        assert!(
            full.starts_with("esc back  q quit  "),
            "The row of the full screen must start with esc back and q quit. Row: {full:?}"
        );
        assert_eq!(
            full.strip_prefix("esc back  q quit"),
            dashboard.strip_prefix("q/esc quit"),
            "The two rows must name the same keys after the first hints."
        );
    }

    #[test]
    fn a_change_of_the_variables_draws_a_frame() {
        let declared = [thunderbox_core::Variable {
            name: "job".to_string(),
            label: None,
            options: vec!["web".into(), "db".into()],
            query: None,
            current: None,
        }];
        let before = Variables::new(&declared);
        let after = variable_key(Key::Char(']'), &before)
            .expect("The key must change the selection of the variable.");
        let last = facts(&before).into_owned();
        assert!(
            must_draw(Some(&last), &facts(&after)),
            "A new value of a variable must draw a frame."
        );
    }
}
