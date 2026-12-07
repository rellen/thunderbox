//! Tests of the legend in the top border of a time series panel.
//!
//! A panel that states [`ChartLegend::Border`] writes a mark, the name, and
//! the newest value of each series into its top border. ADR 0159 in
//! `docs/contributor/adr` records the rules.

use super::*;
use crate::legend::MARK;
use ratatui_core::style::Modifier;
use thunderbox_core::{Field, FieldConfig, Frame, Gradient, Scale, TitlePadding};

/// A moment on no round step, in milliseconds after the Unix epoch.
const T: i64 = 1_764_500_123_456;

/// The width of the window of [`window`], in milliseconds.
const SPAN: i64 = 120_000;

/// One mebibyte.
const MI: f64 = 1024.0 * 1024.0;

/// Returns a window of two minutes that ends at [`T`].
fn window() -> TimeWindow {
    TimeWindow {
        from: T - SPAN,
        to: T,
        now: T,
    }
}

/// Returns a series of the unit `unit` with a point in each second of the
/// window. The series rises from half of `newest` to `newest`, so its newest
/// value is `newest`.
fn rising(name: &str, unit: &str, newest: f64) -> Field {
    let values = (0..=SPAN / 1000)
        .map(|i| Some(newest * (0.5 + 0.5 * i as f64 / 120.0)))
        .collect();
    let mut field = Field::f64(name, values);
    field.config.unit = Some(unit.into());
    field
}

/// Returns a series of the unit `unit` with a point in each second of the
/// window. The series falls in a straight line from `oldest` to `newest`.
/// Its newest value is therefore its smallest value, and its oldest value is
/// its largest value.
fn falling(name: &str, unit: &str, oldest: f64, newest: f64) -> Field {
    let values = (0..=SPAN / 1000)
        .map(|i| Some(oldest + (newest - oldest) * i as f64 / 120.0))
        .collect();
    let mut field = Field::f64(name, values);
    field.config.unit = Some(unit.into());
    field
}

/// Returns the field with the fact that it draws below the zero line.
fn below(mut field: Field) -> Field {
    field.config.below = Some(true);
    field
}

/// Returns one frame of the fields, with a time column of the window.
fn frame(fields: Vec<Field>) -> Vec<Frame> {
    let stamps: Vec<i64> = (0..=SPAN / 1000).map(|i| T - SPAN + i * 1000).collect();
    let mut columns = vec![Field::time("time", stamps)];
    columns.extend(fields);
    vec![Frame::new(columns)]
}

/// Returns the share of user code (12 percent at the newest moment) and the
/// share of system code (5 percent), in that order.
fn cpu() -> Vec<Frame> {
    frame(vec![
        rising("user", "percent", 12.0),
        rising("system", "percent", 5.0),
    ])
}

/// Returns the traffic of a network. The series `out` draws below the zero
/// line, and the frame holds it before the series `in`. The newest value of
/// `in` is 1.5 MiB/s, and the newest value of `out` is 30 KiB/s.
fn network() -> Vec<Frame> {
    frame(vec![
        below(rising("out", "bytes/s", 30.0 * 1024.0)),
        rising("in", "bytes/s", 1.5 * MI),
    ])
}

/// Returns the default theme with the padding `padding`.
fn theme_with(padding: TitlePadding) -> Theme {
    Theme {
        title_padding: padding,
        ..Theme::default()
    }
}

/// Returns a panel of the frames over the window of [`window`].
fn panel<'a>(title: &'a str, frames: &'a [Frame], theme: &'a Theme) -> TimeSeriesPanel<'a> {
    TimeSeriesPanel::new(title, PanelData::Frames(frames), theme).window(window())
}

/// Returns the stacked panel `user+system` of [`cpu`], with the legend in
/// its top border.
fn user_and_system<'a>(frames: &'a [Frame], theme: &'a Theme) -> TimeSeriesPanel<'a> {
    panel("user+system", frames, theme)
        .stack_series(true)
        .legend(ChartLegend::Border)
}

/// Returns the options of a panel that writes a count of bytes in the short
/// form.
fn short() -> PanelOptions<'static> {
    PanelOptions {
        short: Some(true),
        ..PanelOptions::default()
    }
}

