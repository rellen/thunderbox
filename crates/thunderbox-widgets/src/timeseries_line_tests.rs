//! Tests of the markers that draw a chart as a line of box drawing characters.
//!
//! ADR 0123 in `docs/contributor/adr` records the rules. The tests that hold
//! the goal of ADR 0113, a column that keeps its character while the window
//! moves, are in `timeseries_steady_tests.rs`.

use super::*;
use thunderbox_core::Field;

/// The first moment of the chart of the tests. A whole number of seconds, so a
/// step of 1,000 milliseconds starts at each sample.
const BASE: i64 = 1_764_500_000_000;

/// The marker `Line` and the marker `HeavyLine`.
const LINE_MARKERS: [Marker; 2] = [Marker::Line, Marker::HeavyLine];

/// What one column of one series holds.
#[derive(Clone, Copy, Debug)]
enum Sample {
    /// A value that lies in this row of the plot, counted from the bottom.
    Row(u16),
    /// A hole: the sample exists and holds no value.
    Hole,
    /// No sample at all. The data source did not answer for this step.
    Missing,
}

use Sample::{Hole, Missing, Row};

/// Returns the rows of a list of numbers, so a test can write `rows(&[0, 3])`.
fn rows(numbers: &[u16]) -> Vec<Sample> {
    numbers.iter().map(|n| Row(*n)).collect()
}

/// Returns the panel options of a plot of `height` rows. The axis of values
/// runs from 0 to the last row, so a value is a row.
fn options(height: u16) -> PanelOptions<'static> {
    PanelOptions {
        min: Some(0.0),
        max: Some(f64::from(height - 1)),
        ..Default::default()
    }
}

/// Returns the frames of a chart with one sample for each column.
///
/// The step of the grid is one second, and sample `c` lies in the middle of
/// the step of column `c`. The window ends in the step of the last column.
fn frames_of(series: &[Vec<Sample>]) -> (Vec<Frame>, TimeWindow) {
    let columns = series[0].len() as i64;
    let at = |c: i64| BASE + c * 1000 + 500;
    let present: Vec<i64> = (0..columns)
        .filter(|&c| series.iter().any(|s| !matches!(s[c as usize], Missing)))
        .collect();
    let mut fields = vec![Field::time(
        "time",
        present.iter().map(|&c| at(c)).collect(),
    )];
    for (k, samples) in series.iter().enumerate() {
        let values = present
            .iter()
            .map(|&c| match samples[c as usize] {
                Row(row) => Some(f64::from(row)),
                Hole | Missing => None,
            })
            .collect();
        fields.push(Field::f64(format!("s{k}"), values));
    }
    let to = at(columns - 1);
    let window = TimeWindow {
        from: to - columns * 1000,
        to,
        now: to,
    };
    (vec![Frame::new(fields)], window)
}

/// Draws a chart of 21 cells by 9 cells. Its plot holds 12 columns and 5 rows.
fn small_chart(marker: Marker, series: &[Vec<Sample>], filled: bool) -> Buffer {
    let theme = Theme::default();
    let (frames, window) = frames_of(series);
    // The pictures of these tests need a plot of 12 columns, and so a label
    // column of 6 cells. The labels `0` to `4` plan 1 cell (ADR 0161 in
    // docs/contributor/adr), so the chart states the 6 cells.
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .options(options(5))
        .marker(marker)
        .filled(filled)
        .window(window)
        .label_width(6);
    let area = Rect::new(0, 0, 21, 9);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    buf
}

/// Returns the cell of the plot at a column and a row counted from the bottom.
/// The plot of `small_chart` starts at the cell 8, 1.
fn cell_at(buf: &Buffer, column: u16, row: u16) -> &Cell {
    &buf[(8 + column, 5 - row)]
}

/// Returns the text of the plot of `small_chart`, from the top row down.
fn plot_text(buf: &Buffer) -> Vec<String> {
    (1..=5)
        .map(|y| (8..20).map(|x| buf[(x, y)].symbol().to_string()).collect())
        .collect()
}

/// The rows of the chart that the picture by hand shows.
const LEVELS: [u16; 12] = [0, 0, 3, 3, 1, 4, 4, 2, 2, 2, 0, 0];

