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
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::model::ModelFile;
use ddon_client::model::vertex::Format;
use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage_em::{ModelMontageEm, MontageEm};
use ddon_client::shader::{ConstantBuffer, Effect, Kept, Object, ObjectBody, Variable};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{
    BitTable, CBitTable, CEnemyStatusChange, CErosionSmallInfoRes, CErosionSuperInfoRes,
    EnemyStatusChange, ErosionSmallInfoRes, ErosionSuperInfoRes, Tbl2Body,
};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::model::{Extra, MATERIAL, effect, element, extra, model};
use ddon_export::enemy::{
    DEFAULT_EROSION_ACTIVE_SCALE, ErosionState, Source, export, export_with_erosion, inspect,
};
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

#[derive(Clone, Copy)]
enum ErosionTable {
    None,
    Small(f32),
    SuperOnly,
}

fn erosion_small_table(rate: f32) -> Vec<u8> {
    ErosionSmallInfoRes::V4(Tbl2Body {
        head: (),
        records: vec![CErosionSmallInfoRes {
            cancel_timer: F32(10.0),
            cancel_wait_timer: F32(2.0),
            scale_active_rate: F32(rate),
            scale_in_active_max: F32(1.0),
            scale_in_active_min: F32(0.8),
        }],
    })
    .write(Layout::Pc)
    .expect("eroSmall_info writes")
}

fn erosion_super_table() -> Vec<u8> {
    ErosionSuperInfoRes::V4(Tbl2Body {
        head: (),
        records: vec![CErosionSuperInfoRes {
            corepoint_type: 1,
            adjust_damage_rate: F32(1.0),
            apear_time: F32(5.0),
            region_category: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("eroSuper_info writes")
}

fn client_from_specs(
    node_specs: &[(&str, &str, &str)],
    entries: &[ArchiveEntry<'_>],
) -> SyntheticClient {
    let nodes: Vec<ArchiveListNode> = node_specs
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
        .archive(&format!("EM/{}.arc", enemy::archive_name(ID)), entries)
}

fn client_with_erosion(table: ErosionTable) -> SyntheticClient {
    let mut node_specs = vec![
        ("RES_ID_MODEL", "rModel", MODEL),
        ("RES_ID_MONTAGE", "rDDOModelMontageEm", MODEL),
        ("RES_ID_BIT_MONTAGE", "rBitTable", BITS),
        ("RES_ID_STATUS_CHANGE", "rEnemyStatusChange", CHANGES),
    ];
    let ero_path = "obj\\em\\em010100\\params\\em010100";
    let mut entries = vec![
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
    ];
    match table {
        ErosionTable::None => {}
        ErosionTable::Small(rate) => {
            node_specs.push((
                "RES_ID_EROSION_SMALL_INFO",
                "rErosionSmallInfoRes",
                ero_path,
            ));
            entries.push(ArchiveEntry {
                path: ero_path,
                class: "rErosionSmallInfoRes",
                bytes: erosion_small_table(rate),
            });
        }
        ErosionTable::SuperOnly => {
            node_specs.push((
                "RES_ID_EROSION_SUPER_INFO",
                "rErosionSuperInfoRes",
                ero_path,
            ));
            entries.push(ArchiveEntry {
                path: ero_path,
                class: "rErosionSuperInfoRes",
                bytes: erosion_super_table(),
            });
        }
    }
    client_from_specs(&node_specs, &entries)
}

#[rstest]
#[case::idle_no_table(ErosionState::Idle, ErosionTable::None, None)]
#[case::active_fallback_without_table(
    ErosionState::Active,
    ErosionTable::None,
    Some(DEFAULT_EROSION_ACTIVE_SCALE)
)]
#[case::active_fallback_with_super_only(
    ErosionState::Active,
    ErosionTable::SuperOnly,
    Some(DEFAULT_EROSION_ACTIVE_SCALE)
)]
#[case::active_uses_small_table_rate(ErosionState::Active, ErosionTable::Small(1.32), Some(1.32))]
fn enemy_export_applies_active_erosion_root_scale(
    #[case] erosion: ErosionState,
    #[case] table: ErosionTable,
    #[case] expected_scale: Option<f32>,
) {
    let source_mem = client_with_erosion(table).source();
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
    let exported = export_with_erosion(&src, ID, 0, erosion).expect("export succeeds");
    let gltf = Gltf::from_slice(&exported.scene).expect("valid glTF scene");
    let roots: Vec<_> = gltf.default_scene().expect("scene 0").nodes().collect();
    if let Some(scale) = expected_scale {
        assert_eq!(roots.len(), 1);
        let (_, _, found_scale) = roots[0].transform().decomposed();
        assert_eq!(found_scale, [scale; 3]);
        assert!(
            exported
                .report
                .iter()
                .any(|line| line.starts_with("erosion\t"))
        );
    } else {
        assert!(
            !exported
                .report
                .iter()
                .any(|line| line.starts_with("erosion\t"))
        );
        for node in &roots {
            let (_, _, found_scale) = node.transform().decomposed();
            assert_eq!(found_scale, [1.0; 3]);
        }
    }
}

fn kept_obj() -> ObjectBody {
    ObjectBody::Kept(Kept {
        layout: Layout::Pc,
        at: 0,
        annotation_num: 0,
        annotations: 0,
        bytes: Vec::new(),
    })
}

fn obj(name: &str, kind: u8, body: ObjectBody) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body,
    }
}

