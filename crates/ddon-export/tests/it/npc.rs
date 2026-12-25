//! In-memory unit tests for [`ddon_export::npc`]: `looks`, `inspect`, and `export`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, tag_id,
};
use ddon_client::character_edit::{CharacterEdit, EditParam, EditValue, EditValues, VALUE_NAMES};
use ddon_client::container::Cipher;
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy as enemy_schema;
use ddon_client::item_list::{
    ITEM_CATEGORY_EQUIP, ItemList, ItemParam, ItemParamV47, Items, ItemsV47, ProtectorParam,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::npc_edit::{NpcEdit, NpcEditData};
use ddon_client::npc_ledger_list::{Item, Ledger, NpcLedgerList};
use ddon_client::parts_info::{EquipPartsInfo, PartList, PartsTable, PlPartsInfo};
use ddon_client::tbl2::types::Bool;
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::tbl2::{
    CCharacterEditModelPalette, CCharacterEditMuscle, CFacialEditJointPreset, CWeaponOffset,
    CWeaponResTable, CharacterEditModelPalette, CharacterEditMuscle, FacialEditJointPreset,
    Tbl2Body, WeaponOffset, WeaponResTable,
};
use ddon_client::{Layout, Text};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{Extra, effect, element, extra, model};
use ddon_export::npc::{
    NpcBacking, Source, available_looks, backing, export, inspect, looks, motions_for_npc,
};
use gltf::Gltf;
use rstest::rstest;

const NPC: u32 = 5;
const ENEMY_NPC: u32 = 525;
const ENEMY_ID: u32 = 0x01_0300;
const ENEMY_MODEL: &str = "obj\\em\\em010300\\model\\em010300";
const ENEMY_LMT: &str = "obj\\em\\em010300\\motion\\em010300_co\\em010300_co";
const BODY: &str = "obj\\pl\\pl000000\\model\\pl000000_01";
const EDIT_00: &str = "obj\\np\\np400000\\edit\\n0005_00";
const EDIT_02: &str = "obj\\np\\np400000\\edit\\n0005_02";

fn texcoord() -> Extra {
    extra(vec![element("TexCoord", 0, Format::F32, 2, 12)], &[0; 8])
}

fn model_file(parts: &[u16]) -> Vec<u8> {
    let mut m = model(&texcoord(), 2);
    let first = m.primitives[0].clone();
    m.primitives = parts
        .iter()
        .map(|&no| {
            let mut p = first.clone();
            p.parts_no = no;
            p
        })
        .collect();
    ModelFile::V210(m).write(Layout::Pc).expect("model writes")
}

fn edit_file() -> Vec<u8> {
    let mut values = EditValues(Box::new([EditValue::default(); 63]));
    for (name, val) in [
        ("mHeadSize", 1.0),
        ("mNeckScale", 1.0),
        ("mUpperBodyScaleX", 1.0),
        ("mUpperBodyScaleZ", 1.0),
        ("mBellySize", 1.0),
        ("mTeatScale", 1.0),
        ("mTekubiSize", 1.0),
        ("mArmScaleYZ", 1.0),
        ("mHeight", 180.0),
    ] {
        let idx = VALUE_NAMES
            .iter()
            .position(|n| *n == name)
            .expect("value name exists");
        values.0[idx].value = F32(val);
    }
    CharacterEdit::V23(EditParam {
        version: 23,
        unit_type: 3,
        flag: 0,
        body_type: 1,
        hair: -1,
        beard: -1,
        makeup: -1,
        scar: -1,
        voice: 0,
        voice_pitch: 0,
        race: 0,
        personality: 0,
        speech_freq: 0,
        eye_preset_no: 0,
        nose_preset_no: 0,
        mouth_preset_no: 0,
        eyebrow_tex_no: -1,
        color_skin: 0,
        color_hair: 0,
        color_beard: 0,
        color_eyebrow: 0,
        color_r_eye: 0,
        color_l_eye: 0,
        color_makeup: 0,
        values,
    })
    .write(Layout::Pc)
    .expect("edit writes")
}

fn ned_file() -> Vec<u8> {
    NpcEditData::V3(NpcEdit {
        equip: List(vec![0; 16]),
        item: 0,
    })
    .write(Layout::Pc)
    .expect("ned writes")
}

fn parts_table(lists: &[&[i16]]) -> PartsTable {
    PartsTable {
        lists: lists
            .iter()
            .map(|p| PartList {
                parts: p.to_vec(),
                end: -1,
            })
            .collect(),
    }
}

fn face_preset(count: usize) -> Vec<u8> {
    let record = CFacialEditJointPreset {
        jnt_no: 0,
        trans: Array([F32(0.0); 3]),
        rot: Array([F32(0.0); 3]),
        scale: Array([F32(1.0); 3]),
    };
    FacialEditJointPreset::V256(Tbl2Body {
        head: (),
        records: vec![record; count],
    })
    .write(Layout::Pc)
    .expect("face preset writes")
}

fn muscle_table() -> Vec<u8> {
    let record = CCharacterEditMuscle {
        fat_p: Array([F32(1.0); 3]),
        fat_m: Array([F32(1.0); 3]),
        muscle: Array([F32(1.0); 3]),
    };
    CharacterEditMuscle::V256(Tbl2Body {
        head: (),
        records: vec![record; 22],
    })
    .write(Layout::Pc)
    .expect("muscle table writes")
}

fn ledger_bytes() -> Vec<u8> {
    NpcLedgerList::V6(Ledger {
        items: List(vec![
            Item {
                npc_id: NPC,
                sex: 1,
                name_id: 0,
                class_name_id: 0,
                job_id: 0,
                finger: 0,
                voice_type: 0,
                unit_type: 2,
                unit_type_param: 0,
                institutions: List(vec![]),
            },
            Item {
                npc_id: ENEMY_NPC,
                sex: 1,
                name_id: 0,
                class_name_id: 0,
                job_id: 0,
                finger: 0,
                voice_type: 0,
                unit_type: 3,
                unit_type_param: ENEMY_ID,
                institutions: List(vec![]),
            },
        ]),
    })
    .write(Layout::Pc)
    .expect("ledger writes")
}

fn items_bytes() -> Vec<u8> {
    ItemList::V58(Items {
        items: vec![ItemParam {
            item_id: 1,
            name_id: 1,
            category2: 5,
            price: 0,
            sort_no: 0,
            name_sort_no: 0,
            attack_status: 0,
            is_use_job: 0,
            flag: 0,
            icon_no: 0,
            is_use_lv: 0,
            category: ITEM_CATEGORY_EQUIP,
            stack_max: 1,
            rank: 1,
            grade: 0,
            icon_col_no: 0,
            params: List(vec![]),
            vs_enemy: List(vec![]),
            weapon: None,
            protector: Some(ProtectorParam {
                model_tag_id: 1,
                power_rev: 0,
                chance: 0,
                defense: 0,
                magic_defense: 0,
                durability: 0,
                attack: 0,
                magic_attack: 0,
                weight: 0,
                max_hp_rev: 0,
                max_st_rev: 0,
                color_no: 0,
                sex: 0,
                model_parts: 0,
                ele_slot: 0,
                equip_params: Vec::new(),
            }),
        }],
    })
    .write(Layout::Pc)
    .expect("items writes")
}

fn weapon_table_bytes() -> Vec<u8> {
    WeaponResTable::V9(Tbl2Body {
        head: (),
        records: vec![CWeaponResTable {
            m_tag: 999,
            arc_tag: ddon_client::Text::from(""),
            sex: 0,
            mp_model_res: 0,
            mp_model_res2: 0,
            mp_deform_weight_map_res: 0,
            mp_eff_res: 0,
            mp_snd_res: 0,
            mp_montage_res: 0,
            mp_montage_res2: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("wepResTable writes")
}

fn hair_palette_bytes() -> Vec<u8> {
    CharacterEditModelPalette::V34(Tbl2Body {
        head: (),
        records: vec![CCharacterEditModelPalette {
            icon_no: 0,
            release_version: 0,
            flag: 0,
            uid: 1003,
            path: ResPathId::of(
                ddon_client::dti::type_id_of_class("rModel").expect("rModel type id"),
                b"obj\\hr\\hr101003\\model\\hr101003",
            )
            .0,
            random: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("palette writes")
}

fn human_archive() -> Vec<ArchiveEntry<'static>> {
    const PART: &[i16] = &[120];
    let mut pl_lists: Vec<&[i16]> = vec![&[]; 21];
    pl_lists[3] = &[1];
    let pl_parts = PlPartsInfo::V1(parts_table(&pl_lists))
        .write(Layout::Pc)
        .expect("pl_parts writes");
    let equip_parts = EquipPartsInfo::V1(parts_table(&[PART; 7]))
        .write(Layout::Pc)
        .expect("equip_parts writes");
    let offsets = WeaponOffset::V3(Tbl2Body {
        head: (),
        records: vec![CWeaponOffset {
            const_type: 0,
            jnt_no: 0,
            rot: Array([F32(0.0); 3]),
            ofs: Array([F32(0.0); 3]),
            fat: F32(1.0),
            jnt_no_hold: 0,
            rot_hold: Array([F32(0.0); 3]),
            ofs_hold: Array([F32(0.0); 3]),
            fat_hold: F32(1.0),
            jnt_no_damage: 0,
            rot_damage: Array([F32(0.0); 3]),
            ofs_damage: Array([F32(0.0); 3]),
            fat_damage: F32(1.0),
            jnt_no_special: 0,
            rot_special: Array([F32(0.0); 3]),
            ofs_special: Array([F32(0.0); 3]),
            fat_special: F32(1.0),
        }],
    })
    .write(Layout::Pc)
    .expect("offsets write");
    vec![
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\param\\etc\\pl_parts",
            class: "rPlPartsInfo",
            bytes: pl_parts,
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\param\\etc\\equip_parts",
            class: "rEquipPartsInfo",
            bytes: equip_parts,
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\param\\weapon_offset\\primary",
            class: "rWeaponOffset",
            bytes: offsets,
        },
        ArchiveEntry {
            path: BODY,
            class: "rModel",
            bytes: model_file(&[1, 7]),
        },
    ]
}

fn client() -> SyntheticClient {
    SyntheticClient::pc(None)
        .archive(
            "npc/npc_common.arc",
            &[ArchiveEntry {
                path: "etc\\npc\\npc",
                class: "rNpcLedgerList",
                bytes: ledger_bytes(),
            }],
        )
        .archive(
            "npc/n0005.arc",
            &[
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rNpcEditData",
                    bytes: ned_file(),
                },
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rCharacterEdit",
                    bytes: edit_file(),
                },
                ArchiveEntry {
                    path: EDIT_02,
                    class: "rNpcEditData",
                    bytes: ned_file(),
                },
                ArchiveEntry {
                    path: EDIT_02,
                    class: "rCharacterEdit",
                    bytes: edit_file(),
                },
            ],
        )
        .archive(
            "base.arc",
            &[
                ArchiveEntry {
                    path: "etc\\itemlist",
                    class: "rItemList",
                    bytes: items_bytes(),
                },
                ArchiveEntry {
                    path: "etc\\wepResTable",
                    class: "rWeaponResTable",
                    bytes: weapon_table_bytes(),
                },
                ArchiveEntry {
                    path: "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_hair",
                    class: "rCharacterEditModelPalette",
                    bytes: hair_palette_bytes(),
                },
            ],
        )
        .archive("Human.arc", &human_archive())
        .archive("presets.arc", &preset_archive())
}

fn preset_archive() -> Vec<ArchiveEntry<'static>> {
    vec![
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\face\\facial_normal_joint",
            class: "rFacialEditJointPreset",
            bytes: face_preset(65),
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\face\\eye0",
            class: "rFacialEditJointPreset",
            bytes: face_preset(18),
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\face\\nose0",
            class: "rFacialEditJointPreset",
            bytes: face_preset(7),
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\face\\mouth0",
            class: "rFacialEditJointPreset",
            bytes: face_preset(16),
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\body\\human_f_preset",
            class: "rCharacterEdit",
            bytes: edit_file(),
        },
        ArchiveEntry {
            path: "obj\\pl\\pl000000\\edit\\preset\\body\\human_f_muscle",
            class: "rCharacterEditMuscle",
            bytes: muscle_table(),
        },
    ]
}

#[rstest]
#[case::present_npc(NPC, vec![0, 2])]
#[case::absent_npc(999, vec![])]
fn npc_looks_are_discovered_sorted(#[case] id: u32, #[case] expected: Vec<u32>) {
    let source = client().source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source.index(&cipher);
    assert_eq!(looks(&index, id), expected);
}

#[test]
fn npc_inspect_and_export_build_scene_and_refuse_missing_look() {
    let source_mem = client().source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);
    let resolved =
        inspect(&index, &source_mem, &cipher, Layout::Pc, NPC, 0).expect("look 0 resolves");
    assert_eq!(resolved.name, "n0005_00");
    assert!(resolved.tree.children.iter().any(|c| c.edge.is_some()));

    let err = inspect(&index, &source_mem, &cipher, Layout::Pc, NPC, 9).expect_err("missing look");
    assert!(err.to_string().contains("n0005_09"), "{err}");

    let eff = effect(&texcoord());
    let src = Source {
        index: &index,
        source: &source_mem,
        cipher: &cipher,
        effect: &eff,
        layout: Layout::Pc,
    };
    let exported = export(&src, NPC, 0).expect("export succeeds");
    assert_eq!(exported.name, "n0005_00");
    assert_eq!(exported.parts.len(), 1);
    Gltf::from_slice(&exported.scene).expect("valid glTF scene");
}

fn res_id(class: &str, path: &str) -> u64 {
    ResPathId::of(
        type_id_of_class(class).expect("DTI class exists"),
        path.as_bytes(),
    )
    .0
}

fn enemy_ala_bytes(arc_rel: &str) -> Vec<u8> {
    let nodes = vec![
        ArchiveListNode {
            search_id: tag_id("RES_ID_MODEL"),
            tag_id: 0,
            res_id: res_id("rModel", ENEMY_MODEL),
            dbg_res_data: 0,
        },
        ArchiveListNode {
            search_id: tag_id("RES_ID_MOTION_CO"),
            tag_id: 0,
            res_id: res_id("rMotionList", ENEMY_LMT),
            dbg_res_data: 0,
        },
    ];
    let node_at = u32::try_from(arc_rel.len() + 1).expect("short path");
    ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: enemy_schema::tag(ENEMY_ID),
            group: 0,
            kind: 0,
            node_num: u32::try_from(nodes.len()).expect("node count"),
            node_array: RelOffset(Some(node_at)),
        }],
        data: vec![
            ListBlock::Path(Text::from(arc_rel)),
            ListBlock::Nodes(nodes),
        ],
    })
    .write(Layout::Pc)
    .expect("ala writes")
}

