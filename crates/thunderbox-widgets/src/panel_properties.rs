//! The properties of the nine kinds of panel.
//!
//! A property is a rule that must hold for each input of a kind. The library
//! `proptest` makes the inputs at random, and it makes a failed input smaller
//! before it reports it. ADR 0230 in `docs/contributor/adr` records the rules
//! for the seed and for a failure, and ADR 0239 in `docs/contributor/adr`
//! records the properties of this file.
//!
//! A draw that never ends reaches the limit of time of nextest, and the log
//! then names the property.

use std::collections::BTreeMap;

use proptest::collection::vec;
use proptest::option::weighted;
use proptest::prelude::*;
use proptest::sample::select;
use proptest::test_runner::{RngSeed, contextualize_config};
use ratatui_core::buffer::{Buffer, Cell};
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;
use ratatui_core::widgets::Widget;
use thunderbox_core::{
    BarHeight, ChartAxis, ChartLegend, Field, FieldConfig, Frame, Gradient, LabelAlign, Lift,
    Limit, Reduce, Scale, StepWidth, Threshold, TimeLabelPlace, TimeWindow, TitlePadding, UNITS,
    Values,
};

use crate::cells::{self, Choice, Request};
use crate::panel::cells_of;
use crate::table::{COLUMN_GAP, MIN_COLUMN, share_with_minimums};
use crate::*;

/// The count of the inputs of most properties.
const MANY: u32 = 256;

/// The count of the inputs of a property that takes more than one second with
/// [`MANY`] inputs.
const FEW: u32 = 64;

/// Returns the settings of each property.
///
/// The seed is fixed, so one commit always tests the same inputs. A failure
/// writes no file. The variables `PROPTEST_CASES` and `PROPTEST_RNG_SEED`
/// replace the count and the seed.
///
/// The argument `cases` is the count of the inputs. A property that draws several
/// panels for each input takes [`FEW`], and each other property takes [`MANY`].
fn settings(cases: u32) -> ProptestConfig {
    contextualize_config(ProptestConfig {
        cases,
        rng_seed: RngSeed::Fixed(230),
        failure_persistence: None,
        ..ProptestConfig::default()
    })
}

/// The title of each panel. It holds no digit, so a digit belongs to the data.
const TITLE: &str = "panel";

/// The kinds of panel. The names are the names of the dashboard file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    TimeSeries,
    Stat,
    Gauge,
    BarGauge,
    Table,
    Top,
    Grid,
    Row,
    Strip,
}

const KINDS: [Kind; 9] = [
    Kind::TimeSeries,
    Kind::Stat,
    Kind::Gauge,
    Kind::BarGauge,
    Kind::Table,
    Kind::Top,
    Kind::Grid,
    Kind::Row,
    Kind::Strip,
];

/// The fields that several kinds of panel share.
#[derive(Debug, Clone, Default)]
struct Settings {
    unit: Option<&'static str>,
    decimals: Option<u8>,
    scale: Option<Scale>,
    short: bool,
    bits: bool,
    min: Option<f64>,
    max: Option<f64>,
    reduce: Reduce,
    thresholds: Vec<Threshold>,
    gradient: Option<Gradient>,
    unit_color: bool,
}

impl Settings {
    fn options(&self) -> PanelOptions<'_> {
        PanelOptions {
            unit: self.unit,
            decimals: self.decimals,
            scale: self.scale,
            short: Some(self.short),
            bits: Some(self.bits),
            min: self.min,
            max: self.max,
            reduce: self.reduce,
            thresholds: &self.thresholds,
            gradient: self.gradient.as_ref(),
            unit_color: self.unit_color,
        }
    }
}

/// The fields of a chart against time.
#[derive(Debug, Clone, Default)]
struct ChartDraft {
    window: Option<TimeWindow>,
    marker: Marker,
    axis: ChartAxis,
    place: TimeLabelPlace,
    clock: bool,
    step: StepWidth,
    align: LabelAlign,
    legend: ChartLegend,
    legend_decimals: Option<u8>,
    label_width: Option<u16>,
    percentile: Option<f64>,
    kept: bool,
    stack: bool,
    diverging: bool,
    filled: bool,
    border: bool,
    time_axis: bool,
}

/// One part of a cell of a grid panel.
#[derive(Debug, Clone)]
struct PartDraft {
    /// 0 is a label, 1 is a chart, 2 is a bar, and 3 is a value.
    kind: u8,
    target: &'static str,
    width: Option<u16>,
    flex: Option<u16>,
    min_width: Option<u16>,
}

/// The fields of a grid panel.
#[derive(Debug, Clone, Default)]
struct GridDraft {
    parts: Vec<PartDraft>,
    order: GridOrder,
    columns: GridLimit,
    rows: GridLimit,
    border: GridBorder,
}

/// The fields of a table panel and of a top panel.
#[derive(Debug, Clone, Default)]
struct SheetDraft {
    sort: Option<String>,
    chosen: Option<String>,
    reversed: bool,
    place: RowPlace,
    left: Vec<String>,
    widths: BTreeMap<String, u16>,
    ranges: BTreeMap<String, [f64; 2]>,
}

/// The data and the fields of a panel of any kind.
#[derive(Debug, Clone, Default)]
struct Scene {
    frames: Vec<Frame>,
    /// 0 shows the frames, 1 shows an error, and 2 waits for an answer.
    state: u8,
    settings: Settings,
    chart: ChartDraft,
    grid: GridDraft,
    sheet: SheetDraft,
    bar: BarHeight,
    /// States whether a panel shows the parts that a program can turn off.
    extra: bool,
    focused: bool,
    hidden: usize,
    /// The weight of each chart of a strip panel.
    weights: Vec<u16>,
    empty_leaves: bool,
    padding: TitlePadding,
}

/// The names of the targets. The frame `n` belongs to the target `n`.
const TARGETS: [&str; 3] = ["a", "b", "c"];

impl Scene {
    fn theme(&self) -> Theme {
        Theme {
            title_padding: self.padding.clone(),
            ..Theme::default()
        }
    }

