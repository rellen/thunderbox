//! The logger, and the file that tells a service manager to run it.
//!
//! A dashboard keeps the samples of this machine only while it runs. The
//! option `--log` starts a logger, which keeps those samples in the
//! store file while no dashboard runs. A logger draws nothing, and it needs
//! no terminal. It writes one line to the standard error for each change of
//! its state.
//!
//! One program writes the store file at a time. A dashboard program that
//! starts asks the logger for the file. The logger then writes the file,
//! lets it go, and waits. It takes the file again after the dashboard program
//! stops. The data source sysinfo holds the locks of that rule.
//!
//! A service manager is the part of a system that starts a program at a
//! login, and that starts it again after a fault. launchd is the service
//! manager of macOS, and systemd is the service manager of most Linux
//! systems. The option `--service-file` writes the file that tells one of
//! them to run the logger. This module installs nothing, and it starts no
//! program. The module `service` installs that file for the option
//! `--install-logger`. ADR 0219 and ADR 0226 in `docs/contributor/adr` record
//! the rules.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thunderbox_core::{Timestamp, now_ms};
use thunderbox_source_sysinfo::{Logger, SAVE_INTERVAL};

use crate::store_file::{self, Place, STORE_FILE_VARIABLE, StoreArgs, System};
use crate::{LOG_OPTION, STATE_DIR_OPTION, STORE_FILE_OPTION};

/// The time between two reads of the stop signals and of the request of a
/// dashboard program.
///
/// A dashboard program that starts waits for the logger, so this value
/// limits the time that the logger adds to that start.
pub const TICK: Duration = Duration::from_millis(250);

/// The count of the reads in a row with no new sample after which the
/// logger stops with an error.
///
/// The collector takes one sample each second, and the logger reads four
/// times each second. This count is 60 seconds of reads. A logger whose
/// collector stopped would run with no sign, and no person looks at it. The
/// exit code 1 makes a service manager start the logger again. The count
/// does not grow while the machine sleeps, because the logger then does not
/// read.
pub const STALL_TICKS: u32 = 240;

/// The sentence of the error of a logger whose collector takes no more
/// samples.
const STALLED: &str = "The logger took no sample during 60 seconds of its work, so it stops. \
                       A service manager starts it again.";

/// The name that launchd knows the logger by.
pub const LABEL: &str = "io.github.rellen.thunderbox.logger";

/// The name of the unit file of systemd. A unit file is a file that describes
/// one program to systemd.
pub const UNIT: &str = "thunderbox-logger.service";

/// The name of the file in `~/Library/Logs` that holds the lines of the
/// logger on macOS.
pub const LOG_FILE: &str = "thunderbox-logger.log";

/// The comment of each property list that the program writes.
///
/// The options `--install-logger` and `--remove-logger` know a file of the
/// program by this text. A change of the text needs a rule for each older
/// file.
pub const LAUNCHD_MARK: &str = "This file tells launchd to run the logger of thunderbox and floc.";

/// The comment of each unit file that the program writes. It has the same use
/// as [`LAUNCHD_MARK`].
pub const SYSTEMD_MARK: &str = "This file tells systemd to run the logger of thunderbox and floc.";

/// The sentence of the error for a system that has no service manager that
/// the program knows.
pub const NO_MANAGER: &str = "The program writes a service file for macOS and for Linux only.";

/// The start of the line that the logger writes when it takes the store file.
const KEEPS: &str = "The logger keeps the samples of this machine in";

/// The line that the logger writes when it gives the store file to a
/// dashboard program.
const GAVE: &str = "A dashboard program asked for the store file. The logger wrote the file, \
                    and it waits.";

/// The line that the logger writes when another program holds the store
/// file.
const WAITS: &str = "Another program writes the store file. The logger waits.";

/// The line that the logger writes after a write that worked again.
const WROTE_AGAIN: &str = "The logger wrote the store file again.";

/// Returns the text of a moment as a date and a time of day of UTC.
///
/// The form is `2026-12-26 03:12:45 UTC`. The function reads the calendar of
/// the Gregorian rule, which holds the leap years.
fn stamp(at: Timestamp) -> String {
    let seconds = at.div_euclid(1000);
    let (days, second) = (seconds.div_euclid(86_400), seconds.rem_euclid(86_400));
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted.div_euclid(146_097), shifted.rem_euclid(146_097));
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    // The shifted year starts in March, so January and February belong to the
    // next year.
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        second / 3600,
        (second / 60) % 60,
        second % 60
    )
}

/// The count of the reads in a row that found no new sample.
#[derive(Debug, Default)]
struct Watch {
    /// The moment of the newest sample at the last read.
    newest: Option<Timestamp>,
    /// The count of the reads in a row that found that same moment.
    still: u32,
}

impl Watch {
    /// Takes the moment of the newest sample of one read, and returns `true`
    /// when `limit` reads in a row found no new sample.
    fn stalled(&mut self, newest: Option<Timestamp>, limit: u32) -> bool {
        if newest == self.newest {
            self.still = self.still.saturating_add(1);
        } else {
            self.newest = newest;
            self.still = 0;
        }
        self.still >= limit
    }
}

/// The three times of the loop of a logger.
#[derive(Debug, Clone, Copy)]
struct Pace {
    /// The time between two reads of the stop signals and of the request.
    tick: Duration,
    /// The count of the reads in a row with no new sample that stops the
    /// logger.
    stall: u32,
    /// The time between two writes of the store file.
    interval: Duration,
}

/// The times of the logger of the option `--log`.
const PACE: Pace = Pace {
    tick: TICK,
    stall: STALL_TICKS,
    interval: SAVE_INTERVAL,
};

/// What the logger does at this moment.
enum State {
    /// The logger holds the store file and takes samples.
    Logs(Logger),
    /// Another program holds the store file, or a dashboard program asks for
    /// it.
    Waits,
}

