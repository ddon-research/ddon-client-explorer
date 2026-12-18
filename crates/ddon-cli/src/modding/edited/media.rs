//! Texture, sound, font and GUI screen helpers for `mod build` and `mod check`.

use super::{Content, Edited, FontFiles, said};
use crate::motion;
use crate::texture::{self, Coverage, PictureFiles};
use ddon_client::Layout;
use ddon_client::container::ResourceArchive;
use ddon_client::core::Resource;
use ddon_client::dti::type_id_of_class;
use ddon_client::gui_font::GuiFont;
use ddon_client::sound_source_ogg::{CAPTURE_PATTERN, OggVorbis};
use ddon_client::texture::Texture;
use ddon_client::wave::Wave;
use ddon_export::font as font_export;
use ddon_export::gui::{GuiDocument, ImportKind, import_document};
use ddon_export::modding::validate::Judgment;
use ddon_export::sound::{self as sound_codec, Imported as SoundImported};
use ddon_export::texture::{Picture, import as import_texture};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Loads each `.tex` page referenced by `base` (when `base` is an `rGUIFont`) from `archives`.
pub(in crate::modding) fn font_archive_pages(
    base: &[u8],
    class: Option<&'static str>,
    archives: &[&ResourceArchive],
    layout: Layout,
) -> BTreeMap<String, Vec<u8>> {
    let mut pages = BTreeMap::new();
    if class != Some(GuiFont::CLASS) {
        return pages;
    }
    let Ok(font) = GuiFont::read(base, layout) else {
        return pages;
    };
    let Ok(names) = font_export::page_textures(&font) else {
        return pages;
    };
    let GuiFont::V10C06(inner) = &font else {
        return pages;
    };
    let Some(tex_type) = type_id_of_class(Texture::CLASS) else {
        return pages;
    };
    let tex_ext = format!(".{}", Texture::EXTENSION);
    for (page_path, file_name) in inner.page_paths().iter().zip(names) {
        let raw = String::from_utf8_lossy(page_path.as_bytes()).replace('/', "\\");
        let tail_len = raw.len().saturating_sub(tex_ext.len());
        let wanted = if raw
            .as_bytes()
            .get(tail_len..)
            .is_some_and(|end| end.eq_ignore_ascii_case(tex_ext.as_bytes()))
        {
            &raw[..tail_len]
        } else {
            &raw
        };
        let wanted_stem = file_name
            .strip_suffix(&tex_ext)
            .or_else(|| file_name.strip_suffix(".TEX"))
            .unwrap_or(&file_name);
        'archive_loop: for archive in archives {
            for entry in &archive.entries {
                if entry.info().type_id != tex_type {
                    continue;
                }
                let entry_path = entry.info().path_text().replace('/', "\\");
                let matches_full = entry_path.eq_ignore_ascii_case(wanted);
                let matches_stem = entry_path
                    .rsplit('\\')
                    .next()
                    .is_some_and(|stem| stem.eq_ignore_ascii_case(wanted_stem));
                if (matches_full || matches_stem)
                    && let Ok(inflated) = entry.inflate()
                {
                    pages.insert(file_name.clone(), inflated.data);
                    break 'archive_loop;
                }
            }
        }
    }
    pages
}

pub(super) fn try_open_gui_document(
    path: &Path,
    form: crate::document::TextForm,
) -> Result<Option<Edited>, String> {
    let bytes =
        std::fs::read(path).map_err(|error| format!("{}: not read: {error}", path.display()))?;
    let looks_like_gui_doc = match form {
        crate::document::TextForm::Json => serde_json::from_slice::<serde_json::Value>(&bytes)
            .is_ok_and(|v| v.get("format_version").is_some() && v.get("data").is_none()),
        crate::document::TextForm::Yaml => serde_saphyr::from_slice::<serde_json::Value>(&bytes)
            .is_ok_and(|v| v.get("format_version").is_some() && v.get("data").is_none()),
    };
    if !looks_like_gui_doc {
        return Ok(None);
    }
    let doc =
        crate::gui::doc::deserialize_doc(&bytes, form, path).map_err(|failure| said(&failure))?;
    Ok(Some(Edited::Gui(Box::new(doc))))
}

pub(super) fn default_font_sidecar(path: &Path) -> PathBuf {
    let direct = path.with_file_name(format!("{}.ddon.json", motion::stem(path)));
    if direct.is_file() {
        return direct;
    }
    let stem = motion::stem(path);
    if let Some(stripped) = stem.strip_suffix(".xml") {
        let fallback = path.with_file_name(format!("{stripped}.ddon.json"));
        if fallback.is_file() {
            return fallback;
        }
    }
    direct
}

