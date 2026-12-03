//! A character edit's colours written into its model's materials, and the albedo programs that
//! read them baked into the base colour.
//!
//! The edit's constants ([`ddon_client::character_edit::colors::edit_constants`]) replace the
//! material's own before any bake, for each member the material's constant buffers hold. The
//! programs work in gamma 2.0: a colour texel is squared when read, and the square root of the
//! result is written, with the albedo texel's alpha. With the albedo texel `a`:
//!
//! - `FAlbedoMap`: `albedo = a.rgb² · fAlbedoColor`.
//! - `FEditSimpleAlbedoMapAlphaMap` (the edited skin), with the albedo blend map's texel `b` read
//!   where the albedo texel is, `C = $Globals.fAlbedoBlendColor`, `r =
//!   CBBurnCommon.fBAlbedoBlendRate` and `r2 = CBBurnCommon.fBAlbedoBlendRate2`:
//!   `albedo = a.rgb² · lerp(1, a.rgb², r) · lerp(1, a.rgb², (1 − a.a) · r2) · lerp(1, b.rgb² ·
//!   C.rgb, b.a · C.w)`. At rest (`C` white, `r` and `r2` 0) the blend map still darkens the
//!   albedo where it is not white.
//!
//! An edit constant no bake reads (`FAlbedoMapAdd`'s, which reads the albedo map at another
//! place than its blend map, the detail normal power) is listed with its value in what the
//! document does not apply, as are the edit's textures (the eyebrow texture and its offset, the
//! makeup and scar textures) and its part display bits.

use super::colors::{baked, byte, unit};
use super::textures::{Images, rgba};
use super::{ExportArgs, Source};
use crate::Failure;
use crate::gltf_builder::Builder;
use crate::texture::encode_png;
use clap::ValueEnum;
use ddon_client::Layout;
use ddon_client::character_edit::colors::{
    ALBEDO_BLEND_COLOR, ALBEDO_BLEND_RATE, ALBEDO_BLEND_RATE2, ALBEDO_COLOR, EditConstant,
    EditPalettes, EditPart, edit_constants,
};
use ddon_client::character_edit::{CharacterEdit, EditParam};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti;
use ddon_client::material::{NamedMaterial, TextureRef};
use ddon_client::tbl2::CharacterEditColorDef;
use ddon_client_fs::{ArchiveIndex, ClientFolder, read_range};
use gltf::json::{Index, Texture};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The `FAlbedo` choice that multiplies the albedo map by `fAlbedoColor`.
const ALBEDO_MAP: &str = "FAlbedoMap";
/// The `FAlbedo` choice of the edited skin.
const EDIT_SKIN: &str = "FEditSimpleAlbedoMapAlphaMap";
/// The `FAlbedo` choice that tints the albedo map by its colour mask, which reads
/// `fAlbedoColor` too.
const COLOR_MASK: &str = "FAlbedoMapAddColorMask";

/// The character edit an export applies: its values, the palettes and the model it colours.
pub struct Edit<'a> {
    pub param: &'a EditParam,
    pub palettes: &'a EditPalettes,
    pub part: EditPart,
}

/// The constants the edited skin's albedo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkinConstants {
    /// `$Globals.fAlbedoBlendColor`.
    pub blend_color: [f32; 4],
    /// `CBBurnCommon.fBAlbedoBlendRate`.
    pub rate: f32,
    /// `CBBurnCommon.fBAlbedoBlendRate2`.
    pub rate2: f32,
}

/// The texel `FAlbedoMap` makes of albedo texel `albedo` with `fAlbedoColor` `color`.
pub fn albedo_color(albedo: [u8; 4], color: [f32; 3]) -> [u8; 4] {
    let mut out = albedo;
    for (channel, factor) in out.iter_mut().zip(color) {
        let texel = unit(*channel);
        *channel = byte(texel * texel * factor);
    }
    out
}

