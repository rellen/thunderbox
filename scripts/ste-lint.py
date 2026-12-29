#!/usr/bin/env python3
"""Find the common faults of Simplified Technical English.

This script does not check the standard. No tool can do that, and CLAUDE.md
section 1 states so. The script finds seven faults that a writer makes often:

- a sentence that holds more than 25 words;
- a word that ends in "ing";
- an em dash;
- the abbreviation "e.g.";
- the abbreviation "i.e.";
- a back quote that no later back quote of its paragraph closes;
- a fence that no later row of three back quotes closes.

A reviewer still reads the text. This script only shortens the search.

The script reads the prose and nothing else. It ignores Rust code. It also
ignores each of these:

- the code inside a doc-test fence;
- the code inside a Markdown fence;
- a Markdown table;
- a span between two back quotes.

CLAUDE.md states that the standard does not cover any of those.

A span ends at the end of its paragraph at the latest. Each of these ends a
paragraph:

- a line with no text;
- a line of Rust code;
- a fence;
- a title or a row of a table in a Markdown file;
- the start of an item of a list;
- the end of the file.

A fence ends at the end of a Markdown file at the latest. In a Rust file, it ends
at the end of its block of comments. An open fence hides the text after it, so
run the script again after the repair of a fence. The script reads no title line
and no table row of a Markdown file, so it reports no mark there. ADR 0228 in
docs/contributor/adr records the decision.

Run the script with no argument to check the whole project:

    python3 scripts/ste-lint.py

Run it with a path to check one file or one directory:

    python3 scripts/ste-lint.py crates/thunderbox-core

The script writes one line for each fault, and each line starts with a file name
and a line number. The script returns 0 when it finds no fault. It returns 1
when it finds one fault or more.

Run the self test to confirm that each check still works:

    python3 scripts/ste-lint.py --selftest
"""

import re
import sys
from pathlib import Path

# The longest sentence that the rules permit. Rule 1 sets 20 words for a
# sentence that gives an instruction, and 25 words for a sentence that
# describes something. The script cannot tell the two apart, so it uses the
# larger number and reports only a clear fault.
MAX_WORDS = 25

# Rule 3 permits an -ing form inside a technical name. This set holds the names
# that the project uses. Add a word here only when the word is a technical name
# or a noun, and never to hide a verb.
ALLOWED_ING = {
    "operating",  # as in "operating system"
    "warning",  # the name of a threshold in the theme
    "string",  # a Rust type
    "heading",  # a noun: the title of a section
    "padding",  # a noun: the name of the field title_padding, and the space beside a title
    "during",
    "according",
    "nothing",
    "something",
    "anything",
    "everything",
}

# The word "following" names a mode of a time range, and only a noun that names
# such a thing can come after it. The word in another place, such as "the
# following list", is the -ing form of a verb, and the script reports it.
FOLLOWING_NOUNS = {"range", "ranges", "window", "windows", "mode", "sentence"}

# The words "diverging chart" are the technical name of a chart that holds a
# zero line inside its plot. ADR 0111 in docs/contributor/adr defines the
# name. Only the noun "chart" can come after the word. The word in another
# place, such as "two diverging lines", is the -ing form of a verb, and the
# script reports it.
DIVERGING_NOUNS = {"chart", "charts"}

# The words "box drawing character" are the name of a block of Unicode, which
# holds the characters that make a line. ADR 0123 in docs/contributor/adr uses
# the name. Only the noun "character" can come after the word. The word in
# another place, such as "a drawing by hand", is the -ing form of a verb, and
# the script reports it.
DRAWING_NOUNS = {"character", "characters"}

# Each word of this table is a technical name only before one of its nouns.
NAMES_BEFORE_A_NOUN = {
    "following": FOLLOWING_NOUNS,
    "diverging": DIVERGING_NOUNS,
    "drawing": DRAWING_NOUNS,
}

# direnv is a program that loads the shell of the flake for a directory. It
# writes `.direnv`, and that directory can hold a link to the source of nixpkgs.
# The source of nixpkgs holds many files of other projects.
SKIP_DIRS = {".git", "target", "node_modules", ".direnv"}


# A line that starts an item of a list, with a bullet or with a number. Such a
# line starts a new paragraph, so it ends a span. Markdown also permits a plus
# sign as a bullet. No list of this project uses one, and a formula inside a
# span can hold a plus sign at the start of a line.
LIST_ITEM = re.compile(r"([-*]|\d+\.)\s")

OPEN_FENCE = (
    "This row of three back quotes opens a fence, and no later row closes it. "
    "The mistake can also be at an earlier row. A fence hides text, so run the "
    "script again after the repair."
)


