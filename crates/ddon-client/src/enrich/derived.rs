//! Derived, index-based, DTI, hash, size, and decoded inline annotations for [`Enricher`].

use super::enum_lookup::enumerator_name;
use super::{Enricher, Enrichment, NameKind, Named, STAGE_NAMES, walk};
use crate::Text;
use crate::core::model;
use crate::dti::{ResPathId, name_of};
use std::collections::{BTreeMap, HashMap};

/// A derived inline value attached to a record field.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum DerivedValue {
    /// An integer value (1-based level, 0-based index, CRC, size, type id).
    Int(u64),
    /// A boolean flag derived from sibling fields.
    Bool(bool),
    /// A decoded string or DTI/enum name.
    Text(String),
}

/// Whether `class` has any derived enrichment rules.
pub(super) fn has_rules(class: &str) -> bool {
    matches!(
        class,
        "rPlayerExpTable"
            | "rCraftElementExp"
            | "rCraftUpGradeExp"
            | "rItemList"
            | "rEmBaseInfoSv"
            | "rStageList"
            | "rOmParam"
            | "rScheduler"
            | "rNpcLedgerList"
            | "rLayout"
            | "rQuestList"
            | "rTexture"
            | "rReplaceWardGmdList"
            | "rArchiveListArray"
            | "rMagicCommandWord"
            | "rMaterial"
            | "rGUI"
            | "rSoundBank"
            | "rSoundStreamRequest"
            | "rZone"
            | "rGrass"
            | "rGrassWind"
            | "rLanguageResIDConverter"
    )
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Enricher<R> {
    /// Applies derived inline annotations for `class` over `walked` into `enrichment`.
    pub(super) fn enrich_derived(
        &self,
        class: &str,
        root: &str,
        walked: &walk::Walked,
        enrichment: &mut Enrichment,
    ) {
        match class {
            "rPlayerExpTable" => enrich_record_index(
                walked,
                ("CPlayerExpTable", "need_exp"),
                "level",
                1,
                enrichment,
            ),
            "rCraftElementExp" => enrich_record_index(
                walked,
                ("CCraftElementExpData", "exp"),
                "level",
                1,
                enrichment,
            ),
            "rCraftUpGradeExp" => enrich_record_index(
                walked,
                ("CCraftUpGradeExpData", "exp_max"),
                "level",
                1,
                enrichment,
            ),
            "rEmBaseInfoSv" => enrich_record_index(
                walked,
                ("CEmBaseInfoSv", "enemy_id"),
                "enemy_no",
                0,
                enrichment,
            ),
            "rItemList" => enrich_item_list(walked, enrichment),
            "rStageList" => self.enrich_stage_list(walked, enrichment),
            "rOmParam" => enrich_om_param(walked, enrichment),
            "rScheduler" => enrich_scheduler(walked, enrichment),
            "rNpcLedgerList" => enrich_npc_ledger(walked, enrichment),
            "rLayout" => enrich_om_ctrl(walked, "LinkParam", "kind", ".link_params", enrichment),
            "rQuestList" => enrich_om_ctrl(
                walked,
                "cSetInfoOmCtrl::cLinkParam",
                "mKind",
                ".mLinkParam",
                enrichment,
            ),
            "rTexture" => enrich_texture(walked, enrichment),
            "rReplaceWardGmdList" => enrich_res_path_parts(
                walked,
                "CReplaceWardGmdList",
                "gmd_res_path",
                true,
                enrichment,
            ),
            "rArchiveListArray" => {
                enrich_res_path_parts(walked, "ArchiveListNode", "res_id", false, enrichment);
            }
            "rMagicCommandWord" => enrich_magic_command_word(walked, enrichment),
            "rZone" => enrich_zone_dti(root, walked, enrichment),
            other => {
                let targets = dti_targets(other);
                if !targets.is_empty() {
                    enrich_dti_fields(walked, targets, "dti_name", enrichment);
                }
            }
        }
    }

    fn enrich_stage_list(&self, walked: &walk::Walked, enrichment: &mut Enrichment) {
        for leaf in &walked.leaves {
            let Some(holder) = leaf.holder else { continue };
            if (holder.record, holder.field) != ("Info", "message_id") {
                continue;
            }
            let Some((parent, _)) = leaf.path.rsplit_once('.') else {
                continue;
            };
            let Some(msg_id) = u32::try_from(leaf.value).ok() else {
                continue;
            };
            let Some(key) = self.message_key(STAGE_NAMES, msg_id) else {
                continue;
            };
            let Ok(key_str) = std::str::from_utf8(key.as_bytes()) else {
                continue;
            };
            let Some(stage_id) = key_str
                .strip_prefix("STAGE_NAME_")
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let anchor = format!("{parent}.stage_no");
            insert_derived(enrichment, &anchor, "stage_id", DerivedValue::Int(stage_id));
        }
    }
}

fn derived_named(field: &str, value: DerivedValue) -> Named {
    Named {
        kind: NameKind::Derived,
        name: Text::Utf8(field.to_owned()),
        gmd: None,
        message: None,
        enumeration: None,
        class: None,
        document: None,
        key: None,
        description: None,
        description_japanese: None,
        description_english: None,
        japanese: None,
        english: None,
        derived: Some(value),
    }
}

fn insert_derived(
    enrichment: &mut Enrichment,
    anchor_path: &str,
    field: &str,
    value: DerivedValue,
) {
    enrichment.named.insert(
        format!("{anchor_path}#{field}"),
        derived_named(field, value),
    );
}

/// Parses the array element index from a path whose parent ends with `[<index>]`.
fn parent_index(leaf_path: &str) -> Option<u64> {
    let (parent, _) = leaf_path.rsplit_once('.')?;
    let (_, rest) = parent.rsplit_once('[')?;
    rest.strip_suffix(']')?.parse::<u64>().ok()
}

fn enrich_record_index(
    walked: &walk::Walked,
    target: (&str, &str),
    derived_field: &str,
    offset: u64,
    enrichment: &mut Enrichment,
) {
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if (holder.record, holder.field) != target {
            continue;
        }
        let Some(index) = parent_index(&leaf.path) else {
            continue;
        };
        insert_derived(
            enrichment,
            &leaf.path,
            derived_field,
            DerivedValue::Int(index.saturating_add(offset)),
        );
    }
}

