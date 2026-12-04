//! An enemy montage's colour set through `model::export_with_set`: each record's `albedo` and
//! `specular` written over the material's `$Globals.fAlbedoColor` and `fSpecularColor` before
//! the colour mask's bake, and the document unchanged where the set names no material it has;
//! the burn map's program baked with the set's albedo.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(dead_code, reason = "the rows here apply no montage's colour sets")]
mod colour_fixture;
mod model_fixture;

use colour_fixture::{
    Applied, base_red, buffer, effect_with, exported, exported_with, kept, materials_of, object,
    variable,
};
use ddon_cli::model::{BurnConstants, MaskConstants, albedo_color, burn, color_mask};
use ddon_client::material::Materials;
use ddon_client::montage_em::{ColorInfo, MontageEm};
use ddon_client::shader::Effect;
use rstest::rstest;

/// The red albedo and mask texel of the fixture's textures.
const RED: [u8; 4] = [255, 0, 0, 255];

/// An enemy montage of one colour set of one record for material slot `slot`.
fn montage(slot: u32, specular: [f32; 3], albedo: [f32; 3]) -> MontageEm {
    MontageEm {
        color_num: 1,
        material_num: 1,
        parts: Vec::new(),
        mindex: Vec::new(),
        montages: Vec::new(),
        cindex: vec![ColorInfo {
            specular,
            albedo,
            index: slot,
        }],
    }
}

/// What the export gives the fixture's one material.
#[derive(Debug)]
enum Expected {
    /// The document [`Applied::Own`] gives, byte for byte.
    Own,
    /// Its base colour baked with `albedo` and its specular colour factor `specular`.
    Changed {
        albedo: [f32; 3],
        specular: [f32; 3],
    },
}

#[rstest]
#[case::a_set_for_the_material(
    montage(0, [0.25; 3], [0.5, 1.0, 1.0]),
    0,
    Expected::Changed { albedo: [0.5, 1.0, 1.0], specular: [0.25; 3] }
)]
#[case::no_set(montage(0, [0.25; 3], [0.5, 1.0, 1.0]), -1, Expected::Own)]
#[case::a_set_past_color_num(montage(0, [0.25; 3], [0.5, 1.0, 1.0]), 1, Expected::Own)]
#[case::a_record_for_a_material_the_model_lacks(
    montage(3, [0.25; 3], [0.5, 1.0, 1.0]),
    0,
    Expected::Own
)]
fn an_enemy_montage_s_colour_set_changes_the_base_colour_and_specular(
    #[case] montage: MontageEm,
    #[case] model_color: i8,
    #[case] expected: Expected,
) {
    let set = montage.material_colors(model_color).unwrap_or_default();
    let found = exported(&Applied::Set(&set));
    match expected {
        Expected::Own => {
            let own = exported(&Applied::Own);
            assert_eq!(found.document, own.document);
            assert_eq!(found.images, own.images);
        }
        Expected::Changed { albedo, specular } => {
            let gltf = gltf::Gltf::from_slice(&found.document).expect("the document validates");
            let constants = MaskConstants {
                albedo,
                rate: [1.0; 3],
                threshold: [1.0; 3],
                colors: [[1.0; 3]; 3],
            };
            assert_eq!(
                base_red(&found, &gltf, 0),
                color_mask(RED, RED, &constants)[0]
            );
            let material = gltf.materials().next().expect("a material");
            let factor = material
                .specular()
                .expect("KHR_materials_specular")
                .specular_color_factor();
            assert_eq!(factor, specular);
        }
    }
}

