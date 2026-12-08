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
    // The columns declare no limit, so each value takes the 4 cells of
    // `100%`, the widest text of a share (ADR 0166 in docs/contributor/adr).
    let full = "╮■system   5% ■user  12%╭─";
    let names = "╮■system ■user╭─";
    assert_eq!(top(60), border(title, 18, full));
    assert_eq!(top(43), border(title, 1, full));
    assert_eq!(top(42), border(title, 10, names));
    assert_eq!(top(33), border(title, 1, names));
    assert_eq!(top(32), border(title, 16, ""));
    assert_eq!(top(14), border("user+system", 1, ""));
}

#[test]
fn the_top_border_holds_the_title_and_the_legend_at_each_width_with_no_padding() {
    let (frames, theme) = (cpu(), Theme::default());
    let top = |width| row(&render(&user_and_system(&frames, &theme), width, 10), 0);
    let title = "user+system";
    let full = "■system   5% ■user  12%";
    let names = "■system ■user";
    assert_eq!(top(60), border(title, 24, full));
    assert_eq!(top(37), border(title, 1, full));
    assert_eq!(top(36), border(title, 10, names));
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
        row(&buf, 0).contains("■system   5% ■user  12%╮"),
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
        row(&buf, 0).contains("■user  12% ■system   5%╮"),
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
        row(&buf, 0).contains("■in   1.5Mi/s ■out    30Ki/s╮"),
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

/// Each value takes the format of the panel. The columns declare no limit,
/// so each value also takes the width of the widest text of that format.
#[test]
fn each_value_takes_the_number_format_of_the_panel() {
    let theme = Theme::default();
    let cases = [
        (1.5 * MI, "bytes/s", short(), "■in   1.5Mi/s"),
        (
            1.5 * MI,
            "bytes/s",
            PanelOptions::default(),
            "■in   1.5MiB/s",
        ),
        (
            12_300_000.0,
            "bytes/s",
            PanelOptions {
                scale: Some(Scale::Si),
                ..short()
            },
            "■in  12.3M/s",
        ),
        (
            12_500_000.0,
            "bytes/s",
            PanelOptions {
                scale: Some(Scale::Si),
                bits: Some(true),
                ..PanelOptions::default()
            },
            "■in   100Mbit/s",
        ),
        (
            12.0,
            "percent",
            PanelOptions {
                decimals: Some(2),
                ..PanelOptions::default()
            },
            "■in  12.00%",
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
        border("cpu", 46, "■cpu  10%"),
        "The legend of a chart of one series shows the newest value."
    );
    let bands = frame(vec![
        falling("user", "percent", 50.0, 12.0),
        falling("system", "percent", 40.0, 5.0),
    ]);
    assert_eq!(
        row(&render(&user_and_system(&bands, &theme), 60, 10), 0),
        border("user+system", 24, "■system   5% ■user  12%"),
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
    assert_eq!(
        top,
        border("─╮user+system╭", 18, "╮■system   5% ■user  12%╭─")
    );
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
    // 33 to 58.
    assert_eq!(
        style(3),
        cell("u", title, Modifier::BOLD | Modifier::ITALIC),
        "A cell of the title keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(33),
        cell("╮", Color::DarkGray, Modifier::ITALIC),
        "The padding before the legend keeps the style of the border.\n{top}"
    );
    assert_eq!(
        style(34),
        cell(MARK, theme.series_color(1), Modifier::ITALIC),
        "The mark of the top band keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(35),
        cell("s", text, Modifier::ITALIC),
        "A cell of a name keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(42),
        cell(" ", text, Modifier::ITALIC),
        "A space before a value keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(44),
        cell("5", text, Modifier::ITALIC),
        "A cell of a value keeps the background and the modifier of the border.\n{top}"
    );
    assert_eq!(
        style(46),
        cell(" ", text, Modifier::ITALIC),
        "The space between two entries keeps the background and the modifier of the border.\n{top}"
    );
    for x in 33..59 {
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
    assert!(top.ends_with("■in  12%╮"), "{top}");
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
    let full = "╮■system   5% ■user  12%╭─";
    let sys = "╮■sys   5% ■usr  12%╭─";
    let s = "╮■s   5% ■u  12%╭─";
    let sys_names = "╮■sys ■usr╭─";
    let s_names = "╮■s ■u╭─";
    assert_eq!(top(43), border(title, 1, full));
    assert_eq!(top(42), border(title, 4, sys));
    assert_eq!(top(39), border(title, 1, sys));
    assert_eq!(top(38), border(title, 4, s));
    assert_eq!(top(35), border(title, 1, s));
    // The longest names with no value come before the shorter names with no
    // value (ADR 0165 in docs/contributor/adr).
    let names = "╮■system ■user╭─";
    assert_eq!(top(34), border(title, 2, names));
    assert_eq!(top(33), border(title, 1, names));
    assert_eq!(top(32), border(title, 4, sys_names));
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
    // A rate states no range, so each value takes the 9 cells of
    // `999.9Mi/s`, the widest text of the format.
    let full = "╮■in   1.5Mi/s ■out    30Ki/s╭─";
    let triangles = "╮■▼   1.5Mi/s ■▲    30Ki/s╭─";
    assert_eq!(chart(44), border(title, 1, full));
    assert_eq!(chart(43), border(title, 3, triangles));
    assert_eq!(chart(41), border(title, 1, triangles));
    assert_eq!(chart(40), border(title, 17, "╮■in ■out╭─"));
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

/// One gibibyte.
const GI: f64 = 1024.0 * MI;

/// Returns the options of a share from 0 to 100 percent, as the panel
/// `user+system` of the built-in dashboard states them.
fn share_0_to_100() -> PanelOptions<'static> {
    PanelOptions {
        unit: Some("percent"),
        min: Some(0.0),
        max: Some(100.0),
        ..PanelOptions::default()
    }
}

/// Returns the shares of the stacked chart `user+system`, with the shorter
/// names of the built-in dashboard. The newest share of system code is
/// `system`, and the newest share of user code is `user`.
fn shares(system: f64, user: f64) -> Vec<Frame> {
    frame(vec![
        shorter(rising("user", "percent", user), &["usr", "u"]),
        shorter(rising("system", "percent", system), &["sys", "s"]),
    ])
}

/// Returns the cell of each mark of the top border, from the left.
fn mark_cells(buf: &Buffer) -> Vec<u16> {
    (0..buf.area.width)
        .filter(|&x| buf[(x, 0)].symbol() == MARK)
        .collect()
}

/// The newest share of system code at each of 20 refreshes. The share rises
/// from 5 percent to 100 percent, and it falls back to 5 percent. The texts
/// of the shares hold 2, 3, and 4 cells.
const SYSTEM: [f64; 20] = [
    5.0, 9.0, 12.0, 25.0, 40.0, 55.0, 70.0, 85.0, 99.0, 100.0, 100.0, 96.0, 80.0, 61.0, 47.0, 33.0,
    18.0, 10.0, 8.0, 5.0,
];

/// The scene `app` gives the panel `user+system` 37 cells. Each value of the
/// legend takes the 4 cells of `100%`, the widest text from 0 to 100 percent.
/// The legend therefore keeps one form at each refresh, and each mark keeps
/// its cell. ADR 0166 in `docs/contributor/adr` records the rule.
#[test]
fn the_top_border_of_user_and_system_keeps_its_form_over_20_frames_from_5_to_100_percent() {
    let theme = theme_with(TitlePadding::Corners);
    let percent = |value: f64| format!("{value:.0}%");
    for system in SYSTEM {
        let user = 100.0 - system;
        let frames = shares(system, user);
        let chart = user_and_system(&frames, &theme).options(share_0_to_100());
        let buf = render(&chart, 37, 8);
        let legend = format!("╮■s {:>4} ■u {:>4}╭─", percent(system), percent(user));
        assert_eq!(
            row(&buf, 0),
            border("─╮user+system╭", 3, &legend),
            "The share of system code is {system}%."
        );
        assert_eq!(
            mark_cells(&buf),
            [19, 27],
            "The share of system code is {system}%."
        );
    }
}

/// The newest rate of the network at each of 20 refreshes, in bytes in each
/// second. The rates go from 1 byte to 999 mebibytes, and back. Their texts
/// hold 3 to 8 cells.
const RATES: [f64; 20] = [
    1.0,
    43.0,
    999.0,
    1.5 * 1024.0,
    30.0 * 1024.0,
    512.0 * 1024.0,
    1.2 * MI,
    16.0 * MI,
    99.9 * MI,
    999.0 * MI,
    1.1 * GI,
    250.0 * MI,
    10.0 * MI,
    900.0 * 1024.0,
    64.0 * 1024.0,
    2.0 * 1024.0,
    512.0,
    80.0,
    7.0,
    0.0,
];

/// A rate states no range: the data source declares no largest rate. Each
/// value of the legend therefore takes the 9 cells of the widest text of the
/// format, `999.9Mi/s`. A panel of 41 cells holds the triangles with the
/// values at each refresh, and each mark keeps its cell.
#[test]
fn the_top_border_of_network_keeps_its_form_over_20_frames_of_bytes_per_second() {
    let theme = theme_with(TitlePadding::Corners);
    let format = NumberFormat {
        unit: Some("bytes/s"),
        short: true,
        ..NumberFormat::default()
    };
    for (k, rx) in RATES.into_iter().enumerate() {
        let tx = RATES[RATES.len() - 1 - k];
        let frames = frame(vec![
            shorter(below(rising("out", "bytes/s", tx)), &["▲"]),
            shorter(rising("in", "bytes/s", rx), &["▼"]),
        ]);
        let chart = panel("network", &frames, &theme)
            .options(short())
            .max_percentile(Some(90.0))
            .legend(ChartLegend::Border);
        let buf = render(&chart, 41, 8);
        let legend = format!("╮■▼ {:>9} ■▲ {:>9}╭─", format.text(rx), format.text(tx));
        assert_eq!(
            row(&buf, 0),
            border("─╮network╭", 1, &legend),
            "The rates are {rx} and {tx}."
        );
        assert_eq!(mark_cells(&buf), [13, 26], "The rates are {rx} and {tx}.");
    }
}

/// Returns the text of the value of each entry of the chart, in the order of
/// the legend in the top border.
fn values_of(chart: &TimeSeriesPanel<'_>) -> Vec<String> {
    chart
        .border_entries()
        .into_iter()
        .map(|entry| entry.value)
        .collect()
}

/// Returns a count of bytes of the memory that rises to `newest` gibibytes.
/// The column declares the smallest value 0 and the largest value 16
/// gibibytes.
fn memory_of(name: &str, newest: f64) -> Field {
    let mut field = rising(name, "bytes", newest * GI);
    field.config.min = Some(0.0);
    field.config.max = Some(16.0 * GI);
    field
}

#[test]
fn a_value_takes_the_widest_text_of_the_range_that_the_columns_declare() {
    let (frames, theme) = (frame(vec![memory_of("apps", 9.9)]), Theme::default());
    let chart = panel("ram", &frames, &theme).options(short());
    // The widest text from 0 to 16 gibibytes is `15.9Gi`, of 6 cells.
    assert_eq!(values_of(&chart), [" 9.9Gi"]);
}

#[test]
fn a_value_takes_the_widest_text_of_the_range_that_the_panel_states() {
    let (frames, theme) = (cpu(), Theme::default());
    let chart = user_and_system(&frames, &theme).options(PanelOptions {
        min: Some(0.0),
        max: Some(50.0),
        ..PanelOptions::default()
    });
    // The widest text from 0 to 50 percent is `50%`, of 3 cells.
    assert_eq!(values_of(&chart), [" 5%", "12%"]);
}

#[test]
fn a_chart_with_no_known_range_takes_the_widest_text_of_its_format() {
    let (frames, theme) = (cpu(), Theme::default());
    // The columns declare no limit, and the panel states none. The widest
    // text of a share is `100%`, of 4 cells.
    let chart = panel("cpu", &frames, &theme);
    assert_eq!(values_of(&chart), [" 12%", "  5%"]);
    let frames = network();
    // The widest text of a rate in the short form is `999.9Mi/s`, of 9 cells.
    let chart = panel("network", &frames, &theme).options(short());
    assert_eq!(values_of(&chart), ["  1.5Mi/s", "   30Ki/s"]);
}

#[test]
fn a_known_top_with_no_known_bottom_gives_no_range() {
    let mut field = rising("apps", "bytes", 9.9 * GI);
    field.config.max = Some(16.0 * GI);
    let (frames, theme) = (frame(vec![field]), Theme::default());
    // The bottom can lie below 0, so the chart takes the widest text of the
    // format, `999.9Gi`, of 7 cells.
    let chart = panel("ram", &frames, &theme).options(short());
    assert_eq!(values_of(&chart), ["  9.9Gi"]);
    // A stacked chart starts at 0.
    let chart = panel("ram", &frames, &theme)
        .options(short())
        .stack_series(true);
    assert_eq!(values_of(&chart), [" 9.9Gi"]);
}

#[test]
fn a_value_wider_than_its_plan_shows_the_missing_symbol() {
    let (frames, theme) = (
        frame(vec![rising("cpu", "percent", 1234.0)]),
        Theme::default(),
    );
    let chart = panel("cpu", &frames, &theme).options(share_0_to_100());
    assert_eq!(values_of(&chart), [format!("   {MISSING}")]);
}

#[test]
fn the_percentile_does_not_change_the_planned_width_of_a_value() {
    let (frames, theme) = (frame(vec![memory_of("apps", 9.9)]), Theme::default());
    // The percentile moves the top of the axis. The values still lie between
    // the limits that the column declares.
    let chart = panel("ram", &frames, &theme)
        .options(short())
        .max_percentile(Some(90.0));
    assert_eq!(values_of(&chart), [" 9.9Gi"]);
}

#[test]
fn a_diverging_chart_plans_its_values_from_the_end_of_each_side() {
    let theme = Theme::default();
    let declared = |field: Field, max: f64| {
        let mut field = field;
        field.config.max = Some(max);
        field
    };
    // The data source testdata declares 100 as the largest value of each
    // column. The widest text from 0 to 100 bytes each second is `100/s`.
    let frames = frame(vec![
        declared(below(rising("out", "bytes/s", 16.0)), 100.0),
        declared(rising("in", "bytes/s", 43.0), 100.0),
    ]);
    let chart = panel("network", &frames, &theme).options(short());
    assert_eq!(values_of(&chart), [" 43/s", " 16/s"]);
    // A stated max is the end of both sides. The widest text from 0 to 1
    // gibibyte each second is `99.9Mi/s`, of 8 cells.
    let frames = network();
    let chart = panel("network", &frames, &theme).options(PanelOptions {
        max: Some(GI),
        ..short()
    });
    assert_eq!(values_of(&chart), [" 1.5Mi/s", "  30Ki/s"]);
    // A side whose series declare no end gives no range.
    let frames = frame(vec![
        below(rising("out", "bytes/s", 30.0 * 1024.0)),
        declared(rising("in", "bytes/s", 1.5 * MI), 100.0 * MI),
    ]);
    let chart = panel("network", &frames, &theme).options(short());
    assert_eq!(values_of(&chart), ["  1.5Mi/s", "   30Ki/s"]);
}

/// Returns the field with a hole in its newest column.
fn with_a_hole_at_the_end(name: &str, newest: f64) -> Field {
    let values = (0..=SPAN / 1000)
        .map(|i| (i < SPAN / 1000).then_some(newest))
        .collect();
    let mut field = Field::f64(name, values);
    field.config.unit = Some("percent".into());
    field
}

/// The panel writes `loading…` and no legend before the first answer, because
/// the names and the declared limits arrive with the answer. The first legend
/// then takes the form that each later answer keeps: a value with a hole in
/// its newest column, a small value, and the largest value.
#[test]
fn the_first_legend_of_a_panel_takes_the_form_that_each_later_answer_keeps() {
    let theme = theme_with(TitlePadding::Corners);
    let loading = TimeSeriesPanel::new("user+system", PanelData::Loading, &theme)
        .window(window())
        .stack_series(true)
        .options(share_0_to_100())
        .legend(ChartLegend::Border);
    assert_eq!(mark_cells(&render(&loading, 37, 8)), Vec::<u16>::new());
    let answers = [
        shares(3.0, 4.0),
        frame(vec![
            shorter(with_a_hole_at_the_end("user", 7.0), &["usr", "u"]),
            shorter(rising("system", "percent", 2.0), &["sys", "s"]),
        ]),
        shares(100.0, 0.0),
    ];
    let mut borders = Vec::new();
    for frames in &answers {
        let chart = user_and_system(frames, &theme).options(share_0_to_100());
        let buf = render(&chart, 37, 8);
        assert_eq!(mark_cells(&buf), [19, 27], "{}", row(&buf, 0));
        borders.push(row(&buf, 0));
    }
    assert_eq!(
        borders,
        [
            border("─╮user+system╭", 3, "╮■s   3% ■u   4%╭─"),
            border("─╮user+system╭", 3, "╮■s   2% ■u   7%╭─"),
            border("─╮user+system╭", 3, "╮■s 100% ■u   0%╭─"),
        ]
    );
}

/// Returns a chart of the frames with the legend in the border and the
/// whole numbers of `legend_decimals = 0`. The chart writes a count of bytes
/// in the short form.
fn whole<'a>(frames: &'a [Frame], theme: &'a Theme) -> TimeSeriesPanel<'a> {
    panel("network", frames, theme)
        .options(short())
        .legend(ChartLegend::Border)
        .legend_decimals(Some(0))
}

/// A value of the legend writes a whole number of at most three digits with
/// the letter of its scale. The rounded number never reaches 1000: the value
/// then takes the next letter. ADR 0173 in `docs/contributor/adr` records the
/// rule. Each text takes the 7 cells of `999Ki/s`.
#[test]
fn a_legend_with_whole_numbers_writes_at_most_three_digits_for_each_value() {
    let theme = Theme::default();
    let ki = 1024.0;
    let cases = [
        (0.0, "0/s"),
        (0.4, "0/s"),
        (9.2 * ki, "9Ki/s"),
        (99.6 * ki, "100Ki/s"),
        (999.4 * ki, "999Ki/s"),
        (999.6 * ki, "1Mi/s"),
        (1000.0 * ki, "1Mi/s"),
        (1023.9 * ki, "1Mi/s"),
        (1.5 * MI, "2Mi/s"),
        (920.0 * ki, "920Ki/s"),
    ];
    for (newest, want) in cases {
        let frames = frame(vec![rising("in", "bytes/s", newest)]);
        let chart = whole(&frames, &theme);
        assert_eq!(values_of(&chart), [format!("{want:>7}")], "{newest}");
    }
}

/// The field writes bits in the SI scale with the same rule.
#[test]
fn a_legend_with_whole_numbers_writes_at_most_three_digits_for_bits_in_the_si_scale() {
    let theme = Theme::default();
    let options = PanelOptions {
        scale: Some(Scale::Si),
        bits: Some(true),
        short: Some(true),
        ..PanelOptions::default()
    };
    // The values are in bytes per second, and the panel writes bits.
    let cases = [
        (0.0, "0b/s"),
        (124.9, "999b/s"),
        (125.0, "1Kb/s"),
        (1234.0, "10Kb/s"),
        (12_500_000.0, "100Mb/s"),
    ];
    for (newest, want) in cases {
        let frames = frame(vec![rising("in", "bytes/s", newest)]);
        let chart = whole(&frames, &theme).options(options);
        assert_eq!(values_of(&chart), [format!("{want:>7}")], "{newest}");
    }
}

/// A panel that states no field keeps the form of its format: one decimal
/// place for a number below 100, and the width of `999.9Mi/s`.
#[test]
fn a_legend_with_no_field_legend_decimals_keeps_the_form_of_the_format() {
    let (frames, theme) = (network(), Theme::default());
    let chart = panel("network", &frames, &theme)
        .options(short())
        .legend(ChartLegend::Border);
    assert_eq!(values_of(&chart), ["  1.5Mi/s", "   30Ki/s"]);
    let chart = chart.legend_decimals(Some(0));
    assert_eq!(values_of(&chart), ["  2Mi/s", " 30Ki/s"]);
}

/// The field changes the legend alone. The labels of the axis, the rows of
/// the plot, and the end of the axis that follows a percentile keep their
/// form (ADR 0167). Only the top border differs.
#[test]
fn the_field_legend_decimals_changes_the_legend_and_no_other_row() {
    let (frames, theme) = (network(), Theme::default());
    let chart = |whole: bool| {
        let chart = panel("network", &frames, &theme)
            .options(short())
            .max_percentile(Some(90.0))
            .legend(ChartLegend::Border);
        let chart = if whole {
            chart.legend_decimals(Some(0))
        } else {
            chart
        };
        render(&chart, 60, 12)
    };
    let (plain, whole) = (chart(false), chart(true));
    assert_ne!(row(&plain, 0), row(&whole, 0));
    assert!(row(&whole, 0).ends_with("■in   2Mi/s ■out  30Ki/s╮"));
    for y in 1..12 {
        assert_eq!(row(&plain, y), row(&whole, y), "The row {y}.");
    }
}

/// The planned width of a value follows the new form: `999Ki/s` takes 7 cells,
/// and `999.9Mi/s` takes 9 cells. The border therefore shows the values from a
/// panel of 40 cells, and no longer from a panel of 44 cells.
#[test]
fn the_top_border_of_network_with_whole_numbers_takes_each_form_at_its_width() {
    let (frames, theme) = (
        network_with_short_names(),
        theme_with(TitlePadding::Corners),
    );
    let chart = |width| row(&render(&whole(&frames, &theme), width, 12), 0);
    let title = "─╮network╭";
    let full = "╮■in   2Mi/s ■out  30Ki/s╭─";
    let triangles = "╮■▼   2Mi/s ■▲  30Ki/s╭─";
    assert_eq!(chart(40), border(title, 1, full));
    assert_eq!(chart(39), border(title, 3, triangles));
    assert_eq!(chart(37), border(title, 1, triangles));
    assert_eq!(chart(36), border(title, 13, "╮■in ■out╭─"));
}

/// The total of a chart takes the same form as the values of its legend, so
/// that the two widths agree.
#[test]
fn the_total_of_a_chart_takes_the_form_of_the_legend_decimals() {
    let (frames, theme) = (network(), Theme::default());
    let chart = whole(&frames, &theme);
    let total = chart.legend_total().expect("The chart holds a total.");
    assert_eq!(total.sum, "  2Mi/s");
}
