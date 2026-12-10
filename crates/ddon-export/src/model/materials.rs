//! A model's materials as glTF materials: the albedo, normal and emission textures, the alpha
//! mode, and the material's fields glTF has no place for in its `extras`.
//!
//! A material's alpha follows its `MATERIAL_INFO`. Its `bsstate` names its blend state by the
//! object's id (`sShader2::remapObjectHandle`): `BLEND` where that state draws the first render
//! target as source alpha over the destination (`SrcAlpha`, `OneMinusSrcAlpha`, `Add`), which is
//! glTF's `BLEND`; any other blend equation (an additive `SrcAlpha`, `One`) has no glTF alpha mode
//! and is listed with its factors in what the document does not apply. Without that blend,
//! where `alphatest` is set, `MASK` at the least alpha its `alphatest_func` passes against
//! `alphatest_ref`; else `OPAQUE`. A handle no object has is refused with a warning. The alpha
//! test, the draw pass, and the blend and depth states with their equation and depth test are in
//! the material's `extras` under `draw`: glTF has no depth state, so a material drawn with the
//! depth test and no depth write keeps that there only. Its `CBMaterial.fTransparency` is the
//! alpha of its base colour factor. Its metalness is 0, and its `tEmissionMap` is its emissive
//! texture.
//!
//! Its specular term is `pow(N.H, fShininess) * fSpecularColor`, masked by the specular map's
//! green channel (`tSpecularMap`): `KHR_materials_specular`'s colour factor is
//! `$Globals.fSpecularColor`, and its texture holds that channel in its alpha. The roughness is
//! the Blinn-Phong exponent `n = fShininess` as a microfacet roughness: `alpha² = 2 / (n + 2)`,
//! and glTF's roughness is `sqrt(alpha)`, so `(2 / (n + 2))^(1/4)`. The material's named states
//! are in its `extras` under `ddon.states`, with what the document does not apply: an albedo
//! blend map read at the view-space normal (`FUVViewNormal`) depends on the view. A base UV
//! offset a character edit gives a material is its base colour texture's
//! `KHR_texture_transform` offset. A material that adds a detail normal map has it baked into
//! its normal texture ([`super::detail_normal`]). An enemy montage's colour set writes its
//! constants over the material's own at the slot each of its records names, before the bakes
//! read them.

use super::colors::{self, Variants};
use super::detail_normal;
use super::edit_colors::{self, Edit, EditExtras};
use super::edit_textures;
use super::edit_variants::{self, RowMaterials, RowSource};
use super::material_ctrl::{self, MaterialCtrl};
use super::sidecar::{MaterialMap, TextureMap};
use super::surface_maps::{self, BlendSupport};
use super::textures::{Images, rgba};
use super::{Colors, ExportOptions, Source};
use crate::gltf_builder::{Builder, extras};
use ddon_client::Text;
use ddon_client::character_edit::colors::ALBEDO_COLOR;
use ddon_client::material::EffectNames;
use ddon_client::material::{MaterialInfo, NamedMaterial, TextureRef};
use ddon_client::montage::color::MaterialColor;
use ddon_client::shader::{
    BlendDesc, BlendEquation, BlendFactor, BlendOp, ComparisonFunc, DepthStencilDesc, Effect,
    Object, ObjectBody, PASS_TYPES,
};
use gltf::json::extensions::material::SpecularColorFactor;
use gltf::json::material::{AlphaCutoff, AlphaMode, EmissiveFactor, StrengthFactor};
use gltf::json::validation::Checked;
use gltf::json::{Index, Material};
use serde::Serialize;

/// A material's fields glTF has no place for, as its `extras`.
#[derive(Serialize)]
struct MaterialExtras<'a> {
    material: Option<usize>,
    dti: Option<u32>,
    textures: &'a [TextureMap],
    /// The alpha test, where `alphatest` is set: the document's alpha mode does not always
    /// hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    alphatest: Option<AlphaTest>,
    /// The draw pass and the blend and depth states the material is drawn with.
    #[serde(skip_serializing_if = "Option::is_none")]
    draw: Option<DrawExtras<'a>>,
    /// The material's states named by the effect file, and what the document does not apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    ddon: Option<DdonExtras<'a>>,
}

