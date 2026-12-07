//! xtask's integration tests in one binary: a module per family of tests, and the
//! helpers they share.

mod architecture;
mod check;
mod compare_png;
mod docs_check;
mod docs_check_read;
mod docs_check_run;
mod dti;
mod enums;
mod guards;
mod public_api;
mod release;
mod schemas;
mod site;
