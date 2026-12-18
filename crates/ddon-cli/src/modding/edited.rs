//! A mod's edited file: a JSON or YAML document of its entry's class, a glTF document of a
//! model, collision, motion list or camera list, a PNG or DDS image of a texture, a WAV/FLAC/OGG
//! audio file, a BMFont descriptor with its sidecar, a GUI screen document, or an extracted shader
//! package directory. Each is read through the importer of its own command. The file gives its
//! entry's content for `mod build`, and for `mod check` how far the content a built archive holds
//! lies from it.

mod media;

pub(super) use media::font_archive_pages;

use super::ModFile;
use crate::collision as collision_io;
use crate::document;
use crate::inputs::{has_extension, with_suffix};
use crate::model::{self, EffectFrom};
use crate::motion::{self, ImportFiles, Outcome};
use crate::texture;
use crate::{Context, Failure, camera};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::camera_list::CameraList;
use ddon_client::collision::Collision;
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_font::GuiFont;
use ddon_client::model::ModelFile;
use ddon_client::motion_list::MotionList;
use ddon_client::obj_collision::ObjCollision;
use ddon_client::shader_package::ShaderPackage;
use ddon_client::sound_source_ogg::OggVorbis;
use ddon_client::texture::Texture;
use ddon_client::wave::Wave;
use ddon_client_fs::{ClientDirs, ClientFolder};
use ddon_export::font as font_export;
use ddon_export::gui::GuiDocument;
use ddon_export::modding::validate::{Judgment, Measured, Tolerances, judge};
use media::{
    default_font_sidecar, font_content, gui_content, judge_dds, judge_font, judge_gui,
    judge_shader, judge_sound, resolve_texture_pngs, sound_content, texture_array_count,
    texture_dds_content, texture_png_content, try_open_gui_document,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What the importers read beside a mod's files.
pub(super) struct Tools<'a> {
    /// The effect file a model's vertices are written through, where one is named.
    effect: Option<&'a Path>,
    /// The client's folders, where its `rom` folder lies in a native folder.
    client: Option<ClientDirs>,
    context: &'a Context,
}

impl<'a> Tools<'a> {
    pub(super) fn new(rom: &Path, effect: Option<&'a Path>, context: &'a Context) -> Self {
        let named = Some(rom.as_os_str().to_owned());
        let client = match ClientFolder::resolve(named, context.is_dir) {
            ClientFolder::Available(dirs) => Some(dirs),
            ClientFolder::Unavailable(_) => None,
        };
        Self {
            effect,
            client,
            context,
        }
    }
}

/// A collision glTF/GLB document read from disk, with its folder for buffer URIs.
pub(super) struct CollisionFiles {
    kind: collision_io::Kind,
    document: Vec<u8>,
    folder: PathBuf,
}

/// A BMFont descriptor and sidecar read from disk, with its folder for page PNGs.
pub(super) struct FontFiles {
    folder: PathBuf,
    descriptor: Vec<u8>,
    sidecar: Vec<u8>,
    is_browser: bool,
}

/// An edited file, read.
pub(super) enum Edited {
    Document(document::Imported),
    Gui(Box<GuiDocument>),
    Model(Box<model::ImportFiles>),
    Collision(CollisionFiles),
    Motion(ImportFiles<motion::Sidecar>),
    Camera(ImportFiles<camera::Sidecar>),
    /// One PNG image or the first layer / folder of multi-layer PNGs, by path.
    Texture(PathBuf),
    /// A DDS image, by path.
    TextureDds(PathBuf),
    /// A WAV, FLAC or Ogg Vorbis audio source, by path.
    Sound {
        path: PathBuf,
        is_stream: bool,
    },
    /// A BMFont `.fnt` descriptor and its `.ddon.json` sidecar.
    Font(FontFiles),
    /// An extracted shader package folder containing `programs.json`.
    ShaderPackage(PathBuf),
}

/// An entry's content from an edited file, and what its importer says of the import.
pub(super) struct Content {
    pub(super) bytes: Vec<u8>,
    pub(super) notes: Vec<String>,
}

