//! The textures a material's states name, written as PNG images beside the glTF file.
//!
//! A model's material name finds its material in the material file
//! (`rMaterial::getMaterial`); each of the material's texture states names an effect-file
//! object (`tAlbedoMap`, `tNormalMap`…) and a texture of the file's table. A texture is read
//! from its path, converted to RGBA as `texture --to png` converts it (its first mip level and
//! layer), and written once however many materials name it.

use super::Source;
use super::error::ModelTextureError;
use super::sidecar::{MaterialMap, TextureMap, TextureOrigin};
use crate::gltf_builder::Builder;
use crate::texture::{GpuTexture, Pixels, encode_png, gpu_texture};
use bytes::Bytes;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::texture::Texture;
use gltf::json::{Image, Index};
use hashlink::LinkedHashMap;
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

/// Maximum encoded PNG bytes retained by [`TextureCache`] at once (128 MiB).
const MAX_CACHE_BYTES: usize = 128 * 1024 * 1024;

type CacheKey = ([u8; 32], Layout);
type CachedPng = Result<Bytes, ModelTextureError>;

struct CacheEntry {
    value: Bytes,
    bytes: usize,
}

struct CacheState {
    /// Least-recently-used key at the front, most-recently-used at the back.
    entries: LinkedHashMap<CacheKey, CacheEntry>,
    total_bytes: usize,
    max_bytes: usize,
}

impl Default for CacheState {
    fn default() -> Self {
        Self {
            entries: LinkedHashMap::new(),
            total_bytes: 0,
            max_bytes: MAX_CACHE_BYTES,
        }
    }
}

impl CacheState {
    fn get(&mut self, key: &CacheKey) -> Option<Bytes> {
        self.entries.to_back(key).map(|entry| entry.value.clone())
    }

    fn insert(&mut self, key: CacheKey, png: Bytes) -> Bytes {
        if let Some(existing) = self.entries.to_back(&key) {
            return existing.value.clone();
        }
        let bytes = png.len();
        if bytes > self.max_bytes {
            return png;
        }
        while self.total_bytes.saturating_add(bytes) > self.max_bytes {
            let Some((_, removed)) = self.entries.pop_front() else {
                break;
            };
            self.total_bytes = self.total_bytes.saturating_sub(removed.bytes);
        }
        self.total_bytes = self.total_bytes.saturating_add(bytes);
        self.entries.insert(
            key,
            CacheEntry {
                value: png.clone(),
                bytes,
            },
        );
        png
    }
}

fn into_shared_bytes(encoded: Vec<u8>) -> Bytes {
    Bytes::from(encoded.into_boxed_slice())
}

/// Thread-safe, byte-bounded LRU cache of decoded and PNG-encoded `.tex` images shared across
/// multiple model exports (such as a stage export).
#[derive(Clone, Default)]
pub struct TextureCache {
    state: Arc<Mutex<CacheState>>,
}

impl TextureCache {
    /// An empty shared texture cache with the default 128 MiB limit.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty shared texture cache retaining at most `max_bytes` of encoded PNG bytes.
    #[must_use]
    pub fn with_max_bytes(max_bytes: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(CacheState {
                entries: LinkedHashMap::new(),
                total_bytes: 0,
                max_bytes,
            })),
        }
    }

    fn get_or_encode_png(
        &self,
        bytes: &[u8],
        layout: Layout,
        encode: impl FnOnce() -> Result<Vec<u8>, ModelTextureError>,
    ) -> CachedPng {
        let key: CacheKey = (Sha256::digest(bytes).into(), layout);
        {
            let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(hit) = guard.get(&key) {
                return Ok(hit);
            }
        }
        let encoded = into_shared_bytes(encode()?);
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(guard.insert(key, encoded))
    }
}

/// How [`Images`] emits converted textures: PNG files for glTF export, or direct GPU
/// textures for in-memory rendering.
#[derive(Clone, Copy)]
pub(super) enum TextureMode {
    Png,
    Gpu { max_side: Option<u32> },
}