#[derive(Default)]
struct ItemRecord<'a> {
    cat2: Option<(&'a str, i128)>,
    category: Option<i128>,
}

fn enrich_item_list(walked: &walk::Walked, enrichment: &mut Enrichment) {
    let mut records: HashMap<&str, ItemRecord<'_>> = HashMap::new();
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if holder.record != "ItemParam" {
            continue;
        }
        let Some((parent, _)) = leaf.path.rsplit_once('.') else {
            continue;
        };
        match holder.field {
            "item_id" => {
                if let Some(index) = parent_index(&leaf.path) {
                    insert_derived(
                        enrichment,
                        &leaf.path,
                        "item_index",
                        DerivedValue::Int(index),
                    );
                }
            }
            "category2" => {
                records.entry(parent).or_default().cat2 = Some((&leaf.path, leaf.value));
            }
            "category" => {
                records.entry(parent).or_default().category = Some(leaf.value);
            }
            _ => {}
        }
    }
    for record in records.into_values() {
        let Some((cat2_path, cat2_val)) = record.cat2 else {
            continue;
        };
        let Some(raw) = u32::try_from(cat2_val).ok() else {
            continue;
        };
        let cat_low = i128::from(raw & 0xFFFF);
        let sub_high = i128::from((raw >> 16) & 0xFFFF);
        if let Some(item_cat) = record.category {
            let cat_name = match item_cat {
                1 => enumerator_name("ItemListUseCategory", cat_low),
                2 => enumerator_name("ItemListMaterialCategory", cat_low),
                3 => enumerator_name("ItemListEquipCategory", cat_low),
                4..=11 => Some("CATEGORY_NONE"),
                _ => None,
            };
            if let Some(name) = cat_name {
                insert_derived(
                    enrichment,
                    cat2_path,
                    "category2_name",
                    DerivedValue::Text(name.to_owned()),
                );
            }
        }
        if let Some(sub_name) = enumerator_name("ItemListEquipSubCategory", sub_high) {
            insert_derived(
                enrichment,
                cat2_path,
                "sub_category_name",
                DerivedValue::Text(sub_name.to_owned()),
            );
        }
    }
}

