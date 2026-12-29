# ADR 0228: The lint script reports a back quote or a fence that no line closes

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-29 |
| Source | A request of the owner of the project, on 2026-12-29, and item 6.6 of `docs/contributor/open-findings.md` |
| Code | `strip_spans`, `prose_lines`, `open_span`, `OPEN_FENCE`, `LIST_ITEM`, and the self test of `scripts/ste-lint.py`; section 1.6 of `CLAUDE.md` |
| Tests | `python3 scripts/ste-lint.py --selftest`. The file `docs/contributor/mutants/0228-lint-marks.toml` takes each rule out of the script. |
| Related | [ADR 0002](0002-write-every-document-in-simplified-technical-english.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |

## Context

`scripts/ste-lint.py` finds the common faults of Simplified Technical English,
as [ADR 0002](0002-write-every-document-in-simplified-technical-english.md)
states. The script skips code. A span is the text between two back quotes. A
fence is the group of lines between two rows of three back quotes. The script
skips both.

Before this record, only a second mark ended a span or a fence. One mark with no
partner therefore made the script read the rest of the file wrongly. It read
prose as code, and it reported nothing about that prose. A run that reports
nothing looks like a clean run.

No file of the project holds such a mark, and no earlier version on `main` holds
one. The section "Measurements" gives the count.

## Decision

1. **The report of a span.** The script reports a span that stays open at the end
   of its paragraph. The next paragraph is prose again.
2. **The end of a paragraph.** Each of these ends a paragraph:
   - a line with no text;
   - a line of Rust code;
   - a fence;
   - a title or a row of a table in a Markdown file;
   - the start of an item of a list, with the bullet `-` or `*`, or with a
     number and a full stop;
   - the end of the file.
3. **The report of a fence.** The script reports a fence that stays open at the
   end of a Markdown file. In a Rust file, it reports a fence that stays open at
   the end of its block of comments. The next block is prose again.
4. **The line of a report.** The report names the line of the mark that stays
   open. Its text states that the mistake can also be at an earlier mark.
5. **The length of a row of back quotes.** A row of back quotes closes a span
   only when it holds the same count as the row that opened the span. Markdown
   has the same rule. A span between two rows of two back quotes can therefore
   hold one back quote.
6. **The self test.** The self test writes its checks in the form of libtest,
   which is the test runner of `cargo test`. `scripts/mutate.py` of
   [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md)
   reads that form. Each case names its file, so a case can hold Markdown. Each
   case compares the whole list of the reports. Two checks run the script as a
   program, and they read the exit code.

## The answer to each trap

- **A line with an odd count of back quotes.** Such a line is correct when a
  span crosses the line break. The script therefore reads a whole paragraph, and
  it does not count the marks of one line.
- **The line of the mistake.** A wrong back quote forms a pair with the next back
  quote of its paragraph. The last back quote then stays open. The script cannot
  know which of them is wrong, so its report does not state that.
- **The text after an open fence.** One added row changes how the script reads
  each later row. The script cannot know which text is prose. The report of the
  fence is therefore complete without another report, and it asks for a second
  run after the repair. The script writes the reports of the marks of a file
  first, because a later report can come from code.
- **A plus sign at the start of a line.** Markdown also permits `+` as a bullet.
  Item 6 of ADR 0145 holds a formula in a span, and one line of it starts with a
  plus sign. No list of the project uses that bullet, so the script does not read
  it as one.
- **A line that the script skips.** The script reads no title and no row of a
  table in a Markdown file. A mark there gives no report, and it hides no text.
  This record does not change that.

## Consequences

- One wrong back quote stops the workflow `checks`, and the log names a line
  near it.
- A mark hides the text after it in its own paragraph. A person runs the script
  again after the repair.
- A line inside a span can start as an item of a list does, for example with a
  hyphen and a space. The script then reports the span. Move the line break to
  repair the text. Markdown also ends the paragraph at such a hyphen.
- The script does not know each form of Markdown. It reads a back quote after a
  backslash as a mark, and it does not read a row of tildes as a fence. A quoted
  block is one paragraph until a line with no text. No prose of the project needs
  one of these forms today.
- A change to the self test keeps the form of libtest, because the file of
  mutants needs it.

## Measurements

A probe read each of the 507 files that the script reads at commit `baff77e`, with
Python 3.14.6 on macOS. It added one mark near the start of a copy of the file. It
also added one sentence with an -ing form in a paragraph of its own at the end.

| mark near the start | script | finds the -ing form | reports nothing | reports the mark | names the line of the added mark |
|---|---|---|---|---|---|
| none | before | 507 | 0 | 0 | 0 |
| none | after | 507 | 0 | 0 | 0 |
| one back quote | before | 0 | 397 | 0 | 0 |
| one back quote | after | 507 | 0 | 507 | 369 |
| one row of three back quotes | before | 0 | 469 | 0 | 0 |
| one row of three back quotes | after | 200 | 0 | 507 | 390 |

- The script reports nothing on the 507 files.
- 242 lines of prose in 70 files hold an odd count of back quotes, and each of
  them is correct.
- The new reader gives another text for two lines of those files, one in ADR 0168
  and one in ADR 0199. Each holds a span between two rows of two back quotes.
- The history of `main` holds 3,082 versions of the Rust files and the Markdown
  files. The script finds no open mark in them.
- With the reader of before, 15 of the 33 checks of the self test failed.
- `scripts/mutate.py` caught each of the 21 mutants.

## Designs that the project rejected

- **A check of each line alone.** It reports the 242 correct lines of the section
  "Measurements".
- **A count of the back quotes of a paragraph.** The count is odd for a correct
  span that holds one back quote, so the script would report correct text.
- **The bullet `+` as the start of an item.** That rule gave two reports for the
  formula of ADR 0145.
- **No other report for a file with an open fence.** The script would then hide a
  true fault that stands before the fence.
