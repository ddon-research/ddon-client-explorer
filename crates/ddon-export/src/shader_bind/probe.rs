//! Fast pre-indexed `.spkg` [`DrawState`] + [`DrawExtras`] prober.
//!
//! Hoists technique lookup, object-id indexing, material base states, input-layout prefixes, and
//! pass-suffix `request_words` computation out of the `(encode_targets, inputlayout)` inner loop,
//! and only decodes/translates SM3 programs after a matching shader hash is located.

use super::{
    ResolveSpkgError, ResolvedSpkgBinding, SpkgPassKind, SpkgTextureFormat, TechniqueSelector,
    find_technique, resolve_program_pair_with_mode, text_of,
};
use ddon_client::material::{NamedMaterial, StateKind, TextureRef};
use ddon_client::shader::{Effect, HANDLE_ID_SHIFT, ObjectHandle, Pass, PassType, object_id};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, BRIDGE_LAYOUT, BruteForceLight, ColorSpace, CoverageMode,
    DeferredLight, DeferredSampling, Dissolve, DrawExtras, DrawState, Fog, FrontFaceNormal,
    Instancing, Lambert, LightMask, Lighting, MorphMode, NONSKIN_MORPH_LAYOUT, PASS_TRANSPARENT,
    Placement, RequestHead, States, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{Package, Shader as PackageShader, ShaderPackage};
use std::collections::{BTreeMap, HashMap};

const ENCODE_TARGETS_ORDER: [u32; 4] = [0x6, 0x0, 0x5, 0x7];
const DISSOLVE_ORDER: [Dissolve; 2] = [Dissolve::Texture, Dissolve::Own];
/// DX9 decode mode for 24-bit depth render-target textures (`PC_DECODE_MODES` `(15, 0x0a)`).
const DEPTH24_CRC: u32 = 0x0a;
const SOLID_LIGHT_MASKS: [LightMask; 3] =
    [LightMask::Enable, LightMask::RtSolid0, LightMask::RtSolid1];
const TRANSPARENT_LIGHT_MASKS: [LightMask; 6] = [
    LightMask::Enable,
    LightMask::ShadowMultiRt0,
    LightMask::ShadowMultiRt1,
    LightMask::ShadowMultiRt01,
    LightMask::RtTransparent0,
    LightMask::RtTransparent1,
];
const DEFERRED_SAMPLINGS: [DeferredSampling; 3] = [
    DeferredSampling::DiscontinuityFiltering,
    DeferredSampling::DiscontinuityFilteringLayer1,
    DeferredSampling::ComformanceFiltering,
];
const EMPTY_HEAD: RequestHead = RequestHead {
    layouts: [0; 4],
    encode_targets: 0,
};

/// Optional hints extracted from caller metadata (such as glTF material flags).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ProbeHints {
    pub(super) prefer_two_sided: bool,
}

#[derive(Clone, Copy, Debug)]
struct ExtraAttempt {
    placement: Placement,
    extras: DrawExtras,
    depth_crc: Option<u32>,
    pass_override: Option<usize>,
    forward_only: bool,
}

struct MatchHit<'p> {
    id: u64,
    shader: &'p PackageShader,
    draw_state: DrawState,
    extras: DrawExtras,
    depth_crc: Option<u32>,
    pass_idx: usize,
}

struct IndexedEffect {
    by_id: HashMap<u32, (usize, u32)>,
    brdf_slot: Option<usize>,
    fmorph_slot: Option<usize>,
    depth_slot: Option<(usize, u32)>,
    light_mask_slot: Option<(usize, u32)>,
    dsf_slot: Option<(usize, u32)>,
}

impl IndexedEffect {
    fn build(effect: &Effect) -> Self {
        let mut by_id = HashMap::with_capacity(effect.objects.len());
        for (idx, obj) in effect.objects.iter().enumerate() {
            if let Some(name) = obj.as_ref().and_then(|o| o.name.as_ref()) {
                let id = object_id(name.as_bytes());
                let handle = id << HANDLE_ID_SHIFT;
                by_id.entry(id).or_insert((idx, handle));
            }
        }
        let slot_of = |name: &str| {
            let id = object_id(name.as_bytes());
            by_id.get(&id).copied()
        };
        Self {
            brdf_slot: slot_of("FBRDF").map(|(i, _)| i),
            fmorph_slot: slot_of("FMorph").map(|(i, _)| i),
            depth_slot: slot_of("tDepthMap"),
            light_mask_slot: slot_of("tLightMaskMap"),
            dsf_slot: slot_of("tDSFBuffer"),
            by_id,
        }
    }