fn dti_targets(class: &str) -> &'static [(&'static str, &'static str)] {
    match class {
        "rMaterial" => &[("MaterialInfo", "dti"), ("TextureInfo", "dti")],
        "rGUI" => &[
            ("GeneralResource", "dti_id"),
            ("Instance", "dti_id"),
            ("Object", "dti_id"),
            ("TextureRef", "dti_id"),
            ("Variable", "dti_id"),
        ],
        "rSoundBank" => &[("Element", "dti_id")],
        "rSoundStreamRequest" => &[("StreamFormat", "dti_id")],
        "rGrass" => &[("TextureName", "dti")],
        "rGrassWind" => &[("Wind", "dti")],
        "rLanguageResIDConverter" => &[("ResList", "dti_id")],
        _ => &[],
    }
}

fn enrich_zone_dti(root: &str, walked: &walk::Walked, enrichment: &mut Enrichment) {
    let exact = format!("{root}.class.zone.V2016020100.category_dti_id");
    for leaf in &walked.leaves {
        let matched = match leaf.holder {
            Some(holder) => (holder.record, holder.field) == ("ZoneData", "category_dti_id"),
            None => leaf.path == exact,
        };
        if !matched || leaf.value <= 0 {
            continue;
        }
        let Some(id) = u32::try_from(leaf.value).ok() else {
            continue;
        };
        if let Some(name) = name_of(id) {
            insert_derived(
                enrichment,
                &leaf.path,
                "dti_name",
                DerivedValue::Text(name.to_owned()),
            );
        }
    }
}

fn enrich_dti_fields(
    walked: &walk::Walked,
    targets: &[(&str, &str)],
    derived_field: &str,
    enrichment: &mut Enrichment,
) {
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if !targets.contains(&(holder.record, holder.field)) || leaf.value <= 0 {
            continue;
        }
        let Some(id) = u32::try_from(leaf.value).ok() else {
            continue;
        };
        if let Some(name) = name_of(id) {
            insert_derived(
                enrichment,
                &leaf.path,
                derived_field,
                DerivedValue::Text(name.to_owned()),
            );
        }
    }
}

fn enrich_om_param(walked: &walk::Walked, enrichment: &mut Enrichment) {
    enrich_dti_fields(
        walked,
        &[("OmParam", "unit_dti_id")],
        "unit_type_name",
        enrichment,
    );
}

#[derive(Default)]
struct TrackRecord<'a> {
    track_type: Option<i128>,
    prop_index: Option<(&'a str, i128)>,
}

