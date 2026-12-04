//! A file's values as a JSON or YAML document, and the file back from one byte for byte.
//!
//! A document names its class and layout, so `import` needs neither:
//!
//! ```yaml
//! class: rAchievement
//! layout: pc
//! build: null
//! data:
//!   tbl2: { achievement: { V2: { head: null, records: [{ id: 1, … }] } } }
//! ```
//!
//! `data` is a texture's model under `texture`, or for an rTbl2 class, a standalone XFS class
//! or a class with a module of its own under `tbl2`, `xfs` or `class` and the class's type
//! (`class: { gui_message: … }`, `xfs: { quest_list: { V15: … } }`), each version under its own
//! name. A texture's pixels go to a sidecar file beside the document, its subresources one
//! after another as the `.tex` file holds them, and the document names the sidecar and each
//! subresource's length, under the texture's version: a reader of the document gets the
//! header's values without megabytes of numbers, and the pixels stay a binary file. A texture
//! of a version with no layout keeps its bytes in the document and has no sidecar. A float
//! keeps its bits ([`ddon_client`]'s `float` form: a finite value as a number, an infinity or a
//! NaN as a string of its bits).
//!
//! An rMaterial's document exported with an effect file also holds `named`: each material's
//! states named by it ([`ddon_client::material::NamedMaterial`]), or why they are not. It is a
//! view of `data`, which the import ignores.
//!
//! A document exported with enrichment also holds `enriched`: what each stage number and each
//! quest, item, NPC, enemy, job, area, spot or land id among its values stands for
//! ([`ddon_client::enrich::Named`]), keyed by the value's place as the import names a value it
//! refuses (`data.tbl2.event_param.V18.records[0].stage`). It too is a view the import ignores.

mod schema;

pub use schema::json_schemas;

use clap::ValueEnum;
use ddon_client::catalog::{self, AnyResource, ClassInfo, Kind, ResourceId};
use ddon_client::core::ReadContext;
use ddon_client::core::{Family, Resource, Rest};
use ddon_client::enrich::{Enricher, Named, Unnamed};
use ddon_client::material::{EffectNames, Material, NamedMaterial};
use ddon_client::shader::Effect;
use ddon_client::texture::{Header, Image, ShFactor, Texture};
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform};
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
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

/// Why a file did not export, or a document did not import.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    #[error(transparent)]
    Schema(#[from] ddon_client::Error),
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
    #[error("the pixels' file `{0}` is not a file name beside the document")]
    PixelsName(String),
    #[error("the pixels' file `{file}`: {error}")]
    PixelsRead { file: String, error: io::Error },
    #[error("the pixels' file holds {found} bytes, not the {expected} the lengths add up to")]
    PixelsLength { found: usize, expected: usize },
}

/// A document: the class, the layout its file was read in, and the values. A class's schema
/// describes the document around its own values, with another `D`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Document<D = Data> {
    class: String,
    layout: Layout,
    /// The client build's number the file was read in, `null` where it is not known; a
    /// document without one imports as one whose build is not known.
    #[serde(default)]
    build: Option<BuildNumber>,
    data: D,
    /// An rMaterial's materials, each with its states named by the effect file; a view of
    /// `data` the import ignores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    named: Option<Vec<MaterialView>>,
    /// What the values' stage numbers and other ids stand for, each by its place in the
    /// document; a view of `data` the import ignores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enriched: Option<BTreeMap<String, Named>>,
}

/// A material's states named by the effect file, or why they are not.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum MaterialView {
    Named(Box<NamedMaterial>),
    Refused(String),
}

/// Each material of an rMaterial file's `bytes` named by `effect`; `None` for another class or
/// a version kept as bytes.
fn named_view(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    effect: &Effect,
) -> Result<Option<Vec<MaterialView>>, DocumentError> {
    if format.class != Material::CLASS {
        return Ok(None);
    }
    let Material::V34(materials) = Material::read(bytes, layout)? else {
        return Ok(None);
    };
    let names = EffectNames::new(effect);
    let views = (0..materials.materials.len())
        .map(|material| match materials.named(material, &names) {
            Ok(named) => MaterialView::Named(Box::new(named)),
            Err(error) => MaterialView::Refused(error.to_string()),
        })
        .collect();
    Ok(Some(views))
}

/// The values, under their family's name.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Data {
    /// An rTbl2 class, under `tbl2` and then the class's type.
    Tbl2(AnyResource),
    /// A standalone XFS class, under `xfs` and then the class's type.
    Xfs(AnyResource),
    Texture(TextureData),
    /// A class with a module of its own, under `class` and then the module's name.
    #[serde(rename = "class")]
    Single(AnyResource),
}

