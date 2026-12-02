//! A data source that makes test data. A developer can build a panel with this
//! data source, and needs no other backend.
//!
//! This data source has two properties.
//!
//! - The data does not change between two runs. A test that compares a picture
//!   of a panel therefore gives the same result each time.
//! - Each value depends only on its own time. A value never depends on its
//!   position in the result. One moment in time therefore gives one value, for
//!   every number of points that a caller asks for. A person who makes a panel
//!   wider sees the same shape at a higher resolution. The shape does not
//!   change. The time of a point lies on a grid of time that does not move with
//!   the window. The same moment therefore keeps its value when the window
//!   moves.
//!
//! The second property matters for a test. A caller reduces the number of
//! points to the width of the panel. A test of that step needs a signal that
//! does not change when the number of points changes.
//!
//! The query `processes` returns a list of invented processes, and not a
//! signal over time. The list has the shape of the list of the sysinfo data
//! source. A top panel can therefore draw it, and the picture then shows
//! nothing of the machine that draws it. The values of the list depend only on
//! the end of the window, so the list keeps both properties above.
//!
//! `docs/contributor/architecture.md` states that this data source comes before
//! any data source that reads real values.

use async_trait::async_trait;
use thunderbox_core::{
    Error, Field, FieldConfig, Frame, QueryRequest, Result, SourceDecl, TimeGrid, Timestamp, Values,
};
use thunderbox_source::{DataSource, SourceDescriptor};

/// The type name that a dashboard writes in the `kind` field.
pub const KIND: &str = "testdata";

/// The signals that this data source can make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A signal that moves slowly between 0 and 100.
    RandomWalk,
    /// A smooth wave. This signal shows the resolution of a marker clearly.
    Sine,
    /// A straight rise from 0 to 100 in each period of 60 seconds. The value
    /// falls to 0 at the end of each period.
    Ramp,
    /// A signal that moves slowly, and that has holes in the data. This signal
    /// tests how a panel shows a hole.
    Gappy,
    /// The temperature of each core, in degrees Celsius. The signal moves
    /// slowly between 35 and 95. It has the label `core` and the unit
    /// `celsius`, as the query `temperature.cores` of the sysinfo data source
    /// has.
    Temperature,
    /// The load of each core, in percent. The signal moves slowly between 0
    /// and 100. It has the label `core` and the unit `percent`, as the query
    /// `cpu.cores` of the sysinfo data source has.
    CpuCores,
    /// The share of the processor that user code takes, in percent. The
    /// signal moves slowly between 5 and 65. A stacked chart draws it below
    /// the share of system code (ADR 0141 in `docs/contributor/adr`).
    CpuUser,
    /// The share of the processor that system code takes, in percent. The
    /// signal moves slowly between 2 and 27, so the sum of the two shares
    /// stays between 7 and 92. The signal does not follow the share of user
    /// code.
    CpuSystem,
}

impl Shape {
    /// Reads the name of a signal.
    ///
    /// # Errors
    ///
    /// This function returns an error if the name is not in the list above.
    fn parse(expr: &str) -> Result<Self> {
        match expr.trim() {
            "random_walk" => Ok(Self::RandomWalk),
            "sine" => Ok(Self::Sine),
            "ramp" => Ok(Self::Ramp),
            "gappy" => Ok(Self::Gappy),
            "temperature.cores" => Ok(Self::Temperature),
            "cpu.cores" => Ok(Self::CpuCores),
            "cpu.user" => Ok(Self::CpuUser),
            "cpu.system" => Ok(Self::CpuSystem),
            other => Err(Error::Query(format!(
                "The data source testdata knows no query {other:?}. The known queries are \
                 random_walk, sine, ramp, gappy, cpu.cores, cpu.user, cpu.system, \
                 temperature.cores, and {PROCESSES}."
            ))),
        }
    }
}

/// The largest number of points that one query returns.
///
/// The request carries a number of points that a caller chooses, and that
/// number can be as large as a `u32` holds. This limit is far above the width
/// of any terminal.
const MAX_POINTS: usize = 100_000;

/// The time of one period of the signal `ramp`, in milliseconds.
const RAMP_PERIOD_MS: i64 = 60_000;

/// The text of the query that returns a list of invented processes.
const PROCESSES: &str = "processes";

/// The invented processes of the query `processes`.
///
/// Each row holds four values:
///
/// - the name of the process;
/// - the name of the user who owns the process, an invented name that fits the
///   cells of the column `user` in a narrow panel;
/// - the largest share of the processor that the process reaches;
/// - the memory that the process holds on average, in millions of bytes.
///
/// A share of 100 is one whole core, as the sysinfo data source reports it. The
/// process `compiler` therefore reaches almost two cores.
const PROCESS_TABLE: [(&str, &str, f64, f64); 12] = [
    ("init", "root", 2.0, 12.0),
    ("shell", "guest", 4.0, 6.0),
    ("editor", "build", 25.0, 180.0),
    ("compiler", "build", 190.0, 900.0),
    ("browser", "guest", 60.0, 2100.0),
    ("database", "daemon", 45.0, 1400.0),
    ("server", "web", 35.0, 350.0),
    ("indexer", "daemon", 80.0, 260.0),
    ("backup", "root", 30.0, 120.0),
    ("logger", "daemon", 6.0, 40.0),
    ("player", "guest", 15.0, 210.0),
    ("terminal", "guest", 8.0, 90.0),
];

