//! Merges glTF 2.0 / GLB sub-documents into a single [`Builder`] with one unified binary buffer.

use crate::gltf_builder::Builder;
use gltf::json::image::MimeType;
use gltf::json::validation::USize64;
use gltf::json::{Accessor, Buffer, Index, Material, Mesh, Node, Root, Skin, buffer};
use std::collections::BTreeMap;

/// Indices of the merged sub-document's default scene root nodes in the target [`Builder`].
pub(crate) struct MergedSubtree {
    pub(crate) root_nodes: Vec<usize>,
}

/// Offsets applied when appending one child glTF document into [`Builder`].
struct Offsets {
    buffer_bases: Vec<usize>,
    views: usize,
    accessors: usize,
    images: usize,
    samplers: usize,
    textures: usize,
    materials: usize,
    meshes: usize,
    skins: usize,
    nodes: usize,
    cameras: usize,
    variants: usize,
}

fn idx<T>(value: usize) -> Index<T> {
    Index::new(u32::try_from(value).unwrap_or(u32::MAX))
}

fn shift_idx<T>(slot: &mut Option<Index<T>>, offset: usize) {
    if let Some(index) = slot {
        *index = idx(index.value() + offset);
    }
}

/// Parses a `.gltf` or `.glb` byte slice into its JSON [`Root`] and any embedded GLB blob.
pub(crate) fn parse_document(bytes: &[u8]) -> Result<(Root, Option<Vec<u8>>), String> {
    if bytes.starts_with(b"glTF") {
        let glb = gltf::binary::Glb::from_slice(bytes).map_err(|e| e.to_string())?;
        let root = Root::from_slice(&glb.json).map_err(|e| e.to_string())?;
        Ok((root, glb.bin.map(std::borrow::Cow::into_owned)))
    } else {
        let root = Root::from_slice(bytes).map_err(|e| e.to_string())?;
        Ok((root, None))
    }
}

