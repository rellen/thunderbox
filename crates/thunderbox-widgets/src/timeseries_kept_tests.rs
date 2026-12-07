//! Tests of the end of an axis that follows a percentile and that the chart
//! keeps from one frame to the next.
//!
//! ADR 0167 in `docs/contributor/adr` records the rules. A chart that states
//! [`TimeSeriesPanel::max_percentile`] and [`TimeSeriesPanel::kept_ends`]
//! puts the end at 1.2 times the percentile in its first frame. The end grows
//! at once when the percentile passes it, and it shrinks when the percentile
//! falls below half of it. A chart with no state keeps the round end of
//! ADR 0157.

use super::*;
use thunderbox_core::{Field, FieldConfig, Frame, Scale};

/// The count of the samples of a series of most tests. The samples are 1000
/// milliseconds apart, and the window covers each of them.
const COUNT: usize = 40;

/// One kibibyte, which is 1024 bytes.
const KI: f64 = 1024.0;

/// Returns the window that covers the samples of a series of most tests.
fn window() -> TimeWindow {
    TimeWindow {
        from: 0,
        to: (COUNT as i64 - 1) * 1000,
        now: (COUNT as i64 - 1) * 1000,
    }
}

/// Returns 40 values whose percentile 90 is `level`.
///
/// The first value is 0, so the bottom of the axis is 0. The value at index
/// 20 is the largest value, `spike`. Each other value is `level`. The rank of
/// the percentile 90 is 35.1, and the values at ranks 35 and 36 are both
/// `level`.
fn level(level: f64, spike: f64) -> Vec<Option<f64>> {
    (0..COUNT)
        .map(|k| {
            Some(match k {
                0 => 0.0,
                20 => spike,
                _ => level,
            })
        })
        .collect()
}

/// Returns one frame of the columns, with a sample each second from 0.
fn frame_of(columns: Vec<Field>) -> Vec<Frame> {
    let count = columns.first().map_or(0, |c| c.values.len()) as i64;
    let stamps = (0..count).map(|k| k * 1000).collect();
    let mut fields = vec![Field::time("time", stamps)];
    fields.extend(columns);
    vec![Frame::new(fields)]
}

/// Returns the options of a chart of a share in percent.
fn percent() -> PanelOptions<'static> {
    PanelOptions {
        unit: Some("percent"),
        ..PanelOptions::default()
    }
}

/// Returns the options of a chart of a rate of bytes in the short form, on
/// the IEC scale, as the built-in panel `network` states.
fn rate(bits: bool) -> PanelOptions<'static> {
    PanelOptions {
        unit: Some("bytes/s"),
        short: Some(true),
        bits: Some(bits),
        scale: Some(Scale::Iec),
        ..PanelOptions::default()
    }
}