/// The named states and what of them the document does not apply.
#[derive(Serialize)]
struct DdonExtras<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    states: Option<&'a NamedMaterial>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    not_applied: &'a [String],
    /// What the character edit wrote into the material.
    #[serde(skip_serializing_if = "Option::is_none")]
    edit: Option<&'a EditExtras>,
    /// Structured `cDDMaterialCtrl` (`CBDDMaterialParam` and `CBBurnCommon`) parameters.
    #[serde(skip_serializing_if = "Option::is_none")]
    material_ctrl: Option<MaterialCtrl>,
}

/// A material's draw pass and the states its handles name.
#[derive(Serialize)]
struct DrawExtras<'a> {
    /// `draw_pass`: an `nDraw::PASS_TYPE`.
    draw_pass: u8,
    /// The pass's name, where `nDraw::PASS_TYPE` names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pass: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    blend: Option<BlendExtras<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depth: Option<DepthExtras<'a>>,
}

/// A blend state: its name and, where it blends the first render target, its equations.
#[derive(Serialize)]
struct BlendExtras<'a> {
    state: Option<&'a Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<BlendEquation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    alpha: Option<BlendEquation>,
    /// `Some(false)` when `wmask[0]` writes none of red, green, or blue.
    #[serde(skip_serializing_if = "Option::is_none")]
    color_write: Option<bool>,
}

/// A depth state: its name, its depth test's function (`None` without the test) and whether it
/// writes depth.
#[derive(Serialize)]
struct DepthExtras<'a> {
    state: Option<&'a Text>,
    test: Option<ComparisonFunc>,
    write: bool,
}

/// The states a material's handles name in the effect file, each refused with why where its
/// handle names no state read field by field.
pub(super) struct DrawStates<'a> {
    draw_pass: u8,
    blend: Result<(&'a Object, &'a BlendDesc), String>,
    depth: Result<(&'a Object, &'a DepthStencilDesc), String>,
}

/// The states `info`'s `bsstate` and `dsstate` name in `effect`.
pub(super) fn draw_states<'a>(effect: &'a Effect, info: &MaterialInfo) -> DrawStates<'a> {
    let blend = state(effect, "bsstate", info.bsstate, |object| object.blend());
    let depth = state(effect, "dsstate", info.dsstate, |object| {
        object.depth_stencil()
    });
    DrawStates {
        draw_pass: info.draw_pass,
        blend,
        depth,
    }
}

/// The state `handle` names, read by `read`; why not where its id is no object's or the object
/// is not a state of the kind read field by field.
fn state<'a, T>(
    effect: &'a Effect,
    field: &str,
    handle: u32,
    read: impl Fn(&'a Object) -> Option<&'a T>,
) -> Result<(&'a Object, &'a T), String> {
    let object = effect
        .object_by_handle(handle)
        .map_err(|why| format!("{field} {handle:#010x}: {why}"))?;
    read(object).map(|desc| (object, desc)).ok_or_else(|| {
        format!(
            "{field} {handle:#010x}: its object {} is no {} state read field by field",
            object
                .name
                .as_ref()
                .map_or_else(String::new, |name| String::from_utf8_lossy(name.as_bytes())
                    .into_owned()),
            if field == "bsstate" { "blend" } else { "depth" },
        )
    })
}

