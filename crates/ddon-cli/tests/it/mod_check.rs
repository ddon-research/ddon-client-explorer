//! `mod build` from the edited file itself and `mod check`, through the CLI's `run`, over a
//! client folder of one archive written in a temporary folder of each test's own: a document,
//! a glTF model, a glTF motion, a glTF camera and a PNG each build into the archive and check
//! against it, an
//! importer's refusal comes through by name, and a built archive that is not the mod's edit,
//! or not the client's elsewhere, fails the check naming the entry.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::camera_lists;
use ddon_client_test::fixture::model as model_fixture;
use ddon_client_test::fixture::motion_gltf;
use ddon_client_test::fixture::motion_lists;

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::catalog::ResourceId;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_export::document::{self, TextForm};
use ddon_export::model::{self, Container, Source, TextureLookup};
use ddon_export::motion::RootChoice;
use ddon_export::texture::Coverage;
use glam::Quat;
use gltf::json::animation::Property;
use model_fixture::{effect, extra};
use motion_lists::{MotionSpec, On, bobbing, lmt, turning};
use rstest::rstest;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::TempDir;

const ADJUST_PARAM: u32 = 0x4046_f1e1;
const MODEL: u32 = 0x58a1_5856;
const MOTION_LIST: u32 = 0x7682_0d81;
const TEXTURE: u32 = 0x241f_5deb;
const CAMERA_LIST: u32 = 0x39c5_2040;
/// The archive, under the client folder.
const ARCHIVE: &str = "obj/pack.arc";
/// The entries, as `extract` names their files.
const TABLE: &str = "param/adjust.ajp";
const TRIANGLE: &str = "model/tri.mod";
const LIST: &str = "motion/x.lmt";
const PICTURE: &str = "tex/t.tex";
const CUTS: &str = "camera/camera.lcm";

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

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
    path.to_str().expect("a UTF-8 temporary path")
}

fn table(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("the table writes")
}

/// A model of one triangle, as its file.
fn triangle() -> Vec<u8> {
    ModelFile::V210(model_fixture::model(&extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("the model writes")
}

/// A list of one motion: the hip turning and bobbing, with `info`.
fn list(info: u32) -> Vec<u8> {
    let spec = MotionSpec {
        frame_num: 5,
        info,
        tracks: vec![turning(), bobbing()],
    };
    lmt(&[spec], &[Some(0)])
}

/// A 4×4 `B8G8R8A8` texture of one level.
fn picture() -> Texture {
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 40,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![[10, 20, 30, 255].repeat(16)],
    })
}

/// The client's native folder: its `rom` folder with `obj/pack.arc` (the table, the triangle,
/// the list with `info`, the picture and the cuts), and the effect file the triangle's layout
/// is in.
struct Client {
    root: TempDir,
    info: u32,
}

impl Client {
    fn new(info: u32) -> Self {
        let root = tempfile::tempdir().expect("a temporary folder");
        let picture = picture().write(Layout::Pc).expect("the texture writes");
        let mut archive = ResourceArchive::new(Ciphering::Blowfish);
        for (path, type_id, data) in [
            ("param\\adjust", ADJUST_PARAM, table(1.5)),
            ("model\\tri", MODEL, triangle()),
            ("motion\\x", MOTION_LIST, list(info)),
            ("tex\\t", TEXTURE, picture),
            ("camera\\camera", CAMERA_LIST, camera_lists::two_cuts()),
        ] {
            let name = EntryName {
                path,
                type_id,
                quality: 2,
            };
            archive
                .entries
                .push(Entry::new(name, &data).expect("a short path"));
        }
        archive.relayout().expect("it fits");
        let bytes = Archive::Resources(archive)
            .write(&cipher())
            .expect("it writes");
        let native = root.path().join("nativePC");
        std::fs::create_dir_all(native.join("rom/obj")).expect("a folder");
        std::fs::write(native.join("rom").join(ARCHIVE), bytes).expect("a file");
        // The fixture's texture object holds a constant buffer's body: written as one.
        let mut effect = effect(&extra(vec![], &[]));
        if let Some(Some(object)) = effect.objects.get_mut(2) {
            object.kind = ddon_client::shader::CBUFFER;
        }
        let shader = Shader::V33(effect)
            .write(Layout::Pc)
            .expect("the effect file writes");
        std::fs::create_dir_all(native.join("usershader")).expect("a folder");
        std::fs::write(native.join("usershader/DDOShaderPackage.mfx"), shader).expect("a file");
        Self { root, info }
    }

