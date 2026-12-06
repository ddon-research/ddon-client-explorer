//! The client's materials, read from each archive in place: each material's technique and its
//! states as `rMaterial::load` and `loadEnd` set them, its function states to the functions
//! it names and its texture states to the crc of the texture its archive holds at the path it
//! names.

use crate::Failure;
use ddon_client::Layout;
use ddon_client::container::{Archive, Cipher, Entry};
use ddon_client::core::Resource;
use ddon_client::dti::extension_of;
use ddon_client::material::{
    EffectNames, Material, MaterialClass, Materials, StateKind, TextureData,
};
use ddon_client::shader::{Effect, TECHNIQUE};
use ddon_client::shader_package::key::{States, TextureUsage, texture_crc};
use ddon_client_fs::archive_paths;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A texture state's id bits, which its crc keeps.
const ID_BITS: u32 = 0xFFFF_F000;
/// A texture's magic.
const TEXTURE_MAGIC: &[u8; 4] = b"TEX\0";
/// The texture version whose image is linear: its state's crc takes the render-target usage.
const LINEAR_VERSION: u16 = 0xa09d;
/// The texture version whose image is in sRGB.
const SRGB_VERSION: u16 = 0x209d;
/// The offset of a texture header's format byte.
const FORMAT_AT: usize = 0xd;

/// What of a material's info the draw reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Info {
    /// The material tests alpha, with `func`.
    pub(super) alphatest: bool,
    pub(super) func: u8,
    /// The material may take half-Lambert lighting.
    pub(super) half: bool,
    /// The scene pass the material draws in.
    pub(super) draw_pass: u8,
}

/// A material's technique, its states' crcs by object index, and its info: the material as
/// the draw sees it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Set {
    pub(super) technique: usize,
    pub(super) crcs: Vec<u32>,
    pub(super) info: Info,
}

/// The first material file, by path, that gives a set, and how many materials give it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Origin {
    /// `<archive without .arc>/<entry>.mrl`, `/` separated.
    pub(super) path: String,
    pub(super) materials: usize,
}

/// The counts of the walk over the archives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Tally {
    pub(super) archives: usize,
    pub(super) unread_archives: usize,
    pub(super) files: usize,
    pub(super) unread_files: usize,
    pub(super) materials: usize,
    /// Materials whose class names no technique of the effect file.
    pub(super) unnamed: usize,
    pub(super) texture_states: usize,
    pub(super) texture_found: usize,
    pub(super) texture_missing: usize,
    /// Texture states whose value names no texture: the shader's default.
    pub(super) texture_default: usize,
    pub(super) texture_lookup: usize,
}

impl Tally {
    fn add(mut self, other: Self) -> Self {
        self.archives += other.archives;
        self.unread_archives += other.unread_archives;
        self.files += other.files;
        self.unread_files += other.unread_files;
        self.materials += other.materials;
        self.unnamed += other.unnamed;
        self.texture_states += other.texture_states;
        self.texture_found += other.texture_found;
        self.texture_missing += other.texture_missing;
        self.texture_default += other.texture_default;
        self.texture_lookup += other.texture_lookup;
        self
    }
}

/// The distinct sets of every material under `rom`, each with its origin.
#[derive(Debug, Default)]
pub(super) struct Collected {
    pub(super) sets: BTreeMap<Set, Origin>,
    pub(super) tally: Tally,
}

impl Collected {
    fn merge(mut self, other: Self) -> Self {
        self.tally = self.tally.add(other.tally);
        for (set, origin) in other.sets {
            add_origin(&mut self.sets, set, origin);
        }
        self
    }
}

fn add_origin(sets: &mut BTreeMap<Set, Origin>, set: Set, origin: Origin) {
    let held = sets.entry(set).or_insert_with(|| Origin {
        path: origin.path.clone(),
        materials: 0,
    });
    if origin.path < held.path {
        held.path = origin.path;
    }
    held.materials += origin.materials;
}

/// What a material's states are read against: the effect file and the techniques by name.
pub(super) struct Reader<'e> {
    effect: &'e Effect,
    names: EffectNames<'e>,
    techniques: BTreeMap<String, usize>,
    cipher: Cipher,
}

impl<'e> Reader<'e> {
    pub(super) fn new(effect: &'e Effect) -> Result<Self, Failure> {
        let techniques = (0..effect.objects.len())
            .filter(|&index| {
                effect
                    .object(index)
                    .is_some_and(|object| object.kind == TECHNIQUE)
            })
            .map(|index| (effect.name_of(index), index))
            .collect();
        Ok(Self {
            effect,
            names: EffectNames::new(effect),
            techniques,
            cipher: Cipher::pc().map_err(Failure::Container)?,
        })
    }

    /// Every archive under `rom`, read one at a time on each of the pool's threads.
    pub(super) fn collect(&self, rom: &Path) -> Result<Collected, Failure> {
        let paths = archive_paths(rom).map_err(Failure::Input)?;
        Ok(paths
            .par_iter()
            .map(|relative| self.archive(rom, relative))
            .reduce(Collected::default, Collected::merge))
    }

