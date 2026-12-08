//! Screens (rGUI) with instances, animations and objects, built node by node for the drawing's
//! tests: each node's class and init parameters, an object's keyed parameters per sequence, and
//! the texture records its quads name.

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::core::Resource;
use ddon_client::dti::class_id;
use ddon_client::gui::records::{
    Animation, InitParam, Instance, Key, ObjSequence, Object, Param, Sequence,
};
use ddon_client::gui::resources::Texture;
use ddon_client::gui::sections::Sections;
use ddon_client::gui::values::Value;
use ddon_client::gui::{Gui, Screen};
use ddon_client::shader::{
    BlendDesc, Effect, Object as StateObject, ObjectBody, Shader, WriteMask,
};

const NONE: u32 = u32::MAX;

/// A parameter's value, by its `nGUI::PARAM_TYPE`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum P {
    /// `PARAM_TYPE_INT`, in the 32-bit pool.
    Int(i32),
    /// `PARAM_TYPE_FLOAT`, in the 32-bit pool.
    Float(f32),
    /// `PARAM_TYPE_BOOL`, in the 8-bit pool.
    Bool(bool),
    /// `PARAM_TYPE_VECTOR`, in the 128-bit pool.
    Vector([f32; 4]),
    /// `PARAM_TYPE_INIT_INT`, the word itself.
    InitInt(i32),
}

/// A key of a keyed parameter: its frame, its `nGUI::KEY::MODE` and its value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct K(pub u32, pub u8, pub P);

/// A keyed parameter waiting to be laid out: its name and keys.
#[derive(Clone, Debug, PartialEq)]
struct Keyed {
    name: String,
    keys: Vec<K>,
    /// Each key's `curveOffset`.
    curve: u32,
}

/// A screen built node by node.
#[derive(Debug, Default)]
pub struct ScreenBuilder {
    sections: Sections,
    /// Each object's keyed parameters per sequence, laid out by [`Self::build`].
    keyed: Vec<Vec<Vec<Keyed>>>,
    /// Each object's animation, by index.
    owner: Vec<usize>,
    view_size: [i32; 2],
}

impl ScreenBuilder {
    /// An empty screen of `viewSize` 1280x720.
    pub fn new() -> Self {
        Self {
            view_size: [1280, 720],
            ..Self::default()
        }
    }

    /// The screen's `viewSize`.
    #[must_use]
    pub const fn view_size(mut self, size: [i32; 2]) -> Self {
        self.view_size = size;
        self
    }

    fn string(&mut self, text: &str) -> u32 {
        let strings = &mut self.sections.strings;
        let at = u32::try_from(strings.len()).expect("the pool is small");
        strings.extend_from_slice(text.as_bytes());
        strings.push(0);
        at
    }

    fn value(&mut self, value: P) -> (u8, Value) {
        let pool = |pool: &mut Vec<u8>, bytes: &[u8]| {
            let at = u32::try_from(pool.len()).expect("the pool is small");
            pool.extend_from_slice(bytes);
            at
        };
        let sections = &mut self.sections;
        match value {
            P::Int(value) => (
                1,
                Value::Pool32(pool(&mut sections.values32, &value.to_le_bytes())),
            ),
            P::Float(value) => (
                2,
                Value::Pool32(pool(&mut sections.values32, &value.to_le_bytes())),
            ),
            P::Bool(value) => (
                3,
                Value::Pool8(pool(&mut sections.values8, &[u8::from(value)])),
            ),
            P::Vector(value) => {
                let bytes: Vec<u8> = value.iter().flat_map(|lane| lane.to_le_bytes()).collect();
                (4, Value::Pool128(pool(&mut sections.values128, &bytes)))
            }
            P::InitInt(value) => (18, Value::Inline(value.cast_unsigned())),
        }
    }

    /// Appends `props` as init parameters: their first index and count.
    fn init(&mut self, props: &[(&str, P)]) -> (u32, u32) {
        let first = u32::try_from(self.sections.init_params.len()).expect("few");
        for (name, value) in props {
            let prop_name_offset = self.string(name);
            let (param_type, value) = self.value(*value);
            self.sections.init_params.push(InitParam {
                param_type,
                prop_name_offset,
                value,
            });
        }
        (first, u32::try_from(props.len()).expect("few"))
    }

