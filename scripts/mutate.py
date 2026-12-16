#!/usr/bin/env python3
"""Take each rule out of the code in turn, and report the tests that fail.

A mutant is a copy of the code with one exact change. Section 4.3 of CLAUDE.md
calls such a change "take the rule out of the code". A file of mutants is a
TOML file that lists mutants. The script applies each mutant in turn, runs a
test command, and reports one result for each mutant:

- caught: at least one test failed. The script names each test that failed.
- missed: the command returned 0, and no test failed.
- unviable: the build returned an error, so no test of the changed code ran.
  The output holds the words "could not compile".
- timeout: the command reached the limit of time of the mutant, and the script
  stopped it.
- unknown: the command returned an error, and its output names no test that
  failed and no error of the build. Read the log of the mutant.

nextest marks a test FLAKY when the first try fails and the second try passes.
A flaky test does not catch a mutant. The script names each flaky test apart,
so a mutant whose only failures are flaky gets the result missed.

A file of mutants holds these keys:

    # The test command of the file. The option --command replaces it. The
    # default is `cargo nextest run --workspace`.
    command = "cargo nextest run --workspace"

    [[mutant]]
    # The rule that the mutant takes out of the code. This key is optional.
    rule = "the limit applies only when the top is above the bottom"
    # The path of the file, from the root of the repository.
    file = "crates/thunderbox-widgets/src/timeseries.rs"
    # The exact text of the file. It must occur exactly one time in the file.
    find = "if high > low"
    # The text that replaces it.
    replace = "if high >= low"
    # The result that the file expects. This key is optional, and the default
    # is caught. Each other value needs the key `reason`.
    expect = "caught"
    reason = "the text that states why a reader expects another result"

The script returns an error for a key that does not exist. It also returns an
error for a text of `find` that occurs no time or two times in its file. It
finds each such fault before it copies or builds anything.

The script never writes a file of the main tree. The main tree is the directory
of the clone where a person edits the code. The script copies each file that
`git ls-files -co --exclude-standard` names into a copy. Each change that a
person did not commit is therefore part of the copy. The script then applies
each mutant to the copy. It writes these directories, and git tracks none of
them, because the file .gitignore names `target`:

    target/mutate/tree     the copy of the main tree
    target/mutate/target   the build folder of the copy, kept between runs
    target/mutate/logs     the output of the command for each mutant
    target/mutate/lock     the lock that stops a second run at the same time

The script first runs the command on the copy with no mutant. Each test must
pass in that run, and that run has no limit of time. The default limit of time
of each mutant is two times the time of that run, plus 300 seconds. The option
--limit replaces it.

The command runs in a session of its own, so Ctrl+C in the terminal reaches the
script alone. After Ctrl+C, and at the limit of time, the script ends the
command and each process below it. It then writes the text of the main tree
into the file of the copy again.

The default command runs no doctest, because nextest runs none. Give
--command 'cargo test --doc' to run the doctests. A missed mutant can be a
change that alters no result of the program. Read each missed mutant yourself.

Run the script from any directory of the repository:

    python3 scripts/mutate.py docs/contributor/mutants/0186-three-results.toml

These options change the run:

    --command TEXT   The test command. The shell /bin/sh runs it in the copy.
    --limit SECONDS  The limit of time of each mutant.
    --list           Write each mutant and the line of its text, and run
                     nothing.

The script returns one of these codes:

    0    Each mutant gave the result that the file expects.
    1    A mutant gave another result. A mutant that the file expects to be
         caught was missed, unviable, timeout, or unknown.
    2    The file of mutants or an argument is not correct. The script found
         the fault before it copied or built anything.
    3    The script cannot run. Another run holds the lock, git returned an
         error, the run with no mutant did not pass, or the script met a fault
         of its own.
    130  Ctrl+C stopped the script. A signal SIGTERM gives 143, and a signal
         SIGHUP gives 129.

Run the self test to confirm that each rule of the script still works:

    python3 scripts/mutate.py --selftest

The self test needs Python 3.11 or newer and git. It builds nothing of the
workspace. ADR 0186 in docs/contributor/adr records the decisions of this
script.
"""

import fcntl
import os
import platform
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

try:
    import tomllib
except ImportError:  # Python 3.10 and older.
    tomllib = None

# The test command when neither the file nor --command names one. CLAUDE.md
# section 4.3 states it.
DEFAULT_COMMAND = "cargo nextest run --workspace"

# The results that the script reports, and that the key `expect` accepts.
RESULTS = ("caught", "missed", "unviable", "timeout", "unknown")

# The keys of a file of mutants, and of each mutant.
FILE_KEYS = {"command", "mutant"}
MUTANT_KEYS = {"rule", "file", "find", "replace", "expect", "reason"}

# The default limit of time of a mutant is BASE_FACTOR times the time of the
# run with no mutant, plus BASE_EXTRA seconds. nextest stops a test of this
# workspace after 120 seconds, and it tries the test two times. The extra time
# lets nextest stop a test that hangs, and name it, before the script stops the
# whole command.
BASE_FACTOR = 2
BASE_EXTRA = 300

# The signals that stop the script. The script ends the command and restores
# the copy before it stops.
STOP_SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)

# The time in seconds between the signal SIGTERM and the signal SIGKILL, when
# the script ends a command.
GRACE = 5.0

# A sequence of colour of a terminal. The script removes each one before it
# reads the output.
COLOUR = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")

# The line of cargo for a crate that does not compile. CLAUDE.md section 4.2
# states the fact.
NOT_COMPILED = re.compile(r"^error: could not compile ", re.MULTILINE)

# A line of libtest for a test that failed. libtest writes it at the start of
# the line. nextest writes the output of a test with spaces at the start, so
# this pattern does not read that output again.
LIBTEST_FAILED = re.compile(r"^test (\S.*?) \.\.\. FAILED\s*$", re.MULTILINE)

# The line of nextest that starts its summary.
NEXTEST_SUMMARY = re.compile(r"^\s*Summary \[")

# A line of the summary of nextest. The groups hold the status, the binary,
# and the name of the test. Examples:
#
#     TRY 2 FAIL [   0.108s] (2/4) probe tests::fails
#    FLAKY 2/2 [   0.113s] (3/4) probe tests::flaky
#     TRY 2 TMT [   2.008s] (4/4) probe tests::hangs
NEXTEST_LINE = re.compile(
    r"^\s*(?:TRY \d+ )?([A-Z][A-Z-]*(?: \d+/\d+)?)\s+\[[^\]]*\]\s+(?:\([^)]*\)\s+)?(\S+)\s+(.+?)\s*$"
)

# The statuses of a summary line of nextest that do not fail a test.
NEXTEST_PASSED = {"PASS", "LEAK", "SKIP"}


