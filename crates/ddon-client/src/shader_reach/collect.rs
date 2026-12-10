//! Texture header and material state collection across an [`ArchiveIndex`] for shader
//! package reachability.

use super::ID_BITS;
use crate::Layout;
use crate::container::Cipher;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::index::{ArchiveIndex, ByteSource, Holder, parallel};
use crate::material::{EffectNames, Material, MaterialClass, StateKind, TextureData};
use crate::shader::{Effect, TECHNIQUE};
use crate::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement, States, TextureUsage, texture_crc,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read as _;

/// Material flags relevant to enumerating draw states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct MaterialDrawInfo {
    pub(super) alphatest: bool,
    pub(super) func: u8,
    pub(super) half: bool,
    pub(super) draw_pass: u8,
}

/// Cached header metadata of a client texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TextureFormat {
    pub(super) format: u8,
    pub(super) usage: TextureUsage,
}

/// Summary counts of material files and materials read.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MaterialTally {
    pub(super) files: usize,
    pub(super) unread: usize,
    pub(super) materials: usize,
    pub(super) unnamed: usize,
}

/// Deduplicated material state vector with its technique index and draw flags.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MaterialSet {
    pub(super) technique: usize,
    pub(super) crcs: Vec<u32>,
    pub(super) info: MaterialDrawInfo,
}

#[derive(Default)]
struct MaterialFileResult {
    tally: MaterialTally,
    sets: Vec<MaterialSet>,
}

pub(super) fn collect_textures(
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
) -> (
    usize,
    usize,
    HashMap<String, BTreeMap<usize, TextureFormat>>,
) {
    let Some(tex_type) = type_id_of_class("rTexture") else {
        return (0, 0, HashMap::new());
    };
    let holders: Vec<&Holder> = index
        .entries()
        .filter(|holder| holder.info.type_id == tex_type)
        .collect();
    let parsed: Vec<(usize, String, Option<TextureFormat>)> = parallel(&holders, |holder| {
        let inner = holder
            .info
            .path_text()
            .replace('\\', "/")
            .to_ascii_lowercase();
        let format = read_texture_header(index, holder, source, cipher);
        (holder.archive, inner, format)
    });
    let mut by_inner: HashMap<String, BTreeMap<usize, TextureFormat>> = HashMap::new();
    let mut read_count = 0usize;
    for (archive, inner, format) in parsed {
        if let Some(format) = format {
            read_count += 1;
            by_inner.entry(inner).or_default().insert(archive, format);
        }
    }
    (holders.len(), read_count, by_inner)
}

fn read_texture_header(
    index: &ArchiveIndex,
    holder: &Holder,
    source: &dyn ByteSource,
    cipher: &Cipher,
) -> Option<TextureFormat> {
    let mut reader = index.open_entry(holder, source, cipher).ok()?;
    let mut head = [0u8; 0x10];
    reader.read_exact(&mut head).ok()?;
    let version = u16::from_le_bytes([head[4], head[5]]);
    let format = head[0xd];
    (head[..4] == *b"TEX\0" && (version == 0x209d || version == 0xa09d)).then_some(TextureFormat {
        format,
        usage: if version == 0xa09d {
            TextureUsage::RENDER_TARGET
        } else {
            TextureUsage::DEFAULT
        },
    })
}

pub(super) fn collect_materials(
    effect: &Effect,
    index: &ArchiveIndex,
    source: &dyn ByteSource,
    cipher: &Cipher,
    by_inner: &HashMap<String, BTreeMap<usize, TextureFormat>>,
) -> (MaterialTally, Vec<MaterialSet>) {
    let Some(mrl_type) = type_id_of_class("rMaterial") else {
        return (MaterialTally::default(), Vec::new());
    };
    let names = EffectNames::new(effect);
    let technique_of: BTreeMap<String, usize> = effect
        .objects
        .iter()
        .enumerate()
        .filter_map(|(i, object)| {
            let object = object.as_ref()?;
            (object.kind == TECHNIQUE).then(|| (effect.name_of(i), i))
        })
        .collect();
    let holders: Vec<&Holder> = index
        .entries()
        .filter(|holder| holder.info.type_id == mrl_type)
        .collect();
    let per_file = parallel(&holders, |holder| {
        read_material_file(
            effect,
            &names,
            &technique_of,
            index,
            holder,
            source,
            cipher,
            by_inner,
        )
    });
    let mut total = MaterialTally::default();
    let mut sets: BTreeSet<MaterialSet> = BTreeSet::new();
    for item in per_file {
        total.files += item.tally.files;
        total.unread += item.tally.unread;
        total.materials += item.tally.materials;
        total.unnamed += item.tally.unnamed;
        sets.extend(item.sets);
    }
    (total, sets.into_iter().collect())
}

