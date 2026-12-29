//! Tests that compare the help text with the keys, the options, and the
//! variables that the program reads.
//!
//! A person learns the keys from four texts: [`HELP`], the hints of the status
//! row, the page `docs/user/reference/command-line.md`, and a copy of [`KEYS`]
//! in an example. The tests take the names from [`HELP`]. They press each key,
//! and they compare the other texts with [`HELP`]. ADR 0217 in
//! `docs/contributor/adr` records the rules and the gaps.
//!
//! A test runs an async runtime of one thread, which works only while the test
//! waits on it. No query therefore ends between a key and the read of its
//! effect.

use super::*;
use ratatui::buffer::Buffer;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

/// The place of [`HELP`], as a failure names it.
const HELP_PLACE: &str = "the constant HELP of crates/thunderbox/src/lib.rs";

/// The page that holds the tables of the keys.
const PAGE: &str = "docs/user/reference/command-line.md";

/// The example that holds a copy of [`KEYS`].
const EXAMPLE: &str = "crates/thunderbox-dashboard/examples/full_embed.rs";

/// The key that stops the program in every state.
const CONTROL_C: KeyEvent = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);

/// The keys that a text names with a word, and the code of each one. The key
/// `Ctrl+C` is [`CONTROL_C`].
const WORDS: [(&str, KeyCode); 13] = [
    ("Esc", KeyCode::Esc),
    ("Tab", KeyCode::Tab),
    ("Shift+Tab", KeyCode::BackTab),
    ("Left", KeyCode::Left),
    ("Right", KeyCode::Right),
    ("Up", KeyCode::Up),
    ("Down", KeyCode::Down),
    ("PgUp", KeyCode::PageUp),
    ("PgDn", KeyCode::PageDown),
    ("Home", KeyCode::Home),
    ("End", KeyCode::End),
    ("Enter", KeyCode::Enter),
    ("Space", KeyCode::Char(' ')),
];

/// The keys that hold no character and that no word of [`WORDS`] names.
const OTHER_CODES: [KeyCode; 10] = [
    KeyCode::Null,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Insert,
    KeyCode::CapsLock,
    KeyCode::ScrollLock,
    KeyCode::NumLock,
    KeyCode::PrintScreen,
    KeyCode::Pause,
    KeyCode::Menu,
];

/// Returns the key press that a name of a key stands for.
fn key_of(name: &str) -> Option<KeyEvent> {
    if name == "Ctrl+C" {
        return Some(CONTROL_C);
    }
    let mut chars = name.chars();
    let code = match (chars.next(), chars.next()) {
        (Some(c), None) => KeyCode::Char(c),
        _ => WORDS.iter().find(|(word, _)| *word == name)?.1,
    };
    Some(KeyEvent::new(code, KeyModifiers::NONE))
}

/// Returns the name of a key press, in the form of [`HELP`].
fn name_of(key: KeyEvent) -> String {
    if key == CONTROL_C {
        return "Ctrl+C".to_string();
    }
    let word = WORDS.iter().find(|(_, code)| *code == key.code);
    let name = match (word, key.code) {
        (Some((word, _)), _) => (*word).to_string(),
        (None, KeyCode::Char(c)) => c.to_string(),
        (None, code) => format!("{code:?}"),
    };
    [
        (KeyModifiers::CONTROL, "Ctrl"),
        (KeyModifiers::ALT, "Alt"),
        (KeyModifiers::SHIFT, "Shift"),
    ]
    .into_iter()
    .filter(|(modifier, _)| key.modifiers.contains(*modifier))
    .map(|(_, word)| format!("{word}+"))
    .collect::<String>()
        + &name
}

/// Returns each key press that a test tries: each printable character of
/// ASCII, one other character, each key of [`WORDS`], and other keys.
fn every_key() -> Vec<KeyEvent> {
    ('!'..='~')
        .chain(['é'])
        .map(KeyCode::Char)
        .chain((1..=12).map(KeyCode::F))
        .chain(OTHER_CODES)
        .chain(WORDS.map(|(_, code)| code))
        .map(|code| KeyEvent::new(code, KeyModifiers::NONE))
        .chain([CONTROL_C])
        .collect()
}

// The readers of the texts.

