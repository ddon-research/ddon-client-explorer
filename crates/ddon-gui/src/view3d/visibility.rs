//! Situational visibility predicates and toolbar rendering for the 3D viewport.

use crate::handlers::motion3d_ui::{camera_controls, variant_selector};
use crate::model3d::{Kind as MeshKind, Mesh, Orbit};
use crate::stage_scene::InstancedStage;
use crate::state::PreviewKind;
use crate::view3d::{FrameAction, pick_flag};
use ddon_render::plan::LightingTime;
use ddon_render::{Bounds, Fill, Look, Projection, Shading, ShadingTier, ShadowProxies};
use eframe::egui::Ui;

/// Situational visibility flags for controls in the 3D viewport toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag independently governs one toolbar control group"
)]
pub struct View3dCaps {
    /// Whether `Frame selection` is shown (`PreviewKind::Stage` with a picked placement).
    pub frame_selection: bool,
    /// Whether `Zone bounds` is shown (`PreviewKind::Stage`).
    pub zone_bounds: bool,
    /// Whether `Wireframe` and the `Unlit`/`Lit`/`Shaded`/`Normals` selector are shown.
    pub wireframe_and_shading: bool,
    /// Whether the `ShadingTier` (`Standard` / `Technique-Mapped` / `Native SPKG`) selector is shown.
    pub shading_tier: bool,
    /// Whether `Day` / `Night` lighting toggles are shown.
    pub lighting_time: bool,
    /// Whether `Interior 2-sided` is shown.
    pub interior_two_sided: bool,
    /// Whether `Show helper proxies` is shown.
    pub helper_proxies: bool,
    /// Whether the `FOV` slider is shown (`Projection::Perspective`).
    pub fov: bool,
}

/// Inputs used to compute [`View3dCaps`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "explicit scene capability flags for pure visibility evaluation"
)]
pub struct View3dSceneCaps {
    /// Kind of mesh currently rendered.
    pub mesh_kind: MeshKind,
    /// Active object preview kind when showing a stage/NPC/enemy/equipment preview.
    pub preview_kind: Option<PreviewKind>,
    /// Whether the scene has any stage or dynamic lights.
    pub has_lights: bool,
    /// Whether any material in the scene is single-sided (`!double_sided`).
    pub has_single_sided: bool,
    /// Whether any material in the scene has `is_helper`.
    pub has_helper_materials: bool,
    /// Whether a placement is picked in stage preview.
    pub has_selection: bool,
    /// Whether a `Motion` preview currently has a `.mod` mesh bound.
    pub has_bound_motion_mesh: bool,
    /// Current viewport look settings.
    pub look: Look,
    /// Current orbit projection, if an orbit exists.
    pub projection: Option<Projection>,
}

impl View3dCaps {
    /// Computes situational visibility flags from explicit scene capability inputs.
    #[must_use]
    pub const fn from_inputs(input: View3dSceneCaps) -> Self {
        let is_stage_preview = matches!(input.preview_kind, Some(PreviewKind::Stage));
        let wireframe_and_shading = match input.mesh_kind {
            MeshKind::Effect | MeshKind::Camera => false,
            MeshKind::Motion => input.has_bound_motion_mesh,
            _ => true,
        };
        let shading_tier = wireframe_and_shading && matches!(input.look.shading, Shading::Shaded);
        let lighting_time = wireframe_and_shading
            && input.has_lights
            && matches!(input.look.shading, Shading::Lit | Shading::Shaded);
        let interior_two_sided = wireframe_and_shading
            && matches!(input.look.fill, Fill::Faces)
            && input.has_single_sided;
        let helper_proxies = wireframe_and_shading && input.has_helper_materials;
        let fov = matches!(input.projection, Some(Projection::Perspective));
        Self {
            frame_selection: is_stage_preview && input.has_selection,
            zone_bounds: is_stage_preview,
            wireframe_and_shading,
            shading_tier,
            lighting_time,
            interior_two_sided,
            helper_proxies,
            fov,
        }
    }

    /// Computes situational visibility flags from a built [`Mesh`] and optional [`InstancedStage`].
    #[must_use]
    pub fn from_state(
        mesh: &Mesh,
        instanced: Option<&InstancedStage>,
        preview_kind: Option<PreviewKind>,
        look: Look,
        projection: Option<Projection>,
        has_selection: bool,
        has_bound_motion_mesh: bool,
    ) -> Self {
        let (has_single_sided, has_helper_materials) =
            if let Some(inst) = instanced.filter(|_| mesh.scene.draws.is_empty()) {
                let single_sided = inst
                    .prototypes
                    .iter()
                    .flatten()
                    .any(|scene| scene.materials.iter().any(|mat| !mat.double_sided));
                let helpers = inst
                    .prototypes
                    .iter()
                    .flatten()
                    .any(|scene| scene.materials.iter().any(|mat| mat.is_helper));
                (single_sided, helpers)
            } else {
                let single_sided = mesh.scene.materials.iter().any(|mat| !mat.double_sided);
                let helpers = mesh.scene.materials.iter().any(|mat| mat.is_helper);
                (single_sided, helpers)
            };
        Self::from_inputs(View3dSceneCaps {
            mesh_kind: mesh.kind,
            preview_kind,
            has_lights: !mesh.scene.lights.is_empty(),
            has_single_sided,
            has_helper_materials,
            has_selection,
            has_bound_motion_mesh,
            look,
            projection,
        })
    }
}

/// Situational visibility flags for the 3D export/import toolbar (`export_bar_3d`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportBar3dCaps {
    /// Whether `Export glTF + Sidecar...` is shown.
    pub export_gltf: bool,
    /// Whether `Export GLB + Sidecar...` is shown.
    pub export_glb: bool,
}

