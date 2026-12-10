//! Export a binary `rGUI` screen into an editable [`GuiDocument`].

use super::need::need_counters;
use super::pool_ref::PoolTracker;
use super::{
    ActionDoc, AlignmentValue, AnimationDoc, CameraSettingDoc, DOCUMENT_VERSION, ExtendDoc,
    FilterTextureDoc, FlowConditionsDoc, FlowDoc, FlowFunctionDoc, FlowProcessDoc, FlowSectionDoc,
    FontFilterDoc, GeneralResourceDoc, GuiDocument, GuiError, HeaderDoc, InitParamDoc, InstanceDoc,
    KeyDoc, KeyMode, KeyedParamDoc, LinkedDoc, NONE, ObjSequenceDoc, ObjectDoc, ParamType,
    ParamValueDoc, ResolvedPaths, ResourcesDoc, SequenceDoc, SwitchConditionDoc, SwitchOperatorDoc,
    TextureDoc, VERSION_21F13, VariableDoc, gui_class_pair,
};
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::gui::extend::Extend;
use ddon_client::gui::font_filters::{FontFilter, TextureRef};
use ddon_client::gui::sections::Sections;
use ddon_client::gui::values::Value;
use ddon_client::gui::{Gui, Screen};
use ddon_client::resolve::{Origin, Resolver};
use ddon_client::tbl2::types::F32;
use ddon_client::{Layout, Text};
use std::collections::{BTreeMap, BTreeSet};

/// Resolves a screen's resource references (`TEXTURE`, `FONT`, `MESSAGE`, `GUIRESOURCE`,
/// `GENERALRESOURCE`) through `resolver`.
#[must_use]
pub fn resolved_paths(resolver: &Resolver<'_>, key: &ResourceKey) -> ResolvedPaths {
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let tree = resolver.tree(key, &reading);
    let mut paths = ResolvedPaths::default();
    for node in &tree.children {
        let Some(edge) = &node.edge else {
            continue;
        };
        let label = match &node.origin {
            Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
                format!("{}:{}", archive.replace('\\', "/"), node.key)
            }
            Origin::Loose { file } => format!("loose:{file}"),
            Origin::RunTimeOnly { holder } => format!("runtime:{holder}"),
            Origin::Absent { .. } => format!("missing:{}", node.key),
        };
        match *edge {
            Edge::GuiTexture { id } => {
                paths.textures.insert(id, label);
            }
            Edge::GuiFont { id } => {
                paths.fonts.insert(id, label);
            }
            Edge::GuiMessage { id } => {
                paths.messages.insert(id, label);
            }
            Edge::GuiResource { id } => {
                paths.gui_resources.insert(id, label);
            }
            Edge::GuiGeneral { id, dti } => {
                paths.general_resources.insert((id, dti), label);
            }
            _ => {}
        }
    }
    paths
}

/// Exports raw `.gui` bytes into an editable [`GuiDocument`].
///
/// # Errors
///
/// Returns [`GuiError`] if the file does not parse or uses an unknown `rGUI` version.
pub fn export_document(
    bytes: &[u8],
    layout: Layout,
    resolved: Option<&ResolvedPaths>,
) -> Result<GuiDocument, GuiError> {
    let screen = match Gui::read(bytes, layout)? {
        Gui::V21f13(screen) => screen,
        Gui::Unknown { version, .. } => return Err(GuiError::UnsupportedVersion(version)),
    };
    Ok(export_screen(&screen, layout, resolved))
}

