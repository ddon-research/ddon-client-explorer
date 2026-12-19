//! PC `nDraw::SHADER` parameter word, resource table, and output descriptor builder
//! (`sub_12E3200`, `D3DXSHADER_CONSTANTTABLE`).

use super::super::program::{Constant, RegisterSet, Stage, read_token_stream};
use super::super::sm3::{self, opcode, register_type};
use super::SynthError;
use crate::shader::{CBUFFER, Effect, ObjectBody, SAMPLER, SAMPLERCMP, TEXTURE};
use rustc_hash::FxHashMap;

/// Synthesized PC parameter words, resource bindings, and output descriptor for a VS/PS pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltPcParams {
    /// `nDraw::SHADER::desc`: bitmask of written `COLOROUT` (`bits 0..8`) and `DEPTHOUT` (`0x100`).
    pub desc: u32,
    /// `nDraw::SHADER::param_info`: packed per-stage section counts for `[VS, PS]`.
    pub param_info: [u32; 2],
    /// `nDraw::SHADER_PARAM` words for VS followed by PS.
    pub params: Vec<u32>,
    /// Unique `.mfx` object indices referenced by `params`.
    pub resources: Vec<u32>,
}

struct EffectIndex {
    cbufs: FxHashMap<String, u32>,
    cbuf_vars: FxHashMap<String, (u32, u32)>,
    samplers: FxHashMap<String, u32>,
    textures: FxHashMap<String, u32>,
}

impl EffectIndex {
    fn build(effect: &Effect) -> Result<Self, SynthError> {
        let mut cbufs = FxHashMap::default();
        let mut cbuf_vars = FxHashMap::default();
        let mut samplers = FxHashMap::default();
        let mut textures = FxHashMap::default();

        for (idx, slot) in effect.objects.iter().enumerate() {
            let Some(object) = slot else {
                continue;
            };
            let Some(raw_name) = object.name.as_ref() else {
                continue;
            };
            let obj_idx = u32::try_from(idx).map_err(|_| SynthError::FieldOverflow {
                what: "mfx_obj_idx",
                value: idx,
                bits: 32,
            })?;
            let name = String::from_utf8_lossy(raw_name.as_bytes()).into_owned();
            if object.kind == CBUFFER {
                cbufs.entry(name.clone()).or_insert(obj_idx);
                if let Some(stripped) = name.strip_prefix('$') {
                    cbufs.entry(stripped.to_owned()).or_insert(obj_idx);
                }
                if let ObjectBody::ConstantBuffer(cb) = &object.body {
                    for var in &cb.variables {
                        if let Some(var_name) = var.name.as_ref() {
                            let key = String::from_utf8_lossy(var_name.as_bytes()).into_owned();
                            cbuf_vars
                                .entry(key)
                                .or_insert((obj_idx, u32::from(var.offset)));
                        }
                    }
                }
            } else if object.kind == SAMPLER || object.kind == SAMPLERCMP {
                samplers.entry(name).or_insert(obj_idx);
            } else if object.kind == TEXTURE {
                textures.entry(name).or_insert(obj_idx);
            }
        }

        Ok(Self {
            cbufs,
            cbuf_vars,
            samplers,
            textures,
        })
    }

    fn resolve_cbuf_var(&self, name: &str) -> Result<(u32, u32), SynthError> {
        if let Some(&entry) = self.cbuf_vars.get(name) {
            return Ok(entry);
        }
        if let Some((prefix, packed)) = name.rsplit_once("__packed")
            && !prefix.is_empty()
            && let Ok(slot) = packed.parse::<u32>()
        {
            if let Some(&cbuf_idx) = self.cbufs.get(prefix) {
                let word_offset = slot.checked_mul(4).ok_or(SynthError::FieldOverflow {
                    what: "cbuf_word_offset",
                    value: usize::MAX,
                    bits: 10,
                })?;
                return Ok((cbuf_idx, word_offset));
            }
            return Err(SynthError::MissingConstantBuffer {
                name: name.to_owned(),
                cbuf: prefix.to_owned(),
            });
        }
        Err(SynthError::MissingVariable {
            name: name.to_owned(),
        })
    }

    fn sampler(&self, sampler_name: &str, full_name: &str) -> Result<u32, SynthError> {
        self.samplers
            .get(sampler_name)
            .copied()
            .ok_or_else(|| SynthError::MissingSampler {
                name: full_name.to_owned(),
                sampler: sampler_name.to_owned(),
            })
    }

    fn texture(&self, texture_name: &str, full_name: &str) -> Result<u32, SynthError> {
        self.textures
            .get(texture_name)
            .copied()
            .ok_or_else(|| SynthError::MissingTexture {
                name: full_name.to_owned(),
                texture: texture_name.to_owned(),
            })
    }
}

