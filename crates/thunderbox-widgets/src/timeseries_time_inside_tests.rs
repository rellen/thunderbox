//! Tests of the time axis inside the plot.
//!
//! ADR 0168 in `docs/contributor/adr` records the rules. A chart that states
//! [`TimeLabelPlace::Inside`] takes the layout of the place
//! [`TimeLabelPlace::Hidden`]. It then writes the line of the
//! axis of time and the time labels over one row of its plot:
//!
//! - A chart that does not diverge takes the last row of its plot.
//! - A diverging chart takes the last row of its upper side. That row holds
//!   the zero of the upper side.
//!
//! The axis replaces the cells of that row, so the data of that row is
//! hidden. No other row changes, except one rule of the value labels: no value
//! label stands in the row of the axis.

use super::*;
use thunderbox_core::{ChartAxis, Field, Frame, StepWidth, TimeLabelPlace};

/// The three values of the value axis.
const FORMS: [ChartAxis; 3] = [ChartAxis::Full, ChartAxis::Inside, ChartAxis::InsideRight];

/// Each marker of the project.
const ALL_MARKERS: [Marker; 6] = [
    Marker::Braille,
    Marker::Octant,
    Marker::HalfBlock,
    Marker::Block,
    Marker::Line,
    Marker::HeavyLine,
];

/// A moment on no round step, in milliseconds after the Unix epoch.
const T: i64 = 1_764_500_000_000;

/// The row of the time axis of the plain charts of 30 by 8 cells.
const AXIS_ROW: &str = "-2m ─────── -1m ──────── now";

/// Returns the frames of one series of the unit `percent` with a point in each
/// second from 0 to 120 seconds. Each point holds the value 100.
fn two_minutes_at_100() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=120_i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", vec![Some(100.0); stamps.len()]);
    field.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns the frames of one series of the unit `percent` that rises and
/// falls, with a point in each second from `from` to `to`.
fn wave(from: i64, to: i64) -> Vec<Frame> {
    let stamps: Vec<i64> = (from / 1000..=to / 1000).map(|i| i * 1000).collect();
    let values = stamps
        .iter()
        .map(|t| Some(50.0 + 40.0 * (*t as f64 / 7000.0).sin()))
        .collect();
    let mut field = Field::f64("v", values);
    field.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns the frames of two series of the unit `percent` that cross.
fn two_series() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=120_i64).map(|i| i * 1000).collect();
    let curve = |shift: f64| {
        (0..=120)
            .map(|i| Some(40.0 + 30.0 * (f64::from(i) * 0.2 + shift).sin()))
            .collect::<Vec<_>>()
    };
    let mut one = Field::f64("alpha", curve(0.0));
    let mut two = Field::f64("beta", curve(2.0));
    one.config.unit = Some("percent".into());
    two.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), one, two])]
}

/// Returns the frames of a diverging chart: a download above the zero line
/// that climbs in steps, and an upload below it. Each series holds a point in
/// each second from 0 to 120 seconds.
fn download_and_upload() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=120_i64).map(|i| i * 1000).collect();
    let down = (0..=120)
        .map(|i| Some(100.0 * f64::from(i % 40) + 50.0))
        .collect();
    let up = (0..=120)
        .map(|i| Some(30.0 * f64::from((i + 20) % 40) + 10.0))
        .collect();
    let mut rx = Field::f64("rx", down);
    let mut tx = Field::f64("tx", up);
    rx.config.unit = Some("bytes".into());
    tx.config.unit = Some("bytes".into());
    tx.config.below = Some(true);
    vec![Frame::new(vec![Field::time("time", stamps), rx, tx])]
}

/// Returns a chart of the limits 0 and 100 that shows no legend.
fn plain<'a>(frames: &'a [Frame], theme: &'a Theme, axis: ChartAxis) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .options(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        })
        .show_legend(false)
        .axis(axis)
}

/// Returns a diverging chart that shows no legend.
fn diverging<'a>(frames: &'a [Frame], theme: &'a Theme, axis: ChartAxis) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .diverging(true)
        .show_legend(false)
        .axis(axis)
}

