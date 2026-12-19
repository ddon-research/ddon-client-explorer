//! `CTAB` constant table + `Effect` `CBUFFER` extraction and DX9 sampler mapping.

use super::uniforms::{SpkgEngineUniformSlots, classify_sampler_role, record_engine_var};
use super::{SpkgMatrixRows, SpkgMatrixSlots, SpkgSamplerBinding, SpkgTextureDimension, text_of};
use ddon_client::material::NamedMaterial;
use ddon_client::shader::{CBUFFER, ConstantBuffer, Effect, Variable};
use ddon_client::shader_package::program::{
    Constant, ConstantTable, RegisterSet, Stage, TokenStream,
};
use std::collections::BTreeMap;

pub(super) struct ExtractedConstants {
    pub(super) vs_float_constants: Vec<(u16, [f32; 4])>,
    pub(super) float_constants: Vec<(u16, [f32; 4])>,
    pub(super) int_constants: Vec<(u8, [i32; 4])>,
    pub(super) bool_constants: Vec<(u8, u32)>,
    pub(super) matrix_slots: SpkgMatrixSlots,
    pub(super) engine_slots: SpkgEngineUniformSlots,
    pub(super) samplers: Vec<SpkgSamplerBinding>,
}

struct EffectCBuffer<'e> {
    name: String,
    trimmed_name: String,
    cbuf: &'e ConstantBuffer,
}

#[derive(Default)]
struct ConstantAccumulator {
    vs_floats: BTreeMap<u16, [f32; 4]>,
    ps_floats: BTreeMap<u16, [f32; 4]>,
    ints: BTreeMap<u8, [i32; 4]>,
    bools: BTreeMap<u8, u32>,
    matrices: SpkgMatrixSlots,
    engine_slots: SpkgEngineUniformSlots,
    samplers: BTreeMap<u8, String>,
}

pub(super) fn extract_constants_and_samplers(
    effect: &Effect,
    material: &NamedMaterial,
    vs_stream: Option<&TokenStream>,
    ps_stream: Option<&TokenStream>,
    vs_samplers: BTreeMap<u8, SpkgTextureDimension>,
    ps_samplers: BTreeMap<u8, SpkgTextureDimension>,
) -> ExtractedConstants {
    let cbufs = collect_cbuffers(effect);
    let mut acc = ConstantAccumulator::default();

    for (stage, ctab) in [
        (Stage::Vertex, vs_stream.and_then(|s| s.constants.as_ref())),
        (Stage::Pixel, ps_stream.and_then(|s| s.constants.as_ref())),
    ] {
        let Some(ctab) = ctab else {
            continue;
        };
        acc.apply_constant_table(stage, ctab, &cbufs, material);
    }

    let mut combined_dims = vs_samplers;
    for (slot, dim) in ps_samplers {
        combined_dims.insert(slot, dim);
    }
    let samplers = build_sampler_bindings(&combined_dims, &acc.samplers, material);

    ExtractedConstants {
        vs_float_constants: acc.vs_floats.into_iter().collect(),
        float_constants: acc.ps_floats.into_iter().collect(),
        int_constants: acc.ints.into_iter().collect(),
        bool_constants: acc.bools.into_iter().collect(),
        matrix_slots: acc.matrices,
        engine_slots: acc.engine_slots,
        samplers,
    }
}

fn collect_cbuffers(effect: &Effect) -> Vec<EffectCBuffer<'_>> {
    effect
        .objects
        .iter()
        .flatten()
        .filter(|obj| obj.kind == CBUFFER)
        .filter_map(|obj| {
            let cbuf = obj.constant_buffer()?;
            let name = obj.name.as_ref().map(text_of)?;
            let trimmed_name = name.trim_start_matches('$').to_owned();
            Some(EffectCBuffer {
                name,
                trimmed_name,
                cbuf,
            })
        })
        .collect()
}

impl ConstantAccumulator {
    fn stage_floats(&mut self, stage: Stage) -> &mut BTreeMap<u16, [f32; 4]> {
        match stage {
            Stage::Vertex => &mut self.vs_floats,
            Stage::Pixel | Stage::Geometry => &mut self.ps_floats,
        }
    }

