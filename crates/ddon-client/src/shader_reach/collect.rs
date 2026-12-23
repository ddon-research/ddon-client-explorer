//! Texture header and material state collection across an [`ArchiveIndex`] for shader
//! package reachability.

use super::{ID_BITS, MaterialHit};
use crate::Layout;
use crate::container::Cipher;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::index::{ArchiveIndex, ByteSource, Holder, parallel};
use crate::material::{EffectNames, Material, MaterialClass, StateKind, TextureData};
use crate::shader::{Effect, FUNCTION, HANDLE_ID_SHIFT, Pass, TECHNIQUE, TEXTURE, object_id};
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
    let info = crate::texture::header_info(&head)?;
    Some(TextureFormat {
        format: info.format,
        usage: if info.render_target {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct RefOverride {
    pub(super) slot: usize,
    pub(super) ref_fn: usize,
    pub(super) crc: u32,
}

pub(super) struct DrawWrites {
    pub(super) draw: DrawState,
    pub(super) ok: Vec<(usize, u32)>,
    pub(super) not_ok: Vec<(usize, u32)>,
}

pub(super) fn collect_reference_overrides(effect: &Effect) -> Vec<RefOverride> {
    let mut overrides: Vec<RefOverride> = effect
        .reference_functions()
        .into_iter()
        .filter_map(|(target_slot, ref_fn)| {
            let slot_name = effect.object(target_slot)?.name.as_ref()?;
            let ref_name = effect.object(ref_fn)?.name.as_ref()?;
            let slot_id = object_id(slot_name.as_bytes()) << HANDLE_ID_SHIFT;
            let ref_id = object_id(ref_name.as_bytes()) << HANDLE_ID_SHIFT;
            let idx_u32 = u32::try_from(ref_fn).ok()?;
            Some(RefOverride {
                slot: target_slot,
                ref_fn,
                crc: ((slot_id ^ ref_id) & ID_BITS) | idx_u32,
            })
        })
        .collect();
    overrides.sort();
    overrides.dedup();
    overrides
}

pub(super) fn reachable_target_slots(
    effect: &Effect,
    pass: &Pass,
    states: &States,
    targets: &BTreeSet<usize>,
) -> BTreeSet<usize> {
    let mut reached = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<(u32, usize)> = pass
        .stages()
        .into_iter()
        .filter(|&h| h != 0)
        .filter_map(|h| {
            let idx = effect.object_index_by_handle(h).ok()?;
            let idx_u32 = u32::try_from(idx).ok()?;
            Some(((h & ID_BITS) | idx_u32, 0))
        })
        .collect();
    while let Some((handle, depth)) = stack.pop() {
        if depth > 64 {
            continue;
        }
        let idx = usize::try_from(handle & 0xfff).unwrap_or(usize::MAX);
        if !seen.insert(idx) {
            continue;
        }
        if targets.contains(&idx) {
            reached.insert(idx);
        }
        let Some(obj) = effect.object(idx).filter(|o| o.kind == FUNCTION) else {
            continue;
        };
        let Ok(func) = obj.function() else {
            continue;
        };
        for dep in func.depends {
            let d = usize::from(dep);
            if targets.contains(&d) {
                reached.insert(d);
            }
            if effect.object(d).is_some_and(|o| o.kind == FUNCTION)
                && let Ok(crc) = states.crc(d)
            {
                stack.push((crc, depth + 1));
            }
        }
    }
    reached
}

pub(super) fn pass_tex_choices(effect: &Effect, pass: &Pass, states: &States) -> Vec<(usize, u32)> {
    let mut out = BTreeMap::new();
    let mut stack: Vec<(u32, usize)> = pass
        .stages()
        .into_iter()
        .filter(|&h| h != 0)
        .filter_map(|h| {
            let idx = effect.object_index_by_handle(h).ok()?;
            let idx_u32 = u32::try_from(idx).ok()?;
            Some(((h & ID_BITS) | idx_u32, 0))
        })
        .collect();
    while let Some((handle, depth)) = stack.pop() {
        if depth > 64 {
            continue;
        }
        let idx = usize::try_from(handle & 0xfff).unwrap_or(usize::MAX);
        let Some(obj) = effect.object(idx).filter(|o| o.kind == FUNCTION) else {
            continue;
        };
        let Ok(func) = obj.function() else {
            continue;
        };
        for dep in func.depends {
            let d = usize::from(dep);
            let Some(dep_obj) = effect.object(d) else {
                continue;
            };
            if dep_obj.kind == FUNCTION {
                if let Ok(crc) = states.crc(d) {
                    stack.push((crc, depth + 1));
                }
            } else if dep_obj.kind == TEXTURE
                && let Ok(crc) = states.crc(d)
                && crc != 0
            {
                out.insert(d, crc);
            }
        }
    }
    out.into_iter().collect()
}

pub(super) fn non_default_functions(
    effect: &Effect,
    defaults: &States,
    crcs: &[u32],
    applied_refs: &[RefOverride],
) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (slot_index, &crc) in crcs.iter().enumerate() {
        let Ok(default_crc) = defaults.crc(slot_index) else {
            continue;
        };
        if default_crc == 0 || crc == default_crc {
            continue;
        }
        let target_index = usize::try_from(crc & 0xfff).unwrap_or(usize::MAX);
        if target_index < effect.objects.len() {
            out.insert(effect.name_of(slot_index), effect.name_of(target_index));
        }
    }
    for entry in applied_refs {
        if entry.slot < effect.objects.len()
            && entry.ref_fn < effect.objects.len()
            && defaults.crc(entry.slot).ok() != Some(entry.crc)
        {
            out.insert(effect.name_of(entry.slot), effect.name_of(entry.ref_fn));
        }
    }
    out
}

#[expect(
    clippy::too_many_arguments,
    reason = "constructs one deduplicated MaterialHit from reconstructed draw and override states"
)]
pub(super) fn build_material_hit(
    effect: &Effect,
    defaults: &States,
    request_id: u64,
    shader_index: usize,
    layouts: [u32; 4],
    encode_targets: u32,
    set: &MaterialSet,
    pass_idx: usize,
    draw: DrawState,
    applied_refs: &[RefOverride],
    extra_writes: &[(usize, u32)],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
) -> MaterialHit {
    let draw_writes = writes
        .get(&set.info)
        .and_then(|list| list.iter().find(|entry| entry.draw == draw));
    let (function_slots, tex_choices) = effect
        .objects
        .get(set.technique)
        .and_then(Option::as_ref)
        .and_then(|obj| obj.passes().ok())
        .and_then(|passes| passes.get(pass_idx).copied())
        .map_or_else(Default::default, |pass| {
            rebuild_hit_states(
                effect,
                defaults,
                set,
                &pass,
                draw_writes,
                brdf,
                brdf_ok,
                applied_refs,
                extra_writes,
            )
        });
    MaterialHit {
        request_id,
        shader_index,
        technique: effect.name_of(set.technique),
        pass: pass_idx,
        draw,
        layouts,
        encode_targets,
        function_slots,
        tex_choices,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "reconstructs hit state choices from set, draw writes, and applied ReferenceFunction overrides"
)]
fn rebuild_hit_states(
    effect: &Effect,
    defaults: &States,
    set: &MaterialSet,
    pass: &Pass,
    draw_writes: Option<&DrawWrites>,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    applied_refs: &[RefOverride],
    extra_writes: &[(usize, u32)],
) -> (BTreeMap<String, String>, Vec<(usize, u32)>) {
    let mut states = defaults.clone();
    for (i, crc) in set.crcs.iter().enumerate() {
        let _ = states.set(i, *crc);
    }
    if let Some(entry) = draw_writes {
        let allowed = set
            .crcs
            .get(brdf)
            .and_then(|crc| usize::try_from(crc & 0xfff).ok())
            .is_some_and(|idx| brdf_ok.contains(&idx));
        for &(i, c) in if allowed { &entry.ok } else { &entry.not_ok } {
            let _ = states.set(i, c);
        }
    }
    super::extras::apply_extra_writes(&mut states, applied_refs, extra_writes);
    let tex_choices = pass_tex_choices(effect, pass, &states);
    let mut function_slots = non_default_functions(effect, defaults, &set.crcs, applied_refs);
    for &(slot, crc) in extra_writes {
        if let Ok(default_crc) = defaults.crc(slot)
            && default_crc != 0
        {
            let slot_name = effect.name_of(slot);
            if crc == default_crc {
                function_slots.remove(&slot_name);
            } else {
                let target = usize::try_from(crc & 0xfff).unwrap_or(usize::MAX);
                if target < effect.objects.len() {
                    function_slots.insert(slot_name, effect.name_of(target));
                }
            }
        }
    }
    (function_slots, tex_choices)
}

