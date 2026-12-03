//! The resources a file names that the game loads with it, each a [`Reference`]: the edge from
//! the file to it and its [`ResourceKey`].
//!
//! - A model (`rModel`) loads the material file (`rMaterial`) at its own path, which names its
//!   materials, and the effect file, whose input layouts its primitives' handles index; the
//!   colour montage (`rDDOModelMontage`) at its own path applies where there is one.
//! - A material file names its textures in its `TEXTURE_INFO` table, each by its class and
//!   path (`rMaterial.h`); a lookup table is data of the file itself, not a reference.
//!
//! Every other class names nothing here.

use crate::core::Resource;
use crate::dti::{ResPathId, class_of, extension_of, type_id_of_class};
use crate::material::{Material, Materials, TextureData};
use crate::model::ModelFile;
use crate::montage::ModelMontage;
use crate::shader::Effect;
use crate::{Error, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The effect file's path under a client's native folder: the input layouts and the shaders.
pub const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";

/// A resource another names: by its class and path in the archives, by the `u64` id a
/// `cResPath` holds, or as a file of the client's native folder outside the archives.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ResourceKey {
    /// A resource of the archives by its class's DTI id and its path, without the extension,
    /// its folders separated by backslashes.
    Path {
        /// The class's DTI id.
        type_id: u32,
        /// The path.
        path: String,
    },
    /// A resource by its `cResPath` id ([`ResPathId`]).
    Id(ResPathId),
    /// A file of the client's native folder, by its path in it with `/` between folders.
    File(String),
}

impl ResourceKey {
    /// The key of the resource of class `class` at `path`; `None` for a class the DTI table
    /// does not name.
    pub fn of_class(class: &str, path: &str) -> Option<Self> {
        Some(Self::Path {
            type_id: type_id_of_class(class)?,
            path: path.to_owned(),
        })
    }

    /// The class's DTI id, where the key names one.
    pub fn type_id(&self) -> Option<u32> {
        match self {
            Self::Path { type_id, .. } => Some(*type_id),
            Self::Id(id) => Some(id.type_id()),
            Self::File(_) => None,
        }
    }
}

impl fmt::Display for ResourceKey {
    /// A path with its class's extension, an id with its class's name, or a file's path.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path { type_id, path } => write!(f, "{path}.{}", extension_of(*type_id)),
            Self::Id(id) => {
                let class = class_of(id.type_id()).map_or_else(
                    || format!("{:08x}", id.type_id()),
                    |class| class.name.to_owned(),
                );
                write!(f, "{class} 0x{:016x}", id.0)
            }
            Self::File(path) => f.write_str(path),
        }
    }
}

/// How a file names a resource it loads.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Edge {
    /// A model's material file, at the model's path.
    Material,
    /// A model's effect file, whose input layouts its primitives' handles index.
    Effect,
    /// A model's colour montage, at the model's path.
    Montage,
    /// A material file's texture: the effect-file objects its materials' states set it as
    /// (`tAlbedoMap`…, joined by `+`), or `table <n>` (1-based) where no state sets it.
    Texture {
        /// The objects, or the texture's place in the table.
        slot: String,
    },
}

impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Material => f.write_str("material"),
            Self::Effect => f.write_str("effect"),
            Self::Montage => f.write_str("montage"),
            Self::Texture { slot } => write!(f, "texture {slot}"),
        }
    }
}

/// Whether a file needs the resource it names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Need {
    /// The file needs it: where no route finds it, it is missing.
    Required,
    /// It applies where there is one: where no route finds it, there is nothing to apply.
    WherePresent,
}

/// A resource a file names: the edge from the file, the resource's key and whether the file
/// needs it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Reference {
    /// How the file names it.
    pub edge: Edge,
    /// The resource.
    pub key: ResourceKey,
    /// Whether the file needs it.
    pub need: Need,
}

/// A file whose references are read: its class's DTI id, its path (without the extension) and
/// its bytes.
#[derive(Clone, Copy, Debug)]
pub struct Named<'a> {
    /// The class's DTI id.
    pub type_id: u32,
    /// The path, as the archives name it.
    pub path: &'a str,
    /// The file's bytes.
    pub bytes: &'a [u8],
}

