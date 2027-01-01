# See every row of a table panel or a top panel

This guide shows the rows that a table panel or a top panel cannot hold. A
list of the processes often holds more rows than the panel shows. The panel
then draws a scroll bar in its right border. Four keys, the wheel of the mouse,
and the scroll bar move the view.

## Move the view with the keys

1. Press `Tab` until the cyan border reaches the panel.
2. Press `PgDn` to move the view down by one page, or `PgUp` to move it up.
3. Press `End` to show the last rows, or `Home` to show the first rows.

One page is the number of rows that the panel shows. The arrow keys still move
the time range, and not the rows.

## Move the view with the mouse

1. Put the pointer over the panel.
2. Turn the wheel. Each step moves the view by 3 rows.

The wheel moves the panel under the pointer, so you need not select it first.
The scroll bar also moves the view, and it selects the panel:

- Click the button `▲` or `▼` to move the view by one row.
- Click the track above or below the thumb to move the view by one page.
- Drag the thumb to move the view with the pointer.

## Return to the newest rows

A view that you moved keeps its place when new data arrives.

1. Press `Tab` until the cyan border reaches the panel.
2. Press the key for the order of the panel:
   - Press `End` on a table panel in the order of the data. The view then shows
     the newest rows.
   - Press `Home` on a top panel, or on a table panel in the order of a column.
     The view then shows the first rows of that order.

The view now follows each new answer again. A move to those rows with the wheel
or the scroll bar does the same.

## Leave the mouse to the terminal

The program captures the mouse, so a drag no longer selects text in the
terminal. Start the program with the option `--no-mouse` to leave the mouse to
the terminal:

```
thunderbox --no-mouse my-dashboard.toml
```

The variable `THUNDERBOX_NO_MOUSE=1` does the same. The keys still move the
view.

## Try the keys and the mouse on test data

1. Write this text into the file `rows.toml`. It reads the data source testdata,
   so it works on each machine:

   ```toml
   title = "scroll"
   refresh = "1s"

   [time]
   from = "now-2m"
   to = "now"

   [source.test]
   kind = "testdata"

   [[panel]]
   title = "cores"
   kind = "table"
   unit = "percent"
   decimals = 1
   grid = { x = 0, y = 0, w = 12, h = 10 }

   [[panel.target]]
   source = "test"
   expr = "cpu.cores"
   legend = "core {{core}}"

   [[panel]]
   title = "processes"
   kind = "top"
   sort = "cpu"
   grid = { x = 12, y = 0, w = 12, h = 10 }

   [[panel.target]]
   source = "test"
   expr = "processes"
   ```

2. Run the program:

   ```
   thunderbox rows.toml
   ```

3. Put the pointer over the panel `cores`, and turn the wheel up by one step.
   The bottom border now counts the newer rows below the view.
4. Click the button `▼` at the bottom of the right border of the panel
   `processes`. The view moves down by one row.

![A terminal of 100 columns holds a table panel at the left and a top panel at the right. The wheel moves the rows of the table panel up, and its top border counts the rows above the view. A click on the button ▼ moves the top panel down by one row. The key PgDn shows its last page. The key End shows the newest rows of the table panel again.](../../media/scroll.gif)

At the start, the panel `cores` shows the newest rows of the last 2 minutes. The
panel `processes` shows the busiest processes. In the picture, the top border of
each panel counts the rows above its view, and the bottom border counts the rows
below it. The list of processes is invented, so the picture shows no data of a
real machine.

## Pages for the facts and the reasons

- [The table panel](../reference/panels/table.md#rows-that-do-not-fit) states
  the scroll bar, the counts, and the place of the view.
- [The top panel](../reference/panels/top.md#rows-that-do-not-fit) states the
  same rules for a top panel.
- [The command line](../reference/command-line.md#mouse) states each action of
  the mouse, and the option `--no-mouse`.
- [Architecture decision record 0194](../../contributor/adr/0194-the-mouse-and-the-keys-of-the-page-move-the-rows-of-a-table-panel-or-a-top-panel.md)
  states the reasons.