fn enrich_scheduler(walked: &walk::Walked, enrichment: &mut Enrichment) {
    let mut tracks: HashMap<&str, TrackRecord<'_>> = HashMap::new();
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if holder.record != "Track" {
            continue;
        }
        let Some((parent, _)) = leaf.path.rsplit_once('.') else {
            continue;
        };
        match holder.field {
            "track_type" => {
                tracks.entry(parent).or_default().track_type = Some(leaf.value);
            }
            "prop_index" => {
                tracks.entry(parent).or_default().prop_index = Some((&leaf.path, leaf.value));
            }
            _ => {}
        }
    }
    for track in tracks.into_values() {
        let (Some(track_type), Some((prop_path, prop_val))) = (track.track_type, track.prop_index)
        else {
            continue;
        };
        // `TrackType::Unit` (2) and `TrackType::System` (3) hold a DTI id in `prop_index`.
        if !matches!(track_type, 2 | 3) || prop_val <= 0 {
            continue;
        }
        let Some(dti_id) = u32::try_from(prop_val).ok() else {
            continue;
        };
        if let Some(name) = name_of(dti_id) {
            insert_derived(
                enrichment,
                prop_path,
                "resource_name",
                DerivedValue::Text(name.to_owned()),
            );
        }
    }
}

fn enrich_npc_ledger(walked: &walk::Walked, enrichment: &mut Enrichment) {
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if (holder.record, holder.field) != ("Institution", "institution_id") {
            continue;
        }
        if let Some(name) = enumerator_name("NpcFunctionIdType", leaf.value) {
            insert_derived(
                enrichment,
                &leaf.path,
                "function_id_type",
                DerivedValue::Text(name.to_owned()),
            );
        }
    }
}

/// `nLayout::U_KIND::U_OM` (`cSetInfoOmCtrl::LinkParam` kind matching an object unit).
const LAYOUT_U_OM: i128 = 3;

fn enrich_om_ctrl(
    walked: &walk::Walked,
    record: &str,
    field: &str,
    array_suffix: &str,
    enrichment: &mut Enrichment,
) {
    let mut ctrls: BTreeMap<&str, bool> = BTreeMap::new();
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if (holder.record, holder.field) != (record, field) {
            continue;
        }
        let Some((item_path, _)) = leaf.path.rsplit_once('.') else {
            continue;
        };
        let Some((array_path, _)) = item_path.rsplit_once('[') else {
            continue;
        };
        if !array_path.ends_with(array_suffix) {
            continue;
        }
        let entry = ctrls.entry(array_path).or_insert(false);
        if leaf.value == LAYOUT_U_OM {
            *entry = true;
        }
    }
    for (array_path, controls) in ctrls {
        insert_derived(
            enrichment,
            array_path,
            "controls_key_door_mechanism",
            DerivedValue::Bool(controls),
        );
    }
}

#[derive(Default)]
struct TexHeaderFields<'a> {
    width: Option<u64>,
    height: Option<u64>,
    format: Option<u64>,
    depth_path: Option<&'a str>,
}

fn enrich_texture(walked: &walk::Walked, enrichment: &mut Enrichment) {
    let mut headers: HashMap<&str, TexHeaderFields<'_>> = HashMap::new();
    let mut mip0_lengths: HashMap<&str, u64> = HashMap::new();
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if holder.record == "PixelsFile"
            && holder.field == "lengths"
            && leaf.element_index == Some(0)
        {
            if let Some((pixels_path, _)) = leaf.path.rsplit_once('.')
                && let Some((image_path, _)) = pixels_path.rsplit_once('.')
                && let Ok(len) = u64::try_from(leaf.value)
            {
                mip0_lengths.insert(image_path, len);
            }
            continue;
        }
        if holder.record != "Header" {
            continue;
        }
        let Some((header_path, _)) = leaf.path.rsplit_once('.') else {
            continue;
        };
        let entry = headers.entry(header_path).or_default();
        match holder.field {
            "width" => entry.width = u64::try_from(leaf.value).ok(),
            "height" => entry.height = u64::try_from(leaf.value).ok(),
            "format" => entry.format = u64::try_from(leaf.value).ok(),
            "depth" => entry.depth_path = Some(&leaf.path),
            _ => {}
        }
    }
    for (header_path, fields) in headers {
        let Some(depth_path) = fields.depth_path else {
            continue;
        };
        let image_path = header_path
            .rsplit_once('.')
            .map_or("", |(parent, _)| parent);
        let pitch_or_linear = mip0_lengths
            .get(image_path)
            .copied()
            .or_else(|| texture_mip0_size(fields.width?, fields.height?, fields.format?));
        if let Some(size) = pitch_or_linear {
            insert_derived(
                enrichment,
                depth_path,
                "pitch_or_linear_size",
                DerivedValue::Int(size),
            );
        }
    }
}

