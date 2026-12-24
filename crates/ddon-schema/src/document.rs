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
//! keeps its bits (the schema's `float` form: a finite value as a number, an infinity or a
//! NaN as a string of its bits).
//!
//! An rMaterial's document exported with an effect file also holds `named`: each material's
//! states named by it ([`NamedMaterial`]), or why they are not. It is a view of `data`, which
//! the import ignores.
//!
//! A document exported with an [`Enrich`] is placed as the enricher's [`Placement`] says:
//!
//! - [`Placement::Inline`]: a document to read. Each name is written as fields beside the field
//!   it explains, in the same record ([`Inline`]: `category: 1, category_name:
//!   "CATEGORY_USE_ITEM"`), each field whose value is `null` is left out, and `enriched: true`
//!   marks it. The import refuses it: such a document is for reading, and its plain export is
//!   the one to edit.
//! - [`Placement::Keyed`]: the values as the plain export writes them, and `enriched`: what the
//!   values stand for, keyed by the value's place as the import names a value it refuses
//!   (`data.tbl2.event_param.V18.records[0].stage`). It is a view the import ignores, and its
//!   schema is the enricher's [`Enrich::Named`].

mod inline;
mod schema;
mod xfs;

pub use schema::json_schemas;
pub use xfs::XfsDocumentError;

use crate::catalog::{self, AnyResource, ClassInfo, Kind, ResourceId};
use crate::core::ReadContext;
use crate::core::{Family, Resource, Rest};
use crate::material::{EffectNames, Material, NamedMaterial};
use crate::shader::Effect;
use crate::texture::{Header, Image, ShFactor, Texture};
use crate::{BuildNumber, ClientBuild, Layout, Platform};
use schemars::JsonSchema;
use serde::de::{Error as _, IgnoredAny};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::io;
use xfs::{ClassData, XfsData};

/// The text a document is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextForm {
    /// JSON, written pretty with a line end after it.
    Json,
    /// YAML.
    Yaml,
}

impl TextForm {
    /// The extension a document of this form has.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Yaml => "yaml",
        }
    }

    /// The form a document's extension names (`json`, `yaml` or `yml`, without case), given
    /// without its dot.
    #[must_use]
    pub fn of_extension(extension: &str) -> Option<Self> {
        match extension.to_ascii_lowercase().as_str() {
            "json" => Some(Self::Json),
            "yaml" | "yml" => Some(Self::Yaml),
            _ => None,
        }
    }
}

/// Where an enriched document's names go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Placement {
    /// In the document's `enriched` section, keyed by each value's place; the values as the
    /// plain export writes them, so the document imports.
    #[default]
    Keyed,
    /// Beside each value, in its record, with `null` fields left out: a document to read, which
    /// the import refuses.
    Inline,
}

/// A value's name as fields beside the field it explains.
pub trait Inline {
    /// The place of the field the name explains, given the name's own place: the place itself
    /// unless the name is of a part of the value.
    fn anchor<'p>(&self, place: &'p str) -> &'p str {
        place
    }

    /// The fields beside the field `key`, each its key and value, in the order they follow it.
    fn fields(&self, key: &str) -> Vec<(String, serde_json::Value)>;
}

/// What names a document's values beside them: the names go into the document as
/// [`placement`](Self::placement) says, those it found no name for back to the caller.
pub trait Enrich {
    /// A value's name, as the document's `enriched` section holds it.
    type Named: Serialize + JsonSchema + Inline;
    /// A value it found no name for.
    type Unnamed;

    /// Where the names go.
    fn placement(&self) -> Placement {
        Placement::Keyed
    }

    /// The names of the values of `data`, a document's values of the class `class` whose
    /// file is `file` (its path in the client folder with `/` separators, where known), each
    /// keyed by its place under `root`.
    fn enrich<T: Serialize + ?Sized>(
        &self,
        class: &str,
        file: Option<&str>,
        data: &T,
        root: &str,
    ) -> Enriched<Self::Named, Self::Unnamed>;
}

