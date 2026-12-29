//! The code of the programs thunderbox and floc.
//!
//! The package builds two programs, and each one runs this library. The
//! program `thunderbox` is the dashboard platform, and the program `floc` is
//! the monitor of this machine. [`Program`] names them. ADR 0203 in
//! `docs/contributor/adr` records the decision.
//!
//! The program owns the terminal and the event loop. It drives
//! `thunderbox-dashboard`, which runs the queries. The same runtime serves this
//! program, and another program that holds a thunderbox dashboard. Only the
//! owner of the terminal changes. A server for SSH does not exist yet, and ADR
//! 0013 in `docs/contributor/adr` states the plan for it.
//!
//! The files `src/main.rs` and `src/bin/floc.rs` hold the two programs, and
//! each one calls [`main`]. The library exports that function and [`Program`]
//! alone, so the lints of the documentation read two items.

#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

mod dialog;
mod logger;
mod service;
mod sources;
mod stop;
mod store_file;

use anyhow::{Context, Result, bail};
use dialog::Dialog;
use ratatui::crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
    MouseEventKind,
};
use ratatui::crossterm::queue;
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use ratatui::layout::{Constraint, Layout, Rect, Size};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use store_file::StoreArgs;
use thunderbox_core::{
    Dashboard, PanelKind, RelativeTime, TimeRange, TimeWindow, Timestamp, TitleBarLine, now_ms,
};
use thunderbox_dashboard::{
    Consumed, DashboardRuntime, DashboardView, Key, Mouse, MouseKind, Snapshot, Variables,
    full_screen_key, row_key, time_key, variable_key,
};
use thunderbox_source_sysinfo::{KIND as SYSINFO_KIND, Usage, UsageReader, machine_key};
use thunderbox_widgets::{
    ClockZone, NumberFormat, Theme, format_from_now, format_value, format_window,
};

/// The dashboard that floc shows when a person names no file. It reads this
/// machine through the data source `sysinfo`.
const FLOC_DASHBOARD: &str = include_str!("floc.toml");

/// The dashboard that thunderbox shows when a person names no file. It reads
/// the data source `testdata` alone, so it shows no data of this machine.
const THUNDERBOX_DASHBOARD: &str = include_str!("thunderbox.toml");

/// A program of this package.
///
/// The package builds two programs, and each one runs this library through
/// [`main`]. The two programs read the same dashboard files, options, keys,
/// and variables. They differ in their names, and in the dashboard that they
/// show when a person names no file. ADR 0203 in `docs/contributor/adr`
/// records the decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    /// The dashboard platform. With no file, it shows a dashboard over the data
    /// source `testdata`, which reads no data of this machine.
    Thunderbox,
    /// The monitor of this machine. With no file, it shows a dashboard over the
    /// data source `sysinfo`. That data source reads the processor, the
    /// memory, the network, and the processes of this machine.
    Floc,
}

impl Program {
    /// Returns the name of the program. Each text that names the program
    /// writes this name.
    fn name(self) -> &'static str {
        match self {
            Self::Thunderbox => "thunderbox",
            Self::Floc => "floc",
        }
    }

    /// Returns the text of the dashboard that the program shows when a person
    /// names no file.
    fn dashboard(self) -> &'static str {
        match self {
            Self::Thunderbox => THUNDERBOX_DASHBOARD,
            Self::Floc => FLOC_DASHBOARD,
        }
    }

    /// Returns the first lines of the help text, which describe the program
    /// and its own dashboard.
    fn about(self) -> &'static str {
        match self {
            Self::Thunderbox => THUNDERBOX_ABOUT,
            Self::Floc => FLOC_ABOUT,
        }
    }

    /// Returns the sentence of the help text that states what the program
    /// shows when a person names no file.
    fn no_file(self) -> &'static str {
        match self {
            Self::Thunderbox => {
                "The program shows the\n            dashboard inside it when a person names no file."
            }
            Self::Floc => {
                "The program shows the\n            state of this machine when a person names no file."
            }
        }
    }
}

/// The first lines of the help text of thunderbox.
const THUNDERBOX_ABOUT: &str = "\
thunderbox is a dashboard platform for the terminal.

The dashboard inside the program shows each type of panel over the data
source testdata, which makes its own values. It reads no data of this
machine. The program floc shows this machine.
";

/// The first lines of the help text of floc.
const FLOC_ABOUT: &str = "\
floc shows the state of this machine on the terminal.

The dashboard inside the program reads this machine. It draws the processor,
each core, the memory, the network, and the processes. floc runs the code of
thunderbox, so it also shows each dashboard file of thunderbox.
";

/// The paragraph of the help text that follows the line of the usage.
const USAGE_NOTE: &str =
    "    The argument -- ends the options, and each argument after it is a file
    name. A file name that starts with a dash needs ./ in front of it, or --
    before it.
";

/// Returns the text that the program writes for the `--help` option.
///
/// The text starts with the lines of the program: [`Program::about`], the
/// usage, and the argument `FILE`. The shared text [`HELP`] follows, so both
/// programs list the same options, variables, and keys from one source.
fn help_text(program: Program) -> String {
    let name = program.name();
    format!(
        "{about}\nUsage:\n    {name} [OPTION] [--] [FILE]\n\n{USAGE_NOTE}\nArguments:\n    \
         FILE    The dashboard to show, as a TOML file. {no_file}\n\n{HELP}",
        about = program.about(),
        no_file = program.no_file(),
    )
}

/// The part of the help text that both programs share.
///
/// It holds the options, the store file, the logger, the variables, and
/// every key.
/// [`help_text`] puts the lines of each program before it.
const HELP: &str = "\
Options:
    -h, --help           Write this text and stop.
    -V, --version        Write the version and stop.
    --no-mouse           Leave the mouse to the terminal, so that it selects
                         text as it does for any other program.
    --no-store           Keep the samples of this machine in memory alone.
    --store-file PATH    Keep the samples of this machine in the file PATH.
    --state-dir DIR      Keep the samples of this machine in a file in the
                         folder DIR.
    --log                Log the samples of this machine with no dashboard,
                         until a signal stops the program.
    --service-file       Write the file that tells launchd or systemd to run
                         the logger, and stop.
    --install-logger     Start the logger now and at each login, and stop.
    --remove-logger      Stop that logger, let it start no more, and stop.

    The options --store-file and --state-dir together return an error.

Store file:
    A dashboard that reads this machine keeps its samples in a store. The
    program writes the store to a file each 60 seconds and at the exit, and
    it reads the file at the start. A restart then keeps the samples. The
    file name holds the host name of the machine. The default folder is
    thunderbox in $XDG_STATE_HOME on Linux, or ~/.local/state/thunderbox
    when XDG_STATE_HOME is not set. On macOS, the default folder is
    ~/Library/Application Support/thunderbox. The programs thunderbox and
    floc use the same folder and the same variables, so floc keeps the
    samples that thunderbox saved.

Logger:
    The option --log starts a logger, which draws nothing. A logger
    keeps the samples of this machine in the store file while no dashboard
    runs. A dashboard that starts later then shows those samples. The
    logger keeps 24 hours of samples. It writes the file each 5 minutes
    and at its stop. A dashboard that starts takes the store file from the
    logger, and the logger takes the file again after that dashboard
    stops. The signal SIGTERM stops the logger, and the program then
    returns 0.

    The option --install-logger starts the logger now and at each login.
    It writes a service file, and it gives the file to launchd on macOS,
    or to systemd on Linux. The service file is in ~/Library/LaunchAgents
    on macOS. On Linux, it is in systemd/user in $XDG_CONFIG_HOME, or in
    ~/.config/systemd/user when XDG_CONFIG_HOME is not set. Run the option
    again after you move the program or the store file. The option
    --remove-logger stops the logger and deletes the service file. It
    keeps the samples.

    The option --service-file writes the service file to the standard
    output alone. It installs no file and starts no service.

Environment:
    THUNDERBOX_STORE_FILE    Do what --store-file does.
    THUNDERBOX_STATE_DIR     Do what --state-dir does. THUNDERBOX_STORE_FILE
                             wins over this variable.
    THUNDERBOX_NO_STORE      Do what --no-store does, for the value 1, true,
                             yes, or on.
    THUNDERBOX_NO_MOUSE      Do what --no-mouse does, for the value 1, true,
                             yes, or on.
    HOME                     Name the home folder, which the text above writes
                             as ~.
    TZ                       Name the time zone of a dashboard that shows the
                             local time.

    An option of the command line wins over each variable. The option
    --no-store and the variable THUNDERBOX_NO_STORE win over every place.

Keys:
    q         Show the dialog that asks whether to stop the program.
    Esc       Show the dialog that asks whether to stop the program. While z
              shows one panel, show every panel again.
    Ctrl+C    Stop the program at once, with no dialog.
    Tab       Select the next panel.
    Shift+Tab Select the panel before.
    m         Change the glyph that a chart draws a point with.
    r         Run the queries again.
    Left      Move the time range back by half of its width.
    Right     Move the time range forward by half of its width.
    -         Make the time range wider, to the next step.
    +, =      Make the time range narrower, to the step before.
    0         Return to the time range that the dashboard states.
    f         Hold a time range that follows the clock behind, or make a held one follow it.
    v         Select the next variable of the dashboard.
    ]         Take the choice that follows, on the variable that you selected.
    [         Take the choice before it, on the variable that you selected.
    ,  <      Put the rows of the selected table panel or top panel in order
              by the column at the left of the column that gives the order now.
    .  >      Put the rows of the selected table panel or top panel in order
              by the column at the right of the column that gives the order now.
    i, I      Reverse the order of the rows of the selected table panel or top
              panel. Press i again for the order of the column.
    PgUp      Move the rows of the selected table panel or top panel up by one
              page.
    PgDn      Move the rows of the selected table panel or top panel down by
              one page.
    Home      Show the first rows of the selected table panel or top panel.
    End       Show the last rows of the selected table panel or top panel.
    Enter     Collapse or expand the row panel that you selected. On a chart
              that shows groups of series, open the menu of the groups.
    Space     Collapse or expand the row panel that you selected, as Enter
              does.
    z         Show the selected panel alone, in the whole area of the panels.
              Tab and Shift+Tab then show another panel. Press z or Esc to
              show every panel again.

Dialog:
    The keys y, Enter, and q stop the program. The keys n and Esc close the
    dialog, and the dashboard stays as it was. Every other key does nothing,
    and Ctrl+C still stops the program. The queries run behind the dialog.

Menu:
    The menu lists the groups of a chart. The keys Up and Down move in the
    menu, Enter shows the group under the cursor, and Esc closes the menu
    with no change. Every other key does nothing, and Ctrl+C still stops the
    program.

Mouse:
    A click on a panel selects it. The wheel moves the rows of the table
    panel or top panel under the pointer by 3 rows. A panel that holds more
    rows than it shows draws a scroll bar in its right border. A click on a
    button of the bar moves the rows by one row. A click on the track moves
    them by one page, and a drag of the thumb moves them with the pointer.
    The top border counts the rows above the view, and the bottom border
    counts the rows below it. The option --no-mouse turns the mouse off.

Rows:
    The default place of the view of a table panel is its newest rows. The
    default place of a top panel, and of a table panel in the order of a
    column, is the first rows of the order. At the default place, the view
    follows the new data. A view that you moved keeps its place. A move to
    the default place with a key, the wheel, or the bar makes the view
    follow again. A new order of the sort returns the view to the default
    place.

Sort:
    A column of numbers puts the largest number first, and a column of text
    puts its text from A to Z. The key i reverses that order, and a new
    column starts in its own order again. An arrow beside the header shows
    the order. After its last column, a table panel returns to the order of
    the data, and a top panel returns to its first column. The field
    sortable of a panel lists the columns that the keys select. The program
    keeps the order until it stops, and it never writes the dashboard file.
    The column lazy of the processes also moves each busy process up to the
    top of a top panel, unless the order is reversed.

Steps:
    The keys - and + move the width of the time range along these steps:
    1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d, 2d, 3d,
    5d, and 7d. A width between two steps goes to the next step. After the
    last step, - doubles the width, up to 3650 days. Before the first step,
    + halves the width, down to 1 second. The field range_steps of a
    dashboard file can state other steps.
";

/// The part of the sentence of a window that follows the clock behind, which
/// names the two keys that change that window.
///
/// The key `f` holds the window, and the key `0` returns the range of the
/// dashboard.
const FOLLOWING_HINT: &str = "Press f to hold, or 0 to return.";

/// The short form of [`FOLLOWING_HINT`].
///
/// The row draws this form only when the complete sentence does not fit.
/// `CLAUDE.md` lists it in section 1.5.
const FOLLOWING_HINT_SHORT: &str = "f holds, 0 returns.";

/// The keys that the status row lists.
///
/// The row writes a short hint for each key, and it writes two spaces between
/// two hints. A reader then reads the list as one part, and the whole list
/// fits a terminal of 80 columns. It takes 79 cells. The `--help` text and
/// `docs/user/reference/command-line.md` hold the complete sentence for each
/// key.
///
/// The list starts with [`QUIT_KEY`]. ADR 0156 in `docs/contributor/adr`
/// records that hint.
///
/// `crates/thunderbox-dashboard/examples/full_embed.rs` holds a copy of this
/// text, character for character. That crate cannot depend on this one, so no
/// constant serves both places. The tests of `help_tests.rs` compare the two.
/// They also compare the keys of this list with [`HELP`], and the keys of
/// [`HELP`] with the keys that act on the program. ADR 0217 in
/// `docs/contributor/adr` records the rules. Record each scene again that draws
/// this row when you change the list. `CLAUDE.md` section 6 names those scenes.
const KEYS: &str =
    "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range";

/// The key hint that the status row adds for a dashboard that holds a row
/// panel.
///
/// The key `Enter` collapses or expands the row panel that a person selected.
/// [`KEYS`] fills most of a terminal of 80 columns, so the row adds this hint
/// only while it fits. A dashboard that holds no row panel never shows it, so
/// the status row of such a dashboard stays as it was.
const ROW_KEY: &str = "enter fold";

/// The key hint that the status row adds for the key of the full screen.
///
/// The full screen is the state in which one panel fills the whole area of the
/// panels. The key `z` shows the selected panel in that way. The row adds this
/// hint after the list of the keys, and after [`ROW_KEY`] when that hint
/// shows. It adds the hint only while it fits, and only while the screen shows
/// every panel. [`with_full_screen_key`] holds the rule. ADR 0139 in
/// `docs/contributor/adr` records it.
const FULL_SCREEN_KEY: &str = "z full screen";

/// The key hint that the status row adds while the selected panel holds
/// groups of series.
///
/// The key `Enter` opens the menu of the groups of the selected panel. The
/// row adds this hint after [`ROW_KEY`], and before [`FULL_SCREEN_KEY`]. It
/// adds the hint only while it fits. [`with_group_key`] holds the rule, and
/// ADR 0169 in `docs/contributor/adr` records it.
const GROUP_KEY: &str = "enter group";

/// The hint of the keys of the sort, which the status row can add.
///
/// The row adds the hint while the selected panel is a table panel or a top
/// panel whose keys of the sort are on.
/// The keys `,` and `.` move the order of the rows to the column at the left
/// or at the right. The keys `<` and `>` do the same, so the hint names the
/// two keys that need no shift key. The key `i` puts the rows in the reverse
/// order (ADR 0202 in `docs/contributor/adr`). The row adds this hint after
/// [`ROW_KEY`], in the place of [`GROUP_KEY`], and before [`FULL_SCREEN_KEY`].
/// It adds the hint only while it fits. [`with_sort_key`] holds the rule, and
/// ADR 0188 in `docs/contributor/adr` records it.
const SORT_KEY: &str = ",.i sort";

/// The list of the keys while the menu of the groups is open.
///
/// The menu takes every key while it is open, so the list of the dashboard
/// names keys that do nothing at that time. The row writes this list in its
/// place, and it adds no hint. `CLAUDE.md` lists the form in section 1.5.
const MENU_KEYS: &str = "arrows move  enter choose  esc close";

/// The key that the list of the keys names first on the full screen.
///
/// The key `Esc` shows every panel again on the full screen, and it opens the
/// dialog of [`dialog`] at every other time. [`full_screen_keys`] returns the
/// list of the full screen. ADR 0139 in `docs/contributor/adr` records the
/// rule.
const BACK_KEY: &str = "esc back";

/// The first hint of [`KEYS`].
///
/// In the dashboard, the key `q` and the key `Esc` each open the dialog that
/// asks the person to confirm before the program stops. The hint names both
/// keys. `CLAUDE.md` lists it in section 1.5, and ADR 0156 in
/// `docs/contributor/adr` records it.
const QUIT_KEY: &str = "q/esc quit";

/// The hint that names the key `q` in the list of the full screen.
///
/// On the full screen, the key `Esc` shows every panel again, so the key `q`
/// alone opens the dialog. The hint therefore names `q` alone.
const FULL_SCREEN_QUIT_KEY: &str = "q quit";

/// Returns the list of the keys on the full screen.
///
/// The list is [`BACK_KEY`], then [`FULL_SCREEN_QUIT_KEY`], and then the
/// hints of [`KEYS`] after [`QUIT_KEY`]. Two spaces stand between two hints.
/// The list takes 85 cells. ADR 0139 and ADR 0156 in `docs/contributor/adr`
/// record the rule.
fn full_screen_keys() -> String {
    let rest = KEYS.strip_prefix(QUIT_KEY).unwrap_or(KEYS);
    format!("{BACK_KEY}  {FULL_SCREEN_QUIT_KEY}{rest}")
}

/// The keys that the row of the variables lists.
///
/// The row writes this list after the variables, and it writes it only while
/// the list fits. The `--help` text and `docs/user/reference/command-line.md`
/// hold the complete sentence for each key.
const VARIABLE_KEYS: &str = "v next variable  [] value";

/// The gap between two sentences of the status row.
const GAP: &str = "    ";

/// The time that a set of queries must wait before the status row reports it.
///
/// A set of queries is the whole group of queries that one refresh sends. The
/// runtime times each set from the moment when it started that set. A data
/// source that answers at once therefore changes no text, and the row stays
/// quiet on a dashboard that refreshes each second.
const SLOW_ANSWER: Duration = Duration::from_secs(1);

/// The age that the numbers must reach before the status row reports it.
const OLD_NUMBERS: Duration = Duration::from_secs(5);

/// What a person asked the program to do.
///
/// [`parse_arguments`] returns this value when it can read the command line.
#[derive(Debug, PartialEq)]
enum Command {
    /// Show a dashboard. The program reads the named file, or it uses the
    /// default dashboard when the command line names no file. The path keeps
    /// each byte of the argument, so a name that is not text reaches the file
    /// system unchanged.
    Run(Run),
    /// Write a text to the standard output and stop. The options `--help` and
    /// `--version` give this command.
    Write(String),
    /// Run the logger, which keeps the samples of this machine with no
    /// dashboard. The option `--log` gives this command. ADR 0219 in
    /// `docs/contributor/adr` records the rules.
    Log(StoreArgs),
    /// Write the file that tells a service manager to run the logger, and
    /// stop. The option `--service-file` gives this command.
    ServiceFile(StoreArgs),
    /// Write that file to its place, and start the logger. The option
    /// `--install-logger` gives this command. ADR 0226 in
    /// `docs/contributor/adr` records the rules.
    InstallLogger(StoreArgs),
    /// Stop that logger, and delete the file. The option `--remove-logger`
    /// gives this command.
    RemoveLogger(StoreArgs),
}

/// What a command line that shows a dashboard states.
#[derive(Debug, Default, PartialEq)]
struct Run {
    /// The file of the dashboard, or `None` for the dashboard inside the
    /// program.
    file: Option<PathBuf>,
    /// The options of the store file.
    store: StoreArgs,
    /// `true` for the option `--no-mouse`, which leaves the mouse to the
    /// terminal.
    no_mouse: bool,
}

/// A command line that the program cannot read.
#[derive(Debug, PartialEq)]
enum ArgumentError {
    /// An argument starts with a dash, and the program knows no such option.
    /// The message names the program.
    UnknownOption(Program, OsString),
    /// The command line names a second file. The program shows one dashboard.
    SecondFile(PathBuf),
    /// An option that needs a value is the last argument, or its value is
    /// empty. The text is the name of the option. The message names the
    /// program.
    NoValue(Program, &'static str),
    /// The command line holds both `--store-file` and `--state-dir`.
    FileAndFolder,
    /// The command line holds an option that shows no dashboard, and it names
    /// a file of a dashboard. The text is the name of the option.
    FileWithOption(&'static str, PathBuf),
    /// The command line holds two options of the logger. The texts are the
    /// names of the first two.
    TwoCommands(&'static str, &'static str),
}

impl fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(program, option) => write!(
                f,
                "The program does not know the option {}. Run {} --help to read the list \
                 of the options.",
                option.to_string_lossy(),
                program.name()
            ),
            Self::SecondFile(path) => write!(
                f,
                "The command line names a second file, {}. The program shows one dashboard \
                 only.",
                path.display()
            ),
            Self::NoValue(program, option) => write!(
                f,
                "The option {option} needs a value. Run {} --help to read the list of the \
                 options.",
                program.name()
            ),
            Self::FileAndFolder => write!(
                f,
                "The command line holds both {STORE_FILE_OPTION} and {STATE_DIR_OPTION}. \
                 The first option names the whole path of the store file, so the second \
                 option would do nothing."
            ),
            Self::FileWithOption(option, path) => write!(
                f,
                "The command line holds the option {option} and the file {}. That option \
                 shows no dashboard.",
                path.display()
            ),
            Self::TwoCommands(first, second) => write!(
                f,
                "The command line holds both {first} and {second}. Each of the two options \
                 states what the program does, so give one of them."
            ),
        }
    }
}

/// The option that turns the store file off.
const NO_STORE_OPTION: &str = "--no-store";

/// The option that leaves the mouse to the terminal.
const NO_MOUSE_OPTION: &str = "--no-mouse";

/// The variable of the environment that does what [`NO_MOUSE_OPTION`] does.
///
/// The values of [`store_file::turns_off`] turn the capture of the mouse off.
const NO_MOUSE_VARIABLE: &str = "THUNDERBOX_NO_MOUSE";

/// The option that gives the whole path of the store file.
const STORE_FILE_OPTION: &str = "--store-file";

/// The option that gives the folder of the store file.
const STATE_DIR_OPTION: &str = "--state-dir";

/// The option that runs the logger.
const LOG_OPTION: &str = "--log";

/// The option that writes the file for a service manager.
const SERVICE_FILE_OPTION: &str = "--service-file";

/// The option that installs the logger as a service and starts it.
const INSTALL_LOGGER_OPTION: &str = "--install-logger";

/// The option that stops the logger and removes its service.
const REMOVE_LOGGER_OPTION: &str = "--remove-logger";

/// The options that run a command of the logger in place of a dashboard.
const LOGGER_OPTIONS: [&str; 4] = [
    LOG_OPTION,
    SERVICE_FILE_OPTION,
    INSTALL_LOGGER_OPTION,
    REMOVE_LOGGER_OPTION,
];

/// Returns the value of an option that takes a value, or `None` when the
/// argument is not that option.
///
/// The value is the text after `=` in the same argument, or the next
/// argument. The next argument is the value even when it starts with a dash.
///
/// # Errors
///
/// This function returns [`ArgumentError::NoValue`] when the option is the
/// last argument, or when its value is empty.
fn option_value(
    program: Program,
    option: &'static str,
    argument: &OsString,
    rest: &mut impl Iterator<Item = OsString>,
) -> Result<Option<PathBuf>, ArgumentError> {
    let bytes = argument.as_encoded_bytes();
    let value = if bytes == option.as_bytes() {
        rest.next()
    } else if let Some(after) = bytes
        .strip_prefix(option.as_bytes())
        .and_then(|after| after.strip_prefix(b"="))
    {
        // The program runs on Unix alone, where the encoded bytes are the
        // bytes of the name.
        Some(<OsStr as std::os::unix::ffi::OsStrExt>::from_bytes(after).to_os_string())
    } else {
        return Ok(None);
    };
    match value {
        Some(value) if !value.is_empty() => Ok(Some(PathBuf::from(value))),
        _ => Err(ArgumentError::NoValue(program, option)),
    }
}

impl std::error::Error for ArgumentError {}

/// Reads the arguments of the command line.
///
/// The function reads the arguments from left to right. The first argument
/// that decides the result stops the function:
///
/// - `-h` or `--help` gives the help text.
/// - `-V` or `--version` gives the version.
/// - `--no-mouse` leaves the mouse to the terminal.
/// - `--no-store`, `--store-file PATH`, and `--state-dir DIR` state the store
///   file. Each option that takes a value also takes the form
///   `--store-file=PATH`. A later option of the same name wins. An option with
///   no value returns an error.
/// - `--log` runs the logger, and `--service-file` writes the file for a
///   service manager. `--install-logger` also gives that file to the service
///   manager, and `--remove-logger` removes it. Each one reads the options of
///   the store file. Two of them together return an error, and each one
///   returns an error with a file name.
/// - Any other argument that starts with a dash is an unknown option. The
///   function returns an error that names it.
/// - A second file name returns an error that names that file.
///
/// The first file name decides nothing, so `board.toml --help` still gives the
/// help text. The argument `--` ends the options. Each argument after it is a
/// file name, even when it starts with a dash. A file name that starts with a
/// dash therefore needs `./` in front of it, or `--` before it.
///
/// The function takes each argument as an `OsString`, so it never fails on a
/// name that is not text.
fn parse_arguments(program: Program, arguments: Vec<OsString>) -> Result<Command, ArgumentError> {
    let mut file: Option<PathBuf> = None;
    let mut store = StoreArgs::default();
    let mut no_mouse = false;
    let mut commands: Vec<&'static str> = Vec::new();
    let mut options_ended = false;
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        if !options_ended {
            if argument == "--" {
                options_ended = true;
                continue;
            }
            if argument == "-h" || argument == "--help" {
                return Ok(Command::Write(help_text(program)));
            }
            if argument == "-V" || argument == "--version" {
                return Ok(Command::Write(format!(
                    "{} {}\n",
                    program.name(),
                    env!("CARGO_PKG_VERSION")
                )));
            }
            if argument == NO_STORE_OPTION {
                store.no_store = true;
                continue;
            }
            if argument == NO_MOUSE_OPTION {
                no_mouse = true;
                continue;
            }
            if let Some(option) = LOGGER_OPTIONS.into_iter().find(|own| argument == *own) {
                if !commands.contains(&option) {
                    commands.push(option);
                }
                continue;
            }
            if let Some(path) = option_value(program, STORE_FILE_OPTION, &argument, &mut arguments)?
            {
                store.file = Some(path);
                continue;
            }
            if let Some(path) = option_value(program, STATE_DIR_OPTION, &argument, &mut arguments)?
            {
                store.folder = Some(path);
                continue;
            }
            if argument.as_encoded_bytes().starts_with(b"-") {
                return Err(ArgumentError::UnknownOption(program, argument));
            }
        }
        if file.is_some() {
            return Err(ArgumentError::SecondFile(PathBuf::from(argument)));
        }
        file = Some(PathBuf::from(argument));
    }
    if store.file.is_some() && store.folder.is_some() {
        return Err(ArgumentError::FileAndFolder);
    }
    if let [first, second, ..] = commands[..] {
        return Err(ArgumentError::TwoCommands(first, second));
    }
    if let Some(option) = commands.pop() {
        // No command of the logger shows a dashboard or reads the mouse.
        if let Some(file) = file {
            return Err(ArgumentError::FileWithOption(option, file));
        }
        return Ok(match option {
            INSTALL_LOGGER_OPTION => Command::InstallLogger(store),
            REMOVE_LOGGER_OPTION => Command::RemoveLogger(store),
            SERVICE_FILE_OPTION => Command::ServiceFile(store),
            _ => Command::Log(store),
        });
    }
    Ok(Command::Run(Run {
        file,
        store,
        no_mouse,
    }))
}

/// Writes a text to the output, and then flushes the output.
///
/// A closed pipe is not a fault. The program that reads the output closed the
/// pipe, as `head` does after its first lines, and that program has every
/// byte that it wants. The function therefore returns `Ok` for a closed pipe.
///
/// # Errors
///
/// Returns an error for each other fault of the write or of the flush. A full
/// disk is an example.
fn write_text(output: &mut impl Write, text: &str) -> Result<()> {
    match output
        .write_all(text.as_bytes())
        .and_then(|()| output.flush())
    {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        written => written.context("The program cannot write the text to the standard output."),
    }
}

/// Runs the program `program` with the arguments of the command line.
///
/// The function reads the arguments. It writes the help text or the version,
/// or it shows a dashboard until a person or a signal stops it. A stop signal
/// ends the process with the code 128 plus the number of the signal.
///
/// The option `--log` runs the logger in place of a dashboard, and a
/// stop signal then ends the process with the code 0. The option
/// `--service-file` writes the file for a service manager. The module
/// `logger` holds both. The options `--install-logger` and `--remove-logger`
/// change the service manager of the account, and the module `service` holds
/// them.
///
/// # Errors
///
/// Returns an error when the program cannot read the command line, the
/// dashboard, or the terminal. The caller writes the error and returns 1.
pub fn main(program: Program) -> Result<()> {
    match parse_arguments(program, std::env::args_os().skip(1).collect())? {
        Command::Write(text) => write_text(&mut io::stdout().lock(), &text),
        // The logger draws nothing and asks no data source, so it needs no
        // async runtime.
        Command::Log(store) => {
            logger::run(&store, environment, &machine_key()).map_err(anyhow::Error::msg)
        }
        Command::ServiceFile(store) => {
            let program =
                std::env::current_exe().context("The program cannot read its own path.")?;
            let folder =
                std::env::current_dir().context("The program cannot read its current folder.")?;
            let text = logger::service_file(
                &store,
                environment,
                store_file::System::THIS,
                &machine_key(),
                &program,
                &folder,
            )
            .map_err(anyhow::Error::msg)?;
            write_text(&mut io::stdout().lock(), &text)
        }
        Command::InstallLogger(store) => {
            let path = std::env::current_exe().context("The program cannot read its own path.")?;
            let real = path
                .canonicalize()
                .context("The program cannot read its own path.")?;
            let folder =
                std::env::current_dir().context("The program cannot read its current folder.")?;
            let installed = service::Installed {
                program: &path,
                real: &real,
                folder: &folder,
            };
            let text = service::install(
                &this_account(program),
                &store,
                &machine_key(),
                &installed,
                &mut service::ThisMachine,
            )
            .map_err(anyhow::Error::msg)?;
            write_text(&mut io::stdout().lock(), &text)
        }
        Command::RemoveLogger(store) => {
            let text = service::remove(&this_account(program), &store, &mut service::ThisMachine)
                .map_err(anyhow::Error::msg)?;
            write_text(&mut io::stdout().lock(), &text)
        }
        Command::Run(options) => {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .context("The program cannot start the async runtime.")?;
            let code = runtime.block_on(run(program, options))?;
            drop(runtime);
            if code == 0 {
                Ok(())
            } else {
                // A signal stopped the program. The code is 128 plus the number
                // of the signal. ADR 0151 in `docs/contributor/adr` states it.
                std::process::exit(code)
            }
        }
    }
}

/// Returns the account that runs the program, for the module [`service`].
fn this_account(program: Program) -> service::Account<'static> {
    service::Account {
        system: store_file::System::THIS,
        user: rustix::process::geteuid().as_raw(),
        variable: &environment,
        name: program.name(),
    }
}

/// Reads a variable of the environment for the commands of the logger.
///
/// The modules [`logger`] and [`service`] read each variable through a
/// function, so a test passes the variables that it states.
fn environment(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// Reads the dashboard that a person named, or the dashboard inside the
/// program.
fn load_dashboard(program: Program, path: Option<PathBuf>) -> Result<Dashboard> {
    match path {
        None => Dashboard::from_toml(program.dashboard())
            .context("The dashboard inside the program is not correct."),
        Some(path) => {
            let text = std::fs::read_to_string(&path)
                .with_context(|| format!("The program cannot read {}.", path.display()))?;
            Dashboard::from_toml(&text)
                .with_context(|| format!("The dashboard in {} is not correct.", path.display()))
        }
    }
}

/// Reads the dashboard, starts the runtime, and then draws.
///
/// The program reads the dashboard before it touches the terminal. A dashboard
/// that holds a fault therefore writes a message and stops.
///
/// The program then checks that its standard output is a terminal. When the
/// output is a file or a pipe, this function returns an error, and the program
/// returns 1. The program therefore sends no control sequence to a file, or to
/// a program that reads the output of this one. ADR 0071 in
/// `docs/contributor/adr` states why the check reads the output, and not the
/// input.
///
/// After that check, the program opens the store file of the data source
/// sysinfo, when the dashboard reads this machine. A run that returns an
/// error before that point therefore touches no file. After the draw loop, the
/// program restores the terminal, and it then writes the store file one last
/// time. It then writes one line to the standard error for each fault of the
/// store file. ADR 0185 and ADR 0222 in `docs/contributor/adr` record the
/// rules.
///
/// The function returns the code that the program returns: 0 after a key that
/// stops the program, and 128 plus the number of the signal after a stop
/// signal.
async fn run(program: Program, options: Run) -> Result<i32> {
    let dashboard = load_dashboard(program, options.file)?;
    // The dashboard names each data source that it needs, and the `sources`
    // module makes them. A person can therefore mix real values and test
    // values on one page.
    let (sources, machines) = sources::build_with_machines(&dashboard)
        .context("The program cannot make the data sources of the dashboard.")?;

    let mut dash = DashboardRuntime::new(dashboard, sources, tokio::runtime::Handle::current())
        .context("The program cannot start the dashboard.")?;

    use std::io::IsTerminal;

    // A redirect of the output gives the program a file or a pipe in place of a
    // terminal. A dashboard there reaches no person, so the program returns an
    // error.
    if !std::io::stdout().is_terminal() {
        bail!(
            "The program draws a dashboard only on a terminal. The standard output of \
             the program is not a terminal."
        );
    }

    // The program reads the environment here alone. The function `place` reads
    // it through a function, so a test passes the variables that it states.
    let place = store_file::place(
        &options.store,
        |name| std::env::var_os(name),
        store_file::System::THIS,
        &machine_key(),
    );
    let mut files = store_file::Files::open(&machines, &place, &machine_key());

    // The handlers come before the first change of the terminal, so no signal
    // can end the process while the terminal is in raw mode.
    let signals = stop::Signals::register()
        .context("The program cannot register a handler for a stop signal.")?;

    // The program owns the terminal from this line to the call of restore. Each
    // call to try_init has one call to restore that answers it.
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(error) => {
            // A terminal can accept raw mode, and it can then refuse the
            // alternate screen. The restore returns the terminal to its first
            // state in that case.
            ratatui::restore();
            return Err(error).context("The program cannot start the terminal.");
        }
    };
    // The capture of the mouse starts after the terminal, and it ends before
    // the restore, at each exit. The panic hook ends it as well. ADR 0194 in
    // docs/contributor/adr records the rules.
    let mouse = captures_mouse(options.no_mouse, |name| std::env::var_os(name));
    if mouse {
        if let Err(error) = start_mouse(&mut io::stdout()) {
            let _ = end_mouse(&mut io::stdout());
            ratatui::restore();
            return Err(error).context("The program cannot start the terminal.");
        }
        end_mouse_on_panic();
    }
    let result = draw_loop(program, &mut terminal, &mut dash, &signals, &files).await;
    if mouse {
        let _ = end_mouse(&mut io::stdout());
    }
    ratatui::restore();
    // The last write comes after the restore, so the terminal is free while
    // the program writes. A stop key, a stop signal, and an error of the loop
    // all reach this line.
    for line in files.close() {
        // The terminal can be gone, for example after the signal SIGHUP. The
        // line then reaches nobody, and the program must not panic.
        let _ = writeln!(io::stderr(), "{line}");
    }
    result
}

