//! An example of a program that shows its own data with a data source of its
//! own.
//!
//! The module `greenhouse` holds the data source. This file holds the program:
//! a dashboard, a registry that gives the data source a name, and a short
//! loop. The example `full_embed` holds a complete loop. That loop binds each
//! group of keys and the mouse, and it draws a frame only when the screen can
//! change.
//!
//! The guide `docs/user/how-to/write-a-data-source-of-your-own.md` shows the
//! whole module `greenhouse` and some lines of this file. A test compares the
//! guide with both files. ADR 0240 in `docs/contributor/adr` records the rule.
//!
//! Run the example with this command:
//!
//!     cargo run -p thunderbox-dashboard --example own_source

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Size};
use ratatui::widgets::{Block, Paragraph};
use thunderbox_core::Dashboard;
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::Registry;

mod greenhouse;

use greenhouse::Greenhouse;

const DASHBOARD: &str = r#"
title = "greenhouse"
refresh = "10s"

[time]
from = "now-24h"
to = "now"

[source.greenhouse]
kind = "greenhouse"

[[panel]]
title = "temperature"
kind = "timeseries"
legend = "border"
grid = { x = 0, y = 0, w = 16, h = 8 }
[[panel.target]]
source = "greenhouse"
expr = "temperature"

[[panel]]
title = "humidity now"
kind = "stat"
grid = { x = 16, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "greenhouse"
expr = "humidity"
"#;

fn main() -> Result<(), Box<dyn Error>> {
    // The program makes the async runtime, and thunderbox runs its queries on it.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let dashboard = Dashboard::from_toml(DASHBOARD)?;
    let sources = Registry::new().with("greenhouse", Arc::new(Greenhouse));
    let mut dash = DashboardRuntime::new(dashboard, sources, runtime.handle().clone())?;

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut dash);
    ratatui::restore();
    result
}

