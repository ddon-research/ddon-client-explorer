//! The states a model's draw sets on top of its material's, as the PS4 client's draw code sets
//! them (addresses in build 02020005's `DDOORBIS.elf`).

use super::{RequestHead, States};
use crate::Error;
use crate::shader::{Effect, ObjectHandle, PassType, object_id};

/// The input layout whose primitives skin with four weights at most, whatever their count.
pub const BRIDGE_LAYOUT: u32 = 0x2f55_c03d;
/// The non-skinned morph input layout (`IANonSkinTBN_4M`), which also selects `FMorphPosition`.
pub const NONSKIN_MORPH_LAYOUT: u32 = 0x4325_a03e;
/// `PASS_OVERLAP`: the scene pass a material draws in the G-buffer's overlap pass.
pub const PASS_OVERLAP: u32 = 15;
/// `PASS_TRANSPARENT`: the scene pass a material draws in the G-buffer's transparent pass.
pub const PASS_TRANSPARENT: u32 = 17;

/// The scene passes `nDraw::Material::setDrawState` (0x1168a30) enables the ambient mask on:
/// `(pass & ~1) == 12`.
const AMBIENT_MASK_PASSES: [u32; 2] = [12, 13];

/// The lighting a G-buffer draw encodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lambert {
    /// Lambert's.
    Full,
    /// Half-Lambert's, where the material's info asks for it and the scene's attributes allow
    /// it (`0x200000`).
    Half,
}

/// The colour space `FLinearColor` converts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    /// The slot's own function.
    Linear,
    /// `FLinearColorSRGB`, which `cDraw::beginScene` chooses.
    Srgb,
}

/// The scene's `mDeferredLightingLightType`: which function lights a solid pass through the
/// deferred lights' accumulation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeferredLight {
    /// `DL_LIGHT_SEPARATE_SPECULAR`: `FLightingDeferredLightingSeparateSpecular`, with both
    /// accumulation textures.
    SeparateSpecular,
    /// `DL_LIGHT_APPROXIMATE_SPECULAR`: `FLightingDeferredLightingApproximateSpecular`.
    ApproximateSpecular,
    /// `DL_LIGHT_MONOCHROME_SPECULAR`: `FLightingDeferredLighting`.
    Monochrome,
}

/// What `FLighting` is for the draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lighting {
    /// The slot's own function: a forward draw, or a pass the deferred lights do not reach.
    Forward,
    /// The deferred lights' function on the solid passes 12, 13 and 15, where the material's
    /// `FBRDF` is `FBRDF` or `FBRDFHalfLambert`.
    Deferred(DeferredLight),
    /// The tangent pass, which writes the tangent frame alone.
    Tangent,
}

/// What `FAlphaTest` is for the draw: `cDraw::setupDraw` (0xe518d0) reads it from the shader
/// state the material's alpha test and its blend state's alpha-to-coverage set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaTest {
    /// No alpha test: the slot's own function.
    Off,
    /// An alpha test with the material's `alphatest_func`, a `nDraw::COMPARISON_FUNC`.
    Compare(u8),
    /// An alpha test where the blend state turns alpha-to-coverage on.
    Coverage,
}

/// What `FFog` and `FBlendFog` are for the draw: `sScene::setFogState` (0x1276b90) follows
/// the scene's `mIsUberFog`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fog {
    /// Each slot's own function, `FFogVTF`'s too.
    Default,
    /// `FFogUber` and `FBlendFogUber`.
    Uber,
}

/// Whether the scene has an ambient-mask render target (`mpRTView[10][0]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientMask {
    /// No target: `FAmbientMask` keeps its own function and `tAmbientMaskMap` is 0.
    Off,
    /// A target: on the passes 12 and 13, `FAmbientMaskEnable` and the target in
    /// `tAmbientMaskMap`.
    On,
}

/// Whether the model draws through `cInstancingCulling`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instancing {
    /// A single draw: the four slots keep their own functions.
    Off,
    /// An instanced draw.
    On,
}

