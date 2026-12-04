//! `model export <.mod> [--effect <.mfx>] [--mrl <.mrl>] [--tex-root <dir>] [--client [<dir>]]
//! [--arc <archive>] [--strict | --strict-applied] --out <.gltf|.glb>`: a model as a glTF 2.0 document, with its skeleton as
//! a skin, its materials and their textures as PNG images beside it, and a `.ddon.json`
//! sidecar ([`Sidecar`]) of what glTF has no place for.
//!
//! `model import <.gltf|.glb> --sidecar <.ddon.json> [--effect <.mfx>] --out <.mod>`: the model
//! built again from the two, byte for byte where neither was edited. A primitive the document
//! has no mesh for is kept from the sidecar where the normal view does not draw it and left out
//! otherwise, each with a note; an attribute the document lacks is refused with the option of
//! Blender's glTF export that writes it.
//!
//! The vertices decode and encode through the effect file's input layouts: `--effect`, or the
//! client folder's `usershader/DDOShaderPackage.mfx` in its native folder, whether
//! `DDON_CLIENT_DIR` names the native folder (`nativePC`) or its `rom`. A texture's path is
//! looked up, in order: as a loose `<folder>/<path>.tex` under `--tex-root`, or else under each
//! folder above the material file (or the model file) in turn; then, with `--client` (a client
//! folder, or the one `DDON_CLIENT_DIR` names), in the client's archives through their index:
//! the model's own archive (`--arc`, or the one the model file was extracted from) first, then
//! the archives in sorted path order. A path the archives hold only as a render target is drawn
//! at run time; the sidecar names each texture's route.
//!
//! With `--client`, the model's material file, montage and effect file are looked up the same
//! way at the model's path, so a client file needs no `--effect`, `--mrl` or `--montage`; each
//! given still wins. The export then lists each resource of the model's dependency tree that
//! is missing or not applied, and a `completeness` line; the sidecar holds the tree. `--strict`
//! counts each missing resource but one drawn at run time as a finding, `--strict-applied` each
//! resource not applied as well.

mod attributes;
pub(crate) mod client;
mod colors;
mod detail_normal;
mod distance;
mod document;
mod edit_colors;
mod edit_textures;
mod edit_variants;
mod export;
mod import;
mod invert;
pub(crate) mod lookup;
mod materials;
mod sidecar;
mod textures;

pub use colors::{MaskConstants, color_mask};
pub use detail_normal::detail_normal;
pub(crate) use distance::{Distance, distance};
pub(crate) use edit_colors::PartArg;
pub use edit_colors::{
    BurnConstants, Edit, MakeupConstants, PaletteVariants, SkinConstants, albedo_color, burn,
    edit_makeup, edit_skin,
};
pub use edit_textures::{
    EditMap, EditTextureMap, EditTextureSource, PaletteVariantsMap, PartsDispMap,
};
pub(crate) use import::buffers;
pub use materials::roughness;
pub use sidecar::{
    ColorMap, ElementMap, FORMAT, Gap, Hidden, Kept, MaterialMap, PrimitiveMap, Quantisation,
    Replaced, Sidecar, StoredBytes, TextureLookup, TextureMap, TextureOrigin,
};

use crate::Failure;
use crate::inputs;
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{Material, Materials};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::{ClientDirs, ClientFolder, Strictness};
use materials::Applied;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `model`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum ModelCommand {
    /// Write a model as a glTF document (`.gltf` with a `.bin` buffer, or one `.glb`), its
    /// textures as PNG images beside it and a `.ddon.json` sidecar of what glTF has no place
    /// for; then list each primitive that was not exported, and exit 1 on any.
    Export(Box<ExportArgs>),
    /// Build a model again from a glTF document `model export` wrote and its `.ddon.json`
    /// sidecar, as edited: byte for byte where neither was; then list what the import changed.
    Import(ImportArgs),
}

/// The arguments of `model import`.
#[derive(Args, Debug)]
pub(crate) struct ImportArgs {
    /// The `.gltf` or `.glb` file.
    document: PathBuf,
    /// The `.ddon.json` sidecar `model export` wrote beside it.
    #[arg(long)]
    sidecar: PathBuf,
    /// The effect file whose input layouts the vertices are written through; without it, the
    /// client folder's.
    #[arg(long)]
    effect: Option<PathBuf>,
    /// The `.mod` file to write.
    #[arg(long)]
    out: PathBuf,
}

