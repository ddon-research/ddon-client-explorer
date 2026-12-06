//! The fake client folder `npc export` reads: the NPC ledger, one look's equipment and edit
//! files, the item list and the weapon resource table, the hair palette, the part lists, the
//! weapon offsets, the face joint presets, a body of two parts on two joints, an arm armour on
//! the same joints with its montage, a sword and a shield.

use crate::montage_builder::{kind, montage};
use ddon_client::Layout;
use ddon_client::character_edit::{CharacterEdit, EditParam, EditValue, EditValues, VALUE_NAMES};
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
    CCharacterEditModelPalette, CCharacterEditMuscle, CFacialEditJointPreset, CWeaponOffset,
    CWeaponResTable, CharacterEditModelPalette, CharacterEditMuscle, FacialEditJointPreset,
    Tbl2Body, WeaponOffset, WeaponResTable,
};
use ddon_client_test::fixture::model::{Extra, effect, element, extra, model};
use std::path::Path;

/// The NPC the ledger holds.
pub(crate) const NPC: u32 = 5;
/// The models' and montage's paths.
const BODY: &str = "obj\\pl\\pl000000\\model\\pl000000_01";
const ARMOUR: &str = "obj\\aa\\aa200000\\model\\aa200000_00";
const SWORD: &str = "obj\\wp\\wp300014\\model\\wp300014";
const SHIELD: &str = "obj\\wp\\wp301010\\model\\wp301010";
/// The items: an arm armour of model tag 1, a sword of tag 309, weapon category 1, and a
/// shield of tag 310, weapon category 2.
const ARM_ITEM: u32 = 10119;
const SWORD_ITEM: u32 = 10104;
const SHIELD_ITEM: u32 = 10105;
/// The body's parts: the face (list 3) and the hand (list 10).
const FACE: u16 = 1;
const HAND: u16 = 7;
/// The hide word's bit of the hand's list.
pub(crate) const HIDE_HAND: u32 = 0x400;

fn class(name: &str) -> u32 {
    ddon_client::dti::type_id_of_class(name).expect("a class the DTI table holds")
}

fn id(class_name: &str, path: &str) -> u64 {
    ResPathId::of(class(class_name), path.as_bytes()).0
}