/// Returns the text of each row of a buffer, for a message of a test.
fn picture(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the labels of the axis of values of a chart of the form full, from
/// the top row down. A label has no space at its sides. A panel that draws no
/// axes gives an empty list.
fn value_labels(buf: &Buffer) -> Vec<String> {
    let Some((x, y)) = (0..buf.area.height)
        .flat_map(|y| (0..buf.area.width).map(move |x| (x, y)))
        .find(|&(x, y)| buf[(x, y)].symbol() == "└")
    else {
        return Vec::new();
    };
    (1..y)
        .map(|row| {
            (1..x)
                .map(|column| buf[(column, row)].symbol())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|label| !label.is_empty())
        .collect()
}

/// Draws one frame of a chart with the percentile 90 into 60 by 14 cells.
///
/// The argument `kept` holds the ends of the frame before. The function
/// returns the ends that the chart keeps for the next frame, and the labels
/// of its axis of values.
fn frame(
    frames: &[Frame],
    options: PanelOptions<'_>,
    kept: Option<KeptEnds>,
) -> (Option<KeptEnds>, Vec<String>, Buffer) {
    let theme = Theme::default();
    let panel = TimeSeriesPanel::new("p", PanelData::Frames(frames), &theme)
        .options(options)
        .window(window())
        .max_percentile(Some(90.0))
        .kept_ends(kept);
    let area = Rect::new(0, 0, 60, 14);
    let mut buf = Buffer::empty(area);
    (&panel).render(area, &mut buf);
    (panel.ends_to_keep(), value_labels(&buf), buf)
}

/// Returns the end of the axis that a chart keeps, or of its upper side.
fn upper(kept: Option<KeptEnds>) -> Option<f64> {
    kept.and_then(|kept| kept.upper)
}

/// Draws one frame of a share in percent whose percentile 90 is `level`.
/// The largest value is 100, so the end of a chart with no field is 100.
fn percent_frame(level_value: f64, kept: Option<KeptEnds>) -> (Option<KeptEnds>, Vec<String>) {
    let frames = frame_of(vec![Field::f64("load", level(level_value, 100.0))]);
    let (kept, labels, _) = frame(&frames, percent(), kept);
    (kept, labels)
}

#[test]
fn the_first_frame_puts_the_end_at_the_percentile_times_1_2_with_two_significant_digits() {
    // The percentile is 433Ki/s. 1.2 times that is 519.6Ki/s, and two
    // significant digits round it up to 520Ki/s.
    let frames = frame_of(vec![Field::f64("rx", level(433.0 * KI, 4096.0 * KI))]);
    let (kept, labels, buf) = frame(&frames, rate(false), Some(KeptEnds::default()));
    assert_eq!(
        upper(kept),
        Some(520.0 * KI),
        "The first frame takes 1.2 times the percentile.\n{}",
        picture(&buf)
    );
    assert_eq!(
        labels.first().map(String::as_str),
        Some("520Ki/s"),
        "The label states the end.\n{}",
        picture(&buf)
    );
    // A share in percent writes whole numbers. The end of 1.2 times 50 is 60.
    let (kept, labels) = percent_frame(50.0, Some(KeptEnds::default()));
    assert_eq!(upper(kept), Some(60.0));
    assert_eq!(labels, ["60%", "30%", "0%"]);
}

#[test]
fn a_chart_in_bits_rounds_the_end_in_bits() {
    // The percentile is 433Ki bytes each second, which are 3464Ki bits. 1.2
    // times that is 4156.8Ki bits, which the label writes as 4.06Mi. Two
    // significant digits round it up to 4.1Mi bits.
    let frames = frame_of(vec![Field::f64("rx", level(433.0 * KI, 4096.0 * KI))]);
    let (kept, labels, buf) = frame(&frames, rate(true), Some(KeptEnds::default()));
    let end = upper(kept).expect("The chart keeps an end.");
    assert!(
        (end - 4.1 * KI * KI / 8.0).abs() < 1e-6,
        "The end is 4.1Mi bits, and not {} bits.\n{}",
        end * 8.0,
        picture(&buf)
    );
    assert_eq!(
        labels.first().map(String::as_str),
        Some("4.1Mib/s"),
        "{}",
        picture(&buf)
    );
}

#[test]
fn the_end_grows_at_the_first_frame_in_which_the_percentile_passes_it() {
    let (kept, _) = percent_frame(50.0, Some(KeptEnds::default()));
    assert_eq!(upper(kept), Some(60.0));
    // A percentile at the end does not pass it.
    let (kept, labels) = percent_frame(60.0, kept);
    assert_eq!(upper(kept), Some(60.0), "{labels:?}");
    // The percentile 61 passes the end 60. The new end is 1.2 times 61, which
    // is 73.2, rounded up to 74.
    let (kept, labels) = percent_frame(61.0, kept);
    assert_eq!(upper(kept), Some(74.0), "{labels:?}");
    assert_eq!(labels.first().map(String::as_str), Some("74%"));
}

#[test]
fn the_end_stays_while_the_percentile_lies_between_half_the_end_and_the_end() {
    let (mut kept, _) = percent_frame(50.0, Some(KeptEnds::default()));
    // The percentile goes down from 60 to 30, and then up to 60 again. A
    // chart that took the first rule at each frame would change its end at
    // almost each frame.
    let levels = (30..=60).rev().chain(30..=60).map(f64::from);
    for (index, value) in levels.enumerate() {
        let (next, labels) = percent_frame(value, kept);
        assert_eq!(
            upper(next),
            Some(60.0),
            "Frame {index}: the percentile {value} lies inside the band of the end 60."
        );
        assert_eq!(
            labels.first().map(String::as_str),
            Some("60%"),
            "Frame {index}: the label stays."
        );
        kept = next;
    }
}

#[test]
fn the_end_shrinks_at_the_first_frame_in_which_the_percentile_falls_below_half_the_end() {
    let (kept, _) = percent_frame(50.0, Some(KeptEnds::default()));
    let (kept, _) = percent_frame(30.0, kept);
    assert_eq!(upper(kept), Some(60.0), "Half the end does not shrink it.");
    // The percentile 29 lies below 30. The new end is 1.2 times 29, which is
    // 34.8, rounded up to 35.
    let (kept, labels) = percent_frame(29.0, kept);
    assert_eq!(upper(kept), Some(35.0), "{labels:?}");
    assert_eq!(labels.first().map(String::as_str), Some("35%"));
}

#[test]
fn the_kept_end_never_lies_above_the_end_of_a_chart_with_no_field() {
    // 1.2 times 90 is 108, rounded up to 110. The largest value is 100, so a
    // chart with no field ends at 100, and the chart keeps 100.
    let (kept, labels) = percent_frame(90.0, Some(KeptEnds::default()));
    assert_eq!(upper(kept), Some(100.0), "{labels:?}");
    assert_eq!(labels.first().map(String::as_str), Some("100%"));
    // The percentile 95 lies inside the band of the end 100.
    let (kept, _) = percent_frame(95.0, kept);
    assert_eq!(upper(kept), Some(100.0));
    // A larger spike raises the end of a chart with no field to 200, and the
    // kept end 100 stays.
    let frames = frame_of(vec![Field::f64("load", level(95.0, 150.0))]);
    let (kept, labels, _) = frame(&frames, percent(), kept);
    assert_eq!(upper(kept), Some(100.0), "{labels:?}");
    // Each side of a diverging chart follows the same rule. The upper side
    // ends at 100, and the lower side at 1.2 times 40.
    let theme = Theme::default();
    let mut out = Field::f64("tx", level(40.0, 1000.0));
    out.config.below = Some(true);
    let frames = frame_of(vec![Field::f64("rx", level(90.0, 100.0)), out]);
    let kept = TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
        .window(window())
        .max_percentile(Some(90.0))
        .kept_ends(Some(KeptEnds::default()))
        .ends_to_keep();
    assert_eq!(
        kept,
        Some(KeptEnds {
            upper: Some(100.0),
            lower: Some(48.0)
        })
    );
}

#[test]
fn a_limit_that_a_column_declares_holds_under_a_kept_end() {
    // The values rise from 0 to 97.5 in steps of 2.5, and the column declares
    // the range 0 to 100. This is the shape of the queries `ramp` and `sine`
    // of the panel `network` of the scene `app`. The percentile 90 is 87.75,
    // and 1.2 times that is 105.3, rounded up to 110.
    let values: Vec<Option<f64>> = (0..COUNT).map(|k| Some(k as f64 * 2.5)).collect();
    let mut column = Field::f64("rx", values);
    column.config = FieldConfig {
        min: Some(0.0),
        max: Some(100.0),
        ..FieldConfig::default()
    };
    let frames = frame_of(vec![column]);
    let mut kept = Some(KeptEnds::default());
    for index in 0..3 {
        let (next, labels, buf) = frame(&frames, rate(false), kept);
        assert_eq!(
            upper(next),
            Some(100.0),
            "Frame {index}: the declared limit is lower than the band end.\n{}",
            picture(&buf)
        );
        assert_eq!(labels.first().map(String::as_str), Some("100/s"));
        kept = next;
    }
}

#[test]
fn a_max_of_the_panel_wins_and_leaves_the_kept_ends_as_they_were() {
    let frames = frame_of(vec![Field::f64("load", level(50.0, 100.0))]);
    let before = KeptEnds {
        upper: Some(35.0),
        lower: None,
    };
    let options = PanelOptions {
        max: Some(80.0),
        ..percent()
    };
    let (kept, labels, _) = frame(&frames, options, Some(before));
    assert_eq!(
        kept,
        Some(before),
        "The percentile has no effect under a max."
    );
    assert_eq!(labels.first().map(String::as_str), Some("80%"));
}

#[test]
fn each_side_of_a_diverging_chart_keeps_an_end_of_its_own() {
    let theme = Theme::default();
    let draw = |rx: f64, tx: f64, kept: Option<KeptEnds>| {
        let mut out = Field::f64("tx", level(tx, 1000.0));
        out.config.below = Some(true);
        let frames = frame_of(vec![Field::f64("rx", level(rx, 1000.0)), out]);
        let panel = TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0))
            .kept_ends(kept);
        let area = Rect::new(0, 0, 60, 14);
        let mut buf = Buffer::empty(area);
        (&panel).render(area, &mut buf);
        (panel.ends_to_keep(), value_labels(&buf))
    };
    // The first frame: 1.2 times 50 is 60, and 1.2 times 40 is 48.
    let (kept, labels) = draw(50.0, 40.0, Some(KeptEnds::default()));
    assert_eq!(
        kept,
        Some(KeptEnds {
            upper: Some(60.0),
            lower: Some(48.0)
        })
    );
    assert_eq!(labels, ["60", "0", "48"]);
    // The upper side grows to 1.2 times 70, which is 84. The lower side keeps
    // its end.
    let (kept, labels) = draw(70.0, 40.0, kept);
    assert_eq!(
        kept,
        Some(KeptEnds {
            upper: Some(84.0),
            lower: Some(48.0)
        })
    );
    assert_eq!(labels, ["84", "0", "48"]);
    // The lower side shrinks to 1.2 times 10, which is 12. The upper side
    // keeps its end.
    let (kept, labels) = draw(70.0, 10.0, kept);
    assert_eq!(
        kept,
        Some(KeptEnds {
            upper: Some(84.0),
            lower: Some(12.0)
        })
    );
    assert_eq!(labels, ["84", "0", "12"]);
}