/// What an [`Enrich`] found: each named value by its place, the values the document's file
/// gives, and those it found no name for.
pub struct Enriched<N, U> {
    /// Each named value, by its place in the document.
    pub named: BTreeMap<String, N>,
    /// The values the file gives beside the document's values (a layout's stage, from its
    /// path), in the order a readable document writes them.
    pub file: Vec<FileValue<N>>,
    /// The values it found no name for.
    pub unnamed: Vec<U>,
}

/// A value a document's file gives that is none of its values, such as the stage number its
/// path names: a readable document writes it at its top, before `data`, as `<key>: <value>`
/// and its name's fields of `_<key>` (`stage: 353, _stage_name: "Cell"`). A keyed document,
/// which imports, holds none.
pub struct FileValue<N> {
    /// The field's key.
    pub key: &'static str,
    /// The value.
    pub value: i64,
    /// Its name, where one is found.
    pub name: Option<N>,
}

/// The enrichment a plain document has: none. It names nothing, and has no value.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
pub enum Plain {}

impl Enrich for Plain {
    type Named = Self;
    type Unnamed = Self;

    fn enrich<T: Serialize + ?Sized>(
        &self,
        _class: &str,
        _file: Option<&str>,
        _data: &T,
        _root: &str,
    ) -> Enriched<Self, Self> {
        match *self {}
    }
}

impl<N: Inline> FileValue<N> {
    /// The fields a readable document writes for the value: its own, then its name's.
    fn fields(&self) -> Vec<(String, serde_json::Value)> {
        let mut fields = vec![(self.key.to_owned(), serde_json::Value::from(self.value))];
        if let Some(name) = &self.name {
            fields.extend(name.fields(&format!("_{}", self.key)));
        }
        fields
    }
}

impl Inline for Plain {
    fn fields(&self, _key: &str) -> Vec<(String, serde_json::Value)> {
        match *self {}
    }
}

/// Why a file did not export, or a document did not import.
#[derive(Debug, thiserror::Error)]
pub enum DocumentError {
    /// The schema refused the file or the values.
    #[error(transparent)]
    Schema(#[from] crate::Error),
    /// The JSON did not write or read.
    #[error("the JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// The YAML did not write or read.
    #[error("the YAML: {0}")]
    Yaml(String),
    /// The document names a class the schema does not read.
    #[error("no class `{0}` is one the schema reads")]
    UnknownClass(String),
    /// The document's values are of another family than its class.
    #[error("class {class} is {family}, not the document's `{data}`")]
    Family {
        /// The document's class.
        class: String,
        /// The class's family.
        family: &'static str,
        /// The family the document's values are under.
        data: &'static str,
    },
    /// The pixels' file the document names is not a bare file name.
    #[error("the pixels' file `{0}` is not a file name beside the document")]
    PixelsName(String),
    /// The pixels' file did not read.
    #[error("the pixels' file `{file}`: {error}")]
    PixelsRead {
        /// The file's name.
        file: String,
        /// Why it did not read.
        error: io::Error,
    },
    /// The pixels' file is not as long as the document's lengths add up to.
    #[error("the pixels' file holds {found} bytes, not the {expected} the lengths add up to")]
    PixelsLength {
        /// The file's length.
        found: usize,
        /// The lengths' sum.
        expected: usize,
    },
    /// A name's field is one its record already has.
    #[error("{place}: the name's field `{field}` is one the record already has")]
    Collision {
        /// The record's place.
        place: String,
        /// The field.
        field: String,
    },
    /// A name's place is no field of the document.
    #[error("{0}: a name's place is no field of the document")]
    Unplaced(String),
    /// The document was exported with `--enrich`, to be read: its names sit beside the values
    /// and its `null` fields are left out.
    #[error(
        "the document was exported with --enrich, for reading, and does not import; export the \
         file without --enrich to edit it"
    )]
    Enriched,
}