    fn rom(&self) -> std::path::PathBuf {
        self.root.path().join("nativePC/rom")
    }

    /// The effect file, in the client's native folder.
    fn effect(&self) -> std::path::PathBuf {
        self.root
            .path()
            .join("nativePC/usershader/DDOShaderPackage.mfx")
    }
}

/// The edited file a mod holds.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// The table's document, its value changed.
    Document,
    /// The triangle's glTF document with its sidecar beside it, a vertex moved.
    Model,
    /// The list's glTF document, the hip turned at every key, its sidecar named in the
    /// manifest.
    Motion,
    /// The picture's PNG, a texel repainted.
    Png,
    /// The cuts' glTF document with its sidecar beside it, the first cut's eye moved at every
    /// frame.
    Camera,
}

/// The triangle's glTF document (a `.glb`), its first vertex moved by `by` along x, and its
/// sidecar.
fn triangle_document(by: f32) -> (Vec<u8>, Vec<u8>) {
    let fixture = extra(vec![], &[]);
    let (model, effect) = (model_fixture::model(&fixture, 0), effect(&fixture));
    let no_texture = |path: &str| {
        TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(format!(
            "no {path}.tex"
        ))))
    };
    let source = Source {
        model: &model,
        layout: Layout::Pc,
        effect: &effect,
        materials: None,
        texture: &no_texture,
    };
    let exported = model::export(&source, Container::Glb, "tri").expect("the model exports");
    let gltf = gltf::Gltf::from_slice(&exported.document).expect("the document reads");
    let positions = gltf
        .meshes()
        .next()
        .and_then(|mesh| mesh.primitives().next())
        .and_then(|primitive| primitive.get(&gltf::Semantic::Positions))
        .expect("the triangle's positions");
    let at = positions.view().expect("a view").offset() + positions.offset();
    let mut parts = gltf::binary::Glb::from_slice(&exported.document).expect("a GLB file");
    let bin = parts.bin.as_mut().expect("a binary chunk").to_mut();
    let x = f32::from_le_bytes(bin[at..at + 4].try_into().expect("four bytes")) + by;
    bin[at..at + 4].copy_from_slice(&x.to_le_bytes());
    let sidecar = serde_json::to_vec(&exported.sidecar).expect("the sidecar writes");
    (parts.to_vec().expect("the GLB writes"), sidecar)
}

/// The list's glTF document, the hip turned by `degrees` about x at every key, and its sidecar.
fn list_document(info: u32, degrees: f32) -> (Vec<u8>, Vec<u8>) {
    let original = list(info);
    let exported = motion_lists::exported(&[("x", &original)], On::Leg, RootChoice::InPlace)
        .expect("the list exports");
    let hip = motion_gltf::node_numbered(&exported.document, 0);
    let turn = Quat::from_rotation_x(degrees.to_radians());
    let document = motion_gltf::edit_channel(
        &exported.document,
        "x_000",
        hip,
        Property::Rotation,
        |_, q| {
            let turned = Quat::from_slice(q) * turn;
            q.copy_from_slice(&turned.to_array());
        },
    );
    let sidecar = serde_json::to_vec(&exported.sidecar).expect("the sidecar writes");
    (document, sidecar)
}

/// The cuts' glTF document, the first cut's eye moved by `by` along x at every frame, and its
/// sidecar.
fn cuts_document(by: f32) -> (Vec<u8>, Vec<u8>) {
    let exported = camera_lists::exported(&camera_lists::two_cuts());
    let node = exported.sidecar.lists[0].cuts[0].camera_node;
    let document = motion_gltf::edit_channel(
        &exported.document,
        "camera_000",
        node,
        Property::Translation,
        |_, values| values[0] += by,
    );
    let sidecar = serde_json::to_vec(&exported.sidecar).expect("the sidecar writes");
    (document, sidecar)
}

/// The picture's PNG, its first texel's channels `texel`.
fn picture_png(texel: [u8; 4]) -> Vec<u8> {
    let pngs = ddon_export::texture::to_png(&picture(), Layout::Pc, 0, Coverage::Colour)
        .expect("the texture converts");
    let mut image = image::load_from_memory(&pngs[0]).expect("a PNG").to_rgba8();
    image.put_pixel(0, 0, image::Rgba(texel));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("the PNG encodes");
    bytes.into_inner()
}