/// Whether the model's common state dissolves through the noise texture: PC 2.3 `DDO.exe`'s
/// `uBaseModel::setCommonState` (0x12bd520) sets `FDissolve=FDissolveTexture` on every draw
/// (store 0x12bdce6) and binds the global noise texture to `tNoise`, whose state's `crc` is the
/// texture's `getCRC` with the slot's id (`| 0x45FBB000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dissolve {
    /// A draw that does not run the model's common state: `FDissolve` keeps its own function
    /// and `tNoise` is 0, unless the draw is instanced.
    Own,
    /// `uBaseModel::setCommonState`'s: `FDissolveTexture` and the noise texture.
    Texture,
}

/// How the model places its vertices when its primitive has no weights: `uBaseModel::
/// setCommonState` (PC 2.3 `DDO.exe` 0x12bd520, store 0x12bd695; PS4 0xe6c960) tests the model's
/// flag word, and `setPrimState` then overrides `FSkinning` for a weighted primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// The flag clear: `FSkinning=FSkinningNone`, with the model's world matrix in `CBWorld`.
    World,
    /// The flag set (inferred: `mFixPosition`, the flag word's sign bit): `FSkinning`'s own
    /// function.
    Fixed,
}

/// The `FLightMask` function `uBaseModel::setPrimState` (PC 2.3 `0x12bf980`) selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LightMask {
    /// Leave `FLightMask` at its default / material state.
    #[default]
    Default,
    /// `FLightMaskEnable` (`0x593`, `dword_1E6B2A0[0]`).
    Enable,
    /// `FLightMaskShadowMultiRT0` (`0x791`, `dword_1E6B2A0[1]`).
    ShadowMultiRt0,
    /// `FLightMaskShadowMultiRT1` (`0x792`, `dword_1E6B2A0[2]`).
    ShadowMultiRt1,
    /// `FLightMaskShadowMultiRT01` (`0x793`, `dword_1E6B2A0[3]`).
    ShadowMultiRt01,
    /// `FLightMaskRTTransparent0` (`0x6f1`).
    RtTransparent0,
    /// `FLightMaskRTTransparent1` (`0x6f2`).
    RtTransparent1,
    /// `FLightMaskRTSolid0` (`0x6ef`).
    RtSolid0,
    /// `FLightMaskRTSolid1` (`0x6f0`).
    RtSolid1,
}

impl LightMask {
    /// Every PC 2.3 `FLightMask` variant, [`Self::Default`] included.
    pub const ALL: [Self; 9] = [
        Self::Default,
        Self::Enable,
        Self::ShadowMultiRt0,
        Self::ShadowMultiRt1,
        Self::ShadowMultiRt01,
        Self::RtTransparent0,
        Self::RtTransparent1,
        Self::RtSolid0,
        Self::RtSolid1,
    ];

    /// The slot choice this variant writes, or `None` for [`Self::Default`].
    pub const fn slot_choice(self) -> Option<SlotChoice> {
        match self {
            Self::Default => None,
            Self::Enable => Some(choice("FLightMask", "FLightMaskEnable")),
            Self::ShadowMultiRt0 => Some(choice("FLightMask", "FLightMaskShadowMultiRT0")),
            Self::ShadowMultiRt1 => Some(choice("FLightMask", "FLightMaskShadowMultiRT1")),
            Self::ShadowMultiRt01 => Some(choice("FLightMask", "FLightMaskShadowMultiRT01")),
            Self::RtTransparent0 => Some(choice("FLightMask", "FLightMaskRTTransparent0")),
            Self::RtTransparent1 => Some(choice("FLightMask", "FLightMaskRTTransparent1")),
            Self::RtSolid0 => Some(choice("FLightMask", "FLightMaskRTSolid0")),
            Self::RtSolid1 => Some(choice("FLightMask", "FLightMaskRTSolid1")),
        }
    }
}

