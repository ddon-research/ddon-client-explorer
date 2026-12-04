//! Where an export finds the files a model names: the files its arguments give, loose files
//! under the folders above them, and with a client folder its archives through their index,
//! as [`Resolver`] looks them up. The model's own path in the archives is the longest tail of
//! its file's path the index holds as a model; without one, the file's name.
//!
//! The model's dependency tree is walked the same way, and then marked with what the export
//! found: a texture whose file did not convert is unreadable, and each material's state the
//! document does not apply is not applied.

use super::sidecar::{Sidecar, TextureOrigin};
use super::{ExportArgs, material_file, read};
use crate::Failure;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{EFFECT_FILE, Edge, Reading, ResourceKey};
use ddon_client::material::{Material, Materials};
use ddon_client::model::ModelFile;
use ddon_client::montage::{ModelMontage, Montage};
use ddon_client::shader::Effect;
use ddon_client::index::{ByteSource, SourceName};
use ddon_client_fs::{
    ArchiveIndex, ClientArchives, ClientDirs, ClientFolder, Completeness, FsSource, Lookup, Node,
    Pinned, Resolver, Status, Strictness,
};
use std::io::Write;
use std::path::Path;

/// How an export of several of the client's models judges its dependency tree.
#[derive(clap::Args, Debug)]
pub(crate) struct StrictArgs {
    /// Exit 1 on each missing resource but one drawn at run time.
    #[arg(long)]
    strict: bool,
    /// As `--strict`, and on each resource not applied.
    #[arg(long)]
    strict_applied: bool,
}

impl StrictArgs {
    /// The findings the flags count.
    pub(crate) const fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// A client folder, the source its files are read through, and the index of its archives.
pub(crate) struct Client {
    pub(crate) dirs: ClientDirs,
    pub(crate) source: FsSource,
    pub(crate) index: ArchiveIndex,
}

/// The loose files the arguments name, read by their paths as given.
static GIVEN_FILES: FsSource = FsSource::files();

/// The client folder `--client` names and the index of its archives; `None` without it.
pub(crate) fn client(folder: Option<ClientFolder>) -> Result<Option<Client>, Failure> {
    let Some(folder) = folder else {
        return Ok(None);
    };
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let source = FsSource::client(&dirs);
    let names = source.names().map_err(Failure::Input)?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let build = crate::client_build(&dirs)?;
    let index = ArchiveIndex::build(&source, &names, &cipher, build);
    Ok(Some(Client {
        dirs,
        source,
        index,
    }))
}

/// The model's place in the archives: its path, and the archive the file was extracted from.
pub(super) struct Entry {
    /// The path, without the extension.
    pub(super) path: String,
    /// The archive, by its name under `rom`.
    pub(super) archive: Option<String>,
}

impl Entry {
    /// The entry of the model file `file`: the index's record of it, or else its file name.
    pub(super) fn of(file: &Path, client: Option<&Client>) -> Self {
        let held = client.and_then(|client| {
            let model = ddon_client::dti::type_id_of_class(ModelFile::CLASS)?;
            let holder = client.index.find_file(&file.to_string_lossy(), model)?;
            Some(Self {
                path: holder.info.path_text(),
                archive: Some(client.index.archive_of(holder).to_owned()),
            })
        });
        held.unwrap_or_else(|| Self {
            path: file
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
            archive: None,
        })
    }

    /// The key of the resource of class `class` at the model's path.
    pub(super) fn key(&self, class: &str) -> Option<ResourceKey> {
        ResourceKey::of_class(class, &self.path)
    }
}

/// The files the arguments give for the model's keys.
fn pinned(args: &ExportArgs, entry: &Entry, effect: &Path) -> Vec<Pinned<'static>> {
    let given = [
        (ModelFile::CLASS, Some(&args.model)),
        (Material::CLASS, args.mrl.as_ref()),
        (ModelMontage::CLASS, args.montage.as_ref()),
    ];
    let mut pinned: Vec<Pinned<'static>> = given
        .into_iter()
        .filter_map(|(class, file)| {
            Some(Pinned {
                key: entry.key(class)?,
                source: &GIVEN_FILES,
                file: given_file(file?),
            })
        })
        .collect();
    pinned.push(Pinned {
        key: ResourceKey::File(EFFECT_FILE.to_owned()),
        source: &GIVEN_FILES,
        file: given_file(effect),
    });
    pinned
}