/// Builds a [`GuiDocument`] from a parsed [`Screen`].
pub(super) fn export_screen(
    screen: &Screen,
    layout: Layout,
    resolved: Option<&ResolvedPaths>,
) -> GuiDocument {
    let sections = &screen.sections;
    let pool_refs = PoolTracker::compute(sections);
    let empty_resolved = ResolvedPaths::default();
    let resolved = resolved.unwrap_or(&empty_resolved);

    let header = HeaderDoc {
        attr: screen.attr,
        update_time: screen.update_time,
        instance_id: screen.instance_id,
        flow_id: screen.flow_id,
        variable_id: screen.variable_id,
        start_instance_index: screen.start_instance_index,
        start_flow_index: screen.start_flow_index,
        vertex_buffer_size: screen.vertex_buffer_size,
        base_z: screen.base_z,
        framerate_mode: screen.framerate_mode,
        language_setting_no: screen.language_setting_no,
        view_size: screen.view_size,
    };

    let resources = export_resources(sections, resolved);
    let animations = export_animations(sections, &pool_refs);
    let (instances, unlinked_instances) =
        export_instances(sections, screen.start_instance_index, &pool_refs);
    let flow = export_flow(sections, &pool_refs);
    let inst_exe_params = param_slice(
        sections,
        screen.inst_exe_param_offset,
        screen.inst_exe_param_num,
        &pool_refs,
    );

    GuiDocument {
        format_version: DOCUMENT_VERSION,
        class: Gui::CLASS.to_owned(),
        layout,
        version: VERSION_21F13,
        header,
        resources,
        animations,
        instances,
        unlinked_instances,
        flow,
        inst_exe_params,
        vertices: sections.vertices.clone(),
        absent: sections.absent.clone(),
        need_counters: Some(need_counters(screen)),
    }
}

fn opt_text(sections: &Sections, offset: u32) -> Option<Text> {
    if offset == NONE {
        None
    } else {
        sections.string(offset).map(Text::from)
    }
}

fn export_resources(sections: &Sections, resolved: &ResolvedPaths) -> ResourcesDoc {
    let textures = sections
        .textures
        .iter()
        .map(|tex| TextureDoc {
            id: tex.id,
            name: opt_text(sections, tex.name_offset),
            path: opt_text(sections, tex.path_offset),
            resolved: resolved.textures.get(&tex.id).cloned(),
            rtype: tex.rtype,
            resize: tex.resize,
            rect: [tex.l, tex.t, tex.r, tex.b],
            clamp: tex.clamp,
            inv_size: tex.inv_size,
        })
        .collect();
    let linked = |list: &[ddon_client::gui::resources::Linked], map: &BTreeMap<u32, String>| {
        list.iter()
            .map(|entry| LinkedDoc {
                id: entry.id,
                path: opt_text(sections, entry.path_offset),
                resolved: map.get(&entry.id).cloned(),
            })
            .collect()
    };
    let general_resources = sections
        .general_resources
        .iter()
        .map(|general| {
            let (class, dti_id) = gui_class_pair(general.dti_id);
            GeneralResourceDoc {
                id: general.id,
                class,
                dti_id,
                path: opt_text(sections, general.path_offset),
                resolved: resolved
                    .general_resources
                    .get(&(general.id, general.dti_id))
                    .cloned(),
            }
        })
        .collect();

    ResourcesDoc {
        textures,
        fonts: linked(&sections.fonts, &resolved.fonts),
        messages: linked(&sections.messages, &resolved.messages),
        gui_resources: linked(&sections.gui_resources, &resolved.gui_resources),
        general_resources,
        font_filters: export_font_filters(sections),
        camera_settings: export_camera_settings(sections),
    }
}

fn export_font_filters(sections: &Sections) -> Vec<FontFilterDoc> {
    let filter_tex = |tex: TextureRef| {
        let (class, dti_id) = if tex.dti_id == NONE {
            (None, None)
        } else {
            let (name, explicit) = gui_class_pair(tex.dti_id);
            (Some(name), explicit)
        };
        FilterTextureDoc {
            class,
            dti_id,
            path: opt_text(sections, tex.path_offset),
        }
    };
    sections
        .font_filters
        .iter()
        .map(|filter| match *filter {
            FontFilter::Border(border) => FontFilterDoc::Border(border),
            FontFilter::GradationOverlay(overlay) => FontFilterDoc::GradationOverlay {
                id: overlay.id,
                texture: filter_tex(overlay.texture),
            },
            FontFilter::Shadow(shadow) => FontFilterDoc::Shadow(shadow),
            FontFilter::TextureBlend(blend) => FontFilterDoc::TextureBlend {
                id: blend.id,
                blend_type: blend.blend_type,
                texture: filter_tex(blend.texture),
            },
            FontFilter::Empty { padding } => FontFilterDoc::Empty { padding },
        })
        .collect()
}