#[test]
fn the_arc_line_draws_the_chart_that_a_person_wrote_by_hand() {
    let buf = small_chart(Marker::Line, &[rows(&LEVELS)], false);
    assert_eq!(
        plot_text(&buf),
        [
            "     ╭─╮    ",
            "  ╭─╮│ │    ",
            "  │ ││ ╰──╮ ",
            "  │ ╰╯    │ ",
            "──╯       ╰─",
        ],
        "{}",
        plot_text(&buf).join("\n")
    );
}

#[test]
fn the_heavy_line_draws_the_chart_that_a_person_wrote_by_hand() {
    let buf = small_chart(Marker::HeavyLine, &[rows(&LEVELS)], false);
    assert_eq!(
        plot_text(&buf),
        [
            "     ┏━┓    ",
            "  ┏━┓┃ ┃    ",
            "  ┃ ┃┃ ┗━━┓ ",
            "  ┃ ┗┛    ┃ ",
            "━━┛       ┗━",
        ],
        "{}",
        plot_text(&buf).join("\n")
    );
}

#[test]
fn a_chart_with_a_line_marker_keeps_the_frame_of_the_chart() {
    for marker in LINE_MARKERS {
        let buf = small_chart(marker, &[rows(&LEVELS)], false);
        let text = screen(&buf);
        assert!(
            text[0].starts_with('╭') && text[0].contains('p'),
            "{text:?}"
        );
        assert!(text[6].contains('└'), "The chart draws the axes. {text:?}");
        assert!(
            text[7].contains("now"),
            "The chart draws the labels. {text:?}"
        );
        assert!(
            text[5].contains('0'),
            "The chart draws the labels of values."
        );
    }
}

/// Returns the screen as lines of text.
fn screen(buf: &Buffer) -> Vec<String> {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol().to_string())
                .collect()
        })
        .collect()
}

#[test]
fn a_column_after_a_hole_starts_with_the_horizontal_character() {
    // The value after the hole is row 3, and the value before it is row 0. A
    // chart that did not cut the line would draw a rise in the column 4.
    let series = [vec![
        Row(0),
        Row(0),
        Hole,
        Hole,
        Row(3),
        Row(3),
        Row(1),
        Row(1),
        Hole,
        Row(2),
        Row(2),
        Row(2),
    ]];
    for marker in LINE_MARKERS {
        let buf = small_chart(marker, &series, false);
        let (flat, vertical) = if marker == Marker::Line {
            ("─", "│")
        } else {
            ("━", "┃")
        };
        for hole in [2, 3, 8] {
            let column: String = (0..5)
                .map(|r| cell_at(&buf, hole, r).symbol().to_string())
                .collect();
            assert_eq!(
                column.trim(),
                "",
                "A hole leaves its column empty. {marker:?}"
            );
        }
        assert_eq!(cell_at(&buf, 4, 3).symbol(), flat);
        assert_eq!(cell_at(&buf, 9, 2).symbol(), flat);
        for row in 0..5 {
            for column in [4, 9] {
                if row != 3 && row != 2 {
                    assert_ne!(cell_at(&buf, column, row).symbol(), vertical);
                }
            }
        }
        assert_eq!(cell_at(&buf, 4, 2).symbol(), " ", "{marker:?}");
    }
}

#[test]
fn a_step_with_no_sample_holds_the_row_of_the_sample_before_it() {
    // The columns 1 and 2 hold no sample, and the line joins its two samples
    // (ADR 0069). The columns of the gap stay in the row 3. The rise comes
    // in the column of the next sample.
    let series = [vec![
        Row(3),
        Missing,
        Missing,
        Row(0),
        Row(0),
        Row(0),
        Row(0),
        Row(0),
        Row(0),
        Row(0),
        Row(0),
        Row(0),
    ]];
    let buf = small_chart(Marker::Line, &series, false);
    let text = plot_text(&buf);
    assert_eq!(text[1], "───╮        ", "{text:#?}");
    assert_eq!(text[4], "   ╰────────", "{text:#?}");
}

#[test]
fn no_line_follows_the_newest_sample_of_a_series() {
    // The data covers the first 6 columns of the plot. A chart that held the
    // last level to the right edge would draw a line where no data exists.
    let mut series = rows(&[1, 1, 2, 2, 3, 3]);
    series.extend([Missing; 6]);
    let buf = small_chart(Marker::Line, &[series, vec![Row(0); 12]], false);
    // Series 1 holds a value in each column, so it fixes the length of the plot.
    assert_eq!(
        plot_text(&buf),
        [
            "            ",
            "    ╭─      ",
            "  ╭─╯       ",
            "──╯         ",
            "────────────",
        ]
    );
}

