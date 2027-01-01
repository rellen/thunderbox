# ADR 0230: The property tests of the store file and of the layout use proptest with a fixed seed

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-31 |
| Source | A request of the owner of the project, on 2026-12-31. |
| Code | `crates/thunderbox-source-sysinfo/src/file_properties.rs`, `crates/thunderbox-dashboard/src/grid_properties.rs`, the entry `proptest` of `Cargo.toml` |
| Tests | The 8 properties of `file_properties.rs` and the 8 properties of `grid_properties.rs`. A later change added the property `a_read_returns_at_most_the_samples_of_the_limit` to the first file. The file `docs/contributor/mutants/0230-property-tests.toml` takes 23 rules out of the code that only these tests hold. |
| Related | [ADR 0050](0050-a-row-panel-holds-panels-by-their-place.md), [ADR 0051](0051-a-row-panel-takes-one-line.md), [ADR 0139](0139-a-key-shows-the-selected-panel-on-the-whole-screen.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md), [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md), [ADR 0186](0186-one-script-of-the-project-takes-each-rule-out-of-the-code-and-reports-the-tests-that-fail.md) |

## Context

A property is a rule that must hold for each input of a kind. A property test
makes many inputs and checks the rule for each one. A test with a fixed example
checks the rule for the inputs that its writer thought of.

The store file and the layout of the grid both hold many rules, and each takes
inputs of many shapes. Their tests used fixed examples. The tests of the store
file damaged one store of five series, and the tests of the layout used a few
dashboards. The mutants of the section "Measurements" show what those tests did
not hold.

A test that makes its inputs at random can fail for a commit that passed on the
day before. The result of the workflow must depend on the commit alone.

## Decision

The project uses the crate `proptest` for the property tests of the store file
and of the layout. The crate is a dev-dependency, so no program that a person
installs holds it. `Cargo.toml` names the feature `std` alone.

These rules apply to each property test:

- **The seed is fixed.** The function `settings` of each file states the seed 230
  and the count of the inputs. One commit therefore always tests the same inputs.
- **A person can change the seed and the count.** The variables
  `PROPTEST_RNG_SEED` and `PROPTEST_CASES` replace the two numbers. The
  [contributor guide](../guide.md#run-the-property-tests-with-other-inputs)
  gives the command.
- **A failure writes no file.** By default, `proptest` writes each failed seed
  into a folder `proptest-regressions`. The field `failure_persistence` of the
  settings is `None`, so `git status` shows no new file.
- **A fault becomes a named test.** The report of a failure holds the smallest
  input that `proptest` found. The change that repairs the fault adds a test with
  that input as a literal value.
- **A property states a rule of a record or of a comment.** It does not copy the
  code that it tests.

## Consequences

- The first run found one fault. `Dashboard::validate` accepted a panel on the
  line of a row panel at `y = 65535`. The renderer then drew one over the other.
  The sum of `y` and `h` saturated, so the check lost the last row. The test
  `validate_returns_an_error_for_a_panel_on_the_line_of_a_row_panel_at_the_last_row`
  holds the repair.
- `Cargo.lock` gains 5 packages, and the check of the advisories covers them.
- A new release of `proptest` or of `rand` can change the inputs of a seed. The
  pull request that raises the release can therefore show an older fault.
- `proptest` 1.12 needs release 1.88 of Rust, which is the oldest release of this
  project. A later release of the crate can need a newer release of Rust. Cargo
  then keeps the older release of the crate.
- The property tests of the store file install an allocator for the test program
  of `thunderbox-source-sysinfo`. It notes the largest allocation of each thread.
- The property of the damaged bytes covers each single allocation, and not their
  sum. Many series of a file can name one run and one copy, so a small file can
  state a store of many samples. The limit of the samples in
  [ADR 0185](0185-the-store-of-sysinfo-saves-its-samples-to-a-file-and-reads-them-at-the-start.md)
  covers the sum, and the property
  `a_read_returns_at_most_the_samples_of_the_limit` holds that limit.

## Measurements

The machine was a Mac with 10 processors, and the builds were debug builds.

### The mutants

The file of the first run held 79 mutants: 40 of `file.rs` and 39 of `grid.rs`.
A person wrote them for the conditions and the sums of the two files. A mutant
that only a property caught ran again with each other test of the workspace.

| code | mutants | caught by the tests of before | caught by the properties | caught by the properties alone | caught by the tests of before alone | caught by no test |
|---|---|---|---|---|---|---|
| `file.rs` | 40 | 21 | 37 | 17 | 1 | 2 |
| `grid.rs` | 39 | 28 | 31 | 6 | 3 | 5 |

The 7 mutants that no test caught change no result. For example, a collapsed row
panel cannot end above its own line in a dashboard that the parser accepts.

Changes of single bytes did not reach each rule of the format. The first form of
the properties missed 10 of the 17 mutants of the table. Two properties caught
them: one compares the count of the bytes with ADR 0185, and one writes files
whose fields break one rule each.

### The depth of the damaged files

The property `damaged_bytes_return_an_error_or_a_store` read 512 damaged files.
17 of them stopped at the magic number or at the key. 158 stopped in the names, the
counts, or the column of the moments. 168 stopped in the body of a series or at
the end of the file. The last 169 gave a store, and 11 of these stores were empty.

### The time

| what | time |
|---|---|
| the slowest property of the usual run | 0.9 seconds |
| each other property | 0.2 to 0.5 seconds |
| the 16 properties in one run of nextest | 1.0 second |
| a clean build of all tests before, two runs | 87.3 and 87.0 seconds, with 286 and 291 seconds of processor time |
| a clean build of all tests after, two runs | 91.0 and 87.5 seconds, with 294 and 299 seconds of processor time |

## Designs that the project rejected

- **A generator that the project writes.** Some tests of the project hold one, for
  example in `history.rs` and in `plan.rs`. Such a generator adds no package. It does not
  make a failed input smaller, and each test needs its own code for that. The
  report of a failure is then the whole input.
- **The crate `quickcheck`.** Version 1.1.0 adds one package, and it accepts a
  fixed seed. The writer of a test states how to make each new type smaller. The
  layout needs dashboards with no overlap, so that work is large here.
  `proptest` makes an input smaller through the same functions that built it.
- **The default features of `proptest`.** They run each input in a process of its
  own, and they add more packages. nextest already stops a test that does not
  end.
- **A new seed for each run.** It finds more faults over time, and it also makes
  the workflow fail for a commit that holds no new fault.
- **The files of `proptest-regressions` in the repository.** Such a file holds a
  seed, and a reader cannot see the input. A new release of the crate can also
  change the input of the seed.
