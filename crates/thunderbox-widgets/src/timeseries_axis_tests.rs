//! Tests of the rules of the axis of values of a chart.
//!
//! ADR 0113 in `docs/contributor/adr` records the rules. A chart with no stated
//! limit takes round ends, so its axis changes only when the data passes a
//! round number. The column of the labels has one width. The frames of these
//! tests declare no limit. That width therefore depends on the unit and on the
//! form of the number, and not on the labels of one frame. ADR 0161 states the
//! rules of the width, and `timeseries_plan_tests.rs` holds their tests.

use super::*;
use thunderbox_core::{Field, Frame, Gradient, Scale, StepWidth, TimeWindow};

const MI: f64 = 1024.0 * 1024.0;

/// Returns a frame of one series whose column holds the unit.
fn frame(unit: &str, values: &[f64]) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..values.len() as i64).map(|i| i * 1000).collect();
    let mut field = Field::f64("v", values.iter().map(|v| Some(*v)).collect());
    field.config.unit = Some(unit.into());
    vec![Frame::new(vec![Field::time("time", stamps), field])]
}

/// Returns 30 values that rise to `peak`.
fn rise_to(peak: f64) -> Vec<f64> {
    (0..30).map(|i| peak * f64::from(i) / 29.0).collect()
}

/// Draws a panel into a plain buffer.
fn draw(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the labels of the axis of values, from the top row to the lowest
/// label. A label has no space at its sides.
fn value_labels(buf: &Buffer) -> Vec<String> {
    let axis_x = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.")
        .0;
    (1..buf.area.height - 1)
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

fn labels_of(unit: &str, peak: f64, options: PanelOptions<'_>) -> Vec<String> {
    let f = frame(unit, &rise_to(peak));
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
    value_labels(&draw(&p, 60, 12))
}

fn short_iec() -> PanelOptions<'static> {
    PanelOptions {
        short: Some(true),
        ..PanelOptions::default()
    }
}

#[test]
fn a_chart_of_the_largest_numbers_ends_its_draw() {
    let theme = Theme::default();
    for values in [[0.0, f64::MAX], [f64::MIN, f64::MAX], [f64::MAX, f64::MAX]] {
        let f = frame("", &values);
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
        // ratatui multiplies the height of the axis by the count of the dots. A
        // product that is not finite gives a line of 2 to the power 64 dots.
        let [bottom, top] = p.plot().expect("The panel holds data.").0.y_bounds;
        assert!(bottom < top && ((top - bottom) * 1e6).is_finite(), "{top}");
        assert!(!value_labels(&draw(&p, 30, 8)).is_empty());
    }
}

#[test]
fn a_chart_with_no_limit_takes_the_next_round_number_as_the_top_of_its_axis() {
    let labels = labels_of("percent", 63.0, PanelOptions::default());
    assert_eq!(
        labels.first().map(String::as_str),
        Some("100%"),
        "{labels:?}"
    );
    let labels = labels_of("seconds", 0.31, PanelOptions::default());
    assert_eq!(
        labels.first().map(String::as_str),
        Some("0.5s"),
        "{labels:?}"
    );
}

/// A duration takes the round numbers of a count of seconds: 1, 2, and 5 times
/// a power of 10. The labels write those seconds in the form `H:MM:SS`.
#[test]
fn a_chart_of_durations_takes_the_round_numbers_of_the_seconds() {
    let labels = labels_of("duration", 310.0, PanelOptions::default());
    // The top is 500 seconds, the middle is 250 seconds, and the bottom is 0.
    // The text after them is a label of the axis of time.
    assert_eq!(
        labels.get(..3),
        Some(&["0:08:20", "0:04:10", "0:00:00"].map(String::from)[..]),
        "{labels:?}"
    );
}

#[test]
fn a_chart_with_a_stated_max_keeps_the_end_that_the_panel_states() {
    let options = PanelOptions {
        max: Some(80.0),
        ..PanelOptions::default()
    };
    let labels = labels_of("percent", 63.0, options);
    assert_eq!(
        labels.first().map(String::as_str),
        Some("80%"),
        "{labels:?}"
    );
}

#[test]
fn a_chart_with_a_stated_min_keeps_the_end_that_the_panel_states() {
    let f = frame("celsius", &[45.0, 47.0, 50.0]);
    let theme = Theme::default();
    let options = PanelOptions {
        min: Some(40.0),
        ..PanelOptions::default()
    };
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
    let (plot, _) = p.plot().expect("The frames hold data.");
    assert_eq!(plot.y_bounds, [40.0, 50.0]);
}

#[test]
fn a_chart_of_bytes_takes_a_power_of_2_as_the_top_of_its_axis() {
    for (peak, top) in [(9.0, "16Mi/s"), (12.0, "16Mi/s"), (15.9, "16Mi/s")] {
        let labels = labels_of("bytes/s", peak * MI, short_iec());
        assert_eq!(labels.first().map(String::as_str), Some(top), "{labels:?}");
    }
    let labels = labels_of("bytes/s", 17.0 * MI, short_iec());
    assert_eq!(
        labels.first().map(String::as_str),
        Some("32Mi/s"),
        "{labels:?}"
    );
}

#[test]
fn a_chart_of_bytes_on_the_si_scale_takes_a_round_number_of_the_decimal_scale() {
    let options = PanelOptions {
        scale: Some(Scale::Si),
        short: Some(true),
        ..PanelOptions::default()
    };
    let labels = labels_of("bytes/s", 15.3e6, options);
    assert_eq!(
        labels.first().map(String::as_str),
        Some("20M/s"),
        "{labels:?}"
    );
}

#[test]
fn the_axis_scales_again_only_when_the_data_passes_a_round_number() {
    let f = |peak: f64| frame("bytes/s", &rise_to(peak * MI));
    let theme = Theme::default();
    let bounds = |peak: f64| {
        let frames = f(peak);
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme);
        p.plot().expect("The frames hold data.").0.y_bounds
    };
    assert_eq!(bounds(9.0), bounds(15.99));
    assert_ne!(bounds(15.99), bounds(16.01));
}