fn export_camera_settings(sections: &Sections) -> Vec<CameraSettingDoc> {
    sections
        .camera_settings
        .iter()
        .map(|cam| CameraSettingDoc {
            id: cam.id,
            name: opt_text(sections, cam.name_offset),
            near_plane: cam.near_plane,
            far_plane: cam.far_plane,
            camera_pos: cam.camera_pos,
            target_pos: cam.target_pos,
            camera_up: cam.camera_up,
        })
        .collect()
}

fn export_animations(sections: &Sections, pool_refs: &PoolTracker) -> Vec<AnimationDoc> {
    sections
        .animations
        .iter()
        .map(|anim| {
            let seq_start = usize::try_from(anim.sequence_index).unwrap_or(usize::MAX);
            let seq_end = seq_start.saturating_add(usize::from(anim.sequence_num));
            let seqs = sections
                .sequences
                .get(seq_start..seq_end)
                .unwrap_or_default();
            let seq_names: Vec<Option<Text>> = seqs
                .iter()
                .map(|seq| opt_text(sections, seq.name_offset))
                .collect();
            let sequences = seqs
                .iter()
                .map(|seq| SequenceDoc {
                    id: seq.id,
                    name: opt_text(sections, seq.name_offset),
                    frame_count: seq.frame_count,
                })
                .collect();

            let obj_start = usize::try_from(anim.object_index).unwrap_or(usize::MAX);
            let obj_end = obj_start.saturating_add(usize::from(anim.object_num));
            let mut visited = BTreeSet::new();
            let objects = if anim.object_num > 0 {
                collect_object_siblings(
                    sections,
                    anim.object_index,
                    obj_start..obj_end,
                    &seq_names,
                    pool_refs,
                    &mut visited,
                )
            } else {
                Vec::new()
            };
            let mut unlinked_objects = Vec::new();
            for idx in obj_start..obj_end.min(sections.objects.len()) {
                if !visited.contains(&idx) {
                    unlinked_objects.push(build_object_doc(
                        sections,
                        idx,
                        &seq_names,
                        pool_refs,
                        Vec::new(),
                    ));
                }
            }

            AnimationDoc {
                id: anim.id,
                name: opt_text(sections, anim.name_offset),
                sequences,
                objects,
                unlinked_objects,
            }
        })
        .collect()
}

fn collect_object_siblings(
    sections: &Sections,
    first: u32,
    allowed: std::ops::Range<usize>,
    seq_names: &[Option<Text>],
    pool_refs: &PoolTracker,
    visited: &mut BTreeSet<usize>,
) -> Vec<ObjectDoc> {
    let mut result = Vec::new();
    let mut cur = first;
    while cur != NONE {
        let Ok(idx) = usize::try_from(cur) else {
            break;
        };
        if !allowed.contains(&idx) || !visited.insert(idx) {
            break;
        }
        let Some(obj) = sections.objects.get(idx) else {
            break;
        };
        let children = collect_object_siblings(
            sections,
            obj.child_index,
            allowed.clone(),
            seq_names,
            pool_refs,
            visited,
        );
        result.push(build_object_doc(
            sections, idx, seq_names, pool_refs, children,
        ));
        cur = obj.next_index;
    }
    result
}

