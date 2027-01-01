# ADR 0240: A test compares the code of a guide with an example

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2027-01-01 |
| Source | A request of the owner of the project, on 2027-01-01. |
| Code | `docs/user/how-to/write-a-data-source-of-your-own.md`, `crates/thunderbox-dashboard/examples/own_source`, `crates/thunderbox-dashboard/Cargo.toml`; the list `fileset` of `default.nix` |
| Tests | `the_code_of_the_guide_is_the_code_of_the_example` holds the decision. The other tests of the example hold the rules of its data source. The file `docs/contributor/mutants/0240-own-source.toml` takes each rule out of the data source, and the file `0240-guide.toml` makes the guide differ from the example. |
| Related | [ADR 0005](0005-one-trait-is-the-seam-of-every-data-source.md), [ADR 0011](0011-add-a-data-source-as-code-behind-a-feature.md), [ADR 0012](0012-the-five-duties-of-a-data-source.md), [ADR 0217](0217-tests-compare-the-help-text-with-the-keys-that-the-program-reads.md), [ADR 0238](0238-the-index-groups-the-guides-and-one-page-owns-each-fact.md) |

## Context

A program that embeds `thunderbox-dashboard` can hold a data source of its own. No
page gave the steps, and no example showed such a data source. The guide "Write a
data source of your own" now gives them, and it holds about 100 lines of Rust code.

The reader copies that code into a program. No command of the project compiles the
code of a page in `docs`. A change to the trait `DataSource` could therefore break
the guide, and every check would still pass.

An example of Cargo is a program that `cargo clippy --all-targets` and the tests
compile. It holds the same code, but nothing kept two copies equal.

## Decision

The code of the guide is the code of the example `own_source`. A test of that
example reads the guide, and it holds these rules:

1. The guide holds four blocks of Rust code.
2. The first block is the whole file `greenhouse.rs` of the example, character for
   character. This file holds the data source, and it holds no test.
3. Each other block is a run of whole lines of the file `main.rs`, above its tests.
4. The test removes the indent that all lines of a block share, because a numbered
   list of Markdown indents its blocks.

The example holds its data source in a file of its own. The reader then makes one new
file, and does not join two lists of imports.

The data source of the example keeps the five duties of ADR 0012 and the point limit.
It makes its values in one function, `read_log`, which the reader replaces.

## Consequences

- A person who changes the example changes the guide in the same way. The failure of
  the test names the lines.
- A new block of Rust code in the guide changes the count in the test. A fence that
  changes its language fails the test too.
- The test does not read the block of `Cargo.toml`, the commands, or the sentences of
  the guide. A reader compares them.
- The test does not fail for a new line of `main.rs` outside the blocks. The guide
  does not show the loop, because the tutorial owns it.
- `fileset` of `default.nix` holds the guide, because the check phase of the package
  runs the tests. A change to the guide therefore starts a new build of the package.

## Designs that the project rejected

- **An include directive of mdBook.** The site would show the file of the example. The
  page on GitHub would show the directive, and not the code.
- **A doctest that reads the guide.** Each block of a doctest compiles alone. The line
  that fills the registry and the lines that name the module do not compile alone.
- **A search for each block inside the example, and no equality.** A new line at the
  end of `greenhouse.rs` would then fail no test, and the guide would miss it.
- **A program that writes the blocks into the page.** `cargo xtask site generate`
  writes other parts in that way. The page would need marks around each block, and
  the generator would need new code. A test alone keeps the same text for one guide.
