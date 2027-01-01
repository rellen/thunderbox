//! The place of the store file, and the part of the program that opens and
//! closes it.
//!
//! The data source sysinfo keeps its samples in a store. It also keeps them on a
//! disk, so they stay after a restart. The data source writes and reads one file
//! for each UTC day beside the path of the store file. This module decides where
//! that path is, and which declaration of the data source keeps the files. ADR
//! 0185 in `docs/contributor/adr` records the rules.
//!
//! The place comes from the first of these levels that states one:
//!
//! 1. the command line: `--store-file PATH` or `--state-dir DIR`;
//! 2. the environment: `THUNDERBOX_STORE_FILE` or `THUNDERBOX_STATE_DIR`;
//! 3. the default folder of the system.
//!
//! The option `--no-store` and the variable `THUNDERBOX_NO_STORE` turn the
//! file off at every level.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use thunderbox_source_sysinfo::{DayFault, StoreFileState, SysinfoSource, store_file_name};

/// The variable that gives the whole path of the store file.
pub const STORE_FILE_VARIABLE: &str = "THUNDERBOX_STORE_FILE";

/// The variable that gives the folder of the store file.
pub const STATE_DIR_VARIABLE: &str = "THUNDERBOX_STATE_DIR";

/// The variable that turns the store file off.
pub const NO_STORE_VARIABLE: &str = "THUNDERBOX_NO_STORE";

/// The name of the folder of the program inside the default folder.
const FOLDER: &str = "thunderbox";

/// A sentence of the status row about the store file, and its short form.
///
/// The row draws the short form only when the sentence does not fit. ADR 0222
/// in `docs/contributor/adr` records the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    /// The complete sentence.
    pub whole: &'static str,
    /// The short form, which holds no reason beyond a few words.
    pub short: &'static str,
}

/// The note when another program holds the lock.
pub const LOCKED: Note = Note {
    whole: "Another program writes the store file, so this program saves no samples.",
    short: "No samples saved: file in use.",
};

/// The note when the program cannot make the folder or the lock file.
pub const CANNOT_WRITE: Note = Note {
    whole: "The program cannot write the store file, so it saves no samples.",
    short: "No samples saved: write error.",
};

/// The note when no level states a place, and the system gives no home folder.
pub const NO_FOLDER: Note = Note {
    whole: "The program finds no folder for the store file, so it saves no samples.",
    short: "No samples saved: no folder.",
};

/// The note when the path names something that is no store file.
pub const NOT_STORE_FILE: Note = Note {
    whole: "The store path does not name a store file, so the program saves no samples.",
    short: "No samples saved: wrong path.",
};

/// The note when the system returned an error for the read of the file.
pub const CANNOT_READ: Note = Note {
    whole: "The program cannot read the store file, so it saves no samples.",
    short: "No samples saved: read error.",
};

/// The note when the program can neither use the old file nor move it.
pub const CANNOT_MOVE: Note = Note {
    whole: "The program cannot move the old store file, so it saves no samples.",
    short: "No samples saved: old file.",
};

/// The note when the program cannot use the old file.
///
/// The data source moved that file to the same name with `.bad` at the end.
pub const MOVED: Note = Note {
    whole: "The program cannot read the old store file, so some samples are missing.",
    short: "Old store file not read.",
};

/// The note when a part of a day file is damaged.
pub const DAY_DAMAGED: Note = Note {
    whole: "A part of a day file is damaged, so some samples are missing.",
    short: "Part of a day file not read.",
};

/// The note when the program cannot copy the samples of the old store file into
/// the day files. The old store file then stays.
pub const NOT_COPIED: Note = Note {
    whole: "The program cannot copy the old store file into the day files.",
    short: "Old store file not copied.",
};

/// The note when the last write returned an error.
pub const WRITE_FAULT: Note = Note {
    whole: "The last write of the store file returned an error.",
    short: "Store file write error.",
};

