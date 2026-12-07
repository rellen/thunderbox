//! Tests of the time labels that stand in the line of the axis of time.
//!
//! ADR 0142 in `docs/contributor/adr` records the rules. A chart that states
//! [`TimeLabelPlace::InTheLine`] writes its time labels into the line of the
//! axis of time. The row below the line then belongs to the plot. Each value of
//! [`ChartAxis`] reads the place (ADR 0164 in `docs/contributor/adr`).

use super::*;
use thunderbox_core::{ChartAxis, Field, Frame, Gradient, StepWidth, TimeLabelPlace};

/// The two values of the value axis that these tests draw with a time axis.
const FORMS: [ChartAxis; 2] = [ChartAxis::Full, ChartAxis::Inside];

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

/// Returns the frames of one series of the unit `percent` with a point in each
/// second from 0 to 120 seconds. Each point holds the value `value`.
fn two_minutes_of(value: f64) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=120_i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", vec![Some(value); stamps.len()]);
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

/// Returns the frames of two series with the names `alpha` and `beta`.
fn two_series() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..60_i64).map(|i| i * 1000).collect();
    let curve = |shift: f64| {
        (0..60)
            .map(|i| Some(50.0 + 30.0 * (f64::from(i) * 0.3 + shift).sin()))
            .collect::<Vec<_>>()
    };
    let mut one = Field::f64("alpha", curve(0.0));
    let mut two = Field::f64("beta", curve(2.0));
    one.config.unit = Some("percent".into());
    two.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), one, two])]
}

/// Returns the frames of a diverging chart: a download above the zero line and
/// an upload below it.
fn download_and_upload() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..40_i64).map(|i| i * 1000).collect();
    let down = (0..40).map(|i| Some(1000.0 * f64::from(i + 1))).collect();
    let up = (0..40).map(|i| Some(300.0 * f64::from(40 - i))).collect();
    let mut rx = Field::f64("rx", down);
    let mut tx = Field::f64("tx", up);
    rx.config.unit = Some("bytes".into());
    tx.config.unit = Some("bytes".into());
    tx.config.below = Some(true);
    vec![Frame::new(vec![Field::time("time", stamps), rx, tx])]
}

/// Returns the limits 0 and 100.
fn from_0_to_100() -> PanelOptions<'static> {
    PanelOptions {
        min: Some(0.0),
        max: Some(100.0),
        ..PanelOptions::default()
    }
}

/// Draws a panel into a plain buffer.
fn draw(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the text of each row of the inner area, which is the area inside
/// the border.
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
/// line, the corner, and the border.
fn labels_of(row: &str) -> Vec<String> {
    row.split([' ', '─', '└', '│'])
        .filter(|text| !text.is_empty())
        .map(str::to_string)
        .collect()
}

/// Returns a panel of the flat series at 100 percent over 2 minutes.
fn flat_panel<'a>(frames: &'a [Frame], theme: &'a Theme, form: ChartAxis) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .options(from_0_to_100())
        .show_legend(false)
        .axis(form)
}

#[test]
fn the_form_full_writes_the_time_labels_in_the_line_and_the_plot_takes_the_row_below() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    let panel = flat_panel(&f, &theme, ChartAxis::Full).time_label_place(TimeLabelPlace::InTheLine);
    let plot = "⣿".repeat(23);
    let want = [
        format!("100%│{plot}"),
        format!("    │{plot}"),
        format!(" 50%│{plot}"),
        format!("    │{plot}"),
        format!("  0%│{plot}"),
        "    └ -2m ──── -1m ───── now".to_string(),
    ];
    assert_eq!(inner_rows(&draw(&panel, 30, 8)), want);
}