fn build_object_doc(
    sections: &Sections,
    idx: usize,
    seq_names: &[Option<Text>],
    pool_refs: &PoolTracker,
    children: Vec<ObjectDoc>,
) -> ObjectDoc {
    let obj = &sections.objects[idx];
    let (class, dti_id) = gui_class_pair(obj.dti_id);
    let init_params = init_param_slice(
        sections,
        obj.init_param_index,
        u32::from(obj.init_param_num),
        pool_refs,
    );
    let obj_seq_start = usize::try_from(obj.obj_sequence_index).unwrap_or(usize::MAX);
    let sequences = seq_names
        .iter()
        .enumerate()
        .filter_map(|(q, seq_name)| {
            let os = sections.obj_sequences.get(obj_seq_start.checked_add(q)?)?;
            Some(ObjSequenceDoc {
                sequence: seq_name.clone(),
                attr: os.attr,
                loop_start: os.loop_start,
                frame_count: os.frame_count,
                init_params: init_param_slice(
                    sections,
                    os.init_param_index,
                    u32::from(os.init_param_num),
                    pool_refs,
                ),
                params: param_slice(sections, os.param_index, u32::from(os.param_num), pool_refs),
            })
        })
        .collect();
    let extend = if obj.extend_data_offset == NONE {
        None
    } else {
        sections.extend(obj.extend_data_offset).map(extend_to_doc)
    };
    ObjectDoc {
        id: obj.id,
        name: opt_text(sections, obj.name_offset),
        class,
        dti_id,
        init_params,
        sequences,
        extend,
        children,
    }
}

fn export_instances(
    sections: &Sections,
    start_instance_index: u32,
    pool_refs: &PoolTracker,
) -> (Vec<InstanceDoc>, Vec<InstanceDoc>) {
    let mut visited = BTreeSet::new();
    let instances =
        collect_instance_siblings(sections, start_instance_index, pool_refs, &mut visited);
    let mut unlinked = Vec::new();
    for idx in 0..sections.instances.len() {
        if !visited.contains(&idx) {
            unlinked.push(build_instance_doc(sections, idx, pool_refs, Vec::new()));
        }
    }
    (instances, unlinked)
}

fn collect_instance_siblings(
    sections: &Sections,
    first: u32,
    pool_refs: &PoolTracker,
    visited: &mut BTreeSet<usize>,
) -> Vec<InstanceDoc> {
    let mut result = Vec::new();
    let mut cur = first;
    while cur != NONE {
        let Ok(idx) = usize::try_from(cur) else {
            break;
        };
        if idx >= sections.instances.len() || !visited.insert(idx) {
            break;
        }
        let inst = &sections.instances[idx];
        let children = collect_instance_siblings(sections, inst.child_index, pool_refs, visited);
        result.push(build_instance_doc(sections, idx, pool_refs, children));
        cur = inst.next_index;
    }
    result
}

fn build_instance_doc(
    sections: &Sections,
    idx: usize,
    pool_refs: &PoolTracker,
    children: Vec<InstanceDoc>,
) -> InstanceDoc {
    let inst = &sections.instances[idx];
    let (class, dti_id) = gui_class_pair(inst.dti_id);
    let extend = if inst.extend_data_offset == NONE {
        None
    } else {
        sections.extend(inst.extend_data_offset).map(extend_to_doc)
    };
    InstanceDoc {
        id: inst.id,
        attr: inst.attr,
        name: opt_text(sections, inst.name_offset),
        class,
        dti_id,
        init_params: init_param_slice(
            sections,
            inst.init_param_index,
            inst.init_param_num,
            pool_refs,
        ),
        extend,
        children,
    }
}

fn extend_to_doc(block: &Extend) -> ExtendDoc {
    match block {
        Extend::ChildAnimationRoot(root) => ExtendDoc::ChildAnimationRoot {
            animation_id: root.animation_id,
        },
        Extend::TextureSet(set) => ExtendDoc::TextureSet(set.clone()),
        Extend::AnimControl(ctrl) => ExtendDoc::AnimControl(ctrl.clone()),
        Extend::HermiteCurve(curve) => {
            let mut bytes = Vec::with_capacity(64);
            for lane in curve.x.0.iter().chain(curve.y.0.iter()) {
                bytes.extend_from_slice(&lane.0.to_le_bytes());
            }
            ExtendDoc::Unknown(bytes)
        }
        Extend::Unknown(bytes) => ExtendDoc::Unknown(bytes.clone()),
    }
}

