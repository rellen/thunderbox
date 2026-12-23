//! Tests of the strip panel.
//!
//! The most important rule: the line of the value axis of every chart stands
//! in the same column of the terminal, whatever the widths of the labels. ADR 0149 in `docs/contributor/adr` records each rule.

use super::*;
use crate::MISSING;
use crate::NumberFormat;
use crate::legend::MARK;
use ratatui_core::layout::Position;
use ratatui_core::style::Color;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, Gradient};

/// A moment on no round step, in milliseconds after the Unix epoch.
const T: i64 = 1_764_500_123_456;

/// The width of the window of [`window_at`], in milliseconds.
const SPAN: i64 = 120_000;

/// One gibibyte.
const GI: f64 = 1024.0 * 1024.0 * 1024.0;

/// Returns a window of two minutes that ends at `end`.
fn window_at(end: i64) -> TimeWindow {
    TimeWindow {
        from: end - SPAN,
        to: end,
        now: end,
    }
}

/// Returns one frame of one series, with a point in each second of the window
/// that ends at [`T`]. The function `value` gives the value of each second,
/// from 0 to 120.
fn series(name: &str, config: FieldConfig, value: impl Fn(i64) -> f64) -> Frame {
    let seconds: Vec<i64> = (0..=SPAN / 1000).collect();
    let stamps = seconds.iter().map(|s| T - SPAN + s * 1000).collect();
    let values = seconds.iter().map(|s| Some(value(*s))).collect();
    Frame::new(vec![
        Field::time("time", stamps),
        Field::f64(name, values).with_config(config),
    ])
}

/// Returns the configuration of a column of the unit `unit`.
fn unit(unit: &str) -> FieldConfig {
    FieldConfig {
        unit: Some(unit.into()),
        ..FieldConfig::default()
    }
}

/// Returns the configuration of a column of the unit `unit` and the largest
/// value `max`.
fn unit_max(name: &str, max: f64) -> FieldConfig {
    FieldConfig {
        max: Some(max),
        ..unit(name)
    }
}

/// The options of a chart that writes a count of bytes in the short form.
fn short() -> PanelOptions<'static> {
    PanelOptions {
        short: Some(true),
        ..PanelOptions::default()
    }
}

/// The frames and the targets of the memory panel of the investigation.
///
/// The targets are these:
///
/// - `used` and `cache`, counts of bytes under a total of 15.5Gi;
/// - `swap`, a count of bytes under 4Gi;
/// - `in` and `out`, two rates, where `out` draws below the zero line;
/// - `share`, a share of 100 percent.
struct Memory {
    frames: Vec<Frame>,
    targets: Vec<Option<&'static str>>,
}

impl Memory {
    fn new() -> Self {
        let total = 15.5 * GI;
        let wave = |s: i64, low: f64, high: f64| {
            low + (high - low) * (0.5 + 0.5 * (s as f64 / 11.0).sin())
        };
        let mut out = unit("bytes/s");
        out.below = Some(true);
        let frames = vec![
            series("used", unit_max("bytes", total), |s| {
                wave(s, 8.0 * GI, 9.6 * GI)
            }),
            series("cache", unit_max("bytes", total), |s| {
                wave(s, 3.0 * GI, 3.7 * GI)
            }),
            series("swap", unit_max("bytes", 4.0 * GI), |s| {
                wave(s, 1.0 * GI, 1.2 * GI)
            }),
            series("in", unit("bytes/s"), |s| wave(s, 0.0, 40_000.0)),
            series("out", out, |s| wave(s, 0.0, 1200.0)),
            series("share", unit_max("percent", 100.0), |s| wave(s, 10.0, 70.0)),
        ];
        Self {
            frames,
            targets: vec![
                Some("used"),
                Some("cache"),
                Some("swap"),
                Some("in"),
                Some("out"),
                Some("share"),
            ],
        }
    }
}

/// The three charts of three widths of labels: a share (`100%`, 4 cells), a
/// count of bytes in the short form (`15.5Gi`, 7 cells), and a rate in the
/// short form (`1.2Ki/s`, 9 cells).
fn three_widths() -> Vec<StripChart<'static>> {
    vec![
        StripChart::new("pressure", &["share"]),
        StripChart::new("swap", &["swap"]).options(short()),
        StripChart::new("swap in and out", &["in", "out"])
            .options(short())
            .diverging(true),
    ]
}

/// The charts of the memory panel: `ram` stacks `used` and `cache`, then
/// `swap`, then `swap in and out`, which diverges.
fn memory_charts() -> Vec<StripChart<'static>> {
    vec![
        StripChart::new("ram", &["used", "cache"])
            .options(short())
            .stack_series(true)
            .weight(3),
        StripChart::new("swap", &["swap"]).options(short()),
        StripChart::new("swap in and out", &["in", "out"])
            .options(short())
            .diverging(true),
    ]
}

