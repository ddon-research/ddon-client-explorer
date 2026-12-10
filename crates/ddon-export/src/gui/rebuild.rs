//! Full structural rebuild of a [`Screen`] from an editable [`GuiDocument`].

use super::import::{StringTable, compile_keyed_values, compile_single_value, count_u32, overflow};
use super::need::is_drawable_object;
use super::{
    AnimationDoc, ExtendDoc, FlowSectionDoc, GuiDocument, GuiError, InitParamDoc, InstanceDoc,
    KeyedParamDoc, NONE, ObjectDoc, SequenceDoc, resolve_dti,
};
use ddon_client::gui::Screen;
use ddon_client::gui::extend::{ChildAnimationRoot, Extend, offsets as extend_offsets};
use ddon_client::gui::flow::{
    Action, Flow, FlowConditions, FlowFunction, FlowProcess, InputCondition, SwitchCondition,
    SwitchOperator, Variable,
};
use ddon_client::gui::font_filters::{FontFilter, GradationOverlay, TextureBlend, TextureRef};
use ddon_client::gui::records::{
    Animation, InitParam, Instance, Key, ObjSequence, Object, Param, Sequence,
};
use ddon_client::gui::resources::{CameraSetting, GeneralResource, Linked, Texture};
use ddon_client::gui::sections::Sections;

/// Rebuilds a [`Screen`] from `doc` with contiguous runs, pools, strings, and counters.
pub(super) fn rebuild_screen(doc: &GuiDocument) -> Result<Screen, GuiError> {
    let mut strings = StringTable::default();
    let mut sections = Sections {
        vertices: doc.vertices.clone(),
        absent: doc.absent.clone(),
        ..Sections::default()
    };
    let mut extend_owners = Vec::new();
    let mut extend_blocks = Vec::new();

    rebuild_resources(&doc.resources, &mut sections, &mut strings)?;
    for anim_doc in &doc.animations {
        emit_animation(
            anim_doc,
            &mut sections,
            &mut strings,
            &mut extend_blocks,
            &mut extend_owners,
        )?;
    }

    let start_instance_index = if doc.instances.is_empty() {
        doc.header.start_instance_index
    } else {
        0
    };
    emit_instance_siblings(
        &doc.instances,
        &mut sections,
        &mut strings,
        &mut extend_blocks,
        &mut extend_owners,
    )?;
    for unlinked in &doc.unlinked_instances {
        emit_instance_siblings(
            std::slice::from_ref(unlinked),
            &mut sections,
            &mut strings,
            &mut extend_blocks,
            &mut extend_owners,
        )?;
    }

    rebuild_flow(
        &doc.flow,
        &mut sections,
        &mut strings,
        &mut extend_blocks,
        &mut extend_owners,
    )?;

    let inst_exe_param_offset = count_u32(sections.params.len(), "instExeParamOffset")?;
    let inst_exe_param_num = count_u32(doc.inst_exe_params.len(), "instExeParamNum")?;
    for param in &doc.inst_exe_params {
        emit_keyed_param(
            param,
            &mut sections,
            &mut strings,
            &mut extend_blocks,
            &mut extend_owners,
        )?;
    }

    let starts = extend_offsets(&extend_blocks)?;
    for owner in extend_owners {
        let offset = starts[owner.block_index];
        match owner.target {
            ExtendTarget::Object(idx) => sections.objects[idx].extend_data_offset = offset,
            ExtendTarget::Instance(idx) => sections.instances[idx].extend_data_offset = offset,
            ExtendTarget::Key(idx) => sections.keys[idx].curve_offset = offset,
        }
    }
    sections.extend_data = extend_blocks;
    sections.strings = strings.into_vec();

    Ok(Screen {
        attr: doc.header.attr,
        update_time: doc.header.update_time,
        instance_id: doc.header.instance_id,
        flow_id: doc.header.flow_id,
        variable_id: doc.header.variable_id,
        start_instance_index,
        inst_exe_param_num,
        vertex_buffer_size: doc.header.vertex_buffer_size,
        base_z: doc.header.base_z,
        framerate_mode: doc.header.framerate_mode,
        language_setting_no: doc.header.language_setting_no,
        view_size: doc.header.view_size,
        start_flow_index: doc.header.start_flow_index,
        inst_exe_param_offset,
        sections,
    })
}