pub(super) struct MissedSource {
    pub(super) set: usize,
    pub(super) pass: usize,
    pub(super) draw: DrawState,
}

pub(super) struct FallbackSuffix {
    pub(super) words: Vec<u32>,
    pub(super) set: usize,
    pub(super) pass: usize,
    pub(super) draw: DrawState,
    pub(super) applied_refs: Vec<RefOverride>,
}

fn pass_ref_combinations(
    reachable: &BTreeSet<usize>,
    by_slot: &BTreeMap<usize, Vec<RefOverride>>,
) -> Vec<Vec<RefOverride>> {
    let groups: Vec<&[RefOverride]> = reachable
        .iter()
        .filter_map(|slot| by_slot.get(slot).map(Vec::as_slice))
        .filter(|slice| !slice.is_empty())
        .collect();
    if groups.is_empty() {
        return Vec::new();
    }
    let mut combos = Vec::new();
    for &group in &groups {
        for &entry in group {
            combos.push(vec![entry]);
        }
    }
    if groups.len() > 1 {
        let total = groups
            .iter()
            .try_fold(1usize, |acc, g| acc.checked_mul(g.len() + 1));
        if total.is_some_and(|n| n <= 64) {
            let mut partials: Vec<Vec<RefOverride>> = vec![Vec::new()];
            for &group in &groups {
                let mut next = Vec::with_capacity(partials.len() * (group.len() + 1));
                for prefix in &partials {
                    next.push(prefix.clone());
                    for &entry in group {
                        let mut extended = prefix.clone();
                        extended.push(entry);
                        next.push(extended);
                    }
                }
                partials = next;
            }
            for combo in partials {
                if combo.len() > 1 {
                    combos.push(combo);
                }
            }
        } else {
            let first_each: Vec<RefOverride> =
                groups.iter().filter_map(|g| g.first().copied()).collect();
            if first_each.len() > 1 {
                combos.push(first_each);
            }
        }
    }
    combos
}

