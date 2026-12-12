//! Text and message table references to their linked `rGUIMessage` (`.gmd`) files.
//!
//! Each class names its message file by its path convention:
//! - `rMsgSet` (`.mss`): the `.gmd` beside it, of the same stem;
//! - `rQuestTextData` (`.qtd`): `<prefix>/ui/00_param/quest_text/<name>` to
//!   `<prefix>/ui/00_message/quest_info/<name>`;
//! - `rTutorialDialogMessage` (`.tdm`): `<prefix>/ui/00_param/tutorial_guide/tutorial_guide_<n>`
//!   to `<prefix>/ui/00_message/tutorial_guide/steps/tutorial_guide_step<n>`, together with the
//!   shared `ui\00_message\tutorial_guide\tutorial_guide` message file for its title key;
//! - `rAreaMasterSpotData` (`.ams`): `<prefix>/00_param/master/am_spot_<area>` to
//!   `<prefix>/00_message/master/area<area>_spot_info` with leading zeros stripped from `<area>`.

use super::{Edge, Named, Need, Reference, ReferenceError, ResourceKey};
use crate::Layout;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::framed::TutorialDialogMessage;
use crate::gui_message::GuiMessage;
use crate::msg_set::MsgSet;
use crate::quest_text::QuestText;
use crate::tbl2::AreaMasterSpotData;

/// The shared tutorial guide title message file's archive path (without its `.gmd` extension).
pub(crate) const TUTORIAL_GUIDE_ARCHIVE_PATH: &str =
    "ui\\00_message\\tutorial_guide\\tutorial_guide";

/// The key of class `class` at `path`, refused where the class has no DTI id.
fn class_key(class: &str, path: String) -> Result<ResourceKey, ReferenceError> {
    Ok(ResourceKey::Path {
        type_id: type_id_of_class(class).ok_or_else(|| ReferenceError::UnknownClass {
            class: class.to_owned(),
        })?,
        path,
    })
}

/// Strips `prefix` from the start of `text` using ASCII case-insensitive comparison.
pub(crate) fn strip_prefix_ascii_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let split = prefix.len();
    if text.len() < split || !text.is_char_boundary(split) {
        return None;
    }
    text[..split]
        .eq_ignore_ascii_case(prefix)
        .then_some(&text[split..])
}

/// Strips `suffix` from the end of `text` using ASCII case-insensitive comparison.
pub(crate) fn strip_suffix_ascii_ci<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let split = text.len().checked_sub(suffix.len())?;
    if !text.is_char_boundary(split) {
        return None;
    }
    text[split..]
        .eq_ignore_ascii_case(suffix)
        .then_some(&text[..split])
}

/// Splits `text` at the first ASCII case-insensitive occurrence of ASCII `needle`.
fn split_once_ascii_ci<'a>(text: &'a str, needle: &str) -> Option<(&'a str, &'a str)> {
    let lower = text.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let index = lower.find(&needle_lower)?;
    let end = index + needle.len();
    Some((&text[..index], &text[end..]))
}

/// Strips `suffix` ASCII case-insensitively when `require_ext` is true, or optionally when false.
fn strip_ext<'a>(text: &'a str, suffix: &str, require_ext: bool) -> Option<&'a str> {
    if require_ext {
        strip_suffix_ascii_ci(text, suffix)
    } else {
        Some(strip_suffix_ascii_ci(text, suffix).unwrap_or(text))
    }
}

/// The last path component of `file`, supporting both `/` and `\` separators.
pub(crate) fn file_name(file: &str) -> &str {
    file.rsplit_once(['/', '\\']).map_or(file, |(_, name)| name)
}

/// `normal_skill_data_<job>.nsd`'s skill names: `normal_skill_name_<job>.gmd`.
pub(crate) fn normal_skill_gmd(file: &str) -> Option<String> {
    let name = file_name(file);
    let rest = strip_prefix_ascii_ci(name, "normal_skill_data_")?;
    let job = strip_suffix_ascii_ci(rest, ".nsd")?;
    if job.is_empty() {
        return None;
    }
    Some(format!(
        "ui/gui_cmn/ui/00_message/skill/normal_skill_name_{job}.gmd"
    ))
}

/// `costom_skill_data_<job>.csd`'s skill names: `custom_skill_name_<job>.gmd`.
pub(crate) fn custom_skill_gmd(file: &str) -> Option<String> {
    let name = file_name(file);
    let rest = strip_prefix_ascii_ci(name, "costom_skill_data_")?;
    let job = strip_suffix_ascii_ci(rest, ".csd")?;
    if job.is_empty() {
        return None;
    }
    Some(format!(
        "ui/gui_cmn/ui/00_message/skill/custom_skill_name_{job}.gmd"
    ))
}

/// The message files of a skill file's descriptions and command texts.
pub(crate) struct SkillTexts {
    /// `<…>/ui/00_message/skill/<kind>_skill_info_<job>.gmd`.
    pub(crate) info: String,
    /// `<…>/ui/00_message/skill/<kind>_skill_command_<job>.gmd`.
    pub(crate) command: String,
}

