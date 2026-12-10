//! `rGUI::loadEnd` and `rGUI::setData` allocation counters (`Need` counts and buffer sizes).

use ddon_client::dti::class_id;
use ddon_client::gui::Screen;
use ddon_client::gui::extend::Extend;
use ddon_client::gui::records::Object;
use ddon_client::gui::sections::Sections;
use ddon_client::gui::values::Value;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const NONE: u32 = u32::MAX;

/// Runtime allocation counters computed by `rGUI::setData` and `rGUI::loadEnd`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeedCounters {
    /// `mInstanceNullNeedNum`.
    pub instance_null: u32,
    /// `mInstanceScissorMaskNeedNum`.
    pub instance_scissor_mask: u32,
    /// `mInstanceAnimationNeedNum`.
    pub instance_animation: u32,
    /// `mInstanceAnimVariableNeedNum`.
    pub instance_anim_variable: u32,
    /// `mInstanceAnimControlNeedNum`.
    pub instance_anim_control: u32,
    /// `mGUIObjTextNeedNum`.
    pub obj_text: u32,
    /// `mGUIObjMessageNeedNum`.
    pub obj_message: u32,
    /// `mGUIObjChildAnimationRootNeedNum`.
    pub obj_child_animation_root: u32,
    /// `mGUIObjNullNeedNum`.
    pub obj_null: u32,
    /// `mGUIObjTextureSetNeedNum`.
    pub obj_texture_set: u32,
    /// `mGUIObjTextureNeedNum`.
    pub obj_texture: u32,
    /// `mGUIObjPolygonNeedNum`.
    pub obj_polygon: u32,
    /// `mGUIObjScissorMaskNeedNum`.
    pub obj_scissor_mask: u32,
    /// `mGUIObjColorAdjustNeedNum`.
    pub obj_color_adjust: u32,
    /// `mGUIObjRootNeedNum`.
    pub obj_root: u32,
    /// `mGUIVarIntNeedNum`.
    pub var_int: u32,
    /// `mGUIVarFloatNeedNum`.
    pub var_float: u32,
    /// `mCreateAnimationBufferSize`.
    pub create_animation_buffer_size: u32,
    /// `mObjRootNeedSetObjectBufferSize`.
    pub obj_root_need_set_object_buffer_size: u32,
}

/// Computes `rGUI::setData` and `rGUI::loadEnd` counters for `screen`'s local animations,
/// instances, and variables.
#[must_use]
pub fn need_counters(screen: &Screen) -> NeedCounters {
    let sections = &screen.sections;
    let mut counters = NeedCounters::default();
    let mut queue = count_instances(sections, &mut counters);
    count_variables(sections, &mut counters);

    let obj_child_root = class_id("cGUIObjChildAnimationRoot");
    let mut visited = BTreeSet::new();
    while let Some((inst_idx, resource_id, animation_id)) = queue.pop() {
        if resource_id != NONE || !visited.insert((inst_idx, animation_id)) {
            continue;
        }
        let Some(animation) = sections
            .animations
            .iter()
            .find(|anim| anim.id == animation_id)
        else {
            continue;
        };
        counters.create_animation_buffer_size = counters
            .create_animation_buffer_size
            .saturating_add(u32::from(animation.object_num) * 8);
        counters.obj_root_need_set_object_buffer_size = counters
            .obj_root_need_set_object_buffer_size
            .saturating_add(u32::from(animation.animate_param_num) * 0x18)
            .saturating_add(u32::from(animation.drawable_object_num) * 0x20 + 0x10);

        let obj_start = usize::try_from(animation.object_index).unwrap_or(usize::MAX);
        let obj_end = obj_start.saturating_add(usize::from(animation.object_num));
        let Some(objects) = sections.objects.get(obj_start..obj_end) else {
            continue;
        };
        for object in objects {
            count_object(object, &mut counters);
            if object.dti_id == obj_child_root
                && object.extend_data_offset != NONE
                && let Some(Extend::ChildAnimationRoot(child)) =
                    sections.extend(object.extend_data_offset)
            {
                queue.push((inst_idx, NONE, child.animation_id));
            }
        }
    }
    counters
}

