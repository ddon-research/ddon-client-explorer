//! A file's values as a JSON or YAML document, and the file back from one byte for byte.
//!
//! A document names its class and layout, so `import` needs neither:
//!
//! ```yaml
//! class: rAchievement
//! layout: pc
//! data:
//!   tbl2: { head: [], records: [...] }
//! ```
//!
//! `data` is the schema's model under its family's name (`tbl2`, `xfs`, `texture`, `wave`).
//! Bulk bytes go to a sidecar file beside the document: a texture's pixels (its subresources
//! one after another as the `.tex` file holds them) and a wave's samples (its `data` chunks in
//! order). The document names the sidecar and each part's length, so a reader of the document
//! gets the header's values without megabytes of numbers, and the bytes stay a binary file. A
//! float keeps its bits ([`ddon_schema`]'s `float` form: a finite value as a number, an
//! infinity or a NaN as a string of its bits).

use clap::ValueEnum;
use ddon_schema::Layout;
use ddon_schema::catalog::Format;
use ddon_schema::tbl2::Table;
use ddon_schema::texture::{Header, ShFactor, Texture};
use ddon_schema::wave::{Chunk, Opaque, Wave, WaveFormat};
use ddon_schema::xfs::Xfs;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

/// The text a document is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TextForm {
    Json,
    Yaml,
}

impl TextForm {
    /// The extension a document of this form has.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Yaml => "yaml",
        }
    }

    /// The form a document's extension names (`json`, `yaml` or `yml`, without case).
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "json" => Some(Self::Json),
            "yaml" | "yml" => Some(Self::Yaml),
            _ => None,
        }
    }
}

/// The extension of the sidecar a format's document has, if it has one: `pixels` for a
/// texture, `samples` for a wave.
pub const fn sidecar_extension(format: Format) -> Option<&'static str> {
    match format {
        Format::Texture => Some("pixels"),
        Format::Wave => Some("samples"),
        Format::Tbl2(_) | Format::Xfs(_) => None,
    }
}

/// Why a file did not export, or a document did not import.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error(transparent)]
    Schema(#[from] ddon_schema::Error),
    #[error("the JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the YAML: {0}")]
    Yaml(String),
    #[error("no class `{0}` is one the schema reads")]
    UnknownClass(String),
    #[error("class {class} is {family}, not the document's `{data}`")]
    Family {
        class: String,
        family: &'static str,
        data: &'static str,
    },
    #[error("the sidecar file `{0}` is not a file name beside the document")]
    SidecarName(String),
    #[error("the sidecar file `{file}`: {error}")]
    SidecarRead { file: String, error: io::Error },
    #[error("the sidecar file holds {found} bytes, not the {expected} the lengths add up to")]
    SidecarLength { found: usize, expected: usize },
    #[error("the document names {lengths} lengths for its {parts} data chunks")]
    SidecarParts { lengths: usize, parts: usize },
}

/// A document: the class, the layout its file was read in, and the values.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    class: String,
    layout: Layout,
    data: Data,
}

/// The values, under their family's name.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Data {
    Tbl2(Table),
    Xfs(Xfs),
    Texture(TextureData),
    Wave(WaveData),
}

impl Data {
    const fn family(&self) -> &'static str {
        match self {
            Self::Tbl2(_) => "tbl2",
            Self::Xfs(_) => "xfs",
            Self::Texture(_) => "texture",
            Self::Wave(_) => "wave",
        }
    }
}

/// A texture with its pixels in a sidecar file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TextureData {
    header: Header,
    sh_factor: Option<ShFactor>,
    pixels: Sidecar,
}

/// A wave with its `data` chunks' bytes in a sidecar file: each `data` chunk of `chunks` is
/// empty, its bytes the sidecar's part at the same place.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaveData {
    format: WaveFormat,
    chunks: Vec<Chunk>,
    trailing: Vec<Opaque>,
    samples: Sidecar,
}

/// A sidecar: its file name beside the document, and each part's length in it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sidecar {
    file: String,
    lengths: Vec<usize>,
}

/// An exported file: the document, and the bytes of the sidecar file it names, if any.
pub struct Exported {
    pub document: Vec<u8>,
    pub sidecar: Option<Vec<u8>>,
}

/// The document of `bytes`, a file of `format` in `layout`; bulk bytes go to `sidecar_file`,
/// a file name beside the document.
pub fn export(
    format: Format,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    sidecar_file: &str,
) -> Result<Exported, DocumentError> {
    let mut sidecar = None;
    let mut side = |parts: Vec<Vec<u8>>| {
        let lengths = parts.iter().map(Vec::len).collect();
        sidecar = Some(parts.concat());
        Sidecar {
            file: sidecar_file.to_owned(),
            lengths,
        }
    };
    let data = match format {
        Format::Tbl2(class) => Data::Tbl2(class.read(bytes, layout)?),
        Format::Xfs(_) => Data::Xfs(Xfs::read(bytes, layout)?),
        Format::Texture => {
            let texture = Texture::read(bytes, layout)?;
            Data::Texture(TextureData {
                header: texture.header,
                sh_factor: texture.sh_factor,
                pixels: side(texture.subresources),
            })
        }
        Format::Wave => {
            let mut wave = Wave::read(bytes, layout)?;
            let parts = wave
                .chunks
                .iter_mut()
                .filter_map(|chunk| match chunk {
                    Chunk::Data(bytes) => Some(std::mem::take(bytes)),
                    Chunk::Sampler(_) | Chunk::Other(_) => None,
                })
                .collect();
            Data::Wave(WaveData {
                format: wave.format,
                chunks: wave.chunks,
                trailing: wave.trailing,
                samples: side(parts),
            })
        }
    };
    let document = Document {
        class: format.class().to_owned(),
        layout,
        data,
    };
    let document = match form {
        TextForm::Json => {
            let mut text = serde_json::to_vec_pretty(&document)?;
            text.push(b'\n');
            text
        }
        TextForm::Yaml => serde_saphyr::to_string_with_options(&document, yaml_writing())
            .map_err(|error| DocumentError::Yaml(error.to_string()))?
            .into_bytes(),
    };
    Ok(Exported { document, sidecar })
}

