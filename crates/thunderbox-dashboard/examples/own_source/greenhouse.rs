//! A data source that reads the log of a made-up greenhouse.

use std::f64::consts::TAU;
use std::time::Duration;

use async_trait::async_trait;
use thunderbox_core::{
    Error, Field, FieldConfig, Frame, QueryRequest, Result, TimeGrid, Timestamp,
};
use thunderbox_source::{DataSource, SourceDescriptor};

/// The sensors of the greenhouse. Each sensor gives one series.
const SENSORS: [&str; 2] = ["north", "south"];

/// The data source.
pub struct Greenhouse;

#[async_trait]
impl DataSource for Greenhouse {
    fn descriptor(&self) -> SourceDescriptor {
        SourceDescriptor::new("greenhouse", "Greenhouse")
            .downsampling()
            .with_answer_limit(Duration::from_secs(10))
    }

    async fn query(&self, req: QueryRequest) -> Result<Vec<Frame>> {
        let unit = match req.query.expr.trim() {
            "temperature" => "celsius",
            "humidity" => "percent",
            other => {
                return Err(Error::Query(format!(
                    "The query {other:?} is not temperature or humidity."
                )));
            }
        };

        // The read can block its thread, so it runs on a thread for such work.
        tokio::task::spawn_blocking(move || {
            SENSORS
                .into_iter()
                .map(|sensor| {
                    let samples = read_log(sensor, req.query.expr.trim(), req.from, req.to)?;
                    Ok(frame_of(sensor, unit, &samples, &req))
                })
                .collect()
        })
        .await
        .map_err(|error| Error::Query(format!("The read of the log stopped. {error}")))?
    }
}

/// Returns the samples of one sensor as one column of times and one series.
fn frame_of(sensor: &str, unit: &str, samples: &[(Timestamp, f64)], req: &QueryRequest) -> Frame {
    let limit = req.max_data_points as usize;
    let mut points: Vec<(Timestamp, Option<f64>)> = samples
        .iter()
        .map(|(at, value)| (*at, Some(*value)))
        .collect();
    if points.len() > limit
        && let Some(grid) = TimeGrid::exact(req.span_ms(), req.max_data_points)
    {
        points = grid.reduce_to_largest(&points);
    }
    // The grid can give one point more than the limit. The newest points stay.
    points.drain(..points.len().saturating_sub(limit));
    let (times, values) = points.into_iter().unzip();

    let mut series = Field::f64(sensor, values)
        .with_label("sensor", sensor)
        .with_config(FieldConfig {
            display_name: Some(sensor.into()),
            unit: Some(unit.into()),
            ..FieldConfig::default()
        });
    // A stat panel shows one number, which comes from every sample.
    series.reduced = req.reduce.and_then(|step| {
        let number = step.apply_to(samples.iter().map(|(_, value)| *value))?;
        Some((step, number))
    });
    Frame::new(vec![Field::time(format!("{sensor} time"), times), series])
}

/// Returns the samples of one sensor inside a window, from the oldest to the
/// newest. Each sample holds its time, in milliseconds after the Unix epoch.
///
/// This function makes one sample for each minute. Read your own data here.
fn read_log(
    sensor: &str,
    quantity: &str,
    from: Timestamp,
    to: Timestamp,
) -> Result<Vec<(Timestamp, f64)>> {
    const MINUTE: i64 = 60_000;
    const DAY: i64 = 24 * 60 * MINUTE;

    let (middle, swing) = match quantity {
        "temperature" => (24.0, 5.0),
        _ => (62.0, -14.0),
    };
    let lower = if sensor == "south" { 7.0 } else { 0.0 };
    Ok((from.div_euclid(MINUTE)..=to.div_euclid(MINUTE))
        .map(|minute| minute * MINUTE)
        .filter(|at| *at >= from)
        .map(|at| {
            let part_of_day = at.rem_euclid(DAY) as f64 / DAY as f64;
            (at, middle - lower + swing * (TAU * part_of_day).sin())
        })
        .collect())
}
