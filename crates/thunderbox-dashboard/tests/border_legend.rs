//! Tests for the legend in the top border of a time series panel, from the
//! TOML text to the screen.
//!
//! A panel that states `legend = "border"` writes a mark, the name, and the
//! newest value of each series in its top border. These tests drive a whole
//! [`DashboardRuntime`] and draw the panel through [`DashboardView`]. ADR 0159
//! in `docs/contributor/adr` states the rules.

use std::sync::Arc;

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, FieldConfig, Frame, QueryRequest, Result, TitlePadding};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};
use thunderbox_widgets::Theme;

mod common;

use common::settle;

/// A data source of fixed values. The query `user` returns 12, the query
/// `system` returns 5, the query `rx` returns 1.5 MiB/s, and the query `tx`
/// returns 30 KiB/s. Each answer holds 60 points over the whole window of the
/// request.
struct Fixed;

#[async_trait]
impl DataSource for Fixed {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("fixed", "Fixed")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let value = match req.query.expr.as_str() {
            "user" => 12.0,
            "system" => 5.0,
            "rx" => 1.5 * 1024.0 * 1024.0,
            "tx" => 30.0 * 1024.0,
            _ => return Ok(Vec::new()),
        };
        let field =
            Field::f64(req.query.expr.clone(), vec![Some(value); 60]).with_config(FieldConfig {
                unit: Some(if value > 100.0 { "bytes/s" } else { "percent" }.into()),
                ..FieldConfig::default()
            });
        Ok(vec![Frame::new(vec![
            Field::time(
                "time",
                (0..60)
                    .map(|i| req.from + (req.to - req.from) * i / 59)
                    .collect(),
            ),
            field,
        ])])
    }
}

/// The end of the fixed window of each dashboard of these tests, in
/// milliseconds after the Unix epoch. A fixed window puts each point in the
/// same column on each run.
const MOMENT: i64 = 1_764_500_000_000;

/// Returns the table `[time]` of a fixed window of 2 minutes that ends at
/// [`MOMENT`].
fn fixed_window() -> String {
    format!(
        "[time]\nfrom = \"{}\"\nto = \"{MOMENT}\"\n",
        MOMENT - 120_000
    )
}

/// Returns the text of a dashboard of one stacked chart of two targets:
/// `user`, then `system`. The panel holds the stated lines.
fn cpu(panel_lines: &str) -> String {
    format!(
        r#"
title = "cpu"
{window}
[source.fixed]
kind = "fixed"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
{panel_lines}
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "fixed"
expr = "user"
legend = "user"
[[panel.target]]
source = "fixed"
expr = "system"
legend = "system"
"#,
        window = fixed_window()
    )
}

/// Returns the text of a dashboard of one diverging chart. The file lists the
/// target below the zero line first.
fn network(panel_lines: &str) -> String {
    format!(
        r#"
title = "network"
{window}
[source.fixed]
kind = "fixed"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
{panel_lines}
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "fixed"
expr = "tx"
legend = "out"
below = true
[[panel.target]]
source = "fixed"
expr = "rx"
legend = "in"
"#,
        window = fixed_window()
    )
}

/// Runs the dashboard, draws it on 60 by 20 cells through a view of the
/// theme, and returns the buffer.
async fn screen_with(toml: &str, theme: Theme) -> Buffer {
    screen_at(toml, theme, 60).await
}

/// Runs the dashboard, draws it on `width` by 20 cells through a view of the
/// theme, and returns the buffer.
async fn screen_at(toml: &str, theme: Theme, width: u16) -> Buffer {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("fixed", Arc::new(Fixed));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, width, 20);
    let mut buf = Buffer::empty(area);
    DashboardView::new()
        .with_theme(theme)
        .render(&dashboard, &runtime.snapshot(), area, &mut buf);
    buf
}

/// Runs the dashboard and draws it through a view of the default theme.
async fn screen(toml: &str) -> Buffer {
    screen_with(toml, Theme::default()).await
}

