//! `stage import` over a fake client folder (`stage_client`), through the CLI's `run`: the
//! fake stage exported, its scene edited, imported as a mod, and the mod built with `mod
//! build` and checked with `mod check`. An unedited scene gives every layout back byte for
//! byte and a mod of no file; a moved object changes its record alone; edited scenery and
//! collision meshes build and check by their distance; a move in a stage whose group list sets
//! `mIsParts` builds; a new, deleted or doubled object, a move in a parts layout and a mesh
//! edited in the scene document are each refused by name.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::stage_client;

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::Resource;
use ddon_client::stage_layout::{SetInfo, SetInfos, StageLayout};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use glam::{Mat4, Quat, Vec3};
use rstest::rstest;
use serde_json::{Value, json};
use stage_client::{COLLISION, Collision, PLACES, SCENERY, STAGE, client};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// The layout archive and entry of the fake stage.
const LOT_ARCHIVE: &str = "stage/st0007/lot/st0007_00.arc";

/// The fake client, exported: its folders and the scene's path.
struct Stage {
    root: TempDir,
    rom: PathBuf,
    scene: PathBuf,
}

fn context(rom: &Path) -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.as_os_str().to_owned()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    }
}

/// `args` through `run`: its result and its output lines.
fn run_args(rom: &Path, args: &[&str]) -> (Result<(), Failure>, Vec<String>) {
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let mut output = Vec::new();
    let result = run(argv, &context(rom), &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(str::to_owned)
        .collect();
    (result, lines)
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// The fake stage, exported.
fn exported(collision: Collision) -> Stage {
    exported_with(collision, Groups::None)
}

/// The layout groups of the fake stage, and the layout they place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Groups {
    None,
    /// A `.gpl` of one group whose `mDataCommon` sets `mIsParts` in the file.
    IsPartsSet,
    /// The layout at a parts layout's path, which a parts group places at its run-time offset.
    PartsLayout,
    /// The first place's record at x = 20,000 cm, where a step of an `f32` is coarser than the
    /// import's position tolerance of 0.001 cm.
    FarPlace,
}

/// The first place's x in [`Groups::FarPlace`].
const FAR_X: f32 = 20_000.0;

/// The path of the fake stage's layout as a parts layout.
const PARTS_LAYOUT: &str = "scr\\pd\\pd001\\etc\\pd001_00m00n_s00";

/// A `.gpl` of one group, group 5, whose `mDataCommon` sets `mIsParts`.
fn parts_offset_list() -> Vec<u8> {
    use ddon_client::layout_group::{GroupList, GroupParam, IS_PARTS, LayoutGroupParamList};
    use ddon_client::tbl2::types::{Bool32, List};
    let group = GroupParam {
        data_common: IS_PARTS | 5,
        ids: List(Vec::new()),
        load_lot_flag: Bool32(false),
        data_lot_flag: 0,
        load_layout_flag: Bool32(false),
        quest_no: 0,
        layout_flag_no: 0,
        random_only: Bool32(false),
        stage: Bool32(false),
        load_stage_no: 0,
        area_hit: Bool32(false),
        area_hit_shapes: List(Vec::new()),
        simple_ev: Bool32(false),
        set_max: 0,
        delete_lot_flag: Bool32(false),
        delete_layout_flag: Bool32(false),
        life_areas: List(Vec::new()),
        kill_area_type: 0,
        kill_areas: List(Vec::new()),
    };
    LayoutGroupParamList::V64(GroupList {
        group_list: List(vec![0x8000_0000]),
        groups: vec![group],
    })
    .write(Layout::Pc)
    .expect("the group list writes")
}

/// The fake stage with `groups` in its archive, exported.
fn exported_with(collision: Collision, groups: Groups) -> Stage {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), collision);
    if matches!(groups, Groups::PartsLayout | Groups::FarPlace) {
        let path = rom.join(LOT_ARCHIVE);
        let cipher = Cipher::pc().expect("the PC key");
        let bytes = std::fs::read(&path).expect("the layout archive reads");
        let mut resources = match Archive::read(&bytes, &cipher).expect("it reads") {
            Archive::Resources(resources) => Some(resources),
            Archive::Ids(_) => None,
        }
        .expect("a resource archive");
        let mut layout = resources.entries[0].inflate().expect("it inflates").data;
        let mut path_in = "scr\\st0007\\etc\\st0007_s00";
        if groups == Groups::PartsLayout {
            path_in = PARTS_LAYOUT;
        } else {
            let mut far = set_infos(&path);
            for record in &mut far.records {
                if let (10, Some(om)) = (record.id, record.info.om_mut()) {
                    om.coord.position.0[0] = ddon_client::tbl2::types::F32(FAR_X);
                }
            }
            layout = StageLayout::V117(far)
                .write(Layout::Pc)
                .expect("the layout writes");
        }
        let name = ddon_client::container::EntryName {
            path: path_in,
            type_id: stage_client::class("rLayout"),
            quality: 2,
        };
        resources.entries[0] =
            ddon_client::container::Entry::new(name, &layout).expect("the entry compresses");
        resources.relayout().expect("the archive lays out");
        let written = Archive::Resources(resources)
            .write(&cipher)
            .expect("the archive writes");
        std::fs::write(&path, written).expect("the layout archive writes");
    }
    if groups == Groups::IsPartsSet {
        let path = rom.join("stage/st0007/st0007.arc");
        let cipher = Cipher::pc().expect("the PC key");
        let bytes = std::fs::read(&path).expect("the stage archive reads");
        let mut resources = match Archive::read(&bytes, &cipher).expect("it reads") {
            Archive::Resources(resources) => Some(resources),
            Archive::Ids(_) => None,
        }
        .expect("a resource archive");
        let name = ddon_client::container::EntryName {
            path: "scr\\st0007\\etc\\st0007_p",
            type_id: stage_client::class("rLayoutGroupParamList"),
            quality: 2,
        };
        resources.entries.push(
            ddon_client::container::Entry::new(name, &parts_offset_list())
                .expect("the entry compresses"),
        );
        resources.relayout().expect("the archive lays out");
        let written = Archive::Resources(resources)
            .write(&cipher)
            .expect("the archive writes");
        std::fs::write(&path, written).expect("the stage archive writes");
    }
    let out = root.path().join("export");
    let (result, lines) = run_args(
        &rom,
        &["stage", "export", &STAGE.to_string(), "--out", &shown(&out)],
    );
    assert!(result.is_ok(), "{lines:?}");
    Stage {
        scene: out.join(format!("st{STAGE:04}.gltf")),
        root,
        rom,
    }
}