/// A mod's folder holding the edited file of `kind`, edited by `amount` in its own unit, and
/// its manifest.
fn write_mod(folder: &Path, client: &Client, kind: Kind, amount: f32) {
    let write = |name: &str, bytes: &[u8]| {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        std::fs::write(path, bytes).expect("a file");
    };
    let file = |document: &str, entry: &str, base: &[u8]| {
        json!({
            "document": document,
            "archive": ARCHIVE,
            "entry": entry,
            "base_sha256": base16ct::lower::encode_string(&Sha256::digest(base)),
        })
    };
    let file = match kind {
        Kind::Document => {
            let exported = document::export(
                &ResourceId::AdjustParam.info(),
                &table(amount),
                Layout::Pc,
                TextForm::Json,
                "p",
            )
            .expect("the table exports");
            write("adjust.ajp.json", &exported.document);
            file("adjust.ajp.json", TABLE, &table(1.5))
        }
        Kind::Model => {
            let (document, sidecar) = triangle_document(amount);
            write("tri.glb", &document);
            write("tri.ddon.json", &sidecar);
            file("tri.glb", TRIANGLE, &triangle())
        }
        Kind::Motion => {
            let (document, sidecar) = list_document(client.info, amount);
            write("x.glb", &document);
            write("sidecars/x.json", &sidecar);
            let mut file = file("x.glb", LIST, &list(client.info));
            file["sidecar"] = json!("sidecars/x.json");
            file
        }
        Kind::Png => {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a test's level between 0 and 255"
            )]
            let level = amount as u8;
            write("t.png", &picture_png([level, 20, 30, 255]));
            let base = picture().write(Layout::Pc).expect("the texture writes");
            file("t.png", PICTURE, &base)
        }
        Kind::Camera => {
            let (document, sidecar) = cuts_document(amount);
            write("camera.glb", &document);
            write("camera.glb.ddon-camera.json", &sidecar);
            file("camera.glb", CUTS, &camera_lists::two_cuts())
        }
    };
    let manifest = json!({ "client": "02030004", "files": [file] });
    write(
        "mod.json",
        serde_json::to_string_pretty(&manifest)
            .expect("JSON")
            .as_bytes(),
    );
}

fn build(folder: &Path, client: &Client, out: &Path) -> (Result<(), Failure>, String) {
    run_args(&[
        "mod",
        "build",
        text(folder),
        "--client",
        text(&client.rom()),
        "--out",
        text(out),
    ])
}

fn check(folder: &Path, client: &Client, built: &Path) -> (Result<(), Failure>, String) {
    run_args(&[
        "mod",
        "check",
        text(folder),
        text(built),
        "--client",
        text(&client.rom()),
        "--effect",
        text(&client.effect()),
    ])
}

/// The entries of the archive at `path` by their path, inflated.
fn entries(path: &Path) -> Vec<(String, Vec<u8>)> {
    let bytes = std::fs::read(path).expect("the archive is written");
    let Ok(Archive::Resources(archive)) = Archive::read(&bytes, &cipher()) else {
        return Vec::new();
    };
    archive
        .entries
        .iter()
        .map(|entry| {
            let content = entry.inflate().expect("it inflates").data;
            (entry.info().path_text().replace('\\', "/"), content)
        })
        .collect()
}

#[rstest]
#[case::a_document(
    Kind::Document,
    2.5,
    "param/adjust",
    "document\tobj/pack.arc\tparam/adjust.ajp\tidentical"
)]
#[case::a_gltf_model(
    Kind::Model,
    0.25,
    "model/tri",
    "model\tobj/pack.arc\tmodel/tri.mod\tprimitives 1\tvertices 3\tlargest position distance 0.0000 cm\ttolerance 0.01 cm"
)]
#[case::a_gltf_motion(
    Kind::Motion,
    10.0,
    "motion/x",
    "motion\tobj/pack.arc\tmotion/x.lmt\tanimations 1\tchannels "
)]
#[case::a_png(
    Kind::Png,
    200.0,
    "tex/t",
    "texture\tobj/pack.arc\ttex/t.tex\ttexels 16\tdiffering "
)]
#[case::a_gltf_camera(
    Kind::Camera,
    5.0,
    "camera/camera",
    "camera\tobj/pack.arc\tcamera/camera.lcm\tanimations 2\tchannels 4\tlargest translation 0.00"
)]
fn an_edited_file_builds_into_its_entry_and_checks_against_it(
    #[case] kind: Kind,
    #[case] amount: f32,
    #[case] entry: &str,
    #[case] line: &str,
) {
    let client = Client::new(0);
    let folder = tempfile::tempdir().expect("a temporary folder");
    write_mod(folder.path(), &client, kind, amount);
    let out = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = build(folder.path(), &client, out.path());
    assert!(result.is_ok(), "{result:?}: {output}");
    assert!(output.ends_with("built\t1 archives\t1 files\n"), "{output}");
    let before = entries(&client.rom().join(ARCHIVE));
    let after = entries(&out.path().join(ARCHIVE));
    for ((name, was), (_, now)) in before.iter().zip(&after) {
        assert_eq!(was != now, name == entry, "{name}");
    }
    let (result, output) = check(folder.path(), &client, out.path());
    assert!(result.is_ok(), "{result:?}: {output}");
    let lines: Vec<&str> = output.lines().collect();
    assert!(lines[0].starts_with(line), "{output}");
    assert_eq!(
        lines[1..],
        [
            "read-back\tobj/pack.arc\t5 of 5 entries",
            "unchanged\tobj/pack.arc\t4 of 4 entries byte for byte",
            "checked\t1 archives\t1 files",
        ]
    );
}