fn emit_animation(
    anim_doc: &AnimationDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
    extend_blocks: &mut Vec<Extend>,
    extend_owners: &mut Vec<ExtendOwner>,
) -> Result<(), GuiError> {
    let name_offset = strings.intern(anim_doc.name.as_ref())?;
    let sequence_index = count_u32(sections.sequences.len(), "sequenceIndex")?;
    for seq in &anim_doc.sequences {
        let seq_name = strings.intern(seq.name.as_ref())?;
        sections.sequences.push(Sequence {
            id: seq.id,
            frame_count: seq.frame_count,
            name_offset: seq_name,
        });
    }
    let object_index = count_u32(sections.objects.len(), "objectIndex")?;
    let mut drawable_count: u16 = 0;
    let mut anim_param_count: u16 = 0;
    let mut object_count: u16 = 0;
    let mut emit_ctx = ObjectEmitCtx {
        seq_defs: &anim_doc.sequences,
        sections,
        strings,
        extend_blocks,
        extend_owners,
        drawable_count: &mut drawable_count,
        anim_param_count: &mut anim_param_count,
        object_count: &mut object_count,
    };
    emit_object_siblings(&anim_doc.objects, &mut emit_ctx)?;
    for unlinked in &anim_doc.unlinked_objects {
        emit_object_siblings(std::slice::from_ref(unlinked), &mut emit_ctx)?;
    }
    let sequence_num =
        u16::try_from(anim_doc.sequences.len()).map_err(|_| overflow("sequenceNum"))?;
    sections.animations.push(Animation {
        id: anim_doc.id,
        object_num: object_count,
        sequence_num,
        drawable_object_num: drawable_count,
        animate_param_num: anim_param_count,
        object_index,
        name_offset,
        sequence_index,
    });
    Ok(())
}

enum ExtendTarget {
    Object(usize),
    Instance(usize),
    Key(usize),
}

struct ExtendOwner {
    block_index: usize,
    target: ExtendTarget,
}

struct ObjectEmitCtx<'a> {
    seq_defs: &'a [SequenceDoc],
    sections: &'a mut Sections,
    strings: &'a mut StringTable,
    extend_blocks: &'a mut Vec<Extend>,
    extend_owners: &'a mut Vec<ExtendOwner>,
    drawable_count: &'a mut u16,
    anim_param_count: &'a mut u16,
    object_count: &'a mut u16,
}

fn emit_object_siblings(
    siblings: &[ObjectDoc],
    ctx: &mut ObjectEmitCtx<'_>,
) -> Result<u32, GuiError> {
    let mut first = NONE;
    let mut prev_idx: Option<usize> = None;
    for obj in siblings {
        let idx = ctx.sections.objects.len();
        let idx_u32 = count_u32(idx, "object index")?;
        if first == NONE {
            first = idx_u32;
        }
        if let Some(prev) = prev_idx {
            ctx.sections.objects[prev].next_index = idx_u32;
        }
        prev_idx = Some(idx);

        let dti_id = resolve_dti(&obj.class, obj.dti_id)?;
        let name_offset = ctx.strings.intern(obj.name.as_ref())?;
        let init_param_index = count_u32(ctx.sections.init_params.len(), "initParamIndex")?;
        let init_param_num =
            u8::try_from(obj.init_params.len()).map_err(|_| overflow("initParamNum"))?;
        for param in &obj.init_params {
            emit_init_param(param, ctx.sections, ctx.strings)?;
        }

        let obj_sequence_index = count_u32(ctx.sections.obj_sequences.len(), "objSequenceIndex")?;
        let obj_anim_params = emit_obj_sequences(obj, ctx)?;
        let animate_param_num =
            u8::try_from(obj_anim_params).map_err(|_| overflow("OBJECT::animateParamNum"))?;
        *ctx.anim_param_count = ctx
            .anim_param_count
            .checked_add(obj_anim_params)
            .ok_or_else(|| overflow("ANIMATION::animateParamNum"))?;
        *ctx.object_count = ctx
            .object_count
            .checked_add(1)
            .ok_or_else(|| overflow("ANIMATION::objectNum"))?;
        if is_drawable_object(dti_id) {
            *ctx.drawable_count = ctx
                .drawable_count
                .checked_add(1)
                .ok_or_else(|| overflow("ANIMATION::drawableObjectNum"))?;
        }
        if let Some(ext) = &obj.extend {
            let block_index = ctx.extend_blocks.len();
            ctx.extend_blocks.push(doc_to_extend(ext));
            ctx.extend_owners.push(ExtendOwner {
                block_index,
                target: ExtendTarget::Object(idx),
            });
        }
        ctx.sections.objects.push(Object {
            id: obj.id,
            init_param_num,
            animate_param_num,
            next_index: NONE,
            child_index: NONE,
            name_offset,
            dti_id,
            init_param_index,
            obj_sequence_index,
            extend_data_offset: NONE,
        });
        let child_index = emit_object_siblings(&obj.children, ctx)?;
        ctx.sections.objects[idx].child_index = child_index;
    }
    Ok(first)
}

