//! Tests of the stacked chart.
//!
//! A stacked chart draws each series on top of the sum of the series before
//! it. ADR 0140 in `docs/contributor/adr` records the rules. The module
//! `bands` holds the arithmetic, and its own tests hold the rules with plain
//! values. These tests draw whole panels.
//!
//! Most charts below hold flat series on an axis from 0 to 100, with no
//! window. A plot of 5 rows of braille then holds 20 rows of dots. ratatui
//! puts the value `v` on the row of dots `round((100 - v) * 19 / 100)`, counted
//! from the top. Each test states the rows of dots that it expects.

use super::*;
use thunderbox_core::{ChartAxis, Field, FieldConfig, Frame, Gradient, StepWidth, TimeWindow};

/// Draws a panel into a plain buffer.
fn render(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns one frame that holds each series, with one point each second.
fn frame_of(series: &[(&str, Vec<Option<f64>>)]) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..series[0].1.len() as i64).map(|i| i * 1000).collect();
    let mut fields = vec![Field::time("time", stamps)];
    for (name, values) in series {
        fields.push(Field::f64(*name, values.clone()));
    }
    vec![Frame::named("cpu", fields)]
}

/// Returns a series that holds one value at each of `len` points.
fn flat(value: f64, len: usize) -> Vec<Option<f64>> {
    vec![Some(value); len]
}

/// Returns the options of an axis from 0 to 100.
fn percent() -> PanelOptions<'static> {
    PanelOptions {
        min: Some(0.0),
        max: Some(100.0),
        ..PanelOptions::default()
    }
}

/// Returns a stacked chart of the frames on an axis from 0 to 100, with no
/// legend.
fn stacked<'a>(frames: &'a [Frame], theme: &'a Theme) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new("cpu", PanelData::Frames(frames), theme)
        .options(percent())
        .show_legend(false)
        .stack_series(true)
}

/// Returns the place of the corner where the two axes meet.
fn corner(buf: &Buffer) -> (u16, u16) {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.")
}

/// Returns the columns and the rows of the plot: inside the two axes and the
/// border.
fn plot_of(buf: &Buffer) -> (Range<u16>, Range<u16>) {
    let (axis_x, axis_y) = corner(buf);
    (axis_x + 1..buf.area.width - 1, 1..axis_y)
}

/// Returns the digit of the series whose colour is `colour`, `.` for the
/// reset colour, and `?` for each other colour.
fn code(theme: &Theme, colour: Color) -> char {
    if colour == Color::Reset {
        return '.';
    }
    (0..8)
        .find(|&k| theme.series_color(k) == colour)
        .map_or('?', |k| char::from(b'0' + k as u8))
}

/// Returns the cells of one column of the plot, from the top row down. Each
/// item holds the symbol and the series of the foreground colour. A blank
/// cell is ` .`.
fn column_at(buf: &Buffer, theme: &Theme, x: u16) -> Vec<String> {
    let (_, rows) = plot_of(buf);
    rows.map(|y| {
        let cell = &buf[(x, y)];
        format!("{}{}", cell.symbol(), code(theme, cell.fg))
    })
    .collect()
}

/// Returns the cells of one column of a plot of half blocks. Each item holds
/// the symbol, the series of the foreground colour, and the series of the
/// background colour.
fn halves_at(buf: &Buffer, theme: &Theme, x: u16) -> Vec<String> {
    let (_, rows) = plot_of(buf);
    rows.map(|y| {
        let cell = &buf[(x, y)];
        format!(
            "{}{}{}",
            cell.symbol(),
            code(theme, cell.fg),
            code(theme, cell.bg)
        )
    })
    .collect()
}

/// Asserts that each column of the plot holds the cells of `want`.
fn assert_each_column(buf: &Buffer, theme: &Theme, want: &[&str], what: &str) {
    let (columns, _) = plot_of(buf);
    assert!(columns.len() >= 4, "{what}: the plot must hold columns.");
    for x in columns {
        assert_eq!(column_at(buf, theme, x), want, "{what}: column {x}");
    }
}

/// The cells of the chart of two flat series: 30 at the bottom, and 21 on
/// top of it.
///
/// The first area ends at the row of dots 13 (30 percent), and the second area
/// ends at the row of dots 9 (51 percent). The third row of cells holds the
/// rows of dots 8 to 11, so it holds the rows 9 to 11 of the second band. The
/// fourth row of cells holds the rows 12 to 15: one row of the second band,
/// and three rows of the first band. The first band owns more dots, so the
/// cell takes its colour.
const TWO_BANDS: [&str; 5] = [" .", " .", "⣶1", "⣿0", "⣿0"];

#[test]
fn a_stacked_chart_of_two_series_draws_each_band_in_the_colour_of_its_series() {
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(30.0, 30)), ("system", flat(21.0, 30))]);
    let buf = render(&stacked(&f, &theme), 20, 9);
    assert_eq!(plot_of(&buf).1.len(), 5, "The plot holds 5 rows.");
    assert_each_column(&buf, &theme, &TWO_BANDS, "two series");
}

#[test]
fn a_stacked_chart_of_three_series_draws_each_band_and_gives_a_tie_to_the_later_series() {
    // The three areas end at the rows of dots 15 (20 percent), 10 (45
    // percent), and 5 (75 percent). The second row of cells holds the rows of
    // dots 5 to 7 of the top band. The third row of cells holds two rows of
    // the top band and two rows of the middle band. The tie goes to the top
    // band. The fourth row of cells holds three rows of the middle band
    // and one row of the bottom band.
    let theme = Theme::default();
    let f = frame_of(&[
        ("user", flat(20.0, 30)),
        ("system", flat(25.0, 30)),
        ("nice", flat(30.0, 30)),
    ]);
    let buf = render(&stacked(&f, &theme), 20, 9);
    assert_each_column(
        &buf,
        &theme,
        &[" .", "⣶2", "⣿2", "⣿1", "⣿0"],
        "three series",
    );
}