fn solid_rgba_tex(px: [u8; 4]) -> Vec<u8> {
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 7,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![px.repeat(16)],
    })
    .write(Layout::Pc)
    .expect("texture writes")
}

fn burn_var(name: &str, size: u16, offset: u16) -> Variable {
    Variable {
        name: Some(Text::from(name)),
        attr: 0,
        ctype: 3,
        size,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn infection_effect() -> Effect {
    let mut eff = effect(&texcoord());
    let burn_cb = ConstantBuffer {
        id: 0,
        variables: vec![
            burn_var("fBBlendMapColor", 3, 0),
            burn_var("fBAlphaClipThreshold", 1, 3),
            burn_var("fBBlendAlphaThreshold", 1, 4),
            burn_var("fBBlendAlphaBand", 1, 5),
            burn_var("fBAlbedoBlendRate", 1, 6),
        ],
        initial_values: vec![0; 7],
    };
    eff.objects.extend(
        [
            obj("FAlbedo", 2, kept_obj()),
            obj("FBurnSimpleAlbedoMapAddBurnMap", 2, kept_obj()),
            obj("tThinMap", 1, kept_obj()),
            obj("tAlbedoBurnMap", 1, kept_obj()),
            obj("CBBurnCommon", 0, ObjectBody::ConstantBuffer(burn_cb)),
        ]
        .map(Some),
    );
    eff
}

fn infection_state(kind: StateKind, value: u32, handle: u32) -> State {
    State {
        kind,
        group: 0,
        index: 0,
        value,
        handle,
    }
}

fn infection_mrl(albedo_path: &str, thin_path: &str, burn_path: &str) -> Vec<u8> {
    Material::V34(Materials {
        shader_version: 0,
        textures: vec![albedo_path, thin_path, burn_path]
            .into_iter()
            .map(|p| TextureInfo {
                dti: 0x241f_5deb,
                data: TextureData::Path {
                    path: Text::from(p),
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x655a_905b,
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
                states: vec![
                    infection_state(StateKind::Function, 4, 3),
                    infection_state(StateKind::Texture, 1, 2),
                    infection_state(StateKind::Texture, 2, 5),
                    infection_state(StateKind::Texture, 3, 6),
                    infection_state(StateKind::ConstantBuffer, 64, 7),
                ],
                constants: [0.9_f32, 0.2, 0.5, 0.0, 0.6, 0.0, 0.0]
                    .into_iter()
                    .map(f32::to_bits)
                    .collect(),
            },
            animation: None,
        }],
    })
    .write(Layout::Pc)
    .expect("mrl writes")
}

#[test]
fn enemy_export_translates_thin_wing_and_burn_infection_materials() {
    let albedo_path = "obj\\em\\em010100\\model\\wing_BM";
    let thin_path = "obj\\em\\em010100\\model\\wing_THIN";
    let burn_path = "obj\\em\\em010100\\model\\wing_BURN";
    let eff = infection_effect();
    let mrl = infection_mrl(albedo_path, thin_path, burn_path);
    let source_mem = client_from_specs(
        &[("RES_ID_MODEL", "rModel", MODEL)],
        &[
            ArchiveEntry {
                path: MODEL,
                class: "rModel",
                bytes: model_file(&[0]),
            },
            ArchiveEntry {
                path: MODEL,
                class: "rMaterial",
                bytes: mrl,
            },
            ArchiveEntry {
                path: albedo_path,
                class: "rTexture",
                bytes: solid_rgba_tex([220, 220, 220, 255]),
            },
            ArchiveEntry {
                path: thin_path,
                class: "rTexture",
                bytes: solid_rgba_tex([255, 255, 255, 255]),
            },
            ArchiveEntry {
                path: burn_path,
                class: "rTexture",
                bytes: solid_rgba_tex([0, 64, 0, 255]),
            },
        ],
    )
    .source();
    let cipher = Cipher::pc().expect("PC cipher");
    let index = source_mem.index(&cipher);
    let src = Source {
        index: &index,
        source: &source_mem,
        cipher: &cipher,
        effect: &eff,
        layout: Layout::Pc,
    };
    let exported = export(&src, ID, 0).expect("enemy exports");
    let scene_gltf = Gltf::from_slice(&exported.scene).expect("valid scene glTF");
    let mat = scene_gltf.materials().next().expect("material 0");
    assert_eq!(mat.alpha_mode(), gltf::material::AlphaMode::Blend);
    assert!(mat.emissive_texture().is_some());
    assert_eq!(mat.emissive_factor(), [0.9, 0.2, 0.5]);
    let extras: serde_json::Value =
        serde_json::from_str(mat.extras().as_ref().expect("extras").get()).expect("JSON");
    assert_eq!(
        extras["ddon"]["states"]["textures"]["tThinMap"]["path"],
        thin_path
    );
    assert_eq!(
        extras["ddon"]["states"]["textures"]["tAlbedoBurnMap"]["path"],
        burn_path
    );
}
