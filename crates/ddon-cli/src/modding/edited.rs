//! A mod's edited file: a JSON or YAML document of its entry's class, a glTF document of a
//! model, a motion list or a camera list with its sidecar, or a PNG image of a texture. Each
//! is read through the importer of its own command. The file gives its entry's content for
//! `mod build`, and for `mod check` how far the content a built archive holds lies from it.

use super::ModFile;
use crate::collision as collision_io;
use crate::document;
use crate::inputs::{has_extension, with_suffix};
use crate::model::{self, EffectFrom};
use crate::motion::{self, ImportFiles, Outcome};
use crate::texture::{self, Coverage, PictureFiles};
use crate::{Context, Failure, camera};
use ddon_client::Layout;
use ddon_client::camera_list::CameraList;
use ddon_client::collision::Collision;
use ddon_client::core::Resource;
use ddon_client::model::ModelFile;
use ddon_client::motion_list::MotionList;
use ddon_client::obj_collision::ObjCollision;
use ddon_client::texture::Texture;
use ddon_client_fs::{ClientDirs, ClientFolder};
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

/// An edited file, read.
pub(super) enum Edited {
    Document(document::Imported),
    Model(Box<model::ImportFiles>),
    Collision(CollisionFiles),
    Motion(ImportFiles<motion::Sidecar>),
    Camera(ImportFiles<camera::Sidecar>),
    /// A PNG image, by its path.
    Texture(PathBuf),
}

/// An entry's content from an edited file, and what its importer says of the import.
pub(super) struct Content {
    pub(super) bytes: Vec<u8>,
    pub(super) notes: Vec<String>,
}

/// How far a built entry lies from its edited file.
pub(super) use ddon_export::modding::validate::Measured;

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
        if has_extension(&path, "gltf") || has_extension(&path, "glb") {
            return Self::open_gltf(&path, &entry_is, class, tools, &sidecar);
        }
        if file.sidecar.is_some() {
            return Err("a sidecar goes with a glTF document".to_owned());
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
        if crate::text_form::form_of(&path).is_none() {
            return Err(
                "an edited file is a `.json`, `.yaml` or `.yml` document, a `.gltf` or `.glb` \
                 document with its sidecar, or a `.png` image"
                    .to_owned(),
            );
        }
        let imported = crate::export::read_document(&path, None)?;
        if class != Some(imported.class) {
            return Err(format!("{entry_is}, the document {}", imported.class));
        }
        Ok(Self::Document(imported))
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
    pub(super) fn content(&self, file: &ModFile, base: &[u8]) -> Result<Content, Vec<String>> {
        let one = |what: String| vec![what];
        match self {
            Self::Document(imported) => Ok(Content {
                bytes: imported.bytes.clone(),
                notes: Vec::new(),
            }),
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
                .map_err(|error| one(error.0))?;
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
            Self::Texture(png) => {
                let like =
                    Texture::read(base, Layout::Pc).map_err(|error| one(error.to_string()))?;
                let files = PictureFiles {
                    inputs: std::slice::from_ref(png),
                    from: texture::Target::Png,
                    layout: Layout::Pc,
                    coverage: Coverage::Colour,
                };
                let (imported, bytes) = texture::import_files(&files, &like).map_err(one)?;
                Ok(Content {
                    bytes,
                    notes: vec![format!("pixels {}", imported.fidelity)],
                })
            }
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
            }
            Self::Motion(files) => {
                let buffer = |uri: &str| files.buffer(uri);
                let source = motion::ImportSource {
                    document: &files.document,
                    buffer: &buffer,
                    sidecar: &files.sidecar,
                };
                motion::distance(&source, &stem_of(&file.entry), built).map(Measured::Motion)
            }
            Self::Camera(files) => {
                camera::distance(files, &stem_of(&file.entry), built).map(Measured::Camera)
            }
            Self::Texture(png) => {
                let wanted = std::fs::read(png).map_err(|error| format!("not read: {error}"))?;
                let texture =
                    Texture::read(built, Layout::Pc).map_err(|error| error.to_string())?;
                texture::distance(&wanted, &texture, Layout::Pc).map(
                    |distance: texture::Distance| {
                        Measured::Texture(ddon_export::modding::validate::TextureDistance {
                            texels: distance.texels,
                            differing: distance.differing,
                            largest: distance.largest,
                        })
                    },
                )
            }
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