/// The folders a loose file is looked up under, in order: `--tex-root`, or else each folder
/// above the material file, or above the model file.
fn roots(args: &ExportArgs) -> Vec<Box<dyn ByteSource>> {
    if let Some(root) = &args.tex_root {
        return vec![Box::new(FsSource::folder(root))];
    }
    let beside = args.mrl.as_deref().unwrap_or(&args.model);
    beside
        .ancestors()
        .skip(1)
        .map(|folder| Box::new(FsSource::folder(folder)) as Box<dyn ByteSource>)
        .collect()
}

/// A file an argument names, as a loose file of [`FsSource::files`].
pub(crate) fn given_file(path: &Path) -> SourceName {
    SourceName::Loose(path.to_string_lossy().into_owned())
}

/// What an export's lookups read: the client's archives, the cipher, and the archive
/// `--arc` names, by its name under `rom`.
pub(super) struct Archives<'a> {
    pub(super) client: Option<&'a Client>,
    pub(super) cipher: &'a Cipher,
    pub(super) arc: Option<&'a str>,
}

/// The routes the export of `args`'s model looks its files up through.
pub(super) fn resolver<'a>(
    args: &'a ExportArgs,
    entry: &'a Entry,
    effect: &Path,
    archives: &Archives<'a>,
) -> Resolver<'a> {
    let own = archives.arc.or(entry.archive.as_deref());
    Resolver {
        pinned: pinned(args, entry, effect),
        roots: roots(args),
        native: archives
            .client
            .map(|client| &client.source as &dyn ByteSource),
        archives: archives.client.map(|client| ClientArchives {
            index: &client.index,
            source: &client.source,
            cipher: archives.cipher,
            own,
        }),
    }
}

/// The file of the resource of class `class` at the model's path, as `resolver` finds it:
/// `None` where no route finds one.
pub(super) fn at_model_path(resolver: &Resolver<'_>, entry: &Entry, class: &str) -> Option<Found> {
    let lookup = resolver.lookup(&entry.key(class)?);
    let shown = match &lookup.origin {
        Some(TextureOrigin::Loose { file }) => file.clone(),
        Some(
            TextureOrigin::OwnArchive { archive, .. } | TextureOrigin::Indexed { archive, .. },
        ) => {
            format!("{archive}: {}", entry.path)
        }
        _ => return None,
    };
    Some(Found {
        shown,
        bytes: lookup.bytes,
    })
}

/// A file found for the model: how it is shown, and its bytes or why there are none.
pub(super) struct Found {
    pub(super) shown: String,
    pub(super) bytes: Result<Vec<u8>, String>,
}

/// The montage whose colour sets the export applies: with a client folder, the one at the
/// model's path as `resolver` finds it (`--montage` first); without, `--montage` or the `.dmt`
/// of the model's path beside it.
pub(super) fn montage(
    args: &ExportArgs,
    resolver: &Resolver<'_>,
    entry: &Entry,
    client: bool,
) -> Result<Option<Montage>, Failure> {
    let found = if client {
        at_model_path(resolver, entry, ModelMontage::CLASS)
    } else {
        args.montage
            .clone()
            .or_else(|| {
                let beside = args.model.with_extension("dmt");
                beside.is_file().then_some(beside)
            })
            .map(|file| Found {
                shown: file.display().to_string(),
                bytes: read(&file).map_err(|error| error.to_string()),
            })
    };
    let Some(found) = found else {
        return Ok(None);
    };
    let shown = &found.shown;
    match ModelMontage::read(&found.bytes.map_err(Failure::Refused)?, args.layout) {
        Ok(ModelMontage::V10(montage)) => Ok(Some(montage)),
        Ok(ModelMontage::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "{shown}: montage version {version} has no layout here"
        ))),
        Err(error) => Err(Failure::Refused(format!("{shown}: {error}"))),
    }
}