/// Mixes the bits of a number. This function is the splitmix64 algorithm.
///
/// The function is small, and it gives the same result for the same input. It
/// is not a source of secure random numbers. A test signal does not need one.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Returns a number that is 0 or more and less than 1.
///
/// The result depends only on the seed, the series, and the cell.
fn unit(seed: u64, series: usize, cell: i64) -> f64 {
    let h = mix(seed ^ ((series as u64) << 32) ^ cell as u64);
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Returns a smooth signal at one moment in time.
///
/// The function mixes the bits of the two grid points that enclose `t_ms`. It
/// then blends the two results with a smooth curve. The grid follows absolute
/// time. The grid does not follow the position of the value in the result. The
/// curve is therefore the same for every number of points.
fn value_noise(seed: u64, series: usize, t_ms: i64, grid_ms: i64) -> f64 {
    let cell = t_ms.div_euclid(grid_ms);
    let frac = t_ms.rem_euclid(grid_ms) as f64 / grid_ms as f64;
    let (a, b) = (unit(seed, series, cell), unit(seed, series, cell + 1));
    let s = frac * frac * (3.0 - 2.0 * frac);
    a + (b - a) * s
}

/// Returns a slow signal that is 0 or more and 1 or less.
///
/// The function adds three copies of the smooth signal. Each copy uses a
/// smaller grid and a smaller amplitude than the copy before it. The sum moves
/// like a walk, but it stays smooth at every resolution.
fn drift(seed: u64, series: usize, t_ms: i64) -> f64 {
    const OCTAVES: [(i64, f64); 3] = [(20_000, 0.6), (7_000, 0.3), (2_500, 0.1)];
    OCTAVES
        .iter()
        .map(|(grid, amp)| value_noise(seed, series, t_ms, *grid) * amp)
        .sum::<f64>()
        .clamp(0.0, 1.0)
}

/// Returns the value of an option as a whole number that is 0 or more.
///
/// # Errors
///
/// This function returns an error if the value is not such a number.
fn count(key: &str, value: &toml::Value) -> Result<i64> {
    value.as_integer().filter(|n| *n >= 0).ok_or_else(|| {
        Error::Dashboard(format!(
            "the {key} of a testdata source must be a whole number that is 0 or more"
        ))
    })
}

/// A data source that makes test data.
#[derive(Debug, Clone)]
pub struct TestData {
    seed: u64,
    /// The number of series that each query returns.
    series: usize,
}

impl Default for TestData {
    fn default() -> Self {
        Self {
            seed: 0x0BAD_CAFE,
            series: 1,
        }
    }
}

impl TestData {
    /// Returns a data source that uses the default seed and one series.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the seed and returns the data source.
    ///
    /// Two data sources that have a different seed make a different signal.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Sets the number of series and returns the data source.
    ///
    /// The method raises a value of 0 to 1.
    pub fn with_series(mut self, series: usize) -> Self {
        self.series = series.max(1);
        self
    }

    /// Returns a data source from the declaration in a dashboard.
    ///
    /// The function reads these options. It returns an error for any other
    /// option.
    ///
    /// - `seed`, which holds a whole number that is 0 or more;
    /// - `series`, which holds the number of series that a query returns.
    ///
    /// # Errors
    ///
    /// This function returns an error in each of these conditions:
    ///
    /// - the declaration holds an option that is not in the list above;
    /// - a value is not a whole number that is 0 or more.
    pub fn from_declaration(declaration: &SourceDecl) -> Result<Self> {
        let mut source = Self::new();
        for (key, value) in &declaration.options {
            match key.as_str() {
                "seed" => source = source.with_seed(count(key, value)? as u64),
                "series" => source = source.with_series(count(key, value)? as usize),
                other => {
                    return Err(Error::Dashboard(format!(
                        "a testdata source has no option {other:?}; it takes \
                         seed and series"
                    )));
                }
            }
        }
        Ok(source)
    }

    /// Returns the times of the points.
    ///
    /// The result holds at most [`MAX_POINTS`] times. A caller that asks for
    /// more gets that number, so that a request cannot use all the memory.
    ///
    /// The times lie on a [`TimeGrid`] that does not move with the window. The
    /// width of a step is the width of the window divided by the count of
    /// points. The last point stands on the first moment of the step that holds
    /// the end of the window. Each earlier point stands on the first moment of
    /// the step before it. The same moment therefore keeps its time. The window
    /// can move. The first time is never before the start of the window.
    ///
    /// A request has no grid in three cases: its window is not wider than 0,
    /// its width does not fit in the type of the time, or a step is shorter
    /// than one millisecond. The times then lie at an even distance apart,
    /// from the start of the window.
    fn timestamps(req: &QueryRequest) -> Vec<Timestamp> {
        let n = (req.max_data_points.max(1) as usize).min(MAX_POINTS);
        let grid = req
            .to
            .checked_sub(req.from)
            .and_then(|width| TimeGrid::exact(width, n as u32));
        if let Some(grid) = grid {
            let last = grid.step_of(req.to);
            let first = last.saturating_sub(n as i64 - 1);
            return (first..=last).map(|k| grid.start_of_step(k)).collect();
        }
        let span = i128::from(req.span_ms());
        let from = i128::from(req.from);
        (0..n)
            .map(|i| {
                // The product of a wide span and an index does not fit in an
                // `i64`, so the sum uses a wider number. The result lies
                // between `from` and `from + span`. The clamp guards the case
                // of a range in the wrong order, which gives a span of 1.
                let at = from + span * i as i128 / n as i128;
                at.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
            })
            .collect()
    }

    /// Returns the list of invented processes at one moment.
    ///
    /// The frame holds one row for each process, and the five columns of the
    /// list of the sysinfo data source: `pid` as an identifier, `name` and
    /// `user` as text with the weights 3 and 1, `cpu` as a share, and `MemB` in bytes, in the short
    /// form. The rows come in the
    /// order of the number of each process, as the rows of that list do.
    ///
    /// Each value depends only on the seed and on `at`. The share of each
    /// process moves slowly, so the order of a top panel changes over a few
    /// seconds and not on every refresh.
    fn processes(&self, at: Timestamp) -> Frame {
        let count = PROCESS_TABLE.len();
        let mut pids = Vec::with_capacity(count);
        let mut users = Vec::with_capacity(count);
        let mut names = Vec::with_capacity(count);
        let mut cpu = Vec::with_capacity(count);
        let mut memory = Vec::with_capacity(count);
        for (index, (name, user, peak, megabytes)) in PROCESS_TABLE.iter().enumerate() {
            pids.push(Some((1 + 211 * index) as f64));
            users.push(Some((*user).to_string()));
            names.push(Some((*name).to_string()));
            cpu.push(Some(peak * drift(self.seed, index, at)));
            // The memory reads a series of its own, so its value does not
            // follow the share of the processor.
            let swing = 0.8 + 0.4 * drift(self.seed, count + index, at);
            memory.push(Some(megabytes * 1_000_000.0 * swing));
        }
        let text = |name: &str, values: Vec<Option<String>>| Field {
            name: name.into(),
            values: Values::Str(values),
            ..Default::default()
        };
        let cpu = Field::f64("cpu", cpu).with_config(FieldConfig {
            unit: Some("percent".into()),
            min: Some(0.0),
            width: Some(4),
            ..Default::default()
        });
        // The column holds bytes in the short form, as the list of the sysinfo
        // data source does.
        let memory = Field::f64("MemB", memory).with_config(FieldConfig {
            unit: Some("bytes".into()),
            short: Some(true),
            min: Some(0.0),
            width: Some(5),
            ..Default::default()
        });
        let identifier = Field::f64("pid", pids).with_config(FieldConfig {
            identifier: true,
            width: Some(6),
            ..Default::default()
        });
        // The columns `name` and `user` have no width. They share the free room
        // with the weights 3 and 1, as in the list of the sysinfo data source.
        let name = text("name", names).with_config(FieldConfig {
            flex: Some(3),
            ..Default::default()
        });
        let user = text("user", users).with_config(FieldConfig {
            flex: Some(1),
            ..Default::default()
        });
        Frame::named(PROCESSES, vec![identifier, name, user, cpu, memory])
    }

    /// Returns the value at one moment in time.
    ///
    /// The result depends only on `t_ms`. It never depends on the position of
    /// the value in the result, and it never depends on the window. The method
    /// returns `None` at a hole in the data.
    fn value_at(&self, shape: Shape, series: usize, t_ms: i64) -> Option<f64> {
        // The hole lasts ten seconds in each minute. The hole follows absolute
        // time. It therefore stays in place when a person moves or scales the
        // time range.
        if matches!(shape, Shape::Gappy) && t_ms.div_euclid(10_000).rem_euclid(6) == 3 {
            return None;
        }
        let v = match shape {
            Shape::RandomWalk | Shape::Gappy | Shape::CpuCores => {
                100.0 * drift(self.seed, series, t_ms)
            }
            Shape::Sine => {
                // The period is a number of seconds. The wave therefore keeps
                // its frequency for every number of points. Each series starts
                // at a different point in the wave, so that a person can tell
                // the series apart.
                let phase = series as f64 * 0.7;
                let secs = t_ms as f64 / 1000.0;
                50.0 + 45.0 * (secs * std::f64::consts::TAU / 30.0 + phase).sin()
            }
            Shape::Temperature => {
                // The series number moves by 10 000, so that a core does not
                // follow the signal `random_walk` of the same number.
                35.0 + 60.0 * drift(self.seed, 10_000 + series, t_ms)
            }
            // The series numbers move by 20 000 and by 30 000, so that no
            // share follows another signal of the same series.
            Shape::CpuUser => 5.0 + 60.0 * drift(self.seed, 20_000 + series, t_ms),
            Shape::CpuSystem => 2.0 + 25.0 * drift(self.seed, 30_000 + series, t_ms),
            Shape::Ramp => {
                // The rise follows absolute time, and not the window. Each
                // period starts at 0 and reaches 100 at its end. The value
                // then falls to 0 and the next period starts.
                let into = t_ms.rem_euclid(RAMP_PERIOD_MS);
                100.0 * into as f64 / RAMP_PERIOD_MS as f64
            }
        };
        Some(v)
    }
}

#[async_trait]
impl DataSource for TestData {
    fn descriptor(&self) -> SourceDescriptor {
        // This data source returns exactly the number of points that the
        // caller asks for. The caller therefore does not reduce them again.
        SourceDescriptor::new("testdata", "Test data").downsampling()
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        if req.query.expr.trim() == PROCESSES {
            // The list describes one moment, and the end of the window is that
            // moment. A window in the past therefore shows the list of that
            // moment.
            return Ok(vec![self.processes(req.to)]);
        }
        let shape = Shape::parse(&req.query.expr)?;
        let stamps = Self::timestamps(&req);

        let mut fields = vec![Field::time("time", stamps.clone())];
        for s in 0..self.series {
            let values: Vec<Option<f64>> =
                stamps.iter().map(|t| self.value_at(shape, s, *t)).collect();
            // The load and the temperature of a core have the label and the
            // unit of the sysinfo data source. Every other signal has the
            // label `series`.
            let (label, unit) = match shape {
                Shape::Temperature => ("core", "celsius"),
                Shape::CpuCores => ("core", "percent"),
                _ => ("series", "percent"),
            };
            fields.push(
                Field::f64(req.query.expr.clone(), values)
                    .with_label(label, s.to_string())
                    .with_config(FieldConfig {
                        unit: Some(unit.into()),
                        min: Some(0.0),
                        max: Some(100.0),
                        ..Default::default()
                    }),
            );
        }
        Ok(vec![Frame::named(req.query.expr.clone(), fields)])
    }

    async fn label_values(&self, _query: &str) -> Result<Vec<String>> {
        Ok((0..self.series).map(|s| s.to_string()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_core::{Query, RelativeTime, TimeRange};

    fn req(expr: &str, points: u32) -> QueryRequest {
        QueryRequest::new(
            Query {
                source: "t".into(),
                expr: expr.into(),
            },
            &TimeRange {
                from: RelativeTime::Offset(-60_000),
                to: RelativeTime::Now,
            },
            1_000_000,
            points,
        )
    }

    fn run(src: &TestData, expr: &str, points: u32) -> Result<Vec<Frame>> {
        block_on(src.query(req(expr, points)))
    }

    #[test]
    fn query_returns_the_number_of_points_that_the_caller_asks_for() {
        let src = TestData::new();
        let frames = run(&src, "random_walk", 37).unwrap();
        assert_eq!(frames[0].len(), 37);
        assert!(src.descriptor().downsamples);
    }

    #[test]
    fn query_returns_the_same_data_for_the_same_seed() {
        let a = run(&TestData::new(), "random_walk", 20).unwrap();
        let b = run(&TestData::new(), "random_walk", 20).unwrap();
        assert_eq!(a, b, "A test that compares a picture depends on this.");
    }

    #[test]
    fn query_returns_different_data_for_a_different_seed() {
        let a = run(&TestData::new().with_seed(1), "random_walk", 20).unwrap();
        let b = run(&TestData::new().with_seed(2), "random_walk", 20).unwrap();
        assert_ne!(a, b);
    }

    #[test]
    fn random_walk_stays_between_zero_and_one_hundred() {
        let frames = run(&TestData::new(), "random_walk", 500).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        for v in numeric[0].values.as_f64().unwrap().iter().flatten() {
            assert!(
                (0.0..=100.0).contains(v),
                "The value is outside the range. {v}"
            );
        }
    }

    /// The property the old index-based generator silently violated.
    #[test]
    fn query_returns_the_same_value_for_one_moment_at_any_resolution() {
        let src = TestData::new();
        for expr in ["random_walk", "sine", "ramp", "gappy"] {
            let coarse = run(&src, expr, 20).unwrap();
            let fine = run(&src, expr, 40).unwrap();
            let (ct, cv) = coarse[0].time_series().unwrap();
            let (ft, fv) = fine[0].time_series().unwrap();
            let (cv, fv) = (
                cv[0].values.as_f64().unwrap(),
                fv[0].values.as_f64().unwrap(),
            );

            let mut compared = 0;
            for (i, t) in ct.iter().enumerate() {
                let Some(j) = ft.iter().position(|u| u == t) else {
                    continue;
                };
                assert_eq!(
                    cv[i], fv[j],
                    "{expr}: the value changed at time {t} when the number of points changed."
                );
                compared += 1;
            }
            assert!(compared > 1, "{expr}: the test compared no value.");
        }
    }

    #[test]
    fn sine_keeps_its_period_in_seconds() {
        let src = TestData::new();
        // The wave has a period of 30 seconds, and the window is 60 seconds
        // wide. The wave therefore crosses the middle value twice on the way
        // up. That count holds for every number of points.
        let peaks = |pts: u32| {
            let f = run(&src, "sine", pts).unwrap();
            let (_, num) = f[0].time_series().unwrap();
            let v: Vec<f64> = num[0]
                .values
                .as_f64()
                .unwrap()
                .iter()
                .flatten()
                .copied()
                .collect();
            v.windows(2).filter(|w| w[0] < 50.0 && w[1] >= 50.0).count()
        };
        assert_eq!(
            peaks(60),
            peaks(240),
            "The period must not depend on the number of points."
        );
    }

    #[test]
    fn the_temperature_of_the_cores_has_the_label_and_the_unit_of_a_core() {
        let src = TestData::new().with_series(3);
        let frames = run(&src, "temperature.cores", 50).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3, "One series for each core.");
        for (core, field) in numeric.iter().enumerate() {
            assert_eq!(field.config.unit.as_deref(), Some("celsius"));
            assert_eq!(
                field.labels.get("core").map(String::as_str),
                Some(core.to_string().as_str()),
                "The label must be core, with the number of the core."
            );
            for v in field.values.as_f64().unwrap().iter().flatten() {
                assert!(
                    (35.0..=95.0).contains(v),
                    "A temperature must stay between 35 and 95. {v}"
                );
            }
        }
    }

    #[test]
    fn the_load_of_the_cores_has_the_label_and_the_unit_of_a_core() {
        let src = TestData::new().with_series(3);
        let frames = run(&src, "cpu.cores", 50).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3, "One series for each core.");
        for (core, field) in numeric.iter().enumerate() {
            assert_eq!(field.config.unit.as_deref(), Some("percent"));
            assert_eq!(
                field.labels.get("core").map(String::as_str),
                Some(core.to_string().as_str()),
                "The label must be core, with the number of the core."
            );
            assert!(
                !field.labels.contains_key("series"),
                "The load of a core carries no label series."
            );
            for v in field.values.as_f64().unwrap().iter().flatten() {
                assert!(
                    (0.0..=100.0).contains(v),
                    "A load must stay between 0 and 100. {v}"
                );
            }
        }
    }

    #[test]
    fn the_load_of_the_cores_has_the_same_core_labels_as_the_temperature() {
        let src = TestData::new().with_series(4);
        let labels = |expr: &str| -> Vec<Option<String>> {
            let frames = run(&src, expr, 10).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            numeric
                .iter()
                .map(|f| f.labels.get("core").cloned())
                .collect()
        };
        assert_eq!(
            labels("cpu.cores"),
            labels("temperature.cores"),
            "A grid joins the two queries by the label core."
        );
    }

    #[test]
    fn the_load_of_a_core_is_not_the_temperature_of_that_core() {
        let src = TestData::new();
        let values = |expr: &str| -> Vec<Option<f64>> {
            let frames = run(&src, expr, 30).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            numeric[0].values.as_f64().unwrap().to_vec()
        };
        assert_ne!(values("cpu.cores"), values("temperature.cores"));
    }

    #[test]
    fn the_temperature_of_a_core_moves_slowly() {
        let src = TestData::new();
        let frames = run(&src, "temperature.cores", 60).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        let v: Vec<f64> = numeric[0]
            .values
            .as_f64()
            .unwrap()
            .iter()
            .flatten()
            .copied()
            .collect();
        let step = v
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(step < 5.0, "Two points one second apart differ by {step}.");
    }

    #[test]
    fn gappy_returns_holes_and_values() {
        let frames = run(&TestData::new(), "gappy", 100).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        let values = numeric[0].values.as_f64().unwrap();
        assert!(
            values.iter().any(Option::is_none),
            "The result must hold at least one hole."
        );
        assert!(
            values.iter().any(Option::is_some),
            "The result must hold at least one value."
        );
    }

    #[test]
    fn query_gives_each_series_a_different_name() {
        let frames = run(&TestData::new().with_series(3), "sine", 20).unwrap();
        let (_, numeric) = frames[0].time_series().unwrap();
        assert_eq!(numeric.len(), 3);
        let names: Vec<String> = numeric.iter().map(|f| f.display_name()).collect();
        assert_eq!(names.len(), 3);
        assert_ne!(
            names[0], names[1],
            "A legend needs a different name for each series."
        );
    }

    #[test]
    fn query_returns_times_inside_the_range_and_in_order() {
        let r = req("ramp", 50);
        let frames = block_on(TestData::new().query(r.clone())).unwrap();
        let (stamps, _) = frames[0].time_series().unwrap();
        assert!(stamps.iter().all(|t| *t >= r.from && *t <= r.to));
        assert!(
            stamps.windows(2).all(|w| w[0] < w[1]),
            "The times must rise."
        );
    }

    /// Returns a request whose fields hold the numbers that a test names.
    fn request_at(expr: &str, from: i64, to: i64, points: u32) -> QueryRequest {
        QueryRequest {
            query: Query {
                source: "t".into(),
                expr: expr.into(),
            },
            from,
            to,
            now: i64::MAX,
            step_ms: i64::MAX,
            max_data_points: points,
        }
    }

    /// Returns the times and the values of each series that one query gives
    /// for the window from `from` to `to`.
    fn answer(src: &TestData, expr: &str, from: i64, to: i64, points: u32) -> Vec<Vec<Point>> {
        let frames = block_on(src.query(request_at(expr, from, to, points))).unwrap();
        let (stamps, numeric) = frames[0].time_series().unwrap();
        numeric
            .iter()
            .map(|field| {
                let values = field.values.as_f64().unwrap();
                stamps.iter().copied().zip(values.iter().copied()).collect()
            })
            .collect()
    }

    /// One point of an answer: a time and a value that can be a hole.
    type Point = (Timestamp, Option<f64>);

    const SIGNALS: [&str; 8] = [
        "random_walk",
        "sine",
        "ramp",
        "gappy",
        "cpu.cores",
        "temperature.cores",
        "cpu.user",
        "cpu.system",
    ];

    #[test]
    fn each_time_of_an_answer_is_the_first_moment_of_a_step_of_the_grid() {
        let src = TestData::new().with_series(2);
        let grid = TimeGrid::exact(60_000, 50).unwrap();
        // The windows move by one step, by a part of a step, and by a step and
        // a part of a step.
        for (k, shift) in [1_200, 444, 1_644].into_iter().enumerate() {
            for window in 0..100 {
                let from = 1_700_000_000_000 + window * shift + k as i64;
                let answer = answer(&src, "sine", from, from + 60_000, 50);
                assert_eq!(answer[0].len(), 50, "The caller gets 50 points.");
                for (at, _) in &answer[0] {
                    assert_eq!(
                        grid.start_of_step(grid.step_of(*at)),
                        *at,
                        "The time {at} is not the first moment of a step."
                    );
                    assert!(*at >= from && *at <= from + 60_000, "{at} {from}");
                }
                assert!(answer[0].windows(2).all(|w| w[0].0 < w[1].0));
            }
        }
    }

    #[test]
    fn a_time_that_two_answers_share_holds_the_same_value_in_both() {
        let src = TestData::new().with_series(2);
        for expr in SIGNALS {
            for shift in [1_200, 444] {
                let mut compared = 0;
                for window in 0..100 {
                    let from = 1_700_000_000_000 + window * shift;
                    let older = answer(&src, expr, from, from + 60_000, 50);
                    let newer = answer(&src, expr, from + shift, from + shift + 60_000, 50);
                    for (a, b) in older.iter().zip(&newer) {
                        for point in a {
                            if let Some(other) = b.iter().find(|p| p.0 == point.0) {
                                assert_eq!(point, other, "{expr}: the value changed.");
                                compared += 1;
                            }
                        }
                    }
                }
                assert!(compared > 4_000, "{expr}: the test compared {compared}.");
            }
        }
    }

    #[test]
    fn a_value_does_not_depend_on_its_position_in_the_answer() {
        let src = TestData::new();
        for expr in SIGNALS {
            let wide = answer(&src, expr, 1_700_000_000_000, 1_700_000_060_000, 50);
            // The same window shifted by 25 steps puts each shared time at
            // another position.
            let shifted = answer(&src, expr, 1_700_000_030_000, 1_700_000_090_000, 50);
            let mut compared = 0;
            for (position, point) in wide[0].iter().enumerate() {
                if let Some(other) = shifted[0].iter().position(|p| p.0 == point.0) {
                    assert_ne!(position, other, "The test needs another position.");
                    assert_eq!(point.1, shifted[0][other].1, "{expr} at {}", point.0);
                    compared += 1;
                }
            }
            assert!(compared > 10, "{expr}: the test compared {compared}.");
        }
    }

    #[test]
    fn ramp_rises_from_0_to_100_in_each_period_of_60_seconds() {
        let src = TestData::new();
        // The window of 60 seconds ends on a border of a period. The last
        // point stands on that border, and the 59 points before it rise.
        let first = answer(&src, "ramp", 120_000, 180_000, 60);
        let values: Vec<f64> = first[0].iter().map(|p| p.1.unwrap()).collect();
        assert!(values[..59].windows(2).all(|w| w[0] < w[1]), "{values:?}");
        assert!(values[58] > 95.0 && values[58] < 100.0, "{values:?}");
        assert_eq!(values[59], 0.0, "A period starts at 0.");
    }

    #[test]
    fn timestamps_does_not_panic_for_the_widest_range() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MAX, 1_000));
        assert_eq!(stamps.len(), 1_000);
        assert_eq!(stamps[0], i64::MIN);
        assert!(
            stamps.windows(2).all(|w| w[0] < w[1]),
            "The times must rise."
        );
        assert!(stamps[999] < i64::MAX);
    }

    #[test]
    fn timestamps_does_not_panic_for_a_range_at_one_limit_of_the_number() {
        let at_top = TestData::timestamps(&request_at("ramp", i64::MAX - 10, i64::MAX, 7));
        assert!(at_top.iter().all(|t| *t >= i64::MAX - 10));
        let at_bottom = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MIN + 10, 7));
        assert!(at_bottom.iter().all(|t| *t <= i64::MIN + 10));
    }

    #[test]
    fn timestamps_does_not_panic_for_a_range_in_the_wrong_order() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MAX, i64::MIN, 5));
        assert_eq!(stamps.len(), 5);
        assert!(stamps.iter().all(|t| *t == i64::MAX));
    }

    #[test]
    fn timestamps_returns_no_more_than_the_largest_number_of_points() {
        let stamps = TestData::timestamps(&request_at("ramp", i64::MIN, i64::MAX, u32::MAX));
        assert_eq!(stamps.len(), MAX_POINTS);
    }

    #[test]
    fn query_does_not_panic_for_a_range_at_the_limits_of_the_number() {
        for expr in ["random_walk", "sine", "ramp", "gappy", PROCESSES] {
            for (from, to) in [
                (i64::MIN, i64::MAX),
                (i64::MAX, i64::MIN),
                (i64::MIN, i64::MIN),
                (i64::MAX, i64::MAX),
            ] {
                let frames = block_on(TestData::new().query(request_at(expr, from, to, 50)))
                    .expect("The query must answer.");
                assert_eq!(frames.len(), 1);
            }
        }
    }

    #[test]
    fn a_ramp_over_the_widest_range_stays_between_0_and_100() {
        let frames =
            block_on(TestData::new().query(request_at("ramp", i64::MIN, i64::MAX, 50))).unwrap();
        let field = frames[0].numeric_fields().next().expect("A column.");
        let (low, high) = field.numeric_bounds().expect("The column holds numbers.");
        assert!(low >= 0.0 && high <= 100.0, "The bounds are {low} {high}.");
    }

    #[test]
    fn query_returns_an_error_for_an_unknown_signal() {
        let err = run(&TestData::new(), "nonsense", 10)
            .unwrap_err()
            .to_string();
        assert!(err.contains("nonsense"), "The message is wrong. {err}");
        assert!(
            err.contains("random_walk"),
            "The message must list the correct names. {err}"
        );
        assert!(
            err.contains("processes"),
            "The message must list the query of the processes. {err}"
        );
        assert!(
            err.contains("cpu.cores"),
            "The message must list the query of the cores. {err}"
        );
        assert!(
            err.contains("cpu.user") && err.contains("cpu.system"),
            "The message must list the two shares of the processor. {err}"
        );
    }

    #[test]
    fn the_share_of_user_code_and_the_share_of_system_code_add_to_no_more_than_92() {
        let src = TestData::new();
        let from = 1_764_500_000_000;
        let user = answer(&src, "cpu.user", from, from + 600_000, 600);
        let system = answer(&src, "cpu.system", from, from + 600_000, 600);
        assert_eq!((user.len(), system.len()), (1, 1), "One series each.");
        let (mut low_user, mut high_user) = (f64::MAX, f64::MIN);
        let (mut low_system, mut high_system) = (f64::MAX, f64::MIN);
        for ((at, user), (system_at, system)) in user[0].iter().zip(&system[0]) {
            assert_eq!(at, system_at, "The two shares hold the same moments.");
            let (user, system) = (user.unwrap(), system.unwrap());
            assert!((5.0..=65.0).contains(&user), "{user}");
            assert!((2.0..=27.0).contains(&system), "{system}");
            assert!(user + system <= 92.0, "The sum stays inside 0 to 100.");
            (low_user, high_user) = (low_user.min(user), high_user.max(user));
            (low_system, high_system) = (low_system.min(system), high_system.max(system));
        }
        assert!(
            high_user - low_user > 20.0,
            "The share of user code moves. {low_user} to {high_user}"
        );
        assert!(
            high_system - low_system > 8.0,
            "The share of system code moves. {low_system} to {high_system}"
        );
    }

    #[test]
    fn the_shares_of_the_processor_carry_the_unit_percent_and_the_range_0_to_100() {
        let src = TestData::new().with_series(2);
        for expr in ["cpu.user", "cpu.system"] {
            let frames = run(&src, expr, 50).unwrap();
            let (_, numeric) = frames[0].time_series().unwrap();
            assert_eq!(numeric.len(), 2, "One series for each count of series.");
            for (series, field) in numeric.iter().enumerate() {
                assert_eq!(field.name, expr);
                assert_eq!(field.config.unit.as_deref(), Some("percent"));
                assert_eq!(
                    (field.config.min, field.config.max),
                    (Some(0.0), Some(100.0))
                );
                assert_eq!(
                    field.labels.get("series").map(String::as_str),
                    Some(series.to_string().as_str())
                );
            }
        }
    }

    #[test]
    fn the_share_of_system_code_does_not_follow_the_share_of_user_code() {
        let src = TestData::new();
        let from = 1_764_500_000_000;
        let user = answer(&src, "cpu.user", from, from + 300_000, 300);
        let system = answer(&src, "cpu.system", from, from + 300_000, 300);
        // Each share as a part of its own range, from 0 to 1.
        let apart = user[0]
            .iter()
            .zip(&system[0])
            .map(|((_, u), (_, s))| ((u.unwrap() - 5.0) / 60.0 - (s.unwrap() - 2.0) / 25.0).abs())
            .fold(0.0, f64::max);
        assert!(apart > 0.2, "The two shares take two shapes. {apart}");
    }

    /// Returns the list of invented processes for a window that ends at `at`.
    fn processes_at(src: &TestData, at: Timestamp) -> Frame {
        processes_for(src, at, at)
    }

    /// Returns the list of invented processes for a window that ends at `at`,
    /// asked at the present moment `now`.
    fn processes_for(src: &TestData, at: Timestamp, now: Timestamp) -> Frame {
        let request = QueryRequest::new(
            Query {
                source: "t".into(),
                expr: "processes".into(),
            },
            &TimeRange {
                from: RelativeTime::Absolute(at - 60_000),
                to: RelativeTime::Absolute(at),
            },
            now,
            10,
        );
        let mut frames = block_on(src.query(request)).expect("The query must answer.");
        assert_eq!(frames.len(), 1, "The list of processes is one frame.");
        frames.remove(0)
    }

    /// Returns the names of the processes, from the largest share of the
    /// processor to the smallest.
    fn busiest_first(frame: &Frame) -> Vec<String> {
        let Values::Str(names) = &frame.fields[1].values else {
            panic!("The second column must hold the names.");
        };
        let cpu = frame.fields[3].values.as_f64().expect("cpu holds numbers.");
        let mut rows: Vec<(f64, String)> = cpu
            .iter()
            .zip(names)
            .map(|(c, n)| (c.unwrap_or(0.0), n.clone().unwrap_or_default()))
            .collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        rows.into_iter().map(|(_, n)| n).collect()
    }

    /// The list has the shape of the list of the sysinfo data source. A
    /// dashboard can then read either data source, and the scene of the program
    /// reads this one.
    #[test]
    fn processes_returns_the_columns_of_the_sysinfo_list() {
        let frame = processes_at(&TestData::new(), 1_000_000);
        let names: Vec<&str> = frame.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["pid", "name", "user", "cpu", "MemB"]);
        assert_eq!(frame.len(), PROCESS_TABLE.len());
        assert!(frame.fields.iter().all(|f| f.len() == frame.len()));
        assert!(frame.time_field().is_none(), "A row describes a process.");
        assert_eq!(frame.fields[3].config.unit.as_deref(), Some("percent"));
        assert_eq!(frame.fields[4].config.unit.as_deref(), Some("bytes"));
        assert_eq!(
            frame.fields[4].config.short,
            Some(true),
            "The column MemB takes the short form, so a panel writes `855Mi`."
        );
        let widths: Vec<Option<u16>> = frame.fields.iter().map(|f| f.config.width).collect();
        assert_eq!(widths, vec![Some(6), None, None, Some(4), Some(5)]);
        assert!(frame.fields[0].config.identifier);
        let pids = frame.fields[0]
            .values
            .as_f64()
            .expect("The number of a process is a number.");
        let pids: Vec<f64> = pids.iter().map(|p| p.unwrap()).collect();
        assert!(
            pids.windows(2).all(|pair| pair[0] < pair[1]),
            "The rows come in the order of the number of each process. {pids:?}"
        );
    }

    /// The names are invented. A picture of the scene therefore shows no name
    /// of a person or of a machine.
    #[test]
    fn processes_gives_each_row_a_user_from_its_fixed_list() {
        let frame = processes_at(&TestData::new(), 1_000_000);
        let user = &frame.fields[2];
        assert_eq!(user.name, "user");
        assert!(!user.config.identifier, "A name is not an identifier.");
        assert!(!user.is_numeric(), "A name is not a series.");
        assert_eq!(
            user.config.width, None,
            "The column user shares the free room."
        );
        assert_eq!(user.config.flex, Some(1));
        assert_eq!(frame.fields[1].config.flex, Some(3));
        assert_eq!(frame.fields[1].config.width, None);
        let Values::Str(values) = &user.values else {
            panic!("The column user must hold text. {user:?}");
        };
        let fixed = ["root", "daemon", "build", "web", "guest"];
        assert_eq!(values.len(), PROCESS_TABLE.len());
        for (value, row) in values.iter().zip(PROCESS_TABLE.iter()) {
            let name = value.as_deref().expect("Each row holds a user.");
            assert_eq!(name, row.1, "The user comes from the table.");
            assert!(fixed.contains(&name), "{name} is not in the fixed list.");
            assert!(name.chars().count() <= 8, "{name} must fit the 8 cells.");
        }
        let distinct: std::collections::BTreeSet<_> = values.iter().flatten().collect();
        assert!(
            distinct.len() >= 3,
            "A picture needs more than one user. {distinct:?}"
        );
    }

    #[test]
    fn processes_returns_the_same_list_for_the_same_moment() {
        let a = processes_at(&TestData::new(), 1_000_000);
        let b = processes_at(&TestData::new(), 1_000_000);
        assert_eq!(a, b, "A test that compares a picture depends on this.");
    }

    /// The list describes the end of the window, and not the moment of the
    /// question. A person who moves the window one hour back then reads the
    /// list of that moment, as every other query of this data source does.
    #[test]
    fn processes_describes_the_end_of_the_window() {
        let src = TestData::new();
        let asked_then = processes_for(&src, 1_000_000, 1_000_000);
        let asked_later = processes_for(&src, 1_000_000, 1_000_000 + 3_600_000);
        assert_eq!(
            asked_then, asked_later,
            "The present moment must change nothing."
        );
        assert_ne!(
            asked_then,
            processes_at(&src, 1_000_000 + 3_600_000),
            "Another end of the window must give another list."
        );
    }

    #[test]
    fn each_process_stays_inside_its_own_range() {
        for at in (0..50).map(|i| i * 7_000) {
            let frame = processes_at(&TestData::new(), at);
            let cpu = frame.fields[3].values.as_f64().unwrap();
            let memory = frame.fields[4].values.as_f64().unwrap();
            for (index, (_, _, peak, megabytes)) in PROCESS_TABLE.iter().enumerate() {
                let share = cpu[index].unwrap();
                assert!((0.0..=*peak).contains(&share), "{share} {peak}");
                let bytes = memory[index].unwrap();
                assert!(
                    (0.8 * megabytes * 1e6..=1.2 * megabytes * 1e6).contains(&bytes),
                    "{bytes} {megabytes}"
                );
            }
        }
    }

    /// The scene of the program records about seventeen seconds. A list whose
    /// order never changed would show a reader no movement at all.
    #[test]
    fn the_busiest_process_changes_over_one_minute() {
        let src = TestData::new();
        let leaders: std::collections::BTreeSet<String> = (0..60)
            .map(|second| busiest_first(&processes_at(&src, 1_000_000 + second * 1_000))[1].clone())
            .collect();
        assert!(
            leaders.len() > 1,
            "The second row of a top panel must change in one minute. {leaders:?}"
        );
    }

    #[test]
    fn from_declaration_reads_the_seed_and_the_number_of_series() {
        let declaration: SourceDecl =
            toml::from_str("kind = \"testdata\"\nseed = 7\nseries = 3").unwrap();
        let source = TestData::from_declaration(&declaration).unwrap();
        let frames = block_on(source.query(req("sine", 10))).unwrap();
        assert_eq!(frames[0].numeric_fields().count(), 3);
        assert_eq!(source.seed, 7);
    }

    #[test]
    fn from_declaration_returns_an_error_for_an_option_that_it_does_not_know() {
        let declaration: SourceDecl =
            toml::from_str("kind = \"testdata\"\nseries = 3\nsereis = 2").unwrap();
        let error = TestData::from_declaration(&declaration)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("sereis"),
            "The message must name the option. {error}"
        );
    }

    #[test]
    fn from_declaration_returns_an_error_for_a_value_that_is_not_a_number() {
        let declaration: SourceDecl = toml::from_str("kind = \"testdata\"\nseed = \"x\"").unwrap();
        assert!(TestData::from_declaration(&declaration).is_err());
    }

    #[test]
    fn with_series_raises_a_count_of_zero_to_one() {
        let frames = run(&TestData::new().with_series(0), "sine", 10).unwrap();
        assert_eq!(frames[0].numeric_fields().count(), 1);
    }

    /// Runs a future to completion. This function lets the tests of this crate
    /// run without a dependency on an async runtime.
    ///
    /// The loop polls without a pause and without a limit. The waker that it
    /// builds wakes nothing. The function therefore holds one rule: the future
    /// must reach its end after a limited number of polls, and it must never
    /// wait for a wake. Every data source of this crate awaits nothing, so each
    /// future here reaches its end on the first poll.
    ///
    /// A future that returns `Poll::Pending` even once turns this loop into a
    /// spin that never ends. Such a test reports no failure. It holds a
    /// processor at full speed until the job reaches its limit of time, and the
    /// report then names a timeout. Use an async runtime for a future that
    /// awaits.
    ///
    /// `crates/thunderbox-source/src/lib.rs` and
    /// `crates/thunderbox-source-sysinfo/src/lib.rs` each hold a copy of this
    /// function.
    ///
    /// # Safety
    ///
    /// The vtable of the waker holds no state, and the pointer of the waker is
    /// null. No function of that vtable reads the pointer, so no code ever
    /// dereferences it. `Pin::new_unchecked` is sound because `fut` stays on
    /// this stack frame, and this function never moves it after the pin.
    fn block_on<F: std::future::Future>(mut fut: F) -> F::Output {
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn vt() -> &'static RawWakerVTable {
            &RawWakerVTable::new(
                |_| RawWaker::new(std::ptr::null(), vt()),
                |_| {},
                |_| {},
                |_| {},
            )
        }
        let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), vt())) };
        let mut cx = Context::from_waker(&waker);
        let mut fut = unsafe { std::pin::Pin::new_unchecked(&mut fut) };
        loop {
            if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                return v;
            }
        }
    }
}