/// Draws the panel into a blank buffer of `w` by `h` cells.
fn render(panel: &TimeSeriesPanel<'_>, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buf = Buffer::empty(area);
    panel.render(area, &mut buf);
    buf
}

/// Returns the text of one row of the buffer.
fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// Returns the text of the whole buffer.
fn screen(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| row(buf, y))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns the colour of each mark of the top border, from the left.
fn mark_colours(buf: &Buffer) -> Vec<Color> {
    (0..buf.area.width)
        .map(|x| &buf[(x, 0)])
        .filter(|cell| cell.symbol() == MARK)
        .map(|cell| cell.fg)
        .collect()
}

/// Returns the text of a top border: the left corner, the text `part`, `line`
/// cells of the border line, the text `legend`, and the right corner.
fn border(part: &str, line: usize, legend: &str) -> String {
    format!("╭{part}{}{legend}╮", "─".repeat(line))
}

#[test]
fn the_top_border_holds_the_title_and_the_legend_at_each_width_with_the_padding_corners() {
    let (frames, theme) = (cpu(), theme_with(TitlePadding::Corners));
    let top = |width| row(&render(&user_and_system(&frames, &theme), width, 10), 0);
    let title = "─╮user+system╭";
    let full = "╮■system 5% ■user 12%╭─";
    let names = "╮■system ■user╭─";
    assert_eq!(top(60), border(title, 21, full));
    assert_eq!(top(40), border(title, 1, full));
    assert_eq!(top(39), border(title, 7, names));
    assert_eq!(top(33), border(title, 1, names));
    assert_eq!(top(32), border(title, 16, ""));
    assert_eq!(top(14), border("user+system", 1, ""));
}

#[test]
fn the_top_border_holds_the_title_and_the_legend_at_each_width_with_no_padding() {
    let (frames, theme) = (cpu(), Theme::default());
    let top = |width| row(&render(&user_and_system(&frames, &theme), width, 10), 0);
    let title = "user+system";
    let full = "■system 5% ■user 12%";
    let names = "■system ■user";
    assert_eq!(top(60), border(title, 27, full));
    assert_eq!(top(34), border(title, 1, full));
    assert_eq!(top(33), border(title, 7, names));
    assert_eq!(top(27), border(title, 1, names));
    assert_eq!(top(26), border(title, 13, ""));
}

#[test]
fn the_title_wins_over_the_legend_at_each_width() {
    let frames = cpu();
    for padding in [
        TitlePadding::None,
        TitlePadding::Space,
        TitlePadding::Corners,
        TitlePadding::Square,
    ] {
        let theme = theme_with(padding.clone());
        for title in ["user+system", "the share of the processor by kind"] {
            for width in 3..=80 {
                let with = row(&render(&user_and_system(&frames, &theme), width, 10), 0);
                let without = row(
                    &render(
                        &user_and_system(&frames, &theme).legend(ChartLegend::None),
                        width,
                        10,
                    ),
                    0,
                );
                // The border with no legend is the title part, the line, and
                // the corner. The legend keeps the title part and one cell of
                // the line.
                let part = without
                    .trim_end_matches('╮')
                    .trim_end_matches('─')
                    .to_string();
                assert!(
                    with == without || with.starts_with(&format!("{part}─")),
                    "{padding:?} {title:?} {width}\n{with}\n{without}"
                );
                assert!(
                    with.ends_with('╮'),
                    "The right corner stays. {padding:?} {width}\n{with}"
                );
            }
        }
    }
}

#[test]
fn a_stacked_chart_names_the_top_band_first() {
    let (frames, theme) = (cpu(), Theme::default());
    let buf = render(&user_and_system(&frames, &theme), 60, 10);
    assert!(
        row(&buf, 0).contains("■system 5% ■user 12%╮"),
        "{}",
        row(&buf, 0)
    );
    assert_eq!(
        mark_colours(&buf),
        vec![theme.series_color(1), theme.series_color(0)],
        "Each mark takes the colour of its band."
    );
}