/// Draws a strip panel of the charts into a buffer of `w` by `h` cells.
fn draw_with(
    memory: &Memory,
    charts: &[StripChart<'_>],
    w: u16,
    h: u16,
    set: impl FnOnce(StripPanel<'_>) -> StripPanel<'_>,
) -> Buffer {
    let theme = Theme::default();
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    let panel = StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
        .charts(charts)
        .targets(&memory.targets)
        .window(window_at(T));
    set(panel).render(area, &mut buf);
    buf
}

/// Draws a strip panel of the charts with the default settings.
fn draw(charts: &[StripChart<'_>], w: u16, h: u16) -> Buffer {
    draw_with(&Memory::new(), charts, w, h, |panel| panel)
}

/// Returns the text of each row of a buffer.
fn rows_of(buf: &Buffer) -> Vec<String> {
    (buf.area.top()..buf.area.bottom())
        .map(|y| {
            (buf.area.left()..buf.area.right())
                .map(|x| buf[(x, y)].symbol())
                .collect()
        })
        .collect()
}

/// Returns the column of each cell of a line of an axis inside the border:
/// a vertical line or a corner in the style of an axis.
fn axis_cells(buf: &Buffer) -> Vec<(u16, u16)> {
    let axis = Theme::default().axis.fg.unwrap_or_default();
    let area = buf.area;
    let mut found = Vec::new();
    for y in area.top() + 1..area.bottom().saturating_sub(1) {
        for x in area.left() + 1..area.right().saturating_sub(1) {
            let cell = &buf[(x, y)];
            if matches!(cell.symbol(), "│" | "└") && cell.fg == axis {
                found.push((x, y));
            }
        }
    }
    found
}

/// Returns the one column that holds every cell of a value axis, and asserts
/// that the line runs through each row inside the border.
fn one_column(buf: &Buffer, what: &str) -> u16 {
    let cells = axis_cells(buf);
    let columns: std::collections::BTreeSet<u16> = cells.iter().map(|(x, _)| *x).collect();
    assert_eq!(
        columns.len(),
        1,
        "{what}: every line of a value axis must stand in one column. {cells:?}\n{}",
        rows_of(buf).join("\n")
    );
    let rows: Vec<u16> = cells.iter().map(|(_, y)| *y).collect();
    let inside: Vec<u16> = (buf.area.top() + 1..buf.area.bottom() - 1).collect();
    let time_label_row = buf.area.bottom() - 2;
    for y in inside {
        assert!(
            rows.contains(&y) || y == time_label_row,
            "{what}: the line must run through row {y}.\n{}",
            rows_of(buf).join("\n")
        );
    }
    *columns.iter().next().unwrap()
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_for_labels_of_three_widths() {
    let buf = draw(&three_widths(), 60, 16);
    // The widest label is a rate of 9 cells. The column of labels then
    // holds 9 cells after the border, and the line stands in column 10.
    assert_eq!(one_column(&buf, "three widths"), 10);
    let rows = rows_of(&buf);
    assert!(rows.iter().any(|row| row.contains("100%│")), "{rows:#?}");
    assert_eq!(
        rows.iter().filter(|row| row.contains('└')).count(),
        1,
        "Only the last chart draws the axis of time. {rows:#?}"
    );
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_with_the_labels_at_the_left() {
    let buf = draw_with(&Memory::new(), &three_widths(), 60, 16, |panel| {
        panel.value_labels(LabelAlign::Left)
    });
    assert_eq!(one_column(&buf, "labels at the left"), 10);
    let rows = rows_of(&buf);
    assert!(
        rows.iter().any(|row| row.starts_with("│100%     │")),
        "A label at the left starts at the first column. {rows:#?}"
    );
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_with_a_diverging_chart_and_a_stack() {
    let buf = draw(&memory_charts(), 60, 16);
    assert_eq!(one_column(&buf, "the memory panel"), 10);
}

/// The full screen gives the panel the whole area of the panels. The charts
/// take more rows, and the line stays in one column.
#[test]
fn the_line_of_each_value_axis_stands_in_one_column_on_the_full_screen() {
    for (w, h) in [(110, 30), (200, 50)] {
        let buf = draw(&three_widths(), w, h);
        assert_eq!(one_column(&buf, &format!("{w} by {h}")), 10);
    }
}

/// Returns the widest planned width of the charts of [`three_widths`] that a
/// panel of `h` rows draws. The charts plan 4, 7, and 9 cells, and the panel
/// draws the first charts that fit (ADR 0161 in `docs/contributor/adr`).
fn three_widths_in(h: u16) -> u16 {
    let shown = rows(h - 2, &[1, 1, 1], 2).plots.len();
    [4, 7, 9][..shown].iter().copied().max().unwrap_or(0)
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_at_each_size() {
    for w in [16, 24, 36, 60, 90] {
        for h in [5, 7, 9, 12, 16, 24] {
            let buf = draw(&three_widths(), w, h);
            let inner = w - 2;
            assert_eq!(
                one_column(&buf, &format!("{w} by {h}")),
                1 + three_widths_in(h).min(inner / 3),
                "{w} by {h}"
            );
        }
    }
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_with_a_held_window_and_a_round_step() {
    let memory = Memory::new();
    let held = draw_with(&memory, &three_widths(), 60, 16, |panel| {
        panel.time_labels(TimeLabels::Clock)
    });
    assert_eq!(one_column(&held, "a held window"), 10);
    let round = draw_with(&memory, &three_widths(), 60, 16, |panel| {
        panel.step(StepWidth::Round)
    });
    assert_eq!(one_column(&round, "a round step"), 10);
    // A chart of a share alone needs 4 cells, and a clock label needs 7. The
    // first time label then sets the width of every chart.
    let shares = [
        StripChart::new("a", &["share"]),
        StripChart::new("b", &["share"]),
    ];
    let clock = draw_with(&memory, &shares, 60, 16, |panel| {
        panel.time_labels(TimeLabels::Clock)
    });
    assert_eq!(one_column(&clock, "clock labels"), 8);
}

#[test]
fn the_line_of_each_value_axis_stands_in_one_column_with_the_time_labels_in_the_line() {
    let buf = draw_with(&Memory::new(), &three_widths(), 60, 16, |panel| {
        panel.time_label_place(TimeLabelPlace::InTheLine)
    });
    let rows = rows_of(&buf);
    assert!(
        rows[14].contains('└') && rows[14].contains("-2m") && rows[14].contains("now"),
        "The line of the axis of time holds the labels in the last row. {rows:#?}"
    );
    let cells = axis_cells(&buf);
    assert!(cells.iter().all(|(x, _)| *x == 10), "{cells:?}");
    assert!(
        (1..15).all(|y| cells.iter().any(|(_, row)| *row == y)),
        "{cells:?}"
    );
}

/// A caller that draws a stack of panels states a wider width. Every chart of
/// the panel then takes that width.
#[test]
fn a_width_from_the_caller_moves_every_line_to_one_column() {
    let buf = draw_with(&Memory::new(), &three_widths(), 60, 16, |panel| {
        panel.label_width(12)
    });
    assert_eq!(one_column(&buf, "a width of 12"), 13);
}

#[test]
fn the_panel_measures_the_widest_label_of_its_charts() {
    let memory = Memory::new();
    let theme = Theme::default();
    let panel = |charts| {
        StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
            .charts(charts)
            .targets(&memory.targets)
            .window(window_at(T))
    };
    let three = three_widths();
    assert_eq!(
        panel(&three).measure_label_width_in(Rect::new(0, 0, 60, 16)),
        9
    );
    let one = [StripChart::new("pressure", &["share"])];
    assert_eq!(
        panel(&one).measure_label_width_in(Rect::new(0, 0, 60, 16)),
        4
    );
    let inside = panel(&three).axis(ChartAxis::Inside);
    assert_eq!(inside.measure_label_width_in(Rect::new(0, 0, 60, 16)), 0);
}

/// A form with the axis inside the plot has no label column. Every plot then
/// starts at the first column inside the border, and so does each header.
#[test]
fn each_plot_starts_at_the_first_column_with_the_axis_inside_the_plot() {
    for form in [ChartAxis::Inside, ChartAxis::InsideRight] {
        let buf = draw_with(&Memory::new(), &three_widths(), 60, 16, |panel| {
            panel.axis(form)
        });
        let rows = rows_of(&buf);
        assert_eq!(
            axis_cells(&buf),
            [],
            "{form:?}: no chart draws a value axis."
        );
        for title in ["│pressure", "│swap ■swap", "│swap in and out"] {
            assert!(
                rows.iter().any(|row| row.starts_with(title)),
                "{form:?}: the header starts at the first column. {rows:#?}"
            );
        }
        if form == ChartAxis::Inside {
            assert!(
                rows.iter().any(|row| row.starts_with("│100% ")),
                "{form:?}: the top label stands at the first column. {rows:#?}"
            );
        }
    }
}

/// The place `none` draws no line and no label of the axis of time under the
/// last chart. The charts take the rows of that axis.
#[test]
fn a_strip_with_the_time_labels_none_draws_no_time_axis_with_each_value_axis() {
    for form in [ChartAxis::Full, ChartAxis::Inside, ChartAxis::InsideRight] {
        let below = rows_of(&draw_with(&Memory::new(), &three_widths(), 60, 16, |p| {
            p.axis(form)
        }));
        let none = rows_of(&draw_with(&Memory::new(), &three_widths(), 60, 16, |p| {
            p.axis(form).time_label_place(TimeLabelPlace::Hidden)
        }));
        assert!(
            below.iter().any(|row| row.contains("now")),
            "{form:?}: the labels below the line name now. {below:#?}"
        );
        assert!(
            !none
                .iter()
                .any(|row| row.contains("now") || row.contains("-2m")),
            "{form:?}: the place none writes no time label. {none:#?}"
        );
        assert!(
            !none[1..15].iter().any(|row| row.contains(['└', '─'])),
            "{form:?}: the place none draws no line of the axis of time. {none:#?}"
        );
        // The plot of the last chart takes the rows of the time axis, so the
        // last row inside the border holds cells of that plot. With the labels
        // below the line, that row holds the time labels.
        let braille = |row: &str| row.chars().any(|c| ('\u{2800}'..='\u{28ff}').contains(&c));
        assert!(
            braille(&none[14]),
            "{form:?}: the plot takes the row. {none:#?}"
        );
        assert!(!braille(&below[14]), "{form:?}: {below:#?}");
        // The three charts share the rows in the ratio of their weights. The
        // 11 rows of plot become 4, 4, and 3 with no time axis. With the time
        // axis below the line, 9 rows of plot become 3, 3, and 3.
        let headers = |rows: &[String]| -> Vec<usize> {
            ["pressure ■", "swap ■swap", "swap in and out"]
                .iter()
                .map(|title| rows.iter().position(|row| row.contains(title)).unwrap())
                .collect()
        };
        assert_eq!(headers(&none), [1, 6, 11], "{form:?}: {none:#?}");
        assert_eq!(headers(&below), [1, 5, 9], "{form:?}: {below:#?}");
    }
}

/// A strip that states `time_labels = "inside"` gives no row to the axis of
/// time. The last chart draws the axis over the last row of its upper side,
/// because that chart diverges. ADR 0168 in `docs/contributor/adr` records
/// the rule.
#[test]
fn a_strip_with_the_time_axis_inside_draws_it_on_the_zero_line_of_the_last_chart_alone() {
    for form in [ChartAxis::Full, ChartAxis::Inside, ChartAxis::InsideRight] {
        let none = rows_of(&draw_with(&Memory::new(), &three_widths(), 60, 16, |p| {
            p.axis(form).time_label_place(TimeLabelPlace::Hidden)
        }));
        let inside = rows_of(&draw_with(&Memory::new(), &three_widths(), 60, 16, |p| {
            p.axis(form).time_label_place(TimeLabelPlace::Inside)
        }));
        let dump = inside.join("\n");
        // The headers stand where the place none puts them, because the axis
        // takes no row. The last chart holds the 3 rows from row 12, and its
        // upper side holds the first 2 of them.
        let axis: Vec<usize> = (0..inside.len())
            .filter(|&y| inside[y].contains("now"))
            .collect();
        assert_eq!(axis, [13], "{form:?}\n{dump}");
        // The form full writes the label of the value 0 beside the axis, in
        // its label column.
        let labels: Vec<&str> = inside[13]
            .split([' ', '─', '├', '│'])
            .filter(|text| !text.is_empty() && !text.ends_with("/s"))
            .collect();
        assert_eq!(labels, ["-2m", "-1m", "now"], "{form:?}\n{dump}");
        for y in (0..inside.len()).filter(|&y| y != 13) {
            assert_eq!(inside[y], none[y], "{form:?}: row {y}\n{dump}");
        }
        if form == ChartAxis::Full {
            assert!(inside[13].contains("0/s├ -2m"), "{dump}");
        }
    }
}

/// The last chart of a strip that does not diverge draws the axis inside its
/// plot over its last row. A chart with no series writes `no data` in the
/// middle row of its plot. A plot of 2 rows has the axis in its middle row, so
/// the text stands one row higher.
#[test]
fn the_last_chart_draws_the_axis_over_its_last_row_and_keeps_its_text_no_data() {
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("nothing", &["missing"]),
    ];
    let theme = Theme::default();
    let memory = Memory::new();
    for (empty, rows) in [(false, 8), (true, 8), (true, 10)] {
        let charts: &[StripChart<'_>] = if empty { &charts } else { &charts[..1] };
        let area = Rect::new(0, 0, 50, rows);
        let mut buf = Buffer::empty(area);
        StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
            .charts(charts)
            .targets(&memory.targets)
            .window(window_at(T))
            .empty_chart(EmptyChart::Stays)
            .time_label_place(TimeLabelPlace::Inside)
            .render(area, &mut buf);
        let text = rows_of(&buf);
        let dump = text.join("\n");
        let last = usize::from(rows) - 2;
        assert!(text[last].contains("now"), "{dump}");
        assert_eq!(
            (0..text.len()).filter(|&y| text[y].contains("now")).count(),
            1,
            "{dump}"
        );
        // The row above the axis belongs to the plot, so it holds no line.
        assert!(!text[last - 1].contains('─'), "{dump}");
        if empty {
            let at = text
                .iter()
                .position(|row| row.contains("no data"))
                .unwrap_or_else(|| panic!("The chart must write no data. {dump}"));
            assert_eq!(at, last - 1, "{dump}");
        }
    }
}

/// A strip that states the axis `inside` and no place draws the axis of time,
/// because the default place is `below`. ADR 0164 in `docs/contributor/adr`
/// records the rule.
#[test]
fn a_strip_with_the_axis_inside_and_no_place_draws_the_time_axis_below() {
    for form in [ChartAxis::Inside, ChartAxis::InsideRight] {
        let stated = draw_with(&Memory::new(), &three_widths(), 60, 16, |p| p.axis(form));
        let below = draw_with(&Memory::new(), &three_widths(), 60, 16, |p| {
            p.axis(form).time_label_place(TimeLabelPlace::Below)
        });
        assert_eq!(stated, below, "{form:?}");
        assert!(rows_of(&stated).iter().any(|row| row.contains("now")));
    }
}

#[test]
fn a_header_row_holds_the_title_and_the_name_and_the_newest_value_of_each_series() {
    let rows = rows_of(&draw(&three_widths(), 60, 16));
    let header = rows
        .iter()
        .find(|row| row.contains("swap in and out"))
        .expect("The panel draws the header of each chart.");
    let blank = " ".repeat(9);
    assert!(
        header.starts_with(&format!("│{blank}│swap in and out ■in ")),
        "The label column stays blank, and the line runs through it. {header:?}"
    );
    assert!(header.contains("/s ■out "), "{header:?}");
}

#[test]
fn the_header_of_a_stacked_chart_names_the_top_band_first() {
    let rows = rows_of(&draw(&memory_charts(), 60, 16));
    assert!(
        rows[1].contains("│ram ■cache ") && rows[1].contains("Gi ■used "),
        "{:?}",
        rows[1]
    );
}

#[test]
fn the_mark_of_a_series_takes_the_colour_of_the_series() {
    let buf = draw(&memory_charts(), 60, 16);
    let theme = Theme::default();
    let marks: Vec<Color> = (0..60)
        .filter(|&x| buf[(x, 1)].symbol() == "■")
        .map(|x| buf[(x, 1)].fg)
        .collect();
    assert_eq!(marks, [theme.series_color(1), theme.series_color(0)]);
}

/// Returns three entries for the header tests, with the top band first. Each
/// entry has a colour of its own.
fn bands() -> [LegendEntry; 3] {
    let band = |name: &str, color: Color, value: &str| LegendEntry {
        name: name.into(),
        shorter: Vec::new(),
        color,
        value: value.into(),
    };
    [
        band("cache", Color::Blue, "9.1Gi"),
        band("wired", Color::Green, "5.0Gi"),
        band("apps", Color::Red, "20.3Gi"),
    ]
}

/// Returns a total of the header tests.
fn total_of(sum: &str, top: Option<&str>) -> LegendTotal {
    LegendTotal {
        sum: sum.into(),
        top: top.map(String::from),
    }
}

#[test]
fn a_header_that_does_not_fit_drops_the_values_then_the_names_then_the_top_then_the_total() {
    let theme = Theme::default();
    let entries = bands();
    let total = total_of("34.4Gi", Some("64Gi"));
    let text = |width| header("ram", &entries, Some(&total), width, &theme).to_string();
    let full = "ram ■cache 9.1Gi ■wired 5.0Gi ■apps 20.3Gi";
    assert_eq!(text(60), full);
    assert_eq!(text(42), full);
    assert_eq!(text(41), "ram ■cache ■wired ■apps");
    assert_eq!(text(23), "ram ■cache ■wired ■apps");
    assert_eq!(text(22), "ram 34.4Gi of 64Gi");
    assert_eq!(text(18), "ram 34.4Gi of 64Gi");
    assert_eq!(text(17), "ram 34.4Gi");
    assert_eq!(text(10), "ram 34.4Gi");
    assert_eq!(text(9), "ram");
    assert_eq!(text(3), "ram");
    assert_eq!(text(2), "r.");
    assert_eq!(text(0), "");
}

#[test]
fn a_header_with_no_top_goes_from_the_names_to_the_total_alone() {
    let theme = Theme::default();
    let entries = bands();
    let total = total_of("34.4Gi", None);
    let text = |width| header("ram", &entries, Some(&total), width, &theme).to_string();
    assert_eq!(text(23), "ram ■cache ■wired ■apps");
    assert_eq!(text(22), "ram 34.4Gi");
    assert_eq!(text(10), "ram 34.4Gi");
    assert_eq!(text(9), "ram");
}

#[test]
fn a_header_with_no_total_goes_from_the_names_to_the_title_alone() {
    let theme = Theme::default();
    let entries = bands();
    let text = |width| header("ram", &entries, None, width, &theme).to_string();
    assert_eq!(text(23), "ram ■cache ■wired ■apps");
    assert_eq!(text(22), "ram");
    assert_eq!(header("ram", &[], None, 40, &theme).to_string(), "ram");
}

#[test]
fn a_header_with_no_title_starts_with_the_names_or_the_total() {
    let theme = Theme::default();
    let entries = bands();
    let total = total_of("34.4Gi", Some("64Gi"));
    let text = |width| header("", &entries, Some(&total), width, &theme).to_string();
    assert_eq!(text(60), "■cache 9.1Gi ■wired 5.0Gi ■apps 20.3Gi");
    assert_eq!(text(30), "■cache ■wired ■apps");
    assert_eq!(text(14), "34.4Gi of 64Gi");
    assert_eq!(text(13), "34.4Gi");
}

/// Returns the entries of a stacked chart of the share of the processor, top
/// band first, with the shorter names of the built-in dashboard. Each value
/// holds the 4 cells of `100%`, as a chart of a share from 0 to 100 percent
/// writes it (ADR 0166 in docs/contributor/adr).
fn short_bands() -> [LegendEntry; 2] {
    let band = |names: [&str; 3], color: Color, value: &str| LegendEntry {
        name: names[0].into(),
        shorter: names[1..].iter().map(|name| (*name).to_string()).collect(),
        color,
        value: value.into(),
    };
    [
        band(["system", "sys", "s"], Color::Magenta, "  5%"),
        band(["user", "usr", "u"], Color::Cyan, " 12%"),
    ]
}

#[test]
fn a_header_takes_the_shorter_names_before_it_drops_the_names() {
    let theme = Theme::default();
    let entries = short_bands();
    let total = total_of(" 17%", Some("100%"));
    let text = |width| header("cpu", &entries, Some(&total), width, &theme).to_string();
    assert_eq!(text(40), "cpu ■system   5% ■user  12%");
    assert_eq!(text(27), "cpu ■system   5% ■user  12%");
    assert_eq!(text(26), "cpu ■sys   5% ■usr  12%");
    assert_eq!(text(23), "cpu ■sys   5% ■usr  12%");
    assert_eq!(text(22), "cpu ■s   5% ■u  12%");
    assert_eq!(text(19), "cpu ■s   5% ■u  12%");
    assert_eq!(text(18), "cpu ■system ■user");
    assert_eq!(text(17), "cpu ■system ■user");
    // The form of the total "cpu  17% of 100%" holds 16 cells. The names come
    // first while a level of them fits.
    assert_eq!(text(16), "cpu ■sys ■usr");
    assert_eq!(text(13), "cpu ■sys ■usr");
    assert_eq!(text(12), "cpu ■s ■u");
    assert_eq!(text(9), "cpu ■s ■u");
    assert_eq!(text(8), "cpu  17%");
    assert_eq!(text(7), "cpu");
}

#[test]
fn the_header_of_a_strip_chart_draws_the_shorter_names_of_its_series() {
    let compressed = FieldConfig {
        short_names: vec!["comp".into()],
        ..unit_max("bytes", 64.0 * GI)
    };
    let memory = flat(&[
        ("apps", unit_max("bytes", 64.0 * GI), 20.3),
        ("compressed", compressed, 1.5),
        ("cache", unit_max("bytes", 64.0 * GI), 9.1),
    ]);
    let charts = [StripChart::new("ram", &["apps", "compressed", "cache"])
        .options(short())
        .stack_series(true)];
    let forms = [
        "ram ■cache  9.1Gi ■compressed  1.5Gi ■apps 20.3Gi",
        "ram ■cache  9.1Gi ■comp  1.5Gi ■apps 20.3Gi",
        "ram ■cache ■compressed ■apps",
        "ram ■cache ■comp ■apps",
        "ram 30.9Gi of 64Gi",
        "ram 30.9Gi",
        "ram",
    ];
    let seen = check_forms(&memory, &charts, "ram", &forms);
    for form in forms {
        assert!(seen.contains(form), "No width drew {form:?}. {seen:#?}");
    }
}

#[test]
fn a_header_never_draws_the_marks_with_no_names() {
    let theme = Theme::default();
    let entries = bands();
    let total = total_of("34.4Gi", Some("64Gi"));
    for given in [Some(&total), None] {
        for width in 0..=60 {
            let text = header("ram", &entries, given, width, &theme).to_string();
            if text.contains(MARK) {
                assert!(
                    entries.iter().all(|entry| text.contains(&entry.name)),
                    "The header draws no mark with no name. Width {width}: {text:?}"
                );
            }
        }
    }
}

/// Returns a fixture of series with one value each. Each tuple holds a name,
/// the configuration, and the value in gibibytes.
fn flat(list: &[(&'static str, FieldConfig, f64)]) -> Memory {
    Memory {
        frames: list
            .iter()
            .map(|(name, config, value)| series(name, config.clone(), |_| value * GI))
            .collect(),
        targets: list.iter().map(|(name, _, _)| Some(*name)).collect(),
    }
}

/// Returns the text of the header of the chart `title`, and the number of
/// cells that its header row gives it.
fn header_of(buf: &Buffer, title: &str) -> (String, usize) {
    for row in rows_of(buf) {
        let parts: Vec<&str> = row.split('│').collect();
        if parts.len() == 4 && parts[1].trim().is_empty() && parts[2].starts_with(title) {
            return (parts[2].trim_end().to_string(), parts[2].chars().count());
        }
    }
    panic!(
        "The panel draws no header of {title:?}. {:#?}",
        rows_of(buf)
    );
}

/// Draws the charts at each width of the panel, from 12 cells to 90 cells.
/// At each width the header of `title` must hold the first form of `forms`
/// that fits its row. When no form fits, it must hold the cut title. The
/// function returns each text that a header held.
fn check_forms(
    memory: &Memory,
    charts: &[StripChart<'_>],
    title: &str,
    forms: &[&str],
) -> std::collections::BTreeSet<String> {
    let mut seen = std::collections::BTreeSet::new();
    for width in 12..=90 {
        let buf = draw_with(memory, charts, width, 14, |panel| panel);
        let (text, cells) = header_of(&buf, title);
        let expected = forms
            .iter()
            .find(|form| form.chars().count() <= cells)
            .map_or_else(|| clip(title, cells), |form| form.to_string());
        assert_eq!(text, expected, "The panel is {width} cells wide.");
        seen.insert(text);
    }
    seen
}

#[test]
fn the_header_of_a_stacked_chart_with_a_declared_top_shows_the_title_and_the_total() {
    let memory = flat(&[
        ("apps", unit_max("bytes", 64.0 * GI), 20.3),
        ("wired", unit_max("bytes", 64.0 * GI), 5.5),
        ("cache", unit_max("bytes", 64.0 * GI), 9.1),
    ]);
    let charts = [StripChart::new("ram", &["apps", "wired", "cache"])
        .options(short())
        .stack_series(true)];
    // The stack starts at 0, and the columns declare 64Gi. Each value and
    // the total take the 6 cells of `63.9Gi` (ADR 0166 in docs/contributor/adr).
    let forms = [
        "ram ■cache  9.1Gi ■wired  5.5Gi ■apps 20.3Gi",
        "ram ■cache ■wired ■apps",
        "ram 34.9Gi of 64Gi",
        "ram 34.9Gi",
        "ram",
    ];
    let seen = check_forms(&memory, &charts, "ram", &forms);
    for form in forms {
        assert!(seen.contains(form), "No width drew {form:?}. {seen:#?}");
    }
}

#[test]
fn the_header_of_a_stacked_chart_with_no_declared_top_shows_no_top() {
    let memory = flat(&[
        ("apps", unit("bytes"), 20.3),
        ("wired", unit("bytes"), 5.5),
        ("cache", unit("bytes"), 9.1),
    ]);
    let charts = [StripChart::new("ram", &["apps", "wired", "cache"])
        .options(short())
        .stack_series(true)];
    // No column declares a top, so each value and the total take the 7
    // cells of `999.9Gi`, the widest text of the format.
    let forms = [
        "ram ■cache   9.1Gi ■wired   5.5Gi ■apps  20.3Gi",
        "ram ■cache ■wired ■apps",
        "ram  34.9Gi",
        "ram",
    ];
    let seen = check_forms(&memory, &charts, "ram", &forms);
    for form in forms {
        assert!(seen.contains(form), "No width drew {form:?}. {seen:#?}");
    }
    assert!(
        seen.iter().all(|text| !text.contains(" of ")),
        "The round end of the data is not a top. {seen:#?}"
    );
}

#[test]
fn the_top_comes_from_the_max_of_the_chart_before_the_max_of_the_columns() {
    let memory = flat(&[
        ("programs", unit_max("bytes", 100.0 * GI), 20.3),
        ("filecache", unit_max("bytes", 100.0 * GI), 9.1),
    ]);
    let none = PanelOptions {
        max: None,
        ..short()
    };
    let max = PanelOptions {
        max: Some(64.0 * GI),
        ..short()
    };
    let top_of = |options: PanelOptions<'static>| {
        let charts = [StripChart::new("ram", &["programs", "filecache"])
            .options(options)
            .stack_series(true)];
        header_of(&draw_with(&memory, &charts, 30, 14, |panel| panel), "ram").0
    };
    assert_eq!(top_of(none), "ram 29.4Gi of 100Gi");
    assert_eq!(top_of(max), "ram 29.4Gi of 64Gi");
}

/// Returns the frames of a chart `disk` of three series: `reads`, `writes`,
/// and `trims`. The columns declare 64Gi and no smallest value, so each value
/// and the total take the 7 cells of `999.9Gi`. The third series makes the
/// form of the names wider than the form of the total and the top.
fn disk() -> [(&'static str, FieldConfig, f64); 3] {
    [
        ("reads", unit_max("bytes", 64.0 * GI), 10.0),
        ("writes", unit_max("bytes", 64.0 * GI), 3.0),
        ("trims", unit_max("bytes", 64.0 * GI), 1.0),
    ]
}

/// The forms of the header of the chart `disk` of [`disk`].
const FORMS_OF_DISK: [&str; 5] = [
    "disk ■reads    10Gi ■writes     3Gi ■trims     1Gi",
    "disk ■reads ■writes ■trims",
    "disk    10Gi of 64Gi",
    "disk    10Gi",
    "disk",
];

#[test]
fn the_header_of_a_chart_that_does_not_stack_shows_the_first_series_as_the_total() {
    let memory = flat(&disk());
    let charts = [StripChart::new("disk", &["reads", "writes", "trims"]).options(short())];
    let forms = FORMS_OF_DISK;
    let seen = check_forms(&memory, &charts, "disk", &forms);
    for form in forms {
        assert!(seen.contains(form), "No width drew {form:?}. {seen:#?}");
    }
}

#[test]
fn the_header_of_a_diverging_chart_shows_the_first_series_above_the_zero_line() {
    let mut out = unit_max("bytes", 12.0 * GI);
    out.below = Some(true);
    // The series below the zero line stands first. The total skips it.
    let memory = flat(&[
        ("outgoing", out, 2.0),
        ("incoming", unit_max("bytes", 8.0 * GI), 6.0),
    ]);
    let charts = [StripChart::new("net", &["outgoing", "incoming"])
        .options(short())
        .diverging(true)];
    // Each side starts at 0, and the larger end is 12Gi. Each value and the
    // total take the 6 cells of `11.9Gi`.
    let forms = [
        "net ■outgoing    2Gi ■incoming    6Gi",
        "net ■outgoing ■incoming",
        "net    6Gi of 8Gi",
        "net    6Gi",
        "net",
    ];
    let seen = check_forms(&memory, &charts, "net", &forms);
    for form in forms {
        assert!(seen.contains(form), "No width drew {form:?}. {seen:#?}");
    }
}

#[test]
fn the_header_of_each_chart_of_the_panel_follows_the_rules_of_the_forms() {
    let mut list = vec![
        ("programs", unit_max("bytes", 64.0 * GI), 20.3),
        ("filecache", unit_max("bytes", 64.0 * GI), 9.1),
    ];
    list.extend(disk());
    let memory = flat(&list);
    let charts = [
        StripChart::new("ram", &["programs", "filecache"])
            .options(short())
            .stack_series(true),
        StripChart::new("disk", &["reads", "writes", "trims"]).options(short()),
    ];
    let forms_of_ram = [
        "ram ■filecache  9.1Gi ■programs 20.3Gi",
        "ram ■filecache ■programs",
        "ram 29.4Gi of 64Gi",
        "ram 29.4Gi",
        "ram",
    ];
    let forms_of_disk = FORMS_OF_DISK;
    for (title, forms) in [("ram", &forms_of_ram[..]), ("disk", &forms_of_disk[..])] {
        let seen = check_forms(&memory, &charts, title, forms);
        for form in forms {
            assert!(seen.contains(*form), "No width drew {form:?}. {seen:#?}");
        }
    }
}

#[test]
fn the_total_takes_the_number_format_of_the_chart() {
    let memory = flat(&[
        ("apps", unit_max("bytes", 64.0 * GI), 20.3),
        ("cache", unit_max("bytes", 64.0 * GI), 9.1),
    ]);
    let theme = Theme::default();
    let total = |options: PanelOptions<'static>| {
        let frames = &memory.frames;
        TimeSeriesPanel::new("ram", PanelData::Frames(frames), &theme)
            .options(options)
            .stack_series(true)
            .legend_total()
    };
    assert_eq!(total(short()), Some(total_of("29.4Gi", Some("64Gi"))));
    assert_eq!(
        total(PanelOptions::default()),
        Some(total_of("29.4GiB", Some("64GiB")))
    );
    // Two stated places let the range write `999.99Mi`, so the total takes 8
    // cells.
    assert_eq!(
        total(PanelOptions {
            decimals: Some(2),
            ..short()
        }),
        Some(total_of(" 29.40Gi", Some("64.00Gi")))
    );
    let si = PanelOptions {
        scale: Some(thunderbox_core::Scale::Si),
        ..short()
    };
    assert_eq!(total(si), Some(total_of("31.6G", Some("68.7G"))));
}

#[test]
fn a_stacked_chart_with_a_hole_in_the_newest_column_adds_the_newest_value_of_each_series() {
    let stamps: Vec<i64> = (0..3).map(|s| T - 2000 + s * 1000).collect();
    let apps = Frame::new(vec![
        Field::time("time", stamps.clone()),
        Field::f64("apps", vec![Some(20.3 * GI), Some(20.3 * GI), None]).with_config(unit("bytes")),
    ]);
    let cache = Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("cache", vec![Some(9.1 * GI); 3]).with_config(unit("bytes")),
    ]);
    let frames = [apps, cache];
    let theme = Theme::default();
    let chart = TimeSeriesPanel::new("ram", PanelData::Frames(&frames), &theme)
        .options(short())
        .stack_series(true);
    let names: Vec<(String, String)> = chart
        .legend_entries()
        .into_iter()
        .map(|entry| (entry.name, entry.value))
        .collect();
    // No column declares a top, so each value and the total take the 7 cells
    // of `999.9Gi`.
    assert_eq!(
        names,
        [
            ("cache".into(), "  9.1Gi".into()),
            ("apps".into(), " 20.3Gi".into())
        ]
    );
    assert_eq!(chart.legend_total(), Some(total_of(" 29.4Gi", None)));
}

#[test]
fn a_stacked_chart_adds_a_value_below_zero_as_zero() {
    let memory = flat(&[
        ("apps", unit("bytes"), 20.3),
        ("cache", unit("bytes"), -1.0),
    ]);
    let theme = Theme::default();
    let chart = TimeSeriesPanel::new("ram", PanelData::Frames(&memory.frames), &theme)
        .options(short())
        .stack_series(true);
    assert_eq!(chart.legend_total(), Some(total_of(" 20.3Gi", None)));
}

#[test]
fn a_chart_with_no_value_shows_the_title_alone() {
    let frames = [Frame::new(vec![
        Field::time("time", vec![T - 1000, T]),
        Field::f64("apps", vec![None, None]),
    ])];
    let theme = Theme::default();
    let chart = TimeSeriesPanel::new("ram", PanelData::Frames(&frames), &theme)
        .options(short())
        .stack_series(true);
    assert_eq!(chart.legend_total(), None);
    // A diverging chart with no series above the zero line has no total.
    let mut below = unit("bytes");
    below.below = Some(true);
    let memory = flat(&[("out", below, 2.0)]);
    let chart = TimeSeriesPanel::new("net", PanelData::Frames(&memory.frames), &theme)
        .options(short())
        .diverging(true);
    assert_eq!(chart.legend_total(), None);
    // A panel that keeps a chart with no value draws its title alone.
    let memory = Memory {
        frames: frames.to_vec(),
        targets: vec![Some("apps")],
    };
    let charts = [StripChart::new("ram", &["apps"]).options(short())];
    for width in 12..=60 {
        let buf = draw_with(&memory, &charts, width, 14, |panel| panel);
        let found = rows_of(&buf);
        assert!(
            found.iter().all(|row| !row.contains("Gi")),
            "No total stands with no value. {found:#?}"
        );
    }
}

#[test]
fn the_panel_gives_the_rows_that_remain_to_the_charts_by_weight() {
    let found = rows(14, &[3, 1, 1], 2);
    assert_eq!((found.plots, found.time), (vec![5, 2, 2], 2));
    assert_eq!(rows(14, &[1, 1, 1], 2).plots, [3, 3, 3]);
    assert_eq!(rows(15, &[1, 1, 1], 1).plots, [4, 4, 3]);
    assert_eq!(rows(20, &[1], 2).plots, [17]);
    assert_eq!(rows(14, &[3, 1, 1], 0).plots, [6, 3, 2]);
}

#[test]
fn the_panel_shows_the_first_charts_that_fit_with_the_axis_of_time() {
    assert_eq!(rows(5, &[3, 1, 1], 2).plots, [2]);
    assert_eq!(rows(9, &[1, 1, 1, 1], 1).plots, [1, 1, 1, 1]);
    assert_eq!(rows(8, &[1, 1, 1, 1], 1).plots, [2, 1, 1]);
    assert_eq!(rows(6, &[1, 1, 1], 2).plots, [1, 1]);
}

#[test]
fn the_axis_of_time_leaves_before_the_first_chart() {
    let three = rows(3, &[1, 1], 2);
    assert_eq!((three.plots, three.time), (vec![2], 0));
    let two = rows(2, &[1, 1], 1);
    assert_eq!((two.plots, two.time), (vec![1], 0));
    // One row holds the header of the first chart, and no plot.
    let one = rows(1, &[1, 1], 2);
    assert_eq!((one.plots, one.time), (vec![0], 0));
    assert_eq!(rows(0, &[1], 2).plots, Vec::<u16>::new());
    assert_eq!(rows(10, &[], 2).plots, Vec::<u16>::new());
}

/// Every row inside the border belongs to a header, a plot, or the axis of
/// time. Each chart that shows takes 1 row of plot at least, except the first
/// chart of a panel of one row, which shows its header alone.
#[test]
fn the_rows_of_the_charts_fill_the_area_at_each_height() {
    for weights in [&[1_u16][..], &[3, 1, 1], &[1, 2, 3, 4], &[9, 1]] {
        for time in [0, 1, 2] {
            for height in 1..=40_u16 {
                let found = rows(height, weights, time);
                let headers = found.plots.len() as u16;
                let sum: u16 = found.plots.iter().sum::<u16>() + headers + found.time;
                assert_eq!(sum, height, "{weights:?}, {time}, {height}: {found:?}");
                let least = u16::from(height > 1);
                assert!(found.plots.iter().all(|rows| *rows >= least), "{found:?}");
                let room = height.saturating_sub(found.time) / 2;
                assert_eq!(
                    found.plots.len(),
                    usize::from(room).clamp(1, weights.len()),
                    "{weights:?}, {time}, {height}: the panel shows each chart that fits"
                );
            }
        }
    }
}

#[test]
fn the_largest_remainder_takes_a_row_and_the_first_chart_wins_a_tie() {
    assert_eq!(share(&[3, 1, 1], 6), [4, 1, 1]);
    assert_eq!(share(&[1, 1, 1], 4), [2, 1, 1]);
    assert_eq!(share(&[1, 2], 2), [1, 1]);
    assert_eq!(share(&[1, 1], 0), [0, 0]);
}

#[test]
fn the_weights_place_each_header_row() {
    let rows = rows_of(&draw(&memory_charts(), 60, 16));
    // The plots hold 5, 2, and 2 rows, and the axis of time 2 rows.
    assert!(rows[1].contains("│ram "), "{rows:#?}");
    assert!(rows[7].contains("│swap ■swap"), "{rows:#?}");
    assert!(rows[10].contains("│swap in and out"), "{rows:#?}");
    assert!(rows[13].contains('└'), "{rows:#?}");
    assert!(rows[14].contains("-2m"), "{rows:#?}");
}

#[test]
fn a_note_on_the_bottom_border_counts_the_charts_that_do_not_fit() {
    let rows = rows_of(&draw(&memory_charts(), 60, 7));
    assert!(rows[6].ends_with("2 charts do not fit.╯"), "{rows:#?}");
    assert!(rows[1].contains("│ram "), "{rows:#?}");
    let narrow = rows_of(&draw(&memory_charts(), 20, 7));
    assert!(narrow[6].ends_with("+2╯"), "{narrow:#?}");
    let one = rows_of(&draw(&memory_charts(), 60, 9));
    assert!(one[8].ends_with("1 chart does not fit.╯"), "{one:#?}");
    let all = rows_of(&draw(&memory_charts(), 60, 16));
    assert!(all[15].ends_with("──╯"), "{all:#?}");
}

/// Checks each cell of the bottom row of a strip panel that drops charts.
///
/// A panel of the same width that drops no chart gives the border. The note
/// must stand at the right end of the inner width. It must take the symbol and
/// the muted colour of the note, over the style of the border. Every other cell
/// of the row must stay as the border draws it, and that includes the two
/// corners.
fn check_the_note_cells(width: u16, height: u16, note: &str) {
    let theme = Theme::default();
    let with_note = draw(&memory_charts(), width, height);
    let border = draw(&memory_charts(), width, 16);
    let length = u16::try_from(note.chars().count()).expect("The note is short.");
    let start = width - 1 - length;
    let mut note_chars = note.chars();
    for x in 0..width {
        let found = &with_note[(x, height - 1)];
        let base = &border[(x, 15)];
        if x >= start && x < start + length {
            let expected = note_chars.next().expect("The note holds this cell.");
            assert_eq!(found.symbol(), expected.to_string(), "The cell {x}.");
            assert_eq!(
                found.style(),
                base.style().patch(theme.muted),
                "The cell {x} takes the muted style over the border."
            );
        } else {
            assert_eq!(found.symbol(), base.symbol(), "The cell {x}.");
            assert_eq!(found.style(), base.style(), "The cell {x}.");
        }
    }
}

#[test]
fn the_note_of_the_charts_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style() {
    check_the_note_cells(60, 7, "2 charts do not fit.");
    check_the_note_cells(60, 9, "1 chart does not fit.");
}

#[test]
fn the_short_note_of_the_charts_stands_at_the_right_end_of_the_bottom_border_in_the_muted_style() {
    check_the_note_cells(20, 7, "+2");
}

#[test]
fn a_panel_of_one_row_inside_the_border_shows_the_header_of_the_first_chart() {
    let rows = rows_of(&draw(&three_widths(), 40, 3));
    assert!(rows[1].contains("│pressure ■share "), "{rows:#?}");
    assert!(
        !rows[1].contains("100%"),
        "The row holds no plot. {rows:#?}"
    );
    assert!(rows[2].ends_with("2 charts do not fit.╯"), "{rows:#?}");
    assert!(
        rows[2].starts_with("╰─────"),
        "No chart draws on the border. {rows:#?}"
    );
    let narrow = rows_of(&draw(&three_widths(), 14, 3));
    assert!(narrow[1].contains("pres"), "{narrow:#?}");
}

#[test]
fn a_panel_of_two_rows_inside_the_border_draws_one_header_and_one_row_of_plot() {
    let buf = draw(&three_widths(), 40, 4);
    let rows = rows_of(&buf);
    assert!(rows[1].contains("│pressure"), "{rows:#?}");
    assert!(rows[2].contains("100%│"), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains('└')), "{rows:#?}");
}

/// The default: a chart with no series keeps its rows, and it writes `no
/// data` in its plot. The line of its value axis stays in the column.
#[test]
fn a_chart_with_no_series_stays_and_writes_no_data() {
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("zswap", &["nothing"]),
        StripChart::new("swap", &["swap"]).options(short()),
    ];
    let buf = draw(&charts, 60, 16);
    let rows = rows_of(&buf);
    assert!(rows.iter().any(|row| row.contains("│zswap ")), "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("no data")), "{rows:#?}");
    assert_eq!(one_column(&buf, "a chart with no series"), 8);
}

#[test]
fn a_last_chart_with_no_series_still_draws_the_axis_of_time() {
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("zswap", &["nothing"]),
    ];
    let buf = draw(&charts, 60, 16);
    let rows = rows_of(&buf);
    assert!(rows[13].contains('└'), "{rows:#?}");
    assert!(
        rows[14].contains("-2m") && rows[14].contains("now"),
        "{rows:#?}"
    );
    assert_eq!(one_column(&buf, "a last chart with no series"), 5);
}

#[test]
fn a_chart_with_no_series_leaves_when_the_panel_states_so() {
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("zswap", &["nothing"]),
        StripChart::new("swap", &["swap"]).options(short()),
    ];
    let buf = draw_with(&Memory::new(), &charts, 60, 16, |panel| {
        panel.empty_chart(EmptyChart::Leaves)
    });
    let rows = rows_of(&buf);
    assert!(!rows.iter().any(|row| row.contains("zswap")), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains("no data")), "{rows:#?}");
    // Two charts share 14 rows: 2 headers, 2 rows of the axis of time, and
    // plots of 5 rows each.
    assert!(
        rows[1].contains("│pressure") && rows[7].contains("│swap"),
        "{rows:#?}"
    );
    assert!(
        rows[15].ends_with("──╯"),
        "The note counts no chart that leaves. {rows:#?}"
    );
    let short = rows_of(&draw_with(&Memory::new(), &charts, 60, 7, |panel| {
        panel.empty_chart(EmptyChart::Leaves)
    }));
    assert!(short[6].ends_with("1 chart does not fit.╯"), "{short:#?}");
}

#[test]
fn a_panel_in_which_no_chart_holds_a_series_writes_no_data() {
    let charts = [
        StripChart::new("a", &["nothing"]),
        StripChart::new("b", &["none"]),
    ];
    for empty in [EmptyChart::Stays, EmptyChart::Leaves] {
        let rows = rows_of(&draw_with(&Memory::new(), &charts, 40, 9, |panel| {
            panel.empty_chart(empty)
        }));
        assert_eq!(
            rows[4].trim_matches(['│', ' ']),
            "no data",
            "{empty:?} {rows:#?}"
        );
        assert!(!rows.iter().any(|row| row.contains('└')), "{rows:#?}");
    }
}

#[test]
fn a_panel_writes_the_state_of_its_data_source() {
    let theme = Theme::default();
    let charts = three_widths();
    for (data, text) in [
        (PanelData::Loading, crate::LOADING),
        (
            PanelData::Error("The source is down."),
            "The source is down.",
        ),
    ] {
        let area = Rect::new(0, 0, 40, 9);
        let mut buf = Buffer::empty(area);
        StripPanel::new("memory", data, &theme)
            .charts(&charts)
            .render(area, &mut buf);
        assert!(rows_of(&buf)[4].contains(text), "{text}");
    }
}

/// The panel finds the frames of each chart by the names of the targets, and
/// it keeps the order of the list of the chart.
#[test]
fn a_chart_draws_its_targets_in_the_order_of_its_list() {
    let charts = [StripChart::new("ram", &["cache", "used"]).options(short())];
    let rows = rows_of(&draw(&charts, 60, 10));
    assert!(
        rows[1].contains("│ram ■cache ") && rows[1].contains(" ■used "),
        "{rows:#?}"
    );
}

#[test]
fn a_frame_with_no_name_of_a_target_belongs_to_no_chart() {
    let memory = Memory::new();
    let theme = Theme::default();
    let charts = [StripChart::new("pressure", &["share"])];
    let area = Rect::new(0, 0, 40, 9);
    let mut buf = Buffer::empty(area);
    StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
        .charts(&charts)
        .targets(&memory.targets[..3])
        .window(window_at(T))
        .render(area, &mut buf);
    assert!(rows_of(&buf)[4].contains("no data"));
}

#[test]
fn every_chart_draws_with_the_marker_of_the_panel() {
    let buf = draw_with(&Memory::new(), &three_widths(), 60, 16, |panel| {
        panel.marker(Marker::Block)
    });
    let rows = rows_of(&buf);
    for (y, title) in [(1, "pressure"), (5, "swap"), (9, "swap in and out")] {
        assert!(rows[y].contains(title), "{rows:#?}");
        assert!(
            rows[y + 1..y + 4].iter().any(|row| row.contains('█')),
            "{title}: {rows:#?}"
        );
    }
    assert!(
        !rows
            .iter()
            .any(|row| row.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)))
    );
}

#[test]
fn a_chart_of_one_series_takes_its_gradient() {
    let gradient = Gradient::default();
    let charts = [
        StripChart::new("pressure", &["share"]).options(PanelOptions {
            gradient: Some(&gradient),
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        }),
        StripChart::new("swap", &["swap"]).options(short()),
    ];
    let buf = draw(&charts, 60, 16);
    let theme = Theme::default();
    let colours: std::collections::BTreeSet<String> = (2..7)
        .flat_map(|y| (9..59).map(move |x| (x, y)))
        .filter(|&(x, y)| buf[(x, y)].symbol() != " ")
        .map(|(x, y)| format!("{:?}", buf[(x, y)].fg))
        .collect();
    let _ = &theme;
    assert!(
        colours.len() >= 2,
        "The gradient colours the plot by the height of each row. {colours:?}"
    );
}

#[test]
fn a_chart_of_four_rows_gives_the_fourth_row_to_the_hottest_colour_of_its_gradient() {
    // ADR 0216 in docs/contributor/adr states the rule. The share stays at 100
    // percent, so the fill reaches each row of the plot.
    let memory = Memory {
        frames: vec![series("share", unit_max("percent", 100.0), |_| 100.0)],
        targets: vec![Some("share")],
    };
    let gradient = Gradient::default();
    let charts = [
        StripChart::new("pressure", &["share"]).options(PanelOptions {
            gradient: Some(&gradient),
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        }),
    ];
    let rows = (6..16)
        .map(|h| {
            let buf = draw_with(&memory, &charts, 60, h, |panel| panel);
            (0..h)
                .map(|y| &buf[(50, y)])
                .filter(|cell| {
                    let symbol = cell.symbol().chars().next().unwrap_or(' ');
                    ('\u{2801}'..='\u{28ff}').contains(&symbol)
                })
                .map(|cell| cell.fg)
                .collect::<Vec<Color>>()
        })
        .find(|rows| rows.len() == 4)
        .expect("One height of the panel must give the chart 4 rows.");
    assert_eq!(rows, [Color::Red, Color::Red, Color::Yellow, Color::Green]);
}

#[test]
fn the_border_takes_the_colour_of_the_selection() {
    let memory = Memory::new();
    let theme = Theme::default();
    let charts = three_widths();
    let area = Rect::new(0, 0, 40, 9);
    let mut buf = Buffer::empty(area);
    StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
        .charts(&charts)
        .targets(&memory.targets)
        .focused(true)
        .render(area, &mut buf);
    assert_eq!(buf[(0, 0)].fg, theme.border_focused.fg.unwrap_or_default());
}

/// Returns the one column of cells of each plot that holds a dot.
///
/// Each chart of [`spikes`] holds one point. The point draws in one column of
/// cells, from the bottom of the plot to its value.
fn spike_columns(buf: &Buffer, plots: &[std::ops::Range<u16>]) -> Vec<u16> {
    plots
        .iter()
        .map(|rows| {
            let columns: Vec<u16> = (11..buf.area.width - 1)
                .filter(|&x| rows.clone().any(|y| buf[(x, y)].symbol() != " "))
                .collect();
            assert_eq!(
                columns.len(),
                1,
                "One point draws in one column. {columns:?}"
            );
            columns[0]
        })
        .collect()
}

/// Returns one frame of one series that holds one point alone, at the second
/// `at` of the window that ends at [`T`].
fn point(name: &str, config: FieldConfig, at: i64, value: f64) -> Frame {
    let seconds: Vec<i64> = (0..=SPAN / 1000).collect();
    let stamps = seconds.iter().map(|s| T - SPAN + s * 1000).collect();
    let values = seconds
        .iter()
        .map(|s| (*s == at).then_some(value))
        .collect();
    Frame::new(vec![
        Field::time("time", stamps),
        Field::f64(name, values).with_config(config),
    ])
}

/// Returns three charts of three units, and their frames. Each series holds
/// one point, at the second `at` of the window that ends at [`T`].
fn spikes(at: i64) -> (Vec<Frame>, Vec<StripChart<'static>>) {
    let frames = vec![
        point("share", unit("percent"), at, 90.0),
        point("swap", unit("bytes"), at, 3.0 * GI),
        point("in", unit("bytes/s"), at, 1200.0),
    ];
    let charts = vec![
        StripChart::new("pressure", &["share"]),
        StripChart::new("swap", &["swap"]).options(short()),
        StripChart::new("io", &["in"]).options(short()),
    ];
    (frames, charts)
}

/// Draws the three charts of [`spikes`] at 60 by 16 cells, with the window
/// that ends at `end`.
fn draw_spikes(at: i64, end: i64) -> Buffer {
    let (frames, charts) = spikes(at);
    let theme = Theme::default();
    let targets = [Some("share"), Some("swap"), Some("in")];
    let area = Rect::new(0, 0, 60, 16);
    let mut buf = Buffer::empty(area);
    StripPanel::new("strip", PanelData::Frames(&frames), &theme)
        .charts(&charts)
        .targets(&targets)
        .window(window_at(end))
        .render(area, &mut buf);
    buf
}

/// The plots of three charts of weight 1 on 60 by 16 cells: 3, 3, and 2 rows.
const PLOTS: [std::ops::Range<u16>; 3] = [2..5, 6..9, 10..13];

/// Each chart has the same window and the same width of plot. One moment then
/// stands in the same column of every chart (ADR 0113 in
/// `docs/contributor/adr`).
#[test]
fn one_moment_stands_in_the_same_column_of_every_chart() {
    for at in [20, 61, 100] {
        let buf = draw_spikes(at, T);
        let columns = spike_columns(&buf, &PLOTS);
        assert!(
            columns.iter().all(|x| *x == columns[0]),
            "The spike at {at} s stands in {columns:?}.\n{}",
            rows_of(&buf).join("\n")
        );
    }
}

/// A window that moves by the width of one cell moves the spike of every
/// chart one cell to the left. The plot holds 48 cells of 2 columns of dots,
/// so one step of the grid of time is 1,250 milliseconds.
#[test]
fn a_window_that_moves_by_one_cell_moves_every_chart_by_one_cell() {
    let before = spike_columns(&draw_spikes(61, T), &PLOTS);
    let after = spike_columns(&draw_spikes(61, T + 2500), &PLOTS);
    assert_eq!(after, before.iter().map(|x| x - 1).collect::<Vec<_>>());
}

/// Draws the first two charts of [`spikes`] at 60 by 12 cells, with the window
/// that ends at `end`. The chart `pressure` stacks its series, and the chart
/// `swap` does not.
fn draw_a_stack_and_a_line(at: i64, end: i64, marker: Marker, step: StepWidth) -> Buffer {
    let (frames, mut charts) = spikes(at);
    charts.truncate(2);
    charts[0] = StripChart::new("pressure", &["share"]).stack_series(true);
    let theme = Theme::default();
    let targets = [Some("share"), Some("swap")];
    let area = Rect::new(0, 0, 60, 12);
    let mut buf = Buffer::empty(area);
    StripPanel::new("strip", PanelData::Frames(&frames[..2]), &theme)
        .charts(&charts)
        .targets(&targets)
        .marker(marker)
        .step(step)
        .window(window_at(end))
        .render(area, &mut buf);
    buf
}

/// The plot of the chart that stacks and the plot of the chart that does not,
/// in the buffer of [`draw_a_stack_and_a_line`].
const STACK_AND_LINE: [std::ops::Range<u16>; 2] = [2..5, 6..9];

fn holds_braille(symbol: &str) -> bool {
    symbol
        .chars()
        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
}

/// A strip panel gives one marker to its charts. The chart that stacks draws
/// with braille in place of a line marker, and the other chart keeps the line
/// (ADR 0210 in `docs/contributor/adr`).
#[test]
fn a_line_marker_reaches_each_chart_of_a_strip_that_does_not_stack() {
    let charts = memory_charts();
    let draw = |marker: Marker| {
        draw_with(&Memory::new(), &charts, 60, 20, |panel| {
            panel.marker(marker)
        })
    };
    let braille = draw(Marker::Braille);
    let text = rows_of(&braille);
    let row = |title: &str| {
        text.iter()
            .position(|row| row.contains(&format!("│{title}")))
            .expect("The panel must draw each header row.") as u16
    };
    let (ram, swap, io) = (row("ram"), row("swap"), row("swap in and out"));
    for (marker, line) in [(Marker::Line, "─"), (Marker::HeavyLine, "━")] {
        let buf = draw(marker);
        for y in (0..swap).chain(17..20) {
            for x in 0..60 {
                assert_eq!(buf[(x, y)], braille[(x, y)], "{marker:?}, cell ({x}, {y})");
            }
        }
        assert!((ram + 1..swap).any(|y| (12..59).any(|x| holds_braille(buf[(x, y)].symbol()))));
        for rows in [swap + 1..io, io + 1..17] {
            let cells: Vec<&str> = rows
                .flat_map(|y| (12..59).map(move |x| (x, y)))
                .map(|at| buf[at].symbol())
                .collect();
            assert!(cells.contains(&line), "{marker:?}: {:#?}", rows_of(&buf));
            assert!(!cells.iter().any(|symbol| holds_braille(symbol)));
        }
    }
}

/// The charts of a strip share one axis of time, so they share one grid of
/// time (ADR 0170 in `docs/contributor/adr`). A cell of braille holds 2 columns
/// of dots, and a cell of a line holds 1. A round step of the one cell is not
/// always two round steps of the other. The line therefore takes the grid of
/// the stack (ADR 0210).
#[test]
fn a_stack_and_a_line_put_one_moment_in_the_same_cell_and_share_the_time_labels() {
    for step in [StepWidth::Exact, StepWidth::Round] {
        let mut seen = 0;
        let inside = (0..=120).zip([0, 700, 1300, 2900].into_iter().cycle());
        // Each of these points lies near the start of the plot, and some of
        // them lie one column of dots before it.
        let at_the_start = (0..8).flat_map(|at| (0..30).map(move |k| (at, k * 100)));
        for (at, late) in inside.chain(at_the_start) {
            let end = T + late;
            let buf = draw_a_stack_and_a_line(at, end, Marker::HeavyLine, step);
            let columns = STACK_AND_LINE.map(|rows| {
                (11..59)
                    .filter(|&x| rows.clone().any(|y| buf[(x, y)].symbol() != " "))
                    .collect::<Vec<u16>>()
            });
            assert_eq!(
                columns[0],
                columns[1],
                "{step:?}, second {at}, {late} ms late\n{}",
                rows_of(&buf).join("\n")
            );
            seen += columns[0].len();
            let braille = draw_a_stack_and_a_line(at, end, Marker::Braille, step);
            assert_eq!(rows_of(&buf)[9..], rows_of(&braille)[9..], "{step:?}");
        }
        assert!(seen > 100, "The plots must hold the points. {seen}");
    }
}

/// A line keeps its characters while the window moves, also on the grid of
/// time of a stack (ADR 0113 and ADR 0210 in `docs/contributor/adr`).
#[test]
fn a_line_beside_a_stack_changes_no_column_but_the_oldest_and_the_newest() {
    // A stack of one series shares no cell, so it does not ask for a move by
    // whole cells. The line needs that move.
    let charts = [
        StripChart::new("ram", &["used"]).stack_series(true),
        StripChart::new("swap", &["swap"]),
    ];
    let targets = [Some("used"), Some("swap")];
    let theme = Theme::default();
    let area = Rect::new(0, 0, 80, 16);
    for step in [StepWidth::Exact, StepWidth::Round] {
        let mut before: Option<Vec<String>> = None;
        let mut moves = 0;
        for k in 0..30 {
            let ms = k * 1000;
            let frames = [
                long_series("used", unit("bytes"), k),
                long_series("swap", unit("bytes"), k),
            ];
            let mut buf = Buffer::empty(area);
            StripPanel::new("memory", PanelData::Frames(&frames), &theme)
                .charts(&charts)
                .targets(&targets)
                .marker(Marker::Line)
                .step(step)
                .window(window_at(T + ms))
                .render(area, &mut buf);
            // The rows between the second header row and the axis of time.
            let first = rows_of(&buf)
                .iter()
                .position(|row| row.contains("swap"))
                .expect("The panel must draw the chart swap.") as u16
                + 1;
            let now: Vec<String> = (11..79)
                .map(|x| (first..13).map(|y| buf[(x, y)].symbol()).collect())
                .collect();
            assert!(now.concat().contains('╭') && !holds_braille(&now.concat()));
            if let Some(before) = &before {
                let (changed, shift) = (0..=3)
                    .map(|shift| {
                        let count = (shift + 1..now.len() - 1)
                            .filter(|&x| before[x] != now[x - shift])
                            .count();
                        (count, shift)
                    })
                    .min()
                    .expect("The list of shifts holds four numbers.");
                assert_eq!(
                    changed,
                    0,
                    "{step:?}, frame {k}\n{}",
                    rows_of(&buf).join("\n")
                );
                moves += shift;
            }
            before = Some(now);
        }
        assert!(moves > 5, "The chart must move. {moves}");
    }
}

/// A line in a plot of one row shows each value by its colour alone. The colour
/// and the line then read one grid of time. Each cell thus takes the colour that
/// it takes with braille (ADR 0158 and ADR 0210 in `docs/contributor/adr`).
#[test]
fn a_line_of_one_row_beside_a_stack_takes_the_colours_of_the_braille_chart() {
    let gradient = Gradient::default();
    let charts = [
        StripChart::new("swap", &["swap"]).stack_series(true),
        StripChart::new("pressure", &["share"]).options(PanelOptions {
            gradient: Some(&gradient),
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        }),
    ];
    // Each series is high for 7 seconds and then low for 7 seconds.
    let frames_until = |end: i64| -> Vec<Frame> {
        let seconds: Vec<i64> = (0..=(end - T + SPAN) / 1000).collect();
        [("swap", "bytes"), ("share", "percent")]
            .into_iter()
            .map(|(name, of)| {
                let stamps = seconds.iter().map(|s| T - SPAN + s * 1000).collect();
                let values = seconds
                    .iter()
                    .map(|s| Some(if s % 14 < 7 { 90.0 } else { 20.0 }))
                    .collect();
                Frame::new(vec![
                    Field::time("time", stamps),
                    Field::f64(name, values).with_config(unit(of)),
                ])
            })
            .collect()
    };
    let theme = Theme::default();
    let targets = [Some("swap"), Some("share")];
    let area = Rect::new(0, 0, 44, 8);
    let draw = |marker: Marker, end: i64| {
        let frames = frames_until(end);
        let mut buf = Buffer::empty(area);
        StripPanel::new("strip", PanelData::Frames(&frames), &theme)
            .charts(&charts)
            .targets(&targets)
            .marker(marker)
            .window(window_at(end))
            .render(area, &mut buf);
        buf
    };
    let colours = |buf: &Buffer| -> Vec<Color> { (1..43).map(|x| buf[(x, 4)].fg).collect() };
    // In some of these windows, a point lies one column of dots before the plot.
    for late in (0..60_000).step_by(1000) {
        let line = draw(Marker::Line, T + late);
        let braille = draw(Marker::Braille, T + late);
        assert!(
            rows_of(&line)[4].contains("──────────"),
            "{:#?}",
            rows_of(&line)
        );
        assert_eq!(colours(&line), colours(&braille), "{late} ms late");
        let mut kinds = colours(&line);
        kinds.dedup();
        assert!(kinds.len() > 10, "The colours must differ. {kinds:?}");
    }
}

/// The panel draws only inside its area, and it panics at no size.
#[test]
fn the_panel_draws_inside_its_area_at_every_size() {
    let memory = Memory::new();
    let charts = memory_charts();
    let theme = Theme::default();
    let forms = [ChartAxis::Full, ChartAxis::InsideRight, ChartAxis::Inside];
    let places = [
        TimeLabelPlace::Below,
        TimeLabelPlace::InTheLine,
        TimeLabelPlace::Hidden,
        TimeLabelPlace::Inside,
    ];
    for w in 0..=120_u16 {
        for h in 0..=20_u16 {
            let form = forms[usize::from(w % 3)];
            let place = places[usize::from((h + w) % 4)];
            let mut buf = Buffer::empty(Rect::new(0, 0, w + 4, h + 4));
            for y in 0..h + 4 {
                for x in 0..w + 4 {
                    buf[(x, y)].set_symbol("x");
                }
            }
            let area = Rect::new(2, 2, w, h);
            StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
                .charts(&charts)
                .targets(&memory.targets)
                .window(window_at(T))
                .axis(form)
                .time_label_place(place)
                .render(area, &mut buf);
            for y in 0..h + 4 {
                for x in 0..w + 4 {
                    if !area.contains(Position::new(x, y)) {
                        assert_eq!(buf[(x, y)].symbol(), "x", "{w} by {h}: ({x}, {y})");
                    }
                }
            }
        }
    }
}

/// A chart of the dashboard file takes each field that it leaves out from
/// the panel.
#[test]
fn a_chart_of_the_file_takes_the_fields_of_the_panel() {
    let text = r#"
title = "board"
[[panel]]
title = "memory"
kind = "strip"
short = true
unit = "bytes"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
name = "used"
source = "machine"
expr = "memory.bytes"
[[panel.target]]
name = "out"
source = "machine"
expr = "swap.out"
below = true
[[panel.chart]]
title = "ram"
targets = ["used"]
stack_series = true
weight = 3
max = 16
[[panel.chart]]
title = "swap"
targets = ["out"]
unit = "bytes/s"
"#;
    let dashboard = Dashboard::from_toml(text).unwrap();
    let panel = &dashboard.panels[0];
    let ram = StripChart::from_chart(&panel.charts[0], panel);
    assert_eq!(
        ram,
        StripChart::new("ram", &["used"])
            .weight(3)
            .stack_series(true)
            .options(PanelOptions {
                unit: Some("bytes"),
                short: Some(true),
                max: Some(16.0),
                ..PanelOptions::default()
            })
    );
    let swap = StripChart::from_chart(&panel.charts[1], panel);
    assert_eq!(
        swap,
        StripChart::new("swap", &["out"])
            .diverging(true)
            .options(PanelOptions {
                unit: Some("bytes/s"),
                short: Some(true),
                ..PanelOptions::default()
            })
    );
}

/// A chart of the file takes the field `max_percentile` of the panel when it
/// states none (ADR 0157 in `docs/contributor/adr`).
#[test]
fn a_chart_of_the_file_takes_the_max_percentile_of_the_panel() {
    let text = r#"
title = "board"
[[panel]]
title = "network"
kind = "strip"
max_percentile = 90
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
name = "rx"
source = "machine"
expr = "network.rx"
[[panel.target]]
name = "tx"
source = "machine"
expr = "network.tx"
[[panel.chart]]
title = "in"
targets = ["rx"]
[[panel.chart]]
title = "out"
targets = ["tx"]
max_percentile = 75
"#;
    let dashboard = Dashboard::from_toml(text).unwrap();
    let panel = &dashboard.panels[0];
    assert_eq!(
        StripChart::from_chart(&panel.charts[0], panel),
        StripChart::new("in", &["rx"]).max_percentile(Some(90.0))
    );
    assert_eq!(
        StripChart::from_chart(&panel.charts[1], panel),
        StripChart::new("out", &["tx"]).max_percentile(Some(75.0))
    );
}

/// A chart of a strip that states a percentile takes the round number above
/// that percentile as the top of its axis. It marks the column of a value
/// above the top. ADR 0157 in `docs/contributor/adr` states the rules.
#[test]
fn a_chart_of_a_strip_takes_the_top_of_its_percentile_and_marks_a_spike() {
    let theme = Theme::default();
    let frames = vec![series("load", unit("percent"), |s| {
        if s == 60 { 100.0 } else { 5.0 + (s % 4) as f64 }
    })];
    let targets = [Some("load")];
    let draw = |percentile: Option<f64>| {
        let charts = [StripChart::new("load", &["load"]).max_percentile(percentile)];
        let area = Rect::new(0, 0, 60, 12);
        let mut buf = Buffer::empty(area);
        StripPanel::new("load", PanelData::Frames(&frames), &theme)
            .charts(&charts)
            .targets(&targets)
            .window(window_at(T))
            .render(area, &mut buf);
        buf
    };
    let marks = |buf: &Buffer| {
        (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .filter(|&at| buf[at].fg == theme.clipped)
            .count()
    };
    let buf = draw(Some(90.0));
    let rows = rows_of(&buf);
    assert!(rows.iter().any(|row| row.contains("10%│")), "{rows:#?}");
    assert_eq!(marks(&buf), 1, "{rows:#?}");
    let buf = draw(None);
    let rows = rows_of(&buf);
    assert!(rows.iter().any(|row| row.contains("100%│")), "{rows:#?}");
    assert_eq!(marks(&buf), 0, "{rows:#?}");
}

/// A chart of a strip that has state keeps the end of its axis from one frame
/// to the next. Each chart keeps an end of its own. A chart with no state
/// keeps the round end. ADR 0167 in `docs/contributor/adr` states the rules.
#[test]
fn a_chart_of_a_strip_keeps_its_own_end_from_one_frame_to_the_next() {
    let theme = Theme::default();
    // The percentile 90 of the 121 values is `level`: the value at second 0
    // is 0, the value at second 60 is 100, and each other value is `level`.
    let draw = |level: f64, kept: &[Option<KeptEnds>]| {
        let values = move |s: i64| match s {
            0 => 0.0,
            60 => 100.0,
            _ => level,
        };
        let frames = vec![
            series("load", unit("percent"), values),
            series("heat", unit("percent"), values),
        ];
        let targets = [Some("load"), Some("heat")];
        let charts = [
            StripChart::new("load", &["load"])
                .max_percentile(Some(90.0))
                .kept_ends(kept[0]),
            StripChart::new("heat", &["heat"]).kept_ends(kept[1]),
        ];
        let area = Rect::new(0, 0, 60, 16);
        let mut buf = Buffer::empty(area);
        let panel = StripPanel::new("strip", PanelData::Frames(&frames), &theme)
            .charts(&charts)
            .targets(&targets)
            .window(window_at(T));
        (&panel).render(area, &mut buf);
        (panel.ends_to_keep(), rows_of(&buf))
    };
    let sixty = Some(KeptEnds {
        upper: Some(60.0),
        lower: None,
    });
    let (kept, rows) = draw(50.0, &[Some(KeptEnds::default()); 2]);
    assert_eq!(kept, [sixty, Some(KeptEnds::default())], "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("60%│")), "{rows:#?}");
    // 40 lies inside the band of the end 60, so the chart keeps 60. The first
    // rule gives 48, and the round end gives 50.
    let (kept, rows) = draw(40.0, &kept);
    assert_eq!(kept, [sixty, Some(KeptEnds::default())], "{rows:#?}");
    assert!(rows.iter().any(|row| row.contains("60%│")), "{rows:#?}");
    // A chart with no state keeps the round end of ADR 0157.
    let (kept, rows) = draw(40.0, &[None, None]);
    assert_eq!(kept, [None, None]);
    assert!(rows.iter().any(|row| row.contains("50%│")), "{rows:#?}");
}

#[test]
fn a_weight_of_0_counts_as_1() {
    assert_eq!(
        StripChart::new("a", &["x"]).weight(0),
        StripChart::new("a", &["x"]).weight(1)
    );
}

/// Prints the panel of three charts of three widths at 60 by 16 cells and at
/// 36 by 7 cells. The final report of the change quotes this text.
#[test]
fn the_text_of_a_strip_of_three_charts_shows_one_column_for_the_value_axes() {
    for (w, h) in [(60, 16), (36, 7), (36, 14)] {
        let buf = draw(&three_widths(), w, h);
        println!("{w} by {h}:\n{}\n", rows_of(&buf).join("\n"));
        assert_eq!(
            one_column(&buf, &format!("{w} by {h}")),
            1 + three_widths_in(h).min((w - 2) / 3)
        );
    }
}

/// Each chart of the panel is a time series panel with no border and no
/// legend. It takes the settings of the panel: the marker, the step, the side
/// of the labels, the kind of the time labels, and the window. It takes the
/// settings of its chart: the options, the stack, and the zero line.
#[test]
fn each_chart_draws_the_cells_of_a_time_series_panel_with_the_same_settings() {
    let memory = Memory::new();
    let theme = Theme::default();
    let charts = [
        StripChart::new("ram", &["used", "cache"])
            .options(short())
            .stack_series(true)
            .weight(3),
        StripChart::new("swap", &["swap"]).options(short()),
        // The target `out` holds no frame here. The chart still diverges,
        // because the chart states it.
        StripChart::new("in alone", &["in"])
            .options(short())
            .diverging(true),
    ];
    let frames_of = |names: &[&str]| -> Vec<Frame> {
        names
            .iter()
            .flat_map(|name| {
                memory
                    .targets
                    .iter()
                    .position(|target| *target == Some(*name))
                    .map(|index| memory.frames[index].clone())
            })
            .collect()
    };
    let (w, h) = (60, 20);
    let buf = draw_with(&memory, &charts, w, h, |panel| {
        panel
            .marker(Marker::HalfBlock)
            .step(StepWidth::Round)
            .value_labels(LabelAlign::Left)
            .time_labels(TimeLabels::Clock)
    });
    let found = rows(h - 2, &[3, 1, 1], 2);
    let mut y = 1;
    let parts = [
        (frames_of(&["used", "cache"]), true, false),
        (frames_of(&["swap"]), false, false),
        (frames_of(&["in"]), false, true),
    ];
    for (k, ((frames, stack, diverging), plot)) in parts.iter().zip(&found.plots).enumerate() {
        let last = k == 2;
        y += 1;
        let area = Rect::new(1, y, w - 2, plot + if last { found.time } else { 0 });
        let mut alone = Buffer::empty(Rect::new(0, 0, w, h));
        TimeSeriesPanel::new("chart", PanelData::Frames(frames), &theme)
            .border(false)
            .show_legend(false)
            .marker(Marker::HalfBlock)
            .options(short())
            .stack_series(*stack)
            .diverging(*diverging)
            .value_labels(LabelAlign::Left)
            .time_labels(TimeLabels::Clock)
            .step(StepWidth::Round)
            .window(window_at(T))
            .label_width(9)
            .time_axis(last)
            .render(area, &mut alone);
        for row in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                assert_eq!(
                    buf[(x, row)],
                    alone[(x, row)],
                    "chart {k}: the cell ({x}, {row})"
                );
            }
        }
        y += area.height;
    }
}

/// A chart of the panel draws no legend box. The header row names each
/// series in place of a legend.
#[test]
fn no_chart_of_the_panel_draws_a_legend() {
    let rows = rows_of(&draw(&memory_charts(), 110, 40));
    assert!(
        !rows.iter().any(|row| row.contains('┌')),
        "No chart draws the box of a legend. {rows:#?}"
    );
}

/// The panel writes each cell of a header row inside the border. A buffer
/// that held text before the draw then keeps none of it in that row.
#[test]
fn a_header_row_writes_each_cell_inside_the_border() {
    let memory = Memory::new();
    let theme = Theme::default();
    let charts = three_widths();
    let area = Rect::new(0, 0, 60, 16);
    let mut buf = Buffer::empty(area);
    for y in 0..16 {
        for x in 0..60 {
            buf[(x, y)].set_symbol("x");
        }
    }
    StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
        .charts(&charts)
        .targets(&memory.targets)
        .window(window_at(T))
        .render(area, &mut buf);
    let rows = rows_of(&buf);
    for y in [1, 5, 9] {
        assert!(!rows[y].contains('x'), "{:?}", rows[y]);
        assert!(
            rows[y].starts_with(&format!("│{}│", " ".repeat(9))),
            "{:?}",
            rows[y]
        );
    }
}

/// ratatui draws the line of a value axis only when a column of the plot
/// stays to its right. A header row holds the line where the charts hold it,
/// and no line where they hold none.
#[test]
fn a_header_row_holds_the_line_of_the_value_axis_where_the_charts_hold_it() {
    for w in 3..=12 {
        let buf = draw(&three_widths(), w, 12);
        let rows: std::collections::BTreeSet<u16> =
            axis_cells(&buf).iter().map(|(_, y)| *y).collect();
        // The rows 1 to 9 hold the headers, the plots, and the line of the
        // axis of time. Row 10 holds the time labels.
        let all: std::collections::BTreeSet<u16> = (1..10).collect();
        assert!(
            rows.is_empty() || all.is_subset(&rows),
            "{w}: {rows:?}\n{}",
            rows_of(&buf).join("\n")
        );
    }
}

/// The header writes the newest value of each series, and not an older one.
#[test]
fn the_header_writes_the_newest_value_of_each_series() {
    let frames = vec![series("share", unit_max("percent", 100.0), |s| {
        s as f64 / 2.0
    })];
    let theme = Theme::default();
    let targets = [Some("share")];
    let charts = [StripChart::new("rise", &["share"])];
    let area = Rect::new(0, 0, 40, 9);
    let mut buf = Buffer::empty(area);
    StripPanel::new("strip", PanelData::Frames(&frames), &theme)
        .charts(&charts)
        .targets(&targets)
        .window(window_at(T))
        .render(area, &mut buf);
    let rows = rows_of(&buf);
    // The column declares no smallest value, so the value takes the 4 cells
    // of `100%`, the widest text of a share.
    assert!(rows[1].contains("rise ■share  60%"), "{rows:#?}");
}

/// The time labels in the line take 1 row, so the plots take the other row.
#[test]
fn the_time_labels_in_the_line_give_one_more_row_to_the_plots() {
    let rows = rows_of(&draw_with(
        &Memory::new(),
        &three_widths(),
        60,
        16,
        |panel| panel.time_label_place(TimeLabelPlace::InTheLine),
    ));
    // 14 rows inside the border: 3 headers, 1 line, and plots of 4, 3, and 3
    // rows.
    assert!(rows[1].contains("│pressure"), "{rows:#?}");
    assert!(rows[6].contains("│swap ■swap"), "{rows:#?}");
    assert!(rows[10].contains("│swap in and out"), "{rows:#?}");
}

/// The axis of time under the last chart writes the clock labels of a held
/// window on the clock of the panel (ADR 0137 in `docs/contributor/adr`).
#[test]
fn the_clock_labels_of_the_axis_of_time_take_the_clock_of_the_panel() {
    let memory = Memory::new();
    let charts = three_widths();
    let zone = crate::FixedZone::new(3600);
    let held = TimeWindow {
        from: T - SPAN,
        to: T,
        now: T + 3_600_000,
    };
    let text = |clock: ClockZone<'_>| {
        let theme = Theme::default();
        let area = Rect::new(0, 0, 60, 16);
        let mut buf = Buffer::empty(area);
        StripPanel::new("memory", PanelData::Frames(&memory.frames), &theme)
            .charts(&charts)
            .targets(&memory.targets)
            .window(held)
            .time_labels(TimeLabels::Clock)
            .clock(clock)
            .render(area, &mut buf);
        rows_of(&buf)[14].clone()
    };
    let utc = crate::format_time(T - SPAN);
    let local = ClockZone::Local(&zone).time(T - SPAN);
    assert_ne!(utc, local);
    assert!(
        text(ClockZone::Utc).contains(&utc),
        "{}",
        text(ClockZone::Utc)
    );
    assert!(
        text(ClockZone::Local(&zone)).contains(&local),
        "{}",
        text(ClockZone::Local(&zone))
    );
}

/// Returns the frames of three charts of three planned widths.
///
/// - `share` declares 0 and 100, so its chart plans the 4 cells of `100%`.
/// - `swap` declares 0 and 4 gibibytes, so its chart plans the 3 cells of
///   `4Gi` in the short form.
/// - `rate` declares no end, so its chart plans the 9 cells of `999.9Mi/s`,
///   the widest label of the short form of a rate.
fn planned() -> Memory {
    let declared = |name: &str, max: f64| FieldConfig {
        min: Some(0.0),
        ..unit_max(name, max)
    };
    Memory {
        frames: vec![
            series("share", declared("percent", 100.0), |s| {
                10.0 + (s % 50) as f64
            }),
            series("swap", declared("bytes", 4.0 * GI), |_| 1.1 * GI),
            series("rate", unit("bytes/s"), |s| 1000.0 + s as f64),
        ],
        targets: vec![Some("share"), Some("swap"), Some("rate")],
    }
}

/// Returns a strip panel of the charts `charts` over the frames `memory`.
fn planned_panel<'p>(
    memory: &'p Memory,
    charts: &'p [StripChart<'p>],
    theme: &'p Theme,
) -> StripPanel<'p> {
    StripPanel::new("memory", PanelData::Frames(&memory.frames), theme)
        .charts(charts)
        .targets(&memory.targets)
        .window(window_at(T))
}

