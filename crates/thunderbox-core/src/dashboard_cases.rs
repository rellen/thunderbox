//! The dashboards that the property tests of the parser read.
//!
//! The page `docs/user/reference/dashboard-file.md` states which fields each
//! table takes, which kinds of panel read a field, and which fields exclude
//! each other. The function [`dashboard`] makes files that follow the page, and
//! [`changed`] makes files with a few faults. No part of this file reads the
//! types of the parser, so a fault of the parser cannot hide here.
//!
//! The file `crates/thunderbox-dashboard/tests/dashboard_properties.rs` holds
//! this module too. ADR 0239 in `docs/contributor/adr` records the decision.

use proptest::collection::{btree_map, vec};
use proptest::option::weighted;
use proptest::prelude::*;
use proptest::sample::{Index, select, subsequence};
use toml::{Table, Value};

/// Each kind of panel.
pub const KINDS: [&str; 9] = [
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "table",
    "top",
    "strip",
    "grid",
    "row",
];

/// The kinds that read the fields of a number.
const NUMBERS: &[&str] = &[
    "timeseries",
    "stat",
    "gauge",
    "bargauge",
    "table",
    "top",
    "strip",
];

/// The kinds that read the field `reduce`.
const REDUCED: &[&str] = &["stat", "gauge", "bargauge"];

/// The kinds that colour a number.
const COLOURED: &[&str] = &["stat", "gauge", "bargauge", "table", "top"];

/// The kinds that draw columns.
const COLUMNS: &[&str] = &["table", "top"];

/// The kinds that draw charts of values against time.
const CHARTS: &[&str] = &["timeseries", "strip"];

/// Each field of a panel, with the kinds that read it. The table of the section
/// "Table `[[panel]]`" of the page holds the same list.
pub const PANEL_FIELDS: [(&str, &[&str]); 39] = [
    ("unit", NUMBERS),
    ("decimals", NUMBERS),
    ("scale", NUMBERS),
    ("short", NUMBERS),
    ("bits", NUMBERS),
    ("min", NUMBERS),
    ("max", NUMBERS),
    ("max_percentile", CHARTS),
    ("reduce", REDUCED),
    ("sort", &["top"]),
    ("sortable", COLUMNS),
    ("lift", &["top"]),
    ("threshold_columns", &["top"]),
    ("left", COLUMNS),
    ("widths", COLUMNS),
    ("ranges", COLUMNS),
    ("value_labels", CHARTS),
    ("label_width", CHARTS),
    ("axis", CHARTS),
    ("time_labels", CHARTS),
    ("bar", &["bargauge"]),
    ("range_row", &["gauge"]),
    ("step", CHARTS),
    ("marker", CHARTS),
    ("stack_series", CHARTS),
    ("legend", &["timeseries"]),
    ("legend_decimals", &["timeseries"]),
    ("gradient", NUMBERS),
    ("unit_color", COLOURED),
    ("by", &["grid"]),
    ("group_by", &["timeseries"]),
    ("order", &["grid"]),
    ("columns", &["grid"]),
    ("rows", &["grid"]),
    ("border", &["grid"]),
    ("collapsed", &["row"]),
    ("threshold", COLOURED),
    ("empty_chart", &["strip"]),
    ("part", &["grid"]),
];

/// The fields of a chart of a strip panel that the chart can leave out.
const CHART_FIELDS: [&str; 11] = [
    "weight",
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

/// Each field of a part that a part can leave out, with the kinds that read it.
const PART_FIELDS: [(&str, &[&str]); 14] = [
    ("min", &["chart", "bar", "value"]),
    ("max", &["chart", "bar", "value"]),
    ("bar", &["bar"]),
    ("unit", &["value"]),
    ("decimals", &["value"]),
    ("scale", &["value"]),
    ("short", &["value"]),
    ("bits", &["value"]),
    ("width", &["label", "chart", "bar", "value"]),
    ("flex", &["label", "chart", "bar", "value"]),
    ("min_width", &["label", "chart", "bar", "value"]),
    ("threshold", &["chart", "bar", "value"]),
    ("gradient", &["chart", "bar", "value"]),
    ("unit_color", &["value"]),
];

/// The queries that the data source `testdata` answers, and a variable.
const QUERIES: [&str; 11] = [
    "processes",
    "sine",
    "gappy",
    "$signal",
    "cpu.cores",
    "memory.bytes",
    "swap.in",
    "network.rx",
    "network.tx",
    "network.rx.interfaces",
    "temperature.cores",
];

/// A dashboard file. Its `Debug` form is the text of the file.
#[derive(Clone)]
pub struct File(pub Table);

impl File {
    /// Returns the text of the file.
    pub fn text(&self) -> String {
        toml::to_string(&self.0).expect("The writer of TOML must write each table.")
    }

    /// Returns the list of tables of this name, such as the panels.
    pub fn list(&mut self, name: &str) -> &mut Vec<Value> {
        list(&mut self.0, name)
    }
}

impl std::fmt::Debug for File {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.text())
    }
}

