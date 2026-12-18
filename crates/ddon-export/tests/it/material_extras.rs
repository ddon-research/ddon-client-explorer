//! Exported glTF `extras` tests for draw states, techniques, extended slot textures, and
//! `TEXCOORD_1`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::core::Resource;
use ddon_client::material::{
    MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo, name_hash,
};
use ddon_client::model::vertex::Format;
use ddon_client::shader::{Effect, Kept, Object, ObjectBody};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_test::fixture::model::{MATERIAL, effect, element, extra, model};
use ddon_export::model::{Container, Source, TextureLookup, export};

const ALBEDO: &str = "obj\\test\\mat_BM";
const ALBEDO_EX: &str = "obj\\test\\mat_ex_BM";

fn kept() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    })
}

fn object(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body,
    }
}

fn state(kind: StateKind, value: u32, handle: u32) -> State {
    State {
        kind,
        group: 0,
        index: 0,
        value,
        handle,
    }
}

fn solid_tex(px: [u8; 4]) -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 7,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let raw: Vec<u8> = [px; 16].iter().flat_map(|c| *c).collect();
    Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources: vec![raw],
    })
    .write(Layout::Pc)
    .expect("texture writes")
}

fn mat_info(textures: &[&str], states: Vec<State>) -> Materials {
    Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|path| TextureInfo {
                dti: 0x241f_5deb,
                data: TextureData::Path {
                    path: Text::from(*path),
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x655a_905b,
            name: name_hash(MATERIAL.as_bytes()),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 0,
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states,
                constants: Vec::new(),
            },
            animation: None,
        }],
    }
}

fn setup_terrain_blend_effect(eff: &mut Effect) -> (Vec<State>, u32, u32) {
    let fuv_slot = eff.objects.len();
    let (fuv_secondary, t_albedo2, t_lightmap) = (fuv_slot + 1, fuv_slot + 2, fuv_slot + 3);
    eff.objects.extend(
        [
            object("FUVAlbedoMap2", 2, kept()),
            object("FUVSecondary", 2, kept()),
            object("tAlbedoMap2", 1, kept()),
            object("tLightMap", 1, kept()),
            object("TDDMaterialStdScrVtxAlpBld", 7, kept()),
        ]
        .map(Some),
    );
    let mut blend_bytes = [0u8; 16];
    let first_blend: u32 = 1 | (1 << 1) | (4 << 9) | (1 << 17);
    blend_bytes[..4].copy_from_slice(&first_blend.to_le_bytes());
    blend_bytes[8] = 0x0f;
    let mut depth_bytes = [0u8; 8];
    let first_depth: u32 = 1 | (3 << 2);
    depth_bytes[..4].copy_from_slice(&first_depth.to_le_bytes());

    let bs_idx = eff.objects.len();
    let ds_idx = bs_idx + 1;
    eff.objects.push(Some(object(
        "BSAddAlphaAtc",
        10,
        ObjectBody::Blend(
            ddon_client::shader::BlendDesc::read(&blend_bytes, Layout::Pc).expect("blend desc"),
        ),
    )));
    eff.objects.push(Some(object(
        "DSZTestNoWrite",
        12,
        ObjectBody::DepthStencil(
            ddon_client::shader::DepthStencilDesc::read(&depth_bytes).expect("depth desc"),
        ),
    )));
    let idx32 = |v: usize| u32::try_from(v).expect("small");
    let states = vec![
        state(StateKind::Function, idx32(fuv_secondary), idx32(fuv_slot)),
        state(StateKind::Texture, 1, idx32(t_albedo2)),
        state(StateKind::Texture, 2, idx32(t_lightmap)),
    ];
    let bs = ((name_hash(b"BSAddAlphaAtc") & 0xf_ffff) << 12) | idx32(bs_idx);
    let ds = ((name_hash(b"DSZTestNoWrite") & 0xf_ffff) << 12) | idx32(ds_idx);
    (states, bs, ds)
}

#[test]
fn exported_gltf_exposes_blend_depth_technique_slot_textures_and_texcoord_1() {
    let layout = extra(
        vec![
            element("TexCoord", 0, Format::F16, 2, 12),
            element("TexCoord", 1, Format::F16, 2, 16),
        ],
        &[0, 0x38, 0, 0x3c, 0, 0x34, 0, 0x38],
    );
    let model = model(&layout, 0);
    let mut eff = effect(&layout);
    let (states, bsstate, dsstate) = setup_terrain_blend_effect(&mut eff);

    let mut materials = mat_info(&[ALBEDO, ALBEDO_EX], states);
    materials.materials[0].dti = name_hash(b"nDraw::DDMrlStdScrVtxAlpBld") & 0x7fff_ffff;
    materials.materials[0].draw_pass = 15;
    materials.materials[0].bsstate = bsstate;
    materials.materials[0].dsstate = dsstate;

    let textures = |path: &str| match path {
        ALBEDO => TextureLookup::from(Ok(solid_tex([255, 0, 0, 255]))),
        ALBEDO_EX => TextureLookup::from(Ok(solid_tex([0, 255, 0, 255]))),
        _ => TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "missing {path}"
        )))),
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &eff,
        materials: Some(&materials),
        texture: &textures,
    };
    let exported = export(&source, Container::Glb, "terrain").expect("exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("valid glTF");
    let prim = gltf
        .meshes()
        .next()
        .expect("mesh")
        .primitives()
        .next()
        .expect("prim");
    assert!(prim.get(&gltf::Semantic::TexCoords(0)).is_some());
    assert!(prim.get(&gltf::Semantic::TexCoords(1)).is_some());

    let mat = gltf.materials().next().expect("material");
    let extras: serde_json::Value =
        serde_json::from_str(mat.extras().as_ref().expect("extras").get()).expect("json");
    assert_eq!(extras["draw"]["draw_pass"], 15);
    assert_eq!(extras["draw"]["blend"]["alpha_to_coverage"], true);
    assert_eq!(extras["draw"]["blend"]["color"]["src"], "SrcAlpha");
    assert_eq!(extras["draw"]["blend"]["color"]["dest"], "One");
    assert_eq!(extras["draw"]["depth"]["test"], "LessEqual");
    assert_eq!(extras["draw"]["depth"]["write"], false);
    assert_eq!(
        extras["ddon"]["states"]["class"]["named"]["technique"],
        "TDDMaterialStdScrVtxAlpBld"
    );
    assert_eq!(
        extras["ddon"]["slot_textures"]["tAlbedoMap2"]["tex_coord"],
        1
    );
    assert_eq!(extras["ddon"]["slot_textures"]["tLightMap"]["tex_coord"], 0);
}
