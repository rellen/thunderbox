//! Tests of the rule that a chart keeps its shape while its window moves.
//!
//! ADR 0113 in `docs/contributor/adr` records the rule. A time series panel
//! puts each point on a grid of time that does not move with the window. The
//! column of dots of one moment then holds the same dots in each frame, until
//! the moment leaves the plot.

use super::*;
use ratatui_core::symbols::pixel::OCTANTS;
use thunderbox_core::{ChartAxis, Field, Frame, StepWidth, TimeLabelPlace};

/// The first moment of the samples, in milliseconds after the Unix epoch. The
/// moment is on no round step, so a grid that starts at a window shows.
const START: i64 = 1_764_500_000_337;

/// One chart of the tests.
#[derive(Clone, Copy)]
struct Case {
    marker: Marker,
    filled: bool,
    /// The count of the series.
    series: usize,
    /// The count of the series that draw below a zero line. They are the last
    /// series of the chart. A count of 0 gives a chart that does not diverge.
    below: usize,
    /// States whether the samples are 1,000 to 1,100 milliseconds apart. The
    /// other samples are 1,000 milliseconds apart.
    loose: bool,
    /// States whether each fifth sample of a part of the series is a hole.
    holes: bool,
    /// The form of the step of the grid of time.
    step: StepWidth,
    /// The form of the axes.
    axis: ChartAxis,
    /// The place of the labels of the axis of time.
    time_labels: TimeLabelPlace,
    /// States whether the chart stacks its series (ADR 0140).
    stacked: bool,
    /// States whether each series after the first takes moments of its own:
    /// 400 milliseconds after the moments of the first series, in a frame of
    /// its own.
    shifted: bool,
    /// States whether each 17th sample of the first series is a spike of
    /// 400, far above each other value.
    spikes: bool,
    /// The percentile that sets the top of the axis of values (ADR 0157). A
    /// case with a percentile states no `max`.
    percentile: Option<f64>,
}

impl Case {
    /// Returns a filled chart of one series with samples at an even distance.
    fn of(marker: Marker) -> Self {
        Self {
            marker,
            filled: true,
            series: 1,
            below: 0,
            loose: false,
            holes: false,
            step: StepWidth::Exact,
            axis: ChartAxis::Full,
            time_labels: TimeLabelPlace::Below,
            stacked: false,
            shifted: false,
            spikes: false,
            percentile: None,
        }
    }

    /// Returns `true` when two series of the chart can draw in one cell. Such
    /// a chart moves by whole cells.
    fn shares_cells(self) -> bool {
        self.below >= 2 || self.series - self.below >= 2
    }
}

/// Each marker of the project.
const MARKERS: [Marker; 6] = [
    Marker::Braille,
    Marker::Octant,
    Marker::HalfBlock,
    Marker::Block,
    Marker::Line,
    Marker::HeavyLine,
];

/// Returns the moment of sample `k`.
fn moment(k: i64, loose: bool) -> i64 {
    // The offset of a loose sample is a fixed part of 100 milliseconds for
    // each sample, so each frame holds the same moments.
    let offset = if loose { (k * 37).rem_euclid(100) } else { 0 };
    START + k * 1000 + if loose { k * 50 } else { 0 } + offset
}

/// Returns the value of sample `k` of series `s`.
fn value(k: i64, s: usize) -> f64 {
    let k = k as f64;
    let s = s as f64;
    50.0 + 30.0 * (k * (0.31 + 0.2 * s)).sin() + 15.0 * (k * 1.7 + s).sin()
}

/// The value of a spike of a case that states `spikes`. Each other value
/// lies between 5 and 95.
const SPIKE: f64 = 400.0;

/// Returns the frames of a window that ends at the moment of sample `newest`.
/// The frames hold each sample of the window and one sample before it.
fn frames_of(case: Case, from: i64, newest: i64) -> Vec<Frame> {
    let first = (0..=newest)
        .find(|k| moment(*k, case.loose) >= from)
        .unwrap_or(0);
    let inside: Vec<i64> = (first.saturating_sub(1)..=newest).collect();
    let stamps: Vec<i64> = inside.iter().map(|k| moment(*k, case.loose)).collect();
    let mut fields = vec![Field::time("time", stamps.clone())];
    let mut frames = Vec::new();
    for s in 0..case.series {
        let values = inside
            .iter()
            .map(|k| {
                // A hole belongs to its sample, so each frame holds the same
                // holes at the same moments.
                let hole = case.holes && (130..140).contains(k) && k % 5 != 0;
                let spike = case.spikes && s == 0 && k % 17 == 0;
                (!hole).then(|| if spike { SPIKE } else { value(*k, s) })
            })
            .collect();
        let mut field = Field::f64(format!("s{s}"), values);
        if s >= case.series - case.below {
            field.config.below = Some(true);
        }
        if case.shifted && s > 0 {
            let later = stamps.iter().map(|t| t + 400).collect();
            frames.push(Frame::new(vec![Field::time("time", later), field]));
        } else {
            fields.push(field);
        }
    }
    frames.insert(0, Frame::new(fields));
    frames
}