#[test]
fn the_first_series_lies_at_the_bottom_and_each_later_series_on_top_of_it() {
    // The same two values in the other order. The first band now ends at the
    // row of dots 15 (21 percent), so the fourth row of cells holds three
    // rows of the second band.
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(21.0, 30)), ("system", flat(30.0, 30))]);
    let buf = render(&stacked(&f, &theme), 20, 9);
    assert_each_column(&buf, &theme, &[" .", " .", "⣶1", "⣿1", "⣿0"], "swapped");
}

#[test]
fn a_stacked_chart_of_half_blocks_shows_the_band_of_each_half_of_a_cell() {
    // A plot of 5 rows of half blocks holds 10 rows of dots. The value `v`
    // lies on the row of dots `round((100 - v) * 9 / 100)`. The first area ends
    // at the row 7 (25 percent), and the second area at the row 4 (55 percent).
    // The fourth row of cells holds the rows 6 and 7: the upper half belongs
    // to the second band, and the lower half to the first band.
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(25.0, 30)), ("system", flat(30.0, 30))]);
    let buf = render(&stacked(&f, &theme).marker(Marker::HalfBlock), 20, 9);
    let (columns, _) = plot_of(&buf);
    for x in columns {
        assert_eq!(
            halves_at(&buf, &theme, x),
            [" ..", " ..", "█11", "▀10", "█00"],
            "column {x}"
        );
    }
}

#[test]
fn a_stacked_chart_of_blocks_and_of_octants_gives_each_cell_the_band_of_braille() {
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(30.0, 30)), ("system", flat(21.0, 30))]);
    let braille = render(&stacked(&f, &theme), 20, 9);
    let octant = render(&stacked(&f, &theme).marker(Marker::Octant), 20, 9);
    let colours = |buf: &Buffer| {
        let (columns, rows) = plot_of(buf);
        columns
            .flat_map(|x| rows.clone().map(move |y| (x, y)))
            .map(|at| buf[at].fg)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        colours(&octant),
        colours(&braille),
        "Both markers hold 2 by 4 dots in a cell."
    );
    // A plot of 5 rows of blocks holds 5 rows of dots. The first area ends at
    // the row 3 (30 percent), and the second area at the row 2 (51 percent).
    let block = render(&stacked(&f, &theme).marker(Marker::Block), 20, 9);
    let (columns, rows) = plot_of(&block);
    for x in columns {
        let cells: Vec<(String, char, char)> = rows
            .clone()
            .map(|y| {
                let cell = &block[(x, y)];
                (
                    cell.symbol().to_string(),
                    code(&theme, cell.fg),
                    code(&theme, cell.bg),
                )
            })
            .collect();
        let full = |k: char| ("█".to_string(), k, k);
        let blank = (" ".to_string(), '.', '.');
        assert_eq!(
            cells,
            [blank.clone(), blank, full('1'), full('0'), full('0')],
            "column {x}"
        );
    }
}

#[test]
fn a_band_of_one_row_of_dots_or_more_keeps_a_cell_of_its_own_colour_in_a_short_plot() {
    // Three bands of 60, 25, and 10 percent, as the memory in use, the cache,
    // and a third part. Each item gives the height of the panel, and the cells
    // of each column of its plot from the top row down.
    //
    // - 2 rows: the upper cell holds one row of dots of the first band, two
    //   rows of the second band, and one row of the third band. The cell
    //   shows one colour, and the second band owns the most dots.
    // - 3 rows: the top cell holds two rows of the second band and one row
    //   of the third band, and no other cell holds either of them.
    // - 4 rows: the third row of cells holds two rows of the first band and
    //   two rows of the second band. The top cell holds two rows of the
    //   second band and one row of the third band. The second band takes the
    //   third row of cells, so the third band takes the top cell.
    // - 5 rows: each band owns the most dots of one cell.
    let theme = Theme::default();
    let f = frame_of(&[
        ("used", flat(60.0, 30)),
        ("cache", flat(25.0, 30)),
        ("other", flat(10.0, 30)),
    ]);
    let cases: [(u16, &[&str]); 4] = [
        (6, &["⣿1", "⣿0"]),
        (7, &["⣶1", "⣿0", "⣿0"]),
        (8, &["⣶2", "⣿1", "⣿0", "⣿0"]),
        (9, &["⣶2", "⣿1", "⣿0", "⣿0", "⣿0"]),
    ];
    for (height, want) in cases {
        let buf = render(&stacked(&f, &theme), 20, height);
        assert_each_column(&buf, &theme, want, &format!("height {height}"));
        let octant = render(&stacked(&f, &theme).marker(Marker::Octant), 20, height);
        let (columns, rows) = plot_of(&octant);
        for (x, y) in columns.flat_map(|x| rows.clone().map(move |y| (x, y))) {
            assert_eq!(octant[(x, y)].fg, buf[(x, y)].fg, "octant, height {height}");
        }
    }
    // A cell of half blocks shows two bands. In a plot of 3 rows the top cell
    // holds the second band in its lower half and the third band in its upper
    // half. In a plot of 2 rows the third band is thinner than one row of
    // dots, so it owns no dot.
    for (height, want) in [(6, vec!["▀10", "█00"]), (7, vec!["▀21", "█00", "█00"])] {
        let buf = render(&stacked(&f, &theme).marker(Marker::HalfBlock), 20, height);
        let (columns, _) = plot_of(&buf);
        for x in columns {
            assert_eq!(halves_at(&buf, &theme, x), want, "height {height}");
        }
    }
}

