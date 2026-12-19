//! Pure CPU helpers matching `deferred_light.wgsl` for light pre-pass G-buffer encoding,
//! logarithmic depth conversion, and `FBRDFDeferredLighting` evaluation.

use glam::Vec3;

/// Encodes a unit view-space normal into `[0, 1]^2` using the Lambert azimuthal equal-area
/// projection (`nv.xy / sqrt(nv.z * 8.0 + 8.0) + 0.5`).
///
/// The input vector is normalized on the CPU before projection, and the denominator is clamped
/// away from zero at the `nv.z == -1.0` pole singularity (where the projection collapses onto the
/// bounding circle).
#[must_use]
pub fn encode_gbuffer_normal(n_view: [f32; 3]) -> [f32; 2] {
    let n = Vec3::from(n_view).normalize_or(Vec3::Z);
    let p = (n.z * 8.0 + 8.0).max(1.0e-6).sqrt();
    [n.x / p + 0.5, n.y / p + 0.5]
}

/// Decodes a `[0, 1]^2` G-buffer normal encoded by [`encode_gbuffer_normal`] back to a
/// view-space unit normal (`FDeferredLightingDecodeNormal`).
///
/// Values near the `nv.z == -1.0` pole clamp the radical to zero so the decoded vector stays
/// finite and matches `decode_gbuffer_normal` in `deferred_light.wgsl`.
#[must_use]
pub fn decode_gbuffer_normal(enc: [f32; 2]) -> [f32; 3] {
    let ax = enc[0] * 4.0 - 2.0;
    let ay = enc[1] * 4.0 - 2.0;
    let f = ax * ax + ay * ay;
    let g = (1.0 - f * 0.25).max(0.0).sqrt();
    [ax * g, ay * g, 1.0 - f * 0.5]
}

/// Encodes linear view-space depth into `[0, 1]` using `log2(depth + 1.0) * far_clip_log2_inv`.
#[must_use]
pub fn encode_log2_depth(view_depth: f32, far_clip_log2_inv: f32) -> f32 {
    ((view_depth.max(0.0) + 1.0).log2() * far_clip_log2_inv).clamp(0.0, 1.0)
}

/// Decodes a normalized logarithmic depth back to linear view-space distance.
#[must_use]
pub fn decode_log2_depth(encoded: f32, far_clip_log2: f32) -> f32 {
    (encoded.clamp(0.0, 1.0) * far_clip_log2).exp2() - 1.0
}

/// Evaluates `FBRDFDeferredLighting` for a single light direction and color, returning
/// `(diffuse_rgb, specular_luma)`.
#[must_use]
pub fn eval_deferred_brdf(
    n_world: [f32; 3],
    view_dir: [f32; 3],
    light_dir: [f32; 3],
    light_color: [f32; 3],
    specular_power: f32,
    half_lambert: bool,
    half_lambert_blend_coeff: f32,
) -> ([f32; 3], f32) {
    let n = Vec3::from(n_world).normalize_or(Vec3::Y);
    let v = Vec3::from(view_dir).normalize_or(Vec3::Z);
    let l = Vec3::from(light_dir).normalize_or(Vec3::Y);
    let raw_ndotl = n.dot(l);
    let ndotl_full = raw_ndotl.max(0.0);
    let ndotl = if half_lambert {
        let half_base = (raw_ndotl * 0.5 + 0.5).max(0.0);
        let ndotl_half = half_base * half_base;
        ndotl_full + (ndotl_half - ndotl_full) * half_lambert_blend_coeff
    } else {
        ndotl_full
    };
    let diffuse = [
        light_color[0] * ndotl,
        light_color[1] * ndotl,
        light_color[2] * ndotl,
    ];
    let spec_luma = if raw_ndotl > 0.0 {
        let hs = l + v;
        let hl = hs.length();
        let h = if hl > 1.0e-6 { hs / hl } else { n };
        let ndoth = n.dot(h).max(0.0);
        let spec = ndoth.powf(specular_power.max(1.0));
        let spec_rgb = [
            light_color[0] * spec,
            light_color[1] * spec,
            light_color[2] * spec,
        ];
        spec_rgb[0] * 0.2126 + spec_rgb[1] * 0.7152 + spec_rgb[2] * 0.0722
    } else {
        0.0
    };
    (diffuse, spec_luma)
}