/// Merges `doc_bytes` into `builder`, resolving any external buffer URIs via `read_buffer`,
/// prefixing relative image URIs and node names by `prefix` when non-empty.
pub(crate) fn merge_document(
    builder: &mut Builder,
    prefix: &str,
    doc_bytes: &[u8],
    read_buffer: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<MergedSubtree, String> {
    let (mut child, blob) = parse_document(doc_bytes)?;
    let buffer_bases = append_child_buffers(builder, &child.buffers, blob.as_deref(), read_buffer)?;
    let offsets = compute_offsets(builder, &child, buffer_bases)?;
    merge_views_and_accessors(builder, &mut child, &offsets);
    merge_textures_and_materials(builder, &mut child, prefix, &offsets);
    merge_meshes_skins_cameras(builder, &mut child, &offsets);
    merge_nodes_and_animations(builder, &mut child, prefix, &offsets);
    merge_extensions(builder, &mut child);
    let root_nodes = collect_scene_roots(&child, offsets.nodes);
    Ok(MergedSubtree { root_nodes })
}

fn append_child_buffers(
    builder: &mut Builder,
    buffers: &[Buffer],
    blob: Option<&[u8]>,
    read_buffer: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<usize>, String> {
    let mut bases = Vec::with_capacity(buffers.len());
    for buffer in buffers {
        let owned;
        let bytes: &[u8] = match &buffer.uri {
            Some(uri) => {
                owned = read_buffer(uri)?;
                &owned
            }
            None => blob.ok_or_else(|| "GLB buffer missing binary chunk".to_owned())?,
        };
        while !builder.bin.len().is_multiple_of(4) {
            builder.bin.push(0);
        }
        bases.push(builder.bin.len());
        builder.bin.extend_from_slice(bytes);
    }
    Ok(bases)
}

fn compute_offsets(
    builder: &Builder,
    child: &Root,
    buffer_bases: Vec<usize>,
) -> Result<Offsets, String> {
    if child.buffers.len() != buffer_bases.len() {
        return Err("buffer count mismatch".to_owned());
    }
    let variants = builder
        .root
        .extensions
        .as_ref()
        .and_then(|e| e.khr_materials_variants.as_ref())
        .map_or(0, |v| v.variants.len());
    Ok(Offsets {
        buffer_bases,
        views: builder.root.buffer_views.len(),
        accessors: builder.root.accessors.len(),
        images: builder.root.images.len(),
        samplers: builder.root.samplers.len(),
        textures: builder.root.textures.len(),
        materials: builder.root.materials.len(),
        meshes: builder.root.meshes.len(),
        skins: builder.root.skins.len(),
        nodes: builder.root.nodes.len(),
        cameras: builder.root.cameras.len(),
        variants,
    })
}

fn merge_views_and_accessors(builder: &mut Builder, child: &mut Root, offsets: &Offsets) {
    for mut view in child.buffer_views.drain(..) {
        let base = offsets
            .buffer_bases
            .get(view.buffer.value())
            .copied()
            .unwrap_or(0);
        let old = view
            .byte_offset
            .map_or(0, |offset| usize::try_from(offset.0).unwrap_or(0));
        view.buffer = Index::new(0);
        view.byte_offset = Some(USize64::from(base + old));
        builder.root.buffer_views.push(view);
    }
    for mut acc in child.accessors.drain(..) {
        shift_accessor(&mut acc, offsets.views);
        builder.root.accessors.push(acc);
    }
}

fn shift_accessor(acc: &mut Accessor, view_offset: usize) {
    shift_idx(&mut acc.buffer_view, view_offset);
    if let Some(sparse) = &mut acc.sparse {
        sparse.indices.buffer_view = idx(sparse.indices.buffer_view.value() + view_offset);
        sparse.values.buffer_view = idx(sparse.values.buffer_view.value() + view_offset);
    }
}

fn merge_textures_and_materials(
    builder: &mut Builder,
    child: &mut Root,
    prefix: &str,
    offsets: &Offsets,
) {
    for mut image in child.images.drain(..) {
        shift_idx(&mut image.buffer_view, offsets.views);
        if !prefix.is_empty()
            && let Some(uri) = &mut image.uri
            && !uri.starts_with("data:")
            && !uri.contains("://")
        {
            *uri = format!("{prefix}/{uri}");
        }
        builder.root.images.push(image);
    }
    builder.root.samplers.append(&mut child.samplers);
    for mut tex in child.textures.drain(..) {
        tex.source = idx(tex.source.value() + offsets.images);
        shift_idx(&mut tex.sampler, offsets.samplers);
        builder.root.textures.push(tex);
    }
    for mut mat in child.materials.drain(..) {
        shift_material(&mut mat, offsets.textures);
        builder.root.materials.push(mat);
    }
}

fn shift_material(mat: &mut Material, tex_offset: usize) {
    let shift_info = |info: &mut gltf::json::texture::Info| {
        info.index = idx(info.index.value() + tex_offset);
    };
    if let Some(base) = &mut mat.pbr_metallic_roughness.base_color_texture {
        shift_info(base);
    }
    if let Some(mr) = &mut mat.pbr_metallic_roughness.metallic_roughness_texture {
        shift_info(mr);
    }
    if let Some(normal) = &mut mat.normal_texture {
        normal.index = idx(normal.index.value() + tex_offset);
    }
    if let Some(occ) = &mut mat.occlusion_texture {
        occ.index = idx(occ.index.value() + tex_offset);
    }
    if let Some(emissive) = &mut mat.emissive_texture {
        shift_info(emissive);
    }
    if let Some(ext) = &mut mat.extensions
        && let Some(spec) = &mut ext.specular
    {
        if let Some(tex) = &mut spec.specular_texture {
            shift_info(tex);
        }
        if let Some(tex) = &mut spec.specular_color_texture {
            shift_info(tex);
        }
    }
}

fn merge_meshes_skins_cameras(builder: &mut Builder, child: &mut Root, offsets: &Offsets) {
    for mut mesh in child.meshes.drain(..) {
        shift_mesh(&mut mesh, offsets);
        builder.root.meshes.push(mesh);
    }
    for mut skin in child.skins.drain(..) {
        shift_skin(&mut skin, offsets);
        builder.root.skins.push(skin);
    }
    builder.root.cameras.append(&mut child.cameras);
}

fn shift_mesh(mesh: &mut Mesh, offsets: &Offsets) {
    for prim in &mut mesh.primitives {
        for accessor in prim.attributes.values_mut() {
            *accessor = idx(accessor.value() + offsets.accessors);
        }
        shift_idx(&mut prim.indices, offsets.accessors);
        shift_idx(&mut prim.material, offsets.materials);
        if let Some(targets) = &mut prim.targets {
            for target in targets {
                shift_idx(&mut target.positions, offsets.accessors);
                shift_idx(&mut target.normals, offsets.accessors);
                shift_idx(&mut target.tangents, offsets.accessors);
            }
        }
        if let Some(ext) = &mut prim.extensions
            && let Some(variants) = &mut ext.khr_materials_variants
        {
            let mat_offset = u32::try_from(offsets.materials).unwrap_or(0);
            let var_offset = u32::try_from(offsets.variants).unwrap_or(0);
            for mapping in &mut variants.mappings {
                mapping.material += mat_offset;
                for variant in &mut mapping.variants {
                    *variant += var_offset;
                }
            }
        }
    }
}

fn shift_skin(skin: &mut Skin, offsets: &Offsets) {
    shift_idx(&mut skin.inverse_bind_matrices, offsets.accessors);
    shift_idx(&mut skin.skeleton, offsets.nodes);
    for joint in &mut skin.joints {
        *joint = idx(joint.value() + offsets.nodes);
    }
}

fn merge_nodes_and_animations(
    builder: &mut Builder,
    child: &mut Root,
    prefix: &str,
    offsets: &Offsets,
) {
    for mut node in child.nodes.drain(..) {
        shift_node(&mut node, prefix, offsets);
        builder.root.nodes.push(node);
    }
    for mut anim in child.animations.drain(..) {
        for sampler in &mut anim.samplers {
            sampler.input = idx(sampler.input.value() + offsets.accessors);
            sampler.output = idx(sampler.output.value() + offsets.accessors);
        }
        for channel in &mut anim.channels {
            channel.target.node = idx(channel.target.node.value() + offsets.nodes);
        }
        if !prefix.is_empty() {
            anim.name = Some(match anim.name {
                Some(name) => format!("{prefix}/{name}"),
                None => prefix.to_owned(),
            });
        }
        builder.root.animations.push(anim);
    }
}

fn shift_node(node: &mut Node, prefix: &str, offsets: &Offsets) {
    if let Some(children) = &mut node.children {
        for child in children {
            *child = idx(child.value() + offsets.nodes);
        }
    }
    shift_idx(&mut node.mesh, offsets.meshes);
    shift_idx(&mut node.skin, offsets.skins);
    shift_idx(&mut node.camera, offsets.cameras);
    if !prefix.is_empty()
        && let Some(name) = &mut node.name
    {
        *name = format!("{prefix}/{name}");
    }
}

fn merge_extensions(builder: &mut Builder, child: &mut Root) {
    for used in child.extensions_used.drain(..) {
        if !builder.root.extensions_used.contains(&used) {
            builder.root.extensions_used.push(used);
        }
    }
    for req in child.extensions_required.drain(..) {
        if !builder.root.extensions_required.contains(&req) {
            builder.root.extensions_required.push(req);
        }
    }
    if let Some(ext) = &mut child.extensions
        && let Some(child_variants) = ext.khr_materials_variants.take()
        && !child_variants.variants.is_empty()
    {
        let root_ext = builder.root.extensions.get_or_insert_with(Default::default);
        let variants = root_ext
            .khr_materials_variants
            .get_or_insert_with(Default::default);
        variants.variants.extend(child_variants.variants);
    }
}

fn collect_scene_roots(child: &Root, node_offset: usize) -> Vec<usize> {
    let scene_idx = child.scene.map_or(0, |s| s.value());
    child.scenes.get(scene_idx).map_or_else(Vec::new, |scene| {
        scene
            .nodes
            .iter()
            .map(|node| node.value() + node_offset)
            .collect()
    })
}

/// Embeds all URI-referenced PNG images into `builder.bin` so a `.glb` output is self-contained.
pub(crate) fn pack_images_into_glb(builder: &mut Builder, images: &BTreeMap<String, Vec<u8>>) {
    for idx_img in 0..builder.root.images.len() {
        if builder.root.images[idx_img].buffer_view.is_some() {
            continue;
        }
        let Some(bytes) = builder.root.images[idx_img]
            .uri
            .as_deref()
            .and_then(|uri| images.get(uri))
        else {
            continue;
        };
        while !builder.bin.len().is_multiple_of(4) {
            builder.bin.push(0);
        }
        let offset = builder.bin.len();
        builder.bin.extend_from_slice(bytes);
        let view = builder.root.push(buffer::View {
            buffer: Index::new(0),
            byte_length: USize64::from(bytes.len()),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target: None,
            extensions: None,
            extras: None,
        });
        let image = &mut builder.root.images[idx_img];
        image.buffer_view = Some(view);
        image.mime_type = Some(MimeType("image/png".to_owned()));
        image.uri = None;
    }
}

/// Marks `extension` in `extensionsUsed` on `root` once.
pub(crate) fn ensure_extension_used(root: &mut Root, extension: &str) {
    if !root.extensions_used.iter().any(|item| item == extension) {
        root.extensions_used.push(extension.to_owned());
    }
}

/// Ensures `root` has a default scene and appends `nodes` to its root node list.
pub(crate) fn add_scene_roots(root: &mut Root, scene_name: &str, nodes: &[usize]) {
    if root.scenes.is_empty() {
        let scene = root.push(gltf::json::Scene {
            extensions: None,
            extras: None,
            name: Some(scene_name.to_owned()),
            nodes: Vec::new(),
        });
        root.scene = Some(scene);
    }
    let scene_idx = root.scene.map_or(0, |s| s.value());
    if let Some(scene) = root.scenes.get_mut(scene_idx) {
        for &node in nodes {
            let index = idx(node);
            if !scene.nodes.contains(&index) {
                scene.nodes.push(index);
            }
        }
    }
}

/// Appends `animation` only when it contains at least one channel, and returns its index if pushed.
pub(crate) fn push_nonempty_animation(
    root: &mut Root,
    animation: gltf::json::Animation,
) -> Option<usize> {
    if animation.channels.is_empty() {
        return None;
    }
    Some(root.push(animation).value())
}
