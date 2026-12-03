//! A model of one triangle and the effect file whose input layout its vertices are in, for the
//! model tests.

use ddon_client::Text;
use ddon_client::core::Word;
use ddon_client::model::vertex::Format;
use ddon_client::model::{Joint, MaterialName, Model, ModelInfo, Primitive};
use ddon_client::shader::{ConstantBuffer, Effect, InputElement, InputLayout, Object, ObjectBody};

/// The material name of every primitive.
pub(crate) const MATERIAL: &str = "body";

/// An input element of `count` units of `format` at `offset`, its `start` 0.
pub(crate) fn element(
    sname: &str,
    sindex: u8,
    format: Format,
    count: u8,
    offset: u16,
) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex,
        format: format.ief(),
        count,
        start: 0,
        offset,
        instance: false,
    }
}

/// An element after the F32 position at offset 0, and the bytes of one vertex of it.
pub(crate) struct Extra {
    pub(crate) elements: Vec<InputElement>,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) fn extra(elements: Vec<InputElement>, bytes: &[u8]) -> Extra {
    Extra {
        elements,
        bytes: bytes.to_vec(),
    }
}

/// An effect file whose object 1 is a layout of a position of three floats then `extra`, and
/// object 2 the texture `tAlbedoMap`.
pub(crate) fn effect(extra: &Extra) -> Effect {
    let mut elements = vec![element("Position", 0, Format::F32, 3, 0)];
    elements.extend(extra.elements.iter().cloned());
    let layout = InputLayout {
        stride: u16::try_from(12 + extra.bytes.len()).expect("a stride"),
        elements,
    };
    let object = |name: &str, kind, body| Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 1,
        hash: 0,
        body,
    };
    let buffer = ConstantBuffer {
        id: 0,
        variables: Vec::new(),
        initial_values: Vec::new(),
    };
    Effect {
        shader_version: 0,
        objects: vec![
            None,
            Some(object("IATest", 9, ObjectBody::InputLayout(layout))),
            Some(object("tAlbedoMap", 1, ObjectBody::ConstantBuffer(buffer))),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

/// A model of one triangle, its vertices a position and `extra` each, with `joints` joints.
pub(crate) fn model(extra: &Extra, joints: u8) -> Model {
    let stride = 12 + extra.bytes.len();
    let mut vertices = Vec::new();
    for vertex in 0..3u8 {
        for value in [f32::from(vertex), 1.0 - f32::from(vertex), 0.5] {
            vertices.extend(value.to_le_bytes());
        }
        vertices.extend(&extra.bytes);
    }
    let primitive = Primitive {
        draw_mode: 1,
        vertex_num: 3,
        parts_no: 0,
        material_no: 0,
        lod: 0xff,
        disp: true,
        shape: false,
        sort: false,
        weight_num: 0,
        alphapri: 0,
        vertex_stride: u8::try_from(stride).expect("a stride"),
        topology: 3,
        binormal_flip: false,
        bridge: false,
        vertex_ofs: 0,
        vertex_base: 0,
        inputlayout: 1,
        index_ofs: 0,
        index_num: 3,
        index_base: 0,
        envelope: 0,
        connect_id: 1,
        min_index: 0,
        max_index: 2,
        boundary: Word(0),
        boundaries: Vec::new(),
    };
    let identity = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    Model {
        vertex_num: None,
        polygon_num: None,
        texture_num: 0,
        bounding_sphere: [0.0; 4],
        bounding_box: [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0],
        model_info: ModelInfo {
            middist: 0,
            lowdist: 0,
            light_group: 0,
            memory: 0,
            reserved: 0,
        },
        joints: (0..joints)
            .map(|no| Joint {
                no,
                parent: if no == 0 { 0xff } else { no - 1 },
                symmetry: no,
                reserved: 0,
                radius: 1.0,
                length: 1.0,
                offset: [0.0; 3],
                local: identity,
                inverse: identity,
            })
            .collect(),
        joint_table: if joints == 0 { vec![] } else { vec![0xff; 256] },
        parts: Vec::new(),
        materials: vec![MaterialName(Text::from(MATERIAL))],
        primitives: vec![primitive],
        vertices,
        indices: [0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()).collect(),
        rcn: None,
    }
}

/// [`model`] with its triangle a second time, as a second primitive of `draw_mode` and `lod`
/// whose vertices follow the first one's.
pub(crate) fn two_primitives(extra: &Extra, joints: u8, draw_mode: u16, lod: u8) -> Model {
    let mut model = model(extra, joints);
    let mut second = model.primitives[0].clone();
    second.draw_mode = draw_mode;
    second.lod = lod;
    second.vertex_ofs = 3;
    second.index_ofs = 3;
    second.min_index = 3;
    second.max_index = 5;
    model.primitives.push(second);
    let triangle = model.vertices.clone();
    model.vertices.extend(triangle);
    model
        .indices
        .extend([3u16, 4, 5].iter().flat_map(|index| index.to_le_bytes()));
    model
}