    fn resolve(&self, name: &str) -> Option<(usize, u32)> {
        self.by_id.get(&object_id(name.as_bytes())).copied()
    }

    fn set_function(&self, states: &mut States, slot: &str, function: &str) -> bool {
        let (Some((at, slot_h)), Some((idx, fn_h))) = (self.resolve(slot), self.resolve(function))
        else {
            return false;
        };
        let Ok(idx_u32) = u32::try_from(idx) else {
            return false;
        };
        states
            .set(at, ObjectHandle(slot_h ^ fn_h).with_index(idx_u32).raw())
            .is_ok()
    }

    fn apply_draw(
        &self,
        effect: &Effect,
        states: &mut States,
        ds: &DrawState,
        extras: DrawExtras,
        depth_crc: Option<u32>,
    ) -> bool {
        for choice in ds.choices_with_extras(extras) {
            if choice.slot == "FMorph" && self.fmorph_slot.is_none() {
                continue;
            }
            if !self.set_function(states, choice.slot, choice.function) {
                return false;
            }
        }
        let deferred_list = ds.deferred_choices_with_extras(extras);
        let deferred = !deferred_list.is_empty() && {
            let Some(brdf) = self.brdf_slot else {
                return false;
            };
            let Ok(crc) = states.crc(brdf) else {
                return false;
            };
            let name = effect.name_of(ObjectHandle(crc).index_usize());
            name == "FBRDF" || name == "FBRDFHalfLambert"
        };
        if deferred {
            for choice in deferred_list {
                if !self.set_function(states, choice.slot, choice.function) {
                    return false;
                }
            }
        }
        if ds.dissolve == Dissolve::Texture {
            let Some((at, h)) = self.resolve("tNoise") else {
                return false;
            };
            if states.set(at, h).is_err() {
                return false;
            }
        }
        if ds.ambient_mask == AmbientMask::On && (ds.scene_pass == 12 || ds.scene_pass == 13) {
            let Some((at, h)) = self.resolve("tAmbientMaskMap") else {
                return false;
            };
            if states.set(at, h).is_err() {
                return false;
            }
        }
        if extras.light_mask != LightMask::Default
            && let Some((at, h)) = self.light_mask_slot
        {
            let _ = states.set(at, h);
        }
        if deferred {
            let Some((at0, h0)) = self.resolve("tLightAccumulationTexture0") else {
                return false;
            };
            if states.set(at0, h0).is_err() {
                return false;
            }
            if ds.lighting == Lighting::Deferred(DeferredLight::SeparateSpecular) {
                let Some((at1, h1)) = self.resolve("tLightAccumulationTexture1") else {
                    return false;
                };
                if states.set(at1, h1).is_err() {
                    return false;
                }
            }
            if ds.scene_pass == PASS_TRANSPARENT
                && let Some((at_dsf, h_dsf)) = self.dsf_slot
            {
                let _ = states.set(at_dsf, h_dsf);
            }
        }
        if let Some(crc) = depth_crc
            && let Some((at, h)) = self.depth_slot
        {
            let _ = states.set(at, (h & ObjectHandle::ID_BITS) | crc);
        }
        true
    }
}

struct Prober<'a, 'p> {
    effect: &'a Effect,
    pkg: &'p Package,
    passes: &'a [Pass],
    idx: IndexedEffect,
    base_states: States,
    input_prefixes: Vec<([u32; 4], usize)>,
    scratch: Vec<u32>,
    lighting_attempts: &'a [Lighting],
    layout_lambert_attempts: &'a [(u32, Lambert)],
    first_not_found: Option<u64>,
}

