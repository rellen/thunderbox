#!/usr/bin/env python3
"""Tell where a program in a terminal spends its processor time.

A profiler is a program that stops another program many times each second and
records the stack of each thread. One such record is a sample. A stack is the
list of the functions that run at that moment. It starts with the first
function of the thread and ends with the function at the top. A back-end is the profiler that the script
runs. The processor time of a program is the sum of its user time and its
system time.

The script starts the program in a pseudo-terminal, and it sends no key for a
stated time. It then sends the keys that stop the program. A pseudo-terminal is
a terminal that a program simulates for another program. The back-end records
the program while it runs. The script then reads the profile, which is the file
of the samples, and it writes these Markdown tables to the standard output:

- the platform. The table names the operating system, the count of
  processors, and the load average at the start and at the end. It also names
  the program, the back-end and its release, the rate, and the stated time;
- the processor share of the program, which is its processor time over the time
  of the wall clock, and the count of its context switches. A context switch
  is one stop of a thread of the program, so the count measures the wakes;
- each thread, with its processor time;
- the top functions by self time and by total time, for the whole program and
  for each thread. The self time of a function is the time of the samples with
  that function at the top of the stack. The total time also holds the time of
  each function that it calls.

The script gives each sample the processor time of that sample, and never the
time of the wall clock. A thread that waits gives no processor time, so a wait
call such as kevent or epoll_wait gets no share for its wait. Each share is a
share of the processor time in the samples of the program. samply on macOS
samples a thread that sleeps too. It can then give the processor time of a
short wake to the next sample, which waits again. The table of the processor
time writes the share of the wait calls, and a note follows when it is large.

These are the three back-ends:

    samply    macOS and Linux. samply starts the program, and the script reads
              the profile in the JSON format of the Firefox Profiler. The weight
              of each sample is its field threadCPUDelta. On Linux, samply
              needs the value 1 or lower in the file
              /proc/sys/kernel/perf_event_paranoid.
    xctrace   macOS. The script starts the program, and xctrace records it with
              the template Time Profiler and the option --attach. The script
              reads the table time-profile of the trace. The template records
              only a thread that runs, and each sample has a weight of time.
    perf      Linux. The script starts the program, and perf records it with
              the event cpu-clock and the option -p. The script reads the text
              of perf script. The event counts only a thread that runs, and the
              weight of each sample is its period.

With xctrace and perf, the stated time is the time of the record. The back-end
attaches to the program after its start, so the program runs a few seconds
longer than the stated time. Neither back-end records the start of the program.

The script finds each back-end in the folders of PATH. It runs xctrace through
xcrun, so the variable DEVELOPER_DIR selects the Xcode of xctrace. The script
builds nothing, so build the program first. A release build with the tables of
the source lines also gives the names of the inlined functions.
docs/contributor/processor-time.md gives the commands. Run the script from the
root of the workspace. This command records a release build for 60 seconds with
samply:

    python3 scripts/profile.py target/release/thunderbox \\
        -- dashboards/variables.toml

Each argument after -- goes to the program. These options change the run:

    --backend NAME       samply, xctrace, or perf. The default is samply.
    --backend-path PATH  The path of the program of the back-end. The default
                         is the name of the back-end in the folders of PATH.
    --seconds N          The stated time in seconds. The default is 60.
    --rate N             The rate of the samples of samply and perf, as samples
                         in each second. The default is 1000. Time Profiler
                         sets its own rate, so xctrace takes no --rate.
    --cols N             The width of the pseudo-terminal in cells. The default
                         is 110.
    --rows N             The height of the pseudo-terminal in cells. The
                         default is 32.
    --quit KEYS          The keys that stop the program, with a comma between
                         two keys. The default is q,y.
    --top N              The count of the functions in each table. The
                         default is 10.
    --folded FILE        Also write the folded stacks into FILE. A folded stack
                         is one line that holds the names of a stack and its
                         processor time in microseconds. inferno-flamegraph
                         turns the file into a picture for a person.
    --keep DIR           Keep the files of the back-end in DIR. DIR must not
                         exist, or it must be empty. With no --keep, the script
                         removes each file that it made.
    --full-names         Keep the generic arguments of each name, such as
                         <T>. The default removes them.

A key can hold an escape of Python, such as \\t or \\x1b. The script reads each
key with the codec unicode_escape.

The script returns one of these codes:

    0    The run passed, and the script wrote the tables.
    1    The run failed. The program did not start, it stopped before the end
         of the stated time, it did not stop after the keys, or its exit code
         is not 0. The back-end returned an error, or the profile holds no
         processor time of the program.
    2    An argument is not correct.
    3    The back-end cannot run here. The script did not find it, or the
         operating system does not have it.
    130  Ctrl+C stopped the script.

Run the self test to confirm that each rule of the script still works:

    python3 scripts/profile.py --selftest

The self test needs no build and no profiler. It holds a small profile of each
back-end. It also runs two small scripts of the shell /bin/sh in place of
samply and perf.
ADR 0193 in docs/contributor/adr records the decisions of this script.
"""

import collections
import ctypes
import ctypes.util
import json
import os
import platform
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ElementTree

# The runner of scripts/measure.py starts the program in a pseudo-terminal, and
# it reads the output and the exit code. This script uses the same runner, so
# a fix of the runner applies to both scripts. ADR 0183 in docs/contributor/adr
# records the runner.
#
# Python also holds a module of the name `profile`. Python puts the folder of
# this script first in its path, so an import of that module would read this
# file. The script imports no module that needs it.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import measure  # noqa: E402

# The operating systems of each back-end, as platform.system() names them.
SYSTEMS = {
    "samply": ("Darwin", "Linux"),
    "xctrace": ("Darwin",),
    "perf": ("Linux",),
}

# The time in seconds that the script waits for the program to appear below a
# back-end that starts it.
FIND_LIMIT = 10.0

# The time in seconds that a back-end can take after the stated time. xctrace
# needs time to start and to save the trace. samply needs time to read the
# names of the functions after the program stops.
BACKEND_LIMIT = 180.0

# The time in seconds that an export of a back-end can take.
EXPORT_LIMIT = 600.0

# The time in seconds between the signal SIGTERM and the signal SIGKILL, when
# the script ends a back-end.
GRACE = 5.0

# The share of the wait calls, in percent, above which the report adds a note.
WAIT_NOTE = 10.0

# The functions that a thread calls when it waits. A sample can hold one of
# these functions at the top of the stack. Its weight is then the processor
# time of the call itself, and never the time of the wait. The table of the processor time
# writes their share. A large share tells that the back-end gave the processor
# time of a short wake between two samples to the wait call.
WAIT_CALLS = {
    "kevent",
    "kevent64",
    "kevent_id",
    "mach_msg",
    "mach_msg2_trap",
    "mach_msg_trap",
    "mach_msg_overwrite",
    "__psynch_cvwait",
    "__psynch_mutexwait",
    "__semwait_signal",
    "__select",
    "__ulock_wait",
    "__ulock_wait2",
    "__workq_kernreturn",
    "semaphore_timedwait_trap",
    "semaphore_wait_trap",
    "poll",
    "epoll_wait",
    "epoll_pwait",
    "epoll_pwait2",
    "futex_wait",
    "nanosleep",
    "clock_nanosleep",
    "__GI___clock_nanosleep",
    "syscall",
}


class ArgumentFault(Exception):
    """An argument that is not correct. The exit code is 2."""


class NoBackend(Exception):
    """A back-end that cannot run on this machine. The exit code is 3."""


class RunFault(Exception):
    """A run that gave no profile. The exit code is 1."""


# The names of the functions.


def short_name(name):
    """Returns `name` with no generic arguments.

    A list of generic arguments starts with `<` after a letter, a digit, `_`,
    `}`, or `::`. The function removes that list, and the `::` before it. A `<` at
    the start of a name, or after a space, starts a type of the form
    `<Type as Trait>`, and the function keeps it. Inside a list, the arrow `->`
    holds no end of a list.
    """
    out = []
    index = 0
    while index < len(name):
        char = name[index]
        turbofish = out[-2:] == [":", ":"]
        generic = char == "<" and (turbofish or (out and (out[-1].isalnum() or out[-1] in "_}")))
        if not generic:
            out.append(char)
            index += 1
            continue
        if turbofish:
            del out[-2:]
        depth = 0
        while index < len(name):
            char = name[index]
            if char == "<":
                depth += 1
            elif char == ">" and name[index - 1] != "-":
                depth -= 1
                if depth == 0:
                    break
            index += 1
        index += 1
    return "".join(out)


