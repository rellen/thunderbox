#!/usr/bin/env python3
"""Record a thunderbox program and write an asciinema cast file.

The script starts a program inside a pseudo-terminal, sends a list of keys to
it, and writes what the program draws. The output is a cast file in the
asciinema format, version 2. The `agg` program turns that file into a GIF.

The script needs no recorder program. It writes the cast file itself, because
the format holds a header line and then one line for each piece of output.

Run the script like this:

    python3 scripts/record-demo.py app demo.cast

The first argument names the scene. Each scene names its own program and its
own list of keys. The scenes are these:

    app             The program floc, over the layout of the dashboard that it
                    holds, with the data source testdata.
    built_in        The program thunderbox with no file. It shows the dashboard
                    inside it, which reads the data source testdata alone.
    panel_embed     The example that draws one panel.
    full_embed      The example that holds a whole dashboard.
    own_source      The example that holds a data source of its own.
    stack_none      Two charts in one column, under no rule.
    stack_column    The same two charts, under the rule `align = "column"`.
    too_small       A terminal that is too small for one panel of its dashboard.
    gradient        Four charts of one series that colour each cell by its
                    height.
    grid            The grid panel alone, with one cell for each core.
    grid_borders    Four grid panels that draw lines between their cells, a
                    frame, and a box round each cell.
    rows            The row panels, which collapse and expand.
    bits            Two panels that draw one rate, the first in bytes and the
                    second in bits.
    title_padding   Three small panels whose titles stand between two square
                    corners, under the rule `title_padding = "square"`.
    diverging_chart One diverging chart, with a download above its zero line
                    and an upload below it.
    stacked_chart   The file dashboards/stacked.toml: a stacked chart of the
                    share of user code and of system code, the same two series
                    with no stack, and a stacked chart of three series.
    confirm_quit    The dialog that asks the person to confirm before the
                    program stops.
    not_a_terminal  The program with its standard output sent to a file.
    unknown_option  The program with an option that it does not know.
    help            The program with the option `--help`.
    wrong_unit      A dashboard with a panel that states the unit "byte".
    zero_refresh    A dashboard that states `refresh = "0s"`.
    threshold_chart A dashboard with a time series panel that states a
                    threshold.
    reduce_chart    A dashboard with a time series panel that states the field
                    reduce.
    row_unit        A dashboard with a row panel that states the field unit.
    max_percentile  Two charts of one rate in a fixed window. The second chart
                    states `max_percentile = 90`, so its spike draws at the top.
    groups          A chart of the network that states `group_by`. The key
                    Enter opens the menu of its groups, and the arrows and
                    Enter choose an interface.
    range_steps     A dashboard that states five steps. The keys - and +
                    move the width of the time range along them.
    scroll          A table panel and a top panel that hold more rows than
                    they show. The wheel, the buttons of the scroll bar, and
                    the keys PgDn and End move their rows.
    range_row       Two gauges with 2 rows inside the border. The second gauge
                    states `range_row = false`, so its bar takes both rows.

A scene can also hold a dashboard of its own. The script writes that dashboard
to a file, and it gives the path of that file to the program.

A scene can hold the key `output` with the value `file`. The script then sends
the standard output of the program to a new temporary file. The program keeps
the pseudo-terminal for its input and for its error output. After the
recording, the script prints the size of that file and deletes the file. The
script returns 1 when the file is not empty, because the picture would then
show a fault of the program.

A scene can hold the key `args`, a list of arguments. The script gives these
arguments to the program before the path of the dashboard. A scene that holds no
`args` key gives the program the path of the dashboard alone.

A scene can hold the key `file_name`. The script then writes the dashboard into
a new temporary directory, under that name. It starts the program inside that
directory, and it gives the program the bare file name. A message of the program
then names that file name, and it names no temporary path. A scene that holds no
`file_name` key gets a temporary file with a random name.

The script accepts these options:

    --cols N       The width of the terminal.
    --rows N       The height of the terminal.
    --program P    A program to run in place of the one that the scene names.
    --no-load      Record the scene without the work that a scene asks for.

No picture shows data of the machine that records it. Each scene therefore reads
the data source testdata, or data that its program makes itself. The script
stops before it records a scene that can read this machine. The function
`machine_fault` holds that guard, and it reads the program that runs. The
program floc with no dashboard reads this machine, and the program thunderbox
with no dashboard reads test data alone. ADR 0203 in docs/contributor/adr
records the rule.

This command checks the guard and each scene, and it needs no build:

    python3 scripts/record-demo.py --selftest

A scene can still ask the script to give the machine work to do. See the `load`
key of a scene, and the `start_load` function. No scene asks for it today.
"""

import argparse
import codecs
import contextlib
import fcntl
import json
import os
import pathlib
import pty
import select
import signal
import struct
import subprocess
import sys
import tempfile
import termios
import time
import tomllib

# The dashboard that the two scenes of the stack draw.
#
# The two panels hold the same columns of the grid, so they stand one above the
# other. The first panel shows a share of use, and it writes a label such as
# `84%`. The second panel shows a rate, and it writes a label such as `100B/s`.
# The second chart therefore starts further to the right, and the two axes of
# time start at different cells. The `align` field of the dashboard states the
# rule that answers that. The word `ALIGN` below holds the place of the line
# that states the rule.
STACK_DASHBOARD = """
title = "stack"
refresh = "1s"
ALIGN
[time]
from = "now-30s"
to = "now"

[source.machine]
kind = "testdata"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 24, h = 8 }
[[panel.target]]
source = "machine"
expr = "random_walk"

[[panel]]
title = "network in"
kind = "timeseries"
unit = "bytes/s"
grid = { x = 0, y = 8, w = 24, h = 8 }
[[panel.target]]
source = "machine"
expr = "sine"
"""


def stack_dashboard(align):
    """Returns the dashboard of a stack scene, under this rule.

    The `align` argument holds the value of the `align` field, or `None` for a
    dashboard that states no rule.
    """
    line = "" if align is None else f'align = "{align}"'
    return STACK_DASHBOARD.replace("ALIGN", line)


# The dashboard of the time_labels scene. It is the dashboard of the how-to
# guide "Give a chart the room of its axis". The first chart keeps the time
# labels below the line of the axis of time. The second chart and the third
# chart state `time_labels = "in the line"`, so each plot takes the row below
# the line. The fourth chart states `time_labels = "inside"`, so its plot takes
# both rows, and the line and the labels stand over its last row. The title of
# a panel names its axis and the place of its labels.
TIME_LABELS_DASHBOARD = """
title = "time labels"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "full, below"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "full, in the line"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
time_labels = "in the line"
grid = { x = 6, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside, in the line"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
time_labels = "in the line"
grid = { x = 12, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside, inside"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
time_labels = "inside"
grid = { x = 18, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
"""


# The dashboard of the axis_inside scene. It holds three time series panels. The
# first two panels state the field `axis` and the place `none` of the field
# `time_labels`, so they draw no time axis. The third panel states `axis =
# "inside"` and no `time_labels`, so it draws the time axis below its plot. The
# title of the third panel keeps its old name. Each chart holds a sine over the
# fixed range from 0 to 100, so the two labels read `100%` and `0%`.
AXIS_INSIDE_DASHBOARD = """
title = "axis"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "inside"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
time_labels = "none"
grid = { x = 0, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside right"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside right"
time_labels = "none"
grid = { x = 8, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "inside with time"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
axis = "inside"
grid = { x = 16, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
"""


# The dashboard of the app scene. It is the dashboard inside the program, with
# the data source testdata in place of sysinfo. The file app_scene.toml holds
# the changes, and the test of the allocations of a frame reads the same file.
# The function `main` checks that the result reads no data of this machine.
ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_DASHBOARD = (
    ROOT / "crates" / "thunderbox" / "src" / "floc.toml"
).read_text(encoding="utf-8")
APP_SCENE = ROOT / "crates" / "thunderbox-dashboard" / "tests" / "app_scene.toml"


def apply_changes(text, path):
    """Return the text after each change of the file at `path`.

    Each table of the list `replace` replaces each place of its text `from`
    with its text `to`. The function stops the script when a text `from` is
    not in the text, because the dashboard then changed under the file.
    """
    with path.open("rb") as file:
        changes = tomllib.load(file)["replace"]
    for change in changes:
        if change["from"] not in text:
            sys.exit(f"{path}: the text {change['from']!r} is not in the dashboard.")
        text = text.replace(change["from"], change["to"])
    return text


APP_DASHBOARD = apply_changes(DEFAULT_DASHBOARD, APP_SCENE)

# The dashboard of the grid scene. It is the dashboard of the how-to guide
# `Show one row of small charts for each core`, with the data source testdata in
# place of sysinfo. The source holds 10 series, so the grid shows 10 cores. The
# scene is 10 rows high, so the grid has 7 rows and takes 2 columns.
GRID_DASHBOARD = (
    pathlib.Path(__file__).resolve().parent.parent / "dashboards" / "grid.toml"
).read_text(encoding="utf-8").replace(
    '[source.machine]\nkind = "sysinfo"\nhistory = "24h"',
    '[source.machine]\nkind = "testdata"\nseed = 7\nseries = 10',
)

