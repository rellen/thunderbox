//! Tests for the way of the field `reduce` from a panel to its data source.
//! They also follow the number from the data source to the screen.
//!
//! The data source of these tests answers a request with the peaks of its
//! samples, as the data source sysinfo does. It gives the number of all of its
//! samples beside them. ADR 0223 in `docs/contributor/adr` records the rule.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use thunderbox_core::{Dashboard, Field, Frame, QueryRequest, Reduce, Result};
use thunderbox_dashboard::{DashboardRuntime, DashboardView};
use thunderbox_source::{DataSource, Registry, SourceDescriptor};

mod common;

use common::settle;

/// The step that each query stated, by the text of the query.
type Asked = Arc<Mutex<BTreeMap<String, Option<Reduce>>>>;

/// A data source that returns two peaks of 90, and the number 12 for a request
/// that states a step.
struct Peaks(Asked);

#[async_trait]
impl DataSource for Peaks {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("peaks", "Peaks")
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        self.0
            .lock()
            .expect("No test holds this lock twice.")
            .insert(req.query.expr.clone(), req.reduce);
        let column = Field {
            reduced: req.reduce.map(|step| (step, 12.0)),
            ..Field::f64(req.query.expr, vec![Some(90.0), Some(90.0)])
        };
        let time = Field::time("time", vec![req.to - 1_000, req.to]);
        Ok(vec![Frame::new(vec![time, column])])
    }
}

/// Runs one panel of a kind, and returns the step of its query and the text of
/// the screen. `fields` holds more lines of the panel.
async fn run(kind: &str, fields: &str) -> (Option<Reduce>, String) {
    let text = format!(
        "title = \"t\"\n[source.s]\nkind = \"test\"\n[[panel]]\ntitle = \"p\"\n\
         kind = \"{kind}\"\n{fields}\ngrid = {{ x = 0, y = 0, w = 24, h = 10 }}\n\
         [[panel.target]]\nsource = \"s\"\nexpr = \"up\"\n"
    );
    let dashboard = Dashboard::from_toml(&text).expect("The test dashboard must be correct.");
    let asked = Asked::default();
    let sources = Registry::new().with("s", Arc::new(Peaks(asked.clone())));
    let runtime = DashboardRuntime::new(
        dashboard.clone(),
        sources,
        tokio::runtime::Handle::current(),
    )
    .expect("The runtime must start.");
    settle(&runtime).await;
    let area = Rect::new(0, 0, 40, 4);
    let mut buf = Buffer::empty(area);
    DashboardView::new().render(&dashboard, &runtime.snapshot(), area, &mut buf);
    let screen = (0..area.height)
        .map(|y| (0..area.width).map(|x| buf[(x, y)].symbol()).collect())
        .collect::<Vec<String>>()
        .join("\n");
    let step = asked.lock().expect("No test holds this lock twice.")["up"];
    (step, screen)
}

#[tokio::test]
async fn a_panel_of_one_number_states_its_step_and_draws_the_number_of_the_data_source() {
    for kind in ["stat", "gauge", "bargauge"] {
        for (fields, step) in [
            ("reduce = \"min\"", Reduce::Min),
            ("reduce = \"count\"", Reduce::Count),
            ("", Reduce::Last),
        ] {
            let (asked, screen) = run(kind, &format!("max = 100.0\n{fields}")).await;
            assert_eq!(asked, Some(step), "{kind} {fields}");
            assert!(screen.contains("12"), "{kind} {fields}\n{screen}");
            assert!(!screen.contains("90"), "{kind} {fields}\n{screen}");
        }
    }
}

#[tokio::test]
async fn a_panel_that_reduces_no_column_states_no_step() {
    for kind in ["timeseries", "table", "top"] {
        let (asked, screen) = run(kind, "").await;
        assert_eq!(asked, None, "{kind}\n{screen}");
    }
}