/// Returns the list of this name in a table. The function adds a list that the table does not have.
pub fn list<'a>(table: &'a mut Table, name: &str) -> &'a mut Vec<Value> {
    table
        .entry(name)
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .expect("The field must hold a list.")
}

/// Reads the lines of a table.
pub fn lines(text: &str) -> Table {
    toml::from_str(text).unwrap_or_else(|e| panic!("The lines {text:?} are wrong. {e}"))
}

/// Returns a strategy that gives one of these texts.
fn word(words: &[&'static str]) -> BoxedStrategy<Value> {
    select(words.to_vec()).prop_map(Value::from).boxed()
}

/// Returns a strategy that gives a list of one or more headers of columns.
fn headers() -> BoxedStrategy<Value> {
    vec(header(), 1..4).prop_map(Value::from).boxed()
}

/// Returns a strategy that gives the header of a column.
fn header() -> impl Strategy<Value = String> {
    select(vec![
        "cpu",
        "lazy",
        "name",
        "user",
        "sine",
        "no such column",
    ])
    .prop_map(String::from)
}

/// Returns a short text that holds a character that is not a space. The text
/// can hold a quotation mark, a line end, and a character of two cells.
fn title() -> impl Strategy<Value = String> {
    let letter = prop_oneof![
        6 => select("ab Z9{}[]#=\"'\\\n\t界é—".chars().collect::<Vec<_>>()),
        1 => any::<char>(),
    ];
    vec(letter, 0..7).prop_map(|letters| letters.into_iter().chain(['t']).collect())
}

/// Returns a strategy that gives a whole number from `low`. Most numbers are
/// small, and some are at the upper limit.
fn count(low: i64, high: i64) -> BoxedStrategy<Value> {
    prop_oneof![6 => low..=12.min(high), 1 => low..=high, 1 => Just(high)]
        .prop_map(Value::from)
        .boxed()
}

/// Returns a gradient that the page permits.
fn gradient() -> BoxedStrategy<Value> {
    let color = prop_oneof![
        select(vec![
            "black",
            "red",
            "green",
            "darkgray",
            "lightcyan",
            "white"
        ])
        .prop_map(String::from),
        (0..0x0100_0000_u32).prop_map(|rgb| format!("#{rgb:06x}")),
    ];
    let table = (vec(color, 2..7), any::<bool>(), any::<bool>(), -50..50_i64);
    let table = table.prop_map(|(colors, blend, levels, first)| {
        let mut table = Table::new();
        if levels {
            let count = colors.len() as i64 - 1;
            let levels: Vec<i64> = (0..count).map(|k| first + 7 * k).collect();
            table.insert("levels".into(), levels.into());
        }
        table.insert("colors".into(), colors.into());
        table.insert("blend".into(), blend.into());
        Value::from(table)
    });
    prop_oneof![Just(Value::from(true)), table].boxed()
}

/// Returns a strategy that gives a value of a field of a panel, of a chart, or
/// of a part. Each value follows the page, and no value is the default of its
/// field.
pub fn value_of(field: &str) -> BoxedStrategy<Value> {
    match field {
        "unit" => word(&[
            "percent", "bytes", "bytes/s", "seconds", "celsius", "duration",
        ]),
        "scale" => word(&["iec", "si"]),
        "reduce" => word(&["last", "first", "min", "max", "mean", "sum", "count"]),
        "value_labels" => word(&["left", "right"]),
        "axis" => word(&["full", "inside", "inside right"]),
        "time_labels" => word(&["below", "in the line", "none", "inside"]),
        "bar" => word(&["full", "half", "third", "line"]),
        "step" => word(&["exact", "round"]),
        "marker" => word(&[
            "braille",
            "octant",
            "half block",
            "block",
            "line",
            "heavy line",
        ]),
        "legend" => word(&["box", "border", "none"]),
        "order" => word(&["rows", "columns"]),
        "empty_chart" => word(&["stays", "leaves"]),
        "by" | "group_by" => word(&["core", "interface", "series", "no such label"]),
        "short" | "bits" | "range_row" | "stack_series" | "collapsed" => {
            any::<bool>().prop_map(Value::from).boxed()
        }
        "unit_color" => Just(Value::from(true)).boxed(),
        "decimals" | "legend_decimals" => count(0, 255),
        "label_width" => count(1, 32),
        "min_width" => count(0, 65_535),
        "width" | "flex" | "weight" => count(1, 65_535),
        "min" => prop_oneof![
            4 => (-100..=0_i64).prop_map(Value::from),
            4 => (-1.0e3..0.5).prop_map(Value::from),
            1 => select(vec![-1.0e300, 0.0]).prop_map(Value::from),
        ]
        .boxed(),
        "max" => prop_oneof![
            4 => (1..=200_i64).prop_map(Value::from),
            4 => (0.5..1.0e12).prop_map(Value::from),
            1 => select(vec![1.0e300, 0.5]).prop_map(Value::from),
        ]
        .boxed(),
        "max_percentile" => prop_oneof![
            (1..=100_i64).prop_map(Value::from),
            select(vec![f64::MIN_POSITIVE, 99.9, 100.0]).prop_map(Value::from),
        ]
        .boxed(),
        "sort" => header().prop_map(Value::from).boxed(),
        "sortable" | "left" | "threshold_columns" => headers(),
        "lift" => (weighted(0.7, 0.0..100.0), weighted(0.7, 0.0..100.0))
            .prop_map(|(high, low): (Option<f64>, Option<f64>)| {
                let ends = [("high", high), ("low", low)];
                let stated = ends.into_iter().filter_map(|(key, end)| Some((key, end?)));
                Value::from(Table::from_iter(
                    stated.map(|(key, end)| (key.to_string(), end.into())),
                ))
            })
            .boxed(),
        "widths" => btree_map(header(), count(1, 65_535), 1..4)
            .prop_map(|widths| Value::from(Table::from_iter(widths)))
            .boxed(),
        "ranges" => btree_map(header(), (value_of("min"), value_of("max")), 1..4)
            .prop_map(|ranges| {
                let pairs = ranges.into_iter();
                let pairs = pairs.map(|(name, (low, high))| {
                    let float = |end: Value| {
                        end.as_float()
                            .or_else(|| end.as_integer().map(|n| n as f64))
                    };
                    (
                        name,
                        Value::from(
                            vec![float(low), float(high)]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<f64>>(),
                        ),
                    )
                });
                Value::from(Table::from_iter(pairs))
            })
            .boxed(),
        "columns" | "rows" => {
            let ends = (1..6_u16, 0..6_u16, 0..3_u8).prop_map(|(min, more, form)| {
                let (min, max) = (i64::from(min), i64::from(min + more));
                Value::from(match form {
                    0 => lines(&format!("min = {min}")),
                    1 => lines(&format!("max = {max}")),
                    _ => lines(&format!("min = {min}\nmax = {max}")),
                })
            });
            prop_oneof![count(1, 65_535), ends].boxed()
        }
        "border" => select(vec![
            "columns = true",
            "rows = true",
            "columns = true\njoin = true",
            "columns = true\nrows = true\nouter = true",
            "outer = true",
            "cells = true",
            "cells = true\nouter = true",
        ])
        .prop_map(|text| lines(text).into())
        .boxed(),
        "gradient" => gradient(),
        "threshold" => {
            let color = select(vec!["warning", "critical", "no such colour"]);
            let bound = (-50.0..150.0, color).prop_map(|(value, color): (f64, _)| {
                Value::from(lines(&format!("value = {value:?}\ncolor = {color:?}")))
            });
            vec(bound, 1..4).prop_map(Value::from).boxed()
        }
        "part" => Just(Value::from(vec![lines("kind = \"label\"\ntext = \"a\"")])).boxed(),
        "chart" => Just(Value::from(vec![lines("title = \"a\"\ntargets = [\"a\"]")])).boxed(),
        other => unreachable!("The list holds no value for the field {other}."),
    }
}

/// Returns a strategy that gives a table with some of these fields.
fn some_of(fields: Vec<&'static str>) -> impl Strategy<Value = Table> {
    let fields = fields.into_iter();
    let fields: Vec<_> = fields
        .map(|field| {
            weighted(
                0.3,
                value_of(field).prop_map(move |v| (field.to_string(), v)),
            )
        })
        .collect();
    fields.prop_map(|fields| fields.into_iter().flatten().collect())
}

/// Returns the fields of a list that the kind reads.
fn fields_of(
    list: &'static [(&'static str, &'static [&'static str])],
    kind: &str,
) -> Vec<&'static str> {
    let read = list.iter().filter(|(_, kinds)| kinds.contains(&kind));
    read.map(|(field, _)| *field).collect()
}