impl<'a> DrawStates<'a> {
    fn extras(&self) -> DrawExtras<'a> {
        DrawExtras {
            draw_pass: self.draw_pass,
            pass: PASS_TYPES.get(usize::from(self.draw_pass)).copied(),
            blend: self.blend.as_ref().ok().map(|(object, desc)| {
                let blends = desc.blends(0);
                let wm = desc.wmask[0];
                let color_write = (!(wm.red || wm.green || wm.blue)).then_some(false);
                BlendExtras {
                    state: object.name.as_ref(),
                    color: blends.then(|| desc.color()),
                    alpha: blends.then(|| desc.alpha()),
                    color_write,
                }
            }),
            depth: self.depth.as_ref().ok().map(|(object, desc)| DepthExtras {
                state: object.name.as_ref(),
                test: desc.depth_enable.then(|| desc.depth_func()),
                write: desc.depth_wmask,
            }),
        }
    }

    /// How the blend state draws the first render target, `None` where the handle names none.
    fn blending(&self) -> Option<Blending> {
        let (_, desc) = self.blend.as_ref().ok()?;
        if !desc.blends(0) {
            return Some(Blending::Opaque);
        }
        let color = desc.color();
        Some(match (color.src, color.dest, color.op) {
            (BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha, BlendOp::Add) => Blending::Over,
            (BlendFactor::One, BlendFactor::Zero, BlendOp::Add) => Blending::Opaque,
            _ => Blending::Other(color),
        })
    }

    /// What of the blend state the document does not apply: an equation glTF has no alpha mode
    /// for.
    pub(super) fn not_applied(&self) -> Option<String> {
        let Some(Blending::Other(color)) = self.blending() else {
            return None;
        };
        let name = self
            .blend
            .as_ref()
            .ok()
            .and_then(|(object, _)| object.name.as_ref())
            .map_or_else(String::new, |name| {
                String::from_utf8_lossy(name.as_bytes()).into_owned()
            });
        Some(format!(
            "blend state {name}: {:?} · source {:?} {:?} · destination has no glTF alpha mode, \
             so the alpha test decides the alpha mode",
            color.src, color.op, color.dest
        ))
    }
}

/// How a blend state draws the first render target.
enum Blending {
    /// It does not blend, or writes the source as it is (`One`, `Zero`, `Add`).
    Opaque,
    /// Source alpha over the destination (`SrcAlpha`, `OneMinusSrcAlpha`, `Add`).
    Over,
    /// Another equation, which no glTF alpha mode draws.
    Other(BlendEquation),
}

/// A material's alpha test: its `nDraw::COMPARISON_FUNC` and its reference value.
#[derive(Serialize)]
struct AlphaTest {
    alphatest_func: u8,
    alphatest_ref: u8,
}

/// The glTF material of a material map: its albedo and normal textures, the rest in `extras`.
pub(super) fn gltf_material(
    builder: &mut Builder,
    map: &MaterialMap,
    info: Option<&MaterialInfo>,
    named: Option<&NamedMaterial>,
    draw: Option<&DrawStates<'_>>,
    edit: Option<&EditExtras>,
    images: &mut Images,
) -> Material {
    let mut material = Material {
        name: Some(map.name.clone()),
        extras: extras(&MaterialExtras {
            material: map.material,
            dti: map.dti,
            textures: &map.textures,
            alphatest: info.filter(|info| info.alphatest).map(|info| AlphaTest {
                alphatest_func: info.alphatest_func,
                alphatest_ref: info.alphatest_ref,
            }),
            draw: draw.map(DrawStates::extras),
            ddon: (named.is_some() || !map.not_applied.is_empty() || edit.is_some()).then_some(
                DdonExtras {
                    states: named,
                    not_applied: &map.not_applied,
                    edit,
                    material_ctrl: named.and_then(MaterialCtrl::from_named),
                },
            ),
        }),
        ..Material::default()
    };
    material.pbr_metallic_roughness.metallic_factor = StrengthFactor(0.0);
    for texture in &map.textures {
        let Some(file) = texture.file.as_deref() else {
            continue;
        };
        match texture.slot.as_str() {
            "tAlbedoMap" if material.pbr_metallic_roughness.base_color_texture.is_none() => {
                let index = images.texture(builder, file);
                material.pbr_metallic_roughness.base_color_texture =
                    Some(gltf::json::texture::Info {
                        index,
                        tex_coord: 0,
                        extensions: None,
                        extras: None,
                    });
            }
            "tNormalMap" if material.normal_texture.is_none() => {
                let index = images.texture(builder, file);
                material.normal_texture = Some(gltf::json::material::NormalTexture {
                    index,
                    scale: 1.0,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                });
            }
            "tEmissionMap" if material.emissive_texture.is_none() => {
                let index = images.texture(builder, file);
                material.emissive_texture = Some(gltf::json::texture::Info {
                    index,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                });
                material.emissive_factor = EmissiveFactor([1.0; 3]);
            }
            _ => {}
        }
    }
    material
}

