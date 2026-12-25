//! Enemy archive and parameter file resolution.

use super::super::archived::{ArchiveLists, same_archive};
use super::{File, Files, entry_of, file, push_entry, read_res, summed};
use crate::{content::Records, tree::Tree};
use ddon_client::core::{JAMCRC, Resource};
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::tbl2::{EmBaseInfoSv, HumanEnemyParam, NamedParam};
use ddon_client::{archive_list::ArchiveListArray, char_param_enemy::CharParamEnemy, enemy};

pub(super) fn enemy_files(records: &Records, tree: &Tree, id: &str) -> Result<Files, String> {
    let number = id
        .strip_prefix("0x")
        .and_then(|d| u32::from_str_radix(d, 16).ok())
        .ok_or_else(|| format!("{id}: not an enemy's id"))?;
    let name = enemy::archive_name(number);
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, &ArchiveLists::list_path(&name))
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let origin_entry = records
        .resolver()
        .lookup(&key)
        .origin
        .as_ref()
        .and_then(|o| entry_of(tree, o));
    let mut files = vec![file(format!("archive list {key}"), origin_entry)];
    let tagged = ArchiveLists::new(records).archive(&name)?;
    for res in tagged.nodes.iter().map(|node| {
        let kind = enemy::RESOURCE_NAMES
            .iter()
            .position(|e| JAMCRC.checksum(e.as_bytes()) == node.search_id);
        enemy::Resource { kind, node: *node }
    }) {
        let holders = records.index.holders_of_key(ResPathId(res.node.res_id));
        let held = holders
            .iter()
            .find(|h| same_archive(records.index.archive_of(h), &tagged.arc_path));
        let label = held.map_or_else(
            || format!("{} 0x{:016x}", res.name(), res.node.res_id),
            |h| format!("{} {}", res.name(), h.info.path_text()),
        );
        let entry = held.and_then(|h| tree.record(records.index.archive_of(h), h.record));
        files.push(file(label, entry));
    }
    let mut details = Vec::new();
    append_enemy_params(records, tree, number, &name, &mut files, &mut details);
    let mut out = summed(files);
    out.details = details;
    Ok(out)
}

fn append_enemy_params(
    records: &Records,
    tree: &Tree,
    number: u32,
    name: &str,
    files: &mut Vec<File>,
    details: &mut Vec<String>,
) {
    let stem = format!("em{number:06x}");
    let cpe = format!("obj/em/{stem}/params/{stem}");
    let hme = format!("obj/hmem/{stem}/params/{stem}");
    let ebi_path = "obj/em/emParams/emBaseInfo";
    for (lbl, p, cls) in [
        (
            format!("char_param_enemy {cpe}.cpe"),
            cpe.as_str(),
            CharParamEnemy::CLASS,
        ),
        (
            format!("human_enemy_param {hme}.hmeparam"),
            hme.as_str(),
            HumanEnemyParam::CLASS,
        ),
        (
            "em_base_info_sv emBaseInfo.ebi_sv".to_owned(),
            ebi_path,
            EmBaseInfoSv::CLASS,
        ),
        (
            "named_param named_param.ndp".to_owned(),
            "param/named_param",
            NamedParam::CLASS,
        ),
    ] {
        push_entry(files, tree, lbl, p, Some(cls));
    }
    match read_res::<CharParamEnemy>(records, &format!("{name}/{cpe}.cpe")) {
        Some(CharParamEnemy::V10(cp)) => details.push(format!(
            "char_param_enemy: atk {}/{}, def {}, scale {}",
            cp.enemy.attack_base_phys.0,
            cp.enemy.attack_base_magic.0,
            cp.enemy.defence_base_phys.0,
            cp.scale_disp_gui.0
        )),
        Some(CharParamEnemy::V3(cp)) => details.push(format!(
            "char_param_enemy: atk {}/{}, def {}",
            cp.enemy.attack_base_phys.0, cp.enemy.attack_base_magic.0, cp.enemy.defence_base_phys.0
        )),
        Some(CharParamEnemy::Unknown { .. }) | None => {}
    }
    if let Some(HumanEnemyParam::V10(h)) = read_res(records, &format!("{name}/{hme}.hmeparam")) {
        details.push(format!("human_enemy_param: {} records", h.records.len()));
    }
    if let Some(EmBaseInfoSv::V8(ebi) | EmBaseInfoSv::V3(ebi)) =
        read_res(records, &format!("em_common/{ebi_path}.ebi_sv"))
        && let Some(r) = ebi.records.iter().find(|r| r.enemy_id == number)
    {
        details.push(format!("em_base_info_sv: category {}", r.em_category));
    }
    if let Some(NamedParam::V5(ndp)) = read_res(records, "game_common/param/named_param.ndp") {
        let n = ndp.records.iter().filter(|r| r.id == number).count();
        if n > 0 {
            details.push(format!("named_param: {n} matching rows"));
        }
    }
}