fn enemy_backed_client() -> SyntheticClient {
    let arc_rel = format!("EM\\{}", enemy_schema::archive_name(ENEMY_ID));
    let list_path = enemy_schema::list_path(enemy_schema::tag(ENEMY_ID));
    let enemy_arc = format!("{}.arc", arc_rel.replace('\\', "/"));

    client()
        .archive(
            "ala/list.arc",
            &[ArchiveEntry {
                path: &list_path,
                class: "rArchiveListArray",
                bytes: enemy_ala_bytes(&arc_rel),
            }],
        )
        .archive(
            &enemy_arc,
            &[
                ArchiveEntry {
                    path: ENEMY_MODEL,
                    class: "rModel",
                    bytes: model_file(&[0]),
                },
                ArchiveEntry {
                    path: ENEMY_LMT,
                    class: "rMotionList",
                    bytes: Vec::new(),
                },
            ],
        )
        .archive(
            "npc/n0005.arc",
            &[
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rNpcEditData",
                    bytes: ned_file(),
                },
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rCharacterEdit",
                    bytes: edit_file(),
                },
                ArchiveEntry {
                    path: "obj\\np\\np400000\\motion\\s2\\n0005\\n0005",
                    class: "rMotionList",
                    bytes: Vec::new(),
                },
            ],
        )
        .archive(
            "npc/npc_co_full.arc",
            &[
                ArchiveEntry {
                    path: "obj\\np\\np400000\\motion\\np400000_sp\\np400000_sp",
                    class: "rMotionList",
                    bytes: Vec::new(),
                },
                ArchiveEntry {
                    path: "obj\\np\\np400000\\motion\\np400000_co\\np400000_co",
                    class: "rMotionList",
                    bytes: Vec::new(),
                },
            ],
        )
        .archive(
            "npc/n0013.arc",
            &[ArchiveEntry {
                path: "obj\\np\\np400000\\motion\\s2\\n0013\\n0013",
                class: "rMotionList",
                bytes: Vec::new(),
            }],
        )
        .archive(
            "Human_extra.arc",
            &[ArchiveEntry {
                path: "obj\\pl\\pl000000\\motion\\m0000\\m0000_co\\m0000_co",
                class: "rMotionList",
                bytes: Vec::new(),
            }],
        )
}

