//! The files a built entry names that the client does not hold: each resource the entry's
//! class names ([`ddon_client::deps::references`]) that the client's own entry does not,
//! looked up through the client's archives with what it names in turn; and for text/message
//! tables, the linked `.gmd` files and any newly referenced message indices or keys.

use crate::model::client::{self, Opened};
use crate::{Context, Failure};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Named, Need, Reading, Reference, references};
use ddon_client::dti::class_of;
use ddon_client::framed::TutorialDialogMessage;
use ddon_client::gui_message::GuiMessage;
use ddon_client::msg_set::MsgSet;
use ddon_client::quest_text::QuestText;
use ddon_client::resolve::{Origin, Resolver};
use ddon_client::tbl2::AreaMasterSpotData;
use ddon_export::modding::references::{ComparedEntry, added_references, resolve_missing};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The client a check looks references up in, opened the first time an entry needs lookup.
pub(super) struct ClientLookup<'a> {
    rom: PathBuf,
    context: &'a Context,
    opened: OnceCell<Result<Opened, String>>,
}

/// An entry set beside the client's: its class's DTI id, its path in the archives (without the
/// extension), its archive (relative to `rom`), and its content in the client and as built.
pub(super) struct Compared<'a> {
    pub(super) type_id: u32,
    pub(super) path: &'a str,
    pub(super) archive: &'a str,
    pub(super) client: &'a [u8],
    pub(super) built: &'a [u8],
}

/// A message lookup a text table performs against one of its linked `.gmd` edges.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum MessageTarget {
    /// A 0-based index into `Package::messages`.
    Index(u32),
    /// A named key in `Package::indices`.
    Key(String),
}

/// Whether `type_id` is one of the text/message table classes linked to `.gmd` files.
fn is_text_table(type_id: u32) -> bool {
    matches!(
        class_of(type_id).map(|class| class.name),
        Some(
            QuestText::CLASS
                | MsgSet::CLASS
                | TutorialDialogMessage::CLASS
                | AreaMasterSpotData::CLASS
        )
    )
}

/// All `(edge, target)` message lookups performed by `bytes` of text table class `type_id`.
fn text_targets(type_id: u32, bytes: &[u8]) -> Result<BTreeSet<(Edge, MessageTarget)>, String> {
    let mut targets = BTreeSet::new();
    match class_of(type_id).map(|class| class.name) {
        Some(QuestText::CLASS) => {
            if let QuestText::V2(texts) =
                QuestText::read(bytes, Layout::Pc).map_err(|error| error.to_string())?
            {
                for entry in texts.texts {
                    targets.insert((Edge::MessageFile, MessageTarget::Index(entry.msg_gmd_idx)));
                }
            }
        }
        Some(MsgSet::CLASS) => {
            if let MsgSet::V3(groups) =
                MsgSet::read(bytes, Layout::Pc).map_err(|error| error.to_string())?
            {
                for group in groups.groups.into_iter().filter_map(|slot| slot.0) {
                    for message in group.messages.into_iter().filter_map(|slot| slot.0) {
                        targets
                            .insert((Edge::MessageFile, MessageTarget::Index(message.gmd_index)));
                    }
                }
            }
        }
        Some(TutorialDialogMessage::CLASS) => {
            if let TutorialDialogMessage::V2(dialog) =
                TutorialDialogMessage::read(bytes, Layout::Pc).map_err(|error| error.to_string())?
            {
                targets.insert((
                    Edge::TutorialGuide,
                    MessageTarget::Key(format!("TUTORIAL_{}", dialog.title_gmd_idx)),
                ));
                for page in dialog.page_info.0 {
                    targets.insert((Edge::MessageFile, MessageTarget::Index(page.text_gmd_idx)));
                }
            }
        }
        Some(AreaMasterSpotData::CLASS) => {
            if let AreaMasterSpotData::V7(body) =
                AreaMasterSpotData::read(bytes, Layout::Pc).map_err(|error| error.to_string())?
            {
                for record in body.records {
                    targets.insert((Edge::MessageFile, MessageTarget::Index(record.message_id)));
                }
            }
        }
        _ => {}
    }
    Ok(targets)
}