impl<'a, 'p> Prober<'a, 'p> {
    fn new(
        effect: &'a Effect,
        pkg: &'p Package,
        passes: &'a [Pass],
        named: &NamedMaterial,
        texture_formats: &BTreeMap<String, SpkgTextureFormat>,
        lighting_attempts: &'a [Lighting],
        layout_lambert_attempts: &'a [(u32, Lambert)],
    ) -> Self {
        let idx = IndexedEffect::build(effect);
        let mut base_states = States::defaults(effect);
        for (slot_name, fn_name) in &named.functions {
            let _ = idx.set_function(&mut base_states, slot_name, fn_name);
        }
        for raw_state in &named.raw {
            if raw_state.kind == StateKind::Texture {
                let slot_idx = usize::try_from(raw_state.handle & 0xfff).unwrap_or(usize::MAX);
                if let Some(obj) = effect.object(slot_idx) {
                    let slot_name = obj.name.as_ref().map(text_of).unwrap_or_default();
                    let fmt = texture_formats.get(&slot_name).or_else(|| {
                        named.textures.get(&slot_name).and_then(|tref| match tref {
                            TextureRef::Path(path) => texture_formats.get(&text_of(path)),
                            _ => None,
                        })
                    });
                    let crc = fmt.map_or(0, |f| texture_crc(f.format, f.usage));
                    let _ = base_states.set(slot_idx, (raw_state.handle & 0xffff_f000) | crc);
                }
            }
        }
        let mut input_prefixes = Vec::with_capacity(pkg.inputs.len());
        for input in &pkg.inputs {
            let mut prefix = [0u32; 4];
            let mut len = 0usize;
            for (slot, handle) in (0u32..).zip(input.layouts) {
                if handle != 0 {
                    prefix[len] = ObjectHandle(handle).with_index(slot).raw();
                    len += 1;
                }
            }
            input_prefixes.push((prefix, len));
        }
        Self {
            effect,
            pkg,
            passes,
            idx,
            base_states,
            input_prefixes,
            scratch: Vec::with_capacity(64),
            lighting_attempts,
            layout_lambert_attempts,
            first_not_found: None,
        }
    }

    fn probe_tail_with_heads(
        &mut self,
        tail: &[u32],
        layout: u32,
        encode_order: &[u32],
    ) -> Option<(u64, &'p PackageShader, u32)> {
        for &encode_targets in encode_order {
            self.scratch.clear();
            if layout != 0 {
                self.scratch.push(ObjectHandle(layout).with_index(0).raw());
            }
            self.scratch.push(encode_targets);
            self.scratch.extend_from_slice(tail);
            let id = shader_id(&self.scratch);
            if self.first_not_found.is_none() {
                self.first_not_found = Some(id);
            }
            if let Ok(shader) = self.pkg.shader(id) {
                return Some((id, shader, encode_targets));
            }
            if layout == 0 {
                for &(prefix, len) in &self.input_prefixes {
                    self.scratch.clear();
                    self.scratch.extend_from_slice(&prefix[..len]);
                    self.scratch.push(encode_targets);
                    self.scratch.extend_from_slice(tail);
                    let id = shader_id(&self.scratch);
                    if let Ok(shader) = self.pkg.shader(id) {
                        return Some((id, shader, encode_targets));
                    }
                }
            }
        }
        None
    }

