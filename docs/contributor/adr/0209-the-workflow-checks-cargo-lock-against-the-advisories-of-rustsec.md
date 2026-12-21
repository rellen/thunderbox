# ADR 0209: The workflow checks Cargo.lock against the advisories of RustSec

| field | value |
|---|---|
| Status | Accepted |
| Recorded | 2026-12-22 |
| Source | A request of the owner of the project, on 2026-12-22, and an item of `docs/contributor/open-findings.md` |
| Code | `deny.toml`, the job `advisories` of `.github/workflows/checks.yml`, `.github/dependabot.yml`, the shell of `flake.nix`, `Cargo.lock`, sections 4 to 4.4 of `CLAUDE.md` |
| Tests | No test of the workspace holds the rule, because the rule compares `Cargo.lock` with a database on a network. The section "Measurements" gives the probes of section 4.3 of `CLAUDE.md`. `scripts/mutate.py` does not fit, because it reports a mutant as caught only when a test fails. |
| Related | [ADR 0055](0055-build-the-package-with-a-nix-flake.md), [ADR 0095](0095-the-checks-run-with-the-newest-release-and-with-the-oldest-release.md), [ADR 0184](0184-each-test-and-each-step-of-the-workflow-has-a-limit-of-time.md) |

## Context

An advisory is a report of a fault in some releases of one crate. RustSec is the
project that collects the advisories for the crates of Rust. cargo-deny is a
program that compares `Cargo.lock` with the database of RustSec.

`Cargo.lock` holds 270 packages. The feature `prometheus`, which is on by
default, reads answers from a network through some of them. Before this record,
no tool compared those packages with the advisories, and no tool raised a crate.

On 2026-12-22, five advisories named a crate of `Cargo.lock`:

| advisory | crate | first release with no fault | fault |
|---|---|---|---|
| RUSTSEC-2026-0486 | `rustix` 1.1.4 | 1.1.6 | Six functions of extended attributes mark bytes that nobody wrote as written. |
| RUSTSEC-2026-0592 | `url` 2.5.8 | 2.5.9 | `Url::origin` overflows the stack on nested `blob:` addresses. |
| RUSTSEC-2026-0649 | `serde_json` 1.0.151 | 1.0.157 | A `RawValue` that comes from a `Map` skips the check of the JSON. |
| RUSTSEC-2026-0650 | `serde_json` 1.0.151 | 1.0.157 | A crafted text overflows the stack when the crate reads it into a `Value`. |
| RUSTSEC-2026-0659 | `serde_json` 1.0.151 | 1.0.156 | A map with a key of the type `bool` can give an error text that is not UTF-8. |

No search found a path from thunderbox to one of the five faults. The change is
therefore not the repair of an attack that works:

- The code of the workspace and the source of `crossterm` 0.29.0 name no function
  of extended attributes.
- The sources of `reqwest` 0.13.4, `prometheus-http-query` 0.9.0, and
  `tower-http` 0.6.11 hold no call of `origin()`.
- The text of RUSTSEC-2026-0650 names no feature. In the source of `serde_json`
  1.0.151, the code of that fault compiles only with the feature `raw_value`. No
  crate of `Cargo.lock` turns that feature on.
- No crate of the workspace, and neither `reqwest` nor `prometheus-http-query`,
  holds a map with a key of the type `bool`.

## Decision

The project compares `Cargo.lock` with the advisories of RustSec in the workflow
`checks` and in section 4 of `CLAUDE.md`. The command is
`cargo deny --locked check advisories`.

- **The check is a job of its own.** The job `advisories` runs one time, on Linux.
  An error marks the run and the pull request. The error does not cancel a job of
  the matrix, and the job `deploy` does not wait for this job.
- **`deny.toml` holds the settings.** The workflow and a person read that one file
  on Linux and on macOS.
- **`all-features = true`.** cargo-deny then reads all 270 packages of
  `Cargo.lock`.
- **`unsound = "all"`.** An advisory of the kind `unsound` names code that can
  break the memory rules of Rust. The default reports it only for a crate that the
  workspace names itself.
- **`unmaintained = "workspace"`.** Such an advisory names a crate that nobody
  maintains, and it names no fault of the code. The check reports it for a crate
  that the workspace names itself, because the project can replace that crate. It
  does not report it for a crate of another crate.
- **`yanked = "warn"`.** An author can withdraw a release. That act is not an
  advisory, so the check writes a warning and passes.
- **`ignore` holds each advisory that the project accepts.** An entry names the
  advisory and states the reason.
- **The command names the word `advisories`.** The project took no decision about
  the licences or the sources of the crates.
- **The command passes `--locked`.** It then reads the file that the commit holds.
- **The release of cargo-deny is 0.22.2.** The workflow installs it with the
  action `taiki-e/install-action` at the whole commit that ADR 0184 names. The
  shell of `flake.nix` takes it from the nixpkgs of `flake.lock`, which holds the
  same release.
- **Dependabot raises the crates one time in each month.** One pull request holds
  every crate, with the crates that only another crate names. The strategy
  `lockfile-only` changes `Cargo.lock` alone.

## Consequences

