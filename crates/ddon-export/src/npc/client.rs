//! Archive lookup and model export over `ArchiveIndex` and `ByteSource`.

use crate::model::resolved::{Dependencies, Lookups, export as export_resolved};
use crate::model::{
    Applied, Colors, Container, EditPathError, EditRead, ExportError, Exported, PALETTE_ARCHIVE,
    PaletteVariants, path_of, read_edit,
};
use ddon_client::Layout;
use ddon_client::character_edit::colors::EditPart;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey};
use ddon_client::dti::ResPathId;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::model::{Model, ModelFile};
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::resolve::{ClientArchives, LookupError, Node, Origin, Resolver};
use ddon_client::shader::Effect;

/// Why reading or exporting a client resource failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// A resource id has no matching archive entry.
    #[error("{edge}: no entry of the client's archives has the resource id 0x{:016x}", id.0)]
    MissingIdKey {
        /// Dependency edge that named the resource.
        edge: Edge,
        /// Missing resource path id.
        id: ResPathId,
    },
    /// A resource origin exists without readable bytes.
    #[error("{edge}: {key}: {why}")]
    OriginAbsent {
        /// Dependency edge that named the resource.
        edge: Edge,
        /// Resource key that failed.
        key: Box<ResourceKey>,
        /// Reason the origin was absent.
        why: String,
    },
    /// Looking up a resource failed.
    #[error("{edge}: {shown}: {source}")]
    Lookup {
        /// Dependency edge that named the resource.
        edge: Edge,
        /// Displayed path or archive location.
        shown: String,
        /// Underlying lookup error.
        #[source]
        source: Box<LookupError>,
    },
    /// A model file uses a version without a layout here.
    #[error("{shown}: model version {version} has no layout here")]
    UnsupportedModelVersion {
        /// Displayed path or archive location.
        shown: String,
        /// Model version found.
        version: u16,
    },
    /// Parsing a model file failed.
    #[error("{shown}: {source}")]
    ModelSchema {
        /// Displayed path or archive location.
        shown: String,
        /// Underlying schema error.
        #[source]
        source: ddon_client::Error,
    },
    /// Exporting a model failed.
    #[error("{name}: {source}")]
    ExportModel {
        /// Model name.
        name: String,
        /// Underlying export error.
        #[source]
        source: Box<ExportError>,
    },
}

/// The client's archives and effect file an export reads.
pub(crate) struct Client<'a> {
    pub(crate) index: &'a ArchiveIndex,
    pub(crate) source: &'a dyn ByteSource,
    pub(crate) cipher: &'a Cipher,
    pub(crate) effect: &'a Effect,
    pub(crate) layout: Layout,
}

/// A character edit an export applies: the edit file's bytes, its name in refusals, and the
/// model it colours.
pub(crate) struct ClientEdit<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) shown: &'a str,
    pub(crate) part: EditPart,
}

/// One model of the client's archives to export.
pub(crate) struct ClientModel<'a> {
    pub(crate) model: &'a Model,
    pub(crate) path: &'a str,
    pub(crate) archive: &'a str,
    pub(crate) montage: Option<&'a Montage>,
    pub(crate) item: ItemColor,
    pub(crate) edit: Option<ClientEdit<'a>>,
    pub(crate) set: &'a [MaterialColor],
}

/// The routes a resource of `index` / `source` is looked up through, its own archive first.
pub(crate) fn resolver<'a>(
    index: &'a ArchiveIndex,
    source: &'a dyn ByteSource,
    cipher: &'a Cipher,
    archive: Option<&'a str>,
) -> Resolver<'a> {
    Resolver {
        native: Some(source),
        archives: Some(ClientArchives {
            index,
            source,
            cipher,
            own: archive,
        }),
        ..Resolver::default()
    }
}

