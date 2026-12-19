//! Single-scene frame encoding and offscreen image rendering.

use super::super::Renderer;
use super::super::spkg::HdrPassTarget;
use super::steps::{
    StepFilter, begin_clear_pass, begin_load_pass, has_raw_blend_steps, has_spkg_hdr_steps,
};
use super::{Shot, Target, Uploaded, finish_readback};
use crate::RenderError;
use crate::plan::{DrawList, fitted_shot, validate_size};
use crate::scene::{Image, Scene};
use wgpu::CommandEncoder;

impl Renderer {
    /// One frame of `uploaded` as `shot` shows it, encoded into `encoder` to draw into
    /// `target`: the opaque and masked primitives first, then the blended ones over them; or
    /// every triangle's edges.
    pub fn encode(
        &self,
        uploaded: &Uploaded,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        self.encode_variant(uploaded, None, shot, target, encoder);
    }

    /// One frame of `uploaded` using material `variant` (`None` for the default materials) as
    /// `shot` shows it, encoded into `encoder` to draw into `target`.
    pub fn encode_variant(
        &self,
        uploaded: &Uploaded,
        variant: Option<usize>,
        shot: &Shot,
        target: &Target,
        encoder: &mut CommandEncoder,
    ) {
        let meshes = variant
            .and_then(|idx| uploaded.variant_meshes.get(idx))
            .map_or(uploaded.plan.meshes.as_slice(), Vec::as_slice);
        let draw_list = DrawList::build_with_lights(
            meshes,
            uploaded.surfaces.len(),
            uploaded.batches.len(),
            shot,
            &uploaded.lights,
        );
        let frame = self.frame(&draw_list.frame_uniform);
        let native_steps = self.prepare_spkg_draws(uploaded, &draw_list, &shot.camera, target);
        self.encode_spkg_lpp_passes(
            uploaded,
            &draw_list,
            &native_steps,
            &shot.camera,
            target,
            encoder,
        );
        let has_hdr = has_spkg_hdr_steps(&native_steps);
        let has_raw_blend = has_hdr && has_raw_blend_steps(&draw_list.steps, &native_steps);
        let main_filter = if has_hdr {
            StepFilter::OpaqueAndEdges
        } else {
            StepFilter::All
        };
        {
            let mut pass = begin_clear_pass(
                encoder,
                target,
                "ddon-render",
                draw_list.background,
                !has_hdr,
            );
            pass.set_bind_group(0, &frame, &[]);
            pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
            self.encode_steps_filtered(
                uploaded,
                &draw_list,
                &frame,
                &native_steps,
                main_filter,
                &mut pass,
            );
        }
        if has_hdr {
            self.encode_spkg_hdr_passes(
                uploaded,
                &draw_list,
                &native_steps,
                HdrPassTarget {
                    target,
                    resolve_final: !has_raw_blend,
                },
                encoder,
            );
        }
        if has_raw_blend {
            let mut pass = begin_load_pass(encoder, target, "ddon-render blend");
            pass.set_bind_group(0, &frame, &[]);
            pass.set_vertex_buffer(1, self.identity_instance_buffer().slice(..));
            self.encode_steps_filtered(
                uploaded,
                &draw_list,
                &frame,
                &native_steps,
                StepFilter::BlendOnly,
                &mut pass,
            );
        }
    }

    /// `scene` drawn with material `variant` into an image of `view`'s size, through a camera
    /// fitted to its bounds.
    pub fn draw_variant(
        &self,
        scene: &Scene,
        variant: Option<usize>,
        view: &super::super::View,
    ) -> Result<Image, RenderError> {
        validate_size(
            view.width,
            view.height,
            self.device.limits().max_texture_dimension_2d,
        )?;
        let shot = fitted_shot(scene, view);
        draw_shot_variant(self, scene, variant, &shot, view.width, view.height)
    }
}

pub(in crate::gpu) fn draw_shot_variant(
    renderer: &Renderer,
    scene: &Scene,
    variant: Option<usize>,
    shot: &Shot,
    width: u32,
    height: u32,
) -> Result<Image, RenderError> {
    validate_size(
        width,
        height,
        renderer.device.limits().max_texture_dimension_2d,
    )?;
    let scope = renderer
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let uploaded = renderer.upload(scene)?;
    let target = renderer.target(width, height)?;
    let mut encoder = renderer
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ddon-render"),
        });
    renderer.encode_variant(&uploaded, variant, shot, &target, &mut encoder);
    finish_readback(renderer, &target, encoder, scope, width, height)
}
