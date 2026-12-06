//! The `ddon-client-explorer` binary: forwards to [`ddon_cli::run`].

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use std::process::ExitCode;

fn main() -> ExitCode {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::from_env(),
        is_dir: std::path::Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    match run(std::env::args_os(), &context, &mut std::io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(error)) => error.exit(),
        Err(failure) => {
            eprintln!("ddon-client-explorer: {failure}");
            ExitCode::FAILURE
        }
    }
}