/// Runs a logger on the store file at `path` until `stopped` returns a
/// signal.
///
/// `key` is the key of this machine, and `pace` holds the three times of the
/// loop. The function reads `stopped` and the request of a dashboard program
/// at each read. `log` gets one line for each change of the state. The function
/// returns the number of the signal after a last write that worked.
///
/// # Errors
///
/// This function returns the text of an error in three cases:
///
/// - The first try cannot make the folder, a lock file, or a thread. A later
///   fault of that kind gives a line, and the logger tries again.
/// - The last write of the store file returned an error.
/// - The count of reads in a row that `pace` states found no new sample. The
///   function writes the store file before it returns.
fn log_until(
    path: &Path,
    key: &str,
    pace: Pace,
    stopped: &dyn Fn() -> Option<i32>,
    log: &mut dyn FnMut(String),
) -> Result<i32, String> {
    let mut state = State::Waits;
    let mut first = true;
    // The texts of the last lines, so that a fault that stays gives one line.
    let mut waits = false;
    let mut start_fault: Option<String> = None;
    let mut write_fault: Option<String> = None;
    // The count of the lines about the damage that the writes of this logger found.
    let mut damage = 0;
    let mut watch = Watch::default();
    loop {
        if let Some(signal) = stopped() {
            // The stop writes the file one last time.
            let fault = match state {
                State::Logs(mut logger) => {
                    let fault = logger.stop();
                    log_damage(&logger, path, &mut damage, log);
                    fault
                }
                State::Waits => None,
            };
            if let Some(fault) = fault {
                return Err(format!(
                    "The logger cannot write the store file {}: {fault}",
                    path.display()
                ));
            }
            log(format!("The logger got the signal {signal}, and it stops."));
            return Ok(signal);
        }
        state = match state {
            State::Logs(mut logger) if logger.asked() => {
                // The stop writes the file, and it then lets the locks go.
                let fault = logger.stop();
                log_damage(&logger, path, &mut damage, log);
                log(match fault {
                    None => GAVE.to_string(),
                    Some(fault) => format!(
                        "A dashboard program asked for the store file. The logger cannot \
                         write the file: {fault}"
                    ),
                });
                waits = true;
                write_fault = None;
                State::Waits
            }
            State::Logs(mut logger) => {
                if watch.stalled(logger.newest(), pace.stall) {
                    // The stop writes the samples one last time.
                    logger.stop();
                    log_damage(&logger, path, &mut damage, log);
                    return Err(STALLED.to_string());
                }
                log_damage(&logger, path, &mut damage, log);
                let fault = logger.write_fault();
                if fault != write_fault {
                    log(match &fault {
                        Some(fault) => {
                            format!("The logger cannot write the store file: {fault}")
                        }
                        None => WROTE_AGAIN.to_string(),
                    });
                    write_fault = fault;
                }
                State::Logs(logger)
            }
            State::Waits => match Logger::start_every(path, key, pace.interval) {
                Ok(Some(logger)) => {
                    log(format!("{KEEPS} the files of {}.", path.display()));
                    if let Some((fault, bad)) = logger.moved() {
                        log(format!(
                            "The logger cannot read the old store file: {fault} It moved \
                             that file to {}.",
                            bad.display()
                        ));
                    }
                    for fault in logger.day_faults() {
                        log(store_file::day_line(fault, path));
                    }
                    (waits, start_fault) = (false, None);
                    damage = 0;
                    watch = Watch::default();
                    State::Logs(logger)
                }
                Ok(None) => {
                    if !waits {
                        log(WAITS.to_string());
                        waits = true;
                    }
                    State::Waits
                }
                Err(error) => {
                    let fault = format!(
                        "The logger cannot take the store file {}: {error}",
                        path.display()
                    );
                    if first {
                        return Err(fault);
                    }
                    if start_fault.as_ref() != Some(&fault) {
                        log(fault.clone());
                        start_fault = Some(fault);
                    }
                    State::Waits
                }
            },
        };
        first = false;
        std::thread::sleep(pace.tick);
    }
}

/// Logs each fault of a day file that a write of `logger` found and that has no
/// line yet. `logged` counts the faults that have one.
fn log_damage(logger: &Logger, path: &Path, logged: &mut usize, log: &mut dyn FnMut(String)) {
    let faults = logger.day_faults_of_writes();
    for fault in faults.iter().skip(*logged) {
        log(store_file::day_line(fault, path));
    }
    *logged = faults.len();
}

/// Runs the logger of the option `--log` until a stop signal comes.
///
/// `variable` reads a variable of the environment. The function writes each
/// line of the logger to the standard error, with the moment of the line.
/// A write that fails loses the line, and the logger continues.
///
/// A stop signal ends the function with no error, so the program returns 0. A
/// service manager then reads a correct stop, and it does not start the
/// logger again. A dashboard returns 128 plus the number of the signal,
/// because it stops for a person or for a script. ADR 0219 in
/// `docs/contributor/adr` records the difference.
///
/// # Errors
///
/// This function returns the text of an error in these cases:
///
/// - An option or a variable turns the store file off.
/// - No level states a place for the store file.
/// - The system refuses a handler of a stop signal.
/// - [`log_until`] returns an error.
pub fn run(
    args: &StoreArgs,
    variable: impl Fn(&str) -> Option<OsString>,
    key: &str,
) -> Result<(), String> {
    let path = match store_file::place(args, variable, System::THIS, key) {
        Place::File(path) => path,
        Place::Off => return Err(LOGGER_OFF.to_string()),
        Place::NoFolder => return Err(LOGGER_NO_FOLDER.to_string()),
    };
    let signals = crate::stop::Signals::register().map_err(|error| {
        format!("The program cannot register a handler for a stop signal: {error}")
    })?;
    let mut log = |line: String| {
        // A closed standard error must not stop a program that runs with no
        // terminal.
        let _ = writeln!(std::io::stderr().lock(), "{} {line}", stamp(now_ms()));
    };
    log_until(&path, key, PACE, &|| signals.seen(), &mut log).map(|_| ())
}