/// Returns the targets of a panel. Each name of a target differs from the
/// other names.
fn targets(kind: &'static str) -> impl Strategy<Value = Vec<Table>> {
    let needs_names = matches!(kind, "grid" | "strip");
    let named = prop_oneof![2 => Just(true), 1 => Just(needs_names)];
    let rows = if COLUMNS.contains(&kind) { 20 } else { 1 };
    let query = prop_oneof![
        rows => Just(QUERIES[0]),
        QUERIES.len() as u32 => select(QUERIES.to_vec()),
    ];
    let legend = prop_oneof![
        title().prop_map(Value::from),
        select(vec!["{{series}}", "{{core}} {{__name__}}", "{{{x}}}", "{{"]).prop_map(Value::from),
        (1..4_usize, select(vec!["i", "界"])).prop_map(|(names, letter)| {
            let names = (1..=names).rev().map(|cells| letter.repeat(cells));
            Value::from(names.collect::<Vec<_>>())
        }),
    ];
    let input = select(vec!["B", "kB", "MiB/s", "Gbit", "Tibit/s"]);
    let draws_charts = CHARTS.contains(&kind);
    let below = weighted(0.15, any::<bool>());
    let target = (
        (named, title()),
        select(vec!["test", "other"]),
        query,
        weighted(0.4, legend),
        weighted(0.15, input),
        below,
    );
    vec(target, usize::from(needs_names)..5).prop_map(move |drafts| {
        let drafts = drafts.into_iter().enumerate();
        let tables = drafts.map(
            |(number, ((named, name), source, expr, legend, input, below))| {
                let mut table = Table::new();
                if named {
                    table.insert("name".into(), format!("{name}{number}").into());
                }
                table.insert("source".into(), source.into());
                table.insert("expr".into(), expr.into());
                let more = [
                    ("legend", legend),
                    ("input", input.map(Value::from)),
                    ("below", below.filter(|_| draws_charts).map(Value::from)),
                ];
                let more = more
                    .into_iter()
                    .filter_map(|(key, v)| Some((key.to_string(), v?)));
                table.extend(more);
                table
            },
        );
        tables.collect()
    })
}

