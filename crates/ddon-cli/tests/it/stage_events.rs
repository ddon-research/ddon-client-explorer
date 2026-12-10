//! `stage events` over fake client folders: TSV output (header, rows, totals), 0-call stage,
//! `--json` output, and refusals for unknown stages or missing client folders.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::event_list::EventFlag;
use ddon_client::gui_message::{GuiMessage, Package};
use ddon_client::stage_info::StageInfo;
use ddon_client::stage_list::{self, StageList, Stages};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use ddon_client::xfs::{
    AiFsm, Bytes, ObjectType, Property, TypedClass, TypedValues, TypedXfs, XfsFile,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::{Path, PathBuf};

fn class_id(name: &str) -> u32 {
    type_id_of_class(name).expect("known DTI class")
}

fn prop(name: &str, kind: u8, bytes: Bytes) -> Property {
    Property {
        name: name.into(),
        kind,
        attr: 0,
        bytes,
        disable: false,
        offset: 0,
        count: 0,
        setter: 0,
        setcount: 0,
    }
}

fn fsm_objects() -> Vec<ObjectType> {
    let obj = |dti, properties| ObjectType {
        dti,
        init: false,
        reserved: 0,
        properties,
    };
    vec![
        obj(
            0x2e3e_872e,
            vec![
                prop("mOwnerObjectName", 14, Bytes::Pointer),
                prop("mpRootCluster", 2, Bytes::Pointer),
            ],
        ),
        obj(0x1886_8106, vec![prop("mpNodeList", 2, Bytes::Pointer)]),
        obj(
            0x5035_d8fd,
            vec![
                prop("mName", 14, Bytes::Pointer),
                prop("mpSubCluster", 2, Bytes::Pointer),
                prop("mpProcessList", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x609d_b540,
            vec![
                prop("mContainerName", 14, Bytes::Pointer),
                prop("mpParameter", 2, Bytes::Pointer),
            ],
        ),
        obj(
            0x51f3_8e90,
            vec![
                prop("mStageNo", 10, Bytes::Fixed(4)),
                prop("mEventNo", 10, Bytes::Fixed(4)),
                prop("mNpcArray", 1, Bytes::Pointer),
            ],
        ),
        obj(0x6925_f45c, vec![prop("mpArray", 2, Bytes::Pointer)]),
        obj(0x5aab_020f, vec![prop("mNpcId", 6, Bytes::Fixed(4))]),
    ]
}

fn fsm_bytes(owner: &str, entries: &[(&str, &str, i32, i32, &[u32])]) -> Vec<u8> {
    let objects = fsm_objects();

    let mut next_id: u16 = 2;
    let mut alloc = || {
        let id = next_id;
        next_id += 1;
        id
    };

    let mut nodes = Vec::new();
    for &(node_name, container, stage_no, event_no, npcs) in entries {
        let npc_array = if npcs.is_empty() {
            vec![TypedClass::Null { inst: false, id: 0 }]
        } else {
            let items = npcs
                .iter()
                .map(|&npc| TypedClass::Instance {
                    object: 6,
                    id: alloc(),
                    properties: vec![TypedValues::Unsigned(vec![u64::from(npc)])],
                })
                .collect();
            vec![TypedClass::Instance {
                object: 5,
                id: alloc(),
                properties: vec![TypedValues::Classes(items)],
            }]
        };
        let param = TypedClass::Instance {
            object: 4,
            id: alloc(),
            properties: vec![
                TypedValues::Signed(vec![i64::from(stage_no)]),
                TypedValues::Signed(vec![i64::from(event_no)]),
                TypedValues::Classes(npc_array),
            ],
        };
        let proc = TypedClass::Instance {
            object: 3,
            id: alloc(),
            properties: vec![
                TypedValues::Strings(vec![Text::from(container)]),
                TypedValues::Classes(vec![param]),
            ],
        };
        nodes.push(TypedClass::Instance {
            object: 2,
            id: alloc(),
            properties: vec![
                TypedValues::Strings(vec![Text::from(node_name)]),
                TypedValues::Classes(vec![]),
                TypedValues::Classes(vec![proc]),
            ],
        });
    }

    let root_cluster = TypedClass::Instance {
        object: 1,
        id: 1,
        properties: vec![TypedValues::Classes(nodes)],
    };
    let typed = TypedXfs {
        minor_version: 2,
        max_object_id: u32::from(next_id),
        reserved: 0,
        objects,
        root: TypedClass::Instance {
            object: 0,
            id: 0,
            properties: vec![
                TypedValues::Strings(vec![Text::from(owner)]),
                TypedValues::Classes(vec![root_cluster]),
            ],
        },
    };
    AiFsm(XfsFile::V15(typed.graph().expect("valid graph")))
        .write(Layout::Pc)
        .expect("writes AiFsm")
}

fn archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut arc = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        arc.entries
            .push(Entry::new(name, data).expect("compresses"));
    }
    arc.relayout().expect("relayouts");
    Archive::Resources(arc)
        .write(&Cipher::pc().expect("PC cipher"))
        .expect("writes archive")
}

fn stage_info_bytes(stage_no: i32) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(b"sti\0");
    bytes.extend(81u32.to_le_bytes());
    bytes.extend(stage_no.to_le_bytes());
    bytes.resize(bytes.len() + 117, 0);
    bytes
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("creates dir");
    }
    std::fs::write(path, bytes).expect("writes file");
}