/// The panel takes the widest planned width of the charts that it draws. A
/// chart that does not fit gives no width, so no empty cell stands at the left
/// of the widest label that the panel draws. ADR 0161 in
/// `docs/contributor/adr` records the rule.
#[test]
fn the_panel_takes_the_widest_planned_width_of_the_charts_that_it_draws() {
    let memory = planned();
    let theme = Theme::default();
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("swap", &["swap"]).options(short()),
        StripChart::new("rate", &["rate"]).options(short()),
    ];
    // The heights of 16, 9, and 7 rows show three charts, two charts, and one
    // chart. The rate does not fit at 9 rows and at 7 rows.
    for (h, line, shown) in [(16, 10, 3), (9, 5, 2), (7, 5, 1)] {
        let buf = draw_with(&memory, &charts, 60, h, |panel| panel);
        let rows = rows_of(&buf);
        let headers = ["pressure", "swap ", "rate "]
            .iter()
            .filter(|title| rows.iter().any(|row| row.contains(&format!("│{title}"))))
            .count();
        assert!(headers <= shown, "{h} rows. {rows:#?}");
        assert_eq!(one_column(&buf, &format!("{h} rows")), line, "{rows:#?}");
        let measured =
            planned_panel(&memory, &charts, &theme).measure_label_width_in(Rect::new(0, 0, 60, h));
        assert_eq!(measured + 1, line, "The measurement at {h} rows.");
    }
    assert!(
        rows_of(&draw_with(&memory, &charts, 60, 9, |panel| panel))
            .iter()
            .any(|row| row.starts_with("│100%│")),
        "The widest label starts in the first cell inside the border."
    );
}