fn said(failure: &Failure) -> String {
    failure.to_string()
}

/// The stem of an entry's file, which names its list in a document.
fn stem_of(entry: &str) -> String {
    motion::stem(Path::new(&entry.replace('\\', "/")))
}

impl Edited {
    /// The edited file `file` names in `folder`, for an entry of `class`; a file of another
    /// class is refused naming the entry.
    pub(super) fn open(
        folder: &Path,
        file: &ModFile,
        class: Option<&'static str>,
        tools: &Tools<'_>,
    ) -> Result<Self, String> {
        let path = folder.join(file.document.replace('\\', "/"));
        let entry_is = format!(
            "{} in {}: the entry is {}",
            file.entry,
            file.archive,
            class.unwrap_or("a class the DTI table does not name")
        );
        let sidecar = |default: PathBuf| {
            file.sidecar
                .as_ref()
                .map_or(default, |named| folder.join(named.replace('\\', "/")))
        };
        if path.is_dir() {
            return Self::open_dir(&path, &entry_is, class, file.sidecar.is_some());
        }
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("programs.json"))
            && class == Some(ShaderPackage::CLASS)
            && file.sidecar.is_none()
        {
            let dir = path.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
            return Ok(Self::ShaderPackage(dir));
        }
        if has_extension(&path, "gltf") || has_extension(&path, "glb") {
            return Self::open_gltf(&path, &entry_is, class, tools, &sidecar);
        }
        if has_extension(&path, "fnt") {
            return Self::open_font(&path, &entry_is, class, &sidecar);
        }
        if file.sidecar.is_some() {
            return Err("a sidecar goes with a glTF or BMFont document".to_owned());
        }
        if has_extension(&path, "dds") {
            return if class == Some(Texture::CLASS) {
                Ok(Self::TextureDds(path))
            } else {
                Err(format!(
                    "{entry_is}: a DDS image builds an {}",
                    Texture::CLASS
                ))
            };
        }
        if has_extension(&path, "png") {
            return if class == Some(Texture::CLASS) {
                Ok(Self::Texture(path))
            } else {
                Err(format!(
                    "{entry_is}: a PNG image builds an {}",
                    Texture::CLASS
                ))
            };
        }
        if has_extension(&path, "wav")
            || has_extension(&path, "flac")
            || has_extension(&path, "ogg")
        {
            return Self::open_sound(&path, &entry_is, class);
        }
        let Some(form) = crate::text_form::form_of(&path) else {
            return Err(
                "an edited file is a `.json`, `.yaml` or `.yml` document, a `.gltf` or `.glb` \
                 document with its sidecar, a `.png` or `.dds` texture, a `.wav`/`.flac`/`.ogg` \
                 sound, a `.fnt` font with its sidecar, or an extracted `.spkg` directory"
                    .to_owned(),
            );
        };
        if class == Some(Gui::CLASS)
            && let Some(gui) = try_open_gui_document(&path, form)?
        {
            return Ok(gui);
        }
        let imported = crate::export::read_document(&path, None)?;
        if class != Some(imported.class) {
            return Err(format!("{entry_is}, the document {}", imported.class));
        }
        Ok(Self::Document(imported))
    }

    fn open_dir(
        path: &Path,
        entry_is: &str,
        class: Option<&'static str>,
        has_sidecar: bool,
    ) -> Result<Self, String> {
        if has_sidecar {
            return Err("a sidecar goes with a glTF or BMFont document".to_owned());
        }
        if path.join("programs.json").is_file() {
            return if class == Some(ShaderPackage::CLASS) {
                Ok(Self::ShaderPackage(path.to_path_buf()))
            } else {
                Err(format!(
                    "{entry_is}: an extracted shader package builds an {}",
                    ShaderPackage::CLASS
                ))
            };
        }
        if class == Some(Texture::CLASS) {
            return Ok(Self::Texture(path.to_path_buf()));
        }
        Err(format!(
            "{}: expected `programs.json` for an {}",
            path.display(),
            ShaderPackage::CLASS
        ))
    }

    fn open_sound(
        path: &Path,
        entry_is: &str,
        class: Option<&'static str>,
    ) -> Result<Self, String> {
        if has_extension(path, "ogg") {
            return if class == Some(OggVorbis::CLASS) {
                Ok(Self::Sound {
                    path: path.to_path_buf(),
                    is_stream: true,
                })
            } else {
                Err(format!(
                    "{entry_is}: an Ogg Vorbis file builds an {}",
                    OggVorbis::CLASS
                ))
            };
        }
        match class {
            Some(Wave::CLASS) => Ok(Self::Sound {
                path: path.to_path_buf(),
                is_stream: false,
            }),
            Some(OggVorbis::CLASS) => Ok(Self::Sound {
                path: path.to_path_buf(),
                is_stream: true,
            }),
            _ => Err(format!(
                "{entry_is}: a WAV or FLAC file builds an {} or {}",
                Wave::CLASS,
                OggVorbis::CLASS
            )),
        }
    }

    fn open_font(
        path: &Path,
        entry_is: &str,
        class: Option<&'static str>,
        sidecar: &dyn Fn(PathBuf) -> PathBuf,
    ) -> Result<Self, String> {
        if !matches!(class, Some(GuiFont::CLASS | BrowserFont::CLASS)) {
            return Err(format!(
                "{entry_is}: a BMFont descriptor builds an {} or {}",
                GuiFont::CLASS,
                BrowserFont::CLASS
            ));
        }
        let default_sidecar = default_font_sidecar(path);
        let sidecar_path = sidecar(default_sidecar);
        let descriptor = std::fs::read(path)
            .map_err(|error| format!("{}: not read: {error}", path.display()))?;
        let sidecar_bytes = std::fs::read(&sidecar_path)
            .map_err(|error| format!("{}: not read: {error}", sidecar_path.display()))?;
        let sidecar_class =
            font_export::sidecar_class(&sidecar_bytes).map_err(|error| error.to_string())?;
        let is_browser = class == Some(BrowserFont::CLASS);
        match (is_browser, sidecar_class.as_deref()) {
            (true, Some(name)) if name == BrowserFont::CLASS => {}
            (false, None) => {}
            (false, Some(name)) => {
                return Err(format!("{entry_is}, the font sidecar names {name}"));
            }
            (true, _) => {
                return Err(format!(
                    "{entry_is}, the font sidecar is for {}",
                    GuiFont::CLASS
                ));
            }
        }
        let folder = path.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
        Ok(Self::Font(FontFiles {
            folder,
            descriptor,
            sidecar: sidecar_bytes,
            is_browser,
        }))
    }

    fn open_gltf(
        path: &Path,
        entry_is: &str,
        class: Option<&'static str>,
        tools: &Tools<'_>,
        sidecar: &dyn Fn(PathBuf) -> PathBuf,
    ) -> Result<Self, String> {
        match class {
            Some(ModelFile::CLASS) => {
                let beside = path.with_file_name(format!("{}.ddon.json", motion::stem(path)));
                let effect = EffectFrom {
                    effect: tools.effect,
                    client: tools.client.as_ref(),
                    context: tools.context,
                };
                model::ImportFiles::read(path, &sidecar(beside), &effect)
                    .map(|files| Self::Model(Box::new(files)))
                    .map_err(|failure| said(&failure))
            }
            Some(MotionList::CLASS) => {
                ImportFiles::read(path, &sidecar(with_suffix(path, "ddon-motion.json")))
                    .map(Self::Motion)
                    .map_err(|failure| said(&failure))
            }
            Some(CameraList::CLASS) => {
                ImportFiles::read(path, &sidecar(with_suffix(path, "ddon-camera.json")))
                    .map(Self::Camera)
                    .map_err(|failure| said(&failure))
            }
            Some(Collision::CLASS | ObjCollision::CLASS) => {
                let kind = if class == Some(Collision::CLASS) {
                    collision_io::Kind::Mesh
                } else {
                    collision_io::Kind::Object
                };
                std::fs::read(path)
                    .map(|document| {
                        Self::Collision(CollisionFiles {
                            kind,
                            document,
                            folder: path.parent().unwrap_or_else(|| Path::new("")).to_path_buf(),
                        })
                    })
                    .map_err(|error| format!("{}: {error}", path.display()))
            }
            _ => Err(format!(
                "{entry_is}: a glTF document builds an {}, an {}, an {}, an {} or an {}",
                ModelFile::CLASS,
                MotionList::CLASS,
                CameraList::CLASS,
                Collision::CLASS,
                ObjCollision::CLASS
            )),
        }
    }

    /// The content the file gives `file`'s entry, whose content in the client is `base`; or
    /// each thing its importer refuses.
    pub(super) fn content(
        &self,
        file: &ModFile,
        base: &[u8],
        archive_pages: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Content, Vec<String>> {
        let one = |what: String| vec![what];
        match self {
            Self::Document(imported) => Ok(Content {
                bytes: imported.bytes.clone(),
                notes: Vec::new(),
            }),
            Self::Gui(doc) => gui_content(doc, base).map_err(one),
            Self::Model(files) => {
                let (bytes, notes) = files.import().map_err(|failure| one(said(&failure)))?;
                Ok(Content { bytes, notes })
            }
            Self::Collision(files) => {
                let buffer = |uri: &str| motion::buffer_under(&files.folder, uri);
                let imported = collision_io::import(&collision_io::ImportSource {
                    original: base,
                    kind: files.kind,
                    layout: Layout::Pc,
                    document: &files.document,
                    buffer: &buffer,
                })
                .map_err(|error| one(error.to_string()))?;
                Ok(Content {
                    bytes: imported.bytes,
                    notes: imported.notes,
                })
            }
            Self::Motion(files) => {
                let imported =
                    motion::import_files(files).map_err(|failure| one(said(&failure)))?;
                let tracks = imported.report.iter().map(|report| Track {
                    list: &report.list,
                    place: format!(
                        "{}_{:03} track {}",
                        report.list, report.motion, report.track
                    ),
                    outcome: &report.outcome,
                });
                list_content(&imported.lists, tracks, &stem_of(&file.entry))
            }
            Self::Camera(files) => {
                let imported =
                    camera::import_files(files).map_err(|failure| one(said(&failure)))?;
                let tracks = imported.report.iter().map(|report| Track {
                    list: &report.list,
                    place: format!("{}_{:03} {}", report.list, report.slot, report.part.name()),
                    outcome: &report.outcome,
                });
                list_content(&imported.lists, tracks, &stem_of(&file.entry))
            }
            Self::Texture(png) => texture_png_content(png, base).map_err(one),
            Self::TextureDds(dds_path) => texture_dds_content(dds_path, base).map_err(one),
            Self::Sound { path, is_stream } => sound_content(path, *is_stream, base).map_err(one),
            Self::Font(files) => {
                font_content(files, &stem_of(&file.entry), archive_pages).map_err(one)
            }
            Self::ShaderPackage(folder) => {
                let (bytes, count) =
                    crate::shader::pack_folder(base, folder, Layout::Pc).map_err(one)?;
                Ok(Content {
                    bytes,
                    notes: vec![format!("shader {count} programs")],
                })
            }
        }
    }

    /// Judges how far `built` lies from the edited file under `tolerances`.
    pub(super) fn judge_built(
        &self,
        file: &ModFile,
        built: &[u8],
        tolerances: &Tolerances,
        archive_pages: &BTreeMap<String, Vec<u8>>,
    ) -> Result<Judgment, String> {
        match self {
            Self::Document(_)
            | Self::Model(_)
            | Self::Collision(_)
            | Self::Motion(_)
            | Self::Camera(_)
            | Self::Texture(_) => {
                let measured = self.measure(file, built)?;
                Ok(judge(tolerances, &measured))
            }
            Self::Gui(doc) => judge_gui(doc, built),
            Self::TextureDds(dds_path) => judge_dds(dds_path, built),
            Self::Sound { path, is_stream } => judge_sound(path, *is_stream, built),
            Self::Font(files) => judge_font(files, &stem_of(&file.entry), archive_pages, built),
            Self::ShaderPackage(folder) => judge_shader(folder, built),
        }
    }

    /// How far `built`, the content of `file`'s entry in a built archive, lies from the file.
    pub(super) fn measure(&self, file: &ModFile, built: &[u8]) -> Result<Measured, String> {
        match self {
            Self::Document(imported) => Ok(Measured::Document {
                identical: imported.bytes == built,
            }),
            Self::Model(files) => files.distance(built).map(Measured::Model),
            Self::Collision(files) => {
                let buffer = |uri: &str| motion::buffer_under(&files.folder, uri);
                collision_io::distance(
                    &collision_io::ImportSource {
                        original: built,
                        kind: files.kind,
                        layout: Layout::Pc,
                        document: &files.document,
                        buffer: &buffer,
                    },
                    built,
                )
                .map(Measured::Collision)
                .map_err(|error| error.to_string())
            }
            Self::Motion(files) => {
                let buffer = |uri: &str| files.buffer(uri);
                let source = motion::ImportSource {
                    document: &files.document,
                    buffer: &buffer,
                    sidecar: &files.sidecar,
                };
                motion::distance(&source, &stem_of(&file.entry), built)
                    .map(Measured::Motion)
                    .map_err(|error| error.to_string())
            }
            Self::Camera(files) => {
                camera::distance(files, &stem_of(&file.entry), built).map(Measured::Camera)
            }
            Self::Texture(png) => {
                let texture =
                    Texture::read(built, Layout::Pc).map_err(|error| error.to_string())?;
                let layers = texture_array_count(&texture)?;
                let png_paths = resolve_texture_pngs(png, layers)?;
                let wanted: Vec<Vec<u8>> = png_paths
                    .iter()
                    .map(|path| {
                        std::fs::read(path)
                            .map_err(|error| format!("{}: not read: {error}", path.display()))
                    })
                    .collect::<Result<_, _>>()?;
                let refs: Vec<&[u8]> = wanted.iter().map(Vec::as_slice).collect();
                texture::distance_layers(&refs, &texture, Layout::Pc).map(
                    |distance: texture::Distance| {
                        Measured::Texture(ddon_export::modding::validate::TextureDistance {
                            texels: distance.texels,
                            differing: distance.differing,
                            largest: distance.largest,
                        })
                    },
                )
            }
            Self::Gui(_)
            | Self::TextureDds(_)
            | Self::Sound { .. }
            | Self::Font(_)
            | Self::ShaderPackage(_) => Err("use judge_built for this edited kind".to_owned()),
        }
    }
}

