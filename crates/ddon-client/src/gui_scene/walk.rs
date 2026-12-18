//! The walk over a screen's instances and the objects of the animations they play, in draw
//! order, emitting the draw list.

mod color_adjust;
mod error;
mod text;
mod texture_set;

use error::WalkSkipError;

use super::blend::BlendStates;
use super::place::{Frame, InstanceAnchor, Local, View, child};
use super::state::{Props, Unread, apply_init, apply_keyed};
use super::{
    Assets, ColorAdjust, Drawn, MaskKind, Quad, Report, Request, Scene, Skipped, Step,
    TextureSource, TextureUv,
};
use crate::dti::class_id;
use crate::gui::Screen;
use crate::gui::extend::Extend;
use crate::gui::records::{Animation, Object};
use crate::gui::sections::Sections;
use crate::shader::BlendFactor;

/// A list's end: `nextIndex`, `childIndex` and `extendDataOffset`'s none.
const NONE: u32 = u32::MAX;
/// The deepest nesting walked: a cycle of child animations stops here.
const MAX_DEPTH: usize = 64;
/// `cGUIInstance::setPriority`'s clamp.
const MAX_PRIORITY: i64 = 0xffff;

/// The classes the walk tells apart, by name.
const INST_NULL: &str = "cGUIInstNull";
const INST_ANIMATION: &str = "cGUIInstAnimation";
const OBJ_ROOT: &str = "cGUIObjRoot";
const OBJ_NULL: &str = "cGUIObjNull";
const OBJ_POLYGON: &str = "cGUIObjPolygon";
const OBJ_TEXTURE: &str = "cGUIObjTexture";
const OBJ_CHILD_ROOT: &str = "cGUIObjChildAnimationRoot";
const OBJ_TEXTURE_SET: &str = "cGUIObjTextureSet";
const OBJ_MESSAGE: &str = "cGUIObjMessage";
const OBJ_TEXT: &str = "cGUIObjText";
const OBJ_COLOR_ADJUST: &str = "cGUIObjColorAdjust";
/// Classes named in the report when they are met and not drawn.
const KNOWN: [&str; 16] = [
    INST_NULL,
    INST_ANIMATION,
    OBJ_ROOT,
    OBJ_NULL,
    OBJ_POLYGON,
    OBJ_TEXTURE,
    OBJ_CHILD_ROOT,
    OBJ_TEXTURE_SET,
    OBJ_MESSAGE,
    OBJ_TEXT,
    "cGUIObjScissorMask",
    OBJ_COLOR_ADJUST,
    "cGUIObjTextureRef",
    "cGUIInstScissorMask",
    "cGUIInstGroup",
    "cGUIObjFreePolygon",
];

/// The name of the class `dti_id` is, among those the walk knows; its id in hex otherwise.
fn class_name(dti_id: u32) -> String {
    KNOWN
        .iter()
        .find(|name| class_id(name) == dti_id)
        .map_or_else(|| format!("class {dti_id:08x}"), |name| (*name).to_owned())
}

fn is(dti_id: u32, class: &str) -> bool {
    class_id(class) == dti_id
}

/// The animation an instance or a child root plays, and the state it plays in.
struct Playing<'a> {
    animation: &'a Animation,
    /// The sequence's place among the animation's.
    sequence: usize,
    frame: f32,
}

/// The walk's state.
pub(super) struct Walk<'a> {
    screen: &'a Screen,
    sections: &'a Sections,
    request: &'a Request,
    blends: &'a BlendStates,
    assets: &'a Assets,
    view: View,
    steps: Vec<Step>,
    report: Report,
    /// How many stencil masks enclose the current node.
    masks: usize,
    /// How many alpha masks enclose the current node.
    alpha_masks: usize,
    /// The colour adjust the current node is drawn with.
    color: ColorAdjust,
    /// How many colour levels `pushColorConstantBuffer` holds.
    color_levels: usize,
}

