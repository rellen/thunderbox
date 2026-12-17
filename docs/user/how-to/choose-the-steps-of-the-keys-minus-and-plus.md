# Choose the steps of the keys - and +

This guide gives a dashboard its own steps of the width of the time range. The
key `-` makes the time range wider, to the next step. The keys `+` and `=` make
it narrower, to the step before. A dashboard with no field `range_steps` takes
the default steps: 1m, 2m, 5m, 10m, 15m, 20m, 30m, 1h, 2h, 4h, 6h, 8h, 12h, 1d,
2d, 3d, 5d, and 7d.

## State a list of widths

1. Add the field `range_steps` at the top of the dashboard file, above the
   first table:

   ```toml
   title = "steps"
   range_steps = ["1m", "5m", "15m", "1h", "1d"]
   ```

2. Write the widths from the narrowest to the widest.
3. Run the program with your dashboard file.
4. Press `-` and `+`. The title bar names the time range after each key.

This dashboard file is a complete example. It reads the test data, so it needs
no other program:

```toml
title = "steps"
refresh = "1s"
range_steps = ["1m", "5m", "15m", "1h", "1d"]

[time]
from = "now-5m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "wave"
kind = "timeseries"
grid = { x = 0, y = 0, w = 24, h = 9 }

[[panel.target]]
source = "test"
expr = "sine"
```

![The title bar of a dashboard with five steps. The key minus moves the range from 5 minutes to 15 minutes, 1 hour, 1 day, and 2 days. The key plus then moves it to 1 day, 1 hour, 15 minutes, 5 minutes, 1 minute, and 30 seconds.](../../media/range_steps.gif)

The picture starts at 5 minutes, which is a step. The key `-` goes to 15
minutes, 1 hour, and 1 day. 1 day is the widest step, so the next key `-`
doubles the width to 2 days. The key `+` then goes to 1 day, 1 hour, 15
minutes, 5 minutes, and 1 minute. 1 minute is the narrowest step, so the last
key `+` halves the width to 30 seconds.

## Use the powers of two

The name `"powers_of_two"` gives the steps 1m, 2m, 4m, 8m, 16m, 32m, 64m, and
so on. Each step is two times the step before it:

```toml
range_steps = "powers_of_two"
```

The last step is the widest such width that is not wider than 3650 days.

## Know what each key does

- A width between two steps goes to the next step in the direction of the
  key. With the default steps, the key `-` goes from 3 minutes to 5 minutes,
  and the key `+` goes from 3 minutes to 2 minutes.
- Past the widest step, the key `-` doubles the width, up to 3650 days. Past
  the narrowest step, the key `+` halves the width, down to 1 second.
- A width past an end is not a step. The key in the other direction therefore
  goes to the step at that end. With the list above, the key `+` goes from 4
  days to 1 day, and not to 2 days.
- The keys keep the mode of the range, as the keys `Left` and `Right` do. They
  hold the later end still.
- The key `0` returns the time range of the table `[time]`, also when that
  range is not a step.

The program returns an error for a list that is empty, that is not in order,
or that holds one width two times. It also returns an error for a width of
less than 1 second, or of more than 3650 days. It writes the error before it
opens the terminal.

## Pages for the facts and the reasons

- [The dashboard file](../reference/dashboard-file.md#field-range_steps)
  states each value of the field and the text of each error.
- [Time ranges](../reference/time-ranges.md#steps-of-the-width) states the
  rules of the steps.
- [The command line](../reference/command-line.md#rules-of-the-keys-of-the-time-range)
  states every rule of the keys of the time range.
- [ADR 0190](../../contributor/adr/0190-the-keys-minus-and-plus-move-the-width-of-the-time-range-along-a-list-of-steps.md)
  states the reason for each rule.