/// One track of an import's report: its list, its place in words and what became of it.
struct Track<'a> {
    list: &'a str,
    place: String,
    outcome: &'a Outcome,
}

/// The list named `name` of an import's `lists` as an entry's content: each of its tracks
/// encoded or laid out again as a note, or each edit that was not applied.
fn list_content<'a>(
    lists: &[motion::ImportedList],
    tracks: impl Iterator<Item = Track<'a>>,
    name: &str,
) -> Result<Content, Vec<String>> {
    let Some(list) = lists.iter().find(|list| list.name == name) else {
        let held: Vec<&str> = lists.iter().map(|list| list.name.as_str()).collect();
        return Err(vec![format!(
            "the document holds no list `{name}`: it holds {}",
            held.join(", ")
        )]);
    };
    let mut notes = Vec::new();
    let mut refused = Vec::new();
    for track in tracks.filter(|track| track.list == name) {
        let (word, detail) = track.outcome.label();
        match track.outcome {
            Outcome::Kept => {}
            Outcome::NotApplied(_) => refused.push(format!("{} {word}: {detail}", track.place)),
            Outcome::ReEncoded => notes.push(format!("{} {word}", track.place)),
            Outcome::Relaid(_) => notes.push(format!("{} {word}: {detail}", track.place)),
        }
    }
    if refused.is_empty() {
        Ok(Content {
            bytes: list.bytes.clone(),
            notes,
        })
    } else {
        Err(refused)
    }
}