    fn data(&self) -> PanelData<'_> {
        match self.state {
            0 => PanelData::Frames(&self.frames),
            1 => PanelData::Error("The source gave no answer."),
            _ => PanelData::Loading,
        }
    }

    fn time_series<'a>(&'a self, theme: &'a Theme) -> TimeSeriesPanel<'a> {
        let chart = &self.chart;
        let mut panel = TimeSeriesPanel::new(TITLE, self.data(), theme)
            .options(self.settings.options())
            .gradient(self.settings.gradient.as_ref())
            .marker(chart.marker)
            .axis(chart.axis)
            .time_label_place(chart.place)
            .step(chart.step)
            .value_labels(chart.align)
            .legend(chart.legend)
            .legend_decimals(chart.legend_decimals)
            .max_percentile(chart.percentile)
            .kept_ends(chart.kept.then(KeptEnds::default))
            .stack_series(chart.stack)
            .diverging(chart.diverging)
            .filled(chart.filled)
            .border(chart.border)
            .time_axis(chart.time_axis)
            .focused(self.focused);
        if chart.clock {
            panel = panel.time_labels(TimeLabels::Clock);
        }
        if let Some(width) = chart.label_width {
            panel = panel.label_width(width);
        }
        if let Some(window) = chart.window {
            panel = panel.window(window);
        }
        panel
    }

    fn charts(&self) -> Vec<StripChart<'_>> {
        self.weights
            .iter()
            .enumerate()
            .map(|(k, weight)| {
                StripChart::new(["one", "two", "three"][k % 3], &TARGETS[k % 3..=k % 3])
                    .weight(*weight)
                    .options(self.settings.options())
                    .stack_series(self.chart.stack)
                    .diverging(self.chart.diverging)
                    .max_percentile(self.chart.percentile)
                    .kept_ends(self.chart.kept.then(KeptEnds::default))
            })
            .collect()
    }

    fn strip<'a>(
        &'a self,
        theme: &'a Theme,
        charts: &'a [StripChart<'a>],
        targets: &'a [Option<&'a str>],
    ) -> StripPanel<'a> {
        let chart = &self.chart;
        let mut panel = StripPanel::new(TITLE, self.data(), theme)
            .charts(charts)
            .targets(targets)
            .marker(chart.marker)
            .axis(chart.axis)
            .time_label_place(chart.place)
            .step(chart.step)
            .value_labels(chart.align)
            .empty_chart(if self.empty_leaves {
                EmptyChart::Leaves
            } else {
                EmptyChart::Stays
            })
            .focused(self.focused);
        if chart.clock {
            panel = panel.time_labels(TimeLabels::Clock);
        }
        if let Some(width) = chart.label_width {
            panel = panel.label_width(width);
        }
        if let Some(window) = chart.window {
            panel = panel.window(window);
        }
        panel
    }

    fn parts(&self) -> Vec<GridPart<'_>> {
        let options = self.settings.options();
        let of = |part: &PartDraft| {
            let PartDraft {
                target,
                width,
                flex,
                min_width,
                ..
            } = *part;
            match part.kind {
                0 => GridPart::Label {
                    pattern: "{{core}}",
                    width,
                    flex,
                    min_width,
                },
                1 => GridPart::Chart {
                    target,
                    min: options.min,
                    max: options.max,
                    thresholds: options.thresholds,
                    gradient: options.gradient,
                    width,
                    flex,
                    min_width,
                },
                2 => GridPart::Bar {
                    target,
                    min: options.min,
                    max: options.max,
                    height: self.bar,
                    thresholds: options.thresholds,
                    gradient: options.gradient,
                    width,
                    flex,
                    min_width,
                },
                _ => GridPart::Value {
                    target,
                    options,
                    width,
                    flex,
                    min_width,
                },
            }
        };
        self.grid.parts.iter().map(of).collect()
    }

    /// Returns the table panel or the top panel with the fields of the scene.
    fn sheet<'a, K>(&'a self, panel: SheetPanel<'a, K>) -> SheetPanel<'a, K> {
        panel
            .options(self.settings.options())
            .row_place(self.sheet.place)
            .reverse(self.sheet.reversed)
            .left(&self.sheet.left)
            .widths(&self.sheet.widths)
            .ranges(&self.sheet.ranges)
            .focused(self.focused)
    }

    fn table<'a>(&'a self, theme: &'a Theme) -> TablePanel<'a> {
        let panel = self.sheet(TablePanel::new(TITLE, self.data(), theme));
        match &self.sheet.chosen {
            Some(column) => panel.choose_sort(column),
            None => panel,
        }
    }

    fn top<'a>(&'a self, theme: &'a Theme) -> TopPanel<'a> {
        let mut panel = self
            .sheet(TopPanel::new(TITLE, self.data(), theme))
            .lift(Lift::default());
        if let Some(column) = &self.sheet.sort {
            panel = panel.sort_by(column);
        }
        match &self.sheet.chosen {
            Some(column) => panel.choose_sort(column),
            None => panel,
        }
    }

    /// Draws the scene as a panel of one kind.
    fn draw(&self, kind: Kind, area: Rect, buf: &mut Buffer) {
        let theme = &self.theme();
        let data = self.data();
        let options = self.settings.options();
        let targets: Vec<Option<&str>> = TARGETS.iter().copied().map(Some).collect();
        match kind {
            Kind::TimeSeries => self.time_series(theme).render(area, buf),
            Kind::Stat => {
                let mut panel = StatPanel::new(TITLE, data, theme)
                    .options(options)
                    .marker(self.chart.marker)
                    .focused(self.focused);
                if let Some(window) = self.chart.window {
                    panel = panel.window(window);
                }
                panel.render(area, buf);
            }
            Kind::Gauge => GaugePanel::new(TITLE, data, theme)
                .options(options)
                .show_range(self.extra)
                .focused(self.focused)
                .render(area, buf),
            Kind::BarGauge => BarGaugePanel::new(TITLE, data, theme)
                .options(options)
                .bar(self.bar)
                .show_values(self.extra)
                .focused(self.focused)
                .render(area, buf),
            Kind::Table => self.table(theme).render(area, buf),
            Kind::Top => self.top(theme).render(area, buf),
            Kind::Grid => {
                let parts = self.parts();
                let mut panel = GridPanel::new(TITLE, data, theme)
                    .by("core")
                    .order(self.grid.order)
                    .columns(self.grid.columns)
                    .rows(self.grid.rows)
                    .border(self.grid.border)
                    .marker(self.chart.marker)
                    .parts(&parts)
                    .targets(&targets)
                    .focused(self.focused);
                if let Some(window) = self.chart.window {
                    panel = panel.window(window);
                }
                panel.render(area, buf);
            }
            Kind::Row => RowPanel::new(TITLE, theme)
                .collapsed(self.extra)
                .hidden(self.hidden)
                .focused(self.focused)
                .render(area, buf),
            Kind::Strip => {
                let charts = self.charts();
                self.strip(theme, &charts, &targets).render(area, buf);
            }
        }
    }

    /// Returns a buffer of this size that holds the scene alone.
    fn picture(&self, kind: Kind, width: u16, height: u16) -> Buffer {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        self.draw(kind, area, &mut buf);
        buf
    }

    /// Returns `true` when a panel of this kind draws a border.
    fn has_a_border(&self, kind: Kind) -> bool {
        kind != Kind::Row && (kind != Kind::TimeSeries || self.chart.border)
    }
}

/// Returns the text of each row of the buffer.
fn rows_of(buf: &Buffer) -> Vec<String> {
    let area = buf.area;
    (area.top()..area.bottom())
        .map(|y| {
            (area.left()..area.right())
                .map(|x| buf[(x, y)].symbol())
                .collect()
        })
        .collect()
}

/// Returns the text of each row inside the border.
fn rows_inside(buf: &Buffer) -> Vec<String> {
    let rows = rows_of(buf);
    let end = rows.len().saturating_sub(1).max(1);
    rows[1..end]
        .iter()
        .map(|row| {
            let chars: Vec<char> = row.chars().collect();
            chars[1..chars.len() - 1].iter().collect()
        })
        .collect()
}

/// Returns `true` for a character that draws a line, a bar, or a dot.
fn draws(c: char) -> bool {
    matches!(u32::from(c), 0x2500..=0x25ff | 0x2800..=0x28ff | 0x1cc00..=0x1cebf | 0x1fb00..=0x1fbff)
}

/// Returns each text of a row that holds a digit. A space and a character that
/// draws end a text. The short note `+4` counts the data that does not fit, and
/// it is no number of the data.
fn numbers_of(row: &str) -> Vec<&str> {
    row.split(|c: char| c == ' ' || draws(c))
        .filter(|text| !text.starts_with('+') && text.contains(|c: char| c.is_ascii_digit()))
        .collect()
}

/// Returns a finite number. One number of five is 0, a round number, or a number
/// near a limit of the type.
fn number() -> impl Strategy<Value = f64> + Clone {
    let special = select(vec![
        0.0,
        -0.0,
        1.0,
        999.95,
        1024.0,
        1e300,
        -1e300,
        f64::MAX,
        f64::MIN,
        f64::MAX / 2.0,
        f64::MIN_POSITIVE,
        5e-324,
    ]);
    prop_oneof![6 => 0.0..100.0, 2 => -1e6..1e13, 2 => special]
}

