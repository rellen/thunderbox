#!/usr/bin/env python3
"""Measure the frames and the processor time of a program in a terminal.

A frame is one complete draw of the cells of the screen. A pseudo-terminal is
a terminal that a program simulates for another program. The processor time of
a program is the sum of its user time and its system time.

The script starts each program in a pseudo-terminal, and it sends no key for a
stated time. It then sends the keys that stop the program. It measures these
things in each run:

- the frames that end inside the stated time, the frames among them that wrote
  no cell, and the frames that wrote a cell;
- the frames of the whole run, which include the frames after the stated time;
- the processor time of the program, as a share of the time of the wall clock;
- the time from each whole second of the wall clock to each frame, and the rows
  that each frame writes;
- the delay from a key, and from a change of the window size, to the next frame,
  when the option --actions asks for it.

The script runs each program in turns, a stated number of runs each. It writes
each run, and then the median of each measure for each program. It writes the
platform first: the operating system, the count of processors, the load average
at the start, and the path of each program.

The script builds nothing. Build each program first. Then give the path of
each program. The script writes no file. It writes its result to the standard
output, as Markdown tables.

Run the script from the root of the workspace. This command compares two builds
of thunderbox, three runs each, with the input of ADR 0094:

    python3 scripts/measure.py --runs 3 \\
        ../old/target/debug/thunderbox target/debug/thunderbox \\
        -- dashboards/variables.toml

Each argument after -- goes to each program. These options change the input:

    --cols N       The width of the pseudo-terminal in cells. The default is 110.
    --rows N       The height of the pseudo-terminal in cells. The default is 32.
    --seconds N    The stated time in seconds. The default is 10.
    --runs N       The count of the runs of each program. The default is 3.
    --quit KEYS    The keys that stop the program, with a comma between two
                   keys. The script sends them after the stated time, with a
                   pause of 0.3 seconds between two keys. The default is q,y.
    --key KEY      The key of the delay measurement. The default is \\t, which
                   is the key Tab.
    --actions N    The count of the actions of each kind. The script sends
                   the key N times inside the stated time. It then changes
                   the window size N times. It measures the delay from each
                   action to the next frame. The default is 0.
    --frames       Also write the time and the rows of each frame of each run.

A key can hold an escape of Python, such as \\t or \\x1b. The script reads each
key with the codec unicode_escape.

The script returns 0 when each run passes. It returns 2 when an argument is not
correct. It returns 1 with a message in each of these cases:

- a program does not start;
- a program stops before the end of the stated time;
- a program does not stop in 5 seconds after the keys;
- the exit code of a program is not 0.

Run the self test to confirm that each rule of the script still works:

    python3 scripts/measure.py --selftest

ADR 0183 in docs/contributor/adr records the decisions of this script.
"""

import bisect
import codecs
import fcntl
import os
import platform
import re
import select
import signal
import statistics
import struct
import sys
import termios
import time

# The bytes that the backend of ratatui writes at the end of each draw. The
# script splits the output of the program at each copy of these bytes.
#
# crates/thunderbox/tests/cli.rs holds the same bytes in its own constant of
# the same name. The test `the_two_copies_of_the_end_of_a_frame_hold_the_same_bytes`
# in crates/xtask/src/end_of_frame.rs reads both copies, and it returns an error
# when they differ. Keep the form of this line: the name, then ` = b"`, then
# the bytes as printable characters and escapes of the form \xNN, then `"`.
END_OF_FRAME = b"\x1b[39m\x1b[49m\x1b[59m\x1b[0m"

# The sequences that a frame which wrote no cell can hold. Section 5.1 of
# docs/contributor/architecture.md states the rule:
#
# - ESC [?2026h and ESC [?2026l start and end a synchronized update. ADR 0101
#   in docs/contributor/adr added them to each frame.
# - ESC [?25l hides the cursor.
# - ESC [ ROW ; COLUMN H moves the cursor.
#
# A frame that holds any other byte wrote a cell.
NO_CELL = re.compile(rb"\x1b\[\?2026[hl]|\x1b\[\?25l|\x1b\[[0-9]+;[0-9]+H")

