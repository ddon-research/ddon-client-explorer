//! `npc export` over a fake client folder: the NPC ledger, one look's equipment and edit files,
//! the item list and the weapon resource table, the hair palette, the part lists, the weapon
//! offsets, a body of two parts on two joints, an arm armour on the same joints with its montage,
//! and a sword. Each row checks the scene the command writes, or its refusal.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod model_fixture;
#[path = "../../ddon-client/tests/montage_builder/mod.rs"]
mod montage_builder;

use ddon_cli::verify::{self, Files};
use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::character_edit::{CharacterEdit, EditParam, EditValue, EditValues};
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::dti::ResPathId;
use ddon_client::item_list::{ItemList, ItemParam, Items, ProtectorParam, WeaponParam};
use ddon_client::model::ModelFile;
use ddon_client::montage::ModelMontage;
use ddon_client::npc_edit::{NpcEdit, NpcEditData};
use ddon_client::npc_ledger_list::{Item, Ledger, NpcLedgerList};
use ddon_client::parts_info::{EquipPartsInfo, PartList, PartsTable, PlPartsInfo};
use ddon_client::shader::Shader;
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::tbl2::{
    CCharacterEditModelPalette, CWeaponOffset, CWeaponResTable, CharacterEditModelPalette,
    Tbl2Body, WeaponOffset, WeaponResTable,
};
use ddon_client_fs::ClientFolder;
use model_fixture::{Extra, effect, element, extra, model};
use montage_builder::{kind, montage};
use rstest::rstest;
use serde_json::Value;
use std::path::Path;

/// The NPC the ledger holds.
const NPC: u32 = 5;
/// The models' and montage's paths.
const BODY: &str = "obj\\pl\\pl000000\\model\\pl000000_01";
const ARMOUR: &str = "obj\\aa\\aa200000\\model\\aa200000_00";
const SWORD: &str = "obj\\wp\\wp300014\\model\\wp300014";
/// The items: an arm armour of model tag 1 and a sword of tag 309, weapon category 1.
const ARM_ITEM: u32 = 10119;
const SWORD_ITEM: u32 = 10104;
/// The body's parts: the face (list 3) and the hand (list 10).
const FACE: u16 = 1;
const HAND: u16 = 7;
/// The hide word's bit of the hand's list.
const HIDE_HAND: u32 = 0x400;

fn class(name: &str) -> u32 {
    ddon_client::dti::type_id_of_class(name).expect("a class the DTI table holds")
}

fn id(class_name: &str, path: &str) -> u64 {
    ResPathId::of(class(class_name), path.as_bytes()).0
}