/// Returns the colour of the foreground of a cell.
fn fg(buf: &Buffer, column: u16, row: u16) -> Color {
    cell_at(buf, column, row).fg
}

#[test]
fn where_two_series_share_a_cell_the_later_series_wins_the_cell() {
    // Series 0 stays in the row 2. Series 1 rises from the row 0 to the row 4
    // in the column 5, so its vertical character crosses the row 2.
    let flat = vec![Row(2); 12];
    let mut climb = vec![Row(0); 5];
    climb.extend(vec![Row(4); 7]);
    let theme = Theme::default();
    let (first, second) = (theme.series_color(0), theme.series_color(1));
    for marker in LINE_MARKERS {
        let buf = small_chart(marker, &[flat.clone(), climb.clone()], false);
        // The cell of the row 2 in the column 5 holds the vertical character
        // of series 1, and the colour of series 1.
        let vertical = if marker == Marker::Line { "│" } else { "┃" };
        assert_eq!(cell_at(&buf, 5, 2).symbol(), vertical);
        assert_eq!(fg(&buf, 5, 2), second);
        // The columns beside it keep the horizontal character of series 0.
        let flat_char = if marker == Marker::Line { "─" } else { "━" };
        assert_eq!(cell_at(&buf, 4, 2).symbol(), flat_char);
        assert_eq!(fg(&buf, 4, 2), first);
        assert_eq!(fg(&buf, 6, 4), second);
        // The order of the series decides the cell. With the other order,
        // the flat series is the later series.
        let buf = small_chart(marker, &[climb.clone(), flat.clone()], false);
        assert_eq!(cell_at(&buf, 5, 2).symbol(), flat_char);
        assert_eq!(fg(&buf, 5, 2), second);
    }
}

#[test]
fn a_line_marker_draws_no_fill() {
    let one = vec![rows(&LEVELS)];
    let two = vec![rows(&LEVELS), rows(&[4, 4, 4, 1, 1, 0, 0, 3, 3, 3, 2, 2])];
    for marker in LINE_MARKERS {
        for series in [&one, &two] {
            let filled = small_chart(marker, series, true);
            let plain = small_chart(marker, series, false);
            assert_eq!(filled, plain, "{marker:?}: the fill changes no cell.");
            let all = plot_text(&filled).join("");
            assert!(
                all.chars().all(|c| " ─│╭╮╯╰━┃┏┓┛┗".contains(c)),
                "The chart draws the line alone. {all}"
            );
        }
    }
}

#[test]
fn a_legend_keeps_its_text_over_a_line_marker() {
    // The line of the first series runs along the top row, under the legend.
    let theme = Theme::default();
    let top = vec![Row(13); 31];
    let low = vec![Row(0); 31];
    let (frames, window) = frames_of(&[top, low]);
    for marker in LINE_MARKERS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(options(14))
            .marker(marker)
            .window(window);
        // The legend of ratatui takes a quarter of the height of the chart at
        // most. A legend of two names needs 4 rows, so the chart needs 16 rows
        // or more.
        let area = Rect::new(0, 0, 40, 18);
        let mut buf = Buffer::empty(area);
        (&panel).render(area, &mut buf);
        let text = screen(&buf).join("\n");
        assert!(text.contains("s0") && text.contains("s1"), "{text}");
        // The box of the legend starts in the top row of the plot, over the
        // line of series 0, and the line leaves the box whole.
        let corner = (0..40).find(|&x| buf[(x, 1)].symbol() == "┌");
        let x = corner.expect("The legend holds a box in the top row.");
        assert_eq!(buf[(x + 1, 2)].symbol(), "s");
        assert_eq!(buf[(x + 1, 3)].symbol(), "s");
        assert_eq!(buf[(x + 1, 1)].symbol(), "─", "{text}");
    }
}