# A Rust name of the form of the compiler. The form v0 starts with _R, and the
# older form starts with _ZN and ends with a hash.
MANGLED = re.compile(r"^_?(_R|_ZN)")

# The hash at the end of a name of the older form.
LEGACY_HASH = re.compile(r"::h[0-9a-f]{16}$")

# The hash of a crate that c++filt of binutils writes in a name of the form
# v0, such as `alloc[e28d75705e8becf9]::vec::Vec`.
CRATE_HASH = re.compile(r"(?<=[A-Za-z0-9_])\[[0-9a-f]{1,16}\]")


def demangle(names):
    """Returns a dictionary from each name of the compiler to its readable form.

    The program c++filt of LLVM and of binutils reads the Rust forms. The
    script gives it all the names in one call. A machine with no c++filt keeps
    each name as it is. The function also removes the hash of each crate and
    the hash at the end of a name of the older form.
    """
    mangled = sorted({name for name in names if MANGLED.match(name)})
    result = {}
    if mangled:
        tool = shutil.which("c++filt")
        if tool:
            try:
                done = subprocess.run(
                    [tool],
                    input="\n".join(mangled) + "\n",
                    capture_output=True,
                    text=True,
                    timeout=EXPORT_LIMIT,
                )
                lines = done.stdout.splitlines()
                if done.returncode == 0 and len(lines) == len(mangled):
                    result = dict(zip(mangled, lines))
            except (OSError, subprocess.SubprocessError):
                result = {}
    return {name: CRATE_HASH.sub("", LEGACY_HASH.sub("", result.get(name, name))) for name in names}


def clean_samples(samples, full_names):
    """Returns `samples` with a readable name for each function."""
    names = {name for _, _, stack, _ in samples for name in stack}
    readable = demangle(names)
    if not full_names:
        readable = {name: short_name(text) for name, text in readable.items()}
    return [
        (thread, tid, tuple(readable[name] for name in stack), weight)
        for thread, tid, stack, weight in samples
    ]


# The readers of the profiles. Each reader returns a list of samples. A sample
# is a tuple of four values. The first two are the name and the id of its
# thread. The third is its stack from the first function to the top. The last
# is its processor time in microseconds.


def parse_samply(profile, syms=None, pid=None):
    """Reads a profile of samply, and the file of the names beside it.

    `profile` and `syms` are the decoded JSON. With `pid`, the function reads
    the threads of that process alone. samply on Linux can add a suffix such
    as `.1` to the id of the process, and the function ignores it. The weight of each sample is its field
    threadCPUDelta. A thread that waits gives the value 0, so its samples get
    no processor time. Raises RunFault when a thread holds no such field.
    """
    units = profile.get("meta", {}).get("sampleUnits", {})
    scale = {"µs": 1.0, "ms": 1000.0, "ns": 0.001}.get(units.get("threadCPUDelta", "µs"))
    if scale is None:
        raise RunFault(f"The profile states the unit {units.get('threadCPUDelta')!r} for threadCPUDelta.")
    libs = profile.get("libs", [])
    tables = {}
    for entry in (syms or {}).get("data", []):
        strings = syms["string_table"]
        table = entry.get("symbol_table", [])
        known = {}
        for address, index in entry.get("known_addresses", []):
            symbol = table[index]
            names = [strings[symbol["symbol"]]]
            frames = symbol.get("frames") or []
            if len(frames) > 1:
                # The list of frames starts with the innermost inlined
                # function. The last frame is the function of the symbol, and
                # the name of the symbol holds its whole path.
                names = [strings[frame["function"]] for frame in frames[:-1]] + names
            known[address] = names
        for key in (entry.get("code_id"), entry.get("debug_name")):
            if key:
                tables[key.upper()] = known
    samples = []
    for thread in profile.get("threads", []):
        # samply on Linux writes the id of a process after an exec as
        # "PID.N", such as "12.1".
        if pid is not None and str(thread.get("pid")).split(".")[0] != str(pid):
            continue
        name = thread.get("name") or "thread"
        tid = str(thread.get("tid", ""))
        strings = thread["stringArray"]
        stack_table = thread["stackTable"]
        frame_table = thread["frameTable"]
        func_table = thread["funcTable"]
        resource_table = thread["resourceTable"]
        data = thread["samples"]
        deltas = data.get("threadCPUDelta")
        if deltas is None:
            raise RunFault(
                f"The thread {name} of the profile holds no field threadCPUDelta. The script "
                "weighs each sample by its processor time, and samply gives no such time here."
            )

        def frame_names(frame):
            func = frame_table["func"][frame]
            text = strings[func_table["name"][func]]
            resource = func_table["resource"][func]
            lib = None
            if resource is not None and resource >= 0:
                lib = resource_table["lib"][resource]
            if lib is None or not text.startswith("0x"):
                return [text]
            info = libs[lib]
            known = tables.get((info.get("codeId") or "").upper()) or tables.get(
                (info.get("debugName") or "").upper()
            )
            if known is not None and frame_table["address"][frame] in known:
                return known[frame_table["address"][frame]]
            return [f"{text} in {info.get('name', 'a library')}"]

        stacks = {}

        def stack_of(index):
            if index in stacks:
                return stacks[index]
            names = []
            walk = index
            while walk is not None:
                names.extend(frame_names(stack_table["frame"][walk]))
                walk = stack_table["prefix"][walk]
            stacks[index] = tuple(reversed(names))
            return stacks[index]

        for index, stack in enumerate(data["stack"]):
            delta = deltas[index] or 0
            if stack is None or delta <= 0:
                continue
            samples.append((name, tid, stack_of(stack), delta * scale))
    return samples


# The name of a thread in the table of xctrace, such as
# "Main Thread (0x15123f05) (thunderbox, pid: 14632)".
XCTRACE_THREAD = re.compile(r"^(.*?) \(0x[0-9a-fA-F]+\)")

# The nanoseconds of one microsecond. The field weight of xctrace holds
# nanoseconds, and the script counts microseconds.
XCTRACE_UNIT = 1000.0


def parse_xctrace(text, pid=None):
    """Reads the table time-profile of a trace of xctrace, as XML.

    xctrace writes each value one time with an attribute `id`, and later
    rows point at it with an attribute `ref`. The template Time Profiler
    records only a thread that runs. The function also drops each row whose
    state is not `Running`, so a thread that waits gets no processor time. The
    weight of each row holds nanoseconds.
    """
    root = ElementTree.fromstring(text)
    ids = {}
    for element in root.iter():
        if "id" in element.attrib:
            ids[element.attrib["id"]] = element

    def resolve(element):
        if element is not None and "ref" in element.attrib:
            return ids[element.attrib["ref"]]
        return element

    samples = []
    for row in root.iter("row"):
        cells = {}
        for child in row:
            cells.setdefault(child.tag, resolve(child))
        thread = cells.get("thread")
        state = cells.get("thread-state")
        weight = cells.get("weight")
        if thread is None or weight is None:
            continue
        if state is not None and (state.text or state.get("fmt")) != "Running":
            continue
        if pid is not None:
            process = resolve(thread.find("process"))
            found = resolve(process.find("pid")) if process is not None else None
            if found is not None and found.text != str(pid):
                continue
        label = thread.get("fmt", "thread")
        match = XCTRACE_THREAD.match(label)
        name = match.group(1) if match else label
        tid_element = resolve(thread.find("tid"))
        tid = tid_element.text if tid_element is not None else ""
        backtrace = cells.get("tagged-backtrace")
        if backtrace is None:
            backtrace = cells.get("backtrace")
        names = []
        if backtrace is not None:
            for frame in backtrace:
                frame = resolve(frame)
                if frame.tag != "frame":
                    continue
                names.append(frame.get("name") or frame.get("addr") or "unknown")
        if not names:
            names = ["(no stack)"]
        samples.append((name, tid, tuple(reversed(names)), int(weight.text) / XCTRACE_UNIT))
    return samples


# A frame of perf script with the fields ip, sym, and dso, such as
# "	    55d0c3a4b2c1 thunderbox::main (/target/release/thunderbox)".
PERF_FRAME = re.compile(r"^\s+([0-9a-fA-F]+)\s+(.*?)\s+\(([^()]*)\)\s*$")

# A frame of perf script with no dso.
PERF_FRAME_ALONE = re.compile(r"^\s+([0-9a-fA-F]+)\s+(.*?)\s*$")