# A move of the cursor. The first group holds the row, which starts at 1.
MOVE = re.compile(rb"\x1b\[([0-9]+);[0-9]+H")

# The longest time in seconds that a program can take to stop after the last
# key of --quit.
STOP_LIMIT = 5.0

# The pause in seconds between two keys of --quit.
QUIT_PAUSE = 0.3

# The time in seconds before the first action of --actions. The program draws
# its first frames in this time.
SETTLE = 2.0


class MeasureError(Exception):
    """A run that did not give a measurement."""


def split_frames(data):
    """Returns the frames of `data`, and the position of the end of each one.

    A frame is the part of `data` between the end of the frame before it and
    its own copy of END_OF_FRAME. The first frame starts at the start of
    `data`. The part after the last copy is not a frame, because it has no end.
    """
    frames = []
    ends = []
    start = 0
    while True:
        found = data.find(END_OF_FRAME, start)
        if found < 0:
            return frames, ends
        frames.append(data[start:found])
        ends.append(found + len(END_OF_FRAME))
        start = found + len(END_OF_FRAME)


def wrote_no_cell(frame):
    """Returns True when `frame` holds only the sequences of NO_CELL."""
    return NO_CELL.sub(b"", frame) == b""


def rows_of(frame):
    """Returns the set of the rows to which `frame` moves the cursor."""
    return {int(row) for row in MOVE.findall(frame)}


def median(values):
    """Returns the median of `values`, or None when `values` is empty.

    The median of an even count of values is the mean of the two middle values.
    """
    values = list(values)
    if not values:
        return None
    return statistics.median(values)


def parse_keys(text):
    """Returns the bytes of each key of `text`, which holds a comma between two keys."""
    keys = []
    for part in text.split(","):
        key = codecs.decode(part, "unicode_escape").encode("utf-8")
        if not key:
            raise ValueError(f"The list of keys {text!r} holds an empty key.")
        keys.append(key)
    return keys


def set_size(fd, cols, rows):
    """Sets the size of the pseudo-terminal of `fd`.

    The kernel then sends the signal SIGWINCH to the program.
    """
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))


def start(program, args, cols, rows):
    """Starts `program` in a new pseudo-terminal of `cols` by `rows` cells.

    Returns the process id, the file descriptor of the terminal, and the time of
    the start on the monotonic clock.

    The child process never runs the code of the parent after the fork. When
    the call `execv` fails, the child writes the error into a pipe, and it ends
    at once with the code 127. The parent reads that pipe, and it raises
    MeasureError. A pipe of Python closes when the call `execv` succeeds, so the
    parent then reads no byte.
    """
    master, slave = os.openpty()
    set_size(slave, cols, rows)
    report, child_report = os.pipe()
    environment = dict(os.environ, TERM="xterm-256color", COLUMNS=str(cols), LINES=str(rows))
    began = time.monotonic()
    pid = os.fork()
    if pid == 0:
        try:
            os.close(master)
            os.close(report)
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
            for fd in (0, 1, 2):
                os.dup2(slave, fd)
            if slave > 2:
                os.close(slave)
            os.execve(program, [program, *args], environment)
        except BaseException as error:
            try:
                os.write(child_report, f"{type(error).__name__}: {error}".encode())
            except BaseException:
                pass
        finally:
            os._exit(127)
    os.close(slave)
    os.close(child_report)
    # The child writes its error in one write, so one read gets all of it.
    message = os.read(report, 4096)
    os.close(report)
    if message:
        # The child stops before this process closes the terminal. The close of
        # a terminal sends the signal SIGHUP to a child that still runs, and
        # the child then stops with that signal in place of the code 127.
        end = end_of_child(pid)
        os.close(master)
        raise MeasureError(
            f"The program {program} did not start. The error is "
            f"{message.decode(errors='replace')}. {end}"
        )
    return pid, master, began