/// Draws a panel into a plain buffer of `w` by `h` cells.
fn draw(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the text of each row inside the border.
fn inner_rows(buf: &Buffer) -> Vec<String> {
    (1..buf.area.height - 1)
        .map(|y| {
            (1..buf.area.width - 1)
                .map(|x| buf[(x, y)].symbol())
                .collect()
        })
        .collect()
}

/// Returns the text of one row of the buffer.
fn row_text(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// Returns the labels of a row: each text between the spaces, the cells of a
/// line, the tee and the corner of the value axis, and the border.
fn labels_of(row: &str) -> Vec<String> {
    row.split([' ', '─', '└', '├', '│'])
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .collect()
}

/// Returns `true` when a row holds a cell of the braille marker.
fn holds_braille(row: &str) -> bool {
    row.chars().any(|c| ('\u{2801}'..='\u{28FF}').contains(&c))
}

/// Returns the index of the inner row that holds the label `now`.
fn row_of_now(rows: &[String]) -> Option<usize> {
    rows.iter().position(|row| row.contains("now"))
}

/// The rows of a chart of 30 by 8 cells that does not diverge, for each
/// value of the value axis. Each row except the last row is the row that the
/// place `none` draws, apart from the bottom label of the forms inside the
/// plot.
fn plain_rows(axis: ChartAxis) -> Vec<String> {
    let full = "⣿".repeat(28);
    match axis {
        ChartAxis::Full => {
            let plot = "⣿".repeat(23);
            vec![
                format!("100%│{plot}"),
                format!("    │{plot}"),
                format!("    │{plot}"),
                format!(" 50%│{plot}"),
                format!("    │{plot}"),
                "  0%├ -2m ──── -1m ───── now".to_string(),
            ]
        }
        ChartAxis::Inside => vec![
            format!("100% {}", "⣿".repeat(23)),
            full.clone(),
            full.clone(),
            full,
            format!("0% {}", "⣿".repeat(25)),
            AXIS_ROW.to_string(),
        ],
        ChartAxis::InsideRight => vec![
            format!("{} 100%", "⣿".repeat(23)),
            full.clone(),
            full.clone(),
            full,
            format!("{} 0%", "⣿".repeat(25)),
            AXIS_ROW.to_string(),
        ],
    }
}

#[test]
fn a_chart_that_does_not_diverge_draws_the_time_axis_over_the_last_row_of_its_plot() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    for axis in FORMS {
        let p = plain(&f, &theme, axis).time_label_place(TimeLabelPlace::Inside);
        assert_eq!(inner_rows(&draw(&p, 30, 8)), plain_rows(axis), "{axis:?}");
    }
}

#[test]
fn a_diverging_chart_draws_the_time_axis_in_the_last_row_of_its_upper_side() {
    let theme = Theme::default();
    let f = download_and_upload();
    // A plot of 5 rows gives 3 rows to the upper side. The axis takes the row
    // in the middle, and each side shows 2 rows.
    let odd = [
        "4KiB  ⢀⣠⣶⡇     ⢀⣠⣶⡇      ⣠⣴⣾",
        "   ⣀⣴⣾⣿⣿⣿⡇  ⣀⣤⣾⣿⣿⣿⣧  ⢀⣤⣶⣿⣿⣿⣿",
        AXIS_ROW,
        "⠿⣿⣿⣿⣿⠙⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠻⠿",
        "2KiB        ⠈⠉       ⠈⠉     ",
    ];
    let p = diverging(&f, &theme, ChartAxis::Inside).time_label_place(TimeLabelPlace::Inside);
    assert_eq!(inner_rows(&draw(&p, 30, 7)), odd);
    // A plot of 6 rows gives 3 rows to each side. The axis takes the third
    // row, so the upper side shows 2 rows and the lower side shows 3 rows.
    let lower = [
        "⣿⣿⣿⣿⣿⠙⠻⠿⢿⣿⣿⣿⣿⣿⡟⠛⠿⢿⣿⣿⣿⣿⣿⡟⠛⠿⢿⣿",
        "⠈⠉⠛⠿⠿    ⠈⠉⠛⠻⠿     ⠉⠛⠻⠿     ",
    ];
    let even_inside = [
        "4KiB  ⢀⣠⣶⡇     ⢀⣠⣶⡇      ⣠⣴⣾",
        "   ⣀⣴⣾⣿⣿⣿⡇  ⣀⣤⣾⣿⣿⣿⣧  ⢀⣤⣶⣿⣿⣿⣿",
        AXIS_ROW,
        lower[0],
        lower[1],
        "2KiB                        ",
    ];
    let even_right = [
        "      ⢀⣠⣶⡇     ⢀⣠⣶⡇     4KiB",
        "   ⣀⣴⣾⣿⣿⣿⡇  ⣀⣤⣾⣿⣿⣿⣧  ⢀⣤⣶⣿⣿⣿⣿",
        AXIS_ROW,
        lower[0],
        lower[1],
        "                        2KiB",
    ];
    // The form full keeps its label column. The label of the value 0 stands
    // beside the axis, and the line of the value axis meets the axis of time
    // in a tee.
    let even_full = [
        "    4KiB│    ⢀⣴⡇   ⢀⣴⡇   ⢀⣰⣾",
        "        │  ⣠⣾⣿⣿⡇ ⣀⣴⣿⣿⣧ ⢀⣴⣿⣿⣿",
        "      0B├ -2m ── -1m ─── now",
        "        │⣿⣿⣿⡟⠻⢿⣿⣿⣿⣿⠻⢿⣿⣿⣿⣿⠛⠿⣿",
        "        │⠈⠛⠿⠇  ⠈⠙⠻⠇  ⠈⠙⠻⠿   ",
        "    2KiB│                   ",
    ];
    for (axis, want) in [
        (ChartAxis::Inside, even_inside),
        (ChartAxis::InsideRight, even_right),
        (ChartAxis::Full, even_full),
    ] {
        let p = diverging(&f, &theme, axis).time_label_place(TimeLabelPlace::Inside);
        assert_eq!(inner_rows(&draw(&p, 30, 8)), want, "{axis:?}");
    }
}

#[test]
fn the_row_of_the_axis_follows_the_split_of_the_rows_of_a_diverging_chart() {
    let theme = Theme::default();
    let f = download_and_upload();
    for axis in FORMS {
        for rows in 3..=14_u16 {
            let p = diverging(&f, &theme, axis).time_label_place(TimeLabelPlace::Inside);
            let drawn = inner_rows(&draw(&p, 40, rows + 2));
            let (above, below) = diverging::side_rows(rows);
            assert_eq!(
                row_of_now(&drawn),
                Some(usize::from(above) - 1),
                "{axis:?}, {rows} rows: {drawn:#?}"
            );
            // Each side keeps at least one row that the axis does not cover.
            assert!(above >= 2 && below >= 1, "{rows} rows");
        }
    }
}

/// Returns the panels of the comparison with the place `none`: a wave, the
/// same wave with a gradient, two series with a fill, two series in a stack,
/// and a diverging chart.
fn compared_panels<'a>(
    data: &'a [Vec<Frame>; 3],
    gradient: &'a Gradient,
    theme: &'a Theme,
    axis: ChartAxis,
) -> Vec<(&'static str, TimeSeriesPanel<'a>)> {
    let [one, two, down] = data;
    vec![
        ("a wave", plain(one, theme, axis)),
        (
            "a gradient",
            plain(one, theme, axis).gradient(Some(gradient)),
        ),
        ("a fill", plain(two, theme, axis).filled(true)),
        ("a stack", plain(two, theme, axis).stack_series(true)),
        ("a diverging chart", diverging(down, theme, axis)),
    ]
}

