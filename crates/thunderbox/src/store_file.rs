//! The place of the store file, and the part of the program that opens and
//! closes it.
//!
//! The data source sysinfo keeps its samples in a store. The store file holds
//! that store on a disk, so the samples stay after a restart. The data source
//! writes and reads the file. This module decides where the file lives, and
//! which declaration of the data source keeps it. ADR 0185 in
//! `docs/contributor/adr` records the rules.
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
use std::path::PathBuf;
use std::sync::Arc;

use thunderbox_source_sysinfo::{StoreFileState, SysinfoSource, store_file_name};

/// The variable that gives the whole path of the store file.
pub const STORE_FILE_VARIABLE: &str = "THUNDERBOX_STORE_FILE";

/// The variable that gives the folder of the store file.
pub const STATE_DIR_VARIABLE: &str = "THUNDERBOX_STATE_DIR";

/// The variable that turns the store file off.
pub const NO_STORE_VARIABLE: &str = "THUNDERBOX_NO_STORE";

/// The name of the folder of the program inside the default folder.
const FOLDER: &str = "thunderbox";

/// The sentence of the status row when another program holds the lock.
pub const LOCKED: &str = "Another program writes the store file, so this program saves no samples.";

/// The sentence of the status row when the program cannot make the folder or
/// the lock file.
pub const CANNOT_WRITE: &str = "The program cannot write the store file, so it saves no samples.";

/// The sentence of the status row when no level states a place, and the
/// system gives no home folder.
pub const NO_FOLDER: &str =
    "The program finds no folder for the store file, so it saves no samples.";

/// The sentence of the status row when the program cannot read the old file.
///
/// The data source moved that file to the same name with `.bad` at the end.
pub const MOVED: &str =
    "The program cannot read the old store file, so it starts with no saved samples.";

/// The sentence of the status row when the last write returned an error.
pub const WRITE_FAULT: &str = "The last write of the store file returned an error.";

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
    // An empty variable counts as a variable that is not set.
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
    /// The sentence of the status row that the open gave.
    note: Option<&'static str>,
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
            note: None,
        };
        let Some(machine) = machines.iter().find(|machine| machine.keeps_store_file()) else {
            return none;
        };
        match place {
            Place::Off => none,
            Place::NoFolder => Self {
                kept: None,
                note: Some(NO_FOLDER),
            },
            Place::File(path) => {
                let state = machine.open_store_file(path, key);
                let kept =
                    matches!(state, StoreFileState::Kept { .. }).then(|| Arc::clone(machine));
                Self {
                    kept,
                    note: note_of(&state),
                }
            }
        }
    }

    /// Returns the sentence that the status row writes about the store file,
    /// or `None` when nothing is out of the ordinary.
    pub fn note(&self) -> Option<&'static str> {
        let fault = self
            .kept
            .as_ref()
            .is_some_and(|machine| machine.store_file_fault().is_some());
        if fault { Some(WRITE_FAULT) } else { self.note }
    }

    /// Writes the store file one last time, and lets the lock go.
    pub fn close(&mut self) {
        if let Some(machine) = self.kept.take() {
            machine.close_store_file();
        }
    }
}

/// Returns the sentence of the status row for the state of an open.
fn note_of(state: &StoreFileState) -> Option<&'static str> {
    match state {
        StoreFileState::Kept { moved: None, .. } => None,
        StoreFileState::Kept { moved: Some(_), .. } => Some(MOVED),
        StoreFileState::Locked => Some(LOCKED),
        StoreFileState::CannotWrite(_) => Some(CANNOT_WRITE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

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
    fn each_state_of_an_open_gives_its_sentence() {
        assert_eq!(
            note_of(&StoreFileState::Kept {
                restored: 3,
                moved: None
            }),
            None
        );
        assert_eq!(note_of(&StoreFileState::Locked), Some(LOCKED));
        assert_eq!(
            note_of(&StoreFileState::CannotWrite("no room".into())),
            Some(CANNOT_WRITE)
        );
        assert_eq!(
            note_of(&StoreFileState::Kept {
                restored: 0,
                moved: Some((
                    thunderbox_source_sysinfo::StoreFileFault::Magic,
                    PathBuf::from("/x.bad")
                ))
            }),
            Some(MOVED)
        );
    }

    #[test]
    fn a_place_that_is_off_opens_no_file_and_writes_no_sentence() {
        let machine = Arc::new(SysinfoSource::new());
        let files = Files::open(&[machine], &Place::Off, KEY);
        assert_eq!(files.note(), None);
        assert!(files.kept.is_none());
    }

    #[test]
    fn no_folder_writes_its_sentence_only_for_a_dashboard_that_keeps_a_store() {
        let machine = Arc::new(SysinfoSource::new());
        assert_eq!(
            Files::open(&[machine], &Place::NoFolder, KEY).note(),
            Some(NO_FOLDER)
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

    #[test]
    fn the_first_data_source_that_keeps_a_store_takes_the_file() {
        let scratch = Scratch::new("first");
        let path = scratch.0.join(NAME);
        let off = declared("kind = \"sysinfo\"\nstore = false");
        let first = declared("kind = \"sysinfo\"");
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
        files.close();
        assert!(path.exists(), "The close must write the file.");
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
        let machine = declared("kind = \"sysinfo\"");
        let path = scratch.0.join(NAME);
        let mut files = Files::open(&[Arc::clone(&machine)], &Place::File(path.clone()), KEY);
        assert_eq!(files.note(), None, "A good open must write no sentence.");
        // A folder at the place of the temporary file stops the last write.
        let mut temp = path.into_os_string();
        temp.push(".tmp");
        std::fs::create_dir_all(&temp).unwrap();
        machine.close_store_file();
        assert_eq!(files.note(), Some(WRITE_FAULT));
        files.close();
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