/// The `FDeferredLightingSamplingLight` function `nDraw::MaterialStd::setDeferredLightingState`
/// (PC 2.3 `0x13ef560`) selects on `PASS_TRANSPARENT` (`17`) from `scene[191]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DeferredSampling {
    /// Self-reset (`FDeferredLightingSamplingLight`).
    #[default]
    Default,
    /// `scene[191] == 0`: `FDeferredLightingSamplingLightDiscontinuityFiltering` (`0x55f`).
    DiscontinuityFiltering,
    /// `scene[191] == 1`: `FDeferredLightingSamplingLightDiscontinuityFilteringLayer1` (`0x560`).
    DiscontinuityFilteringLayer1,
    /// `scene[191] >= 2`: `FDeferredLightingSamplingLightComformanceFiltering` (`0x561`).
    ComformanceFiltering,
}

impl DeferredSampling {
    /// Every PC 2.3 `FDeferredLightingSamplingLight` mode.
    pub const ALL: [Self; 4] = [
        Self::Default,
        Self::DiscontinuityFiltering,
        Self::DiscontinuityFilteringLayer1,
        Self::ComformanceFiltering,
    ];

    /// The slot choice this sampling mode writes.
    pub const fn slot_choice(self) -> SlotChoice {
        match self {
            Self::Default => reset("FDeferredLightingSamplingLight"),
            Self::DiscontinuityFiltering => choice(
                "FDeferredLightingSamplingLight",
                "FDeferredLightingSamplingLightDiscontinuityFiltering",
            ),
            Self::DiscontinuityFilteringLayer1 => choice(
                "FDeferredLightingSamplingLight",
                "FDeferredLightingSamplingLightDiscontinuityFilteringLayer1",
            ),
            Self::ComformanceFiltering => choice(
                "FDeferredLightingSamplingLight",
                "FDeferredLightingSamplingLightComformanceFiltering",
            ),
        }
    }
}

/// The `FFrontFaceNormal` mode `sub_12B3C50` selects for two-sided draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FrontFaceNormal {
    /// Self-reset (`FFrontFaceNormal`).
    #[default]
    Default,
    /// `FFrontFaceNormalTwoSidedLH` (`0x403`).
    TwoSidedLh,
}

impl FrontFaceNormal {
    /// The slot choice this mode writes, or `None` for [`Self::Default`].
    pub const fn slot_choice(self) -> Option<SlotChoice> {
        match self {
            Self::Default => None,
            Self::TwoSidedLh => Some(choice("FFrontFaceNormal", "FFrontFaceNormalTwoSidedLH")),
        }
    }
}

/// Brute-force lighting override applied by `nDraw::Material::setDrawState` (PC 2.3 `0x131a730`)
/// when `FLighting` is still its default function.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BruteForceLight {
    /// No brute-force override.
    #[default]
    Off,
    /// `FBruteForceLighting` (`0x896`).
    Full,
    /// `FBruteForceApproximateLighting` (`0x898`).
    Approximate,
}

impl BruteForceLight {
    /// The slot choice this override writes, or `None` for [`Self::Off`].
    pub const fn slot_choice(self) -> Option<SlotChoice> {
        match self {
            Self::Off => None,
            Self::Full => Some(choice("FLighting", "FBruteForceLighting")),
            Self::Approximate => Some(choice("FLighting", "FBruteForceApproximateLighting")),
        }
    }
}

/// Which alpha-to-coverage function `sub_12B3C50` selects when [`AlphaTest::Coverage`] is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CoverageMode {
    /// `FAlphaToCoverage` (`0x43d`).
    #[default]
    Standard,
    /// `FAlphaToCoverageROP` (`0x43c`).
    Rop,
}

/// Whether `uBaseModel::setPrimState` (PC 2.3 `0x12bf980`) applies `FMorphPosition` on the
/// 4-morph input layouts ([`BRIDGE_LAYOUT`] and [`NONSKIN_MORPH_LAYOUT`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MorphMode {
    /// Leave `FMorph` unchanged (matches [`DrawState::choices`]).
    #[default]
    Unchanged,
    /// Set `FMorph = FMorphPosition` when `inputlayout` is [`BRIDGE_LAYOUT`] or
    /// [`NONSKIN_MORPH_LAYOUT`].
    FromLayout,
}