/// Draws a panel into a plain buffer.
fn render(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the place of the corner where the two axes meet.
fn corner(buf: &Buffer) -> (u16, u16) {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.")
}

/// Returns the columns and the rows of the cells that a case compares.
///
/// A chart of the form `full` has its plot inside the two axes. A chart with an
/// axis inside the plot writes a label over the first row of the plot and a
/// label over the last row. Those labels do not move with the chart, so the
/// comparison leaves out the cells of those two rows.
///
/// The time axis takes rows from the plot:
///
/// - The labels below the line take two rows.
/// - The labels in the line take one row.
/// - The place `none` takes no row.
/// - The place `inside` takes no row. It writes the line and its labels over
///   the last row of the plot, and the bottom label stands in the row above
///   it. The comparison skips both rows.
///
/// ADR 0142, ADR 0164, and ADR 0168 in `docs/contributor/adr` state the
/// rules.
fn compared_cells(
    buf: &Buffer,
    axis: ChartAxis,
    place: TimeLabelPlace,
) -> (Range<u16>, Range<u16>) {
    let (w, h) = (buf.area.width, buf.area.height);
    match (axis, place) {
        (ChartAxis::Full, _) => {
            let (axis_x, axis_y) = corner(buf);
            (axis_x + 1..w - 1, 1..axis_y)
        }
        (_, TimeLabelPlace::Hidden) => (1..w - 1, 2..h - 2),
        (_, TimeLabelPlace::Inside) => (1..w - 1, 2..h - 3),
        (_, TimeLabelPlace::InTheLine) => (1..w - 1, 2..h - 3),
        (_, TimeLabelPlace::Below) => (1..w - 1, 2..h - 4),
    }
}

/// Returns the dots of the left column and of the right column of one cell,
/// as two masks of four rows. A marker of one column of dots for each cell
/// returns `None`.
fn halves(symbol: &str, marker: Marker) -> Option<[u8; 2]> {
    let c = symbol.chars().next()?;
    match marker {
        Marker::Braille => {
            let bits = if ('\u{2800}'..='\u{28FF}').contains(&c) {
                c as u32 - 0x2800
            } else {
                0
            };
            let side = |masks: [u32; 4]| {
                masks.iter().enumerate().fold(0_u8, |all, (row, bit)| {
                    all | (u8::from(bits & bit != 0) << row)
                })
            };
            Some([
                side([0x01, 0x02, 0x04, 0x40]),
                side([0x08, 0x10, 0x20, 0x80]),
            ])
        }
        Marker::Octant => {
            // The table holds the characters in the order of their pattern.
            // Bit `2 * row + column` is the dot of that row and that column.
            let bits = OCTANTS.iter().position(|o| *o == c).unwrap_or(0);
            let side = |column: usize| {
                (0..4).fold(0_u8, |all, row| {
                    all | (u8::from(bits & (1 << (2 * row + column)) != 0) << row)
                })
            };
            Some([side(0), side(1)])
        }
        Marker::HalfBlock | Marker::Block | Marker::Line | Marker::HeavyLine => None,
    }
}

/// Returns one text for each unit of the plot, from the oldest to the newest.
///
/// A unit is one column of dots. It is one column of cells when `by_cells` is
/// true, and for a marker that holds one column of dots in each cell. Two
/// units with the same text show the same picture.
fn units(buf: &Buffer, marker: Marker, by_cells: bool) -> Vec<String> {
    units_in(
        buf,
        marker,
        by_cells,
        compared_cells(buf, ChartAxis::Full, TimeLabelPlace::Below),
    )
}

/// Returns the units of the cells that `cells` names. [`units`] describes the
/// units.
fn units_in(
    buf: &Buffer,
    marker: Marker,
    by_cells: bool,
    cells: (Range<u16>, Range<u16>),
) -> Vec<String> {
    let (columns, rows) = cells;
    let mut out = Vec::new();
    for x in columns {
        let split = !by_cells && marker.horizontal_subcells() == 2;
        if split {
            let mut sides = [String::new(), String::new()];
            for y in rows.clone() {
                let cell = &buf[(x, y)];
                let masks = halves(cell.symbol(), marker).unwrap_or([0, 0]);
                for (side, mask) in sides.iter_mut().zip(masks) {
                    side.push_str(&format!("{mask:x}"));
                }
            }
            out.extend(sides);
        } else {
            let mut unit = String::new();
            for y in rows.clone() {
                let cell = &buf[(x, y)];
                unit.push_str(&format!("{}{:?}{:?};", cell.symbol(), cell.fg, cell.bg));
            }
            out.push(unit);
        }
    }
    out
}

/// Returns the count of the cells inside the axes that hold a mark.
fn marks(buf: &Buffer) -> usize {
    marks_in(
        buf,
        compared_cells(buf, ChartAxis::Full, TimeLabelPlace::Below),
    )
}

/// Returns the count of the cells of `cells` that hold a mark.
fn marks_in(buf: &Buffer, cells: (Range<u16>, Range<u16>)) -> usize {
    let (columns, rows) = cells;
    columns
        .flat_map(|x| rows.clone().map(move |y| (x, y)))
        .filter(|&at| buf[at].symbol() != " ")
        .count()
}

/// Returns the count of the units that differ between two frames, after the
/// best whole shift. The count leaves out the 2 oldest units and the 2 newest
/// units. The second number is the shift.
fn changed(before: &[String], now: &[String], shifts: usize) -> (usize, usize) {
    let n = before.len().min(now.len());
    (0..=shifts)
        .map(|shift| {
            let count = (shift + 2..n - 2)
                .filter(|&j| before[j] != now[j - shift])
                .count();
            (count, shift)
        })
        .min()
        .expect("The list of shifts holds one shift or more.")
}

/// Returns the panel of one frame of a case. The window is 90 seconds wide.
fn panel_of<'a>(
    case: Case,
    frames: &'a [Frame],
    theme: &'a Theme,
    window: TimeWindow,
) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .options(PanelOptions {
            min: (case.below == 0).then_some(0.0),
            // A stack reaches the sum of its series, and each series stays
            // below 100. A case with a percentile states no max, because the
            // percentile sets the top.
            max: case.percentile.is_none().then_some(if case.stacked {
                100.0 * case.series as f64
            } else {
                100.0
            }),
            ..Default::default()
        })
        .max_percentile(case.percentile)
        .marker(case.marker)
        .filled(case.filled)
        .show_legend(false)
        .window(window)
        .step(case.step)
        .axis(case.axis)
        .time_label_place(case.time_labels)
        .stack_series(case.stacked)
}