/// The sequences that start the capture of the mouse.
///
/// `ESC [?1000h` reports each press and each release of a button, and each
/// step of the wheel. `ESC [?1002h` also reports each move of the pointer
/// while a person holds a button, which a drag needs. `ESC [?1006h` writes
/// each event in the SGR form, which holds a column or a row past 223. The
/// program does not send `ESC [?1003h`, which reports each move of the
/// pointer with no button. Such a move changes nothing on the screen, and it
/// would wake the loop many times each second. ADR 0194 in
/// `docs/contributor/adr` records the choice.
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1002h\x1b[?1006h";

/// The sequences that end the capture of the mouse, in the reverse order of
/// [`MOUSE_ON`].
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1002l\x1b[?1000l";

/// Returns `true` when the program captures the mouse.
///
/// The program captures the mouse by default. The option `--no-mouse` turns
/// the capture off, and so does the variable `THUNDERBOX_NO_MOUSE` with a
/// value of [`store_file::turns_off`]. A person who wants the plain selection
/// of text of the terminal uses one of them. `variable` reads a variable of
/// the environment, so a test passes a function of its own.
fn captures_mouse(no_mouse: bool, variable: impl Fn(&str) -> Option<OsString>) -> bool {
    !no_mouse && !variable(NO_MOUSE_VARIABLE).is_some_and(|value| store_file::turns_off(&value))
}

/// Writes the sequences that start the capture of the mouse, and flushes
/// the writer.
///
/// # Errors
///
/// Returns an error when the writer cannot take the sequences.
fn start_mouse(writer: &mut impl Write) -> io::Result<()> {
    writer.write_all(MOUSE_ON.as_bytes())?;
    writer.flush()
}

/// Writes the sequences that end the capture of the mouse, and flushes the
/// writer.
///
/// # Errors
///
/// Returns an error when the writer cannot take the sequences.
fn end_mouse(writer: &mut impl Write) -> io::Result<()> {
    writer.write_all(MOUSE_OFF.as_bytes())?;
    writer.flush()
}

/// Adds a step to the panic hook that ends the capture of the mouse.
///
/// The hook of ratatui restores the terminal after a panic, and it knows
/// nothing of the mouse. The new hook ends the capture first, and it then
/// calls the hook that stood before it. A terminal therefore never keeps the
/// capture after the program stops.
fn end_mouse_on_panic() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = end_mouse(&mut io::stdout());
        hook(info);
    }));
}

/// Returns the age of the numbers that a snapshot holds.
///
/// The function returns `None` while no set of queries has answered.
fn age_of(snapshot: &Snapshot) -> Option<Duration> {
    let asked_at = snapshot.updated_at?;
    // The moment can be any number. The difference then stops at the limit of
    // the number, and it does not overflow.
    u64::try_from(now_ms().saturating_sub(asked_at))
        .ok()
        .map(Duration::from_millis)
}

/// Returns the number of cells that the sentences of the status row need.
fn row_width(parts: &[String]) -> usize {
    let gaps = GAP.chars().count() * parts.len().saturating_sub(1);
    parts.iter().map(|part| part.chars().count()).sum::<usize>() + gaps
}

/// A window that ends before the present moment, and the kind of range that
/// names it.
#[derive(Clone, Copy)]
enum Behind<'a> {
    /// The range holds a fixed moment at each end, so the window stands still.
    /// The row names the two moments on this clock.
    Held(TimeWindow, ClockZone<'a>),
    /// The range follows the clock, and it ends before the present moment.
    Following(TimeWindow),
}

/// Returns the window that the status row must name, with the kind of range.
///
/// The function returns nothing for a window that ends at the present moment.
/// The argument `clock` is the clock of the dashboard, which names a window
/// that stands still.
fn behind<'a>(
    range: &TimeRange,
    window: Option<TimeWindow>,
    clock: ClockZone<'a>,
) -> Option<Behind<'a>> {
    let window = window.filter(|window| window.to < window.now)?;
    Some(if range.moves_with_the_clock() {
        Behind::Following(window)
    } else {
        Behind::Held(window, clock)
    })
}

/// Returns the text of the status row.
///
/// The row is one cell high, so every sentence shares one line. The function
/// writes a complete sentence for each fact, and it ends the row with the list
/// of the keys. It drops the last part while the line is too narrow, so the
/// list of the keys gives way first. A person needs that list least.
/// `CLAUDE.md` states the rule for a text that does not fit, in the section
/// `The rule for a short label inside a panel`.
///
/// A row that names a window in the past drops the list of the keys. It names
/// the keys that change the window inside its own sentence instead.
///
/// The function reports a refresh only when the caller states that the set of
/// queries waits. A data source that answers at once therefore writes nothing,
/// and the row does not change on each refresh.
///
/// The field `behind` holds the window while that window ends before the
/// present moment. A held range makes the row state the two moments of the
/// window, and the sentence stays the same while the window stands still. A
/// range that follows the clock behind makes the row state the width of the
/// window and the distance back to it. That distance stays the same too,
/// because the window moves with the clock. Each sentence names the keys that
/// change the window. The row writes the short form of a sentence only when
/// the complete sentence does not fit. It tries that form before it drops the
/// sentence. A person who reads `no data` in every panel learns from that
/// sentence why the panels are empty. A window that ends at the present moment
/// writes no sentence, because nothing is out of the ordinary.
///
/// The field `variable` holds the sentence of a variable that has no
/// choice. `Variables::error` writes that sentence. The row of the variables
/// is a row of short labels, so the sentence belongs here.
///
/// The field `store` holds the note about the store file. The row writes it
/// when the program keeps no store file against the wish of the person. It also
/// writes it after a move of the old file and after a write that returned an
/// error. The row writes the short form of the note only when its sentence does
/// not fit. The module `store_file` holds both forms. ADR 0185 and ADR 0222 in
/// `docs/contributor/adr` record the rules.
///
/// The field `dropped` holds the number of panels that the renderer drops.
/// thunderbox draws no panel under 3 cells wide or under 3 cells high, and
/// `DashboardView::dropped_panels` counts those panels. The row names that
/// count, because such a panel holds no data and reaches no data source. A
/// person who reads an empty screen learns nothing without that sentence. On
/// the full screen, the count holds the one panel of that screen. The row
/// therefore names that panel only when the area is too small for it.
///
/// The field `full_screen` states that one panel fills the whole area of the
/// panels. The row then writes the list of [`full_screen_keys`], which starts
/// with [`BACK_KEY`]. That list keeps each rule of the list of the dashboard.
/// It gives way as a whole beside a sentence, and the terminal cuts its end
/// when it is the only text of a narrow row. ADR 0139 in
/// `docs/contributor/adr` records the rule.
///
/// The field `menu` states that the menu of the groups is open. The row then
/// writes [`MENU_KEYS`] in place of each other list, with the same rules.
///
/// The function reads no other field of the facts. [`status_row`] calls it,
/// and it then adds the hints of the keys and the footprint of the program to
/// this text.
fn status_text_of(facts: &StatusFacts<'_>, width: u16) -> String {
    let StatusFacts {
        errors,
        dropped,
        variable,
        store,
        age,
        waits,
        behind,
        ..
    } = *facts;
    let mut parts: Vec<String> = Vec::new();
    if errors == 1 {
        parts.push("1 panel holds an error.".to_string());
    } else if errors > 1 {
        parts.push(format!("{errors} panels hold an error."));
    }
    if dropped == 1 {
        parts.push("The terminal is too small for 1 panel.".to_string());
    } else if dropped > 1 {
        parts.push(format!("The terminal is too small for {dropped} panels."));
    }
    if let Some(sentence) = variable {
        parts.push(sentence.to_string());
    }
    if let Some(note) = store {
        parts.push(note.whole.to_string());
    }
    if waits {
        parts.push("The dashboard waits for an answer.".to_string());
    }
    // The complete sentence of a window, and its short form. The row swaps the
    // sentence for the short form when the sentence does not fit.
    let window_forms = match behind {
        Some(Behind::Held(window, clock)) => {
            Some((clock.held_window(window), clock.held_window_short(window)))
        }
        Some(Behind::Following(window)) => Some((
            format!("{} {FOLLOWING_HINT}", format_window(window)),
            format!("{} {FOLLOWING_HINT_SHORT}", format_window(window)),
        )),
        None => None,
    };
    if let Some((sentence, _)) = &window_forms {
        parts.push(sentence.clone());
    }
    if let Some(seconds) = old_seconds(age) {
        parts.push(format!("The numbers are {seconds} seconds old."));
    }
    // On the full screen, the list names the key that returns first. The list
    // keeps the rule of the list of the dashboard: it gives way as a whole.
    // The menu of the groups takes every key while it is open. The row
    // therefore names the keys of the menu at that time. ADR 0169 in
    // docs/contributor/adr records the rule.
    if facts.menu {
        parts.push(MENU_KEYS.to_string());
    } else if facts.full_screen {
        parts.push(full_screen_keys());
    } else {
        parts.push(KEYS.to_string());
    }
    // The row drops the last part while it is too wide. A part that names a
    // window becomes the short form first. A person who reads that the window
    // stands still, or that it moves on, needs the keys that change that. The
    // short form names those keys too. The note about the store file becomes
    // its short form in the same way. The row drops a short form only when it
    // does not fit either.
    while row_width(&parts) > usize::from(width) {
        match (&window_forms, parts.last()) {
            (Some((sentence, short)), Some(last)) if last == sentence => {
                let short = short.clone();
                parts.pop();
                parts.push(short);
            }
            (_, Some(last)) if store.is_some_and(|note| note.whole == last) => {
                parts.pop();
                parts.extend(store.map(|note| note.short.to_string()));
            }
            _ if parts.len() > 1 => {
                parts.pop();
            }
            _ => break,
        }
    }
    parts.join(GAP)
}

/// Returns the status text of the dashboard for these facts.
///
/// The tests of the status row name each fact as an argument. This function
/// builds the facts of a dashboard that shows every panel, holds no row panel,
/// and shows no footprint. It then returns the text of [`status_text_of`].
#[cfg(test)]
fn status_text(
    errors: usize,
    dropped: usize,
    variable: Option<&str>,
    age: Option<Duration>,
    waits: bool,
    behind: Option<Behind<'_>>,
    width: u16,
) -> String {
    let facts = StatusFacts {
        errors,
        dropped,
        variable,
        store: None,
        age,
        waits,
        behind,
        row_panel: false,
        full_screen: false,
        groups: false,
        sorts: false,
        menu: false,
        footprint: "",
    };
    status_text_of(&facts, width)
}

/// Adds the hint of the key of a row panel to the end of the status row.
///
/// The function adds [`ROW_KEY`] when three conditions hold:
///
/// - the dashboard holds a row panel;
/// - the row still ends with the list of the keys;
/// - the longer row fits the width.
///
/// The hint then reads as one more part of that list.
fn with_row_key(text: String, rows: bool, width: u16) -> String {
    if !rows || !text.ends_with(KEYS) {
        return text;
    }
    let longer = format!("{text}  {ROW_KEY}");
    if longer.chars().count() <= usize::from(width) {
        longer
    } else {
        text
    }
}

/// Adds the hint of the menu of the groups to the end of the status row.
///
/// The function adds [`GROUP_KEY`] when three conditions hold:
///
/// - the panel that a key reaches holds groups of series, so `groups` is
///   `true`;
/// - the row still ends with one of three texts: the list of the keys of the
///   dashboard, that list and the hint of [`with_row_key`], or the list of
///   the full screen;
/// - the longer row fits the width.
///
/// The hint then reads as one more part of that list. It follows the hint of a
/// row panel, and the hint of the full screen follows it. Each hint is longer
/// than the hint before it, so a row too narrow for one hint is too narrow
/// for each later hint. ADR 0169 in `docs/contributor/adr` records the rule.
fn with_group_key(text: String, groups: bool, width: u16) -> String {
    let after_the_keys = text.ends_with(KEYS)
        || text.ends_with(&format!("{KEYS}  {ROW_KEY}"))
        || text.ends_with(&full_screen_keys());
    if !groups || !after_the_keys {
        return text;
    }
    let longer = format!("{text}  {GROUP_KEY}");
    if longer.chars().count() <= usize::from(width) {
        longer
    } else {
        text
    }
}

/// Adds the hint of the keys of the sort to the end of the status row.
///
/// The function adds [`SORT_KEY`] when three conditions hold:
///
/// - the panel that a key reaches is a table panel or a top panel whose keys
///   of the sort are on, so `sorts` is `true`;
/// - the row still ends with one of three texts: the list of the keys of the
///   dashboard, that list and the hint of [`with_row_key`], or the list of
///   the full screen;
/// - the longer row fits the width.
///
/// The hint then reads as one more part of that list. It stands in the place
/// of the hint of [`with_group_key`], because a panel of groups is a time
/// series panel and never sorts. The hint is shorter than the hint of a row
/// panel. A row that is too narrow for the hint of a row panel can therefore
/// still hold this hint after the list of the keys. ADR 0188 in
/// `docs/contributor/adr` records the rule.
fn with_sort_key(text: String, sorts: bool, width: u16) -> String {
    let after_the_keys = text.ends_with(KEYS)
        || text.ends_with(&format!("{KEYS}  {ROW_KEY}"))
        || text.ends_with(&full_screen_keys());
    if !sorts || !after_the_keys {
        return text;
    }
    let longer = format!("{text}  {SORT_KEY}");
    if longer.chars().count() <= usize::from(width) {
        longer
    } else {
        text
    }
}

/// Adds the hint of the key of the full screen to the end of the status row.
///
/// The function adds [`FULL_SCREEN_KEY`] when three conditions hold:
///
/// - the screen shows every panel, so `full_screen` is `false`;
/// - the row still ends with the list of the keys, or with the list and the
///   hints of [`with_row_key`], [`with_group_key`], and [`with_sort_key`];
/// - the longer row fits the width.
///
/// The hint then reads as one more part of that list. It follows the hint of a
/// row panel and the hint of the groups, and it is the last hint of the row.
/// The rule is the rule of [`with_row_key`]. A row too narrow for either
/// earlier hint is also too narrow for this hint, because this hint is longer.
fn with_full_screen_key(text: String, full_screen: bool, width: u16) -> String {
    let after_the_keys = [
        KEYS.to_string(),
        format!("{KEYS}  {ROW_KEY}"),
        format!("{KEYS}  {GROUP_KEY}"),
        format!("{KEYS}  {ROW_KEY}  {GROUP_KEY}"),
        format!("{KEYS}  {SORT_KEY}"),
        format!("{KEYS}  {ROW_KEY}  {SORT_KEY}"),
    ]
    .iter()
    .any(|list| text.ends_with(list.as_str()));
    if full_screen || !after_the_keys {
        return text;
    }
    let longer = format!("{text}  {FULL_SCREEN_KEY}");
    if longer.chars().count() <= usize::from(width) {
        longer
    } else {
        text
    }
}

/// The word that ends the label of the footprint of the program in the status
/// row.
///
/// The footprint is the share of the processor and the memory that this
/// program takes. The label is the name of the program and this word, as in
/// `floc footprint:`. The label names the program, and it does not name the
/// title of the dashboard, because the two numbers describe the program.
const FOOTPRINT_WORD: &str = "footprint:";

/// The gap between the two values of the footprint. The same gap is the
/// smallest room between the status text and the footprint.
const FOOTPRINT_GAP: &str = "  ";

/// Returns the footprint of the program, which the status row shows at its
/// right end.
///
/// The text `thunderbox footprint: cpu  17%  mem  32Mi` is an example, and
/// floc writes `floc footprint: cpu  17%  mem  32Mi`. The argument `program`
/// gives the name of the label. The argument `cpu` holds the text of the share of the processor, and `memory`
/// holds the text of the memory. An empty text is a value that is not there,
/// and the function writes nothing for it. The function returns an empty text
/// when both values are not there, so the row then shows no label. `CLAUDE.md`
/// lists the form in section 1.5, and ADR 0127 in `docs/contributor/adr`
/// records the rule.
fn footprint_text(program: Program, cpu: &str, memory: &str) -> String {
    let values: Vec<&str> = [cpu, memory]
        .into_iter()
        .filter(|value| !value.is_empty())
        .collect();
    if values.is_empty() {
        return String::new();
    }
    format!(
        "{} {FOOTPRINT_WORD} {}",
        program.name(),
        values.join(FOOTPRINT_GAP)
    )
}

/// Returns the short form of the footprint of the program.
///
/// The short form is the footprint with no label. The text
/// `cpu  17%  mem  32Mi` is an example. The argument `footprint` holds the text
/// that [`footprint_text`] returns. The function returns an empty text when
/// `footprint` is empty or holds no label. The short form keeps each value
/// that the whole footprint holds, so one value stands alone when the other
/// value is not there. ADR 0133 in `docs/contributor/adr` records the rule.
fn short_footprint(footprint: &str) -> &str {
    footprint
        .split_once(FOOTPRINT_WORD)
        .map_or("", |(_, values)| values.trim_start())
}

/// Adds the footprint of the program to the right end of the status row.
///
/// The argument `text` holds the status text that the row writes for this
/// width, with the hint of [`with_row_key`]. That text keeps its room and its
/// form. The argument `footprint` holds the whole footprint. The function
/// draws one of these forms at the right end of the row, in this order:
///
/// 1. The whole footprint, when the row holds the status text, two spaces,
///    and the whole footprint.
/// 2. The short form of [`short_footprint`], when the row holds the status
///    text, two spaces, and the short form.
///
/// The footprint, in either form, ends at the last cell of the row. Spaces
/// fill the room before it.
///
/// The function returns `text` with no change in each of these conditions:
///
/// - the footprint is empty;
/// - the row is too narrow for the status text, two spaces, and the short
///   form.
///
/// The function cuts no part of the footprint. It counts cells, as [`cells`]
/// does, and it does not count characters. The function draws nothing. The
/// caller draws the text in one style, so the footprint takes the style of the
/// status row.
fn with_footprint(text: String, footprint: &str, width: u16) -> String {
    for form in [footprint, short_footprint(footprint)] {
        if form.is_empty() {
            continue;
        }
        let needs = cells(&text) + cells(FOOTPRINT_GAP) + cells(form);
        if let Some(spare) = usize::from(width).checked_sub(needs) {
            let fill = " ".repeat(cells(FOOTPRINT_GAP) + spare);
            return format!("{text}{fill}{form}");
        }
    }
    text
}

/// The facts that the status row writes, as plain values.
///
/// [`status_row`] reads these facts and draws nothing, so a test builds them
/// with no terminal.
#[derive(Clone, Copy)]
struct StatusFacts<'a> {
    /// The number of panels that hold an error.
    errors: usize,
    /// The number of panels that the renderer drops.
    dropped: usize,
    /// The sentence of a variable that has no choice.
    variable: Option<&'a str>,
    /// The note about the store file. See [`store_file::Files::note`].
    store: Option<store_file::Note>,
    /// The age of the numbers.
    age: Option<Duration>,
    /// `true` while a set of queries has waited for [`SLOW_ANSWER`] or longer.
    waits: bool,
    /// The window of the panels, while that window ends before the present
    /// moment.
    behind: Option<Behind<'a>>,
    /// `true` for a dashboard that holds a row panel.
    row_panel: bool,
    /// `true` while one panel fills the whole area of the panels. The list of
    /// the keys then starts with [`BACK_KEY`], and the row shows no hint.
    full_screen: bool,
    /// `true` while the panel that a key reaches holds groups of series. The
    /// row then adds the hint [`GROUP_KEY`] while it fits.
    groups: bool,
    /// `true` while the panel that a key reaches is a table panel or a top
    /// panel whose keys of the sort are on. The row then adds the hint
    /// [`SORT_KEY`] while it fits.
    sorts: bool,
    /// `true` while the menu of the groups is open. The list of the keys is
    /// then [`MENU_KEYS`], and the row shows no hint.
    menu: bool,
    /// The footprint of the program. See [`footprint_text`]. The text is empty
    /// for a dashboard that does not read this machine.
    footprint: &'a str,
}

/// Returns the whole text of the status row for one width.
///
/// The function writes the six parts of the row in the order of their rank:
///
/// 1. [`status_text_of`] writes each sentence and the list of the keys.
/// 2. [`with_row_key`] adds the hint of the key of a row panel.
/// 3. [`with_group_key`] adds the hint of the menu of the groups.
/// 4. [`with_sort_key`] adds the hint of the keys of the sort.
/// 5. [`with_full_screen_key`] adds the hint of the key of the full screen.
/// 6. [`with_footprint`] adds the footprint of the program at the right end,
///    in its whole form or in its short form.
///
/// Each step reads the whole width of the row. The status text therefore takes
/// the form that it takes with no footprint, and the footprint gets only the
/// room that stays. The four hints come before the footprint, so they take
/// their room first as well. ADR 0127, ADR 0133, ADR 0139, ADR 0169, and ADR
/// 0188 in `docs/contributor/adr` record the rule. The function draws nothing. The
/// caller draws the text.
fn status_row(facts: &StatusFacts<'_>, width: u16) -> String {
    let text = status_text_of(facts, width);
    // The full screen shows no row panel, so the key `Enter` does nothing
    // there. The step names the state, so the rule does not depend on the
    // text of the list of the full screen.
    let text = with_row_key(text, facts.row_panel && !facts.full_screen, width);
    let text = with_group_key(text, facts.groups, width);
    let text = with_sort_key(text, facts.sorts, width);
    let text = with_full_screen_key(text, facts.full_screen, width);
    with_footprint(text, facts.footprint, width)
}

/// Returns the widget that draws the status row.
///
/// The row is one text in one style. The footprint of the program therefore
/// takes the style of the status row, in each of its two forms, as ADR 0127 in
/// `docs/contributor/adr` states.
fn status_widget(text: String) -> Paragraph<'static> {
    Paragraph::new(text)
}

/// The gap between two parts of the title bar.
const BAR_GAP: &str = "  ";

/// Returns the label of the refresh rate, in milliseconds.
///
/// A dashboard with no refresh gets the label `no refresh`. `CLAUDE.md` lists
/// the labels of the title bar in section 1.5.
fn refresh_text(interval: Option<Duration>) -> String {
    match interval {
        Some(interval) => format!("refresh {} ms", interval.as_millis()),
        None => "no refresh".to_string(),
    }
}

/// Returns the label of the time now, on the clock of the dashboard.
///
/// The label names the clock. The clock of Coordinated Universal Time writes
/// the letters `UTC`, as in `14:03:22 UTC`. A local clock writes its offset
/// from UTC at this moment, as in `01:03:22 +11:00`. The text changes once
/// each second. ADR 0137 in `docs/contributor/adr` records the rule.
fn clock_text(now: Timestamp, clock: ClockZone<'_>) -> String {
    clock.named(now, 0)
}

/// Returns the label of one end of a time range.
///
/// A fixed end names its moment on the clock of the dashboard, with the name
/// of that clock. Every other end names itself as a dashboard file writes it,
/// for example `now-2m`. The `span_ms` argument is the width of the window,
/// which selects the form of the time.
fn end_text(end: RelativeTime, span_ms: i64, clock: ClockZone<'_>) -> String {
    match end {
        RelativeTime::Absolute(moment) => clock.named(moment, span_ms),
        other => other.to_string(),
    }
}

/// Returns the label of the time range that the panels show.
///
/// A range that holds a fixed moment at each end is held. The label then names
/// the two moments on the clock of the dashboard, with the name of that clock
/// after the second moment. [`ClockZone::ends`] writes that text, and it
/// states the form for two ends that hold two offsets. A range with one fixed
/// end and one live end names the fixed end on the clock, with the name of the
/// clock. It names the live end as a dashboard file
/// writes it. Every other range names its two ends as a dashboard file
/// writes them, for example `now-2m to now`. The earlier end comes first. A key
/// that moves or scales the range changes the range of the runtime at once. The
/// label therefore names the range that the next set of queries reads.
///
/// A range that follows the clock behind has an offset at each end, and both
/// ends are before the present moment. Such a range names each end in the unit
/// of its width, as [`unit_of_width`] states, so the text does not hold
/// milliseconds that nobody reads. ADR 0147 in `docs/contributor/adr` states
/// the rule.
fn range_text(range: &TimeRange, now: Timestamp, clock: ClockZone<'_>) -> String {
    if !range.moves_with_the_clock() {
        return clock.ends(range.window(now));
    }
    let (first, last) = if range.from.resolve(now) <= range.to.resolve(now) {
        (range.from, range.to)
    } else {
        (range.to, range.from)
    };
    let span = range.window(now).span_ms();
    if let (RelativeTime::Offset(early), RelativeTime::Offset(late)) = (first, last)
        && !range.ends_at_the_present()
    {
        let unit = unit_of_width(span);
        return format!("{} to {}", end_behind(early, unit), end_behind(late, unit));
    }
    format!(
        "{} to {}",
        end_text(first, span, clock),
        end_text(last, span, clock)
    )
}

/// Returns the label of one end of a window that follows the clock behind. The
/// `offset_ms` argument is the offset of the end, and `unit_ms` is the length
/// of the unit that [`unit_of_width`] returned.
///
/// The text starts with `now`, as a dashboard file writes an end. The function
/// [`format_from_now`] writes the rest. Each end therefore rounds as the labels
/// of a time axis round. A count that ends in one half rounds to the even
/// count, as `format!` does.
fn end_behind(offset_ms: i64, unit_ms: i64) -> String {
    let label = format_from_now(offset_ms, unit_ms);
    if label == "now" {
        label
    } else {
        format!("now{label}")
    }
}

/// Returns the length of the unit that names the ends of a window of this
/// width, in milliseconds.
///
/// The unit is the largest of the day, the hour, the minute, and the second.
/// The width must be a whole count of 2 or more of that unit. A width that has
/// no such unit takes the second. The function [`format_from_now`] takes this
/// length as the distance between two labels, so it writes each end in that
/// unit. These are examples:
///
/// - A window of 4 minutes takes the minute.
/// - A window of 90 seconds takes the second.
/// - A window of 36 hours takes the hour.
/// - A window of 7 days takes the day.
fn unit_of_width(span_ms: i64) -> i64 {
    [86_400_000, 3_600_000, 60_000, 1_000]
        .into_iter()
        .find(|unit| span_ms % unit == 0 && span_ms / unit >= 2)
        .unwrap_or(1_000)
}

/// The cells of the value of the share of the processor in the footprint. The
/// widest text is `999%`. ADR 0191 in `docs/contributor/adr` records the rule.
const CPU_VALUE_CELLS: usize = 4;

/// The cells of the value of the memory in the footprint. The widest text of
/// the scales up to `Ti` is `999Mi`, and the other letters take the same
/// width. ADR 0191 in `docs/contributor/adr` records the rule.
const MEM_VALUE_CELLS: usize = 5;

/// The largest share of the processor that the footprint shows, in percent.
/// A larger share shows as this value, so the text keeps three digits.
const CPU_CAP: f64 = 999.0;

/// Returns the text with spaces at its left, so that it takes `width` cells.
///
/// The function returns the text with no change when the text takes `width`
/// cells or more.
fn at_left(text: &str, width: usize) -> String {
    format!("{}{text}", " ".repeat(width.saturating_sub(cells(text))))
}

/// The texts of the load average and of the usage of this program.
///
/// The title bar shows the load average, and the status row shows the other two
/// texts as the footprint of the program. Each text is empty when the program
/// shows no such value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct UsageTexts {
    /// The load average of the machine, for example `load 1.52 1.34 1.20`.
    load: String,
    /// The share of the processor of this process, for example `cpu  17%`.
    cpu: String,
    /// The memory of this process, for example `mem  32Mi`.
    memory: String,
}

impl UsageTexts {
    /// Writes the numbers of one read.
    ///
    /// A number that is not finite becomes the symbol `—`.
    /// `CLAUDE.md` lists the labels in section 1.5.
    fn new(usage: &Usage) -> Self {
        let load = |value: f64| format_value(value, None, Some(2));
        let memory = NumberFormat {
            unit: Some("bytes"),
            decimals: Some(0),
            short: true,
            ..NumberFormat::default()
        };
        // A share above the cap would take a fourth digit. A number that is
        // not finite stays as it is, and it becomes the symbol `—`.
        let cpu = if usage.cpu > CPU_CAP {
            CPU_CAP
        } else {
            usage.cpu
        };
        Self {
            load: format!(
                "load {} {} {}",
                load(usage.load[0]),
                load(usage.load[1]),
                load(usage.load[2])
            ),
            cpu: format!(
                "cpu {}",
                at_left(
                    &format_value(cpu, Some("percent"), Some(0)),
                    CPU_VALUE_CELLS
                )
            ),
            memory: format!(
                "mem {}",
                at_left(&memory.text(usage.memory), MEM_VALUE_CELLS)
            ),
        }
    }

    /// Returns the footprint of the program `program` for these texts.
    ///
    /// See [`footprint_text`]. The text is empty for a dashboard that does not
    /// read this machine.
    fn footprint(&self, program: Program) -> String {
        footprint_text(program, &self.cpu, &self.memory)
    }
}

/// The shortest time between two reads of the usage, in milliseconds.
const USAGE_GAP_MS: i64 = 1_000;

/// The reader of the usage of this program, which reads at most one time each
/// second.
///
/// The loop reads the facts of each wake, and a wake comes ten times each
/// second. The reader keeps the texts of the last read between two reads, so a
/// wake inside the gap reads nothing.
struct OwnUsage {
    /// The function that reads the numbers. A dashboard that does not read this
    /// machine holds none.
    read: Option<Box<dyn FnMut() -> Usage>>,
    /// The moment of the last read.
    last: Option<Timestamp>,
    /// The texts of the last read.
    texts: UsageTexts,
}

impl OwnUsage {
    /// Returns a reader that shows no usage.
    fn off() -> Self {
        Self {
            read: None,
            last: None,
            texts: UsageTexts::default(),
        }
    }

    /// Returns a reader that calls `read` for the numbers.
    fn new(read: impl FnMut() -> Usage + 'static) -> Self {
        Self {
            read: Some(Box::new(read)),
            ..Self::off()
        }
    }

    /// Returns the reader for a dashboard.
    ///
    /// A dashboard that declares a data source of the kind `sysinfo` reads this
    /// machine, so the numbers describe the machine that the dashboard shows.
    /// Every other dashboard gets no usage.
    fn for_dashboard(dashboard: &Dashboard) -> Self {
        if dashboard
            .sources
            .values()
            .any(|source| source.kind == SYSINFO_KIND)
        {
            let mut reader = UsageReader::new();
            Self::new(move || reader.read())
        } else {
            Self::off()
        }
    }

    /// Returns the texts for the moment `now`.
    ///
    /// The function reads the numbers when no read happened, or when a second
    /// has passed since the last read. A clock that moved back also starts a
    /// read.
    fn texts(&mut self, now: Timestamp) -> &UsageTexts {
        if let Some(read) = self.read.as_mut() {
            let fresh = self
                .last
                .is_some_and(|at| (at..at.saturating_add(USAGE_GAP_MS)).contains(&now));
            if !fresh {
                self.texts = UsageTexts::new(&read());
                self.last = Some(now);
            }
        }
        &self.texts
    }
}

/// The facts of the title bar that change while the dashboard stands still.
///
/// The title and the refresh rate come from the dashboard, and they never
/// change. The range, the time now, and the load average do change, so a frame
/// must compare them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BarFacts {
    /// The label of the time range. See [`range_text`].
    range: String,
    /// The label of the time now. See [`clock_text`].
    clock: String,
    /// The text of the load average. It is empty for a dashboard that does not
    /// read this machine.
    load: String,
}

impl BarFacts {
    /// Reads the facts of the title bar for the moment `now`, with no load
    /// average. The argument `clock` is the clock of the dashboard.
    fn new(range: &TimeRange, now: Timestamp, clock: ClockZone<'_>) -> Self {
        Self {
            range: range_text(range, now, clock),
            clock: clock_text(now, clock),
            load: String::new(),
        }
    }

    /// Returns the same facts with the text of the load average.
    fn with_load(self, load: String) -> Self {
        Self { load, ..self }
    }
}

/// The kind of a run of cells in the title bar. The kind selects the style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarKind {
    /// The title of the dashboard. It takes the style of a panel title.
    Title,
    /// A character of the line. It takes the style of a panel border.
    Line,
    /// Every other cell. It takes no style.
    Plain,
}

/// The text of the title bar, and the kind of each run of characters in it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TitleBar {
    /// The whole text. It is as wide as the row in cells, or it is empty.
    text: String,
    /// The runs of `text`, in order. Each run holds a kind and a number of
    /// characters. The numbers add up to the number of characters of `text`.
    /// Two runs that follow each other never hold the same kind.
    kinds: Vec<(BarKind, usize)>,
}

impl TitleBar {
    /// Returns the row that holds these pieces, in order.
    ///
    /// The function joins the pieces that hold the same kind, and it drops a
    /// piece that holds no character.
    fn from_pieces(pieces: Vec<(BarKind, String)>) -> Self {
        let mut text = String::new();
        let mut kinds: Vec<(BarKind, usize)> = Vec::new();
        for (kind, piece) in pieces {
            let count = piece.chars().count();
            if count == 0 {
                continue;
            }
            text.push_str(&piece);
            match kinds.last_mut() {
                Some((last, total)) if *last == kind => *total += count,
                _ => kinds.push((kind, count)),
            }
        }
        Self { text, kinds }
    }

    /// Returns the number of characters at the start of the row that hold the
    /// title. The value is 0 when the row has no room for the title. Only the
    /// tests ask this question.
    #[cfg(test)]
    fn title_chars(&self) -> usize {
        self.kinds
            .iter()
            .filter(|(kind, _)| *kind == BarKind::Title)
            .map(|(_, count)| count)
            .sum()
    }

    /// Returns the row as a line. The title takes the style of a panel title.
    /// Each character of the line takes the style of a panel border.
    fn line(&self, theme: &Theme) -> Line<'static> {
        let mut rest = self.text.as_str();
        let mut spans = Vec::with_capacity(self.kinds.len());
        for (kind, count) in &self.kinds {
            let split = rest
                .char_indices()
                .nth(*count)
                .map_or(rest.len(), |(at, _)| at);
            let (run, after) = rest.split_at(split);
            rest = after;
            let span = match kind {
                BarKind::Title => Span::styled(run.to_string(), theme.title),
                BarKind::Line => Span::styled(run.to_string(), theme.border),
                BarKind::Plain => Span::raw(run.to_string()),
            };
            spans.push(span);
        }
        Line::from(spans)
    }
}

/// Returns the number of cells that a text takes on a terminal.
///
/// One character can take two cells, and a mark that a writer adds to a letter
/// takes none. A count of characters is therefore not a count of cells. The
/// function measures a text as ratatui draws it.
fn cells(text: &str) -> usize {
    Span::raw(text).width()
}

/// Returns the pieces of a row that holds no line.
///
/// Two spaces separate the parts. Spaces fill the room before the time now.
/// The function returns `None` when the row needs more than `width` cells.
fn plain_pieces(
    parts: &[(BarKind, &str)],
    clock: &str,
    width: usize,
) -> Option<Vec<(BarKind, String)>> {
    let clock_cells = cells(clock);
    let mut pieces = Vec::new();
    let mut left_cells = 0;
    for (index, (kind, part)) in parts.iter().enumerate() {
        if index > 0 {
            pieces.push((BarKind::Plain, BAR_GAP.to_string()));
            left_cells += cells(BAR_GAP);
        }
        pieces.push((*kind, (*part).to_string()));
        left_cells += cells(part);
    }
    let needs = if parts.is_empty() {
        clock_cells
    } else {
        left_cells + cells(BAR_GAP) + clock_cells
    };
    if needs > width {
        return None;
    }
    pieces.push((BarKind::Plain, " ".repeat(width - left_cells - clock_cells)));
    pieces.push((BarKind::Plain, clock.to_string()));
    Some(pieces)
}

/// Returns the pieces of a row for the form `vertical`.
///
/// A vertical line stands between two parts, and it stands before the time now.
/// A row that holds no part at the left draws no line. The function returns
/// `None` when the row needs more than `width` cells.
fn vertical_pieces(
    parts: &[(BarKind, &str)],
    clock: &str,
    width: usize,
) -> Option<Vec<(BarKind, String)>> {
    if parts.is_empty() {
        return plain_pieces(parts, clock, width);
    }
    let mut pieces = Vec::new();
    let mut used = 0;
    for (index, (kind, part)) in parts.iter().enumerate() {
        if index > 0 {
            pieces.push((BarKind::Plain, " ".to_string()));
            pieces.push((BarKind::Line, "│".to_string()));
            pieces.push((BarKind::Plain, " ".to_string()));
            used += 3;
        }
        pieces.push((*kind, (*part).to_string()));
        used += cells(part);
    }
    // After the last part stand one space or more, then the line, then one
    // space.
    let clock_cells = cells(clock);
    if used + 3 + clock_cells > width {
        return None;
    }
    pieces.push((BarKind::Plain, " ".repeat(width - used - 2 - clock_cells)));
    pieces.push((BarKind::Line, "│".to_string()));
    pieces.push((BarKind::Plain, " ".to_string()));
    pieces.push((BarKind::Plain, clock.to_string()));
    Some(pieces)
}

