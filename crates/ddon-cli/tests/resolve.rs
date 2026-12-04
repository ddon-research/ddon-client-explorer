//! `model export --client` over a fake client folder: a synthetic archive holding a model, its
//! material file and its textures, the effect file in the native folder, and the model's file
//! as the archive extracts it. Each class of dependency gives its lines, its sidecar tree and
//! its exit with `--strict` and `--strict-applied`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::model::Sidecar;
use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::deps::{Reading, ResourceKey};
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::resolve::{ClientArchives, Origin, Resolver};
use ddon_client::shader::Shader;
use ddon_client::source::MemorySource;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{ClientBuild, Layout, Platform, Text};
use ddon_client_fs::{ClientFolder, Completeness, Status, Strictness, Unavailable};
use model_fixture::{MATERIAL, effect, element, extra, model};
use rstest::rstest;
use std::path::Path;

const MODEL: u32 = 0x58a1_5856;
const MATERIAL_CLASS: u32 = 0x2749_c8a8;
const TEXTURE: u32 = 0x241f_5deb;
const RENDER_TARGET: u32 = 0x7808_ea10;
/// The model's path in the archive.
const PATH: &str = "obj\\m01\\model\\m01";
/// The texture the material's one state samples as `tAlbedoMap` (the fixture effect's object 2).
const ALBEDO: &str = "obj\\m01\\model\\m01_BM";

/// A 4×4 BC1 texture of one colour.
fn texture() -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let image = Image {
        header,
        sh_factor: None,
        subresources: vec![vec![0x00, 0xf8, 0x00, 0xf8, 0, 0, 0, 0]],
    };
    Texture::V209d(image)
        .write(Layout::Pc)
        .expect("the texture writes")
}

/// A material file whose one material, named [`MATERIAL`], samples the first of `textures`
/// (each a class and a path) as its `tAlbedoMap`.
fn material_file(textures: &[(u32, &str)]) -> Vec<u8> {
    let materials = Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|&(dti, path)| TextureInfo {
                dti,
                data: TextureData::Path {
                    path: Text::from(path),
                    fill: vec![0; 64 - path.len() - 1],
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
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
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: 2,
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

/// A resource archive of `entries`, each a path, a class and its content.
fn archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes")
}

/// A class of client folder.
#[derive(Clone, Copy, Debug)]
enum Folder {
    /// The material file and its texture in the model's archive.
    Complete,
    /// The material file names a texture no archive holds.
    Absent,
    /// The material file names a texture the archives hold only as a render target.
    RenderTarget,
    /// The material file names a render target as one, its record extracted beside the model.
    RenderTargetByClass,
    /// The material file's entry is not a material file.
    Unreadable,
    /// A loose texture beside the model's file, which wins over the archived one.
    LooseOverride,
    /// The material file names itself.
    Cycle,
}

/// The files of a fake client: its model, its effect file and its archive.
struct Made {
    model: Vec<u8>,
    shader: Shader,
    archived: Vec<u8>,
}

/// The fake client's files.
fn made(folder: Folder) -> Made {
    let extra = extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8]);
    let model = ModelFile::V210(model(&extra, 0))
        .write(Layout::Pc)
        .expect("the model writes");
    // The fixture's texture object holds a constant buffer's body: written as one.
    let mut effect = effect(&extra);
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let shader = Shader::V33(effect);
    let material = match folder {
        Folder::Complete | Folder::LooseOverride => material_file(&[(TEXTURE, ALBEDO)]),
        Folder::Absent => material_file(&[(TEXTURE, ALBEDO), (TEXTURE, "obj\\gone_BM")]),
        Folder::RenderTarget => material_file(&[(TEXTURE, ALBEDO), (TEXTURE, "scr\\Cube_CM")]),
        Folder::RenderTargetByClass => {
            material_file(&[(TEXTURE, ALBEDO), (RENDER_TARGET, "scr\\Cube_CM")])
        }
        Folder::Unreadable => b"not a material file".to_vec(),
        Folder::Cycle => material_file(&[(TEXTURE, ALBEDO), (MATERIAL_CLASS, PATH)]),
    };
    let archived = archive(&[
        (PATH, MODEL, model.clone()),
        (PATH, MATERIAL_CLASS, material),
        (ALBEDO, TEXTURE, texture()),
        ("scr\\Cube_CM", RENDER_TARGET, b"target".to_vec()),
    ]);
    Made {
        model,
        shader,
        archived,
    }
}

