//! Texture (PNG/DDS), font (BMFont + PNG pages), and `rGUI` screen PNG exporters.

use super::{ExportPayload, PngPixelSidecar, open_records, selected_record, stem_of};
use crate::content::Records;
use crate::handlers::{SelectionKey, View2dExtra};
use crate::picture::Picture;
use crate::state::{LOOSE, State};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_client::dti;
use ddon_client::gui_font::GuiFont;
use ddon_client::texture::Texture;
use ddon_export::font::{self, browser as browser_font};
use ddon_export::texture::{self, Coverage, PixelHash};
use std::collections::BTreeMap;

/// Exports the selected `rTexture` at the active mip level as PNG (single file with
/// `<png>.json` sidecar for one layer, folder for array/cube textures) using [`Coverage::Colour`].
pub fn export_texture_png(state: &State) -> Result<ExportPayload, String> {
    export_texture_png_with(state, Coverage::Colour)
}

/// Exports the selected `rTexture` at the active mip level as PNG using `coverage`, writing a
/// `<png>.json` pixel-hash sidecar beside each PNG.
pub fn export_texture_png_with(state: &State, coverage: Coverage) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rTexture" {
        return Err(format!(
            "PNG export requires rTexture, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let tex = Texture::read(bytes, layout).map_err(|error| error.to_string())?;
    let mip = state.view.level;
    let image = texture::image_of(&tex).map_err(|error| error.to_string())?;
    let (_, images) = texture::Pixels::decode_mip(image, layout, mip, coverage)
        .map_err(|error| error.to_string())?;
    let stem = stem_of(&selected.entry.path);
    let mip_suffix = if mip == 0 {
        String::new()
    } else {
        format!("_mip{mip}")
    };
    if images.len() == 1 {
        if let Some(rgba) = images.into_iter().next() {
            let png_name = format!("{stem}{mip_suffix}.png");
            let png_bytes = texture::encode_png(&rgba).map_err(|e| e.to_string())?;
            let sidecar_bytes = serde_json::to_vec(&PngPixelSidecar {
                pixels_sha256: PixelHash::of(&rgba),
            })
            .map_err(|error| error.to_string())?;
            return Ok(ExportPayload::SingleFile {
                title: "Export Texture PNG".to_owned(),
                default_name: png_name.clone(),
                filter_name: "PNG Image (*.png)".to_owned(),
                extensions: vec!["png".to_owned()],
                bytes: png_bytes,
                sidecars: BTreeMap::from([(format!("{png_name}.json"), sidecar_bytes)]),
            });
        }
        return Err("texture mip produced no PNG layers".to_owned());
    }
    let mut files = BTreeMap::new();
    for (layer, rgba) in images.into_iter().enumerate() {
        let png_name = format!("{stem}{mip_suffix}_{layer}.png");
        let sidecar_bytes = serde_json::to_vec(&PngPixelSidecar {
            pixels_sha256: PixelHash::of(&rgba),
        })
        .map_err(|error| error.to_string())?;
        files.insert(format!("{png_name}.json"), sidecar_bytes);
        files.insert(
            png_name,
            texture::encode_png(&rgba).map_err(|e| e.to_string())?,
        );
    }
    Ok(ExportPayload::Folder {
        title: "Export Texture PNG Layers".to_owned(),
        files,
    })
}

/// Exports the selected `rTexture` as a DDS container holding every stored mip level.
pub fn export_texture_dds(state: &State) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rTexture" {
        return Err(format!(
            "DDS export requires rTexture, not {}",
            selected.entry.class
        ));
    }
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let tex = Texture::read(bytes, layout).map_err(|error| error.to_string())?;
    let dds = texture::to_dds(&tex, layout).map_err(|error| error.to_string())?;
    let stem = stem_of(&selected.entry.path);
    Ok(ExportPayload::SingleFile {
        title: "Export Texture DDS".to_owned(),
        default_name: format!("{stem}.dds"),
        filter_name: "DirectDraw Surface (*.dds)".to_owned(),
        extensions: vec!["dds".to_owned()],
        bytes: dds,
        sidecars: BTreeMap::new(),
    })
}