#[test]
fn a_chart_in_bits_takes_a_round_number_of_the_bits() {
    let options = PanelOptions {
        bits: Some(true),
        short: Some(true),
        ..PanelOptions::default()
    };
    // 3 MiB/s are 24 Mibit/s. The round number above is 32 Mibit/s.
    let labels = labels_of("bytes/s", 3.0 * MI, options);
    assert_eq!(
        labels.first().map(String::as_str),
        Some("32Mib/s"),
        "{labels:?}"
    );
}

#[test]
fn each_side_of_a_diverging_chart_takes_a_round_end() {
    let stamps: Vec<i64> = (0..30).map(|i| i * 1000).collect();
    let up = Field::f64("up", rise_to(63.0).into_iter().map(Some).collect());
    let mut down = Field::f64("down", rise_to(12.0).into_iter().map(Some).collect());
    down.config.below = Some(true);
    let f = vec![Frame::new(vec![Field::time("time", stamps), up, down])];
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).diverging(true);
    let labels = value_labels(&draw(&p, 60, 14));
    // The labels are the upper end, the zero line, the lower end, and the first
    // label of the axis of time.
    assert_eq!(labels[..3], ["100", "0", "20"], "{labels:?}");
}

#[test]
fn a_gradient_follows_the_round_ends_of_the_axis() {
    let f = frame("percent", &rise_to(63.0));
    let theme = Theme::default();
    let gradient = Gradient::default();
    let round = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).gradient(Some(&gradient));
    let stated = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
        .gradient(Some(&gradient))
        .options(PanelOptions {
            min: Some(0.0),
            max: Some(100.0),
            ..PanelOptions::default()
        });
    assert_eq!(draw(&round, 60, 13), draw(&stated, 60, 13));
}