/// Returns the pieces of a row that holds a line of the character `─`.
///
/// The text `left` stands before each part, and the text `right` stands after
/// it. The row starts and ends with one `─`, and a run of `─` of one or more
/// fills the room before the time now. The function returns `None` when the
/// row needs more than `width` cells.
fn lined_pieces(
    parts: &[(BarKind, &str)],
    clock: &str,
    width: usize,
    (left, right): (&str, &str),
) -> Option<Vec<(BarKind, String)>> {
    let line = |text: &str| (BarKind::Line, text.to_string());
    let mut pieces = Vec::new();
    let mut used = 0;
    if !parts.is_empty() {
        pieces.push(line("─"));
        used += 1;
    }
    for (index, (kind, part)) in parts.iter().enumerate() {
        if index > 0 {
            pieces.push(line("─"));
            used += 1;
        }
        pieces.push(line(left));
        pieces.push((*kind, (*part).to_string()));
        pieces.push(line(right));
        used += cells(left) + cells(part) + cells(right);
    }
    let end = cells(left) + cells(clock) + cells(right) + 1;
    if used + 1 + end > width {
        return None;
    }
    pieces.push(line(&"─".repeat(width - used - end)));
    pieces.push(line(left));
    pieces.push((BarKind::Plain, clock.to_string()));
    pieces.push(line(right));
    pieces.push(line("─"));
    Some(pieces)
}

/// Chooses the parts of the title bar that fit `width` cells, and writes them.
///
/// The row holds up to five parts. The title, the range, the refresh rate, and
/// the load average stand at the left, in that order. The time now stands at
/// the right end. The argument `form` states what stands between the parts. The
/// form `none` puts two spaces between them. Every other form draws a line, as
/// ADR 0124 in `docs/contributor/adr` states. When the row is too narrow, the
/// parts leave in this order:
///
/// 1. the load average;
/// 2. the title of the dashboard;
/// 3. the refresh rate;
/// 4. the time range.
///
/// The row holds no share of the processor and no memory of the program. The
/// status row shows the two, as ADR 0127 in `docs/contributor/adr` states.
///
/// The function measures each choice of parts in the form that `form` states.
/// A form that draws a line needs more cells, so a part leaves sooner.
///
/// The time now leaves last. The function cuts no part in the middle. When the
/// time now does not fit in the form, the row holds the time now with no line,
/// if it fits so. The function returns an empty row when not even the plain
/// time now fits. A part that is empty takes no room and no line character.
/// The function counts cells, and it does not count characters.
///
/// The function draws nothing. The caller draws the text.
fn title_bar(
    title: &str,
    range: &str,
    refresh: &str,
    load: &str,
    clock: &str,
    width: u16,
    form: &TitleBarLine,
) -> TitleBar {
    let width = usize::from(width);
    if cells(clock) > width {
        return TitleBar::from_pieces(Vec::new());
    }
    let candidates: [(bool, Vec<&str>); 5] = [
        (true, vec![title, range, refresh, load]),
        (true, vec![title, range, refresh]),
        (false, vec![range, refresh]),
        (false, vec![range]),
        (false, vec![]),
    ];
    for (with_title, parts) in candidates {
        let parts: Vec<(BarKind, &str)> = parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .enumerate()
            .map(|(index, part)| {
                let is_title = index == 0 && with_title && !title.is_empty();
                (
                    if is_title {
                        BarKind::Title
                    } else {
                        BarKind::Plain
                    },
                    part,
                )
            })
            .collect();
        let pieces = match form {
            TitleBarLine::None => plain_pieces(&parts, clock, width),
            TitleBarLine::Vertical => vertical_pieces(&parts, clock, width),
            other => other
                .side_texts()
                .and_then(|sides| lined_pieces(&parts, clock, width, sides)),
        };
        if let Some(pieces) = pieces {
            return TitleBar::from_pieces(pieces);
        }
    }
    // No choice fits in the form. The time now fits with no line.
    TitleBar::from_pieces(plain_pieces(&[], clock, width).unwrap_or_default())
}

/// The areas of the rows of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScreenAreas {
    /// The title bar. It holds no row when the screen is short.
    title: Rect,
    /// The row of the variables. It holds no row for a dashboard that declares
    /// no variable.
    variables: Rect,
    /// The area of the panels.
    body: Rect,
    /// The status row.
    status: Rect,
}

/// Divides the screen into its rows.
///
/// The title bar has the lowest rank. It takes the first row only when two
/// conditions hold:
///
/// - the screen is tall enough for the title bar, the row of the variables,
///   three rows of panels, and the status row;
/// - the row costs no panel. `dropped` returns the number of panels that the
///   renderer drops in an area. The panels must lose none that they hold
///   without the title bar.
///
/// ADR 0119 in `docs/contributor/adr` records the rule, and ADR 0024 records
/// the panels that the renderer drops.
fn split_screen(area: Rect, variable_height: u16, dropped: impl Fn(Rect) -> usize) -> ScreenAreas {
    // The layout without the bar keeps the three constraints of the screen
    // before the bar. A fourth constraint of zero rows would change how the
    // solver shares a screen that is too short.
    let plain = {
        let [variables, body, status] = Layout::vertical([
            Constraint::Length(variable_height),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(area);
        ScreenAreas {
            title: Rect::new(area.x, area.y, area.width, 0),
            variables,
            body,
            status,
        }
    };
    let with_title = {
        let [title, variables, body, status] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(variable_height),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(area);
        ScreenAreas {
            title,
            variables,
            body,
            status,
        }
    };
    let tall_enough = area.height >= variable_height.saturating_add(5);
    if tall_enough && dropped(with_title.body) <= dropped(plain.body) {
        with_title
    } else {
        plain
    }
}

/// Divides the screen into its rows for the snapshot that the frame draws.
///
/// The full screen is the state in which one panel fills the whole area of the
/// panels. That state keeps the rows of the dashboard. The function therefore
/// decides the title bar by the panels that the dashboard drops, and not by
/// the panels that the full screen drops. The panel of the full screen then
/// takes exactly the area that the panels of the dashboard take. The program
/// reports the same area to the runtime in both states, so a change of the
/// state starts no wait of a new area. ADR 0139 in `docs/contributor/adr`
/// states the rule.
fn screen_areas(
    area: Rect,
    variable_height: u16,
    view: &DashboardView,
    dashboard: &Dashboard,
    snapshot: &Snapshot,
) -> ScreenAreas {
    // A copy of the snapshot with no full screen counts the panels that the
    // dashboard drops. The program makes the copy only on the full screen.
    let every_panel = snapshot.full_screen.map(|_| Snapshot {
        full_screen: None,
        ..snapshot.clone()
    });
    let layout = every_panel.as_ref().unwrap_or(snapshot);
    split_screen(area, variable_height, |area| {
        view.dropped_panels(dashboard, layout, area)
    })
}

/// Returns the text of the row that names each variable.
///
/// The row writes the label of each variable and the value that it holds.
/// `Variables::row_text` holds that rule, so every program that draws a
/// thunderbox dashboard writes the same words.
///
/// The row ends with the list of the keys of a variable, and it writes that
/// list only while the whole row fits the width. `CLAUDE.md` states the rule
/// for a text that does not fit, in the section `The rule for a short label
/// inside a panel`.
///
/// The function returns an empty text for a dashboard that declares no
/// variable. The program then draws no row at all.
fn variable_row_text(variables: &Variables, width: u16) -> String {
    if variables.is_empty() {
        return String::new();
    }
    let row = variables.row_text();
    let with_keys = format!("{row}{GAP}{VARIABLE_KEYS}");
    if with_keys.chars().count() <= usize::from(width) {
        with_keys
    } else {
        row
    }
}

/// Returns the key of thunderbox that answers a key of the terminal.
///
/// The program keeps `q`, `Ctrl+C`, and `r` before it calls this function. It
/// reads the keys of the time range from the result. thunderbox
/// names the keys that it can read, and every other key becomes
/// [`Key::Other`].
fn translate(code: KeyCode) -> Key {
    match code {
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
    }
}

/// Returns the event of thunderbox that answers an event of the mouse of the
/// terminal.
///
/// The left button presses, drags, and releases. Each step of the wheel up
/// or down is an event of its own. Every other event becomes
/// [`MouseKind::Other`]. A terminal that does not name the button of a
/// release or of a drag reports the left button.
fn translate_mouse(event: MouseEvent) -> Mouse {
    let kind = match event.kind {
        MouseEventKind::Down(MouseButton::Left) => MouseKind::Press,
        MouseEventKind::Drag(MouseButton::Left) => MouseKind::Drag,
        MouseEventKind::Up(MouseButton::Left) => MouseKind::Release,
        MouseEventKind::ScrollUp => MouseKind::WheelUp,
        MouseEventKind::ScrollDown => MouseKind::WheelDown,
        _ => MouseKind::Other,
    };
    Mouse {
        kind,
        column: event.column,
        row: event.row,
    }
}

/// The longest time that the loop waits for an event.
///
/// The loop wakes at least once in this time, so a key reaches the program at
/// once. A wake that finds no change draws no frame. The loop waits for a
/// shorter time when a refresh is due sooner. [`wait_of`] states that rule.
const WAKE: Duration = Duration::from_millis(100);

/// The shortest time that the loop waits for an event.
///
/// A wait of zero for ever would make the loop spin and use a whole processor.
/// This floor keeps each wait above zero.
const SHORTEST_WAIT: Duration = Duration::from_millis(1);

/// Returns the time that the loop waits for its first event.
///
/// `until_refresh` is the time until the next refresh, which
/// [`DashboardRuntime::time_until_refresh`] gives. The function returns the
/// smaller of [`WAKE`] and that time, so the loop wakes at the due moment of a
/// refresh. A dashboard with no interval gives `None`, and the loop then waits
/// for [`WAKE`]. The function never returns less than [`SHORTEST_WAIT`].
fn wait_of(until_refresh: Option<Duration>) -> Duration {
    until_refresh
        .map_or(WAKE, |until| until.min(WAKE))
        .max(SHORTEST_WAIT)
}

/// The longest time that the loop holds a frame for the answer of a set of
/// queries.
///
/// A refresh of a whole count of seconds starts at a whole second. The time
/// now of the title bar changes at that same moment. The answer of a data
/// source arrives a short time later. The loop holds the frame for that time,
/// so the new second and the new numbers reach the screen in one frame.
///
/// The loop holds no frame for a longer time. A data source that needs more
/// time for its answer therefore costs a second frame. The loop draws the
/// first frame with the numbers that it has, and the answer draws the second.
///
/// The time equals [`WAKE`]. Before this hold, the frame of a new second could
/// come one wake late. The hold therefore makes no frame later than that.
/// ADR 0136 in `docs/contributor/adr` states the decision.
const FRAME_HOLD: Duration = WAKE;

/// Returns the age of the set of queries whose answer the screen waits for.
///
/// The function returns `None` when no answer is near. The three arguments
/// are these:
///
/// - `snapshot_waits` is `true` when the snapshot of this wake reports that a
///   set of queries runs.
/// - `set_age` is the age that [`DashboardRuntime::refresh_age`] gives.
/// - `until_refresh` is the time that
///   [`DashboardRuntime::time_until_refresh`] gives.
///
/// A set of queries can end after the loop read the snapshot and before the
/// loop read the age. The snapshot then reports a set, and the runtime
/// reports none. The answer waits in the channel in that case, so the
/// function returns an age of zero.
///
/// A refresh that is due now starts at the call of `tick` that follows the
/// draw. The function returns an age of zero for such a refresh. The frame of
/// the wake that starts the refresh then waits for its answer.
fn answer_age(
    snapshot_waits: bool,
    set_age: Option<Duration>,
    until_refresh: Option<Duration>,
) -> Option<Duration> {
    if snapshot_waits {
        return Some(set_age.unwrap_or(Duration::ZERO));
    }
    (until_refresh == Some(Duration::ZERO)).then_some(Duration::ZERO)
}

/// Returns `true` when the loop holds the frame of this wake for an answer.
///
/// The loop holds a frame only while an answer is near, which means that the
/// age that [`answer_age`] gives is less than [`FRAME_HOLD`]. The loop holds
/// no frame that shows an event or a new size, so a key reaches the screen at
/// once. The loop also holds no first frame.
fn holds_frame(last: Option<&Facts<'_>>, now: &Facts<'_>, answer_age: Option<Duration>) -> bool {
    let Some(last) = last else {
        return false;
    };
    last.size == now.size
        && last.events == now.events
        && answer_age.is_some_and(|age| age < FRAME_HOLD)
}

/// Returns the wait of the loop while an answer is near, or `None` when the
/// loop takes the wait of [`wait_of`].
///
/// `set_age` is the age of the set of queries that runs after the call of
/// `tick`. While that set is younger than [`FRAME_HOLD`], the loop waits for
/// a time equal to the age of the set. An answer that comes quickly therefore
/// reaches the screen quickly, and an answer that comes slowly costs few wakes.
/// The wait never passes the end of the hold, and it is never less than
/// [`SHORTEST_WAIT`].
///
/// `held` is `true` when this wake held a frame. When no young set runs, the
/// answer has arrived or the hold has ended. The loop then waits for
/// [`SHORTEST_WAIT`], and the next wake draws the frame.
fn hold_wait(set_age: Option<Duration>, held: bool) -> Option<Duration> {
    match set_age.filter(|age| *age < FRAME_HOLD) {
        Some(age) => Some(age.min(FRAME_HOLD - age).max(SHORTEST_WAIT)),
        None => held.then_some(SHORTEST_WAIT),
    }
}

/// Returns the whole seconds that the status row states as the age of the
/// numbers.
///
/// The function returns `None` while the numbers are younger than
/// [`OLD_NUMBERS`], because the row then states no age.
///
/// The status row and the decision to draw both read this value. The age
/// grows on each wake, but this value changes once each second at most. A
/// frame that shows the raw duration would differ from the frame before it on
/// each wake.
fn old_seconds(age: Option<Duration>) -> Option<u64> {
    age.filter(|age| *age >= OLD_NUMBERS)
        .map(|age| age.as_secs())
}

/// The facts of the two rows of the program, besides the snapshot.
///
/// The row of the variables and the status row read these facts. A frame that
/// shows the same facts as the frame before it shows the same two rows. The
/// footprint of the program is one of these facts, because the status row
/// shows it.
#[derive(Debug, Clone, PartialEq)]
struct RowFacts<'a> {
    /// The variables that the row of the variables shows. A wake that draws no
    /// frame borrows them. The copy of the last frame owns them.
    variables: Cow<'a, Variables>,
    /// The sentence for the first variable that has no choice.
    ///
    /// The variables already hold this fact. The field names it on its own,
    /// because the status row shows the sentence.
    variable_error: Option<String>,
    /// The note about the store file. See [`store_file::Files::note`].
    ///
    /// A write can return an error at any time, with no event and no new
    /// snapshot, so the note is a fact of its own.
    store: Option<store_file::Note>,
    /// `true` while a set of queries has waited for [`SLOW_ANSWER`] or longer.
    waits: bool,
    /// The age of the numbers in the form that the status row shows. See
    /// [`old_seconds`].
    old_seconds: Option<u64>,
    /// The footprint of the program, which the status row shows at its right
    /// end. See [`footprint_text`]. The text is empty for a dashboard that does
    /// not read this machine.
    footprint: String,
}

impl<'a> RowFacts<'a> {
    /// Reads the facts of the two rows, with no footprint.
    ///
    /// The function borrows the variables, and it copies none of them.
    fn new(variables: &'a Variables, waits: bool, age: Option<Duration>) -> Self {
        Self {
            variables: Cow::Borrowed(variables),
            variable_error: variables.error(),
            store: None,
            waits,
            old_seconds: old_seconds(age),
            footprint: String::new(),
        }
    }

    /// Returns the same facts with the footprint of the program.
    fn with_footprint(self, footprint: String) -> Self {
        Self { footprint, ..self }
    }

    /// Returns the same facts with the note about the store file.
    fn with_store(self, store: Option<store_file::Note>) -> Self {
        Self { store, ..self }
    }

    /// Returns the same facts with a copy of the variables.
    fn into_owned(self) -> RowFacts<'static> {
        RowFacts {
            variables: Cow::Owned(self.variables.into_owned()),
            variable_error: self.variable_error,
            store: self.store,
            waits: self.waits,
            old_seconds: self.old_seconds,
            footprint: self.footprint,
        }
    }
}

/// The facts that decide whether a wake draws a frame.
///
/// The loop reads these facts on each wake. It draws a frame only when they
/// differ from the facts of the last frame.
///
/// The other inputs of a frame need no fact of their own. Each one changes
/// only together with a fact of this value:
///
/// - The panels, the labels of the time axis, and the sentences of a window
///   read the window of the snapshot. They read no clock. The window holds the
///   moment that the refresh which made it read.
/// - The selection, the marker, and the focus of the view change only when the
///   loop applies an event. The dialog of [`dialog`] opens and closes only
///   with a key, so it changes only when the loop applies an event as well.
/// - The row panels that a person collapsed belong to the snapshot. The panel
///   of the full screen belongs to the snapshot as well.
/// - The window that the status row names comes from the time range and from
///   the snapshot. The time range changes only when the loop applies an
///   event. The title bar names the same range, and the bar facts hold it.
/// - The count of the panels that hold an error depends on the snapshot. The
///   count of the panels that the renderer drops depends on the snapshot and
///   on the size.
///
/// Three inputs read the clock. These are the age of the numbers, the time
/// that a set of queries has waited, and the time now of the title bar. The
/// row facts hold the first two, in the form that the status row shows. The
/// bar facts hold the third, as the text that the title bar shows. That text
/// changes once each second, so every dashboard draws at least one frame each
/// second. The range of the title bar also lives in the bar facts, because the
/// range changes with a key.
///
/// Add a fact here for a new input of a frame that reads the clock. Add a
/// fact also for an input that changes with no event and no new snapshot. ADR
/// 0094 in `docs/contributor/adr` states the decision.
#[derive(Debug, Clone, PartialEq)]
struct Facts<'a> {
    /// The number of new snapshots that the loop has read. The receiver of the
    /// runtime reports each change, also a change that keeps the same `Arc`.
    snapshots: u64,
    /// The size of the terminal that the loop knows on this wake. The loop
    /// reads the size one time at the start, and [`size_after`] then takes
    /// the size of each resize event.
    size: Size,
    /// The number of events that the loop has applied.
    events: u64,
    /// The facts of the two rows.
    rows: RowFacts<'a>,
    /// The facts of the title bar.
    bar: BarFacts,
}

impl Facts<'_> {
    /// Returns the same facts with a copy of the variables.
    fn into_owned(self) -> Facts<'static> {
        Facts {
            snapshots: self.snapshots,
            size: self.size,
            events: self.events,
            rows: self.rows.into_owned(),
            bar: self.bar,
        }
    }
}

/// Returns `true` when the wake must draw a frame.
///
/// The wake must draw when no frame exists yet, and when a fact differs from
/// the fact of the last frame.
fn must_draw(last: Option<&Facts<'_>>, now: &Facts<'_>) -> bool {
    last != Some(now)
}

/// What the loop learns from the events of one wake.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// An event asked the program to stop.
    Stop,
    /// The loop applied this number of events.
    Applied(u64),
}

/// Reads the events that wait, and returns them.
///
/// The function asks `next` for an event, and it passes the time that `next`
/// may wait. The first call waits for `first_wait`. Each later call waits for
/// no time, so the function returns when the queue holds no more events. A
/// burst of keys therefore reaches the loop in one wake.
///
/// # Errors
///
/// Returns an error when `next` returns an error.
fn read_burst(
    first_wait: Duration,
    mut next: impl FnMut(Duration) -> io::Result<Option<Event>>,
) -> io::Result<Vec<Event>> {
    let mut events = Vec::new();
    let mut wait = first_wait;
    while let Some(event) = next(wait)? {
        events.push(event);
        wait = Duration::ZERO;
    }
    Ok(events)
}

/// Reads the events of one wake from the terminal, and returns them.
///
/// The function asks `poll` whether an event waits, and it passes the time that
/// `poll` may wait. It calls `read` only when `poll` answers `true`. The
/// function [`read_burst`] decides how long each call waits, and `first_wait`
/// is the time of the first call. The loop passes
/// the functions of the terminal, and a test passes a queue that it builds.
///
/// # Errors
///
/// Returns an error when `poll` or `read` returns an error.
fn read_wake(
    first_wait: Duration,
    mut poll: impl FnMut(Duration) -> io::Result<bool>,
    mut read: impl FnMut() -> io::Result<Event>,
) -> io::Result<Vec<Event>> {
    read_burst(first_wait, |wait| {
        if poll(wait)? {
            read().map(Some)
        } else {
            Ok(None)
        }
    })
}

/// Starts the reader of the events, and then reads the size of the terminal one
/// time.
///
/// The reader of crossterm starts at the first call to `poll`, and it takes the
/// signal `SIGWINCH` from that moment. A resize after the poll therefore gives
/// an `Event::Resize`, also a resize before the read of the size. The poll
/// waits for no time, and it leaves each event in the queue. The loop passes
/// the functions of the terminal, and a test passes functions that record the
/// order of the calls.
///
/// # Errors
///
/// Returns an error when `poll` or `read` returns an error.
fn first_size(
    poll: impl FnOnce(Duration) -> io::Result<bool>,
    read: impl FnOnce() -> io::Result<Size>,
) -> io::Result<Size> {
    let _: bool = poll(Duration::ZERO)?;
    read()
}

/// Returns the size of the terminal after the events of one wake.
///
/// crossterm reads the size of the terminal when the signal `SIGWINCH` arrives,
/// and it gives that size in an `Event::Resize`. The last such event of a
/// burst holds the newest size. A wake with no such event keeps `size`, and
/// the function reads nothing from the terminal. ADR 0196 in
/// `docs/contributor/adr` records the decision.
fn size_after(size: Size, events: &[Event]) -> Size {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::Resize(columns, rows) => Some(Size::new(*columns, *rows)),
            _ => None,
        })
        .unwrap_or(size)
}

/// Applies each event in order, and it returns at the first event that stops
/// the program.
///
/// A key that is not a press changes nothing. An event of the mouse counts as
/// applied only when the view reports that it changed what the view draws.
/// A move of the mouse with no effect therefore draws no frame (ADR 0094 and
/// ADR 0194 in `docs/contributor/adr`). While the dialog shows, the loop passes no
/// event of the mouse to the view. Any other event counts as applied, because
/// the loop cannot tell that the event changes nothing.
///
/// The argument `dialog` holds the state of the dialog of [`dialog`]. That
/// state lasts across the events and across the wakes. The key `q` and the key
/// `y` of one burst therefore stop the program.
fn apply_events(
    events: impl IntoIterator<Item = Event>,
    dash: &mut DashboardRuntime,
    view: &mut DashboardView,
    dialog: &mut Dialog,
) -> Outcome {
    let mut applied = 0;
    for event in events {
        match event {
            Event::Key(key) if key.kind != KeyEventKind::Press => {}
            Event::Key(key) => {
                if apply_key(key, dash, view, dialog) {
                    return Outcome::Stop;
                }
                applied += 1;
            }
            Event::Mouse(_) if *dialog == Dialog::Open => {}
            Event::Mouse(event) => {
                let snapshot = dash.snapshot();
                let answer = view.handle_mouse(translate_mouse(event), dash.dashboard(), &snapshot);
                applied += u64::from(answer.is_consumed());
            }
            _ => applied += 1,
        }
    }
    Outcome::Applied(applied)
}

/// Applies one key press, and returns `true` when the key stops the program.
///
/// The function reads the snapshot again for each key. An earlier key of the
/// same burst can change the snapshot, and the key `Enter` that collapses a
/// row panel is such a key. The next `Tab` must skip the panels that the row
/// panel hides now. The key `z` changes the snapshot as well, and the next
/// `Tab` must then show the next panel on the whole area.
///
/// The key `Ctrl+C` stops the program in every state, and it opens no
/// dialog. The key `q` opens the dialog in every state. The key `Esc` opens
/// it only while the screen shows every panel. On the full screen, the rule of
/// the full screen takes `Esc` first, and the screen then shows every panel
/// again. While the dialog shows, [`dialog::answer`] takes each key, and no
/// key reaches the dashboard. ADR 0156 in `docs/contributor/adr` records the
/// rules.
///
/// The key `Enter` on a panel that holds groups of series opens the menu of
/// the groups. The view takes every key while that menu is open, and the
/// program acts on none of them. The key `Ctrl+C` still stops the program.
/// ADR 0169 in `docs/contributor/adr` records the rules.
fn apply_key(
    key: KeyEvent,
    dash: &mut DashboardRuntime,
    view: &mut DashboardView,
    dialog: &mut Dialog,
) -> bool {
    // A person expects the key `Ctrl+C` to stop a program in every state, so
    // the program reads it before the dialog.
    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
        return true;
    }
    if *dialog == Dialog::Open {
        return dialog::answer(key.code, dialog);
    }
    // The menu of the groups takes every key while it is open. The key `Esc`
    // then closes the menu, and it opens no dialog. ADR 0169 in
    // docs/contributor/adr records the rule.
    if view.menu_is_open() {
        let snapshot = dash.snapshot();
        let _: Consumed = view.handle_key(translate(key.code), dash.dashboard(), &snapshot);
        return false;
    }
    match key.code {
        KeyCode::Char('q') => {
            *dialog = Dialog::Open;
            return false;
        }
        KeyCode::Char('r') => {
            dash.refresh();
            return false;
        }
        _ => {}
    }
    let translated = translate(key.code);
    // The program owns the keys of the full screen as well, and
    // `thunderbox_dashboard::full_screen_key` holds the rule alone. On the
    // full screen, that function takes `Tab` and `BackTab` before the view
    // can read them. The selection then follows the panel on the screen.
    // ADR 0139 in `docs/contributor/adr` states the rule.
    let snapshot = dash.snapshot();
    if let Some(full) = full_screen_key(translated, view.selected(), dash.dashboard(), &snapshot) {
        dash.set_full_screen(full);
        if let Some(panel) = full {
            view.select(panel);
        }
        return false;
    }
    if key.code == KeyCode::Esc {
        *dialog = Dialog::Open;
        return false;
    }
    // The program owns each key of the time range. thunderbox consumes none of
    // them, and `thunderbox_dashboard::time_key` holds the rule alone. ADR 0035
    // in `docs/contributor/adr` states that rule. That function asks for no
    // range when the key changes nothing.
    let asked = time_key(
        translated,
        dash.time_range(),
        &dash.dashboard().time,
        dash.dashboard().range_steps_in_effect(),
        now_ms(),
    );
    if let Some(range) = asked {
        dash.set_time_range(range);
        return false;
    }
    // The program owns each key of a variable as well. thunderbox consumes none
    // of them, and `thunderbox_dashboard::variable_key` holds the rule alone.
    // That function asks for no selection when the key changes nothing.
    if let Some(selection) = variable_key(translated, dash.variables()) {
        dash.set_variables(selection);
        return false;
    }
    // The program owns the keys of a row panel as well, and
    // `thunderbox_dashboard::row_key` holds the rule alone. That function
    // answers only while a person has selected a row panel.
    if let Some(row) = row_key(translated, view.selected(), dash.dashboard()) {
        dash.toggle_row(row);
        return false;
    }
    let snapshot = dash.snapshot();
    let _: Consumed = view.handle_key(translated, dash.dashboard(), &snapshot);
    false
}

/// A synchronized update of the terminal, which lasts as long as the guard.
///
/// A synchronized update is a mode of a terminal. The sequence `ESC [?2026h`
/// starts the mode, and `ESC [?2026l` ends it. A terminal that knows the mode
/// keeps the last complete screen while the mode is on. It shows the new
/// screen when the mode ends. A terminal that does not know the mode ignores
/// both sequences.
///
/// [`SynchronizedUpdate::begin`] queues the start. The end follows in `Drop`,
/// so it reaches the writer when a draw returns, when a draw returns an error,
/// and when a draw panics. The function `sync_update` of crossterm takes a
/// closure and skips the end when that closure panics, so this program does
/// not use it. ADR 0101 in `docs/contributor/adr` records the decision.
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

/// Draws one frame, and returns the size of the area that holds the panels.
///
/// The frame lies between the start and the end of a synchronized update, so a
/// terminal that knows the mode shows the frame at once. The guard shares the
/// buffer of `io::stdout()` with the backend of ratatui, so the order of the
/// bytes holds.
///
/// The frame shows the facts that the caller compared. It reads no fact of its
/// own for the two rows and the title bar.
///
/// The open dialog of [`dialog`] stands over the panels. When the area of the
/// panels cannot hold it, the status row shows the question in place of its
/// own text. [`dialog::render`] holds that rule. A short screen gives the
/// status row no row, and the question then takes the last row of the screen.
/// [`dialog::question_row`] holds that rule.
///
/// # Errors
///
/// Returns an error when the terminal cannot take the frame.
// The name of the program reaches the dialog through this function, as each
// fact of the frame does.
#[allow(clippy::too_many_arguments)]
fn draw_frame(
    program: Program,
    terminal: &mut ratatui::DefaultTerminal,
    view: &DashboardView,
    dash: &DashboardRuntime,
    snapshot: &Snapshot,
    facts: &Facts<'_>,
    age: Option<Duration>,
    dialog: Dialog,
) -> io::Result<Size> {
    let Facts { rows, bar, .. } = facts;
    // The guard exists only on the path that draws a frame. A wake that draws no
    // frame writes no byte.
    let _update = SynchronizedUpdate::begin(io::stdout())?;
    let dashboard = dash.dashboard();
    let mut panel_area = Size::new(0, 0);
    // A dashboard that declares no variable draws no row for one. The default
    // dashboard of this program is such a dashboard.
    let variable_height = u16::from(!rows.variables.is_empty());
    // The row reads the window that the panels draw, and not a window of its
    // own. The row and the axis of time then name one window. The row names
    // that window while it ends before the present moment, and it stays quiet
    // at every other time.
    // The row names a held window on the clock of the dashboard, which is the
    // clock of the panels. ADR 0137 in docs/contributor/adr records the rule.
    let behind = behind(
        dash.time_range(),
        snapshot.window(),
        view.clock_zone(dashboard),
    );
    let has_rows = dashboard
        .panels
        .iter()
        .any(|panel| panel.kind == PanelKind::Row);

    let refresh = refresh_text(dash.refresh_interval());
    let form = dashboard.title_bar_line_in_effect();
    terminal.draw(|frame| {
        let ScreenAreas {
            title,
            variables: top,
            body,
            status,
        } = screen_areas(frame.area(), variable_height, view, dashboard, snapshot);
        panel_area = body.as_size();
        view.render(dashboard, snapshot, body, frame.buffer_mut());

        if title.height > 0 {
            let row = title_bar(
                &dashboard.title,
                &bar.range,
                &refresh,
                &bar.load,
                &bar.clock,
                title.width,
                &form,
            );
            let line = row.line(&Theme::default());
            frame.render_widget(Paragraph::new(line), title);
        }

        if variable_height > 0 {
            let row = variable_row_text(&rows.variables, top.width);
            frame.render_widget(Paragraph::new(row), top);
        }

        // The dialog stands over the panels, so the program draws it after
        // them. The title bar and the status row keep their rows.
        let question = match dialog {
            Dialog::Open => dialog::render(program.name(), body, status.width, frame.buffer_mut()),
            Dialog::Closed => None,
        };
        if let Some(text) = question {
            // A short screen gives the status row no row. The question then
            // takes the last row of the screen, over the panels, and it first
            // clears the cells of the panels in that row.
            let row = dialog::question_row(status, frame.area());
            frame.render_widget(Clear, row);
            frame.render_widget(status_widget(text), row);
            return;
        }
        let text = status_row(
            &StatusFacts {
                errors: snapshot.error_count(),
                // On the full screen, the count holds the one panel of that
                // screen. The row names it only when the area is too small for
                // that panel.
                dropped: view.dropped_panels(dashboard, snapshot, body),
                variable: rows.variable_error.as_deref(),
                store: rows.store,
                age,
                waits: rows.waits,
                behind,
                row_panel: has_rows,
                full_screen: snapshot.full_screen.is_some(),
                groups: view.selection_has_groups(dashboard, snapshot),
                sorts: view.selection_sorts(dashboard, snapshot),
                menu: view.menu_is_open(),
                footprint: &rows.footprint,
            },
            status.width,
        );
        frame.render_widget(status_widget(text), status);
    })?;
    Ok(panel_area)
}

/// Returns the view that draws one dashboard.
///
/// The view takes the padding of the title from the dashboard file, so each
/// panel that has a border draws it. ADR 0112 in `docs/contributor/adr` states
/// the rule.
///
/// The view also starts with the marker that the top level of the file
/// states, or with braille when the file states none. A panel that states its
/// own marker keeps it. ADR 0138 in `docs/contributor/adr` states the rule.
fn view_of(dashboard: &Dashboard) -> DashboardView {
    DashboardView::new()
        .with_theme(Theme {
            title_padding: dashboard.title_padding.clone(),
            ..Theme::default()
        })
        .with_marker(dashboard.marker_in_effect())
}

/// Draws the dashboard until a person or a signal stops the program.
///
/// The loop wakes at least ten times each second, so a key reaches the program
/// at once. A wake draws a frame only when a fact differs from the fact of the
/// last frame. [`Facts`] lists those facts, and [`must_draw`] decides. The time
/// now of the title bar is one of them, so the loop draws at least one frame
/// each second.
///
/// Each wake follows these steps:
///
/// 1. The loop reads the snapshot. It takes the size of the terminal that the
///    last resize event gave, and it reads no size from the terminal.
/// 2. It draws a frame when [`must_draw`] says so. It holds that frame for a
///    short time while the answer of a set of queries is near, and
///    [`holds_frame`] decides.
/// 3. It reports the area, the marker, and the time to the runtime.
/// 4. It waits for an event, and then it applies each event that waits.
///    [`wait_of`] and [`hold_wait`] choose the time of that wait.
/// 5. It ends when a key stops the program or when a stop signal came.
///
/// A refresh of a whole count of seconds starts at a whole second, and the
/// time now of the title bar changes at that moment. The hold of step 2 puts
/// the new second and the new numbers into one frame. A dashboard that
/// refreshes each second therefore draws about one frame each second.
///
/// The loop applies every event before the next wake reads the snapshot. A
/// frame therefore never shows the state from before a key of the same burst.
///
/// The function returns the code that the program returns: 0 after a key, and
/// the code of [`stop::exit_code_of`] after a signal. The caller restores the
/// terminal in both cases.
async fn draw_loop(
    program: Program,
    terminal: &mut ratatui::DefaultTerminal,
    dash: &mut DashboardRuntime,
    signals: &stop::Signals,
    files: &store_file::Files,
) -> Result<i32> {
    let mut view = view_of(dash.dashboard());
    // The receiver reports each change of the snapshot. A comparison of the
    // `Arc` would miss a change that edits the value in place.
    let mut snapshots = dash.subscribe();
    let mut last: Option<Facts<'static>> = None;
    // The program reads the load average and its own usage for a dashboard that
    // reads this machine.
    let mut own_usage = OwnUsage::for_dashboard(dash.dashboard());
    let mut panel_area = Size::new(0, 0);
    let mut snapshot_count = 0_u64;
    let mut event_count = 0_u64;
    let mut dialog = Dialog::Closed;
    // Each read of the size opens the file /dev/tty. The loop therefore reads
    // it one time here, and it takes each later size from a resize event. The
    // draw of ratatui still reads the size for each frame, so each frame takes
    // the true size. The time now draws a frame each second, so a resize with
    // no signal reaches the screen in at most one second. ADR 0196 in
    // docs/contributor/adr records the decision.
    let mut size = first_size(event::poll, || terminal.size())?;

    loop {
        let held;
        {
            let new_snapshot = snapshots.has_changed().unwrap_or(true);
            // The loop marks the change as seen only when it also reads the
            // snapshot that holds the change.
            let snapshot = if new_snapshot {
                snapshots.borrow_and_update().clone()
            } else {
                snapshots.borrow().clone()
            };
            snapshot_count += u64::from(new_snapshot);
            let age = age_of(&snapshot);
            // The runtime times each set of queries from the moment when it
            // started that set. The row therefore reports a data source that
            // answers slowly, and it never reports the age of the frames of
            // this program. The snapshot of this wake must also show the wait.
            let waits = snapshot.is_refreshing()
                && dash.refresh_age().is_some_and(|age| age >= SLOW_ANSWER);
            let now = now_ms();
            // The title bar shows the load average, and the status row shows
            // the footprint of the program. One read gives both.
            let usage = own_usage.texts(now);
            let facts = Facts {
                snapshots: snapshot_count,
                size,
                events: event_count,
                rows: RowFacts::new(dash.variables(), waits, age)
                    .with_footprint(usage.footprint(program))
                    .with_store(files.note()),
                bar: BarFacts::new(dash.time_range(), now, view.clock_zone(dash.dashboard()))
                    .with_load(usage.load.clone()),
            };
            // The loop holds a frame while the answer of a set of queries is
            // near. The new second and the new numbers then reach the screen
            // in one frame. ADR 0136 in `docs/contributor/adr` states the rule.
            let answer = answer_age(
                snapshot.is_refreshing(),
                dash.refresh_age(),
                dash.time_until_refresh(),
            );
            let changed = must_draw(last.as_ref(), &facts);
            held = changed && holds_frame(last.as_ref(), &facts, answer);
            if changed && !held {
                panel_area = draw_frame(
                    program, terminal, &view, dash, &snapshot, &facts, age, dialog,
                )?;
                last = Some(facts.into_owned());
            }
        }

        // The program reports the whole area that holds the panels. thunderbox
        // divides that area onto the panels, and each panel then asks its data
        // source for the points of its own width. thunderbox asks for nothing at
        // all for a panel that it draws no picture of. A wake that draws no
        // frame reports the area of the last frame.
        dash.set_panel_area(panel_area);
        dash.set_marker(view.marker());
        // The program drives the refresh. thunderbox starts no timer of its own.
        dash.tick();

        // The loop wakes at the due moment of the next refresh, and no later
        // than one wake. The refreshes then follow the clock of the runtime.
        // The loop wakes sooner while the answer of a set of queries is near.
        let wait = hold_wait(dash.refresh_age(), held)
            .unwrap_or_else(|| wait_of(dash.time_until_refresh()));
        let events = read_wake(wait, event::poll, event::read)?;
        size = size_after(size, &events);
        let key_stops = match apply_events(events, dash, &mut view, &mut dialog) {
            Outcome::Stop => true,
            Outcome::Applied(count) => {
                event_count += count;
                false
            }
        };
        // A stop signal ends the loop as a key that stops the program does, so
        // the caller restores the terminal. The signal asks nothing, also while
        // the dialog shows.
        if let Some(code) = stop::end_of_wake(key_stops, signals) {
            return Ok(code);
        }
    }
}