fn build_fake_client(root: &Path) -> PathBuf {
    let rom = root.join("nativePC").join("rom");
    let stage_list = StageList::V34(Stages {
        stages: List(vec![
            stage_list::Info {
                stage_no: 7,
                message_id: 0,
                ..stage_list::Info::default()
            },
            stage_list::Info {
                stage_no: 8,
                message_id: 1,
                ..stage_list::Info::default()
            },
        ]),
    })
    .write(Layout::Pc)
    .expect("writes stage_list");
    let stage_names = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("stage_list"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Test Stage Seven"), Text::from("Empty Stage")],
    })
    .write(Layout::Pc)
    .expect("writes stage_names");
    let evp = EventParam::V18(Tbl2Body {
        head: (),
        records: vec![CEventParam {
            type_: 2,
            stage: 7,
            ev_no: 10,
            flag: EventFlag::Light1.bit() | EventFlag::OnStgBgm.bit(),
            fname: Text::from("event\\st0007\\ev010"),
            quest_id: 0,
            light_ctrl: 0,
            start_fade_type: 0,
            end_fade_type: 0,
            sub_mixer_before: -1,
            sub_mixer_after: -1,
            om_aqc_scale: F32(1.0),
            om_list: List(Vec::new()),
        }],
    })
    .write(Layout::Pc)
    .expect("writes event_list");

    let base = archive(&[
        ("scr\\stage_list", class_id(StageList::CLASS), stage_list),
        ("base\\event\\event_list", class_id(EventParam::CLASS), evp),
    ]);
    let gui = archive(&[(
        "ui\\00_message\\common\\stage_list",
        class_id(GuiMessage::CLASS),
        stage_names,
    )]);
    let fsm = fsm_bytes(
        "st0007",
        &[
            ("StartEvent", "CallFsmEvent", 7, 10, &[101, 202]),
            ("SdlEvent", "CallSchedulerEvent", 7, 20, &[]),
            ("UnsetEvent", "CallFsmEvent", -1, -1, &[]),
        ],
    );
    let st7 = archive(&[
        (
            "scr\\st0007\\etc\\st0007",
            class_id(StageInfo::CLASS),
            stage_info_bytes(7),
        ),
        ("scr\\st0007\\fsm\\main", class_id(AiFsm::CLASS), fsm),
    ]);
    let st8 = archive(&[(
        "scr\\st0008\\etc\\st0008",
        class_id(StageInfo::CLASS),
        stage_info_bytes(8),
    )]);
    let ev_arc = archive(&[]);

    write_file(&rom.join("base.arc"), &base);
    write_file(&rom.join("ui/gui_cmn.arc"), &gui);
    write_file(&rom.join("stage/st0007/st0007.arc"), &st7);
    write_file(&rom.join("stage/st0008/st0008.arc"), &st8);
    write_file(&rom.join("event/st0007/st0007ev010.arc"), &ev_arc);
    rom
}

