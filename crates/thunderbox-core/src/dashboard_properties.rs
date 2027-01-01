//! The properties of the parser of a dashboard file.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random, and it makes a failed input smaller
//! before it reports it. ADR 0230 in `docs/contributor/adr` records the rules
//! for the seed and for a failure. ADR 0239 in `docs/contributor/adr` records
//! the properties of this file.
//!
//! Each rule comes from the page `docs/user/reference/dashboard-file.md` or
//! from the comment of a type. The module [`cases`] makes the files.

use proptest::collection::vec;
use proptest::option::weighted;
use proptest::prelude::*;
use proptest::sample::{Index, select};
use proptest::test_runner::{RngSeed, contextualize_config};
use toml::{Table, Value};

use super::*;

#[path = "dashboard_cases.rs"]
mod cases;

use cases::{File, KINDS, PANEL_FIELDS, Step, lines, list, number};

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
fn settings() -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases: 256,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// Returns the text of an error, or `None` for a file that the parser accepts.
fn error_of(text: &str) -> Option<String> {
    Dashboard::from_toml(text).err().map(|e| e.to_string())
}

/// One fault of a table, as the lines that the test puts into the table.
///
/// The text `TARGET` in the lines stands for the name of a target of the
/// panel. The last text is the field that the error names.
type Fault = (&'static [&'static str], &'static str, &'static str);

/// The kinds of panel that read the fields of a number.
const NUMBERS: &[&str] = &[
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "table",
    "top",
    "strip",
];

/// The kinds of panel that hold targets.
const DATA: &[&str] = &[
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "table",
    "top",
    "strip",
    "grid",
];

/// Faults of a panel. The section "Second step" of the page lists each one.
const PANEL_FAULTS: &[Fault] = &[
    (NUMBERS, "unit = 'Percent'", "unit"),
    (NUMBERS, "min = 2\nmax = 1", "min"),
    (NUMBERS, "gradient = { colors = ['red'] }", "gradient"),
    (
        NUMBERS,
        "gradient = { colors = ['red', 'pink'] }",
        "gradient",
    ),
    (NUMBERS, "gradient = { levels = [1] }", "gradient"),
    (NUMBERS, "gradient = { levels = [2, 2] }", "gradient"),
    (NUMBERS, "gradient = { levels = [1, inf] }", "gradient"),
    (
        &["stat", "gauge", "bargauge", "table", "top"],
        "gradient = true\nthreshold = [{ value = 1, color = 'warning' }]",
        "gradient",
    ),
    (
        &["stat", "gauge", "bargauge", "table"],
        "unit = 'celsius'\nbits = true",
        "bits",
    ),
    (
        &["timeseries", "strip"],
        "label_width = 0\naxis = 'full'",
        "label_width",
    ),
    (
        &["timeseries", "strip"],
        "label_width = 33\naxis = 'full'",
        "label_width",
    ),
    (
        &["timeseries", "strip"],
        "label_width = 5\naxis = 'inside'",
        "label_width",
    ),
    (
        &["timeseries", "strip"],
        "value_labels = 'left'\naxis = 'inside right'",
        "value_labels",
    ),
    (
        &["timeseries", "strip"],
        "max_percentile = 0",
        "max_percentile",
    ),
    (
        &["timeseries", "strip"],
        "max_percentile = 100.1",
        "max_percentile",
    ),
    (
        &["timeseries", "strip"],
        "max_percentile = nan",
        "max_percentile",
    ),
    (
        &["timeseries"],
        "max_percentile = 9\nmax = 200",
        "max_percentile",
    ),
    (
        &["timeseries"],
        "stack_series = true\ngradient = true",
        "stack_series",
    ),
    (
        &["timeseries"],
        "stack_series = true\nmarker = 'heavy line'",
        "stack_series",
    ),
    (
        &["timeseries"],
        "legend_decimals = 0\nlegend = 'box'",
        "legend_decimals",
    ),
    (&["timeseries"], "group_by = ' '", "group_by"),
    (&["top"], "sort = ' '", "sort"),
    (&["top"], "lift = { high = -1 }", "lift"),
    (&["top"], "lift = { low = inf }", "lift"),
    (
        &["top"],
        "threshold_columns = ['cpu', '']",
        "threshold column",
    ),
    (&["table", "top"], "sortable = ['']", "sortable"),
    (&["table", "top"], "left = ['cpu', ' ']", "left"),
    (&["table", "top"], "widths = { cpu = 0 }", "width"),
    (&["table", "top"], "widths = { ' ' = 1 }", "width"),
    (&["table", "top"], "ranges = { cpu = [1, 1] }", "range"),
    (&["table", "top"], "ranges = { cpu = [1, inf] }", "range"),
    (&["table", "top"], "ranges = { '' = [0, 1] }", "range"),
    (&["grid"], "by = ''", "by"),
    (&["grid"], "columns = 0", "columns"),
    (&["grid"], "rows = { min = 0 }", "rows"),
    (&["grid"], "rows = { min = 3, max = 2 }", "rows"),
    (&["grid"], "border = { join = true }", "join"),
    (&["grid"], "border = { cells = true, rows = true }", "cells"),
    (
        &["grid"],
        "border = { rows = true, join = true, outer = true }",
        "join",
    ),
    (&["grid"], "part = []", "part"),
    (&["strip"], "chart = []", "chart"),
];