#[test]
fn a_chart_that_does_not_stack_names_its_series_in_the_order_of_the_data() {
    let (frames, theme) = (cpu(), Theme::default());
    let chart = panel("cpu", &frames, &theme).legend(ChartLegend::Border);
    let buf = render(&chart, 60, 10);
    assert!(
        row(&buf, 0).contains("■user 12% ■system 5%╮"),
        "{}",
        row(&buf, 0)
    );
    assert_eq!(
        mark_colours(&buf),
        vec![theme.series_color(0), theme.series_color(1)]
    );
}

#[test]
fn a_diverging_chart_names_the_series_above_the_zero_line_first() {
    let (frames, theme) = (network(), Theme::default());
    let chart = panel("network", &frames, &theme)
        .options(short())
        .legend(ChartLegend::Border);
    let buf = render(&chart, 60, 12);
    assert!(
        row(&buf, 0).contains("■in 1.5Mi/s ■out 30Ki/s╮"),
        "{}",
        row(&buf, 0)
    );
    assert_eq!(
        mark_colours(&buf),
        vec![theme.series_color(1), theme.series_color(0)],
        "The series in is the second series of the frame."
    );
}

#[test]
fn each_mark_of_a_diverging_chart_takes_the_colour_of_the_cells_of_its_side() {
    let (frames, theme) = (network(), Theme::default());
    let chart = panel("network", &frames, &theme)
        .options(short())
        .legend(ChartLegend::Border);
    let buf = render(&chart, 60, 12);
    let marks = mark_colours(&buf);
    let braille = |x: u16, y: u16| {
        let cell = &buf[(x, y)];
        let symbol = cell.symbol();
        (symbol
            .chars()
            .all(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
            && !symbol.is_empty())
        .then_some(cell.fg)
    };
    // The plot holds the rows 1 to 9. The zero line stands in the middle.
    let colours_of = |rows: std::ops::Range<u16>| -> Vec<Color> {
        let mut found: Vec<Color> = rows
            .flat_map(|y| (0..60).filter_map(move |x| braille(x, y)))
            .collect();
        found.sort_by_key(|colour| format!("{colour:?}"));
        found.dedup();
        found
    };
    assert_eq!(
        colours_of(1..5),
        vec![marks[0]],
        "The upper side draws the first series of the legend.\n{}",
        screen(&buf)
    );
    assert_eq!(
        colours_of(6..10),
        vec![marks[1]],
        "The lower side draws the second series of the legend.\n{}",
        screen(&buf)
    );
}

#[test]
fn each_value_takes_the_number_format_of_the_panel() {
    let theme = Theme::default();
    let cases = [
        (1.5 * MI, "bytes/s", short(), "■in 1.5Mi/s"),
        (1.5 * MI, "bytes/s", PanelOptions::default(), "■in 1.5MiB/s"),
        (
            12_300_000.0,
            "bytes/s",
            PanelOptions {
                scale: Some(Scale::Si),
                ..short()
            },
            "■in 12.3M/s",
        ),
        (
            12_500_000.0,
            "bytes/s",
            PanelOptions {
                scale: Some(Scale::Si),
                bits: Some(true),
                ..PanelOptions::default()
            },
            "■in 100Mbit/s",
        ),
        (
            12.0,
            "percent",
            PanelOptions {
                decimals: Some(2),
                ..PanelOptions::default()
            },
            "■in 12.00%",
        ),
    ];
    for (newest, unit, options, want) in cases {
        let frames = frame(vec![rising("in", unit, newest)]);
        let chart = panel("network", &frames, &theme)
            .options(options)
            .legend(ChartLegend::Border);
        let top = row(&render(&chart, 60, 10), 0);
        assert!(top.ends_with(&format!("{want}╮")), "{want}: {top}");
    }
}

#[test]
fn each_value_is_the_newest_value_of_its_series_and_not_its_largest_value() {
    // Each series falls, so its largest value is its oldest value.
    let theme = Theme::default();
    let one = frame(vec![falling("cpu", "percent", 90.0, 10.0)]);
    let chart = panel("cpu", &one, &theme).legend(ChartLegend::Border);
    assert_eq!(
        row(&render(&chart, 60, 10), 0),
        border("cpu", 47, "■cpu 10%"),
        "The legend of a chart of one series shows the newest value."
    );
    let bands = frame(vec![
        falling("user", "percent", 50.0, 12.0),
        falling("system", "percent", 40.0, 5.0),
    ]);
    assert_eq!(
        row(&render(&user_and_system(&bands, &theme), 60, 10), 0),
        border("user+system", 27, "■system 5% ■user 12%"),
        "The legend of a stacked chart shows the newest value of each band."
    );
}

#[test]
fn a_chart_of_one_series_with_a_gradient_takes_the_colour_of_the_gradient_at_the_newest_value() {
    let theme = Theme::default();
    let gradient = Gradient::default();
    let range = PanelOptions {
        min: Some(0.0),
        max: Some(100.0),
        ..PanelOptions::default()
    };
    // The last series falls from 90 to 10. The gradient gives its largest
    // value the colour red, and its newest value the colour green.
    for (series, colour) in [
        (rising("cpu", "percent", 90.0), Color::Red),
        (rising("cpu", "percent", 50.0), Color::Yellow),
        (rising("cpu", "percent", 10.0), Color::Green),
        (falling("cpu", "percent", 90.0, 10.0), Color::Green),
    ] {
        let frames = frame(vec![series]);
        let chart = panel("cpu", &frames, &theme)
            .options(range)
            .gradient(Some(&gradient))
            .legend(ChartLegend::Border);
        let buf = render(&chart, 60, 10);
        assert_eq!(
            mark_colours(&buf),
            vec![colour],
            "The mark takes the colour {colour:?}. {}",
            row(&buf, 0)
        );
        let plain = panel("cpu", &frames, &theme)
            .options(range)
            .legend(ChartLegend::Border);
        assert_eq!(
            mark_colours(&render(&plain, 60, 10)),
            vec![theme.series_color(0)],
            "A chart with no gradient keeps the colour of its series."
        );
    }
}

/// Returns each kind of chart that the legend must leave as it is: the
/// stack, two areas, the diverging chart, one series with a gradient, each
/// marker, and an axis inside the plot.
fn every_kind<'a>(
    cpu: &'a [Frame],
    network: &'a [Frame],
    one: &'a [Frame],
    gradient: &'a Gradient,
    theme: &'a Theme,
) -> Vec<TimeSeriesPanel<'a>> {
    let mut kinds = vec![
        user_and_system(cpu, theme),
        panel("cpu", cpu, theme),
        panel("cpu", cpu, theme).filled(false),
        panel("network", network, theme).options(short()),
        panel("network", network, theme)
            .options(short())
            .axis(ChartAxis::Inside),
        panel("cpu", one, theme).gradient(Some(gradient)),
        panel("cpu", cpu, theme).time_label_place(TimeLabelPlace::InTheLine),
    ];
    for marker in [
        Marker::HalfBlock,
        Marker::Block,
        Marker::Line,
        Marker::HeavyLine,
    ] {
        kinds.push(panel("cpu", cpu, theme).marker(marker));
        kinds.push(user_and_system(cpu, theme).marker(marker));
    }
    kinds
}