#[test]
fn the_axis_inside_writes_the_time_labels_in_the_line() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    let panel =
        flat_panel(&f, &theme, ChartAxis::Inside).time_label_place(TimeLabelPlace::InTheLine);
    let want = [
        format!("100% {}", "⣿".repeat(23)),
        "⣿".repeat(28),
        "⣿".repeat(28),
        "⣿".repeat(28),
        format!("0% {}", "⣿".repeat(25)),
        "-2m ─────── -1m ──────── now".to_string(),
    ];
    assert_eq!(inner_rows(&draw(&panel, 30, 8)), want);
}

#[test]
fn a_panel_with_two_rows_inside_the_border_draws_a_plot_of_one_row_and_the_line() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    let panel = flat_panel(&f, &theme, ChartAxis::Full).time_label_place(TimeLabelPlace::InTheLine);
    let want = [
        format!("100%│{}", "⣿".repeat(23)),
        "    └ -2m ──── -1m ───── now".to_string(),
    ];
    assert_eq!(inner_rows(&draw(&panel, 30, 4)), want);
}

#[test]
fn a_panel_with_one_row_inside_the_border_draws_the_chart_of_the_labels_below_the_line() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    for form in FORMS {
        let below = draw(&flat_panel(&f, &theme, form), 30, 3);
        let in_line = draw(
            &flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::InTheLine),
            30,
            3,
        );
        assert_eq!(in_line, below, "{form:?}");
    }
}

/// Returns the count of the rows inside the border that hold a mark of the
/// flat series.
fn plot_rows(buf: &Buffer) -> usize {
    inner_rows(buf)
        .iter()
        .filter(|row| row.contains('⣿'))
        .count()
}

#[test]
fn the_plot_takes_the_row_of_the_labels_when_the_area_holds_three_rows_or_more() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    for form in FORMS {
        for h in 3..=14_u16 {
            let below = plot_rows(&draw(&flat_panel(&f, &theme, form), 40, h));
            let in_line = plot_rows(&draw(
                &flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::InTheLine),
                40,
                h,
            ));
            let inner = usize::from(h - 2);
            let want = if inner >= 3 { inner - 1 } else { 1 };
            assert_eq!(in_line, want, "{form:?} at the height {h}");
            let gain = usize::from(inner >= 3);
            assert_eq!(in_line, below + gain, "{form:?} at the height {h}");
        }
    }
}

/// Asserts that a chart with the labels in the line draws the cells of a
/// taller chart. The taller chart writes its labels below the line, and its
/// panel holds one row more. The comparison holds the title row and each row
/// of the plot.
fn assert_the_plot_of_a_taller_panel<'a>(
    what: &str,
    (w, h): (u16, u16),
    make: &dyn Fn() -> TimeSeriesPanel<'a>,
) {
    let in_line = draw(&make().time_label_place(TimeLabelPlace::InTheLine), w, h);
    let below = draw(&make().time_label_place(TimeLabelPlace::Below), w, h + 1);
    for y in 0..h - 2 {
        for x in 0..w {
            assert_eq!(
                in_line[(x, y)],
                below[(x, y)],
                "{what}: the cell ({x}, {y}) of a panel {w} by {h}.\n{}\n\n{}",
                inner_rows(&in_line).join("\n"),
                inner_rows(&below).join("\n")
            );
        }
    }
}