/// The sentence of the error when a person asks for a logger, and an option
/// or a variable turns the store file off.
pub const LOGGER_OFF: &str = "The logger needs the store file. Remove the option --no-store \
     and the variable THUNDERBOX_NO_STORE.";

/// The sentence of the error when a person asks for a logger, no level
/// states a place, and the system gives no home folder.
pub const LOGGER_NO_FOLDER: &str = "The program finds no folder for the store file. Give the \
     option --store-file or the option --state-dir.";

/// The option of the store file that a service file gives to the logger.
///
/// A service manager starts the logger with an environment and a folder of
/// its own. The service file therefore states the place as an absolute path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pinned {
    /// The option `--store-file`, with the whole path of the file.
    File(PathBuf),
    /// The option `--state-dir`, with the folder of the file.
    Folder(PathBuf),
}

/// Returns the option of the store file that a service file states.
///
/// The arguments are the arguments of [`store_file::place`]. `folder` is the
/// folder of the program at this moment, and a relative path starts there.
/// The function returns the place that [`store_file::place`] gives, with
/// these rules:
///
/// - A person who names the whole file gets the option `--store-file`. The
///   option `--store-file` and the variable `THUNDERBOX_STORE_FILE` name it.
/// - Each other place gives the option `--state-dir` with the folder of the
///   file. The name of the file then follows the host name at each start, as
///   it does for a dashboard.
///
/// # Errors
///
/// This function returns [`LOGGER_OFF`] when the store file is off, and
/// [`LOGGER_NO_FOLDER`] when no level gives a place.
pub fn pinned(
    args: &StoreArgs,
    variable: impl Fn(&str) -> Option<OsString>,
    system: System,
    key: &str,
    folder: &Path,
) -> Result<Pinned, &'static str> {
    let path = match store_file::place(args, &variable, system, key) {
        Place::Off => return Err(LOGGER_OFF),
        Place::NoFolder => return Err(LOGGER_NO_FOLDER),
        Place::File(path) => folder.join(path),
    };
    let from_variable = || variable(STORE_FILE_VARIABLE).is_some_and(|value| !value.is_empty());
    let names_file = args.file.is_some() || (args.folder.is_none() && from_variable());
    if names_file {
        return Ok(Pinned::File(path));
    }
    Ok(Pinned::Folder(
        path.parent().map(PathBuf::from).unwrap_or(path),
    ))
}

/// A path that a service file cannot hold.
#[derive(Debug, PartialEq, Eq)]
pub struct NotText(PathBuf);

impl std::fmt::Display for NotText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "A service file cannot hold the path {}, because the path is not text or it \
             holds a control character.",
            self.0.display()
        )
    }
}

/// Returns the text of a path that a service file can hold.
///
/// # Errors
///
/// This function returns an error for a path that is not UTF-8 text, and for
/// a path that holds a control character. A new line is such a character, and
/// it would end a line of a unit file.
fn text_of(path: &Path) -> Result<&str, NotText> {
    path.to_str()
        .filter(|text| !text.chars().any(char::is_control))
        .ok_or_else(|| NotText(path.to_path_buf()))
}

/// Returns `text` in the form that the text of an XML element holds.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Returns `text` as one quoted word of the line `ExecStart` of a unit file.
///
/// Inside a quoted word, systemd reads a back slash and a quote mark as an
/// escape. It reads a per cent sign as the start of a specifier, and a dollar
/// sign as the start of a variable. The function doubles each one, or it puts
/// a back slash before it. The manual pages `systemd.syntax` and
/// `systemd.service` state those rules.
fn unit_word(text: &str) -> String {
    let mut word = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' | '"' => {
                word.push('\\');
                word.push(c);
            }
            '%' | '$' => {
                word.push(c);
                word.push(c);
            }
            _ => word.push(c),
        }
    }
    word.push('"');
    word
}

/// Returns the option of the store file and its value, as a service file
/// states them.
fn option_of(pinned: &Pinned) -> (&'static str, &Path) {
    match pinned {
        Pinned::File(path) => (STORE_FILE_OPTION, path),
        Pinned::Folder(path) => (STATE_DIR_OPTION, path),
    }
}

/// Returns the property list that tells launchd to run the logger.
///
/// A property list is the XML file that launchd reads for one program.
/// `program` is the path of the program, and `log` is the file that gets the
/// lines of the logger. The file states these rules:
///
/// - `RunAtLoad` starts the logger when launchd loads the file, which is
///   also each login.
/// - `KeepAlive` with `SuccessfulExit` set to false starts the logger again
///   after each exit code other than 0, and after a crash. A stop signal gives
///   the code 0, so a person can stop the logger.
///
/// The file states no priority. ADR 0219 in `docs/contributor/adr` records
/// the measurement: a low priority made samples late, and it made the start
/// of a dashboard slower.
///
/// # Errors
///
/// This function returns an error for a path that [`text_of`] refuses.
pub fn launchd(program: &Path, pinned: &Pinned, log: Option<&Path>) -> Result<String, NotText> {
    let (option, value) = option_of(pinned);
    let mut text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <!--\n  \
         {LAUNCHD_MARK}\n  \
         Save it as ~/Library/LaunchAgents/{LABEL}.plist.\n  \
         The page \"Log this machine while no dashboard runs\" of the documents\n  \
         gives the commands that start, stop, and remove the logger.\n\
         -->\n\
         <plist version=\"1.0\">\n\
         <dict>\n    \
         <key>Label</key>\n    \
         <string>{LABEL}</string>\n    \
         <key>ProgramArguments</key>\n    \
         <array>\n        \
         <string>{program}</string>\n        \
         <string>{LOG_OPTION}</string>\n        \
         <string>{option}</string>\n        \
         <string>{value}</string>\n    \
         </array>\n    \
         <key>RunAtLoad</key>\n    \
         <true/>\n    \
         <key>KeepAlive</key>\n    \
         <dict>\n        \
         <key>SuccessfulExit</key>\n        \
         <false/>\n    \
         </dict>\n",
        program = xml(text_of(program)?),
        value = xml(text_of(value)?),
    );
    if let Some(log) = log {
        // A write to a `String` returns no error.
        let _ = write!(
            text,
            "    <key>StandardErrorPath</key>\n    <string>{}</string>\n",
            xml(text_of(log)?)
        );
    }
    text.push_str("</dict>\n</plist>\n");
    Ok(text)
}