#[test]
fn a_chart_with_no_window_draws_one_character_in_each_column() {
    let theme = Theme::default();
    let stamps: Vec<i64> = (0..40).map(|k| BASE + k * 1000).collect();
    let values = (0..40)
        .map(|k| Some(50.0 + 40.0 * (f64::from(k) / 5.0).sin()))
        .collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("s0", values),
    ])];
    for marker in LINE_MARKERS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme).marker(marker);
        let area = Rect::new(0, 0, 40, 10);
        let mut buf = Buffer::empty(area);
        (&panel).render(area, &mut buf);
        let (axis_x, axis_y) = (0..10)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .find(|&(x, y)| buf[(x, y)].symbol() == "└")
            .expect("The chart draws its axes.");
        for x in axis_x + 1..39 {
            let marks = (1..axis_y)
                .filter(|&y| "─│╭╮╯╰━┃┏┓┛┗".contains(buf[(x, y)].symbol()))
                .count();
            assert!(marks >= 1, "The column {x} holds no line. {marker:?}");
        }
    }
}

/// Draws a rise from the row 0 to the last row of a plot of `height` rows,
/// with a gradient.
fn rising_with_gradient(marker: Marker, height: u16, gradient: &Gradient) -> Buffer {
    let theme = Theme::default();
    let columns = 20_i64;
    let stamps: Vec<i64> = (0..columns).map(|c| BASE + c * 1000 + 500).collect();
    let values = (0..columns)
        .map(|c| Some(c as f64 * f64::from(height - 1) / (columns - 1) as f64))
        .collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps.clone()),
        Field::f64("s0", values),
    ])];
    let to = stamps[stamps.len() - 1];
    let window = TimeWindow {
        from: to - columns * 1000,
        to,
        now: to,
    };
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .options(options(height))
        .marker(marker)
        .gradient(Some(gradient))
        .window(window);
    let area = Rect::new(0, 0, 29, height + 4);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    buf
}

/// Returns the colours of the line cells of each row of the plot, from the top
/// row down.
fn colours_of_the_rows(buf: &Buffer) -> Vec<Vec<Color>> {
    let height = buf.area.height - 4;
    (1..=height)
        .map(|y| {
            let mut colours: Vec<Color> = (8..buf.area.width - 1)
                .filter(|&x| "─│╭╮╯╰━┃┏┓┛┗".contains(buf[(x, y)].symbol()))
                .map(|x| buf[(x, y)].fg)
                .collect();
            colours.sort_by_key(|c| format!("{c:?}"));
            colours.dedup();
            colours
        })
        .collect()
}

#[test]
fn a_chart_of_one_series_colours_each_cell_of_a_line_by_the_height_of_its_row() {
    let gradient = Gradient::default();
    for marker in LINE_MARKERS {
        let buf = rising_with_gradient(marker, 3, &gradient);
        assert_eq!(
            colours_of_the_rows(&buf),
            vec![vec![Color::Red], vec![Color::Yellow], vec![Color::Green]],
            "{marker:?}"
        );
        let buf = rising_with_gradient(marker, 4, &gradient);
        assert_eq!(
            colours_of_the_rows(&buf),
            vec![
                vec![Color::Red],
                vec![Color::Yellow],
                vec![Color::Yellow],
                vec![Color::Green]
            ],
            "{marker:?}"
        );
    }
}

#[test]
fn a_chart_of_one_row_colours_each_cell_of_a_line_by_the_value_of_its_column() {
    let gradient = Gradient::default();
    for marker in LINE_MARKERS {
        // The values 0 to 0 hold one row. The axis ends at 0 and at 1, so the
        // value of a column is its place on a rise from 0 to 0.
        let buf = rising_with_gradient(marker, 1, &gradient);
        let all: Vec<Vec<Color>> = colours_of_the_rows(&buf);
        assert_eq!(all.len(), 1);
        assert_eq!(
            all[0],
            vec![Color::Green],
            "The values of a flat plot stay low. {marker:?}"
        );
    }
    // A plot of one row with values that rise past each level of the
    // gradient shows each colour of that gradient.
    let theme = Theme::default();
    let columns = 20_i64;
    let stamps: Vec<i64> = (0..columns).map(|c| BASE + c * 1000 + 500).collect();
    let values = (0..columns).map(|c| Some(c as f64 * 90.0 / 19.0)).collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps.clone()),
        Field::f64("s0", values),
    ])];
    let to = stamps[stamps.len() - 1];
    let window = TimeWindow {
        from: to - columns * 1000,
        to,
        now: to,
    };
    for marker in LINE_MARKERS {
        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(PanelOptions {
                min: Some(0.0),
                max: Some(90.0),
                ..Default::default()
            })
            .marker(marker)
            .gradient(Some(&gradient))
            .window(window);
        let area = Rect::new(0, 0, 29, 5);
        let mut buf = Buffer::empty(area);
        (&panel).render(area, &mut buf);
        assert_eq!(
            colours_of_the_rows(&buf),
            vec![vec![Color::Green, Color::Red, Color::Yellow]],
            "{marker:?}"
        );
    }
}