# The nanoseconds of one microsecond. The field period of the event cpu-clock
# holds nanoseconds, and the script counts microseconds.
PERF_UNIT = 1000.0


def parse_perf(text):
    """Reads the text of `perf script -F comm,tid,period,ip,sym,dso`.

    Each sample starts with a line of the name of the thread, its id, and its
    period. The lines of the stack follow, with the top of the stack first. An
    empty line ends the sample. perf writes the frames of the inlined functions
    of one address after the frame of the symbol, with the dso `inlined`. The
    innermost inlined function comes first, and the last one is the function
    of the symbol. The function puts the inlined functions above the symbol,
    and it keeps the name of the symbol, which holds the whole path. The event cpu-clock counts only the time of a
    thread that runs, so a thread that waits gives no sample. The period of
    each sample holds nanoseconds.
    """
    samples = []
    head = None
    frames = []

    def finish():
        if head is None:
            return
        thread, tid, period = head
        names = []
        index = 0
        while index < len(frames):
            address, name, _ = frames[index]
            index += 1
            inlined = []
            while index < len(frames) and frames[index][2] == "inlined" and frames[index][0] == address:
                inlined.append(frames[index][1])
                index += 1
            names.extend(inlined[:-1])
            names.append(name)
        names = names or ["(no stack)"]
        samples.append((thread, tid, tuple(reversed(names)), period / PERF_UNIT))

    for line in text.splitlines():
        if not line.strip():
            finish()
            head = None
            frames = []
            continue
        if not line[0].isspace():
            finish()
            frames = []
            parts = line.rsplit(None, 2)
            if len(parts) != 3 or not parts[1].isdigit() or not parts[2].isdigit():
                raise RunFault(f"The script cannot read the line {line!r} of perf script.")
            head = (parts[0].strip(), parts[1], int(parts[2]))
            continue
        found = PERF_FRAME.match(line) or PERF_FRAME_ALONE.match(line)
        if not found:
            raise RunFault(f"The script cannot read the line {line!r} of perf script.")
        name = found.group(2)
        dso = found.group(3) if found.re is PERF_FRAME else None
        if name in ("", "[unknown]"):
            name = f"0x{found.group(1)} in {os.path.basename(dso) if dso else 'an unknown file'}"
        frames.append((found.group(1), name, dso))
    finish()
    return samples


# The analysis.


def analyse(samples):
    """Returns the processor time of each thread and of each function.

    The result is a dictionary with these keys:

    - `total`: the processor time of all the samples, in microseconds;
    - `threads`: a dictionary from the name of each thread to a pair of the set
      of its ids and its processor time;
    - `self` and `inclusive`: dictionaries from the name of a thread, and from
      None for the whole program, to a Counter of the time of each function;
    - `waits`: the processor time of the samples with a wait call at the top.

    The total time of a function counts each sample one time, also when the
    function calls itself.
    """
    total = 0.0
    waits = 0.0
    threads = {}
    own = collections.defaultdict(collections.Counter)
    inclusive = collections.defaultdict(collections.Counter)
    for thread, tid, stack, weight in samples:
        total += weight
        ids, time_of = threads.get(thread, (set(), 0.0))
        ids.add(tid)
        threads[thread] = (ids, time_of + weight)
        top = stack[-1]
        if top in WAIT_CALLS:
            waits += weight
        for key in (None, thread):
            own[key][top] += weight
            for name in set(stack):
                inclusive[key][name] += weight
    return {"total": total, "threads": threads, "self": own, "inclusive": inclusive, "waits": waits}


def folded(samples):
    """Returns the folded stacks of `samples`, one line for each stack.

    The first name of each line is the name of the thread. inferno-flamegraph
    splits a line at each `;`, so the function writes `,` in place of a `;`
    inside a name. The count of each line is the processor time in whole
    microseconds. The lines stand in the order of the text.
    """
    counts = collections.Counter()
    for thread, _, stack, weight in samples:
        names = [thread, *stack]
        counts[";".join(name.replace(";", ",") for name in names)] += weight
    return [f"{key} {round(value)}" for key, value in sorted(counts.items()) if round(value) > 0]


# The processor time and the context switches of a process that runs.


class TaskInfo(ctypes.Structure):
    """The struct proc_taskinfo of macOS, which proc_pidinfo fills."""

    _fields_ = [
        ("virtual_size", ctypes.c_uint64),
        ("resident_size", ctypes.c_uint64),
        ("total_user", ctypes.c_uint64),
        ("total_system", ctypes.c_uint64),
        ("threads_user", ctypes.c_uint64),
        ("threads_system", ctypes.c_uint64),
        ("policy", ctypes.c_int32),
        ("faults", ctypes.c_int32),
        ("pageins", ctypes.c_int32),
        ("cow_faults", ctypes.c_int32),
        ("messages_sent", ctypes.c_int32),
        ("messages_received", ctypes.c_int32),
        ("syscalls_mach", ctypes.c_int32),
        ("syscalls_unix", ctypes.c_int32),
        ("csw", ctypes.c_int32),
        ("threadnum", ctypes.c_int32),
        ("numrunning", ctypes.c_int32),
        ("priority", ctypes.c_int32),
    ]


class Timebase(ctypes.Structure):
    """The struct mach_timebase_info of macOS."""

    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


# The flavor PROC_PIDTASKINFO of proc_pidinfo.
PROC_PIDTASKINFO = 4


def usage_of(pid):
    """Returns the processor time in seconds and the context switches of `pid`.

    The process must still run. On Linux the function reads /proc. On macOS it
    calls proc_pidinfo, whose times count the ticks of the clock of the
    machine. mach_timebase_info gives the nanoseconds of one tick. Returns
    None on another system, and when the system gives no answer.
    """
    system = platform.system()
    if system == "Linux":
        try:
            with open(f"/proc/{pid}/stat") as handle:
                fields = handle.read().rsplit(")", 1)[1].split()
            # The fields after the name start at field 3, so utime, which is
            # field 14, has the index 11.
            ticks = int(fields[11]) + int(fields[12])
            switches = 0
            for task in os.listdir(f"/proc/{pid}/task"):
                with open(f"/proc/{pid}/task/{task}/status") as handle:
                    for line in handle:
                        if line.startswith(("voluntary_ctxt_switches:", "nonvoluntary_ctxt_switches:")):
                            switches += int(line.split()[1])
            return ticks / os.sysconf("SC_CLK_TCK"), switches
        except (OSError, ValueError, IndexError):
            return None
    if system == "Darwin":
        try:
            library = ctypes.CDLL(ctypes.util.find_library("proc") or "/usr/lib/libproc.dylib")
            info = TaskInfo()
            size = library.proc_pidinfo(
                ctypes.c_int(pid),
                ctypes.c_int(PROC_PIDTASKINFO),
                ctypes.c_uint64(0),
                ctypes.byref(info),
                ctypes.c_int(ctypes.sizeof(info)),
            )
            if size != ctypes.sizeof(info):
                return None
            base = Timebase()
            ctypes.CDLL(None).mach_timebase_info(ctypes.byref(base))
            nanoseconds = (info.total_user + info.total_system) * base.numer / base.denom
            return nanoseconds / 1e9, info.csw
        except (OSError, AttributeError):
            return None
    return None


def children_of(pid):
    """Returns the ids of the processes whose parent is `pid`."""
    found = []
    if platform.system() == "Linux":
        for entry in os.listdir("/proc"):
            if not entry.isdigit():
                continue
            try:
                with open(f"/proc/{entry}/stat") as handle:
                    fields = handle.read().rsplit(")", 1)[1].split()
            except OSError:
                continue
            if fields[1] == str(pid):
                found.append(int(entry))
        return found
    done = subprocess.run(["ps", "-A", "-o", "pid=,ppid="], capture_output=True, text=True)
    for line in done.stdout.splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1] == str(pid):
            found.append(int(parts[0]))
    return found