pub(super) fn texture_array_count(texture: &Texture) -> Result<usize, String> {
    match texture {
        Texture::V209d(image) | Texture::Va09d(image) => {
            Ok(usize::from(image.header.array_count).max(1))
        }
        Texture::Unknown { version, .. } => {
            Err(format!("texture version 0x{version:x} has no layout here"))
        }
    }
}

pub(super) fn resolve_texture_pngs(
    path: &Path,
    array_count: usize,
) -> Result<Vec<PathBuf>, String> {
    if path.is_dir() {
        let mut numbered = Vec::with_capacity(array_count);
        for layer in 0..array_count {
            numbered.push(path.join(format!("{layer}.png")));
        }
        if numbered.iter().all(|p| p.is_file()) {
            return Ok(numbered);
        }
        let mut layer0_prefixes = std::fs::read_dir(path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".0.png")
                    .or_else(|| name.strip_suffix(".0.PNG"))
                    .map(|prefix| path.join(prefix))
            })
            .collect::<Vec<_>>();
        layer0_prefixes.sort();
        if let [prefix] = layer0_prefixes.as_slice() {
            return layer_paths_from_prefix(prefix, array_count);
        }
        return Err(format!(
            "{}: expected 0.png..{}.png or <name>.0.png..{}.png",
            path.display(),
            array_count.saturating_sub(1),
            array_count.saturating_sub(1)
        ));
    }
    let name = path.to_string_lossy();
    let stripped_layer0 = name
        .strip_suffix(".0.png")
        .or_else(|| name.strip_suffix(".0.PNG"));
    if array_count == 1 {
        if path.is_file() {
            return Ok(vec![path.to_path_buf()]);
        }
        if let Some(stem) = name
            .strip_suffix(".png")
            .or_else(|| name.strip_suffix(".PNG"))
        {
            let layer0 = PathBuf::from(format!("{stem}.0.png"));
            if layer0.is_file() {
                return Ok(vec![layer0]);
            }
        }
        return Err(format!("{}: not read: no such file", path.display()));
    }
    if let Some(prefix) = stripped_layer0 {
        return layer_paths_from_prefix(Path::new(prefix), array_count);
    }
    if let Some(stem) = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".PNG"))
    {
        let layer0 = PathBuf::from(format!("{stem}.0.png"));
        if layer0.is_file() {
            return layer_paths_from_prefix(Path::new(stem), array_count);
        }
    }
    Err(format!(
        "{}: texture has {array_count} layers; name `<prefix>.0.png` beside `<prefix>.1.png`..",
        path.display()
    ))
}

fn layer_paths_from_prefix(prefix: &Path, array_count: usize) -> Result<Vec<PathBuf>, String> {
    let prefix_str = prefix.to_string_lossy();
    let mut paths = Vec::with_capacity(array_count);
    for layer in 0..array_count {
        let candidate = PathBuf::from(format!("{prefix_str}.{layer}.png"));
        if !candidate.is_file() {
            return Err(format!(
                "{}: missing layer {layer} PNG for {array_count}-layer texture",
                candidate.display()
            ));
        }
        paths.push(candidate);
    }
    Ok(paths)
}

pub(super) fn sound_content(path: &Path, is_stream: bool, base: &[u8]) -> Result<Content, String> {
    let source =
        std::fs::read(path).map_err(|error| format!("{}: not read: {error}", path.display()))?;
    if is_stream {
        let stream = OggVorbis::read(base, Layout::Pc).map_err(|error| error.to_string())?;
        let imported = if source.starts_with(&CAPTURE_PATTERN) {
            sound_codec::rewrap_stream(&stream, &source)
        } else {
            let pcm = sound_codec::read_source(&source).map_err(|error| error.to_string())?;
            sound_codec::import_stream(&stream, &pcm)
        }
        .map_err(|error| error.to_string())?;
        return match imported {
            SoundImported::Unchanged => Ok(Content {
                bytes: base.to_vec(),
                notes: vec!["sound unchanged".to_owned()],
            }),
            SoundImported::Changed(stream) => Ok(Content {
                bytes: stream
                    .write(Layout::Pc)
                    .map_err(|error| error.to_string())?,
                notes: vec!["sound rewrapped".to_owned()],
            }),
        };
    }
    let wave = Wave::read(base, Layout::Pc).map_err(|error| error.to_string())?;
    let pcm = sound_codec::read_source(&source).map_err(|error| error.to_string())?;
    match sound_codec::import_wave(&wave, &pcm).map_err(|error| error.to_string())? {
        SoundImported::Unchanged => Ok(Content {
            bytes: base.to_vec(),
            notes: vec!["sound unchanged".to_owned()],
        }),
        SoundImported::Changed(wave) => Ok(Content {
            bytes: wave.write(Layout::Pc).map_err(|error| error.to_string())?,
            notes: vec!["sound encoded".to_owned()],
        }),
    }
}