impl Data {
    const fn family(&self) -> &'static str {
        match self {
            Self::Tbl2(_) => "tbl2",
            Self::Xfs(_) => "xfs",
            Self::Texture(_) => "texture",
            Self::Single(_) => "class",
        }
    }
}

/// A texture under its version's name, as the schema's [`Texture`] names it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
enum TextureData {
    V209d(ImageData),
    Va09d(ImageData),
    /// A version with no layout, its bytes in the document.
    Unknown {
        version: u16,
        bytes: Rest,
    },
}

impl TextureData {
    /// The document's texture, and the pixels for the sidecar `file`, if it has one.
    fn of(texture: Texture, file: &str) -> (Self, Option<Vec<u8>>) {
        match texture {
            Texture::V209d(image) => {
                let (data, pixels) = ImageData::of(&image, file);
                (Self::V209d(data), Some(pixels))
            }
            Texture::Va09d(image) => {
                let (data, pixels) = ImageData::of(&image, file);
                (Self::Va09d(data), Some(pixels))
            }
            Texture::Unknown { version, bytes } => (Self::Unknown { version, bytes }, None),
        }
    }

    /// The texture, its sidecar read through `pixels`.
    fn texture(
        self,
        pixels: impl FnOnce(&str) -> io::Result<Vec<u8>>,
    ) -> Result<Texture, DocumentError> {
        Ok(match self {
            Self::V209d(data) => Texture::V209d(data.image(pixels)?),
            Self::Va09d(data) => Texture::Va09d(data.image(pixels)?),
            Self::Unknown { version, bytes } => Texture::Unknown { version, bytes },
        })
    }
}

/// A texture's image with its pixels in a sidecar file.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ImageData {
    header: Header,
    sh_factor: Option<ShFactor>,
    pixels: PixelsFile,
}

/// The sidecar: its file name beside the document, and each subresource's length in it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PixelsFile {
    file: String,
    lengths: Vec<usize>,
}

/// An exported file: the document, a texture's pixels for the sidecar file it names, how many
/// values enrichment named, and those it found no name for.
pub struct Exported {
    pub document: Vec<u8>,
    pub pixels: Option<Vec<u8>>,
    pub named: usize,
    pub unnamed: Vec<Unnamed>,
}

/// The client's files as an enricher reads them: by their path in the client folder.
pub type ClientEnricher = Enricher<ClientReader>;

/// A reader of the client's files by their path in the client folder, `None` for one it does
/// not have.
pub type ClientReader = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// The views a document holds beside its values: an rMaterial's states named by an effect
/// file, and the values' names from the client's files.
#[derive(Clone, Copy, Default)]
pub struct Views<'a> {
    pub effect: Option<&'a Effect>,
    pub enricher: Option<&'a ClientEnricher>,
    /// The document's file, its path in the enricher's client folder with `/` separators: a
    /// class whose message file is named after its own file is named only with it.
    pub file: Option<&'a str>,
}

/// The document of `bytes`, a file of `format` in `layout`; a texture's pixels go to
/// `pixels_file`, a file name beside the document.
pub fn export(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    pixels_file: &str,
) -> Result<Exported, DocumentError> {
    export_named(format, bytes, layout, form, pixels_file, None)
}

/// [`export`]'s document, with an rMaterial's states named by `effect` when there is one.
pub fn export_named(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    pixels_file: &str,
    effect: Option<&Effect>,
) -> Result<Exported, DocumentError> {
    let views = Views {
        effect,
        enricher: None,
        file: None,
    };
    let build = ClientBuild {
        platform: Platform::of(layout),
        number: None,
    };
    export_viewed(format, bytes, build, form, pixels_file, &views)
}