class FileFault(Exception):
    """A fault of the file of mutants or of an argument. The exit code is 2."""


class RunFault(Exception):
    """A fault that stops the script before it can report. The exit code is 3."""


class Stopped(Exception):
    """A signal that asks the script to stop."""

    def __init__(self, signum):
        super().__init__(signum)
        self.signum = signum


def strip_colour(text):
    """Returns `text` with no sequence of colour."""
    return COLOUR.sub("", text)


def parse_output(text):
    """Reads the output of a test command.

    Returns a dictionary with these keys:

    - `failed`: a list of each test that failed, as a pair of the name and the
      mark. The mark is FAILED for libtest, and the status of nextest, such as
      FAIL or TMT, for nextest;
    - `flaky`: a list of the name of each test that nextest marks FLAKY;
    - `not_compiled`: True when cargo wrote `could not compile`;
    - `runners`: the set of the test runners that the output shows.

    The script reads the output of both runners in each run. A command such as
    `cargo nextest run --workspace && cargo test --doc` can hold both.
    """
    text = strip_colour(text)
    failed = []
    flaky = []
    runners = set()
    in_summary = False
    for line in text.splitlines():
        if NEXTEST_SUMMARY.match(line):
            in_summary = True
            runners.add("nextest")
            continue
        if not in_summary:
            continue
        found = NEXTEST_LINE.match(line)
        if not found:
            continue
        status, binary, name = found.groups()
        full = f"{binary} {name}"
        if status.startswith("FLAKY"):
            flaky.append(full)
        elif status not in NEXTEST_PASSED:
            failed.append((full, status))
    for found in LIBTEST_FAILED.finditer(text):
        failed.append((found.group(1), "FAILED"))
    if re.search(r"^test result: ", text, re.MULTILINE):
        runners.add("libtest")
    return {
        "failed": failed,
        "flaky": flaky,
        "not_compiled": bool(NOT_COMPILED.search(text)),
        "runners": runners,
    }


def classify(code, timed_out, parsed):
    """Returns the result of one run of the command.

    The order of the rules matters. A build that returns an error is unviable
    even when the output also names a test that failed, because the tests of
    the changed code did not run. The exit code alone cannot tell a caught
    mutant from an unviable mutant, because cargo returns 101 for both.
    """
    if timed_out:
        return "timeout"
    if parsed["not_compiled"]:
        return "unviable"
    if parsed["failed"]:
        return "caught"
    if code == 0:
        return "missed"
    return "unknown"


def line_of(text, index):
    """Returns the number of the line of `text` that holds the position `index`."""
    return text.count("\n", 0, index) + 1


def load(path, root):
    """Reads the file of mutants at `path`. Returns its command and its mutants.

    Each mutant is a dictionary with the keys of the file, the key `number`,
    and the key `line`, which holds the line of the text in its file. Raises FileFault for each fault of the file, before the script copies or
    builds anything.
    """
    if tomllib is None:
        raise RunFault("The script needs Python 3.11 or newer, because it reads TOML with tomllib.")
    try:
        with open(path, "rb") as handle:
            data = tomllib.load(handle)
    except OSError as error:
        raise FileFault(f"The file of mutants {path} is not readable: {error}.")
    except tomllib.TOMLDecodeError as error:
        raise FileFault(f"The file of mutants {path} is not correct TOML: {error}.")
    unknown = set(data) - FILE_KEYS
    if unknown:
        raise FileFault(f"The file of mutants holds the keys {sorted(unknown)}, which do not exist.")
    command = data.get("command")
    if command is not None and (not isinstance(command, str) or not command.strip()):
        raise FileFault("The key `command` must hold a text that is not empty.")
    entries = data.get("mutant")
    if not isinstance(entries, list) or not entries:
        raise FileFault("The file of mutants must hold one table [[mutant]] or more.")
    mutants = []
    for number, entry in enumerate(entries, start=1):
        where = f"Mutant {number}"
        unknown = set(entry) - MUTANT_KEYS
        if unknown:
            raise FileFault(f"{where} holds the keys {sorted(unknown)}, which do not exist.")
        for key in ("file", "find", "replace"):
            if not isinstance(entry.get(key), str):
                raise FileFault(f"{where} needs the key `{key}` with a text.")
        for key in ("rule", "expect", "reason"):
            if key in entry and not isinstance(entry[key], str):
                raise FileFault(f"{where} holds a value of the key `{key}` that is not a text.")
        if not entry["find"]:
            raise FileFault(f"{where} holds an empty text in the key `find`.")
        if entry["find"] == entry["replace"]:
            raise FileFault(f"{where} replaces its text with the same text.")
        expect = entry.get("expect", "caught")
        if expect not in RESULTS:
            raise FileFault(f"{where} expects {expect!r}. The key `expect` accepts {', '.join(RESULTS)}.")
        if expect != "caught" and not entry.get("reason"):
            raise FileFault(f"{where} expects {expect}, and it needs the key `reason` that states why.")
        relative = entry["file"]
        full = os.path.join(root, relative)
        try:
            with open(full, encoding="utf-8", newline="") as handle:
                text = handle.read()
        except (OSError, UnicodeDecodeError) as error:
            raise FileFault(f"{where} names the file {relative}, which is not readable: {error}.")
        count = text.count(entry["find"])
        if count != 1:
            raise FileFault(
                f"{where} needs its text exactly one time in {relative}, and the file holds it "
                f"{count} times. The text is {entry['find']!r}."
            )
        mutants.append(
            dict(
                entry,
                expect=expect,
                number=number,
                line=line_of(text, text.index(entry["find"])),
            )
        )
    return command, mutants


def git(root, *args):
    """Runs git in `root` and returns its output.

    The variable GIT_OPTIONAL_LOCKS=0 stops git from a write of the index,
    which `git status` otherwise can make. The script leaves the index of git as
    it was.
    """
    environment = dict(os.environ, GIT_OPTIONAL_LOCKS="0")
    try:
        done = subprocess.run(
            ["git", *args], cwd=root, env=environment, capture_output=True, check=False
        )
    except OSError as error:
        raise RunFault(f"git did not start: {error}.")
    if done.returncode != 0:
        raise RunFault(
            f"The command git {' '.join(args)} returned {done.returncode}: "
            f"{done.stderr.decode(errors='replace').strip()}"
        )
    return done.stdout


def find_root():
    """Returns the root of the git repository that holds the current directory."""
    return git(os.getcwd(), "rev-parse", "--show-toplevel").decode().strip()


def files_of(root):
    """Returns the path of each file that git tracks, and of each new file that git does not ignore."""
    names = git(root, "ls-files", "-co", "--exclude-standard", "-z").decode().split("\0")
    found = []
    for name in sorted(set(names)):
        if not name or name.endswith("/"):
            continue
        full = os.path.join(root, name)
        # git still names a tracked file that a person deleted.
        if os.path.islink(full) or os.path.isfile(full):
            found.append(name)
    return found