#[test]
fn the_top_of_a_stack_is_the_max_of_the_panel_then_the_max_of_the_columns_then_the_round_sum() {
    // A memory chart stacks the memory in use and the cache under the total.
    // The total is no round number, and the free memory is the space above
    // the stack.
    const GI: f64 = 1024.0 * 1024.0 * 1024.0;
    let theme = Theme::default();
    let memory = |max: Option<f64>| -> Vec<Frame> {
        let column = |name: &str, value: f64| {
            Field::f64(name, flat(value, 3)).with_config(FieldConfig {
                unit: Some("bytes".into()),
                min: Some(0.0),
                max,
                ..FieldConfig::default()
            })
        };
        vec![Frame::new(vec![
            Field::time("time", vec![0, 1000, 2000]),
            column("used", 9.6 * GI),
            column("cache", 3.7 * GI),
        ])]
    };
    let total = memory(Some(15.5 * GI));
    let plain = memory(None);
    let stack =
        |frames| TimeSeriesPanel::new("ram", PanelData::Frames(frames), &theme).stack_series(true);
    let stated = PanelOptions {
        max: Some(20.0 * GI),
        ..PanelOptions::default()
    };
    assert_eq!(
        axis_of(&stack(&total).options(stated)),
        [0.0, 20.0 * GI],
        "The max of the panel wins."
    );
    assert_eq!(
        axis_of(&stack(&total)),
        [0.0, 15.5 * GI],
        "The max that the columns declare is the top while the sum stays below it."
    );
    assert_eq!(
        axis_of(&stack(&plain)),
        [0.0, 16.0 * GI],
        "With no max, the top is the round end of the sum: 13.3 GiB rounds up to 16 GiB."
    );
}

/// The values of one series.
type Values = Vec<Option<f64>>;

/// Returns two series that rise and fall, and their sum.
fn two_waves_and_their_sum() -> (Values, Values, Values) {
    let a: Vec<Option<f64>> = (0..60)
        .map(|i| Some(25.0 + 18.0 * (f64::from(i) / 5.0).sin()))
        .collect();
    let b: Vec<Option<f64>> = (0..60)
        .map(|i| Some(15.0 + 12.0 * (f64::from(i) / 3.0).cos()))
        .collect();
    let sum = a
        .iter()
        .zip(&b)
        .map(|(a, b)| Some(a.unwrap() + b.unwrap()))
        .collect();
    (a, b, sum)
}

/// Returns the dots of a cell, as the symbol of a cell of one colour.
///
/// A cell of half blocks in two colours holds the upper half in the
/// foreground and the lower half in the background. It draws the symbol `▀`
/// with a background colour, and that cell holds both halves, as `█` does.
fn dots_in(cell: &ratatui_core::buffer::Cell, marker: Marker) -> String {
    if marker == Marker::HalfBlock && cell.symbol() == "▀" && cell.bg != Color::Reset {
        return "█".to_string();
    }
    cell.symbol().to_string()
}

#[test]
fn each_cell_of_a_stacked_chart_holds_the_dots_of_the_chart_of_the_sum() {
    let theme = Theme::default();
    let (a, b, sum) = two_waves_and_their_sum();
    let two = frame_of(&[("a", a), ("b", b)]);
    let one = frame_of(&[("sum", sum)]);
    let window = TimeWindow {
        from: 0,
        to: 59_000,
        now: 59_000,
    };
    for marker in [
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
    ] {
        for with_window in [false, true] {
            let mut stack = stacked(&two, &theme).marker(marker);
            let mut single = TimeSeriesPanel::new("cpu", PanelData::Frames(&one), &theme)
                .options(percent())
                .marker(marker);
            // A chart of two series moves by whole cells, and a chart of one
            // series by one column of dots. The two charts take the same grid
            // only for a marker of one column of dots in each cell.
            if with_window {
                if marker.horizontal_subcells() != 1 {
                    continue;
                }
                stack = stack.window(window);
                single = single.window(window);
            }
            let (s, o) = (render(&stack, 50, 14), render(&single, 50, 14));
            let (columns, rows) = plot_of(&s);
            assert_eq!(plot_of(&o), (columns.clone(), rows.clone()));
            let mut marks = 0;
            for x in columns {
                for y in rows.clone() {
                    assert_eq!(
                        dots_in(&s[(x, y)], marker),
                        dots_in(&o[(x, y)], marker),
                        "{marker:?}, window {with_window}, cell ({x}, {y})"
                    );
                    marks += usize::from(s[(x, y)].symbol() != " ");
                }
            }
            assert!(marks > 100, "{marker:?}: the chart must hold marks.");
        }
    }
}

/// Returns the column of the plot that holds the point `i` of `count` points
/// with no window.
fn column_of_point(buf: &Buffer, i: usize, count: usize) -> u16 {
    let (columns, _) = plot_of(buf);
    let dots = usize::from(columns.end - columns.start) * 2;
    let dot = (i * (dots - 1) + (count - 1) / 2) / (count - 1);
    columns.start + (dot / 2) as u16
}

#[test]
fn a_hole_of_a_series_is_a_hole_of_its_band_and_of_each_band_above_it() {
    let theme = Theme::default();
    let with_hole = |value: f64| -> Vec<Option<f64>> {
        (0..60)
            .map(|i| (!(20..=39).contains(&i)).then_some(value))
            .collect()
    };
    // The lower series holds the hole. The column of the hole holds no band.
    let f = frame_of(&[("user", with_hole(30.0)), ("system", flat(21.0, 60))]);
    let buf = render(&stacked(&f, &theme), 40, 9);
    let inside = column_of_point(&buf, 30, 60);
    let outside = column_of_point(&buf, 8, 60);
    assert_eq!(column_at(&buf, &theme, outside), TWO_BANDS);
    assert_eq!(
        column_at(&buf, &theme, inside),
        [" ."; 5],
        "The band above the hole has the hole too, and no value of 0 fills it."
    );
    // The upper series holds the hole. The lower band keeps its values.
    let f = frame_of(&[("user", flat(30.0, 60)), ("system", with_hole(21.0))]);
    let buf = render(&stacked(&f, &theme), 40, 9);
    assert_eq!(column_at(&buf, &theme, outside), TWO_BANDS);
    assert_eq!(
        column_at(&buf, &theme, inside),
        [" .", " .", " .", "⣶0", "⣿0"],
        "The lower band keeps its values in the columns of the hole."
    );
}