fn emit_obj_sequences(obj: &ObjectDoc, ctx: &mut ObjectEmitCtx<'_>) -> Result<u16, GuiError> {
    let mut obj_anim_params: u16 = 0;
    for (q, seq_def) in ctx.seq_defs.iter().enumerate() {
        let seq_doc = obj.sequences.get(q);
        let seq_init_index = count_u32(ctx.sections.init_params.len(), "initParamIndex")?;
        let seq_init_num = match seq_doc {
            Some(sd) => {
                for p in &sd.init_params {
                    emit_init_param(p, ctx.sections, ctx.strings)?;
                }
                u8::try_from(sd.init_params.len()).map_err(|_| overflow("initParamNum"))?
            }
            None => 0,
        };
        let param_index = count_u32(ctx.sections.params.len(), "paramIndex")?;
        let param_num = match seq_doc {
            Some(sd) => {
                for p in &sd.params {
                    emit_keyed_param(
                        p,
                        ctx.sections,
                        ctx.strings,
                        ctx.extend_blocks,
                        ctx.extend_owners,
                    )?;
                }
                u8::try_from(sd.params.len()).map_err(|_| overflow("paramNum"))?
            }
            None => 0,
        };
        obj_anim_params = obj_anim_params
            .checked_add(u16::from(param_num))
            .ok_or_else(|| overflow("animateParamNum"))?;
        let frame_count = seq_doc.map_or_else(
            || u16::try_from(seq_def.frame_count).unwrap_or(u16::MAX),
            |sd| sd.frame_count,
        );
        ctx.sections.obj_sequences.push(ObjSequence {
            attr: seq_doc.map_or(0, |sd| sd.attr),
            init_param_num: seq_init_num,
            param_num,
            loop_start: seq_doc.map_or(0, |sd| sd.loop_start),
            frame_count,
            init_param_index: seq_init_index,
            param_index,
        });
    }
    Ok(obj_anim_params)
}

fn emit_instance_siblings(
    siblings: &[InstanceDoc],
    sections: &mut Sections,
    strings: &mut StringTable,
    extend_blocks: &mut Vec<Extend>,
    extend_owners: &mut Vec<ExtendOwner>,
) -> Result<u32, GuiError> {
    let mut first = NONE;
    let mut prev_idx: Option<usize> = None;
    for inst in siblings {
        let idx = sections.instances.len();
        let idx_u32 = count_u32(idx, "instance index")?;
        if first == NONE {
            first = idx_u32;
        }
        if let Some(prev) = prev_idx {
            sections.instances[prev].next_index = idx_u32;
        }
        prev_idx = Some(idx);

        let dti_id = resolve_dti(&inst.class, inst.dti_id)?;
        let name_offset = strings.intern(inst.name.as_ref())?;
        let init_param_index = count_u32(sections.init_params.len(), "initParamIndex")?;
        let init_param_num = count_u32(inst.init_params.len(), "initParamNum")?;
        for param in &inst.init_params {
            emit_init_param(param, sections, strings)?;
        }
        if let Some(ext) = &inst.extend {
            let block_index = extend_blocks.len();
            extend_blocks.push(doc_to_extend(ext));
            extend_owners.push(ExtendOwner {
                block_index,
                target: ExtendTarget::Instance(idx),
            });
        }
        sections.instances.push(Instance {
            id: inst.id,
            attr: inst.attr,
            next_index: NONE,
            child_index: NONE,
            init_param_num,
            name_offset,
            dti_id,
            init_param_index,
            extend_data_offset: NONE,
        });
        let child_index = emit_instance_siblings(
            &inst.children,
            sections,
            strings,
            extend_blocks,
            extend_owners,
        )?;
        sections.instances[idx].child_index = child_index;
    }
    Ok(first)
}