/// What happens to a built archive or its mod before the check.
#[derive(Clone, Copy, Debug)]
enum Spoil {
    /// The mod's edited file is edited again, by this much in its own unit.
    EditedAgain(f32),
    /// The table, which the mod does not name, is replaced in the built archive.
    AnotherEntry,
    /// The built archive is the client's own.
    NeverBuilt,
    /// The model's sidecar is gone from the mod's folder.
    SidecarGone,
}

#[rstest]
#[case::a_vertex_past_the_tolerance(
    Kind::Model,
    Spoil::EditedAgain(0.75),
    1,
    "model/tri.mod in obj/pack.arc: a vertex lies 0.5000 cm from the edited document's, past the 0.01 cm of --position-tolerance"
)]
#[case::a_rotation_past_the_tolerance(
    Kind::Motion,
    Spoil::EditedAgain(20.0),
    1,
    "motion/x.lmt in obj/pack.arc: a rotation lies "
)]
#[case::a_texel_past_the_tolerance(
    Kind::Png,
    Spoil::EditedAgain(100.0),
    1,
    "tex/t.tex in obj/pack.arc: a texel's channel lies "
)]
#[case::an_eye_past_the_tolerance(
    Kind::Camera,
    Spoil::EditedAgain(7.0),
    1,
    "camera/camera.lcm in obj/pack.arc: a translation lies 2.00"
)]
#[case::a_document_the_entry_is_not(
    Kind::Document,
    Spoil::EditedAgain(3.5),
    1,
    "param/adjust.ajp in obj/pack.arc: the built entry is not the file the document writes"
)]
#[case::an_unchanged_entry_that_differs(
    Kind::Model,
    Spoil::AnotherEntry,
    1,
    "param/adjust.ajp: it is not the client's entry, and the mod does not name it"
)]
#[case::an_edit_that_was_never_built(
    Kind::Model,
    Spoil::NeverBuilt,
    1,
    "model/tri.mod in obj/pack.arc: a vertex lies 0.2500 cm"
)]
#[case::a_named_entry_that_cannot_be_compared(
    Kind::Model,
    Spoil::SidecarGone,
    1,
    "tri.ddon.json: "
)]
fn a_built_archive_that_is_not_the_mod_s_fails_the_check_naming_the_entry(
    #[case] kind: Kind,
    #[case] spoil: Spoil,
    #[case] findings: usize,
    #[case] finding: &str,
) {
    let client = Client::new(0);
    let folder = tempfile::tempdir().expect("a temporary folder");
    let first = match kind {
        Kind::Document => 2.5,
        Kind::Model => 0.25,
        Kind::Motion => 10.0,
        Kind::Png => 200.0,
        Kind::Camera => 5.0,
    };
    write_mod(folder.path(), &client, kind, first);
    let out = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = build(folder.path(), &client, out.path());
    assert!(result.is_ok(), "{result:?}: {output}");
    let built = out.path().join(ARCHIVE);
    match spoil {
        Spoil::EditedAgain(amount) => write_mod(folder.path(), &client, kind, amount),
        Spoil::AnotherEntry => {
            let other = folder.path().join("other.ajp");
            std::fs::write(&other, table(9.0)).expect("a file");
            let (result, output) = run_args(&[
                "replace",
                text(&built),
                "param\\adjust.ajp",
                text(&other),
                "--out",
                text(&built),
            ]);
            assert!(result.is_ok(), "{result:?}: {output}");
        }
        Spoil::NeverBuilt => {
            std::fs::copy(client.rom().join(ARCHIVE), &built).expect("a copy");
        }
        Spoil::SidecarGone => {
            std::fs::remove_file(folder.path().join("tri.ddon.json")).expect("the sidecar");
        }
    }
    let (result, output) = check(folder.path(), &client, out.path());
    assert!(
        matches!(result, Err(Failure::Findings(found)) if found == findings),
        "{result:?}: {output}"
    );
    let found: Vec<&str> = output
        .lines()
        .filter(|line| line.starts_with("finding\t"))
        .collect();
    assert!(
        found
            .iter()
            .any(|line| line.replace('\\', "/").contains(finding)),
        "{output}"
    );
}