#[test]
fn two_series_on_different_moments_add_at_each_moment_of_each_series() {
    let theme = Theme::default();
    // The first series holds a point each second. The second series holds a
    // point at each half second between them.
    let first = Frame::named(
        "user",
        vec![
            Field::time("time", (0..60).map(|i| i * 1000).collect()),
            Field::f64("user", flat(30.0, 60)),
        ],
    );
    let second = Frame::named(
        "system",
        vec![
            Field::time("time", (0..59).map(|i| i * 1000 + 500).collect()),
            Field::f64("system", flat(21.0, 59)),
        ],
    );
    let f = vec![first, second];
    for window in [None, Some((0, 59_000))] {
        let mut panel = stacked(&f, &theme);
        if let Some((from, to)) = window {
            panel = panel.window(TimeWindow { from, to, now: to });
        }
        let buf = render(&panel, 40, 9);
        let (columns, _) = plot_of(&buf);
        // The oldest moment and the newest moment hold a point of the first
        // series alone, so the edges of the plot can differ.
        for x in columns.start + 1..columns.end - 1 {
            assert_eq!(
                column_at(&buf, &theme, x),
                TWO_BANDS,
                "window {window:?}, column {x}"
            );
        }
    }
}

#[test]
fn a_value_below_0_adds_nothing_to_the_stack() {
    let theme = Theme::default();
    let below = frame_of(&[("user", flat(-20.0, 30)), ("system", flat(30.0, 30))]);
    let zero = frame_of(&[("user", flat(0.0, 30)), ("system", flat(30.0, 30))]);
    assert_eq!(
        render(&stacked(&below, &theme), 20, 9),
        render(&stacked(&zero, &theme), 20, 9)
    );
}

/// Returns the ends of the axis of values of a panel.
fn axis_of(panel: &TimeSeriesPanel<'_>) -> [f64; 2] {
    panel.plot().expect("The panel holds data.").0.y_bounds
}

#[test]
fn the_axis_of_a_stacked_chart_starts_at_0_and_covers_the_largest_sum() {
    let theme = Theme::default();
    // The two series peak at different moments. The largest sum is 60, and
    // the largest value of one series is 50.
    let f = frame_of(&[
        ("a", vec![Some(10.0), Some(50.0), Some(10.0)]),
        ("b", vec![Some(40.0), Some(10.0), Some(50.0)]),
    ]);
    let plain = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
    let stack = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).stack_series(true);
    assert_eq!(axis_of(&stack), [0.0, 100.0], "60 rounds up to 100.");
    assert_ne!(axis_of(&plain), axis_of(&stack));
    // Data far from 0 still gives a stack that starts at 0.
    let high = frame_of(&[("a", flat(50.0, 3)), ("b", flat(52.0, 3))]);
    let stack = TimeSeriesPanel::new("p", PanelData::Frames(&high), &theme).stack_series(true);
    assert_eq!(axis_of(&stack), [0.0, 200.0]);
}

#[test]
fn a_declared_limit_holds_the_top_of_a_stack_until_the_sum_passes_it() {
    let theme = Theme::default();
    let share = |name: &str, value: f64| {
        Field::f64(name, flat(value, 3)).with_config(FieldConfig {
            min: Some(0.0),
            max: Some(100.0),
            ..FieldConfig::default()
        })
    };
    let frames = |a: f64, b: f64| {
        vec![Frame::new(vec![
            Field::time("time", vec![0, 1000, 2000]),
            share("user", a),
            share("system", b),
        ])]
    };
    let low = frames(10.0, 5.0);
    let stack = TimeSeriesPanel::new("p", PanelData::Frames(&low), &theme).stack_series(true);
    assert_eq!(axis_of(&stack), [0.0, 100.0], "The limit 100 wins over 20.");
    let over = frames(80.0, 50.0);
    let stack = TimeSeriesPanel::new("p", PanelData::Frames(&over), &theme).stack_series(true);
    assert_eq!(
        axis_of(&stack),
        [0.0, 200.0],
        "A sum of 130 passes the limit."
    );
}

#[test]
fn the_min_and_the_max_of_the_panel_win_over_the_sum() {
    let theme = Theme::default();
    let f = frame_of(&[("a", flat(40.0, 3)), ("b", flat(40.0, 3))]);
    let stack = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .stack_series(true)
        .options(PanelOptions {
            min: Some(20.0),
            max: Some(150.0),
            ..PanelOptions::default()
        });
    assert_eq!(axis_of(&stack), [20.0, 150.0]);
}

#[test]
fn the_base_of_a_stack_is_0_when_the_axis_starts_below_0() {
    // The axis runs from -50 to 100, so ratatui puts the value `v` on the row
    // of dots `round((100 - v) * 19 / 150)`. The value 0 lies on the row 13,
    // 30 on the row 9, and 51 on the row 6. The fill of each band stops at
    // the row of 0, and the last row of cells stays blank.
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(30.0, 30)), ("system", flat(21.0, 30))]);
    let panel = stacked(&f, &theme).options(PanelOptions {
        min: Some(-50.0),
        max: Some(100.0),
        ..PanelOptions::default()
    });
    let buf = render(&panel, 20, 9);
    assert_each_column(
        &buf,
        &theme,
        &[" .", "⣤1", "⣿0", "⠛0", " ."],
        "an axis from -50",
    );
}

/// Returns the place of the first cell of a word in a buffer.
fn find_text(buf: &Buffer, word: &str) -> (u16, u16) {
    let width = word.chars().count() as u16;
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width.saturating_sub(width)).map(move |x| (x, y)))
        .find(|&(x, y)| {
            word.chars()
                .enumerate()
                .all(|(i, c)| buf[(x + i as u16, y)].symbol() == c.to_string())
        })
        .unwrap_or_else(|| panic!("The buffer must hold the word {word}."))
}