/// The first chart plans the widest width. A panel that shows that chart
/// alone takes its width, and a later chart of a narrower width that does not
/// fit changes nothing.
#[test]
fn a_chart_that_does_not_fit_gives_no_width_to_the_label_column() {
    let memory = planned();
    let charts = [
        StripChart::new("rate", &["rate"]).options(short()),
        StripChart::new("swap", &["swap"]).options(short()),
    ];
    let one = draw_with(&memory, &charts, 60, 7, |panel| panel);
    assert_eq!(one_column(&one, "the rate alone"), 10);
    let charts = [
        StripChart::new("swap", &["swap"]).options(short()),
        StripChart::new("rate", &["rate"]).options(short()),
    ];
    let one = draw_with(&memory, &charts, 60, 7, |panel| panel);
    assert_eq!(one_column(&one, "the swap alone"), 4);
}

/// A strip that states a width gives it to each chart that it draws. A label
/// that is wider than that width takes the symbol of a number that a panel
/// cannot show.
#[test]
fn a_stated_width_reaches_each_chart_and_a_wider_label_shows_the_symbol_in_place_of_its_number() {
    let memory = planned();
    let charts = [
        StripChart::new("pressure", &["share"]),
        StripChart::new("swap", &["swap"]).options(short()),
    ];
    let wide = draw_with(&memory, &charts, 60, 16, |panel| panel.label_width(6));
    assert_eq!(one_column(&wide, "a width of 6"), 7);
    let narrow = draw_with(&memory, &charts, 60, 16, |panel| panel.label_width(3));
    assert_eq!(one_column(&narrow, "a width of 3"), 4);
    let rows = rows_of(&narrow);
    assert!(
        rows.iter()
            .any(|row| row.starts_with(&format!("│  {MISSING}│"))),
        "The label 100% does not fit 3 cells. {rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row.starts_with("│4Gi│")),
        "The label 4Gi fits 3 cells. {rows:#?}"
    );
}

