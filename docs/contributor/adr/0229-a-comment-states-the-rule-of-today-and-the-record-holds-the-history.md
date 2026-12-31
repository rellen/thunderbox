# ADR 0229: A comment states the rule of today, and the record holds the history

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-31 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | `CLAUDE.md` section 8.3 |
| Tests | No test checks the rule. A reader checks it. |
| Related | [ADR 0001](0001-record-architecture-decisions.md), [ADR 0002](0002-write-every-document-in-simplified-technical-english.md) |

## Context

A review read the 7655 blocks of comments in the Rust code on 2026-12-31. A
block is a group of comment lines with no code between them. The review found
these faults:

- Some comments told the history of a rule, such as a panel that left the
  built-in dashboard. A record already held the same history.
- Some comments repeated a measurement that a record holds.
- 35 comments were false or out of date. A change altered the code, and it left
  the comment as it was.

A text that stands in two places needs two corrections, and a change can miss
one of them.

## Decision

The project keeps the history and the measurements of a rule in the record of
the decision. A comment states the rule that the code follows today, its reason,
and the number of the record.

A comment keeps each limit, each unit, and each trap that the code does not
show. It keeps a number only when a reader needs that number to understand the
code or the test. Section 8.3 of [`CLAUDE.md`](../../../CLAUDE.md) states the
rule. The rule covers each new comment in the Rust code, and each comment that a
change rewrites.

## Consequences

- A reader who wants the history opens the record. The comment gives its number.
- A change that removes history from a comment first checks that a record holds
  it. No fact leaves the repository.
- An older comment can still hold history or a measurement. It follows the rule
  when a change rewrites it.
- No tool can tell the history from the rule, so a reviewer reads each comment.