impl<'a> Walk<'a> {
    pub(super) fn run(
        screen: &'a Screen,
        request: &'a Request,
        blends: &'a BlendStates,
        assets: &'a Assets,
    ) -> Scene {
        let reference = screen.view_size.map(to_f32);
        let size = request.size.unwrap_or_else(|| {
            screen
                .view_size
                .map(|side| u32::try_from(side).unwrap_or_default())
        });
        let mut walk = Walk {
            screen,
            sections: &screen.sections,
            request,
            blends,
            assets,
            view: View {
                size: size.map(u32_to_f32),
                reference,
            },
            steps: Vec::new(),
            report: Report {
                sequence: request.sequence.clone(),
                frame: request.frame,
                ..Report::default()
            },
            masks: 0,
            alpha_masks: 0,
            color: ColorAdjust::NONE,
            color_levels: 0,
        };
        let roots = walk.instance_roots();
        for root in roots {
            walk.instances(root, &Frame::SCREEN, "", 0);
        }
        Scene {
            size,
            steps: walk.steps,
            report: walk.report,
        }
    }

    /// The instances no other names as its child or next: the starts of the top lists, in the
    /// file's order. `startInstanceIndex` is the first.
    fn instance_roots(&self) -> Vec<u32> {
        let instances = &self.sections.instances;
        let named: std::collections::BTreeSet<u32> = instances
            .iter()
            .flat_map(|instance| [instance.child_index, instance.next_index])
            .collect();
        let mut roots = vec![self.screen.start_instance_index];
        roots.extend(
            (0..instances.len())
                .filter_map(|index| u32::try_from(index).ok())
                .filter(|index| {
                    !named.contains(index) && *index != self.screen.start_instance_index
                }),
        );
        roots.retain(|index| usize::try_from(*index).is_ok_and(|index| index < instances.len()));
        roots
    }

    /// The list from `first` by `next`, sorted by each one's `Priority`, stable.
    fn sorted<T>(
        first: u32,
        len: usize,
        next: impl Fn(usize) -> u32,
        mut props: impl FnMut(usize) -> T,
        priority: impl Fn(&T) -> i64,
    ) -> Vec<(usize, T)> {
        let mut list = Vec::new();
        let mut at = first;
        while at != NONE && list.len() < len {
            let Ok(index) = usize::try_from(at) else {
                break;
            };
            if index >= len {
                break;
            }
            list.push((index, props(index)));
            at = next(index);
        }
        list.sort_by_key(|(_, props)| priority(props).clamp(0, MAX_PRIORITY));
        list
    }

    fn instances(&mut self, first: u32, parent: &Frame, path: &str, depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        let sections = self.sections;
        let list = Self::sorted(
            first,
            sections.instances.len(),
            |index| {
                sections
                    .instances
                    .get(index)
                    .map_or(NONE, |instance| instance.next_index)
            },
            |index| self.instance_props(index),
            |props| props.int("Priority", 0),
        );
        for (index, props) in list {
            let Some(instance) = sections.instances.get(index) else {
                continue;
            };
            let name = self.name(instance.name_offset);
            let node = join(path, &name);
            if self.request.hidden.contains(&name) {
                self.report.hidden.push(name.clone());
                self.skip(&node, "hidden by the caller");
                continue;
            }
            if props.int("Visible", 1) == 0 {
                self.skip(&node, "Visible 0");
                continue;
            }
            let local = local(
                &props,
                Some(InstanceAnchor {
                    alignment: props.int("Alignment", 0),
                    resolution_adjust: props.int("ResolutionAdjust", 0),
                }),
            );
            let frame = child(parent, &local, &self.view);
            self.instance_body(instance.dti_id, &props, &frame, &node, depth);
            if instance.child_index != NONE {
                self.instances(instance.child_index, &frame, &node, depth + 1);
            }
        }
    }

    fn instance_props(&self, index: usize) -> Props {
        let mut props = Props::default();
        if let Some(instance) = self.sections.instances.get(index) {
            apply_init(
                self.sections,
                range(
                    &self.sections.init_params,
                    instance.init_param_index,
                    instance.init_param_num,
                ),
                &mut props,
            );
        }
        props
    }