/// Additional PC 2.3 draw-state dimensions layered on top of [`DrawState`] without altering
/// its existing struct layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DrawExtras {
    /// `FLightMask` variant selected by `uBaseModel::setPrimState`.
    pub light_mask: LightMask,
    /// `FDeferredLightingSamplingLight` mode selected on pass 17.
    pub deferred_sampling: DeferredSampling,
    /// `FFrontFaceNormal` two-sided override selected by `sub_12B3C50`.
    pub front_face: FrontFaceNormal,
    /// Brute-force `FLighting` override selected by `Material::setDrawState`.
    pub brute_force: BruteForceLight,
    /// Alpha-to-coverage variant when [`AlphaTest::Coverage`] is active.
    pub coverage_mode: CoverageMode,
    /// `FMorph` handling for [`BRIDGE_LAYOUT`] and [`NONSKIN_MORPH_LAYOUT`].
    pub morph_mode: MorphMode,
}

/// One function slot a draw sets, and the function it sets it to, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotChoice {
    pub slot: &'static str,
    pub function: &'static str,
}

/// What a model's draw sets on top of its material's states, and its request's head:
/// `uBaseModel::setCommonState` chooses `FSkinning` by the model's placement,
/// `uBaseModel::setPrimState` chooses `FSkinning` and `FSkinningPF` by the primitive's weight
/// count and input layout, `nDraw::MaterialStd::beginDraw` chooses the technique's pass and
/// `FDeferredLightingEncodeParameter` by the scene pass, and `cDraw::beginScene` chooses
/// `FLinearColor`. `encode_targets` comes from the render targets the draw binds. The scene
/// draws no dynamic light: `sScene::setLightState` (0x1275980) sets each `FDynamicLight` and
/// `FDynamicLightDL` slot past the scene's light count to its own function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawState {
    /// The primitive's weight count: bits 3 to 7 of its third word.
    pub weights: u8,
    /// The primitive's input layout handle.
    pub inputlayout: u32,
    /// What `FSkinning` is with no weights.
    pub placement: Placement,
    /// The scene pass the model draws in (`nDraw::PASS_TYPE`).
    pub scene_pass: u32,
    pub lambert: Lambert,
    pub color: ColorSpace,
    pub lighting: Lighting,
    pub alpha_test: AlphaTest,
    pub fog: Fog,
    pub ambient_mask: AmbientMask,
    pub instancing: Instancing,
    pub dissolve: Dissolve,
    /// `encode_targets`.
    pub encode_targets: u32,
}

/// The functions `cDraw::setupDraw` (0xe518d0) sets `FAlphaTest` to through the table at
/// `0x1C1CC50`, by `nDraw::COMPARISON_FUNC`; its last entry, `ALWAYS`, is the slot's own.
const ALPHA_TESTS: [&str; 8] = [
    "FAlphaTestNever",
    "FAlphaTestLess",
    "FAlphaTestEqual",
    "FAlphaTestLessEqual",
    "FAlphaTestGreater",
    "FAlphaTestNotEqual",
    "FAlphaTestGreaterEqual",
    "FAlphaTest",
];

/// The slots `nDraw::MaterialStd::beginDraw` (0x116c100) sets to their own functions in the
/// tangent pass.
const TANGENT_RESETS: [&str; 8] = [
    "FLightMask",
    "FOcclusion",
    "FAlbedo",
    "FDiffuse",
    "FSpecular",
    "FEmission",
    "FDistortion",
    "FShininess",
];

/// The slots `sScene::setLightState` (0x1275980) sets to their own functions with no light:
/// the tables at `0x1C1D760` and `0x1C1D7C0`.
const DYNAMIC_LIGHTS: [&str; 16] = [
    "FDynamicLight0",
    "FDynamicLight1",
    "FDynamicLight2",
    "FDynamicLight3",
    "FDynamicLight4",
    "FDynamicLight5",
    "FDynamicLight6",
    "FDynamicLight7",
    "FDynamicLightDL0",
    "FDynamicLightDL1",
    "FDynamicLightDL2",
    "FDynamicLightDL3",
    "FDynamicLightDL4",
    "FDynamicLightDL5",
    "FDynamicLightDL6",
    "FDynamicLightDL7",
];