def same(source, target):
    """Returns True when `target` holds the same link, or the same bytes and mode, as `source`."""
    if os.path.islink(source):
        return os.path.islink(target) and os.readlink(target) == os.readlink(source)
    if os.path.islink(target) or not os.path.isfile(target):
        return False
    first = os.stat(source)
    second = os.stat(target)
    if first.st_size != second.st_size or (first.st_mode & 0o777) != (second.st_mode & 0o777):
        return False
    with open(source, "rb") as one, open(target, "rb") as two:
        return one.read() == two.read()


def sync(root, tree, names):
    """Makes the copy `tree` hold each file of `names`, and no other file.

    The script writes a file only when its bytes differ. A file that the
    script writes gets the time now, so Cargo builds it again. A file that does
    not change keeps its old time, so Cargo does not build it again. A copy
    that still holds a mutant, after a stop that the script could not catch,
    gets the text of the main tree again here.

    Returns the count of the written files and the count of the removed files.
    """
    written = 0
    wanted = set(names)
    for name in names:
        source = os.path.join(root, name)
        target = os.path.join(tree, name)
        if same(source, target):
            continue
        os.makedirs(os.path.dirname(target), exist_ok=True)
        if os.path.lexists(target) or os.path.isdir(target):
            if os.path.isdir(target) and not os.path.islink(target):
                shutil.rmtree(target)
            else:
                os.remove(target)
        if os.path.islink(source):
            os.symlink(os.readlink(source), target)
        else:
            with open(source, "rb") as handle:
                data = handle.read()
            with open(target, "wb") as handle:
                handle.write(data)
            os.chmod(target, os.stat(source).st_mode & 0o777)
        written += 1
    removed = 0
    for folder, dirs, files in os.walk(tree, topdown=False):
        for file in files:
            full = os.path.join(folder, file)
            if os.path.relpath(full, tree).replace(os.sep, "/") not in wanted:
                os.remove(full)
                removed += 1
        for directory in dirs:
            full = os.path.join(folder, directory)
            if os.path.islink(full):
                if os.path.relpath(full, tree).replace(os.sep, "/") not in wanted:
                    os.remove(full)
                    removed += 1
            elif not os.listdir(full):
                os.rmdir(full)
    return written, removed


def children_map():
    """Returns a dictionary from each process id to the ids of its children."""
    pairs = []
    if os.path.isdir("/proc/self"):
        for entry in os.listdir("/proc"):
            if not entry.isdigit():
                continue
            try:
                with open(f"/proc/{entry}/stat", "rb") as handle:
                    stat = handle.read()
            except OSError:
                continue
            # The name of the program stands between parentheses, and it can
            # hold a space. The parent id is the second field after it.
            rest = stat[stat.rindex(b")") + 2 :].split()
            pairs.append((int(entry), int(rest[1])))
    else:
        done = subprocess.run(["ps", "-A", "-o", "pid=", "-o", "ppid="], capture_output=True, check=False)
        for line in done.stdout.decode().splitlines():
            parts = line.split()
            if len(parts) == 2:
                pairs.append((int(parts[0]), int(parts[1])))
    children = {}
    for pid, parent in pairs:
        children.setdefault(parent, []).append(pid)
    return children


def descendants(pid):
    """Returns the id of each process below `pid`, also a process that started a session of its own."""
    children = children_map()
    found = []
    waiting = [pid]
    while waiting:
        for child in children.get(waiting.pop(), []):
            if child not in found:
                found.append(child)
                waiting.append(child)
    return found


def signal_each(group, pids, signum):
    """Sends `signum` to the process group `group` and to each process of `pids`."""
    try:
        os.killpg(group, signum)
    except (ProcessLookupError, PermissionError):
        pass
    for pid in pids:
        try:
            os.kill(pid, signum)
        except (ProcessLookupError, PermissionError):
            pass


def end_command(process):
    """Ends the command and each process that it started.

    The command runs in a process group of its own. A test of
    crates/thunderbox/tests/cli.rs starts the program in a pseudo-terminal, and
    that program starts a session of its own, so it leaves the group. The
    script therefore also reads the tree of the processes, and it sends each
    signal to each process below the command. The signal SIGTERM comes first.
    The signal SIGKILL follows after GRACE seconds.
    """
    pids = descendants(process.pid)
    signal_each(process.pid, pids, signal.SIGTERM)
    deadline = time.monotonic() + GRACE
    while time.monotonic() < deadline:
        if process.poll() is not None and not any(alive(pid) for pid in pids):
            break
        time.sleep(0.05)
    if process.poll() is None:
        pids += [pid for pid in descendants(process.pid) if pid not in pids]
    signal_each(process.pid, pids, signal.SIGKILL)
    process.wait()


def alive(pid):
    """Returns True when the process `pid` runs. A process that stopped and waits for its parent does not run."""
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    if os.path.isdir("/proc/self"):
        try:
            with open(f"/proc/{pid}/stat", "rb") as handle:
                stat = handle.read()
            return stat[stat.rindex(b")") + 2 : stat.rindex(b")") + 3] != b"Z"
        except OSError:
            return False
    # ps of macOS can write an empty state for a process that it may not read.
    # Such a process still runs.
    done = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, check=False)
    return not done.stdout.decode().strip().startswith("Z")


def ignore_signals():
    """Stops the handlers, so that a second Ctrl+C does not stop the end of a command."""
    for signum in STOP_SIGNALS:
        signal.signal(signum, signal.SIG_IGN)