#[test]
fn the_plot_equals_the_plot_of_the_labels_below_the_line_in_a_panel_one_row_taller() {
    let theme = Theme::default();
    let one = wave(0, 120_000);
    let two = two_series();
    let down = download_and_upload();
    let gradient = Gradient::default();
    let window = TimeWindow {
        from: 20_000,
        to: 110_000,
        now: 110_000,
    };
    for form in FORMS {
        for size in [(60, 20), (40, 9), (30, 6), (24, 5)] {
            let what = |text: &str| format!("{form:?}, {text}");
            assert_the_plot_of_a_taller_panel(&what("one series"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme).axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("a window and the limits"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                    .options(from_0_to_100())
                    .window(window)
                    .axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("a round step"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                    .window(window)
                    .step(StepWidth::Round)
                    .axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("a gradient"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                    .options(from_0_to_100())
                    .gradient(Some(&gradient))
                    .axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("two series, a fill, a legend"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme)
                    .filled(true)
                    .axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("two series with no fill"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme)
                    .filled(false)
                    .axis(form)
            });
            assert_the_plot_of_a_taller_panel(&what("a diverging chart"), size, &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme)
                    .diverging(true)
                    .axis(form)
            });
            for marker in ALL_MARKERS {
                let what = |text: &str| format!("{form:?}, {text}, the marker {marker:?}");
                assert_the_plot_of_a_taller_panel(&what("two series"), size, &|| {
                    TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme)
                        .marker(marker)
                        .axis(form)
                });
                assert_the_plot_of_a_taller_panel(&what("a gradient"), size, &|| {
                    TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                        .options(from_0_to_100())
                        .gradient(Some(&gradient))
                        .marker(marker)
                        .axis(form)
                });
                assert_the_plot_of_a_taller_panel(&what("a diverging chart"), size, &|| {
                    TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme)
                        .diverging(true)
                        .marker(marker)
                        .axis(form)
                });
            }
        }
    }
}

#[test]
fn the_bottom_border_stays_whole_and_the_side_borders_stay_beside_the_line() {
    let theme = Theme::default();
    let f = two_minutes_of(60.0);
    for form in FORMS {
        let below = draw(&flat_panel(&f, &theme, form), 40, 10);
        let in_line = draw(
            &flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::InTheLine),
            40,
            10,
        );
        for x in 0..40 {
            assert_eq!(in_line[(x, 9)], below[(x, 9)], "{form:?} the cell ({x}, 9)");
        }
        for y in 0..10 {
            assert_eq!(in_line[(0, y)], below[(0, y)], "{form:?} the cell (0, {y})");
            assert_eq!(
                in_line[(39, y)],
                below[(39, y)],
                "{form:?} the cell (39, {y})"
            );
        }
    }
}

#[test]
fn each_label_and_each_space_take_the_style_that_the_rule_states() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    let below = draw(&flat_panel(&f, &theme, ChartAxis::Full), 30, 8);
    let in_line = draw(
        &flat_panel(&f, &theme, ChartAxis::Full).time_label_place(TimeLabelPlace::InTheLine),
        30,
        8,
    );
    // The row of labels below the line is the row 6. Its first label `-2m`
    // ends below the corner, in the column 5.
    let label_below = &below[(3, 6)];
    assert_eq!(label_below.symbol(), "-");
    // The row of the line is the row 6: `└ -2m ──── -1m ───── now`, from the
    // column 5.
    let line = row_text(&in_line, 6);
    assert_eq!(line, "│    └ -2m ──── -1m ───── now│");
    let plain = Cell::default();
    for x in [6, 10, 15, 19, 25] {
        assert_eq!(
            in_line[(x, 6)],
            plain,
            "The space in the column {x} takes no style."
        );
    }
    for x in [7, 8, 9, 16, 17, 18, 26, 27, 28] {
        let cell = &in_line[(x, 6)];
        assert_eq!(
            (cell.fg, cell.bg, cell.modifier),
            (label_below.fg, label_below.bg, label_below.modifier),
            "The label cell in the column {x} takes the style of a label below the line."
        );
        assert_eq!(Some(cell.fg), theme.muted.fg, "the column {x}");
    }
    let corner = &below[(5, 5)];
    assert_eq!(corner.symbol(), "└");
    assert_eq!(
        in_line[(5, 6)],
        *corner,
        "The corner keeps the cell of today."
    );
    let line_cell = &below[(11, 5)];
    assert_eq!(line_cell.symbol(), "─");
    for x in [11, 12, 13, 14, 20, 21, 22, 23, 24] {
        assert_eq!(
            in_line[(x, 6)],
            *line_cell,
            "The line keeps its cell in the column {x}."
        );
    }
}

