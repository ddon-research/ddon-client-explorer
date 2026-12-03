//! The `.ddon.json` beside an exported glTF file: what the glTF document has no place for, so
//! that the model file can be built again from the two.
//!
//! It holds the whole model but its vertex and index buffers, whose values the glTF document
//! holds: the header's values, the joints and joint table, the parts, the material names, every
//! primitive's fields and boundaries and the recalculated-normal data (the joints' matrices as
//! stored, where glTF's nodes and inverse bind matrices hold them with their last row exactly
//! 0, 0, 0, 1). Beside them: how the positions scale, each primitive's elements and the glTF
//! attribute each went to, the values glTF cannot hold, the buffer
//! bytes no primitive covers, and each texture a material names with the file it was written to
//! or why it was not.

use ddon_client::Layout;
use ddon_client::model::Model;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The sidecar's `format` value.
pub const FORMAT: &str = "ddon-model-gltf";

/// What the glTF document of a model has no place for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sidecar {
    /// [`FORMAT`].
    pub format: String,
    /// The layout the model was read in.
    pub layout: Layout,
    /// The model, its `vertices` and `indices` left empty.
    pub model: Model,
    /// How the positions the glTF document holds were scaled from the stored values.
    pub quantisation: Quantisation,
    /// Where the positions the glTF document holds reach; `None` for none.
    #[serde(default)]
    pub positions: Option<Extent>,
    /// Each primitive, in the model's order.
    pub primitives: Vec<PrimitiveMap>,
    /// The vertex buffer's bytes no primitive's vertices cover.
    pub vertex_gaps: Vec<Gap>,
    /// The index buffer's bytes no primitive's indices cover.
    pub index_gaps: Vec<Gap>,
    /// Each material, by the model's material names, with the textures its states name.
    pub materials: Vec<MaterialMap>,
    /// The montage's colour sets the document's variants hold, where a montage was given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorMap>,
}

/// The colour sets of the model's montage: the document's variant `color <N>` is set `N`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColorMap {
    /// `color_num`: the sets, each a variant.
    pub sets: u32,
    /// The set the item's colour number picks, the document's own materials; `None` for none.
    pub set: Option<u32>,
    /// The montage's records the model has no material slot for, and other data checks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Where the glTF document's positions reach: their least and greatest coordinates, and the
/// greatest distance of one from the centre of the model's sphere. An import grows the model's
/// box and sphere only where its positions pass these.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extent {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub farthest: f32,
}

impl Extent {
    /// The extent of the finite `positions` about `centre`; `None` for none.
    pub(super) fn of<'p>(
        positions: impl Iterator<Item = &'p [f32; 3]>,
        centre: [f32; 3],
    ) -> Option<Self> {
        let mut extent: Option<Self> = None;
        for position in positions.filter(|position| position.iter().all(|v| v.is_finite())) {
            let distance = position
                .iter()
                .zip(centre)
                .map(|(value, centre)| (value - centre) * (value - centre))
                .sum::<f32>()
                .sqrt();
            let extent = extent.get_or_insert(Self {
                min: *position,
                max: *position,
                farthest: distance,
            });
            for axis in 0..3 {
                extent.min[axis] = extent.min[axis].min(position[axis]);
                extent.max[axis] = extent.max[axis].max(position[axis]);
            }
            extent.farthest = extent.farthest.max(distance);
        }
        extent
    }
}

/// A position stored as a normalised integer is `offset + value * scale`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quantisation {
    pub offset: [f32; 3],
    pub scale: f32,
}

/// A primitive's place in the glTF document and its elements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrimitiveMap {
    /// Its mesh's and node's index in the glTF document; `None` where it was not exported.
    pub mesh: Option<usize>,
    pub node: Option<usize>,
    /// The name of the input layout its handle names.
    pub input_layout: Option<String>,
    /// Each element of that layout and the attribute that holds its values.
    pub elements: Vec<ElementMap>,
    /// The vertices whose bytes the glTF values do not give back (a normal stored shorter than
    /// unit length, a tangent's fourth value), as stored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<Kept>,
    /// What an index of the glTF document adds to give the stored one: `vertex_ofs`.
    pub index_offset: u32,
    /// Why the primitive was not exported, where it was not.
    pub refused: Option<String>,
    /// Why the primitive's mesh has no node, where the normal view does not draw it: its mesh
    /// stays in the document for the import, and no scene draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Hidden>,
    /// The values glTF cannot hold (a float that is not finite, a normal or tangent of no
    /// length), by attribute: each vertex's values as they were before glTF's replaced them.
    pub replaced: BTreeMap<String, Vec<Replaced>>,
}