/// A chart that writes its time labels in the line counts no time label. A
/// clock label of 8 characters then gives the label column no width.
#[test]
fn a_strip_with_clock_labels_in_the_line_counts_no_time_label_in_its_column() {
    let memory = planned();
    let shares = [
        StripChart::new("a", &["share"]),
        StripChart::new("b", &["share"]),
    ];
    let buf = draw_with(&memory, &shares, 60, 16, |panel| {
        panel
            .time_labels(TimeLabels::Clock)
            .time_label_place(TimeLabelPlace::InTheLine)
    });
    let cells = axis_cells(&buf);
    assert!(
        !cells.is_empty() && cells.iter().all(|(x, _)| *x == 5),
        "{cells:?}\n{}",
        rows_of(&buf).join("\n")
    );
    let below = draw_with(&memory, &shares, 60, 16, |panel| {
        panel.time_labels(TimeLabels::Clock)
    });
    assert_eq!(one_column(&below, "clock labels below the line"), 8);
}

/// A chart with no series that stays writes blank labels. It plans no width
/// for them, and it still counts its first time label below the line. Here
/// the panel draws that chart alone, and a chart that does not fit holds the
/// series. The line of the value axis still stands in one column.
#[test]
fn a_shown_chart_with_no_series_keeps_the_line_of_its_axis_in_one_column() {
    let memory = planned();
    let charts = [
        StripChart::new("none", &["nothing"]),
        StripChart::new("pressure", &["share"]),
    ];
    let buf = draw_with(&memory, &charts, 60, 7, |panel| panel);
    let rows = rows_of(&buf);
    assert!(rows.iter().any(|row| row.contains("no data")), "{rows:#?}");
    assert_eq!(one_column(&buf, "a chart with no series"), 3, "{rows:#?}");
}

