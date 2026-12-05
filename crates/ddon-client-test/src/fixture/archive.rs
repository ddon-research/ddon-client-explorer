//! The files of a fake client's archive: a texture, a material file naming textures, and a
//! resource archive of entries, for the rows that look a model's files up in the archives.

use crate::fixture::model::MATERIAL;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client::core::Resource;
use ddon_client::material::{
    Material, MaterialInfo, Materials, State, StateBlock, StateKind, TextureData, TextureInfo,
    name_hash,
};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};

/// A 4×4 BC1 texture of one colour.
pub fn texture() -> Vec<u8> {
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: 1,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let image = Image {
        header,
        sh_factor: None,
        subresources: vec![vec![0x00, 0xf8, 0x00, 0xf8, 0, 0, 0, 0]],
    };
    Texture::V209d(image)
        .write(Layout::Pc)
        .expect("the texture writes")
}

/// A material file whose one material, named [`MATERIAL`], samples the first of `textures`
/// (each a class and a path) as its `tAlbedoMap`.
pub fn material_file(textures: &[(u32, &str)]) -> Vec<u8> {
    let materials = Materials {
        shader_version: 0,
        textures: textures
            .iter()
            .map(|&(dti, path)| TextureInfo {
                dti,
                data: TextureData::Path {
                    path: Text::from(path),
                    fill: vec![0; 64 - path.len() - 1],
                },
            })
            .collect(),
        materials: vec![MaterialInfo {
            dti: 0x7a11_6358,
            name: name_hash(MATERIAL.as_bytes()),
            bsstate: 0,
            dsstate: 0,
            rsstate: 0,
            reserved1: false,
            id: 0,
            fog: false,
            tangent: false,
            half_lambert: false,
            stencil_ref: 0,
            alphatest_ref: 0,
            polygon_offset: 0,
            alphatest: false,
            alphatest_func: 0,
            draw_pass: 0,
            layer_id: 0,
            deferred_lighting: false,
            blend_factor: [1.0; 4],
            states: StateBlock {
                states: vec![State {
                    kind: StateKind::Texture,
                    group: 0,
                    index: 0,
                    value: 1,
                    handle: 2,
                }],
                constants: vec![],
            },
            animation: None,
        }],
    };
    Material::V34(materials)
        .write(Layout::Pc)
        .expect("the material file writes")
}

/// A resource archive of `entries`, each a path, a class and its content.
pub fn archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&Cipher::pc().expect("the PC key suits Blowfish"))
        .expect("the archive writes")
}

/// One entry of a resource archive: its path, its class by name and its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveEntry<'a> {
    /// The entry's path, `\` between folders (`obj\m01\model\m01`).
    pub path: &'a str,
    /// Its class (`rModel`).
    pub class: &'a str,
    /// Its content.
    pub bytes: Vec<u8>,
}

/// A resource archive of `entries`, each class by its type id.
pub fn archive_of(entries: &[ArchiveEntry<'_>]) -> Vec<u8> {
    let entries: Vec<(&str, u32, Vec<u8>)> = entries
        .iter()
        .map(|entry| {
            let id =
                ddon_client::dti::type_id_of_class(entry.class).expect("the class has a type id");
            (entry.path, id, entry.bytes.clone())
        })
        .collect();
    archive(&entries)
}
