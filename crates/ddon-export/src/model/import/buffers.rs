//! The vertex and index buffers an import writes: in place as the sidecar lays them out, or
//! laid out again.

use super::Read;
use crate::model::ImportError;
use crate::model::sidecar::Sidecar;
use ddon_client::model::{Model, Primitive};
use std::ops::Range;

/// The stored indices of a primitive whose first vertex is `vertex_ofs`.
fn stored_indices(read: &Read, vertex_ofs: u32, index: usize) -> Result<Vec<u8>, ImportError> {
    let mut bytes = Vec::with_capacity(read.indices.len() * 2);
    for local in &read.indices {
        let stored = u16::try_from(u64::from(*local) + u64::from(vertex_ofs)).map_err(|_| {
            ImportError::IndexPastU16 {
                index,
                local: *local,
            }
        })?;
        bytes.extend(stored.to_le_bytes());
    }
    Ok(bytes)
}

/// Where a primitive's indices lie in the index buffer, in bytes.
fn index_range(primitive: &Primitive) -> Range<usize> {
    let start = usize::try_from(primitive.index_ofs).unwrap_or(usize::MAX / 4) * 2;
    let count = usize::try_from(primitive.index_num).unwrap_or(0) * 2;
    start..start.saturating_add(count)
}

/// `bytes` at `range` of `buffer`, which grows to hold them.
fn place(buffer: &mut Vec<u8>, range: Range<usize>, bytes: &[u8]) {
    if buffer.len() < range.end {
        buffer.resize(range.end, 0);
    }
    buffer[range].copy_from_slice(bytes);
}

/// The buffers as the sidecar lays them out: each primitive's bytes where it lies, the gaps'
/// bytes between.
pub(super) fn write_in_place(
    model: &mut Model,
    sidecar: &Sidecar,
    built: &[Option<(Vec<u8>, &Read)>],
) -> Result<(), ImportError> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for gap in &sidecar.vertex_gaps {
        place(
            &mut vertices,
            gap.offset..gap.offset + gap.bytes.len(),
            &gap.bytes,
        );
    }
    for gap in &sidecar.index_gaps {
        place(
            &mut indices,
            gap.offset..gap.offset + gap.bytes.len(),
            &gap.bytes,
        );
    }
    for (index, (built, primitive)) in built.iter().zip(&model.primitives).enumerate() {
        let Some((bytes, read)) = built else {
            continue;
        };
        let range = primitive
            .vertex_range()
            .map_err(|source| ImportError::Primitive {
                index,
                source: Box::new(ImportError::Schema(source)),
            })?;
        place(&mut vertices, range, bytes);
        let stored = stored_indices(read, primitive.vertex_ofs, index)?;
        place(&mut indices, index_range(primitive), &stored);
    }
    model.vertices = vertices;
    model.indices = indices;
    Ok(())
}

/// The buffers laid out again: the primitives one after another, those left out dropped.
pub(super) fn lay_out(
    model: &mut Model,
    built: &[Option<(Vec<u8>, &Read)>],
) -> Result<(), ImportError> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut primitives = Vec::new();
    for (index, (built, primitive)) in built.iter().zip(&model.primitives).enumerate() {
        let Some((bytes, read)) = built else {
            continue;
        };
        let mut primitive = primitive.clone();
        let too_far = |field: &'static str| ImportError::BufferFieldPastU32 { index, field };
        primitive.vertex_base =
            u32::try_from(vertices.len()).map_err(|_| too_far("vertex_base"))?;
        primitive.vertex_ofs = 0;
        primitive.index_base = 0;
        primitive.vertex_num = u16::try_from(read.count).map_err(|_| too_far("vertex_num"))?;
        primitive.index_ofs = u32::try_from(indices.len() / 2).map_err(|_| too_far("index_ofs"))?;
        primitive.index_num =
            u32::try_from(read.indices.len()).map_err(|_| too_far("index_num"))?;
        let stored = stored_indices(read, 0, index)?;
        let values = stored
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair));
        primitive.min_index = values.clone().min().unwrap_or(0);
        primitive.max_index = values.max().unwrap_or(0);
        vertices.extend_from_slice(bytes);
        indices.extend(stored);
        primitives.push(primitive);
    }
    model.vertices = vertices;
    model.indices = indices;
    model.primitives = primitives;
    model.vertex_num = None;
    model.polygon_num = None;
    Ok(())
}
