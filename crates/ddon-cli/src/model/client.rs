//! A model of the client's archives exported as `model export --client` exports it: its
//! material file at its path, its textures and effect file through the client's archives, the
//! colour set of a montage, a character edit's colours, and its dependency tree marked with
//! what the export found.

use super::edit_colors::{self, EditRead, PartArg};
use super::lookup::{self, Client, Entry};
use super::{Colors, Container, Exported, PaletteVariants, Source, edit_textures};
use crate::Failure;
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::material::{Material, Materials};
use ddon_client::model::Model;
use ddon_client::montage::Montage;
use ddon_client::montage::color::ItemColor;
use ddon_client::shader::Effect;
use ddon_client_fs::{ClientArchives, Node, ReadRange, Resolver};
use std::path::Path;

/// The client's archives an export reads, and the effect file its layouts are in.
pub(crate) struct ClientFiles<'a> {
    pub(crate) client: &'a Client,
    pub(crate) read: &'a ReadRange<'a>,
    pub(crate) cipher: &'a Cipher,
    pub(crate) effect: &'a Effect,
    pub(crate) layout: Layout,
}

/// A character edit an export applies: the edit file's bytes, its name in refusals, and the
/// model it colours.
pub(crate) struct ClientEdit<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) shown: &'a str,
    pub(crate) part: PartArg,
}

/// One model of the client's archives to export.
pub(crate) struct ClientModel<'a> {
    pub(crate) model: &'a Model,
    /// The model's path in the archives, without the extension.
    pub(crate) path: &'a str,
    /// The archive that holds it, relative to `rom`: looked in first.
    pub(crate) archive: &'a Path,
    /// The montage whose colour sets apply, and the item's numbers that pick the set.
    pub(crate) montage: Option<&'a Montage>,
    pub(crate) item: ItemColor,
    pub(crate) edit: Option<ClientEdit<'a>>,
}

/// The routes a model of `files`' client is looked up through, its own archive first.
pub(crate) fn resolver<'a>(files: &ClientFiles<'a>, archive: Option<&'a Path>) -> Resolver<'a> {
    Resolver {
        native: Some(files.client.dirs.native.clone()),
        archives: Some(ClientArchives {
            index: &files.client.index,
            read: files.read,
            cipher: files.cipher,
            own: archive,
        }),
        ..Resolver::default()
    }
}

/// `part` as a glTF document named `name`, and its dependency tree marked with what the
/// export found.
pub(crate) fn export(
    files: &ClientFiles<'_>,
    part: &ClientModel<'_>,
    name: &str,
) -> Result<(Exported, Option<Node>), Failure> {
    let resolver = resolver(files, Some(part.archive));
    let entry = Entry {
        path: part.path.to_owned(),
        archive: Some(part.archive.to_path_buf()),
    };
    let materials: Option<Materials> = lookup::at_model_path(&resolver, &entry, Material::CLASS)
        .and_then(|found| found.bytes.ok())
        .and_then(|bytes| match Material::read(&bytes, files.layout) {
            Ok(Material::V34(materials)) => Some(materials),
            _ => None,
        });
    let texture = |path: &str| lookup::texture(&resolver, path);
    let source = Source {
        model: part.model,
        layout: files.layout,
        effect: files.effect,
        materials: materials.as_ref(),
        texture: &texture,
    };
    let colors = part.montage.map(|montage| Colors {
        montage,
        item: part.item,
    });
    let read_edit = part.edit.as_ref().map(|edit| {
        let read = EditRead {
            shown: edit.shown,
            palettes: &edit_colors::palette_archive(&files.client.dirs.rom),
            part: edit.part,
            variants: PaletteVariants::Off,
            layout: files.layout,
        };
        edit_colors::read_edit(edit.bytes, &read)
    });
    let (edit, edit_refused) = match read_edit {
        Some(Ok(edit)) => (Some(edit), None),
        Some(Err(why)) => (None, Some(why.to_string())),
        None => (None, None),
    };
    let texture_path = |id| edit_textures::path_of(Some(files.client), id);
    let edit_textures = edit.as_ref().and_then(|edit| edit.textures(&texture_path));
    let exported = match (&edit, &colors) {
        (Some(edit), colors) => {
            let edit = edit.edit(edit_textures.as_ref());
            super::export_edited(&source, colors.as_ref(), &edit, Container::Gltf, name)
        }
        (None, Some(colors)) => super::export_colored(&source, colors, Container::Gltf, name),
        (None, None) => super::export(&source, Container::Gltf, name),
    };
    let mut exported =
        exported.map_err(|error| Failure::Refused(format!("{name}: {}", error.0)))?;
    let mut tree = lookup::tree(
        &resolver,
        &entry,
        files.layout,
        files.effect,
        &exported.sidecar,
    );
    if let (Some(tree), Some(why)) = (&mut tree, edit_refused) {
        tree.not_applied
            .push(format!("the character edit's colours: {why}"));
    }
    exported.sidecar.dependencies.clone_from(&tree);
    Ok((exported, tree))
}
