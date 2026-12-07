//! Tests of the forms of the axes that draw the ends of the range inside the
//! plot.
//!
//! ADR 0126 and ADR 0164 in `docs/contributor/adr` record the rules. A chart
//! of the form `inside` or `inside right` draws no column of value labels. It
//! writes the largest value and the smallest value of its range over the first
//! row and over the last row of the plot. The form `full` draws the chart that
//! no form stated. The field `time_labels` sets the time axis, so each test
//! states the pair of the two fields. The pair `Form::InsideAndTime` keeps the
//! line and the labels of the time axis below the plot.

use super::*;
use thunderbox_core::{ChartAxis, Field, Frame, Gradient, StepWidth, TimeLabelPlace};

/// A pair of the field `axis` and the field `time_labels` that a test draws.
///
/// The field `axis` sets the value axis, and the field `time_labels` sets the
/// time axis. A test names the two fields as one pair. The test then draws a
/// chart with the value axis inside the plot and a stated time axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The axis `full`, with the labels of the time axis below the line.
    Full,
    /// The axis `inside`, with no time axis.
    Inside,
    /// The axis `inside right`, with no time axis.
    InsideRight,
    /// The axis `inside`, with the labels of the time axis below the line.
    InsideAndTime,
}

impl Form {
    /// Returns the value of the field `axis` of this pair.
    fn axis(self) -> ChartAxis {
        match self {
            Form::Full => ChartAxis::Full,
            Form::Inside | Form::InsideAndTime => ChartAxis::Inside,
            Form::InsideRight => ChartAxis::InsideRight,
        }
    }

    /// Returns the value of the field `time_labels` of this pair.
    fn place(self) -> TimeLabelPlace {
        match self {
            Form::Full | Form::InsideAndTime => TimeLabelPlace::Below,
            Form::Inside | Form::InsideRight => TimeLabelPlace::Hidden,
        }
    }
}

/// A panel that takes a pair of the two fields.
trait Shaped {
    /// Sets the field `axis` and the field `time_labels` of the pair.
    fn form(self, form: Form) -> Self;
}

impl Shaped for TimeSeriesPanel<'_> {
    fn form(self, form: Form) -> Self {
        self.axis(form.axis()).time_label_place(form.place())
    }
}

/// The three forms that draw the ends inside the plot.
const INSIDE_FORMS: [Form; 3] = [Form::Inside, Form::InsideRight, Form::InsideAndTime];

/// Each marker of the project.
const ALL_MARKERS: [Marker; 6] = [
    Marker::Braille,
    Marker::Octant,
    Marker::HalfBlock,
    Marker::Block,
    Marker::Line,
    Marker::HeavyLine,
];

/// Returns the frames of one series of `count` points, all with the value
/// `value`, in a column of the unit `unit`.
fn flat_frames(unit: &str, value: f64, count: usize) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..count as i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", vec![Some(value); count]);
    field.config.unit = Some(unit.into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns the frames of one series that rises from 0 to `peak`.
fn rising_frames(unit: &str, peak: f64) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..30_i64).map(|i| i * 1000).collect();
    let values = (0..30).map(|i| Some(peak * f64::from(i) / 29.0)).collect();
    let mut field = Field::f64("v", values);
    field.config.unit = Some(unit.into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns the frames of two series with the names `first` and `second`.
fn two_series(first: &str, second: &str) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..40_i64).map(|i| i * 1000).collect();
    let wave = |shift: f64| {
        (0..40)
            .map(|i| Some(50.0 + 30.0 * (f64::from(i) * 0.4 + shift).sin()))
            .collect::<Vec<_>>()
    };
    let mut one = Field::f64(first, wave(0.0));
    let mut two = Field::f64(second, wave(2.0));
    one.config.unit = Some("percent".into());
    two.config.unit = Some("percent".into());
    vec![Frame::new(vec![Field::time("time", stamps), one, two])]
}

