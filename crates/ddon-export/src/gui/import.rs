//! Compile an editable [`GuiDocument`] back into a binary `rGUI` screen.

use super::export::export_screen;
use super::need::need_counters;
use super::rebuild::rebuild_screen;
use super::{
    DOCUMENT_VERSION, GuiDocument, GuiError, ImportKind, ImportOutcome, InitParamDoc, InstanceDoc,
    KeyedParamDoc, NONE, ObjectDoc, ParamType, ParamValueDoc, VERSION_21F13,
};
use ddon_client::core::Resource;
use ddon_client::gui::values::{ControlPoint, TextLayout, Value, Vertical};
use ddon_client::gui::{Gui, Screen};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::{Layout, Text};
use std::collections::HashMap;

/// Compiles `doc` back into `.gui` bytes against `source_bytes`.
///
/// # Errors
///
/// Returns [`GuiError`] if `source_bytes` or `doc` fails validation or writing.
pub fn import_document(
    source_bytes: &[u8],
    doc: &GuiDocument,
    layout: Layout,
) -> Result<ImportOutcome, GuiError> {
    if doc.format_version != DOCUMENT_VERSION {
        return Err(GuiError::UnsupportedDocumentVersion(doc.format_version));
    }
    if doc.class != Gui::CLASS {
        return Err(GuiError::UnexpectedClass(doc.class.clone()));
    }
    if doc.version != VERSION_21F13 {
        return Err(GuiError::UnsupportedVersion(doc.version));
    }

    let source_screen = match Gui::read(source_bytes, layout)? {
        Gui::V21f13(screen) => screen,
        Gui::Unknown { version, .. } => return Err(GuiError::UnsupportedVersion(version)),
    };
    let baseline = export_screen(&source_screen, layout, None);

    if docs_equal_ignoring_views(doc, &baseline) {
        return Ok(ImportOutcome {
            bytes: source_bytes.to_vec(),
            kind: ImportKind::Identical,
            need_counters: need_counters(&source_screen),
        });
    }

    if let Some(patched) = try_patch_values(&source_screen, doc, &baseline)? {
        let bytes = Gui::V21f13(Box::new(patched.clone())).write(layout)?;
        verify_round_trip(&bytes, layout)?;
        return Ok(ImportOutcome {
            bytes,
            kind: ImportKind::ValuesEdited,
            need_counters: need_counters(&patched),
        });
    }

    let rebuilt = rebuild_screen(doc)?;
    let bytes = Gui::V21f13(Box::new(rebuilt.clone())).write(layout)?;
    verify_round_trip(&bytes, layout)?;
    Ok(ImportOutcome {
        bytes,
        kind: ImportKind::Rebuilt,
        need_counters: need_counters(&rebuilt),
    })
}

fn verify_round_trip(bytes: &[u8], layout: Layout) -> Result<(), GuiError> {
    match Gui::read(bytes, layout)? {
        Gui::V21f13(_) => Ok(()),
        Gui::Unknown { version, .. } => Err(GuiError::UnsupportedVersion(version)),
    }
}

fn docs_equal_ignoring_views(a: &GuiDocument, b: &GuiDocument) -> bool {
    let mut left = a.clone();
    let mut right = b.clone();
    strip_views(&mut left);
    strip_views(&mut right);
    left == right
}

fn strip_views(doc: &mut GuiDocument) {
    doc.need_counters = None;
    for tex in &mut doc.resources.textures {
        tex.resolved = None;
    }
    for f in &mut doc.resources.fonts {
        f.resolved = None;
    }
    for m in &mut doc.resources.messages {
        m.resolved = None;
    }
    for g in &mut doc.resources.gui_resources {
        g.resolved = None;
    }
    for g in &mut doc.resources.general_resources {
        g.resolved = None;
    }
    for anim in &mut doc.animations {
        for obj in &mut anim.objects {
            strip_obj_views(obj);
        }
        for obj in &mut anim.unlinked_objects {
            strip_obj_views(obj);
        }
    }
    for inst in &mut doc.instances {
        strip_inst_views(inst);
    }
    for inst in &mut doc.unlinked_instances {
        strip_inst_views(inst);
    }
    for proc in &mut doc.flow.flow_processes {
        for p in &mut proc.params {
            p.pool_ref = None;
        }
    }
    for p in &mut doc.inst_exe_params {
        p.pool_ref = None;
    }
}