fn rebuild_resources(
    res: &super::ResourcesDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
) -> Result<(), GuiError> {
    for tex in &res.textures {
        sections.textures.push(Texture {
            id: tex.id,
            rtype: tex.rtype,
            resize: tex.resize,
            l: tex.rect[0],
            t: tex.rect[1],
            r: tex.rect[2],
            b: tex.rect[3],
            clamp: tex.clamp,
            inv_size: tex.inv_size,
            path_offset: strings.intern(tex.path.as_ref())?,
            name_offset: strings.intern(tex.name.as_ref())?,
        });
    }
    for font in &res.fonts {
        sections.fonts.push(Linked {
            id: font.id,
            path_offset: strings.intern(font.path.as_ref())?,
        });
    }
    for msg in &res.messages {
        sections.messages.push(Linked {
            id: msg.id,
            path_offset: strings.intern(msg.path.as_ref())?,
        });
    }
    for gui in &res.gui_resources {
        sections.gui_resources.push(Linked {
            id: gui.id,
            path_offset: strings.intern(gui.path.as_ref())?,
        });
    }
    for general in &res.general_resources {
        sections.general_resources.push(GeneralResource {
            id: general.id,
            dti_id: resolve_dti(&general.class, general.dti_id)?,
            path_offset: strings.intern(general.path.as_ref())?,
        });
    }
    rebuild_font_filters(&res.font_filters, sections, strings)?;
    for cam in &res.camera_settings {
        sections.camera_settings.push(CameraSetting {
            id: cam.id,
            near_plane: cam.near_plane,
            far_plane: cam.far_plane,
            camera_pos: cam.camera_pos,
            target_pos: cam.target_pos,
            camera_up: cam.camera_up,
            name_offset: strings.intern(cam.name.as_ref())?,
        });
    }
    Ok(())
}

fn rebuild_font_filters(
    filters: &[super::FontFilterDoc],
    sections: &mut Sections,
    strings: &mut StringTable,
) -> Result<(), GuiError> {
    let make_ref = |tex: &super::FilterTextureDoc,
                    strings: &mut StringTable|
     -> Result<TextureRef, GuiError> {
        Ok(TextureRef {
            dti_id: match &tex.class {
                Some(cls) => resolve_dti(cls, tex.dti_id)?,
                None => NONE,
            },
            path_offset: strings.intern(tex.path.as_ref())?,
        })
    };
    for filter in filters {
        let converted = match filter {
            super::FontFilterDoc::Border(b) => FontFilter::Border(*b),
            super::FontFilterDoc::GradationOverlay { id, texture } => {
                FontFilter::GradationOverlay(GradationOverlay {
                    id: *id,
                    texture: make_ref(texture, strings)?,
                })
            }
            super::FontFilterDoc::Shadow(s) => FontFilter::Shadow(*s),
            super::FontFilterDoc::TextureBlend {
                id,
                blend_type,
                texture,
            } => FontFilter::TextureBlend(TextureBlend {
                id: *id,
                blend_type: *blend_type,
                texture: make_ref(texture, strings)?,
            }),
            super::FontFilterDoc::Empty { padding } => FontFilter::Empty { padding: *padding },
        };
        sections.font_filters.push(converted);
    }
    Ok(())
}

fn rebuild_flow(
    flow: &FlowSectionDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
    extend_blocks: &mut Vec<Extend>,
    extend_owners: &mut Vec<ExtendOwner>,
) -> Result<(), GuiError> {
    for f in &flow.flows {
        sections.flows.push(Flow {
            id: f.id,
            flow_type: f.flow_type,
            attr: f.attr,
            name_offset: strings.intern(f.name.as_ref())?,
            next_index: f.next_index,
        });
    }
    for p in &flow.flow_processes {
        let param_index = count_u32(sections.params.len(), "FLOW_PROCESS::paramIndex")?;
        let param_num = count_u32(p.params.len(), "FLOW_PROCESS::paramNum")?;
        for kp in &p.params {
            emit_keyed_param(kp, sections, strings, extend_blocks, extend_owners)?;
        }
        sections.flow_processes.push(FlowProcess {
            is_loop: p.is_loop,
            loop_start: p.loop_start,
            total_frame: p.total_frame,
            param_num,
            param_index,
            action_num: p.action_num,
            end_condition_type: p.end_condition_type,
            end_condition_param: p.end_condition_param,
            next_index: p.next_index,
            action_index: p.action_index,
        });
    }
    for c in &flow.flow_inputs {
        sections.flow_inputs.push(FlowConditions {
            condition_num: c.condition_num,
            condition_index: c.condition_index,
        });
    }
    for c in &flow.flow_switches {
        sections.flow_switches.push(FlowConditions {
            condition_num: c.condition_num,
            condition_index: c.condition_index,
        });
    }
    for f in &flow.flow_functions {
        sections.flow_functions.push(FlowFunction {
            start_index: f.start_index,
            next_index: f.next_index,
        });
    }
    for a in &flow.actions {
        sections.actions.push(Action {
            action_type: a.action_type,
            object_index: a.object_index,
            substitution_index: a.substitution_index,
            prop_name_offset: strings.intern(a.prop_name.as_ref())?,
        });
    }
    rebuild_flow_switches_and_vars(flow, sections, strings)
}

