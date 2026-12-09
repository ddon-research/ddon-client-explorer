//! Effect dependency chains:
//! - `rEffectProvider` (`.epv`) names `rEffectList` (`.efl`) and `rEffect2D` (`.e2d`) files
//!   (`rEffectProvider.h`);
//! - `rEffectList` (`.efl`) names textures (`rTexture`), texture animations (`rEffectAnim`),
//!   models (`rModel`), sub-effects (`rEffectList`), strips (`rEffectStrip`), vibrations
//!   (`rVibration`), sound requests (`rSoundRequest`), and grass winds (`rGrassWind`) across its
//!   parameter buffer records (`rEffectList.h`).

use super::{Edge, Need, Reference, ReferenceError, ResourceKey};
use crate::Layout;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::effect_2d::Effect2D;
use crate::effect_anim::EffectAnim;
use crate::effect_buffer::Path64;
use crate::effect_list::particles::common::ParticlePrimCommon;
use crate::effect_list::{EffectList, Record};
use crate::effect_provider::EffectProvider;
use crate::effect_strip::EffectStrip;
use crate::grass_wind::GrassWind;
use crate::model::ModelFile;
use crate::sound_request::SoundRequest;
use crate::texture::Texture;
use crate::vibration::Vibration;
use std::collections::BTreeMap;

/// The key of class `class` at `path`, refused where the class has no DTI id.
fn class_key(class: &str, path: String) -> Result<ResourceKey, ReferenceError> {
    Ok(ResourceKey::Path {
        type_id: type_id_of_class(class).ok_or_else(|| ReferenceError::UnknownClass {
            class: class.to_owned(),
        })?,
        path,
    })
}

/// Pushes an effect resource reference when `path` is non-empty.
fn push_path(
    references: &mut Vec<Reference>,
    role: &str,
    class: &str,
    path: &Path64,
) -> Result<(), ReferenceError> {
    let text = String::from_utf8_lossy(path.0.as_bytes()).into_owned();
    if text.is_empty() {
        return Ok(());
    }
    references.push(Reference {
        edge: Edge::EffectResource {
            role: role.to_owned(),
        },
        key: class_key(class, text)?,
        need: Need::Required,
    });
    Ok(())
}

/// Pushes the textures and animation named by `EFL_PARTICLE_PRIM_COMMON`.
fn push_prim_common(
    references: &mut Vec<Reference>,
    prim: &ParticlePrimCommon,
) -> Result<(), ReferenceError> {
    for texture in &prim.texture_path.0 {
        push_path(references, "texture", Texture::CLASS, texture)?;
    }
    push_path(references, "anim", EffectAnim::CLASS, &prim.anim_path)
}

/// An effect provider's `rEffectList` and `rEffect2D` references.
pub(super) fn effect_provider(
    bytes: &[u8],
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    let provider = match EffectProvider::read(bytes, layout)? {
        EffectProvider::V20(info) => info,
        EffectProvider::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: EffectProvider::CLASS,
                version,
            });
        }
    };
    let mut references = Vec::new();
    for index in &provider.effect_indices.0 {
        for element in &index.elements.0 {
            for list in &element.effect_lists.0 {
                let path = String::from_utf8_lossy(list.as_bytes()).into_owned();
                if path.is_empty() {
                    continue;
                }
                references.push(Reference {
                    edge: Edge::EffectList,
                    key: class_key(EffectList::CLASS, path)?,
                    need: Need::Required,
                });
            }
            let e2d = String::from_utf8_lossy(element.effect_2d.as_bytes()).into_owned();
            if !e2d.is_empty() {
                references.push(Reference {
                    edge: Edge::Effect2D,
                    key: class_key(Effect2D::CLASS, e2d)?,
                    need: Need::Required,
                });
            }
        }
    }
    Ok(references)
}

/// An effect list's resource path references across its typed parameter buffer records.
pub(super) fn effect_list(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    let list = match EffectList::read(bytes, layout)? {
        EffectList::V20120306(header) => header,
        EffectList::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: EffectList::CLASS,
                version,
            });
        }
    };
    let paths: BTreeMap<u32, &Path64> = list
        .params
        .records
        .iter()
        .filter_map(|placed| match &placed.record {
            Record::Path(path) => Some((placed.offset, path.as_ref())),
            _ => None,
        })
        .collect();
    let mut references = Vec::new();
    for placed in &list.params.records {
        push_record(placed.offset, &placed.record, &paths, &mut references)?;
    }
    Ok(references)
}