#[test]
fn a_side_whose_percentile_has_no_effect_keeps_its_end() {
    let theme = Theme::default();
    let ends_of = |rx: Vec<Option<f64>>, tx: Vec<Option<f64>>, kept: KeptEnds| {
        let mut out = Field::f64("tx", tx);
        out.config.below = Some(true);
        let frames = frame_of(vec![Field::f64("rx", rx), out]);
        TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
            .window(window())
            .max_percentile(Some(90.0))
            .kept_ends(Some(kept))
            .ends_to_keep()
    };
    let before = KeptEnds {
        upper: Some(35.0),
        lower: Some(12.0),
    };
    // The upper side is flat, so its percentile is its largest value and has
    // no effect. The lower side keeps 12, because 10 lies inside its band.
    let flat = vec![Some(42.0); COUNT];
    assert_eq!(
        ends_of(flat.clone(), level(10.0, 1000.0), before),
        Some(before)
    );
    // The lower side is flat. The upper side keeps 35, because 30 lies inside
    // its band.
    assert_eq!(ends_of(level(30.0, 1000.0), flat, before), Some(before));
}

#[test]
fn a_chart_with_no_percentile_builds_no_plot_for_its_kept_ends() {
    let theme = Theme::default();
    let frames = frame_of(vec![Field::f64("load", level(50.0, 100.0))]);
    let chart = |percentile: Option<f64>, max: Option<f64>| {
        TimeSeriesPanel::new("p", PanelData::Frames(&frames), &theme)
            .options(PanelOptions { max, ..percent() })
            .window(window())
            .max_percentile(percentile)
            .kept_ends(Some(KeptEnds::default()))
    };
    // A chart with no percentile, and a chart whose `max` wins over its
    // percentile, keep their ends with no plot. The view asks each chart of
    // a dashboard for its ends, so each such plot would double the work of
    // the chart in each frame.
    for (percentile, max) in [(None, None), (Some(90.0), Some(80.0))] {
        let before = plots_built();
        assert_eq!(
            chart(percentile, max).ends_to_keep(),
            Some(KeptEnds::default())
        );
        assert_eq!(
            plots_built() - before,
            0,
            "The percentile {percentile:?} and the max {max:?} need no plot."
        );
    }
    // A chart whose percentile has an effect builds one plot.
    let before = plots_built();
    assert_eq!(upper(chart(Some(90.0), None).ends_to_keep()), Some(60.0));
    assert_eq!(plots_built() - before, 1, "The percentile needs one plot.");
}

