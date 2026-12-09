//! Structured emitter and keyframe summary tree inspector for effect resources:
//! `rEffectList` (`.efl`), `rEffectProvider` (`.epv`), `rEffectAnim` (`.ean`),
//! `rEffect2D` (`.e2d`), and `rEffectStrip` (`.efs`), with clickable linked texture, model,
//! animation, and sub-effect jumps.

use super::{JumpTarget, SelectionKey, jump_to_key, resource_key_of};
use crate::content::Selected;
use crate::state::State;
use crate::ux::{ErrorBanner, Severity};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::effect_2d::{Effect2D, GeneratorRecord, Life, MoveRecord, Particle};
use ddon_client::effect_anim::EffectAnim;
use ddon_client::effect_list::{EffectList, Record};
use ddon_client::effect_provider::EffectProvider;
use ddon_client::effect_strip::EffectStrip;
use eframe::egui::{ScrollArea, Ui};

/// One node in the structured effect summary tree.
#[derive(Debug, Clone)]
pub struct EffectNode {
    /// Node heading shown in the tree.
    pub title: String,
    /// Detail summary line.
    pub detail: String,
    /// Linked client resources referenced by this node (clickable jumps).
    pub links: Vec<JumpTarget>,
    /// Child nodes (emitters, keyframes, patterns, parts).
    pub children: Vec<Self>,
}

/// Parsed effect inspector model.
#[derive(Debug, Clone)]
pub struct EffectInspect {
    /// Resource class name.
    pub class: String,
    /// Top-level summary line.
    pub summary: String,
    /// Deduplicated quick-jump links across the entire effect file.
    pub all_links: Vec<JumpTarget>,
    /// Hierarchical emitter/keyframe summary tree.
    pub nodes: Vec<EffectNode>,
}

/// Parses an effect resource (`rEffectList`, `rEffectProvider`, `rEffectAnim`, `rEffect2D`,
/// `rEffectStrip`) into a structured [`EffectInspect`] summary tree.
///
/// # Errors
///
/// Returns an explanation when the class is unsupported or the bytes fail to read.
pub fn inspect(class: &str, bytes: &[u8]) -> Result<EffectInspect, String> {
    match class {
        "rEffectList" => inspect_efl(bytes),
        "rEffectProvider" => inspect_epv(bytes),
        "rEffectAnim" => inspect_ean(bytes),
        "rEffect2D" => inspect_e2d(bytes),
        "rEffectStrip" => inspect_efs(bytes),
        other => Err(format!("unsupported effect class {other}")),
    }
}

fn inspect_efl(bytes: &[u8]) -> Result<EffectInspect, String> {
    let efl = EffectList::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let EffectList::V20120306(header) = efl else {
        return Err("rEffectList version has no layout here".to_owned());
    };
    let mut all_links = Vec::new();
    let emitters: Vec<EffectNode> = header
        .params
        .index
        .iter()
        .enumerate()
        .map(|(idx, entry)| build_efl_emitter_node(idx, entry))
        .collect();
    let mut record_nodes = Vec::new();
    let mut keyframe_count = 0usize;
    for placed in &header.params.records {
        let (kind_name, detail, is_kf, links) = summarize_efl_record(&placed.record);
        if is_kf {
            keyframe_count += 1;
        }
        extend_unique_links(&mut all_links, &links);
        record_nodes.push(EffectNode {
            title: format!("{kind_name} @ {:#x}", placed.offset),
            detail,
            links,
            children: Vec::new(),
        });
    }
    let nodes = vec![
        EffectNode {
            title: format!("Emitters ({})", emitters.len()),
            detail: format!(
                "base_fps={:.1}, joints={}, unit_gen={}, unit_move={}",
                header.base_fps,
                header.params.joints.len(),
                header.unit_generator_type,
                header.unit_move_type
            ),
            links: Vec::new(),
            children: emitters,
        },
        EffectNode {
            title: format!(
                "Parameter & Keyframe Records ({}, {} keyframe blocks)",
                record_nodes.len(),
                keyframe_count
            ),
            detail: "typed records and keyframe tracks in buffer order".to_owned(),
            links: Vec::new(),
            children: record_nodes,
        },
    ];
    let summary = format!(
        "rEffectList: {:.1} fps, {} emitters, {} joints, {} records ({} keyframe tracks), {} linked resources",
        header.base_fps,
        header.params.index.len(),
        header.params.joints.len(),
        header.params.records.len(),
        keyframe_count,
        all_links.len()
    );
    Ok(EffectInspect {
        class: "rEffectList".to_owned(),
        summary,
        all_links,
        nodes,
    })
}