/// The materials the export finds the model's names in: `--mrl`, or with a client folder the
/// material file at the model's path as `resolver` finds it, where it reads.
pub(super) fn materials(
    args: &ExportArgs,
    resolver: &Resolver<'_>,
    entry: &Entry,
    client: bool,
) -> Result<Option<Materials>, Failure> {
    if let Some(path) = &args.mrl {
        return material_file(path, args.layout).map(Some);
    }
    if !client {
        return Ok(None);
    }
    let found = at_model_path(resolver, entry, Material::CLASS);
    Ok(found.and_then(|found| found.bytes.ok()).and_then(|bytes| {
        match Material::read(&bytes, args.layout) {
            Ok(Material::V34(materials)) => Some(materials),
            _ => None,
        }
    }))
}

/// The `.tex` file of `path` as `resolver` finds it.
pub(super) fn texture(resolver: &Resolver<'_>, path: &str) -> Lookup {
    match ResourceKey::of_class("rTexture", path) {
        Some(key) => resolver.lookup(&key),
        None => Lookup::from(Err("rTexture has no DTI id".to_owned())),
    }
}

/// The dependency tree of the model at `entry`, marked with what the export of `sidecar`
/// found.
pub(super) fn tree(
    resolver: &Resolver<'_>,
    entry: &Entry,
    layout: Layout,
    effect: &Effect,
    sidecar: &Sidecar,
) -> Option<Node> {
    let reading = Reading {
        layout,
        effect: Some(effect),
        objects: None,
    };
    let mut tree = resolver.tree(&entry.key(ModelFile::CLASS)?, &reading);
    tree.visit_mut(&mut |node| mark(node, sidecar));
    Some(tree)
}

/// `node` marked with what the export found: a texture whose file did not convert, and the
/// materials' states not applied.
fn mark(node: &mut Node, sidecar: &Sidecar) {
    match (&node.edge, &node.key) {
        (Some(Edge::Material), _) => {
            for material in &sidecar.materials {
                for what in &material.not_applied {
                    node.not_applied.push(format!("{}: {what}", material.name));
                }
            }
        }
        (Some(Edge::Texture { .. }), ResourceKey::Path { path, .. })
            if node.origin.found() && node.unreadable.is_none() =>
        {
            let why = sidecar
                .materials
                .iter()
                .flat_map(|material| &material.textures)
                .filter(|texture| texture.path.eq_ignore_ascii_case(path))
                .filter(|texture| texture.origin.as_ref().is_some_and(TextureOrigin::found))
                .find_map(|texture| texture.missing.clone());
            node.unreadable = why;
        }
        _ => {}
    }
}

/// A line for each node of `tree` that is missing or not applied, then the completeness line;
/// the number of findings `strictness` counts.
pub(crate) fn report(
    tree: &Node,
    root: &str,
    strictness: Strictness,
    out: &mut impl Write,
) -> Result<usize, Failure> {
    for placed in tree.walk() {
        let node = placed.node;
        let path = if placed.path.is_empty() {
            root
        } else {
            placed.path.as_str()
        };
        match node.status() {
            Status::Resolved => {}
            Status::NotApplied => {
                for what in &node.not_applied {
                    writeln!(out, "not-applied\t{path}\t{what}")?;
                }
            }
            Status::RunTimeOnly | Status::Absent | Status::Unreadable => {
                let why = node.why().unwrap_or_default();
                writeln!(out, "missing\t{path}\t{}\t{why}", node.key)?;
            }
        }
    }
    let completeness: Completeness = tree.completeness();
    writeln!(out, "completeness\t{completeness}")?;
    Ok(completeness.findings(strictness))
}