/// A document: the class, the layout its file was read in, and the values. A class's schema
/// describes the document around its own values, with another `D`; `N` is the enrichment's
/// name of a value, which the import reads past.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Document<D = Data, N = IgnoredAny> {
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
    enriched: Option<BTreeMap<String, N>>,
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
    Xfs(XfsData),
    Texture(TextureData),
    /// A class with a module of its own, under `class` and then the module's name.
    #[serde(rename = "class")]
    Single(ClassData),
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
/// values enrichment named, and those it found no name for (of the enricher's type `U`).
pub struct Exported<U = Plain> {
    /// The document's text.
    pub document: Vec<u8>,
    /// A texture's pixels, for the sidecar file the document names.
    pub pixels: Option<Vec<u8>>,
    /// How many values enrichment named.
    pub named: usize,
    /// The values enrichment found no name for.
    pub unnamed: Vec<U>,
}

/// The views a document holds beside its values: an rMaterial's states named by an effect
/// file, and the values' names from the enricher `E`.
pub struct Views<'a, E = Plain> {
    /// The effect file an rMaterial's states are named by.
    pub effect: Option<&'a Effect>,
    /// What names the values.
    pub enricher: Option<&'a E>,
    /// The document's file, its path in the enricher's client folder with `/` separators: a
    /// class whose message file is named after its own file is named only with it.
    pub file: Option<&'a str>,
}

impl<E> Clone for Views<'_, E> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<E> Copy for Views<'_, E> {}

impl<E> Default for Views<'_, E> {
    fn default() -> Self {
        Self {
            effect: None,
            enricher: None,
            file: None,
        }
    }
}