fn context_for(rom: Option<PathBuf>) -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: match rom {
            Some(path) => ClientFolder::resolve(Some(path.into_os_string()), Path::is_dir),
            None => ClientFolder::Unavailable(Unavailable::NotNamed),
        },
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    }
}

fn run_events(args: &[&str], context: &Context) -> (Result<(), Failure>, String) {
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer")
        .chain(["stage", "events"])
        .chain(args.iter().copied());
    let result = run(argv, context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

#[test]
fn stage_events_tsv_lists_stage_calls_and_totals() {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = build_fake_client(root.path());
    let rom_arg = rom.to_str().expect("UTF-8 path").to_owned();
    let (result, out) = run_events(&["7", "--client", &rom_arg], &context_for(None));
    assert!(result.is_ok(), "{result:?}: {out}");
    let expected = "\
stage\t7\tTest Stage Seven\tstage/st0007/st0007.arc
fsm\tnode\taction\tevent\tstage_no\tevent_no\tid\ttype\tflags\tarchive\tnpcs
scr\\st0007\\fsm\\main\tSdlEvent\tCallSchedulerEvent\tst0007ev020\t7\t20\t-\t-\t-\tno archive\t-
scr\\st0007\\fsm\\main\tStartEvent\tCallFsmEvent\tst0007ev010\t7\t10\t0\tTYPE_FSM\tFLAG_LIGHT1|FLAG_ON_STG_BGM\tevent/st0007/st0007ev010.arc\t101,202
scr\\st0007\\fsm\\main\tUnsetEvent\tCallFsmEvent\t-\t-1\t-1\t-\t-\t-\tno archive\t-
total\tfsms\t1
total\tcalls\t3
total\tregistered\t1
total\tarchive\t1
";
    assert_eq!(out, expected);
}

#[test]
fn stage_events_zero_call_stage_prints_empty_tsv_table() {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = build_fake_client(root.path());
    let (result, out) = run_events(&["8"], &context_for(Some(rom)));
    assert!(result.is_ok(), "{result:?}: {out}");
    let expected = "\
stage\t8\tEmpty Stage\tstage/st0008/st0008.arc
fsm\tnode\taction\tevent\tstage_no\tevent_no\tid\ttype\tflags\tarchive\tnpcs
total\tfsms\t0
total\tcalls\t0
total\tregistered\t0
total\tarchive\t0
";
    assert_eq!(out, expected);
}

#[test]
fn stage_events_json_serializes_stage_events_payload() {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = build_fake_client(root.path());
    let (result, out) = run_events(&["7", "--json"], &context_for(Some(rom)));
    assert!(result.is_ok(), "{result:?}: {out}");
    let json: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(json["number"], 7);
    assert_eq!(json["name"], "Test Stage Seven");
    assert_eq!(json["fsm_count"], 1);
    assert_eq!(json["calls"].as_array().map(Vec::len), Some(3));
    assert_eq!(json["calls"][1]["event_name"], "st0007ev010");
    assert_eq!(json["calls"][1]["registered"]["kind"], "TYPE_FSM");
    assert_eq!(
        json["calls"][1]["registered"]["flags"],
        "FLAG_LIGHT1|FLAG_ON_STG_BGM"
    );
    assert_eq!(json["calls"][1]["archive"], "event/st0007/st0007ev010.arc");
    assert_eq!(json["calls"][1]["npc_ids"], serde_json::json!([101, 202]));
    assert!(json["calls"][2]["event_name"].is_null());
}

#[rstest]
#[case::unknown_stage(true, "999", "no stage info of stage 999")]
#[case::missing_client_folder(false, "7", "no client folder")]
fn stage_events_refuses_invalid_stage_or_missing_client(
    #[case] has_client: bool,
    #[case] number: &str,
    #[case] expected_msg: &str,
) {
    let root = tempfile::tempdir().expect("tempdir");
    let rom = has_client.then(|| build_fake_client(root.path()));
    let (result, out) = run_events(&[number], &context_for(rom));
    assert!(
        matches!(&result, Err(Failure::Refused(msg)) if msg.contains(expected_msg)),
        "{result:?}"
    );
    assert_eq!(out, "");
}