#[test]
fn the_legend_lists_the_series_from_the_top_band_down_in_the_colour_of_each_band() {
    let theme = Theme::default();
    // The sum reaches 100, so the bands fill the rows behind the legend.
    let f = frame_of(&[
        ("user", flat(40.0, 30)),
        ("system", flat(30.0, 30)),
        ("nice", flat(30.0, 30)),
    ]);
    let panel = stacked(&f, &theme).show_legend(true);
    // ratatui hides a legend that takes more than a quarter of the height of
    // the chart. A legend of three names takes 5 rows.
    let buf = render(&panel, 80, 26);
    let places: Vec<(u16, u16)> = ["nice", "system", "user"]
        .iter()
        .map(|name| find_text(&buf, name))
        .collect();
    assert!(
        places[0].1 < places[1].1 && places[1].1 < places[2].1,
        "The legend names the top band first. {places:?}"
    );
    for (place, k) in places.iter().zip([2, 1, 0]) {
        assert_eq!(buf[*place].fg, theme.series_color(k), "series {k}");
    }
    // The legend stands in a box, and no band replaces a cell of that box.
    let (x, y) = places[0];
    assert_eq!(buf[(x - 1, y - 1)].symbol(), "┌");
}

/// Asserts that a stacked chart draws each cell of the braille chart with
/// both line markers. ADR 0210 in `docs/contributor/adr` records the rule.
fn assert_braille_in_place_of_a_line(
    what: &str,
    (w, h): (u16, u16),
    panel: &dyn Fn() -> TimeSeriesPanel<'static>,
) {
    let braille = render(&panel().marker(Marker::Braille), w, h);
    assert!(
        braille
            .content()
            .iter()
            .any(|cell| ('\u{2801}'..='\u{28FF}').contains(&cell.symbol().chars().next().unwrap())),
        "{what}: the chart must hold braille characters."
    );
    for marker in [Marker::Line, Marker::HeavyLine] {
        assert_eq!(
            render(&panel().marker(marker), w, h),
            braille,
            "{what}, {marker:?}"
        );
    }
}

#[test]
fn a_stacked_chart_with_a_line_marker_draws_each_cell_of_the_braille_chart() {
    let theme: &'static Theme = Box::leak(Box::default());
    let (a, b, _) = two_waves_and_their_sum();
    let holes = a
        .iter()
        .enumerate()
        .map(|(i, v)| if i % 9 == 4 { None } else { *v })
        .collect();
    let one: &'static [Frame] = frame_of(&[("a", a.clone())]).leak();
    let two: &'static [Frame] = frame_of(&[("a", a), ("b", b.clone())]).leak();
    let three: &'static [Frame] = frame_of(&[("a", holes), ("b", b), ("c", flat(12.0, 60))]).leak();
    let window = TimeWindow {
        from: 0,
        to: 59_000,
        now: 59_000,
    };
    for (count, frames) in [(1, one), (2, two), (3, three)] {
        let plain = move || {
            TimeSeriesPanel::new("cpu", PanelData::Frames(frames), theme).stack_series(true)
        };
        // A panel of 60 by 20 cells draws its legend box.
        for size in [(60, 20), (50, 9), (40, 5)] {
            let check = |what: &str, panel: &dyn Fn() -> TimeSeriesPanel<'static>| {
                assert_braille_in_place_of_a_line(
                    &format!("{what}, {count} series, {size:?}"),
                    size,
                    panel,
                );
            };
            check("no window", &plain);
            check("a window", &|| plain().window(window));
            check("a round step", &|| {
                plain().window(window).step(StepWidth::Round)
            });
            check("no fill", &|| plain().window(window).filled(false));
            check("an axis inside the plot", &|| {
                plain().window(window).axis(ChartAxis::Inside)
            });
            check("a top that clips values", &|| {
                plain().window(window).max_percentile(Some(30.0))
            });
        }
    }
}

/// The field decides, and not the count of the series, so a chart keeps its
/// form when a series appears. A chart with no series still names the moments
/// that its plot shows, and a round step takes them from the marker.
#[test]
fn a_stacked_chart_with_no_series_names_the_moments_of_the_braille_chart() {
    let theme = Theme::default();
    let window = TimeWindow {
        from: 0,
        to: 120_000,
        now: 120_000,
    };
    let draw = |marker: Marker, stack: bool| {
        let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&[]), &theme)
            .axes_with_no_series(true)
            .stack_series(stack)
            .step(StepWidth::Round)
            .marker(marker)
            .window(window);
        render(&panel, 60, 9)
    };
    // The plot holds about 50 cells: 5 seconds in each cell, or 2 seconds in
    // each of the 2 columns of dots of a braille cell.
    assert_ne!(draw(Marker::Line, false), draw(Marker::Braille, false));
    for marker in [Marker::Line, Marker::HeavyLine] {
        assert_eq!(
            draw(marker, true),
            draw(Marker::Braille, true),
            "{marker:?}"
        );
    }
}

/// The first band ends at 32 and the second band ends at 41. A line marker
/// rounds both edges to one row of a plot of 6 rows, so the second band did not
/// show (ADR 0210 in `docs/contributor/adr`).
#[test]
fn a_band_whose_edge_rounds_to_the_row_of_the_band_below_shows_with_a_line_marker() {
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(32.0, 30)), ("system", flat(9.0, 30))]);
    for marker in [Marker::Line, Marker::HeavyLine] {
        let buf = render(&stacked(&f, &theme).marker(marker), 26, 10);
        let (columns, rows) = plot_of(&buf);
        assert_eq!(rows.len(), 6);
        for x in columns {
            assert_eq!(
                column_at(&buf, &theme, x),
                [" .", " .", " .", "⣤1", "⣿0", "⣿0"],
                "{marker:?}, column {x}"
            );
        }
    }
}