/// Returns `true` when a unit is a count of bytes, or when no unit stands.
fn counts_bytes(unit: Option<&Value>) -> bool {
    unit.is_none_or(|unit| matches!(unit.as_str(), Some("bytes" | "bytes/s")))
}

/// Removes these fields from a table.
fn drop_fields(table: &mut Table, fields: &[&str]) {
    for field in fields {
        table.remove(*field);
    }
}

/// Removes one field of each pair that excludes another field of a chart. A
/// chart of a strip panel takes a field that it leaves out from its panel. A
/// time series panel is its own chart, and `chart` is then empty.
fn settle_chart(panel: &mut Table, chart: &mut Table, targets: &mut [Table], diverges: bool) {
    let get = |panel: &Table, chart: &Table, key: &str| {
        chart.get(key).or_else(|| panel.get(key)).cloned()
    };
    let is_on = |value: Option<Value>| value == Some(Value::from(true));
    let mut out: Vec<&str> = Vec::new();
    if get(panel, chart, "max").is_some() {
        out.push("max_percentile");
    }
    if diverges {
        out.extend(["min", "gradient", "stack_series"]);
    } else if is_on(get(panel, chart, "stack_series")) {
        out.push("gradient");
    }
    drop_fields(panel, &out);
    drop_fields(chart, &out);
    if !counts_bytes(get(panel, chart, "unit").as_ref()) {
        drop_fields(chart, &["scale", "short", "bits"]);
        let named = chart.get("targets").and_then(Value::as_array);
        for target in targets {
            if named.is_none_or(|named| named.contains(&target["name"])) {
                target.remove("input");
            }
        }
    }
}

