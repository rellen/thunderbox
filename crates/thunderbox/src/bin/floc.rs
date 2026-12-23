//! The program floc, which shows the state of this machine on the terminal.
//!
//! The library of the package `thunderbox` holds the whole program, so floc
//! reads each dashboard file, option, key, and variable of thunderbox. With no
//! file, floc shows a dashboard over the data source sysinfo. ADR 0203 in
//! `docs/contributor/adr` records the decision.

#![forbid(unsafe_code)]

fn main() -> anyhow::Result<()> {
    thunderbox::main(thunderbox::Program::Floc)
}