/// Draws 30 frames of a case while a window of 90 seconds moves by one sample
/// for each frame. Returns three values:
///
/// - the count of the units that change between two frames;
/// - the count of the cells that hold a mark in the last frame;
/// - the shift of each pair of frames.
fn units_that_change_while_the_window_moves(case: Case) -> (usize, usize, Vec<usize>) {
    let theme = Theme::default();
    let by_cells = case.shares_cells();
    let mut before: Option<Vec<String>> = None;
    let mut total = 0;
    let mut marked = 0;
    let mut shifts = Vec::new();
    for frame in 0..30_i64 {
        let newest = 120 + frame;
        let to = moment(newest, case.loose);
        let from = to - 90_000;
        // A plot with a round step shows a little more than the window. The
        // frames then hold the samples of that part too. The oldest sample of
        // the frames therefore lies outside the plot, as it does with the
        // exact step.
        let oldest = match case.step {
            StepWidth::Exact => from,
            StepWidth::Round => from - 30_000,
        };
        let frames = frames_of(case, oldest, newest);
        let window = TimeWindow { from, to, now: to };
        let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
        let cells = compared_cells_of(&buf, case);
        let now = units_in(&buf, case.marker, by_cells, cells.clone());
        marked = marks_in(&buf, cells);
        if let Some(before) = &before {
            let (count, shift) = changed(before, &now, 4);
            total += count;
            shifts.push(shift);
        }
        before = Some(now);
    }
    assert!(
        shifts.iter().any(|shift| *shift > 0),
        "The chart must move while the window moves. {shifts:?}"
    );
    (total, marked, shifts)
}

/// Asserts the rule for one case: no unit changes while the window moves.
/// Returns the shift of each pair of frames.
fn assert_steady(case: Case, what: &str) -> Vec<usize> {
    let (changed, marked, shifts) = units_that_change_while_the_window_moves(case);
    assert!(marked > 30, "{what}: the chart must hold marks. {marked}");
    assert_eq!(
        changed, 0,
        "{what}: no unit can change while the window moves. The shifts were {shifts:?}."
    );
    shifts
}

/// The rule that the user asked for: at one scale, a sample keeps its shape
/// while it moves to the left.
#[test]
fn a_moment_keeps_its_column_of_dots_while_the_window_moves() {
    let (changed, marked, shifts) =
        units_that_change_while_the_window_moves(Case::of(Marker::Braille));
    assert!(marked > 50, "The chart must hold marks. {marked}");
    assert_eq!(changed, 0, "No column of dots can change its dots.");
    // A window of 90 seconds on 108 columns of dots moves 1.2 columns for
    // each sample, so the chart moves 1 or 2 columns of dots.
    assert!(
        shifts.iter().all(|shift| (1..=2).contains(shift)),
        "{shifts:?}"
    );
    assert!(shifts.contains(&1) && shifts.contains(&2), "{shifts:?}");
}

#[test]
fn each_marker_keeps_each_column_of_a_filled_chart_and_of_a_chart_with_no_fill() {
    for marker in MARKERS {
        for filled in [true, false] {
            let case = Case {
                filled,
                ..Case::of(marker)
            };
            assert_steady(case, &format!("{marker:?}, filled {filled}"));
        }
    }
}

#[test]
fn a_chart_of_two_series_keeps_each_cell_and_moves_by_whole_cells() {
    for marker in MARKERS {
        for filled in [true, false] {
            let case = Case {
                filled,
                series: 2,
                ..Case::of(marker)
            };
            assert_steady(case, &format!("{marker:?}, filled {filled}"));
        }
    }
}

#[test]
fn a_diverging_chart_with_one_series_on_each_side_keeps_each_column_of_dots() {
    for marker in MARKERS {
        let case = Case {
            series: 2,
            below: 1,
            ..Case::of(marker)
        };
        assert!(!case.shares_cells());
        let shifts = assert_steady(case, &format!("{marker:?}"));
        // The two sides share no cell, so the chart moves by one column of
        // dots. A chart that moves by whole cells moves an even count of
        // columns of dots.
        if marker.horizontal_subcells() == 2 {
            assert!(
                shifts.iter().any(|shift| shift % 2 == 1),
                "{marker:?}: {shifts:?}"
            );
        }
    }
}

#[test]
fn a_diverging_chart_with_two_series_on_one_side_keeps_each_cell() {
    for marker in MARKERS {
        let case = Case {
            series: 3,
            below: 1,
            ..Case::of(marker)
        };
        assert!(case.shares_cells());
        assert_steady(case, &format!("{marker:?}"));
    }
}

#[test]
fn a_stacked_chart_of_two_series_keeps_each_cell_and_moves_by_whole_cells() {
    for marker in MARKERS {
        let case = Case {
            series: 2,
            stacked: true,
            ..Case::of(marker)
        };
        // The case compares whole cells, so a move by one column of dots
        // would change the cells.
        assert!(case.shares_cells());
        assert_steady(case, &format!("{marker:?}"));
    }
}

#[test]
fn a_stacked_chart_of_three_series_with_holes_keeps_each_cell() {
    for marker in [Marker::Braille, Marker::HalfBlock, Marker::Line] {
        let case = Case {
            series: 3,
            holes: true,
            stacked: true,
            ..Case::of(marker)
        };
        assert_steady(case, &format!("{marker:?}"));
    }
}

#[test]
fn a_stacked_chart_of_series_on_different_moments_keeps_each_cell() {
    for marker in [Marker::Braille, Marker::Octant, Marker::HalfBlock] {
        for loose in [false, true] {
            let case = Case {
                series: 2,
                stacked: true,
                shifted: true,
                loose,
                ..Case::of(marker)
            };
            assert_steady(case, &format!("{marker:?}, loose {loose}"));
        }
    }
}