/// A skill file's texts: `<prefix>/ui/00_param/skill_ability/normal_skill_data_<job>.nsd`'s are
/// `<prefix>/ui/00_message/skill/normal_skill_info_<job>.gmd` and `…_command_<job>.gmd`, and
/// `costom_skill_data_<job>.csd`'s `custom_skill_info_<job>` and `custom_skill_command_<job>`.
pub(crate) fn skill_texts(file: &str) -> Option<SkillTexts> {
    let slashed = file.replace('\\', "/");
    let (prefix, tail) = split_segment(&slashed, "ui/00_param/skill_ability/")?;
    let (kind, job) = match strip_prefix_ascii_ci(tail, "normal_skill_data_") {
        Some(rest) => ("normal", strip_suffix_ascii_ci(rest, ".nsd")?),
        None => (
            "custom",
            strip_suffix_ascii_ci(strip_prefix_ascii_ci(tail, "costom_skill_data_")?, ".csd")?,
        ),
    };
    if job.is_empty() {
        return None;
    }
    let folder = match prefix {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}/ui/00_message/skill"),
        _ => "ui/00_message/skill".to_owned(),
    };
    Some(SkillTexts {
        info: format!("{folder}/{kind}_skill_info_{job}.gmd"),
        command: format!("{folder}/{kind}_skill_command_{job}.gmd"),
    })
}

/// A message set's messages: the `.gmd` beside the `.mss`, of the same name.
pub(crate) fn msg_set_gmd(file: &str) -> Option<String> {
    let slashed = file.replace('\\', "/");
    let stem = strip_suffix_ascii_ci(&slashed, ".mss")?;
    if stem.is_empty() {
        return None;
    }
    Some(format!("{stem}.gmd"))
}

/// A message set's linked `.gmd` archive path (without extension, `\`-separated).
fn msg_set_archive_gmd(path: &str) -> Option<String> {
    let slashed = path.replace('\\', "/");
    let stem = strip_ext(&slashed, ".mss", false)?;
    if stem.is_empty() {
        return None;
    }
    Some(stem.replace('/', "\\"))
}

/// Splits `slashed` at `/{segment}` or leading `{segment}` (ASCII case-insensitive), returning
/// `(optional_prefix, tail)`.
fn split_segment<'a>(slashed: &'a str, segment: &str) -> Option<(Option<&'a str>, &'a str)> {
    let with_slash = format!("/{segment}");
    if let Some((prefix, tail)) = split_once_ascii_ci(slashed, &with_slash) {
        return Some((Some(prefix), tail));
    }
    let tail = strip_prefix_ascii_ci(slashed, segment)?;
    Some((None, tail))
}

/// Maps `<prefix>/ui/00_param/quest_text/<name>` (or `ui/00_param/quest_text/<name>`) to its
/// `quest_info` `.gmd` path.
fn quest_text_path(file: &str, require_ext: bool, slash: char, with_ext: bool) -> Option<String> {
    let slashed = file.replace('\\', "/");
    let (prefix, tail) = split_segment(&slashed, "ui/00_param/quest_text/")?;
    let name = strip_ext(tail, ".qtd", require_ext)?;
    if name.is_empty() {
        return None;
    }
    let ext = if with_ext { ".gmd" } else { "" };
    let joined = match prefix {
        Some(prefix) if !prefix.is_empty() => {
            format!("{prefix}/ui/00_message/quest_info/{name}{ext}")
        }
        _ => format!("ui/00_message/quest_info/{name}{ext}"),
    };
    Some(if slash == '\\' {
        joined.replace('/', "\\")
    } else {
        joined
    })
}

/// A quest's text data's messages: `<quest>/ui/00_param/quest_text/<name>.qtd`'s are
/// `<quest>/ui/00_message/quest_info/<name>.gmd`.
pub(crate) fn quest_text_gmd(file: &str) -> Option<String> {
    quest_text_path(file, true, '/', true)
}

/// A quest's text data's linked `.gmd` archive path (without extension, `\`-separated).
fn quest_text_archive_gmd(path: &str) -> Option<String> {
    quest_text_path(path, false, '\\', false)
}

/// Maps `<prefix>/ui/00_param/tutorial_guide/tutorial_guide_<n>` (or without prefix) to its
/// step `.gmd` path.
fn tutorial_steps_path(
    file: &str,
    require_ext: bool,
    slash: char,
    with_ext: bool,
) -> Option<String> {
    let slashed = file.replace('\\', "/");
    let (prefix, tail) = split_segment(&slashed, "ui/00_param/tutorial_guide/")?;
    let rest = strip_prefix_ascii_ci(tail, "tutorial_guide_")?;
    let number = strip_ext(rest, ".tdm", require_ext)?;
    if number.is_empty() {
        return None;
    }
    let ext = if with_ext { ".gmd" } else { "" };
    let joined = match prefix {
        Some(prefix) if !prefix.is_empty() => {
            format!("{prefix}/ui/00_message/tutorial_guide/steps/tutorial_guide_step{number}{ext}")
        }
        _ => format!("ui/00_message/tutorial_guide/steps/tutorial_guide_step{number}{ext}"),
    };
    Some(if slash == '\\' {
        joined.replace('/', "\\")
    } else {
        joined
    })
}