/// The file a document holds, written in `layout` or, without one, the document's; a
/// sidecar is read through `sidecar`, given its file name.
pub fn import(
    document: &[u8],
    form: TextForm,
    layout: Option<Layout>,
    sidecar: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> Result<Imported, DocumentError> {
    let document: Document = match form {
        TextForm::Json => serde_json::from_slice(document)?,
        TextForm::Yaml => serde_saphyr::from_slice_with_options(document, yaml_reading())
            .map_err(|error| DocumentError::Yaml(error.to_string()))?,
    };
    let format = Format::all()
        .find(|format| format.class() == document.class)
        .ok_or_else(|| DocumentError::UnknownClass(document.class.clone()))?;
    let layout = layout.unwrap_or(document.layout);
    let bytes = match (format, document.data) {
        (Format::Tbl2(class), Data::Tbl2(table)) => class.write(&table, layout)?,
        (Format::Xfs(_), Data::Xfs(xfs)) => xfs.write(layout)?,
        (Format::Texture, Data::Texture(texture)) => Texture {
            subresources: parts(texture.pixels, sidecar)?,
            header: texture.header,
            sh_factor: texture.sh_factor,
        }
        .write(layout)?,
        (Format::Wave, Data::Wave(wave)) => wave_of(wave, sidecar)?.write(layout)?,
        (_, data) => {
            return Err(DocumentError::Family {
                class: document.class,
                family: format.family(),
                data: data.family(),
            });
        }
    };
    Ok(Imported {
        class: format.class(),
        bytes,
    })
}

/// An imported file: its class and its bytes.
pub struct Imported {
    pub class: &'static str,
    pub bytes: Vec<u8>,
}

/// The wave with each empty `data` chunk given its sidecar part.
fn wave_of(
    data: WaveData,
    sidecar: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> Result<Wave, DocumentError> {
    let mut chunks = data.chunks;
    let slots: Vec<&mut Vec<u8>> = chunks
        .iter_mut()
        .filter_map(|chunk| match chunk {
            Chunk::Data(bytes) => Some(bytes),
            Chunk::Sampler(_) | Chunk::Other(_) => None,
        })
        .collect();
    if slots.len() != data.samples.lengths.len() {
        return Err(DocumentError::SidecarParts {
            lengths: data.samples.lengths.len(),
            parts: slots.len(),
        });
    }
    if slots.iter().any(|slot| !slot.is_empty()) {
        return Err(DocumentError::Schema(ddon_schema::Error::Invalid {
            what: "a data chunk",
            why: "its bytes are the sidecar's, so the document's must be empty",
        }));
    }
    for (slot, part) in slots.into_iter().zip(parts(data.samples, sidecar)?) {
        *slot = part;
    }
    Ok(Wave {
        format: data.format,
        chunks,
        trailing: data.trailing,
    })
}

/// The sidecar's parts, read through `sidecar` and cut at the lengths.
fn parts(
    named: Sidecar,
    sidecar: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> Result<Vec<Vec<u8>>, DocumentError> {
    let file = named.file;
    let bare = Path::new(&file).file_name().and_then(|name| name.to_str());
    if bare != Some(file.as_str()) || file.contains(['/', '\\']) {
        return Err(DocumentError::SidecarName(file));
    }
    let bytes = sidecar(&file).map_err(|error| DocumentError::SidecarRead {
        file: file.clone(),
        error,
    })?;
    let mut lengths = named.lengths.iter();
    let expected = lengths.try_fold(0usize, |sum, &length| sum.checked_add(length));
    if expected != Some(bytes.len()) {
        return Err(DocumentError::SidecarLength {
            found: bytes.len(),
            expected: expected.unwrap_or(usize::MAX),
        });
    }
    let mut rest = bytes.as_slice();
    Ok(named
        .lengths
        .iter()
        .map(|&length| {
            let (part, after) = rest.split_at(length);
            rest = after;
            part.to_vec()
        })
        .collect())
}

/// YAML as written: strings quoted or plain, never folded into block scalars, whose line
/// breaks a reader could fold differently.
fn yaml_writing() -> serde_saphyr::SerializerOptions {
    serde_saphyr::ser_options! { prefer_block_scalars: false }
}

/// YAML as read: no budget, since an XFS file's objects nest deeper and hold more values than
/// the default budget's configuration-sized limits; the document is the user's own export.
fn yaml_reading() -> serde_saphyr::Options {
    serde_saphyr::options! { budget: None }
}