/// Returns the frames of a diverging chart: a download above the zero line and
/// an upload below it.
fn download_and_upload() -> Vec<Frame> {
    let stamps: Vec<i64> = (0..30_i64).map(|i| i * 1000).collect();
    let down = (0..30).map(|i| Some(1000.0 * f64::from(i + 1))).collect();
    let up = (0..30).map(|i| Some(300.0 * f64::from(i + 1))).collect();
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

/// Returns the first text of a row that holds no space, read from the left.
fn label_at_the_left(row: &str) -> &str {
    row.split(' ').next().unwrap_or("")
}

/// Returns the last text of a row that holds no space, read from the right.
fn label_at_the_right(row: &str) -> &str {
    row.rsplit(' ').next().unwrap_or("")
}

/// Returns the labels of the column of values of a chart that draws every
/// axis, from the top row to the bottom row. A label has no space at its
/// sides.
fn full_labels(buf: &Buffer) -> Vec<String> {
    let (axis_x, axis_y) = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("A chart of the form full must draw its two axes.");
    (1..=axis_y)
        .map(|y| {
            (1..axis_x)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|label| !label.is_empty())
        .collect()
}

/// Returns `true` when a text holds a letter or a digit.
fn holds_a_label(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphanumeric())
}

/// Returns the top label and the bottom label that a chart of one of the three
/// forms draws. The chart must hold no label in a row between those two rows.
fn ends_of(buf: &Buffer, form: Form) -> (String, String) {
    let rows = inner_rows(buf);
    let last_plot_row = match form {
        Form::InsideAndTime => rows.len() - 3,
        _ => rows.len() - 1,
    };
    for (y, row) in rows.iter().enumerate() {
        if y != 0 && y != last_plot_row && form != Form::InsideAndTime {
            assert!(!holds_a_label(row), "Row {y} holds a label. {row:?}");
        }
    }
    let read = |row: &str| match form {
        Form::InsideRight => label_at_the_right(row).to_string(),
        _ => label_at_the_left(row).to_string(),
    };
    (read(&rows[0]), read(&rows[last_plot_row]))
}

/// Asserts that a panel with the form `full` draws the cells of a panel with
/// no form.
fn assert_the_same<'a>(what: &str, (w, h): (u16, u16), make: &dyn Fn() -> TimeSeriesPanel<'a>) {
    let none = draw(&make(), w, h);
    let full = draw(&make().axis(ChartAxis::Full), w, h);
    assert_eq!(full, none, "{what} at {w} by {h}");
}

#[test]
fn the_form_full_draws_the_chart_that_a_panel_with_no_form_draws() {
    let theme = Theme::default();
    let one = flat_frames("percent", 70.0, 40);
    let wave = rising_frames("percent", 90.0);
    let two = two_series("alpha", "beta");
    let down = download_and_upload();
    let gradient = Gradient::default();
    for (w, h) in [(60, 12), (24, 6), (10, 3)] {
        assert_the_same("one series", (w, h), &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&wave), &theme)
        });
        assert_the_same("one series with the limits", (w, h), &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme).options(from_0_to_100())
        });
        assert_the_same("two series with a fill and a legend", (w, h), &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme).filled(true)
        });
        assert_the_same("a diverging chart", (w, h), &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme).diverging(true)
        });
        assert_the_same("a gradient", (w, h), &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&wave), &theme).gradient(Some(&gradient))
        });
        for marker in ALL_MARKERS {
            assert_the_same(&format!("the marker {marker:?}"), (w, h), &|| {
                TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme).marker(marker)
            });
        }
    }
}

#[test]
fn the_form_inside_writes_the_two_ends_of_the_range_at_the_left_of_the_plot() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .options(from_0_to_100())
        .show_legend(false)
        .form(Form::Inside);
    let want = [
        format!("100% {}", "⣿".repeat(13)),
        "⣿".repeat(18),
        "⣿".repeat(18),
        "⣿".repeat(18),
        format!("0% {}", "⣿".repeat(15)),
    ];
    assert_eq!(inner_rows(&draw(&panel, 20, 7)), want);
}

