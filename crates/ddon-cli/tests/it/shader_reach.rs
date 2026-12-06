//! `shader reach` through the CLI's `run`: a client folder of the test's own holding an effect
//! file with one technique and the slots a draw sets, a root shader package whose request
//! table the test fills, and an archive of a material file and a texture the schema writes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::shader::{
    Effect, FUNCTION, Kept, Object, ObjectBody, Pass, Shader as EffectFile, TECHNIQUE, TEXTURE,
    object_id,
};
use ddon_client::shader_package::key::{RequestHead, States, request_words, shader_id};
use ddon_client::shader_package::{
    self, Package, PackageData, Shader, ShaderInput, ShaderPackage, ShaderTable,
};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::fixture::archive::{ArchiveEntry, archive, archive_of, texture};
use rstest::rstest;
use std::fmt::Write as _;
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

/// The slots a draw sets and their functions, the dynamic lights aside.
const DRAW_SLOTS: [&str; 58] = [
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

/// The indexes of the technique's stage functions.
const VERTEX_AT: usize = 3;
const PIXEL_AT: usize = 4;
/// The input layout the package's one input lists, and the encodings the request takes.
const LAYOUT: u32 = 0xbb42_4024;
const ENCODINGS: u32 = 13;

fn object(name: &str, kind: u8, bytes: Vec<u8>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Kept(Kept {
            layout: Layout::Pc,
            at: 0,
            annotation_num: 0,
            annotations: 0,
            bytes,
        }),
    }
}

/// A PC function with no objects and no dependencies: three words of bit fields and five
/// null pointers.
fn function(name: &str) -> Object {
    object(name, FUNCTION, vec![0; 0xc + 5 * 4])
}

fn handle(name: &str, index: usize) -> u32 {
    object_id(name.as_bytes()) << 12 | u32::try_from(index).expect("12 bits")
}

/// The technique's one pass: `VS_Main` then `PS_Main`.
fn pass() -> Pass {
    Pass {
        vs_handle: handle("VS_Main", VERTEX_AT),
        ps_handle: handle("PS_Main", PIXEL_AT),
        states: 0,
        rest: [0; 3],
        ..Pass::default()
    }
}

/// A PC technique's kept bytes: the pass count, then the passes, each stage handle in the
/// record's order (vs, ps, gs, hs, ds, cs).
fn technique_bytes(pass: &Pass) -> Vec<u8> {
    let words = pass.stages();
    let mut bytes = 1u32.to_le_bytes().to_vec();
    for word in [words[0], words[4], words[3], words[1], words[2], words[5]] {
        bytes.extend(word.to_le_bytes());
    }
    bytes.extend(pass.states.to_le_bytes());
    bytes.extend(pass.rest.iter().flat_map(|word| word.to_le_bytes()));
    bytes
}

/// The effect file: the technique `TTest`, its stage functions, the slots a draw sets and the
/// textures it targets.
fn effect() -> Effect {
    // The first name lies at the string pool's offset 0, which reads back as no name: an
    // object no request names takes it.
    let mut objects = vec![
        Some(function("FFirst")),
        None,
        Some(object("TTest", TECHNIQUE, technique_bytes(&pass()))),
        Some(function("VS_Main")),
        Some(function("PS_Main")),
        Some(object("tAlbedoMap", TEXTURE, vec![0; 4])),
    ];
    let lights = (0..8).flat_map(|n| [format!("FDynamicLight{n}"), format!("FDynamicLightDL{n}")]);
    objects.extend(
        DRAW_SLOTS
            .into_iter()
            .map(str::to_owned)
            .chain(lights)
            .map(|name| Some(function(&name))),
    );
    objects.extend(
        [
            "tLightAccumulationTexture0",
            "tLightAccumulationTexture1",
            "tNoise",
            "tAmbientMaskMap",
        ]
        .map(|name| Some(object(name, TEXTURE, vec![0; 4]))),
    );
    Effect {
        shader_version: 0,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    }
}

/// The id of the request the material's one pass makes after the package's input.
fn reached_id() -> u64 {
    let effect = effect();
    let head = RequestHead {
        layouts: [LAYOUT, 0, 0, 0],
        encode_targets: ENCODINGS,
    };
    let words =
        request_words(&effect, &pass(), &States::defaults(&effect), &head).expect("the walk");
    shader_id(&words)
}

/// A package whose request table holds `ids`, each its own bucket's one entry.
fn package(ids: &[u64]) -> Vec<u8> {
    let mut buckets = vec![0; shader_package::TABLE_SIZE];
    for (index, id) in (1u64..).zip(ids) {
        buckets[usize::try_from(id & 0xfff).expect("12 bits")] = index;
    }
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets,
            shaders: vec![Shader::default()],
            params: vec![6; 4],
            resources: vec![0x170],
            inputs: vec![ShaderInput {
                layouts: [LAYOUT, 0, 0, 0],
                crc: 0,
            }],
            vertex: Vec::new(),
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: ids
                .iter()
                .map(|&id| ShaderTable {
                    id,
                    next: 0,
                    index: 0,
                    conflict: false,
                })
                .collect(),
        }),
    }
    .write(Layout::Pc)
    .expect("the package writes")
}