/// Returns the values of one column of `len` rows.
fn column(len: usize) -> impl Strategy<Value = Vec<Option<f64>>> {
    let ordinary = weighted(0.9, 0.0..100.0);
    let any = prop_oneof![
        4 => number().prop_map(Some),
        1 => Just(None),
        1 => select(vec![Some(f64::NAN), Some(f64::INFINITY), Some(f64::NEG_INFINITY)]),
    ];
    prop_oneof![
        3 => vec(ordinary, len),
        3 => vec(any, len),
        1 => number().prop_map(move |value| vec![Some(value); len]),
        1 => Just(vec![None; len]),
    ]
}

/// Returns the names of a column and of a label. A name can be empty, can hold
/// a character of two cells, a mark with no cell, and a line break.
fn name() -> impl Strategy<Value = String> {
    select(vec![
        "",
        "cpu",
        "a long name of a series",
        "温度計",
        "e\u{301}té",
        "x\ny",
    ])
    .prop_map(String::from)
}

fn unit() -> impl Strategy<Value = Option<&'static str>> {
    weighted(0.7, select(UNITS.to_vec()))
}

fn config() -> impl Strategy<Value = FieldConfig> {
    (
        (weighted(0.5, name()), unit(), weighted(0.2, 0..4_u8)),
        (weighted(0.2, number()), weighted(0.2, number())),
        (weighted(0.2, any::<bool>()), weighted(0.1, any::<bool>())),
        (
            weighted(0.2, prop_oneof![0..12_u16, Just(u16::MAX)]),
            weighted(0.2, any::<u32>()),
        ),
        (
            weighted(0.05, Just(())),
            any::<bool>(),
            weighted(0.2, name()),
            weighted(
                0.3,
                select(vec!["value0{core=\"00\"}", "value1{core=\"01\"}"]),
            ),
        ),
    )
        .prop_map(|(text, limits, flags, sizes, rest)| FieldConfig {
            display_name: text.0,
            unit: text.1.map(String::from),
            decimals: text.2,
            min: limits.0,
            max: limits.1,
            below: flags.0,
            bits: flags.1,
            width: sizes.0,
            flex: sizes.1,
            identifier: rest.0.is_some(),
            align_right: rest.1,
            short_names: rest.2.into_iter().collect(),
            lift_by: rest.3.map(String::from),
            ..FieldConfig::default()
        })
}

/// Returns the moments of `len` rows, in any order or in rising order.
fn moments(len: usize) -> impl Strategy<Value = Vec<i64>> {
    let rising = (select(vec![0, 1_800_000_000_000, -5_000]), 1..100_000_i64).prop_map(
        move |(start, step)| {
            (0..len as i64)
                .map(|k| start + k * step)
                .collect::<Vec<_>>()
        },
    );
    prop_oneof![
        6 => rising,
        1 => vec(any::<i64>(), len),
        1 => any::<i64>().prop_map(move |at| vec![at; len]),
    ]
}

/// Returns a frame of up to 4 series, with a column of text, or with no column
/// of moments.
fn frame() -> impl Strategy<Value = Frame> {
    (prop_oneof![2 => 0..4_usize, 5 => 4..40_usize], 0..5_usize).prop_flat_map(|(len, count)| {
        let series = vec((column(len), config(), select(vec!["0", "1", "温"])), count);
        let text = vec(weighted(0.8, name()), len);
        (
            weighted(0.9, moments(len)),
            series,
            weighted(0.3, text),
            weighted(0.3, name()),
        )
            .prop_map(|(times, series, text, name)| {
                let mut fields: Vec<Field> = times
                    .map(|at| Field::time("time", at))
                    .into_iter()
                    .collect();
                fields.extend(text.map(|values| Field {
                    name: "text".into(),
                    values: Values::Str(values),
                    ..Field::default()
                }));
                for (k, (values, config, core)) in series.into_iter().enumerate() {
                    let field = Field::f64(format!("value{k}"), values).with_config(config);
                    fields.push(field.with_label("core", format!("{core}{k}")));
                }
                Frame {
                    name,
                    ..Frame::new(fields)
                }
            })
    })
}

fn shared_settings() -> impl Strategy<Value = Settings> {
    let threshold =
        (number(), select(vec!["warning", "#102030", "no colour"])).prop_map(|(value, color)| {
            Threshold {
                value,
                color: color.into(),
            }
        });
    let gradient =
        (any::<bool>(), weighted(0.3, (0.0..50.0, 50.0..100.0))).prop_map(|(blend, levels)| {
            Gradient {
                colors: vec!["green".into(), "#ffff00".into(), "red".into()],
                levels: levels.map_or_else(Vec::new, |(a, b)| vec![a, b]),
                blend,
            }
        });
    (
        (unit(), weighted(0.3, 0..4_u8)),
        (
            weighted(0.5, select(vec![Scale::Iec, Scale::Si])),
            any::<bool>(),
            any::<bool>(),
        ),
        (weighted(0.3, number()), weighted(0.3, number())),
        select(vec![
            Reduce::Last,
            Reduce::First,
            Reduce::Min,
            Reduce::Max,
            Reduce::Mean,
            Reduce::Sum,
            Reduce::Count,
        ]),
        (vec(threshold, 0..3), weighted(0.4, gradient), any::<bool>()),
    )
        .prop_map(|(text, bytes, limits, reduce, colours)| Settings {
            unit: text.0,
            decimals: text.1,
            scale: bytes.0,
            short: bytes.1,
            bits: bytes.2,
            min: limits.0,
            max: limits.1,
            reduce,
            thresholds: colours.0,
            gradient: colours.1,
            unit_color: colours.2,
        })
}

fn marker() -> impl Strategy<Value = Marker> {
    select(vec![
        Marker::Braille,
        Marker::Octant,
        Marker::HalfBlock,
        Marker::Block,
        Marker::Line,
        Marker::HeavyLine,
    ])
}

/// Returns a window. Its ends can lie near the moments of the frames, and they
/// can have any distance and any order.
fn window() -> impl Strategy<Value = TimeWindow> {
    let near = (
        select(vec![0, 1_800_000_000_000, -5_000]),
        -5_000..5_000_i64,
        1..2_000_000_i64,
    )
        .prop_map(|(start, shift, width)| (start + shift, start + shift + width));
    let any_ends = prop_oneof![4 => near, 1 => (any::<i64>(), any::<i64>()), 1 => Just((7, 7))];
    any_ends.prop_map(|(from, to)| TimeWindow { from, to, now: to })
}

fn chart() -> impl Strategy<Value = ChartDraft> {
    let axis = select(vec![
        ChartAxis::Full,
        ChartAxis::Inside,
        ChartAxis::InsideRight,
    ]);
    let place = select(vec![
        TimeLabelPlace::Below,
        TimeLabelPlace::InTheLine,
        TimeLabelPlace::Hidden,
        TimeLabelPlace::Inside,
    ]);
    let legend = select(vec![
        ChartLegend::Box,
        ChartLegend::Border,
        ChartLegend::None,
    ]);
    (
        (weighted(0.8, window()), marker(), axis, place),
        (
            any::<bool>(),
            select(vec![StepWidth::Exact, StepWidth::Round]),
        ),
        (
            select(vec![LabelAlign::Left, LabelAlign::Right]),
            legend,
            weighted(0.3, 0..3_u8),
        ),
        (
            weighted(0.2, prop_oneof![0..20_u16, Just(u16::MAX)]),
            weighted(0.4, -5.0..110.0),
        ),
        (any::<bool>(), any::<bool>(), any::<bool>()),
        (
            any::<bool>(),
            weighted(0.8, Just(())),
            weighted(0.8, Just(())),
        ),
    )
        .prop_map(|(form, time, legend, sizes, flags, more)| ChartDraft {
            window: form.0,
            marker: form.1,
            axis: form.2,
            place: form.3,
            clock: time.0,
            step: time.1,
            align: legend.0,
            legend: legend.1,
            legend_decimals: legend.2,
            label_width: sizes.0,
            percentile: sizes.1,
            kept: flags.0,
            stack: flags.1,
            diverging: flags.2,
            filled: more.0,
            border: more.1.is_some(),
            time_axis: more.2.is_some(),
        })
}