fn count_instances(sections: &Sections, counters: &mut NeedCounters) -> Vec<(usize, u32, u32)> {
    let inst_null = class_id("cGUIInstNull");
    let inst_scissor = class_id("cGUIInstScissorMask");
    let inst_anim = class_id("cGUIInstAnimation");
    let inst_var = class_id("cGUIInstAnimVariable");
    let inst_ctrl = class_id("cGUIInstAnimControl");
    let mut queue = Vec::new();
    for (inst_idx, instance) in sections.instances.iter().enumerate() {
        match instance.dti_id {
            id if id == inst_null => counters.instance_null += 1,
            id if id == inst_scissor => counters.instance_scissor_mask += 1,
            id if id == inst_anim => counters.instance_animation += 1,
            id if id == inst_var => counters.instance_anim_variable += 1,
            id if id == inst_ctrl => counters.instance_anim_control += 1,
            _ => {}
        }
        let start = usize::try_from(instance.init_param_index).unwrap_or(usize::MAX);
        let end = start.saturating_add(usize::try_from(instance.init_param_num).unwrap_or(0));
        let Some(params) = sections.init_params.get(start..end) else {
            continue;
        };
        let mut resource_id = NONE;
        let mut animation_id = NONE;
        let mut registered = false;
        for param in params {
            let Some(name) = sections.string(param.prop_name_offset) else {
                continue;
            };
            if name == b"ResourceId"
                && let Some(val) = int_value(&param.value)
            {
                resource_id = val;
                registered = true;
            } else if name == b"AnimationId"
                && let Some(val) = int_value(&param.value)
            {
                animation_id = val;
                registered = true;
            }
        }
        if registered {
            queue.push((inst_idx, resource_id, animation_id));
        }
    }
    queue
}

fn count_variables(sections: &Sections, counters: &mut NeedCounters) {
    let var_int = class_id("cGUIVarInt");
    let var_float = class_id("cGUIVarFloat");
    for variable in &sections.variables {
        if variable.dti_id == var_int {
            counters.var_int += 1;
        } else if variable.dti_id == var_float {
            counters.var_float += 1;
        }
    }
}

fn count_object(object: &Object, counters: &mut NeedCounters) {
    type CounterSlot = fn(&mut NeedCounters) -> &mut u32;
    let table: [(&str, CounterSlot); 10] = [
        ("cGUIObjText", |c| &mut c.obj_text),
        ("cGUIObjMessage", |c| &mut c.obj_message),
        ("cGUIObjChildAnimationRoot", |c| {
            &mut c.obj_child_animation_root
        }),
        ("cGUIObjNull", |c| &mut c.obj_null),
        ("cGUIObjTextureSet", |c| &mut c.obj_texture_set),
        ("cGUIObjTexture", |c| &mut c.obj_texture),
        ("cGUIObjPolygon", |c| &mut c.obj_polygon),
        ("cGUIObjScissorMask", |c| &mut c.obj_scissor_mask),
        ("cGUIObjColorAdjust", |c| &mut c.obj_color_adjust),
        ("cGUIObjRoot", |c| &mut c.obj_root),
    ];
    for (name, field) in table {
        if object.dti_id == class_id(name) {
            *field(counters) += 1;
            return;
        }
    }
    counters.obj_null += 1;
}

fn int_value(value: &Value) -> Option<u32> {
    match value {
        Value::Ints(values) => values.first().map(|val| val.cast_unsigned()),
        Value::Inline(word) => Some(*word),
        _ => None,
    }
}

/// Whether `dti_id` is a drawable GUI object (`cGUIObj*` other than `cGUIObjRoot` and
/// `cGUIObjNull`).
pub(super) fn is_drawable_object(dti_id: u32) -> bool {
    dti_id != class_id("cGUIObjRoot") && dti_id != class_id("cGUIObjNull")
}
