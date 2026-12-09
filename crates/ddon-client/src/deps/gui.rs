//! A screen's resources and a font's texture pages, as the load names them.
//!
//! `rGUI::setData` loads each record of the screen's resource sections whose `pathOffset` is not
//! 0xffffffff, at the path in the string pool:
//!
//! - `TEXTURE`: an rTexture, or an rRenderTargetTexture where `rtype` is `RTYPE_RENDERTARGET`;
//! - `FONT`: an rGUIFont, whose texture pages load with it
//!   ([`Font::page_paths`](crate::gui_font::Font::page_paths));
//! - `MESSAGE`: an rGUIMessage;
//! - `GUIRESOURCE`: an rGUI, a screen the screen includes;
//! - `GENERALRESOURCE`: a resource of the class its `dtiId` names.
//!
//! A texture, a font and a message are first looked for as already loaded at the path's loaded
//! variant ([`loaded_variant`]): its language token replaced by the language setting's
//! (`sGUI::getLanguageFilePath`), and for a texture and a font its platform token by the
//! platform's (`sGUI::getPlatformFilePath`); failing that the path as written loads. An
//! included screen and a general resource load at the path as written.

use super::{Edge, Need, Reference, ReferenceError, ResourceKey};
use crate::Layout;
use crate::core::Resource;
use crate::dti::type_id_of_class;
use crate::gui::Gui;
use crate::gui::sections::Sections;
use crate::gui_font::GuiFont;
use crate::gui_message::GuiMessage;
use crate::texture::Texture;

/// `nGUI::Language::LANGUAGE_SHORT_NAME`: each `nGUI::LANGUAGE`'s short name, by its value
/// (`LANGUAGE_JAPANESE` 0 to `LANGUAGE_PORTUGUESE_BR` 21).
pub const LANGUAGE_SHORT_NAMES: [&str; 22] = [
    "jpn", "eng", "fre", "spa", "ger", "ita", "kor", "chT", "chS", "por", "rus", "pol", "dut",
    "fin", "swe", "dan", "nor", "cze", "hun", "slo", "oth", "ptB",
];

/// `sGUI::getPlatformFilePath`'s `platformName`: each platform's token by its number, the
/// first naming none.
pub const PLATFORM_NAMES: [&str; 7] = ["", "win", "ps3", "360", "wii", "one", "ps4"];

/// `TEXTURE::RTYPE_RENDERTARGET`.
const RTYPE_RENDERTARGET: u8 = 1;

/// The platform token of the client a layout is read for: `win` for the Windows client, `ps4`
/// for the PlayStation 4's.
pub fn platform_name(layout: Layout) -> &'static str {
    match layout {
        Layout::Pc => PLATFORM_NAMES[1],
        Layout::Ps4 => PLATFORM_NAMES[6],
    }
}