fn strip_obj_views(obj: &mut ObjectDoc) {
    for p in &mut obj.init_params {
        p.pool_ref = None;
    }
    for seq in &mut obj.sequences {
        seq.sequence = None;
        for p in &mut seq.init_params {
            p.pool_ref = None;
        }
        for p in &mut seq.params {
            p.pool_ref = None;
        }
    }
    for child in &mut obj.children {
        strip_obj_views(child);
    }
}

fn strip_inst_views(inst: &mut InstanceDoc) {
    for p in &mut inst.init_params {
        p.pool_ref = None;
    }
    for child in &mut inst.children {
        strip_inst_views(child);
    }
}

/// Attempts a value-only patch on `source_screen` if counts and structure are unchanged.
fn try_patch_values(
    source: &Screen,
    doc: &GuiDocument,
    baseline: &GuiDocument,
) -> Result<Option<Screen>, GuiError> {
    let mut doc_shape = doc.clone();
    let mut base_shape = baseline.clone();
    strip_views(&mut doc_shape);
    strip_views(&mut base_shape);
    if !same_non_param_fields(&doc_shape, &base_shape) {
        return Ok(None);
    }

    let mut patched = source.clone();
    let mut strings = StringTable::from_existing(&patched.sections.strings);

    if doc.animations.len() != source.sections.animations.len() {
        return Ok(None);
    }
    for (anim_idx, (anim_doc, anim_src)) in doc
        .animations
        .iter()
        .zip(&source.sections.animations)
        .enumerate()
    {
        let base_anim = &base_shape.animations[anim_idx];
        if anim_doc.sequences != base_anim.sequences
            || anim_doc.unlinked_objects.len() != base_anim.unlinked_objects.len()
            || !anim_doc.unlinked_objects.is_empty()
        {
            return Ok(None);
        }
        if !patch_object_list(
            &anim_doc.objects,
            &base_anim.objects,
            anim_src.object_index,
            source,
            &mut patched,
            &mut strings,
        )? {
            return Ok(None);
        }
    }

    if !patch_instance_list(
        &doc.instances,
        &base_shape.instances,
        source.start_instance_index,
        source,
        &mut patched,
        &mut strings,
    )? || !doc.unlinked_instances.is_empty()
        || !base_shape.unlinked_instances.is_empty()
    {
        return Ok(None);
    }

    for (proc_doc, (proc_base, proc_src)) in doc.flow.flow_processes.iter().zip(
        base_shape
            .flow
            .flow_processes
            .iter()
            .zip(&source.sections.flow_processes),
    ) {
        if !patch_keyed_slice(
            &proc_doc.params,
            &proc_base.params,
            proc_src.param_index,
            &mut patched,
            &mut strings,
        )? {
            return Ok(None);
        }
    }

    if !patch_keyed_slice(
        &doc.inst_exe_params,
        &base_shape.inst_exe_params,
        source.inst_exe_param_offset,
        &mut patched,
        &mut strings,
    )? {
        return Ok(None);
    }

    patched.sections.strings = strings.into_vec();
    Ok(Some(patched))
}

fn same_non_param_fields(a: &GuiDocument, b: &GuiDocument) -> bool {
    a.layout == b.layout
        && a.header == b.header
        && a.resources == b.resources
        && a.vertices == b.vertices
        && a.absent == b.absent
        && a.flow.flows == b.flow.flows
        && a.flow.flow_inputs == b.flow.flow_inputs
        && a.flow.flow_switches == b.flow.flow_switches
        && a.flow.flow_functions == b.flow.flow_functions
        && a.flow.actions == b.flow.actions
        && a.flow.input_conditions == b.flow.input_conditions
        && a.flow.switch_operators == b.flow.switch_operators
        && a.flow.switch_conditions == b.flow.switch_conditions
        && a.flow.variables == b.flow.variables
        && a.flow.flow_processes.len() == b.flow.flow_processes.len()
        && a.flow
            .flow_processes
            .iter()
            .zip(&b.flow.flow_processes)
            .all(|(x, y)| {
                x.is_loop == y.is_loop
                    && x.loop_start == y.loop_start
                    && x.total_frame == y.total_frame
                    && x.action_num == y.action_num
                    && x.end_condition_type == y.end_condition_type
                    && x.end_condition_param == y.end_condition_param
                    && x.next_index == y.next_index
                    && x.action_index == y.action_index
            })
}

