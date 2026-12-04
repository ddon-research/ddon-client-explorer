//! A model of the client's archives exported as `model export --client` exports it: its
//! material file at its path, its textures and effect file through the client's archives, the
//! colour set of a montage or an enemy montage, a character edit's colours, and its dependency
//! tree marked with what the export found. An export of several models (`npc export`, `enemy
//! export`) opens the client folder once ([`open`]) and fetches each file it reads through the
//! archives ([`fetch`]).

use super::edit_colors::{self, EditRead, PartArg};
use super::lookup::{self, Client, Entry};
use super::materials::Applied;
use super::{Colors, Container, Exported, PaletteVariants, Source, edit_textures};
use crate::{Context, Failure};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::material::{Material, Materials};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::{ClientArchives, ClientFolder, Node, Origin, ReadRange, Resolver};
use std::io;
use std::path::{Path, PathBuf};

/// The client's archives an export reads, and the effect file its layouts are in.
pub(crate) struct ClientFiles<'a> {
    pub(crate) client: &'a Client,
    pub(crate) read: &'a ReadRange<'a>,
    pub(crate) cipher: &'a Cipher,
    pub(crate) effect: &'a Effect,
    pub(crate) layout: Layout,
}

/// A character edit an export applies: the edit file's bytes, its name in refusals, and the
/// model it colours.
pub(crate) struct ClientEdit<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) shown: &'a str,
    pub(crate) part: PartArg,
}

/// One model of the client's archives to export.
pub(crate) struct ClientModel<'a> {
    pub(crate) model: &'a Model,
    /// The model's path in the archives, without the extension.
    pub(crate) path: &'a str,
    /// The archive that holds it, relative to `rom`: looked in first.
    pub(crate) archive: &'a Path,
    /// The montage whose colour sets apply, and the item's numbers that pick the set.
    pub(crate) montage: Option<&'a Montage>,
    pub(crate) item: ItemColor,
    pub(crate) edit: Option<ClientEdit<'a>>,
    /// The colour set an enemy montage writes over the materials' constants; empty for none.
    pub(crate) set: &'a [MaterialColor],
}

/// The routes a model of `files`' client is looked up through, its own archive first.
pub(crate) fn resolver<'a>(files: &ClientFiles<'a>, archive: Option<&'a Path>) -> Resolver<'a> {
    Resolver {
        native: Some(files.client.dirs.native.clone()),
        archives: Some(ClientArchives {
            index: &files.client.index,
            read: files.read,
            cipher: files.cipher,
            own: archive,
        }),
        ..Resolver::default()
    }
}

/// `part` as a glTF document named `name`, and its dependency tree marked with what the
/// export found.
pub(crate) fn export(
    files: &ClientFiles<'_>,
    part: &ClientModel<'_>,
    name: &str,
) -> Result<(Exported, Option<Node>), Failure> {
    let resolver = resolver(files, Some(part.archive));
    let entry = Entry {
        path: part.path.to_owned(),
        archive: Some(part.archive.to_path_buf()),
    };
    let materials: Option<Materials> = lookup::at_model_path(&resolver, &entry, Material::CLASS)
        .and_then(|found| found.bytes.ok())
        .and_then(|bytes| match Material::read(&bytes, files.layout) {
            Ok(Material::V34(materials)) => Some(materials),
            _ => None,
        });
    let texture = |path: &str| lookup::texture(&resolver, path);
    let source = Source {
        model: part.model,
        layout: files.layout,
        effect: files.effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let colors = part.montage.map(|montage| Colors {
        montage,
        item: part.item,
    });
    let read_edit = part.edit.as_ref().map(|edit| {
        let read = EditRead {
            shown: edit.shown,
            palettes: &edit_colors::palette_archive(&files.client.dirs.rom),
            part: edit.part,
            variants: PaletteVariants::Off,
            layout: files.layout,
        };
        edit_colors::read_edit(edit.bytes, &read)
    });
    let (edit, edit_refused) = match read_edit {
        Some(Ok(edit)) => (Some(edit), None),
        Some(Err(why)) => (None, Some(why.to_string())),
        None => (None, None),
    };
    let texture_path = |id| edit_textures::path_of(Some(files.client), id);
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let edit = edit.as_ref().map(|edit| edit.edit(edit_textures.as_ref()));
    let applied = Applied {
        colors: colors.as_ref(),
        edit: edit.as_ref(),
        set: part.set,
    };
    let exported = super::export::export(&source, &applied, Container::Gltf, name);
    let mut exported =
        exported.map_err(|error| Failure::Refused(format!("{name}: {}", error.0)))?;
    let mut tree = lookup::tree(
        &resolver,
        &entry,
        files.layout,
        files.effect,
        &exported.sidecar,
    );
    if let (Some(tree), Some(why)) = (&mut tree, edit_refused) {
        tree.not_applied
            .push(format!("the character edit's colours: {why}"));
    }
    exported.sidecar.dependencies.clone_from(&tree);
    Ok((exported, tree))
}

/// A client folder opened for an export of several models: its folder and the index of its
/// archives, the cipher its archives are in, and the effect file.
pub(crate) struct Opened {
    pub(crate) client: Client,
    pub(crate) cipher: Cipher,
    effect_path: PathBuf,
    shader: Shader,
}

/// The client folder `client` names, or else the one `DDON_CLIENT_DIR` names, opened; refused
/// without one.
pub(crate) fn open(client: Option<&PathBuf>, context: &Context) -> Result<Opened, Failure> {
    let folder = match client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let (effect_path, shader) = super::effect_file(None, Some(&client.dirs), context, Layout::Pc)?;
    Ok(Opened {
        client,
        cipher,
        effect_path,
        shader,
    })
}

impl Opened {
    /// A reader of a range of an archive under the client's `rom` folder.
    pub(crate) fn reader(&self) -> impl Fn(&Path, u64, usize) -> io::Result<Vec<u8>> + Sync {
        let rom = self.client.dirs.rom.clone();
        move |archive: &Path, offset: u64, len: usize| {
            ddon_client_fs::read_range(&rom.join(archive), offset, len)
        }
    }

    /// The files an export of the client's models reads through `read`; refused for an effect
    /// file of a version with no layout.
    pub(crate) fn files<'a>(&'a self, read: &'a ReadRange<'a>) -> Result<ClientFiles<'a>, Failure> {
        let effect = self.shader.effect().ok_or_else(|| {
            Failure::Refused(format!(
                "{}: an effect file version with no layout here",
                self.effect_path.display()
            ))
        })?;
        Ok(ClientFiles {
            client: &self.client,
            read,
            cipher: &self.cipher,
            effect,
            layout: Layout::Pc,
        })
    }
}