/// Returns the labels that a chart writes below the line, and the labels that
/// the same chart writes in the line.
fn both_label_rows<'a>(
    make: &dyn Fn() -> TimeSeriesPanel<'a>,
    form: ChartAxis,
) -> [Vec<String>; 2] {
    let (w, h) = (80, 10);
    let below = draw(&make().axis(form), w, h);
    let in_line = draw(
        &make()
            .axis(form)
            .time_label_place(TimeLabelPlace::InTheLine),
        w,
        h,
    );
    [
        labels_of(&row_text(&below, h - 2)),
        labels_of(&row_text(&in_line, h - 2)),
    ]
}

#[test]
fn the_labels_in_the_line_hold_the_texts_of_the_labels_below_the_line_in_each_mode() {
    let theme = Theme::default();
    let f = wave(T - 300_000, T);
    let live = TimeWindow {
        from: T - 120_000,
        to: T,
        now: T,
    };
    let following = TimeWindow {
        from: T - 180_000,
        to: T - 60_000,
        now: T,
    };
    for form in FORMS {
        let modes: [(&str, TimeWindow, TimeLabels, StepWidth); 5] = [
            ("live", live, TimeLabels::FromNow, StepWidth::Exact),
            (
                "following",
                following,
                TimeLabels::FromNow,
                StepWidth::Exact,
            ),
            ("held", following, TimeLabels::Clock, StepWidth::Exact),
            (
                "live with a round step",
                live,
                TimeLabels::FromNow,
                StepWidth::Round,
            ),
            (
                "held with a round step",
                following,
                TimeLabels::Clock,
                StepWidth::Round,
            ),
        ];
        for (what, window, mode, step) in modes {
            // A clock label in the line takes no cell of the label column. The
            // plot in the line can then hold more columns than the plot below
            // the line (ADR 0161 in `docs/contributor/adr`). A round step then
            // names other moments. Both charts therefore state one width
            // of the label column, and both plots hold the same columns.
            let [below, in_line] = both_label_rows(
                &|| {
                    TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
                        .window(window)
                        .time_labels(mode)
                        .step(step)
                        .label_width(8)
                },
                form,
            );
            assert_eq!(below.len(), 3, "{form:?} {what} {below:?}");
            assert_eq!(in_line, below, "{form:?} {what}");
        }
        let [_, live_labels] = both_label_rows(
            &|| TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).window(live),
            form,
        );
        assert_eq!(live_labels, ["-2m", "-1m", "now"], "{form:?}");
        let [_, following_labels] = both_label_rows(
            &|| TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).window(following),
            form,
        );
        assert_eq!(following_labels, ["-3m", "-2m", "-1m"], "{form:?}");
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
                let buf = draw(&make().time_label_place(TimeLabelPlace::InTheLine), w, 8);
                let got = labels_of(&row_text(&buf, 6));
                let stage = stages.iter().position(|stage| *stage == got).unwrap_or_else(|| {
                    panic!("{form:?} {mode:?} at the width {w}: the row holds a cut label, or a label left in a wrong order. {got:?}")
                });
                assert!(
                    stage >= last_stage,
                    "{form:?} {mode:?} at the width {w}: a label returned after it left. {got:?}"
                );
                last_stage = stage;
                seen[stage] = true;
            }
            assert_eq!(seen, [true; 4], "{form:?} {mode:?}: each stage must show.");
        }
    }
}

