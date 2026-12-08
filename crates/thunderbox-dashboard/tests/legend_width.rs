//! Tests of the planned width of each value of a legend and of a strip header.
//!
//! The legend stands in the top border of a panel. Each test runs from the
//! TOML text to the screen.
//!
//! A value takes the width of the widest text of its range, or of its format,
//! and not the width of its text now. A legend and a header therefore keep
//! one form at each answer. These tests draw one dashboard over several
//! answers whose values write texts of different widths. Each test drives a
//! whole [`DashboardRuntime`] and draws through [`DashboardView`]. ADR 0166 in
//! `docs/contributor/adr` states the rules.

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

/// One gibibyte.
const GI: f64 = 1024.0 * 1024.0 * 1024.0;

/// A data source of fixed values, one for each query.
///
/// - `user` and `system` return a share of the processor, in percent. Their
///   columns declare no limit.
/// - `apps` returns a count of bytes. Its column declares the smallest value
///   0 and the largest value 16 gibibytes, as the data source sysinfo does for
///   the memory.
///
/// Each answer holds 60 points over the whole window of the request.
struct Values {
    user: f64,
    system: f64,
    apps: f64,
}

#[async_trait]
impl DataSource for Values {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("values", "Values")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let (value, config) = match req.query.expr.as_str() {
            "user" | "system" => (
                if req.query.expr == "user" {
                    self.user
                } else {
                    self.system
                },
                FieldConfig {
                    unit: Some("percent".into()),
                    ..FieldConfig::default()
                },
            ),
            "apps" => (
                self.apps,
                FieldConfig {
                    unit: Some("bytes".into()),
                    min: Some(0.0),
                    max: Some(16.0 * GI),
                    ..FieldConfig::default()
                },
            ),
            _ => return Ok(Vec::new()),
        };
        let field = Field::f64(req.query.expr.clone(), vec![Some(value); 60]).with_config(config);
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
/// milliseconds after the Unix epoch.
const MOMENT: i64 = 1_764_500_000_000;

/// The text of a dashboard of one stacked chart of a share from 0 to 100
/// percent, with the legend in its top border. The targets state the shorter
/// names of the built-in dashboard.
fn cpu() -> String {
    format!(
        r#"
title = "cpu"
[time]
from = "{from}"
to = "{MOMENT}"
[source.values]
kind = "values"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
legend = "border"
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
source = "values"
expr = "user"
legend = ["user", "usr", "u"]
[[panel.target]]
source = "values"
expr = "system"
legend = ["system", "sys", "s"]
"#,
        from = MOMENT - 120_000
    )
}

/// The text of a dashboard of one strip panel of one chart `ram`. The chart
/// shows the target `apps` in the short form of a count of bytes. The time labels
/// stand in the line, so the label column holds the 4 cells of `16Gi`.
fn ram() -> String {
    format!(
        r#"
title = "ram"
[time]
from = "{from}"
to = "{MOMENT}"
[source.values]
kind = "values"

[[panel]]
title = "memory"
kind = "strip"
short = true
time_labels = "in the line"
grid = {{ x = 0, y = 0, w = 24, h = 12 }}
[[panel.target]]
name = "apps"
source = "values"
expr = "apps"
legend = "apps"
[[panel.chart]]
title = "ram"
targets = ["apps"]
unit = "bytes"
"#,
        from = MOMENT - 120_000
    )
}

/// Runs the dashboard over the data source, and draws it on `width` by 12
/// cells. The view takes the padding `corners`. The function returns the text
/// of each row.
async fn rows_of(toml: &str, source: Values, width: u16) -> Vec<String> {
    let dashboard = Dashboard::from_toml(toml).expect("The test dashboard must be correct.");
    let sources = Registry::new().with("values", Arc::new(source));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, width, 12);
    let mut buf = Buffer::empty(area);
    let theme = Theme {
        title_padding: TitlePadding::Corners,
        ..Theme::default()
    };
    DashboardView::new()
        .with_theme(theme)
        .render(&dashboard, &runtime.snapshot(), area, &mut buf);
    (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect()
}

/// A panel of 33 cells holds the level `sys` and `usr` with the values. The
/// file states the range from 0 to 100 percent, so each value takes the 4
/// cells of `100%`. Before this rule, a short value let the level `system`
/// and `user` fit, and a long value did not.
#[tokio::test]
async fn a_legend_in_the_border_keeps_its_form_for_each_answer_of_the_data_source() {
    for (system, user) in [(5.0, 12.0), (88.0, 12.0), (100.0, 0.0), (0.0, 0.0)] {
        let source = Values {
            user,
            system,
            apps: 0.0,
        };
        let rows = rows_of(&cpu(), source, 33).await;
        assert_eq!(
            rows[0],
            format!(
                "╭─╮cpu╭───╮■sys {:>4} ■usr {:>4}╭─╮",
                format!("{system:.0}%"),
                format!("{user:.0}%")
            ),
            "{}",
            rows.join("\n")
        );
    }
}

/// Returns the text of the header of the chart `ram`: the text between the
/// line of the value axis and the right border, with no space at its end.
fn header(rows: &[String]) -> String {
    rows.iter()
        .filter_map(|row| row.split('│').nth(2))
        .find(|part| part.starts_with("ram"))
        .unwrap_or_else(|| panic!("The panel draws no header of ram. {rows:#?}"))
        .trim_end()
        .to_string()
}

/// The column of `apps` declares the range from 0 to 16 gibibytes, so the
/// value takes the 6 cells of `15.9Gi`. A panel of 60 cells holds the full
/// form, with the value at its right end. A panel of 22 cells gives the header
/// 15 cells. The full form needs 16 cells, so the header holds the name alone
/// at each answer. Before this rule, `512Mi` let the full form fit.
#[tokio::test]
async fn a_strip_header_keeps_its_form_for_each_answer_of_the_data_source() {
    for gibibytes in [0.5, 9.9, 10.5, 15.9, 1.0] {
        let source = || Values {
            user: 0.0,
            system: 0.0,
            apps: gibibytes * GI,
        };
        let text = thunderbox_widgets::NumberFormat {
            unit: Some("bytes"),
            short: true,
            ..thunderbox_widgets::NumberFormat::default()
        }
        .text(gibibytes * GI);
        let wide = rows_of(&ram(), source(), 60).await;
        assert_eq!(header(&wide), format!("ram ■apps {text:>6}"), "{wide:#?}");
        let narrow = rows_of(&ram(), source(), 22).await;
        assert_eq!(header(&narrow), "ram ■apps", "{narrow:#?}");
    }
}