/// Pushes references named by a single `rEffectList` parameter record.
fn push_record(
    offset: u32,
    record: &Record,
    paths: &BTreeMap<u32, &Path64>,
    references: &mut Vec<Reference>,
) -> Result<(), ReferenceError> {
    match record {
        Record::Generator(generator) => push_generator(offset, generator, paths, references)?,
        Record::MovePathStrip(strip) => {
            push_path(
                references,
                "strip",
                EffectStrip::CLASS,
                &strip.path_strip_path,
            )?;
        }
        Record::SubEffect(sub) => {
            push_path(references, "effect", EffectList::CLASS, &sub.effect_path)?;
        }
        Record::PatAnim(anim) => {
            push_path(references, "anim", EffectAnim::CLASS, &anim.anim_path)?;
        }
        Record::ParticleBillboard(p) => push_prim_common(references, &p.base)?,
        Record::ParticleBillboardStrip(p) => push_prim_common(references, &p.base.base)?,
        Record::ParticleSizeBillboard(p) => push_prim_common(references, &p.base)?,
        Record::ParticleCustom(p) => push_prim_common(references, &p.base)?,
        Record::ParticleTrail(p) => push_prim_common(references, &p.base)?,
        Record::ParticlePolyline(p) => push_prim_common(references, &p.base)?,
        Record::ParticleTexline(p) => push_prim_common(references, &p.base)?,
        Record::ParticlePolygon(p) => push_prim_common(references, &p.base)?,
        Record::ParticleAdhesion(p) => push_prim_common(references, &p.base.base)?,
        Record::ParticleAxisPolygon(p) => push_prim_common(references, &p.base.base)?,
        Record::ParticlePolygonStrip(p) => push_prim_common(references, &p.base)?,
        Record::ParticleClothPolygon(p) => push_prim_common(references, &p.base)?,
        Record::ParticlePrimModel(p) => push_prim_common(references, &p.base)?,
        Record::ParticleLightShaft(p) => push_prim_common(references, &p.base)?,
        Record::ParticleMassBillboard(p) => {
            push_path(references, "texture", Texture::CLASS, &p.base_map_path)?;
            push_path(references, "anim", EffectAnim::CLASS, &p.anim_path)?;
        }
        Record::ParticleNodeBillboard(p) => {
            push_path(references, "texture", Texture::CLASS, &p.base.base_map_path)?;
            push_path(references, "anim", EffectAnim::CLASS, &p.base.anim_path)?;
        }
        Record::ParticleModel(p) => {
            push_path(references, "model", ModelFile::CLASS, &p.model_path)?;
        }
        Record::ParticleLensFlare(p) => {
            push_path(references, "texture", Texture::CLASS, &p.base_map_path)?;
            push_path(references, "anim", EffectAnim::CLASS, &p.anim_path)?;
        }
        Record::ParticleRadialBlurFilter(p) => {
            push_path(references, "texture", Texture::CLASS, &p.alpha_map_path)?;
        }
        Record::ParticleForce(p) => {
            push_path(references, "wind", GrassWind::CLASS, &p.base.force_path)?;
        }
        _ => {}
    }
    Ok(())
}

/// Pushes strip, vibration, and sound request paths referenced by `EFL_GENERATOR`.
fn push_generator(
    base: u32,
    generator: &crate::effect_list::records::Generator,
    paths: &BTreeMap<u32, &Path64>,
    references: &mut Vec<Reference>,
) -> Result<(), ReferenceError> {
    for (rel, role, class) in [
        (
            generator.word_b8.range_strip_path_offset,
            "strip",
            EffectStrip::CLASS,
        ),
        (
            generator.word_b8.ext_vibration_path_offset,
            "vibration",
            Vibration::CLASS,
        ),
        (
            generator.word_bc.sound_request_path_offset,
            "sound",
            SoundRequest::CLASS,
        ),
    ] {
        if rel != 0
            && let Some(target) = base.checked_add(u32::from(rel))
            && let Some(path) = paths.get(&target)
        {
            push_path(references, role, class, path)?;
        }
    }
    Ok(())
}
