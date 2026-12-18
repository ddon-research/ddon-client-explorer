//! Importing glTF 2.0 / GLB documents back into `rCollision` (`.sbc`) and `rObjCollision`
//! (`.col`) files, using the original file as the template and rebuilding BVH trees and bounds
//! when collision geometry changes.

use super::{CollisionError, Kind};
use ddon_client::Layout;
use glam::Mat4;
use gltf::accessor::{DataType, Dimensions, Iter};

/// What a collision import reads: the original `.sbc` or `.col` bytes as its structural
/// template, the glTF/GLB document, and a reader for external `.bin` buffers.
pub struct ImportSource<'a> {
    /// Original `.sbc` or `.col` resource bytes used as the template.
    pub original: &'a [u8],
    /// Whether the file is an `rCollision` mesh (`.sbc`) or `rObjCollision` (`.col`).
    pub kind: Kind,
    /// Client layout (`Pc` or `Ps4`).
    pub layout: Layout,
    /// Bytes of the `.gltf` or `.glb` document.
    pub document: &'a [u8],
    /// Loader for external buffer URIs referenced by a `.gltf` document.
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, crate::gltf_builder::BufferError>,
}

/// The result of importing a collision glTF/GLB document.
#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    /// Compiled `.sbc` or `.col` resource bytes.
    pub bytes: Vec<u8>,
    /// Counts of the imported collision data.
    pub summary: super::Summary,
    /// Notes describing what changed or was rebuilt.
    pub notes: Vec<String>,
}

/// Distance metrics comparing a built `.sbc` or `.col` entry against its glTF/GLB source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionDistance {
    /// Whether the file is a mesh (`.sbc`) or object collision (`.col`).
    pub kind: Kind,
    /// Number of parts (`.sbc`) or shapes (`.col`) compared.
    pub items: usize,
    /// Number of triangle corners (`.sbc`) or shape components (`.col`) compared.
    pub points: usize,
    /// Largest Euclidean position or extent difference in centimetres.
    pub largest: f32,
}

/// Imports a glTF or GLB document back into `.sbc` or `.col` bytes using `source.original` as
/// its template.
///
/// # Errors
///
/// Returns [`CollisionError`] if the template has an unsupported version or grid layout, the
/// glTF document or its buffers are malformed, required accessors are missing, triangle indices
/// are out of range, part/shape structures do not match the template, or counts overflow `u16`.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, CollisionError> {
    match source.kind {
        Kind::Mesh => super::import_mesh::import_mesh(source),
        Kind::Object => super::import_object::import_object(source),
    }
}

/// Measures the largest geometric distance in centimetres between a glTF/GLB source and a
/// compiled `.sbc` or `.col` `built` entry.
///
/// # Errors
///
/// Returns [`CollisionError`] if either side fails to parse or their part/shape counts disagree.
pub fn distance(
    source: &ImportSource<'_>,
    built: &[u8],
) -> Result<CollisionDistance, CollisionError> {
    match source.kind {
        Kind::Mesh => super::import_mesh::distance_mesh(source, built),
        Kind::Object => super::import_object::distance_object(source, built),
    }
}

/// Node world transforms in a glTF document.
pub(super) struct Hierarchy {
    pub(super) world: Vec<Mat4>,
}

impl Hierarchy {
    pub(super) fn of(document: &gltf::Document) -> Result<Self, CollisionError> {
        let locals: Vec<Mat4> = document
            .nodes()
            .map(|node| Mat4::from_cols_array_2d(&node.transform().matrix()))
            .collect();
        let count = locals.len();
        let mut parents = vec![None; count];
        for node in document.nodes() {
            for child in node.children() {
                if let Some(slot) = parents.get_mut(child.index()) {
                    *slot = Some(node.index());
                }
            }
        }
        let mut world = Vec::with_capacity(count);
        for index in 0..count {
            let mut chain = Vec::new();
            let mut cursor = Some(index);
            while let Some(node) = cursor {
                if chain.len() >= count {
                    return Err(CollisionError(
                        "the glTF node hierarchy contains a cycle".to_owned(),
                    ));
                }
                chain.push(node);
                cursor = parents.get(node).copied().flatten();
            }
            let matrix = chain
                .into_iter()
                .rev()
                .fold(Mat4::IDENTITY, |acc, node| acc * locals[node]);
            world.push(matrix);
        }
        Ok(Self { world })
    }
}