def open_span(length):
    """Return the message for a span that no back quote of its paragraph closes."""
    mark = "back quote" if length == 1 else f"row of {length} back quotes"
    return (
        f"A {mark} on this line opens a span, and no later {mark} of its paragraph "
        "closes it. The mistake can also be at an earlier back quote of the paragraph."
    )


def strip_spans(text, span, number):
    """Remove each span between two back quotes, and return the new state.

    A span can start on one line and end on the next line. The caller therefore
    passes the state of the last line back into this function. The state is
    None outside a span. Inside a span, it is a pair: the count of the back
    quotes that opened the span, and the number of their line. Markdown closes a
    span only with a row of the same count, so a span between two rows of two
    back quotes can hold one back quote.
    """
    out = []
    for part in re.split(r"(`+)", text):
        if not part.startswith("`"):
            if span is None:
                out.append(part)
        elif span is None:
            span = (len(part), number)
        elif len(part) == span[0]:
            span = None
            out.append("X")
    return "".join(out), span


def prose_lines(path):
    """Return each line of prose, and each mark that no line closes.

    The first list holds a pair for each line of prose: the line number and the
    text. The function removes the marks of the comment or of the Markdown. It
    also removes every part that the standard does not cover.

    The second list holds one fault for each span and for each fence that stays
    open. A span ends at the end of its paragraph. A fence ends at the end of a
    Markdown file, or at the end of a block of comments in a Rust file. ADR
    0228 in docs/contributor/adr records the decision.
    """
    out = []
    faults = []
    fence = None  # The number of the row that opened the fence.
    span = None  # The state of strip_spans.

    def end_span():
        nonlocal span
        if span is not None:
            faults.append((span[1], open_span(span[0])))
            span = None

    def end_fence():
        nonlocal fence
        if fence is not None:
            faults.append((fence, OPEN_FENCE))
            fence = None

    suffix = path.suffix
    for number, line in enumerate(path.read_text(errors="replace").split("\n"), 1):
        if suffix == ".rs":
            match = re.match(r"\s*(///|//!|//)\s?(.*)", line)
            if not match:
                # A line with no comment ends the block of comments.
                end_span()
                end_fence()
                continue
            text = match.group(2)
        elif suffix == ".md":
            text = line
        else:
            continue
        stripped = text.strip()
        if stripped.startswith("```"):
            end_span()
            fence = number if fence is None else None
            continue
        if fence is not None:
            continue
        if suffix == ".md" and (stripped.startswith("|") or stripped.startswith("#")):
            end_span()
            continue
        if not stripped or LIST_ITEM.match(stripped):
            end_span()
        # A span between two back quotes holds code, or the name of an item.
        # Such a span can cross a line break, so the state carries forward.
        text, span = strip_spans(text, span, number)
        # A pair of asterisks marks bold text. The marks break a sentence.
        text = text.replace("**", "").replace("*", "")
        out.append((number, text))
    end_span()
    end_fence()
    return out, faults


def names_a_thing(lines, index, end, nouns):
    """Return True when the word before `end` is part of a technical name.

    The next word of the text decides: it must be one of `nouns`. That word
    can start the next line. A hyphen or an underscore can join the two
    words, as in the anchor `#diverging-chart` of a link and in the file name
    `diverging_chart.gif`.
    """
    rest = lines[index][1][end:]
    while not rest.strip() and index + 1 < len(lines):
        index += 1
        rest = lines[index][1]
    match = re.match(r"\s*[-_]?\s*([A-Za-z]+)", rest)
    return bool(match) and match.group(1).lower() in nouns


def find_faults(path):
    """Return a list of faults. Each fault is a line number and a message."""
    lines, faults = prose_lines(path)

    for index, (number, text) in enumerate(lines):
        for pattern, message in (
            ("—", "This line holds an em dash. Rule 8 forbids it."),
            (r"\be\.g\.", 'This line holds "e.g.". Rule 9 asks for "for example".'),
            (r"\bi\.e\.", 'This line holds "i.e.". Rule 9 asks for "that is".'),
        ):
            if re.search(pattern, text):
                faults.append((number, message))
        for match in re.finditer(r"\b([A-Za-z]{4,}ing)\b", text):
            word = match.group(1).lower()
            nouns = NAMES_BEFORE_A_NOUN.get(word)
            if nouns and names_a_thing(lines, index, match.end(), nouns):
                continue
            if word not in ALLOWED_ING:
                faults.append(
                    (number, f'The word "{match.group(1)}" is an -ing form. Rule 3 forbids it.')
                )

    # A sentence can cross several lines, so the check needs a stream of words
    # that remembers the line of each word.
    words = []
    for number, text in lines:
        if not text.strip():
            words.append(None)  # A blank line ends a paragraph.
            continue
        if re.match(r"\s*[-*]\s+", text):
            words.append(None)  # A new list item starts a new sentence.
            text = re.sub(r"\s*[-*]\s+", "", text, count=1)
        for word in text.split():
            words.append((number, word))

    sentence = []
    for item in words + [None]:
        ends = item is None or item[1].endswith((".", ":", ";", "!", "?"))
        if item is not None:
            sentence.append(item)
        if ends and sentence:
            counted = [w for _, w in sentence if re.search(r"[A-Za-z]", w)]
            if len(counted) > MAX_WORDS:
                start = sentence[0][0]
                preview = " ".join(w for _, w in sentence)[:70]
                faults.append(
                    (
                        start,
                        f"This sentence holds {len(counted)} words. "
                        f"Rule 1 permits {MAX_WORDS}. Text: {preview}",
                    )
                )
            sentence = []
    return faults