/// Returns the widest label of the axis of a kept end, for each percentile
/// of a list. The labels are the bottom 0, the middle, and the end.
fn widest_kept_label(format: &NumberFormat<'_>, percentiles: &[f64]) -> (usize, String) {
    percentiles
        .iter()
        .map(|at| percentile_top(*at, PercentileRule::Band(None), format))
        .flat_map(|end| y_labels([0.0, end], *format, Style::default()))
        .map(|label| (label.width(), label.to_string()))
        .max_by_key(|(width, _)| *width)
        .expect("The list holds a percentile.")
}

/// A chart whose top follows a percentile knows no top before the data
/// arrives. Its label column therefore takes the plan of its format, and
/// each label of a kept end fits that plan (ADR 0161 and ADR 0167 in
/// `docs/contributor/adr`).
#[test]
fn each_label_of_a_kept_end_fits_the_planned_width_of_its_format() {
    // 761 percentiles from 0.0001 to 10^15, each 1.06 times the one before.
    let wide: Vec<f64> = (-160..=600)
        .map(|k| 10_f64.powf(f64::from(k) / 40.0))
        .collect();
    // A format with no letter of the scale plans three whole digits, so the
    // percentiles stop where the end reaches 1000.
    let small: Vec<f64> = wide.iter().copied().filter(|at| *at <= 800.0).collect();
    let format = |unit, bits, short, scale, decimals| NumberFormat {
        unit: Some(unit),
        bits,
        short,
        scale,
        decimals,
    };
    let cases = [
        (format("bytes/s", false, true, Scale::Iec, None), &wide),
        (format("bytes/s", true, false, Scale::Iec, None), &wide),
        (format("bytes", false, false, Scale::Si, None), &wide),
        (format("count", false, false, Scale::Si, None), &wide),
        (format("percent", false, false, Scale::Si, None), &small),
        (format("percent", false, false, Scale::Si, Some(1)), &small),
        (format("celsius", false, false, Scale::Si, None), &small),
        (format("seconds", false, false, Scale::Si, None), &small),
    ];
    for (format, percentiles) in cases {
        let plan = usize::from(plan_number_width(&format, Known::Format));
        let (width, label) = widest_kept_label(&format, percentiles);
        assert!(
            width <= plan,
            "The label {label} of {format:?} needs {width} cells, and the plan holds {plan}."
        );
    }
    // The format of the built-in panel `network` plans 9 cells, as
    // `999.9Mi/s`. An end writes 7 cells at most, as `8.3Mi/s` and `520Ki/s`
    // do. The widest label is a middle label of 8 cells: half of the end
    // `99Ki/s` is `49.5Ki/s`.
    let network = format("bytes/s", false, true, Scale::Iec, None);
    assert_eq!(plan_number_width(&network, Known::Format), 9);
    let (width, label) = widest_kept_label(&network, &wide);
    assert_eq!(width, 8, "The widest label is {label}.");
    let ends: Vec<f64> = wide
        .iter()
        .map(|at| percentile_top(*at, PercentileRule::Band(None), &network))
        .collect();
    let widest_end = ends
        .iter()
        .map(|end| Line::from(network.text(*end)).width())
        .max();
    assert_eq!(widest_end, Some(7));
}