def end_of_child(pid):
    """Waits for a child that did not start its program, and returns a sentence.

    The child must end at once. A child that runs on after the failed call
    `execv` runs the code of the parent, as issue #189 records for
    scripts/record-demo.py. This function then ends the child with the signal
    SIGKILL after one second, and the sentence states the fault.
    """
    deadline = time.monotonic() + 1.0
    while time.monotonic() < deadline:
        done, status = os.waitpid(pid, os.WNOHANG)
        if done:
            return f"The child process stopped with the code {os.waitstatus_to_exitcode(status)}."
        time.sleep(0.01)
    os.kill(pid, signal.SIGKILL)
    os.waitpid(pid, 0)
    return "The child process did not stop after the failed start, and the script ended it."



class Run:
    """The output of one program in one run, with the time of each read."""

    def __init__(self, program, pid, fd, began):
        self.program = program
        self.pid = pid
        self.fd = fd
        self.began = began
        self.data = bytearray()
        # The position after each read, and the wall clock and the monotonic
        # clock at that read.
        self.offsets = []
        self.walls = []
        self.monos = []
        self.status = None
        self.usage = None
        self.ended = None
        self.closed = False

    def read_until(self, deadline):
        """Reads the output of the program until `deadline` on the monotonic clock.

        Returns early when the program closes the terminal.
        """
        while not self.closed:
            left = deadline - time.monotonic()
            if left <= 0:
                return
            ready, _, _ = select.select([self.fd], [], [], min(left, 0.05))
            if not ready:
                continue
            try:
                part = os.read(self.fd, 65536)
            except OSError:
                # Linux returns the error EIO when the program closed the
                # terminal.
                part = b""
            if not part:
                self.closed = True
                return
            self.data += part
            self.offsets.append(len(self.data))
            self.walls.append(time.time())
            self.monos.append(time.monotonic())

    def poll(self):
        """Returns True when the program has stopped, and reads its status once.

        The call `wait4` reads the processor time of this child alone. The call
        `getrusage(RUSAGE_CHILDREN)` adds the time of each child that stopped,
        and so it cannot tell two programs of one run apart.
        """
        if self.status is not None:
            return True
        pid, status, usage = os.wait4(self.pid, os.WNOHANG)
        if pid == 0:
            return False
        self.status = status
        self.usage = usage
        self.ended = time.monotonic()
        return True

    def stop(self):
        """Ends the program with the signal SIGKILL, and reads its status."""
        if self.status is None:
            try:
                os.kill(self.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            _, self.status, self.usage = os.wait4(self.pid, 0)
            self.ended = time.monotonic()

    def time_of(self, position):
        """Returns the wall clock and the monotonic clock of the read that holds `position`."""
        index = bisect.bisect_left(self.offsets, position)
        return self.walls[index], self.monos[index]


def measure(program, args, cols, rows, seconds, quit_keys, key=b"\t", actions=0):
    """Runs `program` once, and returns a dictionary of its measures.

    Raises MeasureError when the program does not start, when it stops before
    the end of `seconds`, when it does not stop after the keys, and when its
    exit code is not 0.
    """
    if actions and SETTLE + 1.5 + 2 * actions > seconds:
        raise MeasureError(
            f"{actions} actions of each kind need {SETTLE + 1.5 + 2 * actions:g} seconds or "
            f"more. The stated time is {seconds:g} seconds."
        )
    pid, fd, began = start(program, args, cols, rows)
    run = Run(program, pid, fd, began)
    try:
        plan = []
        if actions:
            # Each action takes place at the middle of a second of the wall
            # clock, so that it does not meet the frame of a new second.
            first = time.time() + SETTLE
            first = int(first) + 1.5
            for index in range(2 * actions):
                plan.append(("key" if index < actions else "size", first + index))
        sent = []
        size_changed = False
        for kind, wall in plan:
            run.read_until(time.monotonic() + max(0.0, wall - time.time()))
            if run.closed or run.poll():
                break
            if kind == "key":
                os.write(fd, key)
            else:
                size_changed = not size_changed
                if size_changed:
                    set_size(fd, cols + 10, rows + 4)
                else:
                    set_size(fd, cols, rows)
            sent.append((kind, time.monotonic()))
        run.read_until(began + seconds)
        if run.closed or run.poll():
            run.read_until(time.monotonic() + 0.2)
            if not run.poll():
                run.stop()
            raise MeasureError(
                f"The program {program} stopped before the end of the stated time, after "
                f"{run.ended - began:.2f} seconds. {describe(run.status)}"
            )
        for index, quit_key in enumerate(quit_keys):
            if index:
                run.read_until(time.monotonic() + QUIT_PAUSE)
                if run.poll():
                    break
            try:
                os.write(fd, quit_key)
            except OSError:
                break
        deadline = time.monotonic() + STOP_LIMIT
        while not run.poll():
            if time.monotonic() >= deadline:
                run.stop()
                raise MeasureError(
                    f"The program {program} did not stop in {STOP_LIMIT:g} seconds after the "
                    f"keys {[k.decode(errors='replace') for k in quit_keys]}."
                )
            run.read_until(min(deadline, time.monotonic() + 0.05))
        # The terminal can still hold output that the program wrote before it
        # stopped.
        run.read_until(time.monotonic() + 0.5)
    except BaseException:
        run.stop()
        raise
    finally:
        os.close(fd)
    code = os.waitstatus_to_exitcode(run.status)
    if code != 0:
        raise MeasureError(f"The program {program} returned an error. {describe(run.status)}")
    return summarize(run, rows, seconds, sent)


def describe(status):
    """Returns a sentence that states how a program stopped."""
    code = os.waitstatus_to_exitcode(status)
    if code < 0:
        return f"The signal {-code} stopped it."
    return f"Its exit code is {code}."


def summarize(run, rows, seconds, sent):
    """Returns the measures of one run of a program that stopped."""
    frames, ends = split_frames(bytes(run.data))
    inside = []
    each = []
    for frame, end in zip(frames, ends):
        wall, mono = run.time_of(end)
        written = rows_of(frame)
        entry = {
            "at": mono - run.began,
            "after_second": (wall - int(wall)) * 1000,
            "no_cell": wrote_no_cell(frame),
            "rows": written,
        }
        each.append(entry)
        if mono - run.began <= seconds:
            inside.append(entry)
    panels = range(2, rows)
    clock = [e["after_second"] for e in inside if 1 in e["rows"]]
    numbers = [e["after_second"] for e in inside if any(r in panels for r in e["rows"])]
    delays = {"key": [], "size": []}
    for kind, at in sent:
        for end in ends:
            _, mono = run.time_of(end)
            if mono > at:
                delays[kind].append((mono - at) * 1000)
                break
    usage = run.usage
    processor = usage.ru_utime + usage.ru_stime
    wall = run.ended - run.began
    return {
        "frames": len(inside),
        "no_cell": sum(1 for e in inside if e["no_cell"]),
        "a_cell": sum(1 for e in inside if not e["no_cell"]),
        "total": len(each),
        "processor": 100 * processor / wall,
        "processor_seconds": processor,
        "clock": median(clock),
        "numbers": median(numbers),
        "key": delays["key"],
        "size": delays["size"],
        "each": each,
    }


def number(value, digits=1):
    """Returns the text of `value`, or a dash when `value` is None."""
    if value is None:
        return "-"
    if isinstance(value, int):
        return str(value)
    return f"{value:.{digits}f}"


def span(values):
    """Returns the shortest, the median, and the longest of `values` as text."""
    if not values:
        return "-"
    return f"{min(values):.1f}, {median(values):.1f}, {max(values):.1f}"


COLUMNS = [
    ("frames", "frames in the stated time", 0),
    ("no_cell", "frames that wrote no cell", 0),
    ("a_cell", "frames that wrote a cell", 0),
    ("total", "frames of the whole run", 0),
    ("processor", "processor time, percent", 2),
    ("clock", "milliseconds from the whole second to a frame of row 1", 1),
    ("numbers", "milliseconds from the whole second to a frame of a panel row", 1),
]


def report(programs, args, options, results, loads):
    """Writes the platform, each run, and the medians."""
    system = platform.uname()
    print("## Platform")
    print()
    print(f"- operating system: {system.system} {system.release} {system.machine}")
    print(f"- processors: {os.cpu_count()}")
    print(f"- load average at the start: {loads[0]}")
    print(f"- python: {platform.python_version()}")
    for index, program in enumerate(programs):
        print(f"- program {index + 1}: {program}")
    print()
    print("## Input")
    print()
    print(f"- arguments of each program: {' '.join(args) or '(none)'}")
    print(f"- pseudo-terminal: {options['cols']} by {options['rows']} cells")
    print(f"- stated time: {options['seconds']:g} seconds")
    print(f"- keys that stop the program: {options['quit_text']}")
    if options["actions"]:
        print(
            f"- actions: the key {options['key_text']} {options['actions']} times, then "
            f"{options['actions']} changes of the window size"
        )
    print(f"- runs: {options['runs']} of each program, in turns")
    print()
    print("## Each run")
    print()
    header = ["run", "program", "load average"] + [title for _, title, _ in COLUMNS]
    if options["actions"]:
        header += ["milliseconds from the key to the next frame", "milliseconds from a new size to the next frame"]
    print("| " + " | ".join(header) + " |")
    print("|" + "---|" * len(header))
    for (run_index, program_index, result), load in zip(results, loads[1:]):
        cells = [str(run_index + 1), str(program_index + 1), load]
        cells += [number(result[key], digits) for key, _, digits in COLUMNS]
        if options["actions"]:
            cells += [
                ", ".join(f"{d:.1f}" for d in result["key"]) or "-",
                ", ".join(f"{d:.1f}" for d in result["size"]) or "-",
            ]
        print("| " + " | ".join(cells) + " |")
    print()
    print("## Medians")
    print()
    header = ["program"] + [title for _, title, _ in COLUMNS]
    if options["actions"]:
        header += [
            "milliseconds from the key to the next frame: shortest, median, longest",
            "milliseconds from a new size to the next frame: shortest, median, longest",
        ]
    print("| " + " | ".join(header) + " |")
    print("|" + "---|" * len(header))
    for program_index in range(len(programs)):
        own = [r for _, p, r in results if p == program_index]
        cells = [str(program_index + 1)]
        for key, _, digits in COLUMNS:
            values = [r[key] for r in own if r[key] is not None]
            cells.append(number(median(values), digits))
        if options["actions"]:
            cells.append(span([d for r in own for d in r["key"]]))
            cells.append(span([d for r in own for d in r["size"]]))
        print("| " + " | ".join(cells) + " |")
    if options["frames"]:
        print()
        print("## Each frame")
        for run_index, program_index, result in results:
            print()
            print(f"Run {run_index + 1}, program {program_index + 1}:")
            print()
            print("| frame | seconds after the start | milliseconds after the whole second | no cell | rows |")
            print("|---|---|---|---|---|")
            for index, entry in enumerate(result["each"]):
                rows = ", ".join(str(r) for r in sorted(entry["rows"])) or "-"
                print(
                    f"| {index + 1} | {entry['at']:.3f} | {entry['after_second']:.1f} | "
                    f"{'yes' if entry['no_cell'] else 'no'} | {rows} |"
                )


def load_text():
    """Returns the three load averages of the machine as text."""
    return " ".join(f"{value:.2f}" for value in os.getloadavg())


def parse(argv):
    """Returns the programs, their arguments, and the options of `argv`."""
    if "--" in argv:
        cut = argv.index("--")
        own, args = argv[:cut], argv[cut + 1 :]
    else:
        own, args = argv, []
    options = {
        "cols": 110,
        "rows": 32,
        "seconds": 10.0,
        "runs": 3,
        "quit_text": "q,y",
        "key_text": "\\t",
        "actions": 0,
        "frames": False,
    }
    programs = []
    takes = {
        "--cols": ("cols", int),
        "--rows": ("rows", int),
        "--seconds": ("seconds", float),
        "--runs": ("runs", int),
        "--quit": ("quit_text", str),
        "--key": ("key_text", str),
        "--actions": ("actions", int),
    }
    index = 0
    while index < len(own):
        word = own[index]
        if word == "--frames":
            options["frames"] = True
        elif word in takes:
            if index + 1 >= len(own):
                raise ValueError(f"The option {word} needs a value.")
            name, kind = takes[word]
            try:
                options[name] = kind(own[index + 1])
            except ValueError:
                raise ValueError(f"The value {own[index + 1]!r} of {word} is not correct.")
            index += 1
        elif word.startswith("--"):
            raise ValueError(f"The option {word} does not exist.")
        else:
            programs.append(word)
        index += 1
    if not programs:
        raise ValueError("Give the path of one program or more.")
    for name in ("cols", "rows", "runs"):
        if options[name] < 1:
            raise ValueError(f"The value of --{name} must be 1 or more.")
    if options["seconds"] <= 0 or options["actions"] < 0:
        raise ValueError(
            "The value of --seconds must be more than 0, and the value of --actions must "
            "not be negative."
        )
    options["quit"] = parse_keys(options["quit_text"])
    options["key"] = parse_keys(options["key_text"])[0]
    return programs, args, options


def main(argv):
    if argv[:1] == ["--selftest"]:
        return selftest()
    try:
        programs, args, options = parse(argv)
    except ValueError as error:
        print(error, file=sys.stderr)
        print("Read the text at the start of scripts/measure.py for the options.", file=sys.stderr)
        return 2
    loads = [load_text()]
    results = []
    try:
        for run_index in range(options["runs"]):
            for program_index, program in enumerate(programs):
                loads.append(load_text())
                result = measure(
                    program,
                    args,
                    options["cols"],
                    options["rows"],
                    options["seconds"],
                    options["quit"],
                    options["key"],
                    options["actions"],
                )
                results.append((run_index, program_index, result))
    except MeasureError as error:
        print(f"Run {run_index + 1} of program {program_index + 1}: {error}", file=sys.stderr)
        return 1
    report(programs, args, options, results, loads)
    return 0


def selftest():
    """Checks each rule of the script with no program of the workspace."""
    failures = 0

    def check(name, passed, text=""):
        nonlocal failures
        if passed:
            print(f"ok   {name}")
        else:
            print(f"FAIL {name}. {text}")
            failures += 1

    # The rule of the split: one frame ends at each copy of END_OF_FRAME, and
    # the part after the last copy is not a frame.
    data = b"\x1b[1;1Ha" + END_OF_FRAME + b"\x1b[?25l" + END_OF_FRAME + b"\x1b[?1049l"
    frames, ends = split_frames(data)
    check(
        "the script splits the output at the end of each frame",
        frames == [b"\x1b[1;1Ha", b"\x1b[?25l"]
        and ends == [7 + len(END_OF_FRAME), 7 + 2 * len(END_OF_FRAME) + 6],
        f"The frames are {frames!r}, and the ends are {ends!r}.",
    )

    # The rule of a frame that wrote no cell, with each sequence that it can
    # hold.
    empty = b"\x1b[?25l\x1b[?2026l\x1b[?2026h\x1b[12;40H"
    check(
        "a frame of the sequences of ADR 0101, a move, and a hidden cursor wrote no cell",
        wrote_no_cell(empty),
        f"The frame {empty!r} wrote a cell.",
    )
    for sequence in (b"\x1b[?2026h", b"\x1b[?2026l", b"\x1b[?25l", b"\x1b[3;7H"):
        check(
            f"a frame of the sequence {sequence!r} alone wrote no cell",
            wrote_no_cell(sequence),
        )
    check("an empty frame wrote no cell", wrote_no_cell(b""))

    # A frame that holds one character wrote a cell, also between the
    # sequences above.
    for frame in (b"a", empty + b"a", b"\x1b[5;1H\xe2\xa3\xbf\x1b[?25l"):
        check(
            f"the frame {frame!r} of one character wrote a cell",
            not wrote_no_cell(frame),
        )
    check(
        "a frame that clears the screen wrote a cell",
        not wrote_no_cell(b"\x1b[2J"),
    )

    # The rows of a frame.
    found = rows_of(b"\x1b[1;1Ht\x1b[7;3Hx\x1b[?25l\x1b[12;1H")
    check("the script reads the row of each move", found == {1, 7, 12}, f"The rows are {found}.")

    # The median of an even count of values is the mean of the two middle
    # values.
    check(
        "the median of an even count of runs",
        median([4.0, 1.0, 3.0, 2.0]) == 2.5,
        f"The median is {median([4.0, 1.0, 3.0, 2.0])}.",
    )
    check("the median of an odd count of runs", median([5, 1, 3]) == 3)

    # The keys of --quit.
    check("the script reads a list of keys", parse_keys("q,y,\\t") == [b"q", b"y", b"\t"])

    # A program that cannot start gives an error, and the child runs no code of
    # the parent. A child that ran on would print a second line, or it would
    # return 0.
    missing = os.path.join(os.path.dirname(os.path.abspath(__file__)), "no-such-program")
    try:
        measure(missing, [], 80, 24, 0.5, [b"q"])
        check("a program that cannot start gives an error", False, "The run returned a result.")
    except MeasureError as error:
        check(
            "a program that cannot start gives an error",
            "did not start" in str(error) and "code 127" in str(error),
            f"The error is {error}.",
        )

    # The child of a failed start gives its own code, also when it stops slowly.
    # The child gets this slow `_exit` from the fork, and this process calls no
    # `_exit`.
    real_exit = os._exit

    def slow_exit(code):
        time.sleep(0.2)
        real_exit(code)

    os._exit = slow_exit
    try:
        measure(missing, [], 80, 24, 0.5, [b"q"])
        check("a slow end of a failed start gives the code 127", False, "The run returned a result.")
    except MeasureError as error:
        check(
            "a slow end of a failed start gives the code 127",
            "code 127" in str(error),
            f"The error is {error}.",
        )
    finally:
        os._exit = real_exit

    # A program that stops before the end of the stated time gives an error.
    try:
        measure("/bin/sh", ["-c", "exit 0"], 80, 24, 1.0, [b"q"])
        check("a program that stops early gives an error", False, "The run returned a result.")
    except MeasureError as error:
        check(
            "a program that stops early gives an error",
            "before the end" in str(error),
            f"The error is {error}.",
        )

    # A program whose exit code is not 0 gives an error.
    try:
        measure("/bin/sh", ["-c", "read line; exit 3"], 80, 24, 0.3, [b"x\n"])
        check("an exit code that is not 0 gives an error", False, "The run returned a result.")
    except MeasureError as error:
        check(
            "an exit code that is not 0 gives an error",
            "exit code is 3" in str(error),
            f"The error is {error}.",
        )

    # A program that stops after the keys with the code 0 gives a result. The
    # program writes one frame with a character and one frame with none.
    script = (
        "printf 'a\\033[39m\\033[49m\\033[59m\\033[0m\\033[?25l"
        "\\033[39m\\033[49m\\033[59m\\033[0m'; read line"
    )
    try:
        result = measure("/bin/sh", ["-c", script], 80, 24, 0.5, [b"x\n"])
        check(
            "a program that stops after the keys gives a result",
            (result["frames"], result["no_cell"], result["a_cell"]) == (2, 1, 1),
            f"The result is {result['frames']} frames, {result['no_cell']} with no cell.",
        )
    except MeasureError as error:
        check("a program that stops after the keys gives a result", False, f"The error is {error}.")

    # The script reads the processor time of each program alone. The first
    # program uses the processor for a while, and the second program waits for
    # a line. The time of the first program must not reach the second.
    busy = "i=0; while [ $i -lt 100000 ]; do i=$((i+1)); done; read line"
    try:
        first = measure("/bin/sh", ["-c", busy], 80, 24, 0.3, [b"x\n"])
        second = measure("/bin/sh", ["-c", "read line"], 80, 24, 0.3, [b"x\n"])
        check(
            "the script reads the processor time of each program alone",
            first["processor_seconds"] > 0.02
            and second["processor_seconds"] < first["processor_seconds"] / 2,
            f"The first program used {first['processor_seconds']:.3f} seconds, and the "
            f"second program used {second['processor_seconds']:.3f} seconds.",
        )
    except MeasureError as error:
        check(
            "the script reads the processor time of each program alone",
            False,
            f"The error is {error}.",
        )

    if failures:
        print(f"{failures} checks failed.")
        return 1
    print("Each check of the script works.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