/// The PNG files or direct GPU textures written so far and the glTF images and textures made of
/// them.
pub(super) struct Images {
    /// The glTF file's name, which each image's name starts with.
    name: String,
    mode: TextureMode,
    /// Each texture path converted, with the file it was written to or why it was not, and
    /// where the lookup found it.
    converted: BTreeMap<String, Converted>,
    /// The PNG files, by name, shared with [`TextureCache`] until emitted.
    files: BTreeMap<String, Bytes>,
    /// Direct GPU textures (`GpuTexture::Compressed` or `GpuTexture::Rgba8`), by name.
    gpu_files: BTreeMap<String, GpuTexture>,
    /// The glTF texture made of each file.
    textures: BTreeMap<String, Index<gltf::json::Texture>>,
    /// Each image made from others, by what it was made of: its file.
    made: BTreeMap<String, String>,
    /// Optional cross-model PNG cache.
    cache: Option<TextureCache>,
}

impl Images {
    pub(super) fn new_cached(name: &str, cache: Option<TextureCache>) -> Self {
        Self::with_mode(name, TextureMode::Png, cache)
    }

    pub(super) fn new_gpu(name: &str, max_side: Option<u32>) -> Self {
        Self::with_mode(name, TextureMode::Gpu { max_side }, None)
    }

    fn with_mode(name: &str, mode: TextureMode, cache: Option<TextureCache>) -> Self {
        Self {
            name: name.to_owned(),
            mode,
            converted: BTreeMap::new(),
            files: BTreeMap::new(),
            gpu_files: BTreeMap::new(),
            textures: BTreeMap::new(),
            made: BTreeMap::new(),
            cache,
        }
    }

    /// The PNG `make` gives, made once for `key` (what it is made of) and written as
    /// [`Images::add`] writes it: its file name, or why there is none.
    pub(super) fn made(
        &mut self,
        key: &str,
        stem: &str,
        make: impl FnOnce() -> Result<Vec<u8>, ModelTextureError>,
    ) -> Result<String, ModelTextureError> {
        if let Some(file) = self.made.get(key) {
            return Ok(file.clone());
        }
        let file = self.add(stem, make()?);
        self.made.insert(key.to_owned(), file.clone());
        Ok(file)
    }

    /// The RGBA image `make` gives, stored as PNG in [`TextureMode::Png`] or directly as
    /// [`GpuTexture::Rgba8`] in [`TextureMode::Gpu`].
    pub(super) fn made_rgba(
        &mut self,
        key: &str,
        stem: &str,
        make: impl FnOnce() -> Result<image::RgbaImage, ModelTextureError>,
    ) -> Result<String, ModelTextureError> {
        if let Some(file) = self.made.get(key) {
            return Ok(file.clone());
        }
        let image = make()?;
        let file = match self.mode {
            TextureMode::Png => self.add(stem, encode_png(&image)?),
            TextureMode::Gpu { .. } => self.add_gpu(
                stem,
                GpuTexture::Rgba8 {
                    width: image.width(),
                    height: image.height(),
                    srgb: true,
                    pixels: image.into_raw(),
                },
            ),
        };
        self.made.insert(key.to_owned(), file.clone());
        Ok(file)
    }

    /// Decodes an already-added image `file` back to RGBA (for compositing pass-through maps
    /// over baked base colour maps).
    pub(super) fn rgba_of_file(
        &self,
        source: &Source<'_>,
        file: &str,
        fallback_path: Option<&str>,
    ) -> Result<image::RgbaImage, ModelTextureError> {
        if let Some(png) = self.files.get(file) {
            return image::load_from_memory(png)
                .map(image::DynamicImage::into_rgba8)
                .map_err(|error| ModelTextureError::ImageDecode {
                    file: file.to_owned(),
                    source: Arc::new(error),
                });
        }
        if let Some(GpuTexture::Rgba8 {
            width,
            height,
            pixels,
            ..
        }) = self.gpu_files.get(file)
        {
            return image::RgbaImage::from_raw(*width, *height, pixels.clone()).ok_or_else(|| {
                ModelTextureError::InvalidRgbaDimensions {
                    file: file.to_owned(),
                }
            });
        }
        if let Some(path) = fallback_path {
            return rgba(source, path);
        }
        Err(ModelTextureError::UnavailableImageBytes {
            file: file.to_owned(),
        })
    }

