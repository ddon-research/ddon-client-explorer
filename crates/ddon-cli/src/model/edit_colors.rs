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
//! - `FAlbedoMapBlendMaxAlpha` (the makeup), with the blend map's texel `b` read where the
//!   albedo texel is and `C = $Globals.fAlbedoBlendColor`: `albedo = lerp(a.rgb² ·
//!   fAlbedoColor, b.rgb² · C.rgb, b.a · C.w)`, and the alpha written is `max(a.a, b.a)`. Its
//!   detail layer (`tDDMaterialAlbedoMapEx` by `CBDDMaterialParam.fDDMaterialFactor.x`) is not
//!   baked: a material whose factor is not 0 keeps its albedo map.
//!
//! The edit's textures replace the material's own before the bake
//! ([`super::edit_textures`]). The detail normal power is baked into the normal map
//! ([`super::detail_normal`]). An edit constant no bake reads is listed with its value in what
//! the document does not apply: `FAlbedoMapAdd` (the eyes) writes `a.rgb² · fAlbedoColor +
//! b.rgb² · C.rgb · C.w · b.a` with the albedo map's texel `a` read at the view-space normal and
//! the blend map's texel `b` at the primary coordinates, so its `fAlbedoColor` depends on the
//! view.

use super::colors::{baked, byte, unit};
use super::detail_normal;
use super::edit_textures::EditTextureSource;
use super::materials::VIEW_NORMAL_UV;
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
use ddon_client::character_edit::textures::{
    EYEBROW_PALETTE, EditTextures, PaletteSet, TexturePalettes, edit_textures,
};
use ddon_client::character_edit::{CharacterEdit, EditColors, EditParam};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::dti::{self, ResPathId};
use ddon_client::material::{NamedMaterial, TextureRef};
use ddon_client::montage::color::ConstantMember;
use ddon_client::tbl2::{CharacterEditColorDef, CharacterEditTexturePalette};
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
/// The `FAlbedo` choice of the makeup: the albedo map under its blend map, the greater alpha.
const MAKEUP: &str = "FAlbedoMapBlendMaxAlpha";

/// Which palette rows an export writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteVariants {
    /// The rows the edit picks.
    #[default]
    Off,
    /// Those, and each other row of a palette as a `KHR_materials_variants` variant of the
    /// materials whose baked colour it gives ([`super::edit_variants`]).
    EachRow,
}

/// The character edit an export applies: its values, the palettes and the model it colours.
pub struct Edit<'a> {
    pub param: &'a EditParam,
    pub palettes: &'a EditPalettes,
    pub part: EditPart,
    /// The edit's textures; `None` where no texture palette was read.
    pub textures: Option<&'a EditTextureSource<'a>>,
    pub variants: PaletteVariants,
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

/// The constants the makeup's albedo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MakeupConstants {
    /// `$Globals.fAlbedoColor`.
    pub color: [f32; 3],
    /// `$Globals.fAlbedoBlendColor`.
    pub blend_color: [f32; 4],
}