/// The newest values of the four bands of the chart `ram` at each of 20
/// refreshes, in gibibytes: the memory of programs, the wired memory, the
/// compressed memory, and the cache. The texts of the values and of their sum
/// hold 3 to 6 cells.
const RAM: [[f64; 4]; 20] = [
    [0.09, 0.5, 0.0, 1.0],
    [1.0, 1.0, 1.0, 1.0],
    [9.9, 2.0, 0.5, 3.5],
    [10.5, 0.95, 0.25, 0.3],
    [0.5, 0.09, 0.01, 0.4],
    [2.25, 1.5, 0.75, 4.0],
    [6.5, 2.5, 1.0, 5.0],
    [12.3, 1.2, 0.3, 0.1],
    [4.0, 4.0, 4.0, 3.9],
    [0.2, 0.1, 0.05, 0.05],
    [7.7, 3.3, 1.1, 2.2],
    [15.0, 0.5, 0.2, 0.2],
    [3.0, 0.98, 0.02, 9.0],
    [8.0, 2.0, 1.0, 0.5],
    [1.5, 1.5, 1.5, 1.5],
    [11.0, 1.0, 1.0, 1.0],
    [0.75, 0.25, 0.125, 0.0625],
    [5.5, 2.75, 1.375, 6.0],
    [9.99, 1.01, 0.5, 0.5],
    [0.0, 0.0, 0.0, 0.0],
];