# The dashboard of the grid_borders scene. Four grid panels read the same query
# of the data source testdata, which holds 6 series, so each panel draws 6
# cells in 3 columns. The title of a panel names its keys of the field `border`
# (ADR 0125). A part of a cell is a label, a chart, and a value, so a cell
# stays narrow.
GRID_BORDERS_PARTS = """
[[panel.target]]
name = "load"
source = "machine"
expr = "cpu.cores"
[[panel.part]]
kind = "label"
text = "C{{core}}"
[[panel.part]]
kind = "chart"
target = "load"
min = 0.0
max = 100.0
gradient = true
[[panel.part]]
kind = "value"
target = "load"
unit = "percent"
decimals = 0
min = 0.0
max = 100.0
gradient = true
"""


def grid_borders_panel(title, border, x, y, h):
    """Returns the text of one grid panel of the grid_borders scene.

    `title` names the keys of the border. `border` holds the text of the field
    `border`. The panel stands at the cell `x` and `y` of the grid, it is 12
    cells wide, and it is `h` cells high.
    """
    return (
        "\n[[panel]]\n"
        f'title = "{title}"\n'
        'kind = "grid"\n'
        'by = "core"\n'
        "columns = 3\n"
        f"border = {border}\n"
        f"grid = {{ x = {x}, y = {y}, w = 12, h = {h} }}\n"
        + GRID_BORDERS_PARTS
    )


GRID_BORDERS_DASHBOARD = (
    'title = "grid borders"\n'
    'refresh = "1s"\n'
    '\n[source.machine]\nkind = "testdata"\nseed = 7\nseries = 6\n'
    + grid_borders_panel("columns, join", "{ columns = true, join = true }", 0, 0, 5)
    + grid_borders_panel("columns, rows", "{ columns = true, rows = true }", 12, 0, 5)
    + grid_borders_panel("cells", "{ cells = true }", 0, 5, 8)
    + grid_borders_panel(
        "columns, rows, outer", "{ columns = true, rows = true, outer = true }", 12, 5, 8
    )
)

# The dashboard of the variables scene. The repository ships this dashboard, so
# the scene draws the same screen that a person reads.
VARIABLES_DASHBOARD = (
    pathlib.Path(__file__).resolve().parent.parent / "dashboards" / "variables.toml"
).read_text(encoding="utf-8")

# The dashboard of the rows scene. The repository ships this dashboard, so the
# scene draws the same screen that a person reads.
ROWS_DASHBOARD = (
    pathlib.Path(__file__).resolve().parent.parent / "dashboards" / "rows.toml"
).read_text(encoding="utf-8")

# The steps that both scenes of the stack follow. The scenes send only the keys
# that stop the program, so a reader compares two pictures that differ in one
# thing only.
STACK_STEPS = [
    # The window holds 30 seconds. The scene waits a little longer than that,
    # so the store of samples fills the window, and then both charts move.
    (34.0, ""),
    (0.4, "q"),  # Open the dialog that asks whether to stop the program.
    (0.4, "y"),  # Press y in the dialog. The program stops.
]

# The dashboard of the bits scene.
#
# The two panels draw the same query with the unit `bytes/s`. The first panel
# writes bytes, and its axis ends at `100B/s`. The second panel states
# `bits = true`, so it writes the same rate in bits, and its axis ends at
# `800bit/s`. The data source testdata states its own unit, so a target cannot
# state an input unit here, and the numbers stay below 1000. Both panels read
# testdata, so the scene needs no server and no work on this machine.
BITS_DASHBOARD = """
title = "bits"
refresh = "1s"

[time]
from = "now-30s"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "link in bytes"
kind = "timeseries"
unit = "bytes/s"
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "link in bits"
kind = "timeseries"
unit = "bytes/s"
bits = true
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
"""

# The dashboard of the title_padding scene. It is the dashboard of the how-to
# page `put-a-space-or-a-corner-beside-each-panel-title.md`, with the data source
# testdata in place of sysinfo, so the scene reads no data of this machine.
TITLE_PADDING_DASHBOARD = """
title = "titles"
refresh = "1s"
title_padding = "square"

[time]
from = "now-30s"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "cpu now"
kind = "stat"
unit = "percent"
decimals = 0
grid = { x = 12, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "memory"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 18, y = 0, w = 6, h = 8 }
[[panel.target]]
source = "test"
expr = "ramp"
"""

# The dashboard of the half_bars scene. The four panels read the same query, and
# they differ in one line, which is the field `bar`. The first panel draws full
# bars, so two bars in two rows touch. The other three panels state `half`,
# `third`, and `line`. Each bar of those panels stands in the middle of its row,
# and space separates two bars. All four panels read testdata, so the scene
# needs no server and no work on this machine. The text is the dashboard of the
# page `docs/user/how-to/draw-thin-bars-with-space-between-them.md`.
HALF_BARS_DASHBOARD = """
title = "bars"
refresh = "1s"

[source.test]
kind = "testdata"
series = 4

[[panel]]
title = "full"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "half"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "half"
grid = { x = 12, y = 0, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "third"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "third"
grid = { x = 0, y = 8, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"

[[panel]]
title = "line"
kind = "bargauge"
unit = "percent"
min = 0
max = 100
bar = "line"
grid = { x = 12, y = 8, w = 12, h = 8 }

[[panel.target]]
source = "test"
expr = "random_walk"
legend = "{{series}}"
"""

# The dashboard of the too_small scene.
#
# The three panels stand one above the other, and the first one holds 4 rows of
# the grid against 12 rows for each of the others. The scene runs on a terminal
# of 19 rows, so the panels hold 18 rows. thunderbox gives 2 cells to the first
# panel, and it draws no panel under 3 cells high. It therefore drops that
# panel, it asks the data source of that panel for nothing, and the status row
# counts the panel that it dropped.
#
# The data source is the test data of this project, so the scene needs no server
# and no work on this machine.
TOO_SMALL_DASHBOARD = """
title = "too small"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"
series = 2

[[panel]]
title = "the panel that thunderbox drops"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 0, w = 24, h = 4 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "series {{series}}"

[[panel]]
title = "cpu"
kind = "timeseries"
unit = "percent"
grid = { x = 0, y = 4, w = 24, h = 12 }
[[panel.target]]
source = "test"
expr = "sine"
legend = "series {{series}}"

[[panel]]
title = "network in"
kind = "timeseries"
unit = "bytes/s"
grid = { x = 0, y = 16, w = 24, h = 12 }
[[panel.target]]
source = "test"
expr = "ramp"
legend = "series {{series}}"
"""

# The dashboard of the scene `full_screen`.
#
# The dashboard holds four panels over the data source testdata. The first
# panel is a stat panel, so the first key Tab of the scene selects the chart
# beside it. The scene shows that chart on the whole area, and then the gauge
# that follows it.
FULL_SCREEN_DASHBOARD = """
title = "full screen"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"
series = 2

[[panel]]
title = "load now"
kind = "stat"
unit = "percent"
grid = { x = 0, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "series {{series}}"

[[panel]]
title = "load"
kind = "timeseries"
unit = "percent"
grid = { x = 8, y = 0, w = 16, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "series {{series}}"

[[panel]]
title = "memory"
kind = "gauge"
unit = "percent"
min = 0.0
max = 100.0
grid = { x = 0, y = 8, w = 8, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"
legend = "bank {{series}}"

[[panel]]
title = "network in"
kind = "timeseries"
unit = "bytes/s"
grid = { x = 8, y = 8, w = 16, h = 8 }
[[panel.target]]
source = "test"
expr = "ramp"
legend = "series {{series}}"
"""

# The dashboard of the scene `stacked_chart` is the file of the repository, so
# the picture and the file of the how-to guide show the same panels. Each panel
# reads the data source testdata, so the scene shows no data of this machine.
# ADR 0140 in docs/contributor/adr states the rules of the stacked chart.
STACKED_DASHBOARD = (
    pathlib.Path(__file__).resolve().parent.parent / "dashboards" / "stacked.toml"
).read_text()

# The dashboard of the scene `strip` is the file of the repository, so the
# picture and the file of the how-to guide show the same panels. Each panel
# reads the data source testdata, so the scene shows no data of this machine.
# ADR 0149 in docs/contributor/adr states the rules of the strip panel.
STRIP_DASHBOARD = (
    pathlib.Path(__file__).resolve().parent.parent / "dashboards" / "strip.toml"
).read_text()

# The dashboard of the scene `diverging_chart`.
#
# The one panel draws a diverging chart, which holds a zero line in the middle
# of its plot. The first target draws above that line. The second target states
# `below = true`, so its series draws below the line. Both series read the data
# source testdata, so the scene shows no data of this machine. The data source
# declares the range 0 to 100 for each series, so both sides end at 100.
DIVERGING_DASHBOARD = """
title = "diverging"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
grid = { x = 0, y = 0, w = 24, h = 10 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "download"
[[panel.target]]
source = "test"
expr = "sine"
legend = "upload"
below = true
"""

# The dashboard of the gradient scene.
#
# The four panels draw the same wave of one series, on an axis from 0 to 100.
# The first panel states the default gradient, which draws three bands. The
# second panel states a blend, which changes the colour on each row of cells.
# The third panel states the default gradient too. It is low, so its chart
# holds 2 rows of cells for 3 colours. It keeps the hot colours: it shows
# yellow below red, and it shows no green. The fourth panel holds one row of
# cells, and each character of it takes the colour of its own value. The fixed
# ends of the axis keep each band at one place.
GRADIENT_DASHBOARD = """
title = "gradient"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "steps"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "blend"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 12, y = 0, w = 12, h = 8 }
[panel.gradient]
blend = true
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "steps on two rows"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 8, w = 12, h = 4 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "steps on one row"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 12, y = 8, w = 12, h = 3 }
[[panel.target]]
source = "test"
expr = "sine"
"""


