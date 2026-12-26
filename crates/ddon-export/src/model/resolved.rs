//! A model exported with its files found through the client's routes ([`Resolver`]): its
//! material file and montage are the references its own file names, found one level at a
//! time ([`Resolver::references`]); each texture is looked up by the path its material names
//! when the export reaches it. Nothing else is read: the model's whole dependency tree is
//! walked only when the caller asks for it ([`Dependencies::Tree`]), and then marked with
//! what the export found: a texture whose file did not convert is unreadable, and each
//! material's state the document does not apply is not applied.

use super::materials::Applied;
use super::sidecar::{Sidecar, TextureOrigin};
use super::textures::TextureCache;
use super::{Container, ExportError, Exported, Source, ViewerExported};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::material::{Material, Materials};
use ddon_client::model::{Model, ModelFile};
use ddon_client::resolve::{Lookup, LookupError, Node, Referenced, Resolver};
use ddon_client::shader::Effect;

/// Where a model's files are found: the routes, the model's path in the archives, the layout
/// the files are in and the effect file whose input layouts its vertices are in.
pub struct Lookups<'a> {
    /// The routes the files are looked up through.
    pub resolver: &'a Resolver<'a>,
    /// The model's path in the archives, without the extension.
    pub path: &'a str,
    /// The layout the files are in.
    pub layout: Layout,
    /// The effect file.
    pub effect: &'a Effect,
}

/// Whether an export walks the model's whole dependency tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dependencies {
    /// Only the files the document needs are read: the model's material file and montage,
    /// and the textures its materials name.
    #[default]
    Direct,
    /// The model's dependency tree is walked as well, and held in the sidecar.
    Tree,
}

/// A file found for the model: how it is shown, and its bytes or why there are none.
pub struct Found {
    /// The file, or the archive and the model's path, as a refusal names it.
    pub shown: String,
    /// The file's bytes, or why there are none.
    pub bytes: Result<Vec<u8>, LookupError>,
}

impl Lookups<'_> {
    /// The key of the model's file.
    fn key(&self) -> Option<ResourceKey> {
        ResourceKey::of_class(ModelFile::CLASS, self.path)
    }

    /// The resources the model's file names, one level, none of them read: empty where the
    /// file is not found or does not read.
    pub fn references(&self) -> Vec<Referenced> {
        let reading = Reading {
            layout: self.layout,
            effect: Some(self.effect),
            objects: None,
        };
        self.key()
            .and_then(|key| self.resolver.references(&key, &reading).ok())
            .unwrap_or_default()
    }

    /// The file `references` names at `edge`, read: `None` where it names none there, or no
    /// route finds it.
    pub fn found(&self, references: &[Referenced], edge: &Edge) -> Option<Found> {
        let referenced = references
            .iter()
            .find(|referenced| &referenced.reference.edge == edge)?;
        let lookup = self.resolver.lookup(&referenced.reference.key);
        let shown = match &lookup.origin {
            Some(TextureOrigin::Loose { file }) => file.clone(),
            Some(
                TextureOrigin::OwnArchive { archive, .. } | TextureOrigin::Indexed { archive, .. },
            ) => format!("{archive}: {}", self.path),
            _ => return None,
        };
        Some(Found {
            shown,
            bytes: lookup.bytes,
        })
    }

    /// The materials of the material file `references` names, where it is found and reads.
    pub fn materials(&self, references: &[Referenced]) -> Option<Materials> {
        let bytes = self.found(references, &Edge::Material)?.bytes.ok()?;
        match Material::read(&bytes, self.layout) {
            Ok(Material::V34(materials)) => Some(materials),
            _ => None,
        }
    }

    /// The `.tex` file of `path`, looked up when the export reaches it.
    pub fn texture(&self, path: &str) -> Lookup {
        texture(self.resolver, path)
    }

    /// The model's dependency tree, marked with what the export of `sidecar` found.
    pub fn tree(&self, sidecar: &Sidecar) -> Option<Node> {
        let reading = Reading {
            layout: self.layout,
            effect: Some(self.effect),
            objects: None,
        };
        let mut tree = self.resolver.tree(&self.key()?, &reading);
        tree.visit_mut(&mut |node| mark(node, sidecar));
        Some(tree)
    }
}

/// The `.tex` file of `path` as `resolver` finds it.
pub fn texture(resolver: &Resolver<'_>, path: &str) -> Lookup {
    match ResourceKey::of_class("rTexture", path) {
        Some(key) => resolver.lookup(&key),
        None => Lookup::from(Err(LookupError::MissingDtiId { class: "rTexture" })),
    }
}