fn grid() -> impl Strategy<Value = GridDraft> {
    let size = || prop_oneof![8 => 0..20_u16, 1 => Just(u16::MAX)];
    let part = (
        0..4_u8,
        select(TARGETS[..2].to_vec()),
        (
            weighted(0.3, size()),
            weighted(0.5, size()),
            weighted(0.5, 0..8_u16),
        ),
    )
        .prop_map(|(kind, target, (width, flex, min_width))| PartDraft {
            kind,
            target,
            width,
            flex,
            min_width,
        });
    let limit = || {
        (weighted(0.2, 0..6_u16), weighted(0.2, 0..6_u16)).prop_map(|(min, max)| Limit { min, max })
    };
    (
        vec(part, 0..5),
        select(vec![GridOrder::Rows, GridOrder::Columns]),
        (limit(), limit()),
        any::<[bool; 5]>(),
    )
        .prop_map(
            |(parts, order, limits, [columns, rows, join, outer, cells])| GridDraft {
                parts,
                order,
                columns: limits.0,
                rows: limits.1,
                border: GridBorder {
                    columns,
                    rows,
                    join,
                    outer,
                    cells,
                },
            },
        )
}

/// Returns the fields of a table panel and of a top panel. A header can name no
/// column.
fn sheet() -> impl Strategy<Value = SheetDraft> {
    let header =
        || select(vec!["cpu", "time", "text", "value0{core=\"00\"}"]).prop_map(String::from);
    let held = (
        prop_oneof![any::<usize>(), 0..40_usize],
        weighted(0.3, any::<i64>()),
        prop_oneof![0..5_usize, any::<usize>()],
    );
    let place = prop_oneof![
        1 => Just(RowPlace::Follow),
        2 => held.prop_map(|(first, time, same_time)| RowPlace::Held { first, time, same_time }),
    ];
    (
        (
            weighted(0.1, header()),
            weighted(0.4, header()),
            any::<bool>(),
            place,
        ),
        vec(header(), 0..2),
        proptest::collection::btree_map(header(), prop_oneof![0..20_u16, Just(u16::MAX)], 0..2),
        proptest::collection::btree_map(header(), [number(), number()], 0..2),
    )
        .prop_map(|(order, left, widths, ranges)| SheetDraft {
            sort: order.0,
            chosen: order.1,
            reversed: order.2,
            place: order.3,
            left,
            widths,
            ranges,
        })
}

fn scene() -> impl Strategy<Value = Scene> {
    let padding = prop_oneof![
        Just(TitlePadding::None),
        Just(TitlePadding::Space),
        Just(TitlePadding::Corners),
        Just(TitlePadding::Square),
        Just(TitlePadding::Text {
            left: "温 ".into(),
            right: " <".into(),
        }),
    ];
    let bar = select(vec![
        BarHeight::Full,
        BarHeight::Half,
        BarHeight::Third,
        BarHeight::Line,
    ]);
    (
        (vec(frame(), 0..4), prop_oneof![12 => Just(0), 1 => 1..3_u8]),
        (shared_settings(), chart(), grid(), sheet()),
        (
            bar,
            any::<bool>(),
            any::<bool>(),
            prop_oneof![0..5_usize, any::<usize>()],
        ),
        (
            vec(prop_oneof![0..5_u16, Just(u16::MAX)], 0..5),
            any::<bool>(),
            padding,
        ),
    )
        .prop_map(|(data, kinds, flags, rest)| Scene {
            frames: data.0,
            state: data.1,
            settings: kinds.0,
            chart: kinds.1,
            grid: kinds.2,
            sheet: kinds.3,
            bar: flags.0,
            extra: flags.1,
            focused: flags.2,
            hidden: flags.3,
            weights: rest.0,
            empty_leaves: rest.1,
            padding: rest.2,
        })
}

/// Returns a buffer and an area.
///
/// The area can reach past each edge of the buffer, and the two can share no
/// cell. The buffer can stand near the largest coordinate. It leaves one row
/// free there, because a chart with its labels in the line needs a row below.
fn places() -> impl Strategy<Value = (Rect, Rect)> {
    let size = |most: u16| prop_oneof![1 => 0..5_u16, 4 => 0..most];
    (
        (any::<bool>(), 0..9_u16, 0..9_u16),
        (size(56), size(20)),
        (size(60), size(24), -3..8_i32, -3..8_i32),
    )
        .prop_map(|((far, x, y), (w, h), (aw, ah, dx, dy))| {
            let start = |at: u16, size: u16| if far { u16::MAX - 1 - size - at } else { at };
            let buffer = Rect::new(start(x, w), start(y, h), w, h);
            let moved =
                |at: u16, by: i32| (i32::from(at) + by).clamp(0, i32::from(u16::MAX)) as u16;
            (
                buffer,
                Rect::new(moved(buffer.x, dx), moved(buffer.y, dy), aw, ah),
            )
        })
}

/// Returns one frame of one series for each item of `columns`.
///
/// The frame holds the moments 0, 1000, and so on.
fn plain_frame(columns: &[Vec<Option<f64>>], config: &FieldConfig) -> Frame {
    let rows = columns.first().map_or(0, Vec::len) as i64;
    let mut fields = vec![Field::time("time", (0..rows).map(|k| k * 1000).collect())];
    for (k, values) in columns.iter().enumerate() {
        let name = format!("s{k:02}");
        fields.push(
            Field::f64(name.clone(), values.clone())
                .with_label("core", name.clone())
                .with_config(FieldConfig {
                    display_name: Some(name),
                    ..config.clone()
                }),
        );
    }
    Frame::new(fields)
}

/// Returns a part of a grid that takes a share of the room.
fn part(kind: u8) -> PartDraft {
    PartDraft {
        kind,
        target: TARGETS[0],
        width: None,
        flex: Some(1),
        min_width: None,
    }
}