    fn apply_constant_table(
        &mut self,
        stage: Stage,
        ctab: &ConstantTable,
        cbufs: &[EffectCBuffer<'_>],
        material: &NamedMaterial,
    ) {
        for constant in &ctab.constants {
            match constant.register_set {
                RegisterSet::Float4 => {
                    self.apply_float_constant(stage, constant, cbufs, material);
                }
                RegisterSet::Int4 => apply_int_defaults(constant, &mut self.ints),
                RegisterSet::Bool => apply_bool_defaults(constant, &mut self.bools),
                RegisterSet::Sampler => {
                    if let Ok(slot) = u8::try_from(constant.index) {
                        self.samplers
                            .entry(slot)
                            .or_insert_with(|| constant.name.clone());
                    }
                }
                RegisterSet::Other(_) => {}
            }
        }
    }

    fn apply_float_constant(
        &mut self,
        stage: Stage,
        constant: &Constant,
        cbufs: &[EffectCBuffer<'_>],
        material: &NamedMaterial,
    ) {
        if let Some(words) = &constant.default {
            let floats = self.stage_floats(stage);
            for (offset, chunk) in words.as_chunks::<4>().0.iter().enumerate() {
                if let Ok(reg) = u16::try_from(usize::from(constant.index).saturating_add(offset)) {
                    floats.insert(
                        reg,
                        [
                            f32::from_bits(chunk[0]),
                            f32::from_bits(chunk[1]),
                            f32::from_bits(chunk[2]),
                            f32::from_bits(chunk[3]),
                        ],
                    );
                }
            }
        }
        if stage == Stage::Vertex {
            record_matrix_slot(
                &constant.name,
                constant.index,
                constant.count,
                &mut self.matrices,
            );
        }
        if let Some((buf_prefix, packed_reg)) = parse_packed_name(&constant.name) {
            self.apply_packed_cbuffer(stage, constant, (buf_prefix, packed_reg), cbufs, material);
        } else {
            record_engine_var(
                &mut self.engine_slots,
                stage,
                &constant.name,
                constant.index,
                0,
                constant.count,
            );
            let floats = match stage {
                Stage::Vertex => &mut self.vs_floats,
                Stage::Pixel | Stage::Geometry => &mut self.ps_floats,
            };
            apply_unpacked_cbuffer(constant, cbufs, material, floats);
        }
        let leaf = constant.name.rsplit('.').next().unwrap_or(&constant.name);
        if leaf == "fScreenHalfPixelOffset" {
            let floats = self.stage_floats(stage);
            for offset in 0..constant.count {
                if let Ok(reg) =
                    u16::try_from(usize::from(constant.index).saturating_add(usize::from(offset)))
                {
                    floats.insert(reg, [0.0; 4]);
                }
            }
        }
    }

    fn apply_packed_cbuffer(
        &mut self,
        stage: Stage,
        constant: &Constant,
        (buf_prefix, packed_reg): (&str, u16),
        cbufs: &[EffectCBuffer<'_>],
        material: &NamedMaterial,
    ) {
        for cb in cbufs {
            if cb.trimmed_name != buf_prefix {
                continue;
            }
            for var in &cb.cbuf.variables {
                let var_reg = var.offset / 4;
                if var_reg >= packed_reg && var_reg < packed_reg.saturating_add(constant.count) {
                    let target_reg = constant.index.saturating_add(var_reg - packed_reg);
                    let comp_start = usize::from(var.offset % 4);
                    if let Some(vname) = var.name.as_ref().map(text_of) {
                        let var_regs = var.size.div_ceil(4).max(1);
                        record_engine_var(
                            &mut self.engine_slots,
                            stage,
                            &vname,
                            target_reg,
                            u8::try_from(comp_start).unwrap_or(0),
                            var_regs,
                        );
                    }
                    if let Some(mut values) = resolve_var_floats(cb, var, material) {
                        if var
                            .name
                            .as_ref()
                            .is_some_and(|n| text_of(n) == "fScreenHalfPixelOffset")
                        {
                            values.fill(0.0);
                        }
                        let entry = match stage {
                            Stage::Vertex => self.vs_floats.entry(target_reg),
                            Stage::Pixel | Stage::Geometry => self.ps_floats.entry(target_reg),
                        }
                        .or_insert([0.0; 4]);
                        for (i, val) in values.iter().enumerate() {
                            if let Some(dst) = entry.get_mut(comp_start + i) {
                                *dst = *val;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn apply_int_defaults(constant: &Constant, ints: &mut BTreeMap<u8, [i32; 4]>) {
    let Some(words) = &constant.default else {
        return;
    };
    for (offset, chunk) in words.as_chunks::<4>().0.iter().enumerate() {
        if let Ok(reg) = u8::try_from(usize::from(constant.index).saturating_add(offset)) {
            ints.insert(
                reg,
                [
                    i32::from_le_bytes(chunk[0].to_le_bytes()),
                    i32::from_le_bytes(chunk[1].to_le_bytes()),
                    i32::from_le_bytes(chunk[2].to_le_bytes()),
                    i32::from_le_bytes(chunk[3].to_le_bytes()),
                ],
            );
        }
    }
}

fn apply_bool_defaults(constant: &Constant, bools: &mut BTreeMap<u8, u32>) {
    let Some(words) = &constant.default else {
        return;
    };
    for (offset, chunk) in words.chunks(4).enumerate() {
        if let Ok(reg) = u8::try_from(usize::from(constant.index).saturating_add(offset))
            && let Some(&val) = chunk.first()
        {
            bools.insert(reg, u32::from(val != 0));
        }
    }
}

fn apply_unpacked_cbuffer(
    constant: &Constant,
    cbufs: &[EffectCBuffer<'_>],
    material: &NamedMaterial,
    floats: &mut BTreeMap<u16, [f32; 4]>,
) {
    for cb in cbufs {
        for var in &cb.cbuf.variables {
            let Some(vname) = var.name.as_ref().map(text_of) else {
                continue;
            };
            if vname != constant.name && format!("{}.{}", cb.name, vname) != constant.name {
                continue;
            }
            if let Some(values) = resolve_var_floats(cb, var, material) {
                for (reg_off, chunk) in values.chunks(4).enumerate() {
                    if reg_off >= usize::from(constant.count) {
                        break;
                    }
                    if let Ok(reg) =
                        u16::try_from(usize::from(constant.index).saturating_add(reg_off))
                    {
                        let entry = floats.entry(reg).or_insert([0.0; 4]);
                        for (i, &val) in chunk.iter().enumerate() {
                            entry[i] = val;
                        }
                    }
                }
            }
            return;
        }
    }
}

fn resolve_var_floats(
    cb: &EffectCBuffer<'_>,
    var: &Variable,
    material: &NamedMaterial,
) -> Option<Vec<f32>> {
    let vname = var.name.as_ref().map(text_of)?;
    let full_key = format!("{}.{vname}", cb.name);
    if let Some(values) = material.constants.get(&full_key) {
        return Some(values.clone());
    }
    let start = usize::from(var.offset);
    let end = start.saturating_add(usize::from(var.size));
    cb.cbuf
        .initial_values
        .get(start..end)
        .map(|slice| slice.iter().copied().map(f32::from_bits).collect())
}

fn parse_packed_name(name: &str) -> Option<(&str, u16)> {
    let (prefix, reg) = name.split_once("__packed")?;
    let reg_num = reg.parse::<u16>().ok()?;
    Some((prefix, reg_num))
}

fn record_matrix_slot(name: &str, index: u16, count: u16, slots: &mut SpkgMatrixSlots) {
    let leaf = name.rsplit('.').next().unwrap_or(name);
    match leaf {
        "fWorldViewProj" | "g_mWorldViewProj" => slots.world_view_proj = Some(index),
        "fViewProj" | "g_mViewProj" => slots.view_proj = Some(index),
        "fWorld" | "g_mWorld" => {
            slots.world = Some(index);
            slots.world_rows = match count {
                3 => SpkgMatrixRows::Three,
                _ => SpkgMatrixRows::Four,
            };
        }
        "fView" | "g_mView" => slots.view = Some(index),
        "fProj" | "fProjection" | "g_mProj" => slots.proj = Some(index),
        "fWorldInverseTranspose" | "fWorldIT" => slots.world_inverse_transpose = Some(index),
        "fScreenHalfPixelOffset" => slots.half_pixel_offset = Some(index),
        _ => {}
    }
}

fn build_sampler_bindings(
    dims: &BTreeMap<u8, SpkgTextureDimension>,
    ctab_names: &BTreeMap<u8, String>,
    material: &NamedMaterial,
) -> Vec<SpkgSamplerBinding> {
    let mut all_slots = BTreeMap::new();
    for (&slot, &dim) in dims {
        all_slots.insert(slot, dim);
    }
    for &slot in ctab_names.keys() {
        all_slots.entry(slot).or_insert(SpkgTextureDimension::D2);
    }
    all_slots
        .into_iter()
        .map(|(sampler_index, dimension)| {
            let sampler_name = ctab_names
                .get(&sampler_index)
                .cloned()
                .unwrap_or_else(|| format!("s{sampler_index}"));
            let texture_slot = extract_texture_slot(&sampler_name, material);
            let texture_ref = texture_slot
                .as_ref()
                .and_then(|slot| material.textures.get(slot).cloned());
            let role = classify_sampler_role(texture_slot.as_deref(), &sampler_name);
            SpkgSamplerBinding {
                sampler_index,
                sampler_name,
                texture_slot,
                texture_ref,
                dimension,
                role,
            }
        })
        .collect()
}

fn extract_texture_slot(sampler_name: &str, material: &NamedMaterial) -> Option<String> {
    if let Some((_, tex)) = sampler_name.split_once("__") {
        return Some(tex.to_owned());
    }
    if material.textures.contains_key(sampler_name) {
        return Some(sampler_name.to_owned());
    }
    if sampler_name.starts_with('t') {
        return Some(sampler_name.to_owned());
    }
    None
}