/// `path` with each token of three characters that is one of `names` replaced by `with`; the
/// tokens are the runs between the bytes of `separators`, as `strtok` splits them. `path` is
/// unchanged where `with` is not three bytes.
fn replace_tokens(path: &str, separators: &[u8], names: &[&str], with: &str) -> String {
    let with = with.as_bytes();
    if with.len() != 3 {
        return path.to_owned();
    }
    let mut out = path.as_bytes().to_vec();
    let mut start = 0;
    let bytes = path.as_bytes();
    while start < bytes.len() {
        let end = bytes[start..]
            .iter()
            .position(|byte| separators.contains(byte))
            .map_or(bytes.len(), |at| start + at);
        let token = &bytes[start..end];
        if token.len() == 3
            && names
                .iter()
                .any(|name| name.as_bytes().eq_ignore_ascii_case(token))
        {
            out[start..end].copy_from_slice(with);
        }
        start = end + 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `sGUI::getLanguageFilePath`: `path` with each token of three characters between `\ _ - .`
/// and digits that is a language's short name ([`LANGUAGE_SHORT_NAMES`]) replaced by
/// `language`, itself a short name.
pub fn language_path(path: &str, language: &str) -> String {
    replace_tokens(path, b"\\_-.0123456789", &LANGUAGE_SHORT_NAMES, language)
}

/// `sGUI::getPlatformFilePath`: `path` with each token of three characters between `\ _ - .`
/// that is a platform's ([`PLATFORM_NAMES`]) replaced by `platform`.
pub fn platform_path(path: &str, platform: &str) -> String {
    replace_tokens(path, b"\\_-.", &PLATFORM_NAMES[1..], platform)
}

/// The path a screen's resource named by `edge` at `path` is first looked for at, as already
/// loaded: for a texture and a font, the language variant (where `language` is given) and then
/// the platform variant of `layout`'s client; for a message, the language variant alone.
/// `None` where the edge has no variant or the variant is the path as written.
pub fn loaded_variant(
    edge: &Edge,
    path: &str,
    language: Option<&str>,
    layout: Layout,
) -> Option<String> {
    let languaged = |path: &str| {
        language.map_or_else(|| path.to_owned(), |language| language_path(path, language))
    };
    let variant = match edge {
        Edge::GuiTexture { .. } | Edge::GuiFont { .. } => {
            platform_path(&languaged(path), platform_name(layout))
        }
        Edge::GuiMessage { .. } => languaged(path),
        _ => return None,
    };
    (!variant.eq_ignore_ascii_case(path)).then_some(variant)
}

/// A section of `Linked` records: the record's name, the class each loads and its edge.
struct LinkedSection {
    record: &'static str,
    class: &'static str,
    edge: fn(u32) -> Edge,
}

/// `nGUI::FONT`.
const FONT: LinkedSection = LinkedSection {
    record: "FONT",
    class: GuiFont::CLASS,
    edge: |id| Edge::GuiFont { id },
};

/// `nGUI::MESSAGE`.
const MESSAGE: LinkedSection = LinkedSection {
    record: "MESSAGE",
    class: GuiMessage::CLASS,
    edge: |id| Edge::GuiMessage { id },
};

/// `nGUI::GUIRESOURCE`.
const GUIRESOURCE: LinkedSection = LinkedSection {
    record: "GUIRESOURCE",
    class: Gui::CLASS,
    edge: |id| Edge::GuiResource { id },
};

/// The text at `offset` in `sections`' string pool, refused by name where it has none.
fn text(sections: &Sections, record: &'static str, offset: u32) -> Result<String, ReferenceError> {
    sections
        .string(offset)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .ok_or(ReferenceError::NoString { record, offset })
}

/// The key of class `class` at `path`, refused where the class has no DTI id.
fn class_key(class: &str, path: String) -> Result<ResourceKey, ReferenceError> {
    Ok(ResourceKey::Path {
        type_id: type_id_of_class(class).ok_or_else(|| ReferenceError::UnknownClass {
            class: class.to_owned(),
        })?,
        path,
    })
}

/// A screen's textures, fonts, messages, included screens and general resources.
pub(super) fn screen(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    let screen = match Gui::read(bytes, layout)? {
        Gui::V21f13(screen) => screen,
        Gui::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: Gui::CLASS,
                version,
            });
        }
    };
    let sections = &screen.sections;
    let required = |edge: Edge, key: ResourceKey| Reference {
        edge,
        key,
        need: Need::Required,
    };
    let mut references = Vec::new();
    for texture in &sections.textures {
        if texture.path_offset == u32::MAX {
            continue;
        }
        let class = if texture.rtype == RTYPE_RENDERTARGET {
            "rRenderTargetTexture"
        } else {
            Texture::CLASS
        };
        let path = text(sections, "TEXTURE", texture.path_offset)?;
        references.push(required(
            Edge::GuiTexture { id: texture.id },
            class_key(class, path)?,
        ));
    }
    for (records, section) in [
        (&sections.fonts, &FONT),
        (&sections.messages, &MESSAGE),
        (&sections.gui_resources, &GUIRESOURCE),
    ] {
        for linked in records {
            if linked.path_offset == u32::MAX {
                continue;
            }
            let path = text(sections, section.record, linked.path_offset)?;
            references.push(required(
                (section.edge)(linked.id),
                class_key(section.class, path)?,
            ));
        }
    }
    for general in &sections.general_resources {
        if general.path_offset == u32::MAX {
            continue;
        }
        let path = text(sections, "GENERALRESOURCE", general.path_offset)?;
        references.push(required(
            Edge::GuiGeneral {
                id: general.id,
                dti: general.dti_id,
            },
            ResourceKey::Path {
                type_id: general.dti_id,
                path,
            },
        ));
    }
    Ok(references)
}

/// A font's texture pages ([`Font::page_paths`](crate::gui_font::Font::page_paths)), each an
/// rTexture.
pub(super) fn font(bytes: &[u8], layout: Layout) -> Result<Vec<Reference>, ReferenceError> {
    let font = match GuiFont::read(bytes, layout)? {
        GuiFont::V10C06(font) => font,
        GuiFont::Unknown { version, .. } => {
            return Err(ReferenceError::Version {
                class: GuiFont::CLASS,
                version,
            });
        }
    };
    let extension = format!(".{}", Texture::EXTENSION);
    font.page_paths()
        .iter()
        .zip(0_u32..)
        .map(|(page, index)| {
            let path = String::from_utf8_lossy(page.as_bytes());
            let path = strip_suffix_ignore_ascii_case(&path, &extension).to_owned();
            Ok(Reference {
                edge: Edge::FontPage { index },
                key: class_key(Texture::CLASS, path)?,
                need: Need::Required,
            })
        })
        .collect()
}

/// `text` with `suffix` removed when `text` ends with `suffix` in any ASCII case.
fn strip_suffix_ignore_ascii_case<'a>(text: &'a str, suffix: &str) -> &'a str {
    let tail = text.len().saturating_sub(suffix.len());
    if text
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        &text[..tail]
    } else {
        text
    }
}