/// The fake client's native folder, under `root`: its archive, effect file and the model's
/// file as the archive extracts it, which this returns.
fn client(root: &Path, folder: Folder) -> std::path::PathBuf {
    let Made {
        model,
        shader,
        archived,
    } = made(folder);
    let shader = shader.write(Layout::Pc).expect("the effect file writes");
    let native = root.join("nativePC");
    let rom = native.join("rom");
    let extracted = rom.join("em/em01/obj/m01/model");
    std::fs::create_dir_all(&extracted).expect("the folders are made");
    std::fs::create_dir_all(native.join("usershader")).expect("the folder is made");
    std::fs::write(rom.join("em/em01.arc"), archived).expect("the archive writes");
    std::fs::write(native.join("usershader/DDOShaderPackage.mfx"), shader).expect("it writes");
    let file = extracted.join("m01.mod");
    std::fs::write(&file, model).expect("the model writes");
    if matches!(folder, Folder::LooseOverride) {
        std::fs::write(extracted.join("m01_BM.tex"), texture()).expect("the texture writes");
    }
    if matches!(folder, Folder::RenderTargetByClass) {
        // The render target's record as the archive extracts it: still drawn at run time.
        let scr = rom.join("em/em01/scr");
        std::fs::create_dir_all(&scr).expect("the folder is made");
        std::fs::write(scr.join("Cube_CM.rtex"), b"target").expect("the record writes");
    }
    file
}

/// The export of the fake client's model with `flags`: its result, its output lines and the
/// sidecar.
fn export(folder: Folder, flags: &[&str]) -> (Result<(), Failure>, Vec<String>, Sidecar) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let file = client(root.path(), folder);
    let out = root.path().join("out/m01.glb");
    let rom = root.path().join("nativePC/rom");
    // A bare `--client` among the flags takes the folder the environment names.
    let bare = flags.contains(&"--client");
    let context = Context {
        client_from_env: if bare {
            ClientFolder::resolve(Some(rom.clone().into_os_string()), Path::is_dir)
        } else {
            ClientFolder::Unavailable(Unavailable::NotNamed)
        },
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "model".to_owned(),
        "export".to_owned(),
        file.display().to_string(),
        "--out".to_owned(),
        out.display().to_string(),
    ];
    if !bare {
        args.extend(["--client".to_owned(), rom.display().to_string()]);
    }
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .filter(|line| !line.starts_with("wrote\t"))
        .map(|line| line.replace(&root.path().display().to_string(), "<root>"))
        .collect();
    let sidecar = std::fs::read(root.path().join("out/m01.ddon.json")).expect("the sidecar");
    let sidecar = serde_json::from_slice(&sidecar).expect("the sidecar reads");
    (result, lines, sidecar)
}

/// The `missing` and `completeness` lines of the tree, without their reasons' routes.
fn tree_lines(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .filter(|line| line.starts_with("missing\t") || line.starts_with("completeness\t"))
        .filter(|line| !line.starts_with(&format!("missing\t{MATERIAL}\t")))
        .map(
            |line| match line.split('\t').collect::<Vec<_>>().as_slice() {
                ["missing", path, key, why] => {
                    let first = why.split([' ', ':']).next().unwrap_or(why);
                    format!("missing\t{path}\t{key}\t{first}")
                }
                _ => line.clone(),
            },
        )
        .collect()
}