#[test]
fn the_places_of_the_labels_follow_the_widths_that_the_rule_states() {
    // The form full: the first label starts one cell after the corner.
    let full = |width: u16| places_in_the_line([3, 3, 3], 10..10 + width, 1);
    assert_eq!(full(23), [Some(11), Some(20), Some(30)]);
    assert_eq!(full(15), [Some(11), Some(16), Some(22)]);
    assert_eq!(full(14), [Some(11), None, Some(21)]);
    assert_eq!(full(9), [Some(11), None, Some(16)]);
    assert_eq!(full(8), [Some(11), None, None]);
    assert_eq!(full(5), [Some(11), None, None]);
    assert_eq!(full(4), [None, None, None]);
    assert_eq!(full(0), [None, None, None]);
    // The axis inside: the first label starts at the first column.
    let inside = |width: u16| places_in_the_line([3, 3, 3], 1..1 + width, 0);
    assert_eq!(inside(28), [Some(1), Some(13), Some(26)]);
    assert_eq!(inside(13), [Some(1), Some(6), Some(11)]);
    assert_eq!(inside(12), [Some(1), None, Some(10)]);
    assert_eq!(inside(8), [Some(1), None, Some(6)]);
    assert_eq!(inside(7), [Some(1), None, None]);
    assert_eq!(inside(4), [Some(1), None, None]);
    assert_eq!(inside(3), [None, None, None]);
    // A wide middle label leaves before a narrow last label.
    let wide = places_in_the_line([8, 8, 3], 0..24, 1);
    assert_eq!(wide, [Some(1), None, Some(21)]);
    // A middle label that is apart from the first label still leaves when it
    // shares a cell with a wide last label.
    assert_eq!(
        places_in_the_line([3, 3, 8], 0..20, 1),
        [Some(1), None, Some(12)]
    );
    assert_eq!(
        places_in_the_line([3, 3, 8], 0..24, 1),
        [Some(1), Some(10), Some(16)]
    );
}

#[test]
fn a_panel_too_narrow_for_one_label_draws_the_line_alone() {
    let theme = Theme::default();
    let f = two_minutes_of(100.0);
    for form in FORMS {
        for w in 6..=40_u16 {
            let panel = flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::InTheLine);
            let buf = draw(&panel, w, 8);
            let line = row_text(&buf, 6);
            if labels_of(&line).is_empty() {
                let inner: String = line.chars().skip(1).take(usize::from(w) - 2).collect();
                let lined = inner.trim_start_matches(' ');
                assert!(
                    !lined.is_empty() && lined.chars().all(|c| c == '─' || c == '└'),
                    "{form:?} at the width {w}: the row must hold the line alone. {line:?}"
                );
            }
        }
        // The plot of the form full in a panel of 8 cells holds 3 columns. The
        // plot of the axis inside in a panel of 5 cells holds 3 columns
        // too. The first label of the form full needs 5 cells, and the first
        // label of the axis inside needs 4 cells.
        let narrow = match form {
            ChartAxis::Full => 8,
            _ => 5,
        };
        let panel = flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::InTheLine);
        assert!(
            labels_of(&row_text(&draw(&panel, narrow, 8), 6)).is_empty(),
            "{form:?}: a panel of {narrow} cells holds no label."
        );
    }
}

#[test]
fn a_panel_that_states_the_labels_below_the_line_draws_the_chart_of_today() {
    let theme = Theme::default();
    // These rows are the rows that the code before ADR 0142 drew.
    let f = two_minutes_of(100.0);
    let plot = "⣿".repeat(23);
    let full = [
        format!("100%│{plot}"),
        format!("    │{plot}"),
        format!(" 50%│{plot}"),
        format!("  0%│{plot}"),
        format!("    └{}", "─".repeat(23)),
        "  -2m         -1m        now".to_string(),
    ];
    let with_time = [
        format!("100% {}", "⣿".repeat(23)),
        "⣿".repeat(28),
        "⣿".repeat(28),
        format!("0% {}", "⣿".repeat(25)),
        "─".repeat(28),
        "-2m         -1m          now".to_string(),
    ];
    for (form, want) in [(ChartAxis::Full, full), (ChartAxis::Inside, with_time)] {
        let panel = flat_panel(&f, &theme, form).time_label_place(TimeLabelPlace::Below);
        assert_eq!(inner_rows(&draw(&panel, 30, 8)), want, "{form:?}");
    }
    let one = wave(0, 120_000);
    let two = two_series();
    let down = download_and_upload();
    let gradient = Gradient::default();
    for form in [ChartAxis::Full, ChartAxis::Inside, ChartAxis::InsideRight] {
        for (w, h) in [(60, 12), (24, 6), (10, 3)] {
            let make = |k: usize| {
                let panel = match k {
                    0 => TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme),
                    1 => TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
                        .gradient(Some(&gradient)),
                    2 => TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme),
                    _ => {
                        TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme).diverging(true)
                    }
                };
                panel.axis(form)
            };
            for k in 0..4 {
                let none = draw(&make(k), w, h);
                let below = draw(&make(k).time_label_place(TimeLabelPlace::Below), w, h);
                assert_eq!(below, none, "{form:?}, panel {k}, at {w} by {h}");
            }
        }
    }
}

