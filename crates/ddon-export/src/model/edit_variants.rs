//! A character edit's palette rows as the document's variants.
//!
//! With [`PaletteVariants::EachRow`], a material that takes a colour of a palette
//! ([`ddon_client::character_edit::colors`]) into a constant its bake reads gets one material
//! per row of that palette: the document's own with the base colour texture baked from that
//! row, named `<material> <palette> <row>`. The row whose constants are the material's own is
//! the document's own material. Every colour field that indexes the palette moves to the row
//! together, and the fields of the other palettes stay where the edit has them.
//!
//! Each palette a material takes is a run of variants at the root, one per row, named
//! `<palette> <row>`, after the montage's colour sets; each primitive of such a material maps
//! each of those variants to the row's material. A material that takes no baked colour of a
//! palette has no mapping for its variants, so it keeps its own material under them.

use super::Source;
use super::edit_colors::{self, Edit, PaletteVariants};
use super::edit_textures::PaletteVariantsMap;
use super::error::ModelTextureError;
use super::sidecar::MaterialMap;
use super::textures::Images;
use super::{colors, materials};
use crate::gltf_builder::Builder;
use ddon_client::character_edit::colors::Palette;
use ddon_client::material::{MaterialInfo, NamedMaterial};
use gltf::json::extensions::mesh::Mapping;
use gltf::json::{Index, Material, Texture};
use std::sync::Arc;

/// A material's rows of one palette.
pub(super) struct RowMaterials {
    palette: Palette,
    /// Each row's material, `None` for the document's own.
    rows: Vec<Option<Material>>,
}

/// What a material's palette rows are made of.
pub(super) struct RowSource<'s, 'a> {
    /// The edit; `None` where the export applies none.
    pub(super) edit: Option<&'s Edit<'a>>,
    /// The material's `MATERIAL_INFO`; `None` for a material the material file does not hold.
    pub(super) info: Option<&'s MaterialInfo>,
    /// The material's states with the edit's textures and constants.
    pub(super) named: &'s NamedMaterial,
    /// The document's material.
    pub(super) material: &'s Material,
    /// The material's textures as converted.
    pub(super) map: &'s MaterialMap,
}

/// The document's material with base colour texture `texture`, read as its own is; without
/// one, with the material's albedo map as `map` has it converted.
fn with_base(
    builder: &mut Builder,
    images: &mut Images,
    material: &RowSource<'_, '_>,
    texture: Option<Index<Texture>>,
) -> Material {
    let albedo = |builder: &mut Builder, images: &mut Images| {
        let maps = material.map.textures.iter();
        let file = maps
            .filter(|texture| texture.slot == "tAlbedoMap")
            .find_map(|texture| texture.file.as_deref())?;
        Some(images.texture(builder, file))
    };
    let mut copy = material.material.clone();
    let base = &mut copy.pbr_metallic_roughness.base_color_texture;
    match (texture.or_else(|| albedo(builder, images)), base.as_mut()) {
        (Some(texture), Some(info)) => info.index = texture,
        (Some(texture), None) => materials::set_base_color(&mut copy, texture),
        (None, _) => *base = None,
    }
    copy
}

/// The materials of each palette row for the material of `material`, by palette; none where
/// the edit writes no variants or the material takes no colour a bake reads. Why not where a
/// row does not bake.
pub(super) fn rows(
    builder: &mut Builder,
    images: &mut Images,
    source: &Source<'_>,
    material: &RowSource<'_, '_>,
) -> Result<Vec<RowMaterials>, ModelTextureError> {
    let (Some(edit), Some(info)) = (material.edit, material.info) else {
        return Ok(Vec::new());
    };
    let (id, named) = (info.id, material.named);
    if edit.variants == PaletteVariants::Off {
        return Ok(Vec::new());
    }
    let albedo = named.functions.get("FAlbedo").map_or("", String::as_str);
    let own = edit.param.colors();
    let mut out = Vec::new();
    for palette in Palette::ALL {
        let mut rows = Vec::new();
        for row in 0..edit.palettes.rows(palette).len() {
            let Ok(index) = i32::try_from(row) else {
                break;
            };
            let mut states = named.clone();
            let written = edit_colors::write(&mut states, id, edit, &own.with_row(palette, index));
            let read = written.iter().any(|constant| {
                constant.row.is_some_and(|from| from.palette == palette)
                    && edit_colors::baked_by(albedo, constant.value.target)
            });
            if !read {
                break;
            }
            if states.constants == named.constants {
                rows.push(None);
                continue;
            }
            let texture =
                edit_colors::bake(builder, images, source, &states).map_err(|source| {
                    ModelTextureError::PaletteRow {
                        palette: palette.name(),
                        row,
                        source: Arc::new(source),
                    }
                })?;
            let mut copy = with_base(builder, images, material, texture);
            copy.name = copy
                .name
                .map(|name| format!("{name} {} {row}", palette.name()));
            rows.push(Some(copy));
        }
        if !rows.is_empty() {
            out.push(RowMaterials { palette, rows });
        }
    }
    Ok(out)
}

/// The palette rows `found` holds by material slot as the document's variants: each palette
/// with a material named `<palette> <row>` at the root, each row's material pushed after the
/// others, and each primitive of such a material mapped to them. The sidecar's account, one
/// entry per palette.
pub(super) fn variants(
    builder: &mut Builder,
    found: Vec<(usize, Vec<RowMaterials>)>,
) -> Vec<PaletteVariantsMap> {
    let mut account: Vec<(Palette, PaletteVariantsMap)> = Vec::new();
    for palette in Palette::ALL {
        let of_palette = || {
            found
                .iter()
                .flat_map(|(_, materials)| materials)
                .filter(|rows| rows.palette == palette)
        };
        let Some(rows) = of_palette().map(|rows| rows.rows.len()).max() else {
            continue;
        };
        let name = palette.name();
        let first = colors::add_variants(builder, (0..rows).map(|row| format!("{name} {row}")));
        account.push((
            palette,
            PaletteVariantsMap {
                palette: name.to_owned(),
                first,
                rows: u32::try_from(rows).unwrap_or(u32::MAX),
                materials: u32::try_from(of_palette().count()).unwrap_or(u32::MAX),
            },
        ));
    }
    for (slot, materials) in found {
        let mut mappings = Vec::new();
        for RowMaterials { palette, rows } in materials {
            let Some((_, map)) = account.iter().find(|(held, _)| *held == palette) else {
                continue;
            };
            for (variant, material) in (map.first..).zip(rows) {
                let index = match material {
                    None => slot,
                    Some(material) => builder.root.push(material).value(),
                };
                mappings.push(Mapping {
                    material: u32::try_from(index).unwrap_or(u32::MAX),
                    variants: vec![variant],
                });
            }
        }
        if !mappings.is_empty() {
            colors::map_primitives(builder, slot, &mappings);
        }
    }
    account.into_iter().map(|(_, map)| map).collect()
}
