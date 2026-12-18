//! Optional stage geometry context (`StageContext::Include`) for event exports, reusing
//! `ddon_export::stage` and `ddon_export::model::resolved`.

use super::EventError;
use super::gltf_merge::{add_scene_roots, merge_document};
use crate::gltf_builder::{BufferError, Builder};
use crate::model::resolved::{Dependencies, Lookups, export as export_resolved};
use crate::model::{Applied, Container};
use crate::scene::{Frame, Part, Placement};
use crate::stage::{self, Layer, LayoutRead};
use ddon_client::Layout;
use ddon_client::character_edit::pose::SkeletonJoint;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::index::{ArchiveIndex, ByteSource, stage_tree};
use ddon_client::model::ModelFile;
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::shader::Effect;
use glam::Mat4;
use std::collections::BTreeMap;

/// Stage lookup context for `StageContext::Include`.
pub(crate) struct StageSource<'a> {
    pub(crate) index: &'a ArchiveIndex,
    pub(crate) source: &'a dyn ByteSource,
    pub(crate) cipher: &'a Cipher,
    pub(crate) effect: &'a Effect,
    pub(crate) layout: Layout,
}

struct ExportedPart {
    name: String,
    folder: String,
    document: Vec<u8>,
    buffer: Option<Vec<u8>>,
    images: Vec<(String, Vec<u8>)>,
    layer: Layer,
    instances: Vec<crate::scene::Instance>,
}

/// Exports the visual scenery and placed object models of `stage_no` into `builder` (in
/// centimetres, matching event camera/actor/light coordinates).
pub(crate) fn include_stage(
    builder: &mut Builder,
    src: &StageSource<'_>,
    stage_no: u16,
    images_out: &mut BTreeMap<String, Vec<u8>>,
    notes: &mut Vec<String>,
) -> Result<usize, EventError> {
    let archives = ClientArchives {
        index: src.index,
        source: src.source,
        cipher: src.cipher,
        own: None,
    };
    let mut resolved = stage_tree(
        archives,
        Some(src.source),
        Some(src.effect),
        u32::from(stage_no),
    )?;
    let resolver = Resolver {
        native: Some(src.source),
        archives: Some(ClientArchives {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            own: Some(resolved.own.as_str()),
        }),
        ..Resolver::default()
    };
    let layouts = |key: &ResourceKey| -> LayoutRead<()> {
        let bytes = resolver.lookup(key).bytes?;
        Ok((stage::records(&bytes)?, ()))
    };
    let planned = stage::plan(&mut resolved.tree, &layouts);

    let mut parts = Vec::new();
    let mut buffers = BTreeMap::new();
    for ((layer, key), drawn) in planned.drawn {
        if !layer.is_model() {
            continue;
        }
        match export_stage_model(src, &resolver, layer, &key, drawn.instances, &resolved.own) {
            Ok(part) => {
                if let Some(buf) = &part.buffer {
                    buffers.insert(format!("{}/{}.bin", part.folder, part.name), buf.clone());
                }
                for (img_name, bytes) in &part.images {
                    images_out.insert(
                        format!("stage/st{stage_no:04}/{}/{img_name}", part.folder),
                        bytes.clone(),
                    );
                }
                parts.push(part);
            }
            Err(why) => notes.push(format!("stage st{stage_no:04} {key}: {why}")),
        }
    }
    if parts.is_empty() {
        return Ok(0);
    }
    let count = parts.len();
    let scene_bytes = assemble_stage(stage_no, &parts)?;
    let read_buffer = |uri: &str| {
        buffers
            .get(uri)
            .cloned()
            .ok_or_else(|| BufferError::Missing(format!("missing stage part buffer {uri}")))
    };
    let prefix = format!("stage/st{stage_no:04}");
    let subtree = merge_document(builder, &prefix, &scene_bytes, &read_buffer)?;
    add_scene_roots(&mut builder.root, "event", &subtree.root_nodes);
    Ok(count)
}

fn export_stage_model(
    src: &StageSource<'_>,
    resolver: &Resolver<'_>,
    layer: Layer,
    key: &ResourceKey,
    instances: Vec<crate::scene::Instance>,
    own_archive: &str,
) -> Result<ExportedPart, EventError> {
    let bytes = resolver.lookup(key).bytes?;
    let model = match ModelFile::read(&bytes, src.layout)? {
        ModelFile::V210(model) => model,
        ModelFile::Unknown { version, .. } => {
            return Err(EventError::UnsupportedModelVersion { version });
        }
    };
    let path = match key {
        ResourceKey::Path { path, .. } => path.clone(),
        _ => {
            return Err(EventError::NonPathStageModelKey {
                key: key.to_string(),
            });
        }
    };
    let name = path.rsplit('\\').next().unwrap_or(&path).to_owned();
    let folder = path.replace('\\', "/");
    let model_resolver = Resolver {
        native: Some(src.source),
        archives: Some(ClientArchives {
            index: src.index,
            source: src.source,
            cipher: src.cipher,
            own: Some(own_archive),
        }),
        ..Resolver::default()
    };
    let lookups = Lookups {
        resolver: &model_resolver,
        path: &path,
        layout: src.layout,
        effect: src.effect,
    };
    let exported = export_resolved(
        &lookups,
        &model,
        &Applied::default(),
        Container::Gltf,
        &name,
        Dependencies::Direct,
    )?;
    Ok(ExportedPart {
        name,
        folder,
        document: exported.document,
        buffer: exported.buffer,
        images: exported.images,
        layer,
        instances,
    })
}

fn assemble_stage(stage_no: u16, parts: &[ExportedPart]) -> Result<Vec<u8>, EventError> {
    let scene_parts: Vec<Part<'_>> = parts
        .iter()
        .map(|part| Part {
            name: &part.name,
            folder: &part.folder,
            document: &part.document,
            placement: Placement::Placed {
                layer: part.layer.name(),
                instances: &part.instances,
            },
            drawn: None,
        })
        .collect();
    let frame = Frame {
        name: format!("st{stage_no:04}"),
        matrix: Mat4::IDENTITY.to_cols_array(),
    };
    let rest = |joints: &[SkeletonJoint]| -> Vec<Mat4> {
        joints.iter().map(|joint| joint.local).collect()
    };
    Ok(stage::assemble(&scene_parts, &rest, frame)?)
}