    fn probe_pass_state(
        &mut self,
        pass_idx: usize,
        ds: DrawState,
        extras: DrawExtras,
        depth_crc: Option<u32>,
        encode_order: &[u32],
    ) -> Option<MatchHit<'p>> {
        let pass = self.passes.get(pass_idx)?;
        let mut states = self.base_states.clone();
        if !self
            .idx
            .apply_draw(self.effect, &mut states, &ds, extras, depth_crc)
        {
            return None;
        }
        let words = request_words(self.effect, pass, &states, &EMPTY_HEAD).ok()?;
        let tail = words.get(1..)?;
        let (id, shader, encode_targets) =
            self.probe_tail_with_heads(tail, ds.inputlayout, encode_order)?;
        let mut hit_ds = ds;
        hit_ds.encode_targets = encode_targets;
        Some(MatchHit {
            id,
            shader,
            draw_state: hit_ds,
            extras,
            depth_crc,
            pass_idx,
        })
    }

    fn probe_env_grid(
        &mut self,
        base_ds: DrawState,
        extras: DrawExtras,
        depth_crc: Option<u32>,
        pass_override: Option<usize>,
        forward_only: bool,
    ) -> Option<MatchHit<'p>> {
        let pass_idx = pass_override.unwrap_or_else(|| {
            base_ds
                .technique_pass()
                .saturating_sub(1)
                .min(self.passes.len() - 1)
        });
        for &lighting in self.lighting_attempts {
            if forward_only && lighting != Lighting::Forward {
                continue;
            }
            for &dissolve in &DISSOLVE_ORDER {
                for &(layout, lambert) in self.layout_lambert_attempts {
                    let mut ds = base_ds;
                    ds.lighting = lighting;
                    ds.dissolve = dissolve;
                    ds.inputlayout = layout;
                    ds.lambert = lambert;
                    if let Some(hit) = self.probe_pass_state(
                        pass_idx,
                        ds,
                        extras,
                        depth_crc,
                        &ENCODE_TARGETS_ORDER,
                    ) {
                        return Some(hit);
                    }
                }
            }
        }
        None
    }

    fn resolve_gbuffer_pair(
        &mut self,
        hit_ds: DrawState,
        shading_pass_idx: usize,
        extras: DrawExtras,
        depth_crc: Option<u32>,
        material: &NamedMaterial,
        tech_name: &str,
    ) -> Option<(u8, ResolvedSpkgBinding, bool)> {
        let primary = u8::try_from(hit_ds.technique_pass()).unwrap_or(1);
        let mut candidates: Vec<u8> = vec![primary];
        if self.passes.len() > 2 {
            let alt = if primary == 1 { 2 } else { 1 };
            candidates.push(alt);
        }
        for gb_pass_num in candidates {
            let pass_idx = usize::from(gb_pass_num).min(self.passes.len() - 1);
            if self.passes.len() > 1 && (pass_idx == 0 || pass_idx == shading_pass_idx) {
                continue;
            }
            let reported_pass = if self.passes.len() == 1 {
                1
            } else {
                u8::try_from(pass_idx).unwrap_or(1)
            };
            let mut gb_ds = hit_ds;
            gb_ds.encode_targets = 0x0;
            let Some(gb_hit) = self.probe_pass_state(pass_idx, gb_ds, extras, depth_crc, &[0x0])
            else {
                continue;
            };
            let draw_pass = u8::try_from(gb_ds.scene_pass).unwrap_or(0);
            if let Ok(mut gb) = resolve_program_pair_with_mode(
                self.effect,
                self.pkg,
                gb_hit.id,
                gb_hit.shader,
                material,
                tech_name,
                draw_pass,
                true,
            ) && gb.binding.forward_compatible
                && !gb.binding.vs_wgsl.is_empty()
                && !gb.binding.ps_wgsl.is_empty()
            {
                gb.binding.output_encode = super::SpkgOutputEncode::from_encode_targets(0x0);
                return Some((reported_pass, gb.binding, gb.ps_writes_mrt));
            }
        }
        None
    }
}

fn build_layout_lambert_attempts(inputlayout: u32) -> Vec<(u32, Lambert)> {
    if inputlayout == 0 {
        vec![(0, Lambert::Full), (0, Lambert::Half)]
    } else {
        vec![
            (inputlayout, Lambert::Full),
            (0, Lambert::Full),
            (inputlayout, Lambert::Half),
            (0, Lambert::Half),
        ]
    }
}