/// A tutorial dialog's pages: `<guide>/ui/00_param/tutorial_guide/tutorial_guide_<n>.tdm`'s are
/// `<guide>/ui/00_message/tutorial_guide/steps/tutorial_guide_step<n>.gmd`.
pub(crate) fn tutorial_steps_gmd(file: &str) -> Option<String> {
    tutorial_steps_path(file, true, '/', true)
}

/// A tutorial dialog's linked step `.gmd` archive path (without extension, `\`-separated).
fn tutorial_steps_archive_gmd(path: &str) -> Option<String> {
    tutorial_steps_path(path, false, '\\', false)
}

/// Maps `<prefix>/00_param/master/am_spot_<area>` (or without prefix) to its spot info `.gmd`
/// path, with leading zeros stripped from `<area>`.
fn area_spot_path(file: &str, require_ext: bool, slash: char, with_ext: bool) -> Option<String> {
    let slashed = file.replace('\\', "/");
    let (prefix, tail) = split_segment(&slashed, "00_param/master/")?;
    let rest = strip_prefix_ascii_ci(tail, "am_spot_")?;
    let area: u32 = strip_ext(rest, ".ams", require_ext)?.parse().ok()?;
    let ext = if with_ext { ".gmd" } else { "" };
    let joined = match prefix {
        Some(prefix) if !prefix.is_empty() => {
            format!("{prefix}/00_message/master/area{area}_spot_info{ext}")
        }
        _ => format!("00_message/master/area{area}_spot_info{ext}"),
    };
    Some(if slash == '\\' {
        joined.replace('/', "\\")
    } else {
        joined
    })
}

/// An area master's spots' texts: `<ui>/00_param/master/am_spot_<area>.ams`'s are
/// `<ui>/00_message/master/area<area>_spot_info.gmd`, the area without leading zeros.
pub(crate) fn area_spot_gmd(file: &str) -> Option<String> {
    area_spot_path(file, true, '/', true)
}

/// An area master's spots' linked `.gmd` archive path (without extension, `\`-separated).
fn area_spot_archive_gmd(path: &str) -> Option<String> {
    area_spot_path(path, false, '\\', false)
}

/// A quest text data file's linked `.gmd` message file.
pub(super) fn quest_text(
    file: &Named<'_>,
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    if let QuestText::Unknown { version, .. } = QuestText::read(file.bytes, layout)? {
        return Err(ReferenceError::Version {
            class: QuestText::CLASS,
            version,
        });
    }
    let Some(gmd) = quest_text_archive_gmd(file.path) else {
        return Ok(Vec::new());
    };
    Ok(vec![Reference {
        edge: Edge::MessageFile,
        key: class_key(GuiMessage::CLASS, gmd)?,
        need: Need::Required,
    }])
}

/// A message set's linked `.gmd` message file.
pub(super) fn msg_set(file: &Named<'_>, layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    if let MsgSet::Unknown { version, .. } = MsgSet::read(file.bytes, layout)? {
        return Err(ReferenceError::Version {
            class: MsgSet::CLASS,
            version: version.into(),
        });
    }
    let Some(gmd) = msg_set_archive_gmd(file.path) else {
        return Ok(Vec::new());
    };
    Ok(vec![Reference {
        edge: Edge::MessageFile,
        key: class_key(GuiMessage::CLASS, gmd)?,
        need: Need::Required,
    }])
}

/// A tutorial dialog's linked step `.gmd` and shared title guide `.gmd`.
pub(super) fn tutorial_dialog(
    file: &Named<'_>,
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    if let TutorialDialogMessage::Unknown { version, .. } =
        TutorialDialogMessage::read(file.bytes, layout)?
    {
        return Err(ReferenceError::Version {
            class: TutorialDialogMessage::CLASS,
            version,
        });
    }
    let mut references = vec![Reference {
        edge: Edge::TutorialGuide,
        key: class_key(GuiMessage::CLASS, TUTORIAL_GUIDE_ARCHIVE_PATH.to_owned())?,
        need: Need::Required,
    }];
    if let Some(gmd) = tutorial_steps_archive_gmd(file.path) {
        references.push(Reference {
            edge: Edge::MessageFile,
            key: class_key(GuiMessage::CLASS, gmd)?,
            need: Need::Required,
        });
    }
    Ok(references)
}

/// An area master spot table's linked spot info `.gmd`.
pub(super) fn area_master_spot(
    file: &Named<'_>,
    layout: Layout,
) -> Result<Vec<Reference>, ReferenceError> {
    if let AreaMasterSpotData::Unknown { version, .. } =
        AreaMasterSpotData::read(file.bytes, layout)?
    {
        return Err(ReferenceError::Version {
            class: AreaMasterSpotData::CLASS,
            version,
        });
    }
    let Some(gmd) = area_spot_archive_gmd(file.path) else {
        return Ok(Vec::new());
    };
    Ok(vec![Reference {
        edge: Edge::MessageFile,
        key: class_key(GuiMessage::CLASS, gmd)?,
        need: Need::Required,
    }])
}
