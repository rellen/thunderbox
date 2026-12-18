# Put a space or a corner beside each panel title

This guide puts padding on each side of the title of every panel. By default,
the title starts in the cell after the top-left corner of the border, as in
`╭cpu─────╮`. The field `title_padding` changes that.

## Choose a form

1. Open your dashboard file.
2. Add the field `title_padding` at the top of the file, above the first table.
3. Give the field one of these values:

   | value | the top line of a panel with the title `cpu` |
   |---|---|
   | `"none"` | `╭cpu─────╮` |
   | `"space"` | `╭ cpu ────╮` |
   | `"corners"` | `╭─╮cpu╭───╮` |
   | `"square"` | `╭─┐cpu┌───╮` |
   | `{ left = "┤ ", right = " ├" }` | `╭─┤ cpu ├──╮` |

4. Run the program with your dashboard file.

The value `"corners"` gives round corners, and the value `"square"` gives
square corners. The built-in dashboard of floc uses `"corners"`.

This dashboard file uses the value `"square"`:

```toml
title = "titles"
refresh = "1s"
title_padding = "square"

[source.machine]
kind = "sysinfo"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "machine"
expr = "cpu"

[[panel]]
title = "cpu now"
kind = "stat"
unit = "percent"
decimals = 0
grid = { x = 12, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "machine"
expr = "cpu"

[[panel]]
title = "memory"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 18, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "machine"
expr = "memory"
```

![Three panels stand under the rule `title_padding = "square"`. A square corner stands on each side of each title.](../../media/title_padding.gif)

In this picture, the titles `cpu`, `cpu now`, and `memory` each stand between a
square top-right corner and a square top-left corner. The
picture reads the data source testdata, so it shows no data of your machine.

## Choose your own characters

Use a table with the keys `left` and `right` to choose the characters. Both
keys are necessary. Each key holds 1 to 4 characters, and no control
character.

```toml
title_padding = { left = "┤ ", right = " ├" }
```

The program keeps one cell of the border line before your left text. A left
text that starts with a space keeps no such cell.

## Draw a line through the title bar

The title bar is the first row of the screen. The field `title_bar_line` draws a
line through it, to separate each text of the bar from the next text. By default, the bar
takes the form of the field `title_padding`. The built-in dashboard of floc states
`title_padding = "corners"`, so its bar draws corners.

1. Open your dashboard file.
2. Add the field `title_bar_line` at the top of the file, beside `title_padding`.
3. Give the field one of these values:

   | value | the title bar |
   |---|---|
   | `"none"` | `thunderbox  now-2m to now          14:03:22 UTC` |
   | `"space"` | `─ thunderbox ─ now-2m to now ────── 14:03:22 UTC ─` |
   | `"corners"` | `─╮thunderbox╭─╮now-2m to now╭──────╮14:03:22 UTC╭─` |
   | `"square"` | `─┐thunderbox┌─┐now-2m to now┌──────┐14:03:22 UTC┌─` |
   | `"tees"` | `─┤thunderbox├─┤now-2m to now├──────┤14:03:22 UTC├─` |
   | `"vertical"` | `thunderbox │ now-2m to now          │ 14:03:22 UTC` |
   | `{ left = "┤ ", right = " ├" }` | `─┤ thunderbox ├─┤ now-2m to now ├───┤ 14:03:22 UTC ├─` |

4. Run the program with your dashboard file.

Use the value `"none"` to keep a plain bar above panels with padded titles:

```toml
title_padding = "square"
title_bar_line = "none"
```

A bar that draws a line needs more cells, so a text of the bar leaves sooner on
a narrow terminal. The first row of the picture above is a title bar. It draws
the form `"square"`, because that dashboard states no `title_bar_line`.

## Know the limits of the field

- The field applies to every panel that has a border. No panel states it for
  itself.
- A space takes the style of the title. Each other padding character takes the
  style of the border, also for the panel that has the selection.
- A title that does not fit with its padding draws with no padding. A title that
  still does not fit is cut at the right corner.
- A title that is empty takes no padding.
- A row panel has no border, so the field does not reach it.
- The program rejects a name that is not `"none"`, `"space"`, `"corners"`, or
  `"square"`. It also rejects a table with another key, a table that omits a key, and a text
  of no character or of more than 4 characters.

## Pages for the facts and the reasons

- [The dashboard file](../reference/dashboard-file.md#field-title_padding) states
  the field and its errors.
- [The dashboard file](../reference/dashboard-file.md#field-title_bar_line) also
  states the field `title_bar_line` and its errors.
- [The panels](../reference/panels/README.md) state the border of a panel.
- [The crates](../reference/crates.md) state the field `title_padding` of
  `Theme`, for a program that holds a panel of its own.