/// `part` as a glTF document named `name`, and its dependency tree marked with what the
/// export found.
pub(crate) fn export_model(
    client: &Client<'_>,
    part: &ClientModel<'_>,
    name: &str,
) -> Result<(Exported, Option<Node>), FetchError> {
    let resolver = resolver(
        client.index,
        client.source,
        client.cipher,
        Some(part.archive),
    );
    let lookups = Lookups {
        resolver: &resolver,
        path: part.path,
        layout: client.layout,
        effect: client.effect,
    };
    let colors = part.montage.map(|montage| Colors {
        montage,
        item: part.item,
    });
    let palette_archive = SourceName::Archive(PALETTE_ARCHIVE.to_owned());
    let read_edit = part.edit.as_ref().map(|edit| {
        let read = EditRead {
            shown: edit.shown,
            palettes: client.source,
            archive: &palette_archive,
            part: edit.part,
            variants: PaletteVariants::Off,
            layout: client.layout,
        };
        read_edit(edit.bytes, &read)
    });
    let (edit, edit_refused) = match read_edit {
        Some(Ok(edit)) => (Some(edit), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let texture_path = |id| -> Result<String, EditPathError> { path_of(Some(client.index), id) };
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let edit = edit.as_ref().map(|edit| edit.edit(edit_textures.as_ref()));
    let applied = Applied {
        colors: colors.as_ref(),
        edit: edit.as_ref(),
        set: part.set,
    };
    let mut exported = export_resolved(
        &lookups,
        part.model,
        &applied,
        Container::Gltf,
        name,
        Dependencies::Tree,
    )
    .map_err(|source| FetchError::ExportModel {
        name: name.to_owned(),
        source: Box::new(source),
    })?;
    let mut tree = exported.sidecar.dependencies.take();
    if let (Some(tree), Some(why)) = (&mut tree, edit_refused) {
        tree.not_applied
            .push(format!("the character edit's colours: {why}"));
    }
    exported.sidecar.dependencies.clone_from(&tree);
    Ok((exported, tree))
}

/// A file found through the client's archives: its edge and key, where it was found, its
/// path as shown and its bytes.
pub(crate) struct Found {
    pub(crate) edge: Edge,
    pub(crate) key: ResourceKey,
    pub(crate) origin: Origin,
    pub(crate) path: String,
    pub(crate) archive: Option<String>,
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
    index: &ArchiveIndex,
    edge: &Edge,
    key: &ResourceKey,
) -> Result<Found, FetchError> {
    let key = resolve_id_key(index, edge, key)?;
    let lookup = resolver.lookup(&key);
    let origin = lookup.origin.unwrap_or_else(|| Origin::Absent {
        tried: Vec::new(),
        held_as: Vec::new(),
    });
    let (archive, shown) = origin_shown(edge, &key, &origin)?;
    let bytes = lookup.bytes.map_err(|source| FetchError::Lookup {
        edge: edge.clone(),
        shown: shown.clone(),
        source: Box::new(source),
    })?;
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

fn resolve_id_key(
    index: &ArchiveIndex,
    edge: &Edge,
    key: &ResourceKey,
) -> Result<ResourceKey, FetchError> {
    match key {
        ResourceKey::Id(id) => {
            let holder =
                index
                    .holders_of_key(*id)
                    .first()
                    .ok_or_else(|| FetchError::MissingIdKey {
                        edge: edge.clone(),
                        id: *id,
                    })?;
            Ok(ResourceKey::Path {
                type_id: holder.info.type_id,
                path: holder.info.path_text(),
            })
        }
        other => Ok(other.clone()),
    }
}

fn origin_shown(
    edge: &Edge,
    key: &ResourceKey,
    origin: &Origin,
) -> Result<(Option<String>, String), FetchError> {
    match origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            Ok((Some(archive.clone()), format!("{archive}: {key}")))
        }
        Origin::Loose { file } => Ok((None, file.clone())),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => {
            let why = Node {
                edge: None,
                key: key.clone(),
                origin: origin.clone(),
                unreadable: None,
                not_applied: Vec::new(),
                children: Vec::new(),
            }
            .why()
            .unwrap_or_default();
            Err(FetchError::OriginAbsent {
                edge: edge.clone(),
                key: Box::new(key.clone()),
                why,
            })
        }
    }
}

/// The model of `found`, refused by its file where it does not read.
pub(crate) fn read_model(found: &Found, layout: Layout) -> Result<Model, FetchError> {
    match ModelFile::read(&found.bytes, layout) {
        Ok(ModelFile::V210(model)) => Ok(model),
        Ok(ModelFile::Unknown { version, .. }) => Err(FetchError::UnsupportedModelVersion {
            shown: found.shown.clone(),
            version,
        }),
        Err(source) => Err(FetchError::ModelSchema {
            shown: found.shown.clone(),
            source,
        }),
    }
}