/// What the command line states about the store file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoreArgs {
    /// `true` for the option `--no-store`.
    pub no_store: bool,
    /// The path of the option `--store-file`.
    pub file: Option<PathBuf>,
    /// The folder of the option `--state-dir`.
    pub folder: Option<PathBuf>,
}

/// The kind of operating system, which decides the default folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux, which follows the base directory rules of XDG.
    Linux,
    /// macOS.
    MacOs,
    /// Any other system. It has no default folder.
    Other,
}

impl System {
    /// The system that this build of the program runs on.
    pub const THIS: Self = if cfg!(target_os = "linux") {
        Self::Linux
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Other
    };
}

/// Where the store file lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The person turned the file off.
    Off,
    /// The whole path of the file.
    File(PathBuf),
    /// No level states a place, and the system gives no home folder.
    NoFolder,
}

/// Returns `true` when a value of `THUNDERBOX_NO_STORE` turns the file off.
///
/// The values `1`, `true`, `yes`, and `on` turn it off, and the case of a
/// letter does not count. Each other value, and an empty value, leaves the
/// file on.
pub fn turns_off(value: &OsStr) -> bool {
    value.to_str().is_some_and(|text| {
        ["1", "true", "yes", "on"]
            .iter()
            .any(|on| text.eq_ignore_ascii_case(on))
    })
}