fn build_efl_emitter_node(idx: usize, entry: &ddon_client::effect_list::Index) -> EffectNode {
    let children = vec![
        leaf_node(
            "Generator",
            format!(
                "type={} joint={} offset={:#x}",
                entry.life.generator_type, entry.generator.joint_index, entry.generator.offset
            ),
        ),
        leaf_node(
            "Particle",
            format!(
                "type={} alt={} offset={:#x}",
                entry.particle.particle_type,
                entry.moves.particle_alternative_flag,
                entry.particle.offset
            ),
        ),
        leaf_node(
            "Life",
            format!(
                "type={} offset={:#x}",
                entry.life.life_type, entry.life.offset
            ),
        ),
        leaf_node(
            "Move",
            format!(
                "type={} offset={:#x}",
                entry.moves.move_type, entry.moves.offset
            ),
        ),
    ];
    EffectNode {
        title: format!("Emitter #{idx}"),
        detail: format!(
            "gen={} particle={} life={} move={}",
            entry.life.generator_type,
            entry.particle.particle_type,
            entry.life.life_type,
            entry.moves.move_type
        ),
        links: Vec::new(),
        children,
    }
}

fn summarize_efl_record(record: &Record) -> (&'static str, String, bool, Vec<JumpTarget>) {
    let mut links = Vec::new();
    let (name, detail, is_kf) = match record {
        Record::Unknown { bytes } => ("Unknown", format!("{} bytes", bytes.len()), false),
        Record::KeyframesU32(kf) => ("KeyframesU32", format!("{} keys", kf.keys.len()), true),
        Record::KeyframesF32(kf) => ("KeyframesF32", format!("{} keys", kf.keys.len()), true),
        Record::KeyframesColor(kf) => ("KeyframesColor", format!("{} keys", kf.keys.len()), true),
        Record::KeyframesVector3(kf) => {
            ("KeyframesVector3", format!("{} keys", kf.keys.len()), true)
        }
        other => {
            if let Ok(val) = serde_json::to_value(other) {
                collect_efl_links_from_json(&val, &mut links);
            }
            let variant = variant_name(other);
            (variant, format!("{} linked resources", links.len()), false)
        }
    };
    (name, detail, is_kf, links)
}

fn variant_name(record: &Record) -> &'static str {
    let dbg = format!("{record:?}");
    let head = dbg.split(['(', '{', ' ']).next().unwrap_or("Record");
    match head {
        "Generator" => "Generator",
        "UnitGenerator" => "UnitGenerator",
        "Life" => "Life",
        "Move" => "Move",
        "Joint" => "Joint",
        "Billboard" => "Billboard",
        "Model" => "ModelParticle",
        "Polygon" => "PolygonParticle",
        "Line" => "LineParticle",
        "Screen" => "ScreenParticle",
        _ => "EffectRecord",
    }
}

fn collect_efl_links_from_json(value: &serde_json::Value, links: &mut Vec<JumpTarget>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, val) in map {
                let class = if key.contains("texture") {
                    Some(("rTexture", "tex"))
                } else if key.contains("model") {
                    Some(("rModel", "mod"))
                } else if key.contains("anim") {
                    Some(("rEffectAnim", "ean"))
                } else if key.contains("strip") {
                    Some(("rEffectStrip", "efs"))
                } else if key.contains("effect_list") || key.contains("efl") {
                    Some(("rEffectList", "efl"))
                } else if key.contains("sound") {
                    Some(("rSoundRequest", "srqr"))
                } else {
                    None
                };
                if let Some((res_class, role)) = class {
                    extract_string_targets(val, res_class, role, links);
                } else {
                    collect_efl_links_from_json(val, links);
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_efl_links_from_json(item, links);
            }
        }
        _ => {}
    }
}