/// [`export`]'s document of a file of the client build `build`, with `views` beside its
/// values.
pub fn export_viewed(
    format: &ClassInfo,
    bytes: &[u8],
    build: ClientBuild,
    form: TextForm,
    pixels_file: &str,
    views: &Views<'_>,
) -> Result<Exported, DocumentError> {
    let layout = build.layout();
    let named = match views.effect {
        Some(effect) => named_view(format, bytes, layout, effect)?,
        None => None,
    };
    let mut pixels = None;
    let data = match format.kind {
        Kind::Resource(ResourceId::Texture) => {
            let (texture, sidecar) = TextureData::of(Texture::read(bytes, layout)?, pixels_file);
            pixels = sidecar;
            Data::Texture(texture)
        }
        Kind::Resource(id) if format.family == Family::Tbl2 => Data::Tbl2(id.read(bytes, layout)?),
        Kind::Resource(id) if format.family == Family::Xfs => Data::Xfs(id.read(bytes, layout)?),
        Kind::Resource(id) => Data::Single(id.read(bytes, layout)?),
    };
    let mut unnamed = Vec::new();
    // A document with no value named holds no section.
    let enriched = views
        .enricher
        .map(|enricher| {
            let enrichment = enricher.enrich_file(format.class, views.file, &data, "data");
            unnamed = enrichment.unnamed;
            enrichment.named
        })
        .filter(|named| !named.is_empty());
    let named_count = enriched.as_ref().map_or(0, BTreeMap::len);
    let document = Document {
        class: format.class.to_owned(),
        layout,
        build: build.number,
        data,
        named,
        enriched,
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
    Ok(Exported {
        document,
        pixels,
        named: named_count,
        unnamed,
    })
}

/// The file a document holds, written in `layout` or, without one, the document's; a
/// texture's sidecar is read through `pixels`, given its file name.
pub fn import(
    document: &[u8],
    form: TextForm,
    layout: Option<Layout>,
    pixels: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> Result<Imported, DocumentError> {
    let Located(document): Located<Document> = match form {
        TextForm::Json => serde_json::from_slice(document)?,
        TextForm::Yaml => serde_saphyr::from_slice_with_options(document, yaml_reading())
            .map_err(|error| DocumentError::Yaml(error.to_string()))?,
    };
    let format = catalog::by_class(&document.class)
        .ok_or_else(|| DocumentError::UnknownClass(document.class.clone()))?;
    let layout = layout.unwrap_or(document.layout);
    let ctx = ReadContext::new(ClientBuild {
        platform: Platform::of(layout),
        number: document.build,
    });
    let bytes = match (format.kind, document.data) {
        (Kind::Resource(ResourceId::Texture), Data::Texture(texture)) => {
            texture.texture(pixels)?.write(ctx)?
        }
        (Kind::Resource(id), Data::Tbl2(model))
            if format.family == Family::Tbl2 && model.id() == id =>
        {
            model.write(ctx)?
        }
        (Kind::Resource(id), Data::Xfs(model))
            if format.family == Family::Xfs && model.id() == id =>
        {
            model.write(ctx)?
        }
        (Kind::Resource(id), Data::Single(model))
            if !matches!(format.family, Family::Tbl2 | Family::Xfs) && model.id() == id =>
        {
            model.write(ctx)?
        }
        (_, data) => {
            return Err(DocumentError::Family {
                class: document.class,
                family: format.family.name(),
                data: data.family(),
            });
        }
    };
    Ok(Imported {
        class: format.class,
        layout,
        bytes,
    })
}

/// A value read from a document, refused naming the place in the document it was read at:
/// the keys and indices from the root, `data.tbl2.achievement.V2.records[3].id`.
struct Located<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Located<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde_path_to_error::deserialize(deserializer)
            .map(Self)
            .map_err(|error| D::Error::custom(format!("{}: {}", error.path(), error.inner())))
    }
}

/// An imported file: its class, the layout it is written in and its bytes.
pub struct Imported {
    pub class: &'static str,
    pub layout: Layout,
    pub bytes: Vec<u8>,
}

impl ImageData {
    /// The document's image, and its pixels for the sidecar `file`.
    fn of(image: &Image, file: &str) -> (Self, Vec<u8>) {
        let lengths = image.subresources.iter().map(Vec::len).collect();
        let data = Self {
            header: image.header,
            sh_factor: image.sh_factor,
            pixels: PixelsFile {
                file: file.to_owned(),
                lengths,
            },
        };
        (data, image.subresources.concat())
    }

    /// The image, its sidecar read through `pixels`.
    fn image(
        self,
        pixels: impl FnOnce(&str) -> io::Result<Vec<u8>>,
    ) -> Result<Image, DocumentError> {
        let file = self.pixels.file;
        let bare = Path::new(&file).file_name().and_then(|name| name.to_str());
        if bare != Some(file.as_str()) || file.contains(['/', '\\']) {
            return Err(DocumentError::PixelsName(file));
        }
        let bytes = pixels(&file).map_err(|error| DocumentError::PixelsRead {
            file: file.clone(),
            error,
        })?;
        let mut lengths = self.pixels.lengths.iter();
        let expected = lengths.try_fold(0usize, |sum, &length| sum.checked_add(length));
        if expected != Some(bytes.len()) {
            return Err(DocumentError::PixelsLength {
                found: bytes.len(),
                expected: expected.unwrap_or(usize::MAX),
            });
        }
        let mut rest = bytes.as_slice();
        let subresources = self
            .pixels
            .lengths
            .iter()
            .map(|&length| {
                let (subresource, after) = rest.split_at(length);
                rest = after;
                subresource.to_vec()
            })
            .collect();
        Ok(Image {
            header: self.header,
            sh_factor: self.sh_factor,
            subresources,
        })
    }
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
