//! Tests of the rule that a cell of a chart of one row keeps its colour while
//! the window moves.
//!
//! A chart of one row colours each cell by the largest value of the points in
//! that cell (ADR 0117 in `docs/contributor/adr`). A braille cell holds two
//! columns of dots. A chart that moves by one column of dots then puts other
//! points together in a cell. The cell changes its colour while its dots stay.
//! ADR 0158 in the same folder records the rule that stops that fault: a chart
//! that colours each cell by its value moves by whole cells.
//!
//! Each test draws frames one second apart, as a refresh of one second does.
//! The data holds one point each second, as the data source `sysinfo` does.

use std::collections::BTreeSet;
use std::ops::Range;

use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{Field, Frame, Gradient, TimeWindow};

use crate::{GridPanel, GridPart, Marker, PanelData, PanelOptions, Theme, TimeSeriesPanel};

/// The end of the window of the first frame. It lies on no whole second.
const FIRST_END: i64 = 1_764_500_000_337;

/// The width of the window: 2 minutes, as the built-in dashboard states.
const WIDTH_MS: i64 = 120_000;

/// The count of the frames of each test. The frames stand one second apart.
const FRAMES: i64 = 20;

/// The width of the chart of a grid part in a panel of the normal size.
const NORMAL: u16 = 25;

/// The width of the chart of a grid part in a panel on the full screen.
const FULL_SCREEN: u16 = 187;

/// Returns the value of the point of second `k`.
///
/// The values run from 5 to 95, so two points that follow each other often
/// fall in different thirds of the default gradient.
fn value(k: i64) -> f64 {
    let k = k as f64;
    50.0 + 30.0 * (k * 0.31).sin() + 15.0 * (k * 1.7).sin()
}

/// Returns the window of frame `frame`.
fn window_of(frame: i64) -> TimeWindow {
    let to = FIRST_END + 1_000 * frame;
    TimeWindow {
        from: to - WIDTH_MS,
        to,
        now: to,
    }
}

/// Returns the moment of each point of a window, and the value of that point.
///
/// The points stand `every` seconds apart, on whole seconds, from the last
/// point before the window to the end of the window. The value of a point
/// depends on its moment alone, so two frames hold the same value for the
/// same moment.
fn points_of(window: TimeWindow, every: i64) -> (Vec<i64>, Vec<Option<f64>>) {
    let first = window.from.div_euclid(1_000 * every);
    let last = window.to.div_euclid(1_000 * every);
    let seconds: Vec<i64> = (first..=last).map(|k| k * every).collect();
    let times = seconds.iter().map(|k| k * 1_000).collect();
    let values = seconds.iter().map(|k| Some(value(*k))).collect();
    (times, values)
}

/// One column of dots of a braille chart.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Dots {
    /// The dots of the four rows of the column. Bit `row` holds the dot of
    /// that row.
    mask: u8,
    /// The colour of the cell that holds the column.
    colour: Color,
}

/// Returns the columns of dots of the cells `cells` of row `y`, from the left.
/// Each cell gives two columns.
fn dots_of(buf: &Buffer, y: u16, cells: Range<u16>) -> Vec<Dots> {
    let mut out = Vec::new();
    for x in cells {
        let cell = &buf[(x, y)];
        let bits = cell
            .symbol()
            .chars()
            .next()
            .filter(|c| ('\u{2800}'..='\u{28FF}').contains(c))
            .map_or(0, |c| c as u32 - 0x2800);
        let side = |masks: [u32; 4]| {
            masks.iter().enumerate().fold(0_u8, |all, (row, bit)| {
                all | (u8::from(bits & bit != 0) << row)
            })
        };
        for mask in [
            side([0x01, 0x02, 0x04, 0x40]),
            side([0x08, 0x10, 0x20, 0x80]),
        ] {
            out.push(Dots {
                mask,
                colour: cell.fg,
            });
        }
    }
    out
}

/// The comparison of two frames of one chart.
#[derive(Debug, Clone, Copy)]
struct Change {
    /// The move of the chart to the left, in columns of dots.
    shift: usize,
    /// The count of the columns of dots whose dots differ after the move.
    reshaped: usize,
    /// The count of the cells of the second frame that change their colour
    /// while their dots stay.
    recoloured: usize,
}

