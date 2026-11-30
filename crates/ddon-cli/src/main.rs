//! The `ddon-client-explorer` binary: forwards to [`ddon_cli::run`].

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_explorer::ClientFolder;
use std::process::ExitCode;

fn main() -> ExitCode {
    let context = Context {
        client_from_env: ClientFolder::from_env(),
        is_dir: std::path::Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    match run(std::env::args_os(), &context, &mut std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(error)) => error.exit(),
        Err(Failure::Output(error)) => {
            eprintln!("ddon-client-explorer: writing the output failed: {error}");
            ExitCode::FAILURE
        }
        Err(Failure::Input(error)) => {
            eprintln!("ddon-client-explorer: reading the input failed: {error}");
            ExitCode::FAILURE
        }
    }
}