#[test]
fn the_form_inside_right_writes_the_two_ends_of_the_range_at_the_right_of_the_plot() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .options(from_0_to_100())
        .show_legend(false)
        .form(Form::InsideRight);
    let want = [
        format!("{} 100%", "⣿".repeat(13)),
        "⣿".repeat(18),
        "⣿".repeat(18),
        "⣿".repeat(18),
        format!("{} 0%", "⣿".repeat(15)),
    ];
    assert_eq!(inner_rows(&draw(&panel, 20, 7)), want);
}

#[test]
fn the_axis_inside_with_the_time_axis_below_keeps_the_line_over_the_whole_width() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .options(from_0_to_100())
        .show_legend(false)
        .form(Form::InsideAndTime);
    let rows = inner_rows(&draw(&panel, 20, 8));
    let want = [
        format!("100% {}", "⣿".repeat(13)),
        "⣿".repeat(18),
        "⣿".repeat(18),
        format!("0% {}", "⣿".repeat(15)),
        "─".repeat(18),
    ];
    assert_eq!(rows[..5], want);
    let (first, last) = ("-39s", "now");
    assert!(
        rows[5].starts_with(first) && rows[5].trim_end().ends_with(last),
        "The row of time labels must start with {first} and end with {last}. {:?}",
        rows[5]
    );
}

#[test]
fn no_form_that_draws_the_ends_inside_the_plot_draws_a_line_of_the_value_axis() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for form in INSIDE_FORMS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .form(form);
        for row in inner_rows(&draw(&panel, 40, 10)) {
            assert!(
                !row.contains('│') && !row.contains('└'),
                "{form:?} drew an axis character. {row:?}"
            );
        }
    }
}

#[test]
fn the_plot_takes_the_first_column_and_the_last_column_of_the_inner_area() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for form in INSIDE_FORMS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .show_legend(false)
            .form(form);
        let buf = draw(&panel, 30, 10);
        // The second row holds no label, so each cell of it holds data.
        let row = &inner_rows(&buf)[1];
        assert_eq!(row.chars().count(), 28, "{form:?}");
        assert!(row.chars().all(|c| c == '⣿'), "{form:?} {row:?}");
    }
}

#[test]
fn a_form_without_time_gives_the_plot_the_first_row_and_the_last_row_of_the_inner_area() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for form in [Form::Inside, Form::InsideRight] {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .show_legend(false)
            .form(form);
        let rows = inner_rows(&draw(&panel, 30, 10));
        assert_eq!(rows.len(), 8);
        // The middle column holds no label, so it holds data in each row.
        for (y, row) in rows.iter().enumerate() {
            assert_eq!(row.chars().nth(14), Some('⣿'), "{form:?} row {y}");
        }
    }
}

#[test]
fn the_axis_inside_with_the_time_axis_below_keeps_one_row_for_the_line_and_one_row_for_the_labels()
{
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .options(from_0_to_100())
        .show_legend(false)
        .form(Form::InsideAndTime);
    let rows = inner_rows(&draw(&panel, 30, 10));
    assert_eq!(rows.len(), 8);
    for (y, row) in rows[..6].iter().enumerate() {
        assert_eq!(row.chars().nth(14), Some('⣿'), "row {y}");
    }
    assert_eq!(rows[6], "─".repeat(28));
    assert!(holds_a_label(&rows[7]), "{:?}", rows[7]);
}

/// Asserts one rule for each of the three forms. The two ends of the chart
/// must equal the top label and the bottom label of the same chart with the
/// form `full`.
fn assert_the_ends_equal_the_labels_of_full(
    what: &str,
    make: &dyn Fn() -> TimeSeriesPanel<'static>,
) {
    let full = full_labels(&draw(&make().axis(ChartAxis::Full), 60, 14));
    assert_eq!(
        full.len(),
        3,
        "{what}: the chart full holds 3 labels. {full:?}"
    );
    for form in INSIDE_FORMS {
        let (top, bottom) = ends_of(&draw(&make().form(form), 60, 14), form);
        assert_eq!(top, full[0], "{what}: the top label of {form:?}");
        assert_eq!(bottom, full[2], "{what}: the bottom label of {form:?}");
    }
}

