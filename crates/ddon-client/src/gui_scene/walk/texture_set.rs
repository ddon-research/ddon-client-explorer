//! `cGUIObjTextureSet`: quads from the screen's vertices.
//!
//! The object's extend data (`cGUIObjTextureSet::setExtendData`) is `mDataNum`, the first
//! vertex `mVertexBufferOffset`, then `mDataNum` bounding rectangles. `draw` submits the
//! screen's vertex buffer from that vertex as one strip of `6·mDataNum − 2` vertices: each quad
//! four vertices (left-top, right-top, left-bottom, right-bottom) and two repeated between
//! quads. A vertex (`nGUI::VERTEX`) is its place in the object's frame, a colour and its
//! texture coordinate in the texture's texels; the quad's colour is the object's first corner
//! colour, which `draw` passes as a constant.

use super::{NONE, Walk, vertex_colors};
use crate::gui::records::Object;
use crate::gui_scene::place::Frame;
use crate::gui_scene::state::Props;
use crate::gui_scene::{Quad, Step, TextureSource, TextureUv};

/// `nGUI::VERTEX`'s size: x, y, z, colour, u, v.
const VERTEX: usize = 24;
/// The vertices from one quad's first to the next's.
const STRIDE: usize = 6;

/// One `nGUI::VERTEX`: its place and texture coordinate.
struct Vertex {
    place: [f32; 2],
    texel: [f32; 2],
}

impl Walk<'_> {
    /// The quads of a `cGUIObjTextureSet`, each drawn as a texture quad.
    pub(super) fn texture_set(
        &mut self,
        object: &Object,
        props: &Props,
        frame: &Frame,
        node: &str,
    ) {
        match self.set_quads(object, props, frame, node) {
            Ok(quads) => {
                if props.int("Mask", 0) != 0 {
                    self.report
                        .unread("a texture set's mask (its quads drawn, no mask written)");
                }
                for quad in quads {
                    self.drawn(&quad, "texture set");
                    self.steps.push(Step::Draw(quad));
                }
            }
            Err(why) => self.skip(node, &why),
        }
    }

    fn set_quads(
        &mut self,
        object: &Object,
        props: &Props,
        frame: &Frame,
        node: &str,
    ) -> Result<Vec<Quad>, String> {
        let extend = usize::try_from(object.extend_data_offset)
            .ok()
            .filter(|_| object.extend_data_offset != NONE)
            .and_then(|at| self.sections.extend_data.get(at..))
            .ok_or("no extend data")?;
        let word = |at: usize| {
            extend
                .get(at..at + 4)
                .and_then(|bytes| bytes.first_chunk::<4>())
                .map(|bytes| u32::from_le_bytes(*bytes))
                .and_then(|word| usize::try_from(word).ok())
                .ok_or("its extend data is short")
        };
        let (count, first) = (word(0)?, word(4)?);
        let record = self.texture_record(props)?;
        let [iu, iv] = record.inv_size;
        let id = record.id;
        let blend = self.blend(props.int("BlendState", 0))?;
        if props.get("SamplerState").is_some() {
            self.report.unread("SamplerState (drawn nearest)");
        }
        let color = vertex_colors(props)[0];
        (0..count)
            .map(|quad| {
                let start = first + quad * STRIDE;
                let corners: [Vertex; 4] = [0, 1, 2, 3]
                    .map(|at| self.vertex(start + at))
                    .into_iter()
                    .collect::<Option<Vec<_>>>()
                    .and_then(|vertices| vertices.try_into().ok())
                    .ok_or_else(|| format!("its quad {quad} is past the screen's vertices"))?;
                Ok(Quad {
                    node: format!("{node}#{quad}"),
                    corners: corners.each_ref().map(|vertex| frame.point(vertex.place)),
                    colors: [color; 4],
                    texture: Some(TextureUv {
                        source: TextureSource::Screen { id },
                        uv: corners
                            .each_ref()
                            .map(|vertex| [vertex.texel[0] * iu, vertex.texel[1] * iv]),
                    }),
                    blend: blend.clone(),
                    adjust: self.color,
                })
            })
            .collect()
    }

    /// The vertex `index` of the screen's vertices.
    fn vertex(&self, index: usize) -> Option<Vertex> {
        let start = index.checked_mul(VERTEX)?;
        let bytes = self.sections.vertices.get(start..start + VERTEX)?;
        let float = |at: usize| {
            bytes
                .get(at..at + 4)
                .and_then(|bytes| bytes.first_chunk::<4>())
                .map(|bytes| f32::from_le_bytes(*bytes))
        };
        Some(Vertex {
            place: [float(0)?, float(4)?],
            texel: [float(16)?, float(20)?],
        })
    }
}
