//! The test that no code of the project acts on another process.
//!
//! thunderbox and floc read a machine. They send no signal to another process,
//! they do not end it, and they do not change its priority. They start no
//! program, with two exceptions. The function `lookup_user` of the data source
//! sysinfo starts `id`. The function `start_manager` of the program starts
//! `launchctl` or `systemctl`. Section 4.5 of `CLAUDE.md` states the rule. ADR
//! 0214 in `docs/contributor/adr` records the decision and the gaps of this
//! check, and ADR 0226 records the second exception.
//!
//! The test reads the text of each Rust file of each crate, so it also reads
//! the code of another operating system. It splits the text into tokens. A
//! token is a word, a string, or a mark. A comment gives no token, and a
//! string is not a word. A comment can therefore name each function, and this
//! file can hold each forbidden name in a string.
//!
//! The test reads no item below the attribute `#[cfg(test)]`, and no file of
//! the directory `tests` or `benches` of a crate. A test can start a program
//! and end it.

use std::path::Path;

/// The start of the files of the crate `xtask`. No person installs that crate,
/// so it can start a program.
const XTASK: &str = "crates/xtask/";

/// A function that can start a program.
#[derive(Debug)]
struct Permission {
    /// The path of the file from the root of the repository.
    file: &'static str,
    /// The one function of the file that can start a program.
    function: &'static str,
    /// The programs that the function can start. The function must start each
    /// one at exactly one place.
    programs: &'static [&'static str],
}

/// Each function that can start a program. No two permissions name one file.
const PERMISSIONS: [Permission; 2] = [
    Permission {
        file: "crates/thunderbox-source-sysinfo/src/process.rs",
        function: "lookup_user",
        programs: &["id"],
    },
    Permission {
        file: "crates/thunderbox/src/service.rs",
        function: "start_manager",
        programs: &["/bin/launchctl", "systemctl"],
    },
];

/// The line of `Cargo.toml` that names each crate of the workspace.
const MEMBERS: &str = "members = [\"crates/*\"]";

/// The attribute that forbids `unsafe` code in a whole crate.
const FORBID: &str = "#![forbid(unsafe_code)]";
/// The attribute that forbids `unsafe` code outside the tests of a crate.
const FORBID_OUTSIDE_TESTS: &str = "#![cfg_attr(not(test), forbid(unsafe_code))]";

/// The crate roots that the check must find, with the attribute of each one.
///
/// A crate root is the first file of a library or of a program. A root that
/// this list does not name must hold [`FORBID`]. The data source sysinfo calls
/// the kernel of macOS with `unsafe` code, so its root holds no attribute.
const ROOTS: [(&str, Option<&str>); 11] = [
    ("crates/thunderbox-core/src/lib.rs", Some(FORBID)),
    ("crates/thunderbox-dashboard/src/lib.rs", Some(FORBID)),
    (
        "crates/thunderbox-source-prometheus/src/lib.rs",
        Some(FORBID),
    ),
    ("crates/thunderbox-source-sysinfo/src/lib.rs", None),
    (
        "crates/thunderbox-source-testdata/src/lib.rs",
        Some(FORBID_OUTSIDE_TESTS),
    ),
    (
        "crates/thunderbox-source/src/lib.rs",
        Some(FORBID_OUTSIDE_TESTS),
    ),
    ("crates/thunderbox-widgets/src/lib.rs", Some(FORBID)),
    ("crates/thunderbox/src/bin/floc.rs", Some(FORBID)),
    ("crates/thunderbox/src/lib.rs", Some(FORBID)),
    ("crates/thunderbox/src/main.rs", Some(FORBID)),
    ("crates/xtask/src/main.rs", Some(FORBID)),
];

/// The names that act on a process, apart from each name that holds `kill` and
/// each name that starts with `setpriority`.
///
/// The names after `SetPriorityClass` can reach a function of the system while
/// the code does not name that function. The check cannot read what they do.
const ACTS: [&str; 24] = [
    "sigqueue",
    "rt_sigqueueinfo",
    "rt_tgsigqueueinfo",
    "pidfd_send_signal",
    "ptrace",
    "sched_setscheduler",
    "sched_setparam",
    "sched_setattr",
    "ioprio_set",
    "prlimit",
    "prlimit64",
    "task_terminate",
    "task_suspend",
    "task_policy_set",
    "pid_suspend",
    "proc_terminate",
    "TerminateProcess",
    "SetPriorityClass",
    "syscall",
    "asm",
    "global_asm",
    "naked_asm",
    "dlsym",
    "link_name",
];

/// The names that start a program or a process.
const STARTS: [&str; 18] = [
    "fork",
    "vfork",
    "forkpty",
    "clone3",
    "popen",
    "posix_spawn",
    "posix_spawnp",
    "execl",
    "execle",
    "execlp",
    "execv",
    "execve",
    "execveat",
    "execvp",
    "execvpe",
    "fexecve",
    "CreateProcessA",
    "CreateProcessW",
];

/// The functions of C that start a program or a process, and whose names are
/// also common words. The check reports them only in a path of the crate `libc`
/// and in an `extern` block.
const C_STARTS: [&str; 2] = ["system", "clone"];

/// The items of `std::process` that start no program.
const HARMLESS: [&str; 7] = [
    "id",
    "exit",
    "abort",
    "ExitCode",
    "ExitStatus",
    "Stdio",
    "Termination",
];

/// The rule about an act on a process, as a failure states it.
const ACT_RULE: &str =
    "No code sends a signal to another process, ends it, or changes its priority.";