/// Exports the selected `rGUIFont` (`.gfd`) or `rBrowserFont` (`.bft`) as BMFont text, XML,
/// sidecar JSON, and PNG pages.
pub fn export_font_bmfont(state: &State) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    let layout = state.client_build().layout();
    let stem = stem_of(&selected.entry.path);
    let exported = match selected.entry.class {
        "rGUIFont" => {
            let records = open_records(state)?;
            let gui_font = GuiFont::read(bytes, layout).map_err(|error| error.to_string())?;
            let textures =
                resolve_gui_font_textures(&gui_font, records, &selected.archive, layout)?;
            font::export(&gui_font, &stem, &textures, layout).map_err(|error| error.to_string())?
        }
        "rBrowserFont" => {
            let bft = BrowserFont::read(bytes, layout).map_err(|error| error.to_string())?;
            let index = browser_font::file_index(&stem).unwrap_or(0);
            let file = browser_font::BrowserFile {
                index,
                name: &stem,
                font: &bft,
            };
            browser_font::export(&[file], &stem).map_err(|error| error.to_string())?
        }
        other => {
            return Err(format!(
                "BMFont export requires rGUIFont or rBrowserFont, not {other}"
            ));
        }
    };
    let mut files = BTreeMap::new();
    files.insert(format!("{stem}.fnt"), exported.text);
    files.insert(format!("{stem}.xml"), exported.xml);
    files.insert(format!("{stem}.ddon.json"), exported.sidecar);
    for page in exported.pages {
        files.insert(page.file, page.png);
    }
    Ok(ExportPayload::Folder {
        title: "Export BMFont + PNG Pages".to_owned(),
        files,
    })
}

/// Exports the active frame of the selected `rGUI` screen as a PNG image using default view
/// settings.
pub fn export_screen_png(state: &State) -> Result<ExportPayload, String> {
    export_screen_png_with(state, &View2dExtra::default())
}

/// Exports the active frame of the selected `rGUI` screen as a PNG image, respecting the active
/// custom `Sequence`, `Language`, and hidden `GUI Nodes` state in `extra`.
pub fn export_screen_png_with(state: &State, extra: &View2dExtra) -> Result<ExportPayload, String> {
    let selected = selected_record(state)?;
    if selected.entry.class != "rGUI" {
        return Err(format!(
            "Screen PNG export requires rGUI, not {}",
            selected.entry.class
        ));
    }
    let matches_selection = extra
        .key
        .as_ref()
        .is_none_or(|key| *key == SelectionKey::of(selected));
    let (sequence, hidden, language) = if matches_selection {
        (
            extra.gui_sequence.as_str(),
            extra.gui_hidden.iter().cloned().collect::<Vec<_>>(),
            extra.gui_language.as_deref(),
        )
    } else {
        ("DEFAULT", Vec::new(), None)
    };
    let loaded_screen = match &state.picture {
        Some(Some(Ok(pic))) => match pic.as_ref() {
            Picture::Screen(screen) => Some(screen.clone()),
            _ => None,
        },
        _ => None,
    };
    let screen = if let Some(screen) = loaded_screen {
        screen
    } else {
        let records = open_records(state)?;
        let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
        match crate::screen2d::screen(selected, bytes, records)? {
            Picture::Screen(screen) => screen,
            _ => return Err("rGUI did not decode to a screen".to_owned()),
        }
    };
    let max_frames = screen
        .sequences
        .iter()
        .find(|(name, _)| name == sequence)
        .map_or(0, |(_, count)| *count);
    let frame = state.view.level.min(max_frames);
    let is_default = sequence == screen.layered.format && hidden.is_empty() && language.is_none();
    let rgba = if is_default
        && let Some((level, Ok(images))) = &state.images
        && *level == frame
        && let Some(image) = images.get(state.view.layer)
    {
        image.clone()
    } else {
        (screen.render)(sequence, frame, &hidden, language)?
    };
    let png = texture::encode_rgba_png(rgba.width, rgba.height, rgba.pixels)
        .map_err(|e| e.to_string())?;
    let stem = stem_of(&selected.entry.path);
    Ok(ExportPayload::SingleFile {
        title: "Export Screen PNG".to_owned(),
        default_name: format!("{stem}_frame{frame}.png"),
        filter_name: "PNG Image (*.png)".to_owned(),
        extensions: vec!["png".to_owned()],
        bytes: png,
        sidecars: BTreeMap::new(),
    })
}

/// Resolves each texture page of a `GuiFont` from the open client (own archive first).
fn resolve_gui_font_textures(
    gui_font: &GuiFont,
    records: &Records,
    archive: &str,
    layout: Layout,
) -> Result<Vec<Texture>, String> {
    let paths = match gui_font {
        GuiFont::V10C06(found) => found.page_paths(),
        GuiFont::Unknown { version, .. } => {
            return Err(format!("font version {version:#x} has no layout here"));
        }
    };
    let texture_id = dti::type_id_of_class("rTexture").ok_or("no class rTexture")?;
    let own = (archive != LOOSE).then_some(archive);
    paths
        .iter()
        .map(|path| {
            let text = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let stem = text
                .rsplit_once('.')
                .map_or(text.as_str(), |(stem, _)| stem);
            let holder = records
                .index
                .resolve(stem, texture_id, own)
                .ok_or_else(|| format!("font page {text} is not in the client"))?;
            let bytes = records.read(holder)?;
            Texture::read(&bytes, layout).map_err(|error| format!("{text}: {error}"))
        })
        .collect()
}