#[test]
fn a_stacked_chart_of_one_series_keeps_each_column_of_dots() {
    let case = Case {
        stacked: true,
        ..Case::of(Marker::Braille)
    };
    assert!(!case.shares_cells());
    let shifts = assert_steady(case, "one series");
    assert!(
        shifts.iter().any(|shift| shift % 2 == 1),
        "A chart of one series moves by one column of dots. {shifts:?}"
    );
}

#[test]
fn samples_at_an_uneven_distance_keep_each_column_of_dots() {
    for marker in MARKERS {
        let case = Case {
            loose: true,
            ..Case::of(marker)
        };
        assert_steady(case, &format!("{marker:?}"));
    }
}

#[test]
fn a_series_with_holes_keeps_each_column_of_dots() {
    for filled in [true, false] {
        let case = Case {
            filled,
            holes: true,
            ..Case::of(Marker::Braille)
        };
        assert_steady(case, &format!("filled {filled}"));
    }
}

#[test]
fn a_round_step_moves_the_chart_by_one_column_for_each_sample() {
    // 90 seconds on about 106 columns of dots need 0.85 seconds for each
    // column, so the round step is 1 second. A sample of each second then
    // moves one column of dots.
    let case = Case {
        step: StepWidth::Round,
        ..Case::of(Marker::Braille)
    };
    let (changed, marked, shifts) = units_that_change_while_the_window_moves(case);
    assert!(marked > 50, "{marked}");
    assert_eq!(changed, 0);
    assert!(shifts.iter().all(|shift| *shift == 1), "{shifts:?}");
}

/// Returns the text of the row that holds the labels of the axis of time.
fn time_labels_of(buf: &Buffer) -> String {
    let (_, axis_y) = corner(buf);
    (0..buf.area.width)
        .map(|x| buf[(x, axis_y + 1)].symbol().to_string())
        .collect()
}

/// Returns the frames of the samples `first` to `last` of one series.
fn samples(first: i64, last: i64) -> Vec<Frame> {
    let stamps: Vec<i64> = (first..=last).map(|k| moment(k, false)).collect();
    let values = (first..=last).map(|k| Some(value(k, 0))).collect();
    vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("s0", values),
    ])]
}

#[test]
fn a_held_window_that_a_person_moves_keeps_each_column_of_dots() {
    // The frames hold the same samples for both windows, as a data source
    // with a history does. The window moves by a quarter of its width.
    let theme = Theme::default();
    let case = Case::of(Marker::Braille);
    let frames = samples(0, 200);
    let draw = |to: i64| {
        let window = TimeWindow {
            from: to - 90_000,
            to,
            now: moment(200, false),
        };
        let panel = panel_of(case, &frames, &theme, window).time_labels(TimeLabels::Clock);
        units(&render(&panel, 60, 14), case.marker, false)
    };
    let before = draw(moment(150, false));
    let after = draw(moment(150, false) + 22_500);
    let (count, shift) = changed(&before, &after, 40);
    assert_eq!(count, 0, "The shift was {shift}.");
    // 22.5 seconds are a quarter of the window, so the chart moves a quarter
    // of the columns of dots of its plot.
    assert_eq!(
        before.len() % 4,
        0,
        "The plot holds {} columns.",
        before.len()
    );
    assert_eq!(shift, before.len() / 4);
}

#[test]
fn the_labels_of_the_axis_of_time_name_the_two_ends_of_the_window() {
    let theme = Theme::default();
    let case = Case::of(Marker::Braille);
    let mut rows = Vec::new();
    for frame in 0..10_i64 {
        let to = moment(120 + frame, false);
        let frames = frames_of(case, to - 90_000, 120 + frame);
        let window = TimeWindow {
            from: to - 90_000,
            to,
            now: to,
        };
        let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
        rows.push(time_labels_of(&buf));
    }
    assert!(rows.iter().all(|row| row == &rows[0]), "{rows:#?}");
    for label in ["-90s", "-45s", "now"] {
        assert!(
            rows[0].contains(label),
            "The axis must hold {label}. {:?}",
            rows[0]
        );
    }
}

#[test]
fn a_point_outside_the_window_does_not_widen_the_axis_of_time() {
    let theme = Theme::default();
    let case = Case::of(Marker::Braille);
    let to = moment(150, false);
    let window = TimeWindow {
        from: to - 90_000,
        to,
        now: to,
    };
    // The second list of frames holds 30 samples before the window, and 5
    // samples after it.
    let inside = frames_of(case, window.from, 150);
    let wider = samples(30, 155);
    let draw = |frames: &[Frame]| render(&panel_of(case, frames, &theme, window), 60, 14);
    let (a, b) = (draw(&inside), draw(&wider));
    assert_eq!(time_labels_of(&a), time_labels_of(&b));
    assert_eq!(corner(&a), corner(&b));
    let (a, b) = (units(&a, case.marker, false), units(&b, case.marker, false));
    assert_eq!(a.len(), b.len());
    // The oldest column and the newest column of the plot can hold the end of
    // a line to a point outside the plot.
    assert_eq!(a[2..a.len() - 2], b[2..b.len() - 2]);
}

#[test]
fn a_filled_chart_shows_the_largest_sample_of_a_step() {
    // 20 samples lie in each second, and each tenth sample is a peak. One step
    // of the plot is wider than the distance between two peaks, so each step
    // holds several samples and a peak.
    let theme = Theme::default();
    let to = START + 90_000;
    let window = TimeWindow {
        from: START,
        to,
        now: to,
    };
    let frames_with = |low: f64| {
        let stamps: Vec<i64> = (0..1_800).map(|i| START + i * 50).collect();
        let values = (0..1_800)
            .map(|i| Some(if i % 10 == 7 { 80.0 } else { low }))
            .collect();
        vec![Frame::new(vec![
            Field::time("time", stamps),
            Field::f64("s0", values),
        ])]
    };
    let case = Case::of(Marker::Braille);
    let draw = |low: f64| {
        let frames = frames_with(low);
        units(
            &render(&panel_of(case, &frames, &theme, window), 60, 14),
            case.marker,
            false,
        )
    };
    // Each step holds a peak, and the fill of a column reaches its largest
    // sample. The low samples therefore change no column.
    assert_eq!(draw(10.0), draw(60.0));
}