impl Stage {
    fn scene(&self) -> Value {
        serde_json::from_slice(&std::fs::read(&self.scene).expect("the scene reads"))
            .expect("the scene is JSON")
    }

    fn write_scene(&self, scene: &Value) {
        std::fs::write(&self.scene, serde_json::to_vec(scene).expect("it writes"))
            .expect("the scene writes");
    }

    fn mod_dir(&self) -> PathBuf {
        self.root.path().join("mod")
    }

    /// `stage import` of the scene.
    fn import(&self) -> (Result<(), Failure>, Vec<String>) {
        run_args(
            &self.rom,
            &[
                "stage",
                "import",
                &shown(&self.scene),
                "--client",
                &shown(&self.rom),
                "--client-build",
                "02030004",
                "--out",
                &shown(&self.mod_dir()),
            ],
        )
    }

    /// `mod build` then `mod check` of the imported mod: the built folder and each's lines.
    fn build_and_check(&self) -> (PathBuf, Vec<String>) {
        let built = self.root.path().join("built");
        let (mod_dir, rom) = (shown(&self.mod_dir()), shown(&self.rom));
        let (result, mut lines) = run_args(
            &self.rom,
            &[
                "mod",
                "build",
                &mod_dir,
                "--client",
                &rom,
                "--out",
                &shown(&built),
            ],
        );
        assert!(result.is_ok(), "{lines:?}");
        let (result, checked) = run_args(
            &self.rom,
            &["mod", "check", &mod_dir, &shown(&built), "--client", &rom],
        );
        lines.extend(checked);
        assert!(result.is_ok(), "{lines:?}");
        (built, lines)
    }