#[rstest]
#[case::every_dependency_found(Folder::Complete, &[
    "completeness\t4 resolved, 0 missing (0 run-time only), 0 not applied",
])]
#[case::one_absent(Folder::Absent, &[
    "missing\tmaterial/texture table 2\tobj\\gone_BM.tex\tabsent",
    "completeness\t4 resolved, 1 missing (0 run-time only), 0 not applied",
])]
#[case::one_render_target(Folder::RenderTarget, &[
    "missing\tmaterial/texture table 2\tscr\\Cube_CM.tex\trun-time",
    "completeness\t4 resolved, 1 missing (1 run-time only), 0 not applied",
])]
#[case::a_render_target_by_class(Folder::RenderTargetByClass, &[
    "missing\tmaterial/texture table 2\tscr\\Cube_CM.rtex\trun-time",
    "completeness\t4 resolved, 1 missing (1 run-time only), 0 not applied",
])]
#[case::an_unreadable_material_file(Folder::Unreadable, &[
    "missing\tmaterial\tobj\\m01\\model\\m01.mrl\tunreadable",
    "completeness\t2 resolved, 1 missing (0 run-time only), 0 not applied",
])]
#[case::a_loose_override(Folder::LooseOverride, &[
    "completeness\t4 resolved, 0 missing (0 run-time only), 0 not applied",
])]
#[case::a_cycle(Folder::Cycle, &[
    "missing\tmaterial/texture table 2\tobj\\m01\\model\\m01.mrl\tunreadable",
    "completeness\t4 resolved, 1 missing (0 run-time only), 0 not applied",
])]
fn each_class_of_dependency_gives_its_lines(#[case] folder: Folder, #[case] expected: &[&str]) {
    let (result, lines, sidecar) = export(folder, &[]);
    assert!(result.is_ok(), "{result:?}: {lines:?}");
    assert_eq!(tree_lines(&lines), expected, "{lines:#?}");
    let tree = sidecar.dependencies.expect("the sidecar holds the tree");
    let statuses: Vec<Status> = tree
        .walk()
        .iter()
        .map(|placed| placed.node.status())
        .collect();
    assert_eq!(statuses.first(), Some(&Status::Resolved), "the model");
}

#[rstest]
#[case::complete(Folder::Complete, None, None)]
#[case::absent(Folder::Absent, Some(1), Some(1))]
#[case::render_target(Folder::RenderTarget, None, None)]
#[case::render_target_by_class(Folder::RenderTargetByClass, None, None)]
#[case::unreadable(Folder::Unreadable, Some(1), Some(1))]
#[case::loose_override(Folder::LooseOverride, None, None)]
#[case::cycle(Folder::Cycle, Some(1), Some(1))]
fn strict_fails_on_missing_but_run_time_and_strict_applied_also_on_not_applied(
    #[case] folder: Folder,
    #[case] strict: Option<usize>,
    #[case] strict_applied: Option<usize>,
) {
    let findings = |result: Result<(), Failure>| match result {
        Ok(()) => Ok(None),
        Err(Failure::Findings(count)) => Ok(Some(count)),
        Err(other) => Err(other.to_string()),
    };
    assert_eq!(findings(export(folder, &["--strict"]).0), Ok(strict));
    assert_eq!(
        findings(export(folder, &["--strict-applied"]).0),
        Ok(strict_applied)
    );
}

#[test]
fn a_loose_file_wins_over_the_archive() {
    let (_, _, sidecar) = export(Folder::LooseOverride, &[]);
    let tree = sidecar.dependencies.expect("the tree");
    let texture = tree
        .walk()
        .into_iter()
        .find(|placed| placed.path == "material/texture tAlbedoMap")
        .map(|placed| placed.node.origin.clone());
    assert!(
        matches!(texture, Some(ddon_client_fs::Origin::Loose { .. })),
        "{texture:?}"
    );
}

#[rstest]
#[case::before_another_flag(&["--client", "--strict"])]
#[case::last(&["--strict", "--client"])]
fn a_bare_client_flag_takes_the_folder_the_environment_names(#[case] flags: &[&str]) {
    let (result, lines, _) = export(Folder::Complete, flags);
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        tree_lines(&lines),
        ["completeness\t4 resolved, 0 missing (0 run-time only), 0 not applied"]
    );
}

#[rstest]
#[case::nothing_missing(Completeness { resolved: 3, ..Completeness::default() }, [0, 0, 0])]
#[case::run_time_only(Completeness { resolved: 3, missing: 1, run_time_only: 1, not_applied: 0 }, [0, 0, 0])]
#[case::absent(Completeness { resolved: 3, missing: 2, run_time_only: 1, not_applied: 0 }, [0, 1, 1])]
#[case::not_applied(Completeness { resolved: 3, missing: 0, run_time_only: 0, not_applied: 2 }, [0, 0, 2])]
#[case::both(Completeness { resolved: 3, missing: 1, run_time_only: 0, not_applied: 1 }, [0, 1, 2])]
fn each_strictness_counts_its_findings(
    #[case] completeness: Completeness,
    #[case] expected: [usize; 3],
) {
    let counted = [
        Strictness::Lenient,
        Strictness::Missing,
        Strictness::MissingAndNotApplied,
    ]
    .map(|strictness| completeness.findings(strictness));
    assert_eq!(counted, expected);
}