/// The texel `FAlbedoMapBlendMaxAlpha` makes of albedo texel `albedo` and blend map texel
/// `blend` (RGBA, 8 bits each) with `constants`.
pub fn edit_makeup(albedo: [u8; 4], blend: [u8; 4], constants: &MakeupConstants) -> [u8; 4] {
    let weight = unit(blend[3]) * constants.blend_color[3];
    let mut out = [0, 0, 0, albedo[3].max(blend[3])];
    for channel in 0..3 {
        let base = unit(albedo[channel]).powi(2) * constants.color[channel];
        let over = unit(blend[channel]).powi(2) * constants.blend_color[channel];
        out[channel] = byte(base + weight * (over - base));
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
    let written = write(named, id, edit, &edit.param.colors());
    let albedo = named.functions.get("FAlbedo").map_or("", String::as_str);
    let view = named.functions.get("FUVAlbedoMap").map(String::as_str) == Some(VIEW_NORMAL_UV);
    let not_applied: Vec<String> = written
        .iter()
        .filter(|constant| {
            !baked_by(albedo, constant.value.target) && !detail_normal::bakes(named, constant)
        })
        .map(|constant| {
            let target = constant.value.target;
            let why = if view && target == ALBEDO_COLOR {
                format!(
                    "under FAlbedo {albedo} it multiplies tAlbedoMap read at the view-space \
                     normal (FUVAlbedoMap {VIEW_NORMAL_UV}), which depends on the view and \
                     glTF has no texture coordinate for"
                )
            } else {
                format!("no bake reads it under FAlbedo {albedo}")
            };
            format!(
                "{}.{} = {:?} from {}: {why}",
                target.buffer, target.member, constant.value.value, constant.field
            )
        })
        .collect();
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

/// The constants `edit` gives a material with `MATERIAL_INFO.id` `id` for the colour indices
/// `colors`, written over `named`'s own: each whose member the material's buffers hold.
pub(super) fn write(
    named: &mut NamedMaterial,
    id: u16,
    edit: &Edit<'_>,
    colors: &EditColors,
) -> Vec<EditConstant> {
    edit_constants(colors, &edit.param.values, edit.palettes, edit.part, id)
        .into_iter()
        .filter_map(|constant| {
            let target = constant.value.target;
            let key = format!("{}.{}", target.buffer, target.member);
            let slot = named.constants.get_mut(&key)?;
            slot.clone_from(&constant.value.value);
            Some(constant)
        })
        .collect()
}

/// Whether a bake of `albedo` reads the member `target`.
pub(super) fn baked_by(albedo: &str, target: ConstantMember) -> bool {
    match albedo {
        ALBEDO_MAP | COLOR_MASK => target == ALBEDO_COLOR,
        EDIT_SKIN => [ALBEDO_BLEND_COLOR, ALBEDO_BLEND_RATE, ALBEDO_BLEND_RATE2].contains(&target),
        MAKEUP => [ALBEDO_COLOR, ALBEDO_BLEND_COLOR].contains(&target),
        _ => false,
    }
}

/// The name of `part` in the `extras`.
pub(super) const fn part_name(part: EditPart) -> &'static str {
    match part {
        EditPart::Body => "body",
        EditPart::Hair => "hair",
        EditPart::Beard => "beard",
        EditPart::Makeup => "makeup",
    }
}

/// What a bake reads and writes: the material's states, the textures and the images made.
struct Baking<'s, 'a> {
    images: &'s mut Images,
    source: &'s Source<'a>,
    named: &'s NamedMaterial,
}

impl Baking<'_, '_> {
    /// The first four words of constant `name`, `default` for each it does not hold.
    fn words(&self, name: &str, default: f32) -> [f32; 4] {
        let values = self.named.constants.get(name);
        let at = |index: usize| {
            values
                .and_then(|values| values.get(index))
                .copied()
                .unwrap_or(default)
        };
        [at(0), at(1), at(2), at(3)]
    }

    /// The path of the texture in `slot`.
    fn path(&self, slot: &str) -> Result<String, String> {
        match self.named.textures.get(slot) {
            Some(TextureRef::Path(path)) => {
                Ok(String::from_utf8_lossy(path.as_bytes()).into_owned())
            }
            _ => Err(format!("{slot} holds no texture path")),
        }
    }

    /// Refuses `program`'s bake where the blend map is read at another place than the albedo
    /// map.
    fn same_place(&self, program: &str) -> Result<(), String> {
        let uv = |name: &str| self.named.functions.get(name);
        if uv("FUVAlbedoBlendMap") == uv("FUVAlbedoMap") {
            return Ok(());
        }
        Err(format!(
            "{program}: tAlbedoBlendMap is read at {:?}, tAlbedoMap at {:?}, so the blend is not \
             baked",
            uv("FUVAlbedoBlendMap"),
            uv("FUVAlbedoMap")
        ))
    }

    /// `FAlbedoMap`'s image; `None` for a white `fAlbedoColor`.
    fn color(&mut self) -> Result<Option<String>, String> {
        let [r, g, b, _] = self.words("$Globals.fAlbedoColor", 1.0);
        let color = [r, g, b];
        #[expect(
            clippy::float_cmp,
            reason = "white is the one colour the multiply leaves every texel as it is"
        )]
        let white = color == [1.0; 3];
        if white {
            return Ok(None);
        }
        let albedo = self.path("tAlbedoMap")?;
        let stem = albedo.rsplit(['\\', '/']).next().unwrap_or(&albedo);
        let source = self.source;
        self.images
            .made(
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
            .map(Some)
    }

    /// The image of `program`, which makes each texel of the albedo map and the blend map's
    /// texel at its place by `texel`; `key` tells its constants apart, and the image is named
    /// after the albedo map and `suffix`.
    fn blended(
        &mut self,
        program: &str,
        (key, suffix): (&str, &str),
        texel: impl Fn([u8; 4], [u8; 4]) -> [u8; 4],
    ) -> Result<String, String> {
        self.same_place(program)?;
        let albedo = self.path("tAlbedoMap")?;
        let blend = self.path("tAlbedoBlendMap")?;
        let stem = albedo.rsplit(['\\', '/']).next().unwrap_or(&albedo);
        let source = self.source;
        self.images.made(
            &format!("{program} {albedo} {blend} {key}"),
            &format!("{stem}.{suffix}"),
            || {
                let albedo = rgba(source, &albedo)?;
                let blend = rgba(source, &blend)
                    .map_err(|why| format!("tAlbedoBlendMap {blend}: {why}"))?;
                encode_png(&baked(&albedo, &blend, texel))
            },
        )
    }

    /// `FEditSimpleAlbedoMapAlphaMap`'s image.
    fn skin(&mut self) -> Result<String, String> {
        let constants = SkinConstants {
            blend_color: self.words("$Globals.fAlbedoBlendColor", 1.0),
            rate: self.words("CBBurnCommon.fBAlbedoBlendRate", 0.0)[0],
            rate2: self.words("CBBurnCommon.fBAlbedoBlendRate2", 0.0)[0],
        };
        self.blended(
            EDIT_SKIN,
            (&format!("{constants:?}"), "skin"),
            |texel, blend| edit_skin(texel, blend, &constants),
        )
    }

    /// `FAlbedoMapBlendMaxAlpha`'s image; refused where the detail layer's factor is not 0.
    fn makeup(&mut self) -> Result<String, String> {
        let factor = self.words("CBDDMaterialParam.fDDMaterialFactor", 0.0)[0];
        if factor != 0.0 {
            return Err(format!(
                "{MAKEUP}: the detail layer tDDMaterialAlbedoMapEx at \
                 CBDDMaterialParam.fDDMaterialFactor.x {factor} is not baked, so the albedo is \
                 not baked"
            ));
        }
        let [r, g, b, _] = self.words("$Globals.fAlbedoColor", 1.0);
        let constants = MakeupConstants {
            color: [r, g, b],
            blend_color: self.words("$Globals.fAlbedoBlendColor", 1.0),
        };
        self.blended(
            MAKEUP,
            (&format!("{constants:?}"), "makeup"),
            |texel, blend| edit_makeup(texel, blend, &constants),
        )
    }
}