/// The first time label of a chart with the labels below the line stands
/// below the label column. A first time label in the line stands to the right
/// of the corner. The label column of a chart with the labels in the line
/// therefore holds the labels of the axis of values alone. The charts of this
/// test declare no limit, so the labels take the width of the format: 4
/// cells for `percent` and 8 cells for `bytes`. ADR 0161 in
/// `docs/contributor/adr` replaces rule 15 of ADR 0142 with this rule.
#[test]
fn the_labels_in_the_line_leave_the_label_column_to_the_labels_of_the_axis_of_values() {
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
    for (frames, values) in [(&percent, 4), (&bytes, 8)] {
        for mode in [TimeLabels::FromNow, TimeLabels::Clock] {
            for step in [StepWidth::Exact, StepWidth::Round] {
                let make = |place: TimeLabelPlace| {
                    TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme)
                        .window(window)
                        .time_labels(mode)
                        .step(step)
                        .time_label_place(place)
                };
                let (below, in_line) =
                    (make(TimeLabelPlace::Below), make(TimeLabelPlace::InTheLine));
                let what = format!("{mode:?} {step:?} {values}");
                let corner = |buf: &Buffer| {
                    (0..buf.area.width)
                        .find(|&x| (0..buf.area.height).any(|y| buf[(x, y)].symbol() == "└"))
                };
                let (a, b) = (draw(&below, 60, 10), draw(&in_line, 60, 10));
                assert_eq!(in_line.measure_label_width(), values, "{what}");
                assert_eq!(in_line.measure_label_width_in(area), values, "{what}");
                assert_eq!(corner(&b), Some(1 + values), "{what}");
                let first = labels_of(&row_text(&a, 8))[0].chars().count() as u16;
                let need = values.max(first - 1);
                assert_eq!(below.measure_label_width_in(area), need, "{what}");
                assert_eq!(corner(&a), Some(1 + need), "{what}");
                if mode == TimeLabels::Clock && values == 4 {
                    assert!(need > values, "{what}: a clock label needs 7 cells.");
                }
            }
        }
    }
}

#[test]
fn a_panel_drawn_twice_into_one_buffer_draws_the_cells_of_one_draw() {
    let theme = Theme::default();
    let two = two_series();
    for form in FORMS {
        for marker in ALL_MARKERS {
            let panel = TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme)
                .marker(marker)
                .axis(form)
                .time_label_place(TimeLabelPlace::InTheLine);
            let once = draw(&panel, 60, 12);
            let mut twice = once.clone();
            panel.render(Rect::new(0, 0, 60, 12), &mut twice);
            assert_eq!(once, twice, "{form:?} {marker:?}");
        }
    }
}

#[test]
fn no_panel_with_the_labels_in_the_line_writes_a_cell_outside_its_area_or_panics() {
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
            let panel = panel.axis(form).time_label_place(TimeLabelPlace::InTheLine);
            for w in 0..=120_u16 {
                for h in 0..=12_u16 {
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