/// The rule about a start of a program, as a failure states it.
const START_RULE: &str = "The code starts no program, except `id` in the function `lookup_user`, \
     and `launchctl` and `systemctl` in the function `start_manager`.";
/// The rule about code that hides from the check, as a failure states it.
const HIDE_RULE: &str = "The check must read the real name of each function that the code calls.";

/// One part of the text of a Rust file.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    /// An identifier, a keyword, or a number.
    Word(String),
    /// The text of a string.
    Text(String),
    /// The mark `::`.
    Join,
    /// Each other mark.
    Mark(char),
}

/// One part, with the number of its line.
#[derive(Debug, Clone)]
struct Token {
    line: usize,
    part: Part,
}

impl Token {
    /// Returns the word, or an empty text for each other part.
    fn word(&self) -> &str {
        match &self.part {
            Part::Word(word) => word,
            _ => "",
        }
    }

    /// Returns `true` when the token is this mark.
    fn is(&self, mark: char) -> bool {
        self.part == Part::Mark(mark)
    }
}

/// The place where a path stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    /// The path stands in an expression or in a type.
    Code,
    /// The path stands in a `use` item that no other module can read.
    Import,
    /// The path stands in a `use` item that another module can read.
    PublicImport,
    /// The path gets another name with `as`.
    Renamed,
}

/// A path such as `std::process::exit`, with the words between the marks `::`.
#[derive(Debug)]
struct Name {
    line: usize,
    /// The index of the token of the first word. For a `use` item, it is the
    /// index of the last word.
    at: usize,
    words: Vec<String>,
    place: Place,
}

/// Splits the text of a Rust file into tokens.
///
/// # Errors
///
/// Returns an error for a comment or a string with no end, and for a bracket
/// with no partner. The function would then read the rest of the file wrongly.
fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied().unwrap_or('\0');
    let in_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut open: Vec<(char, usize)> = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        let mut part = None;
        if c == '/' && at(i + 1) == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == '*' {
            let mut depth = 0;
            loop {
                if i >= chars.len() {
                    return Err(format!("line {line}: The comment has no end."));
                }
                match (at(i), at(i + 1)) {
                    ('/', '*') => (depth, i) = (depth + 1, i + 2),
                    ('*', '/') => (depth, i) = (depth - 1, i + 2),
                    _ => i += 1,
                }
                if depth == 0 {
                    break;
                }
            }
        } else if in_word(c) {
            while in_word(at(i)) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let raw = matches!(word.as_str(), "r" | "br" | "cr");
            let hashes = chars[i..].iter().take_while(|c| **c == '#').count();
            if raw && at(i + hashes) == '"' {
                let body = i + hashes + 1;
                let ends = |i: usize| at(i) == '"' && (1..=hashes).all(|step| at(i + step) == '#');
                let end = (body..chars.len())
                    .find(|i| ends(*i))
                    .ok_or_else(|| format!("line {line}: The string has no end."))?;
                part = Some(Part::Text(chars[body..end].iter().collect()));
                i = end + hashes + 1;
            } else if word == "r" && hashes == 1 && in_word(at(i + 1)) {
                // The form `r#name` is the word `name`.
                i += 1;
                let name = i;
                while in_word(at(i)) {
                    i += 1;
                }
                part = Some(Part::Word(chars[name..i].iter().collect()));
            } else if !(matches!(word.as_str(), "b" | "c") && matches!(at(i), '"' | '\'')) {
                part = Some(Part::Word(word));
            }
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                i += if chars[i] == '\\' { 2 } else { 1 };
            }
            if i >= chars.len() {
                return Err(format!("line {line}: The string has no end."));
            }
            part = Some(Part::Text(chars[start + 1..i].iter().collect()));
            i += 1;
        } else if c == '\'' && at(i + 1) == '\\' {
            i += 3;
            while i < chars.len() && chars[i] != '\'' {
                i += 1;
            }
            i += 1;
        } else if c == '\'' && at(i + 2) == '\'' {
            i += 3;
        } else if c == ':' && at(i + 1) == ':' {
            part = Some(Part::Join);
            i += 2;
        } else {
            if matches!(c, '(' | '[' | '{') {
                open.push((c, line));
            }
            if matches!(c, ')' | ']' | '}') {
                let partner = open.pop().map(|(c, _)| c);
                if !matches!(
                    (partner, c),
                    (Some('('), ')') | (Some('['), ']') | (Some('{'), '}')
                ) {
                    return Err(format!("line {line}: The bracket `{c}` has no partner."));
                }
            }
            if !c.is_whitespace() {
                part = Some(Part::Mark(c));
            }
            i += 1;
        }
        if let Some(part) = part {
            found.push(Token { line, part });
        }
        let end = i.min(chars.len());
        line += chars[start..end].iter().filter(|c| **c == '\n').count();
    }
    match open.pop() {
        Some((c, line)) => Err(format!("line {line}: The bracket `{c}` has no partner.")),
        None => Ok(found),
    }
}