/// The burn map's effect file: objects 3 `FAlbedo`, 4 `FBurnSimpleAlbedoMapAddBurnMap`, 5
/// `tAlbedoBurnMap`, 6 `CBBurnCommon` and 7 `$Globals`.
fn burn_effect() -> Effect {
    effect_with([
        object("FAlbedo", 2, kept()),
        object("FBurnSimpleAlbedoMapAddBurnMap", 2, kept()),
        object("tAlbedoBurnMap", 1, kept()),
        object(
            "CBBurnCommon",
            0,
            buffer(
                vec![
                    variable("fBBlendMapColor", 0, 3),
                    variable("fBAlphaClipThreshold", 3, 1),
                    variable("fBBlendAlphaThreshold", 4, 1),
                    variable("fBBlendAlphaBand", 5, 1),
                    variable("fBSpecularBlendRate", 6, 1),
                    variable("fBAlbedoBlendRate", 7, 1),
                ],
                8,
            ),
        ),
        object(
            "$Globals",
            0,
            buffer(
                vec![
                    variable("fSpecularColor", 0, 3),
                    variable("fShininess", 3, 1),
                    variable("fAlbedoColor", 4, 3),
                ],
                7,
            ),
        ),
    ])
}

/// The burn constants of the material: blend map colour (0.5, 0.25, 0.125), no clip, the
/// blend threshold `threshold` with no band, and an albedo blend rate of 0.
fn burn_constants(threshold: f32) -> BurnConstants {
    BurnConstants {
        color: [1.0; 3],
        blend_color: [0.5, 0.25, 0.125],
        clip: 0.0,
        threshold,
        band: 0.0,
        rate: 0.0,
    }
}

/// A material file whose material chooses `FBurnSimpleAlbedoMapAddBurnMap`, samples the
/// fixture's red albedo and its red map as the burn map (green 0), and holds
/// `burn_constants(threshold)` and `$Globals` with a white `fAlbedoColor`.
fn burn_materials(threshold: f32) -> Materials {
    let burn = burn_constants(threshold);
    let [r, g, b] = burn.blend_color;
    materials_of(
        &[
            r,
            g,
            b,
            burn.clip,
            burn.threshold,
            burn.band,
            0.0,
            burn.rate,
        ],
        &[0.5, 0.5, 0.5, 30.0, 1.0, 1.0, 1.0],
        0,
    )
}

/// What the export gives the burn map's material.
#[derive(Debug)]
enum Burnt {
    /// The document the material's own states give, byte for byte, with its albedo map
    /// unchanged as the base colour.
    Own,
    /// Its base colour baked with `fAlbedoColor` `albedo`.
    Baked { albedo: [f32; 3] },
}

#[rstest]
#[case::the_set_s_albedo_at_rest(0, 0.0, Burnt::Baked { albedo: [0.8; 3] })]
#[case::the_set_s_albedo_where_it_burns(0, 0.5, Burnt::Baked { albedo: [0.8; 3] })]
#[case::no_set_at_rest(-1, 0.0, Burnt::Own)]
#[case::no_set_where_it_burns(-1, 0.5, Burnt::Baked { albedo: [1.0; 3] })]
fn the_burn_map_s_albedo_is_baked(
    #[case] model_color: i8,
    #[case] threshold: f32,
    #[case] expected: Burnt,
) {
    let effect = burn_effect();
    let materials = burn_materials(threshold);
    let set = montage(0, [1.0; 3], [0.8; 3])
        .material_colors(model_color)
        .unwrap_or_default();
    let found = exported_with(&effect, &materials, &Applied::Set(&set));
    let gltf = gltf::Gltf::from_slice(&found.document).expect("the document validates");
    match expected {
        Burnt::Own => {
            let own = exported_with(&effect, &materials, &Applied::Own);
            assert_eq!(found.document, own.document);
            assert_eq!(found.images, own.images);
            assert_eq!(base_red(&found, &gltf, 0), RED[0]);
        }
        Burnt::Baked { albedo } => {
            let constants = BurnConstants {
                color: albedo,
                ..burn_constants(threshold)
            };
            let red = burn(RED, RED, &constants)[0];
            assert_eq!(base_red(&found, &gltf, 0), red);
            if threshold <= 0.0 {
                assert_eq!(red, albedo_color(RED, albedo)[0]);
            }
        }
    }
}