fn patch_object_list(
    objs: &[ObjectDoc],
    bases: &[ObjectDoc],
    first_index: u32,
    source: &Screen,
    patched: &mut Screen,
    strings: &mut StringTable,
) -> Result<bool, GuiError> {
    if objs.len() != bases.len() {
        return Ok(false);
    }
    let mut cur = first_index;
    for (obj_doc, obj_base) in objs.iter().zip(bases) {
        let Ok(idx) = usize::try_from(cur) else {
            return Ok(false);
        };
        let Some(src_obj) = source.sections.objects.get(idx) else {
            return Ok(false);
        };
        if obj_doc.id != obj_base.id
            || obj_doc.name != obj_base.name
            || obj_doc.class != obj_base.class
            || obj_doc.dti_id != obj_base.dti_id
            || obj_doc.extend != obj_base.extend
            || obj_doc.sequences.len() != obj_base.sequences.len()
            || !patch_init_slice(
                &obj_doc.init_params,
                &obj_base.init_params,
                src_obj.init_param_index,
                patched,
                strings,
            )?
        {
            return Ok(false);
        }
        for (q, (seq_doc, seq_base)) in obj_doc
            .sequences
            .iter()
            .zip(&obj_base.sequences)
            .enumerate()
        {
            let Some(os_idx) = usize::try_from(src_obj.obj_sequence_index)
                .ok()
                .and_then(|start| start.checked_add(q))
            else {
                return Ok(false);
            };
            let Some(src_os) = source.sections.obj_sequences.get(os_idx) else {
                return Ok(false);
            };
            if seq_doc.attr != seq_base.attr
                || seq_doc.loop_start != seq_base.loop_start
                || seq_doc.frame_count != seq_base.frame_count
                || !patch_init_slice(
                    &seq_doc.init_params,
                    &seq_base.init_params,
                    src_os.init_param_index,
                    patched,
                    strings,
                )?
                || !patch_keyed_slice(
                    &seq_doc.params,
                    &seq_base.params,
                    src_os.param_index,
                    patched,
                    strings,
                )?
            {
                return Ok(false);
            }
        }
        if !patch_object_list(
            &obj_doc.children,
            &obj_base.children,
            src_obj.child_index,
            source,
            patched,
            strings,
        )? {
            return Ok(false);
        }
        cur = src_obj.next_index;
    }
    Ok(cur == NONE)
}

fn patch_instance_list(
    insts: &[InstanceDoc],
    bases: &[InstanceDoc],
    first_index: u32,
    source: &Screen,
    patched: &mut Screen,
    strings: &mut StringTable,
) -> Result<bool, GuiError> {
    if insts.len() != bases.len() {
        return Ok(false);
    }
    let mut cur = first_index;
    for (inst_doc, inst_base) in insts.iter().zip(bases) {
        let Ok(idx) = usize::try_from(cur) else {
            return Ok(false);
        };
        let Some(src_inst) = source.sections.instances.get(idx) else {
            return Ok(false);
        };
        if inst_doc.id != inst_base.id
            || inst_doc.attr != inst_base.attr
            || inst_doc.name != inst_base.name
            || inst_doc.class != inst_base.class
            || inst_doc.dti_id != inst_base.dti_id
            || inst_doc.extend != inst_base.extend
            || !patch_init_slice(
                &inst_doc.init_params,
                &inst_base.init_params,
                src_inst.init_param_index,
                patched,
                strings,
            )?
            || !patch_instance_list(
                &inst_doc.children,
                &inst_base.children,
                src_inst.child_index,
                source,
                patched,
                strings,
            )?
        {
            return Ok(false);
        }
        cur = src_inst.next_index;
    }
    Ok(cur == NONE)
}

fn patch_init_slice(
    params: &[InitParamDoc],
    bases: &[InitParamDoc],
    first_index: u32,
    patched: &mut Screen,
    strings: &mut StringTable,
) -> Result<bool, GuiError> {
    if params.len() != bases.len() {
        return Ok(false);
    }
    let Ok(start) = usize::try_from(first_index) else {
        return Ok(false);
    };
    for (offset, (param, base)) in params.iter().zip(bases).enumerate() {
        if param.name != base.name || param.param_type != base.param_type {
            return Ok(false);
        }
        if param.value != base.value {
            let compiled =
                compile_single_value(param.param_type, param.name.as_ref(), &param.value, strings)?;
            let Some(slot) = patched.sections.init_params.get_mut(start + offset) else {
                return Ok(false);
            };
            slot.value = compiled;
        }
    }
    Ok(true)
}