fn extract_string_targets(
    val: &serde_json::Value,
    class: &str,
    role: &str,
    links: &mut Vec<JumpTarget>,
) {
    match val {
        serde_json::Value::String(s) => {
            if let Some(key) = resource_key_of(class, s) {
                links.push(JumpTarget {
                    label: format!("{role}: {s}"),
                    key,
                });
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                extract_string_targets(item, class, role, links);
            }
        }
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(text)) = map.get("text")
                && let Some(key) = resource_key_of(class, text)
            {
                links.push(JumpTarget {
                    label: format!("{role}: {text}"),
                    key,
                });
            }
        }
        _ => {}
    }
}

fn inspect_epv(bytes: &[u8]) -> Result<EffectInspect, String> {
    let epv = EffectProvider::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let EffectProvider::V20(info) = epv else {
        return Err("rEffectProvider version has no layout here".to_owned());
    };
    let mut all_links = Vec::new();
    let mut nodes = Vec::new();
    for (idx, group) in info.effect_indices.0.iter().enumerate() {
        let mut children = Vec::new();
        for (e_idx, elem) in group.elements.0.iter().enumerate() {
            let mut links = Vec::new();
            for list_path in &elem.effect_lists.0 {
                let text = String::from_utf8_lossy(list_path.as_bytes()).into_owned();
                if let Some(key) = resource_key_of("rEffectList", &text) {
                    links.push(JumpTarget {
                        label: format!("efl: {text}"),
                        key,
                    });
                }
            }
            let e2d_text = String::from_utf8_lossy(elem.effect_2d.as_bytes()).into_owned();
            if let Some(key) = resource_key_of("rEffect2D", &e2d_text) {
                links.push(JumpTarget {
                    label: format!("e2d: {e2d_text}"),
                    key,
                });
            }
            extend_unique_links(&mut all_links, &links);
            children.push(EffectNode {
                title: format!("Element #{e_idx}"),
                detail: format!(
                    "res_type={} eff_type={} joint={} pos=({:.1}, {:.1}, {:.1}) alpha={:.2}",
                    elem.resource_type,
                    elem.effect_type,
                    elem.joint_no,
                    elem.position.0[0].0,
                    elem.position.0[1].0,
                    elem.position.0[2].0,
                    elem.alpha_scale.0
                ),
                links,
                children: Vec::new(),
            });
        }
        nodes.push(EffectNode {
            title: format!("EffectIndex #{idx} ({} elements)", children.len()),
            detail: String::new(),
            links: Vec::new(),
            children,
        });
    }
    if !info.mot_syncs.0.is_empty() {
        nodes.push(leaf_node(
            "Motion Syncs",
            format!("{} motion-synchronized triggers", info.mot_syncs.0.len()),
        ));
    }
    if !info.events.0.is_empty() {
        nodes.push(leaf_node(
            "Events",
            format!("{} event entries", info.events.0.len()),
        ));
    }
    let summary = format!(
        "rEffectProvider: {} indices, {} mot_syncs, {} events, {} linked effects",
        info.effect_indices.0.len(),
        info.mot_syncs.0.len(),
        info.events.0.len(),
        all_links.len()
    );
    Ok(EffectInspect {
        class: "rEffectProvider".to_owned(),
        summary,
        all_links,
        nodes,
    })
}