#[test]
fn the_legend_in_the_border_changes_no_cell_below_the_top_border() {
    let (cpu, network, one) = (
        cpu(),
        network(),
        frame(vec![rising("cpu", "percent", 60.0)]),
    );
    let gradient = Gradient::default();
    let theme = theme_with(TitlePadding::Corners);
    for (index, chart) in every_kind(&cpu, &network, &one, &gradient, &theme)
        .into_iter()
        .enumerate()
    {
        let with = render(&chart.legend(ChartLegend::Border), 70, 16);
        let rebuilt = every_kind(&cpu, &network, &one, &gradient, &theme).remove(index);
        let without = render(&rebuilt.legend(ChartLegend::None), 70, 16);
        assert_ne!(
            row(&with, 0),
            row(&without, 0),
            "The top border of chart {index} holds the legend."
        );
        for y in 1..16 {
            for x in 0..70 {
                assert_eq!(
                    with[(x, y)],
                    without[(x, y)],
                    "Chart {index}, cell ({x}, {y}).\n{}\n\n{}",
                    screen(&with),
                    screen(&without)
                );
            }
        }
    }
}

#[test]
fn a_panel_that_states_no_legend_draws_the_box_of_today() {
    let (frames, theme) = (cpu(), Theme::default());
    let today = render(&panel("cpu", &frames, &theme), 70, 20);
    for chart in [
        panel("cpu", &frames, &theme).legend(ChartLegend::Box),
        panel("cpu", &frames, &theme).show_legend(true),
    ] {
        assert_eq!(render(&chart, 70, 20), today);
    }
    let plot = (1..20)
        .map(|y| row(&today, y))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        plot.contains("user") && plot.contains("system"),
        "The box stands in the plot.\n{plot}"
    );
    assert!(!row(&today, 0).contains(MARK), "{}", row(&today, 0));
}