fn patch_keyed_slice(
    params: &[KeyedParamDoc],
    bases: &[KeyedParamDoc],
    first_index: u32,
    patched: &mut Screen,
    strings: &mut StringTable,
) -> Result<bool, GuiError> {
    if params.len() != bases.len() {
        return Ok(false);
    }
    let Ok(start) = usize::try_from(first_index) else {
        return Ok(false);
    };
    for (offset, (param, base)) in params.iter().zip(bases).enumerate() {
        if param.name != base.name
            || param.param_type != base.param_type
            || param.parent_id != base.parent_id
            || param.keys.len() != base.keys.len()
        {
            return Ok(false);
        }
        if param.keys != base.keys || param.inline_value != base.inline_value {
            for (k, b) in param.keys.iter().zip(&base.keys) {
                if k.frame != b.frame
                    || k.mode != b.mode
                    || k.curve != b.curve
                    || k.curve_offset != b.curve_offset
                {
                    return Ok(false);
                }
            }
            let value = compile_keyed_values(param, strings)?;
            let Some(slot) = patched.sections.params.get_mut(start + offset) else {
                return Ok(false);
            };
            slot.value = value;
        }
    }
    Ok(true)
}

pub(super) fn compile_single_value(
    param_type: ParamType,
    name: Option<&Text>,
    val: &ParamValueDoc,
    strings: &mut StringTable,
) -> Result<Value, GuiError> {
    let mismatch = |expected: &str| GuiError::InvalidDocument {
        what: format!(
            "parameter {}",
            name.map_or_else(
                || "<unnamed>".to_owned(),
                |t| String::from_utf8_lossy(t.as_bytes()).into_owned(),
            )
        ),
        why: format!("expected {expected} for {param_type:?}"),
    };
    Ok(match param_type {
        ParamType::Bool => match val {
            ParamValueDoc::Bool(b) => Value::Bools(vec![Bool(*b)]),
            _ => return Err(mismatch("bool")),
        },
        ParamType::Float => Value::Floats(vec![as_f32(val).ok_or_else(|| mismatch("float"))?]),
        ParamType::Vector => match val {
            ParamValueDoc::Vector(v) => Value::Vectors(vec![Array(*v)]),
            _ => return Err(mismatch("4-element vector")),
        },
        ParamType::String => match val {
            ParamValueDoc::Text(text) => {
                let offset = strings.intern(Some(text))?;
                Value::Ints(vec![offset.cast_signed()])
            }
            ParamValueDoc::Int(n) => {
                Value::Ints(vec![as_i32(*n).ok_or_else(|| mismatch("string or i32"))?])
            }
            _ => return Err(mismatch("string")),
        },
        ParamType::InitBool => match val {
            ParamValueDoc::Bool(b) => Value::Inline(u32::from(*b)),
            ParamValueDoc::Int(n) => {
                Value::Inline(as_u32(*n).ok_or_else(|| mismatch("bool or u32"))?)
            }
            _ => return Err(mismatch("bool")),
        },
        ParamType::InitInt => match val {
            ParamValueDoc::Alignment(a) => {
                let is_cp = name.is_some_and(|t| t.as_bytes() == b"ControlPoint");
                let is_layout = name.is_some_and(|t| t.as_bytes() == b"Layout");
                if is_cp {
                    if a.vertical == Vertical::Baseline {
                        return Err(GuiError::InvalidDocument {
                            what: "ControlPoint".to_owned(),
                            why: "vertical alignment cannot be baseline".to_owned(),
                        });
                    }
                    Value::ControlPoint(ControlPoint {
                        horizontal: a.horizontal,
                        vertical: a.vertical,
                    })
                } else if is_layout {
                    Value::TextLayout(TextLayout {
                        horizontal: a.horizontal,
                        vertical: a.vertical,
                    })
                } else {
                    return Err(mismatch("i32"));
                }
            }
            ParamValueDoc::Int(n) => {
                let signed = as_i32(*n).ok_or_else(|| mismatch("i32"))?;
                Value::Inline(signed.cast_unsigned())
            }
            _ => return Err(mismatch("i32 or alignment")),
        },
        _ if matches!(param_type.pool_kind(), super::PoolKind::Values32) => match val {
            ParamValueDoc::Int(n) => Value::Ints(vec![as_i32(*n).ok_or_else(|| mismatch("i32"))?]),
            _ => return Err(mismatch("i32")),
        },
        _ => match val {
            ParamValueDoc::Int(n) => Value::Inline(as_u32(*n).ok_or_else(|| mismatch("u32"))?),
            _ => return Err(mismatch("u32")),
        },
    })
}