    /// An instance's own drawing: an animation's objects for `cGUIInstAnimation`.
    fn instance_body(
        &mut self,
        dti_id: u32,
        props: &Props,
        frame: &Frame,
        node: &str,
        depth: usize,
    ) {
        if is(dti_id, INST_NULL) {
            return;
        }
        if !is(dti_id, INST_ANIMATION) {
            self.report
                .unread(format!("instance {}", class_name(dti_id)));
            self.skip(node, &format!("{} is not drawn here", class_name(dti_id)));
            return;
        }
        if props.int("ResourceId", -1) != -1 {
            self.report.unread("an included screen's animation");
            self.skip(node, "plays an included screen's animation");
            return;
        }
        let mask = props.int("Mask", 0);
        if mask != 0 {
            self.report.unread(format!("instance mask type {mask}"));
        }
        let Some(animation) = self.animation(props.int("AnimationId", -1)) else {
            self.skip(node, "its AnimationId names no animation");
            return;
        };
        let name = self.request.sequence.clone();
        let sequence = self.sequence_named(animation, &name, node);
        let playing = Playing {
            animation,
            sequence,
            frame: self.request.frame,
        };
        self.play(&playing, frame, node, depth);
    }

    fn animation(&self, id: i64) -> Option<&'a Animation> {
        let sections = self.sections;
        sections
            .animations
            .iter()
            .find(|animation| i64::from(animation.id) == id)
    }

    /// The place among `animation`'s sequences of the one named `name`; the first where it has
    /// none, noted.
    fn sequence_named(&mut self, animation: &Animation, name: &str, node: &str) -> usize {
        let found = (0..usize::from(animation.sequence_num)).find(|at| {
            self.animation_sequence(animation, *at)
                .and_then(|sequence| self.sections.string(sequence.name_offset))
                .is_some_and(|text| text == name.as_bytes())
        });
        found.unwrap_or_else(|| {
            self.report
                .unread(format!("{node}: no sequence {name}, its first played"));
            0
        })
    }

    fn animation_sequence(
        &self,
        animation: &Animation,
        at: usize,
    ) -> Option<&'a crate::gui::records::Sequence> {
        let first = usize::try_from(animation.sequence_index).ok()?;
        self.sections.sequences.get(first.checked_add(at)?)
    }

    /// The objects of `playing`'s animation, under its root, in `frame`.
    fn play(&mut self, playing: &Playing<'_>, frame: &Frame, node: &str, depth: usize) {
        let Some(root) = usize::try_from(playing.animation.object_index)
            .ok()
            .and_then(|index| self.sections.objects.get(index))
        else {
            self.skip(node, "its animation has no root object");
            return;
        };
        if root.child_index != NONE {
            self.objects(root.child_index, playing, frame, node, depth + 1);
        }
    }

    fn object_props(&self, object: &Object, playing: &Playing<'_>, unread: &mut Unread) -> Props {
        let sections = self.sections;
        let mut props = Props::default();
        apply_init(
            sections,
            range(
                &sections.init_params,
                object.init_param_index,
                u32::from(object.init_param_num),
            ),
            &mut props,
        );
        let sequence = usize::try_from(object.obj_sequence_index)
            .ok()
            .and_then(|first| first.checked_add(playing.sequence))
            .and_then(|at| sections.obj_sequences.get(at));
        if let Some(sequence) = sequence {
            apply_init(
                sections,
                range(
                    &sections.init_params,
                    sequence.init_param_index,
                    u32::from(sequence.init_param_num),
                ),
                &mut props,
            );
            apply_keyed(
                sections,
                range(
                    &sections.params,
                    sequence.param_index,
                    u32::from(sequence.param_num),
                ),
                playing.frame,
                &mut props,
                unread,
            );
        }
        props
    }

    fn objects(
        &mut self,
        first: u32,
        playing: &Playing<'_>,
        parent: &Frame,
        path: &str,
        depth: usize,
    ) {
        if depth > MAX_DEPTH {
            self.skip(path, "nested past the walk's depth");
            return;
        }
        let sections = self.sections;
        let mut unread = Unread::default();
        let list = Self::sorted(
            first,
            sections.objects.len(),
            |index| {
                sections
                    .objects
                    .get(index)
                    .map_or(NONE, |object| object.next_index)
            },
            |index| {
                sections
                    .objects
                    .get(index)
                    .map(|object| self.object_props(object, playing, &mut unread))
                    .unwrap_or_default()
            },
            |props| props.int("Priority", 0),
        );
        for feature in unread.0 {
            self.report.unread(feature);
        }
        for (index, props) in list {
            let Some(object) = sections.objects.get(index) else {
                continue;
            };
            let node = join(path, &self.name(object.name_offset));
            if props.int("Visible", 1) == 0 {
                self.skip(&node, "Visible 0");
                continue;
            }
            let frame = child(parent, &local(&props, None), &self.view);
            self.object(object, &props, &frame, playing, &node, depth);
        }
    }

    /// One object: its own drawing, then its children (inside its mask where it is one).
    fn object(
        &mut self,
        object: &Object,
        props: &Props,
        frame: &Frame,
        playing: &Playing<'_>,
        node: &str,
        depth: usize,
    ) {
        let children = |walk: &mut Self| {
            if object.child_index != NONE {
                walk.objects(object.child_index, playing, frame, node, depth + 1);
            }
        };
        let dti = object.dti_id;
        if is(dti, OBJ_POLYGON) || is(dti, OBJ_TEXTURE) {
            match self.quad(props, frame, is(dti, OBJ_TEXTURE), node) {
                Ok(quad) => self.drawable(quad, props.int("Mask", 0), children),
                Err(why) => {
                    self.skip(node, &why.to_string());
                    children(self);
                }
            }
            return;
        }
        if is(dti, OBJ_COLOR_ADJUST) {
            self.color_adjust(props, children);
            return;
        }
        if is(dti, OBJ_TEXTURE_SET) {
            self.texture_set(object, props, frame, node);
        } else if is(dti, OBJ_MESSAGE) || is(dti, OBJ_TEXT) {
            self.text(props, frame, node);
        } else if is(dti, OBJ_CHILD_ROOT) {
            self.child_animation(object, props, frame, node, depth);
        } else if !is(dti, OBJ_NULL) && !is(dti, OBJ_ROOT) {
            let class = class_name(dti);
            self.report.unread(format!("object {class}"));
            self.skip(node, &format!("{class} is not drawn here"));
        }
        children(self);
    }

    /// A polygon or texture: drawn, or a stencil mask around its children.
    fn drawable(&mut self, quad: Quad, mask: i64, children: impl FnOnce(&mut Self)) {
        let kind = match (mask, self.masks, self.alpha_masks) {
            (1, _, _) | (4, 0, _) => Some(MaskKind::On),
            (2, _, _) | (5, 0, _) => Some(MaskKind::Reverse),
            (4, _, _) => Some(MaskKind::OnAdd),
            (5, _, _) => Some(MaskKind::ReverseAdd),
            (3, _, _) | (6, _, 0) => Some(MaskKind::Alpha),
            (6, _, _) => Some(MaskKind::AlphaAdd),
            _ => None,
        };
        let Some(kind) = kind else {
            self.drawn(
                &quad,
                if quad.texture.is_some() {
                    "texture"
                } else {
                    "polygon"
                },
            );
            self.steps.push(Step::Draw(quad));
            children(self);
            return;
        };
        self.drawn(&quad, "mask");
        self.steps.push(Step::BeginMask { kind, quad });
        let alpha = matches!(kind, MaskKind::Alpha | MaskKind::AlphaAdd);
        if alpha {
            self.report
                .unread("alpha mask modulation (inferred: the alpha multiplied)");
            self.alpha_masks += 1;
        } else {
            self.masks += 1;
        }
        children(self);
        if alpha {
            self.alpha_masks -= 1;
        } else {
            self.masks -= 1;
        }
        self.steps.push(Step::EndMask);
    }

    /// `cGUIObjChildAnimationRoot`: the animation the first word of its extend data names
    /// (`rGUI`'s load, `*pExtendData`), at its `ChildSequenceId`, drawn in its frame.
    fn child_animation(
        &mut self,
        object: &Object,
        props: &Props,
        frame: &Frame,
        node: &str,
        depth: usize,
    ) {
        let id = match self.sections.extend(object.extend_data_offset) {
            Some(Extend::ChildAnimationRoot(root)) => Some(root.animation_id),
            _ => None,
        };
        let Some(animation) = id.and_then(|id| self.animation(i64::from(id))) else {
            self.skip(node, "its extend data names no animation");
            return;
        };
        let sequence_id = props.int("ChildSequenceId", -1);
        let sequence = (0..usize::from(animation.sequence_num))
            .find(|at| {
                self.animation_sequence(animation, *at)
                    .is_some_and(|sequence| i64::from(sequence.id) == sequence_id)
            })
            .unwrap_or(0);
        let frame_number = if props.int("ChildAnimPlay", 1) == 0 {
            0.0
        } else {
            self.request.frame
        };
        let playing = Playing {
            animation,
            sequence,
            frame: frame_number,
        };
        self.play(&playing, frame, node, depth);
    }

    fn quad(
        &mut self,
        props: &Props,
        frame: &Frame,
        textured: bool,
        node: &str,
    ) -> Result<Quad, WalkSkipError> {
        let size = props
            .get("Size")
            .and_then(super::state::Prop::vector)
            .ok_or(WalkSkipError::MissingSize)?;
        let point = props.int("ControlPoint", 0);
        let (w, h) = (size[0], size[1]);
        let x0 = -w * control_fraction(point & 3);
        let y0 = -h * control_fraction((point >> 2) & 3);
        let local = [[x0, y0], [x0 + w, y0], [x0, y0 + h], [x0 + w, y0 + h]];
        let corners = local.map(|corner| frame.point(corner));
        let blend = self.blend(props.int("BlendState", 0))?;
        for (name, what) in [("Reverse", "Reverse"), ("Tiling", "Tiling")] {
            if props.int(name, 0) != 0 {
                self.report.unread(format!("{what} {}", props.int(name, 0)));
            }
        }
        let texture = if textured {
            Some(self.texture(props, node)?)
        } else {
            None
        };
        Ok(Quad {
            node: node.to_owned(),
            corners,
            colors: vertex_colors(props),
            texture,
            blend,
            adjust: self.color,
        })
    }

    /// The blend of `BlendState` `mode`, noting a state drawn in another's place and a constant
    /// factor taken as 1.
    fn blend(&mut self, mode: i64) -> Result<super::blend::Blend, WalkSkipError> {
        let blend = self
            .blends
            .blend(mode)
            .ok_or(WalkSkipError::MissingBlendAlpha)?;
        if let Some(why) = &blend.substituted {
            self.report.unread(why.clone());
        }
        let (color, alpha) = (blend.desc.color(), blend.desc.alpha());
        let constant = [color.src, color.dest, alpha.src, alpha.dest]
            .into_iter()
            .any(|factor| {
                matches!(
                    factor,
                    BlendFactor::ConstantColor | BlendFactor::OneMinusConstantColor
                )
            });
        if constant {
            self.report.unread(format!(
                "{}: the draw's constant blend factor, taken as 1",
                blend.state
            ));
        }
        Ok(blend)
    }

    /// The `TEXTURE` record the property `Texture` names.
    fn texture_record(
        &self,
        props: &Props,
    ) -> Result<&'a crate::gui::resources::Texture, WalkSkipError> {
        let id = props.int("Texture", -1);
        let sections = self.sections;
        sections
            .textures
            .iter()
            .find(|texture| i64::from(texture.id) == id)
            .ok_or(WalkSkipError::MissingTextureRecord(id))
    }

    fn texture(&mut self, props: &Props, node: &str) -> Result<TextureUv, WalkSkipError> {
        let record = self.texture_record(props)?;
        let rect = props
            .get("mTextureRect")
            .and_then(super::state::Prop::vector)
            .ok_or(WalkSkipError::MissingTextureRect)?;
        if props.get("SamplerState").is_some() {
            self.report.unread("SamplerState (drawn nearest)");
        }
        let _ = node;
        let [l, t, r, b] = rect;
        let [iu, iv] = record.inv_size;
        let uv = [
            [l * iu, t * iv],
            [r * iu, t * iv],
            [l * iu, b * iv],
            [r * iu, b * iv],
        ];
        Ok(TextureUv {
            source: TextureSource::Screen { id: record.id },
            uv,
        })
    }

    fn drawn(&mut self, quad: &Quad, kind: &str) {
        let xs = quad.corners.map(|corner| corner[0]);
        let ys = quad.corners.map(|corner| corner[1]);
        let low = |values: [f32; 4]| values.into_iter().fold(f32::INFINITY, f32::min);
        let high = |values: [f32; 4]| values.into_iter().fold(f32::NEG_INFINITY, f32::max);
        self.report.drawn.push(Drawn {
            node: quad.node.clone(),
            kind: kind.to_owned(),
            state: quad.blend.state.clone(),
            bounds: [low(xs), low(ys), high(xs), high(ys)],
        });
    }

    fn skip(&mut self, node: &str, why: &str) {
        self.report.skipped.push(Skipped {
            node: node.to_owned(),
            why: why.to_owned(),
        });
    }

    fn name(&self, offset: u32) -> String {
        self.sections
            .string(offset)
            .map(|text| String::from_utf8_lossy(text).into_owned())
            .unwrap_or_default()
    }
}

