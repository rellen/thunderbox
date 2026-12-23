//! The pins of a few whole frames.
//!
//! A frame is one complete draw of the cells of the screen. A pin is a stored
//! form of each cell of one frame, and the folder `pin` holds each one. A test
//! here draws a frame with [`DashboardView::render`], and it compares each cell
//! with the pin: the character, the two colours, and the modifier. A change that
//! alters a cell of the frame then fails the test.
//!
//! No run of the tests writes a pin by itself. The command [`WRITE_COMMAND`]
//! writes each pin. Use it only for a change that alters the screen on purpose.
//!
//! A pin holds the cells of the panels alone. The program draws the title bar,
//! the row of the variables, the status row, and each dialog, and no pin holds
//! them.
//!
//! ADR 0215 in `docs/contributor/adr` records the decision.

use std::path::PathBuf;

use ratatui_core::buffer::Buffer;
use ratatui_core::style::{Color, Modifier};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};

mod common;
mod frames;
mod pin;

use frames::{
    EVERY_KIND, FIXED_WINDOW, area_of, check_data, missing_kinds, replace, screen_of, start,
    view_of,
};
use pin::Pin;

/// The variable that lets the test `write_each_pin` write.
const WRITE_VARIABLE: &str = "THUNDERBOX_WRITE_PINS";

/// The command that writes each pin.
const WRITE_COMMAND: &str = "THUNDERBOX_WRITE_PINS=1 cargo test -p thunderbox-dashboard \
                             --test frame_pins write_each_pin -- --ignored";

/// The width of the panels of each pinned frame, in cells.
const WIDTH: u16 = 110;

/// The height of the panels of each pinned frame, in cells. The screen holds one
/// more row above them and one more row below them.
const HEIGHT: u16 = 30;

/// The dashboard that holds the parts that [`EVERY_KIND`] does not draw.
///
/// Each panel of the kind `timeseries` draws its axes and its legend in another
/// form. The gauge has one meter, so it has room for its range row.
///
/// No panel reads the query `sine`. That query calls the function `sin`, and the
/// last bit of its result can change with the system. Each target with the
/// label `core` has a pattern for its name, so a new label changes no name.
const OPTIONS: &str = r#"
title = "options"
title_padding = "square"

[time]
from = "1767225480000"
to = "1767225600000"

[source.one]
kind = "testdata"

[source.cores]
kind = "testdata"
seed = 7
series = 8

[[panel]]
title = "gradient"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = { colors = ["magenta", "blue", "green", "yellow", "red"] }
time_labels = "in the line"
grid = { x = 0, y = 0, w = 12, h = 7 }
[[panel.target]]
source = "one"
expr = "random_walk"

[[panel]]
title = "stacked"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
legend = "border"
grid = { x = 12, y = 0, w = 12, h = 7 }
[[panel.target]]
source = "one"
expr = "cpu.user"
legend = "user"
[[panel.target]]
source = "one"
expr = "cpu.system"
legend = "system"

[[panel]]
title = "two sides"
kind = "timeseries"
unit = "bytes/s"
short = true
axis = "inside"
max_percentile = 90
legend = "border"
legend_decimals = 0
time_labels = "inside"
grid = { x = 0, y = 7, w = 12, h = 6 }
[[panel.target]]
source = "one"
expr = "network.rx"
legend = "in"
[[panel.target]]
source = "one"
expr = "network.tx"
legend = "out"
below = true

[[panel]]
title = "one meter"
kind = "gauge"
unit = "percent"
min = 0
max = 100
grid = { x = 12, y = 7, w = 6, h = 6 }
[[panel.threshold]]
value = 10.0
color = "warning"
[[panel.target]]
source = "one"
expr = "random_walk"

[[panel]]
title = "large"
kind = "stat"
unit = "bytes"
unit_color = true
grid = { x = 18, y = 7, w = 6, h = 6 }
[[panel.target]]
source = "one"
expr = "memory.bytes"

[[panel]]
title = "processes"
kind = "top"
sort = "lazy"
threshold_columns = ["cpu"]
grid = { x = 0, y = 13, w = 24, h = 6 }
[[panel.threshold]]
value = 10.0
color = "warning"
[[panel.threshold]]
value = 40.0
color = "critical"
[[panel.target]]
source = "one"
expr = "processes"