pub(super) fn is_identity_bits(matrix: Mat4) -> bool {
    matrix.to_cols_array().map(f32::to_bits) == Mat4::IDENTITY.to_cols_array().map(f32::to_bits)
}

pub(super) fn parse_gltf(document: &[u8]) -> Result<gltf::Gltf, CollisionError> {
    crate::gltf_read::from_slice(document)
        .map_err(|error| CollisionError(format!("the glTF document does not read: {error}")))
}

pub(super) fn parse_extras<T: serde::de::DeserializeOwned>(
    extras: &gltf::json::Extras,
) -> Result<Option<T>, CollisionError> {
    let Some(raw) = extras.as_ref() else {
        return Ok(None);
    };
    serde_json::from_str::<T>(raw.get())
        .map(Some)
        .map_err(|error| CollisionError(error.to_string()))
}

pub(super) fn parse_json_extras(extras: &gltf::json::Extras) -> Option<serde_json::Value> {
    let raw = extras.as_ref()?;
    serde_json::from_str(raw.get()).ok()
}

fn validate_u16_float(value: f32, label: &str, idx: usize) -> Result<u16, CollisionError> {
    if !value.is_finite() || value < 0.0 || value > f32::from(u16::MAX) {
        return Err(CollisionError(format!(
            "{label}: vertex {idx} value {value} is outside 0..=65535"
        )));
    }
    let rounded = value.round();
    if (value - rounded).abs() > 1e-3 {
        return Err(CollisionError(format!(
            "{label}: vertex {idx} value {value} is not an integer"
        )));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "validated finite integer in 0..=65535"
    )]
    Ok(rounded as u16)
}

fn check_accessor(
    accessor: &gltf::Accessor<'_>,
    data_type: DataType,
    dims: Dimensions,
    vertex_count: usize,
    label: &str,
) -> Result<(), CollisionError> {
    if accessor.data_type() != data_type || accessor.dimensions() != dims {
        return Err(CollisionError(format!(
            "{label}: unexpected accessor type {:?} {:?}",
            accessor.data_type(),
            accessor.dimensions()
        )));
    }
    if accessor.count() != vertex_count {
        return Err(CollisionError(format!(
            "{label}: accessor count {} does not match {vertex_count} vertices",
            accessor.count()
        )));
    }
    Ok(())
}

pub(super) fn read_u16_scalar_attribute<'s>(
    accessor: &gltf::Accessor<'_>,
    vertex_count: usize,
    label: &str,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Vec<u16>, CollisionError> {
    check_accessor(
        accessor,
        DataType::F32,
        Dimensions::Scalar,
        vertex_count,
        label,
    )?;
    let iter = Iter::<f32>::new(accessor.clone(), data)
        .ok_or_else(|| CollisionError(format!("{label}: missing accessor buffer")))?;
    iter.enumerate()
        .map(|(idx, value)| validate_u16_float(value, label, idx))
        .collect()
}

pub(super) fn read_u32_halves_attribute<'s>(
    accessor: &gltf::Accessor<'_>,
    vertex_count: usize,
    label: &str,
    data: impl Clone + Fn(gltf::Buffer<'_>) -> Option<&'s [u8]>,
) -> Result<Vec<u32>, CollisionError> {
    check_accessor(
        accessor,
        DataType::F32,
        Dimensions::Vec2,
        vertex_count,
        label,
    )?;
    let iter = Iter::<[f32; 2]>::new(accessor.clone(), data)
        .ok_or_else(|| CollisionError(format!("{label}: missing accessor buffer")))?;
    iter.enumerate()
        .map(|(idx, [low, high])| {
            let low = validate_u16_float(low, label, idx)?;
            let high = validate_u16_float(high, label, idx)?;
            Ok((u32::from(high) << 16) | u32::from(low))
        })
        .collect()
}
