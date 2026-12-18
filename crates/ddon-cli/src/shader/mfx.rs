//! `shader mfx {inspect, export-json, import-json}`: inspect and round-trip `.mfx` effects.

use super::read_effect_file;
use crate::{Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::shader::{Effect, Object, ObjectBody, Shader, object_id};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The arguments of `shader mfx`.
#[derive(Args, Debug)]
pub(super) struct MfxArgs {
    #[command(subcommand)]
    command: MfxCommand,
}

#[derive(Subcommand, Debug)]
enum MfxCommand {
    /// List objects in an `.mfx` effect file with their kind, id, name, and compact summary.
    Inspect(InspectMfxArgs),
    /// Export an `.mfx` effect file (or a single named/indexed object) to JSON.
    ExportJson(ExportMfxJsonArgs),
    /// Import a full `.mfx` JSON or single-object JSON patch into an `.mfx` binary.
    ImportJson(ImportMfxJsonArgs),
}

#[derive(Args, Debug)]
struct InspectMfxArgs {
    /// The `.mfx` effect file to inspect.
    mfx: PathBuf,
    /// Filter objects by kind name (case-insensitive, e.g. `CBUFFER`, `TECHNIQUE`, `INPUTLAYOUT`).
    #[arg(long)]
    kind: Option<String>,
    /// Filter objects by case-insensitive substring match on object name.
    #[arg(long)]
    name: Option<String>,
    /// The layout the `.mfx` file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

#[derive(Args, Debug)]
struct ExportMfxJsonArgs {
    /// The `.mfx` effect file to export.
    mfx: PathBuf,
    /// The JSON file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Export only a single object, by numeric index or case-insensitive object name.
    #[arg(long)]
    object: Option<String>,
    /// The layout the `.mfx` file is in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

#[derive(Args, Debug)]
struct ImportMfxJsonArgs {
    /// Base `.mfx` effect file (verified free of opaque kept objects, used for single-object patches).
    mfx: PathBuf,
    /// Full `.mfx` JSON or single-object JSON to import.
    json: PathBuf,
    /// The `.mfx` binary file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// The layout of the base and output `.mfx` files.
    #[arg(long, default_value = "pc")]
    layout: Layout,
}

pub(super) fn run(args: &MfxArgs, out: &mut impl Write) -> Result<(), Failure> {
    match &args.command {
        MfxCommand::Inspect(args) => inspect(args, out),
        MfxCommand::ExportJson(args) => export_json(args, out),
        MfxCommand::ImportJson(args) => import_json(args, out),
    }
}

fn inspect(args: &InspectMfxArgs, out: &mut impl Write) -> Result<(), Failure> {
    let shader = read_effect_file(&args.mfx, args.layout)?;
    let effect = shader
        .effect()
        .ok_or_else(|| Failure::Refused(format!("{}: no parsed effect", args.mfx.display())))?;
    let name_needle = args.name.as_deref().map(str::to_ascii_lowercase);
    let mut rows = Vec::new();

    for (index, slot) in effect.objects.iter().enumerate() {
        let Some(object) = slot else {
            if name_needle.is_none()
                && args
                    .kind
                    .as_deref()
                    .is_none_or(|k| k.eq_ignore_ascii_case("null"))
            {
                rows.push(format!("{index}\tnull\t-\t-\t"));
            }
            continue;
        };
        let kind = object.kind_name().unwrap_or("other");
        if let Some(filter) = &args.kind
            && !kind.eq_ignore_ascii_case(filter)
        {
            continue;
        }
        let name = object
            .name
            .as_ref()
            .map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned());
        if let Some(needle) = &name_needle {
            let matches = name
                .as_deref()
                .is_some_and(|n| n.to_ascii_lowercase().contains(needle));
            if !matches {
                continue;
            }
        }
        let id = object.name.as_ref().map_or_else(
            || "-".to_owned(),
            |text| format!("{:#07x}", object_id(text.as_bytes())),
        );
        let display_name = name.as_deref().unwrap_or("-");
        let detail = object_detail(&object.body);
        rows.push(format!("{index}\t{kind}\t{id}\t{display_name}\t{detail}"));
    }

    writeln!(
        out,
        "effect\tshader_version={:#010x}\tobjects={}\tmatched={}",
        effect.shader_version,
        effect.objects.len(),
        rows.len()
    )?;
    for row in rows {
        writeln!(out, "{row}")?;
    }
    Ok(())
}

fn object_detail(body: &ObjectBody) -> String {
    match body {
        ObjectBody::InputLayout(il) => {
            format!("stride={} elements={}", il.stride, il.elements.len())
        }
        ObjectBody::ConstantBuffer(cb) => {
            format!(
                "vars={} words={}",
                cb.variables.len(),
                cb.initial_values.len()
            )
        }
        ObjectBody::Blend(blend) => {
            format!(
                "atc={} blend_enable={:#04x}",
                blend.atc_enable, blend.blend_enable
            )
        }
        ObjectBody::DepthStencil(ds) => {
            format!("depth={} stencil={}", ds.depth_enable, ds.stencil_enable)
        }
        ObjectBody::Structure(st) => format!("members={} size={}", st.members.len(), st.size),
        ObjectBody::Technique(tech) => format!("passes={}", tech.passes.len()),
        ObjectBody::Texture(tex) => format!("ttype={}", tex.ttype),
        ObjectBody::Sampler(samp) | ObjectBody::SamplerCmp(samp) => {
            format!("filter={} aniso={}", samp.filter, samp.max_aniso)
        }
        ObjectBody::Rasterizer(rast) => {
            format!("fill={} cull={}", rast.fill_mode, rast.cull_mode)
        }
        ObjectBody::Function(func) => format!(
            "locals={} objs={} deps={}",
            func.body.locals.len(),
            func.objects.len(),
            func.depends.len()
        ),
        ObjectBody::Kept(kept) => format!("kept({} bytes)", kept.bytes.len()),
    }
}

fn export_json(args: &ExportMfxJsonArgs, out: &mut impl Write) -> Result<(), Failure> {
    let shader = read_effect_file(&args.mfx, args.layout)?;
    let effect = shader
        .effect()
        .ok_or_else(|| Failure::Refused(format!("{}: no parsed effect", args.mfx.display())))?;

    if let Some(selector) = &args.object {
        let (index, object) = find_object(effect, selector, &args.mfx)?;
        if matches!(object.body, ObjectBody::Kept(_)) {
            return Err(Failure::Refused(format!(
                "{}: object {index} ({}) is kept as opaque bytes and cannot be exported to JSON",
                args.mfx.display(),
                object.kind_name().unwrap_or("other")
            )));
        }
        let json = serde_json::to_vec_pretty(object)
            .map_err(|error| Failure::Refused(format!("json export failed: {error}")))?;
        inputs::write(&args.out, &json).map_err(Failure::Output)?;
        writeln!(out, "exported object {index} to {}", args.out.display())?;
        return Ok(());
    }

    ensure_no_kept(effect, &args.mfx, args.layout)?;
    let json = serde_json::to_vec_pretty(&shader)
        .map_err(|error| Failure::Refused(format!("json export failed: {error}")))?;
    inputs::write(&args.out, &json).map_err(Failure::Output)?;
    writeln!(
        out,
        "exported {} objects to {}",
        effect.objects.len(),
        args.out.display()
    )?;
    Ok(())
}

fn import_json(args: &ImportMfxJsonArgs, out: &mut impl Write) -> Result<(), Failure> {
    if args.layout != Layout::Pc {
        return Err(Failure::Refused(format!(
            "shader mfx import-json only supports pc layout (got {})",
            args.layout
        )));
    }
    let mut base_shader = read_effect_file(&args.mfx, args.layout)?;
    let base_effect = base_shader
        .effect_mut()
        .ok_or_else(|| Failure::Refused(format!("{}: no parsed effect", args.mfx.display())))?;
    ensure_no_kept(base_effect, &args.mfx, args.layout)?;

    let json_bytes = std::fs::read(&args.json).map_err(Failure::Input)?;
    let value: serde_json::Value = serde_json::from_slice(&json_bytes).map_err(|error| {
        Failure::Refused(format!("{}: invalid JSON: {error}", args.json.display()))
    })?;
    let Some(map) = value.as_object() else {
        return Err(Failure::Refused(format!(
            "{}: expected a JSON object",
            args.json.display()
        )));
    };

    let (out_shader, mode_summary) = if map.contains_key("V33") || map.contains_key("Unknown") {
        let parsed: Shader = serde_json::from_slice(&json_bytes)
            .map_err(|error| Failure::Refused(format!("{}: {error}", args.json.display())))?;
        let Some(eff) = parsed.effect() else {
            return Err(Failure::Refused(format!(
                "{}: Unknown shader version kept as bytes cannot be imported",
                args.json.display()
            )));
        };
        ensure_no_kept(eff, &args.json, args.layout)?;
        let count = eff.objects.len();
        (parsed, format!("imported {count} objects"))
    } else if map.contains_key("shader_version") && map.contains_key("objects") {
        let parsed: Effect = serde_json::from_slice(&json_bytes)
            .map_err(|error| Failure::Refused(format!("{}: {error}", args.json.display())))?;
        ensure_no_kept(&parsed, &args.json, args.layout)?;
        let count = parsed.objects.len();
        (Shader::V33(parsed), format!("imported {count} objects"))
    } else if map.contains_key("kind") && map.contains_key("body") {
        let imported: Object = serde_json::from_slice(&json_bytes)
            .map_err(|error| Failure::Refused(format!("{}: {error}", args.json.display())))?;
        let slot = patch_matching_object(base_effect, imported, &args.json)?;
        (base_shader, format!("patched object {slot}"))
    } else {
        return Err(Failure::Refused(format!(
            "{}: JSON is neither a Shader/Effect document nor a single Object",
            args.json.display()
        )));
    };

    let binary = out_shader
        .write(args.layout)
        .map_err(|error| Failure::Refused(format!("{}: {error}", args.out.display())))?;
    let _ = Shader::read(&binary, args.layout).map_err(|error| {
        Failure::Refused(format!(
            "{}: emitted binary failed round-trip check: {error}",
            args.out.display()
        ))
    })?;
    inputs::write(&args.out, &binary).map_err(Failure::Output)?;
    writeln!(
        out,
        "{mode_summary} -> {} ({} bytes)",
        args.out.display(),
        binary.len()
    )?;
    Ok(())
}

fn ensure_no_kept(effect: &Effect, path: &Path, layout: Layout) -> Result<(), Failure> {
    if layout != Layout::Pc {
        return Err(Failure::Refused(format!(
            "{}: layout {layout} keeps PC-only objects as opaque bytes",
            path.display()
        )));
    }
    for (index, slot) in effect.objects.iter().enumerate() {
        if let Some(object) = slot
            && matches!(object.body, ObjectBody::Kept(_))
        {
            let name = object.name.as_ref().map_or_else(
                || "-".to_owned(),
                |n| String::from_utf8_lossy(n.as_bytes()).into_owned(),
            );
            return Err(Failure::Refused(format!(
                "{}: object {index} (`{name}`, kind {}) is kept as opaque bytes",
                path.display(),
                object.kind_name().unwrap_or("other")
            )));
        }
    }
    Ok(())
}

fn find_object<'a>(
    effect: &'a Effect,
    selector: &str,
    path: &Path,
) -> Result<(usize, &'a Object), Failure> {
    if let Ok(index) = selector.parse::<usize>() {
        let obj = effect.object(index).ok_or_else(|| {
            Failure::Refused(format!(
                "{}: no object at index {index} (count {})",
                path.display(),
                effect.objects.len()
            ))
        })?;
        return Ok((index, obj));
    }
    let matches: Vec<(usize, &Object)> = effect
        .objects
        .iter()
        .enumerate()
        .filter_map(|(index, slot)| {
            let obj = slot.as_ref()?;
            let name = obj.name.as_ref()?;
            String::from_utf8_lossy(name.as_bytes())
                .eq_ignore_ascii_case(selector)
                .then_some((index, obj))
        })
        .collect();
    match matches.as_slice() {
        [] => Err(Failure::Refused(format!(
            "{}: no object named `{selector}`",
            path.display()
        ))),
        &[only] => Ok(only),
        _ => {
            let details: Vec<String> = matches
                .iter()
                .map(|(index, obj)| {
                    let kind = obj.kind_name().unwrap_or("other");
                    let name = obj.name.as_ref().map_or_else(
                        || "-".to_owned(),
                        |n| String::from_utf8_lossy(n.as_bytes()).into_owned(),
                    );
                    format!("{index} ({kind} `{name}`)")
                })
                .collect();
            Err(Failure::Refused(format!(
                "{}: object `{selector}` is ambiguous ({} matches: {}); pass a numeric object index instead",
                path.display(),
                matches.len(),
                details.join(", ")
            )))
        }
    }
}

fn matching_object_slots(effect: &Effect, imported: &Object) -> Vec<usize> {
    if let Some(ref name) = imported.name {
        let exact: Vec<usize> = effect
            .objects
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                let existing = slot.as_ref()?;
                (existing.name.as_ref() == Some(name) && existing.kind == imported.kind)
                    .then_some(idx)
            })
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        let target_id = object_id(name.as_bytes());
        effect
            .objects
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                let existing = slot.as_ref()?;
                (existing.kind == imported.kind
                    && existing
                        .name
                        .as_ref()
                        .is_some_and(|n| object_id(n.as_bytes()) == target_id))
                .then_some(idx)
            })
            .collect()
    } else {
        effect
            .objects
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                let existing = slot.as_ref()?;
                (existing.name.is_none()
                    && existing.kind == imported.kind
                    && existing.hash == imported.hash
                    && existing.index == imported.index)
                    .then_some(idx)
            })
            .collect()
    }
}

