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

pub(crate) mod client;
mod edit_read;
pub(crate) mod lookup;

pub(crate) use ddon_export::model::*;
pub(crate) use edit_read::PartArg;

use crate::Failure;
use crate::inputs;
use clap::{Args, Subcommand, ValueEnum};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::material::{Material, Materials};
use ddon_client::model::ModelFile;
use ddon_client::montage::color::ItemColor;
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::{ClientDirs, ClientFolder, Strictness};
use ddon_export::sink::{File, Part, Sink};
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
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// `--status`: runtime `cDDMaterialCtrl` material status preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum StatusArg {
    /// Keep each material's own constants.
    Own,
    /// Active infection / erosion (`cShaderDataErosion`) at full intensity.
    Erosion,
    /// Petrification (`cShaderDataStone`) at full intensity.
    Stone,
    /// Freeze (`cShaderDataFreeze`) at full intensity.
    Freeze,
    /// Fire damage (`cShaderDataFireDamage`) at full intensity.
    FireDamage,
    /// Blood stain (`cShaderDataBloodStain`) at full intensity.
    BloodStain,
}

impl From<StatusArg> for MaterialStatus {
    fn from(arg: StatusArg) -> Self {
        match arg {
            StatusArg::Own => Self::MaterialOwn,
            StatusArg::Erosion => Self::Preset {
                preset: StatusPreset::Erosion,
                intensity: 1.0,
            },
            StatusArg::Stone => Self::Preset {
                preset: StatusPreset::Stone,
                intensity: 1.0,
            },
            StatusArg::Freeze => Self::Preset {
                preset: StatusPreset::Freeze,
                intensity: 1.0,
            },
            StatusArg::FireDamage => Self::Preset {
                preset: StatusPreset::FireDamage,
                intensity: 1.0,
            },
            StatusArg::BloodStain => Self::Preset {
                preset: StatusPreset::BloodStain,
                intensity: 1.0,
            },
        }
    }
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
    #[command(flatten)]
    client: crate::ClientFlag,
    /// The model's own archive, relative to the client's `rom` folder: its textures are taken
    /// from it before any other archive.
    #[arg(long, requires = "client")]
    arc: Option<PathBuf>,
    /// The file to write: `.gltf` or `.glb`.
    #[arg(short = 'o', long)]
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
    edit_part: Option<PartArg>,
    /// The archive that holds the edit palettes; without it, the client folder's
    /// `rom/character_edit_common.arc`.
    #[arg(long, requires = "edit")]
    palettes: Option<PathBuf>,
    /// Writes each row of each edit palette as a variant of the materials whose baked colour
    /// it gives, beside the row the edit picks.
    #[arg(long, requires = "edit")]
    palette_variants: bool,
    /// Runtime `cDDMaterialCtrl` status preset applied over the materials' own constants.
    #[arg(long, value_enum)]
    status: Option<StatusArg>,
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
        match &self.client.client {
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
    pub(crate) fn of_model(
        model: PathBuf,
        layout: Layout,
        effect: Option<PathBuf>,
        client: crate::ClientFlag,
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
            status: None,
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

/// The native folder's PC effect file, when present and readable.
pub(crate) fn load_effect(native: &Path) -> Option<Effect> {
    let bytes = std::fs::read(native.join(ddon_client::deps::EFFECT_FILE)).ok()?;
    Shader::read(&bytes, Layout::Pc).ok()?.effect().cloned()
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
    pub(crate) fn document(
        &self,
    ) -> (
        &[u8],
        impl Fn(&str) -> Result<Vec<u8>, ddon_export::gltf_builder::BufferError>,
    ) {
        (&self.document, |uri: &str| {
            crate::motion::buffer_under(&self.folder, uri)
        })
    }

    /// How far the model file `built` lies from the document it was imported from.
    pub(crate) fn distance(&self, built: &[u8]) -> Result<Distance, String> {
        let (document, buffer) = self.document();
        let source = ImportSource {
            document,
            sidecar: &self.sidecar,
            effect: self.effect().map_err(|failure| failure.to_string())?,
            buffer: &buffer,
        };
        distance(&source, built).map_err(|error| error.to_string())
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
        let imported = import(&source).map_err(|error| Failure::Refused(error.to_string()))?;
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
    let exported = exported(
        args,
        context,
        container,
        &name,
        resolved::Dependencies::Tree,
    )?;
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

fn load_model_input(
    args: &ExportArgs,
    context: &crate::Context,
    cipher: &ddon_client::container::Cipher,
    arc: Option<&str>,
) -> Result<(Vec<u8>, Option<lookup::Client>, lookup::Entry, bool), Failure> {
    if args.model.is_file() {
        let bytes = read(&args.model)?;
        let client = lookup::client(args.client_folder(context))?;
        let entry = lookup::Entry::of(&args.model, client.as_ref());
        return Ok((bytes, client, entry, true));
    }
    let client = if args.client.is_some() {
        lookup::client(args.client_folder(context))?
    } else {
        crate::archive_input::open_client(None, context)?
    };
    let (bytes, entry, pin_model) = if let Some(client_ref) = client.as_ref() {
        let resolved = crate::archive_input::read_entry(
            client_ref,
            cipher,
            &args.model,
            &[ModelFile::CLASS],
            arc,
        )?;
        let entry = lookup::Entry {
            path: resolved.path,
            archive: arc.map(str::to_owned).or(resolved.archive),
        };
        (resolved.bytes, entry, false)
    } else {
        let bytes = read(&args.model)?;
        let entry = lookup::Entry::of(&args.model, None);
        (bytes, entry, true)
    };
    Ok((bytes, client, entry, pin_model))
}

/// The model `args` names, exported in memory as a document of `container` named `name`;
/// with a client folder and [`resolved::Dependencies::Tree`], its sidecar holds the model's
/// dependency tree.
pub(crate) fn exported(
    args: &ExportArgs,
    context: &crate::Context,
    container: Container,
    name: &str,
    dependencies: resolved::Dependencies,
) -> Result<Exported, Failure> {
    let refused = |what: String| Failure::Refused(what);
    let cipher = ddon_client::container::Cipher::pc().map_err(Failure::Container)?;
    let arc = args.arc.as_deref().map(crate::archive_name);
    let (model_bytes, client, entry, pin_model) =
        load_model_input(args, context, &cipher, arc.as_deref())?;
    let model = match ModelFile::read(&model_bytes, args.layout) {
        Ok(ModelFile::V210(model)) => model,
        Ok(ModelFile::Unknown { version, .. }) => {
            return Err(refused(format!(
                "model version {version} has no layout here"
            )));
        }
        Err(error) => return Err(refused(format!("{}: {error}", args.model.display()))),
    };
    let dirs = client.as_ref().map(|client| &client.dirs);
    let (effect_path, shader) = effect_file(args.effect.as_deref(), dirs, context, args.layout)?;
    let Some(effect) = shader.effect() else {
        return Err(refused(format!(
            "{}: an effect file version with no layout here",
            effect_path.display()
        )));
    };
    let archives = lookup::Archives {
        client: client.as_ref(),
        cipher: &cipher,
        arc: arc.as_deref(),
    };
    let resolver = lookup::resolver(args, &entry, &effect_path, &archives, pin_model);
    let lookups = resolved::Lookups {
        resolver: &resolver,
        path: &entry.path,
        layout: args.layout,
        effect,
    };
    let references = if client.is_some() {
        lookups.references()
    } else {
        Vec::new()
    };
    let materials = lookup::materials(args, &lookups, &references)?;
    let texture = |path: &str| lookups.texture(path);
    let source = Source {
        model: &model,
        layout: args.layout,
        effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let montage = lookup::montage(args, &lookups, &references, client.is_some())?;
    let colors = montage.as_ref().map(|montage| Colors {
        montage,
        item: ItemColor {
            model_parts: args.model_parts,
            color_no: args.color,
        },
    });
    let edit = edit_read::read(args, context)?;
    let texture_path = |id| path_of(client.as_ref().map(|client| &client.index), id);
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let status = args.status.map(MaterialStatus::from);
    let exported = match (&edit, &colors, status) {
        (edit, colors, Some(status)) => {
            let edit_ref = edit.as_ref().map(|e| e.edit(edit_textures.as_ref()));
            let options = ExportOptions {
                colors: colors.as_ref(),
                edit: edit_ref.as_ref(),
                set: &[],
                status,
            };
            export_with_options(&source, &options, container, name)
        }
        (Some(edit), colors, None) => {
            let edit = edit.edit(edit_textures.as_ref());
            export_edited(&source, colors.as_ref(), &edit, container, name)
        }
        (None, Some(colors), None) => export_colored(&source, colors, container, name),
        (None, None, None) => export(&source, container, name),
    };
    let mut exported = exported.map_err(|error| refused(error.to_string()))?;
    if client.is_some() && dependencies == resolved::Dependencies::Tree {
        exported.sidecar.dependencies = lookups.tree(&exported.sidecar);
    }
    Ok(exported)
}

/// The folder sink: each file of an export written beside the document's path (the document
/// at that path), and a `wrote` line for each.
struct Beside<'a, W> {
    document: &'a Path,
    folder: &'a Path,
    out: &'a mut W,
}

impl<W: Write> Sink for Beside<'_, W> {
    fn put(&mut self, file: &File<'_>) -> std::io::Result<()> {
        let path = match file.part {
            Part::Document => self.document.to_path_buf(),
            Part::Buffer | Part::Image | Part::Sidecar => self.folder.join(file.name),
        };
        inputs::write(&path, file.bytes)?;
        writeln!(self.out, "wrote\t{}", path.display())
    }
}

/// The exported files beside `out`, then a line for each, for each primitive not exported and
/// for each texture not found; the number of primitives not exported.
pub(crate) fn write_files(
    out_path: &Path,
    name: &str,
    exported: &Exported,
    out: &mut impl Write,
) -> Result<usize, Failure> {
    let container = if inputs::has_extension(out_path, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let mut beside = Beside {
        document: out_path,
        folder: out_path.parent().unwrap_or_else(|| Path::new("")),
        out,
    };
    exported
        .write_to(name, container, &mut beside)
        .map_err(Failure::Output)?;
    report_sidecar(&exported.sidecar, out)
}

/// As [`write_files`], for a [`ddon_export::model::SharedExported`] whose PNG buffers stay
/// reference-counted until written.
pub(crate) fn write_shared_files(
    out_path: &Path,
    name: &str,
    exported: &ddon_export::model::SharedExported,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let container = if inputs::has_extension(out_path, "glb") {
        Container::Glb
    } else {
        Container::Gltf
    };
    let mut beside = Beside {
        document: out_path,
        folder: out_path.parent().unwrap_or_else(|| Path::new("")),
        out,
    };
    exported
        .write_to(name, container, &mut beside)
        .map_err(Failure::Output)
}

fn report_sidecar(
    sidecar: &ddon_export::model::Sidecar,
    out: &mut impl Write,
) -> Result<usize, Failure> {
    let mut refused = 0;
    for (index, primitive) in sidecar.primitives.iter().enumerate() {
        if let Some(why) = &primitive.refused {
            writeln!(out, "finding\tprimitive {index}\t{why}")?;
            refused += 1;
        }
    }
    for material in &sidecar.materials {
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
