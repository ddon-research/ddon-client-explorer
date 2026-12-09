//! What the 2D tab shows of a record: a texture's mip levels and array layers (a cube map's
//! faces), a GUI font's pages with the boxes of their glyphs, or a screen drawn at a frame of
//! its `DEFAULT` sequence (`crate::screen2d`, through the library entry `gui render` draws
//! with), each decoded to RGBA through the library; and how it is viewed: the level, the layer or page, zoom and pan, the
//! filtering and the channels shown.

use crate::content::{Records, Selected};
use ddon_client::Layout;
use ddon_client::browser_font::BrowserFont;
use ddon_client::core::Resource;
use ddon_client::dti;
use ddon_client::gui_font::GuiFont;
use ddon_client::texture::Texture;
use ddon_export::font;
use ddon_export::font::browser::{self as browser_font, BrowserFile};
use ddon_export::texture::{Pixels, decode_png};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The classes the 2D tab shows.
pub const CLASSES: [&str; 4] = ["rTexture", "rGUIFont", "rBrowserFont", "rGUI"];

/// Whether the 2D tab shows records of `class`.
pub fn shows(class: &str) -> bool {
    CLASSES.contains(&class)
}

/// An image as RGBA, four bytes a pixel, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    /// The width in pixels.
    pub width: u32,
    /// The height in pixels.
    pub height: u32,
    /// The pixels.
    pub pixels: Vec<u8>,
}

/// The library's RGBA image as [`Rgba`].
macro_rules! rgba {
    ($image:expr) => {{
        let image = $image;
        Rgba {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        }
    }};
}

/// A glyph's box on its page, in texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphBox {
    /// The character's code point.
    pub code: u32,
    /// The left edge.
    pub x: u32,
    /// The top edge.
    pub y: u32,
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

/// One page of a font: its texture's name, its image and its glyphs' boxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The page's texture, as the font names it.
    pub name: String,
    /// Its mip 0.
    pub image: Rgba,
    /// The glyphs on it.
    pub glyphs: Vec<GlyphBox>,
}

/// Decodes a texture's mip level: one image per array layer.
pub type DecodeLevel = Arc<dyn Fn(u32) -> Result<Vec<Rgba>, String> + Send + Sync>;

/// A texture's shape and its decoder.
#[derive(Clone)]
pub struct Layered {
    /// The format's name.
    pub format: String,
    /// Mip 0's width and height.
    pub size: (u32, u32),
    /// The mip levels.
    pub levels: u32,
    /// The array layers: a cube map's six faces, or the array's layers.
    pub layers: u32,
    /// Whether the layers are a cube map's faces.
    pub cube: bool,
    /// The decoder of one level.
    pub decode: DecodeLevel,
}

/// Renders a GUI screen for a chosen `(sequence, frame, hidden_nodes, language)`.
pub type RenderScreen =
    Arc<dyn Fn(&str, u32, &[String], Option<&str>) -> Result<Rgba, String> + Send + Sync>;

/// Metadata and interactive renderer for an `rGUI` screen.
#[derive(Clone)]
pub struct ScreenView {
    /// Default sequence frame shape and decoder.
    pub layered: Layered,
    /// Available sequences `(name, max_frame_count)` in file order.
    pub sequences: Vec<(String, u32)>,
    /// Instance/node names toggleable through `Request.hidden`.
    pub nodes: Vec<String>,
    /// On-demand renderer taking `(sequence, frame, hidden_nodes, language)`.
    pub render: RenderScreen,
}

/// What the 2D tab shows of a record.
#[derive(Clone)]
pub enum Picture {
    /// A texture, decoded a level at a time.
    Texture(Layered),
    /// A font's pages.
    Font(Vec<Page>),
    /// A screen, drawn a frame at a time with selectable sequences and node visibility.
    Screen(ScreenView),
}

impl Picture {
    /// The levels the level picker offers.
    pub fn levels(&self) -> u32 {
        match self {
            Self::Texture(layered) => layered.levels,
            Self::Screen(screen) => screen.layered.levels,
            Self::Font(_) => 1,
        }
    }

    /// The name of layer or page `at`: a cube map's face, an array's layer, a font's page.
    pub fn layer_name(&self, at: usize) -> String {
        match self {
            Self::Texture(layered) if layered.cube => FACES
                .get(at)
                .map_or_else(|| format!("face {at}"), |face| (*face).to_owned()),
            Self::Texture(_) => format!("layer {at}"),
            Self::Screen(_) => format!("frame {at}"),
            Self::Font(pages) => pages.get(at).map_or_else(
                || format!("page {at}"),
                |page| format!("page {at}: {}", page.name),
            ),
        }
    }