/// What a mod's folder holds that a build refuses.
#[derive(Clone, Copy, Debug)]
enum Refusal {
    /// An edit of a motion whose records another shares.
    SharedMotion,
    /// The model's document without its sidecar.
    NoSidecar,
    /// The model's document for the table's entry.
    GltfForATable,
    /// A PNG of another size than the texture.
    PngOfAnotherSize,
    /// The model's document with the motion's sidecar named for it.
    SidecarOfAnotherKind,
}

#[rstest]
#[case::a_track_the_motion_import_does_not_apply(
    Refusal::SharedMotion,
    "x_000 track 0 not-applied: "
)]
#[case::a_model_document_without_its_sidecar(Refusal::NoSidecar, "tri.ddon.json: ")]
#[case::a_gltf_document_for_a_table(
    Refusal::GltfForATable,
    "param/adjust.ajp in obj/pack.arc: the entry is rAdjustParam: a glTF document builds an rModel, an rMotionList, an rCameraList, an rCollision or an rObjCollision"
)]
#[case::a_png_of_another_size(
    Refusal::PngOfAnotherSize,
    "layer 0's PNG is 8×4, not the texture's 4×4"
)]
#[case::a_motion_sidecar_for_a_model(Refusal::SidecarOfAnotherKind, "x.json: ")]
fn mod_build_carries_an_importer_s_refusal_through_by_name(
    #[case] refusal: Refusal,
    #[case] finding: &str,
) {
    let shared = 1 << 24;
    let client = Client::new(if matches!(refusal, Refusal::SharedMotion) {
        shared
    } else {
        0
    });
    let folder = tempfile::tempdir().expect("a temporary folder");
    let manifest_path = folder.path().join("mod.json");
    let edit_manifest = |edit: &dyn Fn(&mut Value)| {
        let text = std::fs::read(&manifest_path).expect("the manifest");
        let mut manifest: Value = serde_json::from_slice(&text).expect("JSON");
        edit(&mut manifest["files"][0]);
        std::fs::write(&manifest_path, manifest.to_string()).expect("a file");
    };
    match refusal {
        Refusal::SharedMotion => write_mod(folder.path(), &client, Kind::Motion, 10.0),
        Refusal::NoSidecar => {
            write_mod(folder.path(), &client, Kind::Model, 0.25);
            std::fs::rename(
                folder.path().join("tri.ddon.json"),
                folder.path().join("elsewhere.json"),
            )
            .expect("a rename");
        }
        Refusal::GltfForATable => {
            write_mod(folder.path(), &client, Kind::Model, 0.25);
            edit_manifest(&|file| file["entry"] = json!(TABLE));
        }
        Refusal::PngOfAnotherSize => {
            write_mod(folder.path(), &client, Kind::Png, 200.0);
            let image = image::RgbaImage::from_pixel(8, 4, image::Rgba([1, 2, 3, 255]));
            image.save(folder.path().join("t.png")).expect("a PNG");
        }
        Refusal::SidecarOfAnotherKind => {
            write_mod(folder.path(), &client, Kind::Motion, 10.0);
            let (document, _) = triangle_document(0.25);
            std::fs::write(folder.path().join("tri.glb"), document).expect("a file");
            edit_manifest(&|file| {
                file["document"] = json!("tri.glb");
                file["entry"] = json!(TRIANGLE);
                file["base_sha256"] =
                    json!(base16ct::lower::encode_string(&Sha256::digest(triangle())));
            });
        }
    }
    let out = tempfile::tempdir().expect("a temporary folder");
    let (result, output) = build(folder.path(), &client, out.path());
    assert!(
        matches!(result, Err(Failure::Findings(1))),
        "{result:?}: {output}"
    );
    assert!(output.replace('\\', "/").contains(finding), "{output}");
    assert!(!out.path().join(ARCHIVE).exists());
}
