//! A character edit's textures written into its model's materials, and the account of them the
//! document and the sidecar hold.
//!
//! The body's material of `MATERIAL_INFO.id` 6 takes the eyebrow texture as its `tAlbedoMap` and
//! the edit's UV offset; the makeup model's material of id 10 takes the makeup texture as its
//! `tAlbedoMap` and the scar texture as its `tAlbedoBlendMap`
//! ([`ddon_client::character_edit::textures`]). A texture replaces the material's own before
//! any bake, so the albedo program reads it with the edit's colours. One the palettes do not
//! hold, or whose resource id no archive entry has, leaves the material's own texture and is
//! listed in what the document does not apply.

use super::Source;
use super::edit_colors::{Edit, part_name};
use super::sidecar::MaterialMap;
use super::textures::{self, Images};
use ddon_client::Text;
use ddon_client::character_edit::colors::EditPart;
use ddon_client::character_edit::textures::{EditTexture, EditTextures, PaletteSet, PartsDisp};
use ddon_client::dti::ResPathId;
use ddon_client::index::ArchiveIndex;
use ddon_client::material::{NamedMaterial, TextureRef};
use serde::{Deserialize, Serialize};

/// The edit's textures an export applies: what the edit picks, and how a texture's resource id
/// becomes the path the export reads it by.
pub struct EditTextureSource<'a> {
    pub textures: &'a EditTextures,
    /// The set the makeup and scar palettes are of.
    pub set: PaletteSet,
    /// The path of the texture a resource id names, or why there is none.
    pub path: &'a dyn Fn(ResPathId) -> Result<String, String>,
}

/// The path of the archive entry whose resource id is `id`, as the client's archive index
/// `index` holds it.
///
/// # Errors
///
/// Without an index, or where no entry has the id.
pub fn path_of(index: Option<&ArchiveIndex>, id: ResPathId) -> Result<String, String> {
    let index = index.ok_or_else(|| {
        format!(
            "resource id 0x{:016x} is looked up in the client's archives: name the client \
             folder with --client",
            id.0
        )
    })?;
    index
        .holders_of_key(id)
        .first()
        .map(|holder| holder.info.path_text())
        .ok_or_else(|| {
            format!(
                "no entry of the client's archives has the resource id 0x{:016x}",
                id.0
            )
        })
}

/// One texture of an edit, as the sidecar gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditTextureMap {
    /// The `cEditParam` member (`mEyebrowTexNo`, `mMakeup`, `mScar`).
    pub field: String,
    /// The member's value, a palette record's `mUID`.
    pub value: i32,
    /// The model, the `MATERIAL_INFO.id` and the slot that take the texture.
    pub target: String,
    /// The record's row in its palette.
    pub row: Option<usize>,
    /// The record's `mPath`, the texture's resource id, in hexadecimal.
    pub id: Option<String>,
    /// The path of the archive entry with that id.
    pub path: Option<String>,
    /// Why there is no texture, where there is none.
    pub missing: Option<String>,
}

/// The body's part display bits an edit sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartsDispMap {
    /// The shown parts' bits of `mPartsDisp`: 0x1000 the eyebrow, 0x2000 the Arisen scar,
    /// 0x4000 the Pawn scar.
    pub bits: u32,
    /// Part 12, shown with an eyebrow texture.
    pub eyebrow: bool,
    /// Part 13, shown with `mFlag & 4`.
    pub arisen_scar: bool,
    /// Part 14, shown with `mFlag & 8`.
    pub pawn_scar: bool,
}

impl From<PartsDisp> for PartsDispMap {
    fn from(parts: PartsDisp) -> Self {
        Self {
            bits: parts.bits(),
            eyebrow: parts.eyebrow,
            arisen_scar: parts.arisen_scar,
            pawn_scar: parts.pawn_scar,
        }
    }
}

/// One palette's rows among the document's variants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaletteVariantsMap {
    /// The palette: `skin`, `hair` or `makeup`.
    pub palette: String,
    /// The variant of the palette's row 0; row `N` is variant `first + N`, named
    /// `<palette> <N>`.
    pub first: u32,
    /// The palette's row count.
    pub rows: u32,
    /// How many of the model's materials take a row's colour.
    pub materials: u32,
}

/// What a character edit gives a model beside its colours, as the document's `extras` and the
/// sidecar give it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditMap {
    /// The model the edit was applied to: `body`, `hair`, `beard` or `makeup`.
    pub part: String,
    /// The set the makeup and scar palettes are of: `pl`, `np` or `np_one`.
    pub palette_set: Option<String>,
    /// The eyebrow, makeup and scar textures.
    pub textures: Vec<EditTextureMap>,
    /// The base UV offset of the body's id 6 material, `(−mEyebrowUVOffsetX, mEyebrowUVOffsetY)`.
    pub uv_offset: Option<[f32; 2]>,
    /// The body's part display bits.
    pub parts_disp: Option<PartsDispMap>,
    /// What the export takes that the client's code was not read for, each with what it rests
    /// on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inferred: Vec<String>,
    /// The palettes whose rows the document's variants hold, where the export wrote them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<PaletteVariantsMap>,
}