/// The texel `FEditSimpleAlbedoMapAlphaMap` makes of albedo texel `albedo` and blend map texel
/// `blend` (RGBA, 8 bits each) with `constants`.
pub fn edit_skin(albedo: [u8; 4], blend: [u8; 4], constants: &SkinConstants) -> [u8; 4] {
    let alpha = unit(albedo[3]);
    let weight = unit(blend[3]) * constants.blend_color[3];
    let mut out = albedo;
    for channel in 0..3 {
        let a2 = unit(albedo[channel]).powi(2);
        let b2 = unit(blend[channel]).powi(2);
        let value = a2
            * (1.0 + constants.rate * (a2 - 1.0))
            * (1.0 + (1.0 - alpha) * constants.rate2 * (a2 - 1.0))
            * (1.0 + weight * (b2 * constants.blend_color[channel] - 1.0));
        out[channel] = byte(value);
    }
    out
}

/// An edit constant as the material's `extras` give it.
#[derive(Serialize)]
pub(super) struct EditedConstant {
    /// `<buffer>.<member>`.
    constant: String,
    value: Vec<f32>,
    /// The `cEditParam` member it is worked out from.
    field: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    palette: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    row: Option<usize>,
}

/// What an edit gave a material, as its `extras` give it.
#[derive(Serialize)]
pub(super) struct EditExtras {
    /// `body`, `hair`, `beard` or `makeup`.
    part: &'static str,
    /// `MATERIAL_INFO.id`.
    id: u16,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    constants: Vec<EditedConstant>,
}

/// `named` with `edit`'s constants for a material with `MATERIAL_INFO.id` `id` written over
/// its own, for each member its buffers hold; what the material's `extras` record, and what of
/// the edit the document does not apply.
pub(super) fn apply(
    named: &mut NamedMaterial,
    id: u16,
    edit: &Edit<'_>,
) -> (EditExtras, Vec<String>) {
    let param = edit.param;
    let written: Vec<EditConstant> =
        edit_constants(&param.colors(), &param.values, edit.palettes, edit.part, id)
            .into_iter()
            .filter_map(|constant| {
                let target = constant.value.target;
                let key = format!("{}.{}", target.buffer, target.member);
                let slot = named.constants.get_mut(&key)?;
                slot.clone_from(&constant.value.value);
                Some(constant)
            })
            .collect();
    let albedo = named.functions.get("FAlbedo").map_or("", String::as_str);
    let mut not_applied: Vec<String> = written
        .iter()
        .filter(|constant| !baked_by(albedo, constant))
        .map(|constant| {
            let target = constant.value.target;
            format!(
                "{}.{} = {:?} from {}: no bake reads it under FAlbedo {albedo}",
                target.buffer, target.member, constant.value.value, constant.field
            )
        })
        .collect();
    not_applied.extend(textures_not_applied(param, edit.part, id));
    let extras = EditExtras {
        part: part_name(edit.part),
        id,
        constants: written
            .into_iter()
            .map(|constant| EditedConstant {
                constant: format!(
                    "{}.{}",
                    constant.value.target.buffer, constant.value.target.member
                ),
                value: constant.value.value,
                field: constant.field,
                palette: constant.row.map(|row| row.palette.name()),
                row: constant.row.map(|row| row.row),
            })
            .collect(),
    };
    (extras, not_applied)
}

/// Whether a bake of `albedo` reads `constant`.
fn baked_by(albedo: &str, constant: &EditConstant) -> bool {
    let target = constant.value.target;
    match albedo {
        ALBEDO_MAP | COLOR_MASK => target == ALBEDO_COLOR,
        EDIT_SKIN => [ALBEDO_BLEND_COLOR, ALBEDO_BLEND_RATE, ALBEDO_BLEND_RATE2].contains(&target),
        _ => false,
    }
}

/// The edit's textures and part display bits a material of `part` with `MATERIAL_INFO.id` `id`
/// would take, which the document does not apply.
fn textures_not_applied(param: &EditParam, part: EditPart, id: u16) -> Vec<String> {
    let value = |name: &str| param.values.get(name).map_or(0.0, |value| value.value.0);
    let parts = param.colors().parts;
    match (part, id) {
        (EditPart::Body, 6) => vec![
            format!(
                "tAlbedoMap: the eyebrow texture pl000000_eyebrow_{:02}_BM (mEyebrowTexNo {}) \
                 at the UV offset ({}, {}) (-mEyebrowUVOffsetX, mEyebrowUVOffsetY)",
                parts.eyebrow_tex,
                parts.eyebrow_tex,
                -value("mEyebrowUVOffsetX"),
                value("mEyebrowUVOffsetY"),
            ),
            "mPartsDisp: the eyebrow texture bit 0x1000 and the scar bits 0x2000 and 0x4000 \
             (mFlag 4 and 8)"
                .to_owned(),
        ],
        (EditPart::Makeup, 10) => vec![format!(
            "tAlbedoMap and tAlbedoBlendMap: the makeup texture (mMakeup {}) and the scar texture \
             (mScar {})",
            parts.makeup, parts.scar
        )],
        _ => Vec::new(),
    }
}