/// Returns the unit file that tells systemd to run the logger for one
/// user.
///
/// `program` is the path of the program. The file states these rules:
///
/// - `Restart=on-failure` starts the logger again after an exit code other
///   than 0, and after a crash. A stop signal gives the code 0, so a person
///   can stop the logger.
/// - `RestartSec=30` waits 30 seconds before each new start.
/// - `WantedBy=default.target` starts the logger at each login, after a
///   person turns the unit on.
///
/// The file states no priority, as the file of launchd states none. systemd
/// keeps the lines of the logger in its journal.
///
/// # Errors
///
/// This function returns an error for a path that [`text_of`] refuses.
pub fn systemd(program: &Path, pinned: &Pinned) -> Result<String, NotText> {
    let (option, value) = option_of(pinned);
    Ok(format!(
        "# {SYSTEMD_MARK}\n\
         # Save it as ~/.config/systemd/user/{UNIT}.\n\
         # The page \"Log this machine while no dashboard runs\" of the documents\n\
         # gives the commands that start, stop, and remove the logger.\n\
         \n\
         [Unit]\n\
         Description=Logger of thunderbox and floc\n\
         \n\
         [Service]\n\
         ExecStart={program} {LOG_OPTION} {option} {value}\n\
         Restart=on-failure\n\
         RestartSec=30\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        program = unit_word(text_of(program)?),
        value = unit_word(text_of(value)?),
    ))
}

