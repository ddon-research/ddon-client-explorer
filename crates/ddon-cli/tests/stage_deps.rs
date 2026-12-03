//! `stage deps` over a fake client folder: a stage list and its names, a stage archive whose
//! stage info names a scheduler of two scenery models (one absent), a layout archive beside it
//! whose layout places an object with a model, an object with none, an object with no record
//! and a non-player character, and the object parameter table. The tree is checked node for
//! node, and its exit with `--strict` and `--strict-applied`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::stage_layout::set_info::{Coord, Npc, Om};
use ddon_client::stage_layout::{Info, NEED_NUMS, SetInfo, SetInfos, StageLayout};
use ddon_client::stage_list::{self, StageList, Stages};
use ddon_client::tbl2::types::List;
use ddon_client::{Layout, Text};
use ddon_client_fs::{ClientFolder, Node};
use model_fixture::{effect, element, extra, model};
use rstest::rstest;
use std::path::Path;

const MODEL: u32 = 0x58a1_5856;
/// The stage's number in the fake stage list.
const STAGE: u32 = 7;
const SCENERY: &str = "scr\\md01";
const OBJECT_MODEL: &str = "obj\\om\\om000001\\model\\om000001";

fn class(name: &str) -> u32 {
    ddon_client::dti::type_id_of_class(name).expect("a class the DTI table holds")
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

/// A version 81 stage info of stage [`STAGE`] whose `mprModel` names the scheduler `scheduler`
/// and whose other members name nothing, written member by member in the load's order.
fn stage_info(scheduler: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let none = |bytes: &mut Vec<u8>, count: usize| bytes.extend(std::iter::repeat_n(0u8, count));
    bytes.extend(b"sti\0");
    bytes.extend(81u32.to_le_bytes());
    bytes.extend(i32::try_from(STAGE).expect("fits").to_le_bytes());
    bytes.extend(b"rScheduler\0");
    bytes.extend(scheduler.as_bytes());
    bytes.push(0);
    // mprFilter, three pairs of collision meshes, the navigation mesh, way points, occluder,
    // start positions and the two camera lists.
    none(&mut bytes, 1 + 6 + 6);
    // mPos, mAng, mSceLoadFlag, mFlag.
    none(&mut bytes, 12 + 4 + 4 + 4);
    // Four weather files, the light scheduler, the effect provider.
    none(&mut bytes, 6);
    // The effect provider's three indices.
    none(&mut bytes, 12);
    // Four zones, the indoor zones.
    none(&mut bytes, 4 + 2);
    // The two change frames, the sky light group.
    none(&mut bytes, 12);
    // Three unit control zones, the status zone, three sound zones.
    none(&mut bytes, 3 + 1 + 3);
    // mEqLength.
    none(&mut bytes, 16);
    // The sound information, the effect and lantern schedulers.
    none(&mut bytes, 3);
    // mIsCraftStage, the location list.
    none(&mut bytes, 1 + 1);
    // The grass's three values, mPerformanceFlag, mAnotherMapName.
    none(&mut bytes, 12 + 2 + 1);
    bytes
}

/// A PC scheduler whose two units `md01` and `md02` each have an `mpModel` of one key naming
/// the model of their name.
fn scheduler() -> Vec<u8> {
    let names = b"Root\0md01\0mpModel\0md02\0";
    let mut meta = names.to_vec();
    let mut values = Vec::new();
    for path in [SCENERY, "scr\\md02"] {
        let at = u32::try_from(meta.len()).expect("fits");
        meta.extend(MODEL.to_le_bytes());
        meta.extend(path.as_bytes());
        meta.push(0);
        values.extend(at.to_le_bytes());
    }
    // The values at 0 and 4, the meta data at 16.
    let mut data = values;
    data.resize(16, 0);
    data.extend(meta);
    let tracks: [(u8, u32, u32, u32, Option<u32>); 5] = [
        (1, 0, 0, 0, None),
        (2, 0, 5, 0x1ed5_2eb1, None),
        (13, 1, 10, 0, Some(0)),
        (2, 0, 18, 0x1ed5_2eb1, None),
        (13, 3, 10, 0, Some(4)),
    ];
    let start = 0x18 + 0x20 * 5;
    let mut bytes = Vec::new();
    bytes.extend(0x004c_4453_u32.to_le_bytes());
    bytes.extend(22u16.to_le_bytes());
    bytes.extend(5u16.to_le_bytes());
    for word in [0u32, 100, 0, start + 16] {
        bytes.extend(word.to_le_bytes());
    }
    for (track_type, parent, name, prop_index, value) in tracks {
        let keys: u32 = if value.is_some() { 1 } else { 0 };
        let words = [
            u32::from(track_type) | keys << 16,
            parent,
            name,
            prop_index,
            0,
            0,
            0,
            value.map_or(0, |value| start + value),
        ];
        for word in words {
            bytes.extend(word.to_le_bytes());
        }
    }
    bytes.extend(data);
    bytes
}

/// A layout of an object of unit 1 (whose record names a model), of unit 2 (whose record
/// names none), of unit 3 (with no record) and a non-player character.
fn layout() -> Vec<u8> {
    let om = |unit_id: i32| {
        Info::Om(Om {
            coord: Coord {
                unit_id,
                ..Coord::default()
            },
            ..Om::default()
        })
    };
    let records = vec![
        SetInfo {
            id: 10,
            info: om(1),
        },
        SetInfo {
            id: 11,
            info: om(2),
        },
        SetInfo {
            id: 12,
            info: om(3),
        },
        SetInfo {
            id: 13,
            info: Info::Npc(Npc::default()),
        },
    ];
    StageLayout::V117(SetInfos {
        need_nums: [0; NEED_NUMS],
        records,
    })
    .write(Layout::Pc)
    .expect("the layout writes")
}

/// An object parameter table of unit 1, whose model is [`OBJECT_MODEL`], and unit 2, with no
/// model: each record 351 bytes, `mOmID` then `mrModel` first.
fn om_params() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(b"TBL\0");
    bytes.extend(56u16.to_le_bytes());
    bytes.extend(0u16.to_le_bytes());
    bytes.extend(2u32.to_le_bytes());
    for (om_id, model) in [
        (1i32, ResPathId::of(MODEL, OBJECT_MODEL.as_bytes())),
        (2, ResPathId(0)),
    ] {
        let mut record = vec![0u8; 351];
        record[..4].copy_from_slice(&om_id.to_le_bytes());
        record[4..12].copy_from_slice(&model.0.to_le_bytes());
        bytes.extend(record);
    }
    bytes
}