/// Returns the lines of a section of the help text, from the line after its
/// title to the first empty line.
///
/// # Errors
///
/// Returns an error when the text holds no such section, or an empty one.
fn section<'a>(help: &'a str, title: &str) -> Result<Vec<&'a str>, String> {
    let lines: Vec<&str> = help
        .lines()
        .skip_while(|line| *line != format!("{title}:"))
        .skip(1)
        .take_while(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        return Err(format!("The help text holds no lines in {title}."));
    }
    Ok(lines)
}

/// Returns the names of each row of a section.
///
/// A row starts at column 4 with its names, and its sentence starts `width`
/// columns later. A line that starts with spaces up to that place continues
/// the row before.
///
/// # Errors
///
/// Returns an error for a line that is not a row and continues no row. A row
/// that the function cannot read is therefore never lost.
fn rows<'a>(help: &'a str, title: &str, width: usize) -> Result<Vec<&'a str>, String> {
    let mut found = Vec::new();
    for line in section(help, title)? {
        let fault = || format!("The section {title} holds a line of another form: {line:?}.");
        let (names, sentence) = line.split_at_checked(4 + width).ok_or_else(fault)?;
        let continues = names.trim().is_empty() && !found.is_empty();
        if !sentence.starts_with(|c: char| c != ' ') {
            return Err(fault());
        }
        if continues {
            continue;
        }
        let own = names.strip_prefix("    ").ok_or_else(fault)?;
        if own.starts_with(' ') || !own.ends_with(' ') {
            return Err(fault());
        }
        found.push(own.trim_end());
    }
    Ok(found)
}

/// Returns the names of a row that holds two forms: `+, =` and `,  <`.
///
/// A space stands between two names. The comma at the end of a longer word
/// separates two names, and a comma alone is the name of a key.
fn names_of_row(row: &str) -> Vec<String> {
    row.split_whitespace()
        .map(|word| match word.strip_suffix(',') {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => word.to_string(),
        })
        .collect()
}

/// Returns the names of the keys of the section `Keys` of a help text.
///
/// # Errors
///
/// Returns an error for a section that [`rows`] cannot read, for a name that
/// is no key, and for a key that stands two times.
fn help_keys(help: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    for row in rows(help, "Keys", 10)? {
        for name in names_of_row(row) {
            if key_of(&name).is_none() {
                return Err(format!("The section Keys names {name}, which is no key."));
            }
            if !found.insert(name.clone()) {
                return Err(format!("The section Keys names the key {name} two times."));
            }
        }
    }
    Ok(found)
}

/// Returns the names of the keys that stand in the sentences of a text.
///
/// A name is a word of [`WORDS`], or a word of one character. The article `a`
/// has one character too, so the function reads no key `a`.
fn keys_in_sentences(text: &str) -> BTreeSet<String> {
    text.split_whitespace()
        .map(|word| match word.strip_suffix(['.', ',']) {
            Some(name) if !name.is_empty() => name,
            _ => word,
        })
        .filter(|word| !matches!(*word, "a" | "A") && key_of(word).is_some())
        .map(str::to_string)
        .collect()
}

/// Returns the names of the keys that a list of hints names.
///
/// Two spaces stand between two hints, and the first word of a hint holds its
/// keys. The word is a name such as `esc`, two names with a slash between them,
/// or one character for each key, as in `,.i sort`. The word `arrows` stands
/// for the two keys of `arrows`.
fn keys_of_hints(hints: &str, arrows: [&str; 2]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for hint in hints.split("  ") {
        let keys = hint.split(' ').next().unwrap_or_default();
        for key in keys.split('/').filter(|key| !key.is_empty()) {
            let word = WORDS
                .iter()
                .find(|(word, _)| word.to_lowercase() == key)
                .map(|(word, _)| (*word).to_string());
            if key == "arrows" {
                found.extend(arrows.map(str::to_string));
            } else if let Some(word) = word {
                found.insert(word);
            } else if key.len() > 1 && key.chars().all(char::is_alphabetic) {
                // The word names no key, so the comparison reports it whole.
                found.insert(key.to_string());
            } else {
                found.extend(key.chars().map(String::from));
            }
        }
    }
    found
}