def alive(pid):
    """Returns True when the process `pid` exists."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


# The back-ends.


def backend_command(options):
    """Returns the command that starts the back-end of `options`.

    Raises NoBackend when the script does not find the program.
    """
    name = options["backend"]
    path = options["backend_path"]
    if path:
        if not (os.path.isfile(path) and os.access(path, os.X_OK)):
            raise NoBackend(f"The back-end {name} is not at {path}, or the file is not a program.")
        return [path]
    if name == "xctrace":
        found = shutil.which("xcrun")
        if not found:
            raise NoBackend("The script did not find xcrun, which runs xctrace. Install Xcode.")
        return [found, "xctrace"]
    found = shutil.which(name)
    if not found:
        hints = {
            "samply": "Run the script inside `nix shell --inputs-from . nixpkgs#samply`.",
            "perf": "Install perf for the kernel of this machine.",
        }
        raise NoBackend(f"The script did not find {name} in PATH. {hints[name]}")
    return [found]


def check_system(name, system):
    """Raises NoBackend when the operating system `system` has no back-end `name`."""
    if system not in SYSTEMS[name]:
        raise NoBackend(
            f"The back-end {name} runs on {' and '.join(SYSTEMS[name])}, and this machine runs {system}."
        )


def version_of(command, name):
    """Returns the release of the back-end as the back-end writes it."""
    words = ["version"] if name == "xctrace" else ["--version"]
    try:
        done = subprocess.run(command + words, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.SubprocessError) as error:
        return f"unknown ({error})"
    lines = (done.stdout + done.stderr).strip().splitlines()
    return lines[0].strip() if lines else "unknown"


def end_group(process):
    """Ends the back-end `process` and its group, first with SIGTERM and then with SIGKILL."""
    if process.poll() is not None:
        return
    try:
        os.killpg(process.pid, signal.SIGTERM)
    except ProcessLookupError:
        return
    try:
        process.wait(GRACE)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()


def log_tail(path):
    """Returns the last lines of the log of a back-end, for an error."""
    try:
        with open(path, errors="replace") as handle:
            lines = handle.read().strip().splitlines()
    except OSError:
        return "The back-end wrote no log."
    if not lines:
        return "The back-end wrote nothing."
    return "The back-end wrote: " + " | ".join(line.strip() for line in lines[-8:])


# A sequence of a terminal, which the last text of the terminal drops.
TERMINAL_SEQUENCE = re.compile(r"\x1b(\[[0-9;?]*[ -/]*[@-~]|\][^\x07]*\x07|.)")


def screen_tail(run):
    """Returns the last lines of text that the program wrote, for an error.

    A program that stops early often writes the reason. The function drops
    each sequence of the terminal, and it keeps the last 6 lines that hold
    text.
    """
    text = TERMINAL_SEQUENCE.sub("", bytes(run.data).decode("utf-8", errors="replace"))
    lines = [line.strip() for line in text.replace("\r", "\n").split("\n") if line.strip()]
    if not lines:
        return "The terminal holds no text."
    return "The terminal holds: " + " | ".join(lines[-6:])


def send_quit(run, fd, keys):
    """Sends `keys` to the program, with a pause between two keys."""
    for index, key in enumerate(keys):
        if index:
            run.read_until(time.monotonic() + measure.QUIT_PAUSE)
            if run.poll():
                return
        try:
            os.write(fd, key)
        except OSError:
            return


def wait_for(run, limit, what):
    """Reads the output until the process of `run` stops, or raises RunFault at `limit` seconds."""
    deadline = time.monotonic() + limit
    while not run.poll():
        if time.monotonic() >= deadline:
            run.stop()
            raise RunFault(f"{what} did not stop in {limit:g} seconds after the keys.")
        run.read_until(min(deadline, time.monotonic() + 0.05))
    run.read_until(time.monotonic() + 0.2)


def record_launch(options, command, workdir):
    """Records the program with a back-end that starts it, which is samply.

    The back-end runs in the pseudo-terminal, and the program inherits the
    terminal. The program is the child process of the back-end. samply returns
    the exit code of the program.
    """
    output = os.path.join(workdir, "profile.json")
    arguments = command[1:] + [
        "record",
        "--save-only",
        "--unstable-presymbolicate",
        "-r",
        str(options["rate"]),
        "-o",
        output,
        "--",
        options["program"],
        *options["args"],
    ]
    pid, fd, began = measure.start(command[0], arguments, options["cols"], options["rows"])
    run = measure.Run(command[0], pid, fd, began)
    target = None
    try:
        deadline = time.monotonic() + FIND_LIMIT
        while target is None:
            run.read_until(time.monotonic() + 0.05)
            if run.closed or run.poll():
                break
            found = children_of(pid)
            if found:
                target = found[0]
            elif time.monotonic() >= deadline:
                raise RunFault(f"The program did not appear below the back-end in {FIND_LIMIT:g} seconds.")
        run.read_until(began + options["seconds"])
        if run.closed or run.poll() or target is None or not alive(target):
            run.read_until(time.monotonic() + 0.2)
            if not run.poll():
                run.stop()
            raise RunFault(
                f"The program stopped before the end of the stated time. {measure.describe(run.status)} "
                f"{screen_tail(run)}"
            )
        usage = usage_of(target)
        wall = time.monotonic() - began
        send_quit(run, fd, options["quit"])
        wait_for(run, BACKEND_LIMIT, "The back-end")
    except BaseException:
        run.stop()
        raise
    finally:
        os.close(fd)
        if target is not None and alive(target):
            try:
                os.kill(target, signal.SIGKILL)
            except ProcessLookupError:
                pass
    code = os.waitstatus_to_exitcode(run.status)
    if code != 0:
        raise RunFault(
            f"The back-end or the program returned an error. {measure.describe(run.status)} {screen_tail(run)}"
        )
    try:
        with open(output) as handle:
            profile = json.load(handle)
    except (OSError, ValueError) as error:
        raise RunFault(f"The back-end wrote no profile that the script can read: {error}.")
    syms = None
    side = os.path.join(workdir, "profile.syms.json")
    if os.path.exists(side):
        with open(side) as handle:
            syms = json.load(handle)
    return target, usage, wall, parse_samply(profile, syms, target)


def attach_arguments(options, workdir, pid):
    """Returns the arguments of a back-end that records the process `pid`, which runs now."""
    seconds = options["seconds"]
    if options["backend"] == "xctrace":
        return [
            "record",
            "--template",
            "Time Profiler",
            "--no-prompt",
            "--output",
            os.path.join(workdir, "profile.trace"),
            "--time-limit",
            f"{round(seconds * 1000)}ms",
            "--attach",
            str(pid),
        ]
    return [
        "record",
        "-e",
        "cpu-clock",
        "-F",
        str(options["rate"]),
        "--call-graph",
        "dwarf",
        "-p",
        str(pid),
        "-o",
        os.path.join(workdir, "perf.data"),
        "--",
        "sleep",
        f"{seconds:g}",
    ]


def export(options, command, workdir, pid):
    """Turns the file of the back-end into text, and returns the samples of the process `pid`.

    perf records the process `pid` alone, so its text holds no other process.
    """
    log = os.path.join(workdir, "export.log")
    if options["backend"] == "xctrace":
        target = os.path.join(workdir, "time-profile.xml")
        arguments = [
            "export",
            "--input",
            os.path.join(workdir, "profile.trace"),
            "--xpath",
            '/trace-toc/run[@number="1"]/data/table[@schema="time-profile"]',
            "--output",
            target,
        ]
    else:
        target = os.path.join(workdir, "perf-script.txt")
        arguments = [
            "script",
            "-i",
            os.path.join(workdir, "perf.data"),
            "-F",
            "comm,tid,period,ip,sym,dso",
        ]
    with open(log, "wb") as errors:
        if options["backend"] == "xctrace":
            done = subprocess.run(
                command + arguments, stdout=errors, stderr=subprocess.STDOUT, timeout=EXPORT_LIMIT
            )
        else:
            with open(target, "wb") as text:
                done = subprocess.run(command + arguments, stdout=text, stderr=errors, timeout=EXPORT_LIMIT)
    if done.returncode != 0:
        raise RunFault(f"The export of the back-end returned the code {done.returncode}. {log_tail(log)}")
    with open(target, encoding="utf-8", errors="replace") as handle:
        text = handle.read()
    if options["backend"] == "xctrace":
        return parse_xctrace(text, pid)
    return parse_perf(text)


def record_attach(options, command, workdir):
    """Records the program with a back-end that attaches to it, which is xctrace or perf.

    The script starts the program in the pseudo-terminal, so the program is a
    process that the script started. xctrace gives a program that it starts no
    terminal, so the script never asks it to start the program. The back-end
    records for the stated time, and it then stops by itself.
    """
    pid, fd, began = measure.start(options["program"], options["args"], options["cols"], options["rows"])
    run = measure.Run(options["program"], pid, fd, began)
    log = os.path.join(workdir, "record.log")
    process = None
    try:
        with open(log, "wb") as handle:
            process = subprocess.Popen(
                command + attach_arguments(options, workdir, pid),
                stdin=subprocess.DEVNULL,
                stdout=handle,
                stderr=subprocess.STDOUT,
                start_new_session=True,
            )
        deadline = time.monotonic() + options["seconds"] + BACKEND_LIMIT
        while process.poll() is None:
            run.read_until(time.monotonic() + 0.1)
            if run.closed or run.poll():
                run.read_until(time.monotonic() + 0.2)
                if not run.poll():
                    run.stop()
                raise RunFault(
                    "The program stopped before the back-end ended its record. "
                    f"{measure.describe(run.status)} {screen_tail(run)}"
                )
            if time.monotonic() >= deadline:
                raise RunFault(
                    f"The back-end did not stop in {options['seconds'] + BACKEND_LIMIT:g} seconds. "
                    f"{log_tail(log)}"
                )
        if process.returncode != 0:
            raise RunFault(f"The back-end returned the code {process.returncode}. {log_tail(log)}")
        if run.closed or run.poll():
            raise RunFault(
                f"The program stopped before the end of the record. {measure.describe(run.status)} "
                f"{screen_tail(run)}"
            )
        usage = usage_of(pid)
        wall = time.monotonic() - began
        send_quit(run, fd, options["quit"])
        wait_for(run, measure.STOP_LIMIT, "The program")
    except BaseException:
        if process is not None:
            end_group(process)
        run.stop()
        raise
    finally:
        os.close(fd)
    code = os.waitstatus_to_exitcode(run.status)
    if code != 0:
        raise RunFault(f"The program returned an error. {measure.describe(run.status)} {screen_tail(run)}")
    return pid, usage, wall, export(options, command, workdir, pid)


# The report.


def milliseconds(value):
    """Returns the text of `value` microseconds as milliseconds."""
    return f"{value / 1000:.1f}"


def percent(part, whole):
    """Returns the text of `part` as a percent of `whole`."""
    if not whole:
        return "-"
    return f"{100 * part / whole:.1f}"


def function_table(title, counter, whole, top):
    """Returns the lines of one table of the top functions of `counter`."""
    lines = [f"### {title}", ""]
    lines.append("| rank | function | milliseconds | percent of the processor time in the samples |")
    lines.append("|---|---|---|---|")
    ranked = sorted(counter.items(), key=lambda item: (-item[1], item[0]))[:top]
    for rank, (name, value) in enumerate(ranked, start=1):
        cell = name.replace("|", "\\|")
        lines.append(f"| {rank} | `{cell}` | {milliseconds(value)} | {percent(value, whole)} |")
    lines.append("")
    return lines


def report(info, analysis, top):
    """Returns the Markdown text of the report."""
    total = analysis["total"]
    lines = ["## Platform", ""]
    lines.append(f"- operating system: {info['system']}")
    lines.append(f"- processors: {info['processors']}")
    lines.append(f"- load average at the start: {info['load_start']}")
    lines.append(f"- load average at the end: {info['load_end']}")
    lines.append(f"- python: {info['python']}")
    lines.append(f"- program: {info['program']}")
    lines.append(f"- arguments of the program: {' '.join(info['args']) or '(none)'}")
    lines.append(f"- pseudo-terminal: {info['cols']} by {info['rows']} cells")
    lines.append(f"- back-end: {info['backend']}, {info['version']}")
    lines.append(f"- rate: {info['rate']}")
    lines.append(f"- stated time: {info['seconds']:g} seconds")
    lines.append("")
    lines.append("## Processor time")
    lines.append("")
    lines.append("| measure | value |")
    lines.append("|---|---|")
    lines.append(f"| seconds from the start of the program to the read of its processor time | {info['wall']:.2f} |")
    usage = info["usage"]
    if usage is None:
        lines.append("| processor time of the program, seconds | not measured |")
        lines.append("| processor share of the program, percent | not measured |")
        lines.append("| context switches | not measured |")
    else:
        seconds, switches = usage
        lines.append(f"| processor time of the program, seconds | {seconds:.3f} |")
        lines.append(f"| processor share of the program, percent | {100 * seconds / info['wall']:.2f} |")
        lines.append(f"| context switches | {switches} |")
        lines.append(f"| context switches each second | {switches / info['wall']:.1f} |")
    lines.append(f"| processor time in the samples, seconds | {total / 1e6:.3f} |")
    lines.append(f"| samples with processor time | {info['count']} |")
    lines.append(
        f"| percent of the processor time in the samples with a wait call at the top | "
        f"{percent(analysis['waits'], total)} |"
    )
    lines.append("")
    if total and 100 * analysis["waits"] / total > WAIT_NOTE:
        lines.append(
            f"More than {WAIT_NOTE:g} percent of the processor time has a wait call at the top of the "
            "stack. A thread that wakes for less than the time between two samples gives the processor "
            "time of that wake to the next sample, and that sample waits again. The tables therefore do "
            "not show where that time went. Record again with a back-end that samples only a thread that "
            "runs: xctrace on macOS, and perf or samply on Linux."
        )
        lines.append("")
    lines.append("## Threads")
    lines.append("")
    lines.append("| thread | threads of this name | milliseconds | percent of the processor time in the samples |")
    lines.append("|---|---|---|---|")
    order = sorted(analysis["threads"].items(), key=lambda item: (-item[1][1], item[0]))
    for name, (ids, value) in order:
        lines.append(f"| `{name}` | {len(ids)} | {milliseconds(value)} | {percent(value, total)} |")
    lines.append("")
    lines.append("## The whole program")
    lines.append("")
    lines += function_table("Self time", analysis["self"][None], total, top)
    lines += function_table("Total time", analysis["inclusive"][None], total, top)
    for name, _ in order:
        lines.append(f"## The threads `{name}`")
        lines.append("")
        lines += function_table("Self time", analysis["self"][name], total, top)
        lines += function_table("Total time", analysis["inclusive"][name], total, top)
    return "\n".join(lines).rstrip() + "\n"


# The command line.


def parse(argv):
    """Returns the options of `argv`. Raises ArgumentFault for each fault."""
    if "--" in argv:
        cut = argv.index("--")
        own, args = argv[:cut], argv[cut + 1 :]
    else:
        own, args = argv, []
    options = {
        "backend": "samply",
        "backend_path": None,
        "seconds": 60.0,
        "rate": 1000,
        "cols": 110,
        "rows": 32,
        "quit_text": "q,y",
        "top": 10,
        "folded": None,
        "keep": None,
        "full_names": False,
        "args": args,
    }
    takes = {
        "--backend": ("backend", str),
        "--backend-path": ("backend_path", str),
        "--seconds": ("seconds", float),
        "--rate": ("rate", int),
        "--cols": ("cols", int),
        "--rows": ("rows", int),
        "--quit": ("quit_text", str),
        "--top": ("top", int),
        "--folded": ("folded", str),
        "--keep": ("keep", str),
    }
    given = set()
    programs = []
    index = 0
    while index < len(own):
        word = own[index]
        if word == "--full-names":
            options["full_names"] = True
        elif word in takes:
            if index + 1 >= len(own):
                raise ArgumentFault(f"The option {word} needs a value.")
            name, kind = takes[word]
            try:
                options[name] = kind(own[index + 1])
            except ValueError:
                raise ArgumentFault(f"The value {own[index + 1]!r} of {word} is not correct.")
            given.add(word)
            index += 1
        elif word.startswith("--"):
            raise ArgumentFault(f"The option {word} does not exist.")
        else:
            programs.append(word)
        index += 1
    if len(programs) != 1:
        raise ArgumentFault("Give the path of one program.")
    options["program"] = os.path.abspath(programs[0])
    if options["backend"] not in SYSTEMS:
        raise ArgumentFault(f"The back-end {options['backend']} does not exist. Give samply, xctrace, or perf.")
    if options["backend"] == "xctrace" and "--rate" in given:
        raise ArgumentFault("The template Time Profiler of xctrace sets its own rate, so xctrace takes no --rate.")
    for name in ("cols", "rows", "rate", "top"):
        if options[name] < 1:
            raise ArgumentFault(f"The value of --{name} must be 1 or more.")
    if options["seconds"] <= 0:
        raise ArgumentFault("The value of --seconds must be more than 0.")
    if options["keep"] and os.path.exists(options["keep"]):
        if not os.path.isdir(options["keep"]) or os.listdir(options["keep"]):
            raise ArgumentFault(f"The folder {options['keep']} of --keep must not exist, or it must be empty.")
    try:
        options["quit"] = measure.parse_keys(options["quit_text"])
    except ValueError as error:
        raise ArgumentFault(str(error))
    return options


def profile_run(options, command):
    """Records the program, and returns the text of the report.

    Raises RunFault when the run fails. The script removes its folder of work
    unless the option --keep names one.
    """
    if options["keep"]:
        workdir = os.path.abspath(options["keep"])
        os.makedirs(workdir, exist_ok=True)
    else:
        workdir = tempfile.mkdtemp(prefix="profile-")
    try:
        version = version_of(command, options["backend"])
        load_start = measure.load_text()
        if options["backend"] == "samply":
            _, usage, wall, samples = record_launch(options, command, workdir)
        else:
            _, usage, wall, samples = record_attach(options, command, workdir)
        load_end = measure.load_text()
    finally:
        if not options["keep"]:
            shutil.rmtree(workdir, ignore_errors=True)
    if not samples:
        raise RunFault("The profile holds no sample with processor time of the program.")
    samples = clean_samples(samples, options["full_names"])
    if options["folded"]:
        with open(options["folded"], "w", encoding="utf-8") as handle:
            handle.write("\n".join(folded(samples)) + "\n")
    system = platform.uname()
    rate = f"{options['rate']} samples each second"
    if options["backend"] == "xctrace":
        rate = "the rate of the template Time Profiler, 1000 samples each second"
    info = {
        "system": f"{system.system} {system.release} {system.machine}",
        "processors": os.cpu_count(),
        "load_start": load_start,
        "load_end": load_end,
        "python": platform.python_version(),
        "program": options["program"],
        "args": options["args"],
        "cols": options["cols"],
        "rows": options["rows"],
        "backend": options["backend"],
        "version": version,
        "rate": rate,
        "seconds": options["seconds"],
        "wall": wall,
        "usage": usage,
        "count": len(samples),
    }
    return report(info, analyse(samples), options["top"])


def main(argv):
    if argv[:1] == ["--selftest"]:
        return selftest()
    try:
        options = parse(argv)
        check_system(options["backend"], platform.system())
        command = backend_command(options)
    except ArgumentFault as error:
        print(error, file=sys.stderr)
        print("Read the text at the start of scripts/profile.py for the options.", file=sys.stderr)
        return 2
    except NoBackend as error:
        print(error, file=sys.stderr)
        return 3
    try:
        text = profile_run(options, command)
    except (RunFault, measure.MeasureError) as error:
        print(error, file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Ctrl+C stopped the script.", file=sys.stderr)
        return 130
    sys.stdout.write(text)
    return 0


# The self test.

# A profile of samply with two threads. The main thread holds one sample that
# draws. It holds one sample that waits in kevent, with the weight 99 and no
# processor time. It also holds one sample of a function that calls itself. The
# names of the program stand in the file of the names, with one inlined
# function. The worker thread belongs to another process.
SAMPLY_PROFILE = {
    "meta": {"sampleUnits": {"time": "ms", "threadCPUDelta": "µs"}},
    "libs": [
        {"name": "probe", "debugName": "probe", "codeId": "AB12"},
        {"name": "libsystem_kernel.dylib", "debugName": "libsystem_kernel.dylib", "codeId": "CD34"},
    ],
    "threads": [
        {
            "name": "probe",
            "pid": "@PID@",
            "tid": "11",
            "stringArray": ["0x10", "0x20", "0x30", "kevent", "0x40"],
            "resourceTable": {"length": 2, "lib": [0, 1], "name": [0, 3]},
            "funcTable": {"length": 5, "name": [0, 1, 2, 3, 4], "resource": [0, 0, 0, 1, 0]},
            "frameTable": {
                "length": 5,
                "address": [16, 32, 48, 7, 64],
                "func": [0, 1, 2, 3, 4],
            },
            "stackTable": {
                "length": 6,
                "prefix": [None, 0, 1, 0, 0, 4],
                "frame": [0, 1, 2, 3, 4, 4],
            },
            "samples": {
                "length": 4,
                "stack": [2, 3, 5, None],
                "weight": [1, 99, 1, 1],
                "threadCPUDelta": [3000, 0, 1000, 500],
            },
        },
        {
            "name": "other",
            "pid": "2",
            "tid": "21",
            "stringArray": ["0x10"],
            "resourceTable": {"length": 1, "lib": [0], "name": [0]},
            "funcTable": {"length": 1, "name": [0], "resource": [0]},
            "frameTable": {"length": 1, "address": [16], "func": [0]},
            "stackTable": {"length": 1, "prefix": [None], "frame": [0]},
            "samples": {"length": 1, "stack": [0], "weight": [1], "threadCPUDelta": [7000]},
        },
    ],
}

SAMPLY_SYMS = {
    "string_table": [
        "probe::main",
        "probe::draw_frame",
        "probe::render",
        "paint<u8>",
        "probe::spin",
    ],
    "data": [
        {
            "debug_name": "probe",
            "code_id": "AB12",
            "symbol_table": [
                {"rva": 0, "size": 16, "symbol": 0},
                {"rva": 16, "size": 16, "symbol": 1},
                {
                    "rva": 32,
                    "size": 16,
                    "symbol": 2,
                    "frames": [{"function": 3}, {"function": 2}],
                },
                {"rva": 48, "size": 16, "symbol": 4},
            ],
            "known_addresses": [[16, 0], [32, 1], [48, 2], [64, 3]],
        }
    ],
}

# A table time-profile of xctrace. The first row runs, the second row points
# at the values of the first row, and the third row waits.
XCTRACE_TABLE = """<?xml version="1.0"?>
<trace-query-result><node><schema name="time-profile"/>
<row><sample-time id="1" fmt="00:00.100">100</sample-time>
<thread id="2" fmt="Main Thread (0x1a) (probe, pid: 42)"><tid id="3" fmt="0x1a">26</tid>
<process id="4" fmt="probe (42)"><pid id="5" fmt="42">42</pid></process></thread>
<process ref="4"/><core id="6" fmt="CPU 1">1</core>
<thread-state id="7" fmt="Running">Running</thread-state><weight id="8" fmt="1.00 ms">1000000</weight>
<tagged-backtrace id="9"><frame id="10" name="_RNvCs1_5probe6render" addr="0x30"><binary id="11" name="probe"/></frame>
<frame id="12" name="probe::draw_frame" addr="0x20"><binary ref="11"/></frame>
<frame id="13" name="probe::main" addr="0x10"><binary ref="11"/></frame></tagged-backtrace></row>
<row><sample-time id="14" fmt="00:00.101">101</sample-time><thread ref="2"/><process ref="4"/><core ref="6"/>
<thread-state ref="7"/><weight ref="8"/><tagged-backtrace ref="9"/></row>
<row><sample-time id="15" fmt="00:00.102">102</sample-time>
<thread id="16" fmt="tokio-rt-worker (0x1b) (probe, pid: 42)"><tid id="17" fmt="0x1b">27</tid><process ref="4"/></thread>
<process ref="4"/><core ref="6"/><thread-state id="18" fmt="Blocked">Blocked</thread-state><weight ref="8"/>
<tagged-backtrace id="19"><frame id="20" name="kevent" addr="0x7"><binary id="21" name="libsystem_kernel.dylib"/></frame></tagged-backtrace></row>
</node></trace-query-result>
"""

# The text of perf script -F comm,tid,period,ip,sym,dso. The first sample has
# an inlined function. The second sample has a frame with no name, and the name
# of its thread holds a space.
PERF_TEXT = """probe   42    300000
\t    5555000030 probe::render (/work/probe)
\t    5555000030 paint<u8> (inlined)
\t    5555000030 render (inlined)
\t    5555000020 probe::draw_frame (/work/probe)
\t    5555000010 probe::main (/work/probe)