/// The fake client's `rom` folder under `root`.
fn client(root: &Path) -> std::path::PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(rom.join("stage/st0007/lot")).expect("the folders are made");
    std::fs::create_dir_all(rom.join("om")).expect("the folder is made");
    let list = StageList::V34(Stages {
        stages: List(vec![stage_list::Info {
            stage_no: STAGE,
            message_id: 1,
            ..stage_list::Info::default()
        }]),
    })
    .write(Layout::Pc)
    .expect("the stage list writes");
    let names = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("stage_list"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("First"), Text::from("The Test Stage")],
    })
    .write(Layout::Pc)
    .expect("the stage names write");
    let extra = extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    );
    let model = ModelFile::V210(model(&extra, 0))
        .write(Layout::Pc)
        .expect("the model writes");
    // The fixture's texture object holds a constant buffer's body: written as one.
    let mut effect = effect(&extra);
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let shader = Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    let native = root.join("nativePC");
    std::fs::create_dir_all(native.join("usershader")).expect("the folder is made");
    std::fs::write(native.join("usershader/DDOShaderPackage.mfx"), shader).expect("it writes");
    let base = archive(&[
        ("scr\\stage_list", class("rStageList"), list),
        (
            "ui\\00_message\\common\\stage_list",
            class("rGUIMessage"),
            names,
        ),
        ("obj\\om\\pmparam", class("rOmParam"), om_params()),
    ]);
    let stage = archive(&[
        (
            "scr\\st0007\\etc\\st0007",
            class("rStageInfo"),
            stage_info("scr\\sdl\\m00"),
        ),
        ("scr\\sdl\\m00", class("rScheduler"), scheduler()),
        (SCENERY, MODEL, model.clone()),
    ]);
    let lot = archive(&[("scr\\st0007\\etc\\st0007_s00", class("rLayout"), layout())]);
    let om = archive(&[(OBJECT_MODEL, MODEL, model)]);
    std::fs::write(rom.join("base.arc"), base).expect("it writes");
    std::fs::write(rom.join("stage/st0007/st0007.arc"), stage).expect("it writes");
    std::fs::write(rom.join("stage/st0007/lot/st0007_00.arc"), lot).expect("it writes");
    std::fs::write(rom.join("om/om000001.arc"), om).expect("it writes");
    rom
}