#[test]
fn a_stacked_chart_draws_its_bands_also_when_the_caller_turns_the_fill_off() {
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(30.0, 30)), ("system", flat(21.0, 30))]);
    for marker in [Marker::Braille, Marker::HalfBlock] {
        assert_eq!(
            render(&stacked(&f, &theme).marker(marker).filled(false), 20, 9),
            render(&stacked(&f, &theme).marker(marker), 20, 9),
            "{marker:?}"
        );
    }
    let one = frame_of(&[("user", flat(30.0, 30))]);
    assert_eq!(
        render(&stacked(&one, &theme).filled(false), 20, 9),
        render(&stacked(&one, &theme), 20, 9),
        "one series"
    );
}

#[test]
fn a_stacked_chart_draws_no_gradient() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    let one = frame_of(&[("user", flat(60.0, 30))]);
    let two = frame_of(&[("user", flat(30.0, 30)), ("system", flat(21.0, 30))]);
    for f in [&one, &two] {
        assert_eq!(
            render(&stacked(f, &theme).gradient(Some(&gradient)), 20, 9),
            render(&stacked(f, &theme), 20, 9)
        );
    }
    let options = PanelOptions {
        gradient: Some(&gradient),
        ..percent()
    };
    assert_eq!(
        render(&stacked(&one, &theme).options(options), 20, 9),
        render(&stacked(&one, &theme), 20, 9),
        "The gradient of the options changes nothing too."
    );
}

#[test]
fn a_diverging_chart_does_not_stack_its_series() {
    let theme = Theme::default();
    let upload = Field::f64("tx", flat(20.0, 30)).with_config(FieldConfig {
        below: Some(true),
        ..FieldConfig::default()
    });
    let f = vec![Frame::new(vec![
        Field::time("time", (0..30).map(|i| i * 1000).collect()),
        Field::f64("rx", flat(30.0, 30)),
        upload,
    ])];
    // The chart does not stack, so it also keeps a line marker (ADR 0210).
    for marker in [Marker::Braille, Marker::Line, Marker::HeavyLine] {
        let plain = TimeSeriesPanel::new("net", PanelData::Frames(&f), &theme)
            .marker(marker)
            .show_legend(false);
        let stack = TimeSeriesPanel::new("net", PanelData::Frames(&f), &theme)
            .marker(marker)
            .show_legend(false)
            .stack_series(true);
        assert_eq!(render(&stack, 30, 12), render(&plain, 30, 12));
        let plain = plain.diverging(true);
        let stack = stack.diverging(true);
        assert_eq!(render(&stack, 30, 12), render(&plain, 30, 12));
    }
}

#[test]
fn a_stacked_chart_of_one_series_draws_the_filled_chart_of_that_series() {
    let theme = Theme::default();
    let (a, _, _) = two_waves_and_their_sum();
    let f = frame_of(&[("user", a.clone())]);
    let plain = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme).options(percent());
    assert_eq!(
        render(&stacked(&f, &theme), 40, 10),
        render(&plain, 40, 10),
        "A stack of one series is the filled chart of that series."
    );
    // A value below 0 counts as 0 in a stack of one series too.
    let below: Vec<Option<f64>> = a
        .iter()
        .enumerate()
        .map(|(i, v)| if i % 7 == 3 { Some(-15.0) } else { *v })
        .collect();
    let zero: Vec<Option<f64>> = below.iter().map(|v| v.map(|v| v.max(0.0))).collect();
    let below = frame_of(&[("user", below)]);
    let zero = frame_of(&[("user", zero)]);
    let plain = TimeSeriesPanel::new("cpu", PanelData::Frames(&zero), &theme).options(percent());
    assert_eq!(
        render(&stacked(&below, &theme), 40, 10),
        render(&plain, 40, 10)
    );
}

#[test]
fn a_chart_that_states_no_stack_draws_the_buffer_that_it_drew_before() {
    let theme = Theme::default();
    let (a, b, _) = two_waves_and_their_sum();
    let f = frame_of(&[("a", a), ("b", b)]);
    let window = TimeWindow {
        from: 0,
        to: 59_000,
        now: 59_000,
    };
    for marker in [
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
        Marker::Line,
        Marker::HeavyLine,
    ] {
        for filled in [true, false] {
            let panel = || {
                TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
                    .marker(marker)
                    .filled(filled)
                    .window(window)
            };
            assert_eq!(
                render(&panel().stack_series(false), 50, 14),
                render(&panel(), 50, 14),
                "{marker:?}, filled {filled}"
            );
        }
    }
    // The picture of the default chart of two series, with the colour of each
    // cell. The two series overlap, and ADR 0096 chooses the owner of each
    // cell. The code before the stacked chart drew these cells.
    // The picture holds the columns of a label column of 6 cells, the width of
    // a number with no unit. The axis from 0 to 100 now plans the 3 cells of
    // `100` (ADR 0161 in docs/contributor/adr), so the chart states 6 cells.
    let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
        .options(percent())
        .show_legend(false)
        .stack_series(false)
        .label_width(6);
    let buf = render(&panel, 30, 9);
    let (columns, _) = plot_of(&buf);
    let picture: Vec<String> = columns
        .map(|x| column_at(&buf, &theme, x).concat())
        .collect();
    assert_eq!(picture, BEFORE_THE_STACK);
}

/// The columns of the plot of the chart of the last test, from the left. Each
/// item holds the cells of one column from the top row down, with the symbol
/// and the series of each cell. The code at the commit `be399ea` drew these
/// cells.
const BEFORE_THE_STACK: [&str; 21] = [
    " . . .⣤1⣿1",
    " . .⢀0⡀1⣿1",
    " . .⣀0⣿0⣦1",
    " . .⣀0⣿0⣤1",
    " . .⡀0⣿0⣴1",
    " . . .⢀1⣿1",
    " . . .⣤1⣿0",
    " . . .⣤1⣶0",
    " . . . .⣿1",
    " . . . .⣤1",
    " . . .⢀0⣤1",
    " . . .⣴0⣾1",
    " . . .⣠1⣿1",
    " . .⣀0⣤1⣿1",
    " . .⣀0⡀1⣿1",
    " . . .⣿0⣶1",
    " . . .⣦0⣤1",
    " . . . .⣴1",
    " . . .⢀1⣿1",
    " . . .⣤1⣤0",
    " . . .⣄1⣶0",
];