/// A slot set to its own function.
const fn reset(slot: &'static str) -> SlotChoice {
    SlotChoice {
        slot,
        function: slot,
    }
}

const fn choice(slot: &'static str, function: &'static str) -> SlotChoice {
    SlotChoice { slot, function }
}

impl DrawState {
    /// The technique's pass the draw requests: 2 in the transparent pass, else 1.
    pub const fn technique_pass(&self) -> usize {
        if self.scene_pass == PASS_TRANSPARENT {
            2
        } else {
            1
        }
    }

    /// The function slots the draw sets, each to its function, in the order the draw sets
    /// them, the deferred lights' aside ([`Self::deferred_choices`]).
    pub fn choices(&self) -> Vec<SlotChoice> {
        let mut choices = Vec::new();
        let skinning = match self.weights {
            0 => None,
            1 => Some(("FSkinning1Weight", "FSkinningPF1Weight")),
            2 => Some(("FSkinning2Weight", "FSkinningPF2Weight")),
            3 | 4 => Some(("FSkinning4WeightBranch", "FSkinningPF4WeightBranch")),
            _ if self.inputlayout == BRIDGE_LAYOUT => {
                Some(("FSkinning4WeightBranch", "FSkinningPF4WeightBranch"))
            }
            _ => Some(("FSkinning8WeightBranch", "FSkinningPF8WeightBranch")),
        };
        if let Some((vertex, pf)) = skinning {
            choices.push(choice("FSkinning", vertex));
            choices.push(choice("FSkinningPF", pf));
        } else {
            // uBaseModel::setCommonState (PC 0x12bd695, PS4 0xe6c960): FSkinningPF is left as
            // it is, and no code in either client stores FSkinningPFNone.
            choices.push(match self.placement {
                Placement::World => choice("FSkinning", "FSkinningNone"),
                Placement::Fixed => reset("FSkinning"),
            });
        }
        // nDraw::Material::setDrawState (0x1168a30): the ambient mask on the passes 12 and 13
        // where the scene has its target (0x1168b6e), else its own function.
        choices.push(
            if self.ambient_mask == AmbientMask::On
                && AMBIENT_MASK_PASSES.contains(&self.scene_pass)
            {
                choice("FAmbientMask", "FAmbientMaskEnable")
            } else {
                reset("FAmbientMask")
            },
        );
        // sScene::setFogState (0x1276b90): Uber fog sets both slots (0x1276f45, 0x1276fba);
        // without it FFog, FFogVTF and FBlendFog get their own functions.
        match self.fog {
            Fog::Default => {
                choices.extend(["FFog", "FFogVTF", "FBlendFog"].map(reset));
            }
            Fog::Uber => {
                choices.push(choice("FFog", "FFogUber"));
                choices.push(choice("FBlendFog", "FBlendFogUber"));
            }
        }
        // nDraw::Material::setDrawState: the material's half-Lambert under the scene's
        // attribute sets FBRDF (0x1168fc0).
        if self.lambert == Lambert::Half {
            choices.push(choice("FBRDF", "FBRDFHalfLambert"));
        }
        // nDraw::MaterialStd::beginDraw (0x116c100): the tangent pass's FBump and
        // FTangentModifier (0x116c384, 0x116c5cd) and its resets.
        if self.lighting == Lighting::Tangent {
            choices.push(choice("FLighting", "FBump"));
            choices.push(choice("FColorModifier", "FTangentModifier"));
            choices.extend(TANGENT_RESETS.map(reset));
        }
        // beginDraw: the G-buffer encoding by the scene pass (0x116c78b, 0x116c9b6).
        let encode = "FDeferredLightingEncodeParameter";
        choices.push(choice(
            encode,
            match (self.scene_pass, self.lambert) {
                (PASS_OVERLAP, _) => "FDeferredLightingEncodeParameterOverlap",
                (_, Lambert::Half) => "FDeferredLightingEncodeParameterHalfLambert",
                (_, Lambert::Full) => encode,
            },
        ));
        choices.push(choice(
            "FLinearColor",
            match self.color {
                ColorSpace::Linear => "FLinearColor",
                ColorSpace::Srgb => "FLinearColorSRGB",
            },
        ));
        // cDraw::setupDraw (0xe518d0): the alpha test's function through the table, or
        // alpha-to-coverage (0xe51f7c); with no test, the slot's own.
        choices.push(match self.alpha_test {
            AlphaTest::Off => reset("FAlphaTest"),
            AlphaTest::Compare(func) => choice(
                "FAlphaTest",
                ALPHA_TESTS
                    .get(usize::from(func))
                    .copied()
                    .unwrap_or("FAlphaTest"),
            ),
            AlphaTest::Coverage => choice("FAlphaTest", "FAlphaToCoverage"),
        });
        // cInstancingCulling::begin (0x101a11f) and drawInstance (0x101ac01, 0x101af7b,
        // 0x101b0b9).
        if self.instancing == Instancing::On {
            choices.push(choice("FInstancing", "FInstancingEnable"));
            choices.push(choice("FInstancingMultiply", "FInstancingMultiplyEnable"));
            choices.push(choice("FDefaultTransparency", "FUseGlobalTransparency"));
        }
        // uBaseModel::setCommonState (PC 0x12bdce6) or cInstancingCulling: the noise dissolve.
        if self.dissolve == Dissolve::Texture || self.instancing == Instancing::On {
            choices.push(choice("FDissolve", "FDissolveTexture"));
        }
        choices.extend(DYNAMIC_LIGHTS.map(reset));
        choices
    }

