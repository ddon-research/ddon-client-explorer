//! A screen found through a resolver, drawn: the library entry `gui render` and the window's
//! 2D tab both draw through, so the window shows what the command writes.

use super::{Raster, rasterise};
use crate::texture::{Coverage, Pixels, image_of};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::gui::Gui;
use ddon_client::gui_font::GuiFont;
use ddon_client::gui_message::GuiMessage;
use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{Assets, FontFace, Report, Request, Skipped, TextureSource, scene};
use ddon_client::resolve::{LookupError, Node, Resolver};
use ddon_client::shader::Shader;
use ddon_client::texture::Texture;
use image::RgbaImage;
use std::collections::BTreeMap;

/// Why rendering a GUI screen to an RGBA image failed.
#[derive(Debug, thiserror::Error)]
pub enum GuiRasterError {
    /// Looking up the screen or texture resource failed.
    #[error("{0}")]
    Lookup(#[from] LookupError),
    /// Reading the screen or texture resource failed.
    #[error("{0}")]
    Schema(#[from] ddon_client::Error),
    /// The `rGUI` file uses a version without a layout.
    #[error("{key}: a version with no layout here")]
    UnsupportedGuiVersion {
        /// Resource key of the screen.
        key: ResourceKey,
    },
    /// Converting a texture to RGBA pixels failed.
    #[error("{0}")]
    Convert(#[from] crate::texture::ConvertError),
    /// Decoding a texture yielded no mip 0 image.
    #[error("no image")]
    EmptyImage,
}

/// A screen drawn, and its report: the scene's, with each texture that did not resolve or
/// decode among the skipped nodes.
#[derive(Clone, Debug)]
pub struct Rendered {
    /// The image.
    pub image: RgbaImage,
    /// What was drawn, skipped and not read.
    pub report: Report,
}

/// The images, fonts and message packages a screen's tree resolves: each `TEXTURE` record's
/// image, each `FONT` record's font with its pages' images, and each `MESSAGE` record's
/// package; and why each other did not resolve or read.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    /// The images, by the texture they are.
    pub images: BTreeMap<TextureSource, RgbaImage>,
    /// The fonts and message packages, by record id.
    pub assets: Assets,
    /// Why each texture, font or page that did not resolve or read did not; a font's under its
    /// page 0.
    pub problems: BTreeMap<TextureSource, String>,
    /// Why each `MESSAGE` record's package that did not resolve or read did not, by its id.
    pub message_problems: BTreeMap<u32, String>,
}

/// The screen `key` names, read through `resolver`, drawn in the state `request` names over
/// `background`, its blends from `shader`'s state objects (none read without it: every quad is
/// then skipped).
///
/// Over an opaque background the image is what the display shows: the target's colour with
/// each pixel's alpha 1, as a swap chain presents the colour and not the alpha the blends
/// leave (below 1 where a texture's alpha is, which a viewer shows as a lighter box). Over a
/// background with any transparency the target's alpha is kept, for compositing.
///
/// # Errors
///
/// Why the screen does not read: not found, not an rGUI of a version with a layout.
pub fn render(
    resolver: &Resolver<'_>,
    key: &ResourceKey,
    shader: Option<&Shader>,
    request: &Request,
    background: [u8; 4],
) -> Result<Rendered, GuiRasterError> {
    let bytes = resolver.lookup(key).bytes?;
    let gui = Gui::read(&bytes, Layout::Pc)?;
    let Gui::V21f13(screen) = gui else {
        return Err(GuiRasterError::UnsupportedGuiVersion { key: key.clone() });
    };
    let blends = shader.map(BlendStates::of).unwrap_or_default();
    let sources = textures(resolver, key);
    let scene = scene(&screen, request, &blends, &sources.assets);
    let Raster {
        mut image,
        untextured,
    } = rasterise(&scene, &sources.images, background);
    if background[3] == u8::MAX {
        for pixel in image.pixels_mut() {
            pixel.0[3] = u8::MAX;
        }
    }
    let mut report = scene.report;
    for (id, why) in &sources.message_problems {
        report.unread(format!("MESSAGE {id}: {why}"));
    }
    report
        .skipped
        .extend(untextured.into_iter().map(|(node, source)| Skipped {
            why: sources.problems.get(&source).map_or_else(
                || format!("{} has no image", name(source)),
                |why| format!("{}: {why}", name(source)),
            ),
            node,
        }));
    Ok(Rendered { image, report })
}

fn name(source: TextureSource) -> String {
    match source {
        TextureSource::Screen { id } => format!("texture {id}"),
        TextureSource::FontPage { font, page } => format!("font {font} page {page}"),
    }
}

/// The images and fonts of the screen `key` names, through `resolver` as the screen's tree
/// finds them.
pub fn textures(resolver: &Resolver<'_>, key: &ResourceKey) -> Sources {
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let tree = resolver.tree(key, &reading);
    let mut sources = Sources::default();
    for node in &tree.children {
        match node.edge {
            Some(Edge::GuiTexture { id }) => {
                let source = TextureSource::Screen { id };
                match texture_image(resolver, &node.key, Coverage::Colour) {
                    Ok(image) => {
                        sources.images.insert(source, image);
                    }
                    Err(why) => {
                        sources.problems.insert(source, why.to_string());
                    }
                }
            }
            Some(Edge::GuiFont { id }) => font(resolver, node, id, &mut sources),
            Some(Edge::GuiMessage { id }) => {
                let bytes = match resolver.lookup(&node.key).bytes {
                    Ok(bytes) => bytes,
                    Err(why) => {
                        sources.message_problems.insert(id, why.to_string());
                        continue;
                    }
                };
                match GuiMessage::read(&bytes, Layout::Pc) {
                    Ok(GuiMessage::V10302(package)) => {
                        sources.assets.messages.insert(id, package);
                    }
                    Ok(GuiMessage::Unknown { version, .. }) => {
                        sources
                            .message_problems
                            .insert(id, format!("a message package of version {version:#x}"));
                    }
                    Err(why) => {
                        sources.message_problems.insert(id, why.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    sources
}

/// The font `node` names as `FONT` record `id`, and its pages.
fn font(resolver: &Resolver<'_>, node: &Node, id: u32, sources: &mut Sources) {
    let first = TextureSource::FontPage { font: id, page: 0 };
    let bytes = match resolver.lookup(&node.key).bytes {
        Ok(bytes) => bytes,
        Err(why) => {
            sources.problems.insert(first, why.to_string());
            return;
        }
    };
    let font = match GuiFont::read(&bytes, Layout::Pc) {
        Ok(GuiFont::V10C06(font)) => font,
        Ok(GuiFont::Unknown { version, .. }) => {
            sources
                .problems
                .insert(first, format!("a font of version {version:#x}"));
            return;
        }
        Err(why) => {
            sources.problems.insert(first, why.to_string());
            return;
        }
    };
    let mut page_sizes = Vec::new();
    for child in &node.children {
        let Some(Edge::FontPage { index }) = child.edge else {
            continue;
        };
        let source = TextureSource::FontPage {
            font: id,
            page: index,
        };
        let image = texture_image(resolver, &child.key, Coverage::Colour);
        match image {
            Ok(image) => {
                let slot = usize::try_from(index).unwrap_or(usize::MAX);
                if page_sizes.len() <= slot {
                    page_sizes.resize(slot.saturating_add(1), [1, 1]);
                }
                if let Some(size) = page_sizes.get_mut(slot) {
                    *size = [image.width(), image.height()];
                }
                sources.images.insert(source, image);
            }
            Err(why) => {
                sources.problems.insert(source, why.to_string());
            }
        }
    }
    sources
        .assets
        .fonts
        .insert(id, FontFace { font, page_sizes });
}

/// The first level and layer of the texture `key` names, its coverage shown as `coverage`.
fn texture_image(
    resolver: &Resolver<'_>,
    key: &ResourceKey,
    coverage: Coverage,
) -> Result<RgbaImage, GuiRasterError> {
    let bytes = resolver.lookup(key).bytes?;
    let texture = Texture::read(&bytes, Layout::Pc)?;
    let image = image_of(&texture)?;
    Pixels::of(image, Layout::Pc)
        .and_then(|pixels| pixels.images_as(0, coverage))?
        .into_iter()
        .next()
        .ok_or(GuiRasterError::EmptyImage)
}