#[test]
fn enemy_backed_npc_resolves_exports_and_discovers_motions() {
    let source_mem = enemy_backed_client().source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);

    assert_eq!(looks(&index, ENEMY_NPC), Vec::<u32>::new());
    assert_eq!(
        backing(&index, &source_mem, &cipher, Layout::Pc, ENEMY_NPC).expect("backing"),
        NpcBacking::Enemy {
            enemy_id: ENEMY_ID,
            spawn_count: 1,
        }
    );
    assert_eq!(
        available_looks(&index, &source_mem, &cipher, Layout::Pc, ENEMY_NPC).expect("looks"),
        vec![0]
    );

    let resolved =
        inspect(&index, &source_mem, &cipher, Layout::Pc, ENEMY_NPC, 0).expect("inspects");
    assert_eq!(resolved.name, "n0525_00");
    assert!(inspect(&index, &source_mem, &cipher, Layout::Pc, ENEMY_NPC, 1).is_err());

    let eff = effect(&texcoord());
    let src = Source {
        index: &index,
        source: &source_mem,
        cipher: &cipher,
        effect: &eff,
        layout: Layout::Pc,
    };
    let exported = export(&src, ENEMY_NPC, 0).expect("enemy-backed NPC exports");
    assert_eq!(exported.name, "n0525_00");
    assert_eq!(exported.parts.len(), 1);
    assert_eq!(exported.parts[0].label, "em010300");
    Gltf::from_slice(&exported.scene).expect("valid glTF scene");

    let enemy_motions =
        motions_for_npc(&index, &source_mem, &cipher, Layout::Pc, ENEMY_NPC).expect("motions");
    assert_eq!(
        enemy_motions
            .iter()
            .map(|m| m.path.as_str())
            .collect::<Vec<_>>(),
        vec![ENEMY_LMT]
    );

    let npc_motions =
        motions_for_npc(&index, &source_mem, &cipher, Layout::Pc, NPC).expect("humanoid motions");
    let paths: Vec<&str> = npc_motions.iter().map(|m| m.path.as_str()).collect();
    assert_eq!(
        paths,
        vec![
            "obj\\np\\np400000\\motion\\s2\\n0005\\n0005",
            "obj\\np\\np400000\\motion\\np400000_co\\np400000_co",
            "obj\\np\\np400000\\motion\\np400000_sp\\np400000_sp",
            "obj\\pl\\pl000000\\motion\\m0000\\m0000_co\\m0000_co",
        ]
    );
}

