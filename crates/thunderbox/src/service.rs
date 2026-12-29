//! The options `--install-logger` and `--remove-logger`.
//!
//! The first option writes the service file of the module [`crate::logger`] to
//! the place where the service manager reads it. It then tells the service
//! manager to start the logger. The second option tells the service manager to
//! stop the logger, and it deletes that file. The service manager is launchd
//! on macOS and systemd on Linux.
//!
//! This module holds the one place of the program that starts another program.
//! The function [`start_manager`] starts `launchctl` or `systemctl`, and only
//! these two options reach it. The module sends no signal. The service manager
//! stops the logger, because the person asked for it.
//!
//! Each other function talks to the service manager through the trait
//! [`Manager`]. A test gives a value that records each command, so no test
//! starts a program. ADR 0226 in `docs/contributor/adr` records the rules.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::logger::{self, LABEL, LAUNCHD_MARK, LOG_FILE, NO_MANAGER, SYSTEMD_MARK, UNIT};
use crate::store_file::{StoreArgs, System};
use crate::{INSTALL_LOGGER_OPTION, REMOVE_LOGGER_OPTION};

/// The time between two questions whether launchd still holds the logger.
const STOP_STEP: Duration = Duration::from_millis(100);

/// The count of those questions. Together they wait 30 seconds.
///
/// The logger writes the store file at its stop. launchd gives a program a
/// limit of its own for the stop, and this limit is longer.
const STOP_TRIES: u32 = 300;

/// The time between two tries to give the service file to launchd.
const START_STEP: Duration = Duration::from_millis(500);

/// The count of those tries. Together they wait 5 seconds.
///
/// launchd can refuse a service for a moment after it removed the service of
/// the same name.
const START_TRIES: u32 = 10;

/// The folder where Nix keeps each package.
const NIX_STORE: &str = "/nix/store";

/// The file that marks a folder of a cache. Cargo writes it into its folder
/// `target`.
const CACHE_MARK: &str = "CACHEDIR.TAG";

/// The sentence of the error for the user `root`.
const AS_ROOT: &str = "The user root runs the program, and the logger belongs to one account. \
     Run the command again as your own user, with no sudo.";

/// The sentence of the error for an account with no home folder.
const NO_HOME: &str = "The program finds no home folder, because the variable HOME holds no \
     absolute path. The program changed nothing.";

/// The sentence of the error for `--remove-logger` with `--no-store`.
const REMOVE_NO_STORE: &str = "The option --remove-logger never touches the store file, so the \
     option --no-store has no meaning with it. Remove the option --no-store.";

/// The program that controls a service manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// The program of launchd.
    Launchctl,
    /// The program of systemd.
    Systemctl,
}

impl Tool {
    /// Returns the name of the program, as a person writes it in a shell.
    fn name(self) -> &'static str {
        match self {
            Self::Launchctl => "launchctl",
            Self::Systemctl => "systemctl",
        }
    }
}

/// What a run of a [`Tool`] returned.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    /// The exit code, or `None` when a signal ended the program.
    pub code: Option<i32>,
    /// The text of the standard output.
    pub output: String,
    /// The text of the standard error.
    pub error: String,
}

impl Answer {
    /// Returns `true` for the exit code 0.
    fn worked(&self) -> bool {
        self.code == Some(0)
    }
}

/// The way to the service manager.
pub trait Manager {
    /// Runs `tool` with `arguments` until it stops, and returns its answer.
    ///
    /// # Errors
    ///
    /// Returns an error when the system cannot start the program.
    fn call(&mut self, tool: Tool, arguments: &[&OsStr]) -> io::Result<Answer>;

    /// Waits for `time`.
    fn pause(&mut self, time: Duration);
}

/// The service manager of this machine.
pub struct ThisMachine;

impl Manager for ThisMachine {
    fn call(&mut self, tool: Tool, arguments: &[&OsStr]) -> io::Result<Answer> {
        start_manager(tool, arguments)
    }

    fn pause(&mut self, time: Duration) {
        std::thread::sleep(time);
    }
}

/// Starts `launchctl` or `systemctl`, and waits until it stops.
///
/// The function starts no shell. macOS keeps `launchctl` at one place, so the
/// function names that place. Linux has no one place for `systemctl`, and
/// NixOS keeps it outside `/usr/bin`. The function therefore takes the
/// `systemctl` that the variable `PATH` gives, as the shell of the person does.
///
/// The test `no_code_of_the_repository_acts_on_another_process` of the crate
/// `xtask` permits this function to start these two programs. No other function
/// of this crate can start a program.
///
/// # Errors
///
/// Returns an error when the system cannot start the program. In a unit test,
/// the function always returns an error, and it starts nothing.
fn start_manager(tool: Tool, arguments: &[&OsStr]) -> io::Result<Answer> {
    if cfg!(test) {
        return Err(io::Error::other("A test starts no service manager."));
    }
    let mut command = match tool {
        Tool::Launchctl => Command::new("/bin/launchctl"),
        Tool::Systemctl => Command::new("systemctl"),
    };
    let output = command.args(arguments).stdin(Stdio::null()).output()?;
    Ok(Answer {
        code: output.status.code(),
        output: String::from_utf8_lossy(&output.stdout).into_owned(),
        error: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

/// The account that asks for the logger, and its system.
pub struct Account<'a> {
    /// The kind of operating system.
    pub system: System,
    /// The number of the effective user of the program.
    pub user: u32,
    /// The function that reads a variable of the environment.
    pub variable: &'a dyn Fn(&str) -> Option<OsString>,
    /// The name of the program that runs, which each text names.
    pub name: &'static str,
}

/// The program that the service file names.
pub struct Installed<'a> {
    /// The path that started the program.
    pub program: &'a Path,
    /// The same path with no symbolic link in it.
    pub real: &'a Path,
    /// The folder of the program at this moment. A relative path starts there.
    pub folder: &'a Path,
}

/// What stands at the place of the service file.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    /// No file.
    Nothing,
    /// A file that the program wrote.
    Own,
    /// A symbolic link, a folder, or a file of another writer.
    Foreign,
}