/// `nDraw::COMPARISON_FUNC`'s `GREATER`: the alpha passes above the reference.
const GREATER: u8 = 4;
/// `nDraw::COMPARISON_FUNC`'s `GREATER_EQUAL`: the alpha passes at the reference and above.
const GREATER_EQUAL: u8 = 6;
/// `nDraw::COMPARISON_FUNC`'s `ALWAYS`: every alpha passes.
const ALWAYS: u8 = 7;

/// `material`'s alpha from its `MATERIAL_INFO`: `BLEND` where its blend state draws source
/// alpha over the destination; else, where `alphatest` is set, `MASK` at the least alpha the
/// test passes in 8 bits (`(alphatest_ref + 1) / 255` for `GREATER`, `alphatest_ref / 255` for
/// `GREATER_EQUAL`), `OPAQUE` for `ALWAYS`; else `OPAQUE`. A test of any other function draws
/// opaque, and the reason is returned for the sidecar, as is a `bsstate` that names no blend
/// state.
pub(super) fn alpha(
    material: &mut Material,
    info: Option<&MaterialInfo>,
    draw: Option<&DrawStates<'_>>,
) -> Option<String> {
    let info = info?;
    let blend_warning = match draw.map(|draw| (draw.blending(), &draw.blend)) {
        Some((Some(Blending::Over), _)) => {
            material.alpha_mode = Checked::Valid(AlphaMode::Blend);
            return None;
        }
        Some((None, Err(why))) => Some(format!("{why}: its blend is not applied")),
        _ => None,
    };
    if !info.alphatest {
        return blend_warning;
    }
    let least = match info.alphatest_func {
        GREATER => u16::from(info.alphatest_ref) + 1,
        GREATER_EQUAL => u16::from(info.alphatest_ref),
        ALWAYS => return blend_warning,
        func => {
            let test = format!(
                "alphatest_func {func} (alphatest_ref {}) has no glTF alpha mode: drawn opaque",
                info.alphatest_ref
            );
            return Some(match blend_warning {
                Some(blend) => format!("{blend}; {test}"),
                None => test,
            });
        }
    };
    material.alpha_mode = Checked::Valid(AlphaMode::Mask);
    material.alpha_cutoff = Some(AlphaCutoff(f32::from(least) / 255.0));
    blend_warning
}

/// `material`'s base colour factor's alpha: the material's `CBMaterial.fTransparency`, which
/// its programs multiply into the alpha they draw.
fn transparency(material: &mut Material, named: &NamedMaterial) {
    if let Some(&[alpha, ..]) = named
        .constants
        .get("CBMaterial.fTransparency")
        .map(Vec::as_slice)
    {
        material.pbr_metallic_roughness.base_color_factor.0[3] = alpha;
    }
}

/// The `FUVAlbedoBlendMap` choice that reads the albedo blend map at the view-space normal.
pub(super) const VIEW_NORMAL_UV: &str = "FUVViewNormal";

/// What of a material's states the document does not apply, each with why.
pub(super) fn not_applied(named: &NamedMaterial) -> Vec<String> {
    let blend = named.textures.contains_key("tAlbedoBlendMap");
    let view = named.functions.get("FUVAlbedoBlendMap").map(String::as_str) == Some(VIEW_NORMAL_UV);
    if blend && view {
        vec![
            "tAlbedoBlendMap with $Globals.fAlbedoBlendColor: read at the view-space normal \
             (FUVViewNormal), so it depends on the view and is not baked"
                .to_owned(),
        ]
    } else {
        Vec::new()
    }
}

/// The textures a material's programs are baked into: its base colour and its normal texture.
#[derive(Default)]
struct Baked {
    base_color: Option<Index<gltf::json::Texture>>,
    normal: Option<Index<gltf::json::Texture>>,
}

impl Baked {
    /// `material` with the baked textures in place of its own.
    fn set(&self, material: &mut Material) {
        if let Some(texture) = self.base_color {
            set_base_color(material, texture);
        }
        if let Some(texture) = self.normal {
            match &mut material.normal_texture {
                Some(normal) => normal.index = texture,
                None => {
                    material.normal_texture = Some(gltf::json::material::NormalTexture {
                        index: texture,
                        scale: 1.0,
                        tex_coord: 0,
                        extensions: None,
                        extras: None,
                    });
                }
            }
        }
    }
}