- An advisory arrives with no change of the code. A pull request can therefore
  show an error that it did not cause. The guide for contributors gives the steps
  of the repair.
- The site still reaches its readers while the check returns an error.
- No rule of the repository on GitHub stops a merge after an error today. The person who
  merges reads the result.
- An advisory reaches a person at the next run of the workflow, and no schedule
  starts a run. The longest time between two pushes to `main` was 6 days and 10
  hours, in 121 runs from 2026-11-20 to 2026-12-21. Add a schedule when the
  project becomes quiet.
- The check needs a network. It returns the same code for a download that fails
  and for an advisory, so a person reads the output. `nix flake check` cannot run
  this check, because the sandbox of Nix holds no network.
- A change to the release of cargo-deny changes two places: the line
  `cargo-deny@0.22.2` of `checks.yml`, and `flake.lock`.
- Dependabot does not propose release 0.39 of `sysinfo`, which needs release 1.95
  of Rust. The requirement `0.38.4` does not permit it. A person raises that
  requirement together with the oldest release of the workspace.
- A pull request of Dependabot for the crates also starts the workflow `flake`.
- Dependabot did not run with the new entry when the project took this decision.
  Read its first pull request with care.

## Measurements

Each measurement ran on macOS on 2026-12-22, with cargo-deny 0.22.2 and the
database of RustSec at its commit `068bac9e95e91bee1954a626d600301380d8cbe2`.

### The list before and after the update

Before the update, the command returned the code 1 and named the five advisories
of the section "Context". `cargo update -p url`, which cargo-deny proposes,
returned 0 and changed nothing, because `url` 2.5.9 needs `form_urlencoded` 1.2.3.
This command moved the four crates:

```
cargo update -p rustix -p serde_json -p url -p form_urlencoded
```

After the update, the check returned 0 and wrote `advisories ok`. Four warnings
remain, for releases that their authors withdrew: `pin-project-lite` 0.2.17,
`serde` 1.0.229, `serde_core` 1.0.229, and `serde_derive` 1.0.229.

### The probes of the rules

| probe | result |
|---|---|
| `cargo update -p rustls --precise 0.23.43` on the final `Cargo.lock` | The code 1, with RUSTSEC-2026-0285, 0346, 0348, and 0349. The output names `rustls 0.23.43`. |
| the files of commit `20661eb`, with `deny.toml` | The code 1, with all five advisories. At that commit, no `Cargo.toml` file names `rustix`. |
| the same files, with no line `unsound` in `deny.toml` | The code 1, with four advisories. RUSTSEC-2026-0486 is absent. |
| the old `Cargo.lock`, with an entry in `ignore` for four of the five advisories | The code 1, with RUSTSEC-2026-0486 alone. |
| the old `Cargo.lock`, with an entry for all five | The code 0, with a warning `patched` for each entry. |
| the final `Cargo.lock`, with `unmaintained` as `none`, `workspace`, and `all` | The code 0 each time, with the same report. |
| a requirement of `Cargo.toml` that `Cargo.lock` does not meet, without `--locked` | The code 0. The command wrote `Cargo.lock` again. |
| the same requirement, with `--locked` | The code 1, and `Cargo.lock` did not change. |
| a download of the database that failed | The code 1, with the text `failed to fetch advisory database`. |
| the command with no word `advisories` | The code 5, with 233 errors of licences. |

### The time of the check

A run with an empty Cargo home took 12.3 seconds, and it downloaded 626 megabytes
of crates and index files together with the database. A run with the crates and no
database took 4.5 to 5.0 seconds. A run with both took 3.5 to 8.1 seconds. The
limit of each step is 5 minutes, as ADR 0184 states for a short step.

The job `advisories` ran two times on GitHub on 2026-12-22:

- Run 50918749645 held `rustls` 0.23.43 in `Cargo.lock`. The step of the check
  failed after 3 seconds with the code 1. The log named `rustls 0.23.43`,
  RUSTSEC-2026-0285, 0346, 0348, and 0349. The job took 18 seconds.
- Run 50919226205 held the final `Cargo.lock`. The step passed after 4 seconds,
  and the job took 21 seconds.

## Designs that the project rejected

- **A step of the job `checks`.** The job `deploy` waits for that job, so a new
  advisory would stop the site. The step would also run in each job of the matrix,
  or it would need a condition.
- **A run on a schedule.** A run each week would not report earlier than the
  pushes of today. A run on a schedule also takes the concurrency group of `main`.
  GitHub keeps one run in the queue of each group, and a newer run replaces it. The
  run on a schedule could therefore replace a run that publishes the site.
- **`unmaintained = "all"`.** The check would then return an error for a crate that
  the project cannot replace, with no fault of the code.
- **`cargo-deny` 0.22.3.** The nixpkgs of `flake.lock` holds 0.22.2. The two places
  would then hold two releases.
- **Dependabot with its default strategy.** It can propose a requirement that needs
  a newer Rust, such as `sysinfo` 0.39. Each such pull request would fail the
  oldest jobs.
- **No entry for the crates in `dependabot.yml`.** A crate would then move only
  after an advisory names it, and several releases would arrive on one day.
