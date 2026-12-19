//! Instanced frame encoding, pass dispatch, and offscreen instanced rendering.

use super::super::Renderer;
use super::super::spkg::{
    HdrPassTarget, NativeDrawStep, has_spkg_lpp_steps, surviving_instance_models,
};
use super::super::upload::TextureCache;
use super::steps::{
    StepFilter, begin_clear_pass, begin_load_pass, has_raw_instanced_blend_steps,
    has_spkg_hdr_steps,
};
use super::{InstanceBuffer, Shot, Target, Uploaded, finish_readback};
use crate::RenderError;
use crate::camera::Frustum;
use crate::plan::{InstanceInput, InstancedDrawList, InstancedPlan, MeshSlice, validate_size};
use crate::scene::{Image, Scene, SceneLight, ShadingTier};
use wgpu::{BindGroup, CommandEncoder};

impl Renderer {
    /// Encodes an instanced frame over `prototypes` with `instances`, applying reversed-Z frustum
    /// culling against `shot.camera` and reusing `instance_buffer`.
    pub fn encode_instanced(
        &self,
        prototypes: &[Option<&Uploaded>],
        instances: &[InstanceInput],
        shot: &Shot,
        target: &Target,
        instance_buffer: &mut InstanceBuffer,
        encoder: &mut CommandEncoder,
    ) -> InstancedPlan {
        self.encode_instanced_with_lights(
            prototypes,
            instances,
            shot,
            &[],
            target,
            instance_buffer,
            encoder,
        )
    }

