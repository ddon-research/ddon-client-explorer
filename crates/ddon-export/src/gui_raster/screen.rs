//! A screen found through a resolver, drawn: the library entry `gui render` and the window's
//! 2D tab both draw through, so the window shows what the command writes.

use super::{Raster, rasterise};
use crate::texture::{Pixels, image_of};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Reading, ResourceKey};
use ddon_client::gui::Gui;
use ddon_client::gui_scene::blend::BlendStates;
use ddon_client::gui_scene::{Report, Request, Skipped, scene};
use ddon_client::resolve::Resolver;
use ddon_client::shader::Shader;
use ddon_client::texture::Texture;
use image::RgbaImage;
use std::collections::BTreeMap;

/// A screen drawn, and its report: the scene's, with each texture that did not resolve or
/// decode among the skipped nodes.
#[derive(Clone, Debug)]
pub struct Rendered {
    /// The image.
    pub image: RgbaImage,
    /// What was drawn, skipped and not read.
    pub report: Report,
}

/// The screen `key` names, read through `resolver`, drawn in the state `request` names over
/// `background`, its blends from `shader`'s state objects (none read without it: every quad is
/// then skipped).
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
) -> Result<Rendered, String> {
    let bytes = resolver.lookup(key).bytes?;
    let gui = Gui::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let Gui::V21f13(screen) = gui else {
        return Err(format!("{key}: a version with no layout here"));
    };
    let blends = shader.map_or_default(BlendStates::of);
    let scene = scene(&screen, request, &blends);
    let (textures, problems) = textures(resolver, key);
    let Raster { image, untextured } = rasterise(&scene, &textures, background);
    let mut report = scene.report;
    report
        .skipped
        .extend(untextured.into_iter().map(|(node, id)| Skipped {
            why: problems.get(&id).map_or_else(
                || format!("texture {id} has no image"),
                |why| format!("texture {id}: {why}"),
            ),
            node,
        }));
    Ok(Rendered { image, report })
}

/// Each `TEXTURE` record's image, by id, through `resolver` as the screen's tree finds it; and
/// why each other did not resolve or decode.
pub fn textures(
    resolver: &Resolver<'_>,
    key: &ResourceKey,
) -> (BTreeMap<u32, RgbaImage>, BTreeMap<u32, String>) {
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let tree = resolver.tree(key, &reading);
    let mut images = BTreeMap::new();
    let mut problems = BTreeMap::new();
    for node in &tree.children {
        let Some(Edge::GuiTexture { id }) = node.edge else {
            continue;
        };
        match texture_image(resolver, &node.key) {
            Ok(image) => {
                images.insert(id, image);
            }
            Err(why) => {
                problems.insert(id, why);
            }
        }
    }
    (images, problems)
}

/// The first level and layer of the texture `key` names.
fn texture_image(resolver: &Resolver<'_>, key: &ResourceKey) -> Result<RgbaImage, String> {
    let bytes = resolver.lookup(key).bytes?;
    let texture = Texture::read(&bytes, Layout::Pc).map_err(|error| error.to_string())?;
    let image = image_of(&texture).map_err(|error| error.to_string())?;
    Pixels::of(image, Layout::Pc)
        .and_then(|pixels| pixels.images(0))
        .map_err(|error| error.to_string())?
        .into_iter()
        .next()
        .ok_or_else(|| "no image".to_owned())
}
