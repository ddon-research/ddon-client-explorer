//! The classes of leading record tables (rArchiveListArray, rRigidBody, rSoundDirectionalSet,
//! rSoundCurveSet, rStaminaDecTbl, rNpcLedgerList, rSoundBossBgm, rAbilityList,
//! rMagicCommandList): their files are counted by version status, an object's archive is named
//! through the archive lists, which write back, and the sound curve sets, a rigid body file, a
//! job's stamina table, the NPC ledger, the boss music, the abilities and the chant commands are
//! each read from a named file and written back.

use crate::support::{FamilyInfo, rom, shown};
use ddon_schema::Layout;
use ddon_schema::ability_list::AbilityList;
use ddon_schema::archive_list::{ArchiveListArray, tag_id, target_tag_no};
use ddon_schema::core::Resource;
use ddon_schema::magic_command::MagicCommandList;
use ddon_schema::npc_ledger_list::NpcLedgerList;
use ddon_schema::sound_boss_bgm::SoundBossBgm;
use ddon_schema::stamina_dec_tbl::StaminaDecTbl;

// The classes, counted by version status; the stamina table, the ledger, the boss music, the
// abilities and the chant commands cross to the PS4 and back.
pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &[
        "rArchiveListArray",
        "rRigidBody",
        "rSoundDirectionalSet",
        "rSoundCurveSet",
        "rStaminaDecTbl",
        "rNpcLedgerList",
        "rSoundBossBgm",
        "rAbilityList",
    ],
    same_crossed: &[
        "rStaminaDecTbl",
        "rNpcLedgerList",
        "rSoundBossBgm",
        "rAbilityList",
        "rMagicCommandList",
    ],
    ..FamilyInfo::NONE
};

/// The objects whose archives the lists name, each its `om` name.
const OBJECTS: [&str; 2] = ["om522750", "om502092"];

#[test]
fn an_object_s_archive_is_named_by_its_archive_list() {
    let Some(rom) = rom() else {
        return;
    };
    for object in OBJECTS {
        let tag = tag_id(object);
        let path = rom.join(format!("ala/ala/{:02x}.ala", target_tag_no(tag)));
        let Ok(bytes) = crate::support::read(&path) else {
            eprintln!("conformance: tables: {object}: unavailable, no {}", path.display());
            continue;
        };
        let model = ArchiveListArray::read(&bytes, Layout::Pc).expect("the list reads");
        let list = model.list().expect("a version 11 list");
        let Some(found) = list.tag(tag) else {
            eprintln!(
                "conformance: tables: {object}: tag {tag:#010x} not in {} ({} tags)",
                shown(&path, &rom),
                list.tags.len()
            );
            continue;
        };
        let arc_path = list.arc_path(found).expect("the tag names a path");
        eprintln!(
            "conformance: tables: {object}: tag {tag:#010x} in {} ({} tags): {}, group {}, \
             type {}, {} nodes",
            shown(&path, &rom),
            list.tags.len(),
            String::from_utf8_lossy(arc_path.as_bytes()),
            found.group,
            found.kind,
            found.node_num
        );
        assert_eq!(
            list.nodes(found).len(),
            usize::try_from(found.node_num).expect("a usize")
        );
        assert_eq!(model.write(Layout::Pc), Ok(bytes), "{object}: writes back");
    }
}