/// Why the normal view does not draw a primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hidden {
    /// Its `draw_mode` lacks `nDraw::MODE_DEFAULT`: it is drawn only in other passes (a
    /// shadow caster, an outline).
    NotInDefaultPass,
    /// Its `lod` mask lacks the first level of detail.
    LowerLod,
}

/// A vertex's values of an attribute before they were replaced, as `f32` bit patterns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replaced {
    pub vertex: usize,
    pub bits: Vec<u32>,
}

/// A vertex's bytes as the vertex buffer stores them, which its glTF values do not give back.
/// An import takes them where the vertex's glTF values are still the ones they give.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub vertex: usize,
    #[serde(with = "base64_bytes")]
    pub bytes: Vec<u8>,
}

/// An input element and the glTF attribute that holds its values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementMap {
    pub sname: String,
    pub sindex: u8,
    /// Its format's name (`F32`, `S16N`…).
    pub format: String,
    pub count: u8,
    pub start: u8,
    pub offset: u16,
    /// The attribute (`POSITION`, `_OCCLUSION`…), or `None` where its values are another
    /// element's, whose bytes it shares.
    pub attribute: Option<String>,
}

/// Bytes of a buffer at an offset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gap {
    pub offset: usize,
    #[serde(with = "base64_bytes")]
    pub bytes: Vec<u8>,
}

/// A material by the model's name and what the material file gave for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialMap {
    pub name: String,
    /// Its index in the material file, `None` without one or where no material has its name.
    pub material: Option<usize>,
    /// The material's class, by DTI id.
    pub dti: Option<u32>,
    pub textures: Vec<TextureMap>,
    /// Why the material's alpha test has no glTF alpha mode, where it has none: the
    /// document draws the material opaque.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alpha_warning: Option<String>,
    /// What of the material's states the document does not apply, each with why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_applied: Vec<String>,
    /// Why the material's colour mask, specular map or colour sets are not in the document,
    /// where they are not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub color_warnings: Vec<String>,
}

/// A texture a material's state names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureMap {
    /// The effect-file object the state sets (`tAlbedoMap`…).
    pub slot: String,
    /// The texture's path as the material file holds it.
    pub path: String,
    /// The PNG it was written to, beside the glTF file.
    pub file: Option<String>,
    /// Why it was not written, where it was not.
    pub missing: Option<String>,
    /// Where the texture was found, or why it was not, where the lookup said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<TextureOrigin>,
}

/// Where a texture lookup found the `.tex` file a material names, or why it found none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "route", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextureOrigin {
    /// A loose `.tex` file under a texture folder, which wins over every archive.
    Loose {
        /// The file.
        file: String,
    },
    /// An entry of the model's own archive.
    OwnArchive {
        /// The archive, relative to the client's `rom` folder.
        archive: String,
        /// The entry's place in the archive's table.
        record: usize,
    },
    /// An entry the client's archive index found in another archive: the first holder in
    /// sorted archive order.
    Indexed {
        /// The archive, relative to the client's `rom` folder.
        archive: String,
        /// The entry's place in the archive's table.
        record: usize,
        /// The other archives that hold the path with other content.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        differing: Vec<String>,
    },
    /// The path is a render target (`rRenderTargetTexture`), which the game draws at run time:
    /// no file holds its pixels.
    RunTimeOnly {
        /// The first archive that holds the render target's record.
        holder: String,
    },
    /// No route found the texture.
    Absent {
        /// The routes tried, in order.
        tried: Vec<String>,
        /// The classes the client's archives hold the path as, where they hold it as other
        /// than a texture, by name.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        held_as: Vec<String>,
    },
}

/// A texture lookup: where it went, and the `.tex` file's bytes or why there are none.
#[derive(Debug)]
pub struct TextureLookup {
    /// Where the file was found, or why it was not; `None` where the caller does not say.
    pub origin: Option<TextureOrigin>,
    /// The file's bytes, or why there are none.
    pub bytes: Result<Vec<u8>, String>,
}

impl From<Result<Vec<u8>, String>> for TextureLookup {
    /// A lookup that says only what it found.
    fn from(bytes: Result<Vec<u8>, String>) -> Self {
        Self {
            origin: None,
            bytes,
        }
    }
}

/// The SHA-256 of `model`'s JSON, in hexadecimal: the document names it in its `extras`, so
/// that an import refuses a sidecar of another model.
pub(super) fn digest(model: &Model) -> String {
    use sha2::{Digest, Sha256};
    let json = serde_json::to_vec(model).unwrap_or_default();
    base16ct::lower::encode_string(&Sha256::digest(json))
}

/// Bytes as standard base64.
mod base64_bytes {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(super) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}