/// A resource archive of `entries`, each a path, a class and its content.
fn archive(entries: &[(&str, &str, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, class_name, data) in entries {
        let name = EntryName {
            path,
            type_id: class(class_name),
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

/// What the fake client holds beside the body and the NPC's files.
#[derive(Clone, Copy, Debug)]
struct Fake {
    /// The body model, or none.
    body: bool,
    /// The arm armour, with its montage's hide word.
    armour: Option<u32>,
    /// How far the armour's joint 1 lies from the body's along X.
    armour_shift: f32,
    sword: bool,
}

const BODY_ONLY: Fake = Fake {
    body: true,
    armour: None,
    armour_shift: 0.0,
    sword: false,
};

/// The vertices' element after the position: one pair of texture coordinates.
fn texcoord() -> Extra {
    extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    )
}

/// A model of `parts`, one triangle each, on two joints, joint 1 moved by `shift` along X.
fn model_file(parts: &[u16], shift: f32) -> Vec<u8> {
    let mut model = model(&texcoord(), 2);
    model.joints[1].local[12] += shift;
    let first = model.primitives[0].clone();
    model.primitives = parts
        .iter()
        .map(|&no| {
            let mut primitive = first.clone();
            primitive.parts_no = no;
            primitive
        })
        .collect();
    ModelFile::V210(model)
        .write(Layout::Pc)
        .expect("the model writes")
}

fn edit() -> Vec<u8> {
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
        values: EditValues(Box::new([EditValue::default(); 63])),
    })
    .write(Layout::Pc)
    .expect("the edit writes")
}

fn item(id: u32, equip: u8) -> ItemParam {
    ItemParam {
        item_id: id,
        name_id: 1,
        category2: u32::from(equip) | 0x0005_0000,
        price: 0,
        sort_no: 0,
        name_sort_no: 0,
        attack_status: 0,
        is_use_job: 0,
        flag: 0,
        icon_no: 0,
        is_use_lv: 0,
        category: 3,
        stack_max: 1,
        rank: 0,
        grade: 0,
        icon_col_no: 0,
        params: List(vec![]),
        vs_enemy: List(vec![]),
        weapon: None,
        protector: None,
    }
}

/// The item list: the arm armour (equipment category 6) and the sword (category 1).
fn items() -> Vec<u8> {
    let mut arm = item(ARM_ITEM, 6);
    arm.protector = Some(ProtectorParam {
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
        sex: 1,
        model_parts: 0,
        ele_slot: 0,
        equip_params: vec![],
    });
    let mut sword = item(SWORD_ITEM, 1);
    sword.weapon = Some(WeaponParam {
        model_tag_id: 309,
        power_rev: 0,
        chance: 0,
        defense: 0,
        magic_defense: 0,
        durability: 0,
        wep_category: 1,
        attack: 0,
        magic_attack: 0,
        shield_stagger: 0,
        weight: 0,
        max_hp_rev: 0,
        max_st_rev: 0,
        color_no: 0,
        sex: 0,
        model_parts: 0,
        ele_slot: 0,
        physical_type: 0,
        element_type: 0,
        equip_params: vec![],
    });
    ItemList::V58(Items {
        items: vec![arm, sword],
    })
    .write(Layout::Pc)
    .expect("the item list writes")
}

fn weapon_row(tag: u32, sex: u32, model: &str, montage: u64) -> CWeaponResTable {
    CWeaponResTable {
        m_tag: tag,
        arc_tag: ddon_client::Text::from(""),
        sex,
        mp_model_res: id("rModel", model),
        mp_model_res2: 0,
        mp_deform_weight_map_res: 0,
        mp_eff_res: 0,
        mp_snd_res: 0,
        mp_montage_res: montage,
        mp_montage_res2: 0,
    }
}

fn weapon_table() -> Vec<u8> {
    WeaponResTable::V9(Tbl2Body {
        head: (),
        records: vec![
            weapon_row(1, 1, ARMOUR, id("rDDOModelMontage", ARMOUR)),
            weapon_row(309, 0, SWORD, 0),
        ],
    })
    .write(Layout::Pc)
    .expect("the weapon table writes")
}

fn vector(values: [f32; 3]) -> Array<F32, 3> {
    Array(values.map(F32))
}

/// The primary weapon offsets: row 1 places a weapon at joint 1, moved by (1, 2, 3).
fn offsets() -> Vec<u8> {
    let row = |joint: i32, offset: [f32; 3]| CWeaponOffset {
        const_type: 0,
        jnt_no: joint,
        rot: vector([0.0; 3]),
        ofs: vector(offset),
        fat: F32(1.0),
        jnt_no_hold: 0,
        rot_hold: vector([0.0; 3]),
        ofs_hold: vector([0.0; 3]),
        fat_hold: F32(1.0),
        jnt_no_damage: 0,
        rot_damage: vector([0.0; 3]),
        ofs_damage: vector([0.0; 3]),
        fat_damage: F32(1.0),
        jnt_no_special: 0,
        rot_special: vector([0.0; 3]),
        ofs_special: vector([0.0; 3]),
        fat_special: F32(1.0),
    };
    WeaponOffset::V3(Tbl2Body {
        head: (),
        records: vec![row(0, [0.0; 3]), row(1, [1.0, 2.0, 3.0])],
    })
    .write(Layout::Pc)
    .expect("the offsets write")
}

fn table(lists: &[&[i16]]) -> PartsTable {
    PartsTable {
        lists: lists
            .iter()
            .map(|parts| PartList {
                parts: parts.to_vec(),
                end: -1,
            })
            .collect(),
    }
}

/// The body-part lists: list 3 the face, list 10 the hand, the others empty.
fn pl_parts() -> Vec<u8> {
    let mut lists: Vec<&[i16]> = vec![&[]; 21];
    lists[3] = &[1];
    lists[10] = &[7];
    PlPartsInfo::V1(table(&lists))
        .write(Layout::Pc)
        .expect("the lists write")
}

fn equip_parts() -> Vec<u8> {
    let lists: Vec<&[i16]> = vec![&[120], &[130], &[160], &[150], &[100], &[110], &[170]];
    EquipPartsInfo::V1(table(&lists))
        .write(Layout::Pc)
        .expect("the lists write")
}

/// The NPC's archive: the look's equipment, the sword in slot 1 and the arm armour in slot 6
/// as `fake` says, and its character edit.
fn npc_archive(fake: Fake) -> Vec<u8> {
    let equipped: Vec<u32> = (0..16)
        .map(|slot| match slot {
            1 if fake.sword => SWORD_ITEM,
            6 if fake.armour.is_some() => ARM_ITEM,
            _ => 0,
        })
        .collect();
    let ned = NpcEditData::V3(NpcEdit {
        equip: List(equipped),
        item: 0,
    })
    .write(Layout::Pc)
    .expect("the equipment writes");
    let edit_path = "obj\\np\\np400000\\edit\\n0005_00";
    archive(&[
        (edit_path, "rNpcEditData", ned),
        (edit_path, "rCharacterEdit", edit()),
    ])
}

/// The NPC ledger: NPC [`NPC`], sex 1.
fn ledger() -> Vec<u8> {
    let ledger = NpcLedgerList::V6(Ledger {
        items: List(vec![Item {
            npc_id: NPC,
            sex: 1,
            name_id: 0,
            class_name_id: 0,
            job_id: 0,
            finger: 0,
            voice_type: 0,
            unit_type: 0,
            unit_type_param: 0,
            institutions: List(vec![]),
        }]),
    })
    .write(Layout::Pc)
    .expect("the ledger writes");
    archive(&[("etc\\npc\\npc", "rNpcLedgerList", ledger)])
}

/// The base archive: the item list, the weapon resource table and the one-off NPCs' hair
/// palette, whose one record no edit of the rows picks.
fn base() -> Vec<u8> {
    let hair = CharacterEditModelPalette::V34(Tbl2Body {
        head: (),
        records: vec![CCharacterEditModelPalette {
            icon_no: 0,
            release_version: 0,
            flag: 0,
            uid: 1003,
            path: id("rModel", "obj\\hr\\hr101003\\model\\hr101003"),
            random: 0,
        }],
    })
    .write(Layout::Pc)
    .expect("the palette writes");
    archive(&[
        ("etc\\itemlist", "rItemList", items()),
        ("etc\\wepResTable", "rWeaponResTable", weapon_table()),
        (
            "obj\\pl\\pl000000\\edit\\palette\\np_one\\npc_one_hair",
            "rCharacterEditModelPalette",
            hair,
        ),
    ])
}

/// The human archive: the part lists, the primary weapon offsets and the body as `fake` says.
fn human(fake: Fake) -> Vec<u8> {
    let mut human = vec![
        (
            "obj\\pl\\pl000000\\param\\etc\\pl_parts",
            "rPlPartsInfo",
            pl_parts(),
        ),
        (
            "obj\\pl\\pl000000\\param\\etc\\equip_parts",
            "rEquipPartsInfo",
            equip_parts(),
        ),
        (
            "obj\\pl\\pl000000\\param\\weapon_offset\\primary",
            "rWeaponOffset",
            offsets(),
        ),
    ];
    if fake.body {
        human.push((BODY, "rModel", model_file(&[FACE, HAND], 0.0)));
    }
    archive(&human)
}

/// The equipment archive: the sword, and the arm armour with its montage as `fake` says.
fn armour(fake: Fake) -> Vec<u8> {
    let mut armor = vec![(SWORD, "rModel", model_file(&[0], 0.0))];
    if let Some(hide) = fake.armour {
        let montage = montage(3, &[], &[kind(&[])], &[Some(0)], &[hide]);
        let montage = ModelMontage::V10(montage)
            .write(Layout::Pc)
            .expect("the montage writes");
        armor.push((ARMOUR, "rModel", model_file(&[150], fake.armour_shift)));
        armor.push((ARMOUR, "rDDOModelMontage", montage));
    }
    archive(&armor)
}

/// The effect file whose input layout the models' vertices are in, written under `native`.
fn effect_file(native: &Path) {
    let mut effect = effect(&texcoord());
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    let shader = Shader::V33(effect)
        .write(Layout::Pc)
        .expect("the effect file writes");
    std::fs::create_dir_all(native.join("usershader")).expect("the folder is made");
    std::fs::write(native.join("usershader/DDOShaderPackage.mfx"), shader).expect("it writes");
}

/// The fake client's `rom` folder under `root`.
fn client(root: &Path, fake: Fake) -> std::path::PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(rom.join("npc")).expect("the folders are made");
    std::fs::write(rom.join("npc/n0005.arc"), npc_archive(fake)).expect("it writes");
    std::fs::write(rom.join("npc/npc_common.arc"), ledger()).expect("it writes");
    std::fs::write(rom.join("base.arc"), base()).expect("it writes");
    std::fs::write(rom.join("Human.arc"), human(fake)).expect("it writes");
    std::fs::write(rom.join("armor.arc"), armour(fake)).expect("it writes");
    effect_file(&root.join("nativePC"));
    rom
}