    /// An instance of class `class` named `name` with `props`, the last child of `parent`
    /// (an instance index) or a top instance after the others; its index.
    pub fn instance(
        &mut self,
        name: &str,
        class: &str,
        props: &[(&str, P)],
        parent: Option<usize>,
    ) -> usize {
        let (init_param_index, init_param_num) = self.init(props);
        let name_offset = self.string(name);
        let index = self.sections.instances.len();
        self.sections.instances.push(Instance {
            id: u32::try_from(index).expect("few"),
            attr: 0,
            next_index: NONE,
            child_index: NONE,
            init_param_num,
            name_offset,
            dti_id: class_id(class),
            init_param_index,
            extend_data_offset: NONE,
        });
        let instances = &mut self.sections.instances;
        match parent {
            Some(parent) => {
                let first = instances[parent].child_index;
                match tail(first, |at| instances[at].next_index) {
                    Some(last) => instances[last].next_index = to_u32(index),
                    None => instances[parent].child_index = to_u32(index),
                }
            }
            None if index == 0 => {}
            None => {
                let last = tail(0, |at| instances[at].next_index).expect("the first instance");
                instances[last].next_index = to_u32(index);
            }
        }
        index
    }

    /// An animation of id `id` with its sequences (name, frame count) and its root object;
    /// the root object's index.
    pub fn animation(&mut self, id: u32, name: &str, sequences: &[(&str, u32)]) -> usize {
        let name_offset = self.string(name);
        let sequence_index = u32::try_from(self.sections.sequences.len()).expect("few");
        for (at, (sequence, frames)) in sequences.iter().enumerate() {
            let name_offset = self.string(sequence);
            self.sections.sequences.push(Sequence {
                id: u32::try_from(at).expect("few") + 1,
                frame_count: *frames,
                name_offset,
            });
        }
        let object_index = u32::try_from(self.sections.objects.len()).expect("few");
        self.sections.animations.push(Animation {
            id,
            object_num: 0,
            sequence_num: u16::try_from(sequences.len()).expect("few"),
            drawable_object_num: 0,
            animate_param_num: 0,
            object_index,
            name_offset,
            sequence_index,
        });
        let animation = self.sections.animations.len() - 1;
        self.push_object(animation, name, "cGUIObjRoot", &[], NONE)
    }

    fn push_object(
        &mut self,
        animation: usize,
        name: &str,
        class: &str,
        props: &[(&str, P)],
        extend: u32,
    ) -> usize {
        let (init_param_index, init_param_num) = self.init(props);
        let name_offset = self.string(name);
        let index = self.sections.objects.len();
        let sequences = usize::from(self.sections.animations[animation].sequence_num);
        self.sections.objects.push(Object {
            id: u32::try_from(index).expect("few"),
            init_param_num: u8::try_from(init_param_num).expect("few"),
            animate_param_num: 0,
            next_index: NONE,
            child_index: NONE,
            name_offset,
            dti_id: class_id(class),
            init_param_index,
            obj_sequence_index: 0,
            extend_data_offset: extend,
        });
        self.sections.animations[animation].object_num += 1;
        self.keyed.push(vec![Vec::new(); sequences]);
        self.owner.push(animation);
        index
    }

    /// An object of class `class` named `name` with `props`, the last child of the object
    /// `parent`; its index.
    pub fn object(&mut self, parent: usize, name: &str, class: &str, props: &[(&str, P)]) -> usize {
        let animation = self.owner[parent];
        let index = self.push_object(animation, name, class, props, NONE);
        self.adopt(parent, index);
        index
    }