    fn manifest_files(&self) -> Vec<Value> {
        let bytes = std::fs::read(self.mod_dir().join("mod.json")).expect("the manifest reads");
        let manifest: Value = serde_json::from_slice(&bytes).expect("the manifest is JSON");
        manifest["files"].as_array().expect("files").clone()
    }
}

/// The records of the layout in the archive at `archive`.
fn records(archive: &Path) -> Vec<SetInfo> {
    set_infos(archive).records
}

/// The layout in the archive at `archive`.
fn set_infos(archive: &Path) -> SetInfos {
    let bytes = std::fs::read(archive).expect("the archive reads");
    let cipher = Cipher::pc().expect("the PC key");
    let resources = match Archive::read(&bytes, &cipher).expect("it reads") {
        Archive::Resources(resources) => Some(resources),
        Archive::Ids(_) => None,
    }
    .expect("a resource archive");
    let entry = resources.entries.first().expect("the layout's entry");
    let content = entry.inflate().expect("it inflates").data;
    match StageLayout::read(&content, Layout::Pc).expect("the layout reads") {
        StageLayout::V117(set_infos) => Some(set_infos),
        StageLayout::V82(_) | StageLayout::Unknown { .. } => None,
    }
    .expect("a version 117 layout")
}

/// A layout edit by hand, as a mod's document.
#[derive(Clone, Copy, Debug)]
enum LayoutEdit {
    /// The first record moved: nothing `mod check` refuses.
    Moved,
    /// The first record's unit set to 4, which has no object parameter record.
    MissingUnit,
    /// A fifth `cSetInfoOm` record added, past the four `mSetInfoNeedNums[3]` reserves.
    PastReservation,
}

#[rstest]
#[case::a_moved_record(LayoutEdit::Moved, None)]
#[case::a_reference_to_a_missing_file(
    LayoutEdit::MissingUnit,
    Some("it names obj\\om\\pmparam.omp #4 (object 4): absent from the records")
)]
#[case::a_record_past_its_reservation(
    LayoutEdit::PastReservation,
    Some("records[5]: 5 cSetInfoOm records, past the 4 mSetInfoNeedNums[3] reserves")
)]
fn mod_check_refuses_a_layout_the_load_would_not_take(
    #[case] edit: LayoutEdit,
    #[case] finding: Option<&str>,
) {
    let stage = exported(Collision::None);
    let mut layout = set_infos(&stage.rom.join(LOT_ARCHIVE));
    let first = layout.records.first_mut().expect("a record");
    let om = first.info.om_mut().expect("an object");
    match edit {
        LayoutEdit::Moved => om.coord.position.0[0].0 += 10.0,
        LayoutEdit::MissingUnit => om.coord.unit_id = 4,
        LayoutEdit::PastReservation => {
            let added = SetInfo {
                id: 15,
                info: first.info.clone(),
            };
            layout.records.push(added);
        }
    }
    let bytes = StageLayout::V117(layout)
        .write(Layout::Pc)
        .expect("the layout writes");
    let class = ddon_client::catalog::by_class(StageLayout::CLASS).expect("a document class");
    let document = ddon_export::document::export(
        class,
        &bytes,
        Layout::Pc,
        ddon_export::document::TextForm::Json,
        "layout.pixels",
    )
    .expect("the layout exports");
    let sidecar: Value = serde_json::from_slice(
        &std::fs::read(stage.scene.with_extension("ddon-stage.json")).expect("the sidecar reads"),
    )
    .expect("the sidecar is JSON");
    let entry = &sidecar["layouts"][0];
    let manifest = json!({
        "client": "02030004",
        "files": [{
            "document": "layout.json",
            "archive": entry["archive"],
            "entry": entry["entry"],
            "base_sha256": entry["base_sha256"],
        }],
    });
    let mod_dir = stage.mod_dir();
    std::fs::create_dir_all(&mod_dir).expect("the folder is made");
    std::fs::write(mod_dir.join("layout.json"), document.document).expect("it writes");
    std::fs::write(mod_dir.join("mod.json"), manifest.to_string()).expect("it writes");
    let built = stage.root.path().join("built");
    let (rom, mod_dir) = (shown(&stage.rom), shown(&mod_dir));
    let (result, lines) = run_args(
        &stage.rom,
        &[
            "mod",
            "build",
            &mod_dir,
            "--client",
            &rom,
            "--out",
            &shown(&built),
        ],
    );
    assert!(result.is_ok(), "{lines:?}");
    let (result, lines) = run_args(
        &stage.rom,
        &["mod", "check", &mod_dir, &shown(&built), "--client", &rom],
    );
    match finding {
        None => assert!(result.is_ok(), "{lines:?}"),
        Some(finding) => {
            assert!(matches!(result, Err(Failure::Findings(1))), "{lines:?}");
            assert!(lines.iter().any(|line| line.contains(finding)), "{lines:?}");
        }
    }
}