fn patch_matching_object(
    effect: &mut Effect,
    imported: Object,
    json_path: &Path,
) -> Result<usize, Failure> {
    let display_name = imported.name.as_ref().map_or_else(
        || "<unnamed>".to_owned(),
        |n| String::from_utf8_lossy(n.as_bytes()).into_owned(),
    );
    let kind_name = imported.kind_name().unwrap_or("other");
    let candidates = matching_object_slots(effect, &imported);

    let idx = match candidates.as_slice() {
        [] => {
            return Err(Failure::Refused(format!(
                "{}: no matching object `{display_name}` (kind {kind_name}) in base .mfx",
                json_path.display()
            )));
        }
        &[only] => only,
        many => {
            let by_index: Vec<usize> = if imported.name.is_some() {
                many.iter()
                    .copied()
                    .filter(|&i| {
                        effect.objects[i]
                            .as_ref()
                            .is_some_and(|existing| existing.index == imported.index)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            if let &[only] = by_index.as_slice() {
                only
            } else {
                let slots: Vec<String> = many.iter().map(ToString::to_string).collect();
                return Err(Failure::Refused(format!(
                    "{}: object `{display_name}` (kind {kind_name}) is ambiguous ({} matching slots: {})",
                    json_path.display(),
                    many.len(),
                    slots.join(", ")
                )));
            }
        }
    };

    effect.objects[idx] = Some(imported);
    Ok(idx)
}