    /// A `cGUIObjChildAnimationRoot` under `parent` playing the animation `child` (its id in
    /// the object's extend data); its index.
    pub fn child_root(
        &mut self,
        parent: usize,
        name: &str,
        child: u32,
        props: &[(&str, P)],
    ) -> usize {
        let animation = self.owner[parent];
        let extend = u32::try_from(self.sections.extend_data.len()).expect("small");
        self.sections
            .extend_data
            .extend_from_slice(&child.to_le_bytes());
        let index = self.push_object(animation, name, "cGUIObjChildAnimationRoot", props, extend);
        self.adopt(parent, index);
        index
    }

    /// A `cGUIObjTextureSet` under `parent` whose quads are `quads`, each four vertices
    /// (left-top, right-top, left-bottom, right-bottom) of x, y, u and v, laid out as the
    /// screen's strip with two repeated vertices between quads; its index.
    pub fn texture_set(
        &mut self,
        parent: usize,
        name: &str,
        props: &[(&str, P)],
        quads: &[[[f32; 4]; 4]],
    ) -> usize {
        let animation = self.owner[parent];
        let first = self.sections.vertices.len() / 24;
        let mut strip: Vec<[f32; 4]> = Vec::new();
        for (at, quad) in quads.iter().enumerate() {
            if at > 0 {
                strip.push(*strip.last().expect("a quad before"));
                strip.push(quad[0]);
            }
            strip.extend_from_slice(quad);
        }
        for [x, y, u, v] in strip {
            for value in [x, y, 0.0] {
                self.sections
                    .vertices
                    .extend_from_slice(&value.to_le_bytes());
            }
            self.sections
                .vertices
                .extend_from_slice(&0_u32.to_le_bytes());
            for value in [u, v] {
                self.sections
                    .vertices
                    .extend_from_slice(&value.to_le_bytes());
            }
        }
        let extend = u32::try_from(self.sections.extend_data.len()).expect("small");
        let data = &mut self.sections.extend_data;
        data.extend_from_slice(&u32::try_from(quads.len()).expect("few").to_le_bytes());
        data.extend_from_slice(&u32::try_from(first).expect("few").to_le_bytes());
        for quad in quads {
            for value in [quad[0][0], quad[0][1], quad[3][0], quad[3][1]] {
                data.extend_from_slice(&value.to_le_bytes());
            }
        }
        let index = self.push_object(animation, name, "cGUIObjTextureSet", props, extend);
        self.adopt(parent, index);
        index
    }

    /// An `MtHermiteCurve` (eight `x`, then eight `y`) in the extend data, for the keys
    /// [`Self::keyed_on_curve`] gives it: its offset.
    pub fn curve(&mut self, points: [f32; 16]) -> u32 {
        let at = u32::try_from(self.sections.extend_data.len()).expect("small");
        for point in points {
            self.sections
                .extend_data
                .extend_from_slice(&point.to_le_bytes());
        }
        at
    }

    /// Makes the object `index` the last child of `parent`.
    fn adopt(&mut self, parent: usize, index: usize) {
        let objects = &mut self.sections.objects;
        match tail(objects[parent].child_index, |at| objects[at].next_index) {
            Some(last) => objects[last].next_index = to_u32(index),
            None => objects[parent].child_index = to_u32(index),
        }
    }

    /// A keyed parameter `name` of `object` in its animation's sequence `sequence` (its place).
    pub fn keyed(&mut self, object: usize, sequence: usize, name: &str, keys: &[K]) {
        self.keyed_on_curve(object, sequence, name, keys, 0);
    }

    /// [`Self::keyed`] with each key's `curveOffset` at `curve` ([`Self::curve`]).
    pub fn keyed_on_curve(
        &mut self,
        object: usize,
        sequence: usize,
        name: &str,
        keys: &[K],
        curve: u32,
    ) {
        self.keyed[object][sequence].push(Keyed {
            name: name.to_owned(),
            keys: keys.to_vec(),
            curve,
        });
    }

    /// A `TEXTURE` record of `id` whose texture is `width` by `height` pixels.
    pub fn texture(&mut self, id: u32, width: f32, height: f32) {
        self.sections.textures.push(Texture {
            id,
            rtype: 0,
            resize: false,
            l: 0,
            t: 0,
            r: 0,
            b: 0,
            clamp: [0.0, 0.0, 1.0, 1.0],
            inv_size: [1.0 / width, 1.0 / height],
            path_offset: NONE,
            name_offset: NONE,
        });
    }