/// Compares two frames of one chart.
///
/// The function finds the move that gives the fewest changed columns of dots.
/// It then counts the cells of the second frame that hold a column with the
/// same dots and another colour. The comparison leaves out the oldest cell and
/// the newest cell of each frame.
fn compare(before: &[Dots], now: &[Dots]) -> Change {
    let n = before.len().min(now.len());
    // Columns 0 and 1 are the oldest cell, and the last two columns are the
    // newest cell.
    let inside = |shift: usize| 2..n.saturating_sub(2 + shift);
    let (reshaped, shift) = (0..=8)
        .map(|shift| {
            let count = inside(shift)
                .filter(|&j| before[j + shift].mask != now[j].mask)
                .count();
            (count, shift)
        })
        .min()
        .expect("The list of moves holds one move or more.");
    let recoloured: BTreeSet<usize> = inside(shift)
        .filter(|&j| {
            let (old, new) = (before[j + shift], now[j]);
            new.mask != 0 && old.mask == new.mask && old.colour != new.colour
        })
        .map(|j| j / 2)
        .collect();
    Change {
        shift,
        reshaped,
        recoloured: recoloured.len(),
    }
}

/// The sum of the comparisons of each pair of frames of a test.
#[derive(Debug, Default)]
struct Measure {
    /// The count of the cells that change their colour while their dots stay,
    /// over each pair of frames.
    recoloured: usize,
    /// The count of the columns of dots that change their dots, over each pair
    /// of frames.
    reshaped: usize,
    /// The move of each pair of frames, in columns of dots.
    shifts: Vec<usize>,
}

/// Draws [`FRAMES`] frames one second apart, and compares each pair of frames.
///
/// The function `draw` returns the columns of dots of the chart for a window.
fn measure(draw: impl Fn(TimeWindow) -> Vec<Dots>) -> Measure {
    let mut out = Measure::default();
    let mut before: Option<Vec<Dots>> = None;
    for frame in 0..FRAMES {
        let now = draw(window_of(frame));
        assert!(
            now.iter().filter(|dots| dots.mask != 0).count() > now.len() / 4,
            "The chart must hold dots."
        );
        if let Some(before) = &before {
            let change = compare(before, &now);
            out.recoloured += change.recoloured;
            out.reshaped += change.reshaped;
            out.shifts.push(change.shift);
        }
        before = Some(now);
    }
    out
}

/// Returns the columns of dots of the chart of a grid part that is `width`
/// cells wide. The points stand `every` seconds apart.
///
/// The panel holds one cell: the label `C0`, a gap, and the chart. The chart
/// runs from 0 to 100 and takes the default gradient.
fn grid_chart(width: u16, every: i64, window: TimeWindow) -> Vec<Dots> {
    let (times, values) = points_of(window, every);
    let frames = [Frame::new(vec![
        Field::time("time", times),
        Field::f64("cpu", values).with_label("core", "0"),
    ])];
    let gradient = Gradient::default();
    let parts = [
        GridPart::Label {
            pattern: "C{{core}}",
            width: None,
            flex: None,
            min_width: None,
        },
        GridPart::Chart {
            target: "load",
            min: Some(0.0),
            max: Some(100.0),
            thresholds: &[],
            gradient: Some(&gradient),
            width: None,
            flex: None,
            min_width: None,
        },
    ];
    let targets = [Some("load")];
    let theme = Theme::default();
    let panel = GridPanel::new("cores", PanelData::Frames(&frames), &theme)
        .by("core")
        .parts(&parts)
        .targets(&targets)
        .window(window);
    // The border takes one cell at each side. The label takes 2 cells, and the
    // gap takes 1.
    let area = Rect::new(0, 0, width + 5, 3);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    assert_eq!(
        buf[(3, 1)].symbol(),
        " ",
        "The gap stands before the chart."
    );
    assert_eq!(
        buf[(width + 4, 1)].symbol(),
        "│",
        "The chart ends at its width."
    );
    dots_of(&buf, 1, 4..width + 4)
}

/// Asserts that no cell of a chart changes its colour while its dots stay.
fn assert_steady(measure: &Measure, what: &str) {
    assert!(
        measure.shifts.iter().any(|shift| *shift > 0),
        "{what}: the chart must move while the window moves. {:?}",
        measure.shifts
    );
    assert_eq!(
        measure.recoloured, 0,
        "{what}: no cell can change its colour while its dots stay. The moves were {:?}.",
        measure.shifts
    );
}

#[test]
fn a_small_chart_of_a_panel_of_the_normal_size_keeps_the_colour_of_each_cell() {
    let measure = measure(|window| grid_chart(NORMAL, 1, window));
    assert_steady(&measure, "25 cells");
}

#[test]
fn a_small_chart_on_the_full_screen_keeps_the_colour_of_each_cell() {
    let measure = measure(|window| grid_chart(FULL_SCREEN, 1, window));
    assert_steady(&measure, "187 cells");
}