#[test]
fn the_legend_none_and_the_border_legend_draw_no_box() {
    let (frames, theme) = (cpu(), Theme::default());
    for legend in [ChartLegend::None, ChartLegend::Border] {
        let buf = render(&panel("cpu", &frames, &theme).legend(legend), 70, 20);
        let plot = (1..20).map(|y| row(&buf, y)).collect::<Vec<_>>().join("\n");
        assert!(
            !plot.contains("user") && !plot.contains("system"),
            "{legend:?}\n{plot}"
        );
    }
    assert_eq!(
        render(&panel("cpu", &frames, &theme).show_legend(false), 70, 20),
        render(
            &panel("cpu", &frames, &theme).legend(ChartLegend::None),
            70,
            20
        )
    );
}

#[test]
fn a_chart_with_no_border_draws_no_legend_in_a_border() {
    let (frames, theme) = (cpu(), Theme::default());
    let bare = |legend| {
        render(
            &panel("cpu", &frames, &theme).border(false).legend(legend),
            70,
            16,
        )
    };
    assert_eq!(bare(ChartLegend::Border), bare(ChartLegend::None));
}

#[test]
fn a_panel_that_draws_a_message_draws_no_legend() {
    let theme = Theme::default();
    let empty: Vec<Frame> = Vec::new();
    for data in [
        PanelData::Loading,
        PanelData::Error("The data source returned an error."),
        PanelData::Frames(&empty),
    ] {
        let draw = |legend| {
            render(
                &TimeSeriesPanel::new("cpu", data, &theme).legend(legend),
                60,
                10,
            )
        };
        assert_eq!(draw(ChartLegend::Border), draw(ChartLegend::None));
    }
}

#[test]
fn a_panel_too_small_to_draw_draws_no_legend() {
    // A panel under 3 rows draws nothing (ADR 0070 in docs/contributor/adr).
    // The legend then draws nothing either, also in a wide area.
    let (frames, theme) = (cpu(), Theme::default());
    for (w, h) in [(60, 2), (60, 1), (2, 10)] {
        let buf = render(&user_and_system(&frames, &theme), w, h);
        assert_eq!(
            buf,
            Buffer::empty(Rect::new(0, 0, w, h)),
            "{w} by {h}: {}",
            screen(&buf)
        );
    }
}

#[test]
fn the_padding_of_the_legend_takes_the_style_of_the_border_of_the_selection() {
    let (frames, theme) = (cpu(), theme_with(TitlePadding::Corners));
    for (focused, style) in [(false, theme.border), (true, theme.border_focused)] {
        let buf = render(&user_and_system(&frames, &theme).focused(focused), 60, 10);
        let top = row(&buf, 0);
        // The legend starts with the corner `╮` after the line.
        let at = top
            .chars()
            .position(|c| c == MARK.chars().next().unwrap())
            .unwrap()
            - 1;
        let corner = &buf[(at as u16, 0)];
        assert_eq!(corner.symbol(), "╮", "{top}");
        assert_eq!(corner.fg, style.fg.unwrap(), "{focused}");
        let name = &buf[(at as u16 + 2, 0)];
        assert_eq!(name.symbol(), "s", "{top}");
        assert_eq!(name.fg, theme.text.fg.unwrap(), "{focused}");
    }
}