fn intern_resource(resources: &mut Vec<u32>, mfx_obj_idx: u32) -> u32 {
    if let Some(pos) = resources
        .iter()
        .position(|&existing| existing == mfx_obj_idx)
    {
        return u32::try_from(pos).unwrap_or(u32::MAX);
    }
    let pos = resources.len();
    resources.push(mfx_obj_idx);
    u32::try_from(pos).unwrap_or(u32::MAX)
}

fn check_bits(what: &'static str, value: u32, bits: u8) -> Result<u32, SynthError> {
    let limit = 1_u32 << bits;
    if value >= limit {
        return Err(SynthError::FieldOverflow {
            what,
            value: usize::try_from(value).unwrap_or(usize::MAX),
            bits,
        });
    }
    Ok(value)
}

fn pack_cbuf_word(
    constant: &Constant,
    index: &EffectIndex,
    resources: &mut Vec<u32>,
) -> Result<u32, SynthError> {
    let (cbuf_idx, word_offset) = index.resolve_cbuf_var(&constant.name)?;
    let c_res = check_bits("cbuf_res_idx", intern_resource(resources, cbuf_idx), 5)?;
    let word_offset = check_bits("cbuf_word_offset", word_offset, 10)?;
    let reg_idx = check_bits("reg_idx", u32::from(constant.index), 8)?;
    let reg_count = check_bits("reg_count", u32::from(constant.count), 8)?;
    let is_ib = u32::from(matches!(constant.type_info.kind, 1 | 2));
    Ok(is_ib | (c_res << 1) | (word_offset << 6) | (reg_idx << 16) | (reg_count << 24))
}

fn pack_sampler_word(
    constant: &Constant,
    index: &EffectIndex,
    resources: &mut Vec<u32>,
) -> Result<u32, SynthError> {
    let base = constant
        .name
        .split_once('+')
        .map_or(constant.name.as_str(), |(left, _)| left);
    let (s_res, t_res) = if let Some((samp_name, tex_name)) = base.split_once("__") {
        let s_idx = index.sampler(samp_name, &constant.name)?;
        let t_idx = index.texture(tex_name, &constant.name)?;
        (
            intern_resource(resources, s_idx),
            intern_resource(resources, t_idx),
        )
    } else {
        let s_idx = index.sampler(base, &constant.name)?;
        (intern_resource(resources, s_idx), 0)
    };
    let reg = check_bits("sampler_reg", u32::from(constant.index), 12)?;
    let s_res = check_bits("sampler_res_idx", s_res, 10)?;
    let t_res = check_bits("texture_res_idx", t_res, 10)?;
    Ok(reg | (s_res << 12) | (t_res << 22))
}

fn pack_texsize_word(
    constant: &Constant,
    index: &EffectIndex,
    resources: &mut Vec<u32>,
) -> Result<u32, SynthError> {
    let stripped = constant.name.strip_prefix("__").unwrap_or(&constant.name);
    let (tex_name, kind): (Option<&str>, u32) =
        if let Some(prefix) = stripped.strip_suffix("__invsize") {
            ((!prefix.is_empty()).then_some(prefix), 3)
        } else if let Some(prefix) = stripped.strip_suffix("__size") {
            ((!prefix.is_empty()).then_some(prefix), 7)
        } else if stripped == "invsize" {
            (None, 3)
        } else if stripped == "size" {
            (None, 7)
        } else {
            return Err(SynthError::InvalidTexSizeName {
                name: constant.name.clone(),
            });
        };
    let t_res = match tex_name {
        Some(name) => {
            let t_idx = index.texture(name, &constant.name)?;
            check_bits("tex_res_idx", intern_resource(resources, t_idx), 7)?
        }
        None => 0,
    };
    let is_ib = u32::from(matches!(constant.type_info.kind, 1 | 2));
    let reg_idx = check_bits("reg_idx", u32::from(constant.index), 8)?;
    let reg_count = check_bits("reg_count", u32::from(constant.count), 8)?;
    Ok(is_ib | (t_res << 1) | (kind << 8) | (reg_idx << 16) | (reg_count << 24))
}