[[panel]]
title = "core charts"
kind = "grid"
by = "core"
border = { columns = true }
grid = { x = 0, y = 19, w = 24, h = 6 }
[[panel.target]]
name = "load"
source = "cores"
expr = "cpu.cores"
[[panel.target]]
name = "heat"
source = "cores"
expr = "temperature.cores"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
gradient = true
flex = 3
[[panel.part]]
kind = "value"
target = "heat"
unit = "celsius"
min = 40.0
max = 100.0
gradient = true
"#;

/// A frame that a pin holds.
struct PinnedFrame {
    /// The name of the frame, and of its file in the folder `pin`.
    name: &'static str,
    /// The text of the dashboard.
    dashboard: String,
    /// The title of the selected panel. Each other panel is not selected.
    selected: &'static str,
}

/// Returns each pinned frame.
///
/// Keep the list short. A person must read each difference of a pin, and a
/// person who must renew many pins stops to read them.
fn pinned_frames() -> [PinnedFrame; 2] {
    [
        PinnedFrame {
            name: "every-kind",
            // The dashboard of the budget reads `sine`. The text of `OPTIONS`
            // states why no pin reads that query.
            dashboard: replace(EVERY_KIND, "expr = \"sine\"", "expr = \"ramp\""),
            selected: "a chart",
        },
        PinnedFrame {
            name: "options",
            dashboard: OPTIONS.to_string(),
            selected: "processes",
        },
    ]
}

impl PinnedFrame {
    /// Returns the path of the file that holds the pin.
    fn path(&self) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/pin")
            .join(format!("{}.txt", self.name))
    }

    /// Draws the frame, and checks that each panel shows data.
    ///
    /// # Errors
    ///
    /// Returns the error of [`check_data`].
    async fn draw(&self) -> Result<Buffer, String> {
        let runtime = start(&self.dashboard, WIDTH, HEIGHT).await;
        self.draw_with(&runtime)
    }

    /// Draws one frame of a runtime that has its answers.
    ///
    /// # Errors
    ///
    /// Returns the error of [`check_data`].
    fn draw_with(&self, runtime: &DashboardRuntime) -> Result<Buffer, String> {
        let dashboard = runtime.dashboard();
        let snapshot = runtime.snapshot();
        let mut view: DashboardView = view_of(dashboard);
        let selected = dashboard
            .panels
            .iter()
            .position(|panel| panel.title == self.selected)
            .expect("The dashboard must hold the selected panel.");
        view.select(selected);
        let mut buf = Buffer::empty(screen_of(WIDTH, HEIGHT));
        view.render(dashboard, &snapshot, area_of(WIDTH, HEIGHT), &mut buf);
        check_data(self.name, dashboard, &snapshot, &buf)?;
        Ok(buf)
    }

    /// Compares a draw of the frame with the pin in its file.
    ///
    /// # Errors
    ///
    /// Returns an error when the file is not a pin, or when a cell differs.
    fn compare(&self, buf: &Buffer) -> Result<(), String> {
        let path = self.path();
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("The file {} is not readable: {error}.", path.display()))?;
        Pin::parse(&text)?.compare(&Pin::of(buf))
    }
}