#[test]
fn a_value_that_is_not_the_largest_changes_no_end_of_the_axis() {
    let theme = Theme::default();
    let bounds = |values: &[f64]| {
        let f = frame("percent", values);
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
        p.plot().expect("The frames hold data.").0.y_bounds
    };
    assert_eq!(bounds(&[10.0, 60.0, 30.0]), bounds(&[10.0, 60.0, 12.0]));
}

#[test]
fn a_limit_of_the_data_source_wins_over_the_round_end_until_a_value_passes_it() {
    let theme = Theme::default();
    let bounds = |peak: f64| {
        let mut f = frame("percent", &[30.0, peak, 40.0]);
        f[0].fields[1].config.max = Some(80.0);
        f[0].fields[1].config.min = Some(5.0);
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme);
        p.plot().expect("The frames hold data.").0.y_bounds
    };
    // Without the limits, the axis would run from 20 to 50.
    assert_eq!(bounds(45.0), [5.0, 80.0]);
    assert_eq!(bounds(80.0), [5.0, 80.0]);
    assert_eq!(bounds(81.0), [5.0, 100.0]);
}

#[test]
fn a_chart_in_bits_on_the_si_scale_takes_a_round_number_of_the_bits() {
    let options = PanelOptions {
        bits: Some(true),
        short: Some(true),
        scale: Some(Scale::Si),
        ..PanelOptions::default()
    };
    // 3 MB/s are 24 Mb/s. The round number above is 50 Mb/s.
    let labels = labels_of("bytes/s", 3.0e6, options);
    assert_eq!(
        labels.first().map(String::as_str),
        Some("50Mb/s"),
        "{labels:?}"
    );
}

/// Returns the column of the corner where the two axes meet.
fn axis_column(buf: &Buffer) -> u16 {
    (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
        .expect("The panel must draw the two axes.")
        .0
}

fn drawn(unit: &str, peak: f64, options: PanelOptions<'_>) -> Buffer {
    let f = frame(unit, &rise_to(peak));
    let theme = Theme::default();
    let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).options(options);
    draw(&p, 60, 12)
}

#[test]
fn the_label_column_keeps_its_width_when_the_labels_change() {
    for (unit, small, large) in [
        ("percent", 3.0, 63.0),
        ("celsius", 3.0, 63.0),
        ("seconds", 0.03, 31.0),
        ("duration", 30.0, 400_000.0),
        ("", 3.0, 500.0),
        ("bytes/s", 3.0, 700.0 * MI),
    ] {
        let options = PanelOptions {
            short: Some(true),
            ..PanelOptions::default()
        };
        let (a, b) = (drawn(unit, small, options), drawn(unit, large, options));
        assert_ne!(value_labels(&a), value_labels(&b), "The unit is {unit}.");
        assert_eq!(axis_column(&a), axis_column(&b), "The unit is {unit}.");
    }
}

#[test]
fn the_label_column_of_a_unit_holds_the_width_of_its_widest_label() {
    for (unit, width) in [
        ("percent", 4),
        ("celsius", 5),
        ("seconds", 6),
        ("duration", 9),
        ("", 6),
    ] {
        let buf = drawn(unit, 3.0, PanelOptions::default());
        assert_eq!(
            axis_column(&buf),
            1 + width,
            "The unit is {unit}.\n{:?}",
            value_labels(&buf)
        );
    }
}

#[test]
fn a_narrow_label_stands_at_the_side_that_the_panel_states() {
    let at_left_edge = |align: LabelAlign| {
        let f = frame("percent", &rise_to(3.0));
        let theme = Theme::default();
        let p = TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).value_labels(align);
        let buf = draw(&p, 60, 12);
        // The top label is `5%`. The column holds 4 cells from the border.
        (1..5).map(|x| buf[(x, 1)].symbol()).collect::<String>()
    };
    assert_eq!(at_left_edge(LabelAlign::Right), "  5%");
    assert_eq!(at_left_edge(LabelAlign::Left), "5%  ");
}