/// The arguments of `model export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The `.mod` file.
    model: PathBuf,
    /// The effect file whose input layouts the vertices are read through; without it, the
    /// client folder's.
    #[arg(long)]
    effect: Option<PathBuf>,
    /// The material file whose materials and textures the model's material names find.
    #[arg(long)]
    mrl: Option<PathBuf>,
    /// The folder the material file's texture paths are under; without it, the nearest
    /// folder above the material file that holds the texture.
    #[arg(long)]
    tex_root: Option<PathBuf>,
    /// Looks a texture no loose file holds up in the client's archives: the client folder
    /// (its native folder or `rom`), or without a value the one `DDON_CLIENT_DIR` names.
    #[arg(long, num_args = 0..=1)]
    #[expect(
        clippy::option_option,
        reason = "clap's form of a flag with an optional value: absent, bare, or a folder"
    )]
    client: Option<Option<PathBuf>>,
    /// The model's own archive, relative to the client's `rom` folder: its textures are taken
    /// from it before any other archive.
    #[arg(long, requires = "client")]
    arc: Option<PathBuf>,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(long)]
    out: PathBuf,
    /// The layout the files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// The montage (`.dmt`) whose colour sets become the document's variants; without it, the
    /// `.dmt` of the model's path beside it, where there is one.
    #[arg(long)]
    montage: Option<PathBuf>,
    /// The item's colour number (`mColorNo`), which picks the set the document's own materials
    /// hold: 0-based, wrapping past the montage's sets, below 0 for none.
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    color: i32,
    /// The item's `ModelParts`, which picks the montage whose own colour a `modelType` 9 montage
    /// applies.
    #[arg(long, default_value_t = 0)]
    model_parts: u32,
    /// The character edit (`.edt`) whose colours the model's materials take.
    #[arg(long)]
    edit: Option<PathBuf>,
    /// The model the edit colours; `body` without it.
    #[arg(long, value_enum, requires = "edit")]
    edit_part: Option<edit_colors::PartArg>,
    /// The archive that holds the edit palettes; without it, the client folder's
    /// `rom/character_edit_common.arc`.
    #[arg(long, requires = "edit")]
    palettes: Option<PathBuf>,
    /// Writes each row of each edit palette as a variant of the materials whose baked colour
    /// it gives, beside the row the edit picks.
    #[arg(long, requires = "edit")]
    palette_variants: bool,
    /// Exits 1 on each resource of the dependency tree that is missing, but for a render
    /// target the game draws at run time.
    #[arg(long, requires = "client")]
    strict: bool,
    /// As `--strict`, and on each resource the export read and did not apply.
    #[arg(long, requires = "client")]
    strict_applied: bool,
}

impl ExportArgs {
    /// The client folder `--client` names: a folder, or bare the one `DDON_CLIENT_DIR` names;
    /// `None` without the flag.
    fn client_folder(&self, context: &crate::Context) -> Option<ClientFolder> {
        match &self.client {
            None => None,
            Some(None) => Some(context.client_from_env.clone()),
            Some(Some(named)) => Some(ClientFolder::resolve(
                Some(named.clone().into_os_string()),
                context.is_dir,
            )),
        }
    }

    /// The arguments that export `model` with the lookups and colours `model export` takes
    /// without options: the client folder's when `client` is given (as `--client`), its
    /// archive `arc`, the effect file `effect`.
    #[expect(
        clippy::option_option,
        reason = "`--client`'s form: absent, bare, or a folder"
    )]
    pub(crate) fn of_model(
        model: PathBuf,
        layout: Layout,
        effect: Option<PathBuf>,
        client: Option<Option<PathBuf>>,
        arc: Option<PathBuf>,
    ) -> Self {
        Self {
            model,
            effect,
            mrl: None,
            tex_root: None,
            client,
            arc,
            out: PathBuf::new(),
            layout,
            montage: None,
            color: 0,
            model_parts: 0,
            edit: None,
            edit_part: None,
            palettes: None,
            palette_variants: false,
            strict: false,
            strict_applied: false,
        }
    }

    /// How the export judges its dependency tree.
    fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// The colour sets an export applies: the model's montage and the item's numbers that pick the
/// document's own set.
pub struct Colors<'a> {
    pub montage: &'a Montage,
    pub item: ItemColor,
}