#[test]
fn a_chart_with_no_fill_draws_each_sample_of_a_step() {
    let theme = Theme::default();
    let to = START + 90_000;
    let window = TimeWindow {
        from: START,
        to,
        now: to,
    };
    let frames_with = |low: f64| {
        let stamps: Vec<i64> = (0..1_800).map(|i| START + i * 50).collect();
        let values = (0..1_800)
            .map(|i| Some(if i % 10 == 7 { 80.0 } else { low }))
            .collect();
        vec![Frame::new(vec![
            Field::time("time", stamps),
            Field::f64("s0", values),
        ])]
    };
    let case = Case {
        filled: false,
        ..Case::of(Marker::Braille)
    };
    let draw = |low: f64| {
        let frames = frames_with(low);
        render(&panel_of(case, &frames, &theme, window), 60, 14)
    };
    // The line of each column runs from the low samples to the peak, so
    // another low value gives another picture.
    let (a, b) = (draw(10.0), draw(60.0));
    assert_ne!(units(&a, case.marker, false), units(&b, case.marker, false));
    assert!(marks(&a) > marks(&b), "A longer line holds more cells.");
}

#[test]
fn a_step_with_no_sample_inside_a_run_is_no_hole() {
    // The samples are 5 seconds apart, and one step is less than 1 second.
    // The line joins two samples across the steps between them.
    let theme = Theme::default();
    let to = START + 90_000;
    let window = TimeWindow {
        from: START,
        to,
        now: to,
    };
    let stamps: Vec<i64> = (0..=18).map(|i| START + i * 5_000).collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("s0", (0..=18).map(|_| Some(50.0)).collect()),
    ])];
    let case = Case {
        filled: false,
        ..Case::of(Marker::Braille)
    };
    let all = units(
        &render(&panel_of(case, &frames, &theme, window), 60, 14),
        case.marker,
        false,
    );
    let blank = all
        .iter()
        .filter(|unit| unit.chars().all(|c| c == '0'))
        .count();
    assert_eq!(blank, 0, "A flat line holds a dot in each column. {all:?}");
}

#[test]
fn a_hole_leaves_its_columns_empty_on_the_grid() {
    let theme = Theme::default();
    let to = moment(150, false);
    let window = TimeWindow {
        from: to - 90_000,
        to,
        now: to,
    };
    let first = 60;
    let stamps: Vec<i64> = (first..=150).map(|k| moment(k, false)).collect();
    let values = (first..=150)
        .map(|k| (!(100..120).contains(&k)).then_some(50.0))
        .collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("s0", values),
    ])];
    for filled in [true, false] {
        let case = Case {
            filled,
            ..Case::of(Marker::Braille)
        };
        let all = units(
            &render(&panel_of(case, &frames, &theme, window), 60, 14),
            case.marker,
            false,
        );
        let blank = all
            .iter()
            .filter(|unit| unit.chars().all(|c| c == '0'))
            .count();
        // 20 seconds of 90 are a hole, on about 108 columns of dots.
        assert!(
            (21..=25).contains(&blank),
            "filled {filled}: {blank} columns are empty."
        );
    }
}

#[test]
fn a_round_step_names_the_moments_that_the_plot_shows() {
    let theme = Theme::default();
    let case = Case {
        step: StepWidth::Round,
        ..Case::of(Marker::Braille)
    };
    let to = moment(150, false);
    let window = TimeWindow {
        from: to - 90_000,
        to,
        now: to,
    };
    let frames = samples(0, 150);
    let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
    let dots = units(&buf, case.marker, false).len() as i64;

    // 90 seconds on about 106 columns of dots need 0.85 seconds for each
    // column, so the round step is 1 second. The plot then shows one second
    // for each column of dots, and the labels name that width.
    assert!((100..=110).contains(&dots), "{dots}");
    let row = time_labels_of(&buf);
    for label in [format!("-{dots}s"), format!("-{}s", dots / 2), "now".into()] {
        assert!(row.contains(&label), "The axis must hold {label}. {row:?}");
    }
    assert!(
        !row.contains("-90s"),
        "The plot shows more than the window. {row:?}"
    );
}

#[test]
fn a_panel_with_no_window_uses_no_grid() {
    let theme = Theme::default();
    let frames = samples(0, 50);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme);
    let (plot, now) = panel.plot().expect("The frames hold data.");
    let bounds = plot.x_bounds;
    let area = Rect::new(0, 0, 60, 14);
    let block = panel_block("p", &theme, false, 60);
    let settled = panel.settle(plot, false, now, area, &block, &|plot| {
        panel.value_axis_labels(plot)
    });
    assert!(
        settled.probed.is_none(),
        "A chart with no window draws no probe."
    );
    assert_eq!(
        settled.plot.x_bounds, bounds,
        "The points keep their times."
    );
    assert_eq!(settled.plot.label_bounds, None);
}

#[test]
fn a_window_with_no_width_draws_the_chart_with_no_grid() {
    let theme = Theme::default();
    let frames = samples(0, 50);
    let at = moment(25, false);
    let window = TimeWindow {
        from: at,
        to: at,
        now: at,
    };
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme).window(window);
    let (plot, now) = panel.plot().expect("The frames hold data.");
    let bounds = plot.x_bounds;
    let area = Rect::new(0, 0, 60, 14);
    let block = panel_block("p", &theme, false, 60);
    let settled = panel.settle(plot, false, now, area, &block, &|plot| {
        panel.value_axis_labels(plot)
    });
    assert_eq!(settled.plot.x_bounds, bounds, "The axis covers each point.");
    assert_eq!(settled.plot.label_bounds, None);
    assert!(marks(&render(&panel, 60, 14)) > 0);
}