# The dashboard of the small_bars scene.
#
# The grid panel draws one small chart for each of three series, and the stat
# panel draws one number above its small chart. Each chart draws a sine from 5 to
# 95 on a range from 0 to 100. The picture therefore shows the smallest bar of
# each marker (ADR 0212). The dashboard states the marker `block`, and the key `m`
# of the scene selects the arc line.
SMALL_BARS_DASHBOARD = """
title = "small bars"
refresh = "1s"
marker = "block"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"
series = 3

[[panel]]
title = "one bar for each number"
kind = "grid"
by = "series"
columns = 1
grid = { x = 0, y = 0, w = 16, h = 8 }
[[panel.target]]
name = "wave"
source = "test"
expr = "sine"
[[panel.part]]
kind = "label"
text = "S{{series}}"
[[panel.part]]
kind = "chart"
target = "wave"
min = 0.0
max = 100.0
gradient = true
[[panel.part]]
kind = "value"
target = "wave"
unit = "percent"
decimals = 0

[[panel]]
title = "now"
kind = "stat"
unit = "percent"
decimals = 0
min = 0
max = 100
grid = { x = 16, y = 0, w = 8, h = 8 }
[[panel.target]]
source = "one"
expr = "sine"

[source.one]
kind = "testdata"
"""


# The dashboard of the line_markers scene.
#
# The first panel draws one series with a gradient, so each cell of the line
# takes the colour of its row. The second panel draws two series. The later
# series wins each cell that the two series share (ADR 0123). The third panel
# stacks two series, so it draws with braille in place of each line marker (ADR
# 0210). Each panel fixes the ends of the axis, so the lines keep their rows.
LINE_MARKERS_DASHBOARD = """
title = "line markers"
refresh = "1s"

[time]
from = "now-1m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "one series"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
gradient = true
grid = { x = 0, y = 0, w = 12, h = 10 }
[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "two series"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
grid = { x = 12, y = 0, w = 12, h = 10 }
[[panel.target]]
source = "test"
expr = "sine"
legend = "sine"
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "walk"

[[panel]]
title = "stack"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
grid = { x = 0, y = 10, w = 24, h = 10 }
[[panel.target]]
source = "test"
expr = "cpu.user"
legend = "user"
[[panel.target]]
source = "test"
expr = "cpu.system"
legend = "system"
"""

# The dashboard of the scene `max_percentile`.
#
# The two panels draw the same rate. The first panel states no percentile, so
# its axis ends at the round number above the largest value. The second panel
# states `max_percentile = 90`, so its axis ends at 1.2 times the 90th
# percentile, with two significant digits. The spike then draws at the top of
# the second chart, and the top cell of each column of the spike takes the
# colour white. ADR 0157 and ADR 0167 in docs/contributor/adr state the rules.
#
# No query of the data source testdata holds a spike in every window. The
# query `swap.in` has the unit `bytes/s` and no declared limit, as the rate of
# a network has. Its values pass the top of the percentile in some windows
# only. The dashboard therefore names a fixed window of two minutes, from
# 03:44:00 to 03:46:00 UTC on 9 January 2026. That window holds one spike above
# the top. The value of each moment of testdata depends on that moment alone,
# so the scene draws the same spike each time.
MAX_PERCENTILE_DASHBOARD = """
title = "max percentile"
refresh = "1s"

[time]
from = "1767930240000"
to = "1767930360000"

[source.test]
kind = "testdata"

[[panel]]
title = "the largest value"
kind = "timeseries"
unit = "bytes/s"
short = true
grid = { x = 0, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "swap.in"

[[panel]]
title = "the 90th percentile"
kind = "timeseries"
unit = "bytes/s"
short = true
max_percentile = 90
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "swap.in"
"""

# The dashboard of the scene `past_the_top`.
#
# Each of the three panels states a top that its data passes. The panel at the
# left stacks three series of the query `random_walk`. Each series stays between
# 0 and 100, so the sum passes the top of 150 in some columns. The panel at the
# top right fills two series with no stack, and each passes the top of 60. The
# panel at the bottom right diverges, and both sides pass the end of 60. Each
# band and each area fills up to the end of its axis, and no dot lies outside
# a plot. ADR 0192 in docs/contributor/adr states the rule. The dashboard names
# the fixed window of the scene `max_percentile`, so the scene draws the same
# values each time. All panels read the data source testdata, so the scene
# shows no data of this machine.
PAST_THE_TOP_DASHBOARD = """
title = "past the top"
refresh = "1s"

[time]
from = "1767930240000"
to = "1767930360000"

[source.test]
kind = "testdata"

[source.three]
kind = "testdata"
series = 3
seed = 7

[[panel]]
title = "a stack past the top"
kind = "timeseries"
unit = "percent"
min = 0
max = 150
stack_series = true
grid = { x = 0, y = 0, w = 12, h = 16 }
[[panel.target]]
source = "three"
expr = "random_walk"
legend = "walk {{series}}"

[[panel]]
title = "two areas past the top"
kind = "timeseries"
unit = "percent"
min = 0
max = 60
grid = { x = 12, y = 0, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "walk"
[[panel.target]]
source = "test"
expr = "sine"
legend = "sine"

[[panel]]
title = "two sides past the end"
kind = "timeseries"
unit = "percent"
max = 60
grid = { x = 12, y = 8, w = 12, h = 8 }
[[panel.target]]
source = "test"
expr = "random_walk"
legend = "up"
[[panel.target]]
source = "test"
expr = "sine"
legend = "down"
below = true
"""

# The panel user+system of the short_names scene, as a template of its place
# on the grid.
CPU_PANEL = """
[[panel]]
title = "user+system"
kind = "timeseries"
unit = "percent"
min = 0
max = 100
stack_series = true
legend = "border"
time_labels = "in the line"
grid = {{ x = {x}, y = {y}, w = {w}, h = 7 }}
[[panel.target]]
source = "test"
expr = "cpu.user"
legend = ["user", "usr", "u"]
[[panel.target]]
source = "test"
expr = "cpu.system"
legend = ["system", "sys", "s"]
"""

# The panel network of the short_names scene, as a template of its place on the
# grid.
NET_PANEL = """
[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
axis = "inside"
legend = "border"
legend_decimals = 0
time_labels = "none"
grid = {{ x = {x}, y = {y}, w = {w}, h = 7 }}
[[panel.target]]
source = "test"
expr = "ramp"
legend = ["in", "▼"]
[[panel.target]]
source = "test"
expr = "sine"
legend = ["out", "▲"]
below = true
"""

# The dashboard of the short_names scene. It holds the panels user+system and
# network of the built-in dashboard at five widths, over the data source
# testdata. Each target states the shorter names of the built-in dashboard
# (ADR 0165). The legend of each panel takes the first form that fits its
# border. On 79 columns the top row reads ■sys  15% ■usr  14% and
# ■in   0/s ■out  50/s. The bottom row reads ■s ■u, ■▼ ■▲, and ■in ■out. Each
# value takes the width of the widest text of its range (ADR 0166).
# The window stands still, so each run draws the same numbers.
SHORT_NAMES_DASHBOARD = (
    """
title = "short names"
refresh = "1s"
title_padding = "corners"

[time]
from = "1767930240000"
to = "1767930360000"

[source.test]
kind = "testdata"

"""
    + """{cpu_wide}
{net_wide}
{cpu_narrow}
{net_narrowest}
{net_narrow}""".format(
        cpu_wide=CPU_PANEL.format(x=0, y=0, w=12),
        net_wide=NET_PANEL.format(x=12, y=0, w=12),
        cpu_narrow=CPU_PANEL.format(x=0, y=7, w=8),
        net_narrowest=NET_PANEL.format(x=8, y=7, w=7),
        net_narrow=NET_PANEL.format(x=15, y=7, w=9),
    )
)

# The dashboard of the scene `sort`. It holds the panel `processes` of the
# built-in dashboard, with its thresholds and its field `threshold_columns`,
# over the data source testdata. The
# data source answers the query `processes` with a list of invented processes,
# so the scene shows no data of this machine. The panel puts the rows in the
# lazy order of the column `lazy`, as the built-in dashboard does (ADR 0195),
# and the keys of the sort move that order (ADR 0188).
SORT_DASHBOARD = """
title = "sort"
refresh = "1s"

[time]
from = "now-2m"
to = "now"

[source.machine]
kind = "testdata"

[[panel]]
title = "processes"
kind = "top"
sort = "lazy"
threshold_columns = ["cpu"]
grid = { x = 0, y = 0, w = 24, h = 14 }
[[panel.threshold]]
value = 60.0
color = "warning"
[[panel.threshold]]
value = 85.0
color = "critical"
[[panel.target]]
source = "machine"
expr = "processes"
"""

# The dashboard of the scene `scroll`. It is the dashboard of the how-to guide
# `See every row of a table panel or a top panel`. The table panel at the left
# shows the newest rows of the cores of testdata, and the top panel at the
# right shows the first 7 of 12 invented processes. Each panel draws a scroll
# bar in its right border, and it counts the rows above and below its view.
# ADR 0194 in docs/contributor/adr records the rules.
SCROLL_DASHBOARD = """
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
"""


