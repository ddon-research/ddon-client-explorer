//! An enemy montage's colour set through `model::export_with_set`: each record's `albedo` and
//! `specular` written over the material's `$Globals.fAlbedoColor` and `fSpecularColor` before
//! the colour mask's bake, and the document unchanged where the set names no material it has.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(dead_code, reason = "the rows here apply no montage's colour sets")]
mod colour_fixture;
mod model_fixture;

use colour_fixture::{Applied, base_red, exported};
use ddon_cli::model::{MaskConstants, color_mask};
use ddon_client::montage_em::{ColorInfo, MontageEm};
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