#[test]
fn the_axis_hides_one_row_of_the_plot_and_changes_no_other_cell() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    let data = [wave(0, 120_000), two_series(), download_and_upload()];
    for axis in FORMS {
        for marker in ALL_MARKERS {
            for (w, h) in [(30, 8), (44, 11), (60, 14)] {
                for (what, panel) in compared_panels(&data, &gradient, &theme, axis) {
                    let panel = panel.marker(marker);
                    let what = format!("{what}, {axis:?}, {marker:?}, {w} by {h}");
                    let none = draw(&panel_with(&panel, TimeLabelPlace::Hidden), w, h);
                    let inside = draw(&panel_with(&panel, TimeLabelPlace::Inside), w, h);
                    assert_one_row_differs(&none, &inside, axis, &what);
                }
            }
        }
    }
}

/// Returns a copy of the settings of a panel with another place of the time
/// labels. The builder takes the value, so the function builds the panel
/// again from its fields.
fn panel_with<'a>(panel: &TimeSeriesPanel<'a>, place: TimeLabelPlace) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel {
        title: panel.title,
        data: panel.data,
        theme: panel.theme,
        marker: panel.marker,
        grid_marker: panel.grid_marker,
        options: panel.options,
        focused: panel.focused,
        filled: panel.filled,
        legend: panel.legend,
        window: panel.window,
        label_width: panel.label_width,
        value_labels: panel.value_labels,
        axis: panel.axis,
        time_labels: panel.time_labels,
        time_label_place: place,
        clock: panel.clock,
        gradient: panel.gradient,
        diverging: panel.diverging,
        step: panel.step,
        stack_series: panel.stack_series,
        border: panel.border,
        time_axis: panel.time_axis,
        axes_with_no_series: panel.axes_with_no_series,
        max_percentile: panel.max_percentile,
        legend_decimals: panel.legend_decimals,
        whole_cells: panel.whole_cells,
        kept: panel.kept,
    }
}