/// The albedo program and the detail normal map of a material of states `named` baked, each
/// listed with why in `not_applied` where it is not.
fn bake(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    not_applied: &mut Vec<String>,
) -> Baked {
    let mut baked = Baked::default();
    match edit_colors::bake(builder, images, source, named) {
        Ok(texture) => baked.base_color = texture,
        Err(why) => not_applied.push(why),
    }
    match detail_normal::bake(builder, images, source, named) {
        Ok(texture) => baked.normal = texture,
        Err(why) => not_applied.push(why),
    }
    baked
}

/// `material`'s base colour texture `texture`.
pub(super) fn set_base_color(material: &mut Material, texture: Index<gltf::json::Texture>) {
    material.pbr_metallic_roughness.base_color_texture = Some(gltf::json::texture::Info {
        index: texture,
        tex_coord: 0,
        extensions: None,
        extras: None,
    });
}

/// `material`'s base colour texture read at its coordinate plus `offset`, through
/// `KHR_texture_transform`; whether it holds one and the offset moves it. The transform names
/// the texture's own coordinate set, which the document needs as a number.
fn set_uv_offset(material: &mut Material, offset: [f32; 2]) -> bool {
    use gltf::json::extensions::texture::{Info, TextureTransform, TextureTransformOffset};
    let Some(texture) = &mut material.pbr_metallic_roughness.base_color_texture else {
        return false;
    };
    if offset.iter().all(|value| *value == 0.0) {
        return false;
    }
    texture.extensions = Some(Info {
        texture_transform: Some(TextureTransform {
            offset: TextureTransformOffset(offset),
            tex_coord: Some(texture.tex_coord),
            ..TextureTransform::default()
        }),
    });
    true
}

/// `material`'s `KHR_materials_specular` colour factor `color`.
pub(super) fn set_specular_color(material: &mut Material, color: [f32; 3]) {
    let extensions = material.extensions.get_or_insert_with(Default::default);
    let specular = extensions.specular.get_or_insert_with(Default::default);
    specular.specular_color_factor = SpecularColorFactor(color);
}

/// The roughness of Blinn-Phong exponent `shininess`: `(2 / (n + 2))^(1/4)`, 1 for an exponent
/// of 0 or less.
pub fn roughness(shininess: f32) -> f32 {
    if shininess <= 0.0 || !shininess.is_finite() {
        return 1.0;
    }
    (2.0 / (shininess + 2.0)).sqrt().sqrt()
}

/// `material`'s specular and roughness from its named states: the colour factor, the specular
/// map's green channel as the specular texture's alpha, and the roughness of `fShininess`.
pub(super) fn specular(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    named: &NamedMaterial,
    material: &mut Material,
) -> Option<String> {
    if named.functions.get("FSpecular").map(String::as_str) == Some("FSpecularDisable") {
        return None;
    }
    let value = |name: &str| named.constants.get(name);
    if let Some(&[n, ..]) = value("$Globals.fShininess").map(Vec::as_slice) {
        material.pbr_metallic_roughness.roughness_factor = StrengthFactor(roughness(n));
    }
    if let Some(&[r, g, b, ..]) = value("$Globals.fSpecularColor").map(Vec::as_slice) {
        set_specular_color(material, [r, g, b]);
    }
    let Some(TextureRef::Path(path)) = named.textures.get("tSpecularMap") else {
        return None;
    };
    let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
    let stem = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    let made = images.made_rgba(
        &format!("specular {path}"),
        &format!("{stem}.specular"),
        || {
            let map = rgba(source, &path)?;
            Ok(image::RgbaImage::from_fn(
                map.width(),
                map.height(),
                |x, y| image::Rgba([255, 255, 255, map.get_pixel(x, y).0[1]]),
            ))
        },
    );
    let file = match made {
        Ok(file) => file,
        Err(why) => return Some(format!("tSpecularMap {path}: {why}")),
    };
    let texture = images.texture(builder, &file);
    let extensions = material.extensions.get_or_insert_with(Default::default);
    let specular = extensions.specular.get_or_insert_with(Default::default);
    specular.specular_texture = Some(gltf::json::texture::Info {
        index: texture,
        tex_coord: 0,
        extensions: None,
        extras: None,
    });
    None
}