/// A resource archive of `entries`, each a path, a class and its content.
pub(crate) fn archive(entries: &[(&str, &str, Vec<u8>)]) -> Vec<u8> {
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
pub(crate) struct Fake {
    /// The body model, or none.
    pub(crate) body: bool,
    /// The arm armour, with its montage's hide word.
    pub(crate) armour: Option<u32>,
    /// How far the armour's joint 1 lies from the body's along X.
    pub(crate) armour_shift: f32,
    pub(crate) sword: bool,
    pub(crate) shield: bool,
    /// The sword's row's `mRot`, in degrees.
    pub(crate) sword_rotation: [f32; 3],
    /// The body's joint 1's number.
    pub(crate) joint: u8,
    /// The edit's `mEyePresetNo`; the client holds eye preset 0 alone.
    pub(crate) eye_preset: i32,
    /// The edit's `mHitai`.
    pub(crate) forehead: f32,
    /// The edit's `mHeight` and `mHeadSize`.
    pub(crate) height: f32,
    pub(crate) head_size: f32,
}

pub(crate) const BODY_ONLY: Fake = Fake {
    body: true,
    armour: None,
    armour_shift: 0.0,
    sword: false,
    shield: false,
    sword_rotation: [0.0; 3],
    joint: 1,
    eye_preset: 0,
    forehead: 0.0,
    height: 180.0,
    head_size: 1.0,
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
pub(crate) fn model_file(parts: &[u16], shift: f32, joint: u8) -> Vec<u8> {
    let mut model = model(&texcoord(), 2);
    model.joints[1].local[12] += shift;
    model.joints[1].no = joint;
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

/// The sliders at a body edit that leaves every joint as it is, each named one at `value`; the
/// height rates at 0.5.
fn neutral(set: &[(&str, f32)]) -> EditValues {
    let mut values = EditValues(Box::new([EditValue::default(); 63]));
    let ones = [
        "mHeadSize",
        "mNeckScale",
        "mUpperBodyScaleX",
        "mUpperBodyScaleZ",
        "mBellySize",
        "mTeatScale",
        "mTekubiSize",
        "mArmScaleYZ",
    ];
    let rates = [
        "mHeightScaleArmRateP",
        "mHeightScaleArmRateM",
        "mHeightScaleLegRateP",
        "mHeightScaleLegRateM",
        "mHeightScaleBodyRateP",
        "mHeightScaleBodyRateM",
        "mHeadRateP",
        "mHeadRateM",
    ];
    let named = ones
        .iter()
        .map(|name| (*name, 1.0))
        .chain(rates.iter().map(|name| (*name, 0.5)))
        .chain([("mHeight", 180.0)])
        .chain(set.iter().copied());
    for (name, value) in named {
        let index = VALUE_NAMES
            .iter()
            .position(|member| *member == name)
            .expect("a slider");
        values.0[index].value = F32(value);
    }
    values
}

fn edit(fake: Fake) -> Vec<u8> {
    edit_file(
        neutral(&[
            ("mHitai", fake.forehead),
            ("mHeight", fake.height),
            ("mHeadSize", fake.head_size),
        ]),
        fake.eye_preset,
    )
}

/// An edit file of `values`, female, naming eye preset `eye_preset`.
fn edit_file(values: EditValues, eye_preset: i32) -> Vec<u8> {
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
        eye_preset_no: eye_preset,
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

/// A weapon item of `model_tag` and `category`.
fn weapon_item(id: u32, model_tag: u32, category: u8) -> ItemParam {
    let mut weapon = item(id, category);
    weapon.weapon = Some(WeaponParam {
        model_tag_id: model_tag,
        power_rev: 0,
        chance: 0,
        defense: 0,
        magic_defense: 0,
        durability: 0,
        wep_category: category,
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
    weapon
}

/// The item list: the arm armour (equipment category 6), the sword (category 1) and the shield
/// (category 2).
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
    ItemList::V58(Items {
        items: vec![
            arm,
            weapon_item(SWORD_ITEM, 309, 1),
            weapon_item(SHIELD_ITEM, 310, 2),
        ],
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
            weapon_row(310, 0, SHIELD, 0),
        ],
    })
    .write(Layout::Pc)
    .expect("the weapon table writes")
}

fn vector(values: [f32; 3]) -> Array<F32, 3> {
    Array(values.map(F32))
}

/// The primary weapon offsets: row 1 places a weapon at joint 1, moved by (1, 2, 3) and turned
/// by `rotation`; row 2 at joint 0, moved by (4, 5, 6).
fn offsets(rotation: [f32; 3]) -> Vec<u8> {
    let row = |joint: i32, rotation: [f32; 3], offset: [f32; 3]| CWeaponOffset {
        const_type: 0,
        jnt_no: joint,
        rot: vector(rotation),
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
        records: vec![
            row(0, [0.0; 3], [0.0; 3]),
            row(1, rotation, [1.0, 2.0, 3.0]),
            row(0, [0.0; 3], [4.0, 5.0, 6.0]),
        ],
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

/// The NPC's archive: the look's equipment, the sword in slot 1, the shield in slot 2 and the
/// arm armour in slot 6 as `fake` says, and its character edit.
fn npc_archive(fake: Fake) -> Vec<u8> {
    let equipped: Vec<u32> = (0..16)
        .map(|slot| match slot {
            1 if fake.sword => SWORD_ITEM,
            2 if fake.shield => SHIELD_ITEM,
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
        (edit_path, "rCharacterEdit", edit(fake)),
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
            offsets(fake.sword_rotation),
        ),
    ];
    if fake.body {
        human.push((BODY, "rModel", model_file(&[FACE, HAND], 0.0, fake.joint)));
    }
    archive(&human)
}

/// A face joint preset of `count` records, each at the origin, unturned and unscaled.
fn face_preset(count: usize) -> Vec<u8> {
    let record = CFacialEditJointPreset {
        jnt_no: 0,
        trans: vector([0.0; 3]),
        rot: vector([0.0; 3]),
        scale: vector([1.0; 3]),
    };
    FacialEditJointPreset::V256(Tbl2Body {
        head: (),
        records: vec![record; count],
    })
    .write(Layout::Pc)
    .expect("the preset writes")
}

/// A muscle table of 22 records that change no joint.
fn muscle() -> Vec<u8> {
    let record = CCharacterEditMuscle {
        fat_p: vector([1.0; 3]),
        fat_m: vector([1.0; 3]),
        muscle: vector([1.0; 3]),
    };
    CharacterEditMuscle::V256(Tbl2Body {
        head: (),
        records: vec![record; 22],
    })
    .write(Layout::Pc)
    .expect("the muscle table writes")
}

/// The face presets: the normal face, and eye, nose and mouth preset 0, each the normal face;
/// and the female body preset and muscle table.
fn presets() -> Vec<u8> {
    let path = |stem: &str| format!("obj\\pl\\pl000000\\edit\\preset\\face\\{stem}");
    let body = |stem: &str| format!("obj\\pl\\pl000000\\edit\\preset\\body\\{stem}");
    let class = "rFacialEditJointPreset";
    archive(&[
        (&path("facial_normal_joint"), class, face_preset(65)),
        (&path("eye0"), class, face_preset(18)),
        (&path("nose0"), class, face_preset(7)),
        (&path("mouth0"), class, face_preset(16)),
        (
            &body("human_f_preset"),
            "rCharacterEdit",
            edit_file(neutral(&[]), 0),
        ),
        (&body("human_f_muscle"), "rCharacterEditMuscle", muscle()),
    ])
}

/// The equipment archive: the sword, the shield, and the arm armour with its montage as `fake`
/// says.
fn armour(fake: Fake) -> Vec<u8> {
    let mut armor = vec![
        (SWORD, "rModel", model_file(&[0], 0.0, 1)),
        (SHIELD, "rModel", model_file(&[0], 0.0, 1)),
    ];
    if let Some(hide) = fake.armour {
        let montage = montage(3, &[], &[kind(&[])], &[Some(0)], &[hide]);
        let montage = ModelMontage::V10(montage)
            .write(Layout::Pc)
            .expect("the montage writes");
        armor.push((ARMOUR, "rModel", model_file(&[150], fake.armour_shift, 1)));
        armor.push((ARMOUR, "rDDOModelMontage", montage));
    }
    archive(&armor)
}

/// The effect file whose input layout the models' vertices are in, written under `native`.
pub(crate) fn effect_file(native: &Path) {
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
pub(crate) fn client(root: &Path, fake: Fake) -> std::path::PathBuf {
    let rom = root.join("nativePC/rom");
    std::fs::create_dir_all(rom.join("npc")).expect("the folders are made");
    std::fs::write(rom.join("npc/n0005.arc"), npc_archive(fake)).expect("it writes");
    std::fs::write(rom.join("npc/npc_common.arc"), ledger()).expect("it writes");
    std::fs::write(rom.join("base.arc"), base()).expect("it writes");
    std::fs::write(rom.join("Human.arc"), human(fake)).expect("it writes");
    std::fs::write(rom.join("armor.arc"), armour(fake)).expect("it writes");
    std::fs::write(rom.join("character_edit_common.arc"), presets()).expect("it writes");
    effect_file(&root.join("nativePC"));
    rom
}