/// Faults of a target.
const TARGET_FAULTS: &[Fault] = &[
    (DATA, "name = ''", "name"),
    (DATA, "source = 'nowhere'", "nowhere"),
    (DATA, "expr = 'up{job=\"$nope\"}'", "nope"),
    (DATA, "legend = []", "legend"),
    (DATA, "legend = ''", "legend"),
    (DATA, "legend = ['long', 'same']", "legend"),
    (DATA, "legend = ['i', '界']", "legend"),
    (DATA, "input = 'mb'", "input"),
    (
        &["stat", "gauge", "bargauge", "table", "top", "grid"],
        "below = true",
        "below",
    ),
];

/// Faults of a part. A grid panel holds the part.
const PART_FAULTS: &[Fault] = &[
    (&["grid"], "kind = 'label'", "text"),
    (&["grid"], "kind = 'label'\ntext = ''", "text"),
    (
        &["grid"],
        "kind = 'label'\ntext = 'a'\ntarget = 'TARGET'",
        "target",
    ),
    (&["grid"], "kind = 'label'\ntext = 'a'\nwidth = 0", "width"),
    (
        &["grid"],
        "kind = 'label'\ntext = 'a'\nmin_width = 1",
        "min_width",
    ),
    (
        &["grid"],
        "kind = 'value'\ntarget = 'TARGET'\nmin_width = 1",
        "min_width",
    ),
    (
        &["grid"],
        "kind = 'chart'\ntarget = 'TARGET'\nflex = 0",
        "flex",
    ),
    (
        &["grid"],
        "kind = 'chart'\ntarget = 'TARGET'\nflex = 1\nwidth = 1",
        "flex",
    ),
    (
        &["grid"],
        "kind = 'bar'\ntarget = 'TARGET'\nmin_width = 1\nwidth = 1",
        "min_width",
    ),
    (&["grid"], "kind = 'bar'", "target"),
    (&["grid"], "kind = 'chart'\ntarget = 'nowhere'", "nowhere"),
    (
        &["grid"],
        "kind = 'chart'\ntarget = 'TARGET'\nunit = 'bytes'",
        "unit",
    ),
    (
        &["grid"],
        "kind = 'chart'\ntarget = 'TARGET'\nbar = 'half'",
        "bar",
    ),
    (
        &["grid"],
        "kind = 'bar'\ntarget = 'TARGET'\nunit_color = true",
        "unit_color",
    ),
    (
        &["grid"],
        "kind = 'bar'\ntarget = 'TARGET'\nmin = 1\nmax = 1",
        "min",
    ),
    (
        &["grid"],
        "kind = 'value'\ntarget = 'TARGET'\nunit = 'mb'",
        "unit",
    ),
    (
        &["grid"],
        "kind = 'value'\ntarget = 'TARGET'\nunit = 'percent'\nshort = true",
        "short",
    ),
    (
        &["grid"],
        "kind = 'value'\ntarget = 'TARGET'\ngradient = { colors = [] }",
        "gradient",
    ),
    (
        &["grid"],
        "kind = 'bar'\ntarget = 'TARGET'\ngradient = true\n\
         threshold = [{ value = 1, color = 'warning' }]",
        "gradient",
    ),
];