/// Returns the index of the bracket that closes the bracket at `open`.
fn closing(tokens: &[Token], open: usize) -> usize {
    let mut depth = 0;
    for (i, token) in tokens.iter().enumerate().skip(open) {
        if let Part::Mark(mark) = token.part {
            match mark {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
        }
        if depth == 0 {
            return i;
        }
    }
    tokens.len()
}

/// Returns `true` when the parts of `text` stand at `at` of `tokens`.
fn stands_at(tokens: &[Token], at: usize, text: &[Token]) -> bool {
    tokens
        .get(at..at + text.len())
        .is_some_and(|here| here.iter().zip(text).all(|(a, b)| a.part == b.part))
}

/// Returns the tokens that no attribute `#[cfg(test)]` covers.
///
/// The attribute covers the item, the field, or the arm that follows it. The
/// function stops at the first end that it finds: a block, a semicolon, a
/// comma, or the end of the block around the item. It can therefore keep a
/// part of a test, and it never drops code that follows a test.
fn without_tests(tokens: &[Token], attribute: &[Token]) -> Vec<Token> {
    let mut kept = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if !stands_at(tokens, i, attribute) {
            kept.push(tokens[i].clone());
            i += 1;
            continue;
        }
        i += attribute.len();
        while i + 1 < tokens.len() && tokens[i].is('#') && tokens[i + 1].is('[') {
            i = closing(tokens, i + 1) + 1;
        }
        while i < tokens.len() {
            match tokens[i].part {
                Part::Mark(')' | ']' | '}') => break,
                Part::Mark(';' | ',') => {
                    i += 1;
                    break;
                }
                Part::Mark('{') => {
                    i = closing(tokens, i) + 1;
                    break;
                }
                Part::Mark('(' | '[') => i = closing(tokens, i) + 1,
                _ => i += 1,
            }
        }
    }
    kept
}

/// Adds each path of the `use` tree at `i` to `found`, and returns the index
/// after the tree.
///
/// # Errors
///
/// Returns an error for a tree that the function cannot read.
fn use_tree(
    tokens: &[Token],
    mut i: usize,
    prefix: &[String],
    place: Place,
    found: &mut Vec<Name>,
) -> Result<usize, String> {
    let mut words = prefix.to_vec();
    let mut last = None;
    while let Some(token) = tokens.get(i) {
        match &token.part {
            Part::Join | Part::Mark('$') => i += 1,
            Part::Mark('{') => {
                let end = closing(tokens, i);
                i += 1;
                while i < end {
                    i = use_tree(tokens, i, &words, place, found)?;
                    if tokens[i].is(',') {
                        i += 1;
                    }
                }
                return Ok(end + 1);
            }
            Part::Word(word) if word == "as" => {
                let at = last.unwrap_or(i);
                let line = tokens[at].line;
                let place = Place::Renamed;
                found.push(Name {
                    line,
                    at,
                    words,
                    place,
                });
                return Ok(i + 2);
            }
            Part::Word(word) => {
                // The path `a::{self}` is the path `a`.
                if word != "self" || words.is_empty() {
                    words.push(word.clone());
                }
                last = Some(i);
                i += 1;
            }
            Part::Mark('*') => {
                words.push("*".to_string());
                last = Some(i);
                i += 1;
            }
            Part::Mark(',' | ';' | '}') => {
                let Some(at) = last else { break };
                let line = tokens[at].line;
                found.push(Name {
                    line,
                    at,
                    words,
                    place,
                });
                return Ok(i);
            }
            _ => break,
        }
    }
    let line = tokens.get(i).map_or(0, |token| token.line);
    Err(format!(
        "line {line}: The check cannot read this `use` item."
    ))
}

/// Returns each path of `tokens`. A `use` item gives one path for each name.
///
/// # Errors
///
/// Returns an error for a `use` item that the function cannot read.
fn names(tokens: &[Token]) -> Result<Vec<Name>, String> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let next_is = |mark| tokens.get(i + 1).is_some_and(|t: &Token| t.is(mark));
        // The form `use<'a>` is a part of a type, and not an item.
        if tokens[i].word() == "use" && !next_is('<') {
            let public = i > 0 && (tokens[i - 1].word() == "pub" || tokens[i - 1].is(')'));
            let place = if public {
                Place::PublicImport
            } else {
                Place::Import
            };
            i = use_tree(tokens, i + 1, &[], place, &mut found)?;
            continue;
        }
        if tokens[i].word().is_empty() {
            i += 1;
            continue;
        }
        // The item `extern crate a as b` renames a crate, as `use a as b` does.
        let of_crate = tokens[i].word() == "crate" && i > 0 && tokens[i - 1].word() == "extern";
        if of_crate {
            i = use_tree(tokens, i + 1, &[], Place::Import, &mut found)?;
            continue;
        }
        let at = i;
        let mut words = vec![tokens[i].word().to_string()];
        i += 1;
        while tokens.get(i).is_some_and(|t| t.part == Part::Join)
            && tokens.get(i + 1).is_some_and(|t| !t.word().is_empty())
        {
            words.push(tokens[i + 1].word().to_string());
            i += 2;
        }
        found.push(Name {
            line: tokens[at].line,
            at,
            words,
            place: Place::Code,
        });
    }
    Ok(found)
}

/// Returns the index of the word `Command` of the start of `program` that
/// `permission` permits, for the tokens of the file of that permission.
fn permitted_start(tokens: &[Token], permission: &Permission, program: &str) -> Option<usize> {
    let function = (0..tokens.len()).find(|i| {
        tokens[*i].word() == "fn"
            && tokens
                .get(i + 1)
                .is_some_and(|t| t.word() == permission.function)
    })?;
    let open = (function..tokens.len()).find(|i| tokens[*i].is('{'))?;
    (open..closing(tokens, open)).find(|i| {
        tokens[*i].word() == "Command"
            && tokens.get(i + 1).is_some_and(|t| t.part == Part::Join)
            && tokens.get(i + 2).is_some_and(|t| t.word() == "new")
            && tokens.get(i + 3).is_some_and(|t| t.is('('))
            && tokens
                .get(i + 4)
                .is_some_and(|t| t.part == Part::Text(program.to_string()))
            && tokens.get(i + 5).is_some_and(|t| t.is(')'))
    })
}