/// `stage deps` of the fake stage with `flags`: its result and output lines.
fn deps(flags: &[&str]) -> (Result<(), Failure>, Vec<String>) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path());
    let context = Context {
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "stage".to_owned(),
        "deps".to_owned(),
        STAGE.to_string(),
    ];
    args.extend(flags.iter().map(|flag| (*flag).to_owned()));
    let mut output = Vec::new();
    let result = run(args, &context, &mut output);
    let lines = String::from_utf8(output)
        .expect("UTF-8")
        .lines()
        .map(|line| line.replace(&root.path().display().to_string(), "<root>"))
        .collect();
    (result, lines)
}

/// Each node of the tree `--json` prints: its path of edges, its key and its status.
fn nodes(lines: &[String]) -> Vec<String> {
    let json: String = lines
        .iter()
        .skip(1)
        .take_while(|line| !line.starts_with("missing\t") && !line.starts_with("not-applied\t"))
        .take_while(|line| !line.starts_with("completeness\t"))
        .map(|line| format!("{line}\n"))
        .collect();
    let tree: Node = serde_json::from_str(&json).expect("the tree reads");
    tree.walk()
        .iter()
        .map(|placed| {
            format!(
                "{}\t{}\t{:?}",
                placed.path,
                placed.node.key,
                placed.node.status()
            )
        })
        .collect()
}

#[test]
fn the_tree_holds_each_class_of_stage_dependency() {
    let (result, lines) = deps(&["--json"]);
    assert!(result.is_ok(), "{result:?}: {lines:?}");
    assert_eq!(
        lines.first().map(String::as_str),
        Some("stage\t7\tThe Test Stage\tscr\\st0007\\etc\\st0007.sti")
    );
    let layout = "layout stage/st0007/lot/st0007_00.arc";
    let table = "obj\\om\\pmparam.omp";
    let lot = "scr\\st0007\\etc\\st0007_s00.lot";
    let expected = [
        "\tscr\\st0007\\etc\\st0007.sti\tResolved".to_owned(),
        format!("scheduler model\tscr\\sdl\\m00.sdl\tResolved"),
        format!("scheduler model/unit md01 mpModel\t{SCENERY}.mod\tResolved"),
        format!("scheduler model/unit md01 mpModel/material\t{SCENERY}.mrl\tAbsent"),
        format!(
            "scheduler model/unit md01 mpModel/effect\tusershader/DDOShaderPackage.mfx\tResolved"
        ),
        "scheduler model/unit md02 mpModel\tscr\\md02.mod\tAbsent".to_owned(),
        format!("{layout}\t{lot}\tResolved"),
        format!("{layout}/object 1\t{table} #1\tResolved"),
        format!(
            "{layout}/object 1/model\trModel 0x{:016x}\tResolved",
            ResPathId::of(MODEL, OBJECT_MODEL.as_bytes()).0
        ),
        format!("{layout}/object 1/model/material\t{OBJECT_MODEL}.mrl\tAbsent"),
        format!("{layout}/object 1/model/effect\tusershader/DDOShaderPackage.mfx\tResolved"),
        format!("{layout}/object 2\t{table} #2\tResolved"),
        format!("{layout}/object 3\t{table} #3\tAbsent"),
        format!("{layout}/npc 13\t{lot} #13\tNotApplied"),
    ];
    assert_eq!(nodes(&lines), expected, "{lines:#?}");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("completeness\t9 resolved, 4 missing (0 run-time only), 1 not applied")
    );
}

#[rstest]
#[case::lenient(&[], None)]
#[case::strict(&["--strict"], Some(4))]
#[case::strict_applied(&["--strict-applied"], Some(5))]
fn strict_counts_the_missing_and_strict_applied_the_not_applied(
    #[case] flags: &[&str],
    #[case] expected: Option<usize>,
) {
    let findings = match deps(flags).0 {
        Ok(()) => Ok(None),
        Err(Failure::Findings(count)) => Ok(Some(count)),
        Err(other) => Err(other.to_string()),
    };
    assert_eq!(findings, Ok(expected));
}

#[rstest]
#[case::not_in_the_list("8", "no stage 8 in the stage list")]
fn a_stage_the_list_does_not_hold_is_refused(#[case] number: &str, #[case] why: &str) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path());
    let context = Context {
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let args = ["ddon-client-explorer", "stage", "deps", number].map(str::to_owned);
    let result = run(args.to_vec(), &context, &mut Vec::new());
    assert!(
        matches!(&result, Err(Failure::Refused(message)) if message == why),
        "{result:?}"
    );
}