/// Computes top-mip byte size for `nDraw::FORMAT_TYPE` when subresource lengths are absent.
fn texture_mip0_size(width: u64, height: u64, format: u64) -> Option<u64> {
    let block_bytes = match format {
        // BC1 / DXT1 and BC4-like grayscale (8 bytes per 4x4 block).
        19 | 20 | 25 => Some(8u64),
        // BC2 / DXT3, BC3 / DXT5, BC5, BC7, BCX_* (16 bytes per 4x4 block).
        21..=24 | 26 | 27 | 30..=33 | 35..=37 | 41..=43 | 47..=49 => Some(16u64),
        _ => None,
    };
    if let Some(bytes) = block_bytes {
        let bx = width.div_ceil(4).max(1);
        let by = height.div_ceil(4).max(1);
        return bx.checked_mul(by)?.checked_mul(bytes);
    }
    let bpp = match format {
        1 => 16,
        2..=5 => 8,
        6..=9 | 14 | 15 | 34 | 38..=40 | 45 | 46 | 50 | 51 => 4,
        10..=13 | 16 | 17 | 28 | 29 | 53 => 2,
        18 | 44 | 54 => 1,
        _ => return None,
    };
    width.checked_mul(height)?.checked_mul(bpp)
}

fn enrich_res_path_parts(
    walked: &walk::Walked,
    record: &str,
    field: &str,
    include_type_id: bool,
    enrichment: &mut Enrichment,
) {
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if (holder.record, holder.field) != (record, field) || leaf.value <= 0 {
            continue;
        }
        let Some(raw) = u64::try_from(leaf.value).ok() else {
            continue;
        };
        let id = ResPathId(raw);
        insert_derived(
            enrichment,
            &leaf.path,
            "path_crc",
            DerivedValue::Int(u64::from(id.path_crc())),
        );
        if include_type_id {
            insert_derived(
                enrichment,
                &leaf.path,
                "type_",
                DerivedValue::Int(u64::from(id.type_id())),
            );
        }
        if let Some(name) = name_of(id.type_id()) {
            insert_derived(
                enrichment,
                &leaf.path,
                "type_name",
                DerivedValue::Text(name.to_owned()),
            );
        }
    }
}

fn enrich_magic_command_word(walked: &walk::Walked, enrichment: &mut Enrichment) {
    let mut words: BTreeMap<&str, Vec<(u32, i128)>> = BTreeMap::new();
    for leaf in &walked.leaves {
        let Some(holder) = leaf.holder else { continue };
        if (holder.record, holder.field) != ("CMagicCommandWord", "word") {
            continue;
        }
        let Some((array_path, _)) = leaf.path.rsplit_once('[') else {
            continue;
        };
        let Some(index) = leaf.element_index else {
            continue;
        };
        words
            .entry(array_path)
            .or_default()
            .push((index, leaf.value));
    }
    for (array_path, mut elems) in words {
        elems.sort_by_key(|&(idx, _)| idx);
        let mut decoded = String::new();
        let mut valid = true;
        for (_, val) in elems {
            if val == 0 {
                continue;
            }
            if (1..=26).contains(&val) {
                if let Ok(offset) = u8::try_from(val - 1) {
                    decoded.push(char::from(b'A' + offset));
                }
            } else {
                valid = false;
                break;
            }
        }
        if valid && !decoded.is_empty() {
            insert_derived(
                enrichment,
                array_path,
                "word_name",
                DerivedValue::Text(decoded),
            );
        }
    }
}