/// Returns `true` when the word is a name that acts on a process.
fn acts(word: &str) -> bool {
    let small = word.to_lowercase();
    (small.contains("kill") && !small.contains("skill"))
        || small.starts_with("setpriority")
        || ACTS.contains(&word)
}

/// Returns `true` when the path reaches the type that starts a program, or
/// when it hides that type behind another name.
fn reaches_a_start(name: &Name) -> bool {
    let words: Vec<&str> = name.words.iter().map(String::as_str).collect();
    let pair = |a: &str, b: &str| words.windows(2).any(|two| two == [a, b]);
    if pair("process", "Command") || pair("process", "CommandExt") || pair("Command", "new") {
        return true;
    }
    let whole_crate_renamed = name.place == Place::Renamed && words.len() == 1;
    match words[0] {
        "std" | "tokio" => {
            let module = words.iter().position(|word| *word == "process");
            whole_crate_renamed
                || module
                    .is_some_and(|i| !words.get(i + 1).is_some_and(|next| HARMLESS.contains(next)))
        }
        "libc" => {
            words
                .get(1)
                .is_some_and(|next| C_STARTS.contains(next) || *next == "*")
                || whole_crate_renamed
        }
        "process" => words.get(1) == Some(&"*"),
        _ => false,
    }
}

/// Returns one text for each line of a Rust file that breaks a rule.
///
/// The argument `file` is the path from the root of the repository.
///
/// # Errors
///
/// Returns an error for a text that the check cannot read.
fn breaches(file: &str, text: &str) -> Result<Vec<String>, String> {
    let cannot = |e: String| format!("The check cannot read the file {file}. {e}");
    let test = tokens("#[cfg(test)]")?;
    let tokens = without_tests(&tokens(text).map_err(cannot)?, &test);
    let mut found: Vec<(usize, String, &str)> = Vec::new();
    let starts_count = !file.starts_with(XTASK);
    let permission = PERMISSIONS.iter().find(|one| one.file == file);
    let mut permitted = Vec::new();
    if let Some(permission) = permission {
        for program in permission.programs {
            if let Some(at) = permitted_start(&tokens, permission, program) {
                permitted.push(at);
            } else {
                let function = permission.function;
                let what = format!("The function `{function}` starts no `{program}`");
                found.push((1, what, "Remove the permission from the check."));
            }
        }
    }
    let names = names(&tokens).map_err(cannot)?;
    let mut permitted_use = None;
    for name in &names {
        let covers = |at: usize| {
            name.place == Place::Code && (name.at..name.at + 2 * name.words.len()).contains(&at)
        };
        if !starts_count || permitted.iter().any(|at| covers(*at)) {
            continue;
        }
        let words = name.words.join("::");
        if !permitted.is_empty() && name.place == Place::Import && words == "std::process::Command"
        {
            permitted_use = Some(name.at);
        } else if reaches_a_start(name) {
            found.push((name.line, format!("The code names `{words}`"), START_RULE));
        }
    }
    for (i, token) in tokens.iter().enumerate() {
        let word = token.word();
        let next_is = |mark| tokens.get(i + 1).is_some_and(|t: &Token| t.is(mark));
        let names_it = format!("The code names `{word}`");
        if acts(word) {
            found.push((token.line, names_it, ACT_RULE));
        } else if starts_count && STARTS.contains(&word) {
            found.push((token.line, names_it, START_RULE));
        } else if word == "Command" && permitted_use.is_some_and(|at| at != i) {
            // The file imports the type, so each other use of the word is a
            // start.
            if !permitted.contains(&i) {
                found.push((token.line, names_it, START_RULE));
            }
        } else if word == "include" && next_is('!') {
            let what = "The code includes a file with `include!`".to_string();
            found.push((token.line, what, HIDE_RULE));
        } else if word == "extern"
            && let Some(open) = (i + 1..tokens.len().min(i + 3)).find(|at| tokens[*at].is('{'))
        {
            for two in tokens[open..closing(&tokens, open)].windows(2) {
                if starts_count && two[0].word() == "fn" && C_STARTS.contains(&two[1].word()) {
                    let what = format!("The code declares `{}` of C", two[1].word());
                    found.push((two[1].line, what, START_RULE));
                }
            }
        } else if token.is('#') && next_is('[') {
            for three in tokens[i..closing(&tokens, i + 1)].windows(3) {
                if let ("path", true, Part::Text(path)) =
                    (three[0].word(), three[1].is('='), &three[2].part)
                    && (path.contains("..") || path.starts_with('/') || !path.ends_with(".rs"))
                {
                    let what = format!("The attribute `path` names `{path}`");
                    found.push((three[2].line, what, HIDE_RULE));
                }
            }
        }
    }
    found.sort();
    // One line can name one function two times, and one report is enough.
    found.dedup_by_key(|(line, _, rule)| (*line, *rule));
    Ok(found
        .into_iter()
        .map(|(line, what, rule)| format!("{file}:{line}: {what}. {rule}"))
        .collect())
}

/// Returns the attribute that a crate root must hold, or `None` for a file
/// that needs no attribute.
fn needed_attribute(file: &str) -> Option<&'static str> {
    if let Some((_, attribute)) = ROOTS.iter().find(|(root, _)| *root == file) {
        return *attribute;
    }
    let inside = file.splitn(3, '/').nth(2)?;
    let program = inside.strip_prefix("src/bin/").is_some_and(|name| {
        name.split_once('/')
            .is_none_or(|(_, file)| file == "main.rs")
    });
    (program || inside == "src/lib.rs" || inside == "src/main.rs").then_some(FORBID)
}