/// Checks one scene of the property of the area.
fn check_the_area(
    scene: &Scene,
    kinds: &[Kind],
    (buffer, area): (Rect, Rect),
) -> Result<(), TestCaseError> {
    let mut mark = Cell::new("#");
    mark.set_fg(Color::Rgb(1, 2, 3));
    let shown = area.intersection(buffer);
    for &kind in kinds {
        let mut buf = Buffer::filled(buffer, mark.clone());
        for at in shown.positions() {
            buf[at] = Cell::default();
        }
        scene.draw(kind, area, &mut buf);
        let alone = scene.picture(kind, shown.width, shown.height);
        for at in buffer.positions() {
            if shown.contains(at) {
                let same = &alone[(at.x - shown.x, at.y - shown.y)];
                prop_assert_eq!(&buf[at], same, "{:?} draws another cell at {:?}.", kind, at);
            } else {
                prop_assert_eq!(&buf[at], &mark, "{:?} writes outside its area.", kind);
            }
        }
        if scene.has_a_border(kind) && !draws_a_panel(shown.as_size()) {
            prop_assert_eq!(
                alone.clone(),
                Buffer::empty(alone.area),
                "{:?} draws.",
                kind
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(settings(MANY))]

    // ADR 0070: each panel draws inside the intersection of its area and the
    // buffer, and it panics for no area. The place of the area changes no cell.
    #[test]
    fn each_panel_of_numbers_draws_inside_its_area_alone(scene in scene(), places in places()) {
        check_the_area(&scene, &[Kind::Stat, Kind::Gauge, Kind::BarGauge, Kind::Row], places)?;
    }

    #[test]
    fn each_panel_of_rows_or_of_cells_draws_inside_its_area_alone(
        scene in scene(),
        places in places(),
    ) {
        check_the_area(&scene, &[Kind::Table, Kind::Top, Kind::Grid], places)?;
    }

    #[test]
    fn a_time_series_panel_draws_inside_its_area_alone(scene in scene(), places in places()) {
        check_the_area(&scene, &[Kind::TimeSeries], places)?;
    }

    // ADR 0065: no panel cuts a number, and a text that fills its space fits.
    // ADR 0086: a table panel, a top panel, and a grid panel can round it.
    #[test]
    fn no_panel_shows_a_part_of_a_number(
        mut settings in shared_settings(),
        value in number(),
        extra in any::<bool>(),
        (w, h) in (3..34_u16, 3..8_u16),
    ) {
        settings.reduce = Reduce::Last;
        let options = settings.options();
        let config = FieldConfig::default();
        let full = options.text(value, &config);
        let most = settings.decimals.unwrap_or(2);
        let mut rounded = vec![full.clone()];
        for places in 0..most {
            let decimals = Some(places);
            rounded.push(PanelOptions { decimals, ..options }.text(value, &config));
        }
        let (low, high) = options.bounds_for(&config, Some((value, value)));
        let ends = [full.clone(), options.text(low, &config), options.text(high, &config)];
        let field = Field::f64("value", vec![Some(value)]).with_label("core", "x");
        let named = Field { config: FieldConfig {
            display_name: Some("value".into()),
            ..config.clone()
        }, ..field };
        let scene = Scene {
            frames: vec![Frame::new(vec![named])],
            grid: GridDraft { parts: vec![part(3)], ..GridDraft::default() },
            settings: settings.clone(),
            extra,
            ..Scene::default()
        };
        let (width, room) = (cells_of(&full), usize::from(w - 2));
        for (kind, allowed, fits) in [
            (Kind::Stat, std::slice::from_ref(&full), width <= room && h < 5),
            (Kind::Gauge, &ends[..], width <= room),
            (Kind::BarGauge, std::slice::from_ref(&full), extra && width + 4 <= room),
            (Kind::Table, &rounded[..], width <= room && room >= MIN_COLUMN && h > 3),
            (Kind::Top, &rounded[..], width <= room && room >= MIN_COLUMN && h > 3),
            (Kind::Grid, &rounded[..], width <= room && room >= MIN_COLUMN),
        ] {
            let rows = rows_inside(&scene.picture(kind, w, h));
            let shown: Vec<&str> = rows.iter().flat_map(|row| numbers_of(row)).collect();
            for text in &shown {
                prop_assert!(allowed.iter().any(|a| a == text), "{kind:?} shows {text:?}.");
            }
            prop_assert!(!fits || rows.iter().any(|row| row.contains(&full)), "{kind:?} shows {rows:?}.");
        }
    }

    // `dropped_text` of `panel.rs` and of `table.rs`: a panel that cannot draw
    // every series, cell, or chart states the number that it left out. ADR 0065
    // gives the whole numbers that this property finds.
    #[test]
    fn each_series_shows_or_a_note_counts_it(
        count in 2..40_usize,
        bar in select(vec![BarHeight::Full, BarHeight::Line]),
        order in select(vec![GridOrder::Rows, GridOrder::Columns]),
        (w, h) in (32..90_u16, 4..18_u16),
    ) {
        let columns: Vec<_> = (0..count).map(|k| vec![Some(100.0 + k as f64)]).collect();
        let scene = Scene {
            frames: vec![plain_frame(&columns, &FieldConfig::default())],
            settings: Settings { min: Some(0.0), max: Some(1000.0), ..Settings::default() },
            grid: GridDraft { parts: vec![part(0), part(3)], order, ..GridDraft::default() },
            bar,
            extra: true,
            ..Scene::default()
        };
        for kind in [Kind::Stat, Kind::Gauge, Kind::BarGauge, Kind::Grid] {
            let rows = rows_inside(&scene.picture(kind, w, h));
            let text = rows.join("\n");
            let shown = (0..count)
                .filter(|k| text.contains(&format!("s{k:02}")) || text.contains(&format!("{}", 100 + k)))
                .count();
            let note = rows.iter().find_map(|row| {
                let before = row.split(" do not fit").next().filter(|b| b.len() < row.len());
                let before = before.or(row.split(" does not fit").next().filter(|b| b.len() < row.len()));
                before?.split_whitespace().rev().nth(1)?.parse::<usize>().ok()
            });
            prop_assert_eq!(shown + note.unwrap_or(0), count, "{:?} draws {:?}.", kind, rows);
            prop_assert!(shown > 0, "{kind:?} draws no series.");
        }
    }

    // `ratio_of`: a bar is empty at the smallest bound of its range, and it is
    // full at the largest bound. It grows with the value between the two.
    #[test]
    fn a_bar_fills_its_share_of_the_range(
        (one, other, value) in (number(), number(), number()),
        bar in select(vec![BarHeight::Full, BarHeight::Half, BarHeight::Third, BarHeight::Line]),
        w in 8..40_u16,
    ) {
        let (min, max) = (one.min(other), one.max(other));
        prop_assume!(max / 2.0 - min / 2.0 > 0.0);
        let field = Field::f64("", vec![Some(value)]).with_label("core", "x").with_config(FieldConfig {
            display_name: Some(String::new()),
            ..FieldConfig::default()
        });
        let scene = Scene {
            frames: vec![Frame::new(vec![field])],
            settings: Settings { min: Some(min), max: Some(max), ..Settings::default() },
            grid: GridDraft { parts: vec![part(2)], ..GridDraft::default() },
            bar,
            ..Scene::default()
        };
        // Each number of the range is halved, so the width of the range is finite.
        let share = ((value / 2.0 - min / 2.0) / (max / 2.0 - min / 2.0)).clamp(0.0, 1.0);
        let color = scene.theme().series_color(0);
        for kind in [Kind::Gauge, Kind::BarGauge, Kind::Grid] {
            // The first row of a bar of a gauge holds no label.
            let buf = scene.picture(kind, w, 5);
            let filled = (1..w - 1)
                .filter(|x| buf[(*x, 1)].fg == color && buf[(*x, 1)].symbol() != "░")
                .count();
            let wanted = share * f64::from(w - 2);
            prop_assert!(
                (filled as f64 - wanted).abs() <= 1.0,
                "{kind:?} fills {filled} cells of {wanted}: {:?}",
                rows_of(&buf)
            );
        }
    }
}

/// Returns two lists of values for the same 1 to 3 series, with one row for each
/// second. Each series starts with a number, so each chart holds each series.
fn two_data_sets(
    value: impl Strategy<Value = f64> + Clone,
) -> impl Strategy<Value = [Vec<Vec<Option<f64>>>; 2]> {
    (1..4_usize, 1..30_usize).prop_flat_map(move |(count, len)| {
        let series = (value.clone(), vec(weighted(0.9, value.clone()), len)).prop_map(
            |(first, mut rest)| {
                rest.insert(0, Some(first));
                rest
            },
        );
        [vec(series.clone(), count), vec(series, count)]
    })
}

/// Returns the cells of the first row that hold the mark of a series.
fn marks_of(buf: &Buffer) -> Vec<(u16, u16)> {
    let marked = |at: &(u16, u16)| buf[*at].symbol() == "■";
    buf.area
        .positions()
        .map(|at| (at.x, at.y))
        .filter(marked)
        .collect()
}

proptest! {
    #![proptest_config(settings(MANY))]

    // ADR 0161: no width of the label column comes from the values of the chart.
    #[test]
    fn the_label_column_does_not_move_with_the_data(
        scene in scene(),
        config in config(),
        [before, after] in two_data_sets(number()),
        window in window(),
        (w, h) in (3..60_u16, 3..16_u16),
    ) {
        let from = window.from.min(window.to).min(i64::MAX - 1);
        let to = window.from.max(window.to).max(from + 1);
        let window = TimeWindow { from, to, now: to };
        let config = FieldConfig { identifier: false, ..config };
        let area = Rect::new(0, 0, w, h);
        let [one, two] = [before, after].map(|columns| {
            let chart = ChartDraft { window: Some(window), ..scene.chart.clone() };
            let frames = vec![plain_frame(&columns, &config)];
            let scene = Scene { frames, state: 0, weights: vec![1], chart, ..scene.clone() };
            let (theme, charts) = (scene.theme(), scene.charts());
            (
                scene.time_series(&theme).measure_label_width_in(area),
                scene.strip(&theme, &charts, &[Some(TARGETS[0])]).measure_label_width_in(area),
            )
        });
        prop_assert_eq!(one, two);
    }

    // ADR 0069: a chart cuts its line at each hole, and it draws the values on
    // both sides. Two cells on each side of an edge hold both.
    #[test]
    fn a_chart_is_empty_in_a_hole_and_only_there(
        (start, len) in (0..200_usize, 0..200_usize),
        value in 30.0..70.0,
        marker in marker(),
        (filled, several, diverging) in (any::<bool>(), any::<bool>(), any::<bool>()),
        gradient in weighted(0.3, Just(Gradient {
            colors: vec!["green".into(), "red".into()],
            levels: Vec::new(),
            blend: false,
        })),
        (w, h) in (12..60_u16, 1..14_u16),
    ) {
        let hole = start..(start + len).min(200);
        let points = (0..200).map(|k| (!hole.contains(&k)).then_some(value)).collect::<Vec<_>>();
        let columns = if several { vec![points.clone(), points] } else { vec![points] };
        let scene = Scene {
            frames: vec![plain_frame(&columns, &FieldConfig::default())],
            settings: Settings {
                min: Some(0.0),
                max: Some(100.0),
                gradient,
                ..Settings::default()
            },
            chart: ChartDraft {
                window: Some(TimeWindow { from: 0, to: 199_000, now: 199_000 }),
                axis: ChartAxis::Inside,
                place: TimeLabelPlace::Hidden,
                legend: ChartLegend::None,
                marker,
                filled,
                diverging,
                ..ChartDraft::default()
            },
            grid: GridDraft { parts: vec![part(1)], ..GridDraft::default() },
            ..Scene::default()
        };
        // The chart of a grid panel fills one row. The labels of a time series
        // panel stand over some rows of its plot, so the property reads the
        // panel with no label.
        let chart = scene.picture(Kind::TimeSeries, w, h);
        // The grid panel makes one cell for each series.
        let one = Scene {
            frames: vec![plain_frame(&columns[..1], &FieldConfig::default())],
            ..scene.clone()
        };
        let small = one.picture(Kind::Grid, w + 2, 3);
        let rows = [
            (Kind::TimeSeries, rows_of(&chart)),
            (Kind::Grid, rows_inside(&small)[..1].to_vec()),
        ];
        let cell = 200.0 / f64::from(w);
        for (kind, rows) in rows {
            // A label covers the cells of the chart below it.
            let digits = |row: &String| row.contains(|c: char| c.is_ascii_digit());
            let plain: Vec<&String> = rows.iter().filter(|row| !digits(row)).collect();
            if plain.len() < rows.len() && (h < 6 || diverging) {
                continue;
            }
            for x in 0..w {
                let ends = (f64::from(x) * cell, f64::from(x + 1) * cell);
                let full = |row: &&String| !matches!(row.chars().nth(usize::from(x)), Some(' ' | '░' | '\u{2800}'));
                let draws = plain.iter().any(full);
                if ends.0 - 2.0 * cell >= hole.start as f64 && ends.1 + 2.0 * cell <= hole.end as f64 {
                    prop_assert!(!draws, "{kind:?} draws in the hole at {x}: {rows:#?}");
                }
                let before = ends.1 + 2.0 * cell <= hole.start as f64;
                if before || ends.0 - 2.0 * cell >= hole.end as f64 {
                    prop_assert!(draws, "{kind:?} draws nothing at {x}: {rows:#?}");
                }
            }
        }
    }

    // ADR 0194: a move changes the first row by its number of rows, and the view
    // never passes the first page or the last page. The counts name each row
    // that the view does not show. Several rows can hold one moment, and the moments
    // can rise or fall.
    #[test]
    fn a_move_of_the_rows_shows_the_rows_that_it_names(
        total in 1..60_usize,
        (w, h) in (30..50_u16, 4..14_u16),
        rows_of_a_moment in weighted(0.7, prop_oneof![Just(1), 2..9_i64, Just(99)]),
        falls in any::<bool>(),
        moves in vec(prop_oneof![
            3 => (0..9_usize).prop_map(Scroll::Up),
            3 => (0..9_usize).prop_map(Scroll::Down),
            1 => Just(Scroll::PageUp),
            1 => Just(Scroll::PageDown),
            1 => Just(Scroll::First),
            1 => Just(Scroll::Last),
            1 => any::<usize>().prop_map(Scroll::Down),
        ], 0..8),
    ) {
        let values = (0..total).map(|k| Some((total - k) as f64)).collect();
        let mut frame = plain_frame(&[values], &FieldConfig::default());
        match (rows_of_a_moment, &mut frame.fields[0].values) {
            (Some(rows), Values::Time(times)) => {
                for (row, time) in (0..).zip(times) {
                    *time = if falls { -(row / rows) } else { row / rows };
                }
            }
            _ => drop(frame.fields.remove(0)),
        }
        frame.fields.insert(0, Field {
            name: "row".into(),
            values: Values::Str((0..total).map(|k| Some(format!("r{k:02}"))).collect()),
            ..Field::default()
        });
        let page = usize::from(h - 3).min(total);
        let last = total - page;
        for kind in [Kind::Table, Kind::Top] {
            let mut scene = Scene { frames: vec![frame.clone()], ..Scene::default() };
            let mut first = if kind == Kind::Table { last } else { 0 };
            let area = Rect::new(0, 0, w, h);
            for step in &moves {
                let theme = scene.theme();
                let place = match kind {
                    Kind::Table => scene.table(&theme).place_after(*step, area),
                    _ => scene.top(&theme).place_after(*step, area),
                };
                scene.sheet.place = place.expect("The panel draws rows.");
                first = match *step {
                    Scroll::Up(rows) => first.saturating_sub(rows),
                    Scroll::Down(rows) => first.saturating_add(rows).min(last),
                    Scroll::PageUp => first.saturating_sub(page),
                    Scroll::PageDown => (first + page).min(last),
                    Scroll::First => 0,
                    _ => last,
                };
            }
            let rows = rows_of(&scene.picture(kind, w, h));
            let names: Vec<String> = rows[2..rows.len() - 1]
                .iter()
                .filter_map(|row| row.find('r').map(|at| row[at..at + 3].to_string()))
                .collect();
            let wanted: Vec<String> = (first..first + page).map(|k| format!("r{k:02}")).collect();
            prop_assert_eq!(names, wanted, "{:?} {:#?}", kind, rows);
            let count = |row: &String| numbers_of(row).first().map_or(0, |n| {
                n.trim_start_matches(['↑', '↓']).parse::<usize>().unwrap_or(0)
            });
            let counts = (count(&rows[0]), count(&rows[rows.len() - 1]));
            prop_assert_eq!(counts, (first, total - first - page), "{:?} {:#?}", kind, rows);
        }
    }

    // ADR 0194: a drag puts the thumb under the pointer, at the cell of the thumb
    // that the press took. The thumb stays inside the track.
    #[test]
    fn a_drag_puts_the_thumb_under_the_pointer(
        total in 2..1_500_usize,
        h in 5..30_u16,
        first in any::<usize>(),
        row in 0..40_u16,
        grab in 0..30_u16,
    ) {
        prop_assume!(total > usize::from(h - 3));
        let values = (0..total).map(|k| Some(k as f64)).collect();
        let mut scene = Scene {
            frames: vec![plain_frame(&[values], &FieldConfig::default())],
            ..Scene::default()
        };
        scene.sheet.place = RowPlace::Held { first: first % total, time: None, same_time: 0 };
        let area = Rect::new(0, 0, 12, h);
        let theme = scene.theme();
        let thumb = |scene: &Scene| -> Vec<u16> {
            let buf = scene.picture(Kind::Top, 12, h);
            (0..h).filter(|y| buf[(11, *y)].symbol() == "█").collect()
        };
        let before = thumb(&scene);
        let grab = grab % before.len() as u16;
        let part = scene.top(&theme).bar_part(area, 11, before[0] + grab);
        prop_assert_eq!(part, Some(BarPart::Thumb { grab }));
        let step = Scroll::Thumb { row, grab };
        scene.sheet.place = scene.top(&theme).place_after(step, area).expect("A place.");
        let after = thumb(&scene);
        prop_assert_eq!(before.len(), after.len());
        let (top, bottom) = (2, h - 3);
        let wanted = i32::from(row) - i32::from(grab);
        let most = i32::from(bottom + 1) - after.len() as i32;
        prop_assert_eq!(i32::from(after[0]), wanted.clamp(top, most.max(top)));
    }

    // The comment of `hidden_text`, and ADR 0051: the line counts the panels that
    // a collapsed row panel hides, and the rule fills the rest of the line.
    #[test]
    fn a_row_panel_fills_its_line(
        hidden in 0..200_usize,
        collapsed in any::<bool>(),
        w in 1..60_u16,
    ) {
        let scene = Scene { hidden, extra: collapsed, ..Scene::default() };
        let row = rows_of(&scene.picture(Kind::Row, w, 1)).remove(0);
        let mark = if collapsed { '▸' } else { '▾' };
        prop_assert!(row.starts_with(mark), "{row:?}");
        if usize::from(w) >= TITLE.len() + 2 {
            prop_assert!(row[3..].starts_with(&format!(" {TITLE}")), "{row:?}");
        }
        let noted = collapsed && hidden > 0;
        let text = if hidden == 1 { "1 panel.".into() } else { format!("{hidden} panels.") };
        let whole = row.ends_with(&format!("The row hides {text}"));
        if noted {
            // The line holds the sentence, the short form, a short form that ends
            // with a full stop where the line cut it, or no count.
            let short = row.ends_with(&format!("+{hidden}"));
            let cut = row.ends_with('.') && !row.contains("The row");
            let counts = row.contains(|c: char| c.is_ascii_digit());
            prop_assert!(whole || short || cut || !counts, "{row:?}");
            prop_assert!(whole || w <= 40, "{row:?}");
        } else if usize::from(w) > TITLE.len() + 3 {
            prop_assert!(row.ends_with('─'), "{row:?}");
        }
    }

    // The rules of `axis_ends`: the axis holds each value, and it has a height.
    #[test]
    fn the_axis_covers_the_smallest_and_the_largest_value(
        (one, other) in (number(), number()),
        unit in unit(),
        (scale, bits) in (select(vec![Scale::Iec, Scale::Si]), any::<bool>()),
    ) {
        let format = NumberFormat { unit, scale, bits, ..NumberFormat::default() };
        // A count of bytes in bits writes 8 times the number. The count of bits
        // above the largest number of the type has no place on an axis.
        let most = if bits { f64::MAX / 8.0 } else { f64::MAX };
        let (low, high) = (one.min(other).max(-most), one.max(other).min(most));
        let [bottom, top] = crate::axis::axis_ends([low, high], &format);
        // No round number lies below the smallest normal number of the type.
        let near = |value: f64| (value.abs() * 1e-9).max(f64::MIN_POSITIVE);
        prop_assert!(bottom <= low + near(low) && top >= high - near(high), "{bottom} to {top}");
        prop_assert!(bottom < top, "{bottom} to {top}");
    }

    // The rules at the start of `cells.rs`.
    #[test]
    fn the_planner_places_equal_cells_that_share_no_cell(
        area in (0..9_u16, 0..9_u16, 1..90_u16, 1..30_u16),
        count in 0..60_usize,
        (min_width, height, gap, row_gap) in (1..30_u16, 1..5_u16, 0..4_u16, 0..2_u16),
        (order, choice) in (
            select(vec![GridOrder::Rows, GridOrder::Columns]),
            select(vec![Choice::Fewest, Choice::Widest]),
        ),
        (columns, rows) in (weighted(0.3, 0..9_u16), weighted(0.3, 0..9_u16)),
        at_least_one in any::<bool>(),
    ) {
        let area = Rect::new(area.0, area.1, area.2, area.3);
        let plan = cells::plan(&Request {
            area,
            count,
            min_width,
            height,
            gap,
            row_gap,
            order,
            choice,
            columns: Limit { min: None, max: columns },
            rows: Limit { min: None, max: rows },
            at_least_one,
        });
        prop_assert_eq!(plan.cells.len() + plan.dropped, count);
        for (index, cell) in plan.cells.iter().enumerate() {
            prop_assert_eq!(cell.as_size(), plan.cells[0].as_size());
            prop_assert!(at_least_one || cell.width >= min_width);
            prop_assert_eq!(cell.intersection(plan.body), *cell, "A cell leaves the area.");
            prop_assert!(plan.note.is_none_or(|note| !note.intersects(*cell)));
            prop_assert!(plan.cells[..index].iter().all(|other| !other.intersects(*cell)));
        }
        let across = plan.cells.iter().filter(|cell| cell.y == plan.cells[0].y).count();
        let down = plan.cells.iter().filter(|cell| cell.x == plan.cells[0].x).count();
        prop_assert!(columns.is_none_or(|most| across <= usize::from(most.max(1))));
        prop_assert!(rows.is_none_or(|most| down <= usize::from(most.max(1))));
    }

    // The rules of `share_with_minimums`: the columns fill the room, a fixed
    // column takes its width, and a flex column takes its smallest width or more.
    #[test]
    fn the_columns_of_a_table_fill_their_room(
        columns in vec((weighted(0.3, 1..9_usize), 1..9_usize, 0..7_usize), 1..7),
        more in 0..40_usize,
    ) {
        let fixed: Vec<Option<usize>> = columns.iter().map(|c| c.0).collect();
        let weights: Vec<usize> = columns.iter().map(|c| c.1).collect();
        let smallest: Vec<usize> = columns.iter().map(|c| c.2).collect();
        let room = crate::table::room_needed_with(&fixed, &smallest) + more;
        let widths = share_with_minimums(&fixed, &weights, &smallest, room);
        let shown = widths.iter().filter(|width| **width > 0).count();
        let used = widths.iter().sum::<usize>() + shown.saturating_sub(1) * COLUMN_GAP;
        prop_assert!(used <= room, "{widths:?} in {room}");
        for (k, width) in widths.iter().enumerate() {
            prop_assert!(fixed[k].is_none_or(|stated| stated == *width), "{widths:?}");
            prop_assert!(fixed[k].is_some() || *width >= smallest[k], "{widths:?}");
        }
        let flexes = (0..widths.len()).any(|k| fixed[k].is_none() && widths[k] > 0);
        prop_assert!(!flexes || used == room, "{widths:?} in {room}");
    }

    // The rules of `rows` of `strip.rs`: the charts fill the height, the first
    // charts stay, and each one takes its share of the spare rows.
    #[test]
    fn the_charts_of_a_strip_share_the_height(
        height in 2..60_u16,
        weights in vec(1..9_u16, 1..7),
        time in 0..3_u16,
    ) {
        let rows = crate::strip::rows(height, &weights, time);
        let shown = rows.plots.len() as u16;
        prop_assert_eq!(rows.plots.iter().sum::<u16>() + shown + rows.time, height);
        prop_assert!(rows.plots.iter().all(|plot| *plot >= 1));
        prop_assert_eq!(rows.time, if height >= time + 2 { time } else { 0 });
        let most = ((height - rows.time) / 2).min(weights.len() as u16);
        prop_assert_eq!(shown, most, "Each chart that fits shows.");
        let spare = f64::from(height - rows.time - 2 * shown);
        let total: u16 = weights[..rows.plots.len()].iter().sum();
        for (plot, weight) in rows.plots.iter().zip(&weights) {
            let share = spare * f64::from(*weight) / f64::from(total);
            prop_assert!((f64::from(plot - 1) - share).abs() < 1.0, "{rows:?}");
        }
    }
}

proptest! {
    #![proptest_config(settings(FEW))]

    // ADR 0194 and ADR 0159: a count and a legend leave the title whole, and
    // they leave the corners as they are.
    #[test]
    fn each_border_keeps_its_corners_and_its_title(
        scene in scene(),
        (w, h) in (3..50_u16, 3..14_u16),
    ) {
        for kind in KINDS.into_iter().filter(|kind| scene.has_a_border(*kind)) {
            let buf = scene.picture(kind, w, h);
            let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
            let text: String = corners.iter().map(|at| buf[*at].symbol()).collect();
            prop_assert_eq!(text, "╭╮╰╯", "The corners of {:?}.", kind);
            if usize::from(w) >= TITLE.len() + 2 {
                let top = &rows_of(&buf)[0];
                prop_assert!(top.contains(TITLE), "{kind:?} draws {top:?}.");
            }
        }
    }

    // `plan_widths` and ADR 0084: the text of a cell never changes a width, so a
    // column and its header stay where they are when the data refreshes.
    #[test]
    fn the_header_of_a_table_does_not_move_with_the_data(
        scene in scene(),
        config in config(),
        [before, after] in two_data_sets(number()),
        (w, h) in (3..60_u16, 4..9_u16),
    ) {
        for kind in [Kind::Table, Kind::Top] {
            let [one, two] = [&before, &after].map(|columns| {
                let frames = vec![plain_frame(columns, &config)];
                let scene = Scene { frames, state: 0, ..scene.clone() };
                rows_of(&scene.picture(kind, w, h))[1].clone()
            });
            prop_assert_eq!(one, two, "{:?}", kind);
        }
    }

    #[test]
    fn a_strip_panel_draws_inside_its_area_alone(scene in scene(), places in places()) {
        check_the_area(&scene, &[Kind::Strip], places)?;
    }

    // ADR 0166: a value inside the known range never moves the legend in the
    // border or the header of a strip chart. It never changes their form.
    #[test]
    fn the_names_of_the_series_do_not_move_with_the_data(
        scene in scene(),
        [before, after] in two_data_sets(0.0..100.0),
        (w, h) in (3..60_u16, 3..16_u16),
    ) {
        for kind in [Kind::TimeSeries, Kind::Strip] {
            let [one, two] = [&before, &after].map(|columns| {
                let mut scene = Scene {
                    frames: vec![plain_frame(columns, &FieldConfig::default())],
                    state: 0,
                    weights: vec![1],
                    ..scene.clone()
                };
                scene.chart.legend = ChartLegend::Border;
                scene.chart.border = true;
                (scene.settings.min, scene.settings.max) = (Some(0.0), Some(800.0));
                marks_of(&scene.picture(kind, w, h))
            });
            prop_assert_eq!(one, two, "{:?}", kind);
        }
    }

    // ADR 0149: the line of the value axis of every chart stands in one column.
    // Each chart takes a header row and one row of plot or more.
    #[test]
    fn the_charts_of_a_strip_share_the_column_of_their_axis(
        scene in scene(),
        [values, _] in two_data_sets(number()),
        weights in vec(1..9_u16, 1..4),
        (w, h) in (14..60_u16, 4..24_u16),
    ) {
        let mut scene = Scene {
            frames: vec![plain_frame(&values, &FieldConfig::default()); 3],
            state: 0,
            weights,
            ..scene
        };
        scene.chart.axis = ChartAxis::Full;
        let time = match scene.chart.place {
            TimeLabelPlace::Below => 2,
            TimeLabelPlace::InTheLine => 1,
            TimeLabelPlace::Hidden | TimeLabelPlace::Inside => 0,
        };
        let buf = scene.picture(Kind::Strip, w, h);
        let time = if h - 2 >= time + 2 { time } else { 0 };
        let line = (1..w - 1).find(|x| {
            (1..h - 1 - time).all(|y| matches!(buf[(*x, y)].symbol(), "│" | "┼" | "├" | "└"))
        });
        prop_assert!(line.is_some(), "No column holds the axis: {:#?}", rows_of(&buf));
    }

    // A value that is not finite is a hole: `collect` of `timeseries.rs`,
    // `Reduce::apply`, `entry` of `table.rs`, and `scale_point`.
    #[test]
    fn a_value_that_is_not_finite_draws_as_a_hole(
        mut scene in scene(),
        last in vec(select(vec![None, Some(f64::INFINITY), Some(f64::NEG_INFINITY)]), 5),
        (w, h) in (3..50_u16, 3..14_u16),
    ) {
        // A panel that shows one number reads the last row, so that row often
        // holds such a value.
        for frame in &mut scene.frames {
            for (field, last) in frame.fields.iter_mut().rev().zip(&last) {
                if let (Values::F64(values), Some(last)) = (&mut field.values, last)
                    && let Some(value) = values.last_mut()
                {
                    *value = Some(*last);
                }
            }
        }
        let mut holes = scene.clone();
        for field in holes.frames.iter_mut().flat_map(|frame| &mut frame.fields) {
            if let Values::F64(values) = &mut field.values {
                for value in values {
                    *value = value.filter(|v| v.is_finite());
                }
            }
        }
        for kind in KINDS {
            prop_assert_eq!(scene.picture(kind, w, h), holes.picture(kind, w, h), "{:?}", kind);
        }
    }
}