fn build_extra_attempts(
    orig: DrawState,
    base_extras: DrawExtras,
    passes_len: usize,
    has_depth_slot: bool,
) -> Vec<ExtraAttempt> {
    let mut out = Vec::new();
    let push_extras = |out: &mut Vec<ExtraAttempt>,
                       extras: DrawExtras,
                       depth_crc: Option<u32>,
                       forward_only: bool| {
        out.push(ExtraAttempt {
            placement: orig.placement,
            extras,
            depth_crc,
            pass_override: None,
            forward_only,
        });
    };

    if orig.weights == 0 && orig.placement == Placement::World {
        out.push(ExtraAttempt {
            placement: Placement::Fixed,
            extras: base_extras,
            depth_crc: None,
            pass_override: None,
            forward_only: false,
        });
    }
    if base_extras.front_face == FrontFaceNormal::Default {
        let mut e = base_extras;
        e.front_face = FrontFaceNormal::TwoSidedLh;
        push_extras(&mut out, e, None, false);
    }

    let lm_list: &[LightMask] = if orig.scene_pass == PASS_TRANSPARENT {
        &TRANSPARENT_LIGHT_MASKS
    } else {
        &SOLID_LIGHT_MASKS
    };
    let depth_choices: &[Option<u32>] = if has_depth_slot {
        &[None, Some(0), Some(DEPTH24_CRC)]
    } else {
        &[None]
    };
    for &lm in lm_list {
        let mut e = base_extras;
        e.light_mask = lm;
        for &depth_crc in depth_choices {
            push_extras(&mut out, e, depth_crc, false);
        }
    }
    if has_depth_slot {
        for depth_crc in [Some(0), Some(DEPTH24_CRC)] {
            push_extras(&mut out, base_extras, depth_crc, false);
        }
    }

    if orig.scene_pass == PASS_TRANSPARENT {
        for &dsf in &DEFERRED_SAMPLINGS {
            let mut e = base_extras;
            e.deferred_sampling = dsf;
            push_extras(&mut out, e, None, false);
            e.light_mask = LightMask::Enable;
            push_extras(&mut out, e, None, false);
        }
    }

    for bf in [BruteForceLight::Full, BruteForceLight::Approximate] {
        let mut e = base_extras;
        e.brute_force = bf;
        push_extras(&mut out, e, None, true);
    }

    if matches!(orig.alpha_test, AlphaTest::Coverage | AlphaTest::Compare(_)) {
        let mut e = base_extras;
        e.coverage_mode = CoverageMode::Rop;
        push_extras(&mut out, e, None, false);
    }

    if passes_len > 1 && orig.scene_pass == PASS_TRANSPARENT {
        out.push(ExtraAttempt {
            placement: orig.placement,
            extras: base_extras,
            depth_crc: None,
            pass_override: Some(0),
            forward_only: false,
        });
    }

    out
}