#[test]
fn a_chart_on_the_grid_holds_one_column_for_each_step_of_its_plot() {
    let theme = Theme::default();
    let frames = samples(0, 150);
    let to = moment(150, false);
    let window = TimeWindow {
        from: to - 90_000,
        to,
        now: to,
    };
    for marker in MARKERS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .marker(marker)
            .window(window);
        let (plot, now) = panel.plot().expect("The frames hold data.");
        let area = Rect::new(0, 0, 60, 14);
        let block = panel_block("p", &theme, false, 60);
        let settled = panel.settle(plot, false, now, area, &block, &|plot| {
            panel.value_axis_labels(plot)
        });
        let (columns, _) = settled
            .probed
            .expect("A chart with a window draws a probe.")
            .expect("The chart has room for a plot.");
        let dots = f64::from((columns.end - columns.start) * marker.horizontal_subcells());
        assert_eq!(settled.plot.x_bounds, [0.0, dots - 1.0], "{marker:?}");
        assert_eq!(
            settled.plot.label_bounds,
            Some([window.from as f64, window.to as f64])
        );
        let newest = settled.plot.series[0]
            .points
            .last()
            .expect("The series holds points.")
            .0;
        assert_eq!(
            newest,
            dots - 1.0,
            "The end of the window is the last column."
        );
    }
}

#[test]
fn the_measurement_reads_the_labels_that_the_chart_on_the_grid_draws() {
    // One sample lies three hours before the window. The axis of a chart on
    // the grid holds the window alone, so its first label is `-50s`.
    let theme = Theme::default();
    let to = moment(150, false);
    let window = TimeWindow {
        from: to - 50_000,
        to,
        now: to,
    };
    let mut stamps = vec![to - 10_800_000];
    stamps.extend((100..=150).map(|k| moment(k, false)));
    let values = stamps.iter().map(|_| Some(5.0)).collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("s0", values),
    ])];
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme).window(window);
    let buf = render(&panel, 60, 14);
    assert!(
        time_labels_of(&buf).contains("-50s"),
        "{:?}",
        time_labels_of(&buf)
    );
    let (axis_x, _) = corner(&buf);
    // The column of the labels lies between the border and the axis.
    assert_eq!(panel.measure_label_width(), axis_x - 1);
    // The column of a number with no unit holds 6 cells. The first label of
    // the axis of time alone needs 3 cells.
    assert_eq!(panel.measure_label_width(), 6);
    let (mut plot, now) = panel.plot().expect("The frames hold data.");
    plot.label_bounds = window_labels(window);
    assert_eq!(
        needed_label_width(&plot, TimeLabels::FromNow, ClockZone::Utc, now, 0),
        3,
        "The label -50s needs 3 cells."
    );
}

/// The two markers that draw a line of box drawing characters.
const LINE_MARKERS: [Marker; 2] = [Marker::Line, Marker::HeavyLine];

/// Returns the count of the columns that differ between two frames, and the
/// count of the columns that the function compared.
///
/// A column of a line marker can differ in two places only. The oldest column
/// of the later frame has no column before it, and the newest column of the
/// earlier frame can still fill. The function therefore leaves out only those
/// two columns, and it takes the whole shift of the plot that gives the
/// fewest differences.
fn changed_but_the_two_edges(before: &[String], now: &[String], shifts: usize) -> (usize, usize) {
    let n = before.len().min(now.len());
    (0..=shifts)
        .map(|shift| {
            let range = shift + 1..n - 1;
            let compared = range.len();
            let count = range.filter(|&j| before[j] != now[j - shift]).count();
            (count, compared)
        })
        .min()
        .expect("The list of shifts holds one shift or more.")
}

/// Draws 30 frames of a case and returns the count of the columns that
/// changed, and the count of the columns that the frames compared. The window
/// moves by one sample for each frame.
fn share_of_a_line_chart_that_changes(case: Case) -> (usize, usize) {
    let theme = Theme::default();
    let mut before: Option<Vec<String>> = None;
    let (mut changed, mut compared) = (0, 0);
    for frame in 0..30_i64 {
        let newest = 120 + frame;
        let to = moment(newest, case.loose);
        let from = to - 90_000;
        let frames = frames_of(case, from, newest);
        let window = TimeWindow { from, to, now: to };
        let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
        let cells = compared_cells_of(&buf, case);
        let now = units_in(&buf, case.marker, false, cells.clone());
        assert!(marks_in(&buf, cells) > 30, "The chart must hold marks.");
        if let Some(before) = &before {
            let (count, all) = changed_but_the_two_edges(before, &now, 4);
            changed += count;
            compared += all;
        }
        before = Some(now);
    }
    (changed, compared)
}

#[test]
fn a_line_marker_changes_no_column_but_the_oldest_and_the_newest() {
    let cases = [
        ("one series", Case::of(Marker::Line)),
        (
            "two series under rule 1",
            Case {
                series: 2,
                ..Case::of(Marker::Line)
            },
        ),
        (
            "a diverging chart",
            Case {
                series: 2,
                below: 1,
                ..Case::of(Marker::Line)
            },
        ),
        (
            "a diverging chart with two series on one side",
            Case {
                series: 3,
                below: 1,
                ..Case::of(Marker::Line)
            },
        ),
        (
            "samples 1,000 to 1,100 milliseconds apart",
            Case {
                loose: true,
                ..Case::of(Marker::Line)
            },
        ),
        (
            "a series with holes",
            Case {
                holes: true,
                ..Case::of(Marker::Line)
            },
        ),
    ];
    for marker in LINE_MARKERS {
        for (what, case) in cases {
            let case = Case { marker, ..case };
            let (changed, compared) = share_of_a_line_chart_that_changes(case);
            println!("{marker:?}, {what}: {changed} of {compared} columns changed");
            assert!(compared > 1_000, "{what}: {compared}");
            assert_eq!(changed, 0, "{marker:?}, {what}: no column can change.");
        }
    }
}