    /// The images of level `level`, one a layer or page.
    ///
    /// # Errors
    ///
    /// Why the level does not decode.
    pub fn images(&self, level: u32) -> Result<Vec<Rgba>, String> {
        match self {
            Self::Texture(layered) => (layered.decode)(level),
            Self::Screen(screen) => (screen.layered.decode)(level),
            Self::Font(pages) => Ok(pages.iter().map(|page| page.image.clone()).collect()),
        }
    }

    /// The glyph boxes of page `at`; none for a texture.
    pub fn glyphs(&self, at: usize) -> &[GlyphBox] {
        match self {
            Self::Texture(_) | Self::Screen(_) => &[],
            Self::Font(pages) => pages.get(at).map_or(&[], |page| page.glyphs.as_slice()),
        }
    }

    /// One line on what it is: a texture's format, size, levels and layers; a font's pages.
    pub fn summary(&self) -> String {
        match self {
            Self::Texture(layered) => format!(
                "{} {}×{}, {} levels, {} {}",
                layered.format,
                layered.size.0,
                layered.size.1,
                layered.levels,
                layered.layers,
                if layered.cube { "faces" } else { "layers" }
            ),
            Self::Screen(screen) => format!(
                "{} {}×{}, frames 0 to {}",
                screen.layered.format,
                screen.layered.size.0,
                screen.layered.size.1,
                screen.layered.levels.saturating_sub(1)
            ),
            Self::Font(pages) => format!(
                "{} pages, {} glyphs",
                pages.len(),
                pages.iter().map(|page| page.glyphs.len()).sum::<usize>()
            ),
        }
    }
}

/// A cube map's faces in layer order.
const FACES: [&str; 6] = ["+X", "-X", "+Y", "-Y", "+Z", "-Z"];

/// The picture of `selected`: `None` for a class the tab does not show.
///
/// # Errors
///
/// The library's refusal: a version kept as bytes, a format it does not decode, a font page
/// the client does not hold.
pub fn of(selected: &Selected, records: &Records) -> Option<Result<Picture, String>> {
    let bytes = match &selected.bytes {
        Ok(bytes) => bytes,
        Err(why) => return shows(selected.entry.class).then(|| Err(why.clone())),
    };
    match selected.entry.class {
        "rTexture" => Some(texture(bytes)),
        "rGUIFont" => Some(gui_font(bytes, records, &selected.archive)),
        "rBrowserFont" => {
            let stem = selected
                .entry
                .path
                .rsplit('\\')
                .next()
                .unwrap_or(&selected.entry.path);
            Some(decode_browser_font(bytes, stem))
        }
        "rGUI" => Some(crate::screen2d::screen(selected, bytes, records)),
        _ => None,
    }
}

/// A texture's picture, its levels decoded when asked for.
fn texture(bytes: &[u8]) -> Result<Picture, String> {
    let texture = Texture::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let image = texture.image().ok_or_else(|| kept(&texture))?;
    let pixels = Pixels::of(image, Layout::Pc).map_err(|error| error.to_string())?;
    let header = image.header;
    let pixels = Arc::new(pixels);
    Ok(Picture::Texture(Layered {
        format: pixels.format.name.to_owned(),
        size: (u32::from(header.width), u32::from(header.height)),
        levels: u32::from(header.level_count),
        layers: u32::from(header.array_count),
        cube: header.is_cube(),
        decode: Arc::new(move |level| {
            pixels
                .images(level)
                .map(|images| images.into_iter().map(|image| rgba!(image)).collect())
                .map_err(|error| error.to_string())
        }),
    }))
}

/// The first image of a texture's largest level, as RGBA.
///
/// # Errors
///
/// The texture does not read or decode, or its level holds no image.
pub fn texture_rgba(bytes: &[u8]) -> Result<Rgba, String> {
    texture(bytes)?
        .images(0)?
        .into_iter()
        .next()
        .ok_or_else(|| "the texture's largest level holds no image".to_owned())
}

/// Why a version kept as bytes shows no image.
fn kept(texture: &Texture) -> String {
    match texture {
        Texture::Unknown { version, .. } => {
            format!("version {version:#x} has no layout here and is kept as bytes")
        }
        Texture::V209d(_) | Texture::Va09d(_) => String::new(),
    }
}