    /// The screen: each object's sequences and keyed parameters laid out.
    pub fn build(mut self) -> Screen {
        for object in 0..self.sections.objects.len() {
            self.sections.objects[object].obj_sequence_index =
                u32::try_from(self.sections.obj_sequences.len()).expect("few");
            for sequence in std::mem::take(&mut self.keyed[object]) {
                let param_index = u32::try_from(self.sections.params.len()).expect("few");
                let param_num = u8::try_from(sequence.len()).expect("few");
                for Keyed { name, keys, curve } in sequence {
                    self.param(&name, &keys, curve);
                }
                self.sections.obj_sequences.push(ObjSequence {
                    attr: 0,
                    init_param_num: 0,
                    param_num,
                    loop_start: 0,
                    frame_count: 0,
                    init_param_index: 0,
                    param_index,
                });
            }
        }
        Screen {
            attr: 0,
            update_time: 0,
            instance_id: 0,
            flow_id: 0,
            variable_id: 0,
            start_instance_index: 0,
            font_filter_num: 0,
            inst_exe_param_num: 0,
            vertex_buffer_size: 0,
            base_z: 0,
            framerate_mode: 0,
            language_setting_no: 0,
            view_size: self.view_size,
            start_flow_index: 0,
            inst_exe_param_offset: 0,
            sections: self.sections,
        }
    }

    fn param(&mut self, name: &str, keys: &[K], curve: u32) {
        let prop_name_offset = self.string(name);
        let frame_offset = u32::try_from(self.sections.keys.len()).expect("few");
        let mut first = None;
        for key in keys {
            let (param_type, value) = self.value(key.2);
            first.get_or_insert((param_type, value));
            self.sections.keys.push(Key {
                frame: key.0,
                mode: key.1,
                curve_offset: curve,
            });
        }
        let (param_type, value) = first.expect("a keyed parameter has a key");
        self.sections.params.push(Param {
            param_type,
            key_num: u16::try_from(keys.len()).expect("few"),
            parent_id: 0,
            prop_name_offset,
            frame_offset,
            value,
        });
    }

    /// The screen as a PC file.
    pub fn bytes(self) -> Vec<u8> {
        Gui::V21f13(Box::new(self.build()))
            .write(Layout::Pc)
            .expect("the screen writes")
    }
}

/// A PC effect file whose one object is `BSBlendAlpha` as `DDOShaderPackage.mfx` defines it
/// (SrcAlpha, InvSrcAlpha, Add): the blend of a screen's `BlendState` 1, and of every mode
/// drawn in a mode's place.
pub fn blend_alpha_effect() -> Vec<u8> {
    let desc = BlendDesc {
        atc_enable: false,
        blend_enable: 1,
        blend_src: 4,
        blend_dest: 5,
        blend_op: 0,
        blend_asrc: 1,
        blend_adest: 0,
        blend_aop: 0,
        wmask: [WriteMask::ALL; 8],
    };
    Shader::V33(Effect {
        shader_version: 0,
        objects: vec![Some(StateObject {
            name: Some(Text::from("BSBlendAlpha")),
            sname: None,
            kind: ddon_client::shader::BLEND,
            attr: 0,
            sindex: 0,
            index: 0,
            hash: u32::MAX,
            body: ObjectBody::Blend(desc),
        })],
        string_pool: vec![Text::default(), Text::from("BSBlendAlpha")],
        fill: 0,
    })
    .write(Layout::Pc)
    .expect("the effect file writes")
}

/// The last node of the list from `first`, each node's next through `next`; `None` for an
/// empty list.
fn tail(first: u32, next: impl Fn(usize) -> u32) -> Option<usize> {
    let mut at = usize::try_from(first).ok().filter(|_| first != NONE)?;
    loop {
        let following = next(at);
        if following == NONE {
            return Some(at);
        }
        at = usize::try_from(following).expect("an index");
    }
}

fn to_u32(index: usize) -> u32 {
    u32::try_from(index).expect("few")
}