/// Returns the service file of the option `--service-file` for `system`.
///
/// `args` holds the options of the store file, and `variable` reads a
/// variable of the environment. `key` is the key of this machine. `program`
/// is the path of the program that runs, and `folder` is its folder at this
/// moment. The file names the program and the place of the store file as
/// absolute paths. A service manager starts the logger with an environment
/// and a folder of its own. [`pinned`] states which option the file holds.
///
/// On macOS, the file sends the lines of the logger to the file
/// `thunderbox-logger.log` in `~/Library/Logs`. It states no such file when
/// the variable `HOME` is not set.
///
/// # Errors
///
/// This function returns the text of an error in these cases:
///
/// - The system is not macOS and not Linux.
/// - [`pinned`] returns an error.
/// - A path is not text that a service file can hold.
pub fn service_file(
    args: &StoreArgs,
    variable: impl Fn(&str) -> Option<OsString>,
    system: System,
    key: &str,
    program: &Path,
    folder: &Path,
) -> Result<String, String> {
    if system == System::Other {
        return Err(NO_MANAGER.to_string());
    }
    let pinned = pinned(args, &variable, system, key, folder)?;
    let program = folder.join(program);
    let text = if system == System::MacOs {
        let log = variable("HOME")
            .filter(|home| !home.is_empty())
            .map(|home| {
                folder
                    .join(home)
                    .join("Library")
                    .join("Logs")
                    .join(LOG_FILE)
            });
        launchd(&program, &pinned, log.as_deref())
    } else {
        systemd(&program, &pinned)
    };
    text.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use thunderbox_source_sysinfo::{StoreFileState, SysinfoSource, store_file_name};

    const KEY: &str = "test-machine";

    /// The limit of a wait that must end by itself.
    const LONG: Duration = Duration::from_secs(60);

    /// The time between two reads of a test.
    const FAST: Duration = Duration::from_millis(5);

    /// The times of a logger of a test. The logger writes the store file
    /// only at its stop and for a request, and no count of reads stops it.
    const QUIET: Pace = Pace {
        tick: FAST,
        stall: u32::MAX,
        interval: Duration::from_secs(3600),
    };

    #[test]
    fn the_stamp_of_a_line_is_the_date_and_the_time_of_utc() {
        for (at, text) in [
            (0, "1970-01-01 00:00:00 UTC"),
            (951_868_799_000, "2000-02-29 23:59:59 UTC"),
            (1_740_787_200_000, "2025-03-01 00:00:00 UTC"),
            (1_798_254_765_000, "2026-12-26 03:12:45 UTC"),
            (1_798_254_765_999, "2026-12-26 03:12:45 UTC"),
            (-1, "1969-12-31 23:59:59 UTC"),
        ] {
            assert_eq!(stamp(at), text, "The moment {at} must give that text.");
        }
    }

    /// A folder for one test under the temporary folder of the system. The
    /// folder leaves when the value drops.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("thunderbox-log-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }

        /// The store file in a folder that does not exist yet.
        fn file(&self) -> PathBuf {
            self.0.join("state").join(store_file_name(KEY))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A logger that runs on a thread of the test.
    struct Running {
        stop: Arc<AtomicBool>,
        lines: Arc<Mutex<Vec<String>>>,
        thread: Option<std::thread::JoinHandle<Result<i32, String>>>,
    }

    impl Running {
        fn start(path: &Path) -> Self {
            Self::start_with(path, QUIET)
        }

        fn start_with(path: &Path, pace: Pace) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let lines = Arc::new(Mutex::new(Vec::new()));
            let thread = {
                let (stop, lines, path) =
                    (Arc::clone(&stop), Arc::clone(&lines), path.to_path_buf());
                std::thread::spawn(move || {
                    log_until(
                        &path,
                        KEY,
                        pace,
                        &|| stop.load(Ordering::SeqCst).then_some(15),
                        &mut |line| lines.lock().unwrap().push(line),
                    )
                })
            };
            Self {
                stop,
                lines,
                thread: Some(thread),
            }
        }

        /// Returns the count of the lines that start with `start`.
        fn count(&self, start: &str) -> usize {
            let lines = self.lines.lock().unwrap();
            lines.iter().filter(|line| line.starts_with(start)).count()
        }

        /// Waits until the logger wrote `count` lines that start with
        /// `start`.
        fn wait_for(&self, start: &str, count: usize) {
            let begin = Instant::now();
            while self.count(start) < count {
                assert!(
                    begin.elapsed() < LONG,
                    "The logger did not write the line {start:?} {count} times. It wrote \
                     {:?}.",
                    self.lines.lock().unwrap()
                );
                std::thread::sleep(FAST);
            }
        }

        /// Stops the logger, and returns the result of its loop.
        fn stop(mut self) -> Result<i32, String> {
            self.stop.store(true, Ordering::SeqCst);
            self.thread
                .take()
                .expect("The thread runs.")
                .join()
                .expect("The loop must not panic.")
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }

    #[test]
    fn a_stop_signal_makes_the_logger_write_the_store_file_and_return_the_signal() {
        let scratch = Scratch::new("stop");
        let path = scratch.file();
        // The first sample comes about one second after the start. A machine under
        // load can need more time, so each try waits longer.
        for seconds in [2, 4, 8, 16] {
            let running = Running::start(&path);
            running.wait_for(KEEPS, 1);
            std::thread::sleep(Duration::from_secs(seconds));
            assert!(
                !holds_samples(&path),
                "This logger writes only at its stop, so no file exists yet."
            );
            assert_eq!(running.stop(), Ok(15));
            if holds_samples(&path) {
                return;
            }
        }
        panic!("The stop of the logger must write its samples.");
    }

    #[test]
    fn the_logger_gives_the_store_file_to_a_dashboard_and_takes_it_again() {
        let scratch = Scratch::new("handoff");
        let path = scratch.file();
        let running = Running::start(&path);
        running.wait_for(KEEPS, 1);
        let dashboard = SysinfoSource::new();
        let opened = dashboard.open_store_file(&path, KEY);
        assert!(
            matches!(opened, StoreFileState::Kept { moved: None, .. }),
            "The dashboard must get the store file from the logger. It got {opened:?}."
        );
        running.wait_for(GAVE, 1);
        assert_eq!(
            running.count(KEEPS),
            1,
            "The logger must not take the file while the dashboard holds it."
        );
        dashboard.close_store_file();
        running.wait_for(KEEPS, 2);
        assert_eq!(running.stop(), Ok(15));
    }

    #[test]
    fn a_logger_waits_for_a_dashboard_that_holds_the_store_file_at_its_start() {
        let scratch = Scratch::new("late");
        let path = scratch.file();
        let dashboard = SysinfoSource::new();
        assert!(matches!(
            dashboard.open_store_file(&path, KEY),
            StoreFileState::Kept { .. }
        ));
        let running = Running::start(&path);
        running.wait_for(WAITS, 1);
        assert_eq!(running.count(KEEPS), 0);
        dashboard.close_store_file();
        running.wait_for(KEEPS, 1);
        assert_eq!(
            running.count(WAITS),
            1,
            "A state that stays must give one line."
        );
        assert_eq!(running.stop(), Ok(15));
    }

    /// Returns the day files of the present UTC day and of the next one.
    fn day_files_of(path: &Path) -> [PathBuf; 2] {
        [0, 86_400_000].map(|later| {
            let date = &stamp(now_ms() + later)[..10];
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".{date}"));
            PathBuf::from(name)
        })
    }

    /// Returns `true` when a day file holds some bytes.
    fn holds_samples(path: &Path) -> bool {
        let mut files = day_files_of(path).into_iter();
        files.any(|file| std::fs::metadata(file).is_ok_and(|about| about.len() > 0))
    }

    /// Puts a folder at the place of each day file that the logger can write, so
    /// each write returns an error.
    ///
    /// The logger can make the file again between the two calls, so the function
    /// tries again.
    fn stop_the_writes(path: &Path) {
        let begin = Instant::now();
        for file in day_files_of(path) {
            let _ = std::fs::remove_file(&file);
            while let Err(error) = std::fs::create_dir(&file) {
                assert!(
                    error.kind() == std::io::ErrorKind::AlreadyExists && begin.elapsed() < LONG,
                    "The test cannot make the folder. {error}"
                );
                let _ = std::fs::remove_file(&file);
            }
        }
    }

    /// A folder at the place of the day file stops each write.
    #[test]
    fn a_write_that_returns_an_error_gives_one_line_and_the_next_good_write_gives_one() {
        const CANNOT: &str = "The logger cannot write the store file: ";
        let scratch = Scratch::new("write-fault");
        let path = scratch.file();
        let pace = Pace {
            interval: Duration::from_millis(20),
            ..QUIET
        };
        let running = Running::start_with(&path, pace);
        running.wait_for(KEEPS, 1);
        stop_the_writes(&path);
        running.wait_for(CANNOT, 1);
        // Some more writes return the same error in this time.
        std::thread::sleep(Duration::from_millis(200));
        for file in day_files_of(&path) {
            std::fs::remove_dir(file).unwrap();
        }
        running.wait_for(WROTE_AGAIN, 1);
        assert_eq!(
            running.count(CANNOT),
            1,
            "A fault that stays must give one line."
        );
        assert_eq!(running.stop(), Ok(15));
    }

    /// Puts bytes that are no chunk before the chunks of each day file.
    fn damage_the_files(path: &Path) {
        for file in day_files_of(path) {
            if let Ok(whole) = std::fs::read(&file) {
                let bytes = [&b"damage"[..], &whole].concat();
                std::fs::write(&file, bytes).unwrap();
            }
        }
    }

    #[test]
    fn damage_that_a_write_finds_gives_one_line_in_the_log() {
        const DAMAGE: &str = "The program found damage in the day file ";
        let scratch = Scratch::new("damage");
        let path = scratch.file();
        let pace = Pace {
            interval: Duration::from_millis(300),
            ..QUIET
        };
        let running = Running::start_with(&path, pace);
        running.wait_for(KEEPS, 1);
        let begin = Instant::now();
        while !holds_samples(&path) {
            assert!(begin.elapsed() < LONG, "The logger must write a file.");
            std::thread::sleep(FAST);
        }
        assert_eq!(running.count(DAMAGE), 0);
        damage_the_files(&path);
        running.wait_for(DAMAGE, 1);
        // Some more writes run in this time, and the file is whole again.
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(running.count(DAMAGE), 1, "One fault must give one line.");
        assert_eq!(running.stop(), Ok(15));
    }

    #[test]
    fn damage_that_the_last_write_finds_gives_a_line_before_the_stop() {
        const DAMAGE: &str = "The program found damage in the day file ";
        let scratch = Scratch::new("last-damage");
        let path = scratch.file();
        for seconds in [2, 4, 8, 16] {
            // Each run writes only at its stop. The first one makes the file.
            let running = Running::start(&path);
            running.wait_for(KEEPS, 1);
            std::thread::sleep(Duration::from_secs(seconds));
            damage_the_files(&path);
            let lines = Arc::clone(&running.lines);
            assert_eq!(running.stop(), Ok(15));
            let lines = lines.lock().unwrap();
            if lines.iter().any(|line| line.starts_with(DAMAGE)) {
                return;
            }
        }
        panic!("The damage of the last write must give a line.");
    }

    #[test]
    fn damage_that_the_write_for_a_dashboard_finds_gives_a_line() {
        const DAMAGE: &str = "The program found damage in the day file ";
        let scratch = Scratch::new("handoff-damage");
        let path = scratch.file();
        for seconds in [2, 4, 8, 16] {
            // The first run makes the file, at its stop.
            let running = Running::start(&path);
            running.wait_for(KEEPS, 1);
            std::thread::sleep(Duration::from_secs(seconds));
            damage_the_files(&path);
            let dashboard = SysinfoSource::new();
            let opened = dashboard.open_store_file(&path, KEY);
            assert!(matches!(opened, StoreFileState::Kept { .. }), "{opened:?}");
            running.wait_for(GAVE, 1);
            let count = running.count(DAMAGE);
            dashboard.close_store_file();
            assert_eq!(running.stop(), Ok(15));
            if count == 1 {
                return;
            }
        }
        panic!("The damage of the write for a dashboard must give a line.");
    }

    #[test]
    fn a_last_write_that_returns_an_error_is_the_error_of_the_logger() {
        let scratch = Scratch::new("last-write");
        let path = scratch.file();
        let pace = Pace {
            interval: Duration::from_millis(20),
            ..QUIET
        };
        let running = Running::start_with(&path, pace);
        running.wait_for(KEEPS, 1);
        stop_the_writes(&path);
        // The samples of this write wait for the next one, which is the last.
        running.wait_for("The logger cannot write the store file: ", 1);
        let error = running
            .stop()
            .expect_err("The logger must report the write.");
        assert!(
            error.starts_with("The logger cannot write the store file "),
            "{error}"
        );
    }

    #[test]
    fn a_logger_that_cannot_make_the_folder_at_its_start_returns_an_error() {
        let scratch = Scratch::new("no-folder");
        std::fs::create_dir_all(&scratch.0).unwrap();
        let blocker = scratch.0.join("file");
        std::fs::write(&blocker, b"").unwrap();
        // A file stands where the folder must be.
        let path = blocker.join("state").join(store_file_name(KEY));
        // The stop after 10 seconds ends a loop that returns no error.
        let start = Instant::now();
        let stopped = || (start.elapsed() > Duration::from_secs(10)).then_some(15);
        let result = log_until(&path, KEY, QUIET, &stopped, &mut |_| {});
        let error = result.expect_err("The logger must not start.");
        assert!(
            error.starts_with("The logger cannot take the store file "),
            "{error}"
        );
    }

    #[test]
    fn a_watch_counts_the_reads_in_a_row_that_found_no_new_sample() {
        let mut watch = Watch::default();
        let reads = [
            (None, false),
            (None, true),
            (Some(1000), false),
            (Some(1000), false),
            (Some(2000), false),
            (Some(2000), false),
            (Some(2000), true),
            (Some(2000), true),
            (Some(1000), false),
        ];
        for (step, (newest, stalled)) in reads.into_iter().enumerate() {
            assert_eq!(
                watch.stalled(newest, 2),
                stalled,
                "The read {step} with the newest sample {newest:?} must give that answer."
            );
        }
    }

    #[test]
    fn the_limit_of_the_reads_with_no_new_sample_is_the_time_of_the_sentence() {
        assert_eq!(TICK * STALL_TICKS, Duration::from_secs(60));
        assert!(STALLED.contains(" 60 seconds "), "{STALLED}");
    }

    /// The limit of one read stops the logger at a read that finds no new
    /// sample. The collector takes one sample each second, and a read comes
    /// each 5 ms, so such a read comes.
    #[test]
    fn a_logger_that_gets_no_new_sample_returns_an_error_and_lets_the_locks_go() {
        let scratch = Scratch::new("stall");
        let path = scratch.file();
        // The stop after 10 seconds ends a loop that returns no error.
        let start = Instant::now();
        let stopped = || (start.elapsed() > Duration::from_secs(10)).then_some(15);
        let pace = Pace { stall: 1, ..QUIET };
        let result = log_until(&path, KEY, pace, &stopped, &mut |_| {});
        assert_eq!(result, Err(STALLED.to_string()));
        let dashboard = SysinfoSource::new();
        assert!(
            matches!(
                dashboard.open_store_file(&path, KEY),
                StoreFileState::Kept { moved: None, .. }
            ),
            "The logger must let the locks go."
        );
    }

    #[test]
    fn the_help_text_states_the_interval_of_the_writes() {
        let seconds = SAVE_INTERVAL.as_secs();
        for text in [
            format!("writes the new samples each {seconds} seconds and at the exit"),
            format!("writes the new samples each {seconds} seconds and at its stop"),
        ] {
            let help = crate::HELP.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(help.contains(&text), "The help text must state: {text}");
        }
    }

    fn folder_of(path: &str) -> Pinned {
        Pinned::Folder(PathBuf::from(path))
    }

    #[test]
    fn the_file_of_launchd_names_the_program_the_options_and_the_rules_of_a_restart() {
        let text = launchd(
            Path::new("/Users/alex/.cargo/bin/floc"),
            &folder_of("/Users/alex/Library/Application Support/thunderbox"),
            Some(Path::new("/Users/alex/Library/Logs/thunderbox-logger.log")),
        )
        .expect("Each path is text.");
        let body = text
            .split_once("-->\n")
            .expect("The file must hold a comment.")
            .1;
        assert_eq!(
            body,
            "<plist version=\"1.0\">
<dict>
    <key>Label</key>
    <string>io.github.rellen.thunderbox.logger</string>
    <key>ProgramArguments</key>
    <array>
        <string>/Users/alex/.cargo/bin/floc</string>
        <string>--log</string>
        <string>--state-dir</string>
        <string>/Users/alex/Library/Application Support/thunderbox</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <dict>
        <key>SuccessfulExit</key>
        <false/>
    </dict>
    <key>StandardErrorPath</key>
    <string>/Users/alex/Library/Logs/thunderbox-logger.log</string>
</dict>
</plist>
"
        );
        assert!(
            text.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist "),
            "{text}"
        );
        let comment = text
            .split_once("<!--")
            .unwrap()
            .1
            .split_once("-->")
            .unwrap()
            .0;
        assert!(
            !comment.contains("--"),
            "A comment of XML must not hold two dashes. {comment}"
        );
    }

    #[test]
    fn the_file_of_launchd_with_no_log_states_no_path_of_the_standard_error() {
        let text = launchd(Path::new("/bin/floc"), &folder_of("/state"), None).unwrap();
        assert!(!text.contains("StandardErrorPath"), "{text}");
        assert!(text.ends_with("<false/>\n    </dict>\n</dict>\n</plist>\n"));
    }

    #[test]
    fn the_file_of_launchd_writes_each_mark_of_xml_as_an_entity() {
        let text = launchd(
            Path::new("/opt/a&b/floc"),
            &Pinned::File(PathBuf::from("/data/<day>.bin.gz")),
            Some(Path::new("/logs/a&b.log")),
        )
        .unwrap();
        for line in [
            "        <string>/opt/a&amp;b/floc</string>\n",
            "        <string>--store-file</string>\n        <string>/data/&lt;day&gt;.bin.gz</string>\n",
            "    <string>/logs/a&amp;b.log</string>\n",
        ] {
            assert!(text.contains(line), "The file must hold {line:?}. {text}");
        }
    }

    #[test]
    fn the_unit_file_of_systemd_names_the_program_the_options_and_the_rules_of_a_restart() {
        let text = systemd(
            Path::new("/home/alex/.cargo/bin/floc"),
            &folder_of("/home/alex/.local/state/thunderbox"),
        )
        .expect("Each path is text.");
        assert_eq!(
            text,
            "# This file tells systemd to run the logger of thunderbox and floc.
# Save it as ~/.config/systemd/user/thunderbox-logger.service.
# The page \"Log this machine while no dashboard runs\" of the documents
# gives the commands that start, stop, and remove the logger.

[Unit]
Description=Logger of thunderbox and floc

[Service]
ExecStart=\"/home/alex/.cargo/bin/floc\" --log --state-dir \"/home/alex/.local/state/thunderbox\"
Restart=on-failure
RestartSec=30

[Install]
WantedBy=default.target
"
        );
    }

    #[test]
    fn the_unit_file_of_systemd_keeps_each_character_that_systemd_reads_as_a_rule() {
        let text = systemd(
            Path::new("/opt/my tools/50%/floc"),
            &Pinned::File(PathBuf::from("/data/a\"b\\c$d.bin.gz")),
        )
        .unwrap();
        assert!(
            text.contains(
                "ExecStart=\"/opt/my tools/50%%/floc\" --log --store-file \
                 \"/data/a\\\"b\\\\c$$d.bin.gz\"\n"
            ),
            "{text}"
        );
    }

    #[test]
    fn a_service_file_refuses_a_path_that_it_cannot_hold() {
        use std::os::unix::ffi::OsStrExt;
        let not_text = Path::new(std::ffi::OsStr::from_bytes(b"/opt/\xff/floc"));
        let two_lines = Path::new("/opt/a\nb/floc");
        for bad in [not_text, two_lines] {
            assert_eq!(
                systemd(bad, &folder_of("/state")),
                Err(NotText(bad.to_path_buf()))
            );
            assert_eq!(
                launchd(bad, &folder_of("/state"), None),
                Err(NotText(bad.to_path_buf()))
            );
            assert_eq!(
                systemd(Path::new("/bin/floc"), &Pinned::Folder(bad.to_path_buf())),
                Err(NotText(bad.to_path_buf()))
            );
            assert_eq!(
                launchd(Path::new("/bin/floc"), &folder_of("/state"), Some(bad)),
                Err(NotText(bad.to_path_buf()))
            );
        }
    }

    /// Returns a reader of the variables that holds `pairs`.
    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |name| {
            pairs
                .iter()
                .find(|(own, _)| *own == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    const HOME: (&str, &str) = ("HOME", "/home/alex");

    fn args(no_store: bool, file: Option<&str>, folder: Option<&str>) -> StoreArgs {
        StoreArgs {
            no_store,
            file: file.map(PathBuf::from),
            folder: folder.map(PathBuf::from),
        }
    }

    fn pin(
        args: &StoreArgs,
        pairs: &'static [(&'static str, &'static str)],
    ) -> Result<Pinned, &'static str> {
        pinned(
            args,
            env(pairs),
            System::Linux,
            KEY,
            Path::new("/work/here"),
        )
    }

    #[test]
    fn a_service_file_states_the_default_folder_as_an_absolute_folder() {
        assert_eq!(
            pin(&StoreArgs::default(), &[HOME]),
            Ok(folder_of("/home/alex/.local/state/thunderbox")),
            "The name of the file must follow the host name at each start."
        );
    }

    #[test]
    fn a_service_file_states_the_folder_of_the_option_and_of_the_variable() {
        assert_eq!(
            pin(&args(false, None, Some("/data/state")), &[HOME]),
            Ok(folder_of("/data/state"))
        );
        assert_eq!(
            pin(
                &StoreArgs::default(),
                &[HOME, (store_file::STATE_DIR_VARIABLE, "/var/state")]
            ),
            Ok(folder_of("/var/state")),
            "The service manager does not hold the variable, so the file must state it."
        );
    }

    #[test]
    fn a_service_file_states_the_whole_file_that_a_person_names() {
        assert_eq!(
            pin(&args(false, Some("/data/a.bin.gz"), None), &[HOME]),
            Ok(Pinned::File(PathBuf::from("/data/a.bin.gz")))
        );
        assert_eq!(
            pin(
                &StoreArgs::default(),
                &[HOME, (STORE_FILE_VARIABLE, "/var/b.bin.gz")]
            ),
            Ok(Pinned::File(PathBuf::from("/var/b.bin.gz")))
        );
        assert_eq!(
            pin(&StoreArgs::default(), &[HOME, (STORE_FILE_VARIABLE, "")]),
            Ok(folder_of("/home/alex/.local/state/thunderbox")),
            "An empty variable names no file."
        );
    }

    #[test]
    fn the_folder_of_the_command_line_wins_over_the_file_of_the_variable_in_a_service_file() {
        assert_eq!(
            pin(
                &args(false, None, Some("/data/state")),
                &[HOME, (STORE_FILE_VARIABLE, "/var/b.bin.gz")]
            ),
            Ok(folder_of("/data/state"))
        );
    }

    #[test]
    fn a_service_file_makes_a_relative_path_absolute() {
        assert_eq!(
            pin(&args(false, None, Some("state")), &[HOME]),
            Ok(folder_of("/work/here/state"))
        );
        assert_eq!(
            pin(&args(false, Some("a.bin.gz"), None), &[HOME]),
            Ok(Pinned::File(PathBuf::from("/work/here/a.bin.gz")))
        );
    }

    #[test]
    fn a_service_file_needs_a_store_file() {
        assert_eq!(
            pin(&args(true, None, None), &[HOME]),
            Err(LOGGER_OFF),
            "The option --no-store must stop the service file."
        );
        assert_eq!(
            pin(
                &StoreArgs::default(),
                &[HOME, (store_file::NO_STORE_VARIABLE, "1")]
            ),
            Err(LOGGER_OFF),
            "The variable THUNDERBOX_NO_STORE must stop the service file."
        );
        assert_eq!(
            pin(&StoreArgs::default(), &[]),
            Err(LOGGER_NO_FOLDER),
            "A system with no home folder gives no place."
        );
    }

    #[test]
    fn the_service_file_of_each_system_holds_absolute_paths() {
        let args = StoreArgs::default();
        let mac = service_file(
            &args,
            env(&[("HOME", "/Users/alex")]),
            System::MacOs,
            KEY,
            Path::new("target/floc"),
            Path::new("/work"),
        )
        .expect("macOS has a service manager.");
        for line in [
            "<string>/work/target/floc</string>",
            "<string>--state-dir</string>",
            "<string>/Users/alex/Library/Application Support/thunderbox</string>",
            "<string>/Users/alex/Library/Logs/thunderbox-logger.log</string>",
        ] {
            assert!(mac.contains(line), "The file must hold {line}. {mac}");
        }
        let linux = service_file(
            &args,
            env(&[("HOME", "/home/alex")]),
            System::Linux,
            KEY,
            Path::new("/usr/bin/floc"),
            Path::new("/work"),
        )
        .expect("Linux has a service manager.");
        assert!(
            linux.contains(
                "ExecStart=\"/usr/bin/floc\" --log --state-dir \
                 \"/home/alex/.local/state/thunderbox\"\n"
            ),
            "{linux}"
        );
    }

    #[test]
    fn a_service_file_returns_an_error_when_it_can_start_no_logger() {
        let program = Path::new("/usr/bin/floc");
        let folder = Path::new("/work");
        assert_eq!(
            service_file(
                &StoreArgs::default(),
                env(&[("HOME", "/home/alex")]),
                System::Other,
                KEY,
                program,
                folder
            ),
            Err(NO_MANAGER.to_string())
        );
        assert_eq!(
            service_file(
                &StoreArgs::default(),
                env(&[("HOME", "/home/alex"), ("THUNDERBOX_NO_STORE", "1")]),
                System::Linux,
                KEY,
                program,
                folder
            ),
            Err(LOGGER_OFF.to_string())
        );
        assert_eq!(
            service_file(
                &StoreArgs::default(),
                env(&[]),
                System::MacOs,
                KEY,
                program,
                folder
            ),
            Err(LOGGER_NO_FOLDER.to_string())
        );
    }
}
