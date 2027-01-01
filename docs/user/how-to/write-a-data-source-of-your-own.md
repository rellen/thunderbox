# Write a data source of your own

This guide shows your own data on a dashboard. You write a type that implements
the trait `DataSource`, and a program that draws the data of that type.

The programs `thunderbox` and `floc` load no data source from outside. A program
of your own therefore holds your data source, and it embeds the crate
`thunderbox-dashboard`. The section
[Add the data source to thunderbox itself](#add-the-data-source-to-thunderbox-itself)
names the other way.

![A chart shows the temperature of two sensors, and a stat panel shows the humidity of both. The border above them belongs to the program.](../../media/own_source.gif)

The example reads the log of a made-up greenhouse. The sensors `north` and `south`
each give one sample for each minute. You replace one function to read your own
data.

## Before you start

You need the program `my-dashboard` from
[step 3 of the tutorial](../tutorials/put-a-dashboard-inside-your-program.md#step-3-run-a-dashboard).
The program of a later step of that tutorial works too.

To see the result first, run the finished example in the folder `thunderbox`:

```
cargo run -p thunderbox-dashboard --example own_source
```

Press `q` to stop it.

## Write the data source

1. Add this line below the line `[dependencies]` of `Cargo.toml`:

   ```toml
   async-trait = "0.1"
   ```

   This crate holds the macro `async_trait`. Each type that implements `DataSource`
   needs it.

2. Delete the line that starts with `thunderbox-source-testdata` from the same file.
   The new dashboard does not use the test data.

3. Make the file `src/greenhouse.rs` with this text:

   ```rust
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
   ```

Read the
[five duties of a data source](../reference/crates.md#duties-of-a-data-source) before
you change this code. The same page lists the
[methods of a data source](../reference/crates.md#methods-of-a-data-source) and the
[fields of a request](../reference/crates.md#fields-of-queryrequest).

These parts of the code are choices of this example:

- **The error.** An unknown query gives an error that names the known queries.
- **The points.** The data source keeps the largest sample of each step when the
  window holds more samples than the point limit.
- **The one number.** `reduced` holds the number of a stat panel. It comes from every
  sample, and not from the points that remain.
- **The names.** The column name, the label `sensor`, and the field `display_name`
  name each series. The legend shows `display_name`.

## Put the data source on a dashboard

1. In `src/main.rs`, replace the line `use thunderbox_source_testdata::TestData;`
   with these lines:

   ```rust
   mod greenhouse;

   use greenhouse::Greenhouse;
   ```

2. Replace the line that starts with `let sources` with this line:

   ```rust
   let sources = Registry::new().with("greenhouse", Arc::new(Greenhouse));
   ```

   The registry gives your data source the name `greenhouse`.

3. Replace the whole constant `DASHBOARD` with this text:

   ```rust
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
   ```

   The field `source` of each target holds the name from the registry. The program
   makes the data source itself, so it reads no option of the table
   `[source.greenhouse]`.

4. Run this command:

   ```
   cargo run
   ```

The chart shows the series `north` and `south` in `°C`. The stat panel shows the
newest humidity of each sensor in `%`.

## See the error of an unknown query

1. Make the terminal 134 columns wide or wider. A narrow panel cuts both ends of an
   error.
2. In `DASHBOARD`, change `expr = "temperature"` to `expr = "pressure"`.
3. Run `cargo run` again.

The chart shows this error, and the stat panel keeps its data:

```
The data source returned an error. The query "pressure" is not temperature or humidity.
```

4. Change `expr = "pressure"` to `expr = "temperature"` again.

## Read your own data

Replace the body of the function `read_log`. Return the samples of the window from
the oldest to the newest. Give each time in milliseconds after the Unix epoch. Return
`Error::Query` with a short text when the read returns an error.

Then choose by the kind of your read:

- **A file, or a library that blocks its thread.** Keep `spawn_blocking`. Give the
  read a limit of its own, because
  [thunderbox cannot stop it](../reference/crates.md#duties-of-a-data-source).
- **An async client.** Make `read_log` an `async` function, and await the client there.
  In `query`, replace the call of `spawn_blocking` with a `for` loop over `SENSORS`.
  Await `read_log` in that loop, because the closure of `map` cannot await. Set a
  timeout in the client. State a longest wait that is a little longer than that
  timeout, so the panel shows the error of the client.

Change these parts for your data too:

- Change the queries and their units. The dashboard knows the units of
  [Numbers and units](../reference/numbers-and-units.md#units). It writes a number
  with any other unit as a number with no unit.
- Change `SENSORS` to the names of your series. Attach one label for each property
  that separates them.
- Put a connection or a path into a field of `Greenhouse`, and fill it in `main`. Add
  a parameter for it to `read_log`. The closure of `spawn_blocking` cannot borrow the
  field, so clone the field before that call and use the clone in the closure.
- The panels query the data source at the same time. Put a value that changes into an
  `Arc<Mutex<_>>`, and clone the `Arc`.
- To offer choices for a [variable](../reference/variables.md), write the method
  `label_values`. Then call `with_label_values` in `descriptor`. Your program must also
  draw the row of the variables and pass each key to `variable_key`. The example
  `crates/thunderbox-dashboard/examples/full_embed.rs` shows both steps.

## Add the data source to thunderbox itself

A data source that other people need can become a part of thunderbox. It is then a
crate of its own beside `crates/thunderbox-source-testdata`. A feature of the crate
`thunderbox` selects it, and `crates/thunderbox/src/sources.rs` makes it from a table
`[source.NAME]`. Read
[ADR 0011](../../contributor/adr/0011-add-a-data-source-as-code-behind-a-feature.md)
and [the contributor guide](../../contributor/guide.md) before you start.

## Pages for the facts and the reasons

- [Crate `thunderbox-source`](../reference/crates.md#crate-thunderbox-source) lists the
  methods of a data source and its five duties.
- [Crate `thunderbox-core`](../reference/crates.md#crate-thunderbox-core) lists the
  fields of a request and the types of an answer.
- [Data sources](../reference/data-sources/README.md) states the point limit and the
  longest wait.
- [The dashboard file](../reference/dashboard-file.md) lists each kind of panel and its
  fields.
- [ADR 0012](../../contributor/adr/0012-the-five-duties-of-a-data-source.md) gives the
  reason for each duty.