/// The four pairs of the value axis and the time axis that draw the ends of
/// the range inside the plot. The first two pairs draw no time axis. The
/// third pair draws the time axis below the plot. The fourth pair draws the
/// time axis over the last row of the plot (ADR 0168 in
/// `docs/contributor/adr`).
const INSIDE_FORMS: [(ChartAxis, TimeLabelPlace); 4] = [
    (ChartAxis::Inside, TimeLabelPlace::Hidden),
    (ChartAxis::InsideRight, TimeLabelPlace::Hidden),
    (ChartAxis::Inside, TimeLabelPlace::Below),
    (ChartAxis::Inside, TimeLabelPlace::Inside),
];

/// Rule 3.3 of ADR 0126 in `docs/contributor/adr`: a chart with an axis inside
/// the plot keeps the shape of ADR 0113. The plot has more columns than the
/// plot of the form `full`, and the time grid takes that count.
#[test]
fn an_axis_inside_the_plot_keeps_each_column_of_dots_while_the_window_moves() {
    for (axis, time_labels) in INSIDE_FORMS {
        let case = Case {
            axis,
            time_labels,
            ..Case::of(Marker::Braille)
        };
        let shifts = assert_steady(case, &format!("braille, {axis:?}"));
        // A window of 90 seconds on 116 columns of dots moves 1.3 columns for
        // each sample.
        assert!(
            shifts.iter().all(|shift| (1..=2).contains(shift)),
            "{axis:?} {shifts:?}"
        );
    }
}

#[test]
fn an_axis_inside_the_plot_changes_no_column_of_a_line_but_the_oldest_and_the_newest() {
    for (axis, time_labels) in INSIDE_FORMS {
        for marker in [Marker::Line, Marker::HeavyLine] {
            let case = Case {
                axis,
                time_labels,
                ..Case::of(marker)
            };
            let (changed, compared) = share_of_a_line_chart_that_changes(case);
            assert!(compared > 1_000, "{axis:?} {marker:?}: {compared}");
            assert_eq!(changed, 0, "{axis:?} {marker:?}: no column can change.");
        }
    }
}

#[test]
fn the_two_labels_of_an_axis_inside_the_plot_do_not_move_while_the_window_moves() {
    let theme = Theme::default();
    for (axis, time_labels) in INSIDE_FORMS {
        let case = Case {
            axis,
            time_labels,
            ..Case::of(Marker::Braille)
        };
        let mut seen: Vec<Vec<String>> = Vec::new();
        for frame in 0..6_i64 {
            let newest = 120 + frame;
            let to = moment(newest, false);
            let from = to - 90_000;
            let frames = frames_of(case, from, newest);
            let window = TimeWindow { from, to, now: to };
            let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
            // The chart holds no unit, so its labels are 100 and 0. The cells
            // of the labels are the label, and one space after it.
            let text = |y: u16, columns: Range<u16>| -> Vec<String> {
                columns.map(|x| buf[(x, y)].symbol().to_string()).collect()
            };
            // The axis inside the plot takes the last row of the plot, so the
            // bottom label stands one row higher.
            let last = match time_labels {
                TimeLabelPlace::Below => 10,
                TimeLabelPlace::Inside => 11,
                _ => 12,
            };
            let (top, bottom) = match axis {
                ChartAxis::InsideRight => ((55..59), (57..59)),
                _ => ((1..5), (1..3)),
            };
            assert_eq!(text(1, top.clone()).join("").trim(), "100", "{axis:?}");
            let mut cells = [text(1, top), text(last, bottom)].concat();
            // The time axis inside the plot stands in the last row of the plot,
            // and its line and its labels do not move either.
            if time_labels == TimeLabelPlace::Inside {
                let row = text(12, 1..59);
                assert!(row.join("").contains("now"), "{row:?}");
                cells.extend(row);
            }
            seen.push(cells);
        }
        assert!(
            seen.iter().all(|cells| *cells == seen[0]),
            "{axis:?} moved a label. {seen:?}"
        );
    }
}

/// Returns the columns and the rows of the cells that a case compares.
fn compared_cells_of(buf: &Buffer, case: Case) -> (Range<u16>, Range<u16>) {
    compared_cells(buf, case.axis, case.time_labels)
}

/// The two forms of the value axis that these tests draw with a time axis.
const FORMS_WITH_TIME: [ChartAxis; 2] = [ChartAxis::Full, ChartAxis::Inside];

/// ADR 0142 in `docs/contributor/adr`: a chart with the time labels in the
/// line keeps the shape of ADR 0113. The plot has one more row, and the grid
/// of time takes the same count of columns.
#[test]
fn a_chart_with_the_time_labels_in_the_line_keeps_each_column_of_dots_while_the_window_moves() {
    for axis in FORMS_WITH_TIME {
        let cases = [
            ("one series", Case::of(Marker::Braille)),
            (
                "two series",
                Case {
                    series: 2,
                    ..Case::of(Marker::Braille)
                },
            ),
            (
                "a diverging chart",
                Case {
                    series: 2,
                    below: 1,
                    ..Case::of(Marker::Braille)
                },
            ),
            (
                "a round step",
                Case {
                    step: StepWidth::Round,
                    ..Case::of(Marker::Braille)
                },
            ),
        ];
        for (what, case) in cases {
            let case = Case {
                axis,
                time_labels: TimeLabelPlace::InTheLine,
                ..case
            };
            assert_steady(case, &format!("{what}, {axis:?}, in the line"));
        }
    }
}