/// A material file whose one material is of the class `class` and samples the texture
/// `tex\albedo` as `tAlbedoMap`.
fn material_file(class: &str) -> Vec<u8> {
    let path = "tex\\albedo";
    let materials = Materials {
        shader_version: 0,
        textures: vec![TextureInfo {
            dti: 0x241f_5deb,
            data: TextureData::Path {
                path: Text::from(path),
                fill: vec![0; 64 - path.len() - 1],
            },
        }],
        materials: vec![MaterialInfo {
            dti: name_hash(class.as_bytes()) & 0x7fff_ffff,
            name: name_hash(b"body"),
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
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: handle("tAlbedoMap", 5),
                }],
                constants: vec![],
            },
            animation: None,
        }],
    };
    Material::V34(materials)
        .write(Layout::Pc)
        .expect("the material file writes")
}

/// `effect` with each kept object at the offset it is written at, which it is written only
/// at: where the objects before it end, the string pool's offset (the header's word at 0x10)
/// of the effect with only those.
fn placed(mut effect: Effect) -> Effect {
    for index in 0..effect.objects.len() {
        if !matches!(
            effect.objects[index],
            Some(Object {
                body: ObjectBody::Kept(_),
                ..
            })
        ) {
            continue;
        }
        let mut before = effect.clone();
        before.objects[index..].fill(None);
        let written = EffectFile::V33(before)
            .write(Layout::Pc)
            .expect("the objects before it write");
        let pool_at = u32::from_le_bytes(written[0x10..0x14].try_into().expect("a word"));
        if let Some(Some(Object {
            body: ObjectBody::Kept(kept),
            ..
        })) = effect.objects.get_mut(index)
        {
            kept.at = u64::from(pool_at);
        }
    }
    effect
}

/// The parts of a client folder a row has.
#[derive(Clone, Copy)]
struct Client {
    effect: bool,
    package: bool,
}

/// A `nativePC` folder: the effect file, `sa/DX9/root.arc` holding a package whose table holds
/// `ids`, and `rom/stage/a.arc` holding the material file of `class` and its texture.
fn native(folder: &Path, client: Client, ids: &[u64], class: &str) {
    let write = |path: &str, bytes: &[u8]| {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the folder");
        std::fs::write(path, bytes).expect("the file writes");
    };
    if client.effect {
        let bytes = EffectFile::V33(placed(effect()))
            .write(Layout::Pc)
            .expect("writes");
        write("usershader/DDOShaderPackage.mfx", &bytes);
    }
    if client.package {
        // The table of classes has no id for rShaderPackage; the package is found by its name.
        let entry = ("sc\\DX9\\root", 0x1234_5678, package(ids));
        write("sa/DX9/root.arc", &archive(&[entry]));
    }
    let entries = [
        ArchiveEntry {
            path: "mat\\a",
            class: "rMaterial",
            bytes: material_file(class),
        },
        ArchiveEntry {
            path: "tex\\albedo",
            class: "rTexture",
            bytes: texture(),
        },
    ];
    write("rom/stage/a.arc", &archive_of(&entries));
}

const BOTH: Client = Client {
    effect: true,
    package: true,
};

/// The request the material's pass makes is counted where the table holds it, and listed in
/// `reached.tsv` with its technique, material file and pass; a material of a class no
/// technique draws reaches nothing.
#[rstest]
#[case::held(&[reached_id(), 0x123], "nDraw::Test", 1, 1)]
#[case::not_held(&[0x123], "nDraw::Test", 0, 1)]
#[case::no_technique(&[reached_id(), 0x123], "nDraw::Other", 0, 0)]
fn reach_counts_the_requests_the_table_holds(
    #[case] ids: &[u64],
    #[case] class: &str,
    #[case] reached: usize,
    #[case] drawn: usize,
) {
    let folder = TempDir::new().expect("a temporary folder");
    native(folder.path(), BOTH, ids, class);
    let out = folder.path().join("out");
    let (result, printed) = run_args(&[
        "shader",
        "reach",
        folder.path().to_str().expect("UTF-8"),
        "--out",
        out.to_str().expect("UTF-8"),
        "--jobs",
        "2",
    ]);
    result.expect("the walk runs");
    assert!(
        printed.contains(&format!(
            "material files 1 (unread 0), materials 1 (no technique {}), distinct sets {drawn}",
            1 - drawn
        )),
        "{printed}"
    );
    assert!(
        printed.contains(&format!(
            "texture states {drawn}: found in the archive {drawn}, missing 0"
        )),
        "{printed}"
    );
    assert!(
        printed.contains(&format!("reached {reached} of {}", ids.len())),
        "{printed}"
    );
    let listing = std::fs::read_to_string(out.join("reached.tsv")).expect("the listing");
    let mut expected = String::from("request\ttechnique\tmaterial\tpass\n");
    if reached == 1 {
        writeln!(
            expected,
            "{:016x}\tTTest\tstage/a/mat/a.mrl\t0",
            reached_id()
        )
        .expect("a string");
        assert!(
            printed.contains("reached\tTTest\t1\tof materials\t1"),
            "{printed}"
        );
    }
    assert_eq!(listing, expected);
}

/// A client folder without the effect file or the package's archive is refused before any
/// archive is read.
#[rstest]
#[case::no_effect(Client { effect: false, package: true })]
#[case::no_package(Client { effect: true, package: false })]
fn reach_without_its_inputs_is_refused(#[case] client: Client) {
    let folder = TempDir::new().expect("a temporary folder");
    native(folder.path(), client, &[0x123], "nDraw::Test");
    let (result, printed) = run_args(&["shader", "reach", folder.path().to_str().expect("UTF-8")]);
    assert!(matches!(result, Err(Failure::Input(_))), "{result:?}");
    assert_eq!(printed, "");
}