    /// The texture at `path`, converted once: its file name or why there is none, and where
    /// the lookup found it.
    fn convert(&mut self, source: &Source<'_>, path: &str) -> Converted {
        if let Some(converted) = self.converted.get(path) {
            return converted.clone();
        }
        let lookup = (source.texture)(path);
        let stem = path.rsplit(['\\', '/']).next().unwrap_or(path);
        let file = lookup
            .bytes
            .map_err(|error| ModelTextureError::Lookup(Arc::new(error)))
            .and_then(|bytes| match self.mode {
                TextureMode::Png => {
                    let png = if let Some(cache) = &self.cache {
                        cache.get_or_encode_png(&bytes, source.layout, || {
                            Ok(encode_png(&rgba_of(&bytes, source)?)?)
                        })?
                    } else {
                        into_shared_bytes(encode_png(&rgba_of(&bytes, source)?)?)
                    };
                    Ok(self.add_shared(stem, png))
                }
                TextureMode::Gpu { max_side } => {
                    let gpu = gpu_of(&bytes, source, max_side)?;
                    Ok(self.add_gpu(stem, gpu))
                }
            });
        let converted = Converted {
            file,
            origin: lookup.origin,
        };
        self.converted.insert(path.to_owned(), converted.clone());
        converted
    }

    fn next_name(&self, stem: &str) -> String {
        let mut file = format!("{}.{stem}.png", self.name);
        let mut serial = 1;
        while self.files.contains_key(&file) || self.gpu_files.contains_key(&file) {
            file = format!("{}.{stem}.{serial}.png", self.name);
            serial += 1;
        }
        file
    }

    /// The PNG `bytes` as a file named after the glTF file and `stem`, numbered where the name
    /// is taken: its file name.
    pub(super) fn add(&mut self, stem: &str, bytes: Vec<u8>) -> String {
        self.add_shared(stem, into_shared_bytes(bytes))
    }

    fn add_shared(&mut self, stem: &str, bytes: Bytes) -> String {
        let file = self.next_name(stem);
        self.files.insert(file.clone(), bytes);
        file
    }

    fn add_gpu(&mut self, stem: &str, gpu: GpuTexture) -> String {
        let file = self.next_name(stem);
        self.gpu_files.insert(file.clone(), gpu);
        file
    }

    /// The glTF texture of `file`, made once.
    pub(super) fn texture(
        &mut self,
        builder: &mut Builder,
        file: &str,
    ) -> Index<gltf::json::Texture> {
        if let Some(texture) = self.textures.get(file) {
            return *texture;
        }
        let image = builder.root.push(Image {
            buffer_view: None,
            mime_type: None,
            name: None,
            uri: Some(file.to_owned()),
            extensions: None,
            extras: None,
        });
        let texture = builder.root.push(gltf::json::Texture {
            name: None,
            sampler: None,
            source: image,
            extensions: None,
            extras: None,
        });
        self.textures.insert(file.to_owned(), texture);
        texture
    }

    /// The files `named` holds, by name: one that neither the document nor the sidecar names
    /// any more, as a material's texture another replaced in every material that held it, is
    /// not written.
    pub(super) fn into_files(self, named: &BTreeSet<String>) -> Vec<(String, Vec<u8>)> {
        self.files
            .into_iter()
            .filter(|(file, _)| named.contains(file))
            .map(|(file, bytes)| (file, Vec::from(bytes)))
            .collect()
    }

    /// The files `named` holds, by name, keeping shared byte buffers without copying.
    pub(super) fn into_shared_files(self, named: &BTreeSet<String>) -> Vec<(String, Bytes)> {
        self.files
            .into_iter()
            .filter(|(file, _)| named.contains(file))
            .collect()
    }

    /// The direct GPU textures and fallback PNG files `named` holds.
    pub(super) fn into_viewer(self, named: &BTreeSet<String>) -> ViewerImages {
        let textures = self
            .gpu_files
            .into_iter()
            .filter(|(file, _)| named.contains(file))
            .collect();
        let files = self
            .files
            .into_iter()
            .filter(|(file, _)| named.contains(file))
            .map(|(file, bytes)| (file, Vec::from(bytes)))
            .collect();
        ViewerImages { textures, files }
    }
}

pub(super) struct ViewerImages {
    pub(super) textures: BTreeMap<String, GpuTexture>,
    pub(super) files: Vec<(String, Vec<u8>)>,
}