/// Removes each field of a panel that excludes another field.
fn settle_panel(kind: &str, panel: &mut Table, targets: &mut [Table]) {
    if !counts_bytes(panel.get("unit")) && kind != "strip" {
        for target in targets {
            target.remove("input");
        }
        if kind != "top" {
            drop_fields(panel, &["scale", "short", "bits"]);
        }
    }
    if panel.contains_key("gradient") {
        panel.remove("threshold");
    } else if COLUMNS.contains(&kind) {
        drop_fields(panel, &["min", "max", "ranges"]);
    }
    if panel
        .get("axis")
        .is_some_and(|axis| axis.as_str() != Some("full"))
    {
        drop_fields(panel, &["value_labels", "label_width"]);
    }
    if panel.get("legend").and_then(Value::as_str) != Some("border") {
        panel.remove("legend_decimals");
    }
}

/// Returns a strategy that gives the parts of a grid panel. The field `target`
/// of a part holds a number until the panel writes the name of the target.
fn parts() -> impl Strategy<Value = Vec<(Table, Index)>> {
    let part = select(vec!["label", "chart", "bar", "value"]).prop_flat_map(|kind| {
        let fields = some_of(fields_of(&PART_FIELDS, kind));
        (fields, any::<Index>()).prop_map(move |(mut part, target)| {
            part.insert("kind".into(), kind.into());
            if kind == "label" {
                part.insert("text".into(), "C{{core}}".into());
            }
            if part.contains_key("width") {
                drop_fields(&mut part, &["flex", "min_width"]);
            }
            if matches!(kind, "label" | "value") && !part.contains_key("flex") {
                part.remove("min_width");
            }
            if part.contains_key("gradient") {
                part.remove("threshold");
            }
            if !counts_bytes(part.get("unit")) {
                drop_fields(&mut part, &["scale", "short", "bits"]);
            }
            (part, target)
        })
    });
    vec(part, 1..6)
}

/// Returns a strategy that gives one panel with no place on the grid.
fn panel(kind: &'static str) -> BoxedStrategy<Table> {
    let fields = fields_of(&PANEL_FIELDS, kind)
        .into_iter()
        .filter(|field| *field != "part")
        .collect();
    let charts = vec((title(), some_of(CHART_FIELDS.to_vec()), any::<u8>()), 1..4);
    let draft = (some_of(fields), targets(kind), parts(), charts);
    draft
        .prop_map(move |(mut panel, mut targets, parts, charts)| {
            panel.insert("kind".into(), kind.into());
            settle_panel(kind, &mut panel, &mut targets);
            let is_below = |target: &Table| target.get("below") == Some(&Value::from(true));
            let name_of = |target: &Table| target["name"].clone();
            match kind {
                "row" => return panel,
                "timeseries" => {
                    let diverges = targets.iter().any(is_below);
                    settle_chart(&mut panel, &mut Table::new(), &mut targets, diverges);
                    let stacks = panel.get("stack_series") == Some(&Value::from(true));
                    if stacks && is_line(&panel) {
                        panel.remove("marker");
                    }
                }
                "grid" => {
                    panel.entry("by").or_insert_with(|| "core".into());
                    for (mut part, target) in parts {
                        if part["kind"].as_str() != Some("label") {
                            let target = target.index(targets.len());
                            part.insert("target".into(), name_of(&targets[target]));
                            if !counts_bytes(part.get("unit")) {
                                targets[target].remove("input");
                            }
                        }
                        list(&mut panel, "part").push(part.into());
                    }
                }
                "strip" => {
                    let count = charts.len();
                    let mut tables = Vec::new();
                    for (number, (title, mut chart, more)) in charts.into_iter().enumerate() {
                        // Each chart names a target, and each target belongs to
                        // a chart.
                        let named: Vec<&Table> = (0..targets.len())
                            .filter(|target| {
                                number % targets.len() == *target
                                    || target % count == number
                                    || (more >> (target % 8)) % 4 == 3
                            })
                            .map(|target| &targets[target])
                            .collect();
                        let diverges = named.iter().any(|target| is_below(target));
                        let names: Vec<Value> = named.into_iter().map(name_of).collect();
                        chart.insert("title".into(), title.into());
                        chart.insert("targets".into(), names.into());
                        settle_chart(&mut panel, &mut chart, &mut targets, diverges);
                        tables.push(Value::from(chart));
                    }
                    if is_line(&panel) {
                        // A chart that stacks nothing reads the line marker.
                        if let Some(chart) = tables[0].as_table_mut() {
                            chart.insert("stack_series".into(), false.into());
                        }
                    }
                    panel.insert("chart".into(), tables.into());
                }
                _ => {}
            }
            if !targets.is_empty() {
                panel.insert("target".into(), targets.into());
            }
            panel
        })
        .boxed()
}