tokio runtime   43    500000
\t    ffff00000007 [unknown] ([kernel.kallsyms])
\t    5555000040 tokio::park (/work/probe)

"""


def fake_backend(folder, kind):
    """Writes a back-end in the shell /bin/sh for the self test, and returns its path.

    The fake samply starts the program as its child, with the terminal as its
    standard input. When the program stops, it writes the profile of
    SAMPLY_PROFILE with the id of that child, and it returns the exit code of
    the program. The fake perf writes PERF_TEXT for `perf script`, and it
    sleeps for `perf record`. A record at the rate 7 writes a line and returns
    the code 5.
    """
    path = os.path.join(folder, f"fake-{kind}")
    if kind == "samply":
        with open(os.path.join(folder, "profile.template"), "w") as handle:
            json.dump(SAMPLY_PROFILE, handle)
        with open(os.path.join(folder, "syms.template"), "w") as handle:
            json.dump(SAMPLY_SYMS, handle)
        body = f"""
if [ "$1" = "--version" ]; then echo "samply 0.0.0"; exit 0; fi
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        --) shift; break ;;
        *) shift ;;
    esac
done
# A shell without job control gives an asynchronous command the input
# /dev/null before it applies a redirection, so the copy 3 keeps the terminal.
exec 3<&0
"$@" <&3 3<&- &
child=$!
wait $child
code=$?
sed "s/@PID@/$child/g" "{folder}/profile.template" > "$out"
cp "{folder}/syms.template" "${{out%.json}}.syms.json"
exit $code
"""
    else:
        with open(os.path.join(folder, "perf.template"), "w") as handle:
            handle.write(PERF_TEXT)
        body = f"""
