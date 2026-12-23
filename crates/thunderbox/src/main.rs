//! The program thunderbox, a dashboard platform for the terminal.
//!
//! The library of this package holds the whole program. With no file, the
//! program shows a dashboard over the data source testdata. ADR 0203 in
//! `docs/contributor/adr` records the decision.

#![forbid(unsafe_code)]

fn main() -> anyhow::Result<()> {
    thunderbox::main(thunderbox::Program::Thunderbox)
}