fn items_v47_bytes() -> Vec<u8> {
    ItemList::V47(ItemsV47 {
        items: List(vec![ItemParamV47 {
            item_id: 1,
            name_id: 1,
            category2: u32::from(ITEM_CATEGORY_EQUIP),
            price: 0,
            sort_no: 0,
            field_18: Bool(true),
            field_19: Bool(false),
            field_1a: [1, 1, 0, 0],
            field_1e: 0,
            field_20: [0; 2],
            field_24: Array([0; 4]),
            field_34: Bool(false),
            field_38: 0,
            field_47: [5, 0, 0, 0], // WearBody
            field_4c: 0,
            field_5a: Array([1, 0]),
            field_5e: Bool(false),
            field_5f: [2, 0, 3, 0], // color_no=2, model_parts=3
            field_64: Array([999, 0, 0, 0, 0]),
            field_78: Array([0; 15]),
            field_96: 0,
            field_98: Array([0; 15]),
            bytes_after_u16_runs: [0; 5],
            field_c0: Array([0; 4]),
            field_c8: Array([0; 4]),
            field_d8: Array([0; 2]),
            field_dc: Array([0; 5]),
            field_e6: [0; 24],
            field_fe: 0,
            field_104: List(Vec::new()),
        }]),
    })
    .write(Layout::Pc)
    .expect("items v47 writes")
}