#[test]
fn each_cell_of_the_legend_keeps_the_background_and_the_modifier_of_the_border_as_the_title_does() {
    // A program that embeds the panel can give the border a background and a
    // modifier. ratatui writes the title over the cells of the border, so each
    // cell of the title keeps both. Each cell of the legend keeps both too.
    let theme = Theme {
        border: Style::default()
            .fg(Color::DarkGray)
            .bg(Color::Blue)
            .add_modifier(Modifier::ITALIC),
        ..theme_with(TitlePadding::Corners)
    };
    let frames = cpu();
    let buf = render(&user_and_system(&frames, &theme), 60, 10);
    let top = row(&buf, 0);
    assert_eq!(top, border("─╮user+system╭", 21, "╮■system 5% ■user 12%╭─"));
    let style = |x: u16| {
        let cell = &buf[(x, 0)];
        (cell.symbol().to_string(), cell.fg, cell.bg, cell.modifier)
    };
    let cell = |symbol: &str, fg, modifier| (symbol.to_string(), fg, Color::Blue, modifier);
    let text = theme
        .text
        .fg
        .expect("The default theme states the colour of the text.");
    let title = theme
        .title
        .fg
        .expect("The default theme states the colour of the title.");
    // The title takes the columns 3 to 13, and the legend takes the columns
    // 36 to 58.
    assert_eq!(
        style(3),
        cell("u", title, Modifier::BOLD | Modifier::ITALIC),
        "A cell of the title keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(36),
        cell("╮", Color::DarkGray, Modifier::ITALIC),
        "The padding before the legend keeps the style of the border.\n{top}"
    );
    assert_eq!(
        style(37),
        cell(MARK, theme.series_color(1), Modifier::ITALIC),
        "The mark of the top band keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(38),
        cell("s", text, Modifier::ITALIC),
        "A cell of a name keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(45),
        cell("5", text, Modifier::ITALIC),
        "A cell of a value keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(47),
        cell(" ", text, Modifier::ITALIC),
        "The space between two entries keeps the background and the modifier of the border.\n{top}"
    );
    for x in 36..59 {
        assert_eq!(
            buf[(x, 0)].bg,
            buf[(3, 0)].bg,
            "The column {x} keeps the background of the title.\n{top}"
        );
    }
}

#[test]
fn the_entries_of_a_diverging_chart_list_the_upper_side_first() {
    let (frames, theme) = (network(), Theme::default());
    let chart = panel("network", &frames, &theme).options(short());
    let names: Vec<String> = chart
        .border_entries()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["in", "out"]);
    // The header of a strip chart keeps the order of the data (ADR 0149 in
    // docs/contributor/adr).
    let names: Vec<String> = chart
        .legend_entries()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    assert_eq!(names, ["out", "in"]);
}

#[test]
fn a_configuration_of_a_column_with_no_unit_takes_the_unit_of_the_panel() {
    // The panel states the unit, and the column states none. The value takes
    // the format of the panel.
    let theme = Theme::default();
    let mut field = rising("in", "percent", 12.0);
    field.config = FieldConfig::default();
    let frames = frame(vec![field]);
    let chart = panel("cpu", &frames, &theme)
        .options(PanelOptions {
            unit: Some("percent"),
            ..PanelOptions::default()
        })
        .legend(ChartLegend::Border);
    let top = row(&render(&chart, 60, 10), 0);
    assert!(top.ends_with("■in 12%╮"), "{top}");
}

/// Returns the field with the shorter forms `names` of its name.
fn shorter(mut field: Field, names: &[&str]) -> Field {
    field.config.short_names = names.iter().map(|name| (*name).to_string()).collect();
    field
}

/// Returns the frames of [`cpu`], with the shorter names of the built-in
/// dashboard: `usr` and `u` for `user`, and `sys` and `s` for `system`.
fn cpu_with_short_names() -> Vec<Frame> {
    frame(vec![
        shorter(rising("user", "percent", 12.0), &["usr", "u"]),
        shorter(rising("system", "percent", 5.0), &["sys", "s"]),
    ])
}

/// Returns the frames of [`network`], with the shorter names of the built-in
/// dashboard: `▼` for `in`, and `▲` for `out`.
fn network_with_short_names() -> Vec<Frame> {
    frame(vec![
        shorter(below(rising("out", "bytes/s", 30.0 * 1024.0)), &["▲"]),
        shorter(rising("in", "bytes/s", 1.5 * MI), &["▼"]),
    ])
}