pub(super) fn compile_keyed_values(
    param: &KeyedParamDoc,
    strings: &mut StringTable,
) -> Result<Value, GuiError> {
    if matches!(param.param_type.pool_kind(), super::PoolKind::Inline) {
        let word = param
            .inline_value
            .ok_or_else(|| GuiError::InvalidDocument {
                what: format!("keyed parameter {:?}", param.name),
                why: "missing inline_value for inline parameter type".to_owned(),
            })?;
        return Ok(Value::Inline(word));
    }
    let name = param.name.as_ref();
    let mut bools = Vec::new();
    let mut floats = Vec::new();
    let mut ints = Vec::new();
    let mut vectors = Vec::new();
    for (idx, key) in param.keys.iter().enumerate() {
        let val = key
            .value
            .as_ref()
            .ok_or_else(|| GuiError::InvalidDocument {
                what: format!("keyed parameter {:?} key {idx}", param.name),
                why: "missing key value".to_owned(),
            })?;
        match compile_single_value(param.param_type, name, val, strings)? {
            Value::Bools(v) => bools.extend(v),
            Value::Floats(v) => floats.extend(v),
            Value::Ints(v) => ints.extend(v),
            Value::Vectors(v) => vectors.extend(v),
            _ => {}
        }
    }
    Ok(match param.param_type {
        ParamType::Bool => Value::Bools(bools),
        ParamType::Float => Value::Floats(floats),
        ParamType::Vector => Value::Vectors(vectors),
        _ => Value::Ints(ints),
    })
}

fn as_f32(val: &ParamValueDoc) -> Option<F32> {
    match val {
        ParamValueDoc::Float(f) => Some(*f),
        ParamValueDoc::Int(n) => {
            #[expect(
                clippy::cast_precision_loss,
                reason = "user integer literals in float params convert to f32"
            )]
            let f = *n as f32;
            Some(F32(f))
        }
        _ => None,
    }
}

fn as_i32(n: i64) -> Option<i32> {
    i32::try_from(n)
        .ok()
        .or_else(|| u32::try_from(n).ok().map(u32::cast_signed))
}

fn as_u32(n: i64) -> Option<u32> {
    u32::try_from(n)
        .ok()
        .or_else(|| i32::try_from(n).ok().map(i32::cast_unsigned))
}

pub(super) fn count_u32(len: usize, what: &'static str) -> Result<u32, GuiError> {
    u32::try_from(len).map_err(|_| overflow(what))
}

pub(super) fn overflow(what: &'static str) -> GuiError {
    GuiError::Schema(ddon_client::Error::Overflow { what })
}

#[derive(Default)]
pub(super) struct StringTable {
    texts: Vec<Text>,
    offsets: HashMap<Vec<u8>, u32>,
    next_offset: usize,
}

impl StringTable {
    pub(super) fn from_existing(existing: &[Text]) -> Self {
        let mut table = Self::default();
        for text in existing {
            let off = u32::try_from(table.next_offset).unwrap_or(u32::MAX);
            table.offsets.entry(text.as_bytes().to_vec()).or_insert(off);
            table.next_offset += text.as_bytes().len() + 1;
            table.texts.push(text.clone());
        }
        table
    }

    pub(super) fn intern(&mut self, text: Option<&Text>) -> Result<u32, GuiError> {
        let Some(text) = text else {
            return Ok(NONE);
        };
        if let Some(&off) = self.offsets.get(text.as_bytes()) {
            return Ok(off);
        }
        let off = count_u32(self.next_offset, "string pool offset")?;
        self.next_offset = self
            .next_offset
            .checked_add(text.as_bytes().len() + 1)
            .ok_or_else(|| overflow("string pool size"))?;
        self.offsets.insert(text.as_bytes().to_vec(), off);
        self.texts.push(text.clone());
        Ok(off)
    }

    pub(super) fn into_vec(self) -> Vec<Text> {
        self.texts
    }
}
