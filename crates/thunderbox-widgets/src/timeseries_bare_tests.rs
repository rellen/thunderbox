//! Tests of a chart with no border, and of a chart with no axis of time.
//!
//! A strip panel draws several charts inside one border (ADR 0149 in
//! `docs/contributor/adr`). Each chart of the strip draws no border of its
//! own, and only the last chart draws the axis of time. These tests hold the
//! rule of each option: the plot and the label column equal those of the chart
//! of today inside its border.

use super::*;
use ratatui_core::layout::Position;
use ratatui_core::style::Modifier;
use thunderbox_core::{ChartAxis, Field, Frame, Gradient, LabelAlign, StepWidth, TimeLabelPlace};

/// A moment on no round step, in milliseconds after the Unix epoch.
const T: i64 = 1_764_500_123_456;

/// The width of the window of [`window`], in milliseconds.
const SPAN: i64 = 120_000;

/// Returns a window of two minutes that ends at [`T`].
fn window() -> TimeWindow {
    TimeWindow {
        from: T - SPAN,
        to: T,
        now: T,
    }
}

/// Returns a series of the unit `unit` with a point in each second of the
/// window of [`window`]. The series rises and falls between `low` and `high`.
fn wave(name: &str, unit: &str, low: f64, high: f64, shift: f64) -> Field {
    let values = (0..=SPAN / 1000)
        .map(|i| {
            let phase = (i as f64 / 9.0 + shift).sin();
            Some(low + (high - low) * (0.5 + 0.5 * phase))
        })
        .collect();
    let mut field = Field::f64(name, values);
    field.config.unit = Some(unit.into());
    field
}

/// Returns one frame of the fields, with a time column of the window of
/// [`window`].
fn frame(fields: Vec<Field>) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=SPAN / 1000).map(|i| T - SPAN + i * 1000).collect();
    let mut columns = vec![Field::time("time", stamps)];
    columns.extend(fields);
    vec![Frame::new(columns)]
}

/// The frames of each chart of the comparison.
struct Data {
    one: Vec<Frame>,
    two: Vec<Frame>,
    /// Two series with names of one letter, so that ratatui shows their
    /// legend in a narrow chart.
    short_names: Vec<Frame>,
    bytes: Vec<Frame>,
    diverging: Vec<Frame>,
}

impl Data {
    fn new() -> Self {
        let mut out = wave("out", "bytes/s", 0.0, 3.0e5, 1.0);
        out.config.below = Some(true);
        Self {
            one: frame(vec![wave("cpu", "percent", 10.0, 90.0, 0.0)]),
            two: frame(vec![
                wave("user", "percent", 5.0, 40.0, 0.0),
                wave("system", "percent", 2.0, 20.0, 2.0),
            ]),
            short_names: frame(vec![
                wave("u", "percent", 5.0, 40.0, 0.0),
                wave("s", "percent", 2.0, 20.0, 2.0),
            ]),
            bytes: frame(vec![wave("used", "bytes", 1.0e9, 1.6e10, 0.5)]),
            diverging: frame(vec![wave("in", "bytes/s", 0.0, 1.2e6, 0.0), out]),
        }
    }
}

/// One chart of the comparison: a name and the steps that build it.
type Build = for<'a> fn(&'a Data, &'a Theme, &'a Gradient) -> TimeSeriesPanel<'a>;

