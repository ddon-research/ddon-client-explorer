//! Direct lookup helpers on [`Enricher`] (`rMsgSet` serials, cross-field skills, GMD keys,
//! parameters, and events) plus cross-field enrichment rules.

use super::rules::{CrossLookup, cross_rules_for};
use super::table::Table;
use super::{
    At, EVENT_NAME, Enricher, Enrichment, FileNamed, Lookup, Message, NameKind, Named, PARAMETER,
    PARAMETER_GUI_CMN, Unnamed, cell, custom_skill_names_for_job, key, normal_skill_names_for_job,
    walk,
};
use crate::core::Resource;
use crate::msg_set::{MsgSet, Slot};
use crate::{Layout, Text};
use rustc_hash::FxHashMap;
use std::sync::Arc;

/// Parsed `rMsgSet` serial tables: group serial to its enabled messages' GMD indices, and
/// message serial to its GMD index.
pub(super) struct MsgSetIndex {
    groups: FxHashMap<u32, Vec<u32>>,
    messages: FxHashMap<u32, u32>,
}

impl<R: Fn(&str) -> Option<Vec<u8>> + Sync> Enricher<R> {
    /// The first key the message file at `gmd` lists for message `index`, where it lists one.
    pub fn message_key(&self, gmd: &str, index: u32) -> Option<Text> {
        self.gmd(gmd)?.names.get(&index).cloned()
    }

    /// The message of `gmd` keyed by `key`, its text empty or not.
    pub fn message_by_key(&self, gmd: &str, key: &str) -> Option<Message> {
        self.message_at(gmd.to_owned(), At::Key(Text::from(key)))
    }

    /// The UI parameter name at `param_id` in [`PARAMETER`] (or [`PARAMETER_GUI_CMN`]).
    pub fn parameter_name(&self, param_id: u32) -> Option<Message> {
        self.message_in(PARAMETER, param_id)
            .or_else(|| self.message_in(PARAMETER_GUI_CMN, param_id))
    }

    /// The event name in [`EVENT_NAME`] for event file name or stem `file_name`.
    pub fn event_name(&self, file_name: &str) -> Option<Message> {
        let stem = crate::deps::text::file_name(file_name);
        if stem.is_empty() {
            return None;
        }
        self.message_by_key(EVENT_NAME, &format!("EVENT_NAME_ {stem}"))
            .or_else(|| self.message_by_key(EVENT_NAME, &format!("EVENT_NAME_{stem}")))
    }

    /// The skill name for `(job_id, skill_no)`, checking `normal_skill_name_%02d.gmd` first
    /// (`NORMAL_SKILL_NAME_%02d_%d`) and falling back to `custom_skill_name_%02d.gmd`
    /// (`CUSTOM_SKILL_NAME_%02d_%d`).
    pub fn skill_name(&self, job_id: u32, skill_no: u32) -> Option<Message> {
        let normal_gmd = normal_skill_names_for_job(job_id);
        let normal_key = format!("NORMAL_SKILL_NAME_{job_id:02}_{skill_no}");
        if let Some(msg) = self.message_by_key(&normal_gmd, &normal_key) {
            return Some(msg);
        }
        let custom_gmd = custom_skill_names_for_job(job_id);
        let custom_key = format!("CUSTOM_SKILL_NAME_{job_id:02}_{skill_no}");
        self.message_by_key(&custom_gmd, &custom_key)
    }

    /// The message in the `rMsgSet` at `mss` whose `mMsgSerial` is `msg_serial`.
    pub fn msg_serial(&self, mss: &str, msg_serial: u32) -> Option<Message> {
        let set = self.msg_set(mss)?;
        let &gmd_index = set.messages.get(&msg_serial)?;
        let gmd = crate::deps::text::msg_set_gmd(mss)?;
        self.message_in(&gmd, gmd_index)
    }

    /// The messages in the `rMsgSet` at `mss` whose `mGroupSerial` is `group_serial`, in
    /// group order; `None` when the `.mss` or group or companion `.gmd` is absent.
    pub fn msg_group(&self, mss: &str, group_serial: u32) -> Option<Vec<Message>> {
        let set = self.msg_set(mss)?;
        let indices = set.groups.get(&group_serial)?;
        let gmd = crate::deps::text::msg_set_gmd(mss)?;
        let _ = self.gmd(&gmd)?;
        Some(
            indices
                .iter()
                .filter_map(|&index| self.message_in(&gmd, index))
                .collect(),
        )
    }