impl Account<'_> {
    /// Returns the place where the service manager of the account reads the
    /// service file.
    ///
    /// On Linux, the folder follows the variable `XDG_CONFIG_HOME`, as systemd
    /// states. A value that is not an absolute path counts as not set.
    ///
    /// # Errors
    ///
    /// Returns an error for the user `root` and for an account with no home
    /// folder. A system with no service manager that the program knows also
    /// returns an error.
    pub fn place(&self) -> Result<PathBuf, String> {
        if self.system == System::Other {
            return Err(NO_MANAGER.to_string());
        }
        if self.user == 0 {
            return Err(AS_ROOT.to_string());
        }
        let folder = |name: &str| {
            (self.variable)(name)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let home = folder("HOME").ok_or(NO_HOME)?;
        Ok(if self.system == System::MacOs {
            home.join("Library")
                .join("LaunchAgents")
                .join(format!("{LABEL}.plist"))
        } else {
            folder("XDG_CONFIG_HOME")
                .unwrap_or_else(|| home.join(".config"))
                .join("systemd")
                .join("user")
                .join(UNIT)
        })
    }

    /// Reads what stands at `file`.
    ///
    /// The program knows its own file by a comment, which each service file of
    /// [`logger::service_file`] holds. A person who saved the file of the
    /// option `--service-file` therefore has a file of the program too.
    ///
    /// # Errors
    ///
    /// Returns an error when the program cannot read the file.
    fn look(&self, file: &Path) -> Result<Found, String> {
        let cannot =
            |error: io::Error| format!("The program cannot read {}: {error}", file.display());
        match std::fs::symlink_metadata(file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Found::Nothing),
            Err(error) => return Err(cannot(error)),
            // A link belongs to the tool that made it, such as home-manager.
            Ok(data) if !data.is_file() => return Ok(Found::Foreign),
            Ok(_) => {}
        }
        let bytes = std::fs::read(file).map_err(cannot)?;
        let mark = if self.system == System::MacOs {
            LAUNCHD_MARK
        } else {
            SYSTEMD_MARK
        };
        Ok(if String::from_utf8_lossy(&bytes).contains(mark) {
            Found::Own
        } else {
            Found::Foreign
        })
    }

    /// Returns the name that launchd gives to the logger of the account.
    ///
    /// The domain `gui/NUMBER` holds the services of the graphic session of
    /// one user.
    fn target(&self) -> String {
        format!("{}/{LABEL}", self.domain())
    }

    /// Returns the name of the graphic session of the account.
    fn domain(&self) -> String {
        format!("gui/{}", self.user)
    }
}

/// Returns the sentence of the error for a file that the program did not write.
fn foreign(file: &Path) -> String {
    format!(
        "The program did not write {}, so it leaves that file as it is. It changed nothing. \
         Another tool, such as home-manager, can own the file. Use that tool, or move the file.",
        file.display()
    )
}

/// Runs `tool`, and returns its answer for each exit code.
///
/// # Errors
///
/// Returns the text of an error when the system cannot start the program.
fn call(manager: &mut dyn Manager, tool: Tool, arguments: &[&OsStr]) -> Result<Answer, String> {
    manager
        .call(tool, arguments)
        .map_err(|error| format!("The program cannot start {}: {error}", tool.name()))
}

/// Returns the sentence that names a command, its exit code, and its text.
fn refusal(tool: Tool, arguments: &[&OsStr], answer: &Answer) -> String {
    let mut command = tool.name().to_string();
    for argument in arguments {
        command.push(' ');
        command.push_str(&argument.to_string_lossy());
    }
    let result = answer.code.map_or_else(
        || "stopped with no code".to_string(),
        |code| format!("returned the code {code}"),
    );
    let text = [&answer.error, &answer.output]
        .into_iter()
        .map(|text| text.trim())
        .find(|text| !text.is_empty())
        .unwrap_or("It wrote no text.");
    format!("The command `{command}` {result}. {text}")
}

/// Runs `tool`, and returns its answer for the exit code 0.
///
/// # Errors
///
/// Returns the text of an error when the program does not start, and when it
/// returns another code.
fn must(manager: &mut dyn Manager, tool: Tool, arguments: &[&OsStr]) -> Result<Answer, String> {
    let answer = call(manager, tool, arguments)?;
    if answer.worked() {
        Ok(answer)
    } else {
        Err(refusal(tool, arguments, &answer))
    }
}

/// Returns the arguments of `systemctl` for the manager of one user.
fn of_user<'a>(arguments: &[&'a str]) -> Vec<&'a OsStr> {
    std::iter::once("--user")
        .chain(arguments.iter().copied())
        .map(OsStr::new)
        .collect()
}

/// Runs `systemctl` for the manager of the user, as [`must`] does.
///
/// # Errors
///
/// Returns each error of [`must`].
fn systemctl(manager: &mut dyn Manager, arguments: &[&str]) -> Result<Answer, String> {
    must(manager, Tool::Systemctl, &of_user(arguments))
}

/// Returns the sentence of the error for a systemd that does not answer.
fn no_systemd(cause: &str) -> String {
    format!(
        "The program cannot reach the systemd of this account, so it changed nothing. \
         {cause}"
    )
}

/// Returns `true` while launchd holds the logger of the account.
///
/// The function reads the exit code alone. The manual of `launchctl` forbids a
/// program to read the text of `print`.
///
/// # Errors
///
/// Returns an error when the system cannot start `launchctl`.
fn launchd_holds(manager: &mut dyn Manager, target: &str) -> Result<bool, String> {
    let arguments = [OsStr::new("print"), OsStr::new(target)];
    Ok(call(manager, Tool::Launchctl, &arguments)?.worked())
}

/// Tells launchd to stop the logger, and waits until launchd holds it no more.
///
/// `launchctl bootout` can return before the logger stopped, and it then
/// returns 0 or an error. The state that launchd reports therefore decides, and
/// not that code.
///
/// # Errors
///
/// Returns an error when launchd still holds the logger after the last
/// question.
fn stop_with_launchd(manager: &mut dyn Manager, target: &str) -> Result<(), String> {
    let arguments = [OsStr::new("bootout"), OsStr::new(target)];
    let answer = call(manager, Tool::Launchctl, &arguments)?;
    for _ in 0..STOP_TRIES {
        if !launchd_holds(manager, target)? {
            return Ok(());
        }
        manager.pause(STOP_STEP);
    }
    let limit = (STOP_STEP * STOP_TRIES).as_secs();
    let mut text = format!("The logger did not stop in {limit} seconds.");
    if !answer.worked() {
        text.push(' ');
        text.push_str(&refusal(Tool::Launchctl, &arguments, &answer));
    }
    Err(text)
}

