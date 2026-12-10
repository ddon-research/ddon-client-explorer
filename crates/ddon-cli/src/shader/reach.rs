//! `shader reach <nativePC>`: computes all shader request IDs in `root.spkg` reached by
//! the client's materials and draw states, reading archives in place via `ClientFolder` and
//! `ArchiveIndex`, and reports per-technique reached counts, total reached of the package's
//! table, and the reached request IDs.

use crate::inputs;
use crate::{Context, Failure};
use clap::Args;
use ddon_client::container::Cipher;
use ddon_client::shader_reach::{find_root_package, reach_package, read_effect};
use ddon_client_fs::{ClientFolder, FsSource};
use std::fmt::Write as _;
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `shader reach`.
#[derive(Args, Debug)]
pub(super) struct ReachArgs {
    /// The client's native folder (`nativePC`) or its `rom` folder.
    native: PathBuf,
    /// Optional folder where `reached.txt` is also written.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Bypass the shared index cache.
    #[arg(long)]
    no_cache: bool,
    /// Walk the client folder to refresh the shared index cache with added archives.
    #[arg(long)]
    rescan: bool,
}

pub(super) fn run(
    args: &ReachArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let folder = ClientFolder::resolve(Some(args.native.clone().into_os_string()), context.is_dir);
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let source = FsSource::client(&dirs);
    let build = crate::client_build(&dirs)?;
    let mode = if crate::index::is_real_fs(context) {
        crate::index::CacheMode::from_flags(args.no_cache, args.rescan)
    } else {
        crate::index::CacheMode::Uncached
    };
    let index = crate::index::cached_index(
        &source,
        &dirs.rom,
        crate::index::CacheKind::Client,
        mode,
        &cipher,
        build,
    )?;
    let effect = read_effect(&source).map_err(|error| Failure::Refused(error.to_string()))?;
    let shader_package = find_root_package(&index, &source, &cipher)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let package = shader_package
        .package()
        .ok_or_else(|| Failure::Refused("the root shader package is kept as bytes".into()))?;
    let report = reach_package(&effect, package, &index, &source, &cipher)
        .map_err(|error| Failure::Refused(error.to_string()))?;

    for (technique, reached) in &report.by_technique {
        writeln!(
            out,
            "technique\t{technique}\t{reached}\t{}",
            report.total_requests
        )?;
    }
    writeln!(
        out,
        "total\t{}\t{}\tshaders\t{}\t{}\tvs\t{}\t{}\tps\t{}\t{}",
        report.reached_requests.len(),
        report.total_requests,
        report.reached_shaders.len(),
        report.total_shaders,
        report.reached_vertex.len(),
        report.total_vertex,
        report.reached_pixel.len(),
        report.total_pixel,
    )?;

    let mut reached_text = String::new();
    for id in &report.reached_requests {
        writeln!(out, "{id:016x}")?;
        let _ = writeln!(reached_text, "{id:016x}");
    }
    if let Some(dir) = &args.out {
        inputs::write(&dir.join("reached.txt"), reached_text.as_bytes())
            .map_err(Failure::Output)?;
    }
    Ok(())
}
