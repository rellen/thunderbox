# Show one panel on the whole screen

This guide shows one panel alone, on the whole area of the panels, and it
returns to the dashboard. The full screen is the state in which one panel fills
that area. A chart on the full screen draws more points, because it is wider.
The title bar, the row of the variables, and the status row keep their rows.

## Show the selected panel

1. Press `Tab` until the cyan border reaches the panel.
2. Press `z`.

The panel fills the area between the title bar and the status row. The status
row then starts with `esc back`, which names the key that returns.

![A dashboard of four panels. The key z shows the chart load on the whole area, and the status row starts with esc back. The key Tab then shows the gauge memory, and the key Esc shows every panel again.](../../media/full_screen.gif)

In the picture, the chart `load` holds two thirds of the width of the dashboard.
On the full screen it takes the whole width, and it draws more points. The
status row ends with `z full screen` in the dashboard.

On a wide terminal, the status row of the dashboard ends with the hint
`z full screen`. The row shows the hint only while it fits.

## Show another panel

On the full screen, these keys change the panel:

- Press `Tab` to show the next panel.
- Press `Shift+Tab` to show the panel before.

The two keys skip each row panel, because a row panel shows no data. They also
skip each panel that a collapsed row panel hides. The key `z` does nothing
while the selection holds a row panel.

## Return to the dashboard

1. Press `Esc` or `z`.

Every panel returns, and each one shows the data that it held. The cyan border
stays on the last panel that the full screen showed. The program does not
stop.

In the dashboard, the key `Esc` opens the dialog that asks whether to stop the
program. On the full screen, the key `q` opens that dialog, and the key
`Ctrl+C` stops the program at once.

## Use the other keys

Each other key keeps its work on the full screen:

- The keys of the time range move or scale the window of the panel.
- The key `r` runs the query of the panel again.
- The key `m` changes the glyph of a chart.
- The keys `v`, `[`, and `]` change a variable.

A new time range or a new value of a variable returns every panel to
`loading…`. Each panel then fills with its data again.

## Show a panel that a small terminal cannot hold

A terminal that is too small for a panel leaves the place of that panel empty.
The full screen gives that panel the whole area:

1. Press `Tab` until the selection reaches the empty place. The cyan border is
   not visible there, because thunderbox draws no part of the panel.
2. Press `z`.

The panel fills the area, and it asks its data source for its data. The status
row then counts the panels of the full screen alone. It names a panel only when
the whole area is under 3 cells high or 3 cells wide.

## Bind the keys in your own program

A program that holds a thunderbox dashboard binds the keys itself. The function
`full_screen_key` of the crate `thunderbox-dashboard` holds the rule of the keys
`z`, `Esc`, `Tab`, and `Shift+Tab`. Pass each key to it before the view. Pass
its answer to the runtime, and pass a new panel to the view:

```rust
let snapshot = dash.snapshot();
if let Some(full) = full_screen_key(key, view.selected(), dash.dashboard(), &snapshot) {
    dash.set_full_screen(full);
    if let Some(panel) = full {
        view.select(panel);
    }
}
```

The example `crates/thunderbox-dashboard/examples/full_embed.rs` holds this
step. The function asks for nothing in the dashboard when the key is `Esc`, so
your program can stop on that key there.

## Pages for the facts and the reasons

- [The command line](../reference/command-line.md#rules-of-the-keys-of-the-full-screen)
  lists the rules of the keys and the texts of the status row.
- [The crates](../reference/crates.md) lists the items of the crate
  `thunderbox-dashboard`.
- [ADR 0139](../../contributor/adr/0139-a-key-shows-the-selected-panel-on-the-whole-screen.md)
  records the decision and the designs that the project rejected.