/// `items[first..first + count]`, empty where it is past the list.
fn range<T>(items: &[T], first: u32, count: u32) -> &[T] {
    let (Ok(first), Ok(count)) = (usize::try_from(first), usize::try_from(count)) else {
        return &[];
    };
    items
        .get(first..first.saturating_add(count))
        .unwrap_or_default()
}

fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}/{name}")
    }
}

/// A node's placement from its properties: `PosX`, `PosY`, `Rotation`, `SclX`, `SclY` and the
/// reference flags, each at its default where unset.
fn local(props: &Props, instance: Option<InstanceAnchor>) -> Local {
    Local {
        position: [props.float("PosX", 0.0), props.float("PosY", 0.0)],
        rotation: props.float("Rotation", 0.0),
        scale: [props.float("SclX", 1.0), props.float("SclY", 1.0)],
        reference_position: props.int("ReferencePosition", 1) != 0,
        reference_rotation: props.int("ReferenceRotation", 1) != 0,
        reference_scale: [
            props.int("ReferenceScaleX", 3),
            props.int("ReferenceScaleY", 3),
        ],
        instance,
    }
}

/// How far the control point is along a side: left or top 0, centre a half, right or bottom 1.
fn control_fraction(value: i64) -> f32 {
    match value {
        1 => 0.5,
        2 => 1.0,
        _ => 0.0,
    }
}

