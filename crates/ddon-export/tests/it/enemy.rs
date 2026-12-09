//! In-memory unit tests for [`ddon_export::enemy`]: `inspect` and `export`.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, tag_id,
};
use ddon_client::container::Cipher;
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy::{self, RESOURCE_NAMES};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{BitTable, CBitTable, CEnemyStatusChange, EnemyStatusChange, Tbl2Body};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{Extra, effect, element, extra, model};
use ddon_export::enemy::{Source, export, inspect};
use gltf::Gltf;
use rstest::rstest;
use std::collections::BTreeSet;

const ID: u32 = 0x01_0100;
const MODEL: &str = "obj\\em\\em010100\\model\\em010100";
const BITS: &str = "obj\\em\\em010100\\params\\montageBit";
const CHANGES: &str = "obj\\em\\em010100\\params\\em010100";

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

fn montage() -> Vec<u8> {
    let part = |no, group| Part {
        no,
        part_type: 1,
        group,
        flg: 0,
    };
    let record = |id: u32, byte: u8| {
        let mut kind = [0; 32];
        kind[1] = byte;
        MontageRecord {
            kind,
            id,
            model_color: -1,
        }
    };
    ModelMontageEm::V2(MontageEm {
        color_num: 0,
        material_num: 0,
        parts: vec![part(1, 1), part(2, 2)],
        mindex: vec![Some(0), Some(1)],
        montages: vec![record(0, 0), record(1, 1)],
        cindex: Vec::new(),
    })
    .write(Layout::Pc)
    .expect("montage writes")
}

fn bit_table() -> Vec<u8> {
    BitTable::V2(Tbl2Body {
        head: (),
        records: vec![CBitTable {
            bit_data: 1 << 1,
            command_type: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("bit table writes")
}

fn status_changes() -> Vec<u8> {
    EnemyStatusChange::V9(Tbl2Body {
        head: (),
        records: vec![CEnemyStatusChange {
            group_no: 0,
            group_sub_no: 0,
            next_group_sub_no: 0,
            next_group_sub_one_go: Bool(false),
            select_no: 0,
            type_: 11,
            repeat_setting: 0,
            change_status: 4,
            system_param_wait: F32(0.0),
            param: Array([F32(0.0); 2]),
            system_param: Array([F32(0.0); 3]),
            bit_contrl_command: 4,
            type_reverse: Bool(false),
        }],
    })
    .write(Layout::Pc)
    .expect("changes write")
}

fn res_id(class: &str, path: &str) -> u64 {
    ResPathId::of(
        type_id_of_class(class).expect("DTI class exists"),
        path.as_bytes(),
    )
    .0
}

fn client() -> SyntheticClient {
    let nodes: Vec<ArchiveListNode> = [
        ("RES_ID_MODEL", "rModel", MODEL),
        ("RES_ID_MONTAGE", "rDDOModelMontageEm", MODEL),
        ("RES_ID_BIT_MONTAGE", "rBitTable", BITS),
        ("RES_ID_STATUS_CHANGE", "rEnemyStatusChange", CHANGES),
    ]
    .iter()
    .map(|(name, class, path)| {
        assert!(RESOURCE_NAMES.contains(name));
        ArchiveListNode {
            search_id: tag_id(name),
            tag_id: 0,
            res_id: res_id(class, path),
            dbg_res_data: 0,
        }
    })
    .collect();
    let arc_rel = format!("EM\\{}", enemy::archive_name(ID));
    let node_at = u32::try_from(arc_rel.len() + 1).expect("short path");
    let ala = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: enemy::tag(ID),
            group: 0,
            kind: 0,
            node_num: u32::try_from(nodes.len()).expect("node count"),
            node_array: RelOffset(Some(node_at)),
        }],
        data: vec![
            ListBlock::Path(Text::from(arc_rel.as_str())),
            ListBlock::Nodes(nodes),
        ],
    })
    .write(Layout::Pc)
    .expect("archive list writes");

    let list_path = enemy::list_path(enemy::tag(ID));
    SyntheticClient::pc(None)
        .archive(
            "ala.arc",
            &[ArchiveEntry {
                path: &list_path,
                class: "rArchiveListArray",
                bytes: ala,
            }],
        )
        .archive(
            &format!("EM/{}.arc", enemy::archive_name(ID)),
            &[
                ArchiveEntry {
                    path: MODEL,
                    class: "rModel",
                    bytes: model_file(&[0, 1, 2]),
                },
                ArchiveEntry {
                    path: MODEL,
                    class: "rDDOModelMontageEm",
                    bytes: montage(),
                },
                ArchiveEntry {
                    path: BITS,
                    class: "rBitTable",
                    bytes: bit_table(),
                },
                ArchiveEntry {
                    path: CHANGES,
                    class: "rEnemyStatusChange",
                    bytes: status_changes(),
                },
            ],
        )
}

#[test]
fn enemy_inspect_reports_montage_and_motion_counts() {
    let source_mem = client().source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);
    let summary = inspect(&index, &source_mem, &cipher, Layout::Pc, ID).expect("inspect succeeds");
    assert_eq!(summary.spawn_count, 2);
    assert!(summary.has_montage);
    assert_eq!(summary.motion_lists, 0);
    assert_eq!(summary.motions, 0);
}

#[rstest]
#[case::montage_0(0, Some(vec![1]))]
#[case::montage_1(1, Some(vec![2]))]
#[case::montage_out_of_range(5, None)]
fn enemy_export_draws_montage_parts_or_refuses(
    #[case] spawn: u32,
    #[case] expected_drawn: Option<Vec<u16>>,
) {
    let source_mem = client().source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);
    let eff = effect(&texcoord());
    let src = Source {
        index: &index,
        source: &source_mem,
        cipher: &cipher,
        effect: &eff,
        layout: Layout::Pc,
    };
    let result = export(&src, ID, spawn);
    if let Some(parts) = expected_drawn {
        let exported = result.expect("export succeeds");
        let expected: BTreeSet<u16> = parts.into_iter().collect();
        assert_eq!(exported.drawn, Some(expected));
        Gltf::from_slice(&exported.scene).expect("valid glTF scene");
    } else {
        let err = result.expect_err("out of range montage refused");
        assert!(err.0.contains("montage"), "{err}");
    }
}