/// Returns the frames of the chart `ram` of the built-in dashboard for one
/// refresh. Each column declares the smallest value 0 and the total memory
/// of 16 gibibytes, as the data source sysinfo does.
fn ram_at(values: [f64; 4]) -> Memory {
    let config = FieldConfig {
        min: Some(0.0),
        ..unit_max("bytes", 16.0 * GI)
    };
    let names = ["apps", "wired", "compressed", "cache"];
    flat(&[
        (names[0], config.clone(), values[0]),
        (names[1], config.clone(), values[1]),
        (names[2], config.clone(), values[2]),
        (names[3], config, values[3]),
    ])
}

/// Returns the chart `ram` of the built-in dashboard: four bands of bytes in
/// the short form, in a stack.
fn ram_chart() -> [StripChart<'static>; 1] {
    [
        StripChart::new("ram", &["apps", "wired", "compressed", "cache"])
            .options(short())
            .stack_series(true),
    ]
}

/// Returns the cell of each mark of the header of the chart `title`, and the
/// cell where the text ` of ` starts, if any.
fn header_cells(buf: &Buffer, title: &str) -> (Vec<u16>, Option<usize>) {
    let y = (buf.area.top()..buf.area.bottom())
        .find(|&y| {
            rows_of(buf)[usize::from(y)]
                .split('│')
                .nth(2)
                .is_some_and(|part| part.starts_with(title))
        })
        .unwrap_or_else(|| panic!("The panel draws no header of {title:?}."));
    let marks = (buf.area.left()..buf.area.right())
        .filter(|&x| buf[(x, y)].symbol() == MARK)
        .collect();
    let cells: Vec<&str> = (buf.area.left()..buf.area.right())
        .map(|x| buf[(x, y)].symbol())
        .collect();
    let of = cells.windows(4).position(|w| w == [" ", "o", "f", " "]);
    (marks, of)
}

/// Each value and the sum of the header of the chart `ram` take the 6 cells
/// of `15.9Gi`, the widest text from 0 to 16 gibibytes. The header therefore
/// keeps one form at each refresh: the total form in the panel of the scene
/// `app`, and the full form on the whole screen. Each mark and the text
/// ` of ` keep their cells. ADR 0166 in `docs/contributor/adr` records the
/// rule.
#[test]
fn the_header_of_the_chart_ram_keeps_its_form_while_its_values_change_width() {
    let format = NumberFormat {
        unit: Some("bytes"),
        short: true,
        ..NumberFormat::default()
    };
    let text = |gibibytes: f64| format!("{:>6}", format.text(gibibytes * GI));
    for values in RAM {
        let memory = ram_at(values);
        let sum: f64 = values.iter().sum();
        // The panel `memory` of the scene `app` is 36 cells wide.
        let buf = draw_with(&memory, &ram_chart(), 36, 12, |panel| panel);
        let (header, _) = header_of(&buf, "ram");
        assert_eq!(header, format!("ram {} of 16Gi", text(sum)), "{values:?}");
        assert_eq!(header_cells(&buf, "ram"), (vec![], Some(16)), "{values:?}");
        // The whole screen of the scene `app` gives the panel 110 cells.
        let buf = draw_with(&memory, &ram_chart(), 110, 30, |panel| panel);
        let (header, _) = header_of(&buf, "ram");
        assert_eq!(
            header,
            format!(
                "ram ■cache {} ■compressed {} ■wired {} ■apps {}",
                text(values[3]),
                text(values[2]),
                text(values[1]),
                text(values[0])
            ),
            "{values:?}"
        );
        assert_eq!(
            header_cells(&buf, "ram"),
            (vec![10, 24, 43, 57], None),
            "{values:?}"
        );
    }
}