impl ExportBar3dCaps {
    /// Computes glTF/GLB export button visibility for the active 3D viewport state.
    #[must_use]
    pub fn from_state(
        is_stage_preview: bool,
        preview_kind: PreviewKind,
        selected_class: Option<&str>,
    ) -> Self {
        if is_stage_preview {
            return Self {
                export_gltf: matches!(
                    preview_kind,
                    PreviewKind::Stage | PreviewKind::Npc | PreviewKind::Enemy
                ),
                export_glb: false,
            };
        }
        let supported_file = matches!(
            selected_class,
            Some(
                "rModel"
                    | "rCollision"
                    | "rObjCollision"
                    | "rMotionList"
                    | "rCameraList"
                    | "rNavigationMesh"
            )
        );
        Self {
            export_gltf: supported_file,
            export_glb: supported_file,
        }
    }
}

/// The frame-all and frame-selection buttons, shading toggles, and camera controls.
#[expect(
    clippy::too_many_arguments,
    reason = "3D toolbar controls and capability inputs"
)]
pub(super) fn controls(
    look: &mut Look,
    variant: &mut Option<usize>,
    orbit: Option<&mut Orbit>,
    mesh: &Mesh,
    instanced: Option<&InstancedStage>,
    preview_kind: Option<PreviewKind>,
    selection: Option<Bounds>,
    has_bound_motion_mesh: bool,
    ui: &mut Ui,
) -> (Option<FrameAction>, bool) {
    let caps = View3dCaps::from_state(
        mesh,
        instanced,
        preview_kind,
        *look,
        orbit.as_deref().map(|o| o.projection),
        selection.is_some(),
        has_bound_motion_mesh,
    );
    let mut frame = None;
    let mut camera_moved = false;
    ui.horizontal_wrapped(|ui| {
        if ui.button("Frame all").clicked() {
            frame = Some(FrameAction::All);
        }
        if caps.frame_selection
            && ui
                .button("Frame selection")
                .on_hover_text("Frame the picked placement (Shift+F)")
                .clicked()
        {
            frame = Some(FrameAction::Selection);
        }
        if caps.wireframe_and_shading {
            shading_controls(look, ui);
        }
        if caps.shading_tier {
            shading_tier_controls(look, ui);
        }
        if caps.lighting_time {
            ui.separator();
            ui.selectable_value(&mut look.lighting_time, LightingTime::Day, "Day");
            ui.selectable_value(&mut look.lighting_time, LightingTime::Night, "Night");
        }
        if caps.interior_two_sided {
            ui.checkbox(&mut look.double_sided_override, "Interior 2-sided")
                .on_hover_text("Draw both faces of single-sided geometry for interior shells");
        }
        if caps.helper_proxies {
            ui.separator();
            let mut show_proxies = look.proxies == ShadowProxies::Show;
            if ui
                .checkbox(&mut show_proxies, "Show helper proxies")
                .on_hover_text(
                    "Show TMaterialNull, near-zero alpha, and non-RGB write-mask primitives",
                )
                .changed()
            {
                look.proxies = pick_flag(show_proxies, ShadowProxies::Show, ShadowProxies::Hide);
            }
        }
        variant_selector(variant, mesh, ui);
        if let Some(orbit) = orbit {
            camera_moved = camera_controls(orbit, ui);
        }
        if let Some(hint) = mesh_hint(mesh.kind) {
            ui.separator();
            ui.label(hint);
        }
    });
    (frame, camera_moved)
}

fn shading_controls(look: &mut Look, ui: &mut Ui) {
    let mut wireframe = look.fill == Fill::Edges;
    if ui.checkbox(&mut wireframe, "Wireframe").changed() {
        look.fill = if wireframe { Fill::Edges } else { Fill::Faces };
    }
    ui.separator();
    for (mode, label) in [
        (Shading::Unlit, "Unlit"),
        (Shading::Lit, "Lit"),
        (Shading::Shaded, "Shaded"),
        (Shading::Normals, "Normals"),
    ] {
        ui.selectable_value(&mut look.shading, mode, label);
    }
}

fn shading_tier_controls(look: &mut Look, ui: &mut Ui) {
    ui.separator();
    for (tier, label, tip) in [
        (
            ShadingTier::Standard,
            "Standard",
            "Baseline Blinn-Phong shader while honoring blend, depth, and cull states",
        ),
        (
            ShadingTier::TechniqueMapped,
            "Technique-Mapped",
            "MFX technique-family forward shaders (default)",
        ),
        (
            ShadingTier::NativeSpkg,
            "Native SPKG",
            "Native translated .spkg shaders with clean fallback to Technique-Mapped",
        ),
    ] {
        ui.selectable_value(&mut look.shading_tier, tier, label)
            .on_hover_text(tip);
    }
}

const fn mesh_hint(kind: MeshKind) -> Option<&'static str> {
    match kind {
        MeshKind::Collision => Some("Each part in a colour of its own; click to pick a triangle"),
        MeshKind::ObjCollision => Some("Capsules, spheres, and boxes by node"),
        MeshKind::Navigation => Some("Navigation polygons (walkable / disconnected)"),
        MeshKind::Motion => Some("Motion clip player and skeleton overlay"),
        MeshKind::Camera => Some("Camera cuts, eye/target/up gizmo, and frustum"),
        MeshKind::Effect => Some("Effect emitter billboards and play/scrub timeline"),
        MeshKind::Stage => Some("Click a place to pick it"),
        MeshKind::Model => None,
    }
}