/// Checks one frame against its pin.
///
/// # Panics
///
/// Panics when a panel shows no data, and when a cell differs from the pin.
async fn check_pin(name: &str) {
    let frame = pinned_frames()
        .into_iter()
        .find(|frame| frame.name == name)
        .expect("The list of the pinned frames must hold the frame.");
    let buf = frame.draw().await.unwrap_or_else(|error| panic!("{error}"));
    if let Err(error) = frame.compare(&buf) {
        panic!(
            "The frame {name:?} is not equal to its pin \
             crates/thunderbox-dashboard/tests/pin/{name}.txt.\n{error}\n\
             Repair the code when the change must not alter the screen. Write a new pin only \
             when the change alters the screen on purpose. This command writes each pin:\n  \
             {WRITE_COMMAND}\n\
             Then read the difference of each pin with git diff, and give the reason in the \
             commit message."
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_frame_with_a_panel_of_each_kind_equals_its_pin() {
    check_pin("every-kind").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_frame_with_the_options_of_the_panels_equals_its_pin() {
    check_pin("options").await;
}

/// Writes each pin. A person runs it with [`WRITE_COMMAND`].
///
/// The attribute `ignore` keeps it out of a run of the tests. A run with
/// `--include-ignored` also starts it, so it writes only when the variable
/// [`WRITE_VARIABLE`] is set.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "It writes each pin, and a person starts it for a change that alters the screen."]
async fn write_each_pin() {
    if std::env::var_os(WRITE_VARIABLE).is_none() {
        println!("The variable {WRITE_VARIABLE} is not set, so the test wrote no pin.");
        return;
    }
    for frame in pinned_frames() {
        let buf = frame.draw().await.unwrap_or_else(|error| panic!("{error}"));
        let text = Pin::of(&buf)
            .to_text()
            .unwrap_or_else(|error| panic!("{error}"));
        std::fs::write(frame.path(), text).expect("The file of the pin must be writable.");
    }
}

#[test]
fn a_pinned_frame_holds_a_panel_of_each_kind() {
    let frames = pinned_frames();
    let dashboards: Vec<&str> = frames.iter().map(|f| f.dashboard.as_str()).collect();
    let missing = missing_kinds(&dashboards);
    assert!(
        missing.is_empty(),
        "No pinned frame holds a panel of these kinds: {missing:?}."
    );
}

#[test]
fn the_check_of_the_kinds_names_a_kind_that_no_frame_holds() {
    let missing = missing_kinds(&[OPTIONS]);
    assert!(
        missing.contains(&thunderbox_core::PanelKind::Strip),
        "The dashboard of the options has no strip panel, but the check names {missing:?}."
    );
}

#[test]
fn each_pinned_frame_has_the_fixed_window_and_reads_no_sine() {
    for frame in pinned_frames() {
        assert!(
            frame.dashboard.contains(FIXED_WINDOW),
            "The frame {:?} must have the fixed window.",
            frame.name
        );
        assert!(
            !frame.dashboard.contains("\"sine\""),
            "The frame {:?} must not read the query sine, because its last bit can change \
             with the system.",
            frame.name
        );
    }
}

/// Returns `true` when a cell of the frame has this character in this colour.
fn has_cell(buf: &Buffer, symbol: &str, color: Color) -> bool {
    buf.content()
        .iter()
        .any(|cell| cell.symbol() == symbol && cell.fg == color)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_pinned_frames_draw_each_part_that_a_pin_must_hold() {
    let mut rows: Vec<String> = Vec::new();
    let mut frames: Vec<Buffer> = Vec::new();
    for frame in pinned_frames() {
        let buf = frame.draw().await.expect("Each panel must show data.");
        rows.extend(
            buf.content()
                .chunks(usize::from(WIDTH))
                .map(|row| row.iter().map(|cell| cell.symbol()).collect()),
        );
        frames.push(buf);
    }
    // The default theme draws the border of the selected panel in cyan, and each
    // other border in dark gray. The scroll bar takes the colour of its border.
    for (part, symbol) in [("a corner", "╭"), ("a scroll bar", "▲")] {
        for (state, color) in [("selected", Color::Cyan), ("not selected", Color::DarkGray)] {
            assert!(
                frames.iter().any(|buf| has_cell(buf, symbol, color)),
                "The pinned frames must draw {part} of a panel that is {state}."
            );
        }
    }
    assert!(
        rows.iter()
            .flat_map(|row| row.split('│'))
            .any(|part| part.starts_with("0%") && part.ends_with(" 100%")),
        "The pinned frames must draw the range row of a gauge."
    );
    for (part, text) in [
        ("the label of an axis of time", "23:59:00"),
        ("the label of an axis of values", " 50%│"),
        ("the legend of a chart", "■user"),
        ("a title with round padding", "╮a chart╭"),
        ("a title with square padding", "┐stacked┌"),
    ] {
        assert!(
            rows.iter().any(|row| row.contains(text)),
            "The pinned frames must draw {part}, which holds the text {text:?}."
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_draws_of_a_pinned_frame_give_the_same_cells() {
    for frame in pinned_frames() {
        let runtime = start(&frame.dashboard, WIDTH, HEIGHT).await;
        let first = Pin::of(
            &frame
                .draw_with(&runtime)
                .expect("Each panel must show data."),
        );
        let second = Pin::of(
            &frame
                .draw_with(&runtime)
                .expect("Each panel must show data."),
        );
        let other = Pin::of(&frame.draw().await.expect("Each panel must show data."));
        assert_eq!(first.compare(&second), Ok(()), "The second draw differs.");
        assert_eq!(first.compare(&other), Ok(()), "A second runtime differs.");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_with_a_panel_that_shows_no_data_returns_an_error_before_the_comparison() {
    // Each change makes one panel show no data. The error must name the reason,
    // and not a cell that differs.
    let changes = [
        // testdata knows no such query, so the panel holds an error.
        (
            "expr = \"cpu.user\"",
            "expr = \"unknown\"",
            "must show data",
        ),
        // The list of the processes has no column of time, so a chart of it
        // holds no point.
        (
            "expr = \"cpu.user\"",
            "expr = \"processes\"",
            "without data",
        ),
    ];
    for (from, to, reason) in changes {
        let mut dashboard = replace(OPTIONS, from, to);
        // The panel has a second target, which must not supply data.
        dashboard = replace(&dashboard, "expr = \"cpu.system\"", to);
        let frame = PinnedFrame {
            name: "options",
            dashboard,
            selected: "processes",
        };
        let error = frame
            .draw()
            .await
            .expect_err("The frame must return an error.");
        assert!(
            error.contains(reason) && error.contains("options"),
            "The error must hold the text {reason:?}, and it is {error:?}."
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_that_waits_for_its_first_answer_returns_an_error() {
    let frame = &pinned_frames()[1];
    let runtime = start(&frame.dashboard, WIDTH, HEIGHT).await;
    let dashboard = runtime.dashboard();
    let mut snapshot = (*runtime.snapshot()).clone();
    snapshot.panels[0] = thunderbox_dashboard::PanelState::Loading;
    let mut buf = Buffer::empty(screen_of(WIDTH, HEIGHT));
    view_of(dashboard).render(dashboard, &snapshot, area_of(WIDTH, HEIGHT), &mut buf);
    let error = check_data(frame.name, dashboard, &snapshot, &buf)
        .expect_err("The frame must return an error.");
    assert!(
        error.contains("Its state is Loading"),
        "The error must name the state of the panel, and it is {error:?}."
    );
}

/// A change of one cell of a small frame.
type Change = fn(&mut Buffer);

/// Returns a small frame of 4 by 2 cells.
fn small() -> Buffer {
    let mut buf = Buffer::with_lines(["cpu ", " 5% "]);
    buf[(0, 0)].set_fg(Color::Gray);
    buf[(1, 1)].set_fg(Color::Black).set_bg(Color::Cyan);
    buf
}

/// The text of the pin of [`small`].
const SMALL: &str = "size 4 by 2\n\ncharacters\n  0 |cpu |\n  1 | 5% |\n\nstyles\n  0: 0 gray, \
                     1 reset\n  1: 0 reset, 1 black on cyan, 2 reset\n";

#[test]
fn a_pin_holds_the_characters_and_the_styles_and_its_text_gives_the_same_pin() {
    let pin = Pin::of(&small());
    assert_eq!(pin.to_text().as_deref(), Ok(SMALL));
    assert_eq!(Pin::parse(SMALL), Ok(pin));
}

#[test]
fn a_change_of_each_part_of_a_cell_fails_the_comparison() {
    let pin = Pin::parse(SMALL).expect("The text must be a pin.");
    assert_eq!(pin.compare(&Pin::of(&small())), Ok(()));
    let changes: [(Change, &str); 4] = [
        (
            |buf| {
                buf[(2, 1)].set_symbol("#");
            },
            "column 2, row 1: the old value is \"%\" in reset, and the new value is \"#\" in reset",
        ),
        (
            |buf| {
                buf[(0, 0)].set_fg(Color::DarkGray);
            },
            "column 0, row 0: the old value is \"c\" in gray, and the new value is \"c\" in \
             dark-gray",
        ),
        (
            |buf| {
                buf[(3, 0)].set_bg(Color::Rgb(1, 2, 255));
            },
            "column 3, row 0: the old value is \" \" in reset, and the new value is \" \" in \
             reset on #0102ff",
        ),
        (
            |buf| {
                buf[(1, 0)].modifier = Modifier::BOLD;
            },
            "column 1, row 0: the old value is \"p\" in reset, and the new value is \"p\" in \
             reset+bold",
        ),
    ];
    for (change, place) in changes {
        let mut buf = small();
        change(&mut buf);
        let error = pin
            .compare(&Pin::of(&buf))
            .expect_err("The changed cell must fail the comparison.");
        assert!(
            error.starts_with("1 of 8 cells differ.") && error.contains(place),
            "The error must hold the text {place:?}, and it is {error:?}."
        );
    }
}

#[test]
fn two_frames_of_a_different_size_fail_the_comparison() {
    let pin = Pin::of(&Buffer::with_lines(["    ", "    "]));
    // The first frame has the same count of cells as the pin.
    for lines in [vec!["  "; 4], vec!["    "; 3], vec!["     "; 2]] {
        let error = pin
            .compare(&Pin::of(&Buffer::with_lines(lines)))
            .expect_err("The size must fail the comparison.");
        assert!(
            error.starts_with("The size changed. The pin holds 4 by 2 cells"),
            "The error must name the size, and it is {error:?}."
        );
    }
}

#[test]
fn a_failure_counts_each_cell_and_names_the_first_twenty() {
    let old = Pin::of(&Buffer::with_lines(["a".repeat(15), "a".repeat(15)]));
    let new = Pin::of(&Buffer::with_lines(["b".repeat(15), "b".repeat(15)]));
    let error = old.compare(&new).expect_err("Each cell differs.");
    assert!(
        error.starts_with("30 of 30 cells differ. The count in each row is row 0: 15, row 1: 15."),
        "The error must count the cells, and it is {error:?}."
    );
    assert_eq!(error.lines().count(), 21, "The error is {error:?}.");
}

#[test]
fn a_text_that_is_not_a_pin_returns_an_error() {
    let faults = [
        ("size 4 by 2", "size 4 by 3"),
        ("size 4 by 2", "size 5 by 2"),
        ("  1 | 5% |\n", ""),
        ("  1 | 5% |", "  1 | 5%|"),
        ("0 gray", "1 gray"),
        ("1 reset\n", "9 reset\n"),
        ("\nstyles\n", "\n"),
        // A merge can join two lists of runs.
        ("0 gray, 1 reset", "0 gray, 1 gray, 1 reset"),
    ];
    assert!(Pin::parse("").is_err(), "An empty text is not a pin.");
    for (from, to) in faults {
        let text = replace(SMALL, from, to);
        assert!(
            Pin::parse(&text).is_err(),
            "The change of {from:?} to {to:?} must return an error."
        );
    }
}

#[test]
fn a_pin_does_not_hold_a_cell_of_two_characters_or_of_a_control_character() {
    for symbol in ["e\u{301}", "\n"] {
        let mut buf = small();
        buf[(2, 0)].set_symbol(symbol);
        let error = Pin::of(&buf)
            .to_text()
            .expect_err("The cell must return an error.");
        assert!(
            error.contains("column 2, row 0"),
            "The error must name the cell, and it is {error:?}."
        );
    }
}

#[test]
fn each_colour_and_each_modifier_has_a_name_of_its_own() {
    assert!(
        pin::modifiers_without_a_name().is_empty(),
        "Give a name in pin/mod.rs to {:?}.",
        pin::modifiers_without_a_name()
    );
    let colors = [
        Color::Reset,
        Color::Black,
        Color::Red,
        Color::Green,
        Color::Yellow,
        Color::Blue,
        Color::Magenta,
        Color::Cyan,
        Color::Gray,
        Color::DarkGray,
        Color::LightRed,
        Color::LightGreen,
        Color::LightYellow,
        Color::LightBlue,
        Color::LightMagenta,
        Color::LightCyan,
        Color::White,
        Color::Rgb(0, 0, 1),
        Color::Indexed(1),
    ];
    let modifiers = Modifier::all().iter();
    let mut cells: Vec<Buffer> = Vec::new();
    for color in colors {
        for background in [false, true] {
            let mut buf = Buffer::with_lines(["x"]);
            if background {
                buf[(0, 0)].set_bg(color);
            } else {
                buf[(0, 0)].set_fg(color);
            }
            cells.push(buf);
        }
    }
    for modifier in modifiers {
        let mut buf = Buffer::with_lines(["x"]);
        buf[(0, 0)].modifier = modifier;
        cells.push(buf);
    }
    let names: std::collections::BTreeSet<String> = cells
        .iter()
        .map(|buf| Pin::of(buf).to_text().expect("The cell must fit a pin."))
        .collect();
    // The colour `Reset` of the text and of the background gives one cell.
    assert_eq!(names.len(), cells.len() - 1, "Two styles have one name.");
}
