//! What every family's checks share: the test kit's conformance helpers, and the CLI over the
//! real file system.

pub(crate) use ddon_client_test::conformance::*;

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use std::path::Path;

/// The CLI's context over the real file system.
pub(crate) fn context() -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    }
}

/// The CLI run over the real file system.
pub(crate) fn run_cli(args: &[&str]) -> (Result<(), Failure>, String) {
    let mut output = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context(), &mut output);
    (result, String::from_utf8(output).expect("UTF-8"))
}