    /// The function slots the draw sets with `extras` applied, the deferred lights' aside
    /// ([`Self::deferred_choices_with_extras`]).
    pub fn choices_with_extras(&self, extras: DrawExtras) -> Vec<SlotChoice> {
        let mut choices = self.choices();
        if self.alpha_test == AlphaTest::Coverage && extras.coverage_mode == CoverageMode::Rop {
            for entry in &mut choices {
                if entry.slot == "FAlphaTest" {
                    *entry = choice("FAlphaTest", "FAlphaToCoverageROP");
                }
            }
        }
        if let Some(light_mask) = extras.light_mask.slot_choice() {
            choices.push(light_mask);
        }
        if extras.morph_mode == MorphMode::FromLayout
            && (self.inputlayout == BRIDGE_LAYOUT || self.inputlayout == NONSKIN_MORPH_LAYOUT)
        {
            choices.push(choice("FMorph", "FMorphPosition"));
        }
        if let Some(front_face) = extras.front_face.slot_choice() {
            choices.push(front_face);
        }
        if self.lighting == Lighting::Forward
            && let Some(bf) = extras.brute_force.slot_choice()
        {
            choices.push(bf);
        }
        choices
    }

    /// The slots `nDraw::MaterialStd::setDeferredLightingState` (0x116b650, PC 2.3 `0x13ef560`)
    /// sets on a solid or transparent pass, applying `extras.deferred_sampling` on pass 17.
    pub fn deferred_choices_with_extras(&self, extras: DrawExtras) -> Vec<SlotChoice> {
        let Lighting::Deferred(light) = self.lighting else {
            return Vec::new();
        };
        if !u8::try_from(self.scene_pass).is_ok_and(|pass| PassType(pass).is_deferred()) {
            return Vec::new();
        }
        let function = match light {
            DeferredLight::SeparateSpecular => "FLightingDeferredLightingSeparateSpecular",
            DeferredLight::ApproximateSpecular => "FLightingDeferredLightingApproximateSpecular",
            DeferredLight::Monochrome => "FLightingDeferredLighting",
        };
        let sampling = if self.scene_pass == PASS_TRANSPARENT {
            extras.deferred_sampling.slot_choice()
        } else {
            reset("FDeferredLightingSamplingLight")
        };
        vec![sampling, choice("FLighting", function)]
    }