fn inspect_ean(bytes: &[u8]) -> Result<EffectInspect, String> {
    let ean = EffectAnim::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let EffectAnim::V20120224(anim) = ean else {
        return Err("rEffectAnim version has no layout here".to_owned());
    };
    let mut total_pats = 0usize;
    let mut nodes = Vec::new();
    for (idx, seq) in anim.sequences.iter().enumerate() {
        total_pats += seq.pats.len();
        let children: Vec<EffectNode> = seq
            .pats
            .iter()
            .enumerate()
            .map(|(p_idx, pat)| {
                leaf_node(
                    &format!("Pattern #{p_idx}"),
                    format!(
                        "rect=({}, {}, {}x{}) uv=({:.3}, {:.3})..({:.3}, {:.3})",
                        pat.u, pat.v, pat.w, pat.h, pat.u0, pat.v0, pat.u1, pat.v1
                    ),
                )
            })
            .collect();
        nodes.push(EffectNode {
            title: format!("Sequence #{idx} ({} patterns)", seq.pats.len()),
            detail: format!(
                "anim_flag={:#x} center=({}, {})",
                seq.index.default_anim_flag,
                seq.index.default_pat_center[0],
                seq.index.default_pat_center[1]
            ),
            links: Vec::new(),
            children,
        });
    }
    let summary = format!(
        "rEffectAnim: {} sequences, {total_pats} patterns (option_flag={:#x})",
        anim.sequences.len(),
        anim.option_flag
    );
    Ok(EffectInspect {
        class: "rEffectAnim".to_owned(),
        summary,
        all_links: Vec::new(),
        nodes,
    })
}

fn inspect_e2d(bytes: &[u8]) -> Result<EffectInspect, String> {
    let e2d = Effect2D::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Effect2D::V20120306(header) = e2d else {
        return Err("rEffect2D version has no layout here".to_owned());
    };
    let mut all_links = Vec::new();
    let mut nodes = Vec::new();
    for (idx, entry) in header.params.entries.iter().enumerate() {
        let gen_kind = match &entry.generator {
            GeneratorRecord::Single(_) => "Single",
            GeneratorRecord::Loop(_) => "Loop",
        };
        let (part_kind, mut links) = match &entry.particle {
            Particle::Sprite(sprite) => {
                let mut ls = Vec::new();
                if let Ok(val) = serde_json::to_value(sprite) {
                    collect_efl_links_from_json(&val, &mut ls);
                }
                ("Sprite", ls)
            }
            Particle::Model(model) => {
                let mut ls = Vec::new();
                if let Ok(val) = serde_json::to_value(model) {
                    collect_efl_links_from_json(&val, &mut ls);
                }
                ("Model", ls)
            }
        };
        let life_kind = match &entry.life {
            Life::None => "None",
            Life::FrameAlpha(_) => "FrameAlpha",
            Life::FrameColor(_) => "FrameColor",
            Life::CurveframeAlpha(_) => "CurveframeAlpha",
            Life::CurveframeColor(_) => "CurveframeColor",
        };
        let move_kind = match &entry.moves {
            MoveRecord::None => "None",
            MoveRecord::Add(_) => "Add",
            MoveRecord::Mul(_) => "Mul",
        };
        extend_unique_links(&mut all_links, &links);
        let children = vec![
            leaf_node("Generator", gen_kind.to_owned()),
            leaf_node("Particle", part_kind.to_owned()),
            leaf_node("Life", life_kind.to_owned()),
            leaf_node("Move", move_kind.to_owned()),
        ];
        links.dedup_by(|a, b| a.key == b.key);
        nodes.push(EffectNode {
            title: format!("2D Emitter #{idx}"),
            detail: format!(
                "gen={gen_kind} particle={part_kind} life={life_kind} move={move_kind}"
            ),
            links,
            children,
        });
    }
    let summary = format!(
        "rEffect2D: {:.1} fps, {} emitters, {} linked resources",
        header.base_fps.0,
        header.params.entries.len(),
        all_links.len()
    );
    Ok(EffectInspect {
        class: "rEffect2D".to_owned(),
        summary,
        all_links,
        nodes,
    })
}

