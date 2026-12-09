//! A screen (`rGUI`) in the 2D tab: drawn at any frame of any sequence with configurable hidden
//! nodes (`Request.hidden`) through `ddon_export::gui_raster::render`, the entry `gui render`
//! draws with, so the tab shows what the command writes. Its resources are found as `gui deps`
//! finds them with the screen's own archive first; its blend states are the effect file's
//! (`usershader/DDOShaderPackage.mfx`).

use crate::content::{Records, Selected, key_of};
use crate::picture::{Layered, Picture, RenderScreen, Rgba, ScreenView};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_scene::Request;
use ddon_client::index::SourceName;
use ddon_client::shader::Shader;
use ddon_export::gui_raster;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The effect file, under the native folder.
const EFFECT_FILE: &str = "usershader/DDOShaderPackage.mfx";
/// The common GUI archive loaded after the screen's own archive when present.
const COMMON_GUI_ARCHIVE: &str = "ui/gui_cmn.arc";

/// The default sequence the tab opens on.
const SEQUENCE: &str = "DEFAULT";

/// The screen `selected` holds in `bytes`, its frames decoded on demand for any sequence,
/// hidden-node set.
///
/// # Errors
///
/// Why it does not draw: a version with no layout here, an effect file that does not read.
pub fn screen(selected: &Selected, bytes: &[u8], records: &Records) -> Result<Picture, String> {
    let gui = Gui::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Gui::V21f13(screen) = gui else {
        return Err("a version with no layout here, kept as bytes".to_owned());
    };
    let (sequences, default_frames, nodes) = collect_sequences_and_nodes(&screen.sections);
    let effect = records
        .source
        .read(&SourceName::Loose(EFFECT_FILE.to_owned()))
        .map_err(|error| format!("{EFFECT_FILE}: {error}"))?;
    let shader = Arc::new(
        Shader::read(&effect, Layout::Pc).map_err(|error| format!("{EFFECT_FILE}: {error}"))?,
    );
    let size = screen
        .view_size
        .map(|side| u32::try_from(side).unwrap_or_default());
    let loaded = default_loaded(records);
    let records = records.clone();
    let key = key_of(&selected.entry);
    let own = selected.own_archive().map(str::to_owned);
    let render: RenderScreen = Arc::new(move |sequence, frame, hidden, language| {
        let mut resolver = records.resolver_for(own.as_deref());
        resolver.loaded.clone_from(&loaded);
        resolver.language = language.map(str::to_owned);
        let request = Request {
            sequence: sequence.to_owned(),
            frame: frame_number(frame),
            size: None,
            hidden: hidden.to_vec(),
            texts: BTreeMap::new(),
            messages: BTreeMap::new(),
        };
        let rendered = gui_raster::render(&resolver, &key, Some(&shader), &request, [0, 0, 0, 0])?;
        let image = rendered.image;
        Ok(Rgba {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        })
    });
    let default_render = Arc::clone(&render);
    Ok(Picture::Screen(ScreenView {
        layered: Layered {
            format: SEQUENCE.to_owned(),
            size: (size[0], size[1]),
            levels: default_frames + 1,
            layers: 1,
            cube: false,
            decode: Arc::new(move |frame| Ok(vec![default_render(SEQUENCE, frame, &[], None)?])),
        },
        sequences,
        nodes,
        render,
    }))
}

fn default_loaded(records: &Records) -> Vec<String> {
    records
        .index
        .archives()
        .into_iter()
        .find(|archive| {
            archive
                .replace('\\', "/")
                .eq_ignore_ascii_case(COMMON_GUI_ARCHIVE)
        })
        .map_or_default(|archive| vec![archive.to_owned()])
}

fn collect_sequences_and_nodes(
    sections: &ddon_client::gui::sections::Sections,
) -> (Vec<(String, u32)>, u32, Vec<String>) {
    let mut seq_map: BTreeMap<String, u32> = BTreeMap::new();
    for sequence in &sections.sequences {
        if let Some(raw) = sections.string(sequence.name_offset) {
            let name = String::from_utf8_lossy(raw).into_owned();
            if !name.is_empty() {
                let entry = seq_map.entry(name).or_insert(0);
                *entry = (*entry).max(sequence.frame_count);
            }
        }
    }
    let default_frames = seq_map.get(SEQUENCE).copied().unwrap_or(0);
    let sequences = if seq_map.is_empty() {
        vec![(SEQUENCE.to_owned(), 0)]
    } else {
        seq_map.into_iter().collect()
    };
    let mut node_set = BTreeSet::new();
    for instance in &sections.instances {
        if let Some(raw) = sections.string(instance.name_offset) {
            let name = String::from_utf8_lossy(raw).into_owned();
            if !name.is_empty() {
                node_set.insert(name);
            }
        }
    }
    (sequences, default_frames, node_set.into_iter().collect())
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a frame number is 24 bits, exact in a float"
)]
const fn frame_number(frame: u32) -> f32 {
    frame as f32
}