/// The base colour texture baked by its `FAlbedo` program where it is `FAlbedoMap` with an
/// `fAlbedoColor` other than white, `FEditSimpleAlbedoMapAlphaMap` or
/// `FAlbedoMapBlendMaxAlpha`, for a material whose states are `named`; `None` for any other.
/// Why not where its maps do not read, or where the blend map is read at another place than the
/// albedo map.
pub(super) fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
) -> Result<Option<Index<Texture>>, String> {
    let mut baking = Baking {
        images,
        source,
        named,
    };
    let file = match named.functions.get("FAlbedo").map(String::as_str) {
        Some(ALBEDO_MAP) => baking.color()?,
        Some(EDIT_SKIN) => Some(baking.skin()?),
        Some(MAKEUP) => Some(baking.makeup()?),
        _ => None,
    };
    Ok(file.map(|file| images.texture(builder, &file)))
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
/// The texture palettes' class.
const TEXTURE_PALETTE_CLASS: &str = "rCharacterEditTexturePalette";

/// `--edit-part`: the model the edit colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PartArg {
    Body,
    Hair,
    Beard,
    Makeup,
}

/// An edit's textures with the set its makeup and scar palettes are of.
struct ReadTextures {
    textures: EditTextures,
    set: PaletteSet,
}

/// An edit read from its files, which [`Edit`] borrows.
pub(crate) struct ReadEdit {
    param: EditParam,
    palettes: EditPalettes,
    part: EditPart,
    /// `None` for a unit type with no set of palettes.
    textures: Option<ReadTextures>,
    variants: PaletteVariants,
}

impl ReadEdit {
    /// The edit's textures, each found by its resource id through `path`.
    pub(crate) fn textures<'a>(
        &'a self,
        path: &'a dyn Fn(ResPathId) -> Result<String, String>,
    ) -> Option<EditTextureSource<'a>> {
        self.textures.as_ref().map(|read| EditTextureSource {
            textures: &read.textures,
            set: read.set,
            path,
        })
    }

    pub(crate) const fn edit<'a>(
        &'a self,
        textures: Option<&'a EditTextureSource<'a>>,
    ) -> Edit<'a> {
        Edit {
            param: &self.param,
            palettes: &self.palettes,
            part: self.part,
            textures,
            variants: self.variants,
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
    let client = args
        .client_folder(context)
        .unwrap_or_else(|| context.client_from_env.clone());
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
    let read = EditRead {
        shown: &path.display().to_string(),
        palettes: &archive,
        part: args.edit_part.unwrap_or(PartArg::Body),
        variants: if args.palette_variants {
            PaletteVariants::EachRow
        } else {
            PaletteVariants::Off
        },
        layout: args.layout,
    };
    read_edit(&bytes, &read).map(Some)
}