/// The file a glTF document is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    /// A `.gltf` JSON document with its buffer in a `.bin` file beside it.
    Gltf,
    /// A `.glb` file holding the document and its buffer.
    Glb,
}

/// What an export reads: the model, the effect file its layouts are in, its materials, and its
/// textures by the paths the materials name.
pub struct Source<'a> {
    pub model: &'a Model,
    pub layout: Layout,
    pub effect: &'a Effect,
    pub materials: Option<&'a Materials>,
    /// A texture's `.tex` file by the path a material names, or why there is none, and where
    /// the lookup went ([`ddon_client_fs::Resolver::lookup`]).
    pub texture: &'a dyn Fn(&str) -> TextureLookup,
}

/// An exported model: the document, the `.bin` buffer of a `.gltf` file, the PNG images by
/// file name and the sidecar.
#[derive(Debug)]
pub struct Exported {
    pub document: Vec<u8>,
    pub buffer: Option<Vec<u8>>,
    pub images: Vec<(String, Vec<u8>)>,
    pub sidecar: Sidecar,
}

/// Why a model could not be exported at all.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ExportError(pub String);

/// The model of `source` as a glTF document named `name` (the file name without its
/// extension), which the buffer, images and sidecar are named after.
pub fn export(
    source: &Source<'_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    export::export(
        source,
        &Applied {
            colors: None,
            edit: None,
            set: &[],
        },
        container,
        name,
    )
}

/// [`export`]'s document with an enemy montage's colour set `set` written into each
/// material's constants at the slot its records name, before any bake.
pub fn export_with_set(
    source: &Source<'_>,
    set: &[MaterialColor],
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    let applied = Applied {
        colors: None,
        edit: None,
        set,
    };
    export::export(source, &applied, container, name)
}

/// [`export`]'s document, each material's colour mask baked by the montage's colour sets, each
/// set a `KHR_materials_variants` variant.
pub fn export_colored(
    source: &Source<'_>,
    colors: &Colors<'_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    let applied = Applied {
        colors: Some(colors),
        edit: None,
        set: &[],
    };
    export::export(source, &applied, container, name)
}

/// [`export_colored`]'s document, or [`export`]'s without `colors`, with the character edit's
/// constants written into each material's before any bake.
pub fn export_edited(
    source: &Source<'_>,
    colors: Option<&Colors<'_>>,
    edit: &Edit<'_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    let applied = Applied {
        colors,
        edit: Some(edit),
        set: &[],
    };
    export::export(source, &applied, container, name)
}

/// What an import reads: the glTF document, its sidecar, the effect file its layouts are in,
/// and the files its buffers' URIs name.
pub struct ImportSource<'a> {
    /// The `.gltf` or `.glb` file's bytes.
    pub document: &'a [u8],
    pub sidecar: &'a Sidecar,
    pub effect: &'a Effect,
    /// A buffer's bytes by the URI the document names, or why there are none.
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
}

/// An imported model and what the import changed beyond the values the document gives.
#[derive(Debug)]
pub struct Imported {
    pub model: Model,
    pub notes: Vec<String>,
}

/// Why a model could not be imported.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ImportError(pub String);

/// The model of `source`'s document and sidecar.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, ImportError> {
    import::import(source)
}

pub(crate) fn run(
    command: &ModelCommand,
    context: &crate::Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        ModelCommand::Export(args) => run_export(args, context, out),
        ModelCommand::Import(args) => run_import(args, context, out),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, Failure> {
    std::fs::read(path).map_err(|error| Failure::Refused(format!("{}: {error}", path.display())))
}

/// The effect file `effect` names, or the client folder's: `client`'s, or else the one
/// `DDON_CLIENT_DIR` names.
pub(crate) fn effect_file(
    effect: Option<&Path>,
    client: Option<&ClientDirs>,
    context: &crate::Context,
    layout: Layout,
) -> Result<(PathBuf, Shader), Failure> {
    let refused = |what: String| Failure::Refused(what);
    let effect_path = match (effect, client) {
        (Some(path), _) => path.to_path_buf(),
        (None, Some(dirs)) => dirs.effect_file(),
        (None, None) => context.client_from_env.effect_file().map_err(|reason| {
            refused(format!(
                "no effect file: name one with --effect, or a client folder ({reason})"
            ))
        })?,
    };
    let shader = Shader::read(&read(&effect_path)?, layout)
        .map_err(|error| refused(format!("{}: {error}", effect_path.display())))?;
    Ok((effect_path, shader))
}

/// Where an import's effect file is: the one named, or else the client folder's, `client`'s
/// before the one `DDON_CLIENT_DIR` names.
pub(crate) struct EffectFrom<'a> {
    pub(crate) effect: Option<&'a Path>,
    pub(crate) client: Option<&'a ClientDirs>,
    pub(crate) context: &'a crate::Context,
}