/// The name of `part` in the `extras`.
const fn part_name(part: EditPart) -> &'static str {
    match part {
        EditPart::Body => "body",
        EditPart::Hair => "hair",
        EditPart::Beard => "beard",
        EditPart::Makeup => "makeup",
    }
}

// The base colour texture baked by its `FAlbedo` program where it is `FAlbedoMap` with an
/// `fAlbedoColor` other than white, or `FEditSimpleAlbedoMapAlphaMap`, for a material whose
/// states are `named`; `None` for any other. Why not where its maps do not read.
pub(super) fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
) -> Result<Option<Index<Texture>>, String> {
    let three = |name: &str, default: f32| {
        let values = named.constants.get(name);
        let at = |index: usize| {
            values
                .and_then(|values| values.get(index))
                .copied()
                .unwrap_or(default)
        };
        [at(0), at(1), at(2), at(3)]
    };
    let path = |slot: &str| match named.textures.get(slot) {
        Some(TextureRef::Path(path)) => Ok(String::from_utf8_lossy(path.as_bytes()).into_owned()),
        _ => Err(format!("{slot} holds no texture path")),
    };
    let file = match named.functions.get("FAlbedo").map(String::as_str) {
        Some(ALBEDO_MAP) => {
            let [r, g, b, _] = three("$Globals.fAlbedoColor", 1.0);
            let color = [r, g, b];
            #[expect(
                clippy::float_cmp,
                reason = "white is the one colour the multiply leaves every texel as it is"
            )]
            let white = color == [1.0; 3];
            if white {
                return Ok(None);
            }
            let albedo = path("tAlbedoMap")?;
            let stem = albedo.rsplit(['\\', '/']).next().unwrap_or(&albedo);
            images.made(
                &format!("albedo color {albedo} {color:?}"),
                &format!("{stem}.albedo"),
                || {
                    let map = rgba(source, &albedo)?;
                    encode_png(&image::RgbaImage::from_fn(
                        map.width(),
                        map.height(),
                        |x, y| image::Rgba(albedo_color(map.get_pixel(x, y).0, color)),
                    ))
                },
            )
        }
        Some(EDIT_SKIN) => {
            let uv = |name: &str| named.functions.get(name);
            if uv("FUVAlbedoBlendMap") != uv("FUVAlbedoMap") {
                return Err(format!(
                    "{EDIT_SKIN}: tAlbedoBlendMap is read at {:?}, tAlbedoMap at {:?}, so the \
                     blend is not baked",
                    uv("FUVAlbedoBlendMap"),
                    uv("FUVAlbedoMap")
                ));
            }
            let constants = SkinConstants {
                blend_color: three("$Globals.fAlbedoBlendColor", 1.0),
                rate: three("CBBurnCommon.fBAlbedoBlendRate", 0.0)[0],
                rate2: three("CBBurnCommon.fBAlbedoBlendRate2", 0.0)[0],
            };
            let albedo = path("tAlbedoMap")?;
            let blend = path("tAlbedoBlendMap")?;
            let stem = albedo.rsplit(['\\', '/']).next().unwrap_or(&albedo);
            images.made(
                &format!("edit skin {albedo} {blend} {constants:?}"),
                &format!("{stem}.skin"),
                || {
                    let albedo = rgba(source, &albedo)?;
                    let blend = rgba(source, &blend)
                        .map_err(|why| format!("tAlbedoBlendMap {blend}: {why}"))?;
                    encode_png(&baked(&albedo, &blend, |texel, blend| {
                        edit_skin(texel, blend, &constants)
                    }))
                },
            )
        }
        _ => return Ok(None),
    }?;
    Ok(Some(images.texture(builder, &file)))
}