/// A GUI font's pages, each page's texture found in the font's own archive first.
fn gui_font(bytes: &[u8], records: &Records, archive: &str) -> Result<Picture, String> {
    let gui_font = GuiFont::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let paths = match &gui_font {
        GuiFont::V10C06(found) => found.page_paths(),
        GuiFont::Unknown { version, .. } => {
            return Err(format!(
                "version {version:#x} has no layout here and is kept as bytes"
            ));
        }
    };
    if paths.is_empty() {
        return Err(
            "the font names no texture page: a dynamic font lays its characters out at run time"
                .to_owned(),
        );
    }
    let texture_id = dti::type_id_of_class("rTexture").ok_or("no class rTexture")?;
    let textures = paths
        .iter()
        .map(|path| {
            let path = String::from_utf8_lossy(path.as_bytes()).into_owned();
            let stem = path
                .rsplit_once('.')
                .map_or(path.as_str(), |(stem, _)| stem);
            let holder = records
                .index
                .resolve(stem, texture_id, Some(archive))
                .ok_or_else(|| format!("the page {path} is not in the client"))?;
            let bytes = records.read(holder)?;
            Texture::read(&bytes, Layout::Pc).map_err(|error| format!("{path}: {error}"))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let pages = font::pages(&gui_font, &textures, Layout::Pc).map_err(|error| error.to_string())?;
    Ok(Picture::Font(
        pages
            .into_iter()
            .map(|page| Page {
                name: page.texture,
                glyphs: page
                    .glyphs
                    .iter()
                    .map(|glyph| GlyphBox {
                        code: glyph.code,
                        x: u32::from(glyph.x),
                        y: u32::from(glyph.y),
                        width: u32::from(glyph.width),
                        height: u32::from(glyph.height),
                    })
                    .collect(),
                image: rgba!(page.image),
            })
            .collect(),
    ))
}

/// A browser font (`rBrowserFont`, `.bft`) decoded through `ddon_export::font::browser` into
/// RGBA coverage pages with their Shift-JIS-mapped Unicode [`GlyphBox`]es.
///
/// # Errors
///
/// Returns an explanation if the file fails to parse or decode.
pub fn decode_browser_font(bytes: &[u8], stem: &str) -> Result<Picture, String> {
    let parsed = BrowserFont::read(bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let index = browser_font::file_index(stem).unwrap_or(0);
    let file = BrowserFile {
        index,
        name: stem,
        font: &parsed,
    };
    let exported = browser_font::export(&[file], stem).map_err(|error| error.to_string())?;
    let mut glyphs_by_page: BTreeMap<usize, Vec<GlyphBox>> = BTreeMap::new();
    let text = String::from_utf8_lossy(&exported.text);
    for line in text.lines() {
        if let Some((page, glyph)) = parse_bmfont_char_line(line) {
            glyphs_by_page.entry(page).or_default().push(glyph);
        }
    }
    let mut pages = Vec::with_capacity(exported.pages.len());
    for (page_idx, png_page) in exported.pages.iter().enumerate() {
        let decoded = decode_png(&png_page.png).map_err(|error| error.to_string())?;
        pages.push(Page {
            name: png_page.file.clone(),
            image: rgba!(decoded),
            glyphs: glyphs_by_page.remove(&page_idx).unwrap_or_default(),
        });
    }
    Ok(Picture::Font(pages))
}

fn parse_bmfont_char_line(line: &str) -> Option<(usize, GlyphBox)> {
    let rest = line.strip_prefix("char ")?;
    let mut code = None;
    let mut x = None;
    let mut y = None;
    let mut width = None;
    let mut height = None;
    let mut page = None;
    for token in rest.split_whitespace() {
        let Some((key, val)) = token.split_once('=') else {
            continue;
        };
        match key {
            "id" => code = val.parse::<u32>().ok(),
            "x" => x = val.parse::<u32>().ok(),
            "y" => y = val.parse::<u32>().ok(),
            "width" => width = val.parse::<u32>().ok(),
            "height" => height = val.parse::<u32>().ok(),
            "page" => page = val.parse::<usize>().ok(),
            _ => {}
        }
    }
    Some((
        page?,
        GlyphBox {
            code: code?,
            x: x?,
            y: y?,
            width: width?,
            height: height?,
        },
    ))
}

/// Composites `sample` text from `pages`'s glyph bitmaps into an RGBA strip for live font
/// preview; returns `None` when `sample` contains no glyph present in `pages`.
#[must_use]
pub fn render_sample_text(pages: &[Page], sample: &str) -> Option<Rgba> {
    let mut lookup: BTreeMap<u32, (usize, GlyphBox)> = BTreeMap::new();
    for (p_idx, page) in pages.iter().enumerate() {
        for &glyph in &page.glyphs {
            lookup.entry(glyph.code).or_insert((p_idx, glyph));
        }
    }
    let mut drawn = Vec::new();
    let mut total_w = 0u32;
    let mut max_h = 0u32;
    for ch in sample.chars() {
        if ch == ' ' {
            drawn.push(None);
            total_w = total_w.saturating_add(10);
            continue;
        }
        if let Some(&(p_idx, glyph)) = lookup.get(&u32::from(ch)) {
            drawn.push(Some((p_idx, glyph)));
            total_w = total_w.saturating_add(glyph.width.saturating_add(2));
            max_h = max_h.max(glyph.height);
        }
    }
    if total_w == 0 || max_h == 0 {
        return None;
    }
    let width = total_w.min(2048);
    let height = max_h.min(256);
    let mut pixels = vec![0u8; usize::try_from(width * height * 4).ok()?];
    let mut cursor_x = 0u32;
    for item in drawn {
        let Some((p_idx, glyph)) = item else {
            cursor_x = cursor_x.saturating_add(10);
            continue;
        };
        let Some(page) = pages.get(p_idx) else {
            continue;
        };
        let y_off = height.saturating_sub(glyph.height) / 2;
        for gy in 0..glyph.height {
            let src_y = glyph.y.saturating_add(gy);
            let dst_y = y_off.saturating_add(gy);
            if src_y >= page.image.height || dst_y >= height {
                continue;
            }
            for gx in 0..glyph.width {
                let src_x = glyph.x.saturating_add(gx);
                let dst_x = cursor_x.saturating_add(gx);
                if src_x >= page.image.width || dst_x >= width {
                    continue;
                }
                let src_at = usize::try_from((src_y * page.image.width + src_x) * 4).ok()?;
                let dst_at = usize::try_from((dst_y * width + dst_x) * 4).ok()?;
                if let (Some(src_px), Some(dst_px)) = (
                    page.image.pixels.get(src_at..src_at + 4),
                    pixels.get_mut(dst_at..dst_at + 4),
                ) {
                    dst_px.copy_from_slice(src_px);
                }
            }
        }
        cursor_x = cursor_x.saturating_add(glyph.width.saturating_add(2));
    }
    Some(Rgba {
        width,
        height,
        pixels,
    })
}

/// How the image is filtered when it is scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filtering {
    /// Each texel a block: the texels as stored.
    #[default]
    Nearest,
    /// Blended between texels.
    Linear,
}

/// The channels shown: a colour channel turned off shows as zero, alpha turned off as opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one toggle a channel, as the tab shows them"
)]
pub struct Channels {
    /// Red.
    pub red: bool,
    /// Green.
    pub green: bool,
    /// Blue.
    pub blue: bool,
    /// Alpha.
    pub alpha: bool,
}