/// Returns the charts of the comparison. Each chart holds a window.
fn charts() -> Vec<(&'static str, Build)> {
    vec![
        ("one series", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t).window(window())
        }),
        ("one series with no window", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
        }),
        ("a round step", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.bytes), t)
                .window(window())
                .step(StepWidth::Round)
        }),
        ("two filled series", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t).window(window())
        }),
        ("two series of lines", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t)
                .window(window())
                .filled(false)
        }),
        ("a stack", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t)
                .window(window())
                .stack_series(true)
        }),
        ("a diverging chart", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.diverging), t)
                .window(window())
                .diverging(true)
        }),
        ("a gradient", |d, t, g| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .gradient(Some(g))
        }),
        ("the marker half block", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t)
                .window(window())
                .marker(Marker::HalfBlock)
        }),
        ("the marker block", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .marker(Marker::Block)
        }),
        ("the marker octant", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .marker(Marker::Octant)
        }),
        ("the marker line", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t)
                .window(window())
                .marker(Marker::Line)
        }),
        ("the marker heavy line", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.diverging), t)
                .window(window())
                .marker(Marker::HeavyLine)
        }),
        ("labels at the left", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.bytes), t)
                .window(window())
                .value_labels(LabelAlign::Left)
        }),
        ("a held window", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .time_labels(TimeLabels::Clock)
        }),
        ("a label width of 9", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .label_width(9)
        }),
        ("a label width past the third", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.one), t)
                .window(window())
                .label_width(40)
        }),
        ("a legend of short names", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.short_names), t).window(window())
        }),
        ("a legend", |d, t, _| {
            TimeSeriesPanel::new("c", PanelData::Frames(&d.two), t)
                .window(window())
                .show_legend(true)
        }),
    ]
}

/// The forms of the value axis of a chart.
const FORMS: [ChartAxis; 3] = [ChartAxis::Full, ChartAxis::Inside, ChartAxis::InsideRight];

/// The four places of the time labels.
const PLACES: [TimeLabelPlace; 4] = [
    TimeLabelPlace::Below,
    TimeLabelPlace::InTheLine,
    TimeLabelPlace::Hidden,
    TimeLabelPlace::Inside,
];

/// Returns the cells of an area of a buffer, one row at a time.
fn cells(buf: &Buffer, area: Rect) -> Vec<Vec<Cell>> {
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buf[(x, y)].clone())
                .collect()
        })
        .collect()
}

/// What a person sees of one cell: the symbol, the colour of the symbol, the
/// colour of the background, and the modifier.
///
/// A blank cell shows no colour of a symbol and no modifier, so the value
/// holds `None` and no modifier for such a cell. A chart with no axis of time
/// writes blank cells where the chart of today writes no cell. Both draw the
/// same screen.
type Seen = (String, Option<Color>, Color, Modifier);

/// Returns what a person sees of each cell.
fn seen(rows: &[Vec<Cell>]) -> Vec<Vec<Seen>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| {
                    let blank = cell.symbol().trim().is_empty();
                    (
                        cell.symbol().to_string(),
                        (!blank).then_some(cell.fg),
                        cell.bg,
                        if blank {
                            Modifier::empty()
                        } else {
                            cell.modifier
                        },
                    )
                })
                .collect()
        })
        .collect()
}

/// Returns the first cell where two lists of rows look different, with
/// both cells.
fn first_difference(one: &[Vec<Cell>], two: &[Vec<Cell>]) -> String {
    let (a, b) = (seen(one), seen(two));
    for (y, (one, two)) in a.iter().zip(&b).enumerate() {
        for (x, (c, d)) in one.iter().zip(two).enumerate() {
            if c != d {
                return format!("({x}, {y}): {c:?} against {d:?}");
            }
        }
    }
    String::new()
}

/// Returns the theme of the comparison: the default theme with a border of
/// the plain style.
///
/// ratatui draws the box of a legend in the style of the first cell of the
/// area of the chart. That cell is the corner of the border in the chart of
/// today, and a cell of the plot in a chart with no border. The plain border
/// gives both boxes one style.
fn plain_border() -> Theme {
    Theme {
        border: Style::default(),
        ..Theme::default()
    }
}