#[test]
fn each_end_reads_as_the_top_label_and_the_bottom_label_of_the_chart_full() {
    let theme: &'static Theme = Box::leak(Box::new(Theme::default()));
    let percent: &'static [Frame] = Box::leak(rising_frames("percent", 63.0).into_boxed_slice());
    let bytes: &'static [Frame] =
        Box::leak(rising_frames("bytes", 3.0 * 1024.0 * 1024.0).into_boxed_slice());
    assert_the_ends_equal_the_labels_of_full("percent", &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(percent), theme).show_legend(false)
    });
    assert_the_ends_equal_the_labels_of_full("bytes with short", &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(bytes), theme)
            .show_legend(false)
            .options(PanelOptions {
                short: Some(true),
                ..PanelOptions::default()
            })
    });
    assert_the_ends_equal_the_labels_of_full("min and max", &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(percent), theme)
            .show_legend(false)
            .options(PanelOptions {
                min: Some(10.0),
                max: Some(90.0),
                ..PanelOptions::default()
            })
    });
}

#[test]
fn the_ends_state_the_two_texts_that_the_unit_gives() {
    let theme = Theme::default();
    let f = rising_frames("percent", 63.0);
    for (form, top, bottom) in [
        (Form::Inside, "100%", "0%"),
        (Form::InsideRight, "100%", "0%"),
        (Form::InsideAndTime, "100%", "0%"),
    ] {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .show_legend(false)
            .form(form);
        let (got_top, got_bottom) = ends_of(&draw(&panel, 40, 12), form);
        assert_eq!((got_top.as_str(), got_bottom.as_str()), (top, bottom));
    }
}

#[test]
fn a_label_and_its_space_take_the_place_that_the_form_states() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    let place = |form: Form| {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .show_legend(false)
            .form(form);
        draw(&panel, 30, 10)
    };
    // The inner area runs from column 1 to column 28, and from row 1 to row 8.
    let left = place(Form::Inside);
    let text: String = (1..=5).map(|x| left[(x, 1)].symbol()).collect();
    assert_eq!(text, "100% ");
    assert_eq!(left[(6, 1)].symbol(), "⣿");
    let text: String = (1..=3).map(|x| left[(x, 8)].symbol()).collect();
    assert_eq!(text, "0% ");
    assert_eq!(left[(4, 8)].symbol(), "⣿");

    let right = place(Form::InsideRight);
    let text: String = (24..=28).map(|x| right[(x, 1)].symbol()).collect();
    assert_eq!(text, " 100%");
    assert_eq!(right[(23, 1)].symbol(), "⣿");
    let text: String = (26..=28).map(|x| right[(x, 8)].symbol()).collect();
    assert_eq!(text, " 0%");
    assert_eq!(right[(25, 8)].symbol(), "⣿");

    let timed = place(Form::InsideAndTime);
    let text: String = (1..=5).map(|x| timed[(x, 1)].symbol()).collect();
    assert_eq!(text, "100% ");
    // The plot ends in row 6, above the line of the time axis in row 7.
    let text: String = (1..=3).map(|x| timed[(x, 6)].symbol()).collect();
    assert_eq!(text, "0% ");
}

#[test]
fn a_label_takes_the_style_of_a_value_label_and_its_space_takes_no_style() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for marker in ALL_MARKERS {
        for form in INSIDE_FORMS {
            let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
                .options(from_0_to_100())
                .show_legend(false)
                .marker(marker)
                .form(form);
            let buf = draw(&panel, 30, 10);
            let start = match form {
                Form::InsideRight => 25,
                _ => 1,
            };
            let space = match form {
                Form::InsideRight => 24,
                _ => 5,
            };
            for x in start..start + 4 {
                let cell = &buf[(x, 1)];
                assert_eq!(Some(cell.fg), theme.muted.fg, "{marker:?} {form:?} {x}");
                assert_eq!(cell.bg, Color::Reset, "{marker:?} {form:?} {x}");
                assert!(
                    "100%".contains(cell.symbol()),
                    "{marker:?} {form:?} {x} {:?}",
                    cell.symbol()
                );
            }
            let cell = &buf[(space, 1)];
            assert_eq!(cell.symbol(), " ", "{marker:?} {form:?}");
            assert_eq!(
                (cell.fg, cell.bg, cell.modifier),
                (
                    Color::Reset,
                    Color::Reset,
                    ratatui_core::style::Modifier::empty()
                ),
                "The space takes no style. {marker:?} {form:?}"
            );
        }
    }
}

