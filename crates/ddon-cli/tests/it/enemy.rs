//! `enemy export` over a fake client folder: an archive list whose tag names the enemy's model,
//! montage, montage bit table and status changes in the enemy's archive. Each row checks the
//! part numbers the scene draws, or the refusal.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::npc_client;

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::archive_list::{
    ArchiveList, ArchiveListArray, ArchiveListNode, ArchiveListTag, ListBlock, tag_id,
};
use ddon_client::core::{RelOffset, Resource};
use ddon_client::dti::{ResPathId, type_id_of_class};
use ddon_client::enemy::{self, RESOURCE_NAMES};
use ddon_client::montage::parts::{MontageRecord, Part};
use ddon_client::montage_em::{ColorInfo, ModelMontageEm, MontageEm};
use ddon_client::tbl2::types::{Array, Bool, F32};
use ddon_client::tbl2::{
    BitTable, CBitTable, CEnemyStatusChange, CErosionSmallInfoRes, EnemyStatusChange,
    ErosionSmallInfoRes, Tbl2Body,
};
use ddon_client_fs::ClientFolder;
use ddon_client_fs::verify::Files;
use npc_client::{archive, effect_file, model_file};
use rstest::rstest;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

/// The enemy the fake client holds.
const ID: u32 = 0x01_0100;
const MODEL: &str = "obj\\em\\em010100\\model\\em010100";
const BITS: &str = "obj\\em\\em010100\\params\\montageBit";
const CHANGES: &str = "obj\\em\\em010100\\params\\em010100";

/// The montage the fake enemy's status change adds at once, or none.
#[derive(Clone, Copy, Debug)]
enum Change {
    None,
    /// A frame check in group 0 that ORs the bit table's record 0 (montage 1).
    AddsMontage1,
}

/// What `enemy export` did: the part numbers the scene draws, or its refusal.
#[derive(Debug)]
enum Outcome {
    Drawn(BTreeSet<u64>),
    Refused(String),
}

fn drawn(parts: &[u64]) -> Outcome {
    Outcome::Drawn(parts.iter().copied().collect())
}

fn refused(named: &str) -> Outcome {
    Outcome::Refused(named.to_owned())
}

/// The montages' colour: each montage's `modelColor`, and `color_num` sets of one record, for
/// material slot `slot`.
#[derive(Clone, Copy, Debug)]
struct Colours {
    model_color: i8,
    color_num: u32,
    slot: u32,
}

/// No colour set.
const NO_COLOURS: Colours = Colours {
    model_color: -1,
    color_num: 0,
    slot: 0,
};

/// The montage: parts 1 and 2 of type 1, part 1 in group bit 0 and part 2 in group bit 1;
/// montage 0's type-1 byte 0 and montage 1's byte 1, so each draws one of them; their colour
/// as `colours` says.
fn montage(colours: Colours) -> Vec<u8> {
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
            model_color: colours.model_color,
        }
    };
    let set = ColorInfo {
        specular: [0.25; 3],
        albedo: [0.5; 3],
        index: colours.slot,
    };
    ModelMontageEm::V2(MontageEm {
        color_num: colours.color_num,
        material_num: u32::from(colours.color_num > 0),
        parts: vec![part(1, 1), part(2, 2)],
        mindex: vec![Some(0), Some(1)],
        montages: vec![record(0, 0), record(1, 1)],
        cindex: (0..colours.color_num).map(|_| set).collect(),
    })
    .write(Layout::Pc)
    .expect("the montage writes")
}

/// A bit table whose record 0 ORs montage 1's bit.
fn bit_table() -> Vec<u8> {
    BitTable::V2(Tbl2Body {
        head: (),
        records: vec![CBitTable {
            bit_data: 1 << 1,
            command_type: 1,
        }],
    })
    .write(Layout::Pc)
    .expect("the bit table writes")
}

