//! The repository's generators and guards, as a library: `main.rs` wires them to
//! `cargo xtask`, and `tests/` drives them through these entries.

pub mod architecture;
pub mod check;
pub mod clean_stale;
pub mod compare_png;
pub mod docs_check;
pub mod dti;
pub mod dti_names;
pub mod enums;
pub mod generated;
pub mod guards;
pub mod public_api;
pub mod release;
pub mod schemas;
pub mod scope;
pub mod site;