    /// The GMD path that holds UI parameter names in this client folder.
    pub(super) fn parameter_gmd(&self) -> &'static str {
        if self.gmd(PARAMETER).is_some() {
            PARAMETER
        } else {
            PARAMETER_GUI_CMN
        }
    }

    /// `Named` for `(job_id, skill_no)` checking normal then custom skill GMDs.
    pub(super) fn skill_named(&self, job_id: u32, skill_no: u32) -> Option<Named> {
        let normal_gmd = normal_skill_names_for_job(job_id);
        let normal_key = format!("NORMAL_SKILL_NAME_{job_id:02}_{skill_no}");
        if let Some(named) = self.named_at(NameKind::Skill, normal_gmd, key(normal_key)) {
            return Some(named);
        }
        let custom_gmd = custom_skill_names_for_job(job_id);
        let custom_key = format!("CUSTOM_SKILL_NAME_{job_id:02}_{skill_no}");
        self.named_at(NameKind::Skill, custom_gmd, key(custom_key))
    }

    /// Enriches fields matched by cross-field rules using sibling fields of the same enclosing
    /// struct record.
    pub(super) fn enrich_cross_fields(
        &self,
        class: &str,
        file: Option<&str>,
        walked: &walk::Walked,
        enrichment: &mut Enrichment,
    ) {
        let cross_rules = cross_rules_for(class);
        if cross_rules.is_empty() {
            return;
        }
        let mut records: FxHashMap<(&str, &str), Vec<(&str, i128)>> = FxHashMap::default();
        for leaf in &walked.leaves {
            let Some(holder) = leaf.holder else { continue };
            if !cross_rules.iter().any(|rule| rule.record == holder.record) {
                continue;
            }
            let Some((parent, _)) = leaf.path.rsplit_once('.') else {
                continue;
            };
            records
                .entry((parent, holder.record))
                .or_default()
                .push((holder.field, leaf.value));
        }

        for leaf in &walked.leaves {
            let Some(holder) = leaf.holder else { continue };
            let Some(rule) = cross_rules
                .iter()
                .find(|rule| (rule.record, rule.field) == (holder.record, holder.field))
            else {
                continue;
            };
            let Some((parent, _)) = leaf.path.rsplit_once('.') else {
                continue;
            };
            let Some(siblings) = records.get(&(parent, holder.record)) else {
                continue;
            };
            if let Some((cond_field, cond_value)) = rule.when
                && !siblings
                    .iter()
                    .any(|&(field, val)| field == cond_field && val == cond_value)
            {
                continue;
            }
            let (kind, named) = match rule.kind {
                CrossLookup::Job => (
                    NameKind::Job,
                    self.name(super::Lookup::Kind(NameKind::Job), file, leaf.value, 0),
                ),
                CrossLookup::Skill { job_field } => {
                    let named = siblings
                        .iter()
                        .find(|&&(field, _)| field == job_field)
                        .and_then(|&(_, job_val)| {
                            let job_id = u32::try_from(job_val).ok()?;
                            let skill_no = u32::try_from(leaf.value).ok()?;
                            self.skill_named(job_id, skill_no)
                        });
                    (NameKind::Skill, named)
                }
            };
            match named {
                Some(named) => {
                    enrichment.named.insert(leaf.path.clone(), named);
                }
                None => enrichment.unnamed.push(Unnamed {
                    kind,
                    path: leaf.path.clone(),
                    value: leaf.value,
                }),
            }
        }
    }

    /// Attaches inline JP/EN translations for each translated index of `rGUIMessage` `messages`.
    pub(super) fn translate_message_lists(
        &self,
        file: Option<&str>,
        lists: &[(String, usize)],
        enrichment: &mut Enrichment,
    ) {
        let Some(file) = file else { return };
        let Some(translation) = &self.translation else {
            return;
        };
        for (messages_path, count) in lists {
            for idx in 0..*count {
                let Some(index) = u32::try_from(idx).ok() else {
                    continue;
                };
                let Some(translated) = translation.text(file, index) else {
                    continue;
                };
                enrichment.named.insert(
                    format!("{messages_path}[{idx}]"),
                    Named {
                        kind: NameKind::Translation,
                        name: Text::default(),
                        gmd: Some(file.to_owned()),
                        message: Some(index),
                        enumeration: None,
                        class: None,
                        document: None,
                        key: None,
                        description: None,
                        description_japanese: None,
                        description_english: None,
                        japanese: Some(translated.japanese.clone()),
                        english: Some(translated.english.clone()),
                        derived: None,
                    },
                );
            }
        }
    }

    /// The file's `stage`, with its name, and the stage's `area` with its name where
    /// `rAreaInfoStage` gives it one; a stage or area without a name is counted unnamed.
    pub(super) fn name_stage_file(&self, stage: u32, enrichment: &mut Enrichment) {
        let mut value = |key: &'static str, kind: NameKind, number: u32| {
            let name = self.name(Lookup::Kind(kind), None, i128::from(number), 0);
            if name.is_none() {
                enrichment.unnamed.push(Unnamed {
                    kind,
                    path: key.to_owned(),
                    value: i128::from(number),
                });
            }
            enrichment.file.push(FileNamed {
                key,
                value: i64::from(number),
                name,
            });
        };
        value("stage", NameKind::Stage, stage);
        if let Some(area) = self
            .table(Table::AreaStages)
            .and_then(|areas| areas.get(&stage).copied())
        {
            value("area", NameKind::Area, area);
        }
    }

    /// Reads and caches the `rMsgSet` index at `path`.
    fn msg_set(&self, path: &str) -> Option<Arc<MsgSetIndex>> {
        cell(&self.msg_sets, path.to_owned())
            .get_or_init(|| {
                let bytes = (self.read)(path)?;
                let MsgSet::V3(set) = MsgSet::read(&bytes, Layout::Pc).ok()? else {
                    return None;
                };
                let mut groups = FxHashMap::default();
                let mut messages = FxHashMap::default();
                for Slot(group) in set.groups {
                    let Some(group) = group else { continue };
                    let mut gmd_indices = Vec::new();
                    for Slot(msg) in group.messages {
                        let Some(msg) = msg else { continue };
                        gmd_indices.push(msg.gmd_index);
                        messages.entry(msg.msg_serial).or_insert(msg.gmd_index);
                    }
                    groups.entry(group.group_serial).or_insert(gmd_indices);
                }
                Some(Arc::new(MsgSetIndex { groups, messages }))
            })
            .clone()
    }
}