#[test]
fn the_top_border_of_user_and_system_takes_each_level_of_names_at_each_width() {
    let (frames, theme) = (cpu_with_short_names(), theme_with(TitlePadding::Corners));
    let top = |width| row(&render(&user_and_system(&frames, &theme), width, 10), 0);
    let title = "─╮user+system╭";
    let full = "╮■system 5% ■user 12%╭─";
    let sys = "╮■sys 5% ■usr 12%╭─";
    let s = "╮■s 5% ■u 12%╭─";
    let sys_names = "╮■sys ■usr╭─";
    let s_names = "╮■s ■u╭─";
    assert_eq!(top(40), border(title, 1, full));
    assert_eq!(top(39), border(title, 4, sys));
    assert_eq!(top(36), border(title, 1, sys));
    assert_eq!(top(35), border(title, 4, s));
    assert_eq!(top(32), border(title, 1, s));
    assert_eq!(top(31), border(title, 3, sys_names));
    assert_eq!(top(29), border(title, 1, sys_names));
    assert_eq!(top(28), border(title, 4, s_names));
    assert_eq!(top(25), border(title, 1, s_names));
    assert_eq!(top(24), border(title, 8, ""));
}

#[test]
fn the_top_border_of_network_takes_the_triangles_after_the_names_in_and_out() {
    let (frames, theme) = (
        network_with_short_names(),
        theme_with(TitlePadding::Corners),
    );
    let chart = |width| {
        let chart = panel("network", &frames, &theme)
            .options(short())
            .legend(ChartLegend::Border);
        row(&render(&chart, width, 12), 0)
    };
    let title = "─╮network╭";
    assert_eq!(chart(39), border(title, 1, "╮■in 1.5Mi/s ■out 30Ki/s╭─"));
    assert_eq!(chart(38), border(title, 3, "╮■▼ 1.5Mi/s ■▲ 30Ki/s╭─"));
    assert_eq!(chart(36), border(title, 1, "╮■▼ 1.5Mi/s ■▲ 30Ki/s╭─"));
    assert_eq!(chart(35), border(title, 12, "╮■in ■out╭─"));
    assert_eq!(chart(24), border(title, 1, "╮■in ■out╭─"));
    assert_eq!(chart(23), border(title, 3, "╮■▼ ■▲╭─"));
    assert_eq!(chart(21), border(title, 1, "╮■▼ ■▲╭─"));
    assert_eq!(chart(20), border(title, 8, ""));
}

#[test]
fn the_entries_of_a_chart_carry_the_shorter_names_of_each_series() {
    let (frames, theme) = (network_with_short_names(), Theme::default());
    let chart = panel("network", &frames, &theme).options(short());
    let names: Vec<(String, Vec<String>)> = chart
        .border_entries()
        .into_iter()
        .map(|entry| (entry.name, entry.shorter))
        .collect();
    assert_eq!(
        names,
        [
            ("in".to_string(), vec!["▼".to_string()]),
            ("out".to_string(), vec!["▲".to_string()]),
        ]
    );
    let frames = cpu_with_short_names();
    let stacked = user_and_system(&frames, &theme);
    let names: Vec<(String, Vec<String>)> = stacked
        .legend_entries()
        .into_iter()
        .map(|entry| (entry.name, entry.shorter))
        .collect();
    assert_eq!(
        names,
        [
            (
                "system".to_string(),
                vec!["sys".to_string(), "s".to_string()]
            ),
            ("user".to_string(), vec!["usr".to_string(), "u".to_string()]),
        ],
        "The stacked chart keeps each list with its band."
    );
}

#[test]
fn the_box_of_ratatui_keeps_the_longest_name() {
    let (frames, theme) = (cpu_with_short_names(), Theme::default());
    let buf = render(&panel("cpu", &frames, &theme), 70, 20);
    assert_eq!(
        buf,
        render(&panel("cpu", &cpu(), &theme), 70, 20),
        "The shorter names change nothing in the box."
    );
}
