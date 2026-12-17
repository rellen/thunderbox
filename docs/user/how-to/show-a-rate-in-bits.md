# Show a rate in bits

This guide makes a panel write a count of bytes in bits. A network link has a
rate in bits for each second, for example `100Mbit/s`. The data of the
dashboard stays in bytes, and the field `bits` of a panel multiplies each
number by 8 when the panel writes the number.

## Write the rate in bits

1. Find the unit that the tool reports. A network tool often reports `Mbit/s`.
2. Add the field `input` to the target when the tool reports bits or a unit
   that is not bytes. The guide
   [Convert an input unit into bytes](convert-an-input-unit-into-bytes.md)
   states the rule. A data source that reports bytes needs no `input`.
3. Add the field `bits = true` to the panel.
4. Add the field `scale = "si"` when you want the letters of steps of 1000. The
   default scale is `iec`, as for bytes.
5. Run the program with your dashboard file.

This dashboard file holds one such panel. It needs a Prometheus server at the
stated address, with a metric named `link_rate_mbit`. Without that server, the
panel shows an error:

```toml
title = "network"

[source.prom]
kind = "prometheus"
url = "http://127.0.0.1:9090"

[[panel]]
title = "link"
kind = "stat"
bits = true
scale = "si"
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "prom"
expr = "link_rate_mbit"
input = "Mbit/s"
```

The tool reports 100. The runtime converts that number to 12500000 bytes for
each second. The panel multiplies it by 8 and writes `100Mbit/s`.

This picture shows two panels that draw one rate. The first panel writes
bytes, and its axis ends at `100B/s`. The second panel states `bits = true`,
and its axis ends at `800bit/s`. Look at the labels of the two axes.

![Two time series panels that draw one rate. The axis of the first panel reads 100B/s, and the axis of the second panel reads 800bit/s.](../../media/bits.gif)

## Choose the scale and the form

These fields change the text of the same number:

| fields of the panel | the text |
|---|---|
| `bits = true` | `95.4Mibit/s` |
| `bits = true` and `scale = "si"` | `100Mbit/s` |
| `bits = true` and `short = true` | `95.4Mib/s` |
| `bits = true`, `scale = "si"`, and `short = true` | `100Mb/s` |

The short form keeps one small letter `b`. The text `100Mb/s` counts bits, and
the text `100M/s` counts bytes. The letter shows the difference.

## State a limit in bits

A panel that writes bits states its limits in bits, as the screen shows them.
The fields `min` and `max`, each `[[panel.threshold]]`, and each level of a
`[panel.gradient]` count bits. This dashboard file holds a gauge of a link of
1 Gbit/s. The gauge turns yellow at 800 Mbit/s, and it turns red at 950 Mbit/s:

```toml
title = "network"

[source.prom]
kind = "prometheus"
url = "http://127.0.0.1:9090"

[[panel]]
title = "link"
kind = "gauge"
bits = true
scale = "si"
min = 0.0
max = 1000000000.0
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.threshold]]
value = 800000000.0
color = "warning"

[[panel.threshold]]
value = 950000000.0
color = "critical"

[[panel.target]]
source = "prom"
expr = "link_rate_mbit"
input = "Mbit/s"
```

A range or a threshold that a data source attaches to a column stays in bytes.
A panel can therefore hold two units. The limits that the panel states count
bits, and the limits that the data source states count bytes.

## Do not use the field on another unit

Only a count of bytes has a form in bits. The program returns an error for a
panel that states `bits` and the unit `percent`, `seconds`, `celsius`, or
`duration`:

```
panel "link" states the field bits, and its unit is percent. Only a count of bytes has a form in bits
```

Remove the field `bits` from that panel.

## Pages for the facts and the reasons

- [Numbers and units](../reference/numbers-and-units.md#bytes-in-bits) states
  the rules of the form in bits.
- [The dashboard file](../reference/dashboard-file.md) lists the field `bits`.
- [Architecture decision record 0100](../../contributor/adr/0100-a-panel-can-show-a-count-of-bytes-in-bits.md)
  states why the panel multiplies the number, and why the limits count bits.