def files_under(root):
    """Return every Rust file and every Markdown file below a path."""
    root = Path(root)
    if root.is_file():
        return [root]
    found = []
    for path in sorted(root.rglob("*")):
        if any(part in SKIP_DIRS for part in path.parts):
            continue
        if path.suffix in (".rs", ".md") and path.is_file():
            found.append(path)
    return found


# Each case of the self test holds a name, the name of a file, the text of that
# file, and each report that the script must give. A report is the number of a
# line and some words of the message. The self test compares the whole list, so
# a report that a case does not name is a fault.
SELFTEST_CASES = [
    (
        "the script reports an em dash",
        "case.rs",
        "//! A line that holds an em dash — here.\n",
        [(1, "em dash")],
    ),
    ("the script reports e.g.", "case.rs", "//! A line that holds e.g. here.\n", [(1, "e.g.")]),
    ("the script reports i.e.", "case.rs", "//! A line that holds i.e. here.\n", [(1, "i.e.")]),
    (
        "the script reports an -ing form",
        "case.rs",
        "//! A line that shows how the code is working.\n",
        [(1, "-ing form")],
    ),
    (
        "the script reports a long sentence",
        "case.rs",
        "//! " + " ".join(["word"] * 30) + ".\n",
        [(1, "30 words")],
    ),
    # The word "following" names a mode of a time range, and nothing else.
    (
        "the script accepts a following range",
        "case.rs",
        "//! A following range ends before the present moment.\n",
        [],
    ),
    (
        "the script reports the following list",
        "case.rs",
        "//! Read the following list of the keys.\n",
        [(1, "-ing form")],
    ),
    # The words "diverging chart" are a technical name, and the word
    # "diverging" before another word is not.
    (
        "the script accepts a diverging chart",
        "case.rs",
        "//! A diverging chart holds a zero line.\n",
        [],
    ),
    (
        "the script reports two diverging lines",
        "case.rs",
        "//! The chart draws two diverging lines.\n",
        [(1, "-ing form")],
    ),
    # The words "box drawing characters" are a technical name, and the word
    # "drawing" before another word is not.
    (
        "the script accepts a box drawing character",
        "case.rs",
        "//! A box drawing character holds a part of a line.\n",
        [],
    ),
    (
        "the script reports a drawing by hand",
        "case.rs",
        "//! The test compares the chart with a drawing by hand.\n",
        [(1, "-ing form")],
    ),
    # A span that a back quote closes must not raise a fault.
    (
        "the script ignores a span between two back quotes",
        "case.rs",
        "//! The name `working_thing` is code, and not prose.\n",
        [],
    ),
    (
        "the script ignores a span that crosses a line break",
        "case.rs",
        "//! The text `Returns the value,\n//! panicking here` is code.\n",
        [],
    ),
    (
        "the script ignores a span between two rows of two back quotes that holds a back quote",
        "case.md",
        "The text ``a ` working`` is code.\n",
        [],
    ),
    # A span that no back quote closes ends with its paragraph. Each case holds
    # a word that the script reports after the span ends.
    (
        "a blank line of a Markdown file ends a span",
        "case.md",
        "One ` back quote.\n\nThe code is working here.\n",
        [(1, "opens a span"), (3, "-ing form")],
    ),
    (
        "a comment line with no text ends a span",
        "case.rs",
        "/// One ` back quote.\n///\n/// The code is working here.\n",
        [(1, "opens a span"), (3, "-ing form")],
    ),
    (
        "a line of Rust code ends a span",
        "case.rs",
        "// One ` back quote.\nlet x = 1;\n// The code is working here.\n",
        [(1, "opens a span"), (3, "-ing form")],
    ),
    (
        "a fence ends a span",
        "case.md",
        "One ` back quote.\n```\nlet x = 1;\n```\nThe code is working here.\n",
        [(1, "opens a span"), (5, "-ing form")],
    ),
    (
        "a title ends a span",
        "case.md",
        "One ` back quote.\n# A title\nThe code is working here.\n",
        [(1, "opens a span"), (3, "-ing form")],
    ),
    (
        "a row of a table ends a span",
        "case.md",
        "One ` back quote.\n| a cell |\nThe code is working here.\n",
        [(1, "opens a span"), (3, "-ing form")],
    ),
    (
        "a list item with a bullet ends a span",
        "case.md",
        "- One ` back quote.\n- The code is working here.\n",
        [(1, "opens a span"), (2, "-ing form")],
    ),
    (
        "a list item with a number ends a span",
        "case.md",
        "1. One ` back quote.\n2. The code is working here.\n",
        [(1, "opens a span"), (2, "-ing form")],
    ),
    (
        "a plus sign at the start of a line does not end a span",
        "case.md",
        "The formula is `36 r\n+ working`.\n",
        [],
    ),
    # No text comes after the end of a file, so the word comes first here.
    (
        "the end of a file with no last line break ends a span",
        "case.md",
        "The code is working here.\n\nOne ` back quote.",
        [(1, "-ing form"), (3, "opens a span")],
    ),
    (
        "the report of a span names the line of a mark that stands alone",
        "case.md",
        "The first line holds no mark.\nThe second ` line holds one.\nThe third line holds none.\n",
        [(2, "opens a span")],
    ),
    # The first back quote is the mistake here, and the last one stays open.
    (
        "the report of a span states that the mistake can be at an earlier back quote",
        "case.md",
        "One ` back quote.\nThe name `text` is code.\n",
        [(2, "can also be at an earlier back quote")],
    ),
    (
        "one back quote does not close a row of two back quotes",
        "case.md",
        "The text ``panicking` is code.\n",
        [(1, "row of 2 back quotes")],
    ),
    (
        "a mark in a title or in a row of a table gives no report and hides no text",
        "case.md",
        "# One ` title\nThe code is working here.\n| one ` cell |\nThe code is working here.\n",
        [(2, "-ing form"), (4, "-ing form")],
    ),
    (
        "a blank line does not end a fence",
        "case.md",
        "```\nlet x = 1;\n\nlet working = 2;\n```\n",
        [],
    ),
    # The script reads the text between two fences, and no text after the row
    # that stays open.
    (
        "the end of a Markdown file reports an open fence",
        "case.md",
        "```\nlet x = 1;\n```\nThe code is working here.\n```\nlet working = 2;\n",
        [(4, "-ing form"), (5, "opens a fence")],
    ),
    (
        "the end of a block of comments reports an open fence and ends it",
        "case.rs",
        "/// ```\n/// let x = 1;\nfn f() {}\n/// The code is working here.\n",
        [(1, "opens a fence"), (4, "-ing form")],
    ),
]


