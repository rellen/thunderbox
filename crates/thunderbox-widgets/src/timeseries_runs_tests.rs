//! Tests of two runs of one series that meet at a hole.
//!
//! A run is a stretch of points with no hole. ADR 0227 in
//! `docs/contributor/adr` records the rule: a hole that leaves no column of
//! dots empty draws no gap. A hole that leaves a column of dots with no sample
//! keeps that column empty.

use super::*;
use crate::bands::dots_of;
use thunderbox_core::{ChartAxis, Field, Frame, Gradient};

/// The first moment of the samples, in milliseconds after the Unix epoch. It
/// is a whole second, so it starts a step of 1 second.
const START: i64 = 1_764_500_000_000;

/// Each marker of the project.
const MARKERS: [Marker; 6] = [
    Marker::Braille,
    Marker::Octant,
    Marker::HalfBlock,
    Marker::Block,
    Marker::Line,
    Marker::HeavyLine,
];

/// The width of each chart of the tests, in cells.
const WIDTH: u16 = 40;

/// The height of most charts of the tests, in cells.
const HEIGHT: u16 = 8;

/// Returns the value of sample `k` of series `s`. Two samples that follow each
/// other differ, so the dots of a cell name its samples.
fn wave(k: i64, s: usize) -> f64 {
    let k = k as f64;
    45.0 + 30.0 * (k * 0.13 + s as f64).sin() + 10.0 * (k * 0.9).sin()
}

/// Returns one series as a frame of its own, with a sample each `every`
/// milliseconds. The list `cuts` names samples. A hole stands halfway between
/// each such sample and the sample after it.
fn series(s: usize, count: i64, every: i64, cuts: &[i64]) -> Frame {
    let mut times = Vec::new();
    let mut values = Vec::new();
    for k in 0..count {
        times.push(START + k * every);
        values.push(Some(wave(k, s)));
        if cuts.contains(&k) {
            times.push(START + k * every + every / 2);
            values.push(None);
        }
    }
    Frame::new(vec![
        Field::time("time", times),
        Field::f64(format!("s{s}"), values),
    ])
}

/// Returns a chart whose plot fills the whole area.
fn bare<'a>(frames: &'a [Frame], theme: &'a Theme, marker: Marker) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("p", PanelData::Frames(frames), theme)
        .options(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        })
        .border(false)
        .axis(ChartAxis::Inside)
        .time_axis(false)
        .show_legend(false)
        .marker(marker)
}

/// Draws a panel into a plain buffer.
fn render(panel: &TimeSeriesPanel<'_>, height: u16) -> Buffer {
    let area = Rect::new(0, 0, WIDTH, height);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// The kinds of chart that the tests compare.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Filled,
    Lines,
    Gradient,
    GradientOfLines,
    TwoFilled,
    TwoLines,
    Stack,
    Diverging,
    DivergingLines,
}

const KINDS: [Kind; 9] = [
    Kind::Filled,
    Kind::Lines,
    Kind::Gradient,
    Kind::GradientOfLines,
    Kind::TwoFilled,
    Kind::TwoLines,
    Kind::Stack,
    Kind::Diverging,
    Kind::DivergingLines,
];

/// Draws one chart of a kind. Its samples stand 250 milliseconds apart, and a
/// window holds 60 seconds, so each column of dots holds a sample. The list
/// `cuts` places the holes of the last series.
fn draw(kind: Kind, marker: Marker, to: Option<i64>, height: u16, cuts: &[i64]) -> Buffer {
    let two = !matches!(
        kind,
        Kind::Filled | Kind::Lines | Kind::Gradient | Kind::GradientOfLines
    );
    let mut frames = Vec::new();
    if two {
        frames.push(series(1, 320, 250, &[]));
    }
    let mut cut = series(0, 320, 250, cuts);
    if matches!(kind, Kind::Diverging | Kind::DivergingLines) {
        cut.fields[1].config.below = Some(true);
    }
    frames.push(cut);
    let theme = Theme::default();
    let gradient = Gradient::default();
    let panel = bare(&frames, &theme, marker)
        .filled(!matches!(
            kind,
            Kind::Lines | Kind::GradientOfLines | Kind::TwoLines | Kind::DivergingLines
        ))
        .stack_series(kind == Kind::Stack)
        .diverging(matches!(kind, Kind::Diverging | Kind::DivergingLines))
        .gradient(matches!(kind, Kind::Gradient | Kind::GradientOfLines).then_some(&gradient));
    let panel = match to {
        Some(to) => panel.window(TimeWindow {
            from: to - 60_000,
            to,
            now: to,
        }),
        None => panel,
    };
    render(&panel, height)
}