/// What a scene holds: its parts, the body's mesh nodes by part number, the joint nodes, and
/// the name of the node the weapon's attachment hangs under.
#[derive(Debug, PartialEq, Eq)]
struct Scene {
    parts: Vec<String>,
    body_parts: Vec<u64>,
    joints: usize,
    attached_under: Option<String>,
}

fn summary(document: &Value) -> Scene {
    let nodes = document["nodes"].as_array().cloned().unwrap_or_default();
    let meshes = document["meshes"].as_array().cloned().unwrap_or_default();
    let name = |node: &Value| node["name"].as_str().unwrap_or_default().to_owned();
    let parts = document["extras"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|part| part["name"].as_str().unwrap_or_default().to_owned())
        .collect();
    let body_parts = nodes
        .iter()
        .filter(|node| name(node).starts_with("body_"))
        .filter_map(|node| node["mesh"].as_u64())
        .filter_map(|mesh| meshes.get(usize::try_from(mesh).ok()?))
        .filter_map(|mesh| mesh["extras"]["parts_no"].as_u64())
        .collect();
    let joints = nodes
        .iter()
        .filter(|node| name(node).contains("/joint_"))
        .count();
    let attachment = nodes
        .iter()
        .position(|node| name(node).ends_with("/attachment"));
    let attached_under = attachment.and_then(|at| {
        nodes
            .iter()
            .find(|node| {
                node["children"].as_array().is_some_and(|children| {
                    children
                        .iter()
                        .any(|child| child.as_u64() == u64::try_from(at).ok())
                })
            })
            .map(name)
    });
    Scene {
        parts,
        body_parts,
        joints,
        attached_under,
    }
}