fn export_flow(sections: &Sections, pool_refs: &PoolTracker) -> FlowSectionDoc {
    let flows = sections
        .flows
        .iter()
        .map(|flow| FlowDoc {
            id: flow.id,
            flow_type: flow.flow_type,
            attr: flow.attr,
            name: opt_text(sections, flow.name_offset),
            next_index: flow.next_index,
        })
        .collect();
    let flow_processes = sections
        .flow_processes
        .iter()
        .map(|proc| FlowProcessDoc {
            is_loop: proc.is_loop,
            loop_start: proc.loop_start,
            total_frame: proc.total_frame,
            action_num: proc.action_num,
            end_condition_type: proc.end_condition_type,
            end_condition_param: proc.end_condition_param,
            next_index: proc.next_index,
            action_index: proc.action_index,
            params: param_slice(sections, proc.param_index, proc.param_num, pool_refs),
        })
        .collect();
    let conditions = |list: &[ddon_client::gui::flow::FlowConditions]| -> Vec<FlowConditionsDoc> {
        list.iter()
            .map(|c| FlowConditionsDoc {
                condition_num: c.condition_num,
                condition_index: c.condition_index,
            })
            .collect()
    };
    let flow_functions = sections
        .flow_functions
        .iter()
        .map(|f| FlowFunctionDoc {
            start_index: f.start_index,
            next_index: f.next_index,
        })
        .collect();
    let actions = sections
        .actions
        .iter()
        .map(|a| ActionDoc {
            action_type: a.action_type,
            object_index: a.object_index,
            substitution_index: a.substitution_index,
            prop_name: opt_text(sections, a.prop_name_offset),
        })
        .collect();
    FlowSectionDoc {
        flows,
        flow_processes,
        flow_inputs: conditions(&sections.flow_inputs),
        flow_switches: conditions(&sections.flow_switches),
        flow_functions,
        actions,
        input_conditions: sections
            .input_conditions
            .iter()
            .map(|c| c.next_index)
            .collect(),
        switch_operators: export_switch_operators(sections),
        switch_conditions: export_switch_conditions(sections),
        variables: export_variables(sections),
    }
}

fn export_switch_operators(sections: &Sections) -> Vec<SwitchOperatorDoc> {
    sections
        .switch_operators
        .iter()
        .map(|op| SwitchOperatorDoc {
            value: op.value,
            operator_type: op.operator_type,
            object_index: op.object_index,
        })
        .collect()
}

fn export_switch_conditions(sections: &Sections) -> Vec<SwitchConditionDoc> {
    sections
        .switch_conditions
        .iter()
        .map(|c| SwitchConditionDoc {
            condition_type: c.condition_type,
            operator_num: c.operator_num,
            next_index: c.next_index,
            operator_index: c.operator_index,
        })
        .collect()
}

fn export_variables(sections: &Sections) -> Vec<VariableDoc> {
    sections
        .variables
        .iter()
        .map(|v| {
            let (class, dti_id) = gui_class_pair(v.dti_id);
            VariableDoc {
                id: v.id,
                is_loop_value: v.is_loop_value,
                name: opt_text(sections, v.name_offset),
                class,
                dti_id,
                init: v.init,
                min: v.min,
                max: v.max,
            }
        })
        .collect()
}

fn init_param_slice(
    sections: &Sections,
    first: u32,
    count: u32,
    pool_refs: &PoolTracker,
) -> Vec<InitParamDoc> {
    let Ok(start) = usize::try_from(first) else {
        return Vec::new();
    };
    let Ok(len) = usize::try_from(count) else {
        return Vec::new();
    };
    let Some(slice) = sections.init_params.get(start..start.saturating_add(len)) else {
        return Vec::new();
    };
    slice
        .iter()
        .enumerate()
        .map(|(offset, param)| InitParamDoc {
            name: opt_text(sections, param.prop_name_offset),
            param_type: ParamType::from_raw(param.param_type),
            value: value_at_doc(sections, param.param_type, &param.value, 0),
            pool_ref: pool_refs.init_refs.get(start + offset).copied(),
        })
        .collect()
}