/// Returns the text of one row of the screen.
fn row(buf: &Buffer, y: u16) -> String {
    (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
}

/// Returns the text of the screen.
fn text(buf: &Buffer) -> String {
    (0..buf.area.height)
        .map(|y| row(buf, y))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn a_file_that_states_legend_border_draws_the_legend_in_the_top_border() {
    let buf = screen(&cpu("legend = \"border\"")).await;
    assert_eq!(
        row(&buf, 0),
        format!("╭cpu{}■system   5% ■user  12%╮", "─".repeat(32)),
        "{}",
        text(&buf)
    );
}

#[tokio::test]
async fn the_legend_in_the_border_takes_the_title_padding_of_the_view() {
    let theme = Theme {
        title_padding: TitlePadding::Corners,
        ..Theme::default()
    };
    let buf = screen_with(&cpu("legend = \"border\""), theme).await;
    assert_eq!(
        row(&buf, 0),
        format!("╭─╮cpu╭{}╮■system   5% ■user  12%╭─╮", "─".repeat(26)),
        "{}",
        text(&buf)
    );
}

#[tokio::test]
async fn a_diverging_chart_of_a_file_names_the_series_above_the_zero_line_first() {
    let buf = screen(&network("legend = \"border\"")).await;
    assert_eq!(
        row(&buf, 0),
        format!("╭network{}■in   1.5Mi/s ■out    30Ki/s╮", "─".repeat(23)),
        "{}",
        text(&buf)
    );
}

#[tokio::test]
async fn a_file_that_states_legend_none_shows_no_legend() {
    let buf = screen(&cpu("legend = \"none\"")).await;
    let screen = text(&buf);
    assert!(
        !screen.contains("user") && !screen.contains("system"),
        "{screen}"
    );
}

#[tokio::test]
async fn a_file_that_states_legend_box_draws_the_screen_of_a_file_with_no_legend() {
    assert_eq!(
        screen(&cpu("legend = \"box\"")).await,
        screen(&cpu("")).await
    );
}

/// The screen of the panel at commit `26f0004`, before the field `legend`
/// existed. The legend of ratatui stands in its box at the top right of the
/// plot. A panel that states no legend draws exactly this screen.
const SCREEN_OF_TODAY: &str = "\
╭cpu───────────────────────────────────────────────────────╮
│   100%│                                          ┌──────┐│
│       │                                          │system││
│       │                                          │user  ││
│       │                                          └──────┘│
│       │                                                  │
│       │                                                  │
│       │                                                  │
│       │                                                  │
│    50%│                                                  │
│       │                                                  │
│       │                                                  │
│       │                                                  │
│       │                                                  │
│       │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇│
│       │⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇│
│     0%│⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⣿⡇│
│       └──────────────────────────────────────────────────│
│10:51:20                    10:52:20              10:53:20│
╰──────────────────────────────────────────────────────────╯";

#[tokio::test]
async fn a_file_that_states_no_legend_draws_the_screen_of_today() {
    let buf = screen(&cpu("")).await;
    assert_eq!(text(&buf), SCREEN_OF_TODAY);
}

/// Returns the text of a dashboard, with the shorter names of the built-in
/// dashboard in the field `legend` of each target.
fn with_short_names(text: &str) -> String {
    text.replace("legend = \"user\"", "legend = [\"user\", \"usr\", \"u\"]")
        .replace(
            "legend = \"system\"",
            "legend = [\"system\", \"sys\", \"s\"]",
        )
        .replace("legend = \"in\"", "legend = [\"in\", \"▼\"]")
        .replace("legend = \"out\"", "legend = [\"out\", \"▲\"]")
}

#[tokio::test]
async fn a_file_that_states_shorter_legend_names_draws_each_level_in_a_narrower_border() {
    let theme = Theme {
        title_padding: TitlePadding::Corners,
        ..Theme::default()
    };
    let toml = with_short_names(&cpu("legend = \"border\""));
    // The file states the range from 0 to 100 percent, so each value takes
    // the 4 cells of `100%` (ADR 0166 in docs/contributor/adr).
    for (width, line, legend) in [
        (60, 26, "■system   5% ■user  12%"),
        (34, 4, "■sys   5% ■usr  12%"),
        (30, 4, "■s   5% ■u  12%"),
        (26, 2, "■system ■user"),
        (22, 2, "■sys ■usr"),
        (20, 4, "■s ■u"),
    ] {
        let buf = screen_at(&toml, theme.clone(), width).await;
        assert_eq!(
            row(&buf, 0),
            format!("╭─╮cpu╭{}╮{legend}╭─╮", "─".repeat(line)),
            "{width}\n{}",
            text(&buf)
        );
    }
}

#[tokio::test]
async fn a_file_that_states_the_triangles_draws_them_after_the_names_in_and_out() {
    let toml = with_short_names(&network("legend = \"border\""));
    // A rate states no range, so each value takes the 9 cells of
    // `999.9Mi/s`, the widest text of the format.
    for (width, line, legend) in [
        (60, 23, "■in   1.5Mi/s ■out    30Ki/s"),
        (36, 2, "■▼   1.5Mi/s ■▲    30Ki/s"),
        (20, 3, "■in ■out"),
        (16, 2, "■▼ ■▲"),
    ] {
        let buf = screen_at(&toml, Theme::default(), width).await;
        assert_eq!(
            row(&buf, 0),
            format!("╭network{}{legend}╮", "─".repeat(line)),
            "{width}\n{}",
            text(&buf)
        );
    }
}
