//! A model as a glTF 2.0 document, with its skeleton as a skin, its materials and their
//! textures as PNG images, and a sidecar ([`Sidecar`]) of what glTF has no place for; and the
//! model built again from the two, byte for byte where neither was edited. A primitive the
//! document has no mesh for is kept from the sidecar where the normal view does not draw it and
//! left out otherwise, each with a note; an attribute the document lacks is refused with the
//! option of Blender's glTF export that writes it.
//!
//! The vertices decode and encode through the effect file's input layouts. A texture is looked
//! up by the path its material names, one at a time as the export reaches it ([`Source`]).
//! [`resolved`] finds a model's material file, montage and textures through the client's
//! routes ([`ddon_client::resolve::Resolver`]), one reference at a time, and walks the model's
//! whole dependency tree only when its caller asks for it.

mod attributes;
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
mod material_ctrl;
mod material_extras;
mod materials;
pub mod resolved;
mod sidecar;
mod surface_maps;
mod textures;

pub use colors::{MaskConstants, color_mask};
pub use detail_normal::detail_normal;
pub use distance::{Distance, distance};
pub use edit_colors::{
    BurnConstants, Edit, EditRead, MakeupConstants, PALETTE_ARCHIVE, PaletteVariants, ReadEdit,
    SkinConstants, albedo_color, burn, detail_albedo, edit_makeup, edit_skin, read_edit,
};
pub use edit_textures::{
    EditMap, EditTextureMap, EditTextureSource, PaletteVariantsMap, PartsDispMap, path_of,
};
pub use import::buffers;
pub use material_ctrl::{BurnCommon, DdMaterialParam, MaterialCtrl, MaterialStatus, StatusPreset};
pub use materials::{Applied, roughness};
pub use sidecar::{
    ColorMap, ElementMap, FORMAT, Gap, Hidden, Kept, MaterialMap, PrimitiveMap, Quantisation,
    Replaced, Sidecar, StoredBytes, TextureLookup, TextureMap, TextureOrigin,
};
pub use textures::TextureCache;

use crate::sink::{File, Part, Sink};
use ddon_client::Layout;
use ddon_client::material::Materials;
use ddon_client::model::Model;
use ddon_client::montage::Montage;
use ddon_client::montage::color::{ItemColor, MaterialColor};
use ddon_client::shader::Effect;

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
    /// the lookup went ([`ddon_client::resolve::Resolver::lookup`]).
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

/// An exported model prepared for in-memory GPU rendering with direct BCn/RGBA8 textures
/// keyed by glTF image URI.
#[derive(Debug)]
pub struct ViewerExported {
    /// The glTF or GLB document bytes.
    pub document: Vec<u8>,
    /// Optional `.bin` buffer for `Container::Gltf`.
    pub buffer: Option<Vec<u8>>,
    /// Direct GPU textures keyed by image URI.
    pub textures: std::collections::BTreeMap<String, crate::texture::GpuTexture>,
    /// Any remaining PNG-encoded images keyed by image URI.
    pub images: Vec<(String, Vec<u8>)>,
    /// Model export sidecar.
    pub sidecar: Sidecar,
}

impl Exported {
    /// The files of the export, named after `name`, put in `sink` in order: the document
    /// (`<name>.gltf` or `<name>.glb` as `container` says), the `.gltf` document's buffer
    /// (`<name>.bin`), each image by its name, and the sidecar (`<name>.ddon.json`).
    ///
    /// # Errors
    ///
    /// The sidecar's serialisation's error, before any file is put; then the first file
    /// `sink` refuses.
    pub fn write_to(
        &self,
        name: &str,
        container: Container,
        sink: &mut (impl Sink + ?Sized),
    ) -> std::io::Result<()> {
        let sidecar = serde_json::to_vec_pretty(&self.sidecar).map_err(|error| {
            std::io::Error::other(format!("the sidecar does not write: {error}"))
        })?;
        let extension = match container {
            Container::Gltf => "gltf",
            Container::Glb => "glb",
        };
        let document = format!("{name}.{extension}");
        let buffer = format!("{name}.bin");
        let sidecar_name = format!("{name}.ddon.json");
        let mut files = vec![File {
            part: Part::Document,
            name: &document,
            bytes: &self.document,
        }];
        if let Some(bytes) = &self.buffer {
            files.push(File {
                part: Part::Buffer,
                name: &buffer,
                bytes,
            });
        }
        files.extend(self.images.iter().map(|(file, bytes)| File {
            part: Part::Image,
            name: file,
            bytes,
        }));
        files.push(File {
            part: Part::Sidecar,
            name: &sidecar_name,
            bytes: &sidecar,
        });
        files.iter().try_for_each(|file| sink.put(file))
    }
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

/// Options for [`export_with_options`] and [`resolved::export_with_options`]: colour sets,
/// character edit, enemy colour set, and runtime material status override.
#[derive(Clone, Copy, Default)]
pub struct ExportOptions<'s, 'a> {
    /// The montage's colour sets, each a variant, and the set the document's own materials
    /// hold.
    pub colors: Option<&'s Colors<'a>>,
    /// The character edit whose constants the materials take before any bake.
    pub edit: Option<&'s Edit<'a>>,
    /// An enemy montage's colour set, written into the materials' constants; empty for none.
    pub set: &'s [MaterialColor],
    /// Runtime `cDDMaterialCtrl` status/detail override applied before baking.
    pub status: MaterialStatus,
}

/// Exports `source` with `options`.
pub fn export_with_options(
    source: &Source<'_>,
    options: &ExportOptions<'_, '_>,
    container: Container,
    name: &str,
) -> Result<Exported, ExportError> {
    export::export_with_options(source, options, container, name)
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