#[rstest]
#[case::an_old_sidecar_without_dependencies(false)]
#[case::a_sidecar_with_its_tree(true)]
fn a_sidecar_reads_with_or_without_its_tree(#[case] tree: bool) {
    let (_, _, sidecar) = export(Folder::Complete, &[]);
    let mut json = serde_json::to_value(&sidecar).expect("the sidecar writes");
    if !tree {
        json.as_object_mut()
            .expect("an object")
            .remove("dependencies");
    }
    let read: Sidecar = serde_json::from_value(json).expect("the sidecar reads");
    assert_eq!(read.dependencies.is_some(), tree);
}

/// Where a one-level lookup finds a reference, by route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    /// A loose file of the native folder.
    Loose,
    /// In the own archive.
    Own,
    /// Drawn at run time.
    RunTime,
    /// Nowhere.
    Absent,
}

const fn route(origin: &Origin) -> Option<Route> {
    match origin {
        Origin::Loose { .. } => Some(Route::Loose),
        Origin::OwnArchive { .. } => Some(Route::Own),
        Origin::RunTimeOnly { .. } => Some(Route::RunTime),
        Origin::Absent { .. } => Some(Route::Absent),
        Origin::Indexed { .. } => None,
    }
}

/// rDDOModelMontage, which a model names at its own path where there is one.
const MONTAGE: u32 = 0x2de1_9f3e;
/// The effect file, under the native folder.
const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";

/// The key of the resource of class `type_id` at `path`.
fn at(type_id: u32, path: &str) -> ResourceKey {
    ResourceKey::Path {
        type_id,
        path: path.to_owned(),
    }
}

#[rstest]
#[case::a_model(Folder::Complete, MODEL, Ok(vec![
    (at(MATERIAL_CLASS, PATH), Route::Own),
    (ResourceKey::File(EFFECT_FILE.to_owned()), Route::Loose),
    (at(MONTAGE, PATH), Route::Absent),
]))]
#[case::one_texture(Folder::Complete, MATERIAL_CLASS, Ok(vec![(at(TEXTURE, ALBEDO), Route::Own)]))]
#[case::one_absent(Folder::Absent, MATERIAL_CLASS, Ok(vec![
    (at(TEXTURE, ALBEDO), Route::Own),
    (at(TEXTURE, "obj\\gone_BM"), Route::Absent),
]))]
#[case::one_render_target(Folder::RenderTarget, MATERIAL_CLASS, Ok(vec![
    (at(TEXTURE, ALBEDO), Route::Own),
    (at(TEXTURE, "scr\\Cube_CM"), Route::RunTime),
]))]
#[case::itself_one_level_only(Folder::Cycle, MATERIAL_CLASS, Ok(vec![
    (at(TEXTURE, ALBEDO), Route::Own),
    (at(MATERIAL_CLASS, PATH), Route::Own),
]))]
#[case::an_unreadable_file(Folder::Unreadable, MATERIAL_CLASS, Err(()))]
fn the_one_level_lookup_names_each_reference_with_its_route(
    #[case] folder: Folder,
    #[case] class: u32,
    #[case] expected: Result<Vec<(ResourceKey, Route)>, ()>,
) {
    let made = made(folder);
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let source = MemorySource::new(
        build,
        [(SourceName::Archive("em/em01.arc".to_owned()), made.archived)],
    );
    let shader = made
        .shader
        .write(Layout::Pc)
        .expect("the effect file writes");
    let native = MemorySource::new(build, [(SourceName::Loose(EFFECT_FILE.to_owned()), shader)]);
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(
        &source,
        &source.names().expect("the names list"),
        &cipher,
        build,
    );
    let resolver = Resolver {
        native: Some(&native),
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some("em/em01.arc"),
        }),
        ..Resolver::default()
    };
    let reading = Reading {
        layout: Layout::Pc,
        effect: made.shader.effect(),
        objects: None,
    };
    let found = resolver
        .references(&at(class, PATH), &reading)
        .map(|references| {
            references
                .into_iter()
                .map(|referenced| (referenced.reference.key, route(&referenced.origin)))
                .collect::<Vec<_>>()
        });
    let expected = expected.map(|references| {
        references
            .into_iter()
            .map(|(key, route)| (key, Some(route)))
            .collect::<Vec<_>>()
    });
    assert_eq!(found.map_err(|_| ()), expected);
}