impl<'p> Prober<'_, 'p> {
    fn search_secondary_grid(
        &mut self,
        orig: DrawState,
        extras_order: &[DrawExtras],
    ) -> Option<MatchHit<'p>> {
        let ambient_choices: &[AmbientMask] = if matches!(orig.scene_pass, 12 | 13) {
            &[AmbientMask::On, AmbientMask::Off]
        } else {
            &[AmbientMask::Off]
        };
        let alpha_choices: &[AlphaTest] = match orig.alpha_test {
            AlphaTest::Compare(func) => &[AlphaTest::Compare(func), AlphaTest::Coverage],
            other => &[other],
        };
        for instancing in [Instancing::Off, Instancing::On] {
            for &alpha_test in alpha_choices {
                for color in [ColorSpace::Srgb, ColorSpace::Linear] {
                    for fog in [Fog::Default, Fog::Uber] {
                        for &ambient_mask in ambient_choices {
                            if (fog, ambient_mask, color, alpha_test, instancing)
                                == (
                                    orig.fog,
                                    orig.ambient_mask,
                                    orig.color,
                                    orig.alpha_test,
                                    orig.instancing,
                                )
                            {
                                continue;
                            }
                            let trial = DrawState {
                                fog,
                                ambient_mask,
                                color,
                                alpha_test,
                                instancing,
                                ..orig
                            };
                            for &extras in extras_order {
                                if let Some(hit) =
                                    self.probe_env_grid(trial, extras, None, None, false)
                                {
                                    return Some(hit);
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn search_extra_attempts(
        &mut self,
        orig: DrawState,
        primary_extras: DrawExtras,
    ) -> Option<MatchHit<'p>> {
        let extra_attempts = build_extra_attempts(
            orig,
            primary_extras,
            self.passes.len(),
            self.idx.depth_slot.is_some(),
        );
        for attempt in extra_attempts {
            let mut trial = orig;
            trial.placement = attempt.placement;
            if attempt.extras.coverage_mode == CoverageMode::Rop
                && matches!(orig.alpha_test, AlphaTest::Compare(_))
            {
                trial.alpha_test = AlphaTest::Coverage;
            }
            if let Some(hit) = self.probe_env_grid(
                trial,
                attempt.extras,
                attempt.depth_crc,
                attempt.pass_override,
                attempt.forward_only,
            ) {
                return Some(hit);
            }
        }
        None
    }
}

pub(super) fn probe_spkg_binding_with_hints(
    effect: &Effect,
    package: &ShaderPackage,
    tech_name: &str,
    named: &NamedMaterial,
    draw_state: &mut DrawState,
    texture_formats: &BTreeMap<String, SpkgTextureFormat>,
    hints: ProbeHints,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    let pkg = package
        .package()
        .ok_or(ResolveSpkgError::UnsupportedPackageVersion)?;
    let (resolved_tech, passes) = find_technique(effect, TechniqueSelector::Name(tech_name))?;
    if passes.is_empty() {
        return Err(ResolveSpkgError::NoPasses(resolved_tech));
    }
    let orig = *draw_state;
    let layout_lambert_attempts = build_layout_lambert_attempts(orig.inputlayout);
    let lighting_attempts: &[Lighting] =
        if u8::try_from(orig.scene_pass).is_ok_and(|p| PassType(p).is_deferred()) {
            &[
                Lighting::Deferred(DeferredLight::ApproximateSpecular),
                Lighting::Deferred(DeferredLight::Monochrome),
                Lighting::Deferred(DeferredLight::SeparateSpecular),
                Lighting::Forward,
            ]
        } else {
            &[Lighting::Forward]
        };

    let mut prober = Prober::new(
        effect,
        pkg,
        &passes,
        named,
        texture_formats,
        lighting_attempts,
        &layout_lambert_attempts,
    );

    let mut primary_extras = DrawExtras::default();
    if orig.inputlayout == BRIDGE_LAYOUT || orig.inputlayout == NONSKIN_MORPH_LAYOUT {
        primary_extras.morph_mode = MorphMode::FromLayout;
    }
    if hints.prefer_two_sided {
        primary_extras.front_face = FrontFaceNormal::TwoSidedLh;
    }
    let mut extras_order = vec![primary_extras];
    if primary_extras != DrawExtras::default() {
        extras_order.push(DrawExtras::default());
    }

    let found = extras_order
        .iter()
        .find_map(|&extras| prober.probe_env_grid(orig, extras, None, None, false))
        .or_else(|| prober.search_secondary_grid(orig, &extras_order))
        .or_else(|| prober.search_extra_attempts(orig, primary_extras));

    let Some(hit) = found else {
        *draw_state = orig;
        return Err(ResolveSpkgError::ShaderNotFound {
            shader_id: prober.first_not_found.unwrap_or(0),
            technique: resolved_tech,
        });
    };

    finalize_hit(&mut prober, draw_state, &hit, named, &resolved_tech)
}

fn finalize_hit(
    prober: &mut Prober<'_, '_>,
    draw_state: &mut DrawState,
    hit: &MatchHit<'_>,
    named: &NamedMaterial,
    resolved_tech: &str,
) -> Result<ResolvedSpkgBinding, ResolveSpkgError> {
    *draw_state = hit.draw_state;
    let draw_pass = u8::try_from(hit.draw_state.scene_pass).unwrap_or(0);
    let mut res = resolve_program_pair_with_mode(
        prober.effect,
        prober.pkg,
        hit.id,
        hit.shader,
        named,
        resolved_tech,
        draw_pass,
        false,
    )?
    .binding;
    res.output_encode = super::SpkgOutputEncode::from_encode_targets(hit.draw_state.encode_targets);
    if matches!(hit.draw_state.lighting, Lighting::Tangent) && res.forward_compatible {
        res.forward_compatible = false;
        res.fallback_reason = Some(format!(
            "draw lighting state {:?} targets tangent pass",
            hit.draw_state.lighting
        ));
    }
    if matches!(hit.draw_state.lighting, Lighting::Deferred(_))
        && res.forward_compatible
        && let Some((gb_pass_num, gb_binding, ps_writes_mrt)) = prober.resolve_gbuffer_pair(
            hit.draw_state,
            hit.pass_idx,
            hit.extras,
            hit.depth_crc,
            named,
            resolved_tech,
        )
    {
        res.pass_kind = SpkgPassKind::LightPrePass {
            gbuffer_pass: gb_pass_num,
            mrt: ps_writes_mrt,
        };
        res.gbuffer_pass = Some(Box::new(gb_binding));
    }
    Ok(res)
}
