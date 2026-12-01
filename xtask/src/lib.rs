//! The repository's generators and guards, as a library: `main.rs` wires them to
//! `cargo xtask`, and `tests/` drives them through these entries.

pub mod docs_check;
pub mod dti;
pub mod generated;
pub mod guards;
pub mod schemas;