#[cfg(test)]
#[path = "group_tests.rs"]
mod group_tests;

#[cfg(test)]
#[path = "help_tests.rs"]
mod help_tests;

#[cfg(test)]
#[path = "sort_tests.rs"]
mod sort_tests;

#[cfg(test)]
#[path = "mouse_tests.rs"]
mod mouse_tests;

#[cfg(test)]
#[path = "range_steps_tests.rs"]
mod range_steps_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::{Marker, PanelKind};

    /// The clock of Coordinated Universal Time. Each test of this module reads
    /// that clock. The module `clock_tests` holds the tests of a local clock.
    const UTC: ClockZone<'static> = ClockZone::Utc;

    /// What a writer of the tests holds: the bytes, and the bytes that a flush
    /// has already passed on.
    #[derive(Default)]
    struct Record {
        bytes: Vec<u8>,
        flushed: usize,
    }

    /// A writer that many owners share, so a test can write a draw and a guard
    /// into one record, as `io::stdout()` does for the program.
    #[derive(Clone, Default)]
    struct Shared(std::rc::Rc<std::cell::RefCell<Record>>);

    impl Write for Shared {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().bytes.extend_from_slice(buffer);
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

    #[test]
    fn age_of_does_not_panic_for_a_moment_at_the_limits_of_the_number() {
        let mut snapshot = Snapshot::default();
        assert_eq!(age_of(&snapshot), None, "No set of queries has answered.");
        snapshot.updated_at = Some(i64::MIN);
        assert!(age_of(&snapshot).is_some(), "The age is very large.");
        snapshot.updated_at = Some(i64::MAX);
        assert_eq!(age_of(&snapshot), None, "A moment ahead gives no age.");
    }

    #[test]
    fn the_dashboard_inside_the_program_is_correct() {
        let dash =
            load_dashboard(Program::Floc, None).expect("The default dashboard must be correct.");
        assert_eq!(dash.title, "floc");
        assert_eq!(dash.panels.len(), 6);
    }

    #[test]
    fn the_dashboard_inside_the_program_reads_this_machine() {
        let dash =
            load_dashboard(Program::Floc, None).expect("The default dashboard must be correct.");
        assert_eq!(
            dash.sources.get("machine").map(|s| s.kind.as_str()),
            Some("sysinfo"),
            "The program must show real values when a person names no file."
        );
        for panel in &dash.panels {
            for target in &panel.targets {
                assert_eq!(
                    target.source, "machine",
                    "Every panel of the default dashboard must read this machine."
                );
            }
        }
    }

    /// The default dashboard is the demonstration of thunderbox. A person who
    /// runs the program with no file must see every type of panel that shows
    /// data. The stat panel and the gauge panel are the two exceptions.
    ///
    /// The stat panel `cpu now` left the default dashboard. The stacked chart
    /// `user+system` took its place (ADR 0150 in `docs/contributor/adr`).
    /// `dashboards/rows.toml` and the reference page of the stat panel
    /// demonstrate the stat panel instead.
    ///
    /// A row panel shows no data, and the list below leaves it out. Each row
    /// panel takes one line of a terminal, and the default dashboard must fit a
    /// small terminal. `dashboards/rows.toml` demonstrates the row panels
    /// instead.
    ///
    /// The list also leaves out the bar gauge panel. The panel `cores` was a bar
    /// gauge panel. It became a grid panel with a bar part (ADR 0121 in
    /// `docs/contributor/adr`). It then left the default dashboard, because the
    /// grid `core charts` shows the same load (ADR 0179). The scene `half_bars`
    /// and `dashboards/` demonstrate the bar gauge panel instead.
    ///
    /// The list also leaves out the gauge panel. The gauge `memory` left the
    /// default dashboard, and the strip panel `memory` took its place (ADR 0152
    /// in `docs/contributor/adr`). The reference page of the gauge panel and
    /// `dashboards/` demonstrate the gauge panel instead.
    ///
    /// The list also leaves out the table panel. The table `the most recent
    /// rows for each core` left the default dashboard, because the grid `core
    /// charts` shows the same numbers as a chart for each core (ADR 0177 in
    /// `docs/contributor/adr`). The top panel `processes` draws the same sheet
    /// as a table panel (ADR 0174). The reference page of the table panel
    /// demonstrates the table panel instead. No file of `dashboards/` holds a
    /// table panel.
    #[test]
    fn the_dashboard_inside_the_program_shows_every_type_of_panel() {
        let dash =
            load_dashboard(Program::Floc, None).expect("The default dashboard must be correct.");
        for kind in [
            PanelKind::TimeSeries,
            PanelKind::Strip,
            PanelKind::Top,
            PanelKind::Grid,
        ] {
            assert!(
                dash.panels.iter().any(|p| p.kind == kind),
                "The default dashboard must hold a panel of the type {kind:?}."
            );
        }
        assert!(
            dash.panels.iter().all(|p| p.kind != PanelKind::Stat),
            "The stat panel cpu now left the default dashboard."
        );
        assert!(
            dash.panels.iter().all(|p| p.kind != PanelKind::Gauge),
            "The gauge memory left the default dashboard."
        );
        assert!(
            dash.panels.iter().all(|p| p.kind != PanelKind::Table),
            "The table of the cores left the default dashboard."
        );
    }

    /// A dashboard that holds a row panel adds the key that collapses it. The
    /// hint follows the list of the keys, and the row drops it when it does not
    /// fit.
    #[test]
    fn the_status_row_adds_the_key_of_a_row_panel_while_it_fits() {
        let keys = status_text(0, 0, None, None, false, None, 120);
        assert_eq!(
            with_row_key(keys.clone(), true, 120),
            format!("{KEYS}  {ROW_KEY}")
        );
        assert_eq!(
            with_row_key(keys.clone(), false, 120),
            KEYS,
            "A dashboard with no row panel keeps the row that it had."
        );
        assert_eq!(
            with_row_key(keys, true, 80),
            KEYS,
            "The list of 79 columns and the hint do not fit 80 columns."
        );
        let error = status_text(1, 0, None, None, false, None, 40);
        assert_eq!(
            with_row_key(error.clone(), true, 200),
            error,
            "A row that dropped the list of the keys takes no hint either."
        );
    }

    /// The status row must stay quiet while no panel holds an error and the
    /// numbers are new. A row that changes on each refresh would draw the eye
    /// away from the panels.
    #[test]
    fn the_status_row_shows_the_keys_alone_while_no_panel_holds_an_error() {
        let text = status_text(0, 0, None, Some(Duration::from_secs(0)), false, None, 80);
        assert_eq!(
            text, KEYS,
            "A row that holds no other sentence must show the keys."
        );
    }

    /// A terminal that is too small holds panels that nobody can see. thunderbox
    /// asks a data source for nothing for such a panel, so that panel also
    /// holds no data. The row must name the count, because a person who reads
    /// an empty screen learns nothing without it.
    #[test]
    fn the_status_row_reports_the_panels_that_the_terminal_is_too_small_for() {
        let one = status_text(0, 1, None, None, false, None, 120);
        assert!(
            one.starts_with("The terminal is too small for 1 panel."),
            "A reader must learn why a panel is missing. Text: {one}"
        );
        let three = status_text(0, 3, None, None, false, None, 120);
        assert!(
            three.starts_with("The terminal is too small for 3 panels."),
            "The row must count the panels. Text: {three}"
        );
        let none = status_text(0, 0, None, None, false, None, 120);
        assert_eq!(
            none, KEYS,
            "A row of a terminal that drops no panel must show the keys alone."
        );
    }

    #[test]
    fn the_status_row_reports_a_set_of_queries_that_takes_a_long_time() {
        let text = status_text(0, 0, None, Some(Duration::from_secs(0)), true, None, 120);
        assert!(
            text.starts_with("The dashboard waits for an answer."),
            "A reader must learn that a set of queries runs. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_reports_numbers_that_are_old() {
        let text = status_text(0, 0, None, Some(Duration::from_secs(30)), false, None, 120);
        assert!(
            text.starts_with("The numbers are 30 seconds old."),
            "A reader must learn how old the numbers are. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_says_nothing_about_numbers_that_are_new() {
        let text = status_text(0, 0, None, Some(Duration::from_secs(1)), false, None, 120);
        assert_eq!(text, KEYS, "A new answer needs no sentence of its own.");
    }

    #[test]
    fn the_status_row_counts_one_panel_that_holds_an_error() {
        let text = status_text(1, 0, None, None, false, None, 120);
        assert!(
            text.starts_with("1 panel holds an error."),
            "The sentence must name one panel. Text: {text}"
        );
        assert!(
            status_text(2, 0, None, None, false, None, 120).starts_with("2 panels hold an error.")
        );
    }

    /// The row is one cell high. `CLAUDE.md` states that a text which does not
    /// fit gives way, in the section `The rule for a short label inside a
    /// panel`. This row drops a whole sentence, and it shortens no sentence of
    /// its own.
    #[test]
    fn the_status_row_drops_the_sentence_that_a_person_needs_least() {
        let text = status_text(2, 0, None, Some(Duration::from_secs(30)), true, None, 40);
        assert_eq!(
            text, "2 panels hold an error.",
            "A narrow row must keep the most important sentence."
        );
        let wider = status_text(2, 0, None, Some(Duration::from_secs(30)), true, None, 62);
        assert_eq!(
            wider, "2 panels hold an error.    The dashboard waits for an answer.",
            "A wider row must hold the sentence that comes next."
        );
    }

    /// A person who moves the range meets a panel that holds no data. The data
    /// source of this machine holds nothing from before its oldest sample.
    /// The row is the one place that can say why.
    #[test]
    fn the_status_row_names_a_window_that_ended_before_the_present_moment() {
        let window = TimeWindow {
            from: 0,
            to: 300_000,
            now: 3_900_000,
        };
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Following(window)),
            120,
        );
        assert!(
            text.starts_with("The panels show 5 minutes that ended 1 hour ago."),
            "A reader must learn which window the panels show. Text: {text}"
        );
    }

    fn held_window() -> TimeWindow {
        TimeWindow {
            from: 50_400_000,
            to: 50_520_000,
            now: 60_000_000,
        }
    }

    #[test]
    fn the_status_row_writes_the_held_sentence_for_a_held_window() {
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            120,
        );
        assert!(
            text.starts_with(
                "The panels hold 14:00:00 to 14:02:00 UTC. Press f to follow the clock behind, or 0 to return."
            ),
            "A reader must learn that the window stands still. Text: {text}"
        );
        assert!(
            !text.contains("ended"),
            "The sentence must hold no distance from the present moment. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_writes_the_distance_for_a_window_that_follows_the_clock() {
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Following(held_window())),
            120,
        );
        assert!(
            text.starts_with("The panels show 2 minutes that ended 3 hours ago."),
            "A window that follows the clock keeps the distance. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_writes_the_short_form_when_the_held_sentence_does_not_fit() {
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            40,
        );
        assert_eq!(text, "Held 14:00:00 to 14:02:00. f follows, 0 returns.");
        let wide = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            93,
        );
        assert!(
            wide.starts_with("The panels hold"),
            "The complete sentence must stay while it fits. Text: {wide}"
        );
        let narrow = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            92,
        );
        assert!(
            narrow.starts_with("Held "),
            "The short form must replace a sentence that does not fit. Text: {narrow}"
        );
    }

    #[test]
    fn the_status_row_names_the_keys_of_a_window_that_follows_the_clock() {
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Following(held_window())),
            120,
        );
        assert_eq!(
            text,
            "The panels show 2 minutes that ended 3 hours ago. Press f to hold, or 0 to return."
        );
    }

    #[test]
    fn the_status_row_writes_the_short_keys_when_the_following_sentence_does_not_fit() {
        let text = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Following(held_window())),
            81,
        );
        assert_eq!(
            text,
            "The panels show 2 minutes that ended 3 hours ago. f holds, 0 returns."
        );
        let fits = status_text(
            0,
            0,
            None,
            None,
            false,
            Some(Behind::Following(held_window())),
            82,
        );
        assert!(
            fits.ends_with("Press f to hold, or 0 to return."),
            "The complete sentence must stay while it fits. Text: {fits}"
        );
    }

    #[test]
    fn the_following_sentence_does_not_change_when_only_the_present_moment_changes() {
        let at = |now| {
            // A range that follows the clock moves its window with `now`.
            let window = TimeWindow {
                from: now - 60_000_000 - 120_000,
                to: now - 60_000_000,
                now,
            };
            status_text(
                0,
                0,
                None,
                None,
                false,
                Some(Behind::Following(window)),
                120,
            )
        };
        assert_eq!(at(100_000_000), at(130_000_000));
    }

    #[test]
    fn the_status_row_writes_the_short_form_beside_the_sentence_of_an_error() {
        let text = status_text(
            1,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            80,
        );
        assert_eq!(
            text,
            format!("1 panel holds an error.{GAP}Held 14:00:00 to 14:02:00. f follows, 0 returns."),
            "The short form fits, so the row must name the window. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_writes_the_short_form_beside_the_sentence_of_a_wait() {
        let text = status_text(
            0,
            0,
            None,
            None,
            true,
            Some(Behind::Held(held_window(), UTC)),
            90,
        );
        assert_eq!(
            text,
            format!(
                "The dashboard waits for an answer.{GAP}Held 14:00:00 to 14:02:00. f follows, 0 returns."
            ),
            "The short form fits, so the row must name the window. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_writes_the_short_form_beside_the_sentence_of_an_error_for_a_following_window()
    {
        let text = status_text(
            1,
            0,
            None,
            None,
            false,
            Some(Behind::Following(held_window())),
            100,
        );
        assert_eq!(
            text,
            format!(
                "1 panel holds an error.{GAP}The panels show 2 minutes that ended 3 hours ago. f holds, 0 returns."
            ),
            "The short form fits, so the row must name the window. Text: {text}"
        );
    }

    #[test]
    fn the_status_row_keeps_the_complete_sentence_beside_the_sentence_of_an_error() {
        let text = status_text(
            1,
            0,
            None,
            None,
            false,
            Some(Behind::Held(held_window(), UTC)),
            120,
        );
        assert!(
            text.ends_with("UTC. Press f to follow the clock behind, or 0 to return."),
            "The complete sentence fits, so the row must keep it. Text: {text}"
        );
    }

    #[test]
    fn the_held_sentence_does_not_change_when_only_the_present_moment_changes() {
        let at = |now| {
            let window = TimeWindow {
                now,
                ..held_window()
            };
            status_text(
                0,
                0,
                None,
                None,
                false,
                Some(Behind::Held(window, UTC)),
                120,
            )
        };
        assert_eq!(at(60_000_000), at(90_000_000));
    }

    #[test]
    fn the_status_row_picks_the_sentence_by_the_kind_of_the_range() {
        use thunderbox_core::RelativeTime;
        let window = held_window();
        let held = TimeRange {
            from: RelativeTime::Absolute(window.from),
            to: RelativeTime::Absolute(window.to),
        };
        let following = TimeRange {
            from: RelativeTime::Offset(-600_000),
            to: RelativeTime::Offset(-300_000),
        };
        let live = TimeRange {
            from: RelativeTime::Offset(-300_000),
            to: RelativeTime::Now,
        };
        assert!(matches!(
            behind(&held, Some(window), UTC),
            Some(Behind::Held(..))
        ));
        assert!(matches!(
            behind(&following, Some(window), UTC),
            Some(Behind::Following(_))
        ));
        assert!(
            behind(
                &live,
                Some(TimeWindow {
                    to: window.now,
                    ..window
                }),
                UTC
            )
            .is_none()
        );
    }

    #[test]
    fn the_status_row_says_nothing_about_a_range_that_follows_the_clock() {
        let text = status_text(0, 0, None, None, false, None, 120);
        assert_eq!(text, KEYS, "An ordinary range needs no sentence.");
    }

    /// The list of the keys does not fit beside the sentence that names a
    /// window. A person who reads that sentence needs the keys that change the
    /// window, so the row keeps the short form of those keys.
    #[test]
    fn the_status_row_keeps_the_keys_of_the_window_beside_the_sentence() {
        let window = TimeWindow {
            from: 0,
            to: 300_000,
            now: 3_900_000,
        };
        let text = status_text(0, 0, None, None, false, Some(Behind::Following(window)), 80);
        assert!(
            text.starts_with("The panels show 5 minutes that ended 1 hour ago."),
            "A reader must learn which window the panels show. Text: {text}"
        );
        assert!(
            text.ends_with(FOLLOWING_HINT_SHORT),
            "A reader must learn the keys that change the window. Text: {text}"
        );
        assert!(
            text.chars().count() <= 80,
            "The row must fit the terminal. Text: {text}"
        );
    }

    /// The list of the keys of the dashboard starts with the hint of the two
    /// keys that open the dialog. ADR 0156 in `docs/contributor/adr` records
    /// the rule.
    #[test]
    fn the_list_of_the_keys_of_the_dashboard_starts_with_q_esc_quit() {
        assert_eq!(
            status_text(0, 0, None, None, false, None, 80),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range"
        );
        assert!(KEYS.starts_with(QUIT_KEY), "{KEYS}");
    }

    /// On the full screen, the key `Esc` shows every panel again. The list
    /// therefore names `esc back` first and `q quit` second, and the rest of
    /// the list of the dashboard follows.
    #[test]
    fn the_list_of_the_full_screen_starts_with_esc_back_and_q_quit() {
        let list = full_screen_keys();
        assert_eq!(
            list,
            "esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range"
        );
        assert_eq!(
            list.strip_prefix("esc back  q quit"),
            KEYS.strip_prefix(QUIT_KEY),
            "The two lists must end with the same keys."
        );
    }

    /// The whole list of the keys must fit a terminal of 80 columns. The row
    /// would otherwise hold no key at all on such a terminal.
    #[test]
    fn the_list_of_the_keys_fits_a_terminal_of_eighty_columns() {
        assert!(
            KEYS.chars().count() <= 80,
            "The list holds {} characters.",
            KEYS.chars().count()
        );
    }

    /// The program owns every key of the time range. This test presses each of
    /// them, and it reads the range that the key asks for.
    #[test]
    fn each_key_of_the_time_range_moves_the_range() {
        const NOW: thunderbox_core::Timestamp = 1_000_000;
        let declared = thunderbox_core::TimeRange::default();
        let press = |code, range: &thunderbox_core::TimeRange| {
            time_key(
                translate(code),
                range,
                &declared,
                &thunderbox_core::RangeSteps::Default,
                NOW,
            )
            .expect("The key must move the range.")
        };

        let back = press(KeyCode::Left, &declared);
        assert_eq!(back.resolve(NOW), (NOW - 450_000, NOW - 150_000));
        assert!(
            !back.moves_with_the_clock(),
            "A window that a person moved must stand still."
        );

        let wider = press(KeyCode::Char('-'), &declared);
        assert_eq!(wider.span_ms(NOW), 600_000);
        let narrower = press(KeyCode::Char('+'), &declared);
        assert_eq!(narrower.span_ms(NOW), 120_000);

        assert_eq!(press(KeyCode::Char('='), &declared), narrower);

        assert_eq!(press(KeyCode::Char('0'), &back), declared);

        // The key `f` reaches `time_key`. It switches a held range to a range
        // that follows the clock, and it holds that range again.
        let following = press(KeyCode::Char('f'), &back);
        assert!(following.moves_with_the_clock(), "{following:?}");
        assert_eq!(following.resolve(NOW), back.resolve(NOW));
        assert_eq!(press(KeyCode::Char('f'), &following), back);
        assert_eq!(
            time_key(
                translate(KeyCode::Char('f')),
                &declared,
                &declared,
                &thunderbox_core::RangeSteps::Default,
                NOW
            ),
            None,
            "A live range already follows the clock."
        );
        assert!(
            press(KeyCode::Right, &back).moves_with_the_clock(),
            "One key must bring a person back to the present moment."
        );
    }

    /// thunderbox keeps its own three keys, and it uses none of the keys that
    /// move the time range.
    #[test]
    fn a_key_of_the_dashboard_moves_no_time_range() {
        let declared = thunderbox_core::TimeRange::default();
        for code in [KeyCode::Tab, KeyCode::BackTab, KeyCode::Char('m')] {
            assert_eq!(
                time_key(
                    translate(code),
                    &declared,
                    &declared,
                    &thunderbox_core::RangeSteps::Default,
                    1_000_000
                ),
                None
            );
        }
    }

    /// Returns the state of one variable that states two options.
    fn one_variable(name: &str) -> Variables {
        Variables::new(&[thunderbox_core::Variable {
            name: name.to_string(),
            label: None,
            options: vec!["web".into(), "db".into()],
            query: None,
            current: None,
        }])
    }

    /// The default dashboard declares no variable. A person who runs the
    /// program with no file must therefore see the picture that this project
    /// recorded.
    #[test]
    fn the_dashboard_inside_the_program_declares_no_variable() {
        let dash =
            load_dashboard(Program::Floc, None).expect("The default dashboard must be correct.");
        assert!(dash.variables.is_empty());
        assert_eq!(
            variable_row_text(&Variables::new(&dash.variables), 80),
            "",
            "The program must draw no row for a dashboard that declares no variable."
        );
    }

    #[test]
    fn the_row_of_the_variables_names_each_one_and_lists_the_keys() {
        let text = variable_row_text(&one_variable("job"), 80);
        assert_eq!(text, "[job: web]    v next variable  [] value");
    }

    /// `CLAUDE.md` states the rule for a text that does not fit, in the
    /// section `The rule for a short label inside a panel`. The variables
    /// come first, because a person needs the value more than the key.
    #[test]
    fn the_row_of_the_variables_drops_the_keys_on_a_narrow_terminal() {
        let text = variable_row_text(&one_variable("job"), 20);
        assert_eq!(text, "[job: web]");
    }

    /// The default dashboard declares no variable, so the row of the variables
    /// takes no line. Every line that the panels held before this program drew
    /// such a row must therefore stay with the panels.
    #[test]
    fn a_dashboard_that_declares_no_variable_leaves_every_line_to_the_panels() {
        let area = ratatui::layout::Rect::new(0, 0, 80, 24);
        let [row, body, status] = Layout::vertical([
            Constraint::Length(0),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(area);
        let [body_before, status_before] =
            Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(area);
        assert_eq!(row.height, 0, "The row of the variables must take no line.");
        assert_eq!(body, body_before, "The panels must hold the same lines.");
        assert_eq!(status, status_before);
    }

    /// A variable that has no choice needs a sentence, and the row of the
    /// variables holds short labels alone. The status row is the one place of
    /// this program that holds a sentence.
    #[test]
    fn the_status_row_names_a_variable_that_has_no_choice() {
        let text = status_text(
            0,
            0,
            Some("The variable \"job\" has no choice. The data source \"prom\" did not answer."),
            None,
            false,
            None,
            120,
        );
        assert!(
            text.starts_with("The variable \"job\" has no choice."),
            "A reader must learn why a variable holds no value. Text: {text}"
        );
    }

    /// The program owns every key of a variable. This test presses each of
    /// them, and it reads the selection that the key asks for.
    #[test]
    fn each_key_of_a_variable_changes_the_selection() {
        let variables = one_variable("job");
        let press = |code, variables: &Variables| {
            variable_key(translate(code), variables).expect("The key must change the selection.")
        };
        let ahead = press(KeyCode::Char(']'), &variables);
        assert_eq!(ahead.states()[0].value(), Some("db"));
        assert_eq!(
            press(KeyCode::Char('['), &variables).states()[0].value(),
            Some("db")
        );
        assert_eq!(
            variable_key(translate(KeyCode::Char('v')), &variables),
            None,
            "The dashboard declares one variable, so the cursor cannot move."
        );
    }

    /// thunderbox keeps its own three keys, and it uses none of the keys of a
    /// variable. The keys of the time range are also its own.
    #[test]
    fn a_key_of_a_variable_moves_no_time_range() {
        let declared = thunderbox_core::TimeRange::default();
        for code in [KeyCode::Char('v'), KeyCode::Char('['), KeyCode::Char(']')] {
            assert_eq!(
                time_key(
                    translate(code),
                    &declared,
                    &declared,
                    &thunderbox_core::RangeSteps::Default,
                    1_000_000
                ),
                None
            );
        }
    }

    #[test]
    fn the_help_text_lists_every_key_of_a_variable() {
        for row in [
            "    v         Select the next variable of the dashboard.",
            "    ]         Take the choice that follows, on the variable that you selected.",
            "    [         Take the choice before it, on the variable that you selected.",
        ] {
            assert!(
                HELP.contains(row),
                "The help text must hold this row. {row}"
            );
        }
    }

    /// The test reads the whole row of each key. A row that holds the name of
    /// the key alone would also match another row, such as the row of the
    /// option `-h, --help`.
    #[test]
    fn the_help_text_lists_every_key_of_the_time_range() {
        for row in [
            "    Left      Move the time range back by half of its width.",
            "    Right     Move the time range forward by half of its width.",
            "    -         Make the time range wider, to the next step.",
            "    +, =      Make the time range narrower, to the step before.",
            "    0         Return to the time range that the dashboard states.",
            "    f         Hold a time range that follows the clock behind, or make a held one follow it.",
        ] {
            assert!(
                HELP.contains(row),
                "The help text must hold this row. {row}"
            );
        }
    }

    /// The key `Esc` opens the dialog only while the screen shows every
    /// panel, so the help text must not name it beside `q` alone.
    #[test]
    fn the_help_text_names_the_keys_of_the_full_screen() {
        for row in [
            "    q         Show the dialog that asks whether to stop the program.",
            "    Esc       Show the dialog that asks whether to stop the program. While z\n              \
             shows one panel, show every panel again.",
            "    z         Show the selected panel alone, in the whole area of the panels.",
        ] {
            assert!(
                HELP.contains(row),
                "The help text must hold this row. {row}"
            );
        }
    }

    /// The help text states the keys of the dialog, and it states that the key
    /// `Ctrl+C` opens no dialog. ADR 0156 in `docs/contributor/adr` records
    /// the rules.
    #[test]
    fn the_help_text_names_the_keys_of_the_dialog_and_the_key_control_c() {
        for text in [
            "    Ctrl+C    Stop the program at once, with no dialog.",
            "\nDialog:\n    \
             The keys y, Enter, and q stop the program. The keys n and Esc close the\n    \
             dialog, and the dashboard stays as it was. Every other key does nothing,\n    \
             and Ctrl+C still stops the program. The queries run behind the dialog.\n",
        ] {
            assert!(
                HELP.contains(text),
                "The help text must hold this text. {text}"
            );
        }
        assert!(
            !HELP.contains("Stop the program.\n    Esc"),
            "The key q must not stop the program at once."
        );
    }

    /// Returns the arguments of one command line, as the program receives them.
    fn line(arguments: &[&str]) -> Vec<OsString> {
        arguments.iter().map(OsString::from).collect()
    }

    /// Returns the result of a command line that shows a dashboard.
    fn shows(file: Option<&str>) -> Result<Command, ArgumentError> {
        Ok(Command::Run(Run {
            file: file.map(PathBuf::from),
            store: StoreArgs::default(),
            no_mouse: false,
        }))
    }

    /// Returns the result of a command line that shows a dashboard with these
    /// options of the store file.
    fn stores(
        file: Option<&str>,
        no_store: bool,
        store_file: Option<&str>,
        folder: Option<&str>,
    ) -> Result<Command, ArgumentError> {
        Ok(Command::Run(Run {
            file: file.map(PathBuf::from),
            store: StoreArgs {
                no_store,
                file: store_file.map(PathBuf::from),
                folder: folder.map(PathBuf::from),
            },
            no_mouse: false,
        }))
    }

    /// Returns the result of a command line that asks for the help text.
    fn help() -> Result<Command, ArgumentError> {
        Ok(Command::Write(help_text(Program::Thunderbox)))
    }

    /// Returns the result of a command line that asks for the version.
    fn version() -> Result<Command, ArgumentError> {
        Ok(Command::Write(format!(
            "thunderbox {}\n",
            env!("CARGO_PKG_VERSION")
        )))
    }

    /// Returns the result of a command line that names an unknown option.
    fn unknown(option: &str) -> Result<Command, ArgumentError> {
        Err(ArgumentError::UnknownOption(
            Program::Thunderbox,
            option.into(),
        ))
    }

    /// Returns the options of the store file that a command line states.
    fn store_of(no_store: bool, file: Option<&str>, folder: Option<&str>) -> StoreArgs {
        StoreArgs {
            no_store,
            file: file.map(PathBuf::from),
            folder: folder.map(PathBuf::from),
        }
    }

    /// Returns the result of a command line that names a second file.
    fn second(file: &str) -> Result<Command, ArgumentError> {
        Err(ArgumentError::SecondFile(file.into()))
    }

    #[test]
    fn parse_arguments_reads_each_command_line_by_its_rules() {
        let cases = vec![
            (vec![], shows(None)),
            (vec!["board.toml"], shows(Some("board.toml"))),
            (vec!["--help"], help()),
            (vec!["-h"], help()),
            (vec!["--version"], version()),
            (vec!["-V"], version()),
            // The rows of the table of the fault.
            (vec!["--colour"], unknown("--colour")),
            (vec!["-x"], unknown("-x")),
            (
                vec!["--", "my-dashboard.toml"],
                shows(Some("my-dashboard.toml")),
            ),
            (vec!["/no/a.toml", "/no/b.toml"], second("/no/b.toml")),
            (vec!["board.toml", "--help"], help()),
            (vec!["--colour", "--help"], unknown("--colour")),
            // The argument `--` ends the options.
            (vec!["--", "-dash.toml"], shows(Some("-dash.toml"))),
            (vec!["--", "--help"], shows(Some("--help"))),
            (vec!["--", "--"], shows(Some("--"))),
            (vec!["--"], shows(None)),
            (vec!["./-dash.toml"], shows(Some("./-dash.toml"))),
            (vec!["board.toml", "--", "other.toml"], second("other.toml")),
            // The first argument that decides the result stops the parser.
            (vec!["--help", "--colour"], help()),
            (vec!["--version", "--help"], version()),
            (vec!["a.toml", "b.toml", "--help"], second("b.toml")),
            (vec!["-"], unknown("-")),
            // The options of the store file.
            (vec!["--no-store"], stores(None, true, None, None)),
            (
                vec!["--store-file", "/s/a.gz", "b.toml"],
                stores(Some("b.toml"), false, Some("/s/a.gz"), None),
            ),
            (
                vec!["b.toml", "--store-file=/s/a.gz"],
                stores(Some("b.toml"), false, Some("/s/a.gz"), None),
            ),
            (
                vec!["--state-dir", "/s"],
                stores(None, false, None, Some("/s")),
            ),
            (
                vec!["--state-dir=/s"],
                stores(None, false, None, Some("/s")),
            ),
            (
                vec!["--state-dir", "/a", "--state-dir", "/b"],
                stores(None, false, None, Some("/b")),
            ),
            (
                vec!["--store-file", "--help"],
                stores(None, false, Some("--help"), None),
            ),
            (
                vec!["--no-store", "--state-dir", "/s"],
                stores(None, true, None, Some("/s")),
            ),
            (
                vec!["--store-file"],
                Err(ArgumentError::NoValue(Program::Thunderbox, "--store-file")),
            ),
            (
                vec!["--store-file="],
                Err(ArgumentError::NoValue(Program::Thunderbox, "--store-file")),
            ),
            (
                vec!["--state-dir"],
                Err(ArgumentError::NoValue(Program::Thunderbox, "--state-dir")),
            ),
            (
                vec!["--store-file", "/a.gz", "--state-dir", "/s"],
                Err(ArgumentError::FileAndFolder),
            ),
            (vec!["--store-files"], unknown("--store-files")),
            (vec!["--", "--no-store"], shows(Some("--no-store"))),
            // The two commands of the logger.
            (vec!["--log"], Ok(Command::Log(StoreArgs::default()))),
            (
                vec!["--state-dir", "/s", "--log"],
                Ok(Command::Log(store_of(false, None, Some("/s")))),
            ),
            (
                vec!["--log", "--store-file=/s/a.gz", "--no-mouse"],
                Ok(Command::Log(store_of(false, Some("/s/a.gz"), None))),
            ),
            // The logger reads the option, and it then returns an error.
            (
                vec!["--log", "--no-store"],
                Ok(Command::Log(store_of(true, None, None))),
            ),
            (
                vec!["--service-file"],
                Ok(Command::ServiceFile(StoreArgs::default())),
            ),
            (
                vec!["--service-file", "--state-dir", "/s"],
                Ok(Command::ServiceFile(store_of(false, None, Some("/s")))),
            ),
            (
                vec!["--log", "board.toml"],
                Err(ArgumentError::FileWithOption("--log", "board.toml".into())),
            ),
            (
                vec!["board.toml", "--service-file"],
                Err(ArgumentError::FileWithOption(
                    "--service-file",
                    "board.toml".into(),
                )),
            ),
            (
                vec!["--log", "--service-file"],
                Err(ArgumentError::TwoCommands("--log", "--service-file")),
            ),
            (
                vec!["--service-file", "--log", "board.toml"],
                Err(ArgumentError::TwoCommands("--service-file", "--log")),
            ),
            (
                vec!["--install-logger", "--state-dir", "/s"],
                Ok(Command::InstallLogger(store_of(false, None, Some("/s")))),
            ),
            // The command reads the option, and it then returns an error.
            (
                vec!["--no-store", "--install-logger"],
                Ok(Command::InstallLogger(store_of(true, None, None))),
            ),
            (
                vec!["--remove-logger", "--remove-logger"],
                Ok(Command::RemoveLogger(StoreArgs::default())),
            ),
            (
                vec!["--install-logger", "--remove-logger"],
                Err(ArgumentError::TwoCommands(
                    "--install-logger",
                    "--remove-logger",
                )),
            ),
            (
                vec!["--log", "--install-logger"],
                Err(ArgumentError::TwoCommands("--log", "--install-logger")),
            ),
            (
                vec!["--remove-logger", "--service-file"],
                Err(ArgumentError::TwoCommands(
                    "--remove-logger",
                    "--service-file",
                )),
            ),
            (
                vec!["--install-logger", "board.toml"],
                Err(ArgumentError::FileWithOption(
                    "--install-logger",
                    "board.toml".into(),
                )),
            ),
            (
                vec!["board.toml", "--remove-logger"],
                Err(ArgumentError::FileWithOption(
                    "--remove-logger",
                    "board.toml".into(),
                )),
            ),
            (
                vec!["--log", "--store-file", "/a.gz", "--state-dir", "/s"],
                Err(ArgumentError::FileAndFolder),
            ),
            (vec!["--log", "--help"], help()),
            (vec!["--", "--log"], shows(Some("--log"))),
            (vec!["--logs"], unknown("--logs")),
        ];
        for (arguments, expected) in cases {
            assert_eq!(
                parse_arguments(Program::Thunderbox, line(&arguments)),
                expected,
                "The command line {arguments:?} gives the wrong result."
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_text_reaches_the_file_system_unchanged() {
        use std::os::unix::ffi::OsStringExt;
        let name = OsString::from_vec(b"bad\xFF.toml".to_vec());
        assert_eq!(
            parse_arguments(Program::Thunderbox, vec![name.clone()]),
            Ok(Command::Run(Run {
                file: Some(PathBuf::from(name)),
                store: StoreArgs::default(),
                no_mouse: false,
            }))
        );
    }

    #[test]
    fn each_program_writes_its_own_name_and_the_version() {
        for (program, name) in [(Program::Thunderbox, "thunderbox"), (Program::Floc, "floc")] {
            assert_eq!(
                parse_arguments(program, line(&["--version"])),
                Ok(Command::Write(format!(
                    "{name} {}\n",
                    env!("CARGO_PKG_VERSION")
                ))),
                "The program {name} must write its own name before the version."
            );
        }
    }

    /// The help of each program starts with its own lines: the name, the
    /// dashboard inside the program, and the line of the usage. ADR 0203 in
    /// `docs/contributor/adr` records the rule.
    #[test]
    fn the_help_of_each_program_names_that_program_and_its_own_dashboard() {
        let thunderbox = help_text(Program::Thunderbox);
        assert!(
            thunderbox.starts_with("thunderbox is a dashboard platform for the terminal.\n"),
            "{thunderbox}"
        );
        assert!(
            thunderbox.contains("\n    thunderbox [OPTION] [--] [FILE]\n"),
            "{thunderbox}"
        );
        assert!(
            thunderbox.contains(
                "[FILE]\n\n    The argument -- ends the options, and each argument after it is a file\n    name."
            ),
            "The note of the usage must keep its indent. {thunderbox}"
        );
        assert!(
            thunderbox.contains("over the data\nsource testdata")
                && thunderbox.contains("It reads no data of this\nmachine."),
            "The help of thunderbox must name the data source of its dashboard. {thunderbox}"
        );
        let floc = help_text(Program::Floc);
        assert!(
            floc.starts_with("floc shows the state of this machine on the terminal.\n"),
            "{floc}"
        );
        assert!(floc.contains("\n    floc [OPTION] [--] [FILE]\n"), "{floc}");
        assert!(
            floc.contains("The dashboard inside the program reads this machine."),
            "The help of floc must state that its dashboard reads this machine. {floc}"
        );
        assert!(
            floc.contains("The program shows the\n            state of this machine when a person names no file."),
            "The argument FILE of floc must name the state of this machine. {floc}"
        );
        assert!(
            thunderbox.contains("The program shows the\n            dashboard inside it when a person names no file."),
            "The argument FILE of thunderbox must name its own dashboard. {thunderbox}"
        );
        assert!(
            !floc.contains("thunderbox [OPTION]"),
            "The usage of floc must not name thunderbox. {floc}"
        );
        assert_eq!(
            parse_arguments(Program::Floc, line(&["--help"])),
            Ok(Command::Write(floc)),
            "The option --help of floc must write the help of floc."
        );
    }

    /// The two help texts hold one list of the options, the variables, and the
    /// keys, so the two lists cannot become different.
    #[test]
    fn the_help_of_each_program_ends_with_the_shared_list_of_the_options_and_the_keys() {
        for program in [Program::Thunderbox, Program::Floc] {
            let text = help_text(program);
            assert!(
                text.ends_with(HELP),
                "The help of {} must end with the shared text.",
                program.name()
            );
            assert!(
                text.contains("\n\nOptions:\n"),
                "The help of {} must hold the options after a blank line.",
                program.name()
            );
        }
    }

    #[test]
    fn the_messages_of_the_command_line_name_the_program_that_runs() {
        let unknown = parse_arguments(Program::Floc, line(&["--colour"]))
            .unwrap_err()
            .to_string();
        assert!(
            unknown.contains("--colour") && unknown.contains("Run floc --help"),
            "The message is wrong. {unknown}"
        );
        let no_value = parse_arguments(Program::Floc, line(&["--state-dir"]))
            .unwrap_err()
            .to_string();
        assert!(
            no_value.contains("--state-dir") && no_value.contains("Run floc --help"),
            "The message is wrong. {no_value}"
        );
    }

    /// The dashboard inside thunderbox reads no data of this machine. ADR 0203
    /// in `docs/contributor/adr` records the rule, and the guard of the
    /// pictures in `scripts/record-demo.py` depends on it.
    #[test]
    fn the_dashboard_inside_thunderbox_reads_test_data_alone() {
        let dash = load_dashboard(Program::Thunderbox, None)
            .expect("The dashboard inside thunderbox must be correct.");
        assert_eq!(dash.title, "thunderbox");
        assert!(
            !dash.sources.is_empty(),
            "The dashboard needs a data source."
        );
        for (name, source) in &dash.sources {
            assert_eq!(
                source.kind, "testdata",
                "The data source {name} must be of the kind testdata."
            );
        }
    }

    /// Each kind of [`PanelKind`], in the order of [`place_of_kind`].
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
    /// The match holds no arm for every other kind. A new kind of
    /// [`PanelKind`] therefore stops the build of these tests. Give the new
    /// kind the next place here, and add it to [`KINDS`]. The dashboard
    /// inside thunderbox then needs a panel of the new kind. ADR 0204 in
    /// `docs/contributor/adr` records the rule.
    const fn place_of_kind(kind: PanelKind) -> usize {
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

    #[test]
    fn the_list_of_the_kinds_of_panel_holds_each_kind_at_its_place() {
        for (place, kind) in KINDS.into_iter().enumerate() {
            assert_eq!(place_of_kind(kind), place, "{kind:?}");
        }
    }

    /// The dashboard inside thunderbox shows each kind of panel. A person who
    /// runs thunderbox with no file then sees each kind that a dashboard file
    /// can hold. ADR 0204 in `docs/contributor/adr` records the rule.
    #[test]
    fn the_dashboard_inside_thunderbox_shows_each_kind_of_panel() {
        let dash = load_dashboard(Program::Thunderbox, None)
            .expect("The dashboard inside thunderbox must be correct.");
        let mut shown = [false; KINDS.len()];
        for panel in &dash.panels {
            shown[place_of_kind(panel.kind)] = true;
        }
        let missing: Vec<PanelKind> = KINDS
            .into_iter()
            .filter(|kind| !shown[place_of_kind(*kind)])
            .collect();
        assert!(
            missing.is_empty(),
            "The dashboard inside thunderbox must hold a panel of each kind. \
             These kinds are missing: {missing:?}."
        );
    }

    #[test]
    fn the_error_of_an_unknown_option_names_the_option_and_the_help_option() {
        let text = unknown("--colour").unwrap_err().to_string();
        assert!(
            text.contains("--colour") && text.contains("thunderbox --help"),
            "The message is wrong. {text}"
        );
    }

    #[test]
    fn the_errors_of_the_options_of_the_store_file_name_each_option() {
        let text = ArgumentError::NoValue(Program::Thunderbox, "--state-dir").to_string();
        assert!(
            text.contains("--state-dir") && text.contains("thunderbox --help"),
            "The message is wrong. {text}"
        );
        let text = ArgumentError::FileAndFolder.to_string();
        assert!(
            text.contains("--store-file") && text.contains("--state-dir"),
            "The message is wrong. {text}"
        );
    }

    #[test]
    fn the_help_text_names_each_option_and_each_variable_of_the_store_file() {
        for name in [
            "--no-store",
            "--store-file PATH",
            "--state-dir DIR",
            "THUNDERBOX_NO_STORE",
            "THUNDERBOX_STORE_FILE",
            "THUNDERBOX_STATE_DIR",
            "XDG_STATE_HOME",
            "~/Library/Application Support/thunderbox",
        ] {
            assert!(HELP.contains(name), "The help text must name {name}.");
        }
    }

    #[test]
    fn the_status_row_writes_the_sentence_of_the_store_file_before_the_keys() {
        let facts = StatusFacts {
            store: Some(store_file::LOCKED),
            ..facts_of_a_plain_row()
        };
        let wide = status_text_of(&facts, 200);
        assert_eq!(wide, format!("{}{GAP}{KEYS}", store_file::LOCKED.whole));
        let narrow = status_text_of(&facts, 80);
        assert_eq!(
            narrow,
            store_file::LOCKED.whole,
            "The list of the keys must give way first."
        );
    }

    #[test]
    fn the_status_row_writes_the_short_form_of_the_store_file_beside_another_sentence() {
        let facts = StatusFacts {
            errors: 3,
            store: Some(store_file::LOCKED),
            ..facts_of_a_plain_row()
        };
        assert_eq!(
            status_text_of(&facts, 80),
            "3 panels hold an error.    No samples saved: file in use."
        );
        assert_eq!(
            status_text_of(&facts, 40),
            "3 panels hold an error.",
            "The short form must leave the row when it does not fit either."
        );
        let alone = StatusFacts { errors: 0, ..facts };
        assert_eq!(
            status_text_of(&alone, 40),
            "No samples saved: file in use.",
            "A narrow row must write the short form of its only sentence."
        );
    }

    /// Returns the facts of a dashboard that shows every panel, holds no row
    /// panel, and has nothing to report.
    fn facts_of_a_plain_row() -> StatusFacts<'static> {
        StatusFacts {
            errors: 0,
            dropped: 0,
            variable: None,
            store: None,
            age: None,
            waits: false,
            behind: None,
            row_panel: false,
            full_screen: false,
            groups: false,
            sorts: false,
            menu: false,
            footprint: "",
        }
    }

    #[test]
    fn the_error_of_a_second_file_names_that_file() {
        let text = second("/no/b.toml").unwrap_err().to_string();
        assert!(text.contains("/no/b.toml"), "The message is wrong. {text}");
    }

    #[test]
    fn the_usage_block_states_that_two_dashes_end_the_options() {
        assert!(
            help_text(Program::Thunderbox).contains("The argument -- ends the options"),
            "The help text must state the rule of --."
        );
    }

    /// A writer that returns an error of one kind at each write.
    struct FailsAtWrite(io::ErrorKind);

    impl Write for FailsAtWrite {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(self.0))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A writer that takes each write, and returns an error only at the flush.
    ///
    /// A test that holds the writer `FailsAtWrite` alone passes when the code
    /// drops the flush. This writer reports that fault.
    struct FailsAtFlush(io::ErrorKind);

    impl Write for FailsAtFlush {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(self.0))
        }
    }

    #[test]
    fn write_text_writes_the_whole_text() {
        let mut output = Vec::new();
        write_text(&mut output, HELP).expect("A vector takes every write.");
        assert_eq!(output, HELP.as_bytes());
    }

    #[test]
    fn write_text_returns_an_error_when_the_write_fails() {
        let error = write_text(&mut FailsAtWrite(io::ErrorKind::StorageFull), HELP)
            .expect_err("A full disk is a fault.");
        assert!(
            error.to_string().contains("cannot write"),
            "The message is wrong. {error}"
        );
    }

    #[test]
    fn write_text_returns_an_error_when_only_the_flush_fails() {
        assert!(
            write_text(&mut FailsAtFlush(io::ErrorKind::StorageFull), HELP).is_err(),
            "A flush that fails is a fault."
        );
    }

    #[test]
    fn write_text_returns_ok_for_a_closed_pipe() {
        assert!(
            write_text(&mut FailsAtWrite(io::ErrorKind::BrokenPipe), HELP).is_ok(),
            "A reader that closed the pipe is not a fault of the write."
        );
        assert!(
            write_text(&mut FailsAtFlush(io::ErrorKind::BrokenPipe), HELP).is_ok(),
            "A reader that closed the pipe is not a fault of the flush."
        );
    }

    #[test]
    fn a_file_that_is_not_there_returns_an_error_that_names_it() {
        let error = load_dashboard(
            Program::Thunderbox,
            Some(PathBuf::from("/no/such/board.toml")),
        )
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("board.toml"),
            "The message is wrong. {error}"
        );
    }

    /// Returns the facts of a wake with no change, and a borrowed copy of the
    /// variables.
    fn facts(variables: &Variables) -> Facts<'_> {
        Facts {
            snapshots: 1,
            size: Size::new(110, 32),
            events: 0,
            rows: RowFacts::new(variables, false, None),
            bar: BarFacts::new(&TimeRange::default(), BAR_NOW, UTC),
        }
    }

    /// Returns `true` when a wake that reads `now` draws a frame after a frame
    /// that read `last`.
    fn draws(last: &Facts<'_>, now: &Facts<'_>) -> bool {
        must_draw(Some(last), now)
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
        let variables = one_variable("job");
        let last = facts(&variables).into_owned();
        assert!(
            !draws(&last, &facts(&variables)),
            "A wake with the same facts must draw no frame."
        );
    }

    #[test]
    fn a_new_snapshot_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.snapshots += 1;
        assert!(draws(&last, &now), "A new snapshot must draw a frame.");
    }

    #[test]
    fn a_new_size_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.size = Size::new(111, 32);
        assert!(draws(&last, &now), "A new width must draw a frame.");
        now.size = Size::new(110, 31);
        assert!(draws(&last, &now), "A new height must draw a frame.");
    }

    /// Returns the events of one wake that the queue `events` gives to
    /// [`read_wake`], and the count of the calls to `poll`.
    fn wake_of(events: Vec<Event>) -> (Vec<Event>, usize) {
        let queue = std::cell::RefCell::new(std::collections::VecDeque::from(events));
        let polls = std::cell::Cell::new(0);
        let read = read_wake(
            Duration::from_millis(100),
            |_| {
                polls.set(polls.get() + 1);
                Ok(!queue.borrow().is_empty())
            },
            || {
                Ok(queue
                    .borrow_mut()
                    .pop_front()
                    .expect("The poll said that an event waits."))
            },
        )
        .expect("The queue returns no error.");
        (read, polls.get())
    }

    #[test]
    fn a_resize_event_gives_a_new_frame_with_the_new_size() {
        let variables = Variables::default();
        let last = facts(&variables);
        let (events, _) = wake_of(vec![Event::Resize(120, 40)]);
        let mut now = last.clone();
        now.size = size_after(last.size, &events);
        assert_eq!(
            now.size,
            Size::new(120, 40),
            "The next wake must take the size of the event."
        );
        assert!(
            draws(&last, &now),
            "A resize event must draw a frame at once."
        );
    }

    #[test]
    fn the_last_resize_event_of_a_burst_gives_the_size() {
        let (events, polls) = wake_of(vec![
            Event::Resize(100, 30),
            press(KeyCode::Tab),
            Event::Resize(90, 20),
        ]);
        assert_eq!(polls, 4, "One wake must read the whole burst.");
        assert_eq!(
            size_after(Size::new(110, 32), &events),
            Size::new(90, 20),
            "The last resize event holds the newest size."
        );
    }

    #[test]
    fn a_wake_with_no_resize_event_keeps_the_size_and_draws_no_frame() {
        let variables = Variables::default();
        let last = facts(&variables).into_owned();
        let (events, polls) = wake_of(Vec::new());
        assert_eq!(polls, 1, "An empty queue must cost one poll.");
        let mut now = facts(&variables);
        now.size = size_after(last.size, &events);
        assert!(
            !draws(&last, &now),
            "A wake with no event must draw no frame."
        );
        let (events, _) = wake_of(vec![press(KeyCode::Tab), Event::FocusGained]);
        assert_eq!(
            size_after(last.size, &events),
            last.size,
            "A wake with no resize event must keep the size that it knows."
        );
    }

    #[test]
    fn the_loop_starts_the_reader_of_the_events_before_it_reads_the_size() {
        let calls = std::cell::RefCell::new(Vec::new());
        let size = first_size(
            |wait| {
                calls.borrow_mut().push(format!("poll {wait:?}"));
                Ok(true)
            },
            || {
                calls.borrow_mut().push("read".to_owned());
                Ok(Size::new(80, 24))
            },
        )
        .expect("The functions return no error.");
        assert_eq!(size, Size::new(80, 24), "The size must come from the read.");
        assert_eq!(
            calls.into_inner(),
            ["poll 0ns", "read"],
            "The poll must come first and wait for no time, so no resize is lost."
        );
    }

    #[test]
    fn an_applied_event_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.events += 1;
        assert!(draws(&last, &now), "An applied event must draw a frame.");
    }

    #[test]
    fn a_change_of_the_variables_draws_a_frame() {
        let variables = one_variable("job");
        let ahead = variable_key(translate(KeyCode::Char(']')), &variables)
            .expect("The key must change the selection.");
        let last = facts(&variables);
        let now = facts(&ahead);
        assert!(
            draws(&last, &now),
            "A new value of a variable must draw a frame."
        );
    }

    #[test]
    fn an_error_of_a_variable_draws_a_frame() {
        let variables = one_variable("job");
        let last = facts(&variables);
        let mut now = last.clone();
        now.rows.variable_error = Some("The variable \"job\" has no choice.".to_string());
        assert!(
            draws(&last, &now),
            "An error of a variable must draw a frame."
        );
    }

    #[test]
    fn a_set_of_queries_that_starts_or_stops_to_wait_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut waits = last.clone();
        waits.rows.waits = true;
        assert!(
            draws(&last, &waits),
            "A set of queries that starts to wait must draw a frame."
        );
        assert!(
            draws(&waits, &last),
            "A set of queries that stops to wait must draw a frame."
        );
    }

    #[test]
    fn a_new_age_text_draws_a_frame() {
        let variables = Variables::default();
        let at = |age: Option<Duration>| Facts {
            rows: RowFacts::new(&variables, false, age),
            ..facts(&variables)
        };
        assert!(
            draws(&at(None), &at(Some(OLD_NUMBERS))),
            "The numbers that reach the old age must draw a frame."
        );
        assert!(
            draws(
                &at(Some(Duration::from_millis(5_900))),
                &at(Some(Duration::from_millis(6_000)))
            ),
            "A new count of seconds must draw a frame."
        );
    }

    /// The age grows on each wake. The status row shows the whole seconds
    /// once the numbers are old, and it shows nothing before that. A frame
    /// that stored the raw age would differ on each wake.
    #[test]
    fn an_age_that_grows_but_keeps_the_same_text_draws_no_frame() {
        let variables = Variables::default();
        let at = |age: Option<Duration>| Facts {
            rows: RowFacts::new(&variables, false, age),
            ..facts(&variables)
        };
        assert!(
            !draws(
                &at(Some(Duration::from_millis(5_100))),
                &at(Some(Duration::from_millis(5_900)))
            ),
            "An age with the same seconds must draw no frame."
        );
        assert!(
            !draws(
                &at(Some(Duration::from_millis(100))),
                &at(Some(Duration::from_millis(4_900)))
            ),
            "The status row shows no age before the numbers are old."
        );
    }

    #[test]
    fn the_status_row_shows_the_seconds_that_the_decision_compares() {
        let text = status_text(
            0,
            0,
            None,
            Some(Duration::from_millis(7_900)),
            false,
            None,
            120,
        );
        assert!(
            text.contains("The numbers are 7 seconds old."),
            "The row must show the whole seconds of the age. Text: {text}"
        );
        assert_eq!(old_seconds(Some(Duration::from_millis(7_900))), Some(7));
    }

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

    /// Returns the text of a dashboard that holds four stat panels and no
    /// refresh.
    fn four_panels() -> String {
        let mut text = "title = \"burst\"\n[source.test]\nkind = \"testdata\"\n".to_string();
        for index in 0..4 {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{index}\"\nkind = \"stat\"\n\
                 grid = {{ x = {}, y = 0, w = 6, h = 4 }}\n\
                 [[panel.target]]\nsource = \"test\"\nexpr = \"ramp\"\n",
                index * 6
            ));
        }
        text
    }

    /// Returns the text of a dashboard that holds one row panel and three stat
    /// panels below it.
    fn one_row_of_three() -> String {
        let mut text = "title = \"fold\"\n[source.test]\nkind = \"testdata\"\n\
                        [[panel]]\ntitle = \"row\"\nkind = \"row\"\n\
                        grid = { x = 0, y = 0, w = 24, h = 1 }\n"
            .to_string();
        for index in 0..3 {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{index}\"\nkind = \"stat\"\n\
                 grid = {{ x = {}, y = 1, w = 8, h = 4 }}\n\
                 [[panel.target]]\nsource = \"test\"\nexpr = \"ramp\"\n",
                index * 8
            ));
        }
        text
    }

    fn press(code: KeyCode) -> Event {
        Event::Key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    /// Returns a function that hands out the events of `queue` one at a time,
    /// as the queue of the terminal does.
    fn queue_of(events: Vec<Event>) -> impl FnMut(Duration) -> io::Result<Option<Event>> {
        let mut queue = std::collections::VecDeque::from(events);
        move |_| Ok(queue.pop_front())
    }

    #[test]
    fn a_burst_of_three_tab_keys_moves_the_selection_three_panels_and_draws_one_frame() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let events = read_burst(WAKE, queue_of(vec![press(KeyCode::Tab); 3]))
            .expect("The queue must not fail.");
        assert_eq!(
            events.len(),
            3,
            "One wake must read the whole burst, and not one key."
        );
        let outcome = apply_events(events, &mut dash, &mut view, &mut Dialog::Closed);
        assert_eq!(outcome, Outcome::Applied(3));
        assert_eq!(
            view.selected(),
            3,
            "Three keys Tab must move the selection three panels."
        );

        // The burst is one wake, so it makes one decision. That decision draws
        // one frame.
        let variables = Variables::default();
        let last = facts(&variables).into_owned();
        let mut now = facts(&variables);
        now.events += 3;
        assert!(draws(&last, &now), "The burst must draw a frame.");
        let drawn = now.into_owned();
        let mut next_wake = facts(&variables);
        next_wake.events += 3;
        assert!(
            !draws(&drawn, &next_wake),
            "The next wake must draw no second frame for the same burst."
        );
    }

    /// The loop asks the runtime for its wait. The wait is the smaller of one
    /// wake and the time until the next refresh.
    #[test]
    fn the_wait_of_the_loop_is_the_smaller_of_one_wake_and_the_time_until_a_refresh() {
        let ms = Duration::from_millis;
        assert_eq!(wait_of(None), WAKE, "No interval gives one wake.");
        assert_eq!(wait_of(Some(ms(1_000))), WAKE);
        assert_eq!(wait_of(Some(ms(100))), ms(100));
        assert_eq!(
            wait_of(Some(ms(37))),
            ms(37),
            "A refresh that is due sooner than a wake must end the wait."
        );
    }

    /// A wait of zero for ever makes the loop spin.
    #[test]
    fn the_wait_of_the_loop_is_never_zero() {
        for millis in 0..=150 {
            let wait = wait_of(Some(Duration::from_millis(millis)));
            assert!(
                wait > Duration::ZERO,
                "The wait must stay above zero for a time of {millis} milliseconds."
            );
        }
        assert!(wait_of(Some(Duration::ZERO)) > Duration::ZERO);
        assert!(wait_of(None) > Duration::ZERO);
    }

    /// A refresh that is due now starts at the call of `tick` that follows the
    /// draw. The screen waits for the answer of that refresh.
    #[test]
    fn the_screen_waits_for_the_answer_of_a_refresh_that_is_due_now() {
        assert_eq!(
            answer_age(false, None, Some(Duration::ZERO)),
            Some(Duration::ZERO),
            "A refresh that is due now must count as a set of queries of the age zero."
        );
    }

    #[test]
    fn the_screen_waits_for_the_answer_of_the_set_of_queries_that_runs() {
        let ms = Duration::from_millis;
        assert_eq!(answer_age(true, Some(ms(30)), None), Some(ms(30)));
        assert_eq!(
            answer_age(true, Some(ms(5_000)), None),
            Some(ms(5_000)),
            "The function must give the age of an old set. The hold compares the age."
        );
    }

    /// A set of queries can end after the loop read the snapshot. The answer
    /// then waits in the channel, and the next wake reads it.
    #[test]
    fn an_answer_that_arrived_after_the_loop_read_the_snapshot_is_near() {
        assert_eq!(
            answer_age(true, None, Some(Duration::from_millis(900))),
            Some(Duration::ZERO),
            "The snapshot reports a set and the runtime reports none, so the answer has arrived."
        );
    }

    #[test]
    fn the_screen_waits_for_no_answer_while_no_set_of_queries_runs_and_none_is_due() {
        let ms = Duration::from_millis;
        assert_eq!(answer_age(false, None, Some(ms(1))), None);
        assert_eq!(answer_age(false, None, Some(ms(900))), None);
        assert_eq!(
            answer_age(false, None, None),
            None,
            "A dashboard with no interval waits for no answer."
        );
    }

    /// Returns the facts of the wake that follows `last` one second later,
    /// with no other change.
    fn one_second_later<'a>(last: &Facts<'a>) -> Facts<'a> {
        let mut now = last.clone();
        now.bar = BarFacts::new(&TimeRange::default(), BAR_NOW + 1_000, UTC);
        now
    }

    #[test]
    fn the_frame_of_a_new_second_waits_for_the_answer_of_a_young_set_of_queries() {
        let variables = Variables::default();
        let last = facts(&variables);
        let now = one_second_later(&last);
        assert!(draws(&last, &now), "The new second asks for a frame.");
        for millis in [0, 1, 50, 99] {
            assert!(
                holds_frame(Some(&last), &now, Some(Duration::from_millis(millis))),
                "The frame must wait for the answer of a set with an age of {millis} milliseconds."
            );
        }
    }

    #[test]
    fn the_frame_of_a_new_snapshot_waits_for_the_answer_of_a_young_set_of_queries() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.snapshots += 1;
        assert!(
            holds_frame(Some(&last), &now, Some(Duration::from_millis(2))),
            "The snapshot that reports the start of a set must wait for the answer of that set."
        );
    }

    #[test]
    fn a_frame_waits_no_longer_than_the_hold() {
        let variables = Variables::default();
        let last = facts(&variables);
        let now = one_second_later(&last);
        assert!(
            !holds_frame(Some(&last), &now, Some(Duration::from_millis(100))),
            "A set of queries with an age of 100 milliseconds must hold no frame."
        );
        assert!(!holds_frame(
            Some(&last),
            &now,
            Some(Duration::from_secs(5))
        ));
    }

    #[test]
    fn a_frame_does_not_wait_while_no_answer_is_near() {
        let variables = Variables::default();
        let last = facts(&variables);
        let now = one_second_later(&last);
        assert!(
            !holds_frame(Some(&last), &now, None),
            "The clock must draw its frame at once while no set of queries runs."
        );
    }

    #[test]
    fn the_frame_of_a_key_and_the_frame_of_a_new_size_do_not_wait() {
        let variables = Variables::default();
        let last = facts(&variables);
        let young = Some(Duration::from_millis(2));
        let mut key = one_second_later(&last);
        key.events += 1;
        assert!(
            !holds_frame(Some(&last), &key, young),
            "A key must reach the screen at once, also while an answer is near."
        );
        let mut size = one_second_later(&last);
        size.size = Size::new(111, 32);
        assert!(
            !holds_frame(Some(&last), &size, young),
            "A new size must reach the screen at once, also while an answer is near."
        );
    }

    #[test]
    fn the_first_frame_does_not_wait() {
        let variables = Variables::default();
        assert!(
            !holds_frame(None, &facts(&variables), Some(Duration::ZERO)),
            "No frame exists yet, so the loop must draw one at once."
        );
    }

    /// The loop waits for a time equal to the age of a young set of queries.
    #[test]
    fn the_loop_wakes_soon_while_a_young_set_of_queries_runs() {
        let ms = Duration::from_millis;
        for held in [false, true] {
            assert_eq!(hold_wait(Some(Duration::ZERO), held), Some(SHORTEST_WAIT));
            assert_eq!(hold_wait(Some(ms(8)), held), Some(ms(8)));
            assert_eq!(hold_wait(Some(ms(50)), held), Some(ms(50)));
            assert_eq!(
                hold_wait(Some(ms(60)), held),
                Some(ms(40)),
                "The wait must end at the end of the hold."
            );
        }
    }

    #[test]
    fn the_loop_wakes_at_once_for_a_frame_that_it_held_when_no_young_set_runs() {
        assert_eq!(
            hold_wait(None, true),
            Some(SHORTEST_WAIT),
            "The answer has arrived, so the next wake must come at once."
        );
        assert_eq!(
            hold_wait(Some(FRAME_HOLD), true),
            Some(SHORTEST_WAIT),
            "The hold has ended, so the next wake must come at once."
        );
    }

    #[test]
    fn the_hold_leaves_the_wait_alone_when_no_frame_waits_and_no_young_set_runs() {
        assert_eq!(hold_wait(None, false), None);
        assert_eq!(hold_wait(Some(FRAME_HOLD), false), None);
        assert_eq!(hold_wait(Some(Duration::from_secs(5)), false), None);
    }

    /// A wait of zero makes the loop spin. A wait that passes the end of the
    /// hold makes the frame late.
    #[test]
    fn the_wait_of_a_hold_is_never_zero_and_never_passes_the_end_of_the_hold() {
        for micros in (0..100_000).step_by(250) {
            let age = Duration::from_micros(micros);
            let wait = hold_wait(Some(age), false).expect("A young set must give a wait.");
            assert!(
                wait >= SHORTEST_WAIT,
                "The wait at the age {age:?} is {wait:?}."
            );
            assert!(
                age + wait <= FRAME_HOLD.max(age + SHORTEST_WAIT),
                "The wait {wait:?} at the age {age:?} passes the end of the hold."
            );
        }
    }

    /// The loop passes the wait that it chose to the first call of the
    /// terminal.
    #[test]
    fn the_first_call_of_the_terminal_waits_for_the_time_that_the_loop_chose() {
        let mut waits = Vec::new();
        read_burst(Duration::from_millis(37), |wait| {
            waits.push(wait);
            Ok(None)
        })
        .expect("The queue must not fail.");
        assert_eq!(waits, vec![Duration::from_millis(37)]);
    }

    #[test]
    fn the_loop_reads_an_empty_queue_after_one_wait_of_the_wake() {
        let mut waits = Vec::new();
        let events = read_burst(WAKE, |wait| {
            waits.push(wait);
            Ok(None)
        })
        .expect("The queue must not fail.");
        assert!(events.is_empty());
        assert_eq!(waits, vec![WAKE], "The loop must wait one wake, no more.");
    }

    #[test]
    fn the_loop_waits_for_the_first_event_and_reads_the_rest_with_no_wait() {
        let mut queue = std::collections::VecDeque::from(vec![press(KeyCode::Tab); 3]);
        let mut waits = Vec::new();
        let events = read_burst(WAKE, |wait| {
            waits.push(wait);
            Ok(queue.pop_front())
        })
        .expect("The queue must not fail.");
        assert_eq!(events.len(), 3);
        assert_eq!(
            waits,
            vec![WAKE, Duration::ZERO, Duration::ZERO, Duration::ZERO],
            "Only the first call waits."
        );
    }

    /// The loop reads its events through `read_wake`. One call must return the
    /// whole burst that the terminal holds, and it must wait only for the
    /// first event.
    #[test]
    fn one_wake_of_the_loop_reads_a_burst_of_three_keys() {
        let queued = std::cell::Cell::new(3_u32);
        let mut waits = Vec::new();
        let events = read_wake(
            WAKE,
            |wait| {
                waits.push(wait);
                Ok(queued.get() > 0)
            },
            || {
                queued.set(queued.get() - 1);
                Ok(press(KeyCode::Tab))
            },
        )
        .expect("The terminal must not fail.");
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

    /// The key `q` opens the dialog, and the key `y` confirms it. One burst
    /// can hold both keys, and the loop then stops before the next key.
    #[test]
    fn a_burst_that_holds_q_and_y_stops_the_loop_at_once() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        let events = vec![
            press(KeyCode::Tab),
            press(KeyCode::Char('q')),
            press(KeyCode::Char('y')),
            press(KeyCode::Tab),
        ];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut dialog),
            Outcome::Stop
        );
        assert_eq!(view.selected(), 1, "The key after y must reach no panel.");
    }

    #[test]
    fn the_key_control_c_stops_the_loop_inside_a_burst() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        let events = vec![press(KeyCode::Tab), control_c(), press(KeyCode::Tab)];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut dialog),
            Outcome::Stop
        );
        assert_eq!(view.selected(), 1);
    }

    /// The key `Esc` in the dashboard opens the dialog, and the dialog takes
    /// each key after it. The key `Tab` after `Esc` therefore moves nothing.
    #[test]
    fn the_key_esc_opens_the_dialog_inside_a_burst_and_the_key_after_it_moves_nothing() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        let events = vec![
            press(KeyCode::Tab),
            press(KeyCode::Esc),
            press(KeyCode::Tab),
        ];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut dialog),
            Outcome::Applied(3),
            "The key Esc in the dashboard must not stop the program."
        );
        assert_eq!(dialog, Dialog::Open, "The key Esc must open the dialog.");
        assert_eq!(view.selected(), 1, "The dialog must take the key Tab.");
    }

    /// Returns the key `Ctrl+C`, as a terminal in raw mode reports it.
    fn control_c() -> Event {
        Event::Key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL))
    }

    /// Waits until the runtime holds no set of queries that runs, so a later
    /// change of the snapshot comes from a key alone. The wait ends after 10
    /// seconds at most, because another program can load the machine.
    fn settle(async_runtime: &tokio::runtime::Runtime, dash: &DashboardRuntime) {
        let start = std::time::Instant::now();
        while dash.snapshot().is_refreshing() && start.elapsed() < Duration::from_secs(10) {
            async_runtime.block_on(async { tokio::time::sleep(Duration::from_millis(50)).await });
        }
    }

    /// The key `q` opens the dialog of ADR 0156 in `docs/contributor/adr`, and
    /// the program still runs.
    #[test]
    fn the_key_q_opens_the_dialog_and_the_program_still_runs() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        assert_eq!(
            apply_events(
                vec![press(KeyCode::Char('q'))],
                &mut dash,
                &mut view,
                &mut dialog
            ),
            Outcome::Applied(1),
            "The key q must not stop the program."
        );
        assert_eq!(dialog, Dialog::Open, "The key q must open the dialog.");
    }

    #[test]
    fn the_key_esc_in_the_dashboard_opens_the_dialog_and_the_program_still_runs() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        assert_eq!(
            apply_events(vec![press(KeyCode::Esc)], &mut dash, &mut view, &mut dialog),
            Outcome::Applied(1),
            "The key Esc must not stop the program."
        );
        assert_eq!(dialog, Dialog::Open, "The key Esc must open the dialog.");
    }

    /// Each key that opens the dialog, and each key that confirms it. The
    /// program stops with the code 0 after such a key, because the loop
    /// returns 0 for a key.
    #[test]
    fn the_keys_y_enter_and_q_in_the_dialog_stop_the_program() {
        for opener in [KeyCode::Char('q'), KeyCode::Esc] {
            for confirm in [KeyCode::Char('y'), KeyCode::Enter, KeyCode::Char('q')] {
                let (_async_runtime, mut dash) = runtime_of(&four_panels());
                let mut view = DashboardView::new();
                let mut dialog = Dialog::Closed;
                assert_eq!(
                    apply_events(vec![press(opener)], &mut dash, &mut view, &mut dialog),
                    Outcome::Applied(1)
                );
                assert_eq!(
                    apply_events(vec![press(confirm)], &mut dash, &mut view, &mut dialog),
                    Outcome::Stop,
                    "The key {confirm:?} after the key {opener:?} must stop the program."
                );
            }
        }
    }

    /// The keys `n` and `Esc` close the dialog. The selection, the full
    /// screen, the time range, the marker, and the value of the variable then
    /// stay as they were before the dialog. The test reads the dashboard and
    /// the full screen.
    #[test]
    fn the_keys_n_and_esc_close_the_dialog_and_the_state_before_returns() {
        for close in [KeyCode::Char('n'), KeyCode::Esc] {
            for full_screen in [false, true] {
                let (_async_runtime, mut dash) = runtime_of(&four_panels_and_a_variable());
                let mut view = DashboardView::new();
                let mut dialog = Dialog::Closed;
                let mut keys = vec![
                    press(KeyCode::Tab),
                    press(KeyCode::Char('-')),
                    press(KeyCode::Char('m')),
                    press(KeyCode::Char(']')),
                ];
                if full_screen {
                    keys.push(press(KeyCode::Char('z')));
                }
                apply_events(keys, &mut dash, &mut view, &mut dialog);
                let before = (
                    view.selected(),
                    dash.full_screen(),
                    dash.time_range().clone(),
                    view.marker(),
                    dash.variables().values(),
                );
                assert_eq!(
                    apply_events(
                        vec![press(KeyCode::Char('q')), press(close)],
                        &mut dash,
                        &mut view,
                        &mut dialog
                    ),
                    Outcome::Applied(2),
                    "The key {close:?} must not stop the program."
                );
                assert_eq!(
                    dialog,
                    Dialog::Closed,
                    "The key {close:?} must close the dialog."
                );
                let after = (
                    view.selected(),
                    dash.full_screen(),
                    dash.time_range().clone(),
                    view.marker(),
                    dash.variables().values(),
                );
                assert_eq!(
                    after, before,
                    "The state before the dialog must return. The full screen is {full_screen}."
                );
            }
        }
    }

    /// Every key that does work in the dashboard does nothing while the
    /// dialog shows. The test reads each part of the state. It also reads the
    /// receiver of the snapshots, because the key `r` and the key `Enter`
    /// each change the snapshot.
    #[test]
    fn every_other_key_does_nothing_while_the_dialog_shows() {
        let mut text = one_row_of_three();
        text.push_str("[[variable]]\nname = \"job\"\noptions = [\"web\", \"db\"]\n");
        let (async_runtime, mut dash) = runtime_of(&text);
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        settle(&async_runtime, &dash);
        let mut snapshots = dash.subscribe();
        let _ = snapshots.borrow_and_update();
        apply_events(
            vec![press(KeyCode::Char('q'))],
            &mut dash,
            &mut view,
            &mut dialog,
        );
        assert_eq!(dialog, Dialog::Open);
        let before = (
            view.selected(),
            dash.full_screen(),
            dash.time_range().clone(),
            view.marker(),
            dash.variables().values(),
            dash.collapsed_rows().contains(0),
        );
        let mut keys: Vec<Event> = "zmr-+=0fv[] xYNc"
            .chars()
            .map(|c| press(KeyCode::Char(c)))
            .collect();
        keys.extend(
            [
                KeyCode::Tab,
                KeyCode::BackTab,
                KeyCode::Left,
                KeyCode::Right,
                KeyCode::Enter,
            ]
            .map(press),
        );
        let count = u64::try_from(keys.len()).expect("The count fits.");
        // The key Enter confirms the dialog, so the test sends it last and
        // reads it alone.
        let enter = keys.pop().expect("The list holds the key Enter.");
        assert_eq!(
            apply_events(keys, &mut dash, &mut view, &mut dialog),
            Outcome::Applied(count - 1),
            "No other key may stop the program."
        );
        assert_eq!(dialog, Dialog::Open, "No other key may close the dialog.");
        let after = (
            view.selected(),
            dash.full_screen(),
            dash.time_range().clone(),
            view.marker(),
            dash.variables().values(),
            dash.collapsed_rows().contains(0),
        );
        assert_eq!(after, before, "No other key may change the state.");
        assert!(
            !snapshots.has_changed().unwrap_or(true),
            "No other key may start a set of queries or collapse a row panel."
        );
        assert_eq!(
            apply_events(vec![enter], &mut dash, &mut view, &mut dialog),
            Outcome::Stop,
            "The key Enter confirms the dialog. It must not collapse the row panel."
        );
        assert!(!dash.collapsed_rows().contains(0));
    }

    /// The key `Esc` on the full screen shows every panel again, as ADR 0139
    /// states. It opens no dialog.
    #[test]
    fn the_key_esc_on_the_full_screen_shows_every_panel_and_opens_no_dialog() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        apply_events(
            vec![press(KeyCode::Char('z')), press(KeyCode::Esc)],
            &mut dash,
            &mut view,
            &mut dialog,
        );
        assert_eq!(
            dash.full_screen(),
            None,
            "The key Esc must show every panel."
        );
        assert_eq!(dialog, Dialog::Closed, "The key Esc must open no dialog.");
    }

    #[test]
    fn the_key_q_on_the_full_screen_opens_the_dialog_and_the_panel_stays() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        assert_eq!(
            apply_events(
                vec![press(KeyCode::Char('z')), press(KeyCode::Char('q'))],
                &mut dash,
                &mut view,
                &mut dialog
            ),
            Outcome::Applied(2),
            "The key q on the full screen must not stop the program."
        );
        assert_eq!(dialog, Dialog::Open, "The key q must open the dialog.");
        assert_eq!(dash.full_screen(), Some(0), "The full screen must stay.");
    }

    /// The key `Ctrl+C` stops the program at once in the dashboard, on the
    /// full screen, and in the dialog of each of the two states.
    #[test]
    fn the_key_control_c_stops_the_program_at_once_in_each_state() {
        for (name, before) in [
            ("the dashboard", vec![]),
            ("the full screen", vec![KeyCode::Char('z')]),
            ("the dialog of the dashboard", vec![KeyCode::Char('q')]),
            (
                "the dialog of the full screen",
                vec![KeyCode::Char('z'), KeyCode::Char('q')],
            ),
        ] {
            let (_async_runtime, mut dash) = runtime_of(&four_panels());
            let mut view = DashboardView::new();
            let mut dialog = Dialog::Closed;
            let count = before.len();
            assert_eq!(
                apply_events(
                    before.into_iter().map(press),
                    &mut dash,
                    &mut view,
                    &mut dialog
                ),
                Outcome::Applied(u64::try_from(count).expect("The count fits."))
            );
            assert_eq!(
                apply_events(vec![control_c()], &mut dash, &mut view, &mut dialog),
                Outcome::Stop,
                "The key Ctrl+C must stop the program in {name}."
            );
        }
    }

    #[test]
    fn a_key_that_is_not_a_press_applies_nothing() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut release = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        let outcome = apply_events(
            vec![Event::Key(release)],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_eq!(outcome, Outcome::Applied(0));
        assert_eq!(view.selected(), 0);
    }

    /// The key `Enter` collapses a row panel, and the key `Tab` after it must
    /// skip the three panels that the row panel hides. The loop must read the
    /// snapshot again after the first key to skip them.
    #[test]
    fn a_tab_after_an_enter_in_one_burst_skips_the_panels_that_the_enter_hid() {
        let (_async_runtime, mut dash) = runtime_of(&one_row_of_three());
        let mut view = DashboardView::new();
        let events = vec![press(KeyCode::Enter), press(KeyCode::Tab)];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut Dialog::Closed),
            Outcome::Applied(2)
        );
        assert!(
            dash.collapsed_rows().contains(0),
            "The key Enter must collapse the row panel."
        );
        assert_eq!(
            view.selected(),
            0,
            "The key Tab must skip the hidden panels and select the row panel again."
        );
    }

    /// `DashboardRuntime::toggle_row` edits the snapshot in place while no
    /// other owner holds its `Arc`. The address of the `Arc` stays the same,
    /// so a comparison of the addresses would miss the collapse. The receiver
    /// of `DashboardRuntime::subscribe` reports it, and the loop reads that
    /// receiver.
    #[test]
    fn a_collapse_keeps_the_address_of_the_snapshot_and_the_receiver_reports_it() {
        let (async_runtime, mut dash) = runtime_of(&one_row_of_three());
        async_runtime.block_on(async { tokio::time::sleep(Duration::from_millis(300)).await });
        let mut snapshots = dash.subscribe();
        let _ = snapshots.borrow_and_update();
        let before = std::sync::Arc::as_ptr(&dash.snapshot());
        dash.toggle_row(0);
        let after = std::sync::Arc::as_ptr(&dash.snapshot());
        assert!(dash.collapsed_rows().contains(0));
        assert_eq!(before, after, "The collapse edits the snapshot in place.");
        assert!(
            snapshots.has_changed().unwrap_or(false),
            "The receiver must report the collapse."
        );
    }

    /// Returns the text of a dashboard of four stat panels and one variable.
    fn four_panels_and_a_variable() -> String {
        let mut text = four_panels();
        text.push_str("[[variable]]\nname = \"job\"\noptions = [\"web\", \"db\"]\n");
        text
    }

    /// Returns the text of a dashboard of two rows of two stat panels.
    fn two_rows_of_two() -> String {
        let mut text = "title = \"rows\"\n[source.test]\nkind = \"testdata\"\n".to_string();
        for index in 0..4 {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{index}\"\nkind = \"stat\"\n\
                 grid = {{ x = {}, y = {}, w = 12, h = 4 }}\n\
                 [[panel.target]]\nsource = \"test\"\nexpr = \"ramp\"\n",
                (index % 2) * 12,
                (index / 2) * 4
            ));
        }
        text
    }

    /// The key `z` shows the selected panel on the whole area. The key `Esc`
    /// then shows every panel again, and the program still runs. The key `Esc`
    /// in the dashboard then opens the dialog of ADR 0156 in
    /// `docs/contributor/adr`, and the program still runs.
    #[test]
    fn the_key_z_shows_the_selected_panel_and_esc_returns_and_a_second_esc_opens_the_dialog() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let mut dialog = Dialog::Closed;
        let events = vec![press(KeyCode::Tab), press(KeyCode::Char('z'))];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut dialog),
            Outcome::Applied(2)
        );
        assert_eq!(
            dash.full_screen(),
            Some(1),
            "The key z must show the panel 1."
        );
        assert_eq!(
            apply_events(vec![press(KeyCode::Esc)], &mut dash, &mut view, &mut dialog),
            Outcome::Applied(1),
            "The key Esc on the full screen must not stop the program."
        );
        assert_eq!(
            dash.full_screen(),
            None,
            "The key Esc must show every panel."
        );
        assert_eq!(dialog, Dialog::Closed, "The first Esc must open no dialog.");
        assert_eq!(
            apply_events(vec![press(KeyCode::Esc)], &mut dash, &mut view, &mut dialog),
            Outcome::Applied(1),
            "The key Esc in the dashboard must not stop the program."
        );
        assert_eq!(
            dialog,
            Dialog::Open,
            "The key Esc in the dashboard must open the dialog."
        );
    }

    #[test]
    fn the_key_z_on_the_full_screen_shows_every_panel_again() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let events = vec![press(KeyCode::Char('z')), press(KeyCode::Char('z'))];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut Dialog::Closed),
            Outcome::Applied(2)
        );
        assert_eq!(dash.full_screen(), None);
    }

    /// On the full screen, the key `q` opens the dialog and the key `Ctrl+C`
    /// stops the program. The key `Tab` after each of them moves nothing: the
    /// dialog takes it, or the loop stopped before it.
    #[test]
    fn the_key_q_opens_the_dialog_and_control_c_stops_the_program_on_the_full_screen() {
        for (key, outcome, open) in [
            (press(KeyCode::Char('q')), Outcome::Applied(3), Dialog::Open),
            (control_c(), Outcome::Stop, Dialog::Closed),
        ] {
            let (_async_runtime, mut dash) = runtime_of(&four_panels());
            let mut view = DashboardView::new();
            let mut dialog = Dialog::Closed;
            let events = vec![press(KeyCode::Char('z')), key, press(KeyCode::Tab)];
            assert_eq!(
                apply_events(events, &mut dash, &mut view, &mut dialog),
                outcome
            );
            assert_eq!(dialog, open);
            assert_eq!(
                dash.full_screen(),
                Some(0),
                "The key z came before the other key."
            );
            assert_eq!(
                view.selected(),
                0,
                "The key Tab after the other key must reach nothing."
            );
        }
    }

    /// The key `z` does nothing for a row panel. On the full screen, the key
    /// `Tab` shows the next panel, it skips the row panel, and the selection
    /// follows it. The key `Esc` leaves the selection on the last panel that
    /// the screen showed.
    #[test]
    fn tab_on_the_full_screen_shows_the_next_panel_and_the_selection_follows_it() {
        let (_async_runtime, mut dash) = runtime_of(&one_row_of_three());
        let mut view = DashboardView::new();
        assert_eq!(
            apply_events(
                vec![press(KeyCode::Char('z'))],
                &mut dash,
                &mut view,
                &mut Dialog::Closed
            ),
            Outcome::Applied(1)
        );
        assert_eq!(
            dash.full_screen(),
            None,
            "A row panel cannot fill the area."
        );

        let events = vec![
            press(KeyCode::Tab),
            press(KeyCode::Char('z')),
            press(KeyCode::Tab),
            press(KeyCode::Tab),
        ];
        apply_events(events, &mut dash, &mut view, &mut Dialog::Closed);
        assert_eq!(dash.full_screen(), Some(3));
        assert_eq!(view.selected(), 3);
        apply_events(
            vec![press(KeyCode::Tab)],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_eq!(
            dash.full_screen(),
            Some(1),
            "The key Tab must skip the row panel."
        );
        assert_eq!(view.selected(), 1);
        apply_events(
            vec![press(KeyCode::BackTab)],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_eq!(
            dash.full_screen(),
            Some(3),
            "The key BackTab must skip it too."
        );
        apply_events(
            vec![press(KeyCode::Esc)],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_eq!(dash.full_screen(), None);
        assert_eq!(
            view.selected(),
            3,
            "The selection must stay on the last panel."
        );
    }

    /// One burst of three keys is one wake, and it draws one frame. ADR 0094
    /// in `docs/contributor/adr` states the rule.
    #[test]
    fn a_burst_of_z_and_two_tab_keys_shows_the_third_panel_in_one_frame() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let events = read_burst(
            WAKE,
            queue_of(vec![
                press(KeyCode::Char('z')),
                press(KeyCode::Tab),
                press(KeyCode::Tab),
            ]),
        )
        .expect("The queue must not fail.");
        assert_eq!(events.len(), 3, "One wake must read the whole burst.");
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut Dialog::Closed),
            Outcome::Applied(3)
        );
        assert_eq!(dash.full_screen(), Some(2));
        assert_eq!(view.selected(), 2);

        let variables = Variables::default();
        let last = facts(&variables).into_owned();
        let mut now = facts(&variables);
        now.events += 3;
        assert!(draws(&last, &now), "The burst must draw a frame.");
        let drawn = now.into_owned();
        let mut next_wake = facts(&variables);
        next_wake.events += 3;
        assert!(
            !draws(&drawn, &next_wake),
            "The next wake must draw no second frame for the same burst."
        );
    }

    /// Each other key keeps its work on the full screen, and no such key
    /// leaves the full screen.
    #[test]
    fn each_other_key_keeps_its_work_on_the_full_screen() {
        let (async_runtime, mut dash) = runtime_of(&four_panels_and_a_variable());
        let mut view = DashboardView::new();
        let settle = || {
            async_runtime.block_on(async { tokio::time::sleep(Duration::from_millis(300)).await });
        };
        apply_events(
            vec![press(KeyCode::Char('z'))],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_eq!(dash.full_screen(), Some(0));
        settle();

        let mut snapshots = dash.subscribe();
        let _ = snapshots.borrow_and_update();
        apply_events(
            vec![press(KeyCode::Char('r'))],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert!(
            snapshots.has_changed().unwrap_or(false),
            "The key r must start a set of queries."
        );

        let declared = dash.time_range().clone();
        apply_events(
            vec![press(KeyCode::Char('-'))],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_ne!(
            *dash.time_range(),
            declared,
            "The key - must widen the range."
        );

        let marker = view.marker();
        apply_events(
            vec![press(KeyCode::Char('m'))],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_ne!(view.marker(), marker, "The key m must change the marker.");

        let values = dash.variables().values();
        apply_events(
            vec![press(KeyCode::Char(']'))],
            &mut dash,
            &mut view,
            &mut Dialog::Closed,
        );
        assert_ne!(
            dash.variables().values(),
            values,
            "The key ] must take another choice."
        );
        assert_eq!(
            dash.full_screen(),
            Some(0),
            "No such key may leave the full screen."
        );
    }

    /// The full screen keeps the rows of the program, so its panel takes
    /// exactly the area of the panels of the dashboard. The panel then draws
    /// its border round that whole area. The heights below include screens on
    /// which the dashboard leaves no row to the title bar.
    #[test]
    fn the_panel_of_the_full_screen_takes_the_whole_area_of_the_panels() {
        let dashboard =
            Dashboard::from_toml(&two_rows_of_two()).expect("The dashboard is correct.");
        let view = DashboardView::new();
        let count = dashboard.panels.len();
        let plain = Snapshot::loading(count, dashboard.time.clone());
        let full = Snapshot {
            full_screen: Some(3),
            ..Snapshot::loading(count, dashboard.time.clone())
        };
        let mut title_bars = 0;
        for (width, height) in [
            (110, 32),
            (80, 24),
            (40, 12),
            (40, 9),
            (30, 8),
            (30, 7),
            (20, 6),
            (12, 5),
            (10, 4),
            (8, 3),
        ] {
            for variable_height in [0, 1] {
                let screen = Rect::new(0, 0, width, height);
                let of_dashboard = screen_areas(screen, variable_height, &view, &dashboard, &plain);
                let of_full = screen_areas(screen, variable_height, &view, &dashboard, &full);
                assert_eq!(
                    of_full, of_dashboard,
                    "The full screen must keep each row. The screen holds {width} by \
                     {height} cells, and the row of the variables holds {variable_height} \
                     rows."
                );
                title_bars += usize::from(of_full.title.height > 0);
                let body = of_full.body;
                if body.width < 3 || body.height < 3 {
                    continue;
                }
                let mut buf = ratatui::buffer::Buffer::empty(screen);
                view.render(&dashboard, &full, body, &mut buf);
                for (x, y) in [
                    (body.left(), body.top()),
                    (body.right() - 1, body.top()),
                    (body.left(), body.bottom() - 1),
                    (body.right() - 1, body.bottom() - 1),
                ] {
                    assert_ne!(
                        buf[(x, y)].symbol(),
                        " ",
                        "The border must reach ({x}, {y}). The screen holds {width} by \
                         {height} cells, and the row of the variables holds \
                         {variable_height} rows."
                    );
                }
            }
        }
        assert!(title_bars > 0, "Some screens must hold the title bar.");
    }

    /// Draws a dashboard that holds one panel into a buffer of 30 cells, and
    /// returns the text of the top row.
    fn top_row_of(text: &str) -> String {
        let dashboard = Dashboard::from_toml(text).expect("The dashboard is correct.");
        let view = view_of(&dashboard);
        let area = ratatui::layout::Rect::new(0, 0, 30, 6);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        view.render(&dashboard, &Snapshot::default(), area, &mut buf);
        (0..30).map(|x| buf[(x, 0)].symbol().to_string()).collect()
    }

    /// A dashboard with one panel, and a line before the panel.
    fn one_panel(line: &str) -> String {
        format!(
            "title = \"t\"\n{line}\n[[panel]]\ntitle = \"cpu\"\nkind = \"stat\"\n\
             grid = {{ x = 0, y = 0, w = 24, h = 4 }}\n"
        )
    }

    #[test]
    fn the_field_title_padding_of_the_file_reaches_the_border_of_a_panel_on_the_screen() {
        let border = |inner: &str| format!("╭{inner}{}╮", "─".repeat(28 - inner.chars().count()));
        for (line, want) in [
            ("", border("cpu")),
            ("title_padding = \"none\"", border("cpu")),
            ("title_padding = \"space\"", border(" cpu ")),
            ("title_padding = \"corners\"", border("─╮cpu╭")),
            ("title_padding = \"square\"", border("─┐cpu┌")),
            (
                "title_padding = { left = \"┤ \", right = \" ├\" }",
                border("─┤ cpu ├"),
            ),
        ] {
            assert_eq!(top_row_of(&one_panel(line)), want, "{line}");
        }
    }

    #[test]
    fn the_view_starts_with_the_marker_that_the_top_level_of_the_file_states() {
        for (text, want) in [
            ("", Marker::Braille),
            ("marker = \"octant\"", Marker::Octant),
            ("marker = \"heavy line\"", Marker::HeavyLine),
        ] {
            let dashboard = Dashboard::from_toml(&one_panel(text)).expect("The file is correct.");
            assert_eq!(view_of(&dashboard).marker(), want, "{text}");
        }
    }

    #[test]
    fn the_key_m_goes_on_from_the_marker_that_the_file_states() {
        let dashboard =
            Dashboard::from_toml(&one_panel("marker = \"block\"")).expect("The file is correct.");
        let mut view = view_of(&dashboard);
        let used = view.handle_key(Key::Char('m'), &dashboard, &Snapshot::default());
        assert_eq!(used, Consumed::Yes, "The view must use the key m.");
        assert_eq!(view.marker(), Marker::Line);
    }

    #[test]
    fn a_panel_of_the_built_in_dashboard_draws_a_round_corner_before_its_title_on_the_screen() {
        let dashboard = Dashboard::from_toml(FLOC_DASHBOARD).expect("The dashboard is correct.");
        let view = view_of(&dashboard);
        let area = ratatui::layout::Rect::new(0, 0, 110, 31);
        let mut buf = ratatui::buffer::Buffer::empty(area);
        view.render(&dashboard, &Snapshot::default(), area, &mut buf);
        let row: String = (0..area.width)
            .map(|x| buf[(x, 0)].symbol().to_string())
            .collect();
        assert!(row.starts_with("╭─╮cpu╭"), "{row}");
    }

    #[test]
    fn the_built_in_dashboard_states_no_unit_color_so_each_unit_takes_plain_text() {
        let dashboard = Dashboard::from_toml(FLOC_DASHBOARD).expect("The dashboard is correct.");
        for panel in &dashboard.panels {
            assert!(!panel.unit_color, "The panel {:?}.", panel.title);
            for part in &panel.parts {
                assert!(!part.unit_color, "A part of the panel {:?}.", panel.title);
            }
        }
        assert!(
            !FLOC_DASHBOARD.contains("unit_color"),
            "The file of the built-in dashboard must not state the field."
        );
    }

    /// The moment that the tests of the title bar use as the time now: 14:03:22
    /// on the clock of Coordinated Universal Time. No test of the title bar
    /// reads the clock of the machine.
    const BAR_NOW: Timestamp = 50_602_000;

    /// The labels of the title bar in the live mode, at the moment `BAR_NOW`.
    const LIVE_RANGE: &str = "now-2m to now";
    const REFRESH: &str = "refresh 1000 ms";
    const CLOCK: &str = "14:03:22 UTC";
    /// The text of the load average that the tests of the narrow row use. It
    /// holds invented values.
    const LOAD: &str = "load 1.52 1.34 1.20";
    /// The text of the load average of a dashboard that shows none.
    const NO_LOAD: &str = "";

    fn live_range() -> TimeRange {
        TimeRange {
            from: thunderbox_core::RelativeTime::Offset(-120_000),
            to: thunderbox_core::RelativeTime::Now,
        }
    }

    fn held_range() -> TimeRange {
        TimeRange {
            from: thunderbox_core::RelativeTime::Absolute(50_400_000),
            to: thunderbox_core::RelativeTime::Absolute(50_520_000),
        }
    }

    fn following_range() -> TimeRange {
        TimeRange {
            from: thunderbox_core::RelativeTime::Offset(-300_000),
            to: thunderbox_core::RelativeTime::Offset(-180_000),
        }
    }

    /// Returns the text of the title bar of a dashboard that is called
    /// `thunderbox`, at the width.
    fn bar_at(range: &str, width: u16) -> TitleBar {
        title_bar(
            "thunderbox",
            range,
            REFRESH,
            NO_LOAD,
            CLOCK,
            width,
            &TitleBarLine::None,
        )
    }

    #[test]
    fn the_refresh_rate_of_the_title_bar_is_written_in_milliseconds() {
        let label = |line: &str| {
            let (_async_runtime, dash) = runtime_of(&one_panel(line));
            refresh_text(dash.refresh_interval())
        };
        assert_eq!(label("refresh = \"1s\""), "refresh 1000 ms");
        assert_eq!(label("refresh = \"500ms\""), "refresh 500 ms");
        assert_eq!(label("refresh = \"2m\""), "refresh 120000 ms");
        assert_eq!(label(""), "no refresh");
    }

    /// The built-in dashboard draws new numbers each 2 seconds, and its data
    /// source collects each second. ADR 0171 in `docs/contributor/adr` records
    /// both values.
    #[test]
    fn the_title_bar_of_the_built_in_dashboard_reads_refresh_2000_ms() {
        let (_async_runtime, dash) = runtime_of(FLOC_DASHBOARD);
        let refresh = refresh_text(dash.refresh_interval());
        assert_eq!(refresh, "refresh 2000 ms");
        let bar = title_bar(
            &dash.dashboard().title,
            LIVE_RANGE,
            &refresh,
            NO_LOAD,
            CLOCK,
            110,
            &TitleBarLine::None,
        );
        assert!(
            bar.text.starts_with("floc  now-2m to now  refresh 2000 ms"),
            "{}",
            bar.text
        );
    }

    /// Waits until the set of queries that runs now has finished.
    fn wait_for_the_answer(dash: &DashboardRuntime) {
        let start = std::time::Instant::now();
        while dash.is_refreshing() {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "The queries did not answer in time."
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A dashboard with no field `refresh` starts no set of queries on a clock.
    /// Its data source `sysinfo` still takes a sample each second, on a clock
    /// of its own. The crate of the data source holds the tests of that clock,
    /// with a clock that a test drives.
    #[test]
    fn a_dashboard_with_no_refresh_refreshes_on_no_clock_and_its_sysinfo_source_collects_each_second()
     {
        let text = "title = \"t\"\n[source.machine]\nkind = \"sysinfo\"\n\
                    [[panel]]\ntitle = \"cpu\"\nkind = \"timeseries\"\n\
                    grid = { x = 0, y = 0, w = 24, h = 8 }\n\
                    [[panel.target]]\nsource = \"machine\"\nexpr = \"cpu\"\n";
        let (_async_runtime, mut dash) = runtime_of(text);
        assert_eq!(dash.refresh_interval(), None);
        wait_for_the_answer(&dash);
        assert_eq!(
            dash.time_until_refresh(),
            None,
            "A dashboard with no refresh has no due moment."
        );
        assert!(
            !dash.tick(),
            "A dashboard with no refresh must start no set of queries on a clock."
        );
        let declaration = dash
            .dashboard()
            .sources
            .get("machine")
            .expect("The dashboard must declare the data source machine.");
        assert_eq!(
            sources::sysinfo(declaration)
                .expect("The declaration must load.")
                .collect_schedule(),
            thunderbox_source_sysinfo::Schedule::Every(Duration::from_secs(1)),
            "The data source must take a sample each second with no refresh."
        );
    }

    #[test]
    fn the_time_now_names_the_clock_in_utc() {
        assert_eq!(clock_text(BAR_NOW, UTC), "14:03:22 UTC");
        assert_eq!(clock_text(0, UTC), "00:00:00 UTC");
        assert_eq!(clock_text(86_399_000, UTC), "23:59:59 UTC");
    }

    #[test]
    fn the_time_now_of_a_later_day_still_names_the_hour_of_that_day() {
        let next_day = BAR_NOW + 3 * 86_400_000;
        assert_eq!(clock_text(next_day, UTC), "14:03:22 UTC");
    }

    #[test]
    fn a_live_range_names_its_two_ends_as_the_file_writes_them() {
        assert_eq!(range_text(&live_range(), BAR_NOW, UTC), "now-2m to now");
        assert_eq!(
            range_text(&TimeRange::default(), BAR_NOW, UTC),
            "now-5m to now"
        );
    }

    #[test]
    fn a_range_that_follows_the_clock_behind_names_its_two_ends() {
        assert_eq!(
            range_text(&following_range(), BAR_NOW, UTC),
            "now-5m to now-3m"
        );
    }

    /// Returns a range that follows the clock behind. Each end is an offset
    /// from the present moment, in milliseconds.
    fn trailing(from_ms: i64, to_ms: i64) -> TimeRange {
        TimeRange {
            from: thunderbox_core::RelativeTime::Offset(from_ms),
            to: thunderbox_core::RelativeTime::Offset(to_ms),
        }
    }

    #[test]
    fn a_range_that_follows_the_clock_behind_rounds_each_end_to_the_unit_of_its_width() {
        // The width is 4 minutes, and the ends of a held window are not whole
        // minutes.
        assert_eq!(
            range_text(&trailing(-361_544, -121_544), BAR_NOW, UTC),
            "now-6m to now-2m"
        );
        // The width is 90 seconds. It is not a whole count of minutes, so the
        // unit is the second.
        assert_eq!(
            range_text(&trailing(-360_400, -270_400), BAR_NOW, UTC),
            "now-360s to now-270s"
        );
        // The width is 36 hours. It is not a whole count of days.
        assert_eq!(
            range_text(&trailing(-361_200_000, -231_600_000), BAR_NOW, UTC),
            "now-100h to now-64h"
        );
        // The width is 7 days.
        assert_eq!(
            range_text(&trailing(-2_610_000_000, -2_005_200_000), BAR_NOW, UTC),
            "now-30d to now-23d"
        );
        // The width is 5 seconds.
        assert_eq!(
            range_text(&trailing(-12_400, -7_400), BAR_NOW, UTC),
            "now-12s to now-7s"
        );
    }

    #[test]
    fn a_range_that_follows_the_clock_behind_takes_the_second_when_no_unit_divides_its_width() {
        // The width is 1500 milliseconds, and the width of 1 second is not a
        // count of 2 or more.
        assert_eq!(
            range_text(&trailing(-62_700, -61_200), BAR_NOW, UTC),
            "now-63s to now-61s"
        );
        assert_eq!(
            range_text(&trailing(-62_700, -61_700), BAR_NOW, UTC),
            "now-63s to now-62s"
        );
    }

    #[test]
    fn an_end_that_rounds_to_no_count_takes_a_shorter_unit() {
        // The width is 4 minutes. The end 20 seconds behind rounds to 0 minutes,
        // so it takes the unit s, as the label of an axis does.
        assert_eq!(
            range_text(&trailing(-260_000, -20_000), BAR_NOW, UTC),
            "now-4m to now-20s"
        );
    }

    #[test]
    fn a_range_that_follows_the_clock_behind_names_the_earlier_end_first() {
        assert_eq!(
            range_text(&trailing(-121_544, -361_544), BAR_NOW, UTC),
            "now-6m to now-2m"
        );
    }

    #[test]
    fn the_text_of_a_range_that_follows_the_clock_behind_stays_the_same_300_milliseconds_later() {
        let range = trailing(-361_544, -121_544);
        assert_eq!(
            range_text(&range, BAR_NOW, UTC),
            range_text(&range, BAR_NOW + 300, UTC)
        );
        // A range that states a width of whole minutes also keeps its text.
        let range = trailing(-300_000, -180_000);
        assert_eq!(
            range_text(&range, BAR_NOW, UTC),
            range_text(&range, BAR_NOW + 300, UTC)
        );
    }

    #[test]
    fn a_live_range_keeps_the_text_of_the_file_with_each_end_in_its_own_unit() {
        let live = TimeRange {
            from: thunderbox_core::RelativeTime::Offset(-361_544),
            to: thunderbox_core::RelativeTime::Now,
        };
        assert_eq!(range_text(&live, BAR_NOW, UTC), "now-361544ms to now");
    }

    #[test]
    fn a_width_that_is_not_a_whole_count_of_a_unit_takes_a_shorter_unit() {
        // The width of 150 seconds is 2.5 minutes.
        assert_eq!(
            range_text(&trailing(-361_000, -211_000), BAR_NOW, UTC),
            "now-361s to now-211s"
        );
    }

    #[test]
    fn a_range_that_ends_after_the_present_moment_keeps_the_text_of_the_file() {
        let live = trailing(-361_544, 5_000);
        assert_eq!(range_text(&live, BAR_NOW, UTC), "now-361544ms to now+5s");
    }

    #[test]
    fn a_width_of_one_minute_takes_the_second_because_its_count_is_under_2() {
        assert_eq!(
            range_text(&trailing(-125_400, -65_400), BAR_NOW, UTC),
            "now-125s to now-65s"
        );
        // The width of 1 hour is 60 minutes, so it takes the minute.
        assert_eq!(
            range_text(&trailing(-7_500_000, -3_900_000), BAR_NOW, UTC),
            "now-125m to now-65m"
        );
    }

    #[test]
    fn a_range_with_one_fixed_end_keeps_the_text_of_the_file_for_its_other_end() {
        let mixed = TimeRange {
            from: thunderbox_core::RelativeTime::Offset(-361_544),
            to: thunderbox_core::RelativeTime::Absolute(50_520_000),
        };
        assert_eq!(
            range_text(&mixed, BAR_NOW, UTC),
            "now-361544ms to 14:02:00 UTC"
        );
    }

    #[test]
    fn a_held_range_names_its_two_moments_on_the_clock() {
        assert_eq!(
            range_text(&held_range(), BAR_NOW, UTC),
            "14:00:00 to 14:02:00 UTC"
        );
    }

    #[test]
    fn a_held_range_names_the_same_moments_at_every_time_now() {
        assert_eq!(
            range_text(&held_range(), BAR_NOW, UTC),
            range_text(&held_range(), BAR_NOW + 9_000_000, UTC)
        );
    }

    #[test]
    fn a_range_that_lists_its_later_end_first_names_the_earlier_end_first() {
        let reversed = TimeRange {
            from: thunderbox_core::RelativeTime::Now,
            to: thunderbox_core::RelativeTime::Offset(-120_000),
        };
        assert_eq!(range_text(&reversed, BAR_NOW, UTC), "now-2m to now");
    }

    /// Each key that moves or scales the range changes the label to the range
    /// that the key asks for.
    #[test]
    fn the_label_names_the_range_after_each_key_that_moves_or_scales_it() {
        let declared = TimeRange::default();
        let label_after = |code, range: &TimeRange| {
            let asked = time_key(
                translate(code),
                range,
                &declared,
                &thunderbox_core::RangeSteps::Default,
                BAR_NOW,
            )
            .expect("The key must change the range.");
            range_text(&asked, BAR_NOW, UTC)
        };
        assert_eq!(label_after(KeyCode::Char('-'), &declared), "now-10m to now");
        assert_eq!(label_after(KeyCode::Char('+'), &declared), "now-2m to now");
        let back = time_key(
            translate(KeyCode::Left),
            &declared,
            &declared,
            &thunderbox_core::RangeSteps::Default,
            BAR_NOW,
        )
        .expect("The key must move the range.");
        assert_eq!(
            range_text(&back, BAR_NOW, UTC),
            "13:55:52 to 14:00:52 UTC",
            "A range that a key moved stands still, so the label names the clock."
        );
        assert_eq!(
            label_after(KeyCode::Char('f'), &back),
            "now-8m to now-2m",
            "The width is 5 minutes, so each end takes the unit m. The end 150 seconds behind rounds to 2, because a count of 2.5 rounds to the even count."
        );
        assert_eq!(label_after(KeyCode::Char('0'), &back), "now-5m to now");
    }

    #[test]
    fn the_title_bar_at_110_cells_holds_four_parts_in_the_live_mode() {
        let text = bar_at(LIVE_RANGE, 110).text;
        let left = "thunderbox  now-2m to now  refresh 1000 ms";
        assert_eq!(text.chars().count(), 110);
        assert!(text.starts_with(left), "{text}");
        assert!(text.ends_with("14:03:22 UTC"), "{text}");
        assert_eq!(
            text.trim_start_matches(left)
                .trim_end_matches("14:03:22 UTC")
                .trim(),
            ""
        );
    }

    #[test]
    fn the_title_bar_at_110_cells_holds_four_parts_in_the_held_mode() {
        let text = bar_at("14:00:00 to 14:02:00 UTC", 110).text;
        assert!(
            text.starts_with("thunderbox  14:00:00 to 14:02:00 UTC  refresh 1000 ms"),
            "{text}"
        );
        assert!(text.ends_with("14:03:22 UTC"), "{text}");
        assert_eq!(text.chars().count(), 110);
    }

    #[test]
    fn the_title_bar_at_110_cells_holds_four_parts_in_the_following_mode() {
        let text = bar_at("now-5m to now-3m", 110).text;
        assert!(
            text.starts_with("thunderbox  now-5m to now-3m  refresh 1000 ms"),
            "{text}"
        );
        assert!(text.ends_with("14:03:22 UTC"), "{text}");
    }

    /// The four parts need 56 cells. The title leaves below that width. The
    /// refresh rate leaves next, and the range leaves after it. The time now
    /// leaves last.
    #[test]
    fn the_parts_of_the_title_bar_leave_in_order_as_the_row_narrows() {
        let at = |width| bar_at(LIVE_RANGE, width).text;
        let all = at(56);
        assert!(
            all.starts_with("thunderbox  now-2m to now  refresh 1000 ms  14:03:22 UTC"),
            "{all}"
        );

        let no_title = at(55);
        assert!(
            !no_title.contains("thunderbox"),
            "The title leaves first. {no_title}"
        );
        assert!(no_title.contains("refresh 1000 ms"), "{no_title}");
        assert!(no_title.contains("now-2m to now"), "{no_title}");
        assert!(
            at(44).starts_with("now-2m to now  refresh 1000 ms"),
            "{}",
            at(44)
        );

        let no_refresh = at(43);
        assert!(
            !no_refresh.contains("refresh"),
            "The refresh rate leaves second. {no_refresh}"
        );
        assert!(no_refresh.contains("now-2m to now"), "{no_refresh}");
        assert!(at(27).starts_with("now-2m to now"), "{}", at(27));

        let only_clock = at(26);
        assert!(
            !only_clock.contains("now-2m"),
            "The range leaves third. {only_clock}"
        );
        assert_eq!(only_clock, format!("{}14:03:22 UTC", " ".repeat(14)));
        assert_eq!(
            at(12),
            "14:03:22 UTC",
            "The time now fits at its own width."
        );

        assert_eq!(
            at(11),
            "",
            "The time now leaves last, when it does not fit."
        );
        assert_eq!(at(0), "");
    }

    #[test]
    fn the_title_bar_fills_its_width_and_cuts_no_part() {
        for width in 0..=80 {
            let bar = bar_at(LIVE_RANGE, width);
            if bar.text.is_empty() {
                assert!(width < 12, "Width {width} holds the time now.");
                continue;
            }
            assert_eq!(bar.text.chars().count(), usize::from(width));
            assert!(bar.text.ends_with(CLOCK), "{}", bar.text);
            for (part, word) in [
                ("thunderbox", "thunder"),
                (REFRESH, "refresh"),
                (LIVE_RANGE, "now-2m"),
            ] {
                assert_eq!(
                    bar.text.contains(part),
                    bar.text.contains(word),
                    "Width {width} cut the part `{part}`: {}",
                    bar.text
                );
            }
        }
    }

    #[test]
    fn a_dashboard_with_no_title_takes_no_room_for_one() {
        let bar = title_bar(
            "",
            LIVE_RANGE,
            REFRESH,
            NO_LOAD,
            CLOCK,
            60,
            &TitleBarLine::None,
        );
        assert!(
            bar.text.starts_with("now-2m to now  refresh 1000 ms"),
            "{}",
            bar.text
        );
        assert_eq!(bar.title_chars(), 0);
    }

    #[test]
    fn the_title_of_the_dashboard_is_bold_and_the_other_parts_are_not() {
        use ratatui::style::Modifier;
        use ratatui::widgets::Widget;
        let bar = bar_at(LIVE_RANGE, 110);
        let line = bar.line(&Theme::default());
        let area = Rect::new(0, 0, 110, 1);
        let mut buffer = ratatui::buffer::Buffer::empty(area);
        Paragraph::new(line).render(area, &mut buffer);
        for x in 0..10 {
            assert!(
                buffer[(x, 0)].modifier.contains(Modifier::BOLD),
                "The cell {x} of the title must be bold."
            );
        }
        for x in 10..110 {
            assert!(
                !buffer[(x, 0)].modifier.contains(Modifier::BOLD),
                "The cell {x} is not part of the title."
            );
        }
        let narrow = bar_at(LIVE_RANGE, 44).line(&Theme::default());
        let mut buffer = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 44, 1));
        Paragraph::new(narrow).render(Rect::new(0, 0, 44, 1), &mut buffer);
        assert!(
            !buffer[(0, 0)].modifier.contains(Modifier::BOLD),
            "A row with no title holds no bold cell at its start."
        );
    }

    #[test]
    fn the_title_bar_takes_the_first_row_and_the_panels_start_one_row_lower() {
        let area = Rect::new(0, 0, 80, 24);
        let rows = split_screen(area, 0, |_| 0);
        assert_eq!(rows.title, Rect::new(0, 0, 80, 1));
        assert_eq!(rows.variables.height, 0);
        assert_eq!(rows.body, Rect::new(0, 1, 80, 22));
        assert_eq!(rows.status, Rect::new(0, 23, 80, 1));
        let rows = split_screen(area, 1, |_| 0);
        assert_eq!(rows.title.y, 0);
        assert_eq!(rows.variables, Rect::new(0, 1, 80, 1));
        assert_eq!(
            rows.body.y, 2,
            "The row of the variables stands below the bar."
        );
        assert_eq!(rows.body.height, 21);
    }

    /// The title bar needs the row of its own, three rows of panels, and the
    /// status row. It leaves below that height, and the other rows stay as
    /// they were before the bar.
    #[test]
    fn the_title_bar_leaves_a_screen_that_is_shorter_than_five_rows() {
        for variable_height in [0_u16, 1] {
            for height in 1..=30_u16 {
                let area = Rect::new(0, 0, 80, height);
                let rows = split_screen(area, variable_height, |_| 0);
                let before = Layout::vertical([
                    Constraint::Length(variable_height),
                    Constraint::Min(3),
                    Constraint::Length(1),
                ])
                .split(area);
                let shown = rows.title.height == 1;
                assert_eq!(
                    shown,
                    height >= variable_height + 5,
                    "The bar at {height} rows with {variable_height} rows of variables."
                );
                if !shown {
                    assert_eq!(rows.body, before[1], "Height {height}.");
                    assert_eq!(rows.status, before[2], "Height {height}.");
                }
            }
        }
    }

    /// The layout gives the panels three rows before it gives the status row
    /// one. A short screen therefore holds no status row. The question of the
    /// dialog must still take a row of each screen that holds a row. It takes
    /// the status row while that row exists, and the last row of the screen at
    /// every other height. ADR 0156 in `docs/contributor/adr` records the rule.
    #[test]
    fn the_question_of_the_dialog_takes_a_row_at_every_height_of_the_screen() {
        let mut without_status = 0;
        for variable_height in [0_u16, 1] {
            for height in 1..=30_u16 {
                let area = Rect::new(0, 0, 80, height);
                let rows = split_screen(area, variable_height, |_| 0);
                let row = dialog::question_row(rows.status, area);
                assert_eq!(
                    row,
                    Rect::new(0, height - 1, 80, 1),
                    "The question must take the last row at {height} rows with \
                     {variable_height} rows of variables."
                );
                if rows.status.height == 0 {
                    without_status += 1;
                } else {
                    assert_eq!(row, rows.status, "Height {height}.");
                }
            }
        }
        assert!(
            without_status > 0,
            "Some heights must hold no status row, or the test holds nothing."
        );
    }

    /// A panel that the renderer drops costs the person a panel. The bar costs
    /// only a row of text. The bar therefore leaves before the renderer drops
    /// a panel.
    #[test]
    fn the_title_bar_leaves_before_it_makes_the_renderer_drop_a_panel() {
        // A fake renderer that drops one panel while the area holds fewer than
        // 23 rows.
        let drops = |area: Rect| usize::from(area.height < 23);
        let tall = split_screen(Rect::new(0, 0, 80, 25), 0, drops);
        assert_eq!(
            tall.title.height, 1,
            "The panels keep 23 rows with the bar."
        );
        let short = split_screen(Rect::new(0, 0, 80, 24), 0, drops);
        assert_eq!(short.title.height, 0, "The panels would drop a panel.");
        assert_eq!(short.body.height, 23);
        // A panel that the renderer drops already does not hold the bar back.
        let always = split_screen(Rect::new(0, 0, 80, 24), 0, |_| 1);
        assert_eq!(always.title.height, 1);
    }

    /// The test draws a dashboard of eight panels in a column, at each height.
    /// It reads the real count of the panels that the renderer drops.
    #[test]
    fn the_title_bar_never_costs_a_panel_on_any_height_of_the_terminal() {
        let mut text = "title = \"column\"\n[source.test]\nkind = \"testdata\"\n".to_string();
        for index in 0..8 {
            text.push_str(&format!(
                "[[panel]]\ntitle = \"p{index}\"\nkind = \"stat\"\n\
                 grid = {{ x = 0, y = {}, w = 24, h = 4 }}\n\
                 [[panel.target]]\nsource = \"test\"\nexpr = \"ramp\"\n",
                index * 4
            ));
        }
        let (_async_runtime, dash) = runtime_of(&text);
        let view = DashboardView::new();
        let snapshot = dash.snapshot();
        let dropped = |area: Rect| view.dropped_panels(dash.dashboard(), &snapshot, area);
        let (mut shown_count, mut hidden_by_panels) = (0, 0);
        for height in 1..=60_u16 {
            let area = Rect::new(0, 0, 100, height);
            let rows = split_screen(area, 0, dropped);
            let plain = Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).split(area);
            let before = dropped(plain[0]);
            assert!(
                dropped(rows.body) <= before,
                "At {height} rows the bar made the renderer drop a panel."
            );
            if rows.title.height == 1 {
                shown_count += 1;
            } else if height >= 5 {
                hidden_by_panels += 1;
                assert!(
                    dropped(
                        Layout::vertical([
                            Constraint::Length(1),
                            Constraint::Min(3),
                            Constraint::Length(1)
                        ])
                        .split(area)[1]
                    ) > before,
                    "At {height} rows the bar left with no reason."
                );
            }
        }
        assert!(shown_count > 0, "The bar must show on a tall terminal.");
        assert!(
            hidden_by_panels > 0,
            "This dashboard must hold a height where the bar costs a panel."
        );
    }

    #[test]
    fn a_wake_in_the_same_second_with_the_same_range_draws_no_frame() {
        let variables = Variables::default();
        let last = facts(&variables).into_owned();
        let mut now = facts(&variables);
        now.bar = BarFacts::new(&TimeRange::default(), BAR_NOW + 900, UTC);
        assert!(!draws(&last, &now), "The bar shows the same text.");
    }

    #[test]
    fn a_new_second_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.bar = BarFacts::new(&TimeRange::default(), BAR_NOW + 1_000, UTC);
        assert!(draws(&last, &now), "A new second must draw a frame.");
    }

    #[test]
    fn a_key_that_moves_the_range_draws_a_frame_with_the_new_range() {
        let variables = Variables::default();
        let declared = TimeRange::default();
        let last = facts(&variables);
        let moved = time_key(
            translate(KeyCode::Left),
            &declared,
            &declared,
            &thunderbox_core::RangeSteps::Default,
            BAR_NOW,
        )
        .expect("The key must move the range.");
        let mut now = last.clone();
        now.bar = BarFacts::new(&moved, BAR_NOW, UTC);
        assert!(draws(&last, &now), "A new range must draw a frame.");
        assert_eq!(now.bar.range, "13:55:52 to 14:00:52 UTC");
        assert_eq!(now.bar.clock, last.bar.clock, "The second stays the same.");
    }

    #[test]
    fn the_range_of_a_burst_of_three_keys_draws_one_frame() {
        let (_async_runtime, mut dash) = runtime_of(&four_panels());
        let mut view = DashboardView::new();
        let variables = Variables::default();
        let last = BarFacts::new(dash.time_range(), BAR_NOW, UTC);
        let events = vec![press(KeyCode::Left); 3];
        assert_eq!(
            apply_events(events, &mut dash, &mut view, &mut Dialog::Closed),
            Outcome::Applied(3)
        );
        let after = Facts {
            bar: BarFacts::new(dash.time_range(), BAR_NOW, UTC),
            ..facts(&variables)
        };
        let before = Facts {
            bar: last,
            ..facts(&variables)
        };
        assert!(draws(&before, &after), "Three keys change the range.");
        assert!(
            !draws(&after, &after.clone()),
            "The wake after the burst draws no second frame."
        );
    }

    /// Returns the usage with invented numbers.
    fn invented_usage() -> Usage {
        Usage {
            load: [1.52, 1.34, 1.2],
            cpu: 17.2,
            memory: 33_554_432.0,
        }
    }

    #[test]
    fn the_three_parts_of_the_usage_follow_the_form_of_the_title_bar() {
        let texts = UsageTexts::new(&invented_usage());
        assert_eq!(texts.load, "load 1.52 1.34 1.20");
        assert_eq!(texts.cpu, "cpu  17%");
        assert_eq!(texts.memory, "mem  32Mi");
    }

    #[test]
    fn a_share_of_the_processor_above_one_core_keeps_its_value_up_to_999_percent() {
        let texts = UsageTexts::new(&Usage {
            cpu: 150.0,
            ..invented_usage()
        });
        assert_eq!(texts.cpu, "cpu 150%");
    }

    /// The share of the processor never takes a fourth digit. A share above 999
    /// percent shows as 999 percent, and a share that rounds to 1000 shows as
    /// 999 percent too. ADR 0191 in `docs/contributor/adr` records the rule.
    #[test]
    fn a_share_of_the_processor_above_999_percent_shows_as_999_percent() {
        for share in [999.4, 999.5, 1_000.0, 2_500.0, f64::MAX, f64::INFINITY] {
            let texts = UsageTexts::new(&Usage {
                cpu: share,
                ..invented_usage()
            });
            assert_eq!(texts.cpu, "cpu 999%", "The share is {share}.");
        }
    }

    /// A share below one half of one percent rounds to `0%`.
    #[test]
    fn a_share_of_the_processor_below_half_a_percent_shows_as_0_percent() {
        for (share, text) in [(0.0, "cpu   0%"), (0.49, "cpu   0%"), (0.6, "cpu   1%")] {
            let texts = UsageTexts::new(&Usage {
                cpu: share,
                ..invented_usage()
            });
            assert_eq!(texts.cpu, text, "The share is {share}.");
        }
    }

    /// The value of the share takes 4 cells, and the value of the memory takes
    /// 5 cells, so the two values keep their cells at each refresh.
    #[test]
    fn the_share_takes_4_cells_and_the_memory_takes_5_cells_for_each_value() {
        const MI: f64 = 1_048_576.0;
        for (share, memory, cpu_text, memory_text) in [
            (0.0, 0.0, "cpu   0%", "mem     0"),
            (7.0, 512.0, "cpu   7%", "mem   512"),
            (17.2, 32.0 * MI, "cpu  17%", "mem  32Mi"),
            (100.0, 321.0 * MI, "cpu 100%", "mem 321Mi"),
            (999.0, 999.4 * MI, "cpu 999%", "mem 999Mi"),
            (50.0, 999.6 * MI, "cpu  50%", "mem   1Gi"),
            (50.0, 1_024.0 * MI, "cpu  50%", "mem   1Gi"),
            (50.0, 64.0 * 1_024.0 * MI, "cpu  50%", "mem  64Gi"),
        ] {
            let texts = UsageTexts::new(&Usage {
                load: [1.0; 3],
                cpu: share,
                memory,
            });
            assert_eq!(texts.cpu, cpu_text);
            assert_eq!(texts.memory, memory_text);
            assert_eq!(cells(&texts.cpu), 8, "{}", texts.cpu);
            assert_eq!(cells(&texts.memory), 9, "{}", texts.memory);
        }
    }

    #[test]
    fn a_number_that_the_machine_does_not_give_shows_the_symbol_of_a_missing_number() {
        let texts = UsageTexts::new(&Usage {
            load: [f64::NAN, 1.34, f64::INFINITY],
            cpu: f64::NAN,
            memory: f64::NAN,
        });
        assert_eq!(texts.load, "load — 1.34 —");
        assert_eq!(texts.cpu, "cpu    —");
        assert_eq!(texts.memory, "mem     —");
    }

    #[test]
    fn a_dashboard_with_a_data_source_of_the_kind_sysinfo_shows_the_usage() {
        let source = Dashboard::from_toml(&one_panel("[source.m]\nkind = \"sysinfo\""))
            .expect("The dashboard is correct.");
        let mut usage = OwnUsage::for_dashboard(&source);
        let texts = usage.texts(BAR_NOW).clone();
        assert!(texts.load.starts_with("load "), "{}", texts.load);
        assert!(texts.cpu.starts_with("cpu "), "{}", texts.cpu);
        assert!(texts.memory.starts_with("mem "), "{}", texts.memory);
    }

    #[test]
    fn a_dashboard_with_no_data_source_of_the_kind_sysinfo_shows_no_usage() {
        for kinds in [
            "[source.t]\nkind = \"testdata\"",
            "[source.p]\nkind = \"prometheus\"\nurl = \"http://localhost:9090\"",
            "[source.t]\nkind = \"testdata\"\n[source.p]\nkind = \"prometheus\"\nurl = \"http://localhost:9090\"",
            "",
        ] {
            let dashboard =
                Dashboard::from_toml(&one_panel(kinds)).expect("The dashboard is correct.");
            let mut usage = OwnUsage::for_dashboard(&dashboard);
            assert_eq!(usage.texts(BAR_NOW), &UsageTexts::default(), "{kinds}");
        }
    }

    #[test]
    fn a_dashboard_with_one_data_source_of_the_kind_sysinfo_among_others_shows_the_usage() {
        let text = "[source.t]\nkind = \"testdata\"\n[source.m]\nkind = \"sysinfo\"";
        let dashboard = Dashboard::from_toml(&one_panel(text)).expect("The dashboard is correct.");
        let mut usage = OwnUsage::for_dashboard(&dashboard);
        assert!(usage.texts(BAR_NOW).load.starts_with("load "));
    }

    /// Returns a reader that counts its reads in `reads`.
    fn counting_reader(reads: &std::rc::Rc<std::cell::Cell<u32>>) -> OwnUsage {
        let reads = std::rc::Rc::clone(reads);
        OwnUsage::new(move || {
            reads.set(reads.get() + 1);
            Usage {
                cpu: f64::from(reads.get()),
                ..invented_usage()
            }
        })
    }

    #[test]
    fn the_usage_is_read_at_most_one_time_each_second() {
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        let mut usage = counting_reader(&reads);
        let first = usage.texts(BAR_NOW).clone();
        assert_eq!(reads.get(), 1, "The first wake reads.");
        for step in [100, 500, 999] {
            assert_eq!(usage.texts(BAR_NOW + step), &first, "{step}");
        }
        assert_eq!(reads.get(), 1, "A wake inside the second reads nothing.");
        let second = usage.texts(BAR_NOW + 1_000).clone();
        assert_eq!(reads.get(), 2, "A wake one second later reads.");
        assert_ne!(second, first, "The new read gives new texts.");
        usage.texts(BAR_NOW + 1_900);
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn the_usage_is_read_again_when_the_clock_moves_back() {
        let reads = std::rc::Rc::new(std::cell::Cell::new(0));
        let mut usage = counting_reader(&reads);
        usage.texts(BAR_NOW);
        usage.texts(BAR_NOW - 5_000);
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn a_reader_that_is_off_reads_nothing_and_shows_nothing() {
        let mut usage = OwnUsage::off();
        assert_eq!(usage.texts(BAR_NOW), &UsageTexts::default());
        assert_eq!(usage.texts(BAR_NOW + 5_000), &UsageTexts::default());
    }

    /// Returns the title bar of a dashboard that is called `thunderbox`, with
    /// the load average, at the width.
    fn load_bar_at(width: u16) -> String {
        title_bar(
            "thunderbox",
            LIVE_RANGE,
            REFRESH,
            LOAD,
            CLOCK,
            width,
            &TitleBarLine::None,
        )
        .text
    }

    #[test]
    fn the_load_average_leaves_the_title_bar_before_every_other_part() {
        // The widths: 10 + 2 + 13 + 2 + 15 + 2 + 19 + 2 + 12.
        let all = load_bar_at(77);
        assert_eq!(
            all,
            "thunderbox  now-2m to now  refresh 1000 ms  load 1.52 1.34 1.20  14:03:22 UTC"
        );
        assert_eq!(cells(&all), 77);

        let no_load = load_bar_at(76);
        assert_eq!(
            no_load, "thunderbox  now-2m to now  refresh 1000 ms                      14:03:22 UTC",
            "The load average leaves first, and every other part stays."
        );

        let before = load_bar_at(55);
        assert!(
            !before.contains("thunderbox"),
            "The title leaves after the load average. {before}"
        );
        assert!(before.contains(REFRESH), "{before}");
    }

    /// The title bar holds the load average after the refresh rate. It holds no
    /// share of the processor and no memory, because the status row shows the
    /// two. ADR 0127 in `docs/contributor/adr` records the rule.
    #[test]
    fn the_title_bar_holds_the_load_average_and_no_share_of_the_processor_and_no_memory() {
        let fill = |count: usize| " ".repeat(count);
        let left = "thunderbox  now-2m to now  refresh 1000 ms  load 1.52 1.34 1.20";
        assert_eq!(load_bar_at(140), format!("{left}{}14:03:22 UTC", fill(65)));
        assert_eq!(load_bar_at(100), format!("{left}{}14:03:22 UTC", fill(25)));
        assert_eq!(
            load_bar_at(70),
            "thunderbox  now-2m to now  refresh 1000 ms                14:03:22 UTC"
        );
        assert_eq!(
            load_bar_at(50),
            "now-2m to now  refresh 1000 ms        14:03:22 UTC"
        );
        for width in 0..=160 {
            let row = load_bar_at(width);
            for word in ["cpu", "mem", "footprint"] {
                assert!(!row.contains(word), "Width {width} holds `{word}`: {row}");
            }
            if !row.is_empty() {
                assert_eq!(cells(&row), usize::from(width), "{row}");
            }
        }
    }

    #[test]
    fn the_title_bar_with_no_load_average_holds_the_four_parts_of_adr_0119() {
        for width in 0..=160 {
            let text = bar_at(LIVE_RANGE, width).text;
            for word in ["load", "cpu", "mem"] {
                assert!(!text.contains(word), "Width {width} holds `{word}`: {text}");
            }
        }
        assert_eq!(
            bar_at(LIVE_RANGE, 110).text,
            format!(
                "thunderbox  now-2m to now  refresh 1000 ms{}14:03:22 UTC",
                " ".repeat(56)
            )
        );
    }

    #[test]
    fn the_title_bar_counts_cells_and_a_wide_title_never_passes_the_row() {
        // Each of these characters takes two cells.
        let title = "中央処理装置";
        for width in 0..=80 {
            let bar = title_bar(
                title,
                LIVE_RANGE,
                REFRESH,
                LOAD,
                CLOCK,
                width,
                &TitleBarLine::None,
            );
            if !bar.text.is_empty() {
                assert_eq!(cells(&bar.text), usize::from(width), "{}", bar.text);
            }
        }
        // The title takes 12 cells, so the four parts need 58 cells and not 52.
        let at = |width| {
            title_bar(
                title,
                LIVE_RANGE,
                REFRESH,
                NO_LOAD,
                CLOCK,
                width,
                &TitleBarLine::None,
            )
            .text
        };
        assert!(at(58).starts_with(title), "{}", at(58));
        assert!(!at(57).contains(title), "{}", at(57));
    }

    #[test]
    fn the_line_of_a_wide_title_splits_after_the_title() {
        let title = "中央処理装置";
        let bar = title_bar(
            title,
            LIVE_RANGE,
            REFRESH,
            NO_LOAD,
            CLOCK,
            80,
            &TitleBarLine::None,
        );
        assert_eq!(bar.title_chars(), 6);
        let line = bar.line(&Theme::default());
        assert_eq!(line.spans[0].content, title);
    }

    #[test]
    fn a_range_with_a_fixed_start_and_a_live_end_names_the_start_on_the_clock() {
        let range = TimeRange {
            from: RelativeTime::Absolute(50_400_000),
            to: RelativeTime::Now,
        };
        assert_eq!(range_text(&range, BAR_NOW, UTC), "14:00:00 UTC to now");
    }

    #[test]
    fn a_range_with_a_live_start_and_a_fixed_end_names_the_end_on_the_clock() {
        let range = TimeRange {
            from: RelativeTime::Offset(-300_000),
            to: RelativeTime::Absolute(50_520_000),
        };
        assert_eq!(range_text(&range, BAR_NOW, UTC), "now-5m to 14:02:00 UTC");
    }

    #[test]
    fn a_range_with_one_fixed_end_names_no_raw_milliseconds() {
        let range = TimeRange {
            from: RelativeTime::Absolute(50_400_000),
            to: RelativeTime::Offset(-60_000),
        };
        let text = range_text(&range, BAR_NOW, UTC);
        assert_eq!(text, "14:00:00 UTC to now-1m");
        assert!(!text.contains("50400000"), "{text}");
    }

    #[test]
    fn a_new_text_of_the_load_average_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.bar = now.bar.clone().with_load(LOAD.to_string());
        assert!(draws(&last, &now), "A new load average must draw a frame.");
    }

    #[test]
    fn a_new_text_of_the_footprint_draws_a_frame() {
        let variables = Variables::default();
        let last = facts(&variables);
        let mut now = last.clone();
        now.rows = now
            .rows
            .clone()
            .with_footprint(UsageTexts::new(&invented_usage()).footprint(Program::Thunderbox));
        assert!(draws(&last, &now), "A new footprint must draw a frame.");
    }

    #[test]
    fn the_same_texts_of_the_usage_draw_no_frame() {
        let variables = Variables::default();
        let texts = UsageTexts::new(&invented_usage());
        let with_usage = |mut facts: Facts<'static>| {
            facts.bar = facts.bar.with_load(texts.load.clone());
            facts.rows = facts
                .rows
                .with_footprint(texts.footprint(Program::Thunderbox));
            facts
        };
        let last = with_usage(facts(&variables).into_owned());
        let now = with_usage(facts(&variables).into_owned());
        assert!(!draws(&last, &now), "The texts are the same.");
    }
}

/// Tests for the line that goes through the title bar. ADR 0124 in
/// `docs/contributor/adr` records the rules.
#[cfg(test)]
mod title_line_tests {
    use super::*;
    use ratatui::style::Modifier;
    use ratatui::widgets::Widget;

    const TITLE: &str = "thunderbox";
    const RANGE: &str = "now-2m to now";
    const REFRESH: &str = "refresh 1000 ms";
    const CLOCK: &str = "14:03:22 UTC";
    const LOAD: &str = "load 1.52 1.34 1.20";
    /// The text of the load average of a dashboard that shows none.
    const NO_LOAD: &str = "";
    /// The widest terminal that the tests measure.
    const WIDEST: u16 = 140;

    /// Returns the seven forms, each with its name.
    fn forms() -> Vec<(&'static str, TitleBarLine)> {
        vec![
            ("none", TitleBarLine::None),
            ("space", TitleBarLine::Space),
            ("corners", TitleBarLine::Corners),
            ("square", TitleBarLine::Square),
            ("tees", TitleBarLine::Tees),
            ("vertical", TitleBarLine::Vertical),
            ("table", table_form()),
        ]
    }

    /// Returns the forms that draw a line of the character `─`.
    fn lined_forms() -> Vec<(&'static str, TitleBarLine)> {
        forms()
            .into_iter()
            .filter(|(_, form)| form.side_texts().is_some())
            .collect()
    }

    fn table_form() -> TitleBarLine {
        TitleBarLine::Text {
            left: "┤ ".to_string(),
            right: " ├".to_string(),
        }
    }

    /// Returns the row of the standard dashboard.
    fn bar(load: &str, width: u16, form: &TitleBarLine) -> TitleBar {
        title_bar(TITLE, RANGE, REFRESH, load, CLOCK, width, form)
    }

    /// Returns the title bar as the code of ADR 0119 built it, which the form
    /// `none` must keep. The function returns the text and the length of the
    /// title.
    fn row_of_adr_0119(
        title: &str,
        range: &str,
        refresh: &str,
        load: &str,
        clock: &str,
        width: u16,
    ) -> (String, usize) {
        let width = usize::from(width);
        let clock_cells = cells(clock);
        if clock_cells > width {
            return (String::new(), 0);
        }
        let candidates: [(bool, Vec<&str>); 5] = [
            (true, vec![title, range, refresh, load]),
            (true, vec![title, range, refresh]),
            (false, vec![range, refresh]),
            (false, vec![range]),
            (false, vec![]),
        ];
        for (with_title, parts) in candidates {
            let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
            let left = parts.join("  ");
            let left_cells = cells(&left);
            let needs = if parts.is_empty() {
                clock_cells
            } else {
                left_cells + 2 + clock_cells
            };
            if needs > width {
                continue;
            }
            let title_chars = if with_title && !title.is_empty() {
                title.chars().count()
            } else {
                0
            };
            let fill = " ".repeat(width - left_cells - clock_cells);
            return (format!("{left}{fill}{clock}"), title_chars);
        }
        (String::new(), 0)
    }

    /// Returns the parts that a row holds, in the order of the row.
    fn parts_in(text: &str) -> Vec<&'static str> {
        [TITLE, RANGE, REFRESH, LOAD]
            .into_iter()
            .filter(|part| text.contains(part))
            .collect()
    }

    #[test]
    fn the_form_none_gives_the_title_bar_of_adr_0119_at_every_width_from_0_to_140() {
        let wide_title = "中央処理装置";
        for title in [TITLE, "", wide_title] {
            for load in [LOAD, NO_LOAD] {
                for width in 0..=WIDEST {
                    let new = title_bar(
                        title,
                        RANGE,
                        REFRESH,
                        load,
                        CLOCK,
                        width,
                        &TitleBarLine::None,
                    );
                    let (text, title_chars) =
                        row_of_adr_0119(title, RANGE, REFRESH, load, CLOCK, width);
                    assert_eq!(new.text, text, "{title:?} {load:?} {width}");
                    assert_eq!(new.title_chars(), title_chars, "{title:?} {width}");
                    assert!(
                        new.kinds.iter().all(|(kind, _)| *kind != BarKind::Line),
                        "The form none holds no line. Width {width}."
                    );
                }
            }
        }
    }

    #[test]
    fn each_form_draws_the_exact_row_at_116_cells() {
        let want = [
            "thunderbox  now-2m to now  refresh 1000 ms  load 1.52 1.34 1.20                                         14:03:22 UTC",
            "─ thunderbox ─ now-2m to now ─ refresh 1000 ms ─ load 1.52 1.34 1.20 ──────────────────────────────── 14:03:22 UTC ─",
            "─╮thunderbox╭─╮now-2m to now╭─╮refresh 1000 ms╭─╮load 1.52 1.34 1.20╭────────────────────────────────╮14:03:22 UTC╭─",
            "─┐thunderbox┌─┐now-2m to now┌─┐refresh 1000 ms┌─┐load 1.52 1.34 1.20┌────────────────────────────────┐14:03:22 UTC┌─",
            "─┤thunderbox├─┤now-2m to now├─┤refresh 1000 ms├─┤load 1.52 1.34 1.20├────────────────────────────────┤14:03:22 UTC├─",
            "thunderbox │ now-2m to now │ refresh 1000 ms │ load 1.52 1.34 1.20                                    │ 14:03:22 UTC",
            "─┤ thunderbox ├─┤ now-2m to now ├─┤ refresh 1000 ms ├─┤ load 1.52 1.34 1.20 ├──────────────────────┤ 14:03:22 UTC ├─",
        ];
        for ((name, form), want) in forms().into_iter().zip(want) {
            let got = bar(LOAD, 116, &form).text;
            assert_eq!(got, want, "The form {name}.");
            assert_eq!(cells(&got), 116, "The form {name}.");
        }
    }

    #[test]
    fn each_form_draws_the_exact_row_at_60_cells() {
        let want = [
            "thunderbox  now-2m to now  refresh 1000 ms      14:03:22 UTC",
            "─ now-2m to now ─ refresh 1000 ms ─────────── 14:03:22 UTC ─",
            "─╮now-2m to now╭─╮refresh 1000 ms╭───────────╮14:03:22 UTC╭─",
            "─┐now-2m to now┌─┐refresh 1000 ms┌───────────┐14:03:22 UTC┌─",
            "─┤now-2m to now├─┤refresh 1000 ms├───────────┤14:03:22 UTC├─",
            "thunderbox │ now-2m to now │ refresh 1000 ms  │ 14:03:22 UTC",
            "─┤ now-2m to now ├─┤ refresh 1000 ms ├─────┤ 14:03:22 UTC ├─",
        ];
        for ((name, form), want) in forms().into_iter().zip(want) {
            let got = bar(LOAD, 60, &form).text;
            assert_eq!(got, want, "The form {name}.");
        }
    }

    #[test]
    fn each_form_fills_the_terminal_to_the_exact_cell_at_every_width_from_0_to_140() {
        let wide_title = "中央処理装置";
        for (name, form) in forms() {
            for title in [TITLE, wide_title, ""] {
                for load in [LOAD, NO_LOAD] {
                    for width in 0..=WIDEST {
                        let row = title_bar(title, RANGE, REFRESH, load, CLOCK, width, &form);
                        if cells(CLOCK) > usize::from(width) {
                            assert!(row.text.is_empty(), "{name} {width}");
                        } else {
                            assert_eq!(
                                cells(&row.text),
                                usize::from(width),
                                "The form {name} at width {width}: {}",
                                row.text
                            );
                        }
                        let counted: usize = row.kinds.iter().map(|(_, count)| count).sum();
                        assert_eq!(counted, row.text.chars().count(), "{name} {width}");
                    }
                }
            }
        }
    }

    #[test]
    fn each_form_cuts_no_part_at_any_width() {
        for (name, form) in forms() {
            for width in 0..=WIDEST {
                let row = bar(LOAD, width, &form).text;
                for (part, cut) in [
                    (TITLE, "thunder"),
                    (RANGE, "now-2m"),
                    (REFRESH, "refresh"),
                    (LOAD, "load"),
                ] {
                    assert_eq!(
                        row.contains(part),
                        row.contains(cut),
                        "The form {name} cut `{part}` at width {width}: {row}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_form_drops_the_parts_in_the_order_of_adr_0119() {
        let order: [&[&str]; 5] = [
            &[TITLE, RANGE, REFRESH, LOAD],
            &[TITLE, RANGE, REFRESH],
            &[RANGE, REFRESH],
            &[RANGE],
            &[],
        ];
        for (name, form) in forms() {
            let mut last = 0;
            for width in (0..=WIDEST).rev() {
                let row = bar(LOAD, width, &form).text;
                let held = parts_in(&row);
                let step = order
                    .iter()
                    .position(|set| **set == *held)
                    .unwrap_or_else(|| panic!("The form {name} at {width} holds {held:?}."));
                assert!(
                    step >= last,
                    "The form {name} at {width} brought a part back: {held:?}"
                );
                last = step;
            }
            assert_eq!(last, 4, "The form {name} must end with no part.");
        }
    }

    #[test]
    fn a_form_with_a_line_needs_more_cells_than_the_form_none_for_the_same_parts() {
        // The width at which the title appears, so the first four parts stand
        // in the row.
        let first_width = |form: &TitleBarLine| {
            (0..=WIDEST)
                .find(|width| bar(NO_LOAD, *width, form).text.contains(TITLE))
                .expect("The parts fit in 140 cells.")
        };
        let none = first_width(&TitleBarLine::None);
        // The parts take 10, 13, and 15 cells, two gaps take 4, and the time now
        // takes 12 cells, with two spaces before it.
        assert_eq!(none, 56);
        for (name, form) in forms() {
            if name == "none" {
                continue;
            }
            assert!(first_width(&form) > none, "The form {name}.");
        }
        // Each part takes 2 cells more, each gap takes 1 cell, and each end takes
        // 1 cell. The run in the middle takes 1 cell at least.
        assert_eq!(first_width(&TitleBarLine::Corners), 63);
        assert_eq!(first_width(&TitleBarLine::Space), 63);
        assert_eq!(first_width(&TitleBarLine::Vertical), 59);
    }

    #[test]
    fn a_row_with_a_line_holds_one_dash_or_more_between_the_last_part_and_the_time_now() {
        for (name, form) in lined_forms() {
            let (left, right) = form.side_texts().expect("The form draws a line.");
            for width in 0..=WIDEST {
                let row = bar(LOAD, width, &form).text;
                let tail = format!("{left}{CLOCK}{right}─");
                let Some(before) = row.strip_suffix(&tail) else {
                    continue;
                };
                let dashes = before.chars().rev().take_while(|c| *c == '─').count();
                assert!(dashes >= 1, "The form {name} at {width}: {row}");
                assert!(
                    row.starts_with('─'),
                    "The form {name} at {width} starts with a dash: {row}"
                );
            }
        }
    }

    #[test]
    fn a_row_with_a_line_and_no_part_is_a_run_of_dashes_then_the_time_now() {
        for (name, form) in lined_forms() {
            let (left, right) = form.side_texts().expect("The form draws a line.");
            let row = title_bar("", "", "", NO_LOAD, CLOCK, 40, &form).text;
            let want = format!(
                "{}{left}{CLOCK}{right}─",
                "─".repeat(40 - cells(left) - cells(right) - cells(CLOCK) - 1)
            );
            assert_eq!(row, want, "The form {name}.");
            assert!(row.starts_with('─'), "The form {name}.");
        }
    }

    #[test]
    fn a_row_with_a_line_and_no_room_for_a_part_holds_the_dashes_and_the_time_now() {
        let row = bar(LOAD, 30, &TitleBarLine::Corners).text;
        assert_eq!(row, "───────────────╮14:03:22 UTC╭─");
    }

    #[test]
    fn a_decorated_time_now_that_does_not_fit_gives_the_plain_time_now() {
        for (name, form) in lined_forms() {
            let (left, right) = form.side_texts().expect("The form draws a line.");
            let need = cells(left) + cells(CLOCK) + cells(right) + 2;
            let narrow = u16::try_from(need - 1).expect("The width fits.");
            let row = bar(LOAD, narrow, &form);
            assert_eq!(
                row.text,
                format!("{}{CLOCK}", " ".repeat(usize::from(narrow) - cells(CLOCK))),
                "The form {name} at {narrow}."
            );
            assert!(
                row.kinds.iter().all(|(kind, _)| *kind == BarKind::Plain),
                "The form {name}."
            );
            let exact = bar(LOAD, narrow + 1, &form);
            assert!(exact.text.ends_with('─'), "The form {name}: {}", exact.text);
            assert_eq!(exact.text.chars().next(), Some('─'), "The form {name}.");
        }
    }

    #[test]
    fn a_width_that_the_plain_time_now_does_not_fill_gives_an_empty_row() {
        for (name, form) in forms() {
            for width in 0..12 {
                assert_eq!(bar(LOAD, width, &form).text, "", "{name} {width}");
            }
            assert_eq!(
                bar(LOAD, 12, &form).text,
                CLOCK,
                "The form {name} at 12 cells."
            );
        }
    }

    #[test]
    fn an_empty_part_leaves_no_line_character_behind() {
        for (name, form) in lined_forms() {
            let (left, right) = form.side_texts().expect("The form draws a line.");
            let row = title_bar("", RANGE, "", NO_LOAD, CLOCK, 60, &form).text;
            assert!(
                row.contains(&format!("{left}{RANGE}{right}")),
                "{name}: {row}"
            );
            assert!(!row.contains(&format!("{right}{left}")), "{name}: {row}");
            if name == "space" {
                // A space is also a part of the text, so a count of the side
                // texts tells nothing.
                continue;
            }
            // One part and the time now stand in the row.
            assert_eq!(row.matches(left).count(), 2, "The form {name}: {row}");
            assert_eq!(row.matches(right).count(), 2, "The form {name}: {row}");
            // A row with no title does not start with the corner of a title.
            assert!(row.starts_with('─'), "{name}: {row}");
        }
        let row = title_bar("", RANGE, "", NO_LOAD, CLOCK, 60, &TitleBarLine::Vertical).text;
        assert_eq!(row.matches('│').count(), 1, "{row}");
        assert!(row.starts_with(RANGE), "{row}");
    }

    #[test]
    fn the_form_vertical_holds_a_line_between_the_parts_and_before_the_time_now() {
        let form = TitleBarLine::Vertical;
        let row = bar(NO_LOAD, 80, &form).text;
        assert!(
            row.starts_with("thunderbox │ now-2m to now │ refresh 1000 ms "),
            "{row}"
        );
        assert!(row.ends_with(" │ 14:03:22 UTC"), "{row}");
        assert_eq!(row.matches('│').count(), 3, "{row}");
        let after_last_part = row
            .strip_prefix("thunderbox │ now-2m to now │ refresh 1000 ms")
            .and_then(|rest| rest.strip_suffix("│ 14:03:22 UTC"))
            .expect("The row has this shape.");
        assert!(
            !after_last_part.is_empty() && after_last_part.chars().all(|c| c == ' '),
            "{row}"
        );
        let alone = bar(NO_LOAD, 25, &form).text;
        assert!(
            !alone.contains('│'),
            "A row with no part holds no line: {alone}"
        );
        assert!(alone.ends_with(CLOCK), "{alone}");
    }

    /// Draws a row, and returns the buffer.
    fn drawn(row: &TitleBar, width: u16) -> ratatui::buffer::Buffer {
        let area = Rect::new(0, 0, width, 1);
        let mut buffer = ratatui::buffer::Buffer::empty(area);
        Paragraph::new(row.line(&Theme::default())).render(area, &mut buffer);
        buffer
    }

    /// Returns the colour of a cell that a row draws at `x`.
    fn colour_at(buffer: &ratatui::buffer::Buffer, x: usize) -> ratatui::style::Color {
        buffer[(u16::try_from(x).expect("The width fits."), 0)].fg
    }

    #[test]
    fn the_cells_of_the_line_take_the_border_style_the_title_takes_the_title_style_and_the_rest_takes_none()
     {
        let theme = Theme::default();
        let border = theme.border.fg.expect("The border has a colour.");
        let title = theme.title.fg.expect("The title has a colour.");
        let plain = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 1, 1))[(0, 0)].fg;
        assert_ne!(border, title, "The two styles must differ.");
        assert_ne!(border, plain, "The border must have a colour.");
        for (name, line_chars) in [
            ("corners", "─╮╭"),
            ("square", "─┐┌"),
            ("tees", "─┤├"),
            ("vertical", "│"),
        ] {
            let form = forms()
                .into_iter()
                .find(|(form_name, _)| *form_name == name)
                .expect("The form exists.")
                .1;
            let row = bar(LOAD, 116, &form);
            let buffer = drawn(&row, 116);
            let start = row.text.chars().position(|c| c == 't').expect("A title.");
            for (x, c) in row.text.chars().enumerate() {
                let cell = &buffer[(u16::try_from(x).expect("The width fits."), 0)];
                if (start..start + TITLE.len()).contains(&x) {
                    assert_eq!(cell.fg, title, "The form {name}, cell {x}.");
                    assert!(cell.modifier.contains(Modifier::BOLD), "{name} {x}");
                } else if line_chars.contains(c) {
                    assert_eq!(cell.fg, border, "The form {name}, cell {x}.");
                    assert!(!cell.modifier.contains(Modifier::BOLD), "{name} {x}");
                } else {
                    assert_eq!(cell.fg, plain, "The form {name}, cell {x}, `{c}`.");
                    assert!(cell.modifier.is_empty(), "{name} {x}");
                }
            }
        }
    }

    #[test]
    fn the_spaces_of_the_form_space_and_the_texts_of_a_table_take_the_border_style() {
        let theme = Theme::default();
        let border = theme.border.fg.expect("The border has a colour.");
        let plain = ratatui::buffer::Buffer::empty(Rect::new(0, 0, 1, 1))[(0, 0)].fg;
        // The row is `─ thunderbox ─ now-2m to now ──`.
        let row = bar(NO_LOAD, 116, &TitleBarLine::Space);
        let buffer = drawn(&row, 116);
        for x in [0, 1, 12, 13, 14] {
            assert_eq!(colour_at(&buffer, x), border, "Cell {x} of the form space.");
        }
        // The space between `now-2m` and `to` belongs to the part.
        assert_eq!(row.text.chars().nth(21), Some(' '));
        assert_eq!(colour_at(&buffer, 21), plain);
        // The row is `─┤ thunderbox ├─┤ now-2m to now ├──`.
        let row = bar(NO_LOAD, 116, &table_form());
        let buffer = drawn(&row, 116);
        for x in [0, 1, 2, 13, 14, 15, 16, 17] {
            assert_eq!(colour_at(&buffer, x), border, "Cell {x} of the table.");
        }
        assert_eq!(colour_at(&buffer, 3), theme.title.fg.expect("A colour."));
        assert_eq!(colour_at(&buffer, 18), plain);
    }

    #[test]
    fn the_form_none_draws_the_same_cells_and_the_same_styles_as_adr_0119() {
        let theme = Theme::default();
        for width in [0_u16, 11, 12, 30, 57, 60, 110, 116] {
            let new = bar(LOAD, width, &TitleBarLine::None);
            let area = Rect::new(0, 0, width.max(1), 1);
            let mut buffer = ratatui::buffer::Buffer::empty(area);
            Paragraph::new(new.line(&theme)).render(area, &mut buffer);
            let (text, title_chars) = row_of_adr_0119(TITLE, RANGE, REFRESH, LOAD, CLOCK, width);
            let old_line = Line::from(vec![
                Span::styled(
                    text.chars().take(title_chars).collect::<String>(),
                    theme.title,
                ),
                Span::raw(text.chars().skip(title_chars).collect::<String>()),
            ]);
            let mut old = ratatui::buffer::Buffer::empty(area);
            Paragraph::new(old_line).render(area, &mut old);
            assert_eq!(buffer, old, "Width {width}.");
        }
    }

    #[test]
    fn a_title_of_two_cell_characters_keeps_each_form_at_the_exact_width() {
        let title = "中央処理装置";
        for (name, form) in forms() {
            for width in 0..=100 {
                let row = title_bar(title, RANGE, REFRESH, LOAD, CLOCK, width, &form);
                if !row.text.is_empty() {
                    assert_eq!(
                        cells(&row.text),
                        usize::from(width),
                        "The form {name} at {width}: {}",
                        row.text
                    );
                }
            }
            let row = title_bar(title, RANGE, REFRESH, NO_LOAD, CLOCK, 80, &form);
            assert!(row.text.contains(title), "The form {name}: {}", row.text);
            let line = row.line(&Theme::default());
            let title_span = line
                .spans
                .iter()
                .find(|span| span.content == title)
                .expect("The title stands in a span of its own.");
            assert_eq!(title_span.style, Theme::default().title, "{name}");
        }
    }
}

/// Tests for the footprint of the program in the status row. ADR 0127 in
/// `docs/contributor/adr` records the rules.
#[cfg(test)]
mod footprint_tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::widgets::Widget;

    /// The texts of the two values. They are invented values.
    const CPU: &str = "cpu  17%";
    const MEM: &str = "mem  32Mi";
    /// The footprint of the two invented values. It takes 41 cells.
    const FOOTPRINT: &str = "thunderbox footprint: cpu  17%  mem  32Mi";
    /// The short form of that footprint, which has no label. It takes 19 cells.
    const SHORT: &str = "cpu  17%  mem  32Mi";
    /// The widest terminal that the tests measure.
    const WIDEST: u16 = 220;

    /// The label of the footprint of floc names floc. Its short form holds no
    /// label, so it is the short form of thunderbox. ADR 0203 in
    /// `docs/contributor/adr` records the rule.
    #[test]
    fn the_footprint_of_floc_names_floc_and_its_short_form_holds_no_label() {
        let footprint = footprint_text(Program::Floc, CPU, MEM);
        assert_eq!(footprint, "floc footprint: cpu  17%  mem  32Mi");
        assert_eq!(short_footprint(&footprint), SHORT);
        assert_eq!(
            UsageTexts {
                load: String::new(),
                cpu: CPU.to_string(),
                memory: MEM.to_string(),
            }
            .footprint(Program::Floc),
            footprint
        );
    }

    /// The facts of one status row, and a name for the messages of the tests.
    struct Case {
        name: &'static str,
        facts: StatusFacts<'static>,
    }

    impl Case {
        /// Returns the status text of the width, which is the whole row of a
        /// dashboard that shows no footprint. The test builds it from
        /// [`status_text_of`], [`with_row_key`], and [`with_full_screen_key`],
        /// and not from [`status_row`].
        fn status_text(&self, width: u16) -> String {
            let facts = &self.facts;
            let text = status_text_of(facts, width);
            let text = with_row_key(text, facts.row_panel && !facts.full_screen, width);
            with_full_screen_key(text, facts.full_screen, width)
        }

        /// Returns the status row of the program at the width.
        fn row(&self, width: u16) -> String {
            status_row(&self.facts, width)
        }

        /// Returns the status row of the program for a dashboard that shows no
        /// footprint.
        fn row_with_no_footprint(&self, width: u16) -> String {
            let facts = StatusFacts {
                footprint: "",
                ..self.facts
            };
            status_row(&facts, width)
        }
    }

    /// Returns the facts of a row that holds the list of the keys alone, with
    /// the footprint.
    fn quiet() -> StatusFacts<'static> {
        StatusFacts {
            errors: 0,
            dropped: 0,
            variable: None,
            store: None,
            age: None,
            waits: false,
            behind: None,
            row_panel: false,
            full_screen: false,
            groups: false,
            sorts: false,
            menu: false,
            footprint: FOOTPRINT,
        }
    }

    /// Returns a window that ended before the present moment.
    fn past_window() -> TimeWindow {
        TimeWindow {
            from: 50_400_000,
            to: 50_520_000,
            now: 60_000_000,
        }
    }

    /// Returns a status row for each kind of sentence.
    fn cases() -> Vec<Case> {
        let case = |name, facts| Case { name, facts };
        vec![
            case("the keys alone", quiet()),
            case(
                "the keys and the key of a row panel",
                StatusFacts {
                    row_panel: true,
                    ..quiet()
                },
            ),
            case(
                "one error",
                StatusFacts {
                    errors: 1,
                    ..quiet()
                },
            ),
            case(
                "every sentence",
                StatusFacts {
                    errors: 2,
                    dropped: 3,
                    variable: Some("The variable \"job\" has no choice."),
                    age: Some(Duration::from_secs(7)),
                    waits: true,
                    row_panel: true,
                    ..quiet()
                },
            ),
            case(
                "a held window",
                StatusFacts {
                    behind: Some(Behind::Held(past_window(), ClockZone::Utc)),
                    ..quiet()
                },
            ),
            case(
                "a window that follows the clock",
                StatusFacts {
                    behind: Some(Behind::Following(past_window())),
                    ..quiet()
                },
            ),
            case(
                "the full screen",
                StatusFacts {
                    full_screen: true,
                    ..quiet()
                },
            ),
            case(
                "the full screen of a dashboard with a row panel",
                StatusFacts {
                    full_screen: true,
                    row_panel: true,
                    ..quiet()
                },
            ),
            case(
                "a sentence of wide characters",
                StatusFacts {
                    variable: Some("The variable \"中央処理装置\" has no choice."),
                    ..quiet()
                },
            ),
        ]
    }

    /// Draws a widget in one row of the width, and returns the buffer.
    fn buffer_of(widget: Paragraph<'_>, width: u16) -> Buffer {
        let area = Rect::new(0, 0, width.max(1), 1);
        let mut buffer = Buffer::empty(area);
        widget.render(area, &mut buffer);
        buffer
    }

    /// Draws a row as the program draws the status row, and returns the buffer.
    fn drawn(row: &str, width: u16) -> Buffer {
        buffer_of(status_widget(row.to_string()), width)
    }

    /// Draws a row as one text with no style, and returns the buffer. The
    /// program drew the status row in this way before it showed a footprint.
    fn drawn_plain(row: &str, width: u16) -> Buffer {
        buffer_of(Paragraph::new(row.to_string()), width)
    }

    #[test]
    fn the_footprint_names_the_program_and_puts_two_spaces_between_its_two_values() {
        assert_eq!(footprint_text(Program::Thunderbox, CPU, MEM), FOOTPRINT);
        assert_eq!(cells(FOOTPRINT), 41);
    }

    #[test]
    fn the_texts_of_one_read_give_the_footprint_with_the_share_first_and_the_memory_second() {
        let texts = UsageTexts::new(&Usage {
            load: [1.52, 1.34, 1.2],
            cpu: 17.2,
            memory: 33_554_432.0,
        });
        assert_eq!(texts.footprint(Program::Thunderbox), FOOTPRINT);
    }

    #[test]
    fn a_value_that_is_not_there_shows_nothing_for_that_value() {
        assert_eq!(
            footprint_text(Program::Thunderbox, CPU, ""),
            "thunderbox footprint: cpu  17%"
        );
        assert_eq!(
            footprint_text(Program::Thunderbox, "", MEM),
            "thunderbox footprint: mem  32Mi"
        );
    }

    /// The value that stays keeps its cells. The value is as wide as the same
    /// value in the footprint of two values.
    #[test]
    fn a_value_that_stays_alone_keeps_its_cells() {
        let texts = UsageTexts::new(&Usage {
            load: [1.52, 1.34, 1.2],
            cpu: 0.4,
            memory: 1_024.0,
        });
        assert_eq!(
            footprint_text(Program::Thunderbox, &texts.cpu, ""),
            "thunderbox footprint: cpu   0%"
        );
        assert_eq!(
            footprint_text(Program::Thunderbox, "", &texts.memory),
            "thunderbox footprint: mem   1Ki"
        );
        assert_eq!(cells(&texts.footprint(Program::Thunderbox)), 41);
        assert_eq!(
            cells(short_footprint(&texts.footprint(Program::Thunderbox))),
            19
        );
    }

    #[test]
    fn a_footprint_with_no_value_shows_no_label() {
        assert_eq!(footprint_text(Program::Thunderbox, "", ""), "");
        assert_eq!(UsageTexts::default().footprint(Program::Thunderbox), "");
    }

    /// A number that the machine does not give counts as a value that is there.
    /// It keeps the symbol that ADR 0122 gave it.
    #[test]
    fn a_number_that_the_machine_does_not_give_keeps_its_symbol_in_the_footprint() {
        let texts = UsageTexts::new(&Usage {
            load: [1.52, 1.34, 1.2],
            cpu: f64::NAN,
            memory: f64::NAN,
        });
        assert_eq!(
            texts.footprint(Program::Thunderbox),
            "thunderbox footprint: cpu    —  mem     —"
        );
    }

    #[test]
    fn a_dashboard_with_a_data_source_of_the_kind_sysinfo_shows_the_footprint() {
        let dashboard = Dashboard::from_toml(
            "title = \"machine\"\n[source.m]\nkind = \"sysinfo\"\n[[panel]]\ntitle = \"p\"\nkind = \"stat\"\ngrid = { x = 0, y = 0, w = 24, h = 4 }",
        )
        .expect("The dashboard is correct.");
        let mut usage = OwnUsage::for_dashboard(&dashboard);
        let footprint = usage.texts(0).footprint(Program::Thunderbox);
        assert!(
            footprint.starts_with("thunderbox footprint: cpu "),
            "The label names the program, and not the title `machine`. {footprint}"
        );
        assert!(footprint.contains("  mem "), "{footprint}");
    }

    #[test]
    fn a_dashboard_with_no_data_source_of_the_kind_sysinfo_shows_no_footprint() {
        let dashboard = Dashboard::from_toml(
            "title = \"quiet\"\n[source.t]\nkind = \"testdata\"\n[[panel]]\ntitle = \"p\"\nkind = \"stat\"\ngrid = { x = 0, y = 0, w = 24, h = 4 }",
        )
        .expect("The dashboard is correct.");
        let mut usage = OwnUsage::for_dashboard(&dashboard);
        let footprint = usage.texts(0).footprint(Program::Thunderbox);
        assert_eq!(footprint, "");
        for width in 0..=WIDEST {
            assert_eq!(
                with_footprint(KEYS.to_string(), &footprint, width),
                KEYS,
                "Width {width}."
            );
        }
    }

    #[test]
    fn the_short_form_of_the_footprint_is_the_footprint_with_no_label() {
        assert_eq!(short_footprint(FOOTPRINT), SHORT);
        assert_eq!(cells(SHORT), 19);
    }

    #[test]
    fn the_short_form_draws_one_value_alone_when_the_other_value_is_not_there() {
        assert_eq!(
            short_footprint(&footprint_text(Program::Thunderbox, CPU, "")),
            "cpu  17%"
        );
        assert_eq!(
            short_footprint(&footprint_text(Program::Thunderbox, "", MEM)),
            "mem  32Mi"
        );
        assert_eq!(
            short_footprint(&footprint_text(Program::Thunderbox, "", "")),
            ""
        );
        assert_eq!(short_footprint(""), "");
    }

    #[test]
    fn the_short_form_of_a_number_that_the_machine_does_not_give_keeps_its_symbol() {
        let texts = UsageTexts::new(&Usage {
            load: [1.52, 1.34, 1.2],
            cpu: f64::NAN,
            memory: f64::NAN,
        });
        assert_eq!(
            short_footprint(&texts.footprint(Program::Thunderbox)),
            "cpu    —  mem     —"
        );
    }

    #[test]
    fn the_footprint_ends_at_the_last_cell_of_the_row() {
        let row = with_footprint(KEYS.to_string(), FOOTPRINT, 140);
        assert_eq!(row, format!("{KEYS}{}{FOOTPRINT}", " ".repeat(20)));
        assert_eq!(cells(&row), 140);
        let buffer = drawn(&row, 140);
        assert_eq!(buffer[(139, 0)].symbol(), "i", "The last cell holds `i`.");
        assert_eq!(buffer[(99, 0)].symbol(), "t", "The label starts here.");
    }

    #[test]
    fn the_short_form_ends_at_the_last_cell_of_the_row() {
        let row = with_footprint(KEYS.to_string(), FOOTPRINT, 101);
        assert_eq!(row, format!("{KEYS}{}{SHORT}", " ".repeat(3)));
        assert_eq!(cells(&row), 101);
        let buffer = drawn(&row, 101);
        assert_eq!(buffer[(100, 0)].symbol(), "i", "The last cell holds `i`.");
        assert_eq!(buffer[(82, 0)].symbol(), "c", "The short form starts here.");
    }

    /// The list of the keys takes 79 cells and the footprint takes 41 cells, so
    /// the two and two spaces need 122 cells.
    #[test]
    fn two_spaces_or_more_stand_between_the_status_text_and_the_whole_footprint() {
        assert_eq!(
            with_footprint(KEYS.to_string(), FOOTPRINT, 122),
            format!("{KEYS}  {FOOTPRINT}")
        );
        assert_eq!(
            with_footprint(KEYS.to_string(), FOOTPRINT, 121),
            format!("{KEYS}{}{SHORT}", " ".repeat(23)),
            "One space is not enough for the whole footprint, so the short form draws."
        );
    }

    /// The short form takes 19 cells, so the list of the keys, two spaces, and
    /// the short form need 100 cells.
    #[test]
    fn two_spaces_or_more_stand_between_the_status_text_and_the_short_form() {
        assert_eq!(
            with_footprint(KEYS.to_string(), FOOTPRINT, 100),
            format!("{KEYS}  {SHORT}")
        );
        assert_eq!(
            with_footprint(KEYS.to_string(), FOOTPRINT, 99),
            KEYS,
            "One space is not enough for the short form, so the footprint leaves."
        );
    }

    #[test]
    fn the_whole_footprint_wins_when_it_fits_and_the_short_form_wins_when_only_it_fits() {
        for width in 0..100 {
            let row = with_footprint(KEYS.to_string(), FOOTPRINT, width);
            assert_eq!(row, KEYS, "Width {width}.");
        }
        for width in 100..122 {
            let row = with_footprint(KEYS.to_string(), FOOTPRINT, width);
            assert!(row.ends_with(SHORT), "Width {width}: {row}");
            assert!(!row.contains("thunderbox"), "Width {width}: {row}");
        }
        for width in 122..=WIDEST {
            let row = with_footprint(KEYS.to_string(), FOOTPRINT, width);
            assert!(row.ends_with(FOOTPRINT), "Width {width}: {row}");
        }
    }

    /// The row writes the whole footprint or the short form, and never a part.
    /// A part of the label, or a value that lost a character, is a cut.
    #[test]
    fn the_row_cuts_no_part_of_the_footprint_or_of_its_short_form() {
        for width in 0..=WIDEST {
            let row = with_footprint(KEYS.to_string(), FOOTPRINT, width);
            let tail = row
                .strip_prefix(KEYS)
                .expect("The row starts with the keys.");
            let shown = tail.trim_start();
            assert!(
                shown.is_empty() || shown == FOOTPRINT || shown == SHORT,
                "Width {width} cut a part: {row}"
            );
        }
    }

    /// The status row of a held window drops the list of the keys below 172
    /// cells. The sentence takes 93 cells, so the sentence, two spaces, and the
    /// whole footprint need 136 cells. The short form needs 114 cells.
    #[test]
    fn the_status_text_keeps_its_form_and_the_footprint_takes_the_room_that_stays() {
        let held = StatusFacts {
            behind: Some(Behind::Held(past_window(), ClockZone::Utc)),
            ..quiet()
        };
        let sentence = "The panels hold 14:00:00 to 14:02:00 UTC. \
                        Press f to follow the clock behind, or 0 to return.";
        assert_eq!(status_row(&held, 136), format!("{sentence}  {FOOTPRINT}"));
        assert_eq!(
            status_row(&held, 135),
            format!("{sentence}{}{SHORT}", " ".repeat(23)),
            "The short form draws, and the sentence keeps its complete form."
        );
        assert_eq!(status_row(&held, 114), format!("{sentence}  {SHORT}"));
        assert_eq!(
            status_row(&held, 113),
            sentence,
            "The footprint leaves, and the sentence keeps its complete form."
        );
    }

    /// The list of the keys, the hint of a row panel, and the hint of the full
    /// screen take 106 cells. The row with the whole footprint then needs 149
    /// cells, and the row with the short form needs 127 cells. ADR 0139 in
    /// `docs/contributor/adr` added the hint of the full screen, and ADR 0156
    /// made the list of the keys 4 cells longer.
    #[test]
    fn the_hint_of_a_row_panel_takes_its_room_before_the_footprint() {
        let facts = StatusFacts {
            row_panel: true,
            ..quiet()
        };
        assert_eq!(
            status_row(&facts, 149),
            format!("{KEYS}  {ROW_KEY}  {FULL_SCREEN_KEY}  {FOOTPRINT}")
        );
        assert_eq!(
            status_row(&facts, 148),
            format!(
                "{KEYS}  {ROW_KEY}  {FULL_SCREEN_KEY}{}{SHORT}",
                " ".repeat(23)
            ),
            "The hints stay, and the short form draws."
        );
        assert_eq!(
            status_row(&facts, 127),
            format!("{KEYS}  {ROW_KEY}  {FULL_SCREEN_KEY}  {SHORT}")
        );
        assert_eq!(
            status_row(&facts, 126),
            format!("{KEYS}  {ROW_KEY}  {FULL_SCREEN_KEY}"),
            "The hints stay, and the footprint leaves."
        );
    }

    /// The test measures the smallest width of each form for three kinds of
    /// status text. They are the list of the keys with the hint of the full
    /// screen, the list with both hints, and a held window. A held window
    /// takes no hint, because its sentence ends the row.
    #[test]
    fn the_form_of_the_footprint_changes_at_115_and_137_cells_and_at_127_and_149_with_a_row_panel()
    {
        let form = |facts: &StatusFacts<'_>, width| {
            let row = status_row(facts, width);
            if row.ends_with(FOOTPRINT) {
                "whole"
            } else if row.ends_with(SHORT) {
                "short"
            } else {
                "none"
            }
        };
        let plain = quiet();
        let row_panel = StatusFacts {
            row_panel: true,
            ..quiet()
        };
        let held = StatusFacts {
            behind: Some(Behind::Held(past_window(), ClockZone::Utc)),
            ..quiet()
        };
        for (facts, short_at, whole_at) in
            [(plain, 115, 137), (row_panel, 127, 149), (held, 114, 136)]
        {
            assert_eq!(form(&facts, short_at - 1), "none");
            assert_eq!(form(&facts, short_at), "short");
            assert_eq!(form(&facts, whole_at - 1), "short");
            assert_eq!(form(&facts, whole_at), "whole");
        }
    }

    #[test]
    fn the_status_row_holds_the_status_text_and_the_whole_footprint_or_the_short_form_or_no_footprint_at_every_width_from_0_to_220()
     {
        for case in cases() {
            let (mut whole, mut short, mut hidden) = (0, 0, 0);
            for width in 0..=WIDEST {
                let plain = case.status_text(width);
                let row = case.row(width);
                let name = case.name;
                let room = usize::from(width).saturating_sub(cells(&plain) + 2);
                let expected = if room >= cells(FOOTPRINT) {
                    whole += 1;
                    FOOTPRINT
                } else if room >= cells(SHORT) {
                    short += 1;
                    SHORT
                } else {
                    hidden += 1;
                    assert_eq!(row, plain, "{name} {width}");
                    continue;
                };
                assert_eq!(cells(&row), usize::from(width), "{name} {width}: {row}");
                let gap = row
                    .strip_prefix(plain.as_str())
                    .and_then(|rest| rest.strip_suffix(expected))
                    .unwrap_or_else(|| panic!("{name} {width} cut a part: {row}"));
                assert!(
                    gap.len() >= 2 && gap.chars().all(|c| c == ' '),
                    "{name} {width}: {row}"
                );
            }
            assert!(whole > 0, "{} must show the whole footprint.", case.name);
            assert!(short > 0, "{} must show the short form.", case.name);
            assert!(hidden > 0, "{} must hide the footprint.", case.name);
        }
    }

    #[test]
    fn a_row_with_no_footprint_is_the_status_text_alone_cell_for_cell() {
        for case in cases() {
            for width in 0..=WIDEST {
                let plain = case.status_text(width);
                let row = case.row_with_no_footprint(width);
                assert_eq!(row, plain, "{} {width}", case.name);
                assert_eq!(
                    drawn(&row, width),
                    drawn_plain(&plain, width),
                    "{} {width}",
                    case.name
                );
            }
        }
    }

    /// Each of the six wide characters takes two cells. The text takes 12
    /// cells, so the row with the whole footprint needs 55 cells and the row
    /// with the short form needs 33 cells. A count of characters gives 49 and
    /// 27.
    #[test]
    fn the_status_row_counts_cells_and_a_text_of_wide_characters_never_passes_the_row() {
        let text = "中央処理装置";
        assert_eq!(
            with_footprint(text.to_string(), FOOTPRINT, 55),
            format!("{text}  {FOOTPRINT}")
        );
        assert_eq!(
            with_footprint(text.to_string(), FOOTPRINT, 33),
            format!("{text}  {SHORT}")
        );
        for width in 0..33 {
            assert_eq!(
                with_footprint(text.to_string(), FOOTPRINT, width),
                text,
                "Width {width}."
            );
        }
        for width in 33..=WIDEST {
            let row = with_footprint(text.to_string(), FOOTPRINT, width);
            assert_eq!(cells(&row), usize::from(width), "{row}");
        }
    }

    #[test]
    fn the_footprint_takes_the_style_of_the_status_row() {
        for width in [100, 140] {
            let row = with_footprint(KEYS.to_string(), FOOTPRINT, width);
            let tail = if width == 100 { SHORT } else { FOOTPRINT };
            assert!(row.ends_with(tail), "The row holds the form at {width}.");
            let buffer = drawn(&row, width);
            let style = buffer[(0, 0)].style();
            for x in 0..width {
                assert_eq!(buffer[(x, 0)].style(), style, "Cell {x} at {width}.");
            }
            assert_eq!(
                drawn_plain(KEYS, width)[(0, 0)].style(),
                style,
                "The row with the footprint keeps the style of a row with no footprint."
            );
        }
    }

    /// The first row and the last row of a dashboard that reads this machine,
    /// at three widths. The numbers are invented.
    #[test]
    fn the_two_rows_of_the_program_at_140_100_and_70_cells() {
        let last = |width| status_row(&quiet(), width);
        assert_eq!(
            last(140),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  z full screen     thunderbox footprint: cpu  17%  mem  32Mi"
        );
        assert_eq!(
            last(100),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  z full screen",
            "The hint takes its room first, and the short form needs 115 cells."
        );
        assert_eq!(
            last(70),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range",
            "The list of the keys never leaves, and the terminal cuts it."
        );
    }
}