    /// The slots `nDraw::MaterialStd::setDeferredLightingState` (0x116b650) sets on a solid
    /// pass, where the material's `FBRDF` lets it: `FDeferredLightingSamplingLight` to its own
    /// function, then `FLighting` by the scene's light type (0x116bc5a, 0x116beba, 0x116bf4a).
    pub fn deferred_choices(&self) -> Vec<SlotChoice> {
        self.deferred_choices_with_extras(DrawExtras::default())
    }

    /// The texture slots the draw binds a render target or a global texture to: the noise
    /// texture where the model dissolves through it, the light accumulation on a deferred pass
    /// (the second only for separate specular), the ambient mask where it is on, and the scene
    /// light mask map when `extras.light_mask` is set.
    fn targets_with_extras(&self, deferred: bool, extras: DrawExtras) -> Vec<&'static str> {
        let mut targets = Vec::new();
        if self.dissolve == Dissolve::Texture {
            targets.push("tNoise");
        }
        if self.ambient_mask == AmbientMask::On && AMBIENT_MASK_PASSES.contains(&self.scene_pass) {
            targets.push("tAmbientMaskMap");
        }
        if extras.light_mask != LightMask::Default {
            targets.push("tLightMaskMap");
        }
        if deferred {
            targets.push("tLightAccumulationTexture0");
            if self.lighting == Lighting::Deferred(DeferredLight::SeparateSpecular) {
                targets.push("tLightAccumulationTexture1");
            }
            if self.scene_pass == PASS_TRANSPARENT {
                targets.push("tDSFBuffer");
            }
        }
        targets
    }

    /// `states` with each of the draw's slots set to its function, including `extras`, each
    /// found by its name's id in `effect`.
    pub fn apply_with_extras(
        &self,
        effect: &Effect,
        states: &mut States,
        extras: DrawExtras,
    ) -> Result<(), Error> {
        let handle = |name: &str| ObjectHandle::from_id(object_id(name.as_bytes())).raw();
        for SlotChoice { slot, function } in self.choices_with_extras(extras) {
            if slot == "FMorph" && effect.object_index_by_handle(handle(slot)).is_err() {
                continue;
            }
            states.set_function(effect, handle(slot), handle(function))?;
        }
        let deferred_list = self.deferred_choices_with_extras(extras);
        let deferred = !deferred_list.is_empty() && {
            let brdf = effect.object_index_by_handle(handle("FBRDF"))?;
            let function = ObjectHandle(states.crc(brdf)?).index_usize();
            let name = effect.name_of(function);
            name == "FBRDF" || name == "FBRDFHalfLambert"
        };
        if deferred {
            for SlotChoice { slot, function } in deferred_list {
                states.set_function(effect, handle(slot), handle(function))?;
            }
        }
        for target in self.targets_with_extras(deferred, extras) {
            match effect.object_index_by_handle(handle(target)) {
                Ok(at) => {
                    // inferred: a render target's format has no decode mode, so its getCRC is 0; the
                    // noise texture's getCRC 0 is what reaches the package's requests (SHADER-SLOTS-5).
                    states.set(at, handle(target))?;
                }
                Err(_) if target == "tDSFBuffer" || target == "tLightMaskMap" => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    /// `states` with each of the draw's slots set to its function, each found by its name's id
    /// in `effect`. The deferred lights' slots are set only where the `FBRDF` slot then holds
    /// `FBRDF` or `FBRDFHalfLambert`. A render target's or the noise texture's state is its
    /// slot's id: a target's `getCRC` is its format's decode mode, which no render-target format
    /// has, and the noise texture's is taken as 0 too.
    pub fn apply(&self, effect: &Effect, states: &mut States) -> Result<(), Error> {
        self.apply_with_extras(effect, states, DrawExtras::default())
    }

    /// The request's head: the primitive's input layout in the first stream, and the draw's
    /// `encode_targets`.
    pub const fn head(&self) -> RequestHead {
        RequestHead {
            layouts: [self.inputlayout, 0, 0, 0],
            encode_targets: self.encode_targets,
        }
    }
}