#[test]
fn a_diverging_chart_writes_the_two_ends_of_the_chart_full_and_no_label_on_the_zero_line() {
    let theme = Theme::default();
    let f = download_and_upload();
    let make = || {
        TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .show_legend(false)
            .diverging(true)
    };
    let full = full_labels(&draw(&make().axis(ChartAxis::Full), 60, 14));
    assert_eq!(full.len(), 3, "{full:?}");
    let (top, zero, bottom) = (full[0].clone(), full[1].clone(), full[2].clone());
    assert_ne!(top, bottom);
    for form in INSIDE_FORMS {
        let buf = draw(&make().form(form), 60, 14);
        let rows = inner_rows(&buf);
        let read = |row: &str| match form {
            Form::InsideRight => label_at_the_right(row).to_string(),
            _ => label_at_the_left(row).to_string(),
        };
        let last = match form {
            Form::InsideAndTime => rows.len() - 3,
            _ => rows.len() - 1,
        };
        assert_eq!(read(&rows[0]), top, "{form:?}");
        assert_eq!(read(&rows[last]), bottom, "{form:?}");
        // The zero line stands in the middle of the plot. Its row holds no
        // text, and its text of today is not in the chart.
        for row in &rows[1..last] {
            assert!(!holds_a_label(row), "{form:?} {row:?}");
        }
        assert!(
            !rows.iter().any(|row| row.contains(&format!("{zero} "))),
            "{form:?} wrote the zero label {zero}."
        );
    }
}

#[test]
fn a_plot_of_one_row_draws_the_top_label_only() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for form in [Form::Inside, Form::InsideRight] {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .show_legend(false)
            .form(form);
        let rows = inner_rows(&draw(&panel, 30, 3));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].matches('%').count(), 1, "{form:?} {:?}", rows[0]);
        assert!(rows[0].contains("100%"), "{form:?} {:?}", rows[0]);
    }
}

#[test]
fn a_plot_that_is_narrower_than_its_widest_label_and_5_cells_draws_no_label() {
    let theme = Theme::default();
    let f = flat_frames("percent", 100.0, 40);
    for form in INSIDE_FORMS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .show_legend(false)
            .form(form);
        // The widest label is 100%, which holds 4 cells. A plot of 8 cells is
        // too narrow, and a plot of 9 cells holds the labels.
        for row in inner_rows(&draw(&panel, 10, 8)) {
            assert!(!row.contains('%'), "{form:?} {row:?}");
        }
        let rows = inner_rows(&draw(&panel, 11, 8));
        assert!(rows[0].contains("100%"), "{form:?} {:?}", rows[0]);
    }
}

/// Returns the column of the first cell that holds `word` in the first rows of
/// the buffer.
fn column_of(buf: &Buffer, word: &str) -> Option<u16> {
    (0..buf.area.height).find_map(|y| {
        let row: String = (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
        row.find(word).map(|at| row[..at].chars().count() as u16)
    })
}

#[test]
fn the_legend_stands_at_the_top_right_except_for_the_form_inside_right() {
    let theme = Theme::default();
    let f = two_series("alpha", "beta");
    for form in INSIDE_FORMS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .form(form);
        // The legend takes a quarter of the height of the plot at most, so the
        // panel must hold 16 rows for a legend of two series.
        let buf = draw(&panel, 60, 20);
        let at = column_of(&buf, "alpha").expect("The legend must name the series alpha.");
        match form {
            Form::InsideRight => assert!(at < 30, "{form:?} {at}"),
            _ => assert!(at >= 30, "{form:?} {at}"),
        }
    }
}

