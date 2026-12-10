//! Pure `rGUI` widget bounding-box extraction, 2D canvas hit-testing, and property editing
//! compiling modified `GuiDocument` values back into valid `rGUI` bytes.

use ddon_client::gui::Gui;
use ddon_client::gui_scene::{self, Assets, Request, Step, blend::BlendStates};
use ddon_client::shader::{BlendDesc, WriteMask};
use ddon_client::tbl2::types::F32;
use ddon_client::{Layout, Text, core::Resource};
use ddon_export::gui::{
    GuiDocument, InitParamDoc, ObjectDoc, ParamType, ParamValueDoc, export_document,
    import_document,
};
use std::collections::BTreeMap;

/// Selectable 2D widget bounding rectangle and editable properties extracted from an `rGUI`
/// screen at a given `(sequence, frame)`.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiWidgetBox {
    /// Full node path (`instance/object/...`) emitted by `gui_scene`.
    pub node_path: String,
    /// Leaf object name inside `GuiDocument`.
    pub object_name: String,
    /// Object class name (e.g. `cGUIObjTexture`, `cGUIObjPolygon`, `cGUIObjText`).
    pub class: String,
    /// Screen-space bounding box `[min_x, min_y, max_x, max_y]` in pixels.
    pub rect: [f32; 4],
    /// Editable `PosX`/`PosY` initial coordinates.
    pub pos: [f32; 2],
    /// Editable `Size` `[width, height]`.
    pub size: [f32; 2],
    /// Editable `Visible` flag.
    pub visible: bool,
    /// Editable alpha multiplier in `[0.0, 1.0]`.
    pub alpha: f32,
    /// Optional editable `Text` parameter value.
    pub text: Option<String>,
}

/// Property edits applied to a selected `rGUI` widget.
#[derive(Debug, Clone, PartialEq)]
pub struct GuiWidgetEdit {
    /// Replacement `[PosX, PosY]`.
    pub pos: [f32; 2],
    /// Replacement `[Size.x, Size.y]`.
    pub size: [f32; 2],
    /// Replacement `Visible` flag.
    pub visible: bool,
    /// Replacement alpha in `[0.0, 1.0]`.
    pub alpha: f32,
    /// Replacement `Text` parameter value when present.
    pub text: Option<String>,
}

impl From<&GuiWidgetBox> for GuiWidgetEdit {
    fn from(w: &GuiWidgetBox) -> Self {
        Self {
            pos: w.pos,
            size: w.size,
            visible: w.visible,
            alpha: w.alpha,
            text: w.text.clone(),
        }
    }
}

/// Extracts selectable widget rectangles and initial properties from `rGUI` `bytes` at
/// `(sequence, frame)`.
///
/// # Errors
///
/// Returns an error when `bytes` is not a supported V21f13 `rGUI` screen.
pub fn extract_gui_widgets(
    bytes: &[u8],
    sequence: &str,
    frame: f32,
    hidden: &[String],
) -> Result<Vec<GuiWidgetBox>, String> {
    let gui = Gui::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Gui::V21f13(screen) = gui else {
        return Err("rGUI version has no layout here".to_owned());
    };
    let doc = export_document(bytes, Layout::Pc, None).map_err(|e| e.to_string())?;
    let mut doc_objects = BTreeMap::new();
    collect_doc_objects(&doc, &mut doc_objects);

    let request = Request {
        sequence: sequence.to_owned(),
        frame,
        size: None,
        hidden: hidden.to_vec(),
        texts: BTreeMap::new(),
        messages: BTreeMap::new(),
    };
    let blends = BlendStates::from_descs(vec![
        None,
        Some(BlendDesc {
            atc_enable: false,
            blend_enable: 1,
            blend_src: 4,
            blend_dest: 5,
            blend_op: 0,
            blend_asrc: 1,
            blend_adest: 0,
            blend_aop: 0,
            wmask: [WriteMask::ALL; 8],
        }),
    ]);
    let scene = gui_scene::scene(&screen, &request, &blends, &Assets::default());
    let mut widgets = Vec::new();
    let mut seen_paths = BTreeMap::<String, usize>::new();
    for step in &scene.steps {
        let quad = match step {
            Step::Draw(q) | Step::BeginMask { quad: q, .. } => q,
            Step::EndMask => continue,
        };
        let rect = quad_bounds(quad.corners);
        let obj_name = leaf_name(&quad.node).to_owned();
        if let Some(&existing_idx) = seen_paths.get(&quad.node) {
            let existing: &mut GuiWidgetBox = &mut widgets[existing_idx];
            existing.rect = union_rect(existing.rect, rect);
            continue;
        }
        let doc_entry = doc_objects.get(&obj_name).copied();
        let (class, pos, size, visible, alpha, text) = match doc_entry {
            Some(obj) => read_object_props(obj, rect, quad.colors[0][3]),
            None => (
                "cGUIObj".to_owned(),
                [rect[0], rect[1]],
                [(rect[2] - rect[0]).max(0.0), (rect[3] - rect[1]).max(0.0)],
                true,
                quad.colors[0][3],
                None,
            ),
        };
        seen_paths.insert(quad.node.clone(), widgets.len());
        widgets.push(GuiWidgetBox {
            node_path: quad.node.clone(),
            object_name: obj_name,
            class,
            rect,
            pos,
            size,
            visible,
            alpha,
            text,
        });
    }
    Ok(widgets)
}