/// `model`, whose files `lookups` finds, as a glTF document named `name` with `applied`'s
/// colours: its material file the one its file names, its textures looked up as the export
/// reaches them, and with [`Dependencies::Tree`] its dependency tree in the sidecar.
///
/// # Errors
///
/// Why the model could not be exported at all.
pub fn export(
    lookups: &Lookups<'_>,
    model: &Model,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
    dependencies: Dependencies,
) -> Result<Exported, ExportError> {
    let options = super::ExportOptions {
        colors: applied.colors,
        edit: applied.edit,
        set: applied.set,
        status: super::MaterialStatus::MaterialOwn,
    };
    export_with_options(lookups, model, &options, container, name, dependencies)
}

/// As [`export`], sharing decoded and PNG-encoded textures across calls via `cache`.
///
/// # Errors
///
/// Why the model could not be exported at all.
pub fn export_cached(
    lookups: &Lookups<'_>,
    model: &Model,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
    dependencies: Dependencies,
    cache: &TextureCache,
) -> Result<Exported, ExportError> {
    let options = super::ExportOptions {
        colors: applied.colors,
        edit: applied.edit,
        set: applied.set,
        status: super::MaterialStatus::MaterialOwn,
    };
    export_with_options_and_cache(
        lookups,
        model,
        &options,
        container,
        name,
        dependencies,
        Some(cache.clone()),
    )
}

/// As [`export_cached`], keeping PNG image buffers reference-counted until written to a sink.
///
/// # Errors
///
/// Why the model could not be exported at all.
pub fn export_cached_shared(
    lookups: &Lookups<'_>,
    model: &Model,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
    dependencies: Dependencies,
    cache: &TextureCache,
) -> Result<super::SharedExported, ExportError> {
    let options = super::ExportOptions {
        colors: applied.colors,
        edit: applied.edit,
        set: applied.set,
        status: super::MaterialStatus::MaterialOwn,
    };
    let references = lookups.references();
    let materials = lookups.materials(&references);
    let texture = |path: &str| lookups.texture(path);
    let source = Source {
        model,
        layout: lookups.layout,
        effect: lookups.effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let mut exported = super::export::export_shared_with_options_and_cache(
        &source,
        &options,
        container,
        name,
        Some(cache.clone()),
    )?;
    if dependencies == Dependencies::Tree {
        exported.sidecar.dependencies = lookups.tree(&exported.sidecar);
    }
    Ok(exported)
}

/// As [`export`], with runtime [`super::ExportOptions`] (including `MaterialStatus`).
pub fn export_with_options(
    lookups: &Lookups<'_>,
    model: &Model,
    options: &super::ExportOptions<'_, '_>,
    container: Container,
    name: &str,
    dependencies: Dependencies,
) -> Result<Exported, ExportError> {
    export_with_options_and_cache(lookups, model, options, container, name, dependencies, None)
}

fn export_with_options_and_cache(
    lookups: &Lookups<'_>,
    model: &Model,
    options: &super::ExportOptions<'_, '_>,
    container: Container,
    name: &str,
    dependencies: Dependencies,
    cache: Option<TextureCache>,
) -> Result<Exported, ExportError> {
    let references = lookups.references();
    let materials = lookups.materials(&references);
    let texture = |path: &str| lookups.texture(path);
    let source = Source {
        model,
        layout: lookups.layout,
        effect: lookups.effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let mut exported =
        super::export::export_with_options_and_cache(&source, options, container, name, cache)?;
    if dependencies == Dependencies::Tree {
        exported.sidecar.dependencies = lookups.tree(&exported.sidecar);
    }
    Ok(exported)
}

/// Exports `model` for in-memory GPU rendering, passing native BCn textures through without PNG
/// encoding and capping selected mip dimensions to `max_texture_side` when given.
///
/// # Errors
///
/// Why the model could not be exported at all.
pub fn export_viewer(
    lookups: &Lookups<'_>,
    model: &Model,
    applied: &Applied<'_, '_>,
    container: Container,
    name: &str,
    max_texture_side: Option<u32>,
) -> Result<ViewerExported, ExportError> {
    let references = lookups.references();
    let materials = lookups.materials(&references);
    let texture = |path: &str| lookups.texture(path);
    let source = Source {
        model,
        layout: lookups.layout,
        effect: lookups.effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    super::export::export_viewer(&source, applied, container, name, max_texture_side)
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