def run_command(command, cwd, environment, limit, log_path):
    """Runs `command` in `cwd`, and writes its output to `log_path`.

    Returns the exit code, the time in seconds, and True when the command
    reached `limit`. The command runs in a session of its own, so Ctrl+C in the
    terminal reaches the script alone. The script then ends the command and
    each process below it before it restores a file.
    """
    began = time.monotonic()
    with open(log_path, "wb") as log:
        process = subprocess.Popen(
            ["/bin/sh", "-c", command],
            cwd=cwd,
            env=environment,
            stdin=subprocess.DEVNULL,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            while True:
                try:
                    code = process.wait(timeout=0.2)
                    break
                except subprocess.TimeoutExpired:
                    if limit is not None and time.monotonic() - began >= limit:
                        end_command(process)
                        return None, time.monotonic() - began, True
        except BaseException:
            ignore_signals()
            end_command(process)
            raise
        # A process that the command left in its group ends here.
        signal_each(process.pid, [], signal.SIGKILL)
    return code, time.monotonic() - began, False


def write_text(path, text):
    """Writes `text` to `path`. The file gets the time now, so Cargo builds it again."""
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(text)


def take_lock(path):
    """Takes the lock at `path`, and returns its open file.

    The system frees the lock when the process ends, also after the signal
    SIGKILL, so a lock never stays after a run.
    """
    handle = open(path, "w")
    try:
        fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        handle.close()
        raise RunFault(
            f"Another run of the script holds the lock {path}. Two runs in one build folder "
            "would test the build of the other run. Wait for the other run to end."
        )
    return handle


def short(text, width=60):
    """Returns `text` on one line, cut to `width` characters."""
    text = " ".join(text.split())
    return text if len(text) <= width else text[: width - 3] + "..."


def describe_mutant(mutant):
    """Returns the place, the rule, and the change of a mutant as one line."""
    rule = mutant.get("rule") or "no rule stated"
    return (
        f"{mutant['file']}:{mutant['line']}, {rule}: {short(mutant['find'], 80)!r} "
        f"becomes {short(mutant['replace'], 80)!r}"
    )


def cell(text):
    """Returns `text` as the cell of a Markdown table."""
    return text.replace("|", "\\|").replace("\n", " ")


def report(header, outcomes):
    """Writes the platform, the run with no mutant, and a table of the results."""
    print()
    print("## Run")
    print()
    for line in header:
        print(f"- {line}")
    print()
    print("## Mutants")
    print()
    print("| mutant | place | rule | result | expected | tests that failed | flaky tests | seconds |")
    print("|---|---|---|---|---|---|---|---|")
    for mutant, outcome in outcomes:
        failed = ", ".join(
            f"`{name}`" if mark in ("FAIL", "FAILED") else f"`{name}` ({mark})"
            for name, mark in outcome["failed"]
        )
        print(
            "| "
            + " | ".join(
                cell(value)
                for value in (
                    str(mutant["number"]),
                    f"`{mutant['file']}:{mutant['line']}`",
                    mutant.get("rule") or "-",
                    outcome["result"],
                    mutant["expect"],
                    failed or "-",
                    ", ".join(f"`{name}`" for name in outcome["flaky"]) or "-",
                    f"{outcome['seconds']:.1f}",
                )
            )
            + " |"
        )


def parse_arguments(argv):
    """Returns the options of `argv`. Raises FileFault for an argument that is not correct."""
    options = {"command": None, "limit": None, "list": False, "file": None}
    index = 0
    while index < len(argv):
        word = argv[index]
        if word == "--list":
            options["list"] = True
        elif word in ("--command", "--limit"):
            if index + 1 >= len(argv):
                raise FileFault(f"The option {word} needs a value.")
            value = argv[index + 1]
            if word == "--command":
                if not value.strip():
                    raise FileFault("The option --command needs a command.")
                options["command"] = value
            else:
                try:
                    options["limit"] = float(value)
                except ValueError:
                    raise FileFault(f"The value {value!r} of --limit is not a number.")
                if options["limit"] <= 0:
                    raise FileFault("The value of --limit must be more than 0.")
            index += 1
        elif word.startswith("--"):
            raise FileFault(f"The option {word} does not exist.")
        elif options["file"] is None:
            options["file"] = word
        else:
            raise FileFault("Give one file of mutants.")
        index += 1
    if options["file"] is None:
        raise FileFault("Give the path of a file of mutants.")
    return options


def run(argv):
    """Runs the script, and returns its exit code. Raises Stopped for a signal."""
    options = parse_arguments(argv)
    root = find_root()
    command, mutants = load(options["file"], root)
    command = options["command"] or command or DEFAULT_COMMAND
    names = files_of(root)
    for mutant in mutants:
        if mutant["file"] not in names:
            raise FileFault(
                f"Mutant {mutant['number']} names the file {mutant['file']}, and the copy does not hold "
                "it. The copy holds each file that git tracks and each new file that git does not "
                "ignore, from the root of the repository."
            )
    if options["list"]:
        for mutant in mutants:
            rule = mutant.get("rule") or "no rule stated"
            print(f"{mutant['number']}. {mutant['file']}:{mutant['line']}, {rule}. The file expects {mutant['expect']}.")
            print(f"    find:    {mutant['find']!r}")
            print(f"    replace: {mutant['replace']!r}")
        return 0
    work = os.path.join(root, "target", "mutate")
    tree = os.path.join(work, "tree")
    build = os.path.join(work, "target")
    logs = os.path.join(work, "logs")
    for folder in (tree, build, logs):
        os.makedirs(folder, exist_ok=True)
    lock = take_lock(os.path.join(work, "lock"))
    try:
        commit = git(root, "rev-parse", "HEAD").decode().strip()
        changes = bool(git(root, "status", "--porcelain").strip())
        loads = [os.getloadavg()]
        began = time.monotonic()
        written, removed = sync(root, tree, names)
        copied = time.monotonic() - began
        print(
            f"The copy target/mutate/tree holds {len(names)} files. The script wrote {written} "
            f"and removed {removed} in {copied:.1f} seconds."
        )
        environment = dict(os.environ)
        environment["CARGO_TARGET_DIR"] = build
        # The script reads the output, so it asks for no colour and no bar of
        # progress.
        environment["CARGO_TERM_COLOR"] = "never"
        environment["NEXTEST_HIDE_PROGRESS_BAR"] = "1"
        print(f"The command with no mutant runs now: {command}")
        # The run with no mutant has no limit, because the first run builds the
        # whole workspace.
        code, seconds, timed_out = run_command(command, tree, environment, None, os.path.join(logs, "base.log"))
        with open(os.path.join(logs, "base.log"), encoding="utf-8", errors="replace") as handle:
            parsed = parse_output(handle.read())
        result = classify(code, timed_out, parsed)
        if result != "missed":
            failed = ", ".join(name for name, _ in parsed["failed"])
            raise RunFault(
                f"The command with no mutant gave the result {result}, after {seconds:.1f} seconds. "
                f"Each test must pass with no mutant. {('The tests that failed: ' + failed + '. ') if failed else ''}"
                "Read target/mutate/logs/base.log."
            )
        limit = options["limit"] or BASE_FACTOR * seconds + BASE_EXTRA
        runners = " and ".join(sorted(parsed["runners"])) or "no runner"
        if not parsed["runners"]:
            print(
                "The output of the command with no mutant shows no test runner that the script reads. "
                "The script then names no test, and a mutant that fails a test gets the result unknown."
            )
        base_seconds = seconds
        print(f"The command with no mutant passed in {seconds:.1f} seconds. The limit of each mutant is {limit:.0f} seconds.")
        outcomes = []
        for mutant in mutants:
            path = os.path.join(tree, mutant["file"])
            with open(path, encoding="utf-8", newline="") as handle:
                original = handle.read()
            if original.count(mutant["find"]) != 1:
                raise RunFault(
                    f"The copy of {mutant['file']} no longer holds the text of mutant "
                    f"{mutant['number']} exactly one time. The main tree changed after the start."
                )
            log_name = f"mutant-{mutant['number']}.log"
            try:
                write_text(path, original.replace(mutant["find"], mutant["replace"], 1))
                code, seconds, timed_out = run_command(
                    command, tree, environment, limit, os.path.join(logs, log_name)
                )
            finally:
                # A signal waits until the copy holds the text of the main
                # tree again.
                signal.pthread_sigmask(signal.SIG_BLOCK, STOP_SIGNALS)
                write_text(path, original)
                signal.pthread_sigmask(signal.SIG_UNBLOCK, STOP_SIGNALS)
            with open(os.path.join(logs, log_name), encoding="utf-8", errors="replace") as handle:
                parsed = parse_output(handle.read())
            result = classify(code, timed_out, parsed)
            outcome = dict(parsed, result=result, seconds=seconds)
            outcomes.append((mutant, outcome))
            verdict = "as expected" if result == mutant["expect"] else f"and the file expects {mutant['expect']}"
            print(
                f"Mutant {mutant['number']} of {len(mutants)}: {result}, {verdict}, after "
                f"{seconds:.1f} seconds. {describe_mutant(mutant)}."
            )
            for name, mark in parsed["failed"]:
                print(f"    the test {name} failed ({mark})")
            for name in parsed["flaky"]:
                print(f"    the test {name} is flaky, and it does not catch the mutant")
        loads.append(os.getloadavg())
        system = platform.uname()
        header = [
            f"commit: {commit}{', with changes that no commit holds' if changes else ''}",
            f"operating system: {system.system} {system.release} {system.machine}",
            f"processors: {os.cpu_count()}",
            "load average at the start and at the end: "
            + "; ".join(" ".join(f"{value:.2f}" for value in values) for values in loads),
            f"python: {platform.python_version()}",
            f"command: `{command}`, and its output shows {runners}",
            f"the command with no mutant: {base_seconds:.1f} seconds",
            f"limit of each mutant: {limit:.0f} seconds",
            "the logs: target/mutate/logs",
        ]
        report(header, outcomes)
        wrong = [mutant["number"] for mutant, outcome in outcomes if outcome["result"] != mutant["expect"]]
        if wrong:
            print()
            print(f"The mutants {wrong} gave another result than the file expects.")
            return 1
        print()
        print("Each mutant gave the result that the file expects.")
        return 0
    finally:
        lock.close()


def main(argv):
    # Each line reaches a file or a pipe at once, so a person reads the
    # progress of a long run.
    sys.stdout.reconfigure(line_buffering=True)
    if argv[:1] == ["--selftest"]:
        return selftest()

    def on_signal(signum, _frame):
        raise Stopped(signum)

    for signum in STOP_SIGNALS:
        signal.signal(signum, on_signal)
    try:
        return run(argv)
    except FileFault as error:
        print(error, file=sys.stderr)
        print("Read the text at the start of scripts/mutate.py for the form of the file.", file=sys.stderr)
        return 2
    except RunFault as error:
        print(error, file=sys.stderr)
        return 3
    except Stopped as stop:
        print(
            f"The signal {stop.signum} stopped the script. It ended the command, and the copy holds "
            "the text of the main tree again.",
            file=sys.stderr,
        )
        return 128 + stop.signum
    except Exception as error:  # A fault of the script itself.
        print(f"The script met a fault of its own: {type(error).__name__}: {error}", file=sys.stderr)
        return 3


# The output of nextest 0.9.151 for a probe of four tests. The second test fails
# each time, the third test fails one time, and the fourth test hangs.
NEXTEST_OUTPUT = """\
    Starting 4 tests across 1 binary
        PASS [   0.105s] (1/4) probe tests::passes
  TRY 1 FAIL [   0.120s] (───) probe tests::flaky
  stdout ───

    running 1 test
    test tests::flaky ... FAILED

  TRY 2 FAIL [   0.108s] (2/4) probe tests::fails
  stdout ───

    running 1 test
    test tests::fails ... FAILED

  TRY 2 PASS [   0.113s] (3/4) probe tests::flaky
   TRY 2 TMT [   2.008s] (4/4) probe tests::hangs
────────────
     Summary [   4.017s] 4 tests run: 2 passed (1 flaky), 1 failed, 1 timed out, 0 skipped
   FLAKY 2/2 [   0.113s] (3/4) probe tests::flaky
  TRY 2 FAIL [   0.108s] (2/4) probe tests::fails
   TRY 2 TMT [   2.008s] (4/4) probe tests::hangs
error: test run failed
"""

# The output of `cargo test --no-fail-fast` for the same probe.
LIBTEST_OUTPUT = """\
running 4 tests
test tests::fails ... FAILED
test tests::passes ... ok
test tests::hangs ... ok

failures:
    tests::fails

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

error: test failed, to rerun pass `--lib`
"""

# The output of cargo for a build that returns an error.
BUILD_ERROR_OUTPUT = """\
   Compiling probe v0.1.0
error: expected expression, found `}`
error: could not compile `probe` (lib) due to 1 previous error
warning: build failed, waiting for other jobs to finish...
"""

# The output of nextest when one try fails and the second try passes.
FLAKY_OUTPUT = """\
     Summary [   0.400s] 2 tests run: 2 passed (1 flaky), 0 skipped
   FLAKY 2/2 [   0.113s] (2/2) probe tests::flaky
"""

# The fake test command of the self test. It reads the first word of rule.txt
# and writes the output of a test runner for that word. It writes one line to
# runs.txt for each run: the word and the time of the file in nanoseconds.
FAKE_COMMAND = r'''
import os, signal, subprocess, sys, time
word = open("rule.txt").read().split()[0]
with open("runs.txt", "a") as log:
    target = os.environ.get("CARGO_TARGET_DIR", "-")
    log.write(f"{word} {os.stat('rule.txt').st_mtime_ns} {target}\n")


def orphan():
    """Starts a process whose parent ends at once. The process stays in the group."""
    middle = subprocess.Popen(
        [
            sys.executable,
            "-c",
            "import subprocess, sys; "
            "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(300)'], "
            "stdout=subprocess.DEVNULL); "
            "print(child.pid)",
        ],
        stdout=subprocess.PIPE,
    )
    pid = int(middle.communicate()[0])
    return pid


outputs = {
    "keep": ("test checks::the_rule ... ok\ntest result: ok. 1 passed; 0 failed\n", 0),
    "caught": ("test checks::the_rule ... FAILED\ntest result: FAILED. 0 passed; 1 failed\n", 101),
    "nextest": (NEXTEST, 100),
    "flaky": (FLAKY, 0),
    "broken": (BUILD_ERROR + "test checks::other ... FAILED\n", 101),
    "silent": ("", 1),
}
if word == "hang":
    # The first child stays in the group. The second child starts a session of
    # its own, as the program in a pseudo-terminal of a test of cli.rs does, and
    # it ignores the signal SIGTERM. The third process lost its parent, so it
    # is not below the command, and it stays in the group.
    first = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(300)"])
    second = subprocess.Popen(
        [
            sys.executable,
            "-c",
            "import os, signal, time; os.setsid(); "
            "signal.signal(signal.SIGTERM, signal.SIG_IGN); time.sleep(300)",
        ]
    )
    third = orphan()
    with open("pids.txt", "w") as handle:
        handle.write(f"{first.pid} {second.pid} {third}\n")
    time.sleep(300)
if word == "leave":
    # The command passes, and it leaves a process in its group.
    with open("pids.txt", "w") as handle:
        handle.write(f"{orphan()}\n")
    word = "keep"
text, code = outputs.get(word, ("this output names no test\n", 1))
sys.stdout.write(text)
sys.exit(code)
'''


def selftest():
    """Checks each rule of the script with a small git repository and a fake test command.

    The output holds one line for each check, in the form of libtest. The
    script can therefore read its own self test as a test command.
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

    if tomllib is None:
        print("The self test needs Python 3.11 or newer, because the script reads TOML with tomllib.")
        return 1

    # The reader of the output of nextest.
    parsed = parse_output(NEXTEST_OUTPUT)
    check(
        "a test that fails each try under nextest catches the mutant, and the script names it",
        ("probe tests::fails", "FAIL") in parsed["failed"],
        f"The failed tests are {parsed['failed']}.",
    )
    check(
        "a test that reaches the limit of nextest catches the mutant, with the mark TMT",
        ("probe tests::hangs", "TMT") in parsed["failed"],
        f"The failed tests are {parsed['failed']}.",
    )
    check(
        "a flaky test of nextest is not a failed test, and the script names it apart",
        parsed["flaky"] == ["probe tests::flaky"]
        and all("flaky" not in name for name, _ in parsed["failed"]),
        f"The flaky tests are {parsed['flaky']}, and the failed tests are {parsed['failed']}.",
    )
    check(
        "the script does not read the output of a test inside the output of nextest",
        len(parsed["failed"]) == 2,
        f"The failed tests are {parsed['failed']}.",
    )
    parsed = parse_output(FLAKY_OUTPUT)
    check(
        "a command that passes with a flaky test alone gives the result missed",
        classify(0, False, parsed) == "missed" and parsed["flaky"] == ["probe tests::flaky"],
        f"The result is {classify(0, False, parsed)}, and the flaky tests are {parsed['flaky']}.",
    )

    # The reader of the output of libtest.
    parsed = parse_output(LIBTEST_OUTPUT)
    check(
        "a test that fails under libtest catches the mutant, and the script names it",
        parsed["failed"] == [("tests::fails", "FAILED")] and classify(101, False, parsed) == "caught",
        f"The failed tests are {parsed['failed']}.",
    )
    coloured = "\x1b[1mtest tests::fails ... \x1b[31mFAILED\x1b[0m\n"
    check(
        "the script reads a line of libtest with colour",
        parse_output(coloured)["failed"] == [("tests::fails", "FAILED")],
        f"The failed tests are {parse_output(coloured)['failed']}.",
    )

    # A build that returns an error is unviable, and never caught. cargo
    # returns 101 for it, as it does for a test that fails.
    parsed = parse_output(BUILD_ERROR_OUTPUT + LIBTEST_OUTPUT)
    check(
        "a build that returns an error gives the result unviable, also beside a failed test",
        classify(101, False, parsed) == "unviable",
        f"The result is {classify(101, False, parsed)}.",
    )
    check(
        "a command that passes gives the result missed",
        classify(0, False, parse_output("test result: ok. 3 passed; 0 failed\n")) == "missed",
    )
    check(
        "an error with no failed test and no build error gives the result unknown",
        classify(1, False, parse_output("")) == "unknown",
    )
    check(
        "a command that reaches the limit gives the result timeout",
        classify(None, True, parse_output(LIBTEST_OUTPUT)) == "timeout",
    )

    scratch = tempfile.mkdtemp(prefix="mutate-selftest-")
    try:
        repository_checks(scratch, check)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)

    if failures:
        print(f"test result: FAILED. {failures} failed. Each line FAILED above names a check.")
        return 1
    print("test result: ok. Each check of the script works.")
    return 0


def snapshot(root):
    """Returns the bytes of each file of `root` and of the index of git.

    The snapshot does not hold the folder target, which the script writes, and
    the file mutants.toml, which the self test writes.
    """
    found = {}
    for folder, dirs, files in os.walk(root):
        dirs[:] = [d for d in dirs if d != "target" and not (folder == root and d == ".git")]
        for file in files:
            full = os.path.join(folder, file)
            if full == os.path.join(root, "mutants.toml"):
                continue
            with open(full, "rb") as handle:
                found[os.path.relpath(full, root)] = handle.read()
    with open(os.path.join(root, ".git", "index"), "rb") as handle:
        found[".git/index"] = handle.read()
    return found


def repository_checks(root, check):
    """Runs the script on a small git repository. The function `check` counts each failure."""
    script = os.path.abspath(__file__)
    tree = os.path.join(root, "target", "mutate", "tree")

    def write(name, text):
        with open(os.path.join(root, name), "w") as handle:
            handle.write(text)

    def tool(*args, limit=60):
        # A script that does not stop in `limit` seconds gets Ctrl+C, so that
        # it ends each process of its command.
        process = subprocess.Popen(
            [sys.executable, script, *args],
            cwd=root,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            start_new_session=True,
        )
        try:
            output = process.communicate(timeout=limit)[0]
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGINT)
            output = process.communicate()[0] + f"The script did not stop in {limit} seconds."
        return process.returncode, output

    def mutants(*entries, command=None):
        command = command or f"{sys.executable} fake.py"
        lines = [f"command = {toml_string(command)}"]
        for entry in entries:
            lines.append("[[mutant]]")
            for key, value in entry.items():
                lines.append(f"{key} = {toml_string(value)}")
        write("mutants.toml", "\n".join(lines) + "\n")

    def runs():
        path = os.path.join(tree, "runs.txt")
        if not os.path.exists(path):
            return []
        with open(path) as handle:
            return [line.split() for line in handle.read().splitlines()]

    fake = (
        f"NEXTEST = {NEXTEST_OUTPUT!r}\nFLAKY = {FLAKY_OUTPUT!r}\n"
        f"BUILD_ERROR = {BUILD_ERROR_OUTPUT!r}\n{FAKE_COMMAND}"
    )
    write("fake.py", fake)
    write("rule.txt", "keep the rule\n")
    write("notes.txt", "# a comment\nkeep\n")
    write(".gitignore", "target\nignored.txt\nmutants.toml\n")
    environment = dict(
        os.environ,
        GIT_AUTHOR_NAME="Test",
        GIT_AUTHOR_EMAIL="test@example.invalid",
        GIT_COMMITTER_NAME="Test",
        GIT_COMMITTER_EMAIL="test@example.invalid",
    )
    for args in (
        ["init", "-q"],
        ["add", "fake.py", "rule.txt", "notes.txt", ".gitignore"],
        ["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", "start"],
    ):
        subprocess.run(["git", *args], cwd=root, env=environment, check=True, capture_output=True)
    # A change that no commit holds, a new file, and a file that git ignores.
    write("notes.txt", "# a comment that no commit holds\nkeep\n")
    write("new.txt", "a new file\n")
    write("ignored.txt", "a file that git ignores\n")
    # `git status` writes the stat data of the index again after a file
    # changes its time. The self test lets git do so once. It then writes
    # rule.txt again with the same text, so a `git status` of the script
    # would write the index. The script must not write it.
    subprocess.run(["git", "status", "--porcelain"], cwd=root, capture_output=True, check=True)
    time.sleep(0.05)
    write("rule.txt", "keep the rule\n")

    # Each fault of the file gives the code 2 before any command runs.
    before = snapshot(root)
    faults = {
        "a text that occurs no time": {"file": "rule.txt", "find": "absent", "replace": "x"},
        "a text that occurs two times": {"file": "notes.txt", "find": "comm", "replace": "x"},
        "a file that git ignores": {"file": "ignored.txt", "find": "a file", "replace": "x"},
        "a file that does not exist": {"file": "nothing.txt", "find": "a", "replace": "b"},
        "a key that does not exist": {"file": "rule.txt", "find": "keep", "replace": "x", "expected": "x"},
        "a text that the mutant does not change": {"file": "rule.txt", "find": "keep", "replace": "keep"},
        "a path outside the repository": {"file": "../outside.txt", "find": "a", "replace": "b"},
        "an expected result with no reason": {
            "file": "rule.txt",
            "find": "keep",
            "replace": "x",
            "expect": "missed",
        },
    }
    for name, entry in faults.items():
        mutants(entry)
        code, output = tool("mutants.toml")
        check(
            f"{name} gives the code 2 before any command runs",
            code == 2 and not os.path.exists(os.path.join(root, "target", "mutate")),
            f"The code is {code}. The output is {output!r}.",
        )
    write("mutants.toml", "[[mutant]\nfile = 'rule.txt'\n")
    code, output = tool("mutants.toml")
    check("a file that is not correct TOML gives the code 2", code == 2, f"The code is {code}.")
    code, output = tool("mutants.toml", "--limit", "zero")
    check("an argument that is not correct gives the code 2", code == 2, f"The code is {code}.")
    check(
        "each file of the main tree and the index hold their bytes after an error",
        snapshot(root) == before,
        "A file of the main tree or the index changed.",
    )

    # The list names the line of each text, and it runs nothing.
    mutants({"file": "notes.txt", "find": "keep", "replace": "caught"})
    code, output = tool("mutants.toml", "--list")
    check(
        "the option --list names the line of each mutant and runs nothing",
        code == 0 and "notes.txt:2" in output and not os.path.exists(os.path.join(root, "target", "mutate")),
        f"The code is {code}. The output is {output!r}.",
    )

    # A normal run with the three results. The copy starts with a file that
    # holds a mutant, as after a stop by the signal SIGKILL, and with a file
    # that the main tree does not hold.
    os.makedirs(tree, exist_ok=True)
    with open(os.path.join(tree, "rule.txt"), "w") as handle:
        handle.write("caught\n")
    with open(os.path.join(tree, "stale.txt"), "w") as handle:
        handle.write("a file of an older run\n")
    mutants(
        {"rule": "the rule", "file": "rule.txt", "find": "keep", "replace": "caught"},
        {"file": "rule.txt", "find": "keep", "replace": "broken", "expect": "unviable", "reason": "a build error"},
        {"file": "notes.txt", "find": "no commit", "replace": "a commit", "expect": "missed", "reason": "a comment"},
    )
    before = snapshot(root)
    code, output = tool("mutants.toml")
    words = [entry[0] for entry in runs()]
    check(
        "a test command that fails gives the result caught, and the script names the test",
        "Mutant 1 of 3: caught" in output and "checks::the_rule" in output,
        f"The output is {output!r}.",
    )
    check(
        "a build that returns an error gives the result unviable in a run",
        "Mutant 2 of 3: unviable" in output and "checks::other" in output,
        f"The output is {output!r}.",
    )
    check(
        "a test command that passes gives the result missed in a run",
        "Mutant 3 of 3: missed" in output,
        f"The output is {output!r}.",
    )
    check(
        "the code is 0 when each mutant gives the result that the file expects",
        code == 0,
        f"The code is {code}. The output is {output!r}.",
    )
    check(
        "the script runs the command with no mutant first, and then each mutant",
        words == ["keep", "caught", "broken", "keep"],
        f"The runs are {words}.",
    )
    check(
        "each file of the main tree and the index hold their bytes after a run",
        snapshot(root) == before,
        "A file of the main tree or the index changed.",
    )
    copy = {}
    for name in ("rule.txt", "notes.txt", "new.txt", "ignored.txt", "stale.txt"):
        path = os.path.join(tree, name)
        copy[name] = open(path).read() if os.path.exists(path) else None
    check(
        "the copy holds each change and each new file of the main tree, and no ignored file",
        copy["notes.txt"] == "# a comment that no commit holds\nkeep\n"
        and copy["new.txt"] == "a new file\n"
        and copy["ignored.txt"] is None
        and copy["stale.txt"] is None,
        f"The copy holds {copy}.",
    )
    check(
        "the copy holds the text of the main tree after a run",
        copy["rule.txt"] == "keep the rule\n",
        f"The copy holds {copy['rule.txt']!r}.",
    )
    # The output states the time of the run with no mutant to 0.1 seconds, and
    # the limit to 1 second. A machine with a high load can take more than 0.25
    # seconds for the fake command, so the check computes the limit.
    found = re.search(r"passed in ([0-9.]+) seconds\. The limit of each mutant is ([0-9]+) seconds", output)
    check(
        "the default limit is two times the run with no mutant, plus 300 seconds",
        found is not None and abs(int(found.group(2)) - (2 * float(found.group(1)) + 300)) <= 1,
        f"The output is {output!r}.",
    )
    targets = {os.path.realpath(target) for _, _, target in runs()}
    check(
        "the command builds in the build folder of the copy",
        targets == {os.path.realpath(os.path.join(root, "target", "mutate", "target"))},
        f"The command saw the build folders {targets}.",
    )
    kept = os.stat(os.path.join(tree, "new.txt")).st_mtime_ns
    times = [int(stamp) for _, stamp, _ in runs()]
    final = os.stat(os.path.join(tree, "rule.txt")).st_mtime_ns
    check(
        "a restored file is newer than the build of the mutant before it, so Cargo builds it again",
        len(times) == 4 and final > times[2] and times[1] > times[0],
        f"The times of the runs are {times}, and the time of the file is {final}.",
    )

    # A result that the file does not expect gives the code 1.
    mutants({"file": "notes.txt", "find": "no commit", "replace": "a commit"})
    code, output = tool("mutants.toml")
    check("a missed mutant gives the code 1", code == 1 and "missed" in output, f"The code is {code}.")
    check(
        "a file that does not change keeps its time in the copy, so Cargo does not build it again",
        os.stat(os.path.join(tree, "new.txt")).st_mtime_ns == kept,
        "The time of new.txt in the copy changed.",
    )
    mutants({"file": "rule.txt", "find": "keep", "replace": "leave", "expect": "missed", "reason": "a test"})
    code, output = tool("mutants.toml")
    pids = read_pids(tree)
    check(
        "a process that the command leaves in its group ends after the command",
        code == 0 and len(pids) == 1 and not wait_until_gone(pids[0]),
        f"The code is {code}. The processes {pids} still run.",
    )
    mutants({"file": "rule.txt", "find": "keep", "replace": "broken"})
    code, output = tool("mutants.toml")
    check(
        "an unviable mutant gives the code 1, and never the result caught",
        code == 1 and "Mutant 1 of 1: unviable" in output,
        f"The code is {code}. The output is {output!r}.",
    )
    mutants({"file": "rule.txt", "find": "keep", "replace": "flaky"})
    code, output = tool("mutants.toml")
    check(
        "a mutant whose only failure is flaky gives the result missed and the code 1",
        code == 1 and "Mutant 1 of 1: missed" in output and "probe tests::flaky is flaky" in output,
        f"The code is {code}. The output is {output!r}.",
    )
    mutants({"file": "rule.txt", "find": "keep", "replace": "nextest"})
    code, output = tool("mutants.toml")
    check(
        "a mutant that nextest catches gives the code 0 and names the test",
        code == 0 and "probe tests::fails failed (FAIL)" in output,
        f"The code is {code}. The output is {output!r}.",
    )
    mutants({"file": "rule.txt", "find": "keep", "replace": "silent"})
    code, output = tool("mutants.toml")
    check(
        "an error with no failed test gives the result unknown and the code 1",
        code == 1 and "Mutant 1 of 1: unknown" in output,
        f"The code is {code}. The output is {output!r}.",
    )

    # The command with no mutant must pass. Otherwise each mutant would look
    # caught.
    write("rule.txt", "caught\n")
    mutants({"file": "rule.txt", "find": "caught", "replace": "keep"})
    code, output = tool("mutants.toml")
    check(
        "a command that fails with no mutant gives the code 3, and no mutant runs",
        code == 3 and [entry[0] for entry in runs()] == ["caught"],
        f"The code is {code}. The runs are {runs()}.",
    )
    write("rule.txt", "keep the rule\n")

    # A second run at the same time gives the code 3.
    mutants({"file": "rule.txt", "find": "keep", "replace": "caught"})
    os.remove(os.path.join(tree, "runs.txt"))
    with open(os.path.join(root, "target", "mutate", "lock"), "w") as handle:
        fcntl.flock(handle, fcntl.LOCK_EX)
        code, output = tool("mutants.toml")
    check(
        "a second run at the same time gives the code 3, and runs nothing",
        code == 3 and "lock" in output and runs() == [],
        f"The code is {code}. The output is {output!r}.",
    )

    # The limit of time ends the command and each process below it.
    mutants({"file": "rule.txt", "find": "keep", "replace": "hang"})
    before = snapshot(root)
    began = time.monotonic()
    code, output = tool("mutants.toml", "--limit", "2")
    pids = read_pids(tree)
    check(
        "a mutant that reaches the limit gives the result timeout and the code 1",
        code == 1 and "Mutant 1 of 1: timeout" in output and time.monotonic() - began < 30,
        f"The code is {code}. The output is {output!r}.",
    )
    check(
        "the limit ends each process of the command, also one in a session of its own",
        len(pids) == 3 and not any(wait_until_gone(pid) for pid in pids),
        f"The processes {pids} still run.",
    )
    check(
        "each file of the main tree and the index hold their bytes after the limit",
        snapshot(root) == before,
        "A file of the main tree or the index changed.",
    )

    # Ctrl+C ends the command and each process below it, and the copy holds the
    # text of the main tree again.
    mutants({"file": "rule.txt", "find": "keep", "replace": "hang"})
    if os.path.exists(os.path.join(tree, "pids.txt")):
        os.remove(os.path.join(tree, "pids.txt"))
    before = snapshot(root)
    process = subprocess.Popen(
        [sys.executable, script, "mutants.toml"],
        cwd=root,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        start_new_session=True,
    )
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline and len(read_pids(tree)) < 3:
        time.sleep(0.05)
    pids = read_pids(tree)
    # A terminal sends Ctrl+C to each process of its group.
    os.killpg(process.pid, signal.SIGINT)
    try:
        output = process.communicate(timeout=30)[0].decode(errors="replace")
    except subprocess.TimeoutExpired:
        process.kill()
        output = process.communicate()[0].decode(errors="replace")
    with open(os.path.join(tree, "rule.txt")) as handle:
        restored = handle.read()
    check(
        "Ctrl+C gives the code 130",
        process.returncode == 130,
        f"The code is {process.returncode}. The output is {output!r}.",
    )
    check(
        "Ctrl+C ends each process of the command, also one in a session of its own",
        len(pids) == 3 and not any(wait_until_gone(pid) for pid in pids),
        f"The processes {pids} still run.",
    )
    check(
        "the copy holds the text of the main tree after Ctrl+C",
        restored == "keep the rule\n",
        f"The copy holds {restored!r}.",
    )
    check(
        "each file of the main tree and the index hold their bytes after Ctrl+C",
        snapshot(root) == before,
        "A file of the main tree or the index changed.",
    )


def toml_string(text):
    """Returns `text` as a basic string of TOML."""
    escaped = text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return f'"{escaped}"'


def read_pids(tree):
    """Returns the process ids that the fake command wrote, or an empty list."""
    try:
        with open(os.path.join(tree, "pids.txt")) as handle:
            return [int(word) for word in handle.read().split()]
    except (OSError, ValueError):
        return []


def wait_until_gone(pid, seconds=3.0):
    """Returns True when the process `pid` still runs after `seconds`."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if not alive(pid):
            return False
        time.sleep(0.05)
    return alive(pid)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