/// Gives the service file to launchd, which then starts the logger.
///
/// # Errors
///
/// Returns the error of the last try.
fn start_with_launchd(manager: &mut dyn Manager, domain: &str, file: &Path) -> Result<(), String> {
    let arguments = [
        OsStr::new("bootstrap"),
        OsStr::new(domain),
        file.as_os_str(),
    ];
    let mut tries = 1;
    loop {
        match must(manager, Tool::Launchctl, &arguments) {
            Ok(_) => return Ok(()),
            Err(error) if tries == START_TRIES => return Err(error),
            Err(_) => {
                tries += 1;
                manager.pause(START_STEP);
            }
        }
    }
}

/// Writes `text` to `file`, and makes each folder that does not exist.
///
/// The function writes a second file first, and it then gives that file the
/// name of the service file. A write that returns an error therefore leaves
/// the old file whole. launchd refuses a file that another account can write,
/// so only the owner can write the file.
///
/// # Errors
///
/// Returns each error of the file system.
fn write_file(file: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(name);
    let mut open = std::fs::OpenOptions::new();
    let mut new = open
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&temporary)?;
    let written = new
        .write_all(text.as_bytes())
        .and_then(|()| new.sync_all())
        .and_then(|()| std::fs::rename(&temporary, file));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Returns a warning for a program at a path that a tool can delete.
///
/// # Errors
///
/// Returns an error for a program from Nix. Its path names one release, so the
/// logger would run that release until Nix deletes it.
fn check_path(real: &Path) -> Result<Option<String>, String> {
    if real.starts_with(NIX_STORE) {
        return Err(format!(
            "The program {} is a package of Nix, and its path names one release. The program \
             changed nothing. Declare the logger in home-manager. The page \"Log this machine \
             while no dashboard runs\" of the documents gives the text.",
            real.display()
        ));
    }
    let cache = real
        .ancestors()
        .skip(1)
        .find(|folder| folder.join(CACHE_MARK).is_file());
    Ok(cache.map(|folder| {
        format!(
            "Warning: the logger runs {}, and a tool such as `cargo clean` can delete the \
             folder {}. Install the program at another place, and run this command again \
             from there.\n",
            real.display(),
            folder.display()
        )
    }))
}

/// Writes the service file, and starts the logger, for `--install-logger`.
///
/// The function returns the text for the person. It checks everything that it
/// can check before the first change. A logger that runs already stops, and it
/// starts again with the new file. The function reads the store
/// options as [`logger::service_file`] does.
///
/// The function does not ask whether the logger holds the store file. A logger
/// waits while a dashboard runs, and that is no fault.
///
/// # Errors
///
/// Returns the text of an error, and no text of a success, in these cases:
///
/// - [`Account::place`], [`check_path`], or [`logger::service_file`] returns an
///   error.
/// - A file of another writer stands at the place.
/// - The service manager does not answer.
/// - The write of the file returns an error.
/// - A command of the service manager returns an error. The new file then stays
///   on the disk, and the text says so.
pub fn install(
    account: &Account<'_>,
    args: &StoreArgs,
    key: &str,
    installed: &Installed<'_>,
    manager: &mut dyn Manager,
) -> Result<String, String> {
    let file = account.place()?;
    let warning = check_path(installed.real)?;
    let text = logger::service_file(
        args,
        account.variable,
        account.system,
        key,
        installed.program,
        installed.folder,
    )?;
    if account.look(&file)? == Found::Foreign {
        return Err(foreign(&file));
    }
    let mac = account.system == System::MacOs;
    let (domain, target) = (account.domain(), account.target());
    if mac {
        let arguments = [OsStr::new("print"), OsStr::new(&domain)];
        must(manager, Tool::Launchctl, &arguments).map_err(|cause| {
            format!(
                "launchd holds no graphic session of this account, so the program changed \
                 nothing. Log in at the screen of this Mac, and run the command again. {cause}"
            )
        })?;
    } else {
        systemctl(manager, &["show", "--property=Version"]).map_err(|cause| no_systemd(&cause))?;
    }
    write_file(&file, &text).map_err(|error| {
        format!(
            "The program cannot write the service file {}: {error}",
            file.display()
        )
    })?;
    let started = if mac {
        launchd_holds(manager, &target)
            .and_then(|holds| {
                if holds {
                    stop_with_launchd(manager, &target)
                } else {
                    Ok(())
                }
            })
            .and_then(|()| start_with_launchd(manager, &domain, &file))
    } else {
        // The command `restart` also starts a logger that does not run.
        [
            &["daemon-reload"][..],
            &["enable", UNIT],
            &["restart", UNIT],
        ]
        .into_iter()
        .try_for_each(|arguments| systemctl(manager, arguments).map(|_| ()))
    };
    let name = account.name;
    started.map_err(|cause| {
        format!(
            "{cause}\nThe install is not complete. The new service file {} stays on the disk, \
             and the service manager can start the logger from it at the next login. Run \
             `{name} {INSTALL_LOGGER_OPTION}` again, or run `{name} {REMOVE_LOGGER_OPTION}` to \
             delete the file.",
            file.display()
        )
    })?;
    let (state, lines) = if mac {
        (
            format!("launchctl print {target}"),
            format!("cat ~/Library/Logs/{LOG_FILE}"),
        )
    } else {
        (
            format!("systemctl --user status {UNIT}"),
            format!("journalctl --user -u {UNIT}"),
        )
    };
    Ok(format!(
        "{}The logger started, and it starts again at each login. It waits while a dashboard \
         runs.\n\
         Service file:        {}\n\
         Read the state:      {state}\n\
         Read its lines:      {lines}\n\
         Remove the logger:   {name} {REMOVE_LOGGER_OPTION}\n",
        warning.unwrap_or_default(),
        file.display()
    ))
}