/// Asserts that the chart with the axis inside the plot draws each cell of the
/// chart with no time axis. The row of the axis is the exception. The bottom label of
/// a form inside the plot stands one row higher on a chart that does not
/// diverge. The function checks that row too.
fn assert_one_row_differs(none: &Buffer, inside: &Buffer, axis: ChartAxis, what: &str) {
    let (w, h) = (none.area.width, none.area.height);
    let rows = inner_rows(inside);
    let Some(line) = row_of_now(&rows) else {
        panic!("{what}: the chart must draw the label now. {rows:#?}");
    };
    let y_axis = line as u16 + 1;
    let last = h - 2;
    let moved = axis != ChartAxis::Full && y_axis == last;
    for y in 0..h {
        if y == y_axis || (moved && y == last - 1) {
            continue;
        }
        for x in 0..w {
            assert_eq!(
                inside[(x, y)],
                none[(x, y)],
                "{what}: the cell ({x}, {y}) changed.\n{}",
                inner_rows(inside).join("\n")
            );
        }
    }
    assert!(
        !holds_braille(&rows[line]),
        "{what}: the axis hides each dot of its row. {:?}",
        rows[line]
    );
    for x in [0, w - 1] {
        assert_eq!(
            inside[(x, y_axis)],
            none[(x, y_axis)],
            "{what}: the border beside the axis keeps its cell in the column {x}."
        );
    }
    // A cell of the line keeps no colour of the data, and a space takes no
    // style. The cells before the tee belong to the label column of the form
    // full.
    let mut line_cell = Cell::default();
    line_cell
        .set_symbol(line::HORIZONTAL)
        .set_style(Theme::default().axis);
    let start = (0..w)
        .find(|&x| inside[(x, y_axis)].symbol() == "├")
        .map_or(1, |tee| tee + 1);
    for x in start..w - 1 {
        let cell = &inside[(x, y_axis)];
        match cell.symbol() {
            "─" => assert_eq!(*cell, line_cell, "{what}: the line in the column {x}"),
            " " => assert_eq!(
                *cell,
                Cell::default(),
                "{what}: the space in the column {x}"
            ),
            _ => assert_eq!(
                Some(cell.fg),
                Theme::default().muted.fg,
                "{what}: the label in the column {x}"
            ),
        }
    }
    if moved {
        // The bottom label of the chart with no time axis stands in the last
        // row. The chart with the axis inside writes it one row higher. Each
        // chart of this comparison that does not diverge runs from 0 to 100
        // percent, so its bottom label is `0%`.
        let label = "0%";
        assert!(
            row_text(none, last).contains(label),
            "{what}: the chart with no time axis writes the bottom label."
        );
        let width = label.chars().count() as u16 + 1;
        let (from, to) = if axis == ChartAxis::InsideRight {
            (w - 1 - width, w - 1)
        } else {
            (1, 1 + width)
        };
        let written: String = (from..to).map(|x| inside[(x, last - 1)].symbol()).collect();
        let want = if axis == ChartAxis::InsideRight {
            format!(" {label}")
        } else {
            format!("{label} ")
        };
        assert_eq!(written, want, "{what}");
        for x in (0..w).filter(|x| !(from..to).contains(x)) {
            assert_eq!(
                inside[(x, last - 1)],
                none[(x, last - 1)],
                "{what}: the cell ({x}, {}) changed.",
                last - 1
            );
        }
    }
    if axis == ChartAxis::Full {
        // The label column beside the axis keeps its cells.
        let tee = (0..w)
            .find(|&x| inside[(x, y_axis)].symbol() == "├")
            .unwrap_or_else(|| panic!("{what}: the value axis meets the axis in a tee."));
        assert_eq!(none[(tee, y_axis)].symbol(), "│", "{what}");
        for x in 0..tee {
            assert_eq!(inside[(x, y_axis)], none[(x, y_axis)], "{what}: ({x})");
        }
    }
}

