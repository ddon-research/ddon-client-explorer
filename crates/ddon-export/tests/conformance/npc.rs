//! Conformance tests for NPC exports, shading defaults/variants, enemy-backed NPCs, and motion
//! discovery.

use crate::support::ddon_client_fs::{EFFECT_FILE, FsSource};
use crate::support::{PC, archive_names, rom};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::index::ArchiveIndex;
use ddon_client::material::{EffectNames, Material};
use ddon_client::model::ModelFile;
use ddon_client::npc_ledger_list::NpcLedgerList;
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::shader::Shader;
use ddon_export::model::{Container, Source as ModelSource, TextureLookup, export as export_model};
use ddon_export::npc::{
    NpcBacking, Source as NpcSource, available_looks, backing, export as export_npc, inspect,
    motions_for_npc,
};
use gltf::Gltf;

const FEMALE_SOLDIER: u32 = 538;
const SKELETON_NPC: u32 = 525;
const STAGE_301_ROOM: &str = "stage/st0301/st0301/scr/rm/rm000/model/rm000_02_md00";

#[test]
fn female_soldier_and_stage_301_have_no_phantom_emissive_or_disabled_specular() {
    let Some(rom) = rom() else {
        return;
    };
    let native = rom.parent().expect("rom's parent");
    let eff_bytes = crate::support::read(native.join(EFFECT_FILE)).expect("effect");
    let shader = Shader::read(&eff_bytes, Layout::Pc).expect("shader");
    let effect = shader.effect().expect("effect v33");

    let cipher = Cipher::pc().expect("cipher");
    let source = FsSource::archives(&rom);
    let index = ArchiveIndex::build(&source, &archive_names(&rom), &cipher, PC);

    // Female Soldier 538: body, hair, armor, and weapons (default + all color variants).
    let npc_src = NpcSource {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect,
        layout: Layout::Pc,
    };
    let exported = export_npc(&npc_src, FEMALE_SOLDIER, 0).expect("NPC 538 exports");
    assert!(!exported.parts.is_empty());
    for part in &exported.parts {
        let gltf = Gltf::from_slice(&part.model.document).expect("valid part glTF");
        for mat in gltf.materials() {
            assert_eq!(
                mat.emissive_factor(),
                [0.0, 0.0, 0.0],
                "NPC {FEMALE_SOLDIER} part {} material {:?} had non-zero emissive",
                part.label,
                mat.name()
            );
        }
    }

    // Stage 301 room model: rm000_02_md00.
    let room_stem = rom.join(STAGE_301_ROOM);
    let mod_bytes = crate::support::read(room_stem.with_extension("mod")).expect("room mod");
    let model = match ModelFile::read(&mod_bytes, Layout::Pc).expect("room mod reads") {
        ModelFile::V210(model) => Some(model),
        ModelFile::Unknown { .. } => None,
    }
    .expect("version 210 room model");
    let mrl_bytes = crate::support::read(room_stem.with_extension("mrl")).expect("room mrl");
    let materials = match Material::read(&mrl_bytes, Layout::Pc).expect("room mrl reads") {
        Material::V34(materials) => Some(materials),
        Material::Unknown { .. } => None,
    }
    .expect("version 34 room mrl");
    let no_tex = |_: &str| {
        TextureLookup::from(Err(ddon_client::resolve::LookupError::Missing(
            "not read here".to_owned(),
        )))
    };
    let model_src = ModelSource {
        model: &model,
        layout: Layout::Pc,
        effect,
        materials: Some(&materials),
        texture: &no_tex,
    };
    let room = export_model(&model_src, Container::Glb, "rm000_02_md00").expect("room exports");
    let room_gltf = Gltf::from_slice(&room.document).expect("valid room glTF");
    let names = EffectNames::new(effect);
    for (slot, mat) in room_gltf.materials().enumerate() {
        assert_eq!(
            mat.emissive_factor(),
            [0.0, 0.0, 0.0],
            "Stage 301 slot {slot} ({:?}) had non-zero emissive",
            mat.name()
        );
        if let Some(mrl_idx) = room.sidecar.materials.get(slot).and_then(|m| m.material)
            && let Ok(named) = materials.named(mrl_idx, &names)
            && named.functions.get("FSpecular").map(String::as_str) == Some("FSpecularDisable")
        {
            assert!(
                mat.specular().is_none(),
                "Stage 301 slot {slot} has FSpecularDisable but exported specular"
            );
            assert_eq!(mat.pbr_metallic_roughness().roughness_factor(), 1.0);
        }
    }
}