fn rebuild_flow_switches_and_vars(
    flow: &FlowSectionDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
) -> Result<(), GuiError> {
    for &next_index in &flow.input_conditions {
        sections
            .input_conditions
            .push(InputCondition { next_index });
    }
    for op in &flow.switch_operators {
        sections.switch_operators.push(SwitchOperator {
            value: op.value,
            operator_type: op.operator_type,
            object_index: op.object_index,
        });
    }
    for c in &flow.switch_conditions {
        sections.switch_conditions.push(SwitchCondition {
            condition_type: c.condition_type,
            operator_num: c.operator_num,
            next_index: c.next_index,
            operator_index: c.operator_index,
        });
    }
    for v in &flow.variables {
        sections.variables.push(Variable {
            id: v.id,
            is_loop_value: v.is_loop_value,
            name_offset: strings.intern(v.name.as_ref())?,
            dti_id: resolve_dti(&v.class, v.dti_id)?,
            init: v.init,
            min: v.min,
            max: v.max,
        });
    }
    Ok(())
}

fn emit_init_param(
    param: &InitParamDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
) -> Result<(), GuiError> {
    let prop_name_offset = strings.intern(param.name.as_ref())?;
    let value = compile_single_value(param.param_type, param.name.as_ref(), &param.value, strings)?;
    sections.init_params.push(InitParam {
        param_type: param.param_type.to_raw(),
        prop_name_offset,
        value,
    });
    Ok(())
}

fn emit_keyed_param(
    param: &KeyedParamDoc,
    sections: &mut Sections,
    strings: &mut StringTable,
    extend_blocks: &mut Vec<Extend>,
    extend_owners: &mut Vec<ExtendOwner>,
) -> Result<(), GuiError> {
    let prop_name_offset = strings.intern(param.name.as_ref())?;
    let frame_offset = count_u32(sections.keys.len(), "frameOffset")?;
    let key_num = u16::try_from(param.keys.len()).map_err(|_| overflow("keyNum"))?;
    let value = compile_keyed_values(param, strings)?;
    for key in &param.keys {
        let key_idx = sections.keys.len();
        let mode = key.mode.to_raw();
        if mode == ddon_client::gui::extend::MODE_HERMITE2
            && let Some(curve) = key.curve
        {
            let block_index = extend_blocks.len();
            extend_blocks.push(Extend::HermiteCurve(curve));
            extend_owners.push(ExtendOwner {
                block_index,
                target: ExtendTarget::Key(key_idx),
            });
        }
        sections.keys.push(Key {
            frame: key.frame,
            mode,
            curve_offset: key.curve_offset.unwrap_or(0),
        });
    }
    sections.params.push(Param {
        param_type: param.param_type.to_raw(),
        key_num,
        parent_id: param.parent_id,
        prop_name_offset,
        frame_offset,
        value,
    });
    Ok(())
}

fn doc_to_extend(ext: &ExtendDoc) -> Extend {
    match ext {
        ExtendDoc::ChildAnimationRoot { animation_id } => {
            Extend::ChildAnimationRoot(ChildAnimationRoot {
                animation_id: *animation_id,
            })
        }
        ExtendDoc::TextureSet(set) => Extend::TextureSet(set.clone()),
        ExtendDoc::AnimControl(ctrl) => Extend::AnimControl(ctrl.clone()),
        ExtendDoc::Unknown(bytes) => Extend::Unknown(bytes.clone()),
    }
}
