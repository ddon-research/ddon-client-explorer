//! Draws a glTF 2.0 document into an offscreen image.
//!
//! The document is a `.gltf` JSON text or a `.glb` container in memory; the caller hands in
//! each file its buffers and images name by URI, and decodes the images to RGBA. The crate
//! reads no file and has no window: [`Scene::read`] builds what is drawn on the CPU (each
//! triangle primitive of the default scene in world space, its material and its base colour
//! image), [`Camera::fit`] frames its bounds, and [`Renderer::draw`] draws it through wgpu
//! into an sRGB image under a fixed key light.
//!
//! A window draws a scene on its own device: [`Renderer::on_device`] opens the renderer there,
//! [`Renderer::upload`] puts the scene on the device once, [`Renderer::encode`] encodes each
//! frame into a [`Target`] through any camera, lit or with its normals as colours, its faces
//! or its edges ([`Look`]), and [`Blit`] draws the target into the window's own pass.
//!
//! What is drawn: each material's base colour factor, its base colour texture (with its
//! sampler's wrapping and `KHR_texture_transform`), the vertex colours `COLOR_0`, the alpha
//! modes (opaque, masked at the cutoff, blended after the rest) and double-sided faces. A
//! skinned mesh is drawn in its bind pose.

pub mod billboard;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
mod camera;
mod gpu;
pub mod plan;
#[expect(missing_docs, reason = "public fields and variants not yet documented")]
mod scene;
pub mod skinning;
pub mod wire;

pub use billboard::{
    BILLBOARD_BASIS_BYTES, BILLBOARD_VERTEX_BYTES, Billboard, BillboardBatch, BillboardBlend,
    BillboardPlan, BillboardStep, camera_basis, pack_billboard_basis,
};
pub use camera::{Bounds, Camera, Frustum, Projection};
pub use glam;
pub use gpu::{
    Blit, Fill, InstanceBuffer, Look, Overlays, Renderer, Shading, ShadowProxies, Shot, Target,
    TextureCache, Unavailable, Uploaded, UploadedBillboards, UploadedOverlays, UploadedWire, View,
    pack_co_packed_vertices,
};
pub use plan::{InstanceInput, ParseShadingError};
pub use scene::{
    Alpha, BlendEquation, BlendFactor, BlendMode, BlendOp, CompressedFormat, CompressedImage,
    DecodedImage, DepthState, Draw, EngineRegisterSlot, EvaluatedPose, ExtendedMaterialParams,
    ExtendedSurfaceKind, FallbackDecoder, Image, ImageDecoder, Input, Material, MaterialPatch,
    MaterialRole, MatrixRegisterSlots, MatrixRows, NativeChannelTransform,
    NativeEngineUniformSlots, NativeFrameMatrices, NativeFrameUniforms, NativeOutputEncode,
    NativePassKind, NativeSamplerRole, NativeShaderBinding, NativeShaderStatus, NativeVertexAttr,
    NativeVertexAttrKind, NativeVertexChannel, NativeVertexLayout, NativeVertexSlot,
    ParseShadingTierError, SPKG_BOOL_UNIFORM_BYTES, SPKG_FLOAT_UNIFORM_BYTES,
    SPKG_INT_UNIFORM_BYTES, Sampler, Scene, SceneError, SceneImage, SceneNode, SceneStats,
    ShadingTier, StageRegisterSlot, TechniqueFamily, TechniqueKind, Texture, UvTransform, Vertex,
    WaterParams, Wrap, decode_gbuffer_normal, decode_log2_depth, encode_gbuffer_normal,
    encode_log2_depth, encode_matrix_map_texels, eval_deferred_brdf,
};
pub use skinning::{
    DrawSkin, MAX_INFLUENCES, Skin, SkinVertex, deform_vertices, transform_rigid_vertices,
};
pub use wire::{WIRE_VERTEX_BYTES, WireColor, WireDepth, WireLine, WireOverlay, WireShape};

/// Why a scene could not be drawn.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The image size is zero or past the device's largest texture.
    #[error("an image of {width} by {height} pixels: {reason}")]
    Size {
        /// The width asked for, in pixels.
        width: u32,
        /// The height asked for, in pixels.
        height: u32,
        /// Why the size is refused.
        reason: String,
    },
    /// The device refused a command; its own message.
    #[error("the device refused the draw: {0}")]
    Device(String),
    /// The device ran out of memory; its own message.
    #[error("the device ran out of memory: {0}")]
    OutOfMemory(String),
    /// Reading the image back from the device failed.
    #[error("reading the image back failed: {0}")]
    Readback(String),
}