/// `extension` listed in the document's `extensionsUsed`, once.
pub(super) fn uses(root: &mut gltf::json::Root, extension: &str) {
    if !root.extensions_used.iter().any(|used| used == extension) {
        root.extensions_used.push(extension.to_owned());
    }
}

/// What an export applies over the materials' own states: the montage's colour sets, the
/// character edit and an enemy montage's colour set.
#[derive(Clone, Copy, Default)]
pub struct Applied<'s, 'a> {
    /// The montage's colour sets, each a variant, and the set the document's own materials
    /// hold.
    pub colors: Option<&'s Colors<'a>>,
    /// The character edit whose constants the materials take before any bake.
    pub edit: Option<&'s Edit<'a>>,
    /// An enemy montage's colour set, written into the materials' constants; empty for none.
    pub set: &'s [MaterialColor],
}

/// The materials [`build`] made beside the model's own, each list by the slot of the material
/// they are of, to be pushed after the rest.
#[derive(Default)]
pub(super) struct Built {
    /// Each coloured material's other colour sets.
    pub(super) colors: Vec<(usize, Variants)>,
    /// Each edited material's palette rows.
    pub(super) rows: Vec<(usize, Vec<RowMaterials>)>,
}

/// Each of the model's materials as a glTF material pushed in slot order: its textures, alpha,
/// specular and roughness, the character edit's constants written over its own, and its albedo
/// program and colour mask baked; each coloured material's other colour sets and each edited
/// material's palette rows.
pub(super) fn build_with_options(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    options: &ExportOptions<'_, '_>,
    maps: &mut [MaterialMap],
) -> Built {
    let mut ctx = SlotContext {
        builder,
        images,
        source,
        options,
        names: EffectNames::new(source.effect),
        count: source.model.materials.len(),
        built: Built::default(),
    };
    for (slot, material) in maps.iter_mut().enumerate() {
        ctx.build_slot(slot, material);
    }
    uses_specular(&mut ctx.builder.root);
    ctx.built
}

struct SlotContext<'c, 's, 'a> {
    builder: &'c mut Builder,
    images: &'c mut Images,
    source: &'c Source<'a>,
    options: &'c ExportOptions<'s, 'a>,
    names: EffectNames<'a>,
    count: usize,
    built: Built,
}