fn inspect_efs(bytes: &[u8]) -> Result<EffectInspect, String> {
    let efs = EffectStrip::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let EffectStrip::V20080912(strip) = efs else {
        return Err("rEffectStrip version has no layout here".to_owned());
    };
    let nodes: Vec<EffectNode> = strip
        .params
        .0
        .iter()
        .enumerate()
        .map(|(idx, part)| {
            leaf_node(
                &format!("Strip Part #{idx}"),
                format!(
                    "{} vertices, {} triangles",
                    part.vertices.len(),
                    part.indices.len()
                ),
            )
        })
        .collect();
    let summary = format!(
        "rEffectStrip: {} parts, {} joints, {} vertices, {} indices",
        strip.params.0.len(),
        strip.joint_num,
        strip.total_vertex_num,
        strip.total_index_num
    );
    Ok(EffectInspect {
        class: "rEffectStrip".to_owned(),
        summary,
        all_links: Vec::new(),
        nodes,
    })
}

fn leaf_node(title: &str, detail: String) -> EffectNode {
    EffectNode {
        title: title.to_owned(),
        detail,
        links: Vec::new(),
        children: Vec::new(),
    }
}

fn extend_unique_links(dest: &mut Vec<JumpTarget>, src: &[JumpTarget]) {
    for target in src {
        if !dest.iter().any(|existing| existing.key == target.key) {
            dest.push(target.clone());
        }
    }
}

/// Interactive state for the effect inspector.
#[derive(Default)]
pub struct EffectState {
    key: Option<SelectionKey>,
    /// Parsed effect tree or refusal.
    pub parsed: Option<Result<EffectInspect, String>>,
}

impl EffectState {
    /// Ensures the cached effect tree matches `selected`.
    pub fn ensure(&mut self, selected: &Selected) {
        let key = SelectionKey::of(selected);
        if self.key.as_ref() == Some(&key) && self.parsed.is_some() {
            return;
        }
        let parsed = match &selected.bytes {
            Err(why) => Err(why.clone()),
            Ok(bytes) => inspect(selected.entry.class, bytes),
        };
        self.key = Some(key);
        self.parsed = Some(parsed);
    }
}

/// Draws the effect inspector pane for `.efl`/`.epv`/`.ean`/`.e2d`/`.efs`.
pub fn tab(state: &mut State, eff_state: &mut EffectState, ui: &mut Ui) {
    let Some(selected) = state.selected.clone() else {
        ui.label("No record selected");
        return;
    };
    eff_state.ensure(&selected);
    let parsed = match &eff_state.parsed {
        None => return drop(ui.spinner()),
        Some(Err(why)) => {
            ErrorBanner::show(ui, Severity::Error, &format!("Effect refused: {why}"));
            return;
        }
        Some(Ok(parsed)) => parsed.clone(),
    };
    ui.strong(&parsed.summary);
    let mut jump: Option<ResourceKey> = None;
    if !parsed.all_links.is_empty() {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Linked resources:");
            for link in &parsed.all_links {
                if ui.small_button(format!("-> {}", link.label)).clicked() {
                    jump = Some(link.key.clone());
                }
            }
        });
    }
    ui.separator();
    ScrollArea::vertical()
        .id_salt("effect_tree")
        .show(ui, |ui| {
            for (idx, node) in parsed.nodes.iter().enumerate() {
                draw_node(ui, node, idx, &mut jump);
            }
        });
    if let Some(key) = jump {
        let _ = jump_to_key(state, &key);
    }
}

fn draw_node(ui: &mut Ui, node: &EffectNode, salt: usize, jump: &mut Option<ResourceKey>) {
    if node.children.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.strong(&node.title);
            if !node.detail.is_empty() {
                ui.monospace(&node.detail);
            }
            for link in &node.links {
                if ui.small_button(format!("-> {}", link.label)).clicked() {
                    *jump = Some(link.key.clone());
                }
            }
        });
    } else {
        ui.push_id(salt, |ui| {
            ui.collapsing(&node.title, |ui| {
                if !node.detail.is_empty() {
                    ui.weak(&node.detail);
                }
                for link in &node.links {
                    if ui.small_button(format!("-> {}", link.label)).clicked() {
                        *jump = Some(link.key.clone());
                    }
                }
                for (child_idx, child) in node.children.iter().enumerate() {
                    draw_node(ui, child, child_idx, jump);
                }
            });
        });
    }
}
