//! CLI tests for `shader reach` and `shader extract --client` (`programs.json` shader
//! records and material request hits).
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::material::{
    AnimationList, Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData,
    TextureInfo, name_hash,
};
use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, Shader as EffectFile, TECHNIQUE, TEXTURE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, Dissolve, DrawState, Fog, Instancing, Lambert, Lighting,
    Placement, RequestHead, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{
    self, Package, PackageData, Program, Shader, ShaderInput, ShaderPackage, ShaderTable,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

fn tokens(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

const MOV: u32 = 0x0200_0001;
const END: u32 = 0x0000_ffff;

fn vertex_program() -> Vec<u8> {
    tokens(&[0xfffe_0300, MOV, 0xe00f_0000, 0xa0e4_0000, END])
}

fn pixel_program() -> Vec<u8> {
    tokens(&[0xffff_0300, MOV, 0x800f_0800, 0x90e4_0000, END])
}

fn prog(code: Vec<u8>) -> Program {
    Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code,
    }
}

fn setup_fake_client(folder: &Path) -> (std::path::PathBuf, Vec<u8>, u64) {
    let native = folder.join("nativePC");
    let rom = native.join("rom");
    let sa = native.join("sa/DX9");
    let usershader = native.join("usershader");
    std::fs::create_dir_all(&rom).expect("rom");
    std::fs::create_dir_all(&sa).expect("sa");
    std::fs::create_dir_all(&usershader).expect("usershader");

    let effect = Effect {
        shader_version: 1,
        objects: build_reach_objects(),
        string_pool: vec![ddon_client::Text::from("")],
        fill: 0,
    };
    let effect_bytes = EffectFile::V33(effect.clone())
        .write(Layout::Pc)
        .expect("effect writes");
    std::fs::write(usershader.join("DDOShaderPackage.mfx"), effect_bytes).expect("mfx");

    let layout = 0x1234_5000u32;
    let id = compute_reach_request_id(&effect, layout, 3);
    let spkg = reach_package_with_id(id, layout);
    let spkg_bytes = spkg.write(Layout::Pc).expect("spkg writes");

    let cipher = Cipher::pc().expect("cipher");
    let root_arc = build_arc(
        vec![(
            "sc\\DX9\\root",
            type_id_of_class("rShaderPackage").expect("rShaderPackage"),
            spkg_bytes.clone(),
        )],
        &cipher,
    );
    std::fs::write(sa.join("root.arc"), root_arc).expect("root.arc");

    let mut tex = vec![0u8; 0x20];
    tex[..4].copy_from_slice(b"TEX\0");
    tex[4..6].copy_from_slice(&0x209du16.to_le_bytes());
    tex[0xd] = 47;
    let model_arc = build_arc(
        vec![
            (
                "model\\albedo",
                type_id_of_class("rTexture").expect("rTexture"),
                tex,
            ),
            (
                "model\\mat",
                type_id_of_class("rMaterial").expect("rMaterial"),
                build_reach_mrl(&effect),
            ),
        ],
        &cipher,
    );
    std::fs::write(rom.join("model.arc"), model_arc).expect("model.arc");
    (native, spkg_bytes, id)
}

#[test]
fn reach_subcommand_reports_per_technique_totals_and_reached_ids() {
    let folder = TempDir::new().expect("tempdir");
    let (native, spkg_bytes, id) = setup_fake_client(folder.path());

    let out_dir = folder.path().join("reach_out");
    let (result, printed) = run_args(&["shader", "reach", text(&native), "--out", text(&out_dir)]);
    assert!(result.is_ok(), "{result:?}\n{printed}");
    let expected_id = format!("{id:016x}");
    assert!(
        printed.contains("technique\tTMaterialStd\t1\t1\n"),
        "{printed}"
    );
    assert!(
        printed.contains("total\t1\t1\tshaders\t1\t1\tvs\t1\t1\tps\t1\t1\n"),
        "{printed}"
    );
    assert!(printed.lines().any(|l| l == expected_id), "{printed}");
    assert_eq!(
        std::fs::read_to_string(out_dir.join("reached.txt"))
            .expect("reached.txt")
            .trim(),
        expected_id
    );

    let spkg_path = folder.path().join("root.spkg");
    std::fs::write(&spkg_path, spkg_bytes).expect("spkg");
    let extract_out = folder.path().join("extracted");
    let (result, _) = run_args(&[
        "shader",
        "extract",
        text(&spkg_path),
        "--out",
        text(&extract_out),
        "--client",
        text(&native),
    ]);
    assert!(result.is_ok(), "{result:?}");
    let json_bytes = std::fs::read(extract_out.join("programs.json")).expect("programs.json");
    let listing: serde_json::Value = serde_json::from_slice(&json_bytes).expect("JSON");
    for prog_idx in [0, 1] {
        let shaders = &listing["programs"][prog_idx]["shaders"];
        assert_eq!(shaders[0]["index"], 0);
        assert_eq!(shaders[0]["request_ids"], serde_json::json!([expected_id]));
        let hit = &shaders[0]["hits"][0];
        assert_eq!(hit["request_id"], expected_id);
        assert_eq!(hit["technique"], "TMaterialStd");
        assert_eq!(hit["pass"], 0);
        assert_eq!(hit["switches"]["scene_pass"], 12);
        assert_eq!(hit["switches"]["encode_targets"], 3);
    }
}

#[test]
fn reach_rejects_missing_client_and_missing_argument() {
    let (missing_arg, _) = run_args(&["shader", "reach"]);
    assert!(matches!(missing_arg, Err(Failure::Usage(_))));

    let (missing_dir, _) = run_args(&["shader", "reach", "Z:/no_such_ddon_dir"]);
    assert!(matches!(missing_dir, Err(Failure::Refused(_))));
}

const DRAW_FN_NAMES: [&str; 58] = [
    "FLinearColor",
    "FLinearColorSRGB",
    "FSkinning",
    "FSkinningNone",
    "FSkinning1Weight",
    "FSkinning2Weight",
    "FSkinning4WeightBranch",
    "FSkinning8WeightBranch",
    "FSkinningPF",
    "FSkinningPF1Weight",
    "FSkinningPF2Weight",
    "FSkinningPF4WeightBranch",
    "FSkinningPF8WeightBranch",
    "FDeferredLightingEncodeParameter",
    "FDeferredLightingEncodeParameterHalfLambert",
    "FDeferredLightingEncodeParameterOverlap",
    "FAlphaTest",
    "FAlphaTestNever",
    "FAlphaTestGreater",
    "FAlphaTestGreaterEqual",
    "FAlphaTestLess",
    "FAlphaTestLessEqual",
    "FAlphaTestEqual",
    "FAlphaTestNotEqual",
    "FAlphaToCoverage",
    "FBlendFog",
    "FFogUber",
    "FBlendFogUber",
    "FFog",
    "FFogVTF",
    "FBRDF",
    "FBRDFHalfLambert",
    "FLighting",
    "FDeferredLightingSamplingLight",
    "FLightingDeferredLighting",
    "FLightingDeferredLightingApproximateSpecular",
    "FLightingDeferredLightingSeparateSpecular",
    "FAlbedo",
    "FOcclusion",
    "FBump",
    "FLightMask",
    "FDiffuse",
    "FSpecular",
    "FShininess",
    "FEmission",
    "FDistortion",
    "FDissolve",
    "FDissolveTexture",
    "FColorModifier",
    "FDefaultTransparency",
    "FUseGlobalTransparency",
    "FInstancingMultiply",
    "FInstancingMultiplyEnable",
    "FInstancing",
    "FInstancingEnable",
    "FAmbientMask",
    "FAmbientMaskEnable",
    "FTangentModifier",
];

fn mk_fn(name: &str, depends: &[u16]) -> Object {
    Object {
        name: Some(ddon_client::Text::from(name)),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute { kind: 0, count: 0 },
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: Variable {
                    name: None,
                    attr: 0,
                    ctype: 0,
                    size: 0,
                    type_info: 0,
                    sname: None,
                    sindex: 0,
                    offset: 0,
                    svalue: 0,
                    annotations: Vec::new(),
                    initial_values: None,
                },
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: None,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn mk_tex(name: &str) -> Object {
    Object {
        name: Some(ddon_client::Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(ddon_client::shader::Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn build_reach_objects() -> Vec<Option<Object>> {
    let mut objects = vec![None];
    for name in DRAW_FN_NAMES {
        objects.push(Some(mk_fn(name, &[])));
    }
    for k in 0..8 {
        objects.push(Some(mk_fn(&format!("FDynamicLight{k}"), &[])));
        objects.push(Some(mk_fn(&format!("FDynamicLightDL{k}"), &[])));
    }
    for tex in [
        "tLightAccumulationTexture0",
        "tLightAccumulationTexture1",
        "tNoise",
        "tAmbientMaskMap",
    ] {
        objects.push(Some(mk_tex(tex)));
    }
    let albedo = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(mk_tex("tAlbedoMap")));
    let vs = objects.len();
    objects.push(Some(mk_fn("VSEntry", &[albedo])));
    let ps = objects.len();
    objects.push(Some(mk_fn("PSEntry", &[])));
    let tech = u16::try_from(objects.len()).expect("tech");
    let pass = Pass {
        vs_handle: (object_id(b"VSEntry") << HANDLE_ID_SHIFT) | u32::try_from(vs).expect("vs"),
        ps_handle: (object_id(b"PSEntry") << HANDLE_ID_SHIFT) | u32::try_from(ps).expect("ps"),
        gs_handle: 0,
        hs_handle: 0,
        ds_handle: 0,
        cs_handle: 0,
        states: 0,
        technique: tech,
    };
    objects.push(Some(Object {
        name: Some(ddon_client::Text::from("TMaterialStd")),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: vec![TechniquePass {
                pass,
                name: Some(ddon_client::Text::from("P0")),
                annotations: Vec::new(),
            }],
            annotations: Vec::new(),
        }),
    }));
    objects
}

fn compute_reach_request_id(effect: &Effect, layout: u32, encode_targets: u32) -> u64 {
    let draw = DrawState {
        weights: 0,
        inputlayout: layout,
        placement: Placement::World,
        scene_pass: 12,
        lambert: Lambert::Full,
        color: ColorSpace::Linear,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets,
    };
    let mut states = States::defaults(effect);
    draw.apply(effect, &mut states).expect("applies");
    let slot = effect
        .object_index_by_handle(object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
        .expect("tAlbedoMap");
    states
        .set(
            slot,
            ((object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT) & 0xffff_f000)
                | texture_crc(47, TextureUsage::DEFAULT),
        )
        .expect("sets");
    let pass = effect
        .object_by_handle(object_id(b"TMaterialStd") << HANDLE_ID_SHIFT)
        .expect("tech")
        .passes()
        .expect("passes")[0];
    let head = RequestHead {
        layouts: [layout, 0, 0, 0],
        encode_targets,
    };
    shader_id(&request_words(effect, &pass, &states, &head).expect("words"))
}

fn reach_package_with_id(id: u64, layout: u32) -> ShaderPackage {
    let mut buckets = vec![0u64; shader_package::TABLE_SIZE];
    buckets[usize::try_from(id & 0xfff).expect("bucket")] = 1;
    let tables = vec![
        ShaderTable {
            id: 0,
            next: 0,
            index: 0,
            conflict: false,
        },
        shader_package::ShaderTable {
            id,
            next: 0,
            index: 0,
            conflict: false,
        },
    ];
    ShaderPackage {
        shader_version: 1,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![Shader::default()],
            params: Vec::new(),
            resources: Vec::new(),
            inputs: vec![ShaderInput {
                layouts: [layout, 0, 0, 0],
                crc: 0,
            }],
            vertex: vec![prog(vertex_program())],
            pixel: vec![prog(pixel_program())],
            geometry: Vec::new(),
            tables,
        }),
    }
}

fn build_arc(entries: Vec<(&str, u32, Vec<u8>)>, cipher: &Cipher) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, bytes) in entries {
        archive.entries.push(
            Entry::new(
                EntryName {
                    path,
                    type_id,
                    quality: 2,
                },
                &bytes,
            )
            .expect("entry"),
        );
    }
    archive.relayout().expect("relayout");
    Archive::Resources(archive).write(cipher).expect("arc")
}

fn build_reach_mrl(effect: &Effect) -> Vec<u8> {
    let albedo_handle = (object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
        | u32::try_from(
            effect
                .object_index_by_handle(object_id(b"tAlbedoMap") << HANDLE_ID_SHIFT)
                .expect("tAlbedoMap"),
        )
        .expect("u32");
    Material::V34(Materials {
        shader_version: 1,
        textures: vec![TextureInfo {
            dti: type_id_of_class("rTexture").expect("rTexture"),
            data: TextureData::Path {
                path: ddon_client::Text::from("model\\albedo"),
            },
        }],
        materials: vec![MaterialInfo {
            dti: name_hash(b"nDraw::MaterialStd") & 0x7fff_ffff,
            name: name_hash(b"mat0"),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: true,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 7,
            draw_pass: 12,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    handle: albedo_handle,
                    value: 1,
                }],
                constants: Vec::new(),
            },
            animation: Some(AnimationList {
                animations: Vec::new(),
            }),
        }],
    })
    .write(Layout::Pc)
    .expect("mrl writes")
}