#[test]
fn a_stacked_chart_draws_every_size_from_0_to_120_by_0_to_12_with_no_panic() {
    let theme = Theme::default();
    let values = |base: f64| -> Vec<Option<f64>> {
        (0..40)
            .map(|i| (i % 9 != 4).then(|| base + f64::from(i % 5) * 3.0))
            .collect()
    };
    let f = frame_of(&[
        ("user", values(20.0)),
        ("system", values(5.0)),
        ("nice", values(1.0)),
    ]);
    let window = TimeWindow {
        from: 0,
        to: 39_000,
        now: 39_000,
    };
    for marker in [Marker::Braille, Marker::HalfBlock, Marker::Line] {
        for w in 0..=120 {
            for h in 0..=12 {
                let panel = TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
                    .marker(marker)
                    .window(window)
                    .stack_series(true);
                render(&panel, w, h);
            }
        }
    }
}

/// A stacked chart can write its time labels in the line of the time axis
/// (ADR 0142 in docs/contributor/adr). The chart then still draws the bottom
/// border of the panel, the line of the axis with its labels, and both bands.
#[test]
fn a_stacked_chart_with_the_time_labels_in_the_line_draws_the_axis_line_and_the_border() {
    let theme = Theme::default();
    let frames = frame_of(&[("user", flat(30.0, 60)), ("system", flat(20.0, 60))]);
    let panel = stacked(&frames, &theme).time_label_place(TimeLabelPlace::InTheLine);
    let buf = render(&panel, 40, 10);
    let rows: Vec<String> = (0..10)
        .map(|y| (0..40).map(|x| buf[(x, y)].symbol().to_string()).collect())
        .collect();
    let bottom = &rows[9];
    assert!(
        bottom.starts_with('╰') && bottom.ends_with('╯'),
        "The bottom border must stay. Row: {bottom:?}"
    );
    let line = &rows[8];
    assert!(
        line.contains('└') && line.contains("now"),
        "The row above the border must hold the axis line and the labels. Row: {line:?}"
    );
    let colours: std::collections::HashSet<Color> = (1..39)
        .flat_map(|x| (1..8).map(move |y| (x, y)))
        .filter(|&(x, y)| buf[(x, y)].symbol() != " ")
        .filter_map(|(x, y)| buf[(x, y)].style().fg)
        .collect();
    for k in 0..2 {
        assert!(
            colours.contains(&theme.series_color(k)),
            "The band of series {k} must show its colour."
        );
    }
}

// The tests below hold the rule that cuts the edge of a band to the ends of
// the axis of values. ADR 0192 in docs/contributor/adr records the rule.

/// Returns each cell of the buffer that lies outside the plot.
fn outside_the_plot(buf: &Buffer) -> Vec<(u16, u16, String)> {
    let (columns, rows) = plot_of(buf);
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .filter(|(x, y)| !columns.contains(x) || !rows.contains(y))
        .map(|(x, y)| (x, y, format!("{:?}", buf[(x, y)])))
        .collect()
}

#[test]
fn a_band_whose_edge_lies_above_the_top_of_the_axis_fills_up_to_the_top() {
    // The sum is 120 on an axis from 0 to 100. The first area ends at the row
    // of dots 8 (60 percent). The second area passes the top, so it fills
    // each row of dots above the first area.
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(60.0, 30)), ("system", flat(60.0, 30))]);
    let buf = render(&stacked(&f, &theme), 20, 9);
    assert_each_column(
        &buf,
        &theme,
        &["⣿1", "⣿1", "⣿0", "⣿0", "⣿0"],
        "a sum above the top",
    );
    let low = frame_of(&[("user", flat(10.0, 30)), ("system", flat(10.0, 30))]);
    assert_eq!(
        outside_the_plot(&buf),
        outside_the_plot(&render(&stacked(&low, &theme), 20, 9)),
        "The chart must draw no dot outside the plot."
    );
}

#[test]
fn a_band_whose_edge_crosses_the_top_fills_up_to_the_top_from_that_place() {
    // The first series stays at 50, and the second series rises from 0 to
    // 100. The sum passes the top of the axis in the middle of the window.
    // Each column after that place holds the second band up to the top.
    let theme = Theme::default();
    let rise: Vec<Option<f64>> = (0..31).map(|i| Some(f64::from(i) * 100.0 / 30.0)).collect();
    let f = frame_of(&[("user", flat(50.0, 31)), ("system", rise)]);
    let buf = render(&stacked(&f, &theme), 40, 9);
    let (columns, rows) = plot_of(&buf);
    let right = columns.end - 8..columns.end;
    for x in right {
        assert_eq!(
            column_at(&buf, &theme, x)[0],
            "⣿1",
            "Column {x} must fill the top row with the second band.\n{:?}",
            rows
        );
    }
    let first = columns.start;
    assert_eq!(
        column_at(&buf, &theme, first)[0],
        " .",
        "The first column holds a sum of 50, so its top row stays empty."
    );
}