/// The slot of each model that takes each texture.
const EYEBROW_TARGET: &str = "body id 6 tAlbedoMap";
const MAKEUP_TARGET: &str = "makeup id 10 tAlbedoMap";
const SCAR_TARGET: &str = "makeup id 10 tAlbedoBlendMap";

/// The account of `edit`'s textures, UV offset and part bits.
pub(super) fn map(edit: &Edit<'_>) -> EditMap {
    let part = part_name(edit.part).to_owned();
    let Some(source) = edit.textures else {
        return EditMap {
            part,
            palette_set: None,
            textures: Vec::new(),
            uv_offset: None,
            parts_disp: None,
            inferred: Vec::new(),
            variants: Vec::new(),
        };
    };
    let texture = |texture: &EditTexture, target: &str| {
        let picked = texture.picked.as_ref();
        let path = picked
            .map_err(ToString::to_string)
            .and_then(|picked| (source.path)(picked.path));
        EditTextureMap {
            field: texture.field.to_owned(),
            value: texture.value,
            target: target.to_owned(),
            row: picked.ok().map(|picked| picked.row),
            id: picked
                .ok()
                .map(|picked| format!("0x{:016x}", picked.path.0)),
            path: path.as_ref().ok().cloned(),
            missing: path.err(),
        }
    };
    let textures = source.textures;
    let set = source.set.name();
    let mut inferred = vec![
        format!(
            "the makeup and scar palettes are the set {set} of the edit's mUnitType {} (pl for \
             a player or a pawn, np for an NPC, np_one for a one-off NPC): the client's choice \
             of the set was not read",
            edit.param.unit_type
        ),
        "a texture field's value picks the palette record of that mUID: the client's lookup \
         (findTexturePalette) was not read; the scar ids run past the palettes' row counts"
            .to_owned(),
    ];
    match edit.part {
        EditPart::Body => inferred.push(
            "the base UV offset is added to the texture coordinate of the id 6 material's base \
             colour texture: the program that reads it was not read"
                .to_owned(),
        ),
        EditPart::Makeup => inferred.extend([
            format!(
                "the makeup model is drawn for every mMakeup (here {}): which value draws none \
                 was not read",
                edit.param.makeup
            ),
            "the makeup's albedo and alpha are what each pixel program that can draw the \
             material computes; which of them draws it is not proven"
                .to_owned(),
        ]),
        EditPart::Hair | EditPart::Beard => {}
    }
    EditMap {
        part,
        palette_set: Some(set.to_owned()),
        textures: vec![
            texture(&textures.eyebrow, EYEBROW_TARGET),
            texture(&textures.makeup, MAKEUP_TARGET),
            texture(&textures.scar, SCAR_TARGET),
        ],
        uv_offset: Some(textures.uv_offset),
        parts_disp: Some(textures.parts_disp.into()),
        inferred,
        variants: Vec::new(),
    }
}

/// What the edit's textures gave a material.
#[derive(Default)]
pub(super) struct Applied {
    /// The material's base UV offset, where the edit sets one.
    pub(super) uv_offset: Option<[f32; 2]>,
    /// The textures the material did not take, each with why.
    pub(super) not_applied: Vec<String>,
}

/// `named`'s textures replaced by `edit`'s for a material of `MATERIAL_INFO.id` `id`, each
/// converted into `map` in its slot's place.
pub(super) fn apply(
    named: &mut NamedMaterial,
    map: &mut MaterialMap,
    id: u16,
    edit: &Edit<'_>,
    source: &Source<'_>,
    images: &mut Images,
) -> Applied {
    let slots: &[(&str, &str)] = match (edit.part, id) {
        (EditPart::Body, 6) => &[("mEyebrowTexNo", "tAlbedoMap")],
        (EditPart::Makeup, 10) => &[("mMakeup", "tAlbedoMap"), ("mScar", "tAlbedoBlendMap")],
        _ => return Applied::default(),
    };
    let Some(textures) = edit.textures else {
        return Applied {
            uv_offset: None,
            not_applied: slots
                .iter()
                .map(|(field, slot)| {
                    format!("{slot}: the texture of {field}: the texture palettes were not read")
                })
                .collect(),
        };
    };
    let mut applied = Applied {
        uv_offset: (edit.part == EditPart::Body).then_some(textures.textures.uv_offset),
        not_applied: Vec::new(),
    };
    for (field, slot) in slots {
        let texture = match *field {
            "mEyebrowTexNo" => &textures.textures.eyebrow,
            "mMakeup" => &textures.textures.makeup,
            _ => &textures.textures.scar,
        };
        let path = texture
            .picked
            .as_ref()
            .map_err(ToString::to_string)
            .and_then(|picked| (textures.path)(picked.path))
            .and_then(|path| {
                if named.textures.contains_key(*slot) {
                    Ok(path)
                } else {
                    Err(format!("the material has no {slot}"))
                }
            });
        match path {
            Ok(path) => {
                textures::replace(map, slot, &path, source, images);
                named.textures.insert(
                    (*slot).to_owned(),
                    TextureRef::Path(Text::from(path.as_str())),
                );
            }
            Err(why) => applied.not_applied.push(format!(
                "{slot}: the texture of {field} {}: {why}",
                texture.value
            )),
        }
    }
    applied
}
