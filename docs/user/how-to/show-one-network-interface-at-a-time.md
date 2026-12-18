# Show one network interface at a time

This guide shows the traffic of one network interface in a chart, and it lets
you change the interface while the program runs. A network interface is one
way into the network of a machine: a cable, a wireless link, the loopback
interface, or the tunnel of a private network.

The panel `network` of the built-in dashboard of floc first shows the sum of every
interface. That sum counts the local traffic of the loopback interface. It also
counts the bytes of a tunnel two times: one time in the tunnel, and one time in
the link that carries the tunnel.

## Choose an interface in the built-in dashboard of floc

1. Run `floc` with no file.
2. Press `Tab` until the cyan border reaches the panel `network`. The status
   row then ends with `enter group` when the terminal is wide enough.
3. Press `Enter`. A menu opens over the panel. It lists `all` and each
   interface that has carried a byte since the machine started.
4. Press the down arrow or the up arrow to move the cursor.
5. Press `Enter`.

The panel now shows that interface alone. Its top border names the interface,
as in `network · eth0`. Press `Esc` in the menu to close it with no change.
Choose `all` to show the sum again.

![A dashboard of two panels over test data. The key Tab selects the chart network, and the status row ends with enter group. The key Enter opens a menu of all, eth0, tun0, and wlan0 over the panel. The down arrow moves the cursor to eth0, and the key Enter shows eth0 alone. The menu opens again, and the panel then shows wlan0.](../../media/groups.gif)

In the picture, the top border of the chart reads `network` while the chart
shows `all`. It reads `network · eth0` after the first choice, and
`network · wlan0` after the second choice. The legend in the border shows the
newest value of the interface that the chart shows. The panel states
`legend_decimals = 0`, so each value is a whole number, as `1Mi/s` and
`294Ki/s`.

While the menu is open, every other key does nothing, and the status row lists
the keys of the menu. `Ctrl+C` still stops the program. On the full screen,
`Enter` opens the menu of the panel on the screen, and the full screen shows
the same interface.

An interface that stops gives the next interface in the order of the names.
When the interface returns, the panel shows it again.

## Split a chart of your own

A time series panel splits its series into groups when it states the field
`group_by`. The field names a label, and each value of that label is one group.
The data source `sysinfo` gives the series of each interface the label
`interface`:

```toml
title = "network"
refresh = "1s"

[source.machine]
kind = "sysinfo"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
group_by = "interface"
grid = { x = 0, y = 0, w = 24, h = 12 }
[[panel.target]]
source = "machine"
expr = "network.rx"
legend = "in"
[[panel.target]]
source = "machine"
expr = "network.tx"
legend = "out"
below = true
[[panel.target]]
source = "machine"
expr = "network.rx.interfaces"
legend = "in"
[[panel.target]]
source = "machine"
expr = "network.tx.interfaces"
legend = "out"
below = true
```

The first two targets give the sum, and their series carry no label. The group
`all` draws them. The last two targets give one series for each interface.
Each other group draws the two series of one interface.

A panel with no target of the sum draws every series of every interface in
the group `all`. The panel adds no numbers itself.

## Split the series of another data source

The field reads any label. A Prometheus server names the interface of a series
with the label `device`. This file shows the sum and each device:

```toml
title = "network"
refresh = "5s"

[source.prom]
kind = "prometheus"
url = "http://localhost:9090"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
group_by = "device"
grid = { x = 0, y = 0, w = 24, h = 12 }
[[panel.target]]
source = "prom"
expr = 'sum(rate(node_network_receive_bytes_total[1m]))'
legend = "in"
[[panel.target]]
source = "prom"
expr = 'sum by (device) (rate(node_network_receive_bytes_total[1m]))'
legend = "in"
```

## Bind the keys in your own program

A program that holds a thunderbox dashboard reads its own keys first. The type
`DashboardView` of the crate `thunderbox-dashboard` opens the menu when it reads
`Enter` on a panel that states `group_by`. While
`DashboardView::menu_is_open` returns `true`, pass each key to
`DashboardView::handle_key` before your program reads the key. The example
`crates/thunderbox-dashboard/examples/full_embed.rs` holds that step.

## Pages that give the facts

- [Time series panel](../reference/panels/timeseries.md#field-group_by) states
  each rule of the field `group_by`.
- [The command line](../reference/command-line.md#menu-of-the-groups) states
  the keys of the menu.
- [Sysinfo data source](../reference/data-sources/sysinfo.md#the-network-interfaces)
  states the queries of the interfaces.
- [Architecture decision record 0169](../../contributor/adr/0169-a-chart-can-show-one-group-of-series-at-a-time-and-the-person-chooses-it.md)
  states why the feature has this form.