/// Returns `true` when a Rust file holds `attribute` outside each block.
///
/// # Errors
///
/// Returns an error for a text that the check cannot read.
fn holds_attribute(text: &str, attribute: &str) -> Result<bool, String> {
    let tokens_of_file = tokens(text)?;
    let attribute = tokens(attribute)?;
    let mut i = 0;
    while i < tokens_of_file.len() {
        if stands_at(&tokens_of_file, i, &attribute) {
            return Ok(true);
        }
        i = if tokens_of_file[i].is('{') {
            closing(&tokens_of_file, i) + 1
        } else {
            i + 1
        };
    }
    Ok(false)
}

/// Adds the path and the text of each Rust file under `dir` to `files`.
///
/// The function reads no directory `tests`, `benches`, or `target` of a crate.
fn read_dir(root: &Path, dir: &Path, files: &mut Vec<(String, String)>) -> Result<(), String> {
    let error = |e: std::io::Error| format!("The path {} is not readable: {e}.", dir.display());
    let mut entries = std::fs::read_dir(dir)
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    entries.sort_by_key(std::fs::DirEntry::path);
    for entry in entries {
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let kind = entry.file_type().map_err(error)?;
        if kind.is_symlink() {
            return Err(format!(
                "The check does not read the symbolic link {relative}."
            ));
        }
        if kind.is_dir() {
            let inside = relative.splitn(3, '/').nth(2);
            if !matches!(inside, Some("tests" | "benches" | "target")) {
                read_dir(root, &path, files)?;
            }
        } else if relative.ends_with(".rs") {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("The file {relative} is not readable: {e}."))?;
            files.push((relative, text));
        }
    }
    Ok(())
}