#[test]
fn the_legend_and_the_two_labels_share_no_cell_and_all_three_show() {
    let theme = Theme::default();
    let f = two_series("alpha", "beta");
    // The legend takes a quarter of the width of the plot at most, and it
    // stands on the side that holds no label. A label and the legend can
    // therefore share a cell in no chart. The label wins in such a cell, because
    // the chart writes it last.
    for form in INSIDE_FORMS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(from_0_to_100())
            .form(form);
        let buf = draw(&panel, 60, 20);
        let rows = inner_rows(&buf);
        let last = match form {
            Form::InsideAndTime => rows.len() - 3,
            _ => rows.len() - 1,
        };
        let label = |row: &str| match form {
            Form::InsideRight => label_at_the_right(row).to_string(),
            _ => label_at_the_left(row).to_string(),
        };
        assert_eq!(label(&rows[0]), "100%", "{form:?}");
        assert_eq!(label(&rows[last]), "0%", "{form:?}");
        assert!(column_of(&buf, "beta").is_some(), "{form:?}");
    }
}

#[test]
fn a_panel_that_shows_a_message_draws_it_as_it_does_with_the_form_full() {
    let theme = Theme::default();
    let empty: Vec<Frame> = Vec::new();
    let data = [
        PanelData::Loading,
        PanelData::Error("the machine did not answer"),
        PanelData::Frames(&empty),
    ];
    for data in data {
        let none = draw(&TimeSeriesPanel::new("p", data, &theme), 40, 8);
        for form in INSIDE_FORMS {
            let panel = TimeSeriesPanel::new("p", data, &theme).form(form);
            assert_eq!(draw(&panel, 40, 8), none, "{form:?}");
        }
    }
}

#[test]
fn the_measurement_of_the_label_column_returns_0_for_each_form_inside_the_plot() {
    let theme = Theme::default();
    let f = rising_frames("bytes", 3.0 * 1024.0 * 1024.0);
    let make = || TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    assert!(make().measure_label_width() > 0);
    for form in INSIDE_FORMS {
        assert_eq!(make().form(form).measure_label_width(), 0, "{form:?}");
        let area = Rect::new(0, 0, 60, 10);
        for step in [StepWidth::Exact, StepWidth::Round] {
            let panel = make()
                .form(form)
                .step(step)
                .window(thunderbox_core::TimeWindow {
                    from: 0,
                    to: 29_000,
                    now: 29_000,
                });
            assert_eq!(panel.measure_label_width_in(area), 0, "{form:?} {step:?}");
        }
    }
}

/// Returns the symbol and the colour of each cell that holds no label.
///
/// The cells start at the second row of the plot and end before its last row.
fn middle_cells(buf: &Buffer, form: Form) -> Vec<(String, Color)> {
    let last = match form {
        Form::InsideAndTime => buf.area.height - 5,
        _ => buf.area.height - 3,
    };
    (2..=last)
        .flat_map(|y| (1..buf.area.width - 1).map(move |x| (x, y)))
        .map(|(x, y)| (buf[(x, y)].symbol().to_string(), buf[(x, y)].fg))
        .collect()
}

#[test]
fn the_fill_the_markers_and_the_gradient_draw_in_the_plot_of_each_form() {
    let theme = Theme::default();
    let rise = rising_frames("percent", 100.0);
    let marked = |cells: &[(String, Color)]| cells.iter().filter(|(s, _)| s != " ").count();
    for form in INSIDE_FORMS {
        let make = || {
            TimeSeriesPanel::new("p", PanelData::Frames(&rise), &theme)
                .options(from_0_to_100())
                .form(form)
        };
        // The fill adds the cells below the line.
        let filled = middle_cells(&draw(&make().filled(true), 40, 14), form);
        let lined = middle_cells(&draw(&make().filled(false), 40, 14), form);
        assert!(marked(&filled) > marked(&lined) + 20, "{form:?}");
        // A marker of a line draws characters of the Unicode block U+2500.
        // A marker of dots draws none.
        let box_drawing = |cells: &[(String, Color)]| {
            cells
                .iter()
                .any(|(s, _)| s.chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c)))
        };
        let line = middle_cells(&draw(&make().marker(Marker::Line), 40, 14), form);
        assert!(box_drawing(&line), "{form:?}");
        assert!(!box_drawing(&filled), "{form:?}");
        // A gradient colours the rows of a chart of one series, one colour for
        // each band.
        let gradient = Gradient::default();
        let flat = flat_frames("percent", 100.0, 40);
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&flat), &theme)
            .options(from_0_to_100())
            .gradient(Some(&gradient))
            .form(form);
        let buf = draw(&panel, 40, 14);
        let (first, last) = (
            middle_cells(&buf, form)[20].1,
            *middle_cells(&buf, form).last().map(|c| &c.1).unwrap(),
        );
        assert_ne!(
            first, last,
            "{form:?} The gradient must change the colour by row."
        );
        // Two series keep the colour of each series.
        let two = two_series("alpha", "beta");
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme)
            .show_legend(false)
            .form(form);
        let colours: std::collections::BTreeSet<String> = middle_cells(&draw(&panel, 60, 14), form)
            .into_iter()
            .filter(|(s, _)| s != " ")
            .map(|(_, c)| format!("{c:?}"))
            .collect();
        assert!(colours.len() >= 2, "{form:?} {colours:?}");
    }
}