/// The index of the node named `name`.
fn node_at(scene: &Value, name: &str) -> usize {
    scene["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .position(|node| node["name"] == name)
        .expect("the node")
}

/// The node of record `place`'s matrix, set to `matrix`.
fn set_matrix(scene: &mut Value, place: usize, matrix: Mat4) {
    let at = node_at(scene, PLACES[place].name);
    scene["nodes"][at]["matrix"] = json!(matrix.to_cols_array());
}

/// The scenery model's meshes read from a buffer of the scene's own, as an editor that writes
/// the whole scene again writes them, with the first position's x moved by `by`.
fn scenery_in_a_buffer_of_its_own(stage: &Stage, scene: &mut Value, by: f32) {
    let stem = SCENERY.rsplit('\\').next().expect("a stem");
    let uri = format!("{}/{stem}.bin", SCENERY.replace('\\', "/"));
    let folder = stage.scene.parent().expect("a folder");
    let mut bytes = std::fs::read(folder.join(&uri)).expect("the buffer reads");
    let buffers = scene["buffers"].as_array().expect("buffers");
    let own = buffers
        .iter()
        .position(|buffer| buffer["uri"] == uri.as_str())
        .expect("the scenery's buffer");
    let new = buffers.len();
    let node = node_at(scene, &format!("{stem}/primitive_0"));
    let mesh = scene["nodes"][node]["mesh"].as_u64().expect("a mesh");
    let accessor = scene["meshes"][usize::try_from(mesh).expect("fits")]["primitives"][0]
        ["attributes"]["POSITION"]
        .as_u64()
        .expect("positions");
    let accessor = &scene["accessors"][usize::try_from(accessor).expect("fits")];
    let view = &scene["bufferViews"]
        [usize::try_from(accessor["bufferView"].as_u64().expect("a view")).expect("fits")];
    let at = usize::try_from(
        view["byteOffset"].as_u64().unwrap_or(0) + accessor["byteOffset"].as_u64().unwrap_or(0),
    )
    .expect("fits");
    let x = f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes")) + by;
    bytes[at..at + 4].copy_from_slice(&x.to_le_bytes());
    std::fs::write(folder.join("scene.bin"), &bytes).expect("the buffer writes");
    scene["buffers"]
        .as_array_mut()
        .expect("buffers")
        .push(json!({ "uri": "scene.bin", "byteLength": bytes.len() }));
    for view in scene["bufferViews"].as_array_mut().expect("views") {
        if view["buffer"].as_u64() == u64::try_from(own).ok() {
            view["buffer"] = json!(new);
        }
    }
    // Blender writes a scene with no `nodes` for each scene it holds nothing of.
    scene["scenes"]
        .as_array_mut()
        .expect("scenes")
        .push(json!({ "name": "empty" }));
}

#[rstest]
#[case::as_exported(false)]
#[case::its_meshes_written_again_unchanged(true)]
fn an_unedited_scene_gives_each_layout_back_byte_for_byte(#[case] written_again: bool) {
    let stage = exported(Collision::None);
    if written_again {
        let mut scene = stage.scene();
        scenery_in_a_buffer_of_its_own(&stage, &mut scene, 0.0);
        stage.write_scene(&scene);
    }
    let (result, lines) = stage.import();
    assert!(result.is_ok(), "{lines:?}");
    assert!(
        lines.contains(&format!(
            "layout\t{LOT_ARCHIVE}\tscr/st0007/etc/st0007_s00.lot\tunchanged byte for byte"
        )),
        "{lines:?}"
    );
    assert_eq!(stage.manifest_files(), Vec::<Value>::new());
}

/// A move of the first place's record: what it does to the place's matrix, and the fields
/// of the record it changes.
#[rstest]
#[case::moved(Mat4::from_translation(Vec3::new(25.0, 0.0, -5.0)), "mPosition", Groups::None)]
#[case::turned(Mat4::from_quat(Quat::from_rotation_y(0.5)), "mAngle", Groups::None)]
#[case::scaled(Mat4::from_scale(Vec3::splat(3.0)), "mScale", Groups::None)]
#[case::moved_where_a_group_sets_is_parts(
    Mat4::from_translation(Vec3::new(25.0, 0.0, -5.0)),
    "mPosition",
    Groups::IsPartsSet
)]
fn a_moved_object_changes_its_record_alone(
    #[case] by: Mat4,
    #[case] field: &str,
    #[case] groups: Groups,
) {
    let stage = exported_with(Collision::None, groups);
    let mut scene = stage.scene();
    let place = &PLACES[0];
    let before = stage_place(place);
    let at = Mat4::from_translation(Vec3::from_array(place.position));
    let matrix = match field {
        "mPosition" => by * before,
        "mAngle" => at * by * at.inverse() * before,
        _ => before * by,
    };
    set_matrix(&mut scene, 0, matrix);
    stage.write_scene(&scene);
    let (result, lines) = stage.import();
    assert!(result.is_ok(), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.ends_with(&format!("moved records 10 ({field})"))),
        "{lines:?}"
    );
    assert_eq!(stage.manifest_files().len(), 1);
    let (built, checked) = stage.build_and_check();
    assert!(
        checked
            .iter()
            .any(|line| line.starts_with("document\t") && line.ends_with("identical")),
        "{checked:?}"
    );
    let original = records(&stage.rom.join(LOT_ARCHIVE));
    let rebuilt = records(&built.join(LOT_ARCHIVE));
    assert_eq!(original.len(), rebuilt.len());
    for (was, now) in original.iter().zip(&rebuilt) {
        if was.id != 10 {
            assert_eq!(was, now, "record {} is unchanged", was.id);
            continue;
        }
        let (was, now) = (
            &was.info.om().expect("an object").coord,
            &now.info.om().expect("an object").coord,
        );
        let changed = [
            (was.position != now.position, "mPosition"),
            (was.angle != now.angle, "mAngle"),
            (was.scale != now.scale, "mScale"),
        ];
        let changed: Vec<&str> = changed
            .iter()
            .filter_map(|(changed, name)| changed.then_some(*name))
            .collect();
        assert_eq!(changed, [field]);
        let mut placed = now.clone();
        placed.name = was.name.clone();
        let now = placement_of(&placed);
        assert!(now.abs_diff_eq(matrix, 1e-3), "{now} against {matrix}");
    }
}