/// Returns the text of the cells, one line for each row.
fn text_of(rows: &[Vec<Cell>]) -> String {
    rows.iter()
        .map(|row| row.iter().map(Cell::symbol).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Draws a chart with its border into an area of `w + 2` by `h + 2` cells. It
/// returns the cells inside the border: `w` by `h` cells.
fn inside_the_border(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Vec<Vec<Cell>> {
    let area = Rect::new(0, 0, w + 2, h + 2);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    cells(&buf, Rect::new(1, 1, w, h))
}

/// Draws a chart with no border into the cells `1..w + 1` by `1..h + 1` of a
/// buffer of `w + 2` by `h + 2` cells. It returns those cells.
fn with_no_border(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Vec<Vec<Cell>> {
    let mut buf = Buffer::empty(Rect::new(0, 0, w + 2, h + 2));
    let area = Rect::new(1, 1, w, h);
    panel.render(area, &mut buf);
    cells(&buf, area)
}

#[test]
fn a_chart_with_no_border_draws_the_cells_inside_the_border_of_the_chart_of_today() {
    let (data, theme, gradient) = (Data::new(), plain_border(), Gradient::default());
    for (name, build) in charts() {
        for form in FORMS {
            for place in PLACES {
                for (w, h) in [
                    (24, 3),
                    (28, 20),
                    (29, 20),
                    (41, 4),
                    (41, 6),
                    (60, 9),
                    (73, 14),
                ] {
                    let chart = || {
                        build(&data, &theme, &gradient)
                            .axis(form)
                            .time_label_place(place)
                    };
                    let today = inside_the_border(&chart(), w, h);
                    let bare = with_no_border(&chart().border(false), w, h);
                    assert_eq!(
                        text_of(&bare),
                        text_of(&today),
                        "{name}, {form:?}, {place:?}, {w} by {h}: the text"
                    );
                    assert!(
                        seen(&bare) == seen(&today),
                        "{name}, {form:?}, {place:?}, {w} by {h}: the styles {}",
                        first_difference(&bare, &today)
                    );
                }
            }
        }
    }
}

/// A chart keeps each cell of its area that it does not draw. The cells of a
/// buffer that held text before the draw then equal the cells of the chart of
/// today in the same buffer.
#[test]
fn a_chart_with_no_border_keeps_each_cell_that_the_chart_of_today_keeps() {
    let (data, theme, gradient) = (Data::new(), plain_border(), Gradient::default());
    let filled = |w: u16, h: u16| {
        let mut buf = Buffer::empty(Rect::new(0, 0, w, h));
        for y in 0..h {
            for x in 0..w {
                buf[(x, y)].set_symbol("x");
            }
        }
        buf
    };
    for (name, build) in charts() {
        for form in FORMS {
            for place in PLACES {
                let (w, h) = (41, 7);
                let chart = || {
                    build(&data, &theme, &gradient)
                        .axis(form)
                        .time_label_place(place)
                };
                let mut buf = filled(w + 2, h + 2);
                chart().render(Rect::new(0, 0, w + 2, h + 2), &mut buf);
                let today = cells(&buf, Rect::new(1, 1, w, h));
                let mut buf = filled(w + 2, h + 2);
                chart()
                    .border(false)
                    .render(Rect::new(1, 1, w, h), &mut buf);
                let bare = cells(&buf, Rect::new(1, 1, w, h));
                assert_eq!(
                    text_of(&bare),
                    text_of(&today),
                    "{name}, {form:?}, {place:?}"
                );
            }
        }
    }
}

/// A chart with no axis of time gives the rows of that axis to its plot. Take
/// a chart of today with `h` rows of plot and the two rows of the axis of time.
/// Its plot equals the plot of `h` rows of the chart with no axis of time.
#[test]
fn a_chart_with_no_time_axis_draws_the_plot_and_the_label_column_of_the_chart_of_today() {
    let (data, theme, gradient) = (Data::new(), plain_border(), Gradient::default());
    for (name, build) in charts() {
        for form in FORMS {
            for (w, h) in [(24, 1), (24, 2), (41, 3), (41, 5), (60, 9)] {
                // A chart of the form full draws two rows for the axis of time
                // below its plot. A chart with the place none draws no such
                // row, so it keeps every row.
                let (place, extra) = match form {
                    ChartAxis::Full => (TimeLabelPlace::Below, 2),
                    _ => (TimeLabelPlace::Hidden, 0),
                };
                let today = inside_the_border(
                    &build(&data, &theme, &gradient)
                        .axis(form)
                        .time_label_place(place),
                    w,
                    h + extra,
                );
                let today = today[..usize::from(h)].to_vec();
                let bare = with_no_border(
                    &build(&data, &theme, &gradient)
                        .axis(form)
                        .border(false)
                        .time_axis(false),
                    w,
                    h,
                );
                assert_eq!(
                    text_of(&bare),
                    text_of(&today),
                    "{name}, {form:?}, {w} by {h}: the text"
                );
                assert!(
                    seen(&bare) == seen(&today),
                    "{name}, {form:?}, {w} by {h}: the styles {}",
                    first_difference(&bare, &today)
                );
            }
        }
    }
}

/// A chart that draws no axis of time takes the label column of the chart that
/// draws the axis in the same place. With the labels below the line, both
/// count the first time label. With the labels in the line, neither counts
/// it. A strip panel draws the axis under its last chart alone, so each chart
/// of a strip keeps the column of the last chart. ADR 0161 in
/// `docs/contributor/adr` records the rule.
#[test]
fn a_chart_with_no_time_axis_takes_the_label_column_of_the_chart_with_the_axis_in_each_place() {
    let (data, theme, gradient) = (Data::new(), Theme::default(), Gradient::default());
    let line = |rows: &[Vec<Cell>]| rows[0].iter().position(|cell| cell.symbol() == "│");
    for (name, build) in charts() {
        for (place, rows) in [(TimeLabelPlace::Below, 2), (TimeLabelPlace::InTheLine, 1)] {
            let chart = |axis: bool| {
                build(&data, &theme, &gradient)
                    .border(false)
                    .time_axis(axis)
                    .time_label_place(place)
            };
            let bare = with_no_border(&chart(false), 41, 5);
            let axis = with_no_border(&chart(true), 41, 5 + rows);
            assert_eq!(line(&bare), line(&axis), "{name}, {place:?}");
        }
    }
}

/// The measure of a chart with no border equals the measure of the chart of
/// today, whose area is two cells wider.
#[test]
fn a_chart_with_no_border_measures_the_label_width_of_the_chart_of_today() {
    let (data, theme, gradient) = (Data::new(), Theme::default(), Gradient::default());
    for (name, build) in charts() {
        for w in [20, 41, 73, 110] {
            let today =
                build(&data, &theme, &gradient).measure_label_width_in(Rect::new(0, 0, w + 2, 10));
            let bare = build(&data, &theme, &gradient)
                .border(false)
                .measure_label_width_in(Rect::new(0, 0, w, 8));
            let no_time = build(&data, &theme, &gradient)
                .border(false)
                .time_axis(false)
                .measure_label_width_in(Rect::new(0, 0, w, 8));
            assert_eq!(bare, today, "{name}, {w}");
            assert_eq!(
                no_time, today,
                "{name}, {w}: the measure counts the first time label"
            );
        }
    }
}

/// A chart of today needs 3 rows: the border takes 2 of them. A chart with no
/// border draws a plot in an area of one row.
#[test]
fn a_chart_with_no_border_draws_a_plot_in_an_area_of_one_row() {
    let (data, theme) = (Data::new(), Theme::default());
    let chart = TimeSeriesPanel::new("c", PanelData::Frames(&data.one), &theme)
        .window(window())
        .border(false)
        .time_axis(false);
    let row = text_of(&with_no_border(&chart, 30, 1));
    assert!(
        row.contains('│') && row.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)),
        "The row must hold the axis and the dots of the plot. {row:?}"
    );
}

/// The line of the axis of time stands in the last row of the area, and it
/// holds the time labels. The chart draws no cell below its area.
#[test]
fn a_chart_with_no_border_writes_its_time_labels_in_the_last_row_of_its_area() {
    let (data, theme) = (Data::new(), Theme::default());
    let chart = TimeSeriesPanel::new("c", PanelData::Frames(&data.one), &theme)
        .window(window())
        .border(false)
        .time_label_place(TimeLabelPlace::InTheLine);
    let mut buf = Buffer::empty(Rect::new(0, 0, 40, 8));
    for x in 0..40 {
        buf[(x, 6)].set_symbol("x");
    }
    chart.render(Rect::new(0, 0, 40, 6), &mut buf);
    let rows: Vec<String> = (0..8)
        .map(|y| (0..40).map(|x| buf[(x, y)].symbol()).collect())
        .collect();
    assert!(
        rows[5].contains('└') && rows[5].contains("-2m") && rows[5].contains("now"),
        "The last row must hold the line and the labels. {rows:#?}"
    );
    assert_eq!(
        rows[6],
        "x".repeat(40),
        "The chart must keep the row below its area."
    );
    assert_eq!(
        rows[7],
        " ".repeat(40),
        "The chart must draw no cell below its area."
    );
}

/// The default of each option draws the chart of today.
#[test]
fn a_chart_that_states_a_border_and_an_axis_of_time_draws_the_chart_of_today() {
    let (data, theme, gradient) = (Data::new(), Theme::default(), Gradient::default());
    for (name, build) in charts() {
        let draw = |panel: TimeSeriesPanel<'_>| {
            let area = Rect::new(0, 0, 41, 8);
            let mut buf = Buffer::empty(area);
            panel.render(area, &mut buf);
            buf
        };
        assert_eq!(
            draw(build(&data, &theme, &gradient).border(true).time_axis(true)),
            draw(build(&data, &theme, &gradient)),
            "{name}"
        );
    }
}

/// The chart draws only inside its area, and it panics at no size. Each cell
/// outside the area keeps its symbol.
#[test]
fn a_chart_with_no_border_draws_inside_its_area_at_every_size() {
    let (data, theme, gradient) = (Data::new(), Theme::default(), Gradient::default());
    let builds = charts();
    for w in 0..=50_u16 {
        for h in 0..=10_u16 {
            for form in FORMS {
                for place in PLACES {
                    for time_axis in [true, false] {
                        let (name, build) =
                            &builds[(usize::from(w) + usize::from(h)) % builds.len()];
                        let mut buf = Buffer::empty(Rect::new(0, 0, w + 4, h + 4));
                        for y in 0..h + 4 {
                            for x in 0..w + 4 {
                                buf[(x, y)].set_symbol("x");
                            }
                        }
                        let area = Rect::new(2, 2, w, h);
                        build(&data, &theme, &gradient)
                            .axis(form)
                            .time_label_place(place)
                            .border(false)
                            .time_axis(time_axis)
                            .render(area, &mut buf);
                        for y in 0..h + 4 {
                            for x in 0..w + 4 {
                                if !area.contains(Position::new(x, y)) {
                                    assert_eq!(
                                        buf[(x, y)].symbol(),
                                        "x",
                                        "{name}, {form:?}, {place:?}, {time_axis}, {w} by {h}: \
                                         the cell ({x}, {y})"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A chart that draws a message in place of a plot draws it in the middle of
/// its area. The place of the time labels changes nothing there.
#[test]
fn a_chart_with_no_border_writes_a_message_in_the_middle_of_its_area() {
    let theme = Theme::default();
    let none: Vec<Frame> = Vec::new();
    for data in [
        PanelData::Loading,
        PanelData::Error("The source is down."),
        PanelData::Frames(&none),
    ] {
        for h in 1..=6 {
            let chart = |place| {
                TimeSeriesPanel::new("c", data, &theme)
                    .window(window())
                    .border(false)
                    .time_label_place(place)
            };
            let text = |place| text_of(&with_no_border(&chart(place), 30, h));
            let below = text(TimeLabelPlace::Below);
            assert_eq!(text(TimeLabelPlace::InTheLine), below, "{data:?}, {h}");
            assert!(
                below
                    .lines()
                    .nth(usize::from(h / 2))
                    .is_some_and(|row| row.trim() != ""),
                "The middle row must hold the message. {below:?}"
            );
        }
    }
}