#[test]
fn the_sound_curve_sets_give_their_elements_and_write_back() {
    use ddon_schema::sound_set::{SoundCurveSet, SoundDirectionalSet};
    let Some(rom) = rom() else {
        return;
    };
    let read = |file: &str| crate::support::read(rom.join(file)).expect("reads");
    let bytes = read("sound/sound_common/sound/set/cv/snd_int_di_set.sdsr");
    let model = SoundDirectionalSet::read(&bytes, Layout::Pc).expect("reads");
    let set = match &model {
        SoundDirectionalSet::V2(set) => Some(set),
        SoundDirectionalSet::Unknown { .. } => None,
    }
    .expect("version 2");
    // Eight curves of nine elements, the sixth curve holding two; the first element's value
    // is 1.
    let counts: Vec<u32> = set.curves.iter().map(|curve| curve.element_num).collect();
    assert_eq!(counts, [1, 1, 1, 1, 1, 2, 1, 1]);
    assert_eq!(set.elements.len(), 9);
    assert_eq!(set.elements.first().map(|element| element.value), Some(1.0));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("sound/sound_common/sound/set/cv/snd_int_cv_set.scsr");
    let model = SoundCurveSet::read(&bytes, Layout::Pc).expect("reads");
    let set = match &model {
        SoundCurveSet::V2(set) => Some(set),
        SoundCurveSet::Unknown { .. } => None,
    }
    .expect("version 2");
    // 11,120 lists over 291 curves of 351 elements.
    let elements: usize = set.curves.iter().map(|curve| curve.elements.len()).sum();
    assert_eq!(
        (set.lists.len(), set.curves.len(), elements),
        (11_120, 291, 351)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_rigid_body_file_gives_each_geometry_s_parameters_and_writes_back() {
    use ddon_schema::rigid_body::RigidBody;
    let Some(rom) = rom() else {
        return;
    };
    let file = "om/om513000/obj/om/om513000/etc/om513000.rbd";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = RigidBody::read(&bytes, Layout::Pc).expect("reads");
    let bodies = model.bodies().expect("the season 2 version");
    // One rigid body with two geometries, of types 9 and 5: seven parameters and four.
    let kinds: Vec<i16> = bodies.geometries.iter().map(|g| g.kind).collect();
    let counts: Vec<usize> = bodies.parameters.iter().map(|p| p.values.len()).collect();
    assert_eq!((bodies.rigid_bodies.len(), kinds, counts), (1, vec![9, 5], vec![7, 4]));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_jobs_stamina_table_gives_its_lists_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "job01/obj/pl/pl000000/param/stamina/job01.sdt";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = StaminaDecTbl::read(&bytes, Layout::Pc).expect("reads");
    let lists = match &model {
        StaminaDecTbl::V5(table) => Some(&table.lists.0),
        StaminaDecTbl::Unknown { .. } => None,
    };
    // 21 lists, the second of stamina type 3, one time, with the amounts 0 and 100.
    assert_eq!(lists.map(Vec::len), Some(21));
    let second = lists.and_then(|lists| lists.get(1)).map(|list| {
        let amounts: Vec<f32> = list.params.iter().map(|param| param.stamina.0).collect();
        (list.stamina_type, list.c_type, amounts)
    });
    assert_eq!(second, Some((3, 1, vec![0.0, 100.0])));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_npc_ledger_gives_its_npcs_and_writes_back() {
    let Some(rom) = rom() else {
        return;
    };
    let file = "npc/npc_common/etc/npc/npc.nll";
    let bytes = crate::support::read(rom.join(file)).expect("reads");
    let model = NpcLedgerList::read(&bytes, Layout::Pc).expect("reads");
    let items = match &model {
        NpcLedgerList::V6(ledger) | NpcLedgerList::V4(ledger) => Some(&ledger.items.0),
        NpcLedgerList::Unknown { .. } => None,
    };
    // 704 NPCs, the first with the id 1 and three institutions, the first of them 18.
    assert_eq!(items.map(Vec::len), Some(704));
    let first = items.and_then(|items| items.first()).map(|item| {
        let institutions = &item.institutions.0;
        let first = institutions.first().map(|institution| institution.institution_id);
        (item.npc_id, institutions.len(), first)
    });
    assert_eq!(first, Some((1, 3, Some(18))));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_float_table_and_the_language_converter_give_their_records_and_write_back() {
    use ddon_schema::free_f32_tbl::FreeF32Tbl;
    use ddon_schema::language_res_id::LanguageResIdConverter;
    let Some(rom) = rom() else {
        return;
    };
    let bytes = crate::support::read(rom.join("game_common/pw/pw_info.f2p")).expect("reads");
    let model = FreeF32Tbl::read(&bytes, Layout::Pc).expect("reads");
    let counts = match &model {
        FreeF32Tbl::V2(table) => Some((table.tags.0.len(), table.values.len())),
        FreeF32Tbl::Unknown { .. } => None,
    };
    // 92 tags over 120 floats.
    assert_eq!(counts, Some((92, 120)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = crate::support::read(rom.join("lng_jpn/lng/lng_jpn.lrc")).expect("reads");
    let model = LanguageResIdConverter::read(&bytes, Layout::Pc).expect("reads");
    let resources = match &model {
        LanguageResIdConverter::V1(converter) => converter.resources.len(),
        LanguageResIdConverter::Unknown { .. } => 0,
    };
    assert_eq!(resources, 33_717);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_npc_motion_and_talk_lists_give_their_records_and_write_back() {
    use ddon_schema::emote_group::EmoteGroup;
    use ddon_schema::npc_emo_my_room::NpcEmoMyRoom;
    use ddon_schema::npc_mot_my_room::NpcMotMyRoom;
    use ddon_schema::npc_motion_set::NpcMotionSet;
    use ddon_schema::partner_pawn_talk::PartnerPawnTalk;
    let Some(rom) = rom() else {
        return;
    };
    let read = |file: &str| crate::support::read(rom.join(file)).expect("reads");
    let bytes = read("MyRoom/etc/npc/EmoteGroup.peg");
    let model = EmoteGroup::read(&bytes, Layout::Pc).expect("reads");
    let groups: Vec<usize> = match &model {
        EmoteGroup::V1(groups) => groups.groups.iter().map(|g| g.emotes.0.len()).collect(),
        EmoteGroup::Unknown { .. } => vec![],
    };
    // 61 groups of 366 emotes; the first holds four.
    assert_eq!(
        (groups.len(), groups.iter().sum::<usize>(), groups.first()),
        (61, 366, Some(&4))
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("MyRoom/etc/npc/NPCEmoMyRoom.nem");
    let model = NpcEmoMyRoom::read(&bytes, Layout::Pc).expect("reads");
    let emotes = match &model {
        NpcEmoMyRoom::V2(emotes) => emotes.emotes.len(),
        NpcEmoMyRoom::Unknown { .. } => 0,
    };
    assert_eq!(emotes, 70);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("MyRoom/etc/npc/NPCMotMyRoom.nmm");
    let model = NpcMotMyRoom::read(&bytes, Layout::Pc).expect("reads");
    let sets: Vec<usize> = match &model {
        NpcMotMyRoom::V4(sets) => sets.sets.iter().map(|s| s.motions.0.len()).collect(),
        NpcMotMyRoom::Unknown { .. } => vec![],
    };
    // 21 sets of 142 motions.
    assert_eq!((sets.len(), sets.iter().sum::<usize>()), (21, 142));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let s2 = ddon_schema::core::ReadContext::new(ddon_schema::ClientBuild {
        platform: ddon_schema::Platform::Pc,
        number: ddon_schema::BuildNumber::new(2_030_004),
    });
    let bytes = read("game_common/etc/npc/NPCMotSet.nms");
    let model = NpcMotionSet::read(&bytes, s2).expect("reads");
    let first = match &model {
        NpcMotionSet::V14(types) => types.types.0.first().map(|sets| sets.sets.len()),
        NpcMotionSet::V14S1(_) | NpcMotionSet::Unknown { .. } => None,
    };
    // The first type holds 128 sets.
    assert_eq!(first, Some(128));
    assert_eq!(model.write(s2), Ok(bytes));
    let bytes = read("MyRoom/etc/npc/PartnerPawnTalk.ppt");
    let model = PartnerPawnTalk::read(&bytes, Layout::Pc).expect("reads");
    let groups: Vec<usize> = match &model {
        PartnerPawnTalk::V1(groups) => groups.groups.iter().map(|g| g.talks.0.len()).collect(),
        PartnerPawnTalk::Unknown { .. } => vec![],
    };
    // Six groups of 159 talks; the first holds twelve.
    assert_eq!(
        (groups.len(), groups.iter().sum::<usize>(), groups.first()),
        (6, 159, Some(&12))
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn the_boss_music_the_abilities_and_the_chant_commands_give_their_records_and_write_back() {
    let Some(rom) = rom() else {
        return;
    };
    let read = |file: &str| crate::support::read(rom.join(file)).expect("reads");
    let bytes = read("sound/sound_game_common/sound/stream/bgm/bgm_battle/sound_boss_bgm.sbb");
    let model = SoundBossBgm::read(&bytes, Layout::Pc).expect("reads");
    let bgms = match &model {
        SoundBossBgm::V1(bgms) => bgms.bgms.0.len(),
        SoundBossBgm::Unknown { .. } => 0,
    };
    assert_eq!(bgms, 172);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("base/obj/pl/pl000000/param/etc/abilityinfo.abl");
    let model = AbilityList::read(&bytes, Layout::Pc).expect("reads");
    let counts = match &model {
        AbilityList::V8(list) => {
            let params = list.abilities.0.iter().flat_map(|a| &a.params.0);
            let levels: usize = params.clone().map(|p| p.data.0.len()).sum();
            Some((list.buffer_need_size, list.abilities.0.len(), params.count(), levels))
        }
        AbilityList::Unknown { .. } => None,
    };
    // 461 abilities of 598 parameters and 3,523 level values, in a buffer of 98,728 bytes.
    assert_eq!(counts, Some((98_728, 461, 598, 3_523)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("job06/obj/pl/pl000000/param/chantcommand/chantcommand.mgcc");
    let model = MagicCommandList::read(&bytes, Layout::Pc).expect("reads");
    assert_eq!(model.lists.0.len(), 27);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
