//! A primitive whose mesh the document lacks. One the normal view does not draw is read from the
//! bytes the sidecar holds of it, since an editor that keeps only the meshes a node names
//! writes a document without it; where the sidecar holds none, the import is refused. Any
//! other primitive is left out of the model. Each gives a note.

use super::{Read, refused};
use crate::model::invert::{self, Target};
use crate::model::sidecar::{PrimitiveMap, StoredBytes};
use crate::model::{ImportError, ImportSource};

/// Whether a primitive with no mesh in the document stays in the model: one that was exported
/// and that the normal view does not draw.
pub(in crate::model) fn stays(map: &PrimitiveMap) -> bool {
    map.refused.is_none() && map.hidden.is_some()
}

/// Primitive `index`, which has no mesh in the document: as the sidecar's bytes give it where
/// the normal view does not draw it, `None` where it is left out.
pub(super) fn read(
    source: &ImportSource<'_>,
    index: usize,
    notes: &mut Vec<String>,
) -> Result<Option<Read>, ImportError> {
    let map = &source.sidecar.primitives[index];
    if let Some(why) = &map.refused {
        notes.push(format!(
            "primitive {index} was not exported ({why}): left out of the model"
        ));
        return Ok(None);
    }
    let Some(hidden) = map.hidden else {
        notes.push(format!(
            "primitive {index} has no mesh in the document: left out of the model"
        ));
        return Ok(None);
    };
    let why = hidden.why();
    let Some(stored) = &map.stored else {
        return Err(refused(format!(
            "primitive {index} ({why}, which the normal view does not draw) has no mesh in the \
             document, and the sidecar holds no bytes of it: export the model again and import \
             with that sidecar"
        )));
    };
    let read = stored_read(source, index, stored)
        .map_err(|error| refused(format!("primitive {index}: {error}")))?;
    notes.push(format!(
        "primitive {index} ({why}, which the normal view does not draw) has no mesh in the \
         document: kept as the model stores it"
    ));
    Ok(Some(read))
}

/// Primitive `index` as the document's mesh of it would give it, from its stored bytes.
fn stored_read(
    source: &ImportSource<'_>,
    index: usize,
    stored: &StoredBytes,
) -> Result<Read, String> {
    let sidecar = source.sidecar;
    let primitive = &sidecar.model.primitives[index];
    let layout = primitive
        .input_layout(source.effect)
        .map_err(|error| error.to_string())?;
    let count = usize::from(primitive.vertex_num);
    let indices = usize::try_from(primitive.index_num).unwrap_or(usize::MAX);
    if stored.vertices.len() != count * usize::from(layout.stride)
        || stored.indices.len() / 2 != indices
    {
        return Err(format!(
            "the sidecar's bytes of it are not its {count} vertices and {indices} indices"
        ));
    }
    let target = Target {
        layout,
        client: sidecar.layout,
        elements: &sidecar.primitives[index].elements,
        model: &sidecar.model,
        count,
    };
    let tables = invert::exported(&target, &stored.vertices)?;
    let indices = stored
        .indices
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let stored = u32::from(u16::from_le_bytes(*pair));
            stored
                .checked_sub(primitive.vertex_ofs)
                .filter(|local| usize::try_from(*local).is_ok_and(|local| local < count))
                .ok_or_else(|| format!("the sidecar's index {stored} names none of its vertices"))
        })
        .collect::<Result<Vec<u32>, String>>()?;
    Ok(Read {
        tables,
        indices,
        count,
        material: None,
    })
}