/// Status changes: one of `mChangeStatus` 10 as `change` says, else one of another status.
fn changes(change: Change) -> Vec<u8> {
    let status = match change {
        Change::None => 4,
        Change::AddsMontage1 => 10,
    };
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
            change_status: status,
            system_param_wait: F32(0.0),
            param: Array([F32(0.0); 2]),
            system_param: Array([F32(0.0); 3]),
            bit_contrl_command: 4,
            type_reverse: Bool(false),
        }],
    })
    .write(Layout::Pc)
    .expect("the status changes write")
}

/// The search id of the resource type `name`: the jamcrc of its name.
fn search(name: &str) -> u32 {
    assert!(RESOURCE_NAMES.contains(&name), "{name}");
    tag_id(name)
}

/// The resource id of `path` as `class`.
fn res_id(class: &str, path: &str) -> u64 {
    ResPathId::of(
        type_id_of_class(class).expect("a class the DTI table holds"),
        path.as_bytes(),
    )
    .0
}

/// What the fake client holds: the enemy `held`, its model only `with_model`, its status
/// change and its montages' colour.
#[derive(Clone, Copy, Debug)]
struct Fake {
    held: u32,
    with_model: bool,
    change: Change,
    colours: Colours,
    erosion_rate: Option<f32>,
}

/// The archive list holding the enemy `held`'s tag: its archive and a node for each resource,
/// the model's only `with_model`.
fn list(held: u32, with_model: bool, with_erosion: bool) -> Vec<u8> {
    let tag_id = enemy::tag(held);
    let mut nodes = vec![
        ("RES_ID_MONTAGE", "rDDOModelMontageEm", MODEL),
        ("RES_ID_BIT_MONTAGE", "rBitTable", BITS),
        ("RES_ID_STATUS_CHANGE", "rEnemyStatusChange", CHANGES),
    ];
    if with_model {
        nodes.insert(0, ("RES_ID_MODEL", "rModel", MODEL));
    }
    if with_erosion {
        nodes.push(("RES_ID_EROSION_SMALL_INFO", "rErosionSmallInfoRes", CHANGES));
    }
    let nodes: Vec<ArchiveListNode> = nodes
        .iter()
        .map(|(name, class, path)| ArchiveListNode {
            search_id: search(name),
            tag_id: 0,
            res_id: res_id(class, path),
            dbg_res_data: 0,
        })
        .collect();
    let path = format!("EM\\{}", enemy::archive_name(held));
    let node_at = u32::try_from(path.len() + 1).expect("a short path");
    ArchiveListArray::V11(ArchiveList {
        magic_no: 0,
        conv_hash: 0,
        target_tag_no: 0x7f,
        tags: vec![ArchiveListTag {
            arc_path: RelOffset(Some(0)),
            tag_id,
            group: 0,
            kind: 0,
            node_num: u32::try_from(nodes.len()).expect("a few nodes"),
            node_array: RelOffset(Some(node_at)),
        }],
        data: vec![
            ListBlock::Path(Text::from(path.as_str())),
            ListBlock::Nodes(nodes),
        ],
    })
    .write(Layout::Pc)
    .expect("the archive list writes")
}