# The dashboard of the scene `column_ranges`. The table panel above shows the
# processes of testdata, with shares of the processor, a CPU time, and a count
# of bytes in one table. The range 0 to 100 of the panel fits the shares, and
# the field `ranges` gives the columns `cputime` and `MemB` a range of their
# own. The top panel below colours the column `cpu` of its field `sort` and the
# column `MemB` that `ranges` names, and a key of the sort moves no colour. ADR
# 0208 in docs/contributor/adr records the rules.
COLUMN_RANGES_DASHBOARD = """
title = "column ranges"
refresh = "1s"

[time]
from = "now-2m"
to = "now"

[source.machine]
kind = "testdata"

[[panel]]
title = "table of the processes"
kind = "table"
gradient = true
min = 0
max = 100
ranges = { cputime = [0, 1000000], MemB = [0, 4000000000] }
grid = { x = 0, y = 0, w = 24, h = 8 }

[[panel.target]]
source = "machine"
expr = "processes"

[[panel]]
title = "top of the processes"
kind = "top"
sort = "cpu"
sortable = ["cpu", "MemB"]
gradient = true
min = 0
max = 100
ranges = { MemB = [0, 4000000000] }
grid = { x = 0, y = 8, w = 24, h = 8 }

[[panel.target]]
source = "machine"
expr = "processes"
"""


def sgr_mouse(button, column, row, release=False):
    """Returns the sequence of one event of the mouse in the SGR form.

    The terminal sends this form after the program asks for the mode
    `ESC [?1006h`. The column and the row count from 1. The button 0 is the
    left button, and the button 64 is one step of the wheel up. A press ends
    with `M`, and a release ends with `m`.
    """
    return f"\x1b[<{button};{column};{row}{'m' if release else 'M'}"


def sgr_click(column, row):
    """Returns a press and a release of the left button at one cell."""
    return sgr_mouse(0, column, row) + sgr_mouse(0, column, row, release=True)


# The dashboard of the scene `range_row`. It is the dashboard of the how-to
# guide `Give the bar of a gauge the row of its range`. The two gauges read the
# same query, and each has 2 rows inside its border on a terminal of 6 rows.
# The first gauge draws its range row, and the second gauge states
# `range_row = false`, so its bar takes both rows. ADR 0199 in
# docs/contributor/adr records the rules.
RANGE_ROW_DASHBOARD = """
title = "meters"
refresh = "1s"

[source.test]
kind = "testdata"

[[panel]]
title = "with the range row"
kind = "gauge"
unit = "percent"
min = 0
max = 100
grid = { x = 0, y = 0, w = 12, h = 4 }

[[panel.target]]
source = "test"
expr = "sine"

[[panel]]
title = "range_row = false"
kind = "gauge"
unit = "percent"
min = 0
max = 100
range_row = false
grid = { x = 12, y = 0, w = 12, h = 4 }

[[panel.target]]
source = "test"
expr = "sine"
"""


# The dashboard of the scene `lazy`. It holds the panel `processes` of the
# built-in dashboard, with its thresholds and its field `threshold_columns`,
# over the data source testdata. The window ends at a fixed moment, so the list of the invented processes stands
# still. At that moment the first six rows of the lazy order are calm, so the
# target of the lift is the low limit 10. The processes `indexer` and `player`
# hold more than 10 percent now, so they move up to the top (ADR 0195). The
# test `the_view_gives_the_field_lift_of_the_panel_to_the_top_panel` of
# crates/thunderbox-dashboard/tests/panels.rs reads the same moment.
LAZY_DASHBOARD = """
title = "lazy"
refresh = "1s"

[time]
from = "1767930932000"
to = "1767931052000"

[source.machine]
kind = "testdata"

[[panel]]
title = "processes"
kind = "top"
sort = "lazy"
threshold_columns = ["cpu"]
grid = { x = 0, y = 0, w = 24, h = 15 }
[[panel.threshold]]
value = 60.0
color = "warning"
[[panel.threshold]]
value = 85.0
color = "critical"
[[panel.target]]
source = "machine"
expr = "processes"
"""

# The dashboard of the scene `range_steps`. It is the dashboard of the how-to
# guide `Choose the steps of the keys - and +`. The field `range_steps` states
# five steps, and the time range starts at the step of 5 minutes. ADR 0190 in
# docs/contributor/adr records the rules.
RANGE_STEPS_DASHBOARD = """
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
"""

# The dashboard of the scene `groups`.
#
# The chart `network` draws the queries of the network of testdata in the form
# of the built-in panel `network`, with its field `legend_decimals`. The legend
# then writes whole numbers (ADR 0173). The chart has the two sums, and one
# series for each of three made-up interfaces. It states `group_by = "interface"`, so it first
# draws the two sums, and the menu of the key Enter lists `all`, `eth0`,
# `tun0`, and `wlan0`. The stat panel stands at the left, so the key Tab moves
# the selection to the chart. ADR 0169 in docs/contributor/adr records the
# rules.
GROUPS_DASHBOARD = """
title = "groups"
refresh = "1s"

[time]
from = "now-2m"
to = "now"

[source.test]
kind = "testdata"

[[panel]]
title = "load"
kind = "stat"
unit = "percent"
grid = { x = 0, y = 0, w = 8, h = 10 }
[[panel.target]]
source = "test"
expr = "cpu.user"

[[panel]]
title = "network"
kind = "timeseries"
unit = "bytes/s"
short = true
legend = "border"
legend_decimals = 0
group_by = "interface"
grid = { x = 8, y = 0, w = 16, h = 10 }
[[panel.target]]
source = "test"
expr = "network.rx"
legend = ["in", "▼"]
[[panel.target]]
source = "test"
expr = "network.tx"
legend = ["out", "▲"]
below = true
[[panel.target]]
source = "test"
expr = "network.rx.interfaces"
legend = ["in", "▼"]
[[panel.target]]
source = "test"
expr = "network.tx.interfaces"
legend = ["out", "▲"]
below = true
"""