/// The document of `bytes`, a file of `format` in `layout`; a texture's pixels go to
/// `pixels_file`, a file name beside the document.
///
/// # Errors
///
/// [`DocumentError`] where the file does not read or the document does not write.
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
///
/// # Errors
///
/// As [`export`].
pub fn export_named(
    format: &ClassInfo,
    bytes: &[u8],
    layout: Layout,
    form: TextForm,
    pixels_file: &str,
    effect: Option<&Effect>,
) -> Result<Exported, DocumentError> {
    let views = Views::<Plain> {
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
///
/// # Errors
///
/// As [`export`].
pub fn export_viewed<E: Enrich>(
    format: &ClassInfo,
    bytes: &[u8],
    build: ClientBuild,
    form: TextForm,
    pixels_file: &str,
    views: &Views<'_, E>,
) -> Result<Exported<E::Unnamed>, DocumentError> {
    let layout = build.layout();
    let ctx = ReadContext::new(build);
    let named = match views.effect {
        Some(effect) => named_view(format, bytes, layout, effect)?,
        None => None,
    };
    let mut pixels = None;
    let data = match format.kind {
        Kind::Resource(ResourceId::Texture) => {
            let (texture, sidecar) = TextureData::of(Texture::read(bytes, ctx)?, pixels_file);
            pixels = sidecar;
            Data::Texture(texture)
        }
        Kind::Resource(id) if format.family == Family::Tbl2 => Data::Tbl2(id.read(bytes, ctx)?),
        Kind::Resource(id) if format.family == Family::Xfs => {
            Data::Xfs(XfsData(id.read(bytes, ctx)?))
        }
        Kind::Resource(id) => Data::Single(ClassData(id.read(bytes, ctx)?)),
    };
    let mut unnamed = Vec::new();
    let enrichment = views.enricher.map(|enricher| {
        let enrichment = enricher.enrich(format.class, views.file, &data, "data");
        unnamed = enrichment.unnamed;
        (enricher.placement(), enrichment.named, enrichment.file)
    });
    let named_count = enrichment.as_ref().map_or(0, |(_, named, file)| {
        named.len() + file.iter().filter(|value| value.name.is_some()).count()
    });
    let mut document = Document {
        class: format.class.to_owned(),
        layout,
        build: build.number,
        data,
        named,
        enriched: None,
    };
    let document = match enrichment {
        Some((Placement::Inline, names, file)) if !names.is_empty() || !file.is_empty() => {
            let values = inline::to_node(&document)?;
            let file: Vec<(String, serde_json::Value)> =
                file.iter().flat_map(FileValue::fields).collect();
            written(&inline::readable(values, &file, &names)?, form)?
        }
        // A document with no value named holds no section; the file's values are not among
        // the values it imports, and it holds none of them.
        Some((Placement::Keyed, names, _)) => {
            document.enriched = Some(names).filter(|names| !names.is_empty());
            written(&document, form)?
        }
        Some((Placement::Inline, _, _)) | None => written(&document, form)?,
    };
    Ok(Exported {
        document,
        pixels,
        named: named_count,
        unnamed,
    })
}

/// `document`'s text in `form`.
fn written<T: Serialize>(document: &T, form: TextForm) -> Result<Vec<u8>, DocumentError> {
    Ok(match form {
        TextForm::Json => {
            let mut text = serde_json::to_vec_pretty(document)?;
            text.push(b'\n');
            text
        }
        TextForm::Yaml => serde_saphyr::to_string_with_options(document, yaml_writing())
            .map_err(|error| DocumentError::Yaml(error.to_string()))?
            .into_bytes(),
    })
}

/// Serializes `value` as JSON (pretty with a trailing newline) or YAML.
///
/// # Errors
///
/// [`DocumentError::Json`] or [`DocumentError::Yaml`] where serialization fails.
pub fn encode_text<T: Serialize>(value: &T, form: TextForm) -> Result<Vec<u8>, DocumentError> {
    written(value, form)
}

/// Deserializes `T` from JSON (reporting field paths on failure) or YAML (with no nesting
/// budget).
///
/// # Errors
///
/// [`DocumentError::Json`] or [`DocumentError::Yaml`] where the document does not parse.
pub fn decode_text<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
    form: TextForm,
) -> Result<T, DocumentError> {
    let Located(value) = match form {
        TextForm::Json => serde_json::from_slice(bytes).map_err(DocumentError::from),
        TextForm::Yaml => serde_saphyr::from_slice_with_options(bytes, yaml_reading())
            .map_err(|error| DocumentError::Yaml(error.to_string())),
    }?;
    Ok(value)
}

/// Whether a document that does not read is a readable one ([`Placement::Inline`]), by its
/// mark.
fn is_readable(document: &[u8], form: TextForm) -> bool {
    /// A document's mark alone.
    #[derive(Deserialize)]
    struct Marked {
        #[serde(default)]
        enriched: Option<Mark>,
    }
    /// The mark: `true` in a readable document, the keyed section in another.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Mark {
        Readable(bool),
        Keyed(IgnoredAny),
    }
    let marked: Option<Marked> = match form {
        TextForm::Json => serde_json::from_slice(document).ok(),
        TextForm::Yaml => serde_saphyr::from_slice_with_options(document, yaml_reading()).ok(),
    };
    matches!(
        marked,
        Some(Marked {
            enriched: Some(Mark::Readable(true))
        })
    )
}

/// The file a document holds, written in `layout` or, without one, the document's; a
/// texture's sidecar is read through `pixels`, given its file name.
///
/// # Errors
///
/// [`DocumentError`] where the document does not read, names a class the schema does not
/// read, or holds values its class's writer refuses.
pub fn import(
    document: &[u8],
    form: TextForm,
    layout: Option<Layout>,
    pixels: impl FnOnce(&str) -> io::Result<Vec<u8>>,
) -> Result<Imported, DocumentError> {
    let document: Document = match decode_text(document, form) {
        Ok(read) => read,
        Err(_) if is_readable(document, form) => return Err(DocumentError::Enriched),
        Err(error) => return Err(error),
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
        (Kind::Resource(id), Data::Xfs(XfsData(model)))
            if format.family == Family::Xfs && model.id() == id =>
        {
            model.write(ctx)?
        }
        (Kind::Resource(id), Data::Single(ClassData(model)))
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
    /// The class.
    pub class: &'static str,
    /// The layout the file is written in.
    pub layout: Layout,
    /// The file.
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
        let bare = std::path::Path::new(&file)
            .file_name()
            .and_then(|name| name.to_str());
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