#[test]
fn the_measurement_reads_the_width_of_the_format_and_not_the_labels_of_a_frame() {
    let theme = Theme::default();
    let measure = |peak: f64| {
        let f = frame("percent", &rise_to(peak));
        TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme).measure_label_width()
    };
    assert_eq!(measure(3.0), 4);
    assert_eq!(measure(63.0), 4);
}

#[test]
fn charts_of_one_stack_start_at_the_same_cell_with_no_measure_of_a_frame() {
    let theme = Theme::default();
    let share = frame("percent", &rise_to(3.0));
    let rate = frame("bytes/s", &rise_to(700.0 * MI));
    let top = TimeSeriesPanel::new("a", PanelData::Frames(&share), &theme);
    let bottom = TimeSeriesPanel::new("b", PanelData::Frames(&rate), &theme);
    let width = top.measure_label_width().max(bottom.measure_label_width());
    let a = draw(&top.label_width(width), 60, 10);
    let b = draw(&bottom.label_width(width), 60, 10);
    assert_eq!(axis_column(&a), axis_column(&b));
    assert_eq!(axis_column(&a), 1 + 10);
}

#[test]
fn a_panel_that_states_decimals_adds_their_cells() {
    let theme = Theme::default();
    let measure = |decimals: Option<u8>| {
        let f = frame("percent", &rise_to(63.0));
        let options = PanelOptions {
            decimals,
            ..PanelOptions::default()
        };
        TimeSeriesPanel::new("p", PanelData::Frames(&f), &theme)
            .options(options)
            .measure_label_width()
    };
    assert_eq!(measure(None), 4);
    // The text `100.0%` holds 6 cells.
    assert_eq!(measure(Some(1)), 6);
    assert_eq!(measure(Some(2)), 7);
}

/// Returns a panel over a window of 20 hours with the labels of a clock. The
/// exact step names two times of one day, as `14:00:00`. The plot of a round
/// step shows more than one day, so its first label also names the day.
fn a_day_of_a_round_step(step: StepWidth) -> (Vec<Frame>, TimeWindow, StepWidth) {
    const HOUR: i64 = 3_600_000;
    let to = 1_700_000_000_000;
    let from = to - 20 * HOUR;
    let stamps: Vec<i64> = (0..=200).map(|i| from - 24 * HOUR + i * HOUR / 5).collect();
    let values = stamps.iter().map(|_| Some(5.0)).collect();
    let frames = vec![Frame::new(vec![
        Field::time("time", stamps),
        Field::f64("v", values),
    ])];
    (frames, TimeWindow { from, to, now: to }, step)
}

#[test]
fn the_measurement_of_a_chart_in_its_area_reads_the_first_label_that_the_plot_shows() {
    let theme = Theme::default();
    let (frames, window, step) = a_day_of_a_round_step(StepWidth::Round);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .window(window)
        .step(step)
        .time_labels(TimeLabels::Clock);
    let area = Rect::new(0, 0, 66, 12);
    // `14:00:00` holds 8 cells and needs 7. `01-02 14:00` holds 11 and needs 10.
    assert_eq!(panel.measure_label_width(), 7);
    assert_eq!(panel.measure_label_width_in(area), 10);
    let buf = draw(&panel, 66, 12);
    assert_eq!(axis_column(&buf) - 1, 10);
}

#[test]
fn the_measurement_of_a_chart_with_the_exact_step_ignores_the_area() {
    let theme = Theme::default();
    let (frames, window, _) = a_day_of_a_round_step(StepWidth::Exact);
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
        .window(window)
        .time_labels(TimeLabels::Clock);
    let area = Rect::new(0, 0, 66, 12);
    assert_eq!(
        panel.measure_label_width_in(area),
        panel.measure_label_width()
    );
    assert_eq!(panel.measure_label_width_in(area), 7);
}