if [ "$1" = "--version" ]; then echo "perf version 0.0.0"; exit 0; fi
if [ "$1" = "script" ]; then cat "{folder}/perf.template"; exit 0; fi
case " $* " in
    *" -F 7 "*) echo "a fault of the record"; exit 5 ;;
esac
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        -o) out="$2"; shift 2 ;;
        --) shift; break ;;
        *) shift ;;
    esac
done
: > "$out"
exec "$@"
"""
    with open(path, "w") as handle:
        handle.write("#!/bin/sh\n" + body)
    os.chmod(path, 0o755)
    return path


def selftest():
    """Checks each rule of the script with made-up profiles and back-ends of the shell.

    The output holds one line for each check, in the form of libtest, so that
    scripts/mutate.py can read it as a test command. Each part of the test runs
    inside `part`. An exception in a part gives a line FAILED, and the next part
    still runs.
    """
    failures = 0

    def check(name, passed, text=""):
        nonlocal failures
        if passed:
            print(f"test {name} ... ok")
        else:
            print(f"test {name} ... FAILED")
            print(f"    {text}")
            failures += 1

    def part(name, body):
        try:
            body()
        except Exception as error:
            check(f"the part {name} runs to its end", False, f"The part raised {type(error).__name__}: {error}")

    def quiet_main(argv):
        old = sys.stderr
        sys.stderr = open(os.devnull, "w")
        try:
            return main(argv)
        finally:
            sys.stderr.close()
            sys.stderr = old

    def names():
        cases = [
            ("alloc::vec::Vec<T>::push", "alloc::vec::Vec::push"),
            ("core::ptr::drop_in_place::<alloc::vec::Vec<u8>>", "core::ptr::drop_in_place"),
            ("<alloc::vec::Vec<T> as core::ops::drop::Drop>::drop", "<alloc::vec::Vec as core::ops::drop::Drop>::drop"),
            ("call_mut<fn(core::time::Duration) -> core::result::Result<bool, ()>, ()>", "call_mut"),
            ("thunderbox::draw_frame::{closure#0}", "thunderbox::draw_frame::{closure#0}"),
            ("{closure#0}<fn() -> u8>", "{closure#0}"),
        ]
        for name, want in cases:
            got = short_name(name)
            check(f"the short name of {name}", got == want, f"The short name is {got!r}, and the test wants {want!r}.")
        found = demangle(
            ["_RNvCs1_5probe6render", "probe::main::h0123456789abcdef", "alloc[e28d75705e8becf9]::vec::Vec", "kevent"]
        )
        check(
            "the script removes the hash of an old Rust name and of a crate, and keeps a plain name",
            found["probe::main::h0123456789abcdef"] == "probe::main"
            and found["alloc[e28d75705e8becf9]::vec::Vec"] == "alloc::vec::Vec"
            and found["kevent"] == "kevent",
            f"The names are {found}.",
        )
        if shutil.which("c++filt"):
            check(
                "c++filt gives the readable form of a Rust name of the form v0",
                found["_RNvCs1_5probe6render"] == "probe::render",
                f"The name is {found['_RNvCs1_5probe6render']!r}.",
            )

    def samply():
        profile = json.loads(json.dumps(SAMPLY_PROFILE).replace("@PID@", "1"))
        samples = parse_samply(profile, SAMPLY_SYMS, pid=1)
        check(
            "the reader of samply reads the threads of the program alone",
            {sample[0] for sample in samples} == {"probe"},
            f"The threads are {sorted({sample[0] for sample in samples})}.",
        )
        weights = {sample[2]: sample[3] for sample in samples}
        check(
            "the reader of samply weighs each sample by its processor time, with each inlined function",
            weights.get(("probe::main", "probe::draw_frame", "probe::render", "paint<u8>")) == 3000.0
            and weights.get(("probe::main", "probe::spin", "probe::spin")) == 1000.0,
            f"The samples are {samples}.",
        )
        check(
            "a sample that waits with no processor time gets no weight, whatever its count",
            not any(sample[2][-1] == "kevent" for sample in samples),
            f"The samples are {samples}.",
        )
        check(
            "a sample with no stack gets no weight",
            sum(sample[3] for sample in samples) == 4000.0,
            f"The weight of all the samples is {sum(sample[3] for sample in samples)}.",
        )
        linux = json.loads(json.dumps(SAMPLY_PROFILE).replace("@PID@", "1.1"))
        check(
            "the reader of samply ignores the suffix of the id of a process on Linux",
            parse_samply(linux, SAMPLY_SYMS, pid=1) == samples,
            f"The samples are {parse_samply(linux, SAMPLY_SYMS, pid=1)}.",
        )
        unnamed = parse_samply(profile, None, pid=1)
        check(
            "a frame with no name of the file of the names keeps its address and its library",
            unnamed[0][2][:1] == ("0x10 in probe",),
            f"The first stack is {unnamed[0][2]}.",
        )
        broken = json.loads(json.dumps(profile))
        del broken["threads"][0]["samples"]["threadCPUDelta"]
        try:
            parse_samply(broken, SAMPLY_SYMS, pid=1)
            check("a profile of samply with no processor time returns an error", False, "The reader returned samples.")
        except RunFault as error:
            check("a profile of samply with no processor time returns an error", "threadCPUDelta" in str(error))

    def xctrace():
        samples = parse_xctrace(XCTRACE_TABLE)
        check(
            "the reader of xctrace follows each reference and drops a thread that does not run",
            len(samples) == 2
            and all(sample[0] == "Main Thread" and sample[1] == "26" for sample in samples)
            and samples[0][2] == ("probe::main", "probe::draw_frame", "_RNvCs1_5probe6render")
            and samples[0][3] == 1000.0,
            f"The samples are {samples}.",
        )
        check(
            "the reader of xctrace reads the threads of the program alone",
            parse_xctrace(XCTRACE_TABLE, pid=7) == [] and len(parse_xctrace(XCTRACE_TABLE, pid=42)) == 2,
        )

    def perf():
        samples = parse_perf(PERF_TEXT)
        check(
            "the reader of perf reads the thread, the stack with its inlined functions, and the period of each sample",
            samples
            == [
                ("probe", "42", ("probe::main", "probe::draw_frame", "probe::render", "paint<u8>"), 300.0),
                ("tokio runtime", "43", ("tokio::park", "0xffff00000007 in [kernel.kallsyms]"), 500.0),
            ],
            f"The samples are {samples}.",
        )
        try:
            parse_perf("a line that perf does not write\n")
            check(
                "a line of perf script that the reader cannot read returns an error", False, "The reader returned samples."
            )
        except RunFault:
            check("a line of perf script that the reader cannot read returns an error", True)

    def tables():
        made = [
            ("main", "1", ("start", "loop", "draw"), 6000.0),
            ("main", "1", ("start", "loop", "loop"), 2000.0),
            ("main", "1", ("start", "kevent"), 500.0),
            ("worker", "2", ("run", "draw"), 1000.0),
            ("worker", "3", ("run", "poll"), 500.0),
        ]
        analysis = analyse(made)
        check(
            "the self time of a function counts the samples with it at the top",
            analysis["self"][None]["draw"] == 7000.0 and analysis["self"]["main"]["draw"] == 6000.0,
            f"The self times are {dict(analysis['self'][None])}.",
        )
        check(
            "the total time of a function counts each sample one time, also in a call of itself",
            analysis["inclusive"][None]["loop"] == 8000.0 and analysis["inclusive"][None]["start"] == 8500.0,
            f"The total times are {dict(analysis['inclusive'][None])}.",
        )
        check(
            "the share of the wait calls holds the samples with a wait call at the top",
            analysis["waits"] == 1000.0,
            f"The time of the wait calls is {analysis['waits']}.",
        )
        info = {
            "system": "System 1.0 arm64",
            "processors": 4,
            "load_start": "1.00 1.00 1.00",
            "load_end": "2.00 2.00 2.00",
            "python": "3.0",
            "program": "/work/probe",
            "args": ["a.toml"],
            "cols": 110,
            "rows": 32,
            "backend": "samply",
            "version": "samply 0.0.0",
            "rate": "1000 samples each second",
            "seconds": 10.0,
            "wall": 10.0,
            "usage": (0.25, 120),
            "count": 5,
        }
        text = report(info, analysis, 2)
        check(
            "the table of the processor time gives the share and the context switches",
            "| processor share of the program, percent | 2.50 |" in text
            and "| context switches each second | 12.0 |" in text,
            text,
        )
        check("a report with a small share of the wait calls holds no note", "More than 10 percent" not in text, text)
        waiting = report(info, analyse(made + [("main", "1", ("start", "kevent"), 2000.0)]), 2)
        check(
            "a report with a large share of the wait calls holds a note",
            "More than 10 percent of the processor time has a wait call" in waiting,
            waiting,
        )
        check(
            "the table of the self time ranks the functions and gives the share of the samples",
            "| 1 | `draw` | 7.0 | 70.0 |\n| 2 | `loop` | 2.0 | 20.0 |\n\n" in text,
            text,
        )
        check(
            "a table of a thread gives the share of the whole program",
            "## The threads `worker`" in text and "| 1 | `run` | 1.5 | 15.0 |" in text,
            text,
        )
        check("the table of the threads counts the ids of each name", "| `worker` | 2 | 1.5 | 15.0 |" in text, text)
        lines = folded([("main", "1", ("start", "f<[u8; 4]>"), 1500.4), ("main", "1", ("start", "f<[u8; 4]>"), 1.0)])
        check(
            "a folded stack starts with the thread, holds no `;` in a name, and adds the microseconds",
            lines == ["main;start;f<[u8, 4]> 1501"],
            f"The lines are {lines}.",
        )

    def arguments():
        for argv in (
            [],
            ["--no-such-option", "probe"],
            ["--backend", "dtrace", "probe"],
            ["--backend", "xctrace", "--rate", "100", "probe"],
            ["--seconds", "0", "probe"],
            ["one", "two"],
        ):
            code = quiet_main(argv)
            check(f"the arguments {argv} return the code 2", code == 2, f"The code is {code}.")
        code = quiet_main(["--backend-path", "/no/such/backend", "--seconds", "1", "/bin/sh"])
        check("a back-end that does not exist returns the code 3", code == 3, f"The code is {code}.")
        for name, system in (("perf", "Darwin"), ("xctrace", "Linux")):
            try:
                check_system(name, system)
                check(f"{name} on {system} returns an error", False, "The check passed.")
            except NoBackend:
                check(f"{name} on {system} returns an error", True)

    def usage():
        busy = "i=0; while [ $i -lt 100000 ]; do i=$((i+1)); done; read line"
        child = subprocess.Popen(["/bin/sh", "-c", busy], stdin=subprocess.PIPE)
        # The loop ends when two reads 0.3 seconds apart give the same time.
        # The program then waits for a line, and it still runs.
        measured = None
        try:
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                before = usage_of(child.pid)
                time.sleep(0.3)
                measured = usage_of(child.pid)
                if before is None or measured is None:
                    break
                if measured[0] > 0.02 and measured[0] - before[0] < 0.005:
                    break
        finally:
            child.stdin.write(b"x\n")
            child.stdin.close()
            _, _, rusage = os.wait4(child.pid, 0)
        exact = rusage.ru_utime + rusage.ru_stime
        check(
            "the script reads the processor time and the context switches of a process that runs",
            measured is not None and abs(measured[0] - exact) < 0.1 * exact + 0.02 and measured[1] > 0,
            f"The script read {measured}, and wait4 read {exact:.3f} seconds.",
        )

    def runs(folder):
        work = os.path.join(folder, "work")
        os.makedirs(work)
        tempfile.tempdir = work
        samply = fake_backend(folder, "samply")
        perf = fake_backend(folder, "perf")
        base = {
            "backend_path": None,
            "seconds": 0.5,
            "rate": 1000,
            "cols": 80,
            "rows": 24,
            "quit_text": "x\\n",
            "quit": [b"x\n"],
            "top": 5,
            "keep": None,
            "full_names": False,
            "folded": None,
            "program": "/bin/sh",
            "args": ["-c", "read line"],
        }

        def attempt(options, command):
            try:
                return profile_run(options, command), None
            except (RunFault, measure.MeasureError) as error:
                return None, error

        stacks = os.path.join(folder, "stacks.folded")
        text, fault = attempt(dict(base, backend="samply", folded=stacks), [samply])
        check(
            "a run of samply writes the tables of the program alone",
            fault is None
            and "- back-end: samply, samply 0.0.0" in text
            and "| 1 | `paint` | 3.0 | 75.0 |" in text
            and "`other`" not in text,
            f"The error is {fault}, and the text is {text}.",
        )
        check("the script removes each file that it made", os.listdir(work) == [], f"The folder holds {os.listdir(work)}.")
        written = ""
        if os.path.exists(stacks):
            with open(stacks) as handle:
                written = handle.read()
        check(
            "the option --folded writes the folded stacks",
            "probe;probe::main;probe::draw_frame;probe::render;paint 3000" in written,
            f"The file holds {written!r}.",
        )
        keep = os.path.join(folder, "keep")
        _, fault = attempt(dict(base, backend="samply", keep=keep), [samply])
        kept = sorted(os.listdir(keep)) if os.path.isdir(keep) else []
        check(
            "the option --keep keeps the files of the back-end",
            fault is None and "profile.json" in kept and "profile.syms.json" in kept,
            f"The error is {fault}, and the folder holds {kept}.",
        )
        _, fault = attempt(dict(base, backend="samply", args=["-c", "read line; exit 3"]), [samply])
        check(
            "a program of samply whose exit code is not 0 returns an error",
            isinstance(fault, RunFault) and "exit code is 3" in str(fault),
            f"The error is {fault}.",
        )
        _, fault = attempt(dict(base, backend="samply", args=["-c", "echo a reason; exit 0"]), [samply])
        check(
            "a program that stops early returns an error with its last text",
            isinstance(fault, RunFault)
            and "before the end" in str(fault)
            and "The terminal holds: a reason" in str(fault),
            f"The error is {fault}.",
        )
        text, fault = attempt(dict(base, backend="perf"), [perf])
        check(
            "a run of a back-end that attaches reads the export and the processor time",
            fault is None
            and "- back-end: perf, perf version 0.0.0" in text
            and "| 2 | `paint` | 0.3 | 37.5 |" in text
            and "| context switches |" in text
            and "not measured" not in text,
            f"The error is {fault}, and the text is {text}.",
        )
        _, fault = attempt(dict(base, backend="perf", args=["-c", "exit 0"]), [perf])
        check(
            "a program that stops before the back-end ends returns an error",
            isinstance(fault, RunFault) and "stopped before" in str(fault),
            f"The error is {fault}.",
        )
        _, fault = attempt(dict(base, backend="perf", args=["-c", "read line; exit 3"]), [perf])
        check(
            "a program of perf whose exit code is not 0 returns an error",
            isinstance(fault, RunFault) and "exit code is 3" in str(fault),
            f"The error is {fault}.",
        )
        _, fault = attempt(dict(base, backend="perf", rate=7), [perf])
        check(
            "a back-end that returns an error gives an error with the last lines of its log",
            isinstance(fault, RunFault) and "code 5" in str(fault) and "a fault of the record" in str(fault),
            f"The error is {fault}.",
        )
        check(
            "no program of the self test still runs",
            not any(alive(pid) for pid in children_of(os.getpid())),
            f"The children are {children_of(os.getpid())}.",
        )

    part("of the names", names)
    part("of samply", samply)
    part("of xctrace", xctrace)
    part("of perf", perf)
    part("of the tables", tables)
    part("of the arguments", arguments)
    part("of the processor time", usage)
    folder = tempfile.mkdtemp(prefix="profile-selftest-")
    old_tempdir = tempfile.tempdir
    try:
        part("of the runs", lambda: runs(folder))
    finally:
        tempfile.tempdir = old_tempdir
        shutil.rmtree(folder, ignore_errors=True)

    if failures:
        print(f"test result: FAILED. {failures} failed. Each line FAILED above names a check.")
        return 1
    print("test result: ok. Each check of the script works.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