/// A file found through the client's archives: its edge and key, where it was found, its
/// path as shown and its bytes.
pub(crate) struct Found {
    pub(crate) edge: Edge,
    pub(crate) key: ResourceKey,
    pub(crate) origin: Origin,
    /// The path in the archives, without the extension.
    pub(crate) path: String,
    /// The archive, relative to `rom`.
    pub(crate) archive: Option<PathBuf>,
    pub(crate) shown: String,
    pub(crate) bytes: Vec<u8>,
}

impl Found {
    /// The file's node of the dependency tree.
    pub(crate) fn node(&self) -> Node {
        Node {
            edge: Some(self.edge.clone()),
            key: self.key.clone(),
            origin: self.origin.clone(),
            unreadable: None,
            not_applied: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// The file of `key` as `resolver` finds it, an id key first made the path its entry has;
/// refused by its key and path where no route finds it.
pub(crate) fn fetch(
    resolver: &Resolver<'_>,
    client: &Client,
    edge: &Edge,
    key: &ResourceKey,
) -> Result<Found, Failure> {
    let key = match key {
        ResourceKey::Id(id) => {
            let holder = client.index.holders_of_key(*id).first().ok_or_else(|| {
                Failure::Refused(format!(
                    "{edge}: no entry of the client's archives has the resource id 0x{:016x}",
                    id.0
                ))
            })?;
            ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            }
        }
        other => other.clone(),
    };
    let lookup = resolver.lookup(&key);
    let origin = lookup.origin.unwrap_or_else(|| Origin::Absent {
        tried: Vec::new(),
        held_as: Vec::new(),
    });
    let (archive, shown) = match &origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            (Some(PathBuf::from(archive)), format!("{archive}: {key}"))
        }
        Origin::Loose { file } => (None, file.clone()),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => {
            let why = Node {
                edge: None,
                key: key.clone(),
                origin,
                unreadable: None,
                not_applied: Vec::new(),
                children: Vec::new(),
            }
            .why()
            .unwrap_or_default();
            return Err(Failure::Refused(format!("{edge}: {key}: {why}")));
        }
    };
    let bytes = lookup
        .bytes
        .map_err(|why| Failure::Refused(format!("{edge}: {shown}: {why}")))?;
    let path = match &key {
        ResourceKey::Path { path, .. } => path.clone(),
        _ => String::new(),
    };
    Ok(Found {
        edge: edge.clone(),
        key,
        origin,
        path,
        archive,
        shown,
        bytes,
    })
}

/// The model of `found`, refused by its file where it does not read.
pub(crate) fn read_model(found: &Found, layout: Layout) -> Result<Model, Failure> {
    match ModelFile::read(&found.bytes, layout) {
        Ok(ModelFile::V210(model)) => Ok(model),
        Ok(ModelFile::Unknown { version, .. }) => Err(Failure::Refused(format!(
            "{}: model version {version} has no layout here",
            found.shown
        ))),
        Err(error) => Err(Failure::Refused(format!("{}: {error}", found.shown))),
    }
}