/// Stops the logger, and deletes its service file, for `--remove-logger`.
///
/// The function returns the text for the person. It never touches the store
/// file or the lines of the logger. A logger that is not installed is no
/// fault. The function reads no variable of the store file, because
/// the place of the store file changes nothing here.
///
/// # Errors
///
/// Returns the text of an error in these cases:
///
/// - The command line holds `--no-store`.
/// - [`Account::place`] returns an error.
/// - A file of another writer stands at the place, or the logger runs from
///   such a file. The function then changes nothing.
/// - The service manager does not answer, or it does not stop the logger. The
///   file then stays.
/// - The program cannot delete the file.
pub fn remove(
    account: &Account<'_>,
    args: &StoreArgs,
    manager: &mut dyn Manager,
) -> Result<String, String> {
    if args.no_store {
        return Err(REMOVE_NO_STORE.to_string());
    }
    let file = account.place()?;
    let found = account.look(&file)?;
    if found == Found::Foreign {
        return Err(foreign(&file));
    }
    let own = found == Found::Own;
    let mac = account.system == System::MacOs;
    let target = account.target();
    let runs = if mac {
        launchd_holds(manager, &target)?
    } else {
        unit_runs(manager, own)?
    };
    let stays = |cause: String| {
        if own {
            format!(
                "{cause}\nThe logger is not removed. The service file {} stays on the disk.",
                file.display()
            )
        } else {
            cause
        }
    };
    if runs && mac {
        stop_with_launchd(manager, &target).map_err(stays)?;
    } else if runs {
        systemctl(manager, &["stop", UNIT]).map_err(stays)?;
    }
    if own {
        if !mac {
            systemctl(manager, &["disable", UNIT]).map_err(stays)?;
        }
        std::fs::remove_file(&file).map_err(|error| {
            format!(
                "The logger does not run now. The program cannot delete the service file {}: \
                 {error}",
                file.display()
            )
        })?;
        if !mac {
            systemctl(manager, &["daemon-reload"]).map_err(|cause| {
                format!(
                    "The logger does not run now, and the program deleted the service file {}. \
                     systemd did not read its files again. {cause}",
                    file.display()
                )
            })?;
        }
    }
    let file = file.display();
    let first = match (runs, own) {
        (false, false) => {
            return Ok(format!(
                "No logger is installed. The program found no service file {file}, and it \
                 changed nothing.\n"
            ));
        }
        (true, _) => "The logger stopped, and it does not start again at a login.",
        (false, true) => "No logger ran, and none starts at a login.",
    };
    let second = if own {
        format!("The program deleted the service file {file}.")
    } else {
        format!("The program found no service file {file}.")
    };
    Ok(format!(
        "{first}\n{second}\nThe samples and the lines of the logger stay.\n"
    ))
}