impl SlotContext<'_, '_, '_> {
    fn build_slot(&mut self, slot: usize, material: &mut MaterialMap) {
        let info = material
            .material
            .and_then(|index| self.source.materials?.materials.get(index));
        let mut named = material
            .material
            .and_then(|index| self.source.materials?.named(index, &self.names).ok());
        let (edited, uv_offset, baked) = if let Some(named) = &mut named {
            self.prepare_named(slot, info, named, material)
        } else {
            (None, None, Baked::default())
        };
        let draw = info.map(|info| draw_states(self.source.effect, info));
        material
            .not_applied
            .extend(draw.as_ref().and_then(DrawStates::not_applied));
        let mut gltf_material = gltf_material(
            self.builder,
            material,
            info,
            named.as_ref(),
            draw.as_ref(),
            edited.as_ref(),
            self.images,
        );
        gltf_material.double_sided = is_double_sided(self.source.effect, info);
        baked.set(&mut gltf_material);
        if uv_offset.is_some_and(|offset| set_uv_offset(&mut gltf_material, offset)) {
            uses(&mut self.builder.root, "KHR_texture_transform");
        }
        material.alpha_warning = alpha(&mut gltf_material, info, draw.as_ref());
        if let Some(named) = &named {
            self.apply_named_maps(
                slot,
                info,
                named,
                draw.as_ref(),
                material,
                &mut gltf_material,
            );
        }
        self.builder.root.push(gltf_material);
    }

    fn prepare_named(
        &mut self,
        slot: usize,
        info: Option<&MaterialInfo>,
        named: &mut NamedMaterial,
        material: &mut MaterialMap,
    ) -> (Option<EditExtras>, Option<[f32; 2]>, Baked) {
        material.not_applied = not_applied(named);
        material
            .not_applied
            .extend(write_set(named, slot, self.options.set));
        let (mut edited, mut uv_offset) = (None, None);
        if let (Some(edit), Some(info)) = (self.options.edit, info) {
            let textures =
                edit_textures::apply(named, material, info.id, edit, self.source, self.images);
            material.not_applied.extend(textures.not_applied);
            uv_offset = textures.uv_offset;
            let (extras, not_applied) = edit_colors::apply(named, info.id, edit);
            material.not_applied.extend(not_applied);
            edited = Some(extras);
        }
        material_ctrl::apply_status(named, self.options.status);
        let baked = bake(
            self.builder,
            self.images,
            self.source,
            named,
            &mut material.not_applied,
        );
        (edited, uv_offset, baked)
    }

    fn apply_named_maps(
        &mut self,
        slot: usize,
        info: Option<&MaterialInfo>,
        named: &NamedMaterial,
        draw: Option<&DrawStates>,
        material: &mut MaterialMap,
        gltf: &mut Material,
    ) {
        let blend_support = match draw.and_then(DrawStates::blending) {
            Some(Blending::Other(_)) => BlendSupport::Other,
            _ => BlendSupport::Representable,
        };
        transparency(gltf, named);
        let spec_warn = specular(self.builder, self.images, self.source, named, gltf);
        material.color_warnings.extend(spec_warn);
        material.not_applied.extend(surface_maps::apply(
            self.builder,
            self.images,
            self.source,
            named,
            blend_support,
            gltf,
        ));
        let colouring = colors::Colouring {
            source: self.source,
            colors: self.options.colors,
            slot,
            material_count: self.count,
        };
        match colors::colour(self.builder, self.images, &colouring, named, gltf) {
            Ok(found) => self.built.colors.push((slot, found)),
            Err(why) => material.color_warnings.push(why),
        }
        let rows = RowSource {
            edit: self.options.edit,
            info,
            named,
            material: gltf,
            map: material,
        };
        match edit_variants::rows(self.builder, self.images, self.source, &rows) {
            Ok(found) => self.built.rows.push((slot, found)),
            Err(why) => material.color_warnings.push(why),
        }
    }
}

fn is_double_sided(effect: &Effect, info: Option<&MaterialInfo>) -> bool {
    let Some(info) = info.filter(|info| info.rsstate != 0) else {
        return false;
    };
    let Ok(object) = effect.object_by_handle(info.rsstate) else {
        return false;
    };
    matches!(&object.body, ObjectBody::Rasterizer(rast) if rast.cull_mode == 0)
}

/// `KHR_materials_specular` listed where a material of `root` holds it.
fn uses_specular(root: &mut gltf::json::Root) {
    if root.materials.iter().any(|material| {
        material
            .extensions
            .as_ref()
            .is_some_and(|e| e.specular.is_some())
    }) {
        uses(root, "KHR_materials_specular");
    }
}

/// `named`, the material at `slot`, with each value `set` gives that slot written over its own
/// from its member's start, for each member its buffers hold; each `fAlbedoColor` that changes
/// and that no bake of the material's `FAlbedo` reads, as what the document does not apply.
fn write_set(named: &mut NamedMaterial, slot: usize, set: &[MaterialColor]) -> Vec<String> {
    let albedo = named.functions.get("FAlbedo").cloned().unwrap_or_default();
    let values = set
        .iter()
        .filter(|color| usize::try_from(color.slot).ok() == Some(slot))
        .flat_map(|color| &color.values);
    let mut not_applied = Vec::new();
    for value in values {
        let key = format!("{}.{}", value.target.buffer, value.target.member);
        let Some(constant) = named.constants.get_mut(&key) else {
            continue;
        };
        let before = constant.clone();
        for (stored, given) in constant.iter_mut().zip(&value.value) {
            *stored = *given;
        }
        if *constant != before
            && value.target == ALBEDO_COLOR
            && !edit_colors::baked_by(&albedo, value.target)
        {
            not_applied.push(format!(
                "{key} = {:?} from the enemy montage's colour set: no bake reads it under \
                 FAlbedo {albedo}",
                value.value
            ));
        }
    }
    not_applied
}