#[test]
fn a_band_whose_edge_lies_below_a_stated_min_draws_no_dot_and_the_band_above_fills_from_the_bottom()
{
    // The axis runs from 50 to 100. The first series is 30, below the axis,
    // and the sum is 70. The base of the stack is the bottom of the axis, so
    // the first band holds no dot. The second band fills from the bottom of
    // the plot to 70.
    let theme = Theme::default();
    let f = frame_of(&[("user", flat(30.0, 30)), ("system", flat(40.0, 30))]);
    let from_50 = PanelOptions {
        min: Some(50.0),
        max: Some(100.0),
        ..PanelOptions::default()
    };
    let panel = |marker| {
        TimeSeriesPanel::new("cpu", PanelData::Frames(&f), &theme)
            .options(from_50)
            .show_legend(false)
            .stack_series(true)
            .marker(marker)
    };
    // 20 rows of dots: the value 70 lies on the row round(30 * 19 / 50) = 11.
    let buf = render(&panel(Marker::Braille), 20, 9);
    assert_each_column(
        &buf,
        &theme,
        &[" .", " .", "⣀1", "⣿1", "⣿1"],
        "braille from 50",
    );
    // 5 rows of blocks: the value 70 lies on the row round(30 * 4 / 50) = 2.
    // A dot of the first band on the bottom row would take that row.
    let block = render(&panel(Marker::Block), 20, 9);
    let (columns, rows) = plot_of(&block);
    for x in columns {
        let cells: Vec<String> = rows
            .clone()
            .map(|y| {
                format!(
                    "{}{}",
                    block[(x, y)].symbol(),
                    code(&theme, block[(x, y)].fg)
                )
            })
            .collect();
        assert_eq!(cells, [" .", " .", "█1", "█1", "█1"], "blocks, column {x}");
    }
}

#[test]
fn a_stacked_chart_of_three_series_above_the_top_draws_no_band_that_lies_wholly_above_it() {
    // The sums are 75, 115, and 155. The third band lies wholly above the
    // top, so it owns no dot. The second band fills from 75 to the top.
    let theme = Theme::default();
    let f = frame_of(&[
        ("user", flat(75.0, 30)),
        ("system", flat(40.0, 30)),
        ("nice", flat(40.0, 30)),
    ]);
    let buf = render(&stacked(&f, &theme), 20, 9);
    // The first area ends at the row of dots round(25 * 19 / 100) = 5. The
    // second row of cells holds the rows of dots 4 to 7. It therefore holds
    // one row of the second band and three rows of the first band.
    assert_each_column(
        &buf,
        &theme,
        &["⣿1", "⣿0", "⣿0", "⣿0", "⣿0"],
        "three sums above the top",
    );
}

/// Cuts the edge of one run that holds each point.
fn cut_one(points: &[(f64, f64)], bounds: [f64; 2], base: f64) -> Option<Runs> {
    cut_edge(
        points,
        std::slice::from_ref(&(0..points.len())),
        bounds,
        base,
    )
}

#[test]
fn the_cut_of_an_edge_adds_a_point_where_a_line_crosses_an_end_and_moves_each_point_past_it() {
    let points = [(0.0, 50.0), (10.0, 150.0), (20.0, 150.0), (30.0, 50.0)];
    let cut = cut_one(&points, [0.0, 100.0], 0.0).expect("Points pass the top.");
    assert_eq!(
        cut.points,
        vec![
            (0.0, 50.0),
            (5.0, 100.0),
            (10.0, 100.0),
            (20.0, 100.0),
            (25.0, 100.0),
            (30.0, 50.0)
        ]
    );
    assert_eq!(cut.runs, vec![0..6], "The new points stay in their run.");
}

#[test]
fn the_cut_of_an_edge_keeps_each_run_apart() {
    let points = [(0.0, 50.0), (10.0, 150.0), (20.0, 10.0), (30.0, 20.0)];
    let cut = cut_edge(&points, &[0..2, 2..4], [0.0, 100.0], 0.0).expect("A point passes the top.");
    assert_eq!(
        cut.points,
        vec![
            (0.0, 50.0),
            (5.0, 100.0),
            (10.0, 100.0),
            (20.0, 10.0),
            (30.0, 20.0)
        ]
    );
    assert_eq!(
        cut.runs,
        vec![0..3, 3..5],
        "A hole between two runs stays a hole."
    );
}

#[test]
fn a_line_that_crosses_both_ends_gets_a_point_on_each_end_in_the_order_of_time() {
    // The base lies in the middle of the axis, as the zero line of a
    // diverging chart does. The line falls from above the top to below the
    // bottom.
    let points = [(0.0, 20.0), (40.0, -20.0)];
    let cut = cut_one(&points, [-10.0, 10.0], 0.0).expect("Both points pass.");
    assert_eq!(
        cut.points,
        vec![(0.0, 10.0), (10.0, 10.0), (30.0, -10.0), (40.0, -10.0)]
    );
    let back: Vec<(f64, f64)> = points.iter().rev().map(|&(x, y)| (40.0 - x, y)).collect();
    let cut = cut_one(&back, [-10.0, 10.0], 0.0).expect("Both points pass.");
    assert_eq!(
        cut.points,
        vec![(0.0, -10.0), (10.0, -10.0), (30.0, 10.0), (40.0, 10.0)]
    );
}

#[test]
fn the_cut_keeps_each_point_past_the_end_that_the_base_lies_on() {
    // The base is the bottom of the axis. A point below the bottom therefore
    // keeps its value, and the line gets no point on the bottom.
    let points = [(0.0, 50.0), (10.0, -50.0)];
    assert_eq!(
        cut_one(&points, [0.0, 100.0], 0.0),
        None,
        "No point passes the top."
    );
    let points = [(0.0, 150.0), (10.0, -50.0)];
    let cut = cut_one(&points, [0.0, 100.0], 0.0).expect("A point passes the top.");
    assert_eq!(cut.points, vec![(0.0, 100.0), (2.5, 100.0), (10.0, -50.0)]);
}

#[test]
fn the_cut_changes_nothing_on_an_axis_with_no_height() {
    let points = [(0.0, 150.0)];
    assert_eq!(cut_one(&points, [100.0, 100.0], 0.0), None);
    assert_eq!(cut_one(&points, [f64::NAN, 100.0], 0.0), None);
}