/// Faults of a chart. A strip panel holds the chart.
const CHART_FAULTS: &[Fault] = &[
    (&["strip"], "targets = []", "target"),
    (&["strip"], "targets = ['nowhere']", "nowhere"),
    (&["strip"], "targets = ['TARGET', 'TARGET']", "two times"),
    (&["strip"], "targets = ['TARGET']\nweight = 0", "weight"),
    (&["strip"], "targets = ['TARGET']\nunit = 'mb'", "unit"),
    (
        &["strip"],
        "targets = ['TARGET']\nunit = 'percent'\nscale = 'si'",
        "scale",
    ),
    (&["strip"], "targets = ['TARGET']\nmin = 1\nmax = 1", "min"),
    (
        &["strip"],
        "targets = ['TARGET']\nmax_percentile = 101",
        "max_percentile",
    ),
    (
        &["strip"],
        "targets = ['TARGET']\nmax = 200\nmax_percentile = 9",
        "max_percentile",
    ),
    (
        &["strip"],
        "targets = ['TARGET']\ngradient = { levels = [1] }",
        "gradient",
    ),
    (
        &["strip"],
        "targets = ['TARGET']\nstack_series = true\ngradient = true",
        "gradient",
    ),
];

/// Faults of a variable, with the name of the variable.
const VARIABLE_FAULTS: &[Fault] = &[
    (&["1a"], "options = ['a']", "name"),
    (&["a b"], "options = ['a']", "name"),
    (&["signal"], "options = ['a']", "two variables"),
    (&["c"], "", "option"),
    (
        &["c"],
        "options = ['a']\nquery = { source = 'test', expr = 'a' }",
        "query",
    ),
    (&["c"], "options = ['a']\ncurrent = 'b'", "current"),
    (
        &["c"],
        "query = { source = 'nowhere', expr = 'a' }",
        "nowhere",
    ),
    (
        &["c"],
        "query = { source = 'test', expr = '$signal' }",
        "signal",
    ),
];

/// The list that holds the table of a fault.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Holder {
    Panel,
    Target,
    Part,
    Chart,
    Variable,
}

/// Returns a strategy that gives one fault of each list with the same share for
/// each fault.
fn fault() -> impl Strategy<Value = (Holder, Fault)> {
    let lists = [
        (Holder::Panel, PANEL_FAULTS),
        (Holder::Target, TARGET_FAULTS),
        (Holder::Part, PART_FAULTS),
        (Holder::Chart, CHART_FAULTS),
        (Holder::Variable, VARIABLE_FAULTS),
    ];
    let all = lists
        .iter()
        .flat_map(|(holder, faults)| faults.iter().map(|fault| (*holder, *fault)));
    select(all.collect::<Vec<_>>())
}