/// Checks each newly added message index or key targeting `reference.edge` against `package`.
fn check_gmd_targets(
    reference: &Reference,
    package: &ddon_client::gui_message::Package,
    added_targets: &[(Edge, MessageTarget)],
    findings: &mut Vec<String>,
) {
    for (edge, target) in added_targets {
        if edge != &reference.edge {
            continue;
        }
        match target {
            MessageTarget::Index(index) => {
                let in_range = usize::try_from(*index).is_ok_and(|at| at < package.messages.len());
                if !in_range {
                    findings.push(format!(
                        "it names {} ({}): message index {index} is out of range ({} messages)",
                        reference.key,
                        reference.edge,
                        package.messages.len()
                    ));
                }
            }
            MessageTarget::Key(key) => {
                let found = package.indices.iter().any(|entry| {
                    entry.name.as_bytes() == key.as_bytes()
                        && usize::try_from(entry.index).is_ok_and(|at| at < package.messages.len())
                });
                if !found {
                    findings.push(format!(
                        "it names {} ({}): no message key {key}",
                        reference.key, reference.edge
                    ));
                }
            }
        }
    }
}

/// Verifies each linked `.gmd` reference of a text table and any newly added message indices or
/// keys against the resolved `.gmd` package.
fn check_text_references(
    compared: &Compared<'_>,
    text_refs: &[Reference],
    already_checked: &[Reference],
    resolver: &Resolver<'_>,
    reading: &Reading<'_>,
) -> Result<Vec<String>, String> {
    let before = text_targets(compared.type_id, compared.client)?;
    let after = text_targets(compared.type_id, compared.built)?;
    let added_targets: Vec<(Edge, MessageTarget)> = after.difference(&before).cloned().collect();
    let mut findings = Vec::new();
    for reference in text_refs {
        let lookup = resolver.lookup(&reference.key);
        if !lookup.origin.as_ref().is_some_and(Origin::found) {
            if !already_checked.contains(reference) {
                findings.extend(
                    resolve_missing(std::slice::from_ref(reference), resolver, reading)
                        .into_iter()
                        .map(|missing| missing.format_message()),
                );
            }
            continue;
        }
        let bytes = match lookup.bytes {
            Ok(bytes) => bytes,
            Err(why) => {
                if !already_checked.contains(reference) {
                    findings.push(format!(
                        "it names {} ({}): {why}",
                        reference.key, reference.edge
                    ));
                }
                continue;
            }
        };
        match GuiMessage::read(&bytes, Layout::Pc) {
            Ok(GuiMessage::V10302(package)) => {
                check_gmd_targets(reference, &package, &added_targets, &mut findings);
            }
            Ok(GuiMessage::Unknown { version, .. }) => {
                findings.push(format!(
                    "it names {} ({}): rGUIMessage version {version} has no layout here",
                    reference.key, reference.edge
                ));
            }
            Err(error) => {
                findings.push(format!(
                    "it names {} ({}): {error}",
                    reference.key, reference.edge
                ));
            }
        }
    }
    Ok(findings)
}

impl<'a> ClientLookup<'a> {
    pub(super) fn new(rom: &Path, context: &'a Context) -> Self {
        Self {
            rom: rom.to_path_buf(),
            context,
            opened: OnceCell::new(),
        }
    }

    /// Each resource `compared`'s built entry needs, and the client's does not name, that is
    /// missing from the client, with why; plus linked `.gmd` and message-index checks for text
    /// tables.
    pub(super) fn missing(&self, compared: &Compared<'_>) -> Result<Vec<String>, String> {
        let entry = ComparedEntry {
            type_id: compared.type_id,
            path: compared.path,
            client: compared.client,
            built: compared.built,
        };
        let added = added_references(&entry).map_err(|error| error.to_string())?;
        let text_refs = if is_text_table(compared.type_id) {
            let named = Named {
                type_id: compared.type_id,
                path: compared.path,
                bytes: compared.built,
            };
            let reading = Reading {
                layout: Layout::Pc,
                effect: None,
                objects: None,
            };
            references(&named, &reading)
                .map_err(|error| error.to_string())?
                .into_iter()
                .filter(|reference| reference.need == Need::Required)
                .collect()
        } else {
            Vec::new()
        };
        if added.is_empty() && text_refs.is_empty() {
            return Ok(Vec::new());
        }
        let opened = self
            .opened
            .get_or_init(|| {
                client::open(Some(&self.rom), self.context).map_err(|failure: Failure| {
                    format!("the client's archives do not open: {failure}")
                })
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let files = opened.files().map_err(|failure| failure.to_string())?;
        let resolver = client::resolver(&files, Some(compared.archive));
        let objects = ddon_client_fs::object_table(&resolver).ok();
        let reading = Reading {
            layout: Layout::Pc,
            effect: Some(files.effect),
            objects: objects.as_ref(),
        };
        let mut findings: Vec<String> = resolve_missing(&added, &resolver, &reading)
            .into_iter()
            .map(|missing| missing.format_message())
            .collect();
        if !text_refs.is_empty() {
            findings.extend(check_text_references(
                compared, &text_refs, &added, &resolver, &reading,
            )?);
        }
        Ok(findings)
    }
}
