//! Comment-only HLSL enrichment from an effect file (`.mfx`) and vertex input layouts:
//! packed constant-buffer lane annotations, combined sampler/texture annotations, and
//! vertex-input layout annotations above `main`.

use super::HlslError;
use crate::model::vertex::Format;
use crate::shader::source::direct3d9::vertex_input_semantic;
use crate::shader::{CBUFFER, ConstantBuffer, Effect, InputLayout, ObjectBody, Sampler, Variable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// `nDraw::VARIABLE_ATTRIBUTE`'s bit for a variable packed into its buffer's vectors.
const PACKED: u32 = 0x8000;

/// Decompiles `code` with [`super::decompile`] and adds comment-only annotations from `effect`
/// and `input_layouts` without altering any HLSL tokens.
pub fn decompile_with_effect(
    code: &[u8],
    effect: &Effect,
    input_layouts: &[&InputLayout],
) -> Result<String, HlslError> {
    let base = super::decompile(code)?;
    Ok(annotate_hlsl(&base, effect, input_layouts))
}

struct EffectIndex<'a> {
    cbuffers: BTreeMap<String, &'a ConstantBuffer>,
    samplers: BTreeMap<String, (bool, &'a Sampler)>,
    textures: BTreeMap<String, u8>,
}

impl<'a> EffectIndex<'a> {
    fn build(effect: &'a Effect) -> Self {
        let mut cbuffers = BTreeMap::new();
        let mut samplers = BTreeMap::new();
        let mut textures = BTreeMap::new();
        for object in effect.objects.iter().flatten() {
            let Some(raw_name) = object.name.as_ref() else {
                continue;
            };
            let name = String::from_utf8_lossy(raw_name.as_bytes()).into_owned();
            match &object.body {
                ObjectBody::ConstantBuffer(cb) if object.kind == CBUFFER => {
                    let trimmed = name.trim_start_matches('$').to_owned();
                    cbuffers.entry(trimmed).or_insert(cb);
                }
                ObjectBody::Sampler(sampler) => {
                    samplers.entry(name).or_insert((false, sampler));
                }
                ObjectBody::SamplerCmp(sampler) => {
                    samplers.entry(name).or_insert((true, sampler));
                }
                ObjectBody::Texture(texture) => {
                    textures.entry(name).or_insert(texture.ttype);
                }
                _ => {}
            }
        }
        Self {
            cbuffers,
            samplers,
            textures,
        }
    }
}

fn annotate_hlsl(base: &str, effect: &Effect, input_layouts: &[&InputLayout]) -> String {
    let index = EffectIndex::build(effect);
    let mut out = String::with_capacity(base.len() + 256);
    let mut in_main = false;
    for line in base.split_inclusive('\n') {
        let (body, ending) = match line.strip_suffix('\n') {
            Some(stripped) => (stripped, "\n"),
            None => (line, ""),
        };
        if !in_main && body.starts_with("void main(") {
            in_main = true;
            if !input_layouts.is_empty() {
                for comment in input_comments(body, input_layouts) {
                    let sanitized = sanitize_comment(&comment);
                    out.push_str(&sanitized);
                    out.push('\n');
                }
            }
            out.push_str(line);
            continue;
        }
        if !in_main && !body.starts_with(' ') && body.ends_with(';') {
            if let Some(comment) = packed_comment(body, effect, &index) {
                let sanitized = sanitize_comment(&comment);
                let _ = write!(out, "{body} // {sanitized}{ending}");
                continue;
            }
            if let Some(comment) = sampler_comment(body, &index) {
                let sanitized = sanitize_comment(&comment);
                let _ = write!(out, "{body} // {sanitized}{ending}");
                continue;
            }
        }
        out.push_str(line);
    }
    out
}

fn packed_comment(line: &str, effect: &Effect, index: &EffectIndex<'_>) -> Option<String> {
    let (lhs, rhs) = line.split_once(" : register(")?;
    if !rhs.starts_with('c') {
        return None;
    }
    let ident = lhs.split_whitespace().last()?.split('[').next()?;
    let (cb_name, slot_text) = ident.split_once("__packed")?;
    let slot: u16 = slot_text.parse().ok()?;
    let cb = index.cbuffers.get(cb_name)?;
    let mut matched: Vec<&Variable> = cb
        .variables
        .iter()
        .filter(|var| {
            var.attr & PACKED != 0
                && var.offset / 4 == slot
                && (var.type_info >> 20) <= 1
                && var.name.as_ref().is_some_and(|n| !n.as_bytes().is_empty())
        })
        .collect();
    if matched.is_empty() {
        return None;
    }
    matched.sort_by_key(|var| var.offset);
    let mut parts = Vec::with_capacity(matched.len());
    for var in matched {
        let Some(lanes) = packed_lanes(var) else {
            continue;
        };
        let Some(name) = var.name.as_ref() else {
            continue;
        };
        let var_name = sanitize_comment(&String::from_utf8_lossy(name.as_bytes()));
        let ty = sanitize_comment(&effect.variable_type(var));
        parts.push(format!(".{lanes}={var_name} ({ty})"));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn packed_lanes(var: &Variable) -> Option<&'static str> {
    let first = usize::from(var.offset % 4);
    let count = match var.ctype {
        2 => 1,
        3 => usize::try_from((var.type_info >> 4) & 0xf)
            .unwrap_or(1)
            .max(1),
        _ => usize::from(var.size).clamp(1, 4),
    };
    "xyzw"
        .get(first..(first + count).min(4))
        .filter(|s| !s.is_empty())
}

fn sampler_comment(line: &str, index: &EffectIndex<'_>) -> Option<String> {
    if !line.starts_with("sampler") {
        return None;
    }
    let (lhs, rhs) = line.split_once(" : register(")?;
    if !rhs.starts_with('s') {
        return None;
    }
    let ident = lhs.split_whitespace().last()?.split('[').next()?;
    let (ss_name, tex_name) = ident.split_once("__")?;
    if ss_name.is_empty() || tex_name.is_empty() {
        return None;
    }
    let sampler_desc = match index.samplers.get(ss_name) {
        Some(&(is_cmp, sampler)) => {
            format!(
                "sampler={} ({})",
                sanitize_comment(ss_name),
                sanitize_comment(&format_sampler(is_cmp, sampler))
            )
        }
        None => format!("sampler={}", sanitize_comment(ss_name)),
    };
    let texture_desc = match index.textures.get(tex_name) {
        Some(&ttype) => format!(
            "texture={} ({})",
            sanitize_comment(tex_name),
            sanitize_comment(&texture_type_name(ttype))
        ),
        None => format!("texture={}", sanitize_comment(tex_name)),
    };
    Some(format!("{sampler_desc}, {texture_desc}"))
}

fn format_sampler(is_cmp: bool, sampler: &Sampler) -> String {
    let filter = match sampler.filter {
        0 => "point".to_owned(),
        6 => "linear_mip_point".to_owned(),
        7 => "linear".to_owned(),
        8 => "anisotropic".to_owned(),
        other => other.to_string(),
    };
    let u = address_name(sampler.address_u);
    let v = address_name(sampler.address_v);
    let w = address_name(sampler.address_w);
    let addr = if u == v && v == w {
        u
    } else {
        format!("{u}/{v}/{w}")
    };
    if is_cmp {
        format!(
            "cmp={:?}, filter={filter}, address={addr}",
            crate::shader::ComparisonFunc::of(sampler.cmp_func)
        )
    } else {
        format!("filter={filter}, address={addr}")
    }
}

fn address_name(value: u8) -> String {
    match value {
        0 => "wrap".to_owned(),
        2 => "clamp".to_owned(),
        3 => "border".to_owned(),
        other => other.to_string(),
    }
}

fn texture_type_name(ttype: u8) -> String {
    match ttype {
        0 => "TT_UNDEFINED".to_owned(),
        1 => "TT_1D".to_owned(),
        2 => "TT_2D".to_owned(),
        3 => "TT_3D".to_owned(),
        4 => "TT_1DARRAY".to_owned(),
        5 => "TT_2DARRAY".to_owned(),
        6 => "TT_CUBE".to_owned(),
        7 => "TT_CUBEARRAY".to_owned(),
        8 => "TT_2DMS".to_owned(),
        9 => "TT_2DMSARRAY".to_owned(),
        other => format!("TT_{other}"),
    }
}

fn input_comments(main_line: &str, input_layouts: &[&InputLayout]) -> Vec<String> {
    let Some(start) = main_line.find('(') else {
        return Vec::new();
    };
    let Some(end) = main_line.rfind(')') else {
        return Vec::new();
    };
    let params = &main_line[start + 1..end];
    let mut lines = Vec::new();
    for param in params.split(", ") {
        if !param.starts_with("in ") {
            continue;
        }
        let Some((lhs, sem_raw)) = param.split_once(" : ") else {
            continue;
        };
        let Some(reg) = lhs.split_whitespace().last() else {
            continue;
        };
        let sem_clean = sem_raw.strip_suffix("_centroid").unwrap_or(sem_raw);
        let sem_upper = sem_clean.to_ascii_uppercase();
        let mut seen = BTreeSet::new();
        let mut matches = Vec::new();
        for layout in input_layouts {
            for element in &layout.elements {
                let Some(sname) = element.sname.as_ref() else {
                    continue;
                };
                let sname_str = String::from_utf8_lossy(sname.as_bytes());
                if vertex_input_semantic(&sname_str, element.sindex) != sem_upper {
                    continue;
                }
                let fmt = format_element(element.format, element.count);
                let key = (fmt.clone(), element.offset, layout.stride, element.instance);
                if seen.insert(key) {
                    matches.push(format!(
                        "format={fmt}, offset={}, stride={}, instance={}",
                        element.offset, layout.stride, element.instance
                    ));
                }
            }
        }
        if !matches.is_empty() {
            lines.push(format!(
                "//   {} ({}): {}",
                sanitize_comment(reg),
                sanitize_comment(sem_raw),
                sanitize_comment(&matches.join("; "))
            ));
        }
    }
    if lines.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::with_capacity(lines.len() + 1);
    result.push("// inputs:".to_owned());
    result.extend(lines);
    result
}

fn format_element(format: u8, count: u8) -> String {
    let base = match Format::from_ief(format) {
        Some(Format::F32) => "F32".to_owned(),
        Some(Format::F16) => "F16".to_owned(),
        Some(Format::S16) => "S16".to_owned(),
        Some(Format::U16) => "U16".to_owned(),
        Some(Format::S16N) => "S16N".to_owned(),
        Some(Format::U16N) => "U16N".to_owned(),
        Some(Format::S8) => "S8".to_owned(),
        Some(Format::U8) => "U8".to_owned(),
        Some(Format::S8N) => "S8N".to_owned(),
        Some(Format::U8N) => "U8N".to_owned(),
        Some(Format::Scmp3N) => "SCMP3N".to_owned(),
        Some(Format::Ucmp3N) => "UCMP3N".to_owned(),
        Some(Format::U8NL) => "U8NL".to_owned(),
        Some(Format::Color4N) => "COLOR4N".to_owned(),
        None => format!("IEF_{format}"),
    };
    format!("{base}x{count}")
}

fn sanitize_comment(text: &str) -> String {
    let mut out: String = text
        .chars()
        .map(|ch| if ch.is_ascii_control() { ' ' } else { ch })
        .collect();
    // Neutralize any trailing backslash (even before trailing whitespace) so preprocessor line
    // splicing cannot merge the following HLSL line into a single-line `//` comment.
    while let Some(prefix) = out.trim_end().strip_suffix('\\') {
        let idx = prefix.len();
        out.replace_range(idx..=idx, " ");
    }
    out
}