#[test]
fn npc_inspect_resolves_equipment_from_item_list_v47() {
    let ned_with_wear = NpcEditData::V3(NpcEdit {
        equip: List(vec![0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        item: 0,
    })
    .write(Layout::Pc)
    .expect("ned writes");
    let source_mem = SyntheticClient::pc(None)
        .archive(
            "npc/npc_common.arc",
            &[ArchiveEntry {
                path: "etc\\npc\\npc",
                class: "rNpcLedgerList",
                bytes: ledger_bytes(),
            }],
        )
        .archive(
            "npc/n0005.arc",
            &[
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rNpcEditData",
                    bytes: ned_with_wear,
                },
                ArchiveEntry {
                    path: EDIT_00,
                    class: "rCharacterEdit",
                    bytes: edit_file(),
                },
            ],
        )
        .archive(
            "base.arc",
            &[
                ArchiveEntry {
                    path: "etc\\itemlist",
                    class: "rItemList",
                    bytes: items_v47_bytes(),
                },
                ArchiveEntry {
                    path: "etc\\wepResTable",
                    class: "rWeaponResTable",
                    bytes: weapon_table_bytes(),
                },
                ArchiveEntry {
                    path: "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_hair",
                    class: "rCharacterEditModelPalette",
                    bytes: hair_palette_bytes(),
                },
            ],
        )
        .archive("Human.arc", &human_archive())
        .archive("presets.arc", &preset_archive())
        .source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);
    let report = inspect(&index, &source_mem, &cipher, Layout::Pc, NPC, 0).expect("inspects");
    assert!(
        report
            .notes
            .iter()
            .all(|n| !n.contains("has no weapon or armour record")),
        "expected V47 item 1 to resolve via rWeaponResTable: {:?}",
        report.notes
    );
}
