//! The `ddon-client-explorer` binary: forwards to [`ddon_cli::run`].

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use std::process::ExitCode;

#[cfg(feature = "dhat-heap")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() -> ExitCode {
    #[cfg(feature = "dhat-heap")]
    let _profiler = {
        let path = std::env::var_os("DHAT_OUT")
            .filter(|value| !value.is_empty())
            .map_or_else(
                || std::path::PathBuf::from("dhat-heap.json"),
                std::path::PathBuf::from,
            );
        dhat::Profiler::builder().file_name(path).build()
    };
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
        Err(Failure::Usage(error)) => {
            let _ = error.print();
            u8::try_from(error.exit_code()).map_or(ExitCode::FAILURE, ExitCode::from)
        }
        Err(failure) => {
            eprintln!("ddon-client-explorer: {failure}");
            ExitCode::FAILURE
        }
    }
}
