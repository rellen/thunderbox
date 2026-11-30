# Convert an input unit into bytes

This guide shows a panel the numbers of a tool that reports its own unit. That
unit is the input unit. A tool can report memory in `KiB` or a rate in `MB/s`. The
panel needs bytes, so that it can choose the letter of the scale. A field of the
target converts the numbers.

## State the input unit

1. Find the unit that the tool reports. The documentation of the tool names it.
   A metric of Prometheus often holds the unit in its name.
2. Find the text for that unit in the table of the page
   [Numbers and units](../reference/numbers-and-units.md#input-unit). The match
   is exact, so `mb` is not a text of the table.
3. Add `/s` to the text when the tool reports bytes for each second. The text
   `MB/s` is an example.
4. Add the field `input` to the target. This dashboard file holds one panel
   and one such target:

   ```toml
   title = "cache"

   [source.prom]
   kind = "prometheus"
   url = "http://127.0.0.1:9090"

   [[panel]]
   title = "cache"
   kind = "timeseries"
   grid = { x = 0, y = 0, w = 24, h = 8 }

   [[panel.target]]
   source = "prom"
   expr = "legacy_cache_used_kib"
   input = "KiB"
   ```

5. Run the program with your dashboard file.

The data sources `sysinfo` and `testdata` state their own units, so this
example uses a Prometheus source. The dashboard needs a Prometheus server at
the stated address, with a metric named `legacy_cache_used_kib`. Without that
server, the panel shows an error.

The runtime multiplies each number of the answer by the factor of the unit. A
number of 1536 with `input = "KiB"` becomes 1572864 bytes, and the panel shows
`1.5MiB`.

## State a rate in bits

A network tool often reports a rate in bits for each second, for example
`Mbit/s`. Use the same field with a text for bits. One byte holds 8 bits, so
the runtime multiplies each number by the factor of that text. The factor of
`Mbit` is 125000.

A panel shows bytes by default. A number of 100 with `input = "Mbit/s"`
becomes 12500000 bytes for each second, and the panel shows `11.9MiB/s`. The
guide [Show a rate in bits](show-a-rate-in-bits.md) makes the panel write the
rate in bits again. This dashboard file holds one such target:

```toml
title = "network"

[source.prom]
kind = "prometheus"
url = "http://127.0.0.1:9090"

[[panel]]
title = "link"
kind = "timeseries"
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "prom"
expr = "link_rate_mbit"
input = "Mbit/s"
```

The text must match exactly. The program rejects `Mb`, `Mbps`, and `mbit`,
because a wrong case would change a number by a factor of 8.

## Choose the scale and the form

The panel chooses the letter after the conversion. These fields of the panel
change the text:

- `scale = "si"` writes `1.6MB`, where the default writes `1.5MiB`;
- `short = true` writes `1.5Mi`, and it leaves out the letter `B`;
- `bits = true` writes the count in bits, as the guide
  [Show a rate in bits](show-a-rate-in-bits.md) states.

## Do not state the unit twice

A data source that states the unit of each column of numbers needs no `input`.
The data sources `sysinfo` and `testdata` are two of them. The panel shows an
error when a column already holds a unit. The query `random_walk` of `testdata`
gives such a column:

```
The target states the input unit "KiB", and the column "random_walk" holds percent.
```

Remove the field `input` from that target. The page
[Numbers and units](../reference/numbers-and-units.md#input-unit)
lists the rules of the conversion.