/// Returns `true` while systemd runs the logger, or while it waits to start
/// the logger again.
///
/// `own` is `true` when the service file of the program stands at its place.
///
/// # Errors
///
/// Returns an error when systemd does not answer. Without a file of the
/// program, the function also returns an error for a logger that runs from the
/// file of another writer.
fn unit_runs(manager: &mut dyn Manager, own: bool) -> Result<bool, String> {
    let answer = systemctl(
        manager,
        &[
            "show",
            "--property=ActiveState",
            "--property=FragmentPath",
            UNIT,
        ],
    )
    .map_err(|cause| no_systemd(&cause))?;
    let value = |name: &str| {
        answer
            .output
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .unwrap_or_default()
    };
    let runs = !matches!(value("ActiveState"), "inactive" | "failed" | "");
    let source = Path::new(value("FragmentPath"));
    if runs && !own && source.is_file() {
        return Err(foreign(source));
    }
    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up number of a user.
    const USER: u32 = 4242;

    /// The key of a made-up machine.
    const KEY: &str = "test-machine";

    const DOMAIN: &str = "launchctl print gui/4242";
    const PRINT: &str = "launchctl print gui/4242/io.github.rellen.thunderbox.logger";
    const BOOTOUT: &str = "launchctl bootout gui/4242/io.github.rellen.thunderbox.logger";
    const VERSION: &str = "systemctl --user show --property=Version";
    const SHOW: &str = "systemctl --user show --property=ActiveState --property=FragmentPath \
                        thunderbox-logger.service";
    const RELOAD: &str = "systemctl --user daemon-reload";
    const ENABLE: &str = "systemctl --user enable thunderbox-logger.service";
    const RESTART: &str = "systemctl --user restart thunderbox-logger.service";
    const STOP: &str = "systemctl --user stop thunderbox-logger.service";
    const DISABLE: &str = "systemctl --user disable thunderbox-logger.service";

    /// The two systems that hold a service manager.
    const SYSTEMS: [System; 2] = [System::MacOs, System::Linux];

    /// A service manager that starts nothing. It records each command, and it
    /// behaves as launchd and systemd do.
    #[derive(Default)]
    struct Fake {
        /// Each command, in the order of the calls.
        calls: Vec<String>,
        /// `true` while the service manager holds the logger.
        runs: bool,
        /// The count of the questions after `bootout` that still find the
        /// logger.
        slow_stop: u32,
        /// `true` after `bootout`.
        stops: bool,
        /// A start of a command, and the count of its calls that return the
        /// code 5.
        fault: Option<(String, u32)>,
        /// `true` when the system finds neither program.
        absent: bool,
        /// The file that systemd names as the source of the unit.
        source: String,
        /// The time of all waits together.
        waited: Duration,
        /// The file that the fake looks at in each call.
        watched: PathBuf,
        /// The state of that file at each call.
        exists: Vec<bool>,
    }

    impl Fake {
        fn running(runs: bool) -> Self {
            Self {
                runs,
                ..Self::default()
            }
        }

        /// Returns a fake that refuses the first `count` commands that start
        /// with `command`.
        fn refusing(command: &str, count: u32, runs: bool) -> Self {
            Self {
                runs,
                fault: Some((command.to_string(), count)),
                ..Self::default()
            }
        }
    }

    impl Manager for Fake {
        fn call(&mut self, tool: Tool, arguments: &[&OsStr]) -> io::Result<Answer> {
            let mut call = tool.name().to_string();
            for argument in arguments {
                call.push(' ');
                call.push_str(argument.to_str().expect("Each argument must be text."));
            }
            self.calls.push(call.clone());
            self.exists.push(self.watched.exists());
            if self.absent {
                return Err(io::Error::from(io::ErrorKind::NotFound));
            }
            let mut answer = Answer {
                code: Some(0),
                ..Answer::default()
            };
            if let Some((command, count)) = &mut self.fault
                && *count > 0
                && call.starts_with(command.as_str())
            {
                *count -= 1;
                answer.code = Some(5);
                answer.error = "Made-up fault 5\n".to_string();
                return Ok(answer);
            }
            if call == PRINT {
                if self.stops && self.slow_stop == 0 {
                    self.runs = false;
                }
                self.slow_stop = self.slow_stop.saturating_sub(u32::from(self.stops));
                if !self.runs {
                    answer.code = Some(113);
                }
            } else if call == BOOTOUT {
                self.stops = true;
            } else if call.starts_with("launchctl bootstrap") || call == RESTART {
                (self.runs, self.stops) = (true, false);
            } else if call == STOP {
                self.runs = false;
            } else if call == SHOW {
                let state = if self.runs { "active" } else { "inactive" };
                answer.output = format!("ActiveState={state}\nFragmentPath={}\n", self.source);
            }
            Ok(answer)
        }

        fn pause(&mut self, time: Duration) {
            self.waited += time;
        }
    }

    /// A home folder in the temporary folder of the system. The folder leaves
    /// when the value drops.
    struct Home {
        root: PathBuf,
        system: System,
        user: u32,
        variables: Vec<(&'static str, OsString)>,
    }

    impl Home {
        fn new(name: &str, system: System) -> Self {
            let root = std::env::temp_dir().join(format!(
                "thunderbox-service-{name}-{system:?}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("The test must make its folder.");
            let variables = vec![("HOME", root.clone().into_os_string())];
            Self {
                root,
                system,
                user: USER,
                variables,
            }
        }

        /// Returns the place of the service file.
        fn file(&self) -> PathBuf {
            self.root.join(if self.system == System::MacOs {
                "Library/LaunchAgents/io.github.rellen.thunderbox.logger.plist"
            } else {
                ".config/systemd/user/thunderbox-logger.service"
            })
        }

        /// Writes `text` to the place of the service file.
        fn put(&self, text: &str) {
            let file = self.file();
            std::fs::create_dir_all(file.parent().expect("The place has a folder."))
                .expect("The test must make the folder.");
            std::fs::write(file, text).expect("The test must write the file.");
        }

        /// Writes a file of an older release of the program.
        fn put_own(&self) {
            self.put(&format!(
                "<!-- {LAUNCHD_MARK} -->\n# {SYSTEMD_MARK}\nan older file\n"
            ));
        }

        fn text(&self) -> String {
            std::fs::read_to_string(self.file()).unwrap_or_default()
        }

        fn with<T>(&self, act: impl FnOnce(&Account<'_>) -> T) -> T {
            let variable = |name: &str| {
                self.variables
                    .iter()
                    .find(|(own, _)| *own == name)
                    .map(|(_, value)| value.clone())
            };
            act(&Account {
                system: self.system,
                user: self.user,
                variable: &variable,
                name: "floc",
            })
        }

        fn install_from(
            &self,
            real: &Path,
            args: &StoreArgs,
            manager: &mut Fake,
        ) -> Result<String, String> {
            manager.watched = self.file();
            let installed = Installed {
                program: Path::new("/opt/tools/floc"),
                real,
                folder: Path::new("/work"),
            };
            self.with(|account| install(account, args, KEY, &installed, manager))
        }

        fn install(&self, manager: &mut Fake) -> Result<String, String> {
            self.install_from(Path::new("/opt/tools/floc"), &StoreArgs::default(), manager)
        }

        fn remove(&self, manager: &mut Fake) -> Result<String, String> {
            manager.watched = self.file();
            self.with(|account| remove(account, &StoreArgs::default(), manager))
        }

        /// Returns the command that gives the file to launchd.
        fn bootstrap(&self) -> String {
            format!("launchctl bootstrap gui/4242 {}", self.file().display())
        }

        /// Returns the names of the files beside the service file.
        fn beside(&self) -> usize {
            self.file()
                .parent()
                .and_then(|folder| std::fs::read_dir(folder).ok())
                .map_or(0, Iterator::count)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn a_unit_test_starts_no_service_manager() {
        for tool in [Tool::Launchctl, Tool::Systemctl] {
            // The argument changes nothing, also when a fault starts the
            // program.
            let answer = ThisMachine.call(tool, &[OsStr::new("--version")]);
            assert_eq!(
                answer.map_err(|error| error.to_string()),
                Err("A test starts no service manager.".to_string())
            );
        }
    }

    /// The tests of the directory `tests` run the real program, so a test there
    /// with one of the two options would change the machine.
    #[test]
    fn no_test_of_the_real_program_names_an_option_that_changes_the_services() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let mut read = 0;
        for entry in std::fs::read_dir(folder).expect("The folder of the tests must exist.") {
            let path = entry.expect("The entry must be readable.").path();
            let text = std::fs::read_to_string(&path).expect("The test must be readable.");
            for option in ["install-logger", "remove-logger"] {
                assert!(
                    !text.contains(option),
                    "The file {} names {option}. A test of the real program must not.",
                    path.display()
                );
            }
            read += 1;
        }
        assert!(read > 0, "The check must read a file.");
    }

    #[test]
    fn the_first_install_writes_the_file_and_then_starts_the_logger() {
        for system in SYSTEMS {
            let home = Home::new("first", system);
            let mut manager = Fake::default();
            let text = home.install(&mut manager).expect("The install must work.");
            let (calls, exists) = if system == System::MacOs {
                (
                    vec![DOMAIN.to_string(), PRINT.to_string(), home.bootstrap()],
                    vec![false, true, true],
                )
            } else {
                (
                    [VERSION, RELOAD, ENABLE, RESTART].map(String::from).into(),
                    vec![false, true, true, true],
                )
            };
            assert_eq!(manager.calls, calls);
            assert_eq!(manager.exists, exists, "The write must follow the check.");
            assert!(manager.runs);
            assert!(home.text().contains("/opt/tools/floc"), "{}", home.text());
            assert!(home.text().contains("--state-dir"), "{}", home.text());
            assert_eq!(home.beside(), 1, "No temporary file must stay.");
            let state = if system == System::MacOs {
                PRINT
            } else {
                "systemctl --user status thunderbox-logger.service"
            };
            for part in [
                "The logger started, and it starts again at each login.",
                "It waits while a dashboard runs.",
                &format!("{}\n", home.file().display()),
                state,
                "floc --remove-logger\n",
            ] {
                assert!(text.contains(part), "The text must hold {part:?}. {text}");
            }
            assert!(!text.contains("Warning"), "{text}");
        }
    }

    #[test]
    fn only_the_owner_can_write_the_service_file() {
        use std::os::unix::fs::PermissionsExt;
        let home = Home::new("mode", System::MacOs);
        home.install(&mut Fake::default())
            .expect("The install must work.");
        let mode = std::fs::metadata(home.file())
            .expect("The file must exist.")
            .permissions()
            .mode();
        assert_eq!(mode & 0o133, 0, "The mode is {mode:o}.");
    }

    #[test]
    fn a_second_install_stops_the_old_logger_and_starts_the_new_file() {
        let home = Home::new("second", System::MacOs);
        home.put_own();
        let mut manager = Fake {
            runs: true,
            slow_stop: 2,
            ..Fake::default()
        };
        home.install(&mut manager).expect("The install must work.");
        let calls = [
            DOMAIN,
            PRINT,
            BOOTOUT,
            PRINT,
            PRINT,
            PRINT,
            &home.bootstrap(),
        ];
        assert_eq!(
            manager.calls, calls,
            "The start must wait until launchd holds the old logger no more."
        );
        assert_eq!(manager.waited, STOP_STEP * 2);
        assert!(manager.runs);

        let home = Home::new("second", System::Linux);
        home.put_own();
        let mut linux = Fake::running(true);
        home.install(&mut linux).expect("The install must work.");
        assert_eq!(linux.calls, [VERSION, RELOAD, ENABLE, RESTART]);
        assert!(!home.text().contains("an older file"), "{}", home.text());
    }

    #[test]
    fn a_new_folder_of_the_store_file_reaches_the_service_file() {
        for system in SYSTEMS {
            let home = Home::new("folder", system);
            let args = StoreArgs {
                folder: Some("/data/state".into()),
                ..StoreArgs::default()
            };
            home.install_from(Path::new("/opt/floc"), &args, &mut Fake::default())
                .expect("The install must work.");
            assert!(home.text().contains("/data/state"), "{}", home.text());
        }
    }

    #[test]
    fn a_bootout_that_returns_an_error_is_no_fault_when_the_logger_stops() {
        let home = Home::new("bootout", System::MacOs);
        let mut manager = Fake {
            stops: true,
            slow_stop: 3,
            ..Fake::refusing(BOOTOUT, 1, true)
        };
        home.install(&mut manager).expect("The install must work.");
        assert!(manager.runs);
        assert_eq!(manager.calls.last(), Some(&home.bootstrap()));
    }

    #[test]
    fn a_logger_that_does_not_stop_returns_an_error_after_the_limit() {
        for refuses in [0, 1] {
            let home = Home::new("limit", System::MacOs);
            home.put_own();
            let mut manager = Fake {
                slow_stop: u32::MAX,
                ..Fake::refusing(BOOTOUT, refuses, true)
            };
            let error = home
                .install(&mut manager)
                .expect_err("The install must fail.");
            assert!(
                error.starts_with("The logger did not stop in 30 seconds."),
                "{error}"
            );
            assert_eq!(
                error.contains("Made-up fault 5"),
                refuses == 1,
                "The error must hold the text of the command. {error}"
            );
            assert_eq!(manager.waited, Duration::from_secs(30));
            assert!(!manager.calls.contains(&home.bootstrap()));

            let mut manager = Fake {
                slow_stop: u32::MAX,
                ..Fake::running(true)
            };
            let error = home
                .remove(&mut manager)
                .expect_err("The remove must fail.");
            assert!(error.contains("stays on the disk"), "{error}");
            assert!(
                home.file().exists(),
                "A logger that still runs keeps its file."
            );
        }
    }

    #[test]
    fn launchd_gets_the_file_again_after_it_refused_the_file_for_a_moment() {
        let home = Home::new("again", System::MacOs);
        let mut manager = Fake::refusing("launchctl bootstrap", START_TRIES - 1, false);
        home.install(&mut manager).expect("The last try must work.");
        assert_eq!(manager.waited, START_STEP * (START_TRIES - 1));
    }

    #[test]
    fn each_command_that_fails_after_the_write_gives_its_text_and_names_the_file() {
        for (system, command) in [
            (System::MacOs, "launchctl bootstrap"),
            (System::Linux, RELOAD),
            (System::Linux, ENABLE),
            (System::Linux, RESTART),
        ] {
            let home = Home::new("middle", system);
            let mut manager = Fake::refusing(command, u32::MAX, false);
            let error = home
                .install(&mut manager)
                .expect_err("The install must fail.");
            for part in [
                command,
                "returned the code 5. Made-up fault 5\n",
                "The install is not complete.",
                "stays on the disk",
                &home.file().display().to_string(),
                "`floc --install-logger` again",
                "`floc --remove-logger`",
            ] {
                assert!(
                    error.contains(part),
                    "The error must hold {part:?}. {error}"
                );
            }
            assert!(!error.contains("The logger started"), "{error}");
            assert!(home.file().exists(), "The new file must stay.");
            let last = manager.calls.last().expect("The fake holds a call.");
            assert!(
                last.starts_with(command),
                "No command must follow the fault. {last}"
            );
        }
    }

    #[test]
    fn a_service_manager_that_does_not_answer_changes_nothing() {
        for (system, check, sentence) in [
            (System::MacOs, DOMAIN, "launchd holds no graphic session"),
            (
                System::Linux,
                VERSION,
                "The program cannot reach the systemd",
            ),
        ] {
            for absent in [false, true] {
                let home = Home::new("no-manager", system);
                let mut manager = Fake {
                    absent,
                    ..Fake::refusing(check, u32::MAX, false)
                };
                let error = home
                    .install(&mut manager)
                    .expect_err("The install must fail.");
                assert!(error.starts_with(sentence), "{error}");
                assert!(error.contains("changed nothing"), "{error}");
                assert_eq!(error.contains("cannot start"), absent, "{error}");
                assert_eq!(manager.calls, [check]);
                assert!(!home.file().exists(), "The program must write no file.");
            }
        }
        for absent in [false, true] {
            let home = Home::new("no-manager-remove", System::Linux);
            home.put_own();
            let mut manager = Fake {
                absent,
                ..Fake::refusing(SHOW, 1, false)
            };
            let error = home
                .remove(&mut manager)
                .expect_err("The remove must fail.");
            assert!(
                error.starts_with("The program cannot reach the systemd"),
                "{error}"
            );
            assert!(home.file().exists());
        }
    }

    #[test]
    fn a_write_that_fails_starts_nothing() {
        for system in SYSTEMS {
            let home = Home::new("write", system);
            // A file stands where a folder must be.
            let block = home.file();
            let block = block.parent().expect("The place has a folder.");
            std::fs::create_dir_all(block.parent().expect("The folder has a parent."))
                .expect("The test must make a folder.");
            std::os::unix::fs::symlink("nowhere", block).expect("The test must make a link.");
            let mut manager = Fake::default();
            let error = home
                .install(&mut manager)
                .expect_err("The install must fail.");
            assert!(
                error.starts_with("The program cannot write the service file "),
                "{error}"
            );
            assert_eq!(manager.calls.len(), 1, "{:?}", manager.calls);
        }
    }

    #[test]
    fn the_remove_stops_the_logger_and_then_deletes_the_file() {
        for system in SYSTEMS {
            let home = Home::new("remove", system);
            home.put_own();
            let mut manager = Fake {
                slow_stop: 1,
                ..Fake::running(true)
            };
            let text = home.remove(&mut manager).expect("The remove must work.");
            let (calls, exists) = if system == System::MacOs {
                (vec![PRINT, BOOTOUT, PRINT, PRINT], vec![true; 4])
            } else {
                (
                    vec![SHOW, STOP, DISABLE, RELOAD],
                    vec![true, true, true, false],
                )
            };
            assert_eq!(manager.calls, calls);
            assert_eq!(manager.exists, exists);
            assert!(!manager.runs);
            assert!(!home.file().exists(), "The file must leave.");
            assert!(text.starts_with("The logger stopped"), "{text}");
            assert!(
                text.contains("The program deleted the service file"),
                "{text}"
            );
            assert!(text.contains("The samples and the lines"), "{text}");
        }
    }

    #[test]
    fn the_remove_with_no_logger_changes_nothing_and_is_no_fault() {
        for system in SYSTEMS {
            let home = Home::new("nothing", system);
            let mut manager = Fake::default();
            let text = home.remove(&mut manager).expect("The remove must work.");
            assert!(text.starts_with("No logger is installed."), "{text}");
            let calls = if system == System::MacOs { PRINT } else { SHOW };
            assert_eq!(manager.calls, [calls]);
        }
    }

    #[test]
    fn the_remove_deletes_the_file_of_a_logger_that_does_not_run() {
        for system in SYSTEMS {
            let home = Home::new("file-only", system);
            home.put_own();
            let mut manager = Fake::default();
            let text = home.remove(&mut manager).expect("The remove must work.");
            assert!(text.starts_with("No logger ran"), "{text}");
            assert!(!home.file().exists());
            let calls: &[&str] = if system == System::MacOs {
                &[PRINT]
            } else {
                &[SHOW, DISABLE, RELOAD]
            };
            assert_eq!(manager.calls, calls);
        }
    }

    #[test]
    fn the_remove_stops_a_logger_whose_file_is_absent() {
        for system in SYSTEMS {
            let home = Home::new("service-only", system);
            let mut manager = Fake {
                // systemd names a file that a person deleted.
                source: home.file().display().to_string(),
                ..Fake::running(true)
            };
            let text = home.remove(&mut manager).expect("The remove must work.");
            assert!(text.starts_with("The logger stopped"), "{text}");
            assert!(text.contains("found no service file"), "{text}");
            assert!(!manager.runs);
        }
    }

    #[test]
    fn each_command_that_fails_in_the_remove_gives_its_text() {
        for (command, stays) in [(STOP, true), (DISABLE, true), (RELOAD, false)] {
            let home = Home::new("remove-middle", System::Linux);
            home.put_own();
            let mut manager = Fake::refusing(command, 1, true);
            let error = home
                .remove(&mut manager)
                .expect_err("The remove must fail.");
            assert!(error.contains(command), "{error}");
            assert!(error.contains("Made-up fault 5"), "{error}");
            assert_eq!(home.file().exists(), stays, "The command {command} failed.");
            assert_eq!(error.contains("stays on the disk"), stays, "{error}");
        }
    }

    #[test]
    fn a_file_of_another_writer_stays_as_it_is() {
        for system in SYSTEMS {
            for link in [false, true] {
                let home = Home::new("foreign", system);
                home.put("a file of another tool\n");
                if link {
                    // The link names a file that holds the comment of the
                    // program, and the link still belongs to another tool.
                    let real = home.root.join("real");
                    home.put_own();
                    std::fs::rename(home.file(), &real).expect("The test must move the file.");
                    std::os::unix::fs::symlink(&real, home.file())
                        .expect("The test must make a link.");
                }
                let before = home.text();
                let mut manager = Fake::running(true);
                for result in [home.install(&mut manager), home.remove(&mut manager)] {
                    let error = result.expect_err("The program must refuse the file.");
                    assert!(error.starts_with("The program did not write "), "{error}");
                    assert!(error.contains("changed nothing"), "{error}");
                }
                assert_eq!(home.text(), before);
                let data = std::fs::symlink_metadata(home.file()).expect("The file must stay.");
                assert_eq!(data.is_symlink(), link);
                assert_eq!(manager.calls, Vec::<String>::new());
            }
        }
    }

    #[test]
    fn a_folder_at_the_place_is_no_file_of_the_program() {
        let home = Home::new("dir", System::Linux);
        std::fs::create_dir_all(home.file()).expect("The test must make a folder.");
        assert!(home.remove(&mut Fake::default()).is_err());
        assert!(home.file().is_dir());
    }

    #[test]
    fn the_remove_does_not_stop_a_unit_that_runs_from_the_file_of_another_writer() {
        let home = Home::new("other-unit", System::Linux);
        let other = home.root.join("other.service");
        std::fs::write(&other, "a file of another tool\n").expect("The test must write.");
        let mut manager = Fake {
            source: other.display().to_string(),
            ..Fake::running(true)
        };
        let error = home
            .remove(&mut manager)
            .expect_err("The remove must fail.");
        assert!(error.contains("other.service"), "{error}");
        assert_eq!(manager.calls, [SHOW]);
    }

    #[test]
    fn a_unit_that_waits_for_its_next_start_still_runs() {
        struct Text(&'static str);
        impl Manager for Text {
            fn call(&mut self, _: Tool, _: &[&OsStr]) -> io::Result<Answer> {
                Ok(Answer {
                    code: Some(0),
                    output: self.0.to_string(),
                    error: String::new(),
                })
            }
            fn pause(&mut self, _: Duration) {}
        }
        for (text, runs) in [
            ("ActiveState=activating\nFragmentPath=\n", true),
            ("FragmentPath=\nActiveState=active\n", true),
            ("ActiveState=failed\n", false),
            ("ActiveState=inactive\n", false),
            ("", false),
        ] {
            assert_eq!(unit_runs(&mut Text(text), true), Ok(runs), "{text:?}");
        }
    }

    #[test]
    fn a_program_of_nix_gives_an_error_and_a_program_in_a_cache_gives_a_warning() {
        for system in SYSTEMS {
            let home = Home::new("path", system);
            let mut manager = Fake::default();
            let error = home
                .install_from(
                    Path::new("/nix/store/aaaa-thunderbox/bin/floc"),
                    &StoreArgs::default(),
                    &mut manager,
                )
                .expect_err("The install must refuse a program of Nix.");
            assert!(error.contains("home-manager"), "{error}");
            assert_eq!(manager.calls, Vec::<String>::new());
            assert!(!home.file().exists());

            let target = home.root.join("target");
            std::fs::create_dir_all(target.join("release")).expect("The test must make folders.");
            std::fs::write(target.join(CACHE_MARK), "").expect("The test must write.");
            let text = home
                .install_from(
                    &target.join("release").join("floc"),
                    &StoreArgs::default(),
                    &mut manager,
                )
                .expect("The install must work.");
            assert!(text.starts_with("Warning: the logger runs "), "{text}");
            assert!(text.contains("The logger started"), "{text}");
            assert!(manager.runs);
        }
    }

    #[test]
    fn the_user_root_and_an_account_with_no_home_folder_get_an_error() {
        for system in SYSTEMS {
            let mut home = Home::new("root", system);
            home.put_own();
            home.user = 0;
            let mut manager = Fake::default();
            for result in [home.install(&mut manager), home.remove(&mut manager)] {
                assert_eq!(result, Err(AS_ROOT.to_string()));
            }
            home.user = USER;
            for value in ["", "relative"] {
                home.variables = vec![("HOME", value.into())];
                for result in [home.install(&mut manager), home.remove(&mut manager)] {
                    assert_eq!(result, Err(NO_HOME.to_string()));
                }
            }
            assert_eq!(manager.calls, Vec::<String>::new());
            assert!(home.text().contains("an older file"));
        }
    }

    #[test]
    fn a_system_with_no_known_service_manager_gets_an_error() {
        let home = Home::new("other", System::Other);
        let mut manager = Fake::default();
        for result in [home.install(&mut manager), home.remove(&mut manager)] {
            assert_eq!(result, Err(NO_MANAGER.to_string()));
        }
        assert_eq!(manager.calls, Vec::<String>::new());
    }

    #[test]
    fn both_options_refuse_the_option_no_store() {
        for system in SYSTEMS {
            let mut home = Home::new("no-store", system);
            home.put_own();
            let args = StoreArgs {
                no_store: true,
                ..StoreArgs::default()
            };
            let mut manager = Fake::default();
            assert_eq!(
                home.install_from(Path::new("/opt/floc"), &args, &mut manager),
                Err(logger::LOGGER_OFF.to_string())
            );
            assert_eq!(
                home.with(|account| remove(account, &args, &mut manager)),
                Err(REMOVE_NO_STORE.to_string())
            );
            assert_eq!(manager.calls, Vec::<String>::new());
            // The variable stops the install alone.
            home.variables.push(("THUNDERBOX_NO_STORE", "1".into()));
            assert!(home.install(&mut manager).is_err());
            assert!(home.remove(&mut manager).is_ok());
        }
    }

    #[test]
    fn the_place_on_linux_follows_an_absolute_xdg_config_home() {
        let mut home = Home::new("xdg", System::Linux);
        let own = home.root.join("own");
        for (value, folder) in [
            (own.clone().into_os_string(), own),
            ("relative".into(), home.root.join(".config")),
            ("".into(), home.root.join(".config")),
        ] {
            home.variables.truncate(1);
            home.variables.push(("XDG_CONFIG_HOME", value));
            assert_eq!(
                home.with(|account| account.place()),
                Ok(folder.join("systemd/user/thunderbox-logger.service"))
            );
        }
    }

    /// A person can save the file of the option `--service-file` by hand, and
    /// the two options must then know it.
    #[test]
    fn the_program_knows_each_file_that_the_option_service_file_writes() {
        for system in SYSTEMS {
            let home = Home::new("by-hand", system);
            let text = home.with(|account| {
                logger::service_file(
                    &StoreArgs::default(),
                    account.variable,
                    system,
                    KEY,
                    Path::new("/opt/floc"),
                    Path::new("/"),
                )
            });
            home.put(&text.expect("The system has a service file."));
            assert_eq!(
                home.with(|account| account.look(&home.file())),
                Ok(Found::Own)
            );
        }
    }

    #[test]
    fn an_answer_with_no_error_text_shows_its_output() {
        let mut answer = Answer {
            code: None,
            output: " a text \n".to_string(),
            error: "\n".to_string(),
        };
        let arguments = [OsStr::new("print")];
        assert_eq!(
            refusal(Tool::Launchctl, &arguments, &answer),
            "The command `launchctl print` stopped with no code. a text"
        );
        answer.output.clear();
        answer.code = Some(3);
        assert_eq!(
            refusal(Tool::Systemctl, &arguments, &answer),
            "The command `systemctl print` returned the code 3. It wrote no text."
        );
    }
}