/// A small end under a range that the columns declare writes a decimal place
/// that no label of the declared range writes. The plan of the format holds
/// it, and the plan of the declared numbers would not.
#[test]
fn a_small_kept_end_under_a_declared_range_shows_its_label() {
    // The percentile is 0.7 seconds, and 1.2 times that is 0.84 seconds. The
    // columns declare the range 0 to 100, which writes `0s`, `50s`, and
    // `100s` in 4 cells. The label `0.84s` needs 5 cells.
    let mut column = Field::f64("wait", level(0.7, 50.0));
    column.config = FieldConfig {
        min: Some(0.0),
        max: Some(100.0),
        ..FieldConfig::default()
    };
    let frames = frame_of(vec![column]);
    let seconds = PanelOptions {
        unit: Some("seconds"),
        ..PanelOptions::default()
    };
    let (kept, labels, buf) = frame(&frames, seconds, Some(KeptEnds::default()));
    assert_eq!(upper(kept), Some(0.84));
    assert_eq!(
        labels,
        ["0.84s", "0.42s", "0s"],
        "No label shows {MISSING}.\n{}",
        picture(&buf)
    );
}

#[test]
fn a_chart_with_no_state_keeps_the_round_end_of_adr_0157() {
    // A chart with no state takes the round number above the percentile at
    // each frame: 50 for the percentiles 50 and 40, and 20 for 19.
    for (value, top) in [(50.0, "50%"), (40.0, "50%"), (19.0, "20%")] {
        let (kept, labels) = percent_frame(value, None);
        assert_eq!(kept, None, "A chart with no state keeps no end.");
        assert_eq!(labels.first().map(String::as_str), Some(top), "{value}");
    }
}

