//! Inline export & import-refusal tests for derived annotations.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock,
};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::document::Placement;
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enrich::Enricher;
use ddon_client::stage_layout::set_info::{LinkParam, OmCtrl};
use ddon_client::stage_layout::{Info as LayoutInfo, SetInfo, SetInfos, StageLayout};
use ddon_client::tbl2::types::{Array, Tbl2Body};
use ddon_client::tbl2::{
    CMagicCommandWord, CPlayerExpTable, CReplaceWardGmdList, MagicCommandWord, PlayerExpTable,
    ReplaceWardGmdList,
};
use ddon_client::texture::{Header as TexHeader, Image as TexImage, Texture};
use ddon_client::{ClientBuild, Layout, Platform, Text, catalog};
use ddon_export::document::{self, ClientEnricher, DocumentError, TextForm, Views};
use serde_json::{Value, json};

const PC: ClientBuild = ClientBuild {
    platform: Platform::Pc,
    number: None,
};

fn exported(
    class: &str,
    bytes: &[u8],
    form: TextForm,
    views: &Views<'_>,
) -> Result<Vec<u8>, DocumentError> {
    let format = catalog::by_class(class).expect("a class the schema reads");
    Ok(document::export_viewed(format, bytes, PC, form, "s.pixels", views)?.document)
}

fn named(enricher: &ClientEnricher) -> Views<'_> {
    Views {
        effect: None,
        enricher: Some(enricher),
        file: None,
    }
}

