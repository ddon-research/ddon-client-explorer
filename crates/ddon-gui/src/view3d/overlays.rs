//! GPU overlay synchronization (`UploadedWire`, `UploadedBillboards`) and live
//! [`MaterialPatch`](ddon_render::MaterialPatch) application for [`super::Viewport`].

use crate::handlers::material_edit::{PendingMaterialPatch, material_name_matches};
use ddon_render::{
    BillboardBatch, Camera, Renderer, Uploaded, UploadedBillboards, UploadedWire, WireOverlay,
};
use std::sync::Arc;

/// Applies pending live material patches onto `uploaded` via [`Uploaded::patch_material`]
/// without rebuilding vertex or index buffers.
pub(super) fn apply_material_patches(
    renderer: &Renderer,
    uploaded: &mut Uploaded,
    patches: &[PendingMaterialPatch],
) {
    let count = uploaded.material_count();
    if count == 0 || patches.is_empty() {
        return;
    }
    for pending in patches {
        let matched = (0..count).find(|&idx| {
            uploaded.material(idx).is_some_and(|m| {
                material_name_matches(m.name.as_deref(), pending.material_name_hash)
            })
        });
        let target_idx =
            matched.or_else(|| (pending.material_index < count).then_some(pending.material_index));
        if let Some(idx) = target_idx {
            let _ = renderer.patch_material(uploaded, idx, &pending.patch);
        }
    }
}

/// Uploads or updates `slot` from `wire` keyed by `Arc::as_ptr`.
pub(super) fn sync_wire<'a>(
    renderer: &Renderer,
    slot: &'a mut Option<(usize, UploadedWire)>,
    wire: Option<&Arc<WireOverlay>>,
) -> Option<&'a UploadedWire> {
    let Some(wire) = wire else {
        *slot = None;
        return None;
    };
    if wire.is_empty() {
        *slot = None;
        return None;
    }
    let addr = Arc::as_ptr(wire).addr();
    let needs_upload = slot.as_ref().is_none_or(|(at, _)| *at != addr);
    if needs_upload {
        let uploaded = match slot.take() {
            Some((_, mut prev)) => {
                prev.update(renderer, wire);
                prev
            }
            None => renderer.upload_wire(wire),
        };
        *slot = Some((addr, uploaded));
    }
    slot.as_ref().map(|(_, u)| u)
}

/// Uploads or updates `slot` from `billboards` keyed by `Arc::as_ptr`, refreshing
/// camera-sorted geometry only when `batch` changes or `camera.eye` moves with multiple
/// alpha-blended billboards.
pub(super) fn sync_billboards<'a>(
    renderer: &Renderer,
    slot: &'a mut Option<(usize, UploadedBillboards)>,
    billboards: Option<&Arc<BillboardBatch>>,
    camera: &Camera,
) -> Option<&'a UploadedBillboards> {
    let Some(batch) = billboards else {
        *slot = None;
        return None;
    };
    if batch.is_empty() {
        *slot = None;
        return None;
    }
    let addr = Arc::as_ptr(batch).addr();
    let needs_upload = slot.as_ref().is_none_or(|(at, _)| *at != addr);
    if needs_upload {
        let uploaded = if let Some((_, mut prev)) = slot.take() {
            prev.update(renderer, batch, Some(camera));
            prev
        } else {
            let Ok(uploaded) = renderer.upload_billboards_for_camera(batch, Some(camera)) else {
                return None;
            };
            uploaded
        };
        *slot = Some((addr, uploaded));
    } else if let Some((_, uploaded)) = slot.as_mut()
        && uploaded.needs_camera_resort(camera)
    {
        uploaded.update(renderer, batch, Some(camera));
    }
    slot.as_ref().map(|(_, u)| u)
}
