//! GPU prototype cache and per-frame instanced encoding for the stage 3D viewport.

use super::{Paint, Refused, pixels};
use crate::stage_scene::InstancedStage;
use ddon_render::{InstanceBuffer, Renderer, TextureCache, Uploaded};
use eframe::egui_wgpu::wgpu;
use std::sync::Arc;

/// Persistent GPU resources for the active instanced stage: deduplicated texture cache,
/// per-prototype uploaded geometry keyed by `Arc<Scene>` address, and a reusable instance
/// buffer.
pub(super) struct StageGpuCache {
    pub(super) stage_id: u64,
    textures: TextureCache,
    prototypes: Vec<Option<(usize, Uploaded)>>,
    instance_buffer: InstanceBuffer,
}

impl StageGpuCache {
    pub(super) fn new(stage_id: u64, renderer: &Renderer) -> Self {
        Self {
            stage_id,
            textures: TextureCache::new(),
            prototypes: Vec::new(),
            instance_buffer: renderer.create_instance_buffer(),
        }
    }

    pub(super) fn sync(
        &mut self,
        renderer: &Renderer,
        stage: &InstancedStage,
        key: usize,
        refused: &Refused,
    ) -> bool {
        if self.prototypes.len() < stage.prototypes.len() {
            self.prototypes.resize_with(stage.prototypes.len(), || None);
        }
        for (idx, proto) in stage.prototypes.iter().enumerate() {
            let Some(scene) = proto else {
                self.prototypes[idx] = None;
                continue;
            };
            let ptr = Arc::as_ptr(scene).addr();
            if self.prototypes[idx]
                .as_ref()
                .is_some_and(|(p, _)| *p == ptr)
            {
                continue;
            }
            match renderer.upload_cached(scene, &mut self.textures) {
                Ok(uploaded) => self.prototypes[idx] = Some((ptr, uploaded)),
                Err(why) => {
                    refused.set(key, why.to_string());
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn encode(
        &mut self,
        renderer: &Renderer,
        stage: &InstancedStage,
        shot: &ddon_render::Shot,
        lights: &[ddon_render::plan::SceneLight],
        target: &ddon_render::Target,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let refs: Vec<Option<&Uploaded>> = self
            .prototypes
            .iter()
            .map(|slot| slot.as_ref().map(|(_, u)| u))
            .collect();
        let instances = stage.visible_instances();
        renderer.encode_instanced_with_lights(
            &refs,
            &instances,
            shot,
            lights,
            target,
            &mut self.instance_buffer,
            encoder,
        );
    }
}

impl super::Viewport {
    pub(super) fn prepare_instanced(
        &mut self,
        stage: &InstancedStage,
        paint: &Paint,
        key: usize,
        pixels_per_point: f32,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        self.uploaded = None;
        if self
            .stage_cache
            .as_ref()
            .is_none_or(|cache| cache.stage_id != stage.stage_id)
        {
            self.stage_cache = Some(StageGpuCache::new(stage.stage_id, &self.renderer));
        }
        let (width, height) = (
            pixels(paint.size.x, pixels_per_point),
            pixels(paint.size.y, pixels_per_point),
        );
        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size() != (width, height))
        {
            self.target = None;
            match self.renderer.target(width, height) {
                Ok(target) => self.target = Some(target),
                Err(why) => self.refused.set(key, why.to_string()),
            }
            self.source = self
                .target
                .as_ref()
                .map(|target| self.blit.source(&self.renderer, target));
        }
        let (Some(cache), Some(target)) = (&mut self.stage_cache, &self.target) else {
            self.source = None;
            return;
        };
        if !cache.sync(&self.renderer, stage, key, &self.refused) {
            self.source = None;
            return;
        }
        cache.encode(
            &self.renderer,
            stage,
            &paint.shot,
            &paint.mesh.scene.lights,
            target,
            encoder,
        );
        if let Some(wire) =
            super::overlays::sync_wire(&self.renderer, &mut self.uploaded_wire, paint.wire.as_ref())
        {
            self.renderer
                .encode_wire(wire, &paint.shot, target, encoder);
        }
    }
}