/// Asserts that the plot of the pair `Form::InsideAndTime` draws the cells that
/// the chart `full` draws in a plot of the same size.
///
/// That pair keeps the rows of the chart `full`, and it takes no column for the
/// labels. A chart `full` that is wider by the label
/// column and the axis therefore holds a plot of the same size. The first row
/// and the last row of the plot hold the two labels, so the comparison leaves
/// out those rows.
fn assert_the_plot_equals_the_plot_of_full<'a>(
    what: &str,
    (w, h): (u16, u16),
    make: &dyn Fn() -> TimeSeriesPanel<'a>,
) {
    let shift = make().measure_label_width() + 1;
    let full = draw(&make().axis(ChartAxis::Full), w + shift, h);
    let inside = draw(&make().form(Form::InsideAndTime), w, h);
    for y in 2..=h - 5 {
        for x in 1..w - 1 {
            assert_eq!(
                inside[(x, y)],
                full[(x + shift, y)],
                "{what}: the cell ({x}, {y}) of a panel {w} by {h}"
            );
        }
    }
}

#[test]
fn the_plot_of_a_form_draws_the_cells_that_the_chart_full_draws_in_a_plot_of_the_same_size() {
    let theme = Theme::default();
    let one = rising_frames("percent", 90.0);
    let two = two_series("alpha", "beta");
    let down = download_and_upload();
    let gradient = Gradient::default();
    let size = (60, 20);
    assert_the_plot_equals_the_plot_of_full("one series", size, &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme)
    });
    assert_the_plot_equals_the_plot_of_full("limits", size, &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme).options(from_0_to_100())
    });
    assert_the_plot_equals_the_plot_of_full("two series with a legend", size, &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme).filled(true)
    });
    assert_the_plot_equals_the_plot_of_full("a diverging chart", size, &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme).diverging(true)
    });
    assert_the_plot_equals_the_plot_of_full("a gradient", size, &|| {
        TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme).gradient(Some(&gradient))
    });
    for marker in ALL_MARKERS {
        assert_the_plot_equals_the_plot_of_full(&format!("the marker {marker:?}"), size, &|| {
            TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme).marker(marker)
        });
    }
}

#[test]
fn no_form_writes_a_cell_outside_its_area_or_panics_at_any_size_up_to_120_by_12() {
    let theme = Theme::default();
    let one = rising_frames("percent", 80.0);
    let two = two_series("alpha", "beta");
    let down = download_and_upload();
    for form in [
        Form::Full,
        Form::Inside,
        Form::InsideRight,
        Form::InsideAndTime,
    ] {
        let panels: [TimeSeriesPanel<'_>; 3] = [
            TimeSeriesPanel::new("p", PanelData::Frames(&one), &theme).form(form),
            TimeSeriesPanel::new("p", PanelData::Frames(&two), &theme).form(form),
            TimeSeriesPanel::new("p", PanelData::Frames(&down), &theme)
                .diverging(true)
                .form(form),
        ];
        for panel in &panels {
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
                    let area = Rect::new(2, 2, w, h);
                    panel.render(area, &mut buf);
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