/// The four corners' colours, `cGUIObjPolygon::mColor` (left-top, right-top, left-bottom,
/// right-bottom), each setter applied in the order it was set: `VertexColor` all four, `Up`
/// the top two, `Down` the bottom two, `Left` and `Right` their sides, `LT`… one each. White
/// where none is set.
fn vertex_colors(props: &Props) -> [[f32; 4]; 4] {
    let mut colors = [[255.0; 4]; 4];
    for (name, value) in props.in_set_order("VertexColor") {
        let Some(color) = value.vector() else {
            continue;
        };
        let corners: &[usize] = match name {
            "VertexColor" => &[0, 1, 2, 3],
            "VertexColorUp" => &[0, 1],
            "VertexColorDown" => &[2, 3],
            "VertexColorLeft" => &[0, 2],
            "VertexColorRight" => &[1, 3],
            "VertexColorLT" => &[0],
            "VertexColorRT" => &[1],
            "VertexColorLB" => &[2],
            "VertexColorRB" => &[3],
            _ => &[],
        };
        for corner in corners {
            if let Some(slot) = colors.get_mut(*corner) {
                *slot = color;
            }
        }
    }
    colors.map(|color| color.map(|channel| channel / 255.0))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a view's side is a few thousand pixels"
)]
const fn to_f32(value: i32) -> f32 {
    value as f32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a view's side is a few thousand pixels"
)]
const fn u32_to_f32(value: u32) -> f32 {
    value as f32
}