/// What an import reads, from its files: the document and the folder its buffers are under,
/// its sidecar and the effect file.
pub(crate) struct ImportFiles {
    document: Vec<u8>,
    folder: PathBuf,
    pub(crate) sidecar: Sidecar,
    effect_path: PathBuf,
    shader: Shader,
}

impl ImportFiles {
    pub(crate) fn read(
        document: &Path,
        sidecar: &Path,
        effect: &EffectFrom<'_>,
    ) -> Result<Self, Failure> {
        let parsed: Sidecar = serde_json::from_slice(&read(sidecar)?)
            .map_err(|error| Failure::Refused(format!("{}: {error}", sidecar.display())))?;
        let (effect_path, shader) =
            effect_file(effect.effect, effect.client, effect.context, parsed.layout)?;
        Ok(Self {
            document: read(document)?,
            folder: document
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .to_path_buf(),
            sidecar: parsed,
            effect_path,
            shader,
        })
    }

    /// The effect whose input layouts the vertices are in.
    pub(crate) fn effect(&self) -> Result<&Effect, Failure> {
        self.shader.effect().ok_or_else(|| {
            Failure::Refused(format!(
                "{}: an effect file version with no layout here",
                self.effect_path.display()
            ))
        })
    }

    /// The document's bytes and, by its URI, each file its buffers name.
    pub(crate) fn document(&self) -> (&[u8], impl Fn(&str) -> Result<Vec<u8>, String>) {
        (&self.document, |uri: &str| {
            crate::motion::buffer_under(&self.folder, uri)
        })
    }

    /// The model file the document and its sidecar build, and what the import changed beyond
    /// the document's values.
    pub(crate) fn import(&self) -> Result<(Vec<u8>, Vec<String>), Failure> {
        let (document, buffer) = self.document();
        let source = ImportSource {
            document,
            sidecar: &self.sidecar,
            effect: self.effect()?,
            buffer: &buffer,
        };
        let imported = import(&source).map_err(|error| Failure::Refused(error.0))?;
        let bytes = ModelFile::V210(imported.model)
            .write(self.sidecar.layout)
            .map_err(|error| Failure::Refused(format!("the model does not write: {error}")))?;
        Ok((bytes, imported.notes))
    }
}

fn run_import(
    args: &ImportArgs,
    context: &crate::Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let effect = EffectFrom {
        effect: args.effect.as_deref(),
        client: None,
        context,
    };
    let (bytes, notes) = ImportFiles::read(&args.document, &args.sidecar, &effect)?.import()?;
    inputs::write(&args.out, &bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}", args.out.display())?;
    for note in &notes {
        writeln!(out, "note\t{note}")?;
    }
    Ok(())
}