pub(super) fn build_fallback_suffixes(
    effect: &Effect,
    brdf: usize,
    brdf_ok: &BTreeSet<usize>,
    sets: &[MaterialSet],
    writes: &BTreeMap<MaterialDrawInfo, Vec<DrawWrites>>,
    missed_sources: &[MissedSource],
    ref_overrides: &[RefOverride],
) -> Vec<FallbackSuffix> {
    let ref_targets: BTreeSet<usize> = ref_overrides.iter().map(|entry| entry.slot).collect();
    let mut by_slot: BTreeMap<usize, Vec<RefOverride>> = BTreeMap::new();
    for &entry in ref_overrides {
        by_slot.entry(entry.slot).or_default().push(entry);
    }
    let empty = crate::shader_package::key::RequestHead {
        layouts: [0; 4],
        encode_targets: 0,
    };
    let mut out: BTreeMap<Vec<u32>, (MissedSource, Vec<RefOverride>)> = BTreeMap::new();
    for &MissedSource {
        set: set_idx,
        pass: pass_idx,
        draw,
    } in missed_sources
    {
        let set = &sets[set_idx];
        let Some(passes) = effect
            .objects
            .get(set.technique)
            .and_then(Option::as_ref)
            .and_then(|obj| obj.passes().ok())
        else {
            continue;
        };
        let Some(pass) = passes.get(pass_idx) else {
            continue;
        };
        let Some(draw_list) = writes.get(&set.info) else {
            continue;
        };
        let Some(entry) = draw_list.iter().find(|entry| entry.draw == draw) else {
            continue;
        };
        let mut states = States::defaults(effect);
        for (i, crc) in set.crcs.iter().enumerate() {
            let _ = states.set(i, *crc);
        }
        let allowed = set
            .crcs
            .get(brdf)
            .and_then(|crc| usize::try_from(crc & 0xfff).ok())
            .is_some_and(|idx| brdf_ok.contains(&idx));
        for &(i, c) in if allowed { &entry.ok } else { &entry.not_ok } {
            let _ = states.set(i, c);
        }
        let reachable = reachable_target_slots(effect, pass, &states, &ref_targets);
        let combos = pass_ref_combinations(&reachable, &by_slot);
        for combo in combos {
            let mut trial = states.clone();
            for ref_entry in &combo {
                let _ = trial.set(ref_entry.slot, ref_entry.crc);
            }
            let Ok(words) = crate::shader_package::key::request_words(effect, pass, &trial, &empty)
            else {
                continue;
            };
            if let Some(suffix) = words.get(1..) {
                out.entry(suffix.to_vec()).or_insert((
                    MissedSource {
                        set: set_idx,
                        pass: pass_idx,
                        draw,
                    },
                    combo,
                ));
            }
        }
    }
    out.into_iter()
        .map(|(words, (src, applied_refs))| FallbackSuffix {
            words,
            set: src.set,
            pass: src.pass,
            draw: src.draw,
            applied_refs,
        })
        .collect()
}