impl Default for Channels {
    fn default() -> Self {
        Self {
            red: true,
            green: true,
            blue: true,
            alpha: true,
        }
    }
}

impl Channels {
    /// `image` with the channels turned off taken out.
    pub fn apply(self, image: &Rgba) -> Rgba {
        let mut pixels = image.pixels.clone();
        if self != Self::default() {
            let keep = [self.red, self.green, self.blue];
            for pixel in pixels.as_chunks_mut::<4>().0 {
                for (channel, kept) in pixel.iter_mut().zip(keep) {
                    if !kept {
                        *channel = 0;
                    }
                }
                if !self.alpha
                    && let Some(alpha) = pixel.get_mut(3)
                {
                    *alpha = u8::MAX;
                }
            }
        }
        Rgba {
            width: image.width,
            height: image.height,
            pixels,
        }
    }
}

/// How the picture is viewed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The mip level shown.
    pub level: u32,
    /// The layer, face or page shown.
    pub layer: usize,
    /// Screen pixels a texel.
    pub zoom: f32,
    /// The image's offset from the view's centre, in screen pixels.
    pub pan: [f32; 2],
    /// The filtering.
    pub filtering: Filtering,
    /// The channels shown.
    pub channels: Channels,
    /// Whether a font's glyph boxes are drawn over its page.
    pub glyph_boxes: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            level: 0,
            layer: 0,
            zoom: 1.0,
            pan: [0.0; 2],
            filtering: Filtering::Nearest,
            channels: Channels::default(),
            glyph_boxes: true,
        }
    }
}

/// `value` texels as a float: a texture's sizes and a glyph's box fit 16 bits.
pub fn texels(value: u32) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

/// A level's images decoded, one a layer or page, or why they do not decode.
pub type Decoded = Result<Arc<Vec<Rgba>>, String>;

/// The zoom's bounds.
pub const ZOOM: (f32, f32) = (1.0 / 16.0, 64.0);

impl View {
    /// Zooms by `factor` about the view's centre, within [`ZOOM`].
    pub fn zoom_by(&mut self, factor: f32) {
        let zoom = (self.zoom * factor).clamp(ZOOM.0, ZOOM.1);
        let scale = zoom / self.zoom;
        self.pan = [self.pan[0] * scale, self.pan[1] * scale];
        self.zoom = zoom;
    }

    /// The zoom that fits `size` texels into `space` screen pixels, never above 1:1 beyond
    /// what fits, and the pan back to the centre.
    pub fn fit(&mut self, size: (u32, u32), space: [f32; 2]) {
        let (width, height) = (texels(size.0.max(1)), texels(size.1.max(1)));
        self.zoom = (space[0] / width)
            .min(space[1] / height)
            .clamp(ZOOM.0, ZOOM.1);
        self.pan = [0.0; 2];
    }
}