/// A header that does not hold the full form at every value never takes it.
/// The width of a form comes from the planned widths, and not from the
/// values now.
#[test]
fn a_header_takes_the_same_form_for_a_short_value_and_for_a_long_value() {
    // The full form of one band needs `ram ■apps ` and 6 cells: 16 cells.
    let charts = [StripChart::new("ram", &["apps"]).options(short())];
    let config = FieldConfig {
        min: Some(0.0),
        ..unit_max("bytes", 16.0 * GI)
    };
    for gibibytes in [0.5, 10.5, 1.0, 15.9] {
        let memory = flat(&[("apps", config.clone(), gibibytes)]);
        // The header of a panel of 22 cells holds 15 cells.
        let buf = draw_with(&memory, &charts, 22, 10, |panel| panel);
        assert_eq!(
            header_of(&buf, "ram"),
            ("ram ■apps".into(), 15),
            "{gibibytes}"
        );
    }
}

/// Returns one frame of one series with a point in each second, from 130
/// seconds before [`T`] to `until` seconds after it. The newest point stands
/// at the end of the window, as the point of a live source does. The value of
/// a point depends on its moment alone, so a window that moves shows the same
/// points.
fn long_series(name: &str, config: FieldConfig, until: i64) -> Frame {
    let stamps: Vec<i64> = (-130..=until).map(|s| T + s * 1000).collect();
    let values = (-130..=until)
        .map(|s| Some(2.0 + (s as f64 / 7.0).sin()))
        .collect();
    Frame::new(vec![
        Field::time("time", stamps),
        Field::f64(name, values).with_config(config),
    ])
}

/// Returns the column of dots in which the newest dot of a plot stands. Each
/// cell holds 2 columns of dots. The plot is the rows `rows` of the buffer.
fn newest_dot_column(buf: &Buffer, rows: std::ops::Range<u16>) -> u16 {
    let right = |symbol: &str| {
        let bits = symbol
            .chars()
            .next()
            .and_then(|c| (c as u32).checked_sub(0x2800))
            .unwrap_or(0);
        bits & 0b1011_1000 != 0
    };
    let cell = (11..buf.area.width - 1)
        .rev()
        .find(|&x| rows.clone().any(|y| buf[(x, y)].symbol() != " "))
        .expect("The plot must hold a dot.");
    let on_right = rows.clone().any(|y| right(buf[(cell, y)].symbol()));
    cell * 2 + u16::from(on_right)
}

/// Draws a strip panel of the charts into a buffer of `w` by `h` cells, at
/// the window that ends `ms` milliseconds after [`T`]. The function returns
/// the buffer and the newest column of dots of each plot.
fn draw_newest(
    charts: &[StripChart<'_>],
    frames: &[Frame],
    targets: &[Option<&str>],
    (w, h): (u16, u16),
    ms: i64,
) -> (Buffer, Vec<u16>) {
    let theme = Theme::default();
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    StripPanel::new("memory", PanelData::Frames(frames), &theme)
        .charts(charts)
        .targets(targets)
        .marker(Marker::Braille)
        .window(window_at(T + ms))
        .render(area, &mut buf);
    let weights: Vec<u16> = charts.iter().map(|chart| chart.weight).collect();
    let layout = rows(h - 2, &weights, 2);
    // Each chart takes one header row above its plot. The first header row
    // stands under the border.
    let mut y = 2;
    let columns = layout
        .plots
        .iter()
        .map(|&plot| {
            let column = newest_dot_column(&buf, y..y + plot);
            y += plot + 1;
            column
        })
        .collect();
    (buf, columns)
}

/// The charts of the grid tests: `ram` stacks two series, and `swap` holds
/// one series.
fn stack_and_one() -> (Vec<StripChart<'static>>, Vec<Option<&'static str>>) {
    let charts = vec![
        StripChart::new("ram", &["used", "cache"]).stack_series(true),
        StripChart::new("swap", &["swap"]),
    ];
    (charts, vec![Some("used"), Some("cache"), Some("swap")])
}

/// Returns the frames of [`stack_and_one`] for a live source at the window
/// that ends `ms` milliseconds after [`T`].
fn frames_until(ms: i64) -> Vec<Frame> {
    let until = ms / 1000;
    vec![
        long_series("used", unit("bytes"), until),
        long_series("cache", unit("bytes"), until),
        long_series("swap", unit("bytes"), until),
    ]
}

/// The window moves by 1 second in each frame. A chart of two series moves by
/// whole cells. A chart of one series moved by one column of dots. The newest
/// column of dots of the two charts then differed in half of the frames.
/// ADR 0170 in `docs/contributor/adr` gives the two charts one grid of time.
#[test]
fn a_stack_and_a_chart_of_one_series_end_in_the_same_column_of_dots_in_every_frame() {
    let (charts, targets) = stack_and_one();
    for k in 0..20 {
        let ms = k * 1000;
        let (buf, columns) = draw_newest(&charts, &frames_until(ms), &targets, (80, 16), ms);
        assert_eq!(
            columns[0],
            columns[1],
            "The two charts must end in one column of dots at frame {k}. {columns:?}\n{}",
            rows_of(&buf).join("\n")
        );
    }
}

/// Returns the text of the frames of `ms` milliseconds for a strip panel of
/// two charts that hold one series each. A blank line separates the frames.
fn two_charts_of_one_series(ms: &[i64]) -> String {
    let charts = vec![
        StripChart::new("ram", &["used"]),
        StripChart::new("swap", &["swap"]),
    ];
    let targets = [Some("used"), Some("swap")];
    ms.iter()
        .map(|&ms| {
            let frames = vec![
                long_series("used", unit("bytes"), ms / 1000),
                long_series("swap", unit("bytes"), ms / 1000),
            ];
            let (buf, _) = draw_newest(&charts, &frames, &targets, (44, 10), ms);
            rows_of(&buf).join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Returns the text of the frames of `ms` milliseconds, joined by a blank
/// line, for a time series panel of one series that stands alone.
fn one_time_series(ms: &[i64]) -> String {
    let theme = Theme::default();
    ms.iter()
        .map(|&ms| {
            let frames = vec![long_series("used", unit("bytes"), ms / 1000)];
            let area = Rect::new(0, 0, 44, 8);
            let mut buf = Buffer::empty(area);
            TimeSeriesPanel::new("swap", PanelData::Frames(&frames), &theme)
                .marker(Marker::Braille)
                .window(window_at(T + ms))
                .render(area, &mut buf);
            rows_of(&buf).join("\n")
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A strip panel whose charts hold one series each moves by one column of
/// dots, as it did before ADR 0170 in `docs/contributor/adr`. The test holds
/// the buffer of three frames that the code drew before that record. The
/// header rows hold the planned widths of the values (ADR 0166).
#[test]
fn a_strip_of_charts_of_one_series_keeps_its_buffer() {
    assert_eq!(
        two_charts_of_one_series(&[0, 1000, 2000]),
        STRIP_OF_ONE_SERIES
    );
}

/// A time series panel that stands alone moves by one column of dots when it
/// holds one series, as it did before ADR 0170. The test holds the buffer of
/// three frames that the code drew before that record.
#[test]
fn a_time_series_panel_that_stands_alone_keeps_its_buffer() {
    assert_eq!(one_time_series(&[0, 1000, 2000]), ALONE_OF_ONE_SERIES);
}

const STRIP_OF_ONE_SERIES: &str = r#"╭memory────────────────────────────────────╮
│        │ram ■used       2B               │
│      4B│⣤⣄⡀      ⣀⣤⣤⣤⣄⡀      ⣀⣠⣤⣤⣄⡀      │
│      0B│⣿⣿⣿⣶⣦⣤⣤⣶⣿⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣶⣾⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣴⣾│
│        │swap ■swap       2B              │
│      4B│⣤⣄⡀      ⣀⣤⣤⣤⣄⡀      ⣀⣠⣤⣤⣄⡀      │
│      0B│⣿⣿⣿⣶⣦⣤⣤⣶⣿⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣶⣾⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣴⣾│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯

╭memory────────────────────────────────────╮
│        │ram ■used       2B               │
│      4B│⣤⣀      ⢀⣠⣤⣤⣤⣀      ⢀⣀⣤⣤⣤⣀       │
│      0B│⣿⣿⣷⣶⣤⣤⣴⣾⣿⣿⣿⣿⣿⣿⣿⣶⣤⣤⣴⣶⣿⣿⣿⣿⣿⣿⣿⣶⣤⣤⣤⣶⣿│
│        │swap ■swap       2B              │
│      4B│⣤⣀      ⢀⣠⣤⣤⣤⣀      ⢀⣀⣤⣤⣤⣀       │
│      0B│⣿⣿⣷⣶⣤⣤⣴⣾⣿⣿⣿⣿⣿⣿⣿⣶⣤⣤⣴⣶⣿⣿⣿⣿⣿⣿⣿⣶⣤⣤⣤⣶⣿│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯

╭memory────────────────────────────────────╮
│        │ram ■used       2B               │
│      4B│⣄⡀      ⣀⣤⣤⣤⣄⡀      ⣀⣠⣤⣤⣄⡀      ⢀│
│      0B│⣿⣿⣶⣦⣤⣤⣶⣿⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣶⣾⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣴⣾⣿│
│        │swap ■swap       2B              │
│      4B│⣄⡀      ⣀⣤⣤⣤⣄⡀      ⣀⣠⣤⣤⣄⡀      ⢀│
│      0B│⣿⣿⣶⣦⣤⣤⣶⣿⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣶⣾⣿⣿⣿⣿⣿⣿⣷⣦⣤⣤⣴⣾⣿│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯"#;

const ALONE_OF_ONE_SERIES: &str = r#"╭swap──────────────────────────────────────╮
│      4B│                                 │
│        │⣷⣦⡀      ⣠⣶⣿⣷⣦⡀      ⣠⣴⣿⣷⣦⡀      │
│      2B│⣿⣿⣷⣤⡀  ⣠⣶⣿⣿⣿⣿⣿⣿⣦⡀  ⣀⣴⣿⣿⣿⣿⣿⣿⣦⡀  ⢀⣴│
│      0B│⣿⣿⣿⣿⣿⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣾⣿⣿│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯

╭swap──────────────────────────────────────╮
│      4B│                                 │
│        │⣶⣄      ⢀⣴⣾⣿⣶⣄      ⢀⣤⣾⣿⣶⣄       │
│      2B│⣿⣿⣦⣄  ⢀⣴⣾⣿⣿⣿⣿⣿⣷⣄  ⢀⣠⣾⣿⣿⣿⣿⣿⣷⣄   ⣠⣾│
│      0B│⣿⣿⣿⣿⣷⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣶⣿⣿⣿│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯

╭swap──────────────────────────────────────╮
│      4B│                                 │
│        │⣦⡀      ⣠⣶⣿⣷⣦⡀      ⣠⣴⣿⣷⣦⡀      ⢀│
│      2B│⣿⣷⣤⡀  ⣠⣶⣿⣿⣿⣿⣿⣿⣦⡀  ⣀⣴⣿⣿⣿⣿⣿⣿⣦⡀  ⢀⣴⣿│
│      0B│⣿⣿⣿⣿⣶⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣾⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣷⣾⣿⣿⣿│
│        └─────────────────────────────────│
│      -2m               -1m            now│
╰──────────────────────────────────────────╯"#;

/// A chart of one row with a gradient moves by whole cells (ADR 0158 in
/// `docs/contributor/adr`). A chart of one series beside it moved by one
/// column of dots, so the two charts ended in two columns of dots. The strip
/// takes the coarsest group of its charts (ADR 0170).
#[test]
fn a_chart_of_one_row_with_a_gradient_and_a_chart_of_one_series_end_in_the_same_column() {
    let gradient = Gradient::default();
    let charts = [
        StripChart::new("pressure", &["share"]).options(PanelOptions {
            gradient: Some(&gradient),
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        }),
        StripChart::new("swap", &["swap"]),
    ];
    let targets = [Some("share"), Some("swap")];
    for k in 0..20 {
        let ms = k * 1000;
        let until = ms / 1000;
        let frames = vec![
            long_series("share", unit("percent"), until),
            long_series("swap", unit("bytes"), until),
        ];
        let (buf, columns) = draw_newest(&charts, &frames, &targets, (44, 8), ms);
        assert_eq!(
            columns[0],
            columns[1],
            "The two charts must end in one column of dots at frame {k}. {columns:?}\n{}",
            rows_of(&buf).join("\n")
        );
    }
}

#[test]
fn a_stacked_strip_chart_whose_sum_passes_the_stated_top_fills_up_to_the_top() {
    // Two parts of 40Gi each stack to 80Gi, and the chart states a top of
    // 64Gi. The top band fills each row of dots above the first band, as in a
    // time series panel (ADR 0192 in docs/contributor/adr).
    let theme = Theme::default();
    let memory = flat(&[
        ("apps", unit_max("bytes", 64.0 * GI), 40.0),
        ("cache", unit_max("bytes", 64.0 * GI), 40.0),
    ]);
    let options = PanelOptions {
        max: Some(64.0 * GI),
        ..short()
    };
    let charts = [StripChart::new("ram", &["apps", "cache"])
        .options(options)
        .stack_series(true)];
    let buf = draw_with(&memory, &charts, 40, 10, |panel| panel);
    let rows = rows_of(&buf);
    let header = rows
        .iter()
        .position(|row| row.contains("ram"))
        .expect("The chart draws a header.");
    let top = u16::try_from(header + 1).expect("The panel is small.");
    let (corner_x, _) = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The chart draws the two axes.");
    for x in corner_x + 1..buf.area.width - 1 {
        let cell = &buf[(x, top)];
        assert_eq!(
            (cell.symbol(), cell.fg),
            ("⣿", theme.series_color(1)),
            "The top row of the plot holds the band of cache in column {x}. {rows:#?}"
        );
    }
}