#[test]
fn a_plot_of_one_two_or_three_rows_follows_the_rule_of_a_short_plot() {
    let theme = Theme::default();
    let flat = two_minutes_at_100();
    let down = download_and_upload();
    let top = format!("100% {}", "⣿".repeat(23));
    let upper = "4KiB ⣶⣶⣶⣿⣇⣀⣤⣤⣤⣶⣶⣶⣿⣧⣀⣤⣤⣤⣶⣶⣶⣿⣿";
    let lower = "2KiB ⠉⠉⠙⠛⠛⠛⠛⠻⠿⠋⠉⠙⠛⠛⠛⠛⠻⠿⠋⠉⠙⠛⠛";
    // A chart that does not diverge: 1 row holds no axis, 2 rows hold the top
    // label and the axis, and 3 rows hold both labels and the axis.
    let cases_plain: [(u16, Vec<String>); 3] = [
        (3, vec![top.clone()]),
        (4, vec![top.clone(), AXIS_ROW.to_string()]),
        (
            5,
            vec![
                top.clone(),
                format!("0% {}", "⣿".repeat(25)),
                AXIS_ROW.to_string(),
            ],
        ),
    ];
    for (h, want) in cases_plain {
        let p = plain(&flat, &theme, ChartAxis::Inside).time_label_place(TimeLabelPlace::Inside);
        assert_eq!(inner_rows(&draw(&p, 30, h)), want, "{} rows", h - 2);
    }
    // A diverging chart: 1 row and 2 rows hold no axis, because the axis would
    // hide a whole side. 3 rows hold the two ends and the axis between them.
    let cases_diverging: [(u16, Vec<&str>); 3] = [
        (3, vec![upper]),
        (4, vec![upper, lower]),
        (5, vec!["4KiB ⣀⣤⣴⣾⡇    ⣀⣤⣴⣶⡇    ⣀⣠⣴⣶⣿", AXIS_ROW, lower]),
    ];
    for (h, want) in cases_diverging {
        let p =
            diverging(&down, &theme, ChartAxis::Inside).time_label_place(TimeLabelPlace::Inside);
        assert_eq!(inner_rows(&draw(&p, 30, h)), want, "{} rows", h - 2);
    }
    // A plot that holds no axis draws the chart of the place none.
    for axis in FORMS {
        let cases: [(&str, TimeSeriesPanel<'_>, u16); 3] = [
            ("plain, 1 row", plain(&flat, &theme, axis), 3),
            ("diverging, 1 row", diverging(&down, &theme, axis), 3),
            ("diverging, 2 rows", diverging(&down, &theme, axis), 4),
        ];
        for (what, panel, h) in cases {
            assert_eq!(
                draw(&panel_with(&panel, TimeLabelPlace::Inside), 30, h),
                draw(&panel_with(&panel, TimeLabelPlace::Hidden), 30, h),
                "{what}, {axis:?}"
            );
        }
    }
}

#[test]
fn no_value_label_stands_in_the_row_of_the_axis() {
    let theme = Theme::default();
    let flat = two_minutes_at_100();
    let down = download_and_upload();
    for axis in [ChartAxis::Inside, ChartAxis::InsideRight] {
        for w in [20_u16, 40] {
            for h in 3..=14_u16 {
                let cases = [
                    ("plain", plain(&flat, &theme, axis), ["100%", "0%"]),
                    (
                        "diverging",
                        diverging(&down, &theme, axis),
                        ["4KiB", "2KiB"],
                    ),
                ];
                for (what, panel, [top, bottom]) in cases {
                    let panel = panel.time_label_place(TimeLabelPlace::Inside);
                    let rows = inner_rows(&draw(&panel, w, h));
                    let what = format!("{what}, {axis:?}, {w} by {h}");
                    let Some(line) = row_of_now(&rows) else {
                        continue;
                    };
                    let labels = labels_of(&rows[line]);
                    assert!(
                        labels
                            .iter()
                            .all(|label| ["-2m", "-1m", "now"].contains(&label.as_str())),
                        "{what}: the row of the axis holds the time labels alone. {rows:#?}"
                    );
                    let others: Vec<&String> = rows
                        .iter()
                        .enumerate()
                        .filter(|(y, _)| *y != line)
                        .map(|(_, row)| row)
                        .collect();
                    assert!(
                        labels_of(others[0]).contains(&top.to_string()),
                        "{what}: the top label stands in the first row. {rows:#?}"
                    );
                    if others.len() >= 2 {
                        assert!(
                            labels_of(others[others.len() - 1]).contains(&bottom.to_string()),
                            "{what}: the bottom label stands in the last row that the axis \
                             leaves. {rows:#?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn each_cell_of_the_row_of_the_axis_takes_the_style_that_the_rule_states() {
    let theme = Theme::default();
    let f = two_minutes_at_100();
    for axis in FORMS {
        let below = draw(&plain(&f, &theme, axis), 30, 8);
        let inside = draw(
            &plain(&f, &theme, axis).time_label_place(TimeLabelPlace::Inside),
            30,
            8,
        );
        let row = row_text(&inside, 6);
        assert_eq!(row, format!("│{}│", plain_rows(axis)[5]), "{axis:?}");
        let line_cell = (0..30)
            .map(|x| &below[(x, 5)])
            .find(|cell| cell.symbol() == "─")
            .expect("The chart with the labels below the line draws the line.");
        let label_cell = (0..30)
            .map(|x| &below[(x, 6)])
            .find(|cell| cell.symbol() == "n")
            .expect("The chart with the labels below the line writes now.");
        // The label column of the form full belongs to ratatui, and the plot
        // starts after the line of the value axis in the column 5.
        let start = if axis == ChartAxis::Full { 5 } else { 1 };
        for (x, symbol) in row.chars().enumerate().skip(start).take(29 - start) {
            let x = x as u16;
            let cell = &inside[(x, 6)];
            match symbol {
                '─' => assert_eq!(cell, line_cell, "{axis:?}: the line in the column {x}"),
                ' ' => assert_eq!(
                    *cell,
                    Cell::default(),
                    "{axis:?}: the space in the column {x}"
                ),
                '├' => {
                    let above = &inside[(x, 5)];
                    assert_eq!(above.symbol(), "│", "{axis:?}");
                    assert_eq!(
                        (cell.fg, cell.bg, cell.modifier),
                        (above.fg, above.bg, above.modifier),
                        "{axis:?}: the tee keeps the style of the line of the value axis."
                    );
                }
                '-' | '2' | '1' | 'm' | 'n' | 'o' | 'w' => assert_eq!(
                    (cell.fg, cell.bg, cell.modifier),
                    (label_cell.fg, label_cell.bg, label_cell.modifier),
                    "{axis:?}: the label in the column {x}"
                ),
                _ => panic!("{axis:?}: the column {x} holds a cell of no rule. {row:?}"),
            }
        }
    }
}

#[test]
fn the_labels_leave_in_the_order_middle_last_first_and_no_label_is_cut() {
    let theme = Theme::default();
    let f = wave(T - 300_000, T);
    let window = TimeWindow {
        from: T - 120_000,
        to: T,
        now: T,
    };
    for form in FORMS {
        for mode in [TimeLabels::FromNow, TimeLabels::Clock] {
            let make = || {
                TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
                    .window(window)
                    .time_labels(mode)
                    .axis(form)
            };
            let all = labels_of(&row_text(&draw(&make(), 100, 8), 6));
            assert_eq!(all.len(), 3, "{form:?} {mode:?} {all:?}");
            let stages = [
                all.clone(),
                vec![all[0].clone(), all[2].clone()],
                vec![all[0].clone()],
                Vec::new(),
            ];
            let mut seen = [false; 4];
            let mut last_stage = 0;
            for w in (5..=100_u16).rev() {
                let buf = draw(&make().time_label_place(TimeLabelPlace::Inside), w, 8);
                let row = row_text(&buf, 6);
                // The form full keeps its value label beside the axis.
                let got: Vec<String> = labels_of(&row)
                    .into_iter()
                    .filter(|label| !label.ends_with('%'))
                    .collect();
                let stage = stages.iter().position(|stage| *stage == got).unwrap_or_else(|| {
                    panic!("{form:?} {mode:?} at the width {w}: the row holds a cut label, or a label left in a wrong order. {got:?}")
                });
                assert!(
                    stage >= last_stage,
                    "{form:?} {mode:?} at the width {w}: a label returned after it left. {got:?}"
                );
                if got.is_empty() {
                    assert!(
                        row.contains('─'),
                        "{form:?} {mode:?} at the width {w}: the line stands alone. {row:?}"
                    );
                }
                last_stage = stage;
                seen[stage] = true;
            }
            assert_eq!(seen, [true; 4], "{form:?} {mode:?}: each stage must show.");
        }
    }
}

/// Rule 5 of ADR 0161 in `docs/contributor/adr`: the label column of the
/// form full counts the first time label only below the line. A chart with
/// the time axis inside the plot writes its first time label inside the
/// plot. Its column therefore counts no time label, as the column of the
/// place `none` and of the place `in the line` does.
#[test]
fn the_axis_inside_measures_the_label_column_and_places_the_plot_as_the_place_none_does() {
    let theme = Theme::default();
    let percent = wave(T - 300_000, T);
    let mut bytes = wave(T - 300_000, T);
    bytes[0].fields[1].config.unit = Some("bytes".into());
    let window = TimeWindow {
        from: T - 120_000,
        to: T,
        now: T,
    };
    let area = Rect::new(0, 0, 60, 10);
    for (unit, frames) in [("percent", &percent), ("bytes", &bytes)] {
        for mode in [TimeLabels::FromNow, TimeLabels::Clock] {
            for step in [StepWidth::Exact, StepWidth::Round] {
                let make = |place: TimeLabelPlace| {
                    TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme)
                        .window(window)
                        .time_labels(mode)
                        .step(step)
                        .time_label_place(place)
                };
                let what = format!("{unit} {mode:?} {step:?}");
                let inside = make(TimeLabelPlace::Inside);
                for place in [TimeLabelPlace::Hidden, TimeLabelPlace::InTheLine] {
                    let other = make(place);
                    assert_eq!(
                        inside.measure_label_width(),
                        other.measure_label_width(),
                        "{what} {place:?}"
                    );
                    assert_eq!(
                        inside.measure_label_width_in(area),
                        other.measure_label_width_in(area),
                        "{what} {place:?}"
                    );
                }
                // The line of the value axis stands in the column of the
                // place none, so the plot starts in the same column. The plot
                // ends at the border.
                let line = |buf: &Buffer| (1..60).find(|&x| buf[(x, 1)].symbol() == "│");
                let (below, none, drawn) = (
                    draw(&make(TimeLabelPlace::Below), 60, 10),
                    draw(&make(TimeLabelPlace::Hidden), 60, 10),
                    draw(&inside, 60, 10),
                );
                assert!(line(&none).is_some(), "{what}");
                assert_eq!(line(&drawn), line(&none), "{what}");
                // A clock label holds 8 characters, and a share holds 4. The
                // column below the line holds the clock label less one cell,
                // so the plot of the axis inside starts 3 columns earlier.
                if unit == "percent" && mode == TimeLabels::Clock {
                    let below_width = make(TimeLabelPlace::Below).measure_label_width();
                    assert_eq!(
                        (inside.measure_label_width(), below_width),
                        (4, 7),
                        "{what}"
                    );
                    assert_eq!(
                        line(&drawn).map(|x| x + 3),
                        line(&below),
                        "{what}: the plot takes the cells of the clock label."
                    );
                }
            }
        }
    }
}

#[test]
fn each_old_place_draws_the_rows_of_today_for_a_diverging_chart() {
    let theme = Theme::default();
    let f = download_and_upload();
    // These rows are the rows that the code before ADR 0168 drew.
    let full_below = [
        "    4KiB│   ⣀⣤⣶⡇  ⢀⣤⣶⡇  ⢀⣠⣴⣿",
        "      0B│⣠⣴⣾⣿⣿⣿⣧⣴⣾⣿⣿⣿⣿⣴⣾⣿⣿⣿⣿",
        "        │⠿⣿⣿⡏⠛⠻⠿⣿⣿⡿⠛⠻⠿⣿⣿⣿⠛⠻⠿",
        "    2KiB│  ⠉⠁    ⠈⠁    ⠈⠉   ",
        "        └───────────────────",
        "      -2m        -1m     now",
    ];
    let full_in_the_line = [
        "    4KiB│    ⢀⣴⡇   ⢀⣴⡇   ⢀⣰⣾",
        "        │  ⣠⣾⣿⣿⡇ ⣀⣴⣿⣿⣧ ⢀⣴⣿⣿⣿",
        "      0B│⣠⣾⣿⣿⣿⣿⣧⣾⣿⣿⣿⣿⣿⣼⣿⣿⣿⣿⣿",
        "        │⠿⣿⣿⡏⠛⠻⠿⣿⣿⡿⠛⠻⠿⣿⣿⣿⠛⠻⠿",
        "    2KiB│  ⠉⠁    ⠈⠁    ⠈⠉   ",
        "        └ -2m ── -1m ─── now",
    ];
    let full_none = [
        "    4KiB│    ⢀⣴⡇   ⢀⣴⡇   ⢀⣰⣾",
        "        │  ⣠⣾⣿⣿⡇ ⣀⣴⣿⣿⣧ ⢀⣴⣿⣿⣿",
        "      0B│⣠⣾⣿⣿⣿⣿⣧⣾⣿⣿⣿⣿⣿⣼⣿⣿⣿⣿⣿",
        "        │⣿⣿⣿⡟⠻⢿⣿⣿⣿⣿⠻⢿⣿⣿⣿⣿⠛⠿⣿",
        "        │⠈⠛⠿⠇  ⠈⠙⠻⠇  ⠈⠙⠻⠿   ",
        "    2KiB│                   ",
    ];
    let inside_below = [
        "4KiB ⣀⣤⣴⣾⡇    ⣀⣤⣴⣶⡇    ⣀⣠⣴⣶⣿",
        "⣠⣤⣶⣾⣿⣿⣿⣿⣿⣇⣤⣶⣾⣿⣿⣿⣿⣿⣿⣤⣴⣶⣿⣿⣿⣿⣿⣿",
        "⠿⣿⣿⣿⣿⠙⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠻⠿",
        "2KiB        ⠈⠉       ⠈⠉     ",
        "────────────────────────────",
        "-2m         -1m          now",
    ];
    let inside_in_the_line = [
        "4KiB  ⢀⣠⣶⡇     ⢀⣠⣶⡇      ⣠⣴⣾",
        "   ⣀⣴⣾⣿⣿⣿⡇  ⣀⣤⣾⣿⣿⣿⣧  ⢀⣤⣶⣿⣿⣿⣿",
        "⣠⣴⣿⣿⣿⣿⣿⣿⣿⣧⣴⣿⣿⣿⣿⣿⣿⣿⣿⣴⣾⣿⣿⣿⣿⣿⣿⣿",
        "⠿⣿⣿⣿⣿⠙⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠿⠿⢿⣿⣿⣿⠏⠛⠛⠻⠿",
        "2KiB        ⠈⠉       ⠈⠉     ",
        "-2m ─────── -1m ──────── now",
    ];
    let inside_none = [
        "4KiB  ⢀⣠⣶⡇     ⢀⣠⣶⡇      ⣠⣴⣾",
        "   ⣀⣴⣾⣿⣿⣿⡇  ⣀⣤⣾⣿⣿⣿⣧  ⢀⣤⣶⣿⣿⣿⣿",
        "⣠⣴⣿⣿⣿⣿⣿⣿⣿⣧⣴⣿⣿⣿⣿⣿⣿⣿⣿⣴⣾⣿⣿⣿⣿⣿⣿⣿",
        "⣿⣿⣿⣿⣿⠙⠻⠿⢿⣿⣿⣿⣿⣿⡟⠛⠿⢿⣿⣿⣿⣿⣿⡟⠛⠿⢿⣿",
        "⠈⠉⠛⠿⠿    ⠈⠉⠛⠻⠿     ⠉⠛⠻⠿     ",
        "2KiB                        ",
    ];
    let cases = [
        (ChartAxis::Full, TimeLabelPlace::Below, full_below),
        (ChartAxis::Full, TimeLabelPlace::InTheLine, full_in_the_line),
        (ChartAxis::Full, TimeLabelPlace::Hidden, full_none),
        (ChartAxis::Inside, TimeLabelPlace::Below, inside_below),
        (
            ChartAxis::Inside,
            TimeLabelPlace::InTheLine,
            inside_in_the_line,
        ),
        (ChartAxis::Inside, TimeLabelPlace::Hidden, inside_none),
    ];
    for (axis, place, want) in cases {
        let p = diverging(&f, &theme, axis).time_label_place(place);
        assert_eq!(inner_rows(&draw(&p, 30, 8)), want, "{axis:?} {place:?}");
    }
}

#[test]
fn a_chart_that_draws_no_time_axis_ignores_the_place_inside() {
    let theme = Theme::default();
    let f = wave(0, 120_000);
    let down = download_and_upload();
    for axis in FORMS {
        for panel in [plain(&f, &theme, axis), diverging(&down, &theme, axis)] {
            let panel = panel.time_axis(false);
            assert_eq!(
                draw(&panel_with(&panel, TimeLabelPlace::Inside), 40, 10),
                draw(&panel_with(&panel, TimeLabelPlace::Hidden), 40, 10),
                "{axis:?}"
            );
        }
    }
}

#[test]
fn a_panel_with_the_axis_inside_drawn_twice_into_one_buffer_draws_the_cells_of_one_draw() {
    let theme = Theme::default();
    let two = two_series();
    let down = download_and_upload();
    for form in FORMS {
        for marker in ALL_MARKERS {
            for frames in [&two, &down] {
                let panel = TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme)
                    .marker(marker)
                    .axis(form)
                    .time_label_place(TimeLabelPlace::Inside);
                let once = draw(&panel, 60, 12);
                let mut twice = once.clone();
                panel.render(Rect::new(0, 0, 60, 12), &mut twice);
                assert_eq!(once, twice, "{form:?} {marker:?}");
            }
        }
    }
}

#[test]
fn no_panel_with_the_axis_inside_writes_a_cell_outside_its_area_or_panics() {
    let theme = Theme::default();
    let one = wave(0, 120_000);
    let two = two_series();
    let down = download_and_upload();
    let window = TimeWindow {
        from: 20_000,
        to: 110_000,
        now: 110_000,
    };
    for form in FORMS {
        let panels: [TimeSeriesPanel<'_>; 4] = [
            TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme),
            TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                .window(window)
                .time_labels(TimeLabels::Clock),
            TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme),
            TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme).diverging(true),
        ];
        for panel in panels {
            let panel = panel.axis(form).time_label_place(TimeLabelPlace::Inside);
            for w in 0..=90_u16 {
                for h in 0..=14_u16 {
                    let outer = Rect::new(0, 0, w + 4, h + 4);
                    let mut buf = Buffer::empty(outer);
                    let mark = Style::default().fg(Color::Rgb(9, 8, 7));
                    for y in 0..outer.height {
                        for x in 0..outer.width {
                            buf[(x, y)].set_symbol("#").set_style(mark);
                        }
                    }
                    let before = buf.clone();
                    Widget::render(&panel, Rect::new(2, 2, w, h), &mut buf);
                    for y in 0..outer.height {
                        for x in 0..outer.width {
                            let inside = x >= 2 && x < 2 + w && y >= 2 && y < 2 + h;
                            assert!(
                                inside || buf[(x, y)] == before[(x, y)],
                                "{form:?} {w} by {h} changed the cell ({x}, {y})"
                            );
                        }
                    }
                }
            }
        }
    }
}