/// A place set within the tolerance of its record's position: the larger of 0.001 cm and four
/// steps of the position's `f32`, as an editor that writes the place through its parent's
/// matrix rounds it.
#[rstest]
#[case::under_the_tolerance(Groups::None, 0.0005)]
#[case::a_step_where_a_step_is_past_the_tolerance(Groups::FarPlace, 0.002)]
fn a_place_within_its_tolerance_leaves_its_layout_unchanged(
    #[case] groups: Groups,
    #[case] by: f32,
) {
    let stage = exported_with(Collision::None, groups);
    let mut scene = stage.scene();
    let at = node_at(&scene, PLACES[0].name);
    let x = scene["nodes"][at]["matrix"][12].as_f64().expect("a matrix");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the scene's matrix holds f32 values"
    )]
    let moved = x as f32 + by;
    scene["nodes"][at]["matrix"][12] = json!(moved);
    stage.write_scene(&scene);
    let (result, lines) = stage.import();
    assert!(result.is_ok(), "{lines:?}");
    assert!(
        lines.contains(&format!(
            "layout\t{LOT_ARCHIVE}\tscr/st0007/etc/st0007_s00.lot\tunchanged byte for byte"
        )),
        "{lines:?}"
    );
}

/// The matrix of a fixture place.
fn stage_place(place: &stage_client::Place) -> Mat4 {
    let [x, y, z] = place.angle;
    Mat4::from_scale_rotation_translation(
        Vec3::from_array(place.scale),
        Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z),
        Vec3::from_array(place.position),
    )
}