/// The fake client's `rom` folder under `root`.
fn client(root: &Path, fake: Fake) -> std::path::PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(rom.join("EM")).expect("the folders are made");
    let list_path = enemy::list_path(enemy::tag(fake.held));
    let ala = archive(&[(
        &list_path,
        "rArchiveListArray",
        list(fake.held, fake.with_model, fake.erosion_rate.is_some()),
    )]);
    std::fs::write(rom.join("ala.arc"), ala).expect("it writes");
    let mut em_entries = vec![
        (MODEL, "rModel", model_file(&[0, 1, 2], 0.0, 1)),
        (MODEL, "rDDOModelMontageEm", montage(fake.colours)),
        (BITS, "rBitTable", bit_table()),
        (CHANGES, "rEnemyStatusChange", changes(fake.change)),
    ];
    if let Some(rate) = fake.erosion_rate {
        let tbl = ErosionSmallInfoRes::V4(Tbl2Body {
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
        .expect("erosion table writes");
        em_entries.push((CHANGES, "rErosionSmallInfoRes", tbl));
    }
    let em = archive(&em_entries);
    let arc = format!("EM/{}.arc", enemy::archive_name(fake.held));
    std::fs::write(rom.join(arc), em).expect("it writes");
    effect_file(&root.join("nativePC"));
    rom
}

/// The part numbers of the meshes the scene's nodes draw.
fn drawn_parts(document: &Value) -> BTreeSet<u64> {
    let meshes = document["meshes"].as_array().cloned().unwrap_or_default();
    document["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| node["mesh"].as_u64())
        .filter_map(|mesh| meshes.get(usize::try_from(mesh).ok()?))
        .filter_map(|mesh| mesh["extras"]["parts_no"].as_u64())
        .collect()
}

/// `enemy export <id> [--montage <n>]` of a fake client.
fn export(id: &str, montage: Option<u32>, with_model: bool, change: Change) -> Outcome {
    let root = tempfile::tempdir().expect("a temporary folder");
    let fake = Fake {
        held: ID,
        with_model,
        change,
        colours: NO_COLOURS,
        erosion_rate: None,
    };
    let text = match run_export(root.path(), id, montage, None, fake) {
        Ok(text) => text,
        Err(why) => return Outcome::Refused(why),
    };
    assert!(
        text.lines().any(|line| line.starts_with("completeness\t")),
        "{text}"
    );
    let out = root.path().join("out");
    let document = std::fs::read(out.join("em010100.gltf")).expect("the scene is written");
    Outcome::Drawn(drawn_parts(
        &serde_json::from_slice(&document).expect("the scene reads"),
    ))
}

/// `enemy export <id> [--montage <n>] --out <root>/out` of the fake client `fake` under
/// `root`: its output, or its refusal.
fn run_export(
    root: &Path,
    id: &str,
    montage: Option<u32>,
    erosion: Option<&str>,
    fake: Fake,
) -> Result<String, String> {
    let rom = client(root, fake);
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let out = root.join("out");
    let mut args = vec![
        "ddon-client-explorer".to_owned(),
        "enemy".to_owned(),
        "export".to_owned(),
        id.to_owned(),
        "--out".to_owned(),
        out.display().to_string(),
    ];
    if let Some(montage) = montage {
        args.extend(["--montage".to_owned(), montage.to_string()]);
    }
    if let Some(erosion) = erosion {
        args.extend(["--erosion".to_owned(), erosion.to_owned()]);
    }
    let mut output = Vec::new();
    match run(args, &context, &mut output) {
        Ok(()) => String::from_utf8(output).map_err(|error| error.to_string()),
        Err(Failure::Refused(why)) => Err(why),
        Err(other) => Err(format!("{other}")),
    }
}

#[rstest]
#[case::no_set(NO_COLOURS, None)]
#[case::a_set_written(
    Colours { model_color: 0, color_num: 1, slot: 0 },
    Some("colours\tem010100\tthe colour set 0 of montage 0\tmaterials [0]")
)]
#[case::a_set_past_color_num(
    Colours { model_color: 1, color_num: 1, slot: 0 },
    Some("not-applied\tRES_ID_MONTAGE\tthe colour set 1 of montage 0: past the montage's 1 colour sets")
)]
#[case::a_record_for_a_material_the_model_lacks(
    Colours { model_color: 0, color_num: 1, slot: 1 },
    Some("not-applied\tRES_ID_MONTAGE\tthe colour set 0 of montage 0: its record for material 1, past the model's 1 materials")
)]
fn the_spawn_montage_s_colour_set_is_written_or_named(
    #[case] colours: Colours,
    #[case] line: Option<&str>,
) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let fake = Fake {
        held: ID,
        with_model: true,
        change: Change::None,
        colours,
        erosion_rate: None,
    };
    let text = run_export(root.path(), "0x010100", None, None, fake).expect("the enemy exports");
    let colour_lines: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("colours\t") || line.contains("the colour set"))
        .collect();
    let expected: Vec<&str> = line.into_iter().collect();
    assert_eq!(colour_lines.len(), expected.len(), "{text}");
    for (found, expected) in colour_lines.iter().zip(&expected) {
        assert!(found.starts_with(expected), "{found}");
    }
}