/// Puts a fault into the first panel of a file, and returns the texts that the
/// error must hold.
fn break_file(file: &mut File, holder: Holder, fault: Fault, place: Index) -> Vec<String> {
    let (names, text, word) = fault;
    let mut words = vec![word.to_string()];
    // Each fault of a name that the file does not declare needs a source.
    let source = "[test]\nkind = 'testdata'\n[other]\nkind = 'testdata'";
    file.0
        .entry("source")
        .or_insert_with(|| lines(source).into());
    if holder == Holder::Variable {
        let mut variable = lines(text);
        variable.insert("name".into(), names[0].into());
        let variables = file.list("variable");
        variables.insert(place.index(variables.len()) + 1, variable.into());
        words.push(format!("{:?}", names[0]));
        return words;
    }
    let Value::Table(panel) = &mut file.list("panel")[0] else {
        unreachable!("A panel is a table.");
    };
    let title = format!("{:?}", panel["title"].as_str().unwrap_or_default());
    let targets = list(panel, "target");
    if targets.is_empty() {
        targets.push(lines("source = 'test'\nexpr = 'sine'").into());
    }
    let first = targets[0].get("name").cloned();
    match holder {
        Holder::Target => {
            let at = place.index(targets.len());
            if let Some(target) = targets[at].as_table_mut() {
                target.extend(lines(text));
            }
        }
        Holder::Part | Holder::Chart => {
            let mut item = lines(text);
            let mark = Value::from("TARGET");
            for value in item.iter_mut().map(|(_, value)| value) {
                for value in match value {
                    Value::Array(items) => items.iter_mut().collect(),
                    value => vec![value],
                } {
                    if *value == mark {
                        value.clone_from(first.as_ref().expect("The target must state a name."));
                    }
                }
            }
            let name = if holder == Holder::Part {
                "part"
            } else {
                "chart"
            };
            if holder == Holder::Chart {
                item.insert("title".into(), "".into());
            }
            let items = list(panel, name);
            let at = place.index(items.len() + 1);
            items.insert(at, item.into());
            words.push(format!("{name} {} of panel {title}", at + 1));
        }
        _ => {
            // The error names the first field that breaks a rule. Another field
            // of the panel could break a rule together with the fault, so the
            // panel keeps only the fields that it needs.
            let needed = [
                "title", "kind", "grid", "by", "target", "part", "chart", "unit",
            ];
            let excess: Vec<String> = panel
                .keys()
                .filter(|key| !needed.contains(&key.as_str()))
                .cloned()
                .collect();
            for key in excess {
                panel.remove(&key);
            }
            for target in list(panel, "target") {
                if let Some(target) = target.as_table_mut() {
                    target.remove("below");
                }
            }
            panel.extend(lines(text));
        }
    }
    words.push(title);
    words
}

/// Returns the lines of a dashboard of one panel. The text `NUMBER` in the lines
/// stands for a number.
fn one_panel(lines: &str, number: impl std::fmt::Display) -> String {
    let lines = lines.replace("NUMBER", &number.to_string());
    let grid = if lines.contains("grid = ") {
        ""
    } else {
        "grid = { x = 0, y = 0, w = 1, h = 1 }\n"
    };
    format!("title = 'a'\n[[panel]]\ntitle = 'a'\n{grid}{lines}")
}

/// Each field that holds a whole number with limits, and the two limits that
/// the page states.
const LIMITS: [(&str, i64, i64); 18] = [
    ("kind = 'stat'\ndecimals = NUMBER", 0, 255),
    (
        "kind = 'timeseries'\nlegend = 'border'\nlegend_decimals = NUMBER",
        0,
        255,
    ),
    ("kind = 'timeseries'\nlabel_width = NUMBER", 1, 32),
    ("kind = 'table'\nwidths = { a = NUMBER }", 1, 65_535),
    (
        "kind = 'stat'\ngrid = { x = NUMBER, y = 0, w = 1, h = 1 }",
        0,
        23,
    ),
    (
        "kind = 'stat'\ngrid = { x = 0, y = NUMBER, w = 1, h = 1 }",
        0,
        65_535,
    ),
    (
        "kind = 'stat'\ngrid = { x = 0, y = 0, w = NUMBER, h = 1 }",
        1,
        24,
    ),
    (
        "kind = 'stat'\ngrid = { x = 0, y = 0, w = 1, h = NUMBER }",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a' }]\ncolumns = NUMBER",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a' }]\nrows = NUMBER",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a' }]\nrows = { min = NUMBER }",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a' }]\nrows = { max = NUMBER }",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a', width = NUMBER }]",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a', flex = NUMBER }]",
        1,
        65_535,
    ),
    (
        "kind = 'grid'\nby = 'a'\npart = [{ kind = 'label', text = 'a', flex = 1, min_width = NUMBER }]",
        0,
        65_535,
    ),
    (
        "kind = 'strip'\ntarget = [{ name = 'a', source = 'a', expr = 'a' }]\n\
         chart = [{ title = '', targets = ['a'], weight = NUMBER }]",
        1,
        65_535,
    ),
    ("kind = 'timeseries'\nmax_percentile = NUMBER", 1, 100),
    ("kind = 'top'\nlift = { high = NUMBER }", 0, i64::MAX),
];