#[test]
fn enemy_backed_npcs_and_motion_discovery_resolve_cleanly() {
    let Some(rom) = rom() else {
        return;
    };
    let native = rom.parent().expect("rom's parent");
    let eff_bytes = crate::support::read(native.join(EFFECT_FILE)).expect("effect");
    let shader = Shader::read(&eff_bytes, Layout::Pc).expect("shader");
    let effect = shader.effect().expect("effect v33");

    let cipher = Cipher::pc().expect("cipher");
    let source = FsSource::archives(&rom);
    let index = ArchiveIndex::build(&source, &archive_names(&rom), &cipher, PC);
    let resolver = Resolver {
        native: Some(&source),
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        }),
        ..Resolver::default()
    };

    let ledger_key = ResourceKey::of_class("rNpcLedgerList", "etc\\npc\\npc").expect("key");
    let ledger_bytes = resolver.lookup(&ledger_key).bytes.expect("npc.nll");
    let ledger = match NpcLedgerList::read(&ledger_bytes, Layout::Pc).expect("npc.nll reads") {
        NpcLedgerList::V6(ledger) | NpcLedgerList::V4(ledger) => Some(ledger),
        NpcLedgerList::Unknown { .. } => None,
    }
    .expect("version 6 npc.nll");
    let enemy_npcs: Vec<_> = ledger
        .items
        .0
        .iter()
        .filter(|item| item.unit_type == 3)
        .collect();
    assert_eq!(enemy_npcs.len(), 22);

    for item in &enemy_npcs {
        let kind = backing(&index, &source, &cipher, Layout::Pc, item.npc_id)
            .expect("enemy-backed NPC resolves backing");
        assert_eq!(
            kind,
            NpcBacking::Enemy {
                enemy_id: item.unit_type_param,
                spawn_count: match &kind {
                    NpcBacking::Enemy { spawn_count, .. } => *spawn_count,
                    NpcBacking::Character { .. } => 0,
                },
            }
        );
        let looks = available_looks(&index, &source, &cipher, Layout::Pc, item.npc_id)
            .expect("available_looks");
        assert!(!looks.is_empty(), "NPC {} has no looks", item.npc_id);
        let resolved = inspect(&index, &source, &cipher, Layout::Pc, item.npc_id, 0)
            .expect("inspects enemy-backed NPC");
        assert_eq!(resolved.name, format!("n{:04}_00", item.npc_id));
    }

    // Export Skeleton 525 (em010300) and check motions.
    let npc_src = NpcSource {
        index: &index,
        source: &source,
        cipher: &cipher,
        effect,
        layout: Layout::Pc,
    };
    let skeleton = export_npc(&npc_src, SKELETON_NPC, 0).expect("Skeleton 525 exports");
    assert_eq!(skeleton.name, "n0525_00");
    assert_eq!(skeleton.parts.len(), 1);
    assert_eq!(skeleton.parts[0].label, "em010300");
    Gltf::from_slice(&skeleton.scene).expect("valid Skeleton 525 scene");

    let skel_motions = motions_for_npc(&index, &source, &cipher, Layout::Pc, SKELETON_NPC)
        .expect("Skeleton 525 motions");
    assert_ne!(skel_motions.first(), None);
    assert!(
        skel_motions
            .iter()
            .all(|m| m.archive.eq_ignore_ascii_case("EM/EM010300.arc"))
    );

    let soldier_motions = motions_for_npc(&index, &source, &cipher, Layout::Pc, FEMALE_SOLDIER)
        .expect("Female Soldier motions");
    assert_ne!(soldier_motions.first(), None);
    assert_eq!(soldier_motions[0].label, "np400000_co");

    let npc13_motions =
        motions_for_npc(&index, &source, &cipher, Layout::Pc, 13).expect("NPC 13 motions");
    assert_eq!(npc13_motions[0].label, "n0013");
}
