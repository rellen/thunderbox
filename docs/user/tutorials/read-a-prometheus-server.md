# Read a Prometheus server

In this tutorial, you start a Prometheus server, and you connect a dashboard to
it. The dashboard shows the memory of the server, and the number of addresses
that answer the server. Then you make the time range wider.

## What you need

This tutorial needs these things:

- the copy of thunderbox from [Watch this machine](watch-this-machine.md);
- a text editor;
- the program `curl`;
- a second terminal for the Prometheus server.

A Prometheus server collects measurements, and it gives each measurement a name.
Prometheus calls such a named measurement a metric. The release of Prometheus
holds a configuration file. That file tells the server to collect its own metrics
every 15 seconds. This tutorial reads those metrics, so it needs no other
program.

Do step 1 in the second terminal. Do every other step in the folder `thunderbox`.

## Step 1: Start a Prometheus server

Go to step 2 when a Prometheus server already answers at
`http://127.0.0.1:9090`.

1. Open <https://prometheus.io/download/>, and download the release of
   `prometheus` for your operating system and your processor.
2. In the second terminal, go to the folder that holds the file.
3. Run these commands to unpack the file and to start the server:

   ```
   tar xvfz prometheus-*.tar.gz
   cd prometheus-*/
   ./prometheus --config.file=prometheus.yml
   ```

The server writes its log in this terminal, and it answers at
`http://127.0.0.1:9090`. Keep this terminal open until the end of the tutorial.

macOS can stop a program that a browser downloaded. Run
`xattr -dr com.apple.quarantine .` in the unpacked folder when macOS stops the
server. Then run the last command again.

## Step 2: Check that the server answers

1. Run this command:

   ```
   curl 'http://127.0.0.1:9090/api/v1/query?query=up'
   ```

The answer starts with `{"status":"success"`. When the command writes an
error, look at the terminal of step 1. The server must still run there. Then run
the command again.

## Step 3: Draw the memory of the server

1. Make a file with the name `server.toml` in the folder `thunderbox`.
2. Write this text into the file:

   ```toml
   title = "my server"
   refresh = "15s"

   [time]
   from = "now-30m"
   to = "now"

   [source.prom]
   kind = "prometheus"
   url = "http://127.0.0.1:9090"
   min_step = "15s"

   [[panel]]
   title = "memory of the server"
   kind = "timeseries"
   unit = "bytes"
   grid = { x = 0, y = 0, w = 16, h = 8 }

   [[panel.target]]
   source = "prom"
   expr = "go_memstats_sys_bytes"
   ```

3. Save the file.
4. Run this command:

   ```
   cargo run -p thunderbox -- server.toml
   ```

A chart fills the left two thirds of the terminal. It draws the memory that the
server took from the operating system, for the last 30 minutes. The line of a
server that started less than 30 minutes ago fills the right part of the chart
alone.

The file tells thunderbox these things:

- The field `url` gives the address of the server.
- The field `min_step` holds the smallest distance between two points of a
  chart. This file gives it the value `15s`, because the server collects each
  metric every 15 seconds.
- The field `refresh` makes thunderbox ask the server again every 15 seconds.
- The field `expr` holds a query in PromQL. The data source sends that text to
  the server without a change.

When the data source cannot reach the server, each panel shows an error in
place of its data. On Linux, the program can also stop before it opens the
dashboard, with the error
`No CA certificates were loaded from the system`. Follow
[Give the Prometheus source a CA file](../how-to/give-the-prometheus-source-a-ca-file.md)
when you see that error.

5. Press `q` and then `y` to stop the program.

## Step 4: Count the addresses that answer

1. Add this text at the end of the file:

   ```toml
   [[panel]]
   title = "addresses that answer"
   kind = "stat"
   grid = { x = 16, y = 0, w = 8, h = 8 }

   [[panel.target]]
   source = "prom"
   expr = "up"
   ```

2. Save the file, and run the command of step 3 again.

A stat panel now stands to the right of the chart, and it shows the number `1`.
The server holds the metric `up` for each address that it collects from. The
value is 1 when that address answered the last collection. The server collects
from its own address alone, so the panel shows one number.

## Step 5: Make the time range wider

1. Press `-`.

The time range is now 1 hour wide, and the left end of the axis of time reads
`-60m`. The line of a new server fills only the right end of the chart, because
the server holds no older values.

2. Press `0`.

The time range returns to the 30 minutes that the file states.

3. Press `q` and then `y` to stop the program.
4. Press `Ctrl+C` in the second terminal to stop the server of step 1.

## What you did

- You started a Prometheus server.
- You declared a Prometheus data source, and you gave it the address of a
  server.
- You asked the server for two metrics with PromQL.
- You made the time range wider, and the chart asked the server for one hour.

## Next step

- Run the dashboard `dashboards/prometheus.toml` of the copy. It reads the
  metrics of the node exporter, which is a program that reports the state of a
  Linux machine to Prometheus. Your server must collect from a node exporter
  before that dashboard shows data.
- Follow [Let a person select a value](../how-to/let-a-person-select-a-value.md)
  to select one machine of the server.
- Read [The data source prometheus](../reference/data-sources/prometheus.md) for
  each field and each option.