/// Returns the topmost (last-drawn) widget index containing `canvas_point` (`[x, y]`).
#[must_use]
pub fn hit_test_widget(widgets: &[GuiWidgetBox], canvas_point: [f32; 2]) -> Option<usize> {
    let [x, y] = canvas_point;
    widgets.iter().enumerate().rev().find_map(|(idx, w)| {
        let [min_x, min_y, max_x, max_y] = w.rect;
        (x >= min_x && x <= max_x && y >= min_y && y <= max_y).then_some(idx)
    })
}

/// Applies `edit` onto the object matching `node_path` in `original_bytes` and compiles
/// valid `rGUI` binary bytes.
///
/// # Errors
///
/// Returns an error if the document fails to parse, the target object is missing, or
/// recompilation fails.
pub fn apply_gui_widget_edit(
    original_bytes: &[u8],
    layout: Layout,
    node_path: &str,
    edit: &GuiWidgetEdit,
) -> Result<Vec<u8>, String> {
    let mut doc = export_document(original_bytes, layout, None).map_err(|e| e.to_string())?;
    let target_name = leaf_name(node_path);
    if !mutate_doc_object(&mut doc, target_name, edit) {
        return Err(format!("rGUI object `{target_name}` not found in document"));
    }
    let outcome = import_document(original_bytes, &doc, layout).map_err(|e| e.to_string())?;
    Ok(outcome.bytes)
}

fn leaf_name(node_path: &str) -> &str {
    node_path.rsplit('/').next().unwrap_or(node_path)
}

fn quad_bounds(corners: [[f32; 2]; 4]) -> [f32; 4] {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for [x, y] in corners {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    [min_x, min_y, max_x, max_y]
}

fn union_rect(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn collect_doc_objects<'a>(doc: &'a GuiDocument, out: &mut BTreeMap<String, &'a ObjectDoc>) {
    fn walk<'a>(nodes: &'a [ObjectDoc], out: &mut BTreeMap<String, &'a ObjectDoc>) {
        for obj in nodes {
            if let Some(name) = &obj.name {
                let text = String::from_utf8_lossy(name.as_bytes()).into_owned();
                if !text.is_empty() {
                    out.entry(text).or_insert(obj);
                }
            }
            walk(&obj.children, out);
        }
    }
    for anim in &doc.animations {
        walk(&anim.objects, out);
        walk(&anim.unlinked_objects, out);
    }
}

fn read_object_props(
    obj: &ObjectDoc,
    rect: [f32; 4],
    fallback_alpha: f32,
) -> (String, [f32; 2], [f32; 2], bool, f32, Option<String>) {
    let mut pos = [rect[0], rect[1]];
    let mut size = [(rect[2] - rect[0]).max(0.0), (rect[3] - rect[1]).max(0.0)];
    let mut visible = true;
    let mut alpha = fallback_alpha;
    let mut text = None;
    for param in &obj.init_params {
        let Some(name) = param.name.as_ref() else {
            continue;
        };
        let key = String::from_utf8_lossy(name.as_bytes());
        match (key.as_ref(), &param.value) {
            ("PosX", ParamValueDoc::Float(v)) => pos[0] = v.0,
            ("PosY", ParamValueDoc::Float(v)) => pos[1] = v.0,
            ("Size", ParamValueDoc::Vector(v)) => size = [v[0].0, v[1].0],
            ("Visible", ParamValueDoc::Bool(b)) => visible = *b,
            ("VertexColor", ParamValueDoc::Vector(v)) => alpha = v[3].0,
            ("Alpha", ParamValueDoc::Float(v)) => alpha = v.0,
            ("Text", ParamValueDoc::Text(t)) => {
                text = Some(String::from_utf8_lossy(t.as_bytes()).into_owned());
            }
            _ => {}
        }
    }
    (obj.class.clone(), pos, size, visible, alpha, text)
}