/// The matrix of a record's place.
fn placement_of(coord: &ddon_client::stage_layout::set_info::Coord) -> Mat4 {
    stage_place(&stage_client::Place {
        name: "",
        position: coord.position.0.map(|value| value.0),
        angle: coord.angle.0.map(|value| value.0),
        scale: coord.scale.0.map(|value| value.0),
    })
}

#[test]
fn an_edited_scenery_mesh_builds_and_checks_by_its_distance() {
    let stage = exported(Collision::None);
    let folder = stage
        .scene
        .parent()
        .expect("a folder")
        .join(SCENERY.replace('\\', "/"));
    let stem = SCENERY.rsplit('\\').next().expect("a stem");
    let document = folder.join(format!("{stem}.gltf"));
    let gltf = gltf::Gltf::open(&document).expect("the model's document reads");
    let positions = gltf
        .meshes()
        .next()
        .and_then(|mesh| mesh.primitives().next())
        .and_then(|primitive| primitive.get(&gltf::Semantic::Positions))
        .expect("the model's positions");
    let at = positions.view().expect("a view").offset() + positions.offset();
    let bin = folder.join(format!("{stem}.bin"));
    let mut bytes = std::fs::read(&bin).expect("the buffer reads");
    let x = f32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes")) + 2.0;
    bytes[at..at + 4].copy_from_slice(&x.to_le_bytes());
    std::fs::write(&bin, bytes).expect("the buffer writes");
    // Blender writes a scene with no `nodes` for each scene it holds nothing of.
    let mut model: Value =
        serde_json::from_slice(&std::fs::read(&document).expect("the document reads"))
            .expect("the document is JSON");
    model["scenes"]
        .as_array_mut()
        .expect("scenes")
        .push(json!({ "name": "empty" }));
    std::fs::write(&document, serde_json::to_vec(&model).expect("it writes"))
        .expect("the document writes");
    let (result, lines) = stage.import();
    assert!(result.is_ok(), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("model\t") && line.ends_with("edited")),
        "{lines:?}"
    );
    assert_eq!(stage.manifest_files().len(), 1);
    let (_, checked) = stage.build_and_check();
    assert!(
        checked
            .iter()
            .any(|line| line.starts_with("model\t") && line.contains("largest position distance")),
        "{checked:?}"
    );
}