fn emit_stage_params(
    constants: &[Constant],
    index: &EffectIndex,
    params: &mut Vec<u32>,
    resources: &mut Vec<u32>,
) -> Result<u32, SynthError> {
    let mut sampler_num = 0_u32;
    let mut float_num = 0_u32;
    let mut int_num = 0_u32;
    let mut bool_num = 0_u32;
    let mut texsize_num = 0_u32;

    for constant in constants {
        if let RegisterSet::Other(other) = constant.register_set {
            return Err(SynthError::UnsupportedRegisterSet(
                other,
                constant.name.clone(),
            ));
        }
    }

    for constant in constants {
        if constant.register_set == RegisterSet::Sampler {
            params.push(pack_sampler_word(constant, index, resources)?);
            sampler_num += 1;
        }
    }
    for constant in constants {
        if constant.register_set == RegisterSet::Float4 && !constant.name.starts_with("__") {
            params.push(pack_cbuf_word(constant, index, resources)?);
            float_num += 1;
        }
    }
    for constant in constants {
        if constant.register_set == RegisterSet::Int4 && !constant.name.starts_with("__") {
            params.push(pack_cbuf_word(constant, index, resources)?);
            int_num += 1;
        }
    }
    for constant in constants {
        if constant.register_set == RegisterSet::Bool && !constant.name.starts_with("__") {
            params.push(pack_cbuf_word(constant, index, resources)?);
            bool_num += 1;
        }
    }
    for constant in constants {
        if constant.register_set == RegisterSet::Float4 && constant.name.starts_with("__") {
            params.push(pack_texsize_word(constant, index, resources)?);
            texsize_num += 1;
        }
    }

    let total = sampler_num + float_num + int_num + bool_num + texsize_num;
    let total = check_bits("param_info.total", total, 8)?;
    let sampler_num = check_bits("param_info.sampler_num", sampler_num, 4)?;
    let float_num = check_bits("param_info.float_num", float_num, 7)?;
    let int_num = check_bits("param_info.int_num", int_num, 4)?;
    let bool_num = check_bits("param_info.bool_num", bool_num, 5)?;
    let texsize_num = check_bits("param_info.texsize_num", texsize_num, 4)?;

    Ok(total
        | (sampler_num << 8)
        | (float_num << 12)
        | (int_num << 19)
        | (bool_num << 23)
        | (texsize_num << 28))
}

fn ps_output_desc(ps_code: &[u8]) -> Result<u32, SynthError> {
    let mut desc = 0_u32;
    for inst in sm3::instructions(ps_code)? {
        let reg_token = if inst.opcode == opcode::DCL {
            inst.tokens.get(1).copied()
        } else if !matches!(
            inst.opcode,
            opcode::NOP
                | opcode::DEF
                | opcode::DEFI
                | opcode::DEFB
                | opcode::LABEL
                | opcode::CALL
                | opcode::CALLNZ
                | opcode::LOOP
                | opcode::RET
                | opcode::ENDLOOP
                | opcode::REP
                | opcode::ENDREP
                | opcode::IF
                | opcode::IFC
                | opcode::ELSE
                | opcode::ENDIF
                | opcode::BREAK
                | opcode::BREAKC
                | opcode::BREAKP
                | opcode::TEXKILL
        ) {
            inst.tokens
                .first()
                .copied()
                .filter(|t| t & 0x8000_0000 != 0)
        } else {
            None
        };
        let Some(token) = reg_token else {
            continue;
        };
        let reg = sm3::register_of(token);
        match reg.kind {
            register_type::COLOROUT => {
                let slot = check_bits("colorout_index", reg.number, 3)?;
                desc |= 1_u32 << slot;
            }
            register_type::DEPTHOUT => {
                desc |= 0x100;
            }
            _ => {}
        }
    }
    Ok(desc)
}

/// Builds PC `nDraw::SHADER` parameter words, resource bindings, and output descriptor
/// from compiled SM3 vertex/pixel bytecodes and an `.mfx` `Effect`.
pub fn build_pc_params(
    vs_code: &[u8],
    ps_code: &[u8],
    effect: &Effect,
) -> Result<BuiltPcParams, SynthError> {
    let vs_stream = read_token_stream(vs_code)?;
    if vs_stream.version.stage != Stage::Vertex {
        return Err(SynthError::StageMismatch {
            expected: Stage::Vertex,
            found: vs_stream.version.stage,
        });
    }
    let ps_stream = read_token_stream(ps_code)?;
    if ps_stream.version.stage != Stage::Pixel {
        return Err(SynthError::StageMismatch {
            expected: Stage::Pixel,
            found: ps_stream.version.stage,
        });
    }

    let index = EffectIndex::build(effect)?;
    let vs_constants = vs_stream
        .constants
        .as_ref()
        .map_or(&[][..], |t| &t.constants);
    let ps_constants = ps_stream
        .constants
        .as_ref()
        .map_or(&[][..], |t| &t.constants);

    let mut resources = Vec::new();
    let mut params = Vec::new();
    let mut stage_infos = [0_u32; 2];
    for (slot, constants) in [vs_constants, ps_constants].into_iter().enumerate() {
        for constant in constants {
            if matches!(
                constant.register_set,
                RegisterSet::Bool | RegisterSet::Int4 | RegisterSet::Float4
            ) && !constant.name.starts_with("__")
            {
                let (cbuf_idx, _) = index.resolve_cbuf_var(&constant.name)?;
                intern_resource(&mut resources, cbuf_idx);
            }
        }
        stage_infos[slot] = emit_stage_params(constants, &index, &mut params, &mut resources)?;
    }
    let desc = ps_output_desc(ps_code)?;

    Ok(BuiltPcParams {
        desc,
        param_info: stage_infos,
        params,
        resources,
    })
}