/// Returns `true` when a panel states a marker that draws a line.
fn is_line(panel: &Table) -> bool {
    matches!(
        panel.get("marker").and_then(Value::as_str),
        Some("line" | "heavy line")
    )
}

/// Returns a strategy that gives the fields of the top level, with no panel.
fn top_level() -> impl Strategy<Value = Table> {
    let sides = |names: &[&'static str]| {
        prop_oneof![
            word(names),
            (title(), title()).prop_map(|(left, right)| {
                let side = |text: String| -> Value {
                    let text = text.chars().filter(|c| !c.is_control());
                    text.take(3).chain(['|']).collect::<String>().into()
                };
                let table = [("left", side(left)), ("right", side(right))];
                Value::from(Table::from_iter(table.map(|(k, v)| (k.to_string(), v))))
            }),
        ]
    };
    let steps = subsequence(vec!["1s", "90s", "2m", "1h", "36h", "1w", "3650d"], 1..7);
    let steps = prop_oneof![
        word(&["default", "powers_of_two"]),
        steps.prop_map(Value::from)
    ];
    let ranges = [
        ("now-5m", "now"),
        ("now-1s", "now"),
        ("now-3650d", "now"),
        ("now", "now-36h"),
        ("now-1h", "now+1h"),
        ("1764500000000", "1764500060000"),
        ("-86400000", "0"),
    ];
    let time = select(ranges.to_vec())
        .prop_map(|(from, to)| lines(&format!("from = {from:?}\nto = {to:?}")).into());
    let sources = (0..4_i64, any::<u32>()).prop_map(|(series, seed)| {
        Value::from(lines(&format!(
            "[test]\nkind = \"testdata\"\nseries = {series}\n\
             [other]\nkind = \"testdata\"\nseed = {seed}\nurl = \"none\""
        )))
    });
    let refresh = [
        "1s",
        "500ms",
        "1500ms",
        "2w",
        "1ms",
        "9223372036854775807ms",
    ];
    let fields: [(&str, BoxedStrategy<Value>); 9] = [
        ("refresh", word(&refresh)),
        ("align", word(&["none", "column"])),
        (
            "title_padding",
            sides(&["none", "space", "corners", "square"]).boxed(),
        ),
        (
            "title_bar_line",
            sides(&["none", "space", "corners", "square", "tees", "vertical"]).boxed(),
        ),
        ("marker", value_of("marker")),
        ("clock", word(&["utc", "local"])),
        ("range_steps", steps.boxed()),
        ("time", time.boxed()),
        ("source", sources.boxed()),
    ];
    let fields = fields.map(|(field, value)| {
        let share = if field == "source" { 0.9 } else { 0.4 };
        weighted(
            share,
            value.prop_map(move |value| (field.to_string(), value)),
        )
    });
    (title(), Vec::from(fields), any::<bool>()).prop_map(|(title, fields, query)| {
        let mut top: Table = fields.into_iter().flatten().collect();
        top.insert("title".into(), title.into());
        let signal = "name = \"signal\"\noptions = [\"sine\", \"ramp\"]\ncurrent = \"ramp\"";
        let mut variables = vec![Value::from(lines(signal))];
        if query {
            let text = "name = \"_b2\"\nlabel = \"b\"\nquery = { source = \"test\", expr = \"x\" }";
            variables.push(lines(text).into());
        }
        top.insert("variable".into(), variables.into());
        top
    })
}

/// Returns a strategy that gives a dashboard file that follows each rule of the
/// page. The file holds up to 4 panels. A panel stands below the panel before
/// it, or beside it.
pub fn dashboard() -> impl Strategy<Value = File> {
    dashboard_of(KINDS.to_vec())
}