/// Returns each kind and marker whose chart changes with a hole.
///
/// The function compares the chart of a series with holes and the chart of the
/// same samples with no hole.
fn kinds_with_a_gap(windows: &[Option<i64>], height: u16) -> Vec<(Kind, Marker)> {
    let mut faults = Vec::new();
    for kind in KINDS {
        for marker in MARKERS {
            let differs = windows.iter().any(|&to| {
                let whole = draw(kind, marker, to, height, &[]);
                // The second case holds a run of one sample and a cell of three
                // runs.
                (150..158).any(|k| {
                    [vec![k], vec![k, k + 1]]
                        .iter()
                        .any(|cuts| draw(kind, marker, to, height, cuts) != whole)
                })
            });
            if differs {
                faults.push((kind, marker));
            }
        }
    }
    faults
}

#[test]
fn a_hole_that_leaves_no_column_empty_draws_no_gap_in_any_kind_of_chart() {
    let windows = [0, 1_045, 2_090].map(|shift| Some(START + 70_000 + shift));
    assert_eq!(kinds_with_a_gap(&windows, HEIGHT), []);
}

#[test]
fn a_hole_that_leaves_no_column_empty_draws_no_gap_in_a_chart_of_one_row() {
    assert_eq!(kinds_with_a_gap(&[Some(START + 70_000)], 1), []);
}

#[test]
fn a_hole_that_leaves_no_column_empty_draws_no_gap_in_a_chart_with_no_window() {
    assert_eq!(kinds_with_a_gap(&[None], HEIGHT), []);
}

/// Returns the empty columns of dots of a chart. The first two rows and the
/// last two rows hold the labels, so the function does not read them.
fn empty_columns(buf: &Buffer, marker: Marker) -> Vec<i64> {
    // Each pair holds the dots of the left column and of the right column.
    let sides: &[u8] = match marker {
        Marker::Braille => &[0x47, 0xB8],
        Marker::Octant => &[0x55, 0xAA],
        _ => &[0xFF],
    };
    let mut empty = Vec::new();
    for x in 0..WIDTH {
        let dots = (2..HEIGHT - 2).fold(0, |all, y| {
            let symbol = buf[(x, y)].symbol();
            all | match marker {
                Marker::Line | Marker::HeavyLine => u8::from(symbol != " "),
                _ => dots_of(symbol, marker),
            }
        });
        for (side, mask) in sides.iter().enumerate() {
            if dots & mask == 0 {
                empty.push(i64::from(x) * sides.len() as i64 + side as i64);
            }
        }
    }
    empty
}

#[test]
fn each_column_with_no_sample_stays_empty_in_each_frame() {
    // Each column of dots holds one second and one sample. The samples 60 and
    // 70 to 72 are holes. One more hole stands between the samples 80 and 81,
    // and it leaves no column empty.
    let missing = [60, 70, 71, 72];
    let mut times = Vec::new();
    let mut values = Vec::new();
    for k in 0..200 {
        times.push(START + k * 1_000);
        values.push((!missing.contains(&k)).then_some(50.0));
        if k == 80 {
            times.push(START + k * 1_000 + 500);
            values.push(None);
        }
    }
    let frames = [Frame::new(vec![
        Field::time("time", times),
        Field::f64("s", values),
    ])];
    let theme = Theme::default();
    for marker in MARKERS {
        let dots = i64::from(WIDTH * marker.horizontal_subcells());
        for filled in [true, false] {
            for newest in 81..88 {
                let to = START + newest * 1_000 + 337;
                let panel = bare(&frames, &theme, marker)
                    .filled(filled)
                    .window(TimeWindow {
                        from: to - dots * 1_000,
                        to,
                        now: to,
                    });
                let expected: Vec<i64> = missing.map(|k| dots - 1 - (newest - k)).to_vec();
                assert_eq!(
                    empty_columns(&render(&panel, HEIGHT), marker),
                    expected,
                    "{marker:?}, filled {filled}, newest {newest}"
                );
            }
        }
    }
}

#[test]
fn a_hole_with_an_empty_column_keeps_its_gap_in_a_chart_with_no_window() {
    // 80 samples stand in the 80 columns of dots of the plot.
    let values = (0..80).map(|k| (k != 41).then_some(50.0)).collect();
    let times = (0..80).map(|k| START + k * 1_000).collect();
    let frames = [Frame::new(vec![
        Field::time("time", times),
        Field::f64("s", values),
    ])];
    let theme = Theme::default();
    let buf = render(&bare(&frames, &theme, Marker::Braille), HEIGHT);
    assert_eq!(empty_columns(&buf, Marker::Braille), [41]);
}