pub(super) fn judge_sound(path: &Path, is_stream: bool, built: &[u8]) -> Result<Judgment, String> {
    let source =
        std::fs::read(path).map_err(|error| format!("{}: not read: {error}", path.display()))?;
    if is_stream {
        let stream = OggVorbis::read(built, Layout::Pc).map_err(|error| error.to_string())?;
        let imported = if source.starts_with(&CAPTURE_PATTERN) {
            sound_codec::rewrap_stream(&stream, &source)
        } else {
            let pcm = sound_codec::read_source(&source).map_err(|error| error.to_string())?;
            sound_codec::import_stream(&stream, &pcm)
        };
        return match imported {
            Ok(SoundImported::Unchanged) => Ok(Judgment {
                kind: "sound",
                summary: "identical".to_owned(),
                exceeded: None,
            }),
            Ok(SoundImported::Changed(_)) => Ok(Judgment {
                kind: "sound",
                summary: "differs".to_owned(),
                exceeded: Some(
                    "the built sound stream does not match the edited audio file".to_owned(),
                ),
            }),
            Err(error) => Ok(Judgment {
                kind: "sound",
                summary: "differs".to_owned(),
                exceeded: Some(error.to_string()),
            }),
        };
    }
    let built_wave = Wave::read(built, Layout::Pc).map_err(|error| error.to_string())?;
    let pcm = sound_codec::read_source(&source).map_err(|error| error.to_string())?;
    match sound_codec::import_wave(&built_wave, &pcm) {
        Ok(SoundImported::Unchanged) => Ok(Judgment {
            kind: "sound",
            summary: "identical".to_owned(),
            exceeded: None,
        }),
        Ok(SoundImported::Changed(re_encoded)) => {
            let re_bytes = re_encoded
                .write(Layout::Pc)
                .map_err(|error| error.to_string())?;
            if re_bytes == built {
                Ok(Judgment {
                    kind: "sound",
                    summary: format!(
                        "encoded match ({} samples, {} Hz)",
                        pcm.samples.len(),
                        pcm.sample_rate
                    ),
                    exceeded: None,
                })
            } else {
                Ok(Judgment {
                    kind: "sound",
                    summary: "differs".to_owned(),
                    exceeded: Some(
                        "the built wave does not match the edited audio file".to_owned(),
                    ),
                })
            }
        }
        Err(error) => Ok(Judgment {
            kind: "sound",
            summary: "differs".to_owned(),
            exceeded: Some(error.to_string()),
        }),
    }
}

fn plain_file_name(name: &str) -> Result<&Path, String> {
    let path = Path::new(name);
    if path
        .file_name()
        .is_some_and(|file| file == path.as_os_str())
    {
        Ok(path)
    } else {
        Err(format!("{name}: a page file is a plain file name"))
    }
}

pub(super) fn font_content(
    files: &FontFiles,
    entry_stem: &str,
    archive_pages: &BTreeMap<String, Vec<u8>>,
) -> Result<Content, String> {
    let png = |name: &str| {
        let path = files
            .folder
            .join(plain_file_name(name).map_err(font_export::FontError::File)?);
        std::fs::read(&path).map_err(|error| {
            font_export::FontError::File(format!("{}: not read: {error}", path.display()))
        })
    };
    if files.is_browser {
        let imported =
            font_export::browser::import(&files.descriptor, &files.sidecar, &png, Layout::Pc)
                .map_err(|error| error.to_string())?;
        let chosen = imported
            .iter()
            .find(|item| item.name.eq_ignore_ascii_case(entry_stem))
            .or_else(|| (imported.len() == 1).then(|| &imported[0]))
            .ok_or_else(|| {
                format!("the browser font sidecar builds no file named `{entry_stem}`")
            })?;
        return Ok(Content {
            bytes: chosen.bft.clone(),
            notes: chosen
                .pages
                .iter()
                .map(|page| format!("page {} {}", page.png, page.change))
                .collect(),
        });
    }
    let texture = |name: &str| {
        let path = files
            .folder
            .join(plain_file_name(name).map_err(font_export::FontError::File)?);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Ok(archive_pages.get(name).cloned())
            }
            Err(error) => Err(font_export::FontError::File(format!(
                "{}: not read: {error}",
                path.display()
            ))),
        }
    };
    let page_files = font_export::PageFiles {
        png: &png,
        texture: &texture,
    };
    let imported = font_export::import(&files.descriptor, &files.sidecar, &page_files, Layout::Pc)
        .map_err(|error| error.to_string())?;
    let mut notes: Vec<String> = imported
        .warnings
        .iter()
        .map(|warning| format!("warning {warning}"))
        .collect();
    for page in &imported.pages {
        notes.push(format!("page {} {}", page.file, page.fidelity));
    }
    Ok(Content {
        bytes: imported.gfd,
        notes,
    })
}