#[test]
fn a_line_with_the_time_labels_in_the_line_changes_no_column_but_the_oldest_and_the_newest() {
    for axis in FORMS_WITH_TIME {
        for marker in LINE_MARKERS {
            let case = Case {
                axis,
                time_labels: TimeLabelPlace::InTheLine,
                ..Case::of(marker)
            };
            let (changed, compared) = share_of_a_line_chart_that_changes(case);
            assert!(compared > 1_000, "{axis:?} {marker:?}: {compared}");
            assert_eq!(changed, 0, "{axis:?} {marker:?}: no column can change.");
        }
    }
}

#[test]
fn the_line_of_the_axis_of_time_and_its_labels_do_not_move_while_the_window_moves() {
    let theme = Theme::default();
    for axis in FORMS_WITH_TIME {
        for step in [StepWidth::Exact, StepWidth::Round] {
            let case = Case {
                axis,
                step,
                time_labels: TimeLabelPlace::InTheLine,
                ..Case::of(Marker::Braille)
            };
            let mut seen: Vec<Vec<Cell>> = Vec::new();
            for frame in 0..8_i64 {
                let newest = 120 + frame;
                let to = moment(newest, false);
                let from = to - 90_000;
                let frames = frames_of(case, from - 30_000, newest);
                let window = TimeWindow { from, to, now: to };
                let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
                // The line stands in the last row inside the border.
                seen.push((0..60).map(|x| buf[(x, 12)].clone()).collect());
            }
            let text: String = seen[0].iter().map(Cell::symbol).collect();
            assert!(
                text.contains("─") && text.contains("now"),
                "{axis:?} {step:?}: the row must hold the line and its labels. {text:?}"
            );
            assert!(
                seen.iter().all(|cells| *cells == seen[0]),
                "{axis:?} {step:?} moved the line or a label. {text:?}"
            );
        }
    }
}

/// ADR 0157 in `docs/contributor/adr`: a chart whose top follows a percentile
/// keeps the shape of ADR 0113. The spikes pass the top, so each frame draws
/// them at the top with the mark of a clipped column.
#[test]
fn a_chart_with_a_percentile_keeps_each_column_of_dots_while_the_window_moves() {
    for marker in MARKERS {
        for series in [1, 2] {
            let case = Case {
                series,
                spikes: true,
                percentile: Some(90.0),
                ..Case::of(marker)
            };
            assert_steady(case, &format!("{marker:?}, {series} series"));
        }
    }
    let diverging = Case {
        series: 2,
        below: 1,
        spikes: true,
        percentile: Some(90.0),
        ..Case::of(Marker::Braille)
    };
    assert_steady(diverging, "a diverging chart");
    let stacked = Case {
        series: 2,
        stacked: true,
        spikes: true,
        percentile: Some(90.0),
        ..Case::of(Marker::Braille)
    };
    assert_steady(stacked, "a stacked chart");
}

/// Returns the label at the top of the axis of values, with no space at its
/// sides.
fn top_label(buf: &Buffer) -> String {
    let (axis_x, _) = corner(buf);
    (1..axis_x)
        .map(|x| buf[(x, 1)].symbol())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Returns the value of sample `k` of a series that rises from 60 to 90 over
/// 150 samples, with a wave of 10 on top. Each 17th sample is a spike.
fn rising(k: i64) -> f64 {
    if k % 17 == 0 {
        SPIKE
    } else {
        60.0 + 0.2 * k as f64 + 10.0 * (1.7 * k as f64).sin()
    }
}

/// ADR 0157 in `docs/contributor/adr`, decision 10: the percentile of the
/// window changes in many frames, and the round end holds the top of the axis.
/// The measurement: the percentile changed in 14 of 29 moves, from 89.6 to
/// 96.1, and the top stayed at 100 in each of the 30 frames.
#[test]
fn the_round_end_holds_the_top_while_the_percentile_changes_with_the_window() {
    let theme = Theme::default();
    let case = Case {
        percentile: Some(90.0),
        ..Case::of(Marker::Braille)
    };
    let mut percentiles = Vec::new();
    let mut tops = Vec::new();
    let mut marked = 0;
    for frame in 0..30_i64 {
        let newest = 120 + frame;
        let to = moment(newest, case.loose);
        let from = to - 90_000;
        let first = newest - 91;
        let frames = vec![Frame::new(vec![
            Field::time("time", (first..=newest).map(|k| moment(k, false)).collect()),
            Field::f64("s0", (first..=newest).map(|k| Some(rising(k))).collect()),
        ])];
        let window = TimeWindow { from, to, now: to };
        let buf = render(&panel_of(case, &frames, &theme, window), 60, 14);
        tops.push(top_label(&buf));
        marked += (0..buf.area.height)
            .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
            .filter(|&at| buf[at].fg == theme.clipped)
            .count();
        let values: Vec<f64> = frames
            .iter()
            .flat_map(|frame| {
                let (stamps, columns) = frame
                    .time_series()
                    .expect("Each frame of the test is a time series.");
                columns
                    .into_iter()
                    .flat_map(move |column| {
                        let values = column.values.as_f64().unwrap_or(&[]);
                        stamps.iter().zip(values).filter_map(move |(t, v)| {
                            ((from..=to).contains(t)).then_some(*v).flatten()
                        })
                    })
                    .collect::<Vec<f64>>()
            })
            .collect();
        percentiles
            .push(crate::axis::percentile(values, 90.0).expect("The window holds 90 values."));
    }
    let changes = |list: &[String]| list.windows(2).filter(|pair| pair[0] != pair[1]).count();
    let texts: Vec<String> = percentiles.iter().map(|p| format!("{p:.3}")).collect();
    assert!(
        changes(&texts) >= 10,
        "The percentile changes with the window. {texts:?}"
    );
    assert_eq!(
        changes(&tops),
        0,
        "The round end holds the top. {tops:?} {texts:?}"
    );
    assert_eq!(tops[0], "100", "{texts:?}");
    assert!(
        marked >= 30,
        "Each frame marks the spikes above the top. {marked}"
    );
}