/// The archive in a client's `rom` folder that holds the edit palettes.
const PALETTE_ARCHIVE: &str = "character_edit_common.arc";
/// The palettes' entries in it, skin, hair and makeup (`cpCharacterEdit::updateBody`).
const PALETTE_ENTRIES: [&str; 3] = [
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_skin",
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_hair",
    "obj\\pl\\pl000000\\edit\\palette\\common\\color_makeup",
];
/// The palettes' class.
const PALETTE_CLASS: &str = "rCharacterEditColorDef";

/// `--edit-part`: the model the edit colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PartArg {
    Body,
    Hair,
    Beard,
    Makeup,
}

/// An edit read from its files, which [`Edit`] borrows.
pub(super) struct ReadEdit {
    param: EditParam,
    palettes: EditPalettes,
    part: EditPart,
}

impl ReadEdit {
    pub(super) const fn edit(&self) -> Edit<'_> {
        Edit {
            param: &self.param,
            palettes: &self.palettes,
            part: self.part,
        }
    }
}

/// The edit `--edit` names with the palettes of `--palettes` (or the client folder's), `None`
/// without `--edit`.
pub(super) fn read(
    args: &ExportArgs,
    context: &crate::Context,
) -> Result<Option<ReadEdit>, Failure> {
    let Some(path) = &args.edit else {
        return Ok(None);
    };
    let refused = |what: String| Failure::Refused(format!("{}: {what}", path.display()));
    let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
    let param = match CharacterEdit::read(&bytes, args.layout) {
        Ok(CharacterEdit::V23(param)) => param,
        Ok(CharacterEdit::Unknown { version, .. }) => {
            return Err(refused(format!(
                "character edit version {version} has no layout here"
            )));
        }
        Err(error) => return Err(refused(error.to_string())),
    };
    let client = match &args.client {
        Some(named) if !named.as_os_str().is_empty() => {
            ClientFolder::resolve(Some(named.clone().into_os_string()), context.is_dir)
        }
        _ => context.client_from_env.clone(),
    };
    let archive = match (&args.palettes, &client) {
        (Some(path), _) => path.clone(),
        (None, ClientFolder::Available(dirs)) => dirs.rom.join(PALETTE_ARCHIVE),
        (None, ClientFolder::Unavailable(reason)) => {
            return Err(Failure::Refused(format!(
                "no edit palettes: name their archive with --palettes, or a client folder \
                 ({reason})"
            )));
        }
    };
    let palettes = palettes(&archive, args.layout)
        .map_err(|why| Failure::Refused(format!("{}: {why}", archive.display())))?;
    let part = match args.edit_part.unwrap_or(PartArg::Body) {
        PartArg::Body => EditPart::Body,
        PartArg::Hair => EditPart::Hair,
        PartArg::Beard => EditPart::Beard,
        PartArg::Makeup => EditPart::Makeup,
    };
    Ok(Some(ReadEdit {
        param,
        palettes,
        part,
    }))
}

/// The three palettes of the archive at `path`, read through an index of that archive.
fn palettes(path: &Path, layout: Layout) -> Result<EditPalettes, String> {
    let folder = path.parent().unwrap_or_else(|| Path::new(""));
    let file = PathBuf::from(path.file_name().unwrap_or_default());
    let read_archive =
        |archive: &Path, offset: u64, len: usize| read_range(&folder.join(archive), offset, len);
    let cipher = Cipher::pc().map_err(|error| error.to_string())?;
    let index = ArchiveIndex::build(&[file], &read_archive, &cipher);
    if let Some(unindexed) = index.unindexed().first() {
        return Err(unindexed.why.clone());
    }
    let class = dti::type_id_of_class(PALETTE_CLASS).unwrap_or_default();
    let read = |name: &str| {
        let holder = index
            .holders(name, class)
            .first()
            .ok_or_else(|| format!("no {PALETTE_CLASS} entry {name}"))?;
        let data = index
            .read_entry(holder, &read_archive, &cipher)
            .map_err(|error| error.to_string())?;
        CharacterEditColorDef::read(&data, layout).map_err(|error| format!("{name}: {error}"))
    };
    let [skin, hair, makeup] = PALETTE_ENTRIES;
    let (skin, hair, makeup) = (read(skin)?, read(hair)?, read(makeup)?);
    EditPalettes::new(&skin, &hair, &makeup).map_err(|error| error.to_string())
}