/// Returns the names of the keys in the first column of the tables below a
/// heading of a page.
///
/// # Errors
///
/// Returns an error when the heading or its table does not exist, and for a
/// row that names no key.
fn page_keys(page: &str, heading: &str) -> Result<BTreeSet<String>, String> {
    let mut found = BTreeSet::new();
    let lines = page
        .lines()
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| !line.starts_with('#'));
    for line in lines.filter(|line| line.starts_with("| ") && !line.starts_with("| key |")) {
        let cell = line.split('|').nth(1).unwrap_or_default().trim();
        let names: Vec<&str> = match cell {
            "up arrow" => vec!["Up"],
            "down arrow" => vec!["Down"],
            "each other key" => continue,
            _ => cell.split('`').skip(1).step_by(2).collect(),
        };
        if names.is_empty() {
            return Err(format!("A row below {heading:?} names no key: {line}"));
        }
        for name in names {
            if key_of(name).is_none() {
                return Err(format!("A row below {heading:?} names {name}, not a key."));
            }
            found.insert(name.to_string());
        }
    }
    if found.is_empty() {
        return Err(format!(
            "The page holds no table of keys below {heading:?}."
        ));
    }
    Ok(found)
}

/// Returns the text of a file, from the root of the repository.
fn file(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(path))
        .unwrap_or_else(|e| panic!("The test must be able to read the file {path}: {e}."))
}

/// Fails when `text` names a key, an option, or a variable that `other` does
/// not name.
///
/// `kind` is the word `key`, `option`, or `variable`. The other two texts of
/// the arguments name the two places.
fn assert_all_in(
    kind: &str,
    text: &BTreeSet<String>,
    place: &str,
    other: &BTreeSet<String>,
    other_place: &str,
) {
    assert!(
        !text.is_empty(),
        "The test found no {kind} in {place}, so it compares nothing."
    );
    let missing: Vec<&String> = text.difference(other).collect();
    assert!(
        missing.is_empty(),
        "These names of the kind {kind} stand in {place}, and not in {other_place}: \
         {missing:?}. Correct the text that is false."
    );
}

// The states of the program.