/// Returns one text for each fault of the repository under `root`.
///
/// # Errors
///
/// Returns an error when the check cannot read a file.
fn faults(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    read_dir(root, &root.join("crates"), &mut files)?;
    let mut found = Vec::new();
    let workspace = std::fs::read_to_string(root.join("Cargo.toml"))
        .map_err(|e| format!("The file Cargo.toml is not readable: {e}."))?;
    if !workspace.lines().any(|line| line == MEMBERS) {
        found.push(format!(
            "Cargo.toml: The file does not hold the line `{MEMBERS}`. The check reads each crate \
             of the directory `crates` alone."
        ));
    }
    let permitted = PERMISSIONS.iter().map(|one| one.file);
    for file in ROOTS.iter().map(|(root, _)| *root).chain(permitted) {
        if !files.iter().any(|(path, _)| path == file) {
            found.push(format!(
                "{file}: The check must read this file, and it did not find it."
            ));
        }
    }
    for (file, text) in &files {
        found.extend(breaches(file, text)?);
        if let Some(attribute) = needed_attribute(file)
            && !holds_attribute(text, attribute)?
        {
            found.push(format!(
                "{file}:1: The file does not hold the line `{attribute}`. Each crate root that \
                 needs no `unsafe` code forbids it."
            ));
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of the program, for a text that the check must read.
    const PROGRAM: &str = "crates/thunderbox/src/lib.rs";
    /// A file that only macOS compiles.
    const MACOS: &str = "crates/thunderbox-source-sysinfo/src/macos_procs.rs";
    /// The file of the function `lookup_user`.
    const START_FILE: &str = PERMISSIONS[0].file;
    /// The file of the function `start_manager`.
    const MANAGER_FILE: &str = PERMISSIONS[1].file;
    /// The permitted start of `id`, in the form of the real function.
    const LOOKUP: &str = "use std::process::{Command, Stdio};\nfn lookup_user(uid: u32) {\n    \
                          Command::new(\"id\").stdin(Stdio::null()).output();\n}\n";
    /// The permitted starts of the service managers, in the form of the real
    /// function.
    const MANAGER: &str = "use std::process::{Command, Stdio};\nfn start_manager(tool: Tool) {\n    \
                           match tool {\n        A => Command::new(\"/bin/launchctl\"),\n        \
                           B => Command::new(\"systemctl\"),\n    };\n}\n";

    /// Returns the numbers of the lines that the check reports for `text`.
    fn lines(file: &str, text: &str) -> Vec<usize> {
        breaches(file, text)
            .expect("The check must read the text.")
            .iter()
            .map(|fault| {
                let rest = fault
                    .strip_prefix(file)
                    .expect("A report must start with the file.");
                rest.split(':')
                    .nth(1)
                    .and_then(|line| line.parse().ok())
                    .expect("A report must name the line.")
            })
            .collect()
    }

    /// Fails unless the check reports line 2 of the file for `code` alone.
    fn reports(file: &str, code: &str) {
        assert_eq!(
            lines(file, &format!("// one\n{code}\n// three\n")),
            [2],
            "The check must report {code:?}."
        );
    }

    /// Fails when the check reports a line of `code`.
    fn accepts(file: &str, code: &str) {
        assert_eq!(
            breaches(file, code),
            Ok(Vec::new()),
            "The check must accept {code:?}."
        );
    }

    #[test]
    fn no_code_of_the_repository_acts_on_another_process() {
        let root = crate::repo_root().expect("The root of the repository must exist.");
        let found = faults(&root).expect("The check must read each file of the crates.");
        assert!(
            found.is_empty(),
            "These lines break a rule of section 4.5 of CLAUDE.md:\n{}",
            found.join("\n")
        );
    }

    #[test]
    fn a_report_names_the_file_the_line_and_the_rule() {
        assert_eq!(
            breaches(PROGRAM, "fn a(p: &sysinfo::Process) {\n    p.kill();\n}\n"),
            Ok(vec![format!(
                "{PROGRAM}:2: The code names `kill`. No code sends a signal to another process, \
                 ends it, or changes its priority."
            )])
        );
        assert_eq!(
            breaches(
                PROGRAM,
                "\n\nfn a() { std::process::Command::new(\"true\"); }\n"
            ),
            Ok(vec![format!(
                "{PROGRAM}:3: The code names `std::process::Command::new`. The code starts no \
                 program, except `id` in the function `lookup_user`, and `launchctl` and \
                 `systemctl` in the function `start_manager`."
            )])
        );
    }

    #[test]
    fn each_name_that_acts_on_a_process_gives_a_report() {
        for code in [
            "fn a(p: &sysinfo::Process) { p.kill(); }",
            "fn a(p: &sysinfo::Process) { p.kill_with(s); }",
            "fn a(p: &sysinfo::Process) { p.kill_and_wait(); }",
            "fn a() { rustix::process::kill_process(pid, signal); }",
            "fn a() { rustix::process::kill_process_group(pid, signal); }",
            "fn a() { rustix::process::setpriority_process(pid, 9); }",
            "use rustix::process::{getpid, kill_process as quiet};",
            "fn a() { unsafe { libc::killpg(1, 9) }; }",
            "fn a() { unsafe { libc::r#kill(1, 9) }; }",
            "fn a() { unsafe { libc::setpriority(0, 1, 9) }; }",
            "fn a() { unsafe { libc::syscall(62, 1, 9) }; }",
            "unsafe extern \"C\" { fn tgkill(a: i32, b: i32, c: i32) -> i32; }",
            "unsafe extern \"C\" { #[link_name = \"kill\"] fn quiet(a: i32, b: i32) -> i32; }",
            "macro_rules! end { ($p:expr) => { $p.kill() }; }",
        ] {
            reports(PROGRAM, code);
            reports("crates/xtask/src/site.rs", code);
        }
        for name in ACTS.iter().chain(&STARTS) {
            reports(PROGRAM, &format!("fn a() {{ {name}(); }}"));
        }
    }

    #[test]
    fn code_that_only_macos_compiles_gives_a_report() {
        reports(MACOS, "fn a() { unsafe { libc::kill(1, 9) }; }");
        reports(
            "crates/thunderbox-source-sysinfo/src/macos_new.rs",
            "#![cfg(target_os = \"macos\")] fn a() { unsafe { libc::kill(1, 9) }; }",
        );
    }

    #[test]
    fn each_way_to_start_a_program_gives_a_report() {
        for code in [
            "fn apply_key() { std::process::Command::new(\"true\").status(); }",
            "use std::process::Command;",
            "pub use std::process::Command;",
            "use std::process::{Stdio, Command as Quiet};",
            "use std::process::*;",
            "use std::process;",
            "use std::process as quiet;",
            "use std::{fmt, process::{self, Stdio}};",
            "use std as quiet;",
            "extern crate std as quiet;",
            "use ::std::process::Command;",
            "use std::os::unix::process::CommandExt;",
            "use tokio::process::Command;",
            "fn a() { tokio::process::Command::new(\"true\"); }",
            "fn a() { quiet::process::Command::from(b); }",
            "fn a() { process::Command::from(b); }",
            "use quiet::process::CommandExt;",
            "use process::*;",
            "fn a() { Command::new(\"true\"); }",
            "fn a() { <std::process::Command>::new(\"true\"); }",
            "fn a() { unsafe { libc::system(text) }; }",
            "fn a() { unsafe { libc::fork() }; }",
            "use libc::*;",
            "use libc as quiet;",
            "use libc::{self as quiet};",
            "unsafe extern \"C\" { fn system(text: *const c_char) -> c_int; }",
            "extern { fn clone(); }",
        ] {
            reports(PROGRAM, code);
        }
    }

    #[test]
    fn the_crate_xtask_can_start_a_program() {
        accepts(
            "crates/xtask/src/site.rs",
            "use std::process::Command;\nfn a() { Command::new(\"mdbook\").status(); }",
        );
    }

    #[test]
    fn code_that_starts_no_program_gives_no_report() {
        for code in [
            "use crate::process::{ProcessList, ProcessSampler};",
            "use process::ProcessList;",
            "use rustix::process::getpid;",
            "enum Command { Run }\nfn a() -> Command { Command::Run }",
            "fn a() { std::process::exit(std::process::id() as i32); }",
            "use std::process::{ExitCode, Stdio};",
            "fn a(system: u64) { b.clone(); std::thread::spawn(c); d.nice = system; }",
            "const TEXT: &str = include_str!(\"a.toml\");",
            "unsafe extern \"C\" { fn mach_port_deallocate(task: u32) -> i32; }",
            "fn a() { unsafe { libc::sysctl(b) }; }",
            "fn a(skill: u8) -> impl Sized + use<'a> { skill }",
        ] {
            accepts(PROGRAM, code);
        }
    }

    #[test]
    fn the_file_of_lookup_user_starts_the_program_id_one_time() {
        accepts(START_FILE, LOOKUP);
        accepts(
            START_FILE,
            "fn lookup_user() { std::process::Command::new(\"id\"); }",
        );
        for (more, line) in [
            ("fn other() { Command::new(\"id\"); }", 5),
            ("fn other() { Command::from(a); }", 5),
            ("fn other() { std::process::Command::new(\"id\"); }", 5),
            ("type Quiet = Command;", 5),
            ("fn other(p: &sysinfo::Process) { p.kill(); }", 5),
        ] {
            assert_eq!(
                lines(START_FILE, &format!("{LOOKUP}{more}\n")),
                [line],
                "The check must report the second start {more:?}."
            );
        }
        let second = LOOKUP.replace(
            "    Command",
            "    Command::new(\"id\").output();\n    Command",
        );
        assert_eq!(lines(START_FILE, &second), [4]);
        let public = LOOKUP.replace("use std", "pub(crate) use std");
        assert_eq!(lines(START_FILE, &public), [1]);
    }

    #[test]
    fn another_program_another_function_or_another_file_gets_no_permission() {
        let program = LOOKUP.replace("\"id\"", "\"true\"");
        assert_eq!(lines(START_FILE, &program), [1, 1, 3]);
        let function = LOOKUP.replace("lookup_user", "other");
        assert_eq!(lines(START_FILE, &function), [1, 1, 3]);
        assert_eq!(lines(PROGRAM, LOOKUP), [1, 3]);
    }

    #[test]
    fn the_file_of_start_manager_starts_launchctl_and_systemctl_one_time_each() {
        accepts(MANAGER_FILE, MANAGER);
        for (more, line) in [
            ("fn other() { Command::new(\"systemctl\"); }", 8),
            ("fn other() { Command::new(\"/bin/launchctl\"); }", 8),
            ("fn lookup_user() { Command::new(\"id\"); }", 8),
            (
                "fn other() { std::process::Command::new(\"systemctl\"); }",
                8,
            ),
            ("type Quiet = Command;", 8),
        ] {
            assert_eq!(
                lines(MANAGER_FILE, &format!("{MANAGER}{more}\n")),
                [line],
                "The check must report the start {more:?}."
            );
        }
        // A third program and a second start in the permitted function.
        for program in ["true", "systemctl", "id"] {
            let third = MANAGER.replace(
                "    };",
                &format!("        C => Command::new(\"{program}\"),\n    }};"),
            );
            assert_eq!(lines(MANAGER_FILE, &third), [6], "The program {program}.");
        }
    }

    #[test]
    fn start_manager_gets_a_permission_for_its_file_its_name_and_its_programs_alone() {
        for (real, other, reports) in [
            ("\"/bin/launchctl\"", "\"launchctl\"", vec![1, 4]),
            ("\"systemctl\"", "\"/tmp/systemctl\"", vec![1, 5]),
            ("\"systemctl\"", "name", vec![1, 5]),
        ] {
            let text = MANAGER.replace(real, other);
            assert_eq!(lines(MANAGER_FILE, &text), reports, "The program {other}.");
        }
        let function = MANAGER.replace("start_manager", "other");
        assert_eq!(lines(MANAGER_FILE, &function), [1, 1, 4, 5]);
        assert_eq!(lines(PROGRAM, MANAGER), [1, 4, 5]);
        // No file gets the permission of the other file.
        assert_eq!(lines(START_FILE, MANAGER), [1, 1, 4, 5]);
        assert_eq!(lines(MANAGER_FILE, LOOKUP), [1, 1, 3]);
    }

    #[test]
    fn a_permission_that_no_code_uses_gives_a_report() {
        assert_eq!(lines(START_FILE, "fn lookup_user() {}\n"), [1]);
        assert_eq!(lines(MANAGER_FILE, "fn start_manager() {}\n"), [1]);
    }

    #[test]
    fn a_test_inside_a_file_can_start_a_program_and_end_it() {
        accepts(
            PROGRAM,
            "#[cfg(test)]\n#[allow(unused)]\nmod tests {\n    use std::process::Command;\n    \
             fn a() { Command::new(\"true\").spawn().kill(); }\n}\n",
        );
        accepts(PROGRAM, "#[cfg(test)]\nuse std::process::Command;\n");
        accepts(
            PROGRAM,
            "#[cfg(test)]\nfn a(b: [u8; 3], c: u8) -> u8 { d.kill() }\n",
        );
    }

    #[test]
    fn code_after_a_test_and_code_of_a_near_attribute_gives_a_report() {
        for (code, line) in [
            ("#[cfg(test)]\nmod tests {}\nfn a() { b.kill(); }", 3),
            ("#[cfg(test)]\nuse a::b;\nfn a() { b.kill(); }", 3),
            ("struct A {\n#[cfg(test)]\nb: u8,\nkill: u8 }", 4),
            ("struct A {\n#[cfg(test)]\nb: u8 }\nfn a() { b.kill(); }", 4),
            ("#[cfg(not(test))]\nfn a() { b.kill(); }", 2),
            ("#[cfg(any(test, unix))]\nfn a() { b.kill(); }", 2),
            ("// #[cfg(test)]\nfn a() { b.kill(); }", 2),
        ] {
            assert_eq!(
                lines(PROGRAM, code),
                [line],
                "The check must report line {line} of {code:?}."
            );
        }
    }

    #[test]
    fn a_comment_and_a_string_name_a_function_and_code_after_them_gives_a_report() {
        for hidden in [
            "// The command `kill` stops it.",
            "/// The command `kill` stops it.",
            "/* a /* kill */ kill */",
            "const A: &str = \"kill \\\" kill\";",
            "const A: &str = r#\"kill \" kill\"#;",
            "const A: &[u8] = br\"kill\\\";",
            "const A: &[u8] = b\"kill\";",
            "const A: [char; 3] = ['\"', '\\'', '\\u{22}'];",
            "const A: u8 = b'\"';",
            "fn a<'a>(b: &'a str) {}",
        ] {
            accepts(PROGRAM, hidden);
            assert_eq!(
                lines(PROGRAM, &format!("{hidden}\nfn a() {{ b.kill(); }}\n")),
                [2],
                "The check must read the code after {hidden:?}."
            );
        }
    }

    #[test]
    fn a_line_after_a_string_of_two_lines_keeps_its_number() {
        assert_eq!(
            lines(
                PROGRAM,
                "const A: &str = \"one\ntwo\";\nfn a() { b.kill(); }"
            ),
            [3]
        );
    }

    #[test]
    fn a_text_that_the_check_cannot_follow_is_an_error() {
        for code in [
            "/* a comment",
            "const A: &str = \"a",
            "const A: &str = r#\"a\"",
            "fn a() {",
            "fn a() }",
            "fn a() { ( }",
            "use a::<b>;",
        ] {
            assert!(
                breaches(PROGRAM, code).is_err(),
                "The check must return an error for {code:?}."
            );
        }
    }

    #[test]
    fn code_that_hides_in_another_file_gives_a_report() {
        for code in [
            "include!(\"a.rs\");",
            "#[path = \"../tests/a.rs\"] mod a;",
            "#[path = \"/a.rs\"] mod a;",
            "#[path = \"a.txt\"] mod a;",
            "#[cfg_attr(unix, path = \"../a.rs\")] mod a;",
        ] {
            reports(PROGRAM, code);
        }
        accepts(PROGRAM, "#[path = \"mouse.rs\"]\nmod mouse;");
    }

    /// A small repository in the directory for temporary files.
    struct Repository(std::path::PathBuf);

    impl Repository {
        /// Writes a repository that holds no fault.
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("xtask-processes-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let repository = Self(root);
            repository.write("Cargo.toml", &format!("[workspace]\n{MEMBERS}\n"));
            for (file, attribute) in ROOTS {
                repository.write(file, attribute.unwrap_or_default());
            }
            repository.write(START_FILE, LOOKUP);
            repository.write(MANAGER_FILE, MANAGER);
            repository
        }

        /// Writes one file.
        fn write(&self, file: &str, text: &str) {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().expect("A test path must have a parent."))
                .expect("The test must make its directories.");
            std::fs::write(path, text).expect("The test must write its files.");
        }

        /// Fails unless each fault starts with the text of `expected`.
        fn gives(&self, expected: &[&str]) {
            let found = faults(&self.0).expect("The check must read the files.");
            assert!(
                found.len() == expected.len()
                    && found.iter().zip(expected).all(|(a, b)| a.starts_with(b)),
                "The check must report {expected:?}, and it reported {found:?}."
            );
        }
    }

    impl Drop for Repository {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_check_reads_each_file_of_a_crate_apart_from_its_tests() {
        let repository = Repository::new("files");
        repository.gives(&[]);
        let code = "fn a() { b.kill(); }";
        repository.write("crates/thunderbox/tests/cli.rs", code);
        repository.write("crates/thunderbox/benches/a.rs", code);
        repository.write("crates/thunderbox/README.md", code);
        repository.gives(&[]);
        for file in [
            "crates/new/build.rs",
            "crates/new/examples/a.rs",
            "crates/new/src/deep/tests/a.rs",
            "crates/new/src/macos_a.rs",
        ] {
            repository.write(file, code);
        }
        repository.gives(&[
            "crates/new/build.rs:1:",
            "crates/new/examples/a.rs:1:",
            "crates/new/src/deep/tests/a.rs:1:",
            "crates/new/src/macos_a.rs:1:",
        ]);
    }

    #[test]
    fn a_file_that_the_check_must_read_and_does_not_find_is_a_fault() {
        for file in ROOTS
            .iter()
            .map(|(root, _)| *root)
            .chain([START_FILE, MANAGER_FILE])
        {
            let repository = Repository::new("absent");
            std::fs::remove_file(repository.0.join(file)).expect("The test must remove a file.");
            repository.gives(&[&format!("{file}: The check must read this file")]);
        }
    }

    #[test]
    fn a_workspace_with_a_crate_in_another_directory_is_a_fault() {
        let repository = Repository::new("members");
        repository.write("Cargo.toml", "members = [\"crates/*\", \"more/a\"]\n");
        repository.gives(&["Cargo.toml: "]);
    }

    #[test]
    fn a_crate_root_that_does_not_forbid_unsafe_code_is_a_fault() {
        for (file, _) in ROOTS.iter().filter(|(_, attribute)| attribute.is_some()) {
            let repository = Repository::new("forbid");
            for text in [
                "",
                "// #![forbid(unsafe_code)]",
                "#![deny(unsafe_code)]",
                "mod a { #![forbid(unsafe_code)] #![cfg_attr(not(test), forbid(unsafe_code))] }",
            ] {
                repository.write(file, text);
                repository.gives(&[&format!("{file}:1: The file does not hold the line")]);
            }
        }
        let repository = Repository::new("new-root");
        for file in [
            "crates/new/src/bin/a.rs",
            "crates/new/src/bin/b/main.rs",
            "crates/new/src/lib.rs",
            "crates/new/src/main.rs",
        ] {
            repository.write(file, "");
        }
        repository.write("crates/new/src/bin/b/part.rs", "");
        repository.gives(&[
            "crates/new/src/bin/a.rs:1:",
            "crates/new/src/bin/b/main.rs:1:",
            "crates/new/src/lib.rs:1:",
            "crates/new/src/main.rs:1:",
        ]);
    }

    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_an_error() {
        let repository = Repository::new("link");
        std::os::unix::fs::symlink("lib.rs", repository.0.join("crates/thunderbox/src/link.rs"))
            .expect("The test must make a link.");
        assert!(faults(&repository.0).is_err());
    }
}