fn mutate_doc_object(doc: &mut GuiDocument, target_name: &str, edit: &GuiWidgetEdit) -> bool {
    fn walk(nodes: &mut [ObjectDoc], target_name: &str, edit: &GuiWidgetEdit) -> bool {
        for obj in nodes {
            let matches = obj
                .name
                .as_ref()
                .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == target_name);
            if matches {
                apply_init_param(
                    &mut obj.init_params,
                    "PosX",
                    ParamType::Float,
                    ParamValueDoc::Float(F32(edit.pos[0])),
                );
                apply_init_param(
                    &mut obj.init_params,
                    "PosY",
                    ParamType::Float,
                    ParamValueDoc::Float(F32(edit.pos[1])),
                );
                upsert_size_param(&mut obj.init_params, edit.size);
                apply_init_param(
                    &mut obj.init_params,
                    "Visible",
                    ParamType::InitBool,
                    ParamValueDoc::Bool(edit.visible),
                );
                upsert_alpha_param(&mut obj.init_params, edit.alpha);
                if let Some(txt) = &edit.text {
                    apply_init_param(
                        &mut obj.init_params,
                        "Text",
                        ParamType::String,
                        ParamValueDoc::Text(Text::from(txt.as_bytes())),
                    );
                }
                return true;
            }
            if walk(&mut obj.children, target_name, edit) {
                return true;
            }
        }
        false
    }
    for anim in &mut doc.animations {
        if walk(&mut anim.objects, target_name, edit)
            || walk(&mut anim.unlinked_objects, target_name, edit)
        {
            return true;
        }
    }
    false
}

fn apply_init_param(
    params: &mut Vec<InitParamDoc>,
    name: &str,
    param_type: ParamType,
    value: ParamValueDoc,
) {
    if let Some(existing) = params.iter_mut().find(|p| {
        p.name
            .as_ref()
            .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == name)
    }) {
        existing.value = value;
    } else {
        params.push(InitParamDoc {
            name: Some(Text::from(name.as_bytes())),
            param_type,
            value,
            pool_ref: None,
        });
    }
}

fn upsert_size_param(params: &mut Vec<InitParamDoc>, size: [f32; 2]) {
    if let Some(existing) = params.iter_mut().find(|p| {
        p.name
            .as_ref()
            .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == "Size")
    }) && let ParamValueDoc::Vector(vec) = &mut existing.value
    {
        vec[0] = F32(size[0]);
        vec[1] = F32(size[1]);
        return;
    }
    apply_init_param(
        params,
        "Size",
        ParamType::Vector,
        ParamValueDoc::Vector([F32(size[0]), F32(size[1]), F32(0.0), F32(0.0)]),
    );
}

fn upsert_alpha_param(params: &mut Vec<InitParamDoc>, alpha: f32) {
    let clamped = alpha.clamp(0.0, 1.0);
    if let Some(existing) = params.iter_mut().find(|p| {
        p.name
            .as_ref()
            .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == "VertexColor")
    }) && let ParamValueDoc::Vector(vec) = &mut existing.value
    {
        vec[3] = F32(clamped);
        return;
    }
    if let Some(existing) = params.iter_mut().find(|p| {
        p.name
            .as_ref()
            .is_some_and(|n| String::from_utf8_lossy(n.as_bytes()) == "Alpha")
    }) {
        existing.value = ParamValueDoc::Float(F32(clamped));
        return;
    }
    apply_init_param(
        params,
        "VertexColor",
        ParamType::Vector,
        ParamValueDoc::Vector([F32(1.0), F32(1.0), F32(1.0), F32(clamped)]),
    );
}
