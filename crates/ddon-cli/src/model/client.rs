//! A model of the client's archives exported as `model export --client` exports it: its
//! material file at its path, its textures and effect file through the client's archives, the
//! colour set of a montage or an enemy montage, a character edit's colours, and its dependency
//! tree marked with what the export found. An export of several models (`npc export`, `enemy
//! export`) opens the client folder once ([`open`]) and fetches each file it reads through the
//! archives ([`fetch`]).

use super::edit_read::{self, PartArg};
use super::lookup::{self, Client};
use super::resolved::{self, Dependencies, Lookups};
use super::{Applied, Colors, Container, Exported, PaletteVariants, path_of};
use crate::{Context, Failure};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::index::ByteSource;
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::shader::{Effect, Shader};
use ddon_client_fs::{ClientArchives, ClientFolder, Node, Origin, Resolver};
use std::path::PathBuf;

/// The client's archives an export reads, and the effect file its layouts are in.
pub(crate) struct ClientFiles<'a> {
    pub(crate) client: &'a Client,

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
    /// The archive that holds it, by its name under `rom`: looked in first.
    pub(crate) archive: &'a str,
    /// The montage whose colour sets apply, and the item's numbers that pick the set.
    pub(crate) montage: Option<&'a Montage>,
    pub(crate) item: ItemColor,
    pub(crate) edit: Option<ClientEdit<'a>>,
    /// The colour set an enemy montage writes over the materials' constants; empty for none.
    pub(crate) set: &'a [MaterialColor],
}

/// The routes a model of `files`' client is looked up through, its own archive first.
pub(crate) fn resolver<'a>(files: &ClientFiles<'a>, archive: Option<&'a str>) -> Resolver<'a> {
    Resolver {
        native: Some(&files.client.source as &dyn ByteSource),
        archives: Some(ClientArchives {
            index: &files.client.index,
            source: &files.client.source,
            cipher: files.cipher,
            own: archive,
        }),
        ..Resolver::default()
    }
}

/// `part` as a glTF document named `name`, and its dependency tree marked with what the
/// export found, optionally sharing decoded/PNG textures via `cache`.
pub(crate) fn export(
    files: &ClientFiles<'_>,
    part: &ClientModel<'_>,
    name: &str,
    cache: Option<&ddon_export::model::TextureCache>,
) -> Result<(Exported, Option<Node>), Failure> {
    let resolver = resolver(files, Some(part.archive));
    let lookups = Lookups {
        resolver: &resolver,
        path: part.path,
        layout: files.layout,
        effect: files.effect,
    };
    let colors = part.montage.map(|montage| Colors {
        montage,
        item: part.item,
    });
    let read_edit = part.edit.as_ref().map(|edit| {
        edit_read::read_with_palettes(
            edit.bytes,
            edit.shown,
            &edit_read::palette_archive(&files.client.dirs.rom),
            edit.part,
            PaletteVariants::Off,
            files.layout,
        )
    });
    let (edit, edit_refused) = match read_edit {
        Some(Ok(edit)) => (Some(edit), None),
        Some(Err(why)) => (None, Some(why.to_string())),
        None => (None, None),
    };
    let texture_path = |id| path_of(Some(&files.client.index), id);
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let edit = edit.as_ref().map(|edit| edit.edit(edit_textures.as_ref()));
    let applied = Applied {
        colors: colors.as_ref(),
        edit: edit.as_ref(),
        set: part.set,
    };
    let exported = match cache {
        Some(cache) => resolved::export_cached(
            &lookups,
            part.model,
            &applied,
            Container::Gltf,
            name,
            Dependencies::Tree,
            cache,
        ),
        None => resolved::export(
            &lookups,
            part.model,
            &applied,
            Container::Gltf,
            name,
            Dependencies::Tree,
        ),
    };
    let mut exported =
        exported.map_err(|error| Failure::Refused(format!("{name}: {}", error.0)))?;
    let mut tree = exported.sidecar.dependencies.take();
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
    /// The files an export of the client's models reads; refused for an effect file of a
    /// version with no layout.
    pub(crate) fn files(&self) -> Result<ClientFiles<'_>, Failure> {
        let effect = self.shader.effect().ok_or_else(|| {
            Failure::Refused(format!(
                "{}: an effect file version with no layout here",
                self.effect_path.display()
            ))
        })?;
        Ok(ClientFiles {
            client: &self.client,
            cipher: &self.cipher,
            effect,
            layout: Layout::Pc,
        })
    }
}

/// A file found through the client's archives: its key, its path as shown and its bytes.
pub(crate) struct Found {
    pub(crate) key: ResourceKey,
    /// The path in the archives, without the extension.
    pub(crate) path: String,
    /// The archive, relative to `rom`.
    pub(crate) archive: Option<String>,
    pub(crate) shown: String,
    pub(crate) bytes: Vec<u8>,
}

/// The file of `key` as `resolver` finds it, an id key first made the path its entry has;
/// refused by its key and path where no route finds it.
pub(crate) fn fetch(
    resolver: &Resolver<'_>,
    client: &Client,
    edge: &Edge,
    key: &ResourceKey,
) -> Result<Found, Failure> {
    let lookup = resolver.lookup(key);
    let origin = lookup.origin.unwrap_or_else(|| Origin::Absent {
        tried: Vec::new(),
        held_as: Vec::new(),
    });
    let (archive, shown) = match &origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            (Some(archive.clone()), format!("{archive}: {key}"))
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
    let (resolved_key, path) = match key {
        ResourceKey::Path { path, .. } => (key.clone(), path.clone()),
        ResourceKey::Id(id) => {
            let matched = match &origin {
                Origin::OwnArchive {
                    archive, record, ..
                }
                | Origin::Indexed {
                    archive, record, ..
                } => client.index.holders_of_key(*id).iter().find(|holder| {
                    holder.record == *record
                        && client
                            .index
                            .archive_of(holder)
                            .replace('\\', "/")
                            .eq_ignore_ascii_case(&archive.replace('\\', "/"))
                }),
                _ => None,
            };
            if let Some(holder) = matched {
                let path = holder.info.path_text();
                (
                    ResourceKey::Path {
                        type_id: holder.info.type_id,
                        path: path.clone(),
                    },
                    path,
                )
            } else {
                (key.clone(), String::new())
            }
        }
        _ => (key.clone(), String::new()),
    };
    Ok(Found {
        key: resolved_key,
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