/// Returns a strategy that gives such a file with panels of these kinds alone.
/// The file holds one panel or more, and the first panel is of a kind of the
/// list too.
pub fn dashboard_of(kinds: Vec<&'static str>) -> impl Strategy<Value = File> {
    let place = (
        1..=24_u16,
        prop_oneof![9 => 1..9_u16, 1 => 1..9_000_u16],
        any::<bool>(),
    );
    let panel = (select(kinds).prop_flat_map(panel), title(), place);
    (top_level(), vec(panel, 1..5)).prop_map(|(mut top, panels)| {
        let (mut x, mut y, mut bottom) = (0, 0, 0);
        for (number, (mut panel, title, (w, h, beside))) in panels.into_iter().enumerate() {
            let is_row = panel["kind"].as_str() == Some("row");
            let (w, h) = if is_row { (24, 1) } else { (w, h) };
            if !beside || x + w > 24 {
                (x, y) = (0, bottom);
            }
            panel.insert("title".into(), format!("{title}{number}").into());
            let place = format!("x = {x}\ny = {y}\nw = {w}\nh = {h}");
            panel.insert("grid".into(), lines(&place).into());
            x += w;
            bottom = bottom.max(y + h);
            list(&mut top, "panel").push(panel.into());
        }
        File(top)
    })
}

/// One step of a path through a file: the key of a table, or the position in a
/// list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The key of a table.
    Key(String),
    /// The position in a list.
    Place(usize),
}

/// Returns the path of each value of a file, except the file itself.
pub fn paths(file: &Table) -> Vec<Vec<Step>> {
    fn walk(value: &Value, path: &mut Vec<Step>, out: &mut Vec<Vec<Step>>) {
        if !path.is_empty() {
            out.push(path.clone());
        }
        let steps: Vec<(Step, &Value)> = match value {
            Value::Table(table) => {
                let pairs = table.iter();
                pairs.map(|(key, v)| (Step::Key(key.clone()), v)).collect()
            }
            Value::Array(items) => {
                let items = items.iter().enumerate();
                items.map(|(place, v)| (Step::Place(place), v)).collect()
            }
            _ => Vec::new(),
        };
        for (step, value) in steps {
            path.push(step);
            walk(value, path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    walk(&Value::from(file.clone()), &mut Vec::new(), &mut out);
    out
}

/// Returns the value at a path, or `None` when the file holds no such value.
pub fn at<'a>(file: &'a mut Table, path: &[Step]) -> Option<&'a mut Value> {
    let (first, rest) = path.split_first()?;
    let Step::Key(key) = first else { return None };
    rest.iter()
        .try_fold(file.get_mut(key)?, |value, step| match (step, value) {
            (Step::Key(key), Value::Table(table)) => table.get_mut(key),
            (Step::Place(place), Value::Array(items)) => items.get_mut(*place),
            _ => None,
        })
}

/// Returns the last key of a path, which is the field that holds the value.
pub fn key_of(path: &[Step]) -> &str {
    let keys = path.iter().rev().find_map(|step| match step {
        Step::Key(key) => Some(key.as_str()),
        Step::Place(_) => None,
    });
    keys.unwrap_or_default()
}

/// Removes the value at a path.
pub fn remove(file: &mut Table, path: &[Step]) {
    let Some((last, parent)) = path.split_last() else {
        return;
    };
    match (last, parent.is_empty()) {
        (Step::Key(key), true) => drop(file.remove(key)),
        _ => match (last, at(file, parent)) {
            (Step::Key(key), Some(Value::Table(table))) => drop(table.remove(key)),
            (Step::Place(place), Some(Value::Array(items))) if *place < items.len() => {
                items.remove(*place);
            }
            _ => {}
        },
    }
}

/// One change of a file. Most changes give a file with one fault.
#[derive(Debug, Clone)]
enum Change {
    /// Takes a value out.
    Remove(Index),
    /// Puts any value in the place of a value.
    Replace(Index, Value),
    /// Puts a value of the same type in the place of a value.
    Near(Index, i64, f64, String),
    /// Repeats an item of a list.
    Repeat(Index),
    /// Puts a field of a panel into a panel of any kind.
    Insert(Index, &'static str, Value),
}

/// Returns a whole number, often at a limit of a field.
fn whole() -> impl Strategy<Value = i64> {
    let edges = [
        0,
        1,
        -1,
        2,
        23,
        24,
        25,
        32,
        33,
        255,
        256,
        65_535,
        65_536,
        i64::MIN,
        i64::MAX,
    ];
    prop_oneof![4 => select(edges.to_vec()), 1 => any::<i64>()]
}

/// Returns a number. The number can be infinite, and it can be `nan`.
pub fn number() -> impl Strategy<Value = f64> {
    let edges = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        0.0,
        -0.0,
        1.0,
        100.0,
        100.5,
    ];
    prop_oneof![3 => select(edges.to_vec()), 1 => -200.0..200.0, 1 => any::<f64>()]
}

/// Returns a text, often one that some field reads.
fn words() -> impl Strategy<Value = String> {
    let known = [
        "",
        " ",
        "$nope",
        "$$",
        "$signal",
        "percent",
        "bytes",
        "celsius",
        "MB/s",
        "test",
        "other",
        "row",
        "grid",
        "strip",
        "top",
        "table",
        "gauge",
        "timeseries",
        "value",
        "label",
        "border",
        "inside",
        "line",
        "true",
        "now",
        "now-1s",
        "0s",
        "99999999999w",
        "red",
        "#12345g",
        "last",
    ];
    prop_oneof![4 => select(known.to_vec()).prop_map(String::from), 1 => title()]
}

/// Returns a value of any type of TOML.
fn any_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        whole().prop_map(Value::from),
        number().prop_map(Value::from),
        words().prop_map(Value::from),
        any::<bool>().prop_map(Value::from),
        Just(Value::from(date())),
    ];
    leaf.prop_recursive(2, 8, 3, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..3).prop_map(Value::from),
            btree_map(words(), inner, 0..3).prop_map(|t| Value::from(Table::from_iter(t))),
        ]
    })
}

