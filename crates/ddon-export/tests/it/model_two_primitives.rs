//! A model of two primitives, for the tests of a document that lacks one's mesh.

use ddon_client::model::Model;

/// `model`, of one triangle, with the triangle a second time as a second primitive of
/// `draw_mode` and `lod` whose vertices follow the first one's.
pub(crate) fn two_primitives(mut model: Model, draw_mode: u16, lod: u8) -> Model {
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