/// Each place that holds a range of two numbers. `NUMBER` stands for the two
/// fields.
const RANGES: [&str; 4] = [
    "kind = 'timeseries'\nMIN\nMAX",
    "kind = 'table'\ngradient = true\nMIN\nMAX",
    "kind = 'grid'\nby = 'a'\ntarget = [{ name = 'a', source = 'a', expr = 'a' }]\n\
     [[panel.part]]\nkind = 'value'\ntarget = 'a'\nMIN\nMAX",
    "kind = 'strip'\ntarget = [{ name = 'a', source = 'a', expr = 'a' }]\nMIN\n\
     [[panel.chart]]\ntitle = ''\ntargets = ['a']\nMAX",
];

/// Each field that a chart of a strip panel can take from its panel.
const SHARED: [&str; 10] = [
    "unit",
    "decimals",
    "scale",
    "short",
    "bits",
    "min",
    "max",
    "max_percentile",
    "gradient",
    "stack_series",
];

/// Returns `true` when a path ends in a table that the page states as open. The
/// reader ignores an unknown field there, or the key is a name of the file.
fn is_open(path: &[Step]) -> bool {
    let keys: Vec<&str> = path
        .iter()
        .filter_map(|step| match step {
            Step::Key(key) => Some(key.as_str()),
            Step::Place(_) => None,
        })
        .collect();
    matches!(
        keys[..],
        ["time" | "source", ..] | ["variable", "query", ..] | ["panel", "widths" | "ranges", ..]
    )
}

/// Returns one line of a file, with a change or with none.
fn changed_lines(text: &str, changes: &[(Index, u8, char)]) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    for (at, change, letter) in changes {
        let at = at.index(lines.len());
        let end = |line: &str| line.char_indices().nth(line.chars().count() / 2);
        match change {
            0 => drop(lines.remove(at)),
            1 => lines.insert(at, lines[at].clone()),
            2 => {
                let middle = end(&lines[at]).map_or(0, |(place, _)| place);
                lines[at].truncate(middle);
            }
            3 => {
                let middle = end(&lines[at]).map_or(0, |(place, _)| place);
                lines[at].insert(middle, *letter);
            }
            _ => {
                let last = lines.len() - 1;
                lines.swap(at, last);
            }
        }
        if lines.is_empty() {
            break;
        }
    }
    lines.join("\n")
}