#[test]
fn an_edited_collision_mesh_builds_and_checks_by_its_distance() {
    let stage = exported(Collision::Scroll);
    let stem = COLLISION.rsplit('\\').next().expect("a stem");
    let bin = stage
        .scene
        .parent()
        .expect("a folder")
        .join(COLLISION.replace('\\', "/"))
        .join(format!("{stem}.bin"));
    let mut bytes = std::fs::read(&bin).expect("the buffer reads");
    let x = f32::from_le_bytes(bytes[0..4].try_into().expect("four bytes")) + 50.0;
    bytes[0..4].copy_from_slice(&x.to_le_bytes());
    std::fs::write(&bin, bytes).expect("the buffer writes");
    let (result, lines) = stage.import();
    assert!(result.is_ok(), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("collision\t") && line.ends_with("edited")),
        "{lines:?}"
    );
    assert_eq!(stage.manifest_files().len(), 1);
    let (_, checked) = stage.build_and_check();
    assert!(
        checked
            .iter()
            .any(|line| line.starts_with("collision\t")
                && line.contains("largest position distance")),
        "{checked:?}"
    );
}

/// An edit `stage import` refuses.
#[derive(Clone, Copy, Debug)]
enum Refused {
    /// A node of the objects layer that names no record.
    New,
    /// The first place's node taken out of the objects layer.
    Deleted,
    /// The second place's node naming the first's record.
    Doubled,
    /// The first place moved in a parts layout.
    UnderGroupOffset,
    /// The scenery's first position moved in a buffer of the scene's own.
    MeshInScene,
}

#[rstest]
#[case::a_new_object(Refused::New, "node added: a new object")]
#[case::a_deleted_object(
    Refused::Deleted,
    "record 10 of scr\\st0007\\etc\\st0007_s00: a deleted object"
)]
#[case::a_record_placed_twice(
    Refused::Doubled,
    "record 10 of scr\\st0007\\etc\\st0007_s00: placed by two nodes"
)]
#[case::a_move_under_a_group_offset(
    Refused::UnderGroupOffset,
    "records 10 (mPosition) moved under a group offset the export did not apply: a parts layout"
)]
#[case::a_mesh_edited_in_the_scene(
    Refused::MeshInScene,
    "primitive 0's mesh is edited in the scene document"
)]
fn an_edit_a_mod_cannot_carry_is_refused_by_name(#[case] edit: Refused, #[case] said: &str) {
    let groups = match edit {
        Refused::UnderGroupOffset => Groups::PartsLayout,
        _ => Groups::None,
    };
    let stage = exported_with(Collision::Scroll, groups);
    let mut scene = stage.scene();
    let layer = node_at(&scene, &format!("st{STAGE:04} objects"));
    match edit {
        Refused::New => {
            let nodes = scene["nodes"].as_array_mut().expect("nodes");
            nodes.push(json!({ "name": "added" }));
            let added = nodes.len() - 1;
            scene["nodes"][layer]["children"]
                .as_array_mut()
                .expect("children")
                .push(json!(added));
        }
        Refused::Deleted => {
            let first = node_at(&scene, PLACES[0].name);
            scene["nodes"][layer]["children"]
                .as_array_mut()
                .expect("children")
                .retain(|child| child.as_u64() != Some(u64::try_from(first).expect("fits")));
        }
        Refused::Doubled => {
            let second = node_at(&scene, PLACES[1].name);
            scene["nodes"][second]["extras"]["id"] = json!(10);
        }
        Refused::UnderGroupOffset => {
            let moved = Mat4::from_translation(Vec3::X * 25.0) * stage_place(&PLACES[0]);
            set_matrix(&mut scene, 0, moved);
        }
        Refused::MeshInScene => scenery_in_a_buffer_of_its_own(&stage, &mut scene, 2.0),
    }
    stage.write_scene(&scene);
    let (result, lines) = stage.import();
    assert!(matches!(result, Err(Failure::Findings(_))), "{lines:?}");
    assert!(lines.iter().any(|line| line.contains(said)), "{lines:?}");
    assert!(
        !stage.mod_dir().join("mod.json").exists(),
        "nothing is written"
    );
}