/// Returns the place of the store file.
///
/// `args` holds the options of the command line. `variable` reads a variable
/// of the environment, so a test passes a function of its own and sets no
/// variable of its process. `key` is the key of this machine, which the
/// default name of the file holds. The module comment states the order of the
/// levels. These rules also hold:
///
/// - An empty variable counts as a variable that is not set.
/// - In one level, the path of the file wins over the folder. The command line
///   returns an error for both, so only the environment meets this rule.
/// - On Linux, the default folder is `thunderbox` in `$XDG_STATE_HOME`. A
///   value that is not an absolute path counts as not set, as the rules of
///   XDG state. The folder is then `~/.local/state/thunderbox`.
/// - On macOS, the default folder is `~/Library/Application Support/thunderbox`.
pub fn place(
    args: &StoreArgs,
    variable: impl Fn(&str) -> Option<OsString>,
    system: System,
    key: &str,
) -> Place {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    if args.no_store || set(NO_STORE_VARIABLE).is_some_and(|value| turns_off(&value)) {
        return Place::Off;
    }
    let name = store_file_name(key);
    if let Some(path) = &args.file {
        return Place::File(path.clone());
    }
    if let Some(folder) = &args.folder {
        return Place::File(folder.join(&name));
    }
    if let Some(path) = set(STORE_FILE_VARIABLE) {
        return Place::File(PathBuf::from(path));
    }
    if let Some(folder) = set(STATE_DIR_VARIABLE) {
        return Place::File(PathBuf::from(folder).join(&name));
    }
    let home = set("HOME").map(PathBuf::from);
    let state = match system {
        System::Linux => set("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| home.map(|home| home.join(".local").join("state"))),
        System::MacOs => home.map(|home| home.join("Library").join("Application Support")),
        System::Other => None,
    };
    state.map_or(Place::NoFolder, |state| {
        Place::File(state.join(FOLDER).join(&name))
    })
}

/// The store file of one run of the program.
pub struct Files {
    /// The data source that keeps the file, while one keeps it.
    kept: Option<Arc<SysinfoSource>>,
    /// The path of the store file. The path is empty for a run that names none.
    path: PathBuf,
    /// The note of the status row that the open gave.
    note: Option<Note>,
    /// The lines about the open that [`Files::close`] returns.
    lines: Vec<String>,
}

impl Files {
    /// Opens the store file for the first data source that keeps one.
    ///
    /// `machines` holds each data source of the kind `sysinfo` of the
    /// dashboard, in the order of their names. The first one that does not
    /// state `store = false` takes the file. Every other one keeps no file,
    /// because one file holds one store. ADR 0185 in `docs/contributor/adr`
    /// records the rule.
    pub fn open(machines: &[Arc<SysinfoSource>], place: &Place, key: &str) -> Self {
        let none = Self {
            kept: None,
            path: PathBuf::new(),
            note: None,
            lines: Vec::new(),
        };
        let Some(machine) = machines.iter().find(|machine| machine.keeps_store_file()) else {
            return none;
        };
        match place {
            Place::Off => none,
            Place::NoFolder => Self {
                note: Some(NO_FOLDER),
                lines: vec![
                    "The program saved no samples, because it found no folder for the store \
                     file."
                        .to_string(),
                ],
                ..none
            },
            Place::File(path) => {
                let state = machine.open_store_file(path, key);
                let kept =
                    matches!(state, StoreFileState::Kept { .. }).then(|| Arc::clone(machine));
                Self {
                    kept,
                    path: path.clone(),
                    note: note_of(&state),
                    lines: lines_of(&state, path),
                }
            }
        }
    }

    /// Returns the note that the status row writes about the store file, or
    /// `None` when nothing is out of the ordinary.
    pub fn note(&self) -> Option<Note> {
        let Some(machine) = &self.kept else {
            return self.note;
        };
        if machine.store_file_fault().is_some() {
            return Some(WRITE_FAULT);
        }
        let of_writes = || machine.day_faults_of_writes().first().map(note_of_day);
        self.note.or_else(of_writes)
    }

    /// Writes the store file one last time, and lets the lock go.
    ///
    /// The method returns the lines that the program writes to the standard
    /// error after the restore of the terminal. Each line names the path and
    /// the reason of one fault. The method returns no line for a run with no
    /// fault. ADR 0222 in `docs/contributor/adr` records the rule.
    pub fn close(&mut self) -> Vec<String> {
        let mut lines = std::mem::take(&mut self.lines);
        if let Some(machine) = self.kept.take() {
            machine.close_store_file();
            let days = machine.day_faults_of_writes();
            lines.extend(days.iter().map(|fault| day_line(fault, &self.path)));
            if let Some(cause) = machine.store_file_fault() {
                lines.push(format!(
                    "The last write of the store file {} returned an error, so the newest \
                     samples are lost. {cause}",
                    self.path.display()
                ));
            }
        }
        lines
    }
}

/// Returns the note of the status row for the state of an open.
///
/// The row has room for one sentence. A whole file that the program could not read
/// comes before a part of one.
fn note_of(state: &StoreFileState) -> Option<Note> {
    match state {
        StoreFileState::Kept { moved: Some(_), .. } => Some(MOVED),
        StoreFileState::Kept { days, .. } => days.first().map(note_of_day),
        StoreFileState::Locked => Some(LOCKED),
        StoreFileState::CannotWrite(_) => Some(CANNOT_WRITE),
        StoreFileState::NotStoreFile(_) => Some(NOT_STORE_FILE),
        StoreFileState::CannotRead(_) => Some(CANNOT_READ),
        StoreFileState::CannotMove { .. } => Some(CANNOT_MOVE),
    }
}

/// Returns the note of the status row for one fault of a day file.
fn note_of_day(fault: &DayFault) -> Note {
    match fault {
        DayFault::Damaged { .. } => DAY_DAMAGED,
        DayFault::NotCopied { .. } => NOT_COPIED,
    }
}

/// Returns the sentences about one fault of a day file. `path` is the path of the
/// store file.
pub fn day_line(fault: &DayFault, path: &Path) -> String {
    match fault {
        DayFault::Damaged { file, copy } => {
            let copy = match copy {
                Some(copy) => format!("It copied the damaged file to {}.", copy.display()),
                None => "It could not write a copy of the damaged file.".to_string(),
            };
            format!(
                "The program found damage in the day file {}, and it kept each sample that it \
                 could read. {copy}",
                file.display()
            )
        }
        DayFault::NotCopied { file, cause } => format!(
            "The program could not copy the samples of the store file {} into the day files, \
             so that file stays. The fault is at {}. {cause}",
            path.display(),
            file.display()
        ),
    }
}

/// Returns the lines of the exit for the state of an open of `path`. A state with
/// no fault gives no line.
///
/// The lock of another program is no fault. That program saves the samples of
/// the same machine, so no sample is lost.
fn lines_of(state: &StoreFileState, path: &Path) -> Vec<String> {
    let name = path.display();
    let line = match state {
        StoreFileState::Kept { moved, days, .. } => {
            let moved = moved.iter().map(|(fault, bad)| {
                format!(
                    "The program could not read the old store file {name}, so it moved that \
                     file to {}. {fault}",
                    bad.display()
                )
            });
            let days = days.iter().map(|fault| day_line(fault, path));
            return moved.chain(days).collect();
        }
        StoreFileState::Locked => return Vec::new(),
        StoreFileState::CannotWrite(cause) => format!(
            "The program saved no samples, because it cannot write the store file {name}. {cause}"
        ),
        StoreFileState::NotStoreFile(cause) => {
            format!("The program saved no samples, because {name} is not a store file. {cause}")
        }
        StoreFileState::CannotRead(cause) => format!(
            "The program saved no samples, because it cannot read the store file {name}. {cause}"
        ),
        StoreFileState::CannotMove { fault, cause } => format!(
            "The program saved no samples, because it can neither read nor move the store file \
             {name}. {fault} {cause}"
        ),
    };
    vec![line]
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "build-01";
    const NAME: &str = "sysinfo-build-01.bin.gz";

    /// Returns a reader of the environment that holds these variables alone.
    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let pairs: Vec<(String, OsString)> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_string(), OsString::from(value)))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(own, _)| own == name)
                .map(|(_, value)| value.clone())
        }
    }

    fn file(path: &str) -> Place {
        Place::File(PathBuf::from(path))
    }

    fn args(no_store: bool, file: Option<&str>, folder: Option<&str>) -> StoreArgs {
        StoreArgs {
            no_store,
            file: file.map(PathBuf::from),
            folder: folder.map(PathBuf::from),
        }
    }

    const HOME: (&str, &str) = ("HOME", "/home/alex");

    #[test]
    fn the_default_folder_of_linux_is_in_the_state_folder_of_the_home_folder() {
        assert_eq!(
            place(&StoreArgs::default(), env(&[HOME]), System::Linux, KEY),
            file(&format!("/home/alex/.local/state/thunderbox/{NAME}"))
        );
    }

    #[test]
    fn linux_takes_an_absolute_xdg_state_home() {
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[HOME, ("XDG_STATE_HOME", "/var/state/alex")]),
                System::Linux,
                KEY
            ),
            file(&format!("/var/state/alex/thunderbox/{NAME}"))
        );
    }

    #[test]
    fn linux_ignores_an_empty_or_relative_xdg_state_home() {
        for value in ["", "state"] {
            assert_eq!(
                place(
                    &StoreArgs::default(),
                    env(&[HOME, ("XDG_STATE_HOME", value)]),
                    System::Linux,
                    KEY
                ),
                file(&format!("/home/alex/.local/state/thunderbox/{NAME}")),
                "The value {value:?} of XDG_STATE_HOME must count as not set."
            );
        }
    }

    #[test]
    fn the_default_folder_of_macos_is_in_the_application_support_folder() {
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[HOME, ("XDG_STATE_HOME", "/var/state/alex")]),
                System::MacOs,
                KEY
            ),
            file(&format!(
                "/home/alex/Library/Application Support/thunderbox/{NAME}"
            )),
            "macOS must not read XDG_STATE_HOME."
        );
    }

    #[test]
    fn no_home_folder_gives_no_folder() {
        for system in [System::Linux, System::MacOs, System::Other] {
            assert_eq!(
                place(&StoreArgs::default(), env(&[("HOME", "")]), system, KEY),
                Place::NoFolder
            );
        }
        assert_eq!(
            place(&StoreArgs::default(), env(&[HOME]), System::Other, KEY),
            Place::NoFolder,
            "A system with no default folder must give no folder."
        );
    }

    #[test]
    fn the_environment_wins_over_the_default_folder() {
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[HOME, (STATE_DIR_VARIABLE, "/srv/tb")]),
                System::Linux,
                KEY
            ),
            file(&format!("/srv/tb/{NAME}"))
        );
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[HOME, (STORE_FILE_VARIABLE, "/srv/one.gz")]),
                System::MacOs,
                KEY
            ),
            file("/srv/one.gz")
        );
    }

    #[test]
    fn in_the_environment_the_file_wins_over_the_folder() {
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[
                    (STATE_DIR_VARIABLE, "/srv/tb"),
                    (STORE_FILE_VARIABLE, "/srv/one.gz")
                ]),
                System::Linux,
                KEY
            ),
            file("/srv/one.gz")
        );
    }

    #[test]
    fn an_empty_variable_counts_as_a_variable_that_is_not_set() {
        assert_eq!(
            place(
                &StoreArgs::default(),
                env(&[HOME, (STORE_FILE_VARIABLE, ""), (STATE_DIR_VARIABLE, "")]),
                System::Linux,
                KEY
            ),
            file(&format!("/home/alex/.local/state/thunderbox/{NAME}"))
        );
    }

    #[test]
    fn the_command_line_wins_over_the_environment() {
        let both = env(&[
            HOME,
            (STATE_DIR_VARIABLE, "/srv/tb"),
            (STORE_FILE_VARIABLE, "/srv/one.gz"),
        ]);
        assert_eq!(
            place(
                &args(false, None, Some("/tmp/x")),
                &both,
                System::Linux,
                KEY
            ),
            file(&format!("/tmp/x/{NAME}")),
            "The folder of the command line must win over the file of the environment."
        );
        assert_eq!(
            place(
                &args(false, Some("/tmp/y.gz"), None),
                &both,
                System::Linux,
                KEY
            ),
            file("/tmp/y.gz")
        );
    }

    #[test]
    fn the_option_no_store_wins_over_every_place() {
        assert_eq!(
            place(
                &args(true, Some("/tmp/y.gz"), None),
                env(&[HOME, (STORE_FILE_VARIABLE, "/srv/one.gz")]),
                System::Linux,
                KEY
            ),
            Place::Off
        );
    }

    #[test]
    fn the_variable_no_store_wins_over_every_place() {
        for value in ["1", "true", "TRUE", "yes", "Yes", "on", "ON"] {
            assert_eq!(
                place(
                    &args(false, Some("/tmp/y.gz"), None),
                    env(&[HOME, (NO_STORE_VARIABLE, value)]),
                    System::Linux,
                    KEY
                ),
                Place::Off,
                "The value {value:?} must turn the file off."
            );
        }
    }

    #[test]
    fn only_four_values_of_the_variable_no_store_turn_the_file_off() {
        for value in ["1", "true", "TRUE", "yes", "on", "On"] {
            assert!(turns_off(OsStr::new(value)), "{value:?}");
        }
        for value in ["", "0", "false", "no", "off", "2", "y", " 1", "enabled"] {
            assert!(
                !turns_off(OsStr::new(value)),
                "The value {value:?} must leave the file on."
            );
        }
    }

    #[test]
    fn a_relative_path_of_the_command_line_stays_relative() {
        assert_eq!(
            place(
                &args(false, None, Some("state")),
                env(&[HOME]),
                System::Linux,
                KEY
            ),
            Place::File(Path::new("state").join(NAME))
        );
    }

    #[test]
    fn each_state_of_an_open_gives_its_note_and_its_line() {
        use thunderbox_source_sysinfo::StoreFileFault::Magic;
        let path = Path::new("/srv/x");
        let cause = || "No room.".to_string();
        let good = StoreFileState::Kept {
            restored: 3,
            moved: None,
            days: Vec::new(),
        };
        assert_eq!((note_of(&good), lines_of(&good, path)), (None, vec![]));
        let locked = StoreFileState::Locked;
        assert_eq!(
            (note_of(&locked), lines_of(&locked, path)),
            (Some(LOCKED), vec![]),
            "The other program saves the samples, so the exit writes no line."
        );
        let moved = StoreFileState::Kept {
            restored: 0,
            moved: Some((Magic, PathBuf::from("/srv/x.bad"))),
            days: Vec::new(),
        };
        assert_eq!(note_of(&moved), Some(MOVED));
        assert_eq!(
            lines_of(&moved, path),
            [
                "The program could not read the old store file /srv/x, so it moved that file \
                 to /srv/x.bad. The file does not start with the magic number TBXSTORE."
            ]
        );
        for (state, note, middle) in [
            (
                StoreFileState::CannotWrite(cause()),
                CANNOT_WRITE,
                "it cannot write the store file /srv/x.",
            ),
            (
                StoreFileState::NotStoreFile(cause()),
                NOT_STORE_FILE,
                "/srv/x is not a store file.",
            ),
            (
                StoreFileState::CannotRead(cause()),
                CANNOT_READ,
                "it cannot read the store file /srv/x.",
            ),
            (
                StoreFileState::CannotMove {
                    fault: Magic,
                    cause: cause(),
                },
                CANNOT_MOVE,
                "it can neither read nor move the store file /srv/x. The file does not start \
                 with the magic number TBXSTORE.",
            ),
        ] {
            assert_eq!(note_of(&state), Some(note));
            assert_eq!(
                lines_of(&state, path),
                [format!(
                    "The program saved no samples, because {middle} No room."
                )]
            );
        }
    }

    #[test]
    fn each_fault_of_a_day_file_gives_its_note_and_a_line_of_its_own() {
        use thunderbox_source_sysinfo::StoreFileFault::Magic;
        let path = Path::new("/srv/x");
        let damaged = |copy: Option<&str>| DayFault::Damaged {
            file: PathBuf::from("/srv/x.2026-12-31"),
            copy: copy.map(PathBuf::from),
        };
        let stays = DayFault::NotCopied {
            file: PathBuf::from("/srv/x.2026-12-30"),
            cause: "No room.".to_string(),
        };
        let kept = |moved, days| StoreFileState::Kept {
            restored: 3,
            moved,
            days,
        };
        let bad = "The program found damage in the day file /srv/x.2026-12-31, and it kept each \
                   sample that it could read.";
        let all = kept(
            None,
            vec![damaged(Some("/srv/x.bad")), damaged(None), stays.clone()],
        );
        assert_eq!(note_of(&all), Some(DAY_DAMAGED));
        assert_eq!(
            lines_of(&all, path),
            [
                format!("{bad} It copied the damaged file to /srv/x.bad."),
                format!("{bad} It could not write a copy of the damaged file."),
                "The program could not copy the samples of the store file /srv/x into the day \
                 files, so that file stays. The fault is at /srv/x.2026-12-30. No room."
                    .to_string(),
            ]
        );
        assert_eq!(note_of(&kept(None, vec![stays])), Some(NOT_COPIED));
        let both = kept(
            Some((Magic, PathBuf::from("/srv/x.bad"))),
            vec![damaged(None)],
        );
        assert_eq!(note_of(&both), Some(MOVED));
        assert_eq!(lines_of(&both, path).len(), 2);
    }

    #[test]
    fn each_sentence_fits_80_columns_and_its_short_form_fits_30() {
        for note in [
            LOCKED,
            CANNOT_WRITE,
            NO_FOLDER,
            NOT_STORE_FILE,
            CANNOT_READ,
            CANNOT_MOVE,
            MOVED,
            DAY_DAMAGED,
            NOT_COPIED,
            WRITE_FAULT,
        ] {
            assert!(note.whole.chars().count() <= 80, "{note:?}");
            assert!(note.short.chars().count() <= 30, "{note:?}");
        }
    }

    #[test]
    fn a_place_that_is_off_opens_no_file_and_writes_no_sentence() {
        let machine = Arc::new(SysinfoSource::new());
        let mut files = Files::open(&[machine], &Place::Off, KEY);
        assert_eq!(files.note(), None);
        assert!(files.kept.is_none());
        assert!(
            files.close().is_empty(),
            "A person who turns the file off must read no line at the exit."
        );
    }

    #[test]
    fn no_folder_writes_its_sentence_only_for_a_dashboard_that_keeps_a_store() {
        let machine = Arc::new(SysinfoSource::new());
        let mut files = Files::open(&[machine], &Place::NoFolder, KEY);
        assert_eq!(files.note(), Some(NO_FOLDER));
        assert_eq!(
            files.close(),
            ["The program saved no samples, because it found no folder for the store file."]
        );
        assert_eq!(
            Files::open(&[], &Place::NoFolder, KEY).note(),
            None,
            "A dashboard that does not read this machine keeps no store."
        );
    }

    /// A folder for one test under the temporary folder of the system. The
    /// folder leaves when the value drops.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("thunderbox-files-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Returns a data source from the text of a declaration.
    fn declared(text: &str) -> Arc<SysinfoSource> {
        let dashboard =
            thunderbox_core::Dashboard::from_toml(&format!("title = \"x\"\n[source.m]\n{text}"))
                .expect("The test must hold a correct dashboard.");
        let declaration = &dashboard.sources["m"];
        Arc::new(SysinfoSource::from_declaration(declaration).expect("The declaration must load."))
    }

    /// Asks the data source for one sample. Its declaration states
    /// `collect = "query"`, so the query takes the sample itself.
    fn take_a_sample(machine: &SysinfoSource) {
        use thunderbox_core::{Query, QueryRequest, TimeRange};
        use thunderbox_source::DataSource;
        let now = thunderbox_core::now_ms();
        let query = Query {
            source: "m".into(),
            expr: "cpu".to_string(),
        };
        let request = QueryRequest::new(query, &TimeRange::default(), now, 10);
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(machine.query(request))
            .expect("The query must answer.");
    }

    const BY_QUERY: &str = "kind = \"sysinfo\"\ncollect = \"query\"";

    #[test]
    fn the_first_data_source_that_keeps_a_store_takes_the_file() {
        let scratch = Scratch::new("first");
        let path = scratch.0.join(NAME);
        let off = declared("kind = \"sysinfo\"\nstore = false");
        let first = declared(BY_QUERY);
        let second = declared("kind = \"sysinfo\"");
        let mut files = Files::open(
            &[Arc::clone(&off), Arc::clone(&first), Arc::clone(&second)],
            &Place::File(path.clone()),
            KEY,
        );
        assert_eq!(files.note(), None, "One data source must keep the file.");
        assert!(
            files
                .kept
                .as_ref()
                .is_some_and(|kept| Arc::ptr_eq(kept, &first)),
            "The first data source that keeps a store must take the file."
        );
        take_a_sample(&first);
        assert!(
            files.close().is_empty(),
            "A run with no fault must write no line."
        );
        let names = std::fs::read_dir(&scratch.0).unwrap();
        let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        assert!(
            names
                .into_iter()
                .any(|name| name.starts_with(&format!("{NAME}.20"))),
            "The close must write the file of the day."
        );
        assert!(
            files.kept.is_none(),
            "The close must let the data source go."
        );
    }

    #[test]
    fn a_dashboard_where_each_data_source_states_store_false_opens_no_file() {
        let scratch = Scratch::new("off");
        let path = scratch.0.join(NAME);
        let off = declared("kind = \"sysinfo\"\nstore = false");
        let mut files = Files::open(&[off], &Place::File(path.clone()), KEY);
        assert_eq!(files.note(), None);
        files.close();
        assert!(
            !scratch.0.exists(),
            "No data source keeps a store, so no folder may exist."
        );
    }

    #[test]
    fn a_fault_of_a_write_gives_its_sentence_in_place_of_no_sentence() {
        let scratch = Scratch::new("fault");
        let machine = declared(BY_QUERY);
        let path = scratch.0.join(NAME);
        let mut files = Files::open(&[Arc::clone(&machine)], &Place::File(path.clone()), KEY);
        assert_eq!(files.note(), None, "A good open must write no sentence.");
        take_a_sample(&machine);
        // A plain file at the place of the folder stops the last write.
        std::fs::remove_dir_all(&scratch.0).unwrap();
        std::fs::write(&scratch.0, b"").unwrap();
        machine.close_store_file();
        assert_eq!(files.note(), Some(WRITE_FAULT));
        let lines = files.close();
        assert!(
            lines.len() == 1
                && lines[0].starts_with(&format!(
                    "The last write of the store file {} returned an error, so the newest \
                     samples are lost. ",
                    path.display()
                ))
                && lines[0].contains("os error"),
            "The line must hold the path and the reason. {lines:?}"
        );
        std::fs::remove_file(&scratch.0).unwrap();
    }

    /// Returns the paths of the day files in the folder of `path`.
    fn day_files(path: &Path) -> Vec<PathBuf> {
        let folder = std::fs::read_dir(path.parent().unwrap()).unwrap();
        let start = format!("{NAME}.2");
        folder
            .map(|entry| entry.unwrap().path())
            .filter(|file| {
                let name = file.file_name().unwrap().to_string_lossy();
                name.starts_with(&start)
            })
            .collect()
    }

    /// Puts bytes that are no chunk before the chunks of each day file.
    fn damage(path: &Path) {
        let written = day_files(path);
        assert!(!written.is_empty(), "The first run must write a file.");
        for file in &written {
            let whole = std::fs::read(file).unwrap();
            let bytes = [&b"damage"[..], &whole].concat();
            std::fs::write(file, bytes).unwrap();
        }
    }

    #[test]
    fn damage_that_a_write_finds_gives_the_sentence_and_the_line_of_a_damaged_day_file() {
        let scratch = Scratch::new("damage-of-a-write");
        let machine = declared(BY_QUERY);
        let path = scratch.0.join(NAME);
        let place = Place::File(path.clone());
        let mut files = Files::open(&[Arc::clone(&machine)], &place, KEY);
        take_a_sample(&machine);
        files.close();
        // A second run opens a whole file. The file then gets damage.
        let machine = declared(BY_QUERY);
        let mut files = Files::open(&[Arc::clone(&machine)], &place, KEY);
        assert_eq!(files.note(), None, "The file has no damage yet.");
        damage(&path);
        take_a_sample(&machine);
        machine.close_store_file();
        assert_eq!(files.note(), Some(DAY_DAMAGED));
        let lines = files.close();
        assert!(
            lines.len() == 1
                && lines[0].starts_with("The program found damage in the day file ")
                && lines[0].contains("It copied the damaged file to "),
            "{lines:?}"
        );
    }

    #[test]
    fn the_sentence_of_the_open_stays_when_a_write_finds_damage() {
        let scratch = Scratch::new("two-faults");
        let machine = declared(BY_QUERY);
        let path = scratch.0.join(NAME);
        let place = Place::File(path.clone());
        let mut files = Files::open(&[Arc::clone(&machine)], &place, KEY);
        take_a_sample(&machine);
        files.close();
        // The old store file has no end, so the open moves it.
        let whole = std::fs::read(&day_files(&path)[0]).unwrap();
        std::fs::write(&path, &whole[..whole.len() - 4]).unwrap();
        let machine = declared(BY_QUERY);
        let mut files = Files::open(&[Arc::clone(&machine)], &place, KEY);
        assert_eq!(files.note(), Some(MOVED));
        damage(&path);
        take_a_sample(&machine);
        machine.close_store_file();
        assert_eq!(
            files.note(),
            Some(MOVED),
            "The row has room for one sentence."
        );
        assert_eq!(files.close().len(), 2, "The exit must name both faults.");
    }

    #[test]
    fn a_second_program_on_one_file_writes_the_sentence_of_the_lock() {
        let scratch = Scratch::new("second");
        let path = Place::File(scratch.0.join(NAME));
        let mut first = Files::open(&[declared("kind = \"sysinfo\"")], &path, KEY);
        let second = Files::open(&[declared("kind = \"sysinfo\"")], &path, KEY);
        assert_eq!(second.note(), Some(LOCKED));
        first.close();
    }
}