#[rstest]
#[case::the_default_montage_draws_its_part("0x010100", None, true, Change::None, drawn(&[1]))]
#[case::a_montage_chosen_draws_its_part("em010100", Some(1), true, Change::None, drawn(&[2]))]
#[case::a_status_change_adds_a_montage("0x010100", None, true, Change::AddsMontage1, drawn(&[1, 2]))]
#[case::an_unknown_id_is_refused(
    "0x010101",
    None,
    true,
    Change::None,
    refused("EM010101: no enemy of this id")
)]
#[case::a_montage_past_the_table_is_refused(
    "0x010100",
    Some(2),
    true,
    Change::None,
    refused("EM010100: montage 2 is past the montage table")
)]
#[case::a_tag_with_no_model_is_refused(
    "0x010100",
    None,
    false,
    Change::None,
    refused("names no RES_ID_MODEL")
)]
fn enemy_export(
    #[case] id: &str,
    #[case] montage: Option<u32>,
    #[case] with_model: bool,
    #[case] change: Change,
    #[case] expected: Outcome,
) {
    match (export(id, montage, with_model, change), expected) {
        (Outcome::Drawn(got), Outcome::Drawn(want)) => assert_eq!(got, want),
        (Outcome::Refused(got), Outcome::Refused(want)) => {
            assert!(got.contains(&want), "{got}");
        }
        (got, want) => assert_eq!(format!("{got:?}"), format!("{want:?}")),
    }
}

#[rstest]
#[case::the_goblin_s_flag_is_0(0x01_0100, false)]
#[case::an_enemy_whose_flag_has_0x400(0x01_5720, true)]
fn the_eyelids_clause_is_printed_only_where_the_flag_allows_it(
    #[case] held: u32,
    #[case] clause: bool,
) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let fake = Fake {
        held,
        with_model: true,
        change: Change::None,
        colours: NO_COLOURS,
        erosion_rate: None,
    };
    let id = format!("0x{held:06x}");
    let text = run_export(root.path(), &id, None, None, fake).expect("the enemy exports");
    let eyelids: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("eyelids"))
        .collect();
    assert_eq!(eyelids.len(), usize::from(clause), "{text}");
    for line in eyelids {
        assert!(line.starts_with("inferred\t"), "{line}");
    }
}

#[rstest]
#[case::idle(Some("idle"), None, None)]
#[case::active_default_fallback(Some("active"), None, Some(1.14))]
#[case::active_table_override(Some("active"), Some(1.28), Some(1.28))]
fn enemy_export_erosion_cli_scales_root_when_active(
    #[case] erosion: Option<&str>,
    #[case] table_rate: Option<f32>,
    #[case] expected_scale: Option<f32>,
) {
    let root = tempfile::tempdir().expect("a temporary folder");
    let fake = Fake {
        held: ID,
        with_model: true,
        change: Change::None,
        colours: NO_COLOURS,
        erosion_rate: table_rate,
    };
    let text = run_export(root.path(), "0x010100", None, erosion, fake).expect("the enemy exports");
    let doc = std::fs::read(root.path().join("out/em010100.gltf")).expect("scene written");
    let gltf: Value = serde_json::from_slice(&doc).expect("valid JSON");
    let root_nodes = gltf["scenes"][0]["nodes"].as_array().expect("scene nodes");
    if let Some(scale) = expected_scale {
        assert_eq!(root_nodes.len(), 1);
        let parsed = gltf::Gltf::from_slice(&doc).expect("valid glTF");
        let root_node = parsed
            .default_scene()
            .expect("scene 0")
            .nodes()
            .next()
            .expect("root node");
        assert_eq!(root_node.transform().decomposed().2, [scale, scale, scale]);
        assert!(text.lines().any(|line| line.starts_with("erosion\t")));
    } else {
        assert!(!text.lines().any(|line| line.starts_with("erosion\t")));
        for node in root_nodes {
            let idx = usize::try_from(node.as_u64().expect("node index")).expect("small");
            assert!(gltf["nodes"][idx].get("scale").is_none());
        }
    }
}