#[test]
fn a_chart_of_two_series_takes_no_gradient() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    let (frames, window) = frames_of(&[rows(&LEVELS), rows(&[4; 12])]);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .options(options(5))
        .marker(Marker::Line)
        .gradient(Some(&gradient))
        .window(window);
    let area = Rect::new(0, 0, 21, 9);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    assert_eq!(fg(&buf, 0, 0), theme.series_color(0));
    assert_eq!(fg(&buf, 0, 4), theme.series_color(1));
}

/// Returns the text of the plot of a diverging chart, from the top row down.
fn diverging_text(marker: Marker, upper: &[u16], lower: &[u16]) -> Vec<String> {
    let theme = Theme::default();
    let columns = upper.len() as i64;
    let stamps: Vec<i64> = (0..columns).map(|c| BASE + c * 1000 + 500).collect();
    let as_values = |rows: &[u16]| rows.iter().map(|r| Some(f64::from(*r))).collect();
    let mut up = Field::f64("up", as_values(upper));
    let mut down = Field::f64("down", as_values(lower));
    up.config.below = Some(false);
    down.config.below = Some(true);
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps.clone()),
        up,
        down,
    ])];
    let to = stamps[stamps.len() - 1];
    let window = TimeWindow {
        from: to - columns * 1000,
        to,
        now: to,
    };
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .options(PanelOptions {
            max: Some(2.0),
            ..Default::default()
        })
        .marker(marker)
        .diverging(true)
        .window(window);
    // The plot holds 6 rows, 3 above the zero line and 3 below it.
    let area = Rect::new(0, 0, 21, 10);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    (1..=6)
        .map(|y| (8..20).map(|x| buf[(x, y)].symbol().to_string()).collect())
        .collect()
}

#[test]
fn a_diverging_chart_draws_the_lower_side_as_the_mirror_of_the_upper_side() {
    let magnitudes = [0, 0, 2, 2, 1, 1, 0, 2, 0, 0, 1, 1];
    for marker in LINE_MARKERS {
        let text = diverging_text(marker, &magnitudes, &magnitudes);
        assert_eq!(text.len(), 6);
        // Turn the lower side upside down. A rise on the screen is a fall on
        // the screen, so each corner takes the corner that faces the other way.
        let mirror = |c: char| match c {
            '╭' => '╰',
            '╰' => '╭',
            '╮' => '╯',
            '╯' => '╮',
            '┏' => '┗',
            '┗' => '┏',
            '┓' => '┛',
            '┛' => '┓',
            other => other,
        };
        let upper = &text[..3];
        let lower: Vec<String> = text[3..]
            .iter()
            .rev()
            .map(|row| row.chars().map(mirror).collect())
            .collect();
        assert_eq!(upper, lower.as_slice(), "{marker:?}\n{}", text.join("\n"));
        assert!(upper.iter().any(|row| row.trim() != ""), "{text:?}");
    }
}

#[test]
fn the_two_line_markers_draw_in_a_small_area_without_a_panic() {
    let theme = Theme::default();
    let (frames, window) = frames_of(&[rows(&LEVELS), rows(&[1; 12])]);
    for marker in LINE_MARKERS {
        for diverging in [false, true] {
            for filled in [false, true] {
                for w in 0..=45_u16 {
                    for h in 0..=12_u16 {
                        let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
                            .marker(marker)
                            .diverging(diverging)
                            .filled(filled)
                            .window(window);
                        let area = Rect::new(0, 0, w, h);
                        let mut buf = Buffer::empty(area);
                        (&panel).render(area, &mut buf);
                    }
                }
            }
        }
    }
}

#[test]
fn a_line_marker_asks_for_one_point_in_each_cell() {
    for marker in LINE_MARKERS {
        assert_eq!(marker.horizontal_subcells(), 1);
        assert_eq!(marker.vertical_subcells(), 1);
    }
}