/// The archive in a client's `rom` folder that holds the edit palettes.
pub(crate) fn palette_archive(rom: &Path) -> PathBuf {
    rom.join(PALETTE_ARCHIVE)
}

/// How an edit file is read: its name in refusals, the archive of its palettes, the model it
/// colours, whether each palette row is a variant, and its layout.
pub(crate) struct EditRead<'a> {
    pub(crate) shown: &'a str,
    pub(crate) palettes: &'a Path,
    pub(crate) part: PartArg,
    pub(crate) variants: PaletteVariants,
    pub(crate) layout: Layout,
}

/// The edit file `bytes` with its palettes, as `read` says.
pub(crate) fn read_edit(bytes: &[u8], read: &EditRead<'_>) -> Result<ReadEdit, Failure> {
    let refused = |what: String| Failure::Refused(format!("{}: {what}", read.shown));
    let param = match CharacterEdit::read(bytes, read.layout) {
        Ok(CharacterEdit::V23(param)) => param,
        Ok(CharacterEdit::Unknown { version, .. }) => {
            return Err(refused(format!(
                "character edit version {version} has no layout here"
            )));
        }
        Err(error) => return Err(refused(error.to_string())),
    };
    let archive = read.palettes;
    let set = PaletteSet::of(param.unit_type());
    let (palettes, textures) = palettes(archive, read.layout, set)
        .map_err(|why| Failure::Refused(format!("{}: {why}", archive.display())))?;
    let part = match read.part {
        PartArg::Body => EditPart::Body,
        PartArg::Hair => EditPart::Hair,
        PartArg::Beard => EditPart::Beard,
        PartArg::Makeup => EditPart::Makeup,
    };
    let textures = set.zip(textures).map(|(set, palettes)| ReadTextures {
        textures: edit_textures(&param, &palettes),
        set,
    });
    Ok(ReadEdit {
        param,
        palettes,
        part,
        textures,
        variants: read.variants,
    })
}

/// The three colour palettes of the archive at `path` and, with a `set`, the eyebrow palette
/// and that set's makeup and scar palettes, read through an index of that archive.
fn palettes(
    path: &Path,
    layout: Layout,
    set: Option<PaletteSet>,
) -> Result<(EditPalettes, Option<TexturePalettes>), String> {
    let folder = path.parent().unwrap_or_else(|| Path::new(""));
    let file = PathBuf::from(path.file_name().unwrap_or_default());
    let read_archive =
        |archive: &Path, offset: u64, len: usize| read_range(&folder.join(archive), offset, len);
    let cipher = Cipher::pc().map_err(|error| error.to_string())?;
    let index = ArchiveIndex::build(&[file], &read_archive, &cipher);
    if let Some(unindexed) = index.unindexed().first() {
        return Err(unindexed.why.clone());
    }
    let entry = |name: &str, class: &str| {
        let type_id = dti::type_id_of_class(class).unwrap_or_default();
        let holder = index
            .holders(name, type_id)
            .first()
            .ok_or_else(|| format!("no {class} entry {name}"))?;
        index
            .read_entry(holder, &read_archive, &cipher)
            .map_err(|error| error.to_string())
    };
    let color = |name: &str| {
        CharacterEditColorDef::read(&entry(name, PALETTE_CLASS)?, layout)
            .map_err(|error| format!("{name}: {error}"))
    };
    let [skin, hair, makeup] = PALETTE_ENTRIES;
    let colors = EditPalettes::new(&color(skin)?, &color(hair)?, &color(makeup)?)
        .map_err(|error| error.to_string())?;
    let texture = |name: &str| {
        CharacterEditTexturePalette::read(&entry(name, TEXTURE_PALETTE_CLASS)?, layout)
            .map_err(|error| format!("{name}: {error}"))
    };
    let textures = match set {
        Some(set) => Some(
            TexturePalettes::new(
                &texture(EYEBROW_PALETTE)?,
                &texture(set.makeup_palette())?,
                &texture(set.scar_palette())?,
            )
            .map_err(|error| error.to_string())?,
        ),
        None => None,
    };
    Ok((colors, textures))
}