/// A dashboard that holds each thing that a key can act on: a row panel, a
/// table panel, a top panel, a chart with groups, a stat panel, and two
/// variables.
const EVERYTHING: &str = r#"
title = "everything"
[source.test]
kind = "testdata"
[[variable]]
name = "first"
options = ["one", "two"]
[[variable]]
name = "second"
options = ["one", "two"]
[[panel]]
title = "row"
kind = "row"
grid = { x = 0, y = 0, w = 24, h = 1 }
[[panel]]
title = "table"
kind = "table"
grid = { x = 0, y = 1, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
[[panel]]
title = "top"
kind = "top"
sort = "cpu"
grid = { x = 12, y = 1, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "processes"
[[panel]]
title = "network"
kind = "timeseries"
group_by = "interface"
grid = { x = 0, y = 9, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "network.rx.interfaces"
[[panel]]
title = "stat"
kind = "stat"
grid = { x = 12, y = 9, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "ramp"
"#;

const ROW: usize = 0;
const TABLE: usize = 1;
const TOP: usize = 2;
const CHART: usize = 3;
const STAT: usize = 4;

/// A state of the program: the panel that the test selects, and the names of
/// the keys that it then presses.
type State = (&'static str, usize, &'static [&'static str]);

/// The states in which a test presses each key of the dashboard.
///
/// A new key that acts in no state of this list needs a new state here.
const STATES: [State; 11] = [
    ("a stat panel is selected", STAT, &[]),
    ("a top panel is selected", TOP, &[]),
    ("the rows of a top panel moved", TOP, &["PgDn"]),
    ("a table panel is selected", TABLE, &[]),
    ("a table panel has a column of the sort", TABLE, &["."]),
    ("a chart with groups is selected", CHART, &[]),
    ("a row panel is selected", ROW, &[]),
    ("a row panel is collapsed", ROW, &["Enter"]),
    ("the time range is held", STAT, &["Left"]),
    (
        "the time range follows the clock behind",
        STAT,
        &["Left", "f"],
    ),
    ("one panel fills the screen", TOP, &["z"]),
];

/// The state in which the dialog shows.
const DIALOG: [State; 1] = [("the dialog shows", STAT, &["q"])];

/// The states in which the menu of the groups shows. The key `Up` acts only
/// when the cursor stands below the first group.
const MENU: [State; 2] = [
    ("the menu shows", CHART, &["Enter"]),
    ("the cursor of the menu moved", CHART, &["Enter", "Down"]),
];

/// The program in one state, with no terminal.
struct Screen {
    dash: DashboardRuntime,
    view: DashboardView,
    dialog: Dialog,
    async_runtime: tokio::runtime::Runtime,
}

impl Screen {
    /// Returns the program in the state `state`, with an answer in each panel
    /// and with no set of queries that runs.
    fn new((name, panel, keys): State) -> Self {
        let async_runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("The test must be able to start the async runtime.");
        let dashboard = Dashboard::from_toml(EVERYTHING).expect("The dashboard must be correct.");
        let sources = sources::build(&dashboard).expect("The data sources must start.");
        let dash = DashboardRuntime::new(dashboard, sources, async_runtime.handle().clone())
            .expect("The runtime must start.");
        let mut view = DashboardView::new();
        view.select(panel);
        let mut screen = Self {
            dash,
            view,
            dialog: Dialog::Closed,
            async_runtime,
        };
        screen.settle();
        for key in keys {
            let event = key_of(key).expect("The state must name a key.");
            assert!(
                screen.press(event),
                "The key {key} must act before the state in which {name}."
            );
            screen.settle();
        }
        screen
    }

    /// Waits for the end of the set of queries, and then draws one frame. A key
    /// of the page needs the height of the panel, which the frame gives.
    fn settle(&mut self) {
        let dash = &self.dash;
        self.async_runtime.block_on(async {
            let start = std::time::Instant::now();
            while dash.is_refreshing() {
                assert!(
                    start.elapsed() < Duration::from_secs(60),
                    "The queries of the dashboard did not end in time."
                );
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
        let area = Rect::new(0, 0, 100, 30);
        let snapshot = dash.snapshot();
        self.view
            .render(dash.dashboard(), &snapshot, area, &mut Buffer::empty(area));
    }

    /// Presses a key, and returns `true` when the key stopped the program or
    /// changed something.
    ///
    /// The function reads the view, the dialog, the time range, the variables,
    /// and the snapshot. Each write of the runtime puts another snapshot into
    /// the channel, so the start of a set of queries is also a change. The
    /// answer of `DashboardView::handle_key` is no proof of a change, so the
    /// function does not read it.
    fn press(&mut self, key: KeyEvent) -> bool {
        let snapshot = self.dash.snapshot();
        let facts = |screen: &Self| {
            (
                format!("{:?}", screen.view),
                screen.dialog,
                screen.dash.time_range().clone(),
                screen.dash.variables().clone(),
            )
        };
        let before = facts(self);
        apply_key(key, &mut self.dash, &mut self.view, &mut self.dialog)
            || !Arc::ptr_eq(&snapshot, &self.dash.snapshot())
            || before != facts(self)
    }
}

/// Presses each key of `keys` in each state, and returns the name of each key
/// that acts, with the first state in which it acts.
///
/// A key that acts gives the program another state, so the function then
/// starts the program again.
fn acting(states: &[State], keys: &[KeyEvent]) -> Vec<(String, &'static str)> {
    let mut left = keys.to_vec();
    let mut found = Vec::new();
    for state in states {
        let mut screen = Screen::new(*state);
        left.retain(|key| {
            let acts = screen.press(*key);
            if acts {
                found.push((name_of(*key), state.0));
                screen = Screen::new(*state);
            }
            !acts
        });
    }
    found
}

/// Returns the names alone of the answer of [`acting`].
fn names(found: Vec<(String, &'static str)>) -> BTreeSet<String> {
    found.into_iter().map(|(name, _)| name).collect()
}

/// Returns the keys of [`HELP`].
fn keys_of_help() -> BTreeSet<String> {
    help_keys(HELP).expect("The section Keys of the help text must be readable.")
}

/// Returns the keys that the sentences of a section of [`HELP`] name.
fn keys_of_section(title: &str) -> BTreeSet<String> {
    let lines = section(HELP, title).expect("The help text must hold the section.");
    keys_in_sentences(&lines.join(" "))
}

// The tests of the keys.

#[test]
fn each_key_that_the_help_text_names_acts_in_a_state() {
    let named = keys_of_help();
    let keys: Vec<KeyEvent> = named.iter().filter_map(|name| key_of(name)).collect();
    let acts = names(acting(&STATES, &keys));
    let still: Vec<&String> = named.difference(&acts).collect();
    assert!(
        still.is_empty(),
        "The section Keys of {HELP_PLACE} names these keys, and they change nothing: \
         {still:?}. Correct the row, or add the state in which the key acts to STATES in \
         crates/thunderbox/src/help_tests.rs."
    );
}

#[test]
fn no_key_that_the_help_text_does_not_name_acts() {
    let named: Vec<KeyEvent> = keys_of_help()
        .iter()
        .filter_map(|name| key_of(name))
        .collect();
    let has_no_modifier = |key: &KeyEvent| key.modifiers.is_empty();
    let codes: Vec<KeyCode> = named
        .iter()
        .filter(|key| has_no_modifier(key))
        .map(|key| key.code)
        .collect();
    // The list holds Ctrl+C two times, and the second press costs nothing.
    let keys: Vec<KeyEvent> = every_key()
        .into_iter()
        .flat_map(|key| {
            [
                KeyModifiers::NONE,
                KeyModifiers::SHIFT,
                KeyModifiers::ALT,
                KeyModifiers::CONTROL,
            ]
            .map(|modifiers| KeyEvent::new(key.code, modifiers))
        })
        .filter(|key| !codes.contains(&key.code) && !named.contains(key))
        .collect();
    assert!(keys.len() > 200, "The test must press many keys.");
    let found = acting(&STATES, &keys);
    assert!(
        found.is_empty(),
        "These keys act, and the section Keys of {HELP_PLACE} does not name them. The state \
         stands beside each key: {found:?}. Add a row to HELP and to {PAGE}."
    );
}

#[test]
fn the_help_text_names_each_key_that_the_dialog_and_the_menu_read() {
    for (title, states, named) in [
        ("Dialog", DIALOG.as_slice(), keys_of_section("Dialog")),
        ("Menu", MENU.as_slice(), keys_of_section("Menu")),
    ] {
        let acts = names(acting(states, &every_key()));
        let place = format!("the section {title} of {HELP_PLACE}");
        let code = format!("the keys that act while the {} shows", title.to_lowercase());
        assert_all_in("key", &named, &place, &acts, &code);
        assert_all_in("key", &acts, &code, &named, &place);
    }
}

#[test]
fn the_help_text_names_each_key_of_the_hints_of_the_status_row() {
    let help = keys_of_help();
    let place = format!("the section Keys of {HELP_PLACE}");
    for (name, hints) in [
        ("KEYS", KEYS.to_string()),
        ("full_screen_keys", full_screen_keys()),
        ("ROW_KEY", ROW_KEY.to_string()),
        ("GROUP_KEY", GROUP_KEY.to_string()),
        ("SORT_KEY", SORT_KEY.to_string()),
        ("FULL_SCREEN_KEY", FULL_SCREEN_KEY.to_string()),
        ("VARIABLE_KEYS", VARIABLE_KEYS.to_string()),
    ] {
        let hint = format!("the hints of {name} in crates/thunderbox/src/lib.rs");
        let keys = keys_of_hints(&hints, ["Left", "Right"]);
        assert_all_in("key", &keys, &hint, &help, &place);
    }
    let window = TimeWindow {
        from: 50_400_000,
        to: 50_520_000,
        now: 61_200_000,
    };
    for sentence in [
        FOLLOWING_HINT.to_string(),
        FOLLOWING_HINT_SHORT.to_string(),
        ClockZone::Utc.held_window(window),
        ClockZone::Utc.held_window_short(window),
    ] {
        let hint = format!("the text {sentence:?} of the status row");
        assert_all_in("key", &keys_in_sentences(&sentence), &hint, &help, &place);
    }
    let menu = keys_of_hints(MENU_KEYS, ["Up", "Down"]);
    let hint = "the hints of MENU_KEYS in crates/thunderbox/src/lib.rs";
    let place = format!("the section Menu of {HELP_PLACE}");
    assert_all_in("key", &menu, hint, &keys_of_section("Menu"), &place);
    for width in [200, 1] {
        let text = dialog::row_text("thunderbox", width);
        let hint = format!("the text {text:?} of crates/thunderbox/src/dialog.rs");
        let place = format!("the section Dialog of {HELP_PLACE}");
        let keys = keys_in_sentences(&text);
        assert_all_in("key", &keys, &hint, &keys_of_section("Dialog"), &place);
    }
}

#[test]
fn the_tables_of_the_page_name_the_same_keys_as_the_help_text() {
    let page = file(PAGE);
    let keys = |heading| {
        page_keys(&page, heading).unwrap_or_else(|e| panic!("The page {PAGE} is wrong. {e}"))
    };
    let mut dashboard = keys("### The keys that the program binds");
    dashboard.extend(keys(
        "### The keys that the crate thunderbox-dashboard binds",
    ));
    for (title, page_keys, help_keys) in [
        ("Keys", dashboard, keys_of_help()),
        (
            "Menu",
            keys("### Menu of the groups"),
            keys_of_section("Menu"),
        ),
        (
            "Dialog",
            keys("### Dialog that confirms the stop"),
            keys_of_section("Dialog"),
        ),
    ] {
        let place = format!("the section {title} of {HELP_PLACE}");
        let tables = format!("the tables of the keys in {PAGE}");
        assert_all_in("key", &help_keys, &place, &page_keys, &tables);
        assert_all_in("key", &page_keys, &tables, &help_keys, &place);
    }
}

#[test]
fn the_example_holds_the_same_lists_of_the_keys_as_the_program() {
    let text = file(EXAMPLE);
    for (name, want) in [
        ("KEYS", KEYS.to_string()),
        ("FULL_SCREEN_KEYS", full_screen_keys()),
    ] {
        let copy = text
            .split_once(&format!("\nconst {name}: &str ="))
            .and_then(|(_, rest)| rest.split('"').nth(1));
        assert_eq!(
            copy,
            Some(want.as_str()),
            "The constant {name} of {EXAMPLE} must hold the list of the keys of \
             crates/thunderbox/src/lib.rs, character for character."
        );
    }
}

// The tests of the options and of the variables.

/// Adds the path and the code of each Rust file under `dir` to `files`.
///
/// The code holds no comment line and nothing after the start of the module
/// `tests`. The function skips a file whose name ends in `tests.rs`.
fn code_under(dir: &Path, files: &mut Vec<(String, String)>) {
    let entries = std::fs::read_dir(dir).expect("The test must be able to read the folder.");
    for entry in entries {
        let path = entry.expect("The entry must be readable.").path();
        let name = path.to_string_lossy().replace('\\', "/");
        if path.is_dir() {
            code_under(&path, files);
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            let text = std::fs::read_to_string(&path).expect("The file must be readable.");
            let code: Vec<&str> = text
                .lines()
                .take_while(|line| *line != "mod tests {")
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect();
            files.push((name, code.join("\n")));
        }
    }
}

/// Returns the path and the code of each file that a person installs.
fn installed_code() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(crates).expect("The folder of the crates must exist.") {
        let path = entry.expect("The entry must be readable.").path();
        if path.join("src").is_dir() && !path.ends_with("xtask") {
            code_under(&path.join("src"), &mut files);
        }
    }
    files
}

/// The options that the code gives to another program. The module `service`
/// gives this one to `systemctl`.
const OPTIONS_OF_OTHER_PROGRAMS: [&str; 1] = ["--user"];

/// Returns each option that stands alone in a string of the code, as
/// `"--no-store"` does.
fn options_in_code(code: &str) -> BTreeSet<String> {
    code.match_indices("\"-")
        .filter_map(|(at, _)| code[at + 1..].split('"').next())
        .filter(|text| {
            text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && text.contains(|c: char| c.is_ascii_alphabetic())
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn the_help_text_and_the_parser_name_the_same_options() {
    let rows = rows(HELP, "Options", 21).expect("The section Options must be readable.");
    let mut named = BTreeSet::new();
    for row in rows {
        let words = names_of_row(row);
        let takes_value = words.iter().any(|word| !word.starts_with('-'));
        for option in words.iter().filter(|word| word.starts_with('-')) {
            named.insert(option.clone());
            let alone = parse_arguments(Program::Thunderbox, vec![option.into()]);
            let with_value =
                parse_arguments(Program::Thunderbox, vec![option.into(), "value".into()]);
            let agrees = if takes_value {
                matches!(alone, Err(ArgumentError::NoValue(..))) && with_value.is_ok()
            } else {
                alone.is_ok()
            };
            assert!(
                agrees,
                "The row {row:?} of {HELP_PLACE} names the option {option}, and \
                 parse_arguments does not accept that form. The answers are {alone:?} and \
                 {with_value:?}."
            );
        }
    }
    let place = format!("the section Options of {HELP_PLACE}");
    // A sentence of the help text can name an option too.
    let in_sentences: BTreeSet<String> = HELP
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .map(str::to_string)
        .collect();
    assert_all_in("option", &in_sentences, HELP_PLACE, &named, &place);
    let mut accepted = BTreeSet::new();
    for (path, code) in installed_code() {
        if path.contains("/../thunderbox/src/") {
            accepted.extend(options_in_code(&code));
        }
    }
    for option in OPTIONS_OF_OTHER_PROGRAMS {
        assert!(
            accepted.remove(option),
            "No code gives the option {option} to another program. Remove it from \
             OPTIONS_OF_OTHER_PROGRAMS."
        );
    }
    let code = "the code of crates/thunderbox/src";
    assert_all_in("option", &named, &place, &accepted, code);
    assert_all_in("option", &accepted, code, &named, &place);
}

/// Returns the variables that the program asks for, when each one is not set.
///
/// The functions `store_file::place`, `logger::service_file`,
/// `service::Account::place`, and `captures_mouse` read a variable through a function, so the test records
/// each name. The logger reads its variables through `store_file::place`.
fn variables_that_the_functions_read() -> BTreeSet<String> {
    let asked = RefCell::new(BTreeSet::new());
    let record = |name: &str| {
        asked.borrow_mut().insert(name.to_string());
        None
    };
    for system in [
        store_file::System::Linux,
        store_file::System::MacOs,
        store_file::System::Other,
    ] {
        store_file::place(&StoreArgs::default(), record, system, "key");
        // The file of a service manager needs a home folder, so the test
        // gives one and records each name.
        let with_home = |name: &str| record(name).or(Some("/home/alex".into()));
        let _ = logger::service_file(
            &StoreArgs::default(),
            with_home,
            system,
            "key",
            Path::new("/bin/floc"),
            Path::new("/"),
        );
        // The place of the service file. The call changes nothing.
        let _ = service::Account {
            system,
            user: 1,
            variable: &with_home,
            name: "floc",
        }
        .place();
    }
    captures_mouse(false, record);
    asked.into_inner()
}

/// Returns the variables that a file reads by name from the environment, and
/// the count of the functions that read a variable of another name.
///
/// # Errors
///
/// Returns an error for a read in a form that the test does not know.
fn variables_in_code(code: &str) -> Result<(BTreeSet<String>, usize), String> {
    let mut found = BTreeSet::new();
    let mut functions = 0;
    for (at, _) in code.match_indices("env::var") {
        let line = code[at..].lines().next().unwrap_or_default();
        let argument = line
            .split_once('(')
            .filter(|(name, _)| matches!(*name, "env::var" | "env::var_os"))
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(argument, _)| argument);
        match argument {
            Some("name") => functions += 1,
            Some(text) if text.len() > 2 && text.starts_with('"') && text.ends_with('"') => {
                found.insert(text.trim_matches('"').to_string());
            }
            _ => {
                return Err(format!(
                    "The test cannot read the name of a variable: {line}"
                ));
            }
        }
    }
    Ok((found, functions))
}

/// Returns the names of the variables in a help text: the name of each row of
/// the section `Environment`, and each word in capitals with a `_`.
///
/// # Errors
///
/// Returns an error for a section that [`rows`] cannot read.
fn help_variables(help: &str) -> Result<BTreeSet<String>, String> {
    let mut found: BTreeSet<String> = rows(help, "Environment", 25)?
        .into_iter()
        .map(str::to_string)
        .collect();
    found.extend(
        help.split(|c: char| !c.is_ascii_uppercase() && c != '_')
            .filter(|word| word.contains('_') && word.len() > 1)
            .map(str::to_string),
    );
    Ok(found)
}

#[test]
fn the_help_text_and_the_code_name_the_same_variables() {
    let mut read = variables_that_the_functions_read();
    let mut functions = 0;
    for (path, code) in installed_code() {
        let (names, count) = variables_in_code(&code).unwrap_or_else(|e| panic!("{path}: {e}"));
        read.extend(names);
        functions += count;
    }
    assert_eq!(
        functions, 3,
        "The code must read a variable of another name for store_file::place, for \
         captures_mouse, and for the function environment alone. Add each new function to \
         variables_that_the_functions_read in crates/thunderbox/src/help_tests.rs."
    );
    let named = help_variables(HELP).expect("The section Environment must be readable.");
    let code = "the code that reads the environment";
    assert_all_in("variable", &named, HELP_PLACE, &read, code);
    assert_all_in("variable", &read, code, &named, HELP_PLACE);
}

// The tests of the readers.

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn the_reader_of_the_rows_reads_each_form_of_a_row() {
    let help = "Keys:\n    +, =      Text.\n    ,  <      Text\n              and more.\n    \
                Shift+Tab Text.\n    -         Text.\n\nMenu:\n    The key x.\n";
    assert_eq!(
        help_keys(help),
        Ok(set(&["+", "=", ",", "<", "Shift+Tab", "-"]))
    );
}

#[test]
fn a_help_text_that_the_reader_cannot_read_returns_an_error() {
    for (help, why) in [
        ("Options:\n    -h    Text.\n", "It holds no section Keys."),
        ("Keys:\n\n    q         Text.\n", "The section is empty."),
        ("Keys:\n              Text.\n", "The first line is no row."),
        ("Keys:\n   q          Text.\n", "The name starts too early."),
        ("Keys:\n     q        Text.\n", "The name starts too late."),
        (
            "Keys:\n    q       Text of the row.\n",
            "The text is too early.",
        ),
        (
            "Keys:\n    q           Text.\n",
            "The text starts too late.",
        ),
        ("Keys:\n    q\n", "The row holds no text."),
        ("Keys:\n    Quit      Text.\n", "The name is no key."),
        (
            "Keys:\n    q         A.\n    q         B.\n",
            "One key has two rows.",
        ),
    ] {
        assert!(help_keys(help).is_err(), "{why} {help:?}");
    }
}

#[test]
fn the_reader_of_the_sentences_finds_each_key_and_not_the_article() {
    assert_eq!(
        keys_in_sentences("The keys y, Enter, and q stop a program. Press 0. Ctrl+C stops."),
        set(&["y", "Enter", "q", "0", "Ctrl+C"])
    );
}

#[test]
fn the_reader_of_the_hints_finds_each_key() {
    assert_eq!(
        keys_of_hints(
            "q/esc quit  arrows move  ,.i sort  home first  jump x",
            ["Up", "Down"]
        ),
        set(&["q", "Esc", "Up", "Down", ",", ".", "i", "Home", "jump"])
    );
}

#[test]
fn the_reader_of_the_page_reads_the_tables_below_one_heading() {
    let page = "# A\n| key | b |\n|---|---|\n| `x` | c |\n# B\n| key | b |\n|---|---|\n\
                | `+`, `=` | c |\n| up arrow | c |\n| each other key | c |\n# C\n| z | c |\n";
    assert_eq!(page_keys(page, "# B"), Ok(set(&["+", "=", "Up"])));
    for heading in ["# C", "# D"] {
        assert!(page_keys(page, heading).is_err(), "The heading {heading}.");
    }
}

#[test]
fn the_reader_of_the_code_finds_each_option_and_each_variable() {
    assert_eq!(
        options_in_code("a == \"-x\" || a == \"--long\" || a == \"--\" || a == \"- text\""),
        set(&["-x", "--long"])
    );
    assert_eq!(
        variables_in_code("std::env::var_os(\"A\"); env::var(\"B\"); |name| env::var_os(name)"),
        Ok((set(&["A", "B"]), 1))
    );
    for code in ["env::vars()", "env::var(OTHER)", "env::var_os(\n\"A\")"] {
        assert!(variables_in_code(code).is_err(), "The code {code:?}.");
    }
}