#[test]
fn a_small_chart_moves_by_whole_cells_and_keeps_its_dots() {
    for width in [NORMAL, FULL_SCREEN] {
        let measure = measure(|window| grid_chart(width, 1, window));
        assert!(
            measure.shifts.iter().all(|shift| shift % 2 == 0),
            "{width} cells: a braille cell holds 2 columns of dots, so a move by whole cells is even. {:?}",
            measure.shifts
        );
        // The comparison leaves out the oldest cell and the newest cell. The
        // line to a new point can still change the cell before the newest.
        assert!(
            measure.reshaped <= 2 * measure.shifts.len(),
            "{width} cells: {} columns of dots changed their dots.",
            measure.reshaped
        );
    }
}

/// The form of the plot of a time series panel in a test.
#[derive(Debug, Clone, Copy)]
struct PlotForm {
    /// The width of the panel, in cells.
    width: u16,
    /// The count of the rows of the plot.
    rows: u16,
    /// States whether the chart takes the default gradient.
    gradient: bool,
    /// The distance between two points, in seconds.
    every: i64,
}

impl PlotForm {
    /// Returns a plot of one row with the default gradient and one point
    /// each second.
    fn one_row(width: u16) -> Self {
        Self {
            width,
            rows: 1,
            gradient: true,
            every: 1,
        }
    }
}

/// Returns the columns of dots of the top row of the plot of a time series
/// panel. The chart runs from 0 to 100.
fn plot_top_row(form: PlotForm, window: TimeWindow) -> Vec<Dots> {
    let (times, values) = points_of(window, form.every);
    let frames = [Frame::new(vec![
        Field::time("time", times),
        Field::f64("load", values),
    ])];
    let gradient = Gradient::default();
    let theme = Theme::default();
    let panel = TimeSeriesPanel::new("load", PanelData::Frames(&frames), &theme)
        .options(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..Default::default()
        })
        .gradient(form.gradient.then_some(&gradient))
        .marker(Marker::Braille)
        .filled(true)
        .show_legend(false)
        .window(window);
    // The border takes 2 rows. The axis of time and its labels take 2 rows.
    let area = Rect::new(0, 0, form.width, form.rows + 4);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    let (axis_x, axis_y) = (0..area.height)
        .flat_map(|y| (0..area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.");
    assert_eq!(
        axis_y,
        form.rows + 1,
        "The plot must hold {} rows.",
        form.rows
    );
    dots_of(&buf, 1, axis_x + 1..form.width - 1)
}

#[test]
fn a_plot_of_one_row_with_a_gradient_keeps_the_colour_of_each_cell() {
    for width in [40, 196] {
        let measure = measure(|window| plot_top_row(PlotForm::one_row(width), window));
        assert_steady(&measure, &format!("a panel of {width} cells"));
        assert!(
            measure.shifts.iter().all(|shift| shift % 2 == 0),
            "{width} cells: the plot moves by whole cells. {:?}",
            measure.shifts
        );
    }
}

#[test]
fn a_chart_of_one_row_over_sparse_points_keeps_the_colour_of_each_cell() {
    // One point each 5 seconds stands about 8 cells from the next point on the
    // full screen. The cells between two points hold the line and no point,
    // and they take the value of the point on their left. The first cells of
    // the chart then take the value of the point before the chart.
    let grid = measure(|window| grid_chart(FULL_SCREEN, 5, window));
    assert_steady(&grid, "a small chart, a point each 5 seconds");
    let sparse = PlotForm {
        every: 5,
        ..PlotForm::one_row(196)
    };
    let plot = measure(|window| plot_top_row(sparse, window));
    assert_steady(&plot, "a plot of one row, a point each 5 seconds");
}

#[test]
fn a_plot_that_colours_no_cell_by_its_value_moves_by_one_column_of_dots() {
    // A plot of one row with no gradient draws one colour. A plot of two rows
    // with a gradient colours each row by its height (ADR 0102). Neither
    // colours a cell by its value, so each keeps the rule of ADR 0113: a
    // chart of one series moves by one column of dots.
    let plain = PlotForm {
        gradient: false,
        ..PlotForm::one_row(196)
    };
    let two_rows = PlotForm {
        rows: 2,
        ..PlotForm::one_row(196)
    };
    for form in [plain, two_rows] {
        let measure = measure(|window| plot_top_row(form, window));
        assert!(
            measure.shifts.iter().any(|shift| shift % 2 == 1),
            "{form:?}: the plot moves by one column of dots. {:?}",
            measure.shifts
        );
    }
}