fn gpu_of(
    bytes: &[u8],
    source: &Source<'_>,
    max_side: Option<u32>,
) -> Result<GpuTexture, ModelTextureError> {
    let texture = Texture::read(bytes, source.layout).map_err(Arc::new)?;
    Ok(gpu_texture(&texture, source.layout, max_side)?)
}

/// A texture converted: the PNG file it was written to or why it was not, and where the lookup
/// found it.
#[derive(Clone)]
struct Converted {
    file: Result<String, ModelTextureError>,
    origin: Option<TextureOrigin>,
}

/// The texture at `path` as RGBA: its first mip level's first layer.
pub(super) fn rgba(source: &Source<'_>, path: &str) -> Result<image::RgbaImage, ModelTextureError> {
    let bytes = (source.texture)(path).bytes.map_err(Arc::new)?;
    rgba_of(&bytes, source)
}

/// The `.tex` file `bytes` as RGBA: its first mip level's first layer.
fn rgba_of(bytes: &[u8], source: &Source<'_>) -> Result<image::RgbaImage, ModelTextureError> {
    let texture = Texture::read(bytes, source.layout).map_err(Arc::new)?;
    let image = match &texture {
        Texture::V209d(image) | Texture::Va09d(image) => image,
        Texture::Unknown { version, .. } => {
            return Err(ModelTextureError::UnsupportedTextureVersion(*version));
        }
    };
    let pixels = Pixels::of(image, source.layout)?;
    let images = pixels.images(0)?;
    images
        .into_iter()
        .next()
        .ok_or(ModelTextureError::EmptyTexture)
}

/// What the material file gives for the model's material `name`, its textures converted.
pub(super) fn material(source: &Source<'_>, name: &[u8], images: &mut Images) -> MaterialMap {
    let mut map = MaterialMap {
        name: String::from_utf8_lossy(name).into_owned(),
        material: None,
        dti: None,
        textures: Vec::new(),
        alpha_warning: None,
        not_applied: Vec::new(),
        color_warnings: Vec::new(),
    };
    let Some(materials) = source.materials else {
        return map;
    };
    let Some(index) = materials.find(name) else {
        return map;
    };
    map.material = Some(index);
    map.dti = materials.materials.get(index).map(|material| material.dti);
    let states = match materials.states(index) {
        Ok(states) => states,
        Err(error) => {
            map.textures.push(TextureMap {
                slot: String::new(),
                path: String::new(),
                file: None,
                missing: Some(error.to_string()),
                origin: None,
            });
            return map;
        }
    };
    for state in states {
        let Some(texture) = state.texture() else {
            continue;
        };
        let slot = source
            .effect
            .objects
            .get(state.object())
            .and_then(Option::as_ref)
            .and_then(|object| object.name.as_ref())
            .map_or_else(
                || format!("object {}", state.object()),
                |name| String::from_utf8_lossy(name.as_bytes()).into_owned(),
            );
        let Some(path) = materials.texture_path(texture) else {
            map.textures.push(TextureMap {
                slot,
                path: String::new(),
                file: None,
                missing: Some(format!(
                    "texture {} is a lookup table or past the table",
                    texture + 1
                )),
                origin: None,
            });
            continue;
        };
        let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
        map.textures
            .push(texture_map(slot, &path, images.convert(source, &path)));
    }
    map
}

/// The texture at `path` in `slot`, as `converted` gives it.
fn texture_map(slot: String, path: &str, converted: Converted) -> TextureMap {
    let (file, missing) = match converted.file {
        Ok(file) => (Some(file), None),
        Err(why) => (None, Some(why.to_string())),
    };
    TextureMap {
        slot,
        path: path.to_owned(),
        file,
        missing,
        origin: converted.origin,
    }
}

/// `map`'s texture of `slot` replaced by the texture at `path`, converted as [`material`]
/// converts one; added where the map holds none for the slot.
pub(super) fn replace(
    map: &mut MaterialMap,
    slot: &str,
    path: &str,
    source: &Source<'_>,
    images: &mut Images,
) {
    let texture = texture_map(slot.to_owned(), path, images.convert(source, path));
    match map.textures.iter_mut().find(|held| held.slot == slot) {
        Some(held) => *held = texture,
        None => map.textures.push(texture),
    }
}