/// What `npc export` did: the scene it wrote, or its refusal (in a row, a part of it).
#[derive(Debug)]
enum Outcome {
    Written(Scene),
    Refused(String),
}

fn refused(named: &str) -> Outcome {
    Outcome::Refused(named.to_owned())
}

/// `npc export <npc>` of a fake client with `fake`.
fn export(fake: Fake, npc: u32) -> Outcome {
    let root = tempfile::tempdir().expect("a temporary folder");
    let rom = client(root.path(), fake);
    let context = Context {
        client_from_env: ClientFolder::resolve(Some(rom.into_os_string()), Path::is_dir),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let out = root.path().join("out");
    let args = [
        "ddon-client-explorer".to_owned(),
        "npc".to_owned(),
        "export".to_owned(),
        npc.to_string(),
        "--out".to_owned(),
        out.display().to_string(),
    ];
    let mut output = Vec::new();
    match run(args, &context, &mut output) {
        Ok(()) => {}
        Err(Failure::Refused(why)) => return Outcome::Refused(why),
        Err(other) => return Outcome::Refused(format!("{other}")),
    }
    let text = String::from_utf8(output).expect("UTF-8");
    assert!(
        text.lines().any(|line| line.starts_with("completeness\t")),
        "{text}"
    );
    let document = std::fs::read(out.join("n0005_00.gltf")).expect("the scene is written");
    Outcome::Written(summary(
        &serde_json::from_slice(&document).expect("the scene reads"),
    ))
}

/// A scene of `parts`, whose body draws `body_parts`, with `joints` joint nodes, a weapon
/// attached under the node `attached_under`.
fn scene(
    parts: &[&str],
    body_parts: &[u64],
    joints: usize,
    attached_under: Option<&str>,
) -> Outcome {
    Outcome::Written(Scene {
        parts: parts.iter().map(|part| (*part).to_owned()).collect(),
        body_parts: body_parts.to_vec(),
        joints,
        attached_under: attached_under.map(str::to_owned),
    })
}

const ARMOURED: Fake = Fake {
    armour: Some(0),
    ..BODY_ONLY
};
const HIDING: Fake = Fake {
    armour: Some(HIDE_HAND),
    ..BODY_ONLY
};
const BENT: Fake = Fake {
    armour: Some(0),
    armour_shift: 0.5,
    ..BODY_ONLY
};
const ARMED: Fake = Fake {
    sword: true,
    ..BODY_ONLY
};
const NO_BODY: Fake = Fake {
    body: false,
    ..BODY_ONLY
};

#[rstest]
#[case::one_part(BODY_ONLY, NPC, scene(&["body_pl000000_01"], &[1, 7], 2, None))]
#[case::two_parts_on_one_skeleton(ARMOURED, NPC, scene(&["body_pl000000_01", "armorarm_aa200000_00"], &[1, 7], 2, None))]
#[case::a_part_hidden_by_a_hide_word(HIDING, NPC, scene(&["body_pl000000_01", "armorarm_aa200000_00"], &[1], 2, None))]
#[case::a_weapon_attached(ARMED, NPC, scene(&["body_pl000000_01", "wepmain_wp300014"], &[1, 7], 4, Some("body_pl000000_01/joint_1")))]
#[case::a_joint_off_the_skeleton(
    BENT,
    NPC,
    refused("joint 1's matrix differs from the skeleton's")
)]
#[case::an_unknown_npc(BODY_ONLY, 6, refused("NPC 6: the NPC ledger"))]
#[case::a_missing_part(NO_BODY, NPC, refused("obj\\pl\\pl000000\\model\\pl000000_01.mod"))]
fn npc_export_writes_the_look_as_the_game_draws_it(
    #[case] fake: Fake,
    #[case] npc: u32,
    #[case] expected: Outcome,
) {
    match (export(fake, npc), expected) {
        (Outcome::Written(got), Outcome::Written(expected)) => assert_eq!(got, expected),
        (Outcome::Refused(why), Outcome::Refused(named)) => {
            assert!(why.contains(&named), "{why}");
        }
        (got, expected) => assert_eq!(format!("{got:?}"), format!("{expected:?}")),
    }
}