fn run_export(
    args: &ExportArgs,
    context: &crate::Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let container = if inputs::has_extension(&args.out, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let name = args
        .out
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let exported = exported(args, context, container, &name)?;
    let findings = write_files(&args.out, &name, &exported, out)?;
    let judged = match &exported.sidecar.dependencies {
        Some(tree) => lookup::report(tree, "model", args.strictness(), out)?,
        None => 0,
    };
    match findings + judged {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// The model `args` names, exported in memory as a document of `container` named `name`;
/// with a client folder, its sidecar holds the model's dependency tree.
pub(crate) fn exported(
    args: &ExportArgs,
    context: &crate::Context,
    container: Container,
    name: &str,
) -> Result<Exported, Failure> {
    let refused = |what: String| Failure::Refused(what);
    let model = match ModelFile::read(&read(&args.model)?, args.layout) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(refused(format!(
                "model version {version} has no layout here"
            )));
        }
        Err(error) => return Err(refused(format!("{}: {error}", args.model.display()))),
    };
    let client = lookup::client(args.client_folder(context))?;
    let dirs = client.as_ref().map(|client| &client.dirs);
    let (effect_path, shader) = effect_file(args.effect.as_deref(), dirs, context, args.layout)?;
    let Some(effect) = shader.effect() else {
        return Err(refused(format!(
            "{}: an effect file version with no layout here",
            effect_path.display()
        )));
    };
    let cipher = ddon_client::container::Cipher::pc().map_err(Failure::Container)?;
    let read_archive = |archive: &Path, offset: u64, len: usize| match dirs {
        Some(dirs) => ddon_client_fs::read_range(&dirs.rom.join(archive), offset, len),
        None => Ok(Vec::new()),
    };
    let entry = lookup::Entry::of(&args.model, client.as_ref());
    let archives = lookup::Archives {
        client: client.as_ref(),
        read: &read_archive,
        cipher: &cipher,
    };
    let resolver = lookup::resolver(args, &entry, &effect_path, &archives);
    let materials = lookup::materials(args, &resolver, &entry, client.is_some())?;
    let texture = |path: &str| lookup::texture(&resolver, path);
    let source = Source {
        model: &model,
        layout: args.layout,
        effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let montage = lookup::montage(args, &resolver, &entry, client.is_some())?;
    let colors = montage.as_ref().map(|montage| Colors {
        montage,
        item: ItemColor {
            model_parts: args.model_parts,
            color_no: args.color,
        },
    });
    let edit = edit_colors::read(args, context)?;
    let texture_path = |id| edit_textures::path_of(client.as_ref(), id);
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let exported = match (&edit, &colors) {
        (Some(edit), colors) => {
            let edit = edit.edit(edit_textures.as_ref());
            export_edited(&source, colors.as_ref(), &edit, container, name)
        }
        (None, Some(colors)) => export_colored(&source, colors, container, name),
        (None, None) => export(&source, container, name),
    };
    let mut exported = exported.map_err(|error| refused(error.0))?;
    if client.is_some() {
        exported.sidecar.dependencies =
            lookup::tree(&resolver, &entry, args.layout, effect, &exported.sidecar);
    }
    Ok(exported)
}

/// The exported files beside `out`, then a line for each, for each primitive not exported and
/// for each texture not found; the number of primitives not exported.
pub(crate) fn write_files(
    out_path: &Path,
    name: &str,
    exported: &Exported,
    out: &mut impl Write,
) -> Result<usize, Failure> {
    let folder = out_path.parent().unwrap_or_else(|| Path::new(""));
    let sidecar = serde_json::to_vec_pretty(&exported.sidecar)
        .map_err(|error| Failure::Refused(format!("the sidecar does not write: {error}")))?;
    let mut files = vec![(out_path.to_path_buf(), exported.document.as_slice())];
    if let Some(buffer) = &exported.buffer {
        files.push((folder.join(format!("{name}.bin")), buffer.as_slice()));
    }
    for (file, bytes) in &exported.images {
        files.push((folder.join(file), bytes.as_slice()));
    }
    files.push((folder.join(format!("{name}.ddon.json")), sidecar.as_slice()));
    for (path, bytes) in files {
        inputs::write(&path, bytes).map_err(Failure::Output)?;
        writeln!(out, "wrote\t{}", path.display())?;
    }
    let mut refused = 0;
    for (index, primitive) in exported.sidecar.primitives.iter().enumerate() {
        if let Some(why) = &primitive.refused {
            writeln!(out, "finding\tprimitive {index}\t{why}")?;
            refused += 1;
        }
    }
    for material in &exported.sidecar.materials {
        for texture in &material.textures {
            let (name, path) = (&material.name, &texture.path);
            match (&texture.origin, &texture.missing) {
                (Some(TextureOrigin::RunTimeOnly { holder }), _) => {
                    writeln!(out, "run-time\t{name}\t{path}\ta render target in {holder}")?;
                }
                (_, Some(why)) => writeln!(out, "missing\t{name}\t{path}\t{why}")?,
                (Some(TextureOrigin::Indexed { differing, .. }), None) if !differing.is_empty() => {
                    writeln!(
                        out,
                        "warning\t{name}\t{path}\tother content in {}",
                        differing.join(", ")
                    )?;
                }
                _ => {}
            }
        }
    }
    Ok(refused)
}

/// The materials of the material file at `path`.
fn material_file(path: &Path, layout: Layout) -> Result<Materials, Failure> {
    match Material::read(&read(path)?, layout) {
        Ok(Material::V34(materials)) => Ok(materials),
        Ok(Material::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "material version {version} has no layout here"
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", path.display()))),
    }
}