fn param_slice(
    sections: &Sections,
    first: u32,
    count: u32,
    pool_refs: &PoolTracker,
) -> Vec<KeyedParamDoc> {
    let Ok(start) = usize::try_from(first) else {
        return Vec::new();
    };
    let Ok(len) = usize::try_from(count) else {
        return Vec::new();
    };
    let Some(slice) = sections.params.get(start..start.saturating_add(len)) else {
        return Vec::new();
    };
    slice
        .iter()
        .enumerate()
        .map(|(offset, param)| {
            let key_start = usize::try_from(param.frame_offset).unwrap_or(usize::MAX);
            let key_end = key_start.saturating_add(usize::from(param.key_num));
            let keys_raw = sections.keys.get(key_start..key_end).unwrap_or_default();
            let inline_value = match param.value {
                Value::Inline(word) => Some(word),
                _ => None,
            };
            let keys = keys_raw
                .iter()
                .enumerate()
                .map(|(k_idx, key)| {
                    let value = if inline_value.is_some() {
                        None
                    } else {
                        Some(value_at_doc(
                            sections,
                            param.param_type,
                            &param.value,
                            k_idx,
                        ))
                    };
                    let (curve, curve_offset) =
                        if key.mode == ddon_client::gui::extend::MODE_HERMITE2 {
                            match sections.extend(key.curve_offset) {
                                Some(Extend::HermiteCurve(c)) => (Some(*c), None),
                                _ => (None, Some(key.curve_offset)),
                            }
                        } else {
                            (None, (key.curve_offset != 0).then_some(key.curve_offset))
                        };
                    KeyDoc {
                        frame: key.frame,
                        mode: KeyMode::from_raw(key.mode),
                        value,
                        curve,
                        curve_offset,
                    }
                })
                .collect();
            KeyedParamDoc {
                name: opt_text(sections, param.prop_name_offset),
                param_type: ParamType::from_raw(param.param_type),
                parent_id: param.parent_id,
                inline_value,
                keys,
                pool_ref: pool_refs.param_refs.get(start + offset).copied(),
            }
        })
        .collect()
}

fn value_at_doc(sections: &Sections, param_type: u8, value: &Value, at: usize) -> ParamValueDoc {
    match value {
        Value::Bools(values) => ParamValueDoc::Bool(values.get(at).is_some_and(|b| b.0)),
        Value::Floats(values) => ParamValueDoc::Float(values.get(at).copied().unwrap_or(F32(0.0))),
        Value::Ints(values) => {
            let word = values.get(at).copied().unwrap_or(0);
            if param_type == ParamType::String.to_raw()
                && let Some(text) = opt_text(sections, word.cast_unsigned())
            {
                ParamValueDoc::Text(text)
            } else {
                ParamValueDoc::Int(i64::from(word))
            }
        }
        Value::Vectors(values) => {
            ParamValueDoc::Vector(values.get(at).map_or([F32(0.0); 4], |a| a.0))
        }
        Value::Inline(word) => {
            if param_type == ParamType::InitBool.to_raw() && *word <= 1 {
                ParamValueDoc::Bool(*word != 0)
            } else if param_type == ParamType::InitInt.to_raw() {
                ParamValueDoc::Int(i64::from(word.cast_signed()))
            } else {
                ParamValueDoc::Int(i64::from(*word))
            }
        }
        Value::ControlPoint(cp) => ParamValueDoc::Alignment(AlignmentValue {
            horizontal: cp.horizontal,
            vertical: cp.vertical,
        }),
        Value::TextLayout(tl) => ParamValueDoc::Alignment(AlignmentValue {
            horizontal: tl.horizontal,
            vertical: tl.vertical,
        }),
    }
}