#[test]
fn derived_annotations_emit_inline_and_refuse_import() {
    let read: ddon_export::document::ClientReader = Box::new(|_| None);
    let enricher = Enricher::new(read, None).with_placement(Placement::Inline);

    let exp_bytes = PlayerExpTable::V2(Tbl2Body {
        head: (),
        records: vec![CPlayerExpTable {
            need_exp: 0,
            gain_job_point: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("writes exp");
    let exp_doc_bytes = exported(
        "rPlayerExpTable",
        &exp_bytes,
        TextForm::Json,
        &named(&enricher),
    )
    .expect("exports exp");
    let exp_doc: Value = serde_json::from_slice(&exp_doc_bytes).expect("JSON");
    assert_eq!(exp_doc.get("enriched"), Some(&json!(true)));
    assert_eq!(
        exp_doc["data"]["tbl2"]["player_exp_table"]["V2"]["records"][0]["level"],
        json!(1)
    );
    assert!(matches!(
        document::import(&exp_doc_bytes, TextForm::Json, None, |_| Err(
            std::io::Error::other("no pixels")
        )),
        Err(DocumentError::Enriched)
    ));

    let mut word = [0i32; 32];
    for (idx, ch) in b"FIRE".iter().enumerate() {
        word[idx] = i32::from(ch - b'A' + 1);
    }
    let mcw_bytes = MagicCommandWord::V1(Tbl2Body {
        head: (),
        records: vec![CMagicCommandWord { word: Array(word) }],
    })
    .write(Layout::Pc)
    .expect("writes mcw");
    let mcw_doc: Value = serde_json::from_slice(
        &exported(
            "rMagicCommandWord",
            &mcw_bytes,
            TextForm::Json,
            &named(&enricher),
        )
        .expect("exports mcw"),
    )
    .expect("JSON");
    assert_eq!(mcw_doc.get("enriched"), Some(&json!(true)));
    assert_eq!(
        mcw_doc["data"]["tbl2"]["magic_command_word"]["V1"]["records"][0]["word_name"],
        json!("FIRE")
    );
}

#[test]
fn derived_layout_and_texture_emit_inline() {
    let read: ddon_export::document::ClientReader = Box::new(|_| None);
    let enricher = Enricher::new(read, None).with_placement(Placement::Inline);

    let lot_bytes = StageLayout::V117(SetInfos {
        need_nums: [0; 22],
        records: vec![SetInfo {
            id: 1,
            info: LayoutInfo::OmCtrl(OmCtrl {
                link_params: [
                    LinkParam {
                        kind: 3,
                        ..LinkParam::default()
                    },
                    LinkParam::default(),
                    LinkParam::default(),
                    LinkParam::default(),
                ],
                ..OmCtrl::default()
            }),
        }],
    })
    .write(Layout::Pc)
    .expect("writes lot");
    let lot_doc: Value = serde_json::from_slice(
        &exported("rLayout", &lot_bytes, TextForm::Json, &named(&enricher)).expect("exports lot"),
    )
    .expect("JSON");
    assert_eq!(lot_doc.get("enriched"), Some(&json!(true)));
    assert_eq!(
        lot_doc["data"]["class"]["stage_layout"]["V117"]["records"][0]["info"]["OmCtrl"]["controls_key_door_mechanism"],
        json!(true)
    );

    let tex_bytes = Texture::V209d(TexImage {
        header: TexHeader {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 8,
            height: 8,
            array_count: 1,
            format: 24,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![vec![0u8; 64]],
    })
    .write(Layout::Pc)
    .expect("writes tex");
    let tex_doc: Value = serde_json::from_slice(
        &exported("rTexture", &tex_bytes, TextForm::Json, &named(&enricher)).expect("exports tex"),
    )
    .expect("JSON");
    assert_eq!(tex_doc.get("enriched"), Some(&json!(true)));
    assert_eq!(
        tex_doc["data"]["texture"]["V209d"]["header"]["pitch_or_linear_size"],
        json!(64)
    );
}

#[test]
fn derived_res_path_parts_emit_inline() {
    let read: ddon_export::document::ClientReader = Box::new(|_| None);
    let enricher = Enricher::new(read, None).with_placement(Placement::Inline);
    let gmd_type = type_id_of_class("rGUIMessage").expect("rGUIMessage");
    let res_id = ResPathId::of(gmd_type, b"ui\\test");
    let rep_bytes = ReplaceWardGmdList::V1(Tbl2Body {
        head: (),
        records: vec![CReplaceWardGmdList {
            gmd_res_path: res_id.0,
        }],
    })
    .write(Layout::Pc)
    .expect("writes rep");
    let rep_doc: Value = serde_json::from_slice(
        &exported(
            "rReplaceWardGmdList",
            &rep_bytes,
            TextForm::Json,
            &named(&enricher),
        )
        .expect("exports rep"),
    )
    .expect("JSON");
    let rep_rec = &rep_doc["data"]["tbl2"]["replace_ward_gmd_list"]["V1"]["records"][0];
    assert_eq!(rep_rec["path_crc"], json!(res_id.path_crc()));
    assert_eq!(rep_rec["type_"], json!(res_id.type_id()));
    assert_eq!(rep_rec["type_name"], json!("rGUIMessage"));

    let ala_bytes = ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id: 1,
            group: 0,
            kind: 0,
            node_num: 1,
            node_array: RelOffset(Some(6)),
        }],
        data: vec![
            ListBlock::Path(Text::from("a.arc")),
            ListBlock::Nodes(vec![ArchiveListNode {
                search_id: 1,
                tag_id: 1,
                res_id: res_id.0,
                dbg_res_data: 0,
            }]),
        ],
    })
    .write(Layout::Pc)
    .expect("writes ala");
    let ala_doc: Value = serde_json::from_slice(
        &exported(
            "rArchiveListArray",
            &ala_bytes,
            TextForm::Json,
            &named(&enricher),
        )
        .expect("exports ala"),
    )
    .expect("JSON");
    let ala_node = &ala_doc["data"]["class"]["archive_list_array"]["V11"]["data"][1]["Nodes"][0];
    assert_eq!(ala_node["path_crc"], json!(res_id.path_crc()));
    assert_eq!(ala_node["type_name"], json!("rGUIMessage"));
}
