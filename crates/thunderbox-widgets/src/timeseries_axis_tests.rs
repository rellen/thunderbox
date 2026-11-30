//! Tests of the rules of the axis of values of a chart.
//!
//! ADR 0113 in `docs/contributor/adr` records the rules. A chart with no stated
//! limit takes round ends, so its axis changes only when the data passes a
//! round number. The column of the labels has one width. That width depends on
//! the unit and on the form of the number, and not on the labels of one frame.

use super::*;
use thunderbox_core::{Field, Frame, Gradient, Scale};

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