/// What a reading of references needs beside the file: the layout it is in, and the effect
/// file that names a material state's object.
#[derive(Clone, Copy, Debug)]
pub struct Reading<'a> {
    /// The layout the file is in.
    pub layout: Layout,
    /// The effect file; without it a texture's slot is its place in the table.
    pub effect: Option<&'a Effect>,
}

/// Why a file's references could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReferenceError {
    /// The file did not read.
    #[error(transparent)]
    Read(#[from] Error),
    /// The file is of a version with no layout here.
    #[error("{class} version {version} has no layout here")]
    Version {
        /// The class.
        class: &'static str,
        /// The version.
        version: u32,
    },
}

/// Whether a file of class `type_id` names resources [`references`] reads.
pub fn names_references(type_id: u32) -> bool {
    [ModelFile::CLASS, Material::CLASS]
        .into_iter()
        .any(|class| type_id_of_class(class) == Some(type_id))
}

/// The resources `file` names, sorted by edge and key; none for a class that names none.
pub fn references(
    file: &Named<'_>,
    reading: &Reading<'_>,
) -> Result<Vec<Reference>, ReferenceError> {
    let class = class_of(file.type_id).map(|class| class.name);
    let mut references = match class {
        Some(ModelFile::CLASS) => model(file, reading)?,
        Some(Material::CLASS) => material(file, reading)?,
        _ => Vec::new(),
    };
    references.sort();
    references.dedup();
    Ok(references)
}

/// A model's material and montage at its path, and the effect file.
fn model(file: &Named<'_>, reading: &Reading<'_>) -> Result<Vec<Reference>, ReferenceError> {
    if let ModelFile::Unknown { version, .. } = ModelFile::read(file.bytes, reading.layout)? {
        return Err(ReferenceError::Version {
            class: ModelFile::CLASS,
            version: version.into(),
        });
    }
    let at_path = |class: &str, edge: Edge, need: Need| {
        ResourceKey::of_class(class, file.path).map(|key| Reference { edge, key, need })
    };
    Ok([
        at_path(Material::CLASS, Edge::Material, Need::Required),
        at_path(ModelMontage::CLASS, Edge::Montage, Need::WherePresent),
        Some(Reference {
            edge: Edge::Effect,
            key: ResourceKey::File(EFFECT_FILE.to_owned()),
            need: Need::Required,
        }),
    ]
    .into_iter()
    .flatten()
    .collect())
}

/// A material file's textures, each with the objects its materials' states set it as.
fn material(file: &Named<'_>, reading: &Reading<'_>) -> Result<Vec<Reference>, ReferenceError> {
    let materials = match Material::read(file.bytes, reading.layout)? {
        Material::V34(materials) => materials,
        Material::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: Material::CLASS,
                version,
            });
        }
    };
    let slots = slots(&materials, reading.effect);
    Ok(materials
        .textures
        .iter()
        .enumerate()
        .filter_map(|(place, texture)| {
            let TextureData::Path { path, .. } = &texture.data else {
                return None;
            };
            let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let slot = slots
                .get(&place)
                .map_or_else(|| format!("table {}", place + 1), |names| names.join("+"));
            Some(Reference {
                edge: Edge::Texture { slot },
                key: ResourceKey::Path {
                    type_id: texture.dti,
                    path,
                },
                need: Need::Required,
            })
        })
        .collect())
}

/// The effect-file objects each texture of the table is set as by some material's state,
/// sorted, by the texture's place; an object the effect file does not name is `object <n>`.
fn slots(materials: &Materials, effect: Option<&Effect>) -> BTreeMap<usize, Vec<String>> {
    let mut slots: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for index in 0..materials.materials.len() {
        for state in materials.states(index).unwrap_or_default() {
            let Some(texture) = state.texture() else {
                continue;
            };
            let name = effect
                .and_then(|effect| effect.objects.get(state.object()))
                .and_then(Option::as_ref)
                .and_then(|object| object.name.as_ref())
                .map_or_else(
                    || format!("object {}", state.object()),
                    |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
                );
            slots.entry(texture).or_default().push(name);
        }
    }
    for names in slots.values_mut() {
        names.sort();
        names.dedup();
    }
    slots
}