#[test]
fn a_frame_in_which_the_percentile_has_no_effect_keeps_the_end_of_the_frame_before() {
    let before = Some(KeptEnds {
        upper: Some(35.0),
        lower: None,
    });
    // Nine values are too few for the percentile 90.
    let few: Vec<Option<f64>> = (0..9).map(|k| Some(10.0 * k as f64)).collect();
    let frames = frame_of(vec![Field::f64("load", few)]);
    let (kept, labels, _) = frame(&frames, percent(), before);
    assert_eq!(kept, before, "{labels:?}");
    assert_eq!(
        labels.first().map(String::as_str),
        Some("100%"),
        "The chart draws the axis of a chart with no field."
    );
    // A percentile at the largest value has no effect.
    let flat = frame_of(vec![Field::f64("load", vec![Some(42.0); COUNT])]);
    let (kept, _, _) = frame(&flat, percent(), before);
    assert_eq!(kept, before);
    // A chart with no data keeps its ends too.
    let empty: Vec<Frame> = Vec::new();
    let (kept, _, _) = frame(&empty, percent(), before);
    assert_eq!(kept, before);
}

/// The count of the samples in the window of the burst test: two minutes of
/// one sample each second, as the built-in dashboard shows.
const WINDOW: i64 = 120;

/// The first sample of the burst.
const BURST: i64 = 200;

/// The count of the samples of the burst.
const BURST_LENGTH: i64 = 30;

/// Returns the rate of the network at second `k` of the burst test.
///
/// The base is 10Ki/s times a factor from 0.8 to 1.2. The factor is the part
/// after the decimal point of `k` times 0.618034, so it spreads evenly and it
/// does not repeat. The rate is 50 times the base during the burst.
fn burst_rate(k: i64) -> f64 {
    let spread = (k as f64 * 0.618_034).fract();
    let base = 10.0 * KI * (0.8 + 0.4 * spread);
    if (BURST..BURST + BURST_LENGTH).contains(&k) {
        50.0 * base
    } else {
        base
    }
}

/// Returns the frame of the window that ends at second `end`, and that window.
fn burst_window(end: i64) -> (Vec<Frame>, TimeWindow) {
    let start = end - WINDOW + 1;
    let frames = vec![Frame::new(vec![
        Field::time("time", (start..=end).map(|k| k * 1000).collect()),
        Field::f64("rx", (start..=end).map(|k| Some(burst_rate(k))).collect()),
    ])];
    let window = TimeWindow {
        from: start * 1000,
        to: end * 1000,
        now: end * 1000,
    };
    (frames, window)
}

/// Returns the end of each frame, with state and with no state, over a
/// window that moves by one second at each frame.
///
/// The window starts full of the base. The burst enters it. The window then
/// moves until the burst leaves it.
fn burst_ends() -> (Vec<f64>, Vec<f64>) {
    let theme = Theme::default();
    let mut kept = Some(KeptEnds::default());
    let mut ends = Vec::new();
    let mut stateless = Vec::new();
    for end in WINDOW - 1..=BURST + BURST_LENGTH + WINDOW + 30 {
        let (frames, window) = burst_window(end);
        let chart = |kept: Option<KeptEnds>| {
            TimeSeriesPanel::new("network", PanelData::Frames(&frames), &theme)
                .options(rate(false))
                .window(window)
                .max_percentile(Some(90.0))
                .kept_ends(kept)
        };
        kept = chart(kept).ends_to_keep();
        ends.push(upper(kept).expect("Each frame holds 120 values."));
        let (plot, _) = chart(None).plot().expect("The frames hold values.");
        stateless.push(plot.y_bounds[1]);
    }
    (ends, stateless)
}

/// Returns each end of a list that differs from the end before it, in Ki/s.
fn changed(ends: &[f64]) -> Vec<f64> {
    let mut distinct: Vec<f64> = ends.iter().map(|end| end / KI).collect();
    distinct.dedup();
    distinct
}

#[test]
fn a_burst_of_30_frames_at_50_times_the_base_changes_the_end_5_times() {
    let (ends, stateless) = burst_ends();
    let kept = changed(&ends);
    let round = changed(&stateless);
    println!(
        "The kept end changed {} times: {kept:?}. The round end changed {} times: {round:?}.",
        kept.len() - 1,
        round.len() - 1
    );
    // The end grows three times while the burst enters the window. It
    // shrinks two times while the burst leaves it. An independent model of
    // the rule in Python gave the same six ends.
    assert_eq!(
        kept,
        [14.0, 63.0, 490.0, 600.0, 63.0, 15.0],
        "The round end of a chart with no state took these ends: {round:?}"
    );
}
