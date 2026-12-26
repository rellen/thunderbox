# Numbers and units

This page states how a panel writes a number. It lists these parts:

- the units;
- the scales and the forms of a count of bytes, and the form in bits;
- the input unit of a target, and the field `input` that converts it;
- the decimal places;
- the steps of the field `reduce`;
- the thresholds;
- the gradient of a number;
- the colour of the unit;
- the symbol `—`.

A terminal has few columns, so a panel keeps the text of a number short. It
writes `1.1GiB` in place of `1234567890`.

## Units

The field `unit` of a panel names the unit. The name must be `percent`,
`bytes`, `bytes/s`, `seconds`, `celsius`, or `duration`. The match is exact, so the program rejects
`Percent` and `byte`. A data source can also attach a unit to a column, and the
field of the panel replaces it.

| unit | the form of the text | examples |
|---|---|---|
| `percent` | The number, and then `%`. The number takes no letter of the scale, and no decimal place by default. | `43%`, `0%` |
| `bytes` | The number with a letter of the scale, and then `B`. The short form leaves out the `B`. | `999B`, `1.5KiB`, `2MiB`, `3GiB`, `1.5Ki` |
| `bytes/s` | The number with a letter of the scale, and then `B/s`. The short form leaves out the `B`. | `1.2MiB/s`, `8.3GiB/s`, `1.2Mi/s` |
| `seconds` | The number, and then `s`. The number takes two decimal places or fewer by default, and it takes no letter of the scale. | `1.5s`, `0.12s`, `3600s` |
| `celsius` | The number, and then `°C`. The number takes no decimal place by default, and it takes no letter of the scale. | `49°C`, `-4°C`, `48.6°C` with `decimals = 1` |
| `duration` | A number of seconds in the form `H:MM:SS`. The minutes and the seconds have two digits. From 1000 hours the text is the whole hours and `h`. The section [Duration](#duration) states the rules. | `0:03:07`, `12:41:09`, `1234h` |
| a name of a data source that no rule knows | The number with a letter of the SI scale. The panel writes no name of a unit. | `1.5K`, `150K` |
| no unit | The number with a letter of the SI scale. | `43`, `150K`, `-1.5K` |

The panel knows these six names alone: `percent`, `bytes`, `bytes/s`,
`seconds`, `celsius`, and `duration`. The program returns an error for a panel that states any other name,
and it writes the six names in that error. A data source can still attach any
name to a column. No check reads that name, so such a column takes the format
of no unit.

A panel that states `unit = "byte"` therefore stops the program before it
draws:

![The terminal holds the error of the dashboard wrong-unit.toml. The panel cpu states the unit byte, and the message lists the six known units.](../../media/wrong_unit.gif)

Four rules of format need care:

- The unit `percent` does not multiply the number. A number must already run
  from 0 to 100. A ratio of 0.42 therefore draws `0%`. Multiply the ratio by
  100 in the query.
- The unit `seconds` does not change the scale. The number 0.002 draws `0s`,
  and the number 86400 draws `86400s`. State `decimals` for a small number of
  seconds.
- The unit `celsius` does not convert the number. A number must already count
  degrees Celsius. Convert a number in kelvin or in degrees Fahrenheit in the
  query. The panel writes the degree sign, and then the letter `C`, with no
  space. A negative number keeps its minus sign, as in `-4°C`.
- The unit `duration` counts seconds, as the unit `seconds` does. It writes
  them as a time on a clock, and not as a number with `s`. The section
  [Duration](#duration) states the rules.

### Duration

The unit `duration` writes a number of seconds in the form `H:MM:SS`. The data
sources `sysinfo` and `testdata` attach this unit to the column `cputime` of
the list of the processes. Any panel can also state `unit = "duration"`.

| seconds | text |
|---|---|
| 0 | `0:00:00` |
| 59.9 | `0:00:59` |
| 187 | `0:03:07` |
| 45669 | `12:41:09` |
| 3599999 | `999:59:59` |
| 3600000 | `1000h` |
| 4445000 | `1234h` |
| 1e12 | `99999999h` |
| -187 | `-0:03:07` |
| -0.5 | `0:00:00` |

- The unit drops the part of a second. The number 59.9 writes `0:00:59`, as
  the program `ps` does.
- The minutes and the seconds have two digits. The hours have no zero before
  the first digit.
- A number of 1000 hours or more writes the whole hours and the letter `h`.
  The letter is the unit text, so it takes the colour of the unit. The colons
  of the form `H:MM:SS` belong to the number.
- The unit writes at most `99999999h`. A larger number writes `99999999h`, so
  the text of a number of one sign never needs more than 9 cells.
- A negative number takes a minus sign before the text of its size, as in
  `-0:03:07`. A number that drops to 0 seconds takes no sign.
- A number that is not finite shows the symbol `—`.
- The unit ignores the field `decimals`. It writes whole seconds, or whole
  hours, for each value of the field.
- The unit has no scale, no short form, and no form in bits.
- A threshold, a gradient, `min`, and `max` compare the number of seconds. A
  threshold of 3600 colours a duration of one hour or more.
- The stat panel draws the colons in its large font, beside the digits.
- A table panel and a top panel never remove a digit of a duration. A duration
  that does not fit its column shows the symbol `—`.

### Scales of a count of bytes

A count of bytes has two scales. The field `scale` of a panel chooses one. The
value is `iec` or `si`. The default is `iec`.

| scale | the step | the letters |
|---|---|---|
| `iec` | 1024 | `Ki`, `Mi`, `Gi`, `Ti`, `Pi` |
| `si` | 1000 | `K`, `M`, `G`, `T`, `P` |

- The scale applies to a count of bytes alone. A count of bytes is the unit
  `bytes` or the unit `bytes/s`.
- A number with no unit keeps the SI scale. A number with a unit that no rule
  knows also keeps the SI scale. A count of things has no scale of 1024.
- The units `percent`, `seconds`, `celsius`, and `duration` have no scale.
- Tools such as `top` count memory in steps of 1024. The default scale
  therefore shows the same number as such a tool.

### Forms of a count of bytes

A count of bytes has two forms. The field `short` of a panel chooses one. The
value is `true` or `false`. The default is `false`.

- The long form writes the letter of the scale, and then `B`. The texts `512B`,
  `1.5KiB`, and `12.3MiB/s` are examples.
- The short form writes the letter of the scale alone. The texts `512`, `1.5Ki`,
  and `12.3Mi/s` are examples. A number with no letter holds no unit in this
  form. The header of the column or the title of the panel then names the
  unit.
- A rate keeps `/s` at its end in both forms.

The short form needs fewer cells. A narrow chart or a narrow column can use it.

| value | unit | `scale` | `short` | text |
|---|---|---|---|---|
| 512 | `bytes` | `iec` | `false` | `512B` |
| 512 | `bytes` | `iec` | `true` | `512` |
| 1536 | `bytes` | `iec` | `false` | `1.5KiB` |
| 1536 | `bytes` | `iec` | `true` | `1.5Ki` |
| 1500 | `bytes` | `si` | `false` | `1.5KB` |
| 1500 | `bytes` | `si` | `true` | `1.5K` |
| 12900000 | `bytes/s` | `iec` | `false` | `12.3MiB/s` |
| 12900000 | `bytes/s` | `iec` | `true` | `12.3Mi/s` |

### Bytes in bits

A panel can write a count of bytes in bits. The field `bits` of a panel chooses
the form. The value is `true` or `false`. The default is `false`.

- The column stays in bytes. The panel multiplies each number by 8 when it
  writes the number.
- The field applies to a count of bytes alone. A count of bytes is the unit
  `bytes` or the unit `bytes/s`. The units `percent`, `seconds`, `celsius`,
  and `duration`, a number with no unit, and an identifier ignore the field.
- The panel then applies the rules of the scale to the product with no change.
  The default scale is `iec`, as for bytes. The value `scale = "si"` selects
  steps of 1000. The product of a number can reach 1000, and the panel then
  takes the next letter. The decimal places follow the same rules as for bytes.
- The long form writes the letter of the scale, and then `bit`.
- The short form writes the letter of the scale, and then `b`. One small
  letter `b` stays, so a reader can see that the text counts bits, and not bytes.
- A rate keeps `/s` at its end in both forms.

This table shows the text for a column that holds the stated number:

| the number of the column | unit | `scale` | `short` | text |
|---|---|---|---|---|
| 64 | `bytes` | `iec` | `false` | `512bit` |
| 64 | `bytes` | `iec` | `true` | `512b` |
| 12500000 | `bytes/s` | `iec` | `false` | `95.4Mibit/s` |
| 12500000 | `bytes/s` | `si` | `false` | `100Mbit/s` |
| 12500000 | `bytes/s` | `iec` | `true` | `95.4Mib/s` |
| 12500000 | `bytes/s` | `si` | `true` | `100Mb/s` |

The short form of bits differs from the short form of bytes by one letter. The
text `100Mb/s` is a rate in bits, and the text `100M/s` is a rate in bytes.

The limits of the panel use the unit that the screen shows. A panel that
writes bits counts bits in these fields:

- The panel divides `min` and `max` by 8 before it uses them. A gauge with
  `max = 800000000` therefore ends at 800 million bits, which is 100 million
  bytes in the column.
- The panel compares each threshold of the panel with the number times 8. A
  threshold of 800000000 colours a rate of 800 million bits for each second, or
  more.
- A range or a threshold that a data source attaches to a column stays in
  bytes. A panel can therefore use two units. The limits of the panel count
  bits, and the limits of the column count bytes.

The field `bits` has no effect on the data that a data source returns. The
guide [Show a rate in bits](../how-to/show-a-rate-in-bits.md) shows a whole
dashboard file.

### Where the scale and the form come from

A panel can state each of the three fields `scale`, `short`, and `bits`. A data
source can also attach each of them to a column. The panel wins over the
column. When neither states a field, the scale is `iec`, the form is the long
form, and the count stays in bytes. A panel can state one field and leave the
other fields to the column.

The program returns an error for a panel that states `scale`, `short`, or
`bits` when its unit is `percent`, `seconds`, `celsius`, or `duration`. No count of bytes can reach
such a panel. The error reads `panel "net" states the field scale, and its unit
is percent. Only a count of bytes has a scale`. The error for `bits` ends with
`Only a count of bytes has a form in bits`. A panel that states no unit can
state all three fields, because its columns can hold bytes. A top panel is the
exception. Its unit describes one column, and the three fields reach every
other column. The program therefore accepts all three fields on a top panel of
any unit.

An identifier ignores all three fields, as it ignores the unit.

A top panel applies the unit and the decimal places of the panel to the column
that puts the rows in order. It applies `scale`, `short`, and `bits` to every
column, because only a column of bytes reads them.

### Letters of the scale

Each letter is the step of its scale times the letter before it. The tables
above list the letters.

- The panel divides the number by the step of the scale while the number is 1000
  or more. It stops at the letter `P` or `Pi`. The limit is 1000 on both
  scales.
- The panel then rounds the number to its decimal places. A number that rounds
  to 1000 or more takes the next letter. The unit `bytes` therefore writes
  `1KiB` for 999.9 bytes, and not `1000B`.
- The whole part of a number therefore holds three digits at most, on both
  scales. The letter `P` and the letter `Pi` are the one exception, because no
  larger letter exists. A number of 1000 `P` or more keeps the letter `P`, as
  `1500P` does.
- A number of 1000 or more on the IEC scale takes the next letter, although
  the number is then less than 1. The unit `bytes` writes `1MiB` for 1010 `KiB`,
  because the number 0.986 rounds to 1.0. A panel that states `decimals = 2`
  writes `0.99MiB`.
- A negative number keeps its minus sign, as `-1.5K` does.

## Round numbers of an axis

A chart that states no `min` and no `max` takes round ends for its axis of
values. The axis then changes only when the data passes a round number. The
round numbers depend on the unit:

| unit | round numbers |
|---|---|
| `bytes` or `bytes/s`, scale `iec` | 1, 2, 4, 8, 16, 32, 64, 128, 256, and 512 times a power of 1024 |
| `bytes` or `bytes/s`, scale `si` | 1, 2, and 5 times a power of 10 |
| `percent` | 1, 2, and 5 times a power of 10, and the top stops at 100 for data that does not pass 100 |
| `seconds`, `celsius`, `duration`, and no unit | 1, 2, and 5 times a power of 10 |

The unit `duration` takes the round numbers of its seconds. An axis of 310
seconds therefore ends at 500 seconds, and its labels read `0:08:20`,
`0:04:10`, and `0:00:00`. The program has no round numbers of a clock, such
as 15 minutes or 6 hours.

A panel that shows a count of bytes in bits takes the round number of the bits.
A rate of 3 MiB/s is 24 Mibit/s, so the top is 32 Mibit/s. The panel computes
the round number in the unit that the labels show. The page
[The time series panel](panels/timeseries.md#round-numbers) states the full
rule.

## Width of a label of an axis

A time series panel gives the labels of its axis of values one width. The width
depends on the unit and on the form of the number, as the width of a table
column does. The page
[The time series panel](panels/timeseries.md#the-label-column) holds the
widths. A `percent` takes 4 cells, a `celsius` 5, and `seconds` and a number
with no unit take 6. A `duration` takes 9 cells, as `999:59:59` and
`99999999h` do. A count of bytes takes 7 to 12 cells by its scale, its
form, and its unit. A panel that states `decimals` takes 3 whole digits and the stated
places. A `duration` ignores `decimals`, so it keeps 9 cells.

## Input unit

The input unit of a target is the unit that the tool behind the query reports.
One tool can report memory in `KiB`, and another tool can report a rate in `MB/s`.
The field `input` of a target states the input unit. The runtime then
multiplies each number of the answer, so that the number holds bytes. The panel
chooses the letter of the scale, as it does for any other count of bytes.

A tool can also report bits. One byte holds 8 bits, so the factor of a bit
unit is the number of bytes in one of that unit. A panel shows the number of
bytes that the conversion gives. The field `bits` makes the panel write that
number in bits again, as the section [Bytes in bits](#bytes-in-bits) states.

The field `input` names the input unit, and it does not name the unit that a
person reads. The field `unit` of a panel is a different field. The page
[Dashboard file](dashboard-file.md#table-paneltarget) lists both.

| `input` | the factor | the unit of the column after the conversion |
|---|---|---|
| `B` | 1 | `bytes` |
| `kB`, `KB` | 1000 | `bytes` |
| `MB` | 1000000 | `bytes` |
| `GB` | 1000000000 | `bytes` |
| `TB` | 1000000000000 | `bytes` |
| `KiB` | 1024 | `bytes` |
| `MiB` | 1048576 | `bytes` |
| `GiB` | 1073741824 | `bytes` |
| `TiB` | 1099511627776 | `bytes` |
| `bit` | 0.125 | `bytes` |
| `kbit`, `Kbit` | 125 | `bytes` |
| `Mbit` | 125000 | `bytes` |
| `Gbit` | 125000000 | `bytes` |
| `Tbit` | 125000000000 | `bytes` |
| `Kibit` | 128 | `bytes` |
| `Mibit` | 131072 | `bytes` |
| `Gibit` | 134217728 | `bytes` |
| `Tibit` | 137438953472 | `bytes` |

Each text of the first column can also end in `/s`, as in `MB/s`, `KiB/s`, and `Mbit/s`.
The factor stays the same. The column then holds the unit `bytes/s`.

The match is exact. The program rejects `mb`, `Kb`, `Mb`, `Mbps`, `PB`, and `bytes`. The
error lists the known texts, and the table of errors on the page
[Dashboard file](dashboard-file.md#second-step-dashboardvalidate) quotes it.

| the number of the tool | `input` | the column after the conversion | the text of the panel |
|---|---|---|---|
| 1536 | `KiB` | 1572864 `bytes` | `1.5MiB` |
| 1500 | `KB` | 1500000 `bytes` | `1.4MiB`, or `1.5MB` with `scale = "si"` |
| 12 | `MB/s` | 12000000 `bytes/s` | `11.4MiB/s`, or `11.4Mi/s` with `short = true` |
| 2 | `GiB` | 2147483648 `bytes` | `2GiB` |
| 100 | `Mbit/s` | 12500000 `bytes/s` | `11.9MiB/s`, or `95.4Mibit/s` with `bits = true`, or `100Mbit/s` with `bits = true` and `scale = "si"` |

The example below is a whole dashboard file. It needs a Prometheus server at
the stated address, because the data sources `sysinfo` and `testdata` state
their own units. The server holds two metrics. One metric counts memory in `KiB`,
and the other metric counts a rate in `MB/s`. Without the server, each panel shows
an error:

```toml
title = "tools that report their own unit"

[source.prom]
kind = "prometheus"
url = "http://127.0.0.1:9090"

[[panel]]
title = "cache"
kind = "timeseries"
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "prom"
expr = "legacy_cache_used_kib"
legend = "cache"
input = "KiB"

[[panel]]
title = "disk writes"
kind = "timeseries"
short = true
grid = { x = 12, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "prom"
expr = "legacy_disk_written_mb_per_second"
legend = "disk"
input = "MB/s"
```

The runtime applies the factor in this way:

- The runtime multiplies each column of numbers of each frame of the target. It
  skips an identifier, a time column, a column of text, and a column of true and
  false values.
- A hole in the data stays a hole.
- The runtime sets the unit of each column that it multiplied. The unit is
  `bytes`, or `bytes/s` for a text that ends in `/s`.
- A target multiplies the columns of its own answer alone. A panel of two
  targets can hold two input units.
- A data source that states the unit of each column of numbers needs no
  `input`. The data sources `sysinfo` and `testdata` are two of them.
- A column that already holds a unit gives the panel an error. For example,
  the query `random_walk` of `testdata` gives a column with the unit `percent`.
  The error then reads `The target states the input unit "MB", and the column
  "random_walk" holds percent.` A column of percent or of seconds never holds
  bytes. A column that holds `bytes` needs no factor, and a second factor would
  count the number twice.
- A number that is finite before the factor can pass the largest number that
  the program holds after the factor. The panel then shows an error. For
  example, 1e300 with `input = "TB"` gives `The target states the input unit
  "TB", and a number of the column "used" does not fit after the conversion.`
  A number that is not finite before the factor stays as it is.
- A panel that states the unit `percent`, `seconds`, `celsius`, or
  `duration` cannot hold a target that states `input`. The input unit gives a count of bytes, and the
  unit of the panel would replace that unit. The program returns the error
  `panel "NAME" states the unit UNIT, and a target of it states the input unit
  "TEXT". An input unit gives a count of bytes`.
- The factor does not change the range or the thresholds that a data source
  attaches to a column. The `min`, the `max`, and the thresholds of the panel
  compare with the number after the conversion, which holds bytes. A panel
  that states `bits = true` states them in bits.

## Decimal places

The field `decimals` of a panel states the number of decimal places. It holds a
whole number from 0 to 255. A data source can also attach a number to a column,
and the field of the panel replaces it.

When the panel or the column states a number, the text holds exactly that number
of decimal places. The panel removes no zero. The unit `duration` is the one
exception, because it ignores the field.

| value | unit | `decimals` | text |
|---|---|---|---|
| 42 | `percent` | 2 | `42.00%` |
| 1536 | `bytes` | 2 | `1.50KiB` |
| 2.6 | `seconds` | 0 | `3s` |
| 187.6 | `duration` | 2 | `0:03:07` |
| 7 | none | 1 | `7.0` |

When neither states a number, the panel selects the number itself:

| the form of the text | the decimal places |
|---|---|
| `percent` | 0 |
| `seconds` | 2 or fewer |
| `duration` | 0, as whole seconds or whole hours |
| a number with no letter of the scale | 0 |
| a number with a letter of the scale, under 100 | 1 or fewer |
| a number with a letter of the scale, 100 or more | 0 |

The panel then removes each zero at the end of the decimal places. It also
removes the decimal point when no decimal place remains. A number under 1000
with no unit therefore takes no decimal place. The panel writes `0` for 0.4, and
`43` for 42.7. State `decimals` for a panel of small numbers.

## Identifiers

An identifier is a column of numbers that names a thing and does not measure
it. The number of a process is an example. The number 1234 names a process, and
no sum or share of it means anything. A data source marks such a column as an
identifier. A dashboard file has no field for that mark.

A panel writes an identifier in this way:

- The panel writes every digit of the number. It writes the number 1234 as
  `1234`, and it never writes `1.2K`.
- The panel writes no unit.
- A whole number holds no decimal point.
- The panel applies the decimal places of the column when the data source
  states them.

No option of the panel applies to an identifier. These fields have no effect
on it:

| field of the panel | the effect on an identifier |
|---|---|
| `unit` | none |
| `decimals` | none |
| `scale` | none |
| `short` | none |
| `bits` | none |
| `[[panel.threshold]]` | none, so the identifier keeps its usual colour |
| `gradient` | none, so the identifier keeps its usual colour |

An identifier is not a series. The panels `stat`, `gauge`, `bargauge`, and
`timeseries` skip it, and a `legend` pattern never renames it. A `top` panel that
states no `sort` field does not take an identifier for its order. The field
`sort` and the keys of the sort can still name an identifier, and the panel
then puts the largest number first. The table panel and the top
panel stand an identifier at the right of its column, as they do for every
column of numbers.

This rule is an exception. For every other column, the field of the panel
replaces the value of the column, as the section [Units](#units) states. A unit
or a threshold of a measure means nothing for a name, so an identifier keeps
its own form.

## Steps of `reduce`

The stat panel, the gauge panel, and the bar gauge panel show one number for
each series. The field `reduce` names the step that reduces the column of
numbers to that number. The program rejects the field on a panel of every other
kind, and it rejects the step `last` there too.

| step | the number that the step returns |
|---|---|
| `last` | The most recent value. This step is the default. |
| `first` | The oldest value. |
| `min` | The smallest value. |
| `max` | The largest value. |
| `mean` | The mean of every value. |
| `sum` | The sum of every value. |
| `count` | The number of values that the column holds. |

- Each step ignores a hole in the data, and it ignores a value that is not
  finite.
- Each step returns no number for a column that holds no value that it can use.
  The panel then drops that series.
- The step `count` is the one exception. It returns 0 for such a column.
- The steps `last` and `first` read the position of a value in the column. A
  data source returns its values from the oldest to the newest.

The values that a step reads depend on the data source:

| data source | the values that the step reads |
|---|---|
| `sysinfo` | Each sample of the window. The width of the panel and the marker do not change the number. |
| `prometheus` | The points of the answer. The point limit of the panel sets the distance between them. |
| `testdata` | The points of the answer. The point limit of the panel sets their count. |

The point limit follows the width of the panel and the marker. The number of a
panel over `prometheus` or `testdata` can therefore change with the size of the
terminal and with the key `m`. The step `count` shows this most clearly, because
it counts the points. The page
[Why each panel asks for its own points](../explanation/why-each-panel-asks-for-its-own-points.md)
states what the point limit is.

## Thresholds

A `[[panel.threshold]]` table states one bound, and the colour of a value that
reaches the bound. The example below is a part of a dashboard file, and it does
not load alone. It belongs to a `[[panel]]` table, and it states two
thresholds:

```toml
[[panel.threshold]]
value = 60.0
color = "warning"

[[panel.threshold]]
value = 85.0
color = "critical"
```

- A value reaches a bound when the value is equal to the bound or larger.
- The panel takes the threshold with the largest bound that the value reaches.
- A value that reaches no bound keeps its usual colour.
- The order of the tables in the file does not matter.
- A panel replaces the whole list of the thresholds of a column when it states
  one threshold or more.

| `color` | the colour |
|---|---|
| `warning` | yellow |
| `critical` | red |
| any other name | the usual colour of the value |

The panels apply the colour of a threshold in these places:

| kind | the part that takes the colour | the usual colour |
|---|---|---|
| `stat` | The digits of the number and its small chart. | the colour of the series |
| `gauge` | The bar. | the colour of the series |
| `bargauge` | The bar. | the colour of the series |
| `table` | The digits of each number. | grey |
| `top` | The digits of each number of the column that the field `sort` names, and of each column that `ranges` names. | grey |
| `grid` | The whole small chart of a part, and the digits of a value part. | the colour of the series of the theme for a chart, and the colour of ordinary text for a value |

The panels `timeseries`, `strip`, and `row` read no threshold, and the program
rejects a `[[panel.threshold]]` table on each of them. The unit of a number takes
no colour of a threshold, unless the panel states `unit_color`. The section
[Colour of the unit](#colour-of-the-unit) states that rule.

The guide
[Colour a value that reaches a bound](../how-to/colour-a-value-that-reaches-a-bound.md)
adds thresholds to a panel.

## Gradient of a number

A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` can state
the field `gradient`. The part of the panel that takes the colour of a
threshold then takes the colour of the gradient at the value. The table above
lists that part for each kind.

- The gradient divides a range of values. The fields `min` and `max` of the
  panel give the range. A panel that states neither takes the range that the
  data source attached to the column. A column with no range takes the
  smallest and the largest value of its data, with zero added.
- A table panel and a top panel also read the field `ranges`, which gives a
  named column a range of its own. The entry wins over `min` and `max` for
  that column. The pages [Table panel](panels/table.md#range-of-each-column)
  and [Top panel](panels/top.md#range-of-the-gradient) state the rules.
- A gradient colours the digits of the number of a bar gauge. A threshold
  colours the bar of a bar gauge alone. A panel with no gradient writes the
  number in the colour of the text.
- A top panel colours the numbers of the column that its field `sort` names,
  and of each column that `ranges` names. A key of the sort moves no colour.
  Every other column keeps the colour of its data source.
- The default gradient holds green, yellow, and red, in three equal parts of
  the range. A value that is equal to a level takes the colour above that
  level.
- A value below the range takes the first colour, and a value above the range
  takes the last colour.
- A panel that states a gradient reads no threshold. The program rejects a
  panel that states a gradient and a `[[panel.threshold]]` table. The gradient
  wins over the thresholds that a data source attached to a column.
- An identifier keeps its usual colour, as it does under a threshold. A value
  that is not there keeps its colour too.
- A panel that states `bits = true` states `min`, `max`, and the levels of the
  gradient in bits.

The page [Dashboard file](dashboard-file.md#field-gradient) lists the keys of
a gradient. The guide
[Colour a number by its value](../how-to/colour-a-number-by-its-value.md) adds
a gradient to a panel.

## Colour of the unit

A number and its unit form one text, for example `53°C`. The unit is the part
of the text after the digits. It is one of these:

- `°C` or `%`;
- the letter of the scale, or the unit of a count of bytes;
- the suffix `/s` of a rate;
- the letter `h` of a long duration.

The colons of a duration in the form `H:MM:SS` belong to the digits. A gradient, a threshold,
or the colour of the series colours the digits. The unit takes the colour of
plain text.

The field `unit_color` changes that rule. It has two values:

| value | the colour of the unit |
|---|---|
| `false`, which is the default | The unit takes the style of plain text. That style is the style that the same place gives to a number that has no colour of its own. |
| `true` | The unit takes the colour of the digits. |

- A panel of the kind `stat`, `gauge`, `bargauge`, `table`, or `top` can state
  the field. A part of the kind `value` of a grid panel can state it too. The
  grid panel itself cannot state it.
- The field changes the style of the unit alone. It does not change the symbol
  of any cell, the width of a text, or the place of a text. It does not change
  the rule that shortens a number to fit a column. It does not change the
  colour of a bar, a chart, a label of an axis, a legend, a header, or the
  title bar.
- A stat panel draws the large digits in the colour, and it draws the unit
  beside them in plain text. The small form follows the same rule. The small
  chart of a tile does not change.
- A number with no unit has no part to colour. The symbol `—` is not a unit,
  and it keeps its style.
- A gauge draws its number on the bar, and it decides the colour of each cell of
  the number by itself:
  - A cell on the filled part of the bar takes a dark or a light foreground, by
    the colour of the bar. It keeps the colour of the bar as its background.
    The digits and the unit both take that foreground, and the field
    `unit_color` changes nothing there. The fields `bar_text_dark` and
    `bar_text_light` of the theme state the two colours. Their defaults are
    black and white.
  - The program chooses the foreground by the relative luminance of the bar, as
    WCAG 2.1 defines it. A bar with a luminance above 0.179 takes dark text.
    A bar with a lower luminance takes light text. A named colour and an
    indexed colour take the RGB value of the default palette of the program
    `xterm`. The colour `DarkGray` takes light text, and the colour `Reset`
    takes light text.
  - A digit on the empty part takes the colour of the bar.
  - A unit on the empty part takes the colour of plain text when the field is
    `false`. It takes the colour of the bar when the field is `true`.
  - A number can stand over the end of the filled part. The digits can then
    take the dark or light foreground while the unit takes the colour of plain
    text.
- The value `false` is not an error on any panel. The program returns an error
  for the value `true` on a panel that colours no number. The page
  [Dashboard file](dashboard-file.md) lists the errors.
- The built-in dashboard of floc states no `unit_color`, so each unit takes the style of
  plain text.

A program that embeds a panel sets the field `unit_color` of `PanelOptions` to
`true` to draw the unit in the colour of the digits.

The guide [Colour a number by its value](../how-to/colour-a-number-by-its-value.md#colour-the-unit-too)
shows how to set the field. The decision record
[ADR 0129](../../contributor/adr/0129-the-unit-of-a-number-takes-the-colour-of-plain-text-and-a-panel-can-colour-it.md)
states why the default is `false`. The decision record
[ADR 0134](../../contributor/adr/0134-the-number-of-a-gauge-is-dark-where-it-stands-on-the-filled-part-of-the-bar.md)
states why the number of a gauge has its own foreground on the filled part of
the bar. The decision record
[ADR 0145](../../contributor/adr/0145-the-text-on-a-gauge-bar-is-dark-or-light-by-the-colour-of-the-bar.md)
states how the program chooses a dark or a light foreground.

## Symbol for a value that a panel cannot show

The symbol `—` stands in the place of a number that a panel cannot show. The
symbol is not a mark of punctuation.

| kind | the condition |
|---|---|
| `stat` | The number that the step returns is not finite. The sum of two very large numbers is an example. |
| `stat` | The number does not fit its tile. The panel never cuts a number. |
| `table`, `top` | The cell holds a hole, or a value that is not finite. |
| `table`, `top` | The number does not fit its column, and no form of it with fewer decimal places fits. The panel never cuts a number. |
| `table` | A frame holds fewer rows than another frame. The symbol fills the cells above the rows of the shorter frame. |
| `top` | A frame holds no column for a header that another frame holds. |
| `grid` | A value part finds no series for the value of the label, or the last number is a hole. |
| `grid` | The number does not fit the width of its value part. The panel rounds first, and it never cuts a number. |

A table panel and a top panel first drop decimal places from a number that does
not fit its column. They drop one place at each step, down to no place, and they
draw the first text that fits. The number `12.3M` in a column of 4 cells shows
`12M`. The panel keeps every digit of the whole part, the letter of the scale,
the sign, and the unit. The number `855MiB` in a column of 5 cells shows `—`,
because its form with no decimal place is still `855MiB`. An identifier never
loses a decimal place. A stat panel, a gauge, a bar gauge, and a chart keep the
decimal places that the format gives.

The gauge panel and the bar gauge panel drop a series whose number is not
finite, so they never draw the symbol.

## Pages that give the reason

- [Architecture decision record 0007](../../contributor/adr/0007-the-settings-of-a-panel-win-over-the-column.md)
  states why the field of a panel replaces the value of the column.
- [Architecture decision record 0100](../../contributor/adr/0100-a-panel-can-show-a-count-of-bytes-in-bits.md)
  states why a panel can write a count of bytes in bits.
- [Architecture decision record 0083](../../contributor/adr/0083-a-column-can-hold-identifiers.md)
  states why a column can hold identifiers.
- [Architecture decision record 0189](../../contributor/adr/0189-the-column-cputime-holds-seconds-and-the-unit-duration-writes-them-as-h-mm-ss.md)
  states why the unit `duration` exists, and why the column `cputime` holds
  seconds.
- [The panels](panels/README.md) lists the fields that each kind reads.