proptest! {
    #![proptest_config(settings())]

    /// Each text gives a dashboard or an error. The error starts with one of the
    /// three texts that the page states, and a second read gives the same
    /// result.
    #[test]
    fn each_text_gives_a_dashboard_or_an_error(
        (text, mixed) in prop_oneof![
            1 => vec(any::<char>(), 0..40).prop_map(|text| (text.into_iter().collect(), true)),
            4 => (
                cases::dashboard(),
                vec((any::<Index>(), 0..5_u8, any::<char>()), 1..3),
            ).prop_map(|(file, changes)| (changed_lines(&file.text(), &changes), true)),
            8 => cases::changed().prop_map(|file| (file.text(), false)),
        ],
    ) {
        let first = Dashboard::from_toml(&text);
        let second = Dashboard::from_toml(&text);
        prop_assert_eq!(format!("{first:?}"), format!("{second:?}"));
        if let Err(error) = first {
            let error = error.to_string();
            let starts = [
                "The dashboard is not valid TOML. ",
                "The dashboard is not correct. ",
                "The time value ",
            ];
            prop_assert!(
                starts.iter().any(|start| error.starts_with(start)),
                "{error:?} (the lines changed: {mixed})"
            );
        }
    }

    /// The parser accepts each file that follows the page, also when a list of
    /// the file holds many panels and when two fields meet.
    #[test]
    fn a_file_that_follows_the_page_gives_a_dashboard(file in cases::dashboard()) {
        let error = error_of(&file.text());
        prop_assert!(error.is_none(), "{error:?}");
    }

    /// The writer of a dashboard gives a text that returns the same dashboard.
    /// The second text is the same as the first.
    #[test]
    fn a_written_dashboard_reads_back_the_same(
        file in prop_oneof![cases::dashboard(), cases::changed()],
    ) {
        let Ok(dash) = Dashboard::from_toml(&file.text()) else { return Ok(()) };
        let text = dash.to_toml().expect("The writer must write each dashboard.");
        let again = Dashboard::from_toml(&text);
        prop_assert!(again.is_ok(), "{again:?}\n{text}");
        let again = again.expect("The assertion above holds.");
        // A number that is not a number differs from itself, so the property
        // compares the texts of the two dashboards.
        prop_assert_eq!(format!("{dash:?}"), format!("{again:?}"));
        prop_assert_eq!(again.to_toml().expect("The writer wrote it before."), text);
    }

    /// A panel that states a field which its kind does not read returns an
    /// error that names the panel and the field.
    #[test]
    fn a_field_on_a_kind_that_does_not_read_it_returns_an_error(
        file in cases::dashboard(),
        (field, value) in select(PANEL_FIELDS.to_vec())
            .prop_flat_map(|(field, _)| (Just(field), cases::value_of(field))),
        which in any::<Index>(),
    ) {
        let mut file = file;
        let panels = file.list("panel");
        let count = panels.len();
        let panel = panels[which.index(count)].as_table_mut().expect("A panel is a table.");
        let kind = panel["kind"].as_str().expect("A panel states its kind.");
        let (_, kinds) = PANEL_FIELDS
            .into_iter()
            .find(|(name, _)| *name == field)
            .expect("The list holds the field.");
        if kinds.contains(&kind) {
            return Ok(());
        }
        let title = format!("{:?}", panel["title"].as_str().expect("A panel states its title."));
        panel.insert(field.into(), value);
        let error = error_of(&file.text()).unwrap_or_default();
        prop_assert!(error.contains(&title) && error.contains(field), "{field} {error:?}");
    }

    /// One fault in a file that follows the page returns an error that names
    /// the panel or the variable, and the field. The error of a part and of a
    /// chart also states its number.
    #[test]
    fn one_fault_returns_an_error_that_names_its_place(
        (holder, fault, mut file) in fault().prop_flat_map(|(holder, fault)| {
            let kinds = if holder == Holder::Variable { KINDS.to_vec() } else { fault.0.to_vec() };
            (Just(holder), Just(fault), cases::dashboard_of(kinds))
        }),
        place in any::<Index>(),
    ) {
        let words = break_file(&mut file, holder, fault, place);
        let error = error_of(&file.text()).unwrap_or_default();
        for word in &words {
            prop_assert!(error.contains(word.as_str()), "{word:?} {error:?}\n{file:?}");
        }
    }

    /// A value of a wrong type returns an error that names the field.
    #[test]
    fn a_value_of_a_wrong_type_returns_an_error_that_names_the_field(
        file in cases::dashboard(),
        which in any::<Index>(),
    ) {
        let mut file = file;
        let paths: Vec<Vec<Step>> = cases::paths(&file.0)
            .into_iter()
            .filter(|path| {
                // The reader gives a date as a table with an unknown field, and
                // the table `time` ignores such a field.
                if cases::key_of(path) == "time" {
                    return false;
                }
                // The error of a wrong item of a list names no field. It shows
                // the line of the item.
                if matches!(path.last(), Some(Step::Place(_))) {
                    return false;
                }
                let of_source = path[0] == Step::Key("source".into());
                // A data source reads its own options, and the reader of the
                // dashboard takes any value for them.
                !(of_source && !matches!(cases::key_of(path), "kind" | "url" | "test"))
            })
            .collect();
        let path = which.get(&paths);
        *cases::at(&mut file.0, path).expect("The file holds the path.") = cases::date().into();
        let error = error_of(&file.text()).unwrap_or_default();
        prop_assert!(error.contains(cases::key_of(path)), "{path:?} {error:?}");
    }

    /// An unknown field returns an error that names it, in each table that the
    /// page lists.
    #[test]
    fn an_unknown_field_returns_an_error_that_names_it(
        file in cases::dashboard(),
        which in any::<Index>(),
    ) {
        let mut file = file;
        let mut tables: Vec<Vec<Step>> = cases::paths(&file.0);
        tables.retain(|path| {
            !is_open(path) && matches!(cases::at(&mut file.0, path), Some(Value::Table(_)))
        });
        tables.push(Vec::new());
        let path = which.get(&tables);
        let table = match cases::at(&mut file.0, path) {
            Some(Value::Table(table)) => table,
            _ => &mut file.0,
        };
        table.insert("colour".into(), 1.into());
        let error = error_of(&file.text()).unwrap_or_default();
        prop_assert!(error.contains("colour"), "{path:?} {error:?}");
    }

    /// A file that omits a required field returns an error that names it.
    #[test]
    fn a_missing_field_returns_an_error_that_names_it(
        file in cases::dashboard(),
        which in any::<Index>(),
    ) {
        let mut file = file;
        let mut paths = cases::paths(&file.0);
        paths.retain(|path| {
            let key = cases::key_of(path);
            let holder = cases::key_of(&path[..path.len() - 1]);
            let required: &[&str] = match holder {
                "" => &["title"],
                "panel" => &["title", "kind", "grid", "by", "chart", "part"],
                "grid" => &["x", "y", "w", "h"],
                "target" => &["source", "expr"],
                "chart" => &["title", "targets"],
                "part" => &["kind", "text", "target"],
                "threshold" => &["value", "color"],
                "variable" => &["name"],
                "test" => &["kind"],
                _ => &[],
            };
            matches!(path.last(), Some(Step::Key(_))) && required.contains(&key)
        });
        let path = which.get(&paths);
        cases::remove(&mut file.0, path);
        let error = error_of(&file.text()).unwrap_or_default();
        // The error of the list `targets` says "names no target".
        let word = match cases::key_of(path) {
            "targets" => "target",
            key => key,
        };
        prop_assert!(error.contains(word), "{path:?} {error:?}");
    }

    /// The parser accepts a whole number exactly when it lies inside the limits
    /// that the page states.
    #[test]
    fn a_whole_number_keeps_its_limits(
        (text, low, high) in select(LIMITS.to_vec()),
        end in any::<bool>(),
        distance in prop_oneof![3 => -2..=2_i64, 1 => any::<i64>()],
    ) {
        let number = if end { high } else { low }.saturating_add(distance);
        let error = error_of(&one_panel(text, number));
        prop_assert_eq!(error.is_none(), (low..=high).contains(&number), "{} {:?}", number, error);
    }

    /// The parser accepts a `min` and a `max` exactly when each of them is a
    /// finite number and the `min` is smaller than the `max`. One of the two can
    /// be absent.
    #[test]
    fn a_min_is_smaller_than_its_max(
        text in select(RANGES.to_vec()),
        min in weighted(0.8, number()),
        max in weighted(0.8, number()),
    ) {
        let line = |field: &str, end: Option<f64>| {
            end.map_or_else(String::new, |end| format!("{field} = {}", Value::from(end)))
        };
        let text = text.replace("MIN", &line("min", min)).replace("MAX", &line("max", max));
        let error = error_of(&one_panel(&text, ""));
        let finite = min.into_iter().chain(max).all(f64::is_finite);
        let rises = min.zip(max).is_none_or(|(min, max)| min < max);
        prop_assert_eq!(error.is_none(), finite && rises, "{:?} {:?} {:?}", min, max, error);
    }

    /// A panel stays inside the columns of the grid, and no panel stands on the
    /// line of a row panel. Each other place is correct.
    #[test]
    fn a_panel_keeps_the_grid_and_the_line_of_a_row_panel(
        places in vec(
            (
                prop_oneof![9 => 0..24_u16, 1 => any::<u16>()],
                prop_oneof![9 => 0..12_u16, 1 => any::<u16>(), 1 => Just(u16::MAX)],
                prop_oneof![9 => 1..13_u16, 1 => 0..=u16::MAX],
                prop_oneof![9 => 1..4_u16, 1 => 0..=u16::MAX, 1 => Just(0)],
            ),
            0..4,
        ),
        rows in vec(prop_oneof![9 => 0..16_u16, 1 => Just(u16::MAX)], 0..3),
    ) {
        let mut text = String::from("title = 'a'\n");
        for y in &rows {
            text += &format!(
                "[[panel]]\ntitle = 'a'\nkind = 'row'\ngrid = {{ x = 0, y = {y}, w = 24, h = 1 }}\n"
            );
        }
        for (x, y, w, h) in &places {
            text += &format!(
                "[[panel]]\ntitle = 'a'\nkind = 'stat'\n\
                 grid = {{ x = {x}, y = {y}, w = {w}, h = {h} }}\n"
            );
        }
        let fits = places.iter().all(|(x, y, w, h)| {
            let (right, bottom) = (u32::from(*x) + u32::from(*w), u32::from(*y) + u32::from(*h));
            let lines = u32::from(*y)..bottom;
            *w > 0 && *h > 0 && right <= 24 && !rows.iter().any(|y| lines.contains(&u32::from(*y)))
        });
        let apart = rows.iter().collect::<BTreeSet<_>>().len() == rows.len();
        let error = error_of(&text);
        prop_assert_eq!(error.is_none(), fits && apart, "{:?}", error);
    }

    /// A text beside a title holds 1 to 4 characters and no control character.
    #[test]
    fn a_text_beside_a_title_keeps_its_limits(
        field in select(vec!["title_padding", "title_bar_line"]),
        sides in [0, 1].map(|_| vec(
            prop_oneof![9 => select(vec!['a', '界', '─']), 1 => any::<char>()], 0..6,
        ).prop_map(String::from_iter)),
    ) {
        let [left, right] = sides.clone().map(Value::from);
        let text = format!("title = 'a'\n{field} = {{ left = {left}, right = {right} }}");
        let error = error_of(&text);
        let correct = sides.iter().all(|side| {
            (1..=4).contains(&side.chars().count()) && !side.chars().any(char::is_control)
        });
        prop_assert_eq!(error.is_none(), correct, "{:?}", error);
        prop_assert!(error.is_none_or(|error| error.contains(field)));
    }

    /// A list of widths holds one width or more, from the narrowest to the
    /// widest. Each width is 1 second to 3650 days.
    #[test]
    fn a_list_of_widths_rises_inside_its_limits(
        seconds in vec(prop_oneof![9 => 0..40_i64, 1 => 315_359_990..315_360_010_i64], 0..5),
        sorts in prop::bool::weighted(0.7),
    ) {
        let mut seconds = seconds;
        if sorts {
            seconds.sort_unstable();
        }
        let list: Vec<String> = seconds.iter().map(|count| format!("{count}s")).collect();
        let error = error_of(&format!("title = 'a'\nrange_steps = {}", Value::from(list)));
        let correct = !seconds.is_empty()
            && seconds.iter().all(|count| (1..=3650 * 86_400).contains(count))
            && seconds.windows(2).all(|pair| pair[0] < pair[1]);
        prop_assert_eq!(error.is_none(), correct, "{:?}", error);
        prop_assert!(error.is_none_or(|error| error.contains("range_steps")));
    }

    /// A chart of a strip panel takes each field that it leaves out from its
    /// panel, and the field of the chart wins. A panel whose charts state every
    /// field themselves therefore gives the same charts.
    #[test]
    fn a_chart_takes_each_field_that_it_leaves_out_from_its_panel(
        file in cases::dashboard_of(vec!["strip"]),
    ) {
        let dash = Dashboard::from_toml(&file.text()).expect("The file follows the page.");
        let mut stated = file.clone();
        for panel in stated.list("panel") {
            let panel = panel.as_table_mut().expect("A panel is a table.");
            for field in SHARED {
                let Some(shared) = panel.get(field).cloned() else { continue };
                for chart in list(panel, "chart") {
                    let chart = chart.as_table_mut().expect("A chart is a table.");
                    chart.entry(field).or_insert_with(|| shared.clone());
                }
            }
        }
        let stated: Dashboard = toml::from_str(&stated.text()).expect("Each field has its type.");
        // A panel that holds no field gives nothing to a chart.
        let bare = lines("title = 'a'\nkind = 'strip'\ngrid = { x = 0, y = 0, w = 1, h = 1 }");
        let bare: Panel = Table::try_into(bare).expect("The panel has each required field.");
        for (one, other) in dash.panels.iter().zip(&stated.panels) {
            let bare = Panel { targets: other.targets.clone(), ..bare.clone() };
            for (chart, stated) in one.charts.iter().zip(&other.charts) {
                prop_assert_eq!(
                    format!("{:?}", chart.fields_in(one)),
                    format!("{:?}", stated.fields_in(&bare))
                );
            }
        }
    }
}
