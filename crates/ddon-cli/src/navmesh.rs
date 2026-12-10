//! `navmesh export` and `navmesh import`: converting `rNavigationMesh` (`.nav`) files to glTF
//! 2.0 / GLB documents with `.ddon-navmesh.json` sidecars and back.

use crate::motion::{buffer_under, read, stem};
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::navigation::NavigationMesh;
use ddon_export::navmesh::{Container, ExportSource, ImportSource, Sidecar, export, import};
use std::io::Write;
use std::path::{Path, PathBuf};

/// `navmesh`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum NavmeshCommand {
    /// Export an `rNavigationMesh` (`.nav`) file as a glTF or GLB document and a
    /// `.ddon-navmesh.json` sidecar.
    Export(ExportArgs),
    /// Import an edited glTF or GLB document back into an `rNavigationMesh` (`.nav`) file
    /// using its `.ddon-navmesh.json` sidecar or a `--like` `.nav` template.
    Import(ImportArgs),
}

/// The arguments of `navmesh export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.nav` file, or its archive path when resolved from `--client`.
    input: PathBuf,
    /// Looks an entry path that is not a local file up in the client's archives: the client
    /// folder (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(short = 'c', long, num_args = 0..=1, visible_alias = "rom")]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look an entry up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
    /// The layout the `.nav` file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Output `.gltf` or `.glb` path (defaults to `<input_stem>.gltf` or `.glb` with `--glb`).
    #[arg(short = 'o', long)]
    out: Option<PathBuf>,
    /// Write a binary `.glb` container instead of `.gltf` + `.bin`.
    #[arg(long)]
    glb: bool,
}

/// The arguments of `navmesh import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The `.gltf` or `.glb` document to import.
    document: PathBuf,
    /// Base `.nav` template (local path or archive path with `--client`).
    #[arg(long)]
    like: Option<PathBuf>,
    /// Optional `.ddon-navmesh.json` sidecar (defaults to `<document>.ddon-navmesh.json` if present).
    #[arg(long)]
    sidecar: Option<PathBuf>,
    /// Client folder used to resolve `--like` from the client's archives when not a local file.
    #[arg(short = 'c', long, num_args = 0..=1, visible_alias = "rom")]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// An archive under `rom` to look `--like` up in first.
    #[arg(long, alias = "arc")]
    archive: Option<String>,
    /// The layout to read `--like` and write the output `.nav`.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Output `.nav` file path (defaults to `<document>` with `.nav` extension).
    #[arg(short = 'o', long)]
    out: Option<PathBuf>,
}

pub(crate) fn run(
    command: &NavmeshCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        NavmeshCommand::Export(args) => run_export(args, context, out),
        NavmeshCommand::Import(args) => run_import(args, context, out),
    }
}

fn load_nav_bytes(
    input: &Path,
    client_arg: Option<&Option<PathBuf>>,
    archive: Option<&str>,
    context: &Context,
) -> Result<(Vec<u8>, String, String, bool), Failure> {
    if input.is_file() {
        let bytes = read(input)?;
        let stem_name = stem(input);
        return Ok((bytes, stem_name, input.display().to_string(), true));
    }
    if let Some(client) = crate::archive_input::open_client(client_arg, context)? {
        let cipher = Cipher::pc().map_err(Failure::Container)?;
        let resolved = crate::archive_input::read_entry(
            &client,
            &cipher,
            input,
            &[NavigationMesh::CLASS],
            archive,
        )?;
        let slashed = resolved.path.replace('\\', "/");
        let stem_name = stem(Path::new(&slashed));
        let source_path = format!("{slashed}.{}", NavigationMesh::EXTENSION);
        return Ok((resolved.bytes, stem_name, source_path, false));
    }
    let bytes = read(input)?;
    let stem_name = stem(input);
    Ok((bytes, stem_name, input.display().to_string(), true))
}