/// Tests for the keys of the full screen in the status row. The full screen is
/// the state in which one panel fills the whole area of the panels. ADR 0139
/// in `docs/contributor/adr` records the rules.
#[cfg(test)]
mod full_screen_row_tests {
    use super::*;

    /// The footprint of two invented values. It takes 41 cells.
    const FOOTPRINT: &str = "thunderbox footprint: cpu  17%  mem  32Mi";
    /// The short form of that footprint. It takes 19 cells.
    const SHORT: &str = "cpu  17%  mem  32Mi";
    /// The widest terminal that these tests measure.
    const WIDEST: u16 = 180;
    /// The list of the keys of the full screen. It takes 85 cells.
    const FULL_SCREEN_LIST: &str =
        "esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range";

    /// Returns the facts of a row that holds no sentence.
    fn facts(row_panel: bool, full_screen: bool, footprint: &'static str) -> StatusFacts<'static> {
        StatusFacts {
            errors: 0,
            dropped: 0,
            variable: None,
            store: None,
            age: None,
            waits: false,
            behind: None,
            row_panel,
            full_screen,
            groups: false,
            sorts: false,
            menu: false,
            footprint,
        }
    }

    /// Returns the list of the keys and its hints, as the dashboard writes them
    /// at this width. The list itself never leaves a row that holds no
    /// sentence. Each hint follows the one before it, and it shows only while
    /// the row holds it.
    fn keys_of_the_dashboard(row_panel: bool, width: u16) -> String {
        let mut text = KEYS.to_string();
        for (shows, hint) in [(row_panel, "enter fold"), (true, "z full screen")] {
            let longer = format!("{text}  {hint}");
            if !shows {
                continue;
            }
            if longer.chars().count() > usize::from(width) {
                break;
            }
            text = longer;
        }
        text
    }

    /// The exact row of the dashboard at a wide width. The two hints follow
    /// the list of the keys, and the whole footprint stands at the right end.
    #[test]
    fn the_row_of_the_dashboard_holds_the_keys_and_both_hints_and_the_whole_footprint_at_150_cells()
    {
        assert_eq!(
            status_row(&facts(true, false, FOOTPRINT), 150),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  \
             enter fold  z full screen   thunderbox footprint: cpu  17%  mem  32Mi"
        );
        assert_eq!(
            status_row(&facts(false, false, ""), 150),
            "q/esc quit  tab next panel  m marker  r refresh  arrows move  -+ width  0 range  \
             z full screen"
        );
    }

    /// The exact row of the full screen at a wide width. The list of the keys
    /// starts with `esc back`, and neither hint shows.
    #[test]
    fn the_row_of_the_full_screen_starts_with_esc_back_and_holds_no_hint_at_150_cells() {
        assert_eq!(
            status_row(&facts(true, true, FOOTPRINT), 150),
            "esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  \
             0 range                        thunderbox footprint: cpu  17%  mem  32Mi"
        );
        assert_eq!(
            status_row(&facts(false, true, ""), 150),
            "esc back  q quit  tab next panel  m marker  r refresh  arrows move  -+ width  \
             0 range"
        );
    }

    /// The hint of the full screen shows only while the row holds it. It
    /// follows the hint of a row panel when that hint shows. The list of the
    /// keys takes 79 cells, so the hint shows from 94 cells, and from 106 cells
    /// beside the hint of a row panel.
    #[test]
    fn the_hint_of_the_full_screen_shows_only_while_it_fits_at_every_width_from_0_to_180() {
        let mut shown = [0_u16; 2];
        for (case, row_panel) in [false, true].into_iter().enumerate() {
            for width in 0..=WIDEST {
                let row = status_row(&facts(row_panel, false, ""), width);
                assert_eq!(
                    row,
                    keys_of_the_dashboard(row_panel, width),
                    "The row panel is {row_panel}, and the width is {width}."
                );
                if row.ends_with("z full screen") && shown[case] == 0 {
                    shown[case] = width;
                }
            }
        }
        assert_eq!(
            shown,
            [94, 106],
            "The hint must first show at these widths."
        );
    }

    /// The full screen writes no hint at any width. The list of the keys is the
    /// only text of this row, so the row keeps it. A terminal that is narrower
    /// than the list cuts its end.
    #[test]
    fn the_full_screen_writes_no_hint_at_every_width_from_0_to_180() {
        for row_panel in [false, true] {
            for width in 0..=WIDEST {
                assert_eq!(
                    status_row(&facts(row_panel, true, ""), width),
                    FULL_SCREEN_LIST,
                    "The row panel is {row_panel}, and the width is {width}."
                );
            }
        }
    }

    /// The footprint takes the room that the status text and its hints leave.
    /// The test measures the smallest width of the short form and of the whole
    /// footprint for three status texts:
    ///
    /// - the list of the keys and the hint of the full screen, 94 cells;
    /// - the list and both hints, 106 cells;
    /// - the list of the full screen, 85 cells.
    #[test]
    fn the_footprint_takes_its_three_results_after_the_hints_at_every_width_from_0_to_180() {
        for (row_panel, full_screen, short_at, whole_at) in [
            (false, false, 115, 137),
            (true, false, 127, 149),
            (true, true, 106, 128),
        ] {
            let facts = facts(row_panel, full_screen, FOOTPRINT);
            for width in 0..=WIDEST {
                let row = status_row(&facts, width);
                let text = status_row(
                    &StatusFacts {
                        footprint: "",
                        ..facts
                    },
                    width,
                );
                let form = if width >= whole_at {
                    FOOTPRINT
                } else if width >= short_at {
                    SHORT
                } else {
                    assert_eq!(
                        row, text,
                        "No footprint at {width}. {row_panel} {full_screen}"
                    );
                    continue;
                };
                let fill = usize::from(width) - text.chars().count() - form.chars().count();
                assert!(fill >= 2, "Two spaces at least at {width}. {row}");
                assert_eq!(
                    row,
                    format!("{text}{}{form}", " ".repeat(fill)),
                    "The row panel is {row_panel}, the full screen is {full_screen}, and \
                     the width is {width}."
                );
            }
        }
    }

    /// Each sentence keeps its rule on the full screen. The list of the keys
    /// still gives way first, as a whole. The list of the full screen takes 6
    /// cells more, so it gives way on a wider row than the list of the
    /// dashboard.
    #[test]
    fn the_full_screen_keeps_the_rule_of_each_sentence_and_the_list_gives_way_first() {
        let error = StatusFacts {
            errors: 1,
            ..facts(false, true, "")
        };
        assert_eq!(
            status_row(&error, 180),
            format!("1 panel holds an error.    {FULL_SCREEN_LIST}")
        );
        assert_eq!(
            status_row(&error, 111),
            "1 panel holds an error.",
            "The sentence and the list of the full screen need 112 cells."
        );
        assert_eq!(
            status_row(
                &StatusFacts {
                    full_screen: false,
                    groups: false,
                    sorts: false,
                    menu: false,
                    ..error
                },
                111
            ),
            format!("1 panel holds an error.    {KEYS}"),
            "The dashboard keeps its list at the same width, and the hint does not fit."
        );
        let small = StatusFacts {
            dropped: 1,
            ..facts(false, true, "")
        };
        assert_eq!(
            status_row(&small, 180),
            format!("The terminal is too small for 1 panel.    {FULL_SCREEN_LIST}")
        );
    }
}

#[cfg(test)]
mod clock_tests;