    /// Encodes an instanced frame over `prototypes` with `instances` and `lights`, applying
    /// reversed-Z frustum culling against `shot.camera` and reusing `instance_buffer`.
    #[expect(
        clippy::too_many_arguments,
        reason = "instanced frame encoding binds prototypes, instances, camera shot, lights, target, instance buffer, and encoder"
    )]
    pub fn encode_instanced_with_lights(
        &self,
        prototypes: &[Option<&Uploaded>],
        instances: &[InstanceInput],
        shot: &Shot,
        lights: &[SceneLight],
        target: &Target,
        instance_buffer: &mut InstanceBuffer,
        encoder: &mut CommandEncoder,
    ) -> InstancedPlan {
        let frustum = Frustum::from_view_projection(shot.camera.view_projection());
        let instanced = InstancedPlan::build(instances, Some(&frustum));
        let mut proto_meshes: Vec<&[MeshSlice]> = Vec::with_capacity(prototypes.len());
        let mut proto_surfaces: Vec<usize> = Vec::with_capacity(prototypes.len());
        let mut proto_batches: Vec<usize> = Vec::with_capacity(prototypes.len());
        for proto in prototypes {
            if let Some(uploaded) = proto {
                proto_meshes.push(&uploaded.plan.meshes);
                proto_surfaces.push(uploaded.surfaces.len());
                proto_batches.push(uploaded.batches.len());
            } else {
                proto_meshes.push(&[]);
                proto_surfaces.push(0);
                proto_batches.push(0);
            }
        }
        let draw_list = InstancedDrawList::build_with_lights(
            &proto_meshes,
            &proto_surfaces,
            &proto_batches,
            &instanced,
            shot,
            lights,
        );
        if !instanced.instance_bytes.is_empty() {
            let needed = u64::try_from(instanced.instance_bytes.len()).unwrap_or(u64::MAX);
            if needed > instance_buffer.capacity {
                *instance_buffer = InstanceBuffer::new(&self.device, needed.saturating_mul(2));
            }
            self.queue
                .write_buffer(&instance_buffer.buffer, 0, &instanced.instance_bytes);
        }
        let frame = self.frame(&draw_list.frame_uniform);
        let native_steps = if draw_list.shading_tier == ShadingTier::NativeSpkg {
            let surviving_models = surviving_instance_models(instances, &frustum);
            self.prepare_spkg_instanced_draws(
                prototypes,
                &draw_list,
                &surviving_models,
                lights,
                &shot.camera,
                target,
            )
        } else {
            Vec::new()
        };
        if has_spkg_lpp_steps(&native_steps) {
            self.encode_spkg_instanced_lpp_passes(
                prototypes,
                &draw_list,
                &native_steps,
                &instance_buffer.buffer,
                &shot.camera,
                lights,
                target,
                encoder,
            );
        }
        self.encode_instanced_passes(
            prototypes,
            &draw_list,
            &frame,
            &native_steps,
            instance_buffer,
            target,
            encoder,
        );
        instanced
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "instanced pass encoder needs prototypes, draw list, frame, native steps, instance buffer, target, and encoder"
    )]
    fn encode_instanced_passes(
        &self,
        prototypes: &[Option<&Uploaded>],
        draw_list: &InstancedDrawList,
        frame: &BindGroup,
        native_steps: &[Option<NativeDrawStep>],
        instance_buffer: &InstanceBuffer,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        let has_hdr = has_spkg_hdr_steps(native_steps);
        let has_raw_blend =
            has_hdr && has_raw_instanced_blend_steps(&draw_list.steps, native_steps);
        let main_filter = if has_hdr {
            StepFilter::OpaqueAndEdges
        } else {
            StepFilter::All
        };
        {
            let mut pass = begin_clear_pass(
                encoder,
                target,
                "ddon-render instanced",
                draw_list.background,
                !has_hdr,
            );
            pass.set_bind_group(0, frame, &[]);
            pass.set_vertex_buffer(1, instance_buffer.buffer.slice(..));
            self.encode_instanced_steps_filtered(
                prototypes,
                draw_list,
                frame,
                native_steps,
                main_filter,
                &mut pass,
            );
        }
        if has_hdr {
            self.encode_spkg_instanced_hdr_passes(
                prototypes,
                draw_list,
                native_steps,
                &instance_buffer.buffer,
                HdrPassTarget {
                    target,
                    resolve_final: !has_raw_blend,
                },
                encoder,
            );
        }
        if has_raw_blend {
            let mut pass = begin_load_pass(encoder, target, "ddon-render instanced blend");
            pass.set_bind_group(0, frame, &[]);
            pass.set_vertex_buffer(1, instance_buffer.buffer.slice(..));
            self.encode_instanced_steps_filtered(
                prototypes,
                draw_list,
                frame,
                native_steps,
                StepFilter::BlendOnly,
                &mut pass,
            );
        }
    }

    /// Draws an instanced scene (`prototypes` and `instances`) into an offscreen image of `width`
    /// by `height` pixels through `shot`.
    pub fn draw_instanced_shot(
        &self,
        prototypes: &[&Scene],
        instances: &[InstanceInput],
        shot: &Shot,
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        self.draw_instanced_shot_with_lights(prototypes, instances, shot, &[], width, height)
    }

    /// Draws an instanced scene (`prototypes` and `instances`) with `lights` into an offscreen
    /// image of `width` by `height` pixels through `shot`.
    pub fn draw_instanced_shot_with_lights(
        &self,
        prototypes: &[&Scene],
        instances: &[InstanceInput],
        shot: &Shot,
        lights: &[SceneLight],
        width: u32,
        height: u32,
    ) -> Result<Image, RenderError> {
        validate_size(width, height, self.device.limits().max_texture_dimension_2d)?;
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mut cache = TextureCache::new();
        let mut uploaded = Vec::with_capacity(prototypes.len());
        for proto in prototypes {
            uploaded.push(self.upload_cached(proto, &mut cache)?);
        }
        let refs: Vec<Option<&Uploaded>> = uploaded.iter().map(Some).collect();
        let mut instance_buffer = self.create_instance_buffer();
        let target = self.target(width, height)?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ddon-render instanced"),
            });
        self.encode_instanced_with_lights(
            &refs,
            instances,
            shot,
            lights,
            &target,
            &mut instance_buffer,
            &mut encoder,
        );
        finish_readback(self, &target, encoder, scope, width, height)
    }
}
