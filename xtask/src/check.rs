//! The steps of `cargo xtask check` that depend on the client folder: the coverage run reads no
//! client file, and the client conformance suites run in release when a folder is named.

use ddon_client_fs::{CLIENT_DIR_VAR, ClientFolder};

/// The test targets that read the client folder: each crate's `conformance` suite.
pub const CONFORMANCE_PACKAGES: [&str; 2] = ["ddon-cli", "ddon-client-fs"];

/// What the conformance step does for a client folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConformanceStep {
    /// Run cargo with these arguments, the client folder's variable kept in its environment.
    Run(Vec<String>),
    /// No client folder: the suites are `unavailable`, never passed; the line says why.
    Unavailable(String),
}

/// The conformance step for `folder`: the client suites in release when it is available, or
/// the `unavailable` line that names why not.
pub fn conformance_step(folder: &ClientFolder) -> ConformanceStep {
    match folder {
        ClientFolder::Available(_) => {
            let mut args = vec![
                "test".to_owned(),
                "--release".to_owned(),
                "--locked".to_owned(),
            ];
            for package in CONFORMANCE_PACKAGES {
                args.push("-p".to_owned());
                args.push(package.to_owned());
            }
            args.extend(["--test", "conformance", "--", "--nocapture"].map(str::to_owned));
            ConformanceStep::Run(args)
        }
        ClientFolder::Unavailable(reason) => ConformanceStep::Unavailable(format!(
            "conformance: unavailable ({reason}); the client suites did not run: set \
             {CLIENT_DIR_VAR} to run them"
        )),
    }
}