def selftest():
    """Check that each test still finds the fault that it looks for.

    The output holds one line for each check, in the form of libtest, which is
    the test runner of `cargo test`. The script `scripts/mutate.py` can
    therefore read this self test as a test command.
    """
    import subprocess
    import tempfile

    failures = 0

    def check(name, passed, text):
        nonlocal failures
        if passed:
            print(f"test {name} ... ok")
        else:
            print(f"test {name} ... FAILED")
            print(f"    {text}")
            failures += 1

    with tempfile.TemporaryDirectory() as directory:
        for name, file_name, content, expected in SELFTEST_CASES:
            path = Path(directory) / file_name
            path.write_text(content)
            found = sorted(find_faults(path))
            check(
                name,
                len(found) == len(expected)
                and all(
                    number == line and words in message
                    for (number, message), (line, words) in zip(found, expected)
                ),
                f"The script reported {found}. The case expects {expected}.",
            )
        # The workflow reads the exit code, so two checks run the program.
        for name, content, code in (
            ("the script returns 1 for a back quote that stays open", "One ` back quote.\n", 1),
            ("the script returns 0 for a file with no fault", "One line of text.\n", 0),
        ):
            path = Path(directory) / "case.md"
            path.write_text(content)
            run = subprocess.run(
                [sys.executable, __file__, str(path)], capture_output=True, text=True
            )
            named = f"{path}:1: " in run.stdout
            check(
                name,
                run.returncode == code and named == bool(code),
                f"The script returned {run.returncode}. Text: {run.stdout}{run.stderr}",
            )
    if failures:
        print(f"test result: FAILED. {failures} failed. Each line FAILED above names a check.")
        return 1
    print("test result: ok. Each check of the script works.")
    return 0


def main():
    arguments = sys.argv[1:]
    if arguments and arguments[0] == "--selftest":
        return selftest()
    roots = arguments or ["."]
    total = 0
    for root in roots:
        for path in files_under(root):
            for number, message in find_faults(path):
                print(f"{path}:{number}: {message}")
                total += 1
    if total:
        noun = "fault" if total == 1 else "faults"
        print(f"\n{total} possible {noun}. A reviewer must read each one.")
        return 1
    print("The script found none of the common faults.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