# Each scene names a program, a size of terminal, and a list of steps. Each step
# holds a pause in seconds, and then the keys to send. An empty text means that
# the script only waits, and lets the program draw by itself.
#
# A scene can hold the key `output` with the value `file`. The recorder then
# sends the standard output of the program to a temporary file, and the program
# keeps the pseudo-terminal for its input and for its error output.
#
# A scene can hold the key `args`, a list of arguments. The script gives these
# arguments to the program before the path of the dashboard.
#
# A scene can hold the key `file_name`. The script then writes the dashboard into
# a new temporary directory, under that name. It starts the program inside that
# directory, and it gives the program the bare file name. A message of the
# program then names that file name, and it names no temporary path.
#
# Two scenes change the marker: `line_markers` and `small_bars`. The scene
# `line_markers` presses the key `m` four times in one step, and the scene
# `small_bars` starts with the block marker. The program therefore never draws the
# octant marker. The octant
# marker needs a font that holds the characters of Unicode 16, and few fonts
# hold them. A recorder that has no such font draws a box in place of each
# octant. Every other scene therefore keeps the braille marker, which almost
# every font holds. The line markers draw box drawing characters, and Unifont
# holds them.
SCENES = {
    "app": {
        # The dashboard of this scene is the dashboard of floc over testdata,
        # so the scene runs floc. ADR 0203 in docs/contributor/adr records the
        # two programs.
        "program": "target/debug/floc",
        "dashboard": APP_DASHBOARD,
        "cols": 110,
        "rows": 32,
        "steps": [
            # testdata builds the points of the whole window at once, so each
            # chart has a shape after the first answer.
            (1.5, ""),
            # Each pause is short, so the picture stays under its limit of size.
            # The charts move while the selection moves, so a reader still sees
            # the live data. A refresh starts at each whole second of the clock,
            # and the recorder starts at any moment of a second. The time
            # between a key and the next refresh therefore differs from one
            # run of the recorder to the next.
            (0.5, "\t"),  # Select the stacked chart user+system.
            (0.5, "\t"),  # Select the strip panel memory.
            (0.5, "\t"),  # Select the chart of the network.
            (0.5, "\t"),  # Select the top panel, which lists the processes.
            (0.5, "\t"),  # Select the grid panel of the core charts.
            (0.6, "\t"),  # Return to the first panel.
            (1.0, "-"),  # Make the time range wider, from 2 minutes to 5 minutes.
            # Move the range back by half of its width. The status row names the
            # window in the past.
            (1.5, "\x1b[D"),
            # Follow the clock behind. The pause before the key shows the held
            # window, and the pause of the next step shows the window that moves.
            (1.5, "f"),
            (1.5, "0"),  # Return to the range that the dashboard states.
            # Open the dialog that asks whether to stop the program. The pause
            # shows the range that the key returned.
            (1.0, "q"),
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene draws the grid panel alone. The dashboard is the dashboard of
    # the how-to guide, over the data source testdata. The scene sends only
    # the keys that stop the program, so a reader looks at one frame: the name
    # of each core, two small charts, and two numbers, each with a colour from
    # its gradient.
    "grid": {
        "program": "target/debug/thunderbox",
        "dashboard": GRID_DASHBOARD,
        "cols": 100,
        "rows": 10,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (2.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene draws four grid panels with the field `border`. The panels
    # draw the sketches B, D, F, and G of ADR 0125. The testdata data source
    # builds the points of the whole window at once, so each chart is full from
    # the first frame.
    "grid_borders": {
        "program": "target/debug/thunderbox",
        "dashboard": GRID_BORDERS_DASHBOARD,
        "cols": 100,
        "rows": 15,
        "steps": [
            (2.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    "panel_embed": {
        "program": "target/debug/examples/panel_embed",
        "cols": 84,
        "rows": 18,
        "steps": [
            (7.0, ""),  # The program draws its own data, and thunderbox draws it.
            (0.4, "q"),  # The example holds no dialog, so the key q stops it at once.
        ],
    },
    "full_embed": {
        "program": "target/debug/examples/full_embed",
        "cols": 110,
        "rows": 32,
        "steps": [
            (3.0, ""),  # Let the first queries answer.
            (1.6, "\t"),  # thunderbox uses this key, and it moves the selection.
            (1.6, "x"),  # thunderbox does not use this key. The program keeps it.
            (1.6, "\t"),
            (3.0, ""),  # Let the chart move.
            (0.4, "q"),  # The example holds no dialog, so the key q stops it at once.
        ],
    },
    # The example makes its own data, which moves slowly. One frame shows it all.
    "own_source": {
        "program": "target/debug/examples/own_source",
        "cols": 100,
        "rows": 20,
        "steps": [
            (3.0, ""),  # Let the first queries answer.
            (0.4, "q"),  # The example holds no dialog, so the key q stops it at once.
        ],
    },
    # The two scenes below differ in one line of one dashboard. Record both, and
    # place the two pictures one above the other. A reader then sees what the
    # rule does.
    # This scene reads the dashboard that `dashboards/variables.toml` holds.
    # The testdata data source draws it, so the scene needs no server and no
    # measurement of this machine.
    "variables": {
        "program": "target/debug/thunderbox",
        "dashboard": VARIABLES_DASHBOARD,
        "cols": 100,
        "rows": 26,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so the first chart is full. This scene therefore waits for
            # no store to fill, and it stays short.
            (5.0, ""),
            # Take the choice that follows. Every panel drops the answer that it
            # holds, because that answer belongs to another signal. The panels
            # then draw the signal that the row names.
            (6.0, "]"),
            (6.0, "]"),  # Take the choice that follows again.
            (6.0, ""),  # Let the last choice stand, and let the charts move.
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene gives thunderbox a dashboard of four bar gauge panels. The first
    # panel draws full bars, and the other three draw thin bars.
    "half_bars": {
        "program": "target/debug/thunderbox",
        "dashboard": HALF_BARS_DASHBOARD,
        "cols": 80,
        "rows": 18,
        "steps": [
            (3.0, ""),  # The bars hold their values after the first answer.
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene gives thunderbox a dashboard of two panels that draw one rate.
    # The first panel writes bytes, and the second panel writes bits.
    "bits": {
        "program": "target/debug/thunderbox",
        "dashboard": BITS_DASHBOARD,
        "cols": 80,
        "rows": 12,
        "steps": [
            (3.0, ""),  # The window holds the points after the first answer.
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the field `title_padding`. Each title stands between two
    # square corners. The scene `app` shows the round corners of the form `corners`.
    "title_padding": {
        "program": "target/debug/thunderbox",
        "dashboard": TITLE_PADDING_DASHBOARD,
        "cols": 80,
        "rows": 12,
        "steps": [
            (3.0, ""),  # The window holds the points after the first answer.
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    "stack_none": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None),
        "cols": 90,
        "rows": 24,
        "steps": STACK_STEPS,
    },
    "stack_column": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard("column"),
        "cols": 90,
        "rows": 24,
        "steps": STACK_STEPS,
    },
    # This scene reads the dashboard that `dashboards/rows.toml` holds. The
    # selection starts on the first row panel, and the key Tab moves it. The key
    # Enter collapses the row panel that the selection holds, or expands it.
    "rows": {
        "program": "target/debug/thunderbox",
        "dashboard": ROWS_DASHBOARD,
        "cols": 100,
        "rows": 30,
        "steps": [
            # The row panel `processes` starts collapsed, so its panel is hidden.
            (3.0, ""),
            (0.5, "\t"),  # Select the chart of the processor.
            (0.5, "\t"),  # Select the stat panel.
            (0.5, "\t"),  # Select the row panel `network`.
            # Collapse it. Its chart disappears, and the line below moves up.
            (1.2, "\r"),
            # Select the row panel `processes`. The key skips the hidden chart.
            (2.5, "\t"),
            (1.2, "\r"),  # Expand it. The list of processes appears.
            (3.5, ""),  # Let the list answer and move.
            (0.5, "\x1b[Z"),  # Select the row panel `network` again.
            (1.2, "\r"),  # Expand it. Its chart returns.
            (2.5, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records a terminal that is too small for one panel of its
    # dashboard. The status row names the count of the panels that thunderbox
    # dropped, and thunderbox asks the data source of such a panel for nothing.
    "too_small": {
        "program": "target/debug/thunderbox",
        "dashboard": TOO_SMALL_DASHBOARD,
        "cols": 90,
        "rows": 19,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so both charts are full from the first frame.
            (6.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records one diverging chart. The scene sends only the keys that
    # stop the program. The download fills up from the zero line, and the
    # upload fills down from it.
    "stacked_chart": {
        "program": "target/debug/thunderbox",
        "dashboard": STACKED_DASHBOARD,
        "cols": 100,
        # The panel cpu takes the whole height of the left half. It is then
        # tall enough for its legend, which names the two bands.
        "rows": 30,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (4.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records two strip panels. The panel at the left holds three
    # charts, and the line of each value axis stands in one column. The panel
    # at the right shows its first chart, and a note counts the other chart.
    # The key z then shows that panel on the whole screen, with both charts.
    "strip": {
        "program": "target/debug/thunderbox",
        "dashboard": STRIP_DASHBOARD,
        "cols": 100,
        "rows": 24,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.6, "\t"),  # Select the panel `small`.
            (0.6, "z"),  # Show the panel on the whole area.
            (3.0, "\x1b"),  # Show every panel again.
            (1.0, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    "diverging_chart": {
        "program": "target/debug/thunderbox",
        "dashboard": DIVERGING_DASHBOARD,
        "cols": 80,
        # The terminal holds 20 lines, so the chart is tall enough for its
        # legend, which names the two series.
        "rows": 20,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so the chart is full from the first frame.
            (4.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records four charts that colour each cell by its height. The
    # scene sends only the keys that stop the program, so a reader compares
    # the bands of the first chart with the blend of the second chart. The
    # third chart holds 2 rows of cells, and it shows the two colours that such
    # a chart keeps. The fourth chart holds one row of cells, and it shows the
    # colour of each value.
    "gradient": {
        "program": "target/debug/thunderbox",
        "dashboard": GRADIENT_DASHBOARD,
        "cols": 80,
        # The grid holds 12 rows, and the terminal gives it 18 lines. The low
        # panel then takes 6 lines, and its chart holds 2 rows of cells.
        "rows": 19,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (4.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the field `time_labels`. A reader compares the plot of
    # the first chart with the three plots that take the rows of the labels.
    # The fourth chart writes its time axis over the last row of its plot. The
    # labels stay at their cells while the data moves. The terminal holds 107
    # columns, so each of the four charts keeps the width of about 27 cells
    # that the three charts had on 80 columns.
    "time_labels": {
        "program": "target/debug/thunderbox",
        "dashboard": TIME_LABELS_DASHBOARD,
        "cols": 107,
        "rows": 12,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records three pairs of the fields `axis` and `time_labels`
    # that draw the ends of the range inside the plot. A reader looks at the charts while they
    # move: the labels stay at their cells, and the data moves under them.
    "axis_inside": {
        "program": "target/debug/thunderbox",
        "dashboard": AXIS_INSIDE_DASHBOARD,
        "cols": 80,
        "rows": 12,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the two markers that draw a line of box drawing
    # characters. The first step presses the key `m` four times at once, so the
    # program goes from braille to the arc line and draws no octant. The second
    # key then selects the heavy line.
    "line_markers": {
        "program": "target/debug/thunderbox",
        "dashboard": LINE_MARKERS_DASHBOARD,
        "cols": 80,
        "rows": 26,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (1.5, ""),
            (0.4, "mmmm"),  # Braille, octant, half block, block, and then the arc line.
            (3.0, ""),
            (0.4, "m"),  # The heavy line.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the bars of the small charts. The dashboard states the
    # block marker, so the charts first draw the two bars of that marker. The key
    # `m` then selects the arc line, and the charts draw eight bars.
    "small_bars": {
        "program": "target/debug/thunderbox",
        "dashboard": SMALL_BARS_DASHBOARD,
        "cols": 80,
        "rows": 13,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.4, "m"),  # The arc line. The small charts draw eight bars.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the full screen. The key Tab selects the chart `load`,
    # and the key z shows it on the whole area of the panels. The chart then
    # draws more points, and the status row starts with `esc back`. The key Tab
    # shows the gauge `memory` on the whole area, and the key Esc shows every
    # panel again. The terminal holds 100 columns, so the status row of the
    # dashboard holds the hint `z full screen`.
    "full_screen": {
        "program": "target/debug/thunderbox",
        "dashboard": FULL_SCREEN_DASHBOARD,
        "cols": 100,
        "rows": 24,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (2.0, ""),
            (1.0, "\t"),  # Select the chart `load`.
            (1.5, "z"),  # Show the chart on the whole area.
            (2.5, "\t"),  # Show the gauge `memory` on the whole area.
            (2.5, "\x1b"),  # Show every panel again.
            (2.0, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the dialog that asks the person to confirm before the
    # program stops. The dashboard is the dashboard of the scene `full_screen`.
    # The terminal holds 80 columns, and the list of the keys takes 79 of them.
    # The status row therefore starts with `q/esc quit`, and it holds no hint
    # `z full screen`. The dialog stays open for more than 2 seconds each time,
    # so a reader sees that the charts behind it still move.
    "confirm_quit": {
        "program": "target/debug/thunderbox",
        "dashboard": FULL_SCREEN_DASHBOARD,
        "cols": 80,
        "rows": 24,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (2.0, "q"),  # Open the dialog that asks whether to stop the program.
            (2.5, "n"),  # Close the dialog. The dashboard stays as it was.
            (2.0, "q"),  # Open the dialog again.
            (2.5, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene sends the standard output of thunderbox to a file. The program
    # loads the dashboard, finds that its standard output is not a terminal, and
    # writes one message to the error output. It draws no dashboard, and it
    # stops by itself. The dashboard is a dashboard that the script already
    # holds, and it reads the data source testdata.
    "not_a_terminal": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None),
        "output": "file",
        "cols": 120,
        "rows": 4,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox an option that it does not know. The program
    # writes one message to the error output, and it stops with the code 1. The
    # dashboard is a dashboard that the script already holds. The program stops
    # before it reads that dashboard.
    "unknown_option": {
        "program": "target/debug/thunderbox",
        "args": ["--colour"],
        "dashboard": stack_dashboard(None),
        "cols": 110,
        "rows": 4,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox the option `--help`. The program writes the
    # help text and stops. The help text holds 141 lines, and the row of the key
    # `f` takes two rows of a terminal of 82 columns. The cursor then stands on
    # one more row, so the terminal holds 143 rows. The help text holds 25 more
    # lines since the options of the store file of ADR 0185, 12 more lines
    # since the keys of the sort of ADR 0188, 8 more lines since the steps
    # of the keys - and + of ADR 0190, 28 more lines since the mouse and the
    # keys of the page of ADR 0194, 2 more lines since the lift of ADR 0195,
    # 3 more lines since the key i of ADR 0202, and 4 more lines since the
    # variables HOME and TZ of ADR 0217.
    # The program thunderbox with no file shows the dashboard inside it,
    # crates/thunderbox/src/thunderbox.toml, which reads the data source
    # testdata alone. The guard of the pictures therefore accepts the scene.
    # ADR 0203 in docs/contributor/adr records the dashboard.
    # The dashboard holds a panel of each kind, and ADR 0204 records that rule.
    # The key Tab selects each panel in the order of the file. The scene also
    # collapses the row panel and expands it again.
    # The terminal holds 116 columns. The list of the keys and the hint
    # `enter fold` take 91 columns. The hint `z full screen` then needs 106
    # columns, and the hints `,.i sort` and `z full screen` together need 116
    # columns. The status row therefore shows each hint while the scene
    # selects the table panel or the top panel. ADR 0206 in docs/contributor/adr
    # records the width.
    "built_in": {
        "program": "target/debug/thunderbox",
        "cols": 116,
        "rows": 30,
        "steps": [
            (1.5, ""),
            (0.6, "\t"),  # Select the time series panel of sine and ramp.
            (0.6, "\t"),  # Select the strip panel.
            (0.6, "\t"),  # Select the stat panel.
            (0.6, "\t"),  # Select the gauge.
            (0.6, "\t"),  # Select the bar gauge.
            # Select the table panel. The status row adds the hint `,.i sort`.
            (0.6, "\t"),
            (0.8, "\t"),  # Select the row panel.
            # The key Enter collapses the row panel. The top panel and the grid
            # panel leave, and the panels above the row panel grow.
            (1.5, "\r"),
            (1.0, "\r"),  # The key Enter expands the row panel again.
            (0.6, "\t"),  # Select the top panel of the invented processes.
            (0.6, "\t"),  # Select the grid panel.
            (0.8, "\t"),  # Return to the first panel.
            # Open the dialog that asks whether to stop the program.
            (1.0, "q"),
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    "help": {
        "program": "target/debug/thunderbox",
        "args": ["--help"],
        "dashboard": stack_dashboard(None),
        "cols": 82,
        # The help holds 169 lines, and one line of 92 characters takes two
        # rows of 82 columns.
        "rows": 171,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox a dashboard with a panel that states the unit
    # "byte". No rule knows that unit, so the program writes one message to the
    # error output, and it stops with the code 1. The scene names the file, so
    # the message holds no temporary path. The longest line of the message holds
    # 165 characters, and the message holds 4 lines. The unit list holds five
    # names, so the line is longer than it was with four names.
    "wrong_unit": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None).replace('unit = "percent"', 'unit = "byte"'),
        "file_name": "wrong-unit.toml",
        "cols": 168,
        "rows": 6,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox a dashboard with the field `refresh = "0s"`.
    # The program writes one message to the error output, and it stops with the
    # code 1. The scene names the file, so the message holds no temporary path.
    # The longest line of the message holds 157 characters, and the message holds
    # 4 lines.
    "zero_refresh": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None).replace('refresh = "1s"', 'refresh = "0s"'),
        "file_name": "zero-refresh.toml",
        "cols": 158,
        "rows": 6,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox a dashboard with a threshold on the time series
    # panel cpu. A chart colours no number by a threshold, so the program writes
    # one message to the error output, and it stops with the code 1. The scene
    # names the file, so the message holds no temporary path. The longest line
    # of the message holds 152 characters, and the message holds 4 lines.
    # ADR 0200 in docs/contributor/adr records the rule.
    "threshold_chart": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None).replace(
            'grid = { x = 0, y = 0, w = 24, h = 8 }\n',
            'grid = { x = 0, y = 0, w = 24, h = 8 }\n'
            '[[panel.threshold]]\nvalue = 80.0\ncolor = "critical"\n',
            1,
        ),
        "file_name": "threshold-chart.toml",
        "cols": 153,
        "rows": 6,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox a dashboard with the field reduce on the
    # time series panel cpu. A chart reduces no column to one number, so the
    # program writes one message to the error output, and it stops with the
    # code 1. The scene names the file, so the message holds no temporary path.
    # The longest line of the message holds 137 characters. ADR 0205 in
    # docs/contributor/adr records the rule.
    "reduce_chart": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None).replace(
            'grid = { x = 0, y = 0, w = 24, h = 8 }\n',
            'reduce = "max"\ngrid = { x = 0, y = 0, w = 24, h = 8 }\n',
            1,
        ),
        "file_name": "reduce-chart.toml",
        "cols": 138,
        "rows": 6,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene gives thunderbox a dashboard with a row panel that states the
    # field unit. A row panel shows no data, so the program writes one message
    # to the error output, and it stops with the code 1. The scene names the
    # file, so the message holds no temporary path. The longest line of the
    # message holds 170 characters. ADR 0205 in docs/contributor/adr records
    # the rule.
    "row_unit": {
        "program": "target/debug/thunderbox",
        "dashboard": stack_dashboard(None)
        + '\n[[panel]]\ntitle = "details"\nkind = "row"\nunit = "percent"\n'
        'grid = { x = 0, y = 16, w = 24, h = 1 }\n',
        "file_name": "row-unit.toml",
        "cols": 171,
        "rows": 6,
        "steps": [
            (2.0, ""),  # The program stops by itself.
        ],
    },
    # This scene records the field `max_percentile`. A reader compares the
    # axes of the two charts, and looks at the white mark at the top of the
    # spike in the second chart. The window stands still, so the scene sends
    # no key until the end.
    "max_percentile": {
        "program": "target/debug/thunderbox",
        "dashboard": MAX_PERCENTILE_DASHBOARD,
        "cols": 80,
        # The terminal holds 16 lines, so each plot holds 10 rows of cells. A
        # reader then sees the usual values of the second chart fill its plot.
        "rows": 16,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records three charts whose data passes the top of the axis.
    # The scene sends only the keys that stop the program.
    "past_the_top": {
        "program": "target/debug/thunderbox",
        "dashboard": PAST_THE_TOP_DASHBOARD,
        "cols": 100,
        "rows": 30,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each chart is full from the first frame.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the lift of the lazy order. The window ends at a fixed
    # moment, so the list stands still, and the status row draws the whole
    # sentence of the held window. The scene sends only the keys that stop the
    # program.
    "lazy": {
        "program": "target/debug/thunderbox",
        "dashboard": LAZY_DASHBOARD,
        "cols": 100,
        # The panel holds 12 rows, the header, and two borders, below the
        # title bar and above the status row.
        "rows": 17,
        "steps": [
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    "short_names": {
        "program": "target/debug/thunderbox",
        "dashboard": SHORT_NAMES_DASHBOARD,
        "cols": 79,
        # Two rows of panels of 7 lines each, below the title bar and above the
        # status row.
        "rows": 16,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so each legend shows its values from the first frame.
            (3.0, ""),
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the menu of the groups of a chart. The terminal holds
    # 100 columns, so the status row holds the hint `enter group` after the
    # list of the keys. The hint `z full screen` needs 107 columns beside it.
    # The menu lists `all`, `eth0`, `tun0`, and `wlan0`.
    "groups": {
        "program": "target/debug/thunderbox",
        "dashboard": GROUPS_DASHBOARD,
        "cols": 100,
        "rows": 18,
        "steps": [
            # The testdata data source builds the points of the whole window at
            # once, so the chart is full from the first frame.
            (1.5, "\t"),  # Select the chart `network`. The row names the key.
            (1.2, "\r"),  # Open the menu of the groups.
            (1.0, "\x1b[B"),  # Move the cursor to `eth0`.
            (0.8, "\r"),  # Show `eth0`. The top border names it.
            (2.0, "\r"),  # Open the menu again. The cursor stands on `eth0`.
            (0.8, "\x1b[B"),  # Move the cursor to `tun0`.
            (0.6, "\x1b[B"),  # Move the cursor to `wlan0`.
            (0.8, "\r"),  # Show `wlan0`.
            (2.0, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the keys of the sort on a top panel. The terminal
    # holds 100 columns, so the status row holds the hint `,.i sort` after the
    # list of the keys. The hint `z full screen` needs 104 columns beside it.
    # The panel starts in the lazy order of the column `lazy`. The key `.`
    # moves the order from `lazy` to `cputime` and then to `MemB`. The key `i`
    # puts the smallest memory first, and the arrow of `MemB` turns to `▲`
    # (ADR 0202 in docs/contributor/adr). The key `,` then moves the order back
    # to `cputime` in its own direction, and to `lazy`. The arrow beside each
    # header shows the order, and no header moves.
    "sort": {
        "program": "target/debug/thunderbox",
        "dashboard": SORT_DASHBOARD,
        "cols": 100,
        "rows": 16,
        "steps": [
            (1.5, "\t"),  # Select the panel `processes`. The row names the keys.
            (1.5, "."),  # Put the rows in order by `cputime`.
            (1.5, "."),  # Put the rows in order by `MemB`.
            (2.0, "i"),  # Put the smallest memory first.
            (2.0, ","),  # Put the rows in order by `cputime` again.
            (1.5, ","),  # Put the rows in the lazy order again.
            (2.0, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the scroll bar of a table panel and of a top panel.
    # The terminal holds 100 by 12 cells. The title bar takes the row 1, the
    # panels take the rows 2 to 11, and the status row takes the row 12, in
    # the rows of the terminal that count from 1. Each panel shows a header
    # and 7 rows. The table panel takes the columns 1 to 50, and the top panel
    # takes the columns 51 to 100. The button `▼` of the top panel stands in
    # the column 100 and the row 10. ADR 0194 in docs/contributor/adr records
    # the rules.
    "scroll": {
        "program": "target/debug/thunderbox",
        "dashboard": SCROLL_DASHBOARD,
        "cols": 100,
        "rows": 12,
        "steps": [
            # Two steps of the wheel over the table panel move its rows up by
            # 6. The top border counts the rows above, and the bottom border
            # counts the 6 newer rows below.
            (2.0, sgr_mouse(64, 20, 6) + sgr_mouse(64, 20, 6)),
            # A click on the button `▼` of the top panel selects that panel,
            # and it moves the rows down by one.
            (2.0, sgr_click(100, 10)),
            (1.5, "\x1b[6~"),  # The key PgDn shows the last page.
            (1.5, sgr_click(20, 6)),  # A click selects the table panel.
            (1.5, "\x1b[F"),  # The key End shows the newest rows again.
            (2.0, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the steps of the keys `-` and `+`. The dashboard states
    # the steps 1m, 5m, 15m, 1h, and 1d, and the title bar names the range after
    # each key. The key `-` moves the range from 5 minutes to 15 minutes, 1 hour,
    # and 1 day. 1 day is the widest step, so the next key doubles the width to
    # 2 days. The key `+` then moves the range back along each step. 1 minute is
    # the narrowest step, so the last key halves the width to 30 seconds.
    "range_steps": {
        "program": "target/debug/thunderbox",
        "dashboard": RANGE_STEPS_DASHBOARD,
        "cols": 80,
        "rows": 12,
        "steps": [
            (1.5, "-"),  # 15 minutes.
            (1.0, "-"),  # 1 hour.
            (1.0, "-"),  # 1 day.
            (1.0, "-"),  # 2 days, because 1 day is the widest step.
            (1.2, "+"),  # 1 day.
            (1.0, "+"),  # 1 hour.
            (1.0, "+"),  # 15 minutes.
            (1.0, "+"),  # 5 minutes.
            (1.0, "+"),  # 1 minute.
            (1.0, "+"),  # 30 seconds, because 1 minute is the narrowest step.
            (1.5, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene gives thunderbox a dashboard of two gauges side by side. The
    # left gauge draws a bar of one row and its range row. The right gauge
    # states `range_row = false`, and its bar takes both rows.
    "range_row": {
        "program": "target/debug/thunderbox",
        "dashboard": RANGE_ROW_DASHBOARD,
        "cols": 80,
        "rows": 6,
        "steps": [
            (4.0, ""),  # Let the bars move with the wave.
            (0.4, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
    # This scene records the range of the gradient of each column. The table
    # panel above gives the columns `cpu` and `lazy` the range 0 to 100 of the
    # panel, and the columns `cputime` and `MemB` the ranges of the field
    # `ranges`. The program selects the table panel at the start, and the key
    # `Tab` selects the top panel. Its gradient colours `cpu` with the range of
    # the panel and `MemB` with its own range. The key `.` moves the order of
    # the top panel from `cpu` to `MemB`, and the second key `.` returns it to
    # `cpu`. The colours stay where they are. The terminal holds 100 columns,
    # so the status row holds the hint `,.i sort`.
    "column_ranges": {
        "program": "target/debug/thunderbox",
        "dashboard": COLUMN_RANGES_DASHBOARD,
        "cols": 100,
        "rows": 18,
        "steps": [
            # The program selects the table panel at the start.
            (2.5, "\t"),  # Select the top panel. It colours cpu and MemB.
            (2.5, "."),  # Put the rows in order by MemB. The colours stay.
            (2.5, "."),  # Put the rows in order by cpu again. No colour moves.
            (1.5, "q"),  # Open the dialog that asks whether to stop the program.
            (0.4, "y"),  # Press y in the dialog. The program stops.
        ],
    },
}


# The program that one worker runs. It keeps a share of the processor busy, and
# that share rises and falls. Each worker starts at a different point in the
# wave, so the cores of the machine report different values. A panel that draws
# one bar for each core therefore shows a different bar for each core.
WORKER = """
import math, os, sys, time
index = int(sys.argv[1])
# Hold a block of memory, so that the memory panel reports more than the floor.
block = bytearray(int(sys.argv[2]))
for offset in range(0, len(block), 4096):
    block[offset] = 1
start = time.time()
while True:
    phase = (time.time() - start) / 7.0 + index * 0.31
    share = 0.12 + 0.88 * (0.5 + 0.5 * math.sin(phase * 2 * math.pi))
    slot = 0.10
    busy = slot * share
    end = time.time() + busy
    while time.time() < end:
        pass
    time.sleep(max(0.004, slot - busy))
"""

# The program that moves bytes across the loopback interface of this machine.
# The network panels then report a rate that rises and falls.
TALKER = """
import math, socket, threading, time
server = socket.socket()
server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
server.bind(("127.0.0.1", 0))
server.listen(1)
def read():
    connection, _ = server.accept()
    while connection.recv(65536):
        pass
threading.Thread(target=read, daemon=True).start()
writer = socket.create_connection(server.getsockname())
chunk = b"x" * 65536
start = time.time()
while True:
    phase = (time.time() - start) / 9.0
    share = 0.15 + 0.85 * (0.5 + 0.5 * math.sin(phase * 2 * math.pi))
    for _ in range(1 + int(share * 12)):
        writer.sendall(chunk)
    time.sleep(0.05)
"""

# The number of bytes that each worker holds. Four workers therefore hold two
# thousand million bytes, which lifts the memory panel off its floor.
BLOCK_BYTES = 500_000_000


def start_load(workers):
    """Starts the programs that give this machine work to do.

    The function returns the processes that it started. The caller stops each
    one with `stop_load`.
    """
    running = [
        subprocess.Popen(
            [sys.executable, "-c", WORKER, str(index), str(BLOCK_BYTES)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        for index in range(workers)
    ]
    running.append(
        subprocess.Popen(
            [sys.executable, "-c", TALKER],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
    )
    return running


def stop_load(running):
    """Stops each program that `start_load` started."""
    for process in running:
        process.kill()
    for process in running:
        process.wait()


def record(program, cols, rows, steps, out_path, workers=0, args=(), to_file=False, cwd=None):
    """Runs the program in a pseudo-terminal and writes a cast file.

    The `workers` argument states how many programs give this machine work
    while the recorder runs. A value of 0 records an idle machine.

    The `args` argument holds the arguments of the program. A scene that draws
    a dashboard of its own passes the path of that dashboard here.

    The `to_file` argument sends the standard output of the program to a new
    temporary file. The function then returns the count of events and the size
    of that file in bytes. Otherwise the size is `None`.

    The `cwd` argument names the directory where the program starts. The value
    `None` keeps the directory of the recorder.
    """
    events = []
    load = start_load(workers) if workers else []
    # The machine needs a moment to reach the load before the program starts.
    if load:
        time.sleep(1.5)
    start = time.time()

    # The recorder opens the file before the fork, so that it can read the size
    # of the file afterwards.
    sink = tempfile.NamedTemporaryFile("wb", suffix=".out") if to_file else None

    pid, fd = pty.fork()
    if pid == 0:
        if sink is not None:
            os.dup2(sink.fileno(), 1)
        if cwd is not None:
            os.chdir(cwd)
        os.environ["TERM"] = "xterm-256color"
        os.environ["COLUMNS"] = str(cols)
        os.environ["LINES"] = str(rows)
        os.execv(program, [os.path.basename(program), *args])

    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    # One read can end in the middle of a character of several bytes. The
    # decoder keeps those bytes, and it joins them to the next read. A decode
    # of each read alone would write a replacement character there, and the
    # picture would then draw a box in place of the character.
    decoder = codecs.getincrementaldecoder("utf-8")("replace")

    def drain(seconds):
        """Reads what the program draws for a number of seconds."""
        end = time.time() + seconds
        while time.time() < end:
            ready, _, _ = select.select([fd], [], [], 0.05)
            if not ready:
                continue
            try:
                data = os.read(fd, 65536)
            except OSError:
                return False
            if not data:
                return False
            text = decoder.decode(data)
            if text:
                events.append([round(time.time() - start, 3), "o", text])
        return True

    for pause, keys in steps:
        if not drain(pause):
            break
        if keys:
            os.write(fd, keys.encode())

    drain(0.5)
    try:
        os.kill(pid, signal.SIGKILL)
        os.waitpid(pid, 0)
    except (ProcessLookupError, ChildProcessError):
        pass
    os.close(fd)
    stop_load(load)

    size = None
    if sink is not None:
        size = os.path.getsize(sink.name)
        sink.close()

    header = {
        "version": 2,
        "width": cols,
        "height": rows,
        "timestamp": int(start),
        "env": {"TERM": "xterm-256color", "SHELL": "/bin/sh"},
    }
    with open(out_path, "w") as handle:
        handle.write(json.dumps(header) + "\n")
        for event in events:
            handle.write(json.dumps(event) + "\n")
    return len(events), size


# The dashboard inside each program of the package thunderbox. A program that
# gets no file shows its own dashboard. ADR 0203 in docs/contributor/adr records
# the two programs.
BUILT_IN_DASHBOARDS = {
    "thunderbox": ROOT / "crates" / "thunderbox" / "src" / "thunderbox.toml",
    "floc": ROOT / "crates" / "thunderbox" / "src" / "floc.toml",
}


def reads_this_machine(dashboard):
    """Returns True when the text of a dashboard declares the data source sysinfo."""
    return 'kind = "sysinfo"' in dashboard


def machine_fault(name, scene, program):
    """Returns the reason that a scene can show data of this machine, or `None`.

    The argument `program` is the program that runs. It is the program of the
    scene, or the program of the option `--program`. A dashboard that declares
    the data source `sysinfo` reads this machine.

    A scene with no dashboard shows the dashboard inside its program, and the
    same rule applies to that dashboard. `BUILT_IN_DASHBOARDS` holds the
    dashboard of each program of the package thunderbox. An example of the
    workspace makes its own data. Each other program with no dashboard is a
    fault, because the script does not know what that program reads.
    """
    dashboard = scene.get("dashboard")
    if dashboard is not None:
        if reads_this_machine(dashboard):
            return f"The dashboard of the scene {name} declares sysinfo, so it reads this machine."
        return None
    if "examples" in pathlib.PurePath(program).parts:
        return None
    base = pathlib.PurePath(program).name
    path = BUILT_IN_DASHBOARDS.get(base)
    if path is None:
        return (
            f"The scene {name} runs {base} with no dashboard, and the script does not"
            " know the data of that program."
        )
    if reads_this_machine(path.read_text(encoding="utf-8")):
        return f"The scene {name} runs {base} with no dashboard, so it reads this machine."
    return None


def selftest():
    """Checks the guard that keeps the data of this machine out of each picture.

    The output holds one line for each check, in the form of libtest. The
    script `scripts/mutate.py` can therefore read the self test as a test
    command. The self test needs no build.
    """
    failures = 0

    def check(test, passed, text=""):
        nonlocal failures
        if passed:
            print(f"test {test} ... ok")
        else:
            print(f"test {test} ... FAILED")
            print(f"    {text}")
            failures += 1

    quiet = stack_dashboard(None)
    machine = quiet.replace('kind = "testdata"', 'kind = "sysinfo"', 1)
    cases = [
        (
            "floc_with_no_dashboard_reads_this_machine",
            {"program": "target/debug/floc"},
            None,
            True,
        ),
        (
            "thunderbox_with_no_dashboard_reads_test_data_alone",
            {"program": "target/debug/thunderbox"},
            None,
            False,
        ),
        (
            "the_option_program_floc_reads_this_machine_in_a_scene_of_thunderbox",
            {"program": "target/debug/thunderbox"},
            "target/release/floc",
            True,
        ),
        (
            "an_example_with_no_dashboard_makes_its_own_data",
            {"program": "target/debug/examples/full_embed"},
            None,
            False,
        ),
        (
            "a_program_that_the_script_does_not_know_with_no_dashboard_is_a_fault",
            {"program": "/usr/bin/top"},
            None,
            True,
        ),
        (
            "a_dashboard_that_declares_sysinfo_reads_this_machine",
            {"program": "target/debug/thunderbox", "dashboard": machine},
            None,
            True,
        ),
        (
            "floc_with_a_dashboard_of_test_data_reads_test_data_alone",
            {"program": "target/debug/floc", "dashboard": quiet},
            None,
            False,
        ),
    ]
    for test, scene, override, fault in cases:
        program = override or scene["program"]
        reason = machine_fault(test, scene, program)
        check(
            f"guard::{test}",
            (reason is not None) == fault,
            f"The guard gave {reason!r} for the program {program}.",
        )

    for program, path in BUILT_IN_DASHBOARDS.items():
        check(
            f"guard::the_dashboard_inside_{program}_is_a_file_of_the_workspace",
            path.is_file(),
            f"The file {path} does not exist.",
        )
    check(
        "guard::the_dashboard_inside_floc_declares_sysinfo",
        reads_this_machine(BUILT_IN_DASHBOARDS["floc"].read_text(encoding="utf-8")),
        "The guard then lets floc with no dashboard record this machine.",
    )

    for test, scene in SCENES.items():
        reason = machine_fault(test, scene, scene["program"])
        check(
            f"scene::{test}_shows_no_data_of_this_machine",
            reason is None,
            reason or "",
        )

    print()
    if failures:
        print(f"test result: FAILED. {failures} checks failed.")
        return 1
    print("test result: ok. Each check passed.")
    return 0


def main():
    if sys.argv[1:] == ["--selftest"]:
        return selftest()
    parser = argparse.ArgumentParser(description="Record a thunderbox program.")
    parser.add_argument("scene", choices=sorted(SCENES), help="The scene to record.")
    parser.add_argument("output", help="The cast file to write.")
    parser.add_argument("--cols", type=int, help="The width of the terminal.")
    parser.add_argument("--rows", type=int, help="The height of the terminal.")
    parser.add_argument("--program", help="A program to run in place of the default.")
    parser.add_argument(
        "--no-load",
        action="store_true",
        help="Record the scene without the work that the scene asks for.",
    )
    options = parser.parse_args()

    scene = SCENES[options.scene]
    program = options.program or scene["program"]
    cols = options.cols or scene["cols"]
    rows = options.rows or scene["rows"]

    if not os.path.exists(program):
        print(f"The program {program} is not there. Build it first.", file=sys.stderr)
        return 1
    fault = machine_fault(options.scene, scene, program)
    if fault:
        print(fault, file=sys.stderr)
        return 1
    workers = 0 if options.no_load else scene.get("load", 0)
    # A scene that holds a dashboard of its own needs a file for it. The
    # program reads a path, and it reads no text on the standard input.
    dashboard = scene.get("dashboard")
    file_name = scene.get("file_name")
    cwd = None
    with contextlib.ExitStack() as stack:
        args = list(scene.get("args", []))
        if dashboard is not None and file_name is not None:
            # The program path is relative to the root of the workspace, and the
            # program starts in another directory. The path must be absolute.
            program = os.path.abspath(program)
            cwd = stack.enter_context(tempfile.TemporaryDirectory())
            (pathlib.Path(cwd) / file_name).write_text(dashboard, encoding="utf-8")
            args.append(file_name)
        elif dashboard is not None:
            handle = stack.enter_context(
                tempfile.NamedTemporaryFile("w", suffix=".toml", delete=True)
            )
            handle.write(dashboard)
            handle.flush()
            args.append(handle.name)
        count, size = record(
            program,
            cols,
            rows,
            scene["steps"],
            options.output,
            workers,
            args,
            scene.get("output") == "file",
            cwd,
        )
    print(f"The script wrote {count} events to {options.output}.")
    if size is not None:
        print(f"The program wrote {size} bytes to its standard output.")
        if size != 0:
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