/// Draws the dashboard until a person presses the key `q`.
fn run(terminal: &mut DefaultTerminal, dash: &mut DashboardRuntime) -> Result<(), Box<dyn Error>> {
    let view = DashboardView::new();
    loop {
        let snapshot = dash.snapshot();
        let mut panel_area = Size::new(0, 0);

        terminal.draw(|frame| {
            let [top, middle] =
                Layout::vertical([Constraint::Length(3), Constraint::Min(10)]).areas(frame.area());

            let text = Paragraph::new("My program owns this border and this text.")
                .block(Block::bordered().title("my program"));
            frame.render_widget(text, top);

            // thunderbox draws the dashboard inside the area that the program gives it.
            view.render(dash.dashboard(), &snapshot, middle, frame.buffer_mut());
            panel_area = middle.as_size();
        })?;

        // The program reports the area of the panels, and it drives the refresh.
        dash.set_panel_area(panel_area);
        dash.tick();

        if event::poll(Duration::from_millis(100))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && key.code == KeyCode::Char('q')
        {
            return Ok(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use std::future::{Future, poll_fn};
    use std::path::Path;
    use std::pin::pin;
    use std::task::Poll;
    use std::time::Instant;
    use thunderbox_core::{Frame, Query, QueryRequest, Reduce, RelativeTime, TimeRange, Timestamp};
    use thunderbox_dashboard::PanelState;
    use thunderbox_source::DataSource;

    /// The guide that shows the code of this example.
    const GUIDE: &str = "docs/user/how-to/write-a-data-source-of-your-own.md";

    /// The width of one day, in milliseconds.
    const DAY_MS: i64 = 86_400_000;

    /// A moment that is no whole minute.
    const NOW: Timestamp = 1_700_000_012_345;

    /// Returns the lines without the spaces that start each of them.
    fn without_indent(lines: &[&str]) -> Vec<String> {
        let indent = lines
            .iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.len() - line.trim_start().len())
            .min()
            .unwrap_or(0);
        lines
            .iter()
            .map(|line| line.get(indent..).unwrap_or("").to_string())
            .collect()
    }

    /// Returns the lines of each fence of a page that holds Rust code.
    fn rust_blocks(page: &str) -> Vec<Vec<String>> {
        let mut blocks = Vec::new();
        let mut lines = page.lines();
        while let Some(line) = lines.next() {
            if line.trim() == "```rust" {
                let block: Vec<&str> = lines
                    .by_ref()
                    .take_while(|line| line.trim() != "```")
                    .collect();
                blocks.push(without_indent(&block));
            }
        }
        blocks
    }

    #[test]
    fn the_code_of_the_guide_is_the_code_of_the_example() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(GUIDE);
        let page = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("The test must be able to read the file {GUIDE}: {e}."));
        let blocks = rust_blocks(&page);
        assert_eq!(
            blocks.len(),
            4,
            "{GUIDE} must hold four blocks of Rust code: the data source, the module, the \
             registry, and the dashboard."
        );

        assert_eq!(
            blocks[0].join("\n"),
            include_str!("greenhouse.rs").trim_end(),
            "The first block of {GUIDE} must be the whole file greenhouse.rs of the example."
        );

        let (program, _) = include_str!("main.rs")
            .split_once("#[cfg(test)]")
            .expect("The file main.rs must hold its tests after the program.");
        let program: Vec<&str> = program.lines().collect();
        for block in &blocks[1..] {
            assert!(
                program
                    .windows(block.len())
                    .any(|lines| without_indent(lines) == *block),
                "The file main.rs of the example must hold these lines of {GUIDE}:\n{}",
                block.join("\n")
            );
        }
    }

    fn request(expr: &str, span: i64, now: Timestamp, limit: u32) -> QueryRequest {
        let range = TimeRange {
            from: RelativeTime::Offset(-span),
            to: RelativeTime::Now,
        };
        let query = Query {
            source: "greenhouse".into(),
            expr: expr.into(),
        };
        QueryRequest::new(query, &range, now, limit)
    }

    async fn ask(req: QueryRequest) -> Vec<Frame> {
        Greenhouse
            .query(req)
            .await
            .expect("The data source must answer the query.")
    }

    #[tokio::test]
    async fn an_unknown_query_gives_an_error_that_names_the_known_queries() {
        let error = Greenhouse
            .query(request("pressure", DAY_MS, NOW, 100))
            .await
            .expect_err("The data source must not answer an unknown query.")
            .to_string();
        for name in ["pressure", "temperature", "humidity"] {
            assert!(error.contains(name), "{error:?} must name {name}.");
        }
    }

    #[tokio::test]
    async fn an_answer_keeps_the_point_limit_and_the_window() {
        for span in [60_000, 599_999, 3_600_000, DAY_MS, 1_234_567_890] {
            for limit in [1, 2, 3, 7, 60, 148, 1441] {
                for now in [1_700_000_000_000, NOW, 1_700_000_039_999] {
                    let req = request("humidity", span, now, limit);
                    let (from, step) = (req.from, req.step_ms);
                    let case = format!("window {span}, limit {limit}, end {now}");
                    let frames = ask(req).await;
                    assert_eq!(frames.len(), 2, "Each sensor gives one frame: {case}");
                    for frame in frames {
                        let (times, _) = frame
                            .time_series()
                            .expect("A chart must be able to draw the frame.");
                        assert!(!times.is_empty(), "The answer holds no point: {case}");
                        assert!(
                            times.len() <= limit as usize,
                            "The answer holds {} points: {case}",
                            times.len()
                        );
                        assert!(
                            times.windows(2).all(|pair| pair[0] < pair[1]),
                            "The times must rise: {case}"
                        );
                        // A point stands at the start of its step, and the
                        // start of the window can cut the first step.
                        assert!(
                            times.iter().all(|at| *at > from - step - 1 && *at <= now),
                            "Each time must belong to the window: {case}"
                        );
                        // The newest sample is less than one minute old.
                        assert!(
                            times.iter().any(|at| *at > now - 60_000 - step - 1),
                            "The newest point must stay: {case}"
                        );
                    }
                }
            }
        }
    }

    #[tokio::test]
    async fn a_short_answer_keeps_the_largest_sample_and_the_number_of_every_sample() {
        for step in [Reduce::Max, Reduce::Min, Reduce::Mean, Reduce::Last] {
            let mut every = request("temperature", DAY_MS, NOW, 5_000);
            every.reduce = Some(step);
            let mut short = request("temperature", DAY_MS, NOW, 10);
            short.reduce = Some(step);
            let (every, short) = (ask(every).await, ask(short).await);
            assert_eq!((every.len(), short.len()), (2, 2));
            for (every, short) in every.iter().zip(&short) {
                let (every, short) = (&every.fields[1], &short.fields[1]);
                assert_eq!(every.len(), 1440, "One sample stands at each minute.");
                assert_eq!(
                    short.reduced, every.reduced,
                    "The number of a stat panel must not depend on the point limit."
                );
                assert!(short.reduced.is_some(), "The request asks for a number.");
                assert_eq!(
                    short.values.as_f64().map(|v| Reduce::Max.apply(v)),
                    every.values.as_f64().map(|v| Reduce::Max.apply(v)),
                    "The points must hold the peak."
                );
            }
        }
    }

    #[tokio::test]
    async fn each_column_of_an_answer_has_a_name_of_its_own() {
        let frames = ask(request("humidity", DAY_MS, NOW, 100)).await;
        let names: Vec<_> = frames
            .iter()
            .flat_map(|frame| &frame.fields)
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(names, ["north time", "north", "south time", "south"]);
    }

    #[tokio::test]
    async fn each_sensor_gives_one_series_with_a_name_a_label_and_a_unit() {
        for (expr, unit) in [("temperature", "celsius"), ("humidity", "percent")] {
            let frames = ask(request(expr, DAY_MS, NOW, 100)).await;
            let series: Vec<_> = frames.iter().flat_map(Frame::numeric_fields).collect();
            let names: Vec<_> = series.iter().map(|field| field.display_name()).collect();
            assert_eq!(names, ["north", "south"]);
            for field in series {
                assert_eq!(field.labels.get("sensor"), Some(&field.name));
                assert_eq!(field.config.unit.as_deref(), Some(unit));
            }
        }
    }

    /// The async runtime of this test has one thread for work that blocks, and
    /// that thread is busy. A query that gives its read to that thread cannot
    /// end at its first poll. A query that reads on the thread of the async
    /// runtime ends there.
    #[test]
    fn a_query_does_not_read_on_the_thread_of_the_async_runtime() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .max_blocking_threads(1)
            .build()
            .expect("The test must be able to make an async runtime.");
        runtime.block_on(async {
            let (release, wait) = std::sync::mpsc::channel::<()>();
            let busy = tokio::task::spawn_blocking(move || wait.recv());
            let mut query = pin!(Greenhouse.query(request("humidity", DAY_MS, NOW, 100)));
            let waits = poll_fn(|cx| Poll::Ready(query.as_mut().poll(cx).is_pending())).await;
            assert!(
                waits,
                "The query must not read on the thread that polls it."
            );

            drop(release);
            assert!(busy.await.is_ok(), "The busy thread must end.");
            assert!(query.await.is_ok(), "The query must then answer.");
        });
    }

    /// Runs a dashboard until each panel has an answer, and returns the text
    /// of the screen.
    fn screen(dashboard: &str) -> String {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("The test must be able to make an async runtime.");
        let dashboard = Dashboard::from_toml(dashboard).expect("The dashboard must load.");
        let sources = Registry::new().with("greenhouse", Arc::new(Greenhouse));
        let mut dash = DashboardRuntime::new(dashboard, sources, runtime.handle().clone())
            .expect("The dashboard must start.");

        // The guide states that the whole error of the chart fits this width.
        let area = Rect::new(0, 0, 134, 16);
        let end = Instant::now() + Duration::from_secs(20);
        while dash
            .snapshot()
            .panels
            .iter()
            .any(|panel| matches!(panel, PanelState::Loading))
        {
            assert!(Instant::now() < end, "Each panel must get an answer.");
            dash.set_panel_area(area.as_size());
            dash.tick();
            std::thread::sleep(Duration::from_millis(10));
        }

        let mut buffer = Buffer::empty(area);
        DashboardView::new().render(dash.dashboard(), &dash.snapshot(), area, &mut buffer);
        buffer.content().iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn the_dashboard_shows_each_sensor_with_the_unit_of_the_data_source() {
        let screen = screen(DASHBOARD);
        for text in ["north", "south", "°C", "%"] {
            assert!(screen.contains(text), "The screen must show {text:?}.");
        }
        assert!(!screen.contains("returned an error"), "{screen}");
    }

    #[test]
    fn an_unknown_query_changes_its_own_panel_alone() {
        let screen = screen(&DASHBOARD.replace("expr = \"temperature\"", "expr = \"pressure\""));
        assert!(
            screen.contains(
                "The data source returned an error. The query \"pressure\" is not temperature \
                 or humidity."
            ),
            "{screen}"
        );
        assert!(screen.contains('%'), "The stat panel must keep its data.");
    }
}