/// Returns a date. No field of a dashboard holds a date.
pub fn date() -> toml::value::Datetime {
    "1979-05-27".parse().expect("The text is a date of TOML.")
}

/// Returns a strategy that gives a file with 1 to 3 changes.
pub fn changed() -> impl Strategy<Value = File> {
    let fields: Vec<&str> = PANEL_FIELDS.iter().map(|(field, _)| *field).collect();
    let insert = select(fields).prop_flat_map(|field| {
        (any::<Index>(), value_of(field)).prop_map(move |(at, v)| Change::Insert(at, field, v))
    });
    let change = prop_oneof![
        2 => any::<Index>().prop_map(Change::Remove),
        1 => (any::<Index>(), any_value()).prop_map(|(at, v)| Change::Replace(at, v)),
        4 => (any::<Index>(), whole(), number(), words())
            .prop_map(|(at, n, x, text)| Change::Near(at, n, x, text)),
        1 => any::<Index>().prop_map(Change::Repeat),
        1 => insert,
    ];
    (dashboard(), vec(change, 1..4)).prop_map(|(mut file, changes)| {
        for change in changes {
            apply(&mut file, change);
        }
        file
    })
}

/// Makes one change of a file.
fn apply(file: &mut File, change: Change) {
    let paths = paths(&file.0);
    let pick = |index: Index| (!paths.is_empty()).then(|| index.get(&paths));
    match change {
        Change::Remove(index) => {
            if let Some(path) = pick(index) {
                remove(&mut file.0, path);
            }
        }
        Change::Replace(index, new) => {
            if let Some(value) = pick(index).and_then(|path| at(&mut file.0, path)) {
                *value = new;
            }
        }
        Change::Near(index, n, x, text) => {
            let Some(value) = pick(index).and_then(|path| at(&mut file.0, path)) else {
                return;
            };
            match value {
                Value::Integer(old) => *old = n,
                Value::Float(old) => *old = x,
                Value::Boolean(old) => *old = !*old,
                Value::String(old) => *old = text,
                Value::Array(items) => items.clear(),
                Value::Table(table) => drop(table.insert(text, n.into())),
                Value::Datetime(_) => {}
            }
        }
        Change::Repeat(index) => {
            let lists: Vec<&Vec<Step>> = paths
                .iter()
                .filter(|path| matches!(path.last(), Some(Step::Place(_))))
                .collect();
            if lists.is_empty() {
                return;
            }
            let path = lists[index.index(lists.len())];
            let item = at(&mut file.0, path).cloned();
            if let (Some(item), Some(Value::Array(items))) =
                (item, at(&mut file.0, &path[..path.len() - 1]))
            {
                items.push(item);
            }
        }
        Change::Insert(index, field, value) => {
            let Some(Value::Array(panels)) = file.0.get_mut("panel") else {
                return;
            };
            if panels.is_empty() {
                return;
            }
            let place = index.index(panels.len());
            if let Some(panel) = panels[place].as_table_mut() {
                panel.insert(field.into(), value);
            }
        }
    }
}