#[expect(
    clippy::too_many_arguments,
    reason = "material extraction shares read-only lookups across parallel workers"
)]
fn read_material_file(
    effect: &Effect,
    names: &EffectNames<'_>,
    technique_of: &BTreeMap<String, usize>,
    index: &ArchiveIndex,
    holder: &Holder,
    source: &dyn ByteSource,
    cipher: &Cipher,
    by_inner: &HashMap<String, BTreeMap<usize, TextureFormat>>,
) -> MaterialFileResult {
    let mut out = MaterialFileResult {
        tally: MaterialTally {
            files: 1,
            ..MaterialTally::default()
        },
        sets: Vec::new(),
    };
    let Ok(bytes) = index.read_entry(holder, source, cipher) else {
        out.tally.unread = 1;
        return out;
    };
    let Ok(Material::V34(materials)) = Material::read(&bytes, Layout::Pc) else {
        out.tally.unread = 1;
        return out;
    };
    for (m, info) in materials.materials.iter().enumerate() {
        out.tally.materials += 1;
        let MaterialClass::Named(class) = names.class(info.dti) else {
            out.tally.unnamed += 1;
            continue;
        };
        let Some(&technique) = technique_of.get(&class.technique) else {
            out.tally.unnamed += 1;
            continue;
        };
        let mut states = States::defaults(effect);
        for state in materials.states(m).unwrap_or_default() {
            match state.kind {
                StateKind::Function => {
                    let _ = states.set_function(effect, state.handle, state.value);
                }
                StateKind::Texture => {
                    let slot = usize::try_from(state.handle & 0xfff).unwrap_or(usize::MAX);
                    let crc = texture_state_crc(
                        &materials.textures,
                        state.value,
                        holder.archive,
                        by_inner,
                    );
                    let _ = states.set(slot, (state.handle & ID_BITS) | crc);
                }
                _ => {}
            }
        }
        let crcs: Vec<u32> = (0..effect.objects.len())
            .map(|i| states.crc(i).unwrap_or(0))
            .collect();
        out.sets.push(MaterialSet {
            technique,
            crcs,
            info: MaterialDrawInfo {
                alphatest: info.alphatest,
                func: info.alphatest_func,
                half: info.half_lambert,
                draw_pass: info.draw_pass,
            },
        });
    }
    out
}

fn texture_state_crc(
    textures: &[crate::material::TextureInfo],
    value: u32,
    archive: usize,
    by_inner: &HashMap<String, BTreeMap<usize, TextureFormat>>,
) -> u32 {
    let Some(texture) = value
        .checked_sub(1)
        .and_then(|idx| usize::try_from(idx).ok())
        .and_then(|idx| textures.get(idx))
    else {
        return 0;
    };
    let TextureData::Path { path } = &texture.data else {
        return 0;
    };
    let inner = String::from_utf8_lossy(path.as_bytes())
        .replace('\\', "/")
        .to_ascii_lowercase();
    let Some(found) = by_inner.get(&inner) else {
        return 0;
    };
    let format = found
        .get(&archive)
        .copied()
        .or_else(|| found.values().next().copied());
    format.map_or(0, |f| texture_crc(f.format, f.usage))
}

pub(super) fn enumerate_draws(info: MaterialDrawInfo) -> Vec<DrawState> {
    let weights = [0u8, 1, 2, 4, 8];
    let lambert: &[Lambert] = if info.half {
        &[Lambert::Full, Lambert::Half]
    } else {
        &[Lambert::Full]
    };
    let lighting = [
        Lighting::Forward,
        Lighting::Deferred(DeferredLight::SeparateSpecular),
        Lighting::Deferred(DeferredLight::ApproximateSpecular),
        Lighting::Deferred(DeferredLight::Monochrome),
        Lighting::Tangent,
    ];
    let alpha: Vec<AlphaTest> = if info.alphatest {
        vec![AlphaTest::Compare(info.func), AlphaTest::Coverage]
    } else {
        vec![AlphaTest::Off]
    };
    let mut passes = vec![12u32, 15, 17, u32::from(info.draw_pass)];
    passes.sort_unstable();
    passes.dedup();
    let mut out = Vec::new();
    for &w in &weights {
        for &l in lambert {
            for c in [ColorSpace::Linear, ColorSpace::Srgb] {
                for li in lighting {
                    for &a in &alpha {
                        for f in [Fog::Default, Fog::Uber] {
                            for am in [AmbientMask::Off, AmbientMask::On] {
                                for i in [Instancing::Off, Instancing::On] {
                                    for d in [Dissolve::Own, Dissolve::Texture] {
                                        for &p in &passes {
                                            out.push(DrawState {
                                                weights: w,
                                                inputlayout: 0,
                                                placement: Placement::World,
                                                scene_pass: p,
                                                lambert: l,
                                                color: c,
                                                lighting: li,
                                                alpha_test: a,
                                                fog: f,
                                                ambient_mask: am,
                                                instancing: i,
                                                dissolve: d,
                                                encode_targets: 0,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}