pub(super) fn gui_content(doc: &GuiDocument, base: &[u8]) -> Result<Content, String> {
    let outcome = import_document(base, doc, doc.layout).map_err(|error| error.to_string())?;
    let label = match outcome.kind {
        ImportKind::Identical => "identical",
        ImportKind::ValuesEdited => "values-edited",
        ImportKind::Rebuilt => "rebuilt",
    };
    Ok(Content {
        bytes: outcome.bytes,
        notes: vec![format!("gui {label}")],
    })
}

pub(super) fn texture_png_content(png: &Path, base: &[u8]) -> Result<Content, String> {
    let like = Texture::read(base, Layout::Pc).map_err(|error| error.to_string())?;
    let layers = texture_array_count(&like)?;
    let png_paths = resolve_texture_pngs(png, layers)?;
    let files = PictureFiles {
        inputs: &png_paths,
        from: texture::Target::Png,
        layout: Layout::Pc,
        coverage: Coverage::Colour,
    };
    let (imported, bytes) = texture::import_files(&files, &like)?;
    Ok(Content {
        bytes,
        notes: vec![format!("pixels {}", imported.fidelity)],
    })
}

pub(super) fn texture_dds_content(dds_path: &Path, base: &[u8]) -> Result<Content, String> {
    let like = Texture::read(base, Layout::Pc).map_err(|error| error.to_string())?;
    let dds = std::fs::read(dds_path)
        .map_err(|error| format!("{}: not read: {error}", dds_path.display()))?;
    let imported =
        import_texture(Picture::Dds(&dds), &like, Layout::Pc).map_err(|error| error.to_string())?;
    let bytes = imported
        .texture
        .write(Layout::Pc)
        .map_err(|error| error.to_string())?;
    Ok(Content {
        bytes,
        notes: vec![format!("pixels {}", imported.fidelity)],
    })
}

pub(super) fn judge_gui(doc: &GuiDocument, built: &[u8]) -> Result<Judgment, String> {
    let outcome = import_document(built, doc, doc.layout).map_err(|error| error.to_string())?;
    if outcome.kind == ImportKind::Identical {
        Ok(Judgment {
            kind: "gui",
            summary: "identical".to_owned(),
            exceeded: None,
        })
    } else {
        Ok(Judgment {
            kind: "gui",
            summary: "differs".to_owned(),
            exceeded: Some("the built screen does not match the edited GUI document".to_owned()),
        })
    }
}

pub(super) fn judge_dds(dds_path: &Path, built: &[u8]) -> Result<Judgment, String> {
    let like = Texture::read(built, Layout::Pc).map_err(|error| error.to_string())?;
    let dds = std::fs::read(dds_path)
        .map_err(|error| format!("{}: not read: {error}", dds_path.display()))?;
    let imported =
        import_texture(Picture::Dds(&dds), &like, Layout::Pc).map_err(|error| error.to_string())?;
    let rebuilt = imported
        .texture
        .write(Layout::Pc)
        .map_err(|error| error.to_string())?;
    if rebuilt == built {
        Ok(Judgment {
            kind: "texture",
            summary: format!("dds identical ({} bytes)", built.len()),
            exceeded: None,
        })
    } else {
        Ok(Judgment {
            kind: "texture",
            summary: "dds differs".to_owned(),
            exceeded: Some("the built texture does not match the DDS image".to_owned()),
        })
    }
}

pub(super) fn judge_font(
    files: &FontFiles,
    entry_stem: &str,
    archive_pages: &BTreeMap<String, Vec<u8>>,
    built: &[u8],
) -> Result<Judgment, String> {
    let rebuilt = font_content(files, entry_stem, archive_pages)?;
    if rebuilt.bytes == built {
        Ok(Judgment {
            kind: "font",
            summary: "identical".to_owned(),
            exceeded: None,
        })
    } else {
        Ok(Judgment {
            kind: "font",
            summary: "differs".to_owned(),
            exceeded: Some("the built font does not match the edited BMFont descriptor".to_owned()),
        })
    }
}

pub(super) fn judge_shader(folder: &Path, built: &[u8]) -> Result<Judgment, String> {
    let (matches, count) = crate::shader::verify_packed_folder(built, folder, Layout::Pc)?;
    if matches {
        Ok(Judgment {
            kind: "shader",
            summary: format!("identical ({count} programs)"),
            exceeded: None,
        })
    } else {
        Ok(Judgment {
            kind: "shader",
            summary: "differs".to_owned(),
            exceeded: Some(
                "the built shader package's programs do not match the folder's".to_owned(),
            ),
        })
    }
}