    fn archive(&self, rom: &Path, relative: &Path) -> Collected {
        let mut collected = Collected::default();
        collected.tally.archives = 1;
        let bytes = std::fs::read(rom.join(relative)).ok();
        let archive = bytes.and_then(|bytes| Archive::read(&bytes, &self.cipher).ok());
        let Some(Archive::Resources(archive)) = archive else {
            collected.tally.unread_archives = 1;
            return collected;
        };
        let folder = folder_name(relative);
        let mut files = Vec::new();
        for entry in &archive.entries {
            if extension_of(entry.info().type_id) != "mrl" {
                continue;
            }
            collected.tally.files += 1;
            let read = entry
                .inflate()
                .ok()
                .and_then(|inflated| Material::read(&inflated.data, Layout::Pc).ok());
            match read {
                Some(Material::V34(materials)) => {
                    files.push((inner_path(&entry.info().path_text()), materials));
                }
                _ => collected.tally.unread_files += 1,
            }
        }
        let wanted: BTreeSet<String> = files
            .iter()
            .flat_map(|(_, materials)| texture_paths(materials))
            .collect();
        let formats = formats(&archive.entries, &wanted);
        for (path, materials) in &files {
            let path = format!("{folder}/{path}.mrl");
            self.materials(materials, &formats, &path, &mut collected);
        }
        collected
    }

    /// Each material of a file added to `collected` as its set.
    fn materials(
        &self,
        materials: &Materials,
        formats: &HashMap<String, Format>,
        path: &str,
        collected: &mut Collected,
    ) {
        for (index, info) in materials.materials.iter().enumerate() {
            collected.tally.materials += 1;
            let technique = match self.names.class(info.dti) {
                MaterialClass::Named(class) => self.techniques.get(&class.technique).copied(),
                MaterialClass::Unnamed(_) => None,
            };
            let Some(technique) = technique else {
                collected.tally.unnamed += 1;
                continue;
            };
            let states = self.states(materials, index, formats, &mut collected.tally);
            let set = Set {
                technique,
                crcs: (0..self.effect.objects.len())
                    .map(|object| states.crc(object).unwrap_or(0))
                    .collect(),
                info: Info {
                    alphatest: info.alphatest,
                    func: info.alphatest_func,
                    half: info.half_lambert,
                    draw_pass: info.draw_pass,
                },
            };
            let origin = Origin {
                path: path.to_owned(),
                materials: 1,
            };
            add_origin(&mut collected.sets, set, origin);
        }
    }

    /// A material's states: each function state set to the function it names, each texture
    /// state to its id bits and its texture's crc.
    fn states(
        &self,
        materials: &Materials,
        index: usize,
        formats: &HashMap<String, Format>,
        tally: &mut Tally,
    ) -> States {
        let mut states = States::defaults(self.effect);
        for state in materials.states(index).unwrap_or_default() {
            match state.kind {
                StateKind::Function => {
                    // A slot or function the effect file does not have keeps its default.
                    let _ = states.set_function(self.effect, state.handle, state.value);
                }
                StateKind::Texture => {
                    tally.texture_states += 1;
                    let crc = texture_state_crc(materials, state.value, formats, tally);
                    let object = usize::try_from(state.handle & !ID_BITS).unwrap_or(usize::MAX);
                    let _ = states.set(object, (state.handle & ID_BITS) | crc);
                }
                _ => {}
            }
        }
        states
    }
}

/// The crc of the texture a texture state's `value` names (an index into the file's texture
/// table, from 1): its format's, with the render-target usage for a linear image; 0 for the
/// shader's default, a lookup table, or a texture the archive does not hold.
fn texture_state_crc(
    materials: &Materials,
    value: u32,
    formats: &HashMap<String, Format>,
    tally: &mut Tally,
) -> u32 {
    let texture = value
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .and_then(|index| materials.textures.get(index));
    let Some(texture) = texture else {
        tally.texture_default += 1;
        return 0;
    };
    let TextureData::Path { path, .. } = &texture.data else {
        tally.texture_lookup += 1;
        return 0;
    };
    let Some(format) = formats.get(&inner_path(&String::from_utf8_lossy(path.as_bytes()))) else {
        tally.texture_missing += 1;
        return 0;
    };
    tally.texture_found += 1;
    let usage = if format.linear {
        TextureUsage::RENDER_TARGET
    } else {
        TextureUsage::DEFAULT
    };
    texture_crc(format.format, usage)
}

/// A texture's format byte and whether its version is the linear one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Format {
    format: u8,
    linear: bool,
}

/// The texture paths a file's materials name.
fn texture_paths(materials: &Materials) -> impl Iterator<Item = String> {
    materials
        .textures
        .iter()
        .filter_map(|texture| match &texture.data {
            TextureData::Path { path, .. } => {
                Some(inner_path(&String::from_utf8_lossy(path.as_bytes())))
            }
            TextureData::Lut(_) => None,
        })
}

/// The format of each texture of an archive that `wanted` names, read from its header.
fn formats(entries: &[Entry], wanted: &BTreeSet<String>) -> HashMap<String, Format> {
    let mut formats = HashMap::new();
    for entry in entries {
        if extension_of(entry.info().type_id) != "tex" {
            continue;
        }
        let path = inner_path(&entry.info().path_text());
        if !wanted.contains(&path) {
            continue;
        }
        let Ok(inflated) = entry.inflate() else {
            continue;
        };
        if let Some(format) = header_format(&inflated.data) {
            formats.insert(path, format);
        }
    }
    formats
}

/// A texture header's format, where its magic and version are those of a PC texture.
fn header_format(bytes: &[u8]) -> Option<Format> {
    let head = bytes.get(..0x10)?;
    let version = u16::from_le_bytes([head[4], head[5]]);
    (head[..4] == *TEXTURE_MAGIC && (version == SRGB_VERSION || version == LINEAR_VERSION))
        .then_some(Format {
            format: head[FORMAT_AT],
            linear: version == LINEAR_VERSION,
        })
}

/// A path inside an archive as textures are found by: `/` separated and lowercase.
fn inner_path(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

/// An archive's path under `rom` without its extension, `/` separated.
fn folder_name(relative: &Path) -> String {
    PathBuf::from(relative)
        .with_extension("")
        .to_string_lossy()
        .replace('\\', "/")
}