fn run_export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let (bytes, input_stem, source_path, is_local) = load_nav_bytes(
        &args.input,
        args.client.as_ref(),
        args.archive.as_deref(),
        context,
    )?;

    let container = if args.glb
        || args
            .out
            .as_ref()
            .is_some_and(|path| inputs::has_extension(path, "glb"))
    {
        Container::Glb
    } else {
        Container::Gltf
    };
    let default_ext = match container {
        Container::Glb => "glb",
        Container::Gltf => "gltf",
    };
    let out_path = args.out.clone().unwrap_or_else(|| {
        if is_local {
            args.input.with_extension(default_ext)
        } else {
            PathBuf::from(format!("{input_stem}.{default_ext}"))
        }
    });
    let out_name = stem(&out_path);
    let exported = export(&ExportSource {
        bytes: &bytes,
        layout: args.layout,
        stem: &input_stem,
        source_path: &source_path,
        container,
        name: &out_name,
    })
    .map_err(|error| Failure::Refused(format!("{}: {}", args.input.display(), error.0)))?;

    let sidecar_bytes = serde_json::to_vec_pretty(&exported.sidecar)
        .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
    let folder = out_path.parent().unwrap_or_else(|| Path::new(""));
    let mut files = vec![(out_path.clone(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        files.push((folder.join(format!("{out_name}.bin")), buffer.as_slice()));
    }
    let sidecar_path = inputs::with_suffix(&out_path, "ddon-navmesh.json");
    files.push((sidecar_path, sidecar_bytes.as_slice()));
    for (path, content) in files {
        inputs::write(&path, content).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    writeln!(
        out,
        "navmesh\t{input_stem}\tvertices {}\tnodes {}\ttriangles {}\tareas {}\tlinks {}",
        exported.summary.vertices,
        exported.summary.nodes,
        exported.summary.triangles,
        exported.summary.areas,
        exported.summary.links,
    )?;
    Ok(())
}

fn read_sidecar(path: &Path) -> Result<Sidecar, Failure> {
    let bytes = read(path)?;
    serde_json::from_slice(&bytes).map_err(|error| {
        Failure::Refused(format!(
            "{}: invalid navmesh sidecar: {error}",
            path.display()
        ))
    })
}

fn run_import(args: &ImportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let document = read(&args.document)?;
    let sidecar = if let Some(path) = &args.sidecar {
        Some(read_sidecar(path)?)
    } else {
        let default_sidecar = inputs::with_suffix(&args.document, "ddon-navmesh.json");
        if default_sidecar.is_file() {
            Some(read_sidecar(&default_sidecar)?)
        } else {
            None
        }
    };
    let base_nav = match &args.like {
        Some(like_path) => Some(
            load_nav_bytes(
                like_path,
                args.client.as_ref(),
                args.archive.as_deref(),
                context,
            )?
            .0,
        ),
        None => None,
    };
    if sidecar.is_none() && base_nav.is_none() {
        return Err(Failure::Refused(
            "navmesh import requires --like <nav> or a .ddon-navmesh.json sidecar".to_owned(),
        ));
    }

    let folder = args.document.parent().unwrap_or_else(|| Path::new(""));
    let buffer = |uri: &str| buffer_under(folder, uri);
    let imported = import(&ImportSource {
        document: &document,
        buffer: &buffer,
        sidecar: sidecar.as_ref(),
        base_nav: base_nav.as_deref(),
        layout: args.layout,
    })
    .map_err(|error| Failure::Refused(format!("{}: {}", args.document.display(), error.0)))?;

    let out_path = args
        .out
        .clone()
        .unwrap_or_else(|| args.document.with_extension("nav"));
    inputs::write(&out_path, &imported.bytes).map_err(Failure::Output)?;
    let state = if imported.identical {
        "identical"
    } else {
        "changed"
    };
    writeln!(out, "wrote\t{}\t{state}", out_path.display())?;
    for note in &imported.notes {
        writeln!(out, "note\t{note}")?;
    }
    let out_stem = stem(&out_path);
    writeln!(
        out,
        "navmesh\t{out_stem}\tvertices {}\tnodes {}\ttriangles {}\tareas {}\tlinks {}",
        imported.summary.vertices,
        imported.summary.nodes,
        imported.summary.triangles,
        imported.summary.areas,
        imported.summary.links,
    )?;
    Ok(())
}
