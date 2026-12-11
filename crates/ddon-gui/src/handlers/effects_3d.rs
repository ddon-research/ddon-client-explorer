//! Pure 3D emitter/billboard simulator for effect resources (`rEffectList`, `rEffectProvider`,
//! `rEffectAnim`, `rEffect2D`, `rEffectStrip`) into `ddon_render::BillboardBatch` quads.

mod asset;
mod efl;

use crate::content::Records;
use asset::{EffectAsset, ResolvedAssets};
use ddon_client::effect_buffer::{Color, SimpleCurve};
use ddon_client::effect_list::Record;
use ddon_client::effect_list::params::TexScroll;
use ddon_render::glam::Vec3;
use ddon_render::{Billboard, BillboardBatch, BillboardBlend, Scene};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Default playback loop duration in seconds when an effect specifies no explicit span.
pub const DEFAULT_EFFECT_DURATION: f32 = 2.0;

/// Built 3D preview payload (reference/strip scene + camera-facing billboard batch).
#[derive(Debug, Clone)]
pub struct EffectPreview3d {
    /// Reference ground/strip mesh scene.
    pub scene: Scene,
    /// Camera-facing emitter/particle billboard quads.
    pub billboards: BillboardBatch,
    /// Total loop duration in seconds.
    pub duration_secs: f32,
    /// Number of emitters/sequences/elements represented.
    pub emitter_count: usize,
}

/// Interactive 3D playback state for effect resources (`.efl`, `.epv`, `.ean`, `.e2d`, `.efs`).
#[derive(Debug, Clone)]
pub struct EffectPlayer {
    /// Resource class name.
    pub class: &'static str,
    /// Raw resource bytes.
    pub bytes: Arc<Vec<u8>>,
    /// Whether playback advances automatically.
    pub playing: bool,
    /// Current playback time in seconds.
    pub time_secs: f32,
    /// Total loop duration in seconds.
    pub duration_secs: f32,
    /// Emitter/element count.
    pub emitter_count: usize,
    /// Current billboard batch rendered via `Renderer::encode_with_overlays`.
    pub batch: Arc<BillboardBatch>,
    asset: EffectAsset,
    records_resolved: bool,
}

impl EffectPlayer {
    /// Builds an [`EffectPlayer`] from raw resource `bytes` at `t = 0.0`.
    ///
    /// # Errors
    ///
    /// Returns an explanation when `class` is unsupported or `bytes` fails to parse.
    pub fn from_bytes(class: &'static str, bytes: Arc<Vec<u8>>) -> Result<Self, String> {
        let asset = EffectAsset::parse(class, &bytes)?;
        let (batch, duration_secs, emitter_count) = asset.evaluate(0.0);
        Ok(Self {
            class,
            bytes,
            playing: false,
            time_secs: 0.0,
            duration_secs: duration_secs.max(0.1),
            emitter_count,
            batch: Arc::new(batch),
            asset,
            records_resolved: false,
        })
    }

    /// Rebuilds billboard quads for `time_secs`, resolving `.tex`, `.ean`, and `.efl` links once.
    pub fn rebuild_at(&mut self, records: Option<&Records>, time_secs: f32) {
        self.time_secs = time_secs.clamp(0.0, self.duration_secs);
        if !self.records_resolved
            && let Some(recs) = records
        {
            self.asset.resolve_records(recs);
            self.records_resolved = true;
        }
        let (batch, duration_secs, emitter_count) = self.asset.evaluate(self.time_secs);
        self.duration_secs = duration_secs.max(0.1);
        self.emitter_count = emitter_count;
        self.batch = Arc::new(batch);
    }

    /// Advances playback by `dt` seconds when playing, and resolves textures once `records`
    /// arrives, returning `true` when the batch was rebuilt.
    pub fn advance(&mut self, dt: f32, records: Option<&Records>) -> bool {
        if !self.records_resolved && records.is_some() {
            self.rebuild_at(records, self.time_secs);
            return true;
        }
        if !self.playing || !dt.is_finite() || dt <= 0.0 {
            return false;
        }
        self.rebuild_at(records, (self.time_secs + dt) % self.duration_secs.max(0.1));
        true
    }
}

/// Builds a 3D [`EffectPreview3d`] for `class` from `bytes` at `time_secs`.
///
/// # Errors
///
/// Returns an explanation when `class` is unsupported or `bytes` fails to parse.
pub fn build_effect_preview(
    class: &str,
    bytes: &[u8],
    records: Option<&Records>,
    time_secs: f32,
) -> Result<EffectPreview3d, String> {
    let mut asset = EffectAsset::parse(class, bytes)?;
    if let Some(recs) = records {
        asset.resolve_records(recs);
    }
    let scene = asset.scene(time_secs);
    let (billboards, duration_secs, emitter_count) = asset.evaluate(time_secs);
    Ok(EffectPreview3d {
        scene,
        billboards,
        duration_secs,
        emitter_count,
    })
}

#[expect(clippy::too_many_arguments, reason = "internal billboard push helper")]
pub(super) fn push_bb(
    b: &mut BillboardBatch,
    position: Vec3,
    sz: [f32; 2],
    rotation: f32,
    tint: [f32; 4],
    uv_rect: Option<[f32; 4]>,
    add: bool,
    texture: Option<usize>,
) {
    b.push(Billboard {
        position,
        width: sz[0],
        height: sz[1],
        rotation,
        tint,
        uv_rect,
        blend: if add {
            BillboardBlend::Additive
        } else {
            BillboardBlend::Alpha
        },
        texture,
    });
}

#[expect(
    clippy::too_many_arguments,
    reason = "UV evaluation combines .ean and TexScroll"
)]
fn eval_uv(
    anim_p: &str,
    seq: usize,
    pmin: u16,
    pspd: f32,
    pmax: f32,
    age: f32,
    ts: Option<&TexScroll>,
    t: f32,
    assets: &ResolvedAssets,
) -> Option<[f32; 4]> {
    let mut rect = if let Some(a) = assets.anim(anim_p)
        && let Some(s) = a.sequences.get(seq).or_else(|| a.sequences.first())
        && !s.pats.is_empty()
    {
        let f = (f32::from(pmin) + age * pos_or(pspd, 0.25))
            % pos_or(pmax, to_f32(s.pats.len())).max(1.0);
        let pat = &s.pats[to_usize(f).min(s.pats.len() - 1)];
        Some([pat.u0, pat.v0, pat.u1, pat.v1])
    } else {
        None
    };
    if let Some(ts) = ts {
        let [u0, v0, u1, v1] = rect.unwrap_or([0.0, 0.0, 1.0, 1.0]);
        let du = ts.base.tex_scroll_offset_u.s.0 + ts.base.tex_scroll_speed_u.s.0 * t;
        let dv = ts.base.tex_scroll_offset_v.s.0 + ts.base.tex_scroll_speed_v.s.0 * t;
        rect = Some([u0 + du, v0 + dv, u1 + du, v1 + dv]);
    }
    rect
}

pub(super) fn span_f(a: u16, k: u16, v: u16) -> f32 {
    to_f32((usize::from(a) + usize::from(k) + usize::from(v)).max(15))
}

pub(super) fn eval_fade(appear: u16, keep: u16, vanish: u16, age: f32) -> f32 {
    let (a, k, v) = (f32::from(appear), f32::from(keep), f32::from(vanish));
    if a > 0.0 && age < a {
        (age / a).clamp(0.0, 1.0)
    } else if age <= a + k {
        1.0
    } else if v > 0.0 {
        (1.0 - (age - a - k) / v).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(super) fn kf_f32(by_off: &BTreeMap<u32, &Record>, off: u32, age: f32, fb: f32) -> f32 {
    let Some(Record::KeyframesF32(kf)) = (off != 0).then(|| by_off.get(&off)).flatten() else {
        return fb;
    };
    sample_kf(
        &kf.keys,
        |k| k.frame,
        age,
        |k| k.param.s.0,
        |a, b, t| a + (b - a) * t,
    )
    .unwrap_or(fb)
}

pub(super) fn kf_col(
    by_off: &BTreeMap<u32, &Record>,
    off: u32,
    age: f32,
    fb: [f32; 4],
) -> [f32; 4] {
    let Some(Record::KeyframesColor(kf)) = (off != 0).then(|| by_off.get(&off)).flatten() else {
        return fb;
    };
    sample_kf(&kf.keys, |k| k.frame, age, |k| rgba_of(k.param.0[0]), lerp4).unwrap_or(fb)
}

pub(super) fn lerp4(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

pub(super) fn sample_kf<K, T: Copy>(
    keys: &[K],
    f_of: impl Fn(&K) -> u32,
    age: f32,
    val: impl Fn(&K) -> T,
    lerp: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    let first = keys.first()?;
    if age <= to_f32(f_of(first) as usize) || keys.len() == 1 {
        return Some(val(first));
    }
    for pair in keys.windows(2) {
        let (fa, fb) = (
            to_f32(f_of(&pair[0]) as usize),
            to_f32(f_of(&pair[1]) as usize),
        );
        if age <= fb && fb > fa {
            return Some(lerp(val(&pair[0]), val(&pair[1]), (age - fa) / (fb - fa)));
        }
    }
    keys.last().map(val)
}

pub(super) fn eval_curve(c: &SimpleCurve, u: f32) -> f32 {
    let xs = [0.0, c.x.0[0].0, c.x.0[1].0, c.x.0[2].0, 1.0];
    let ys = [c.y.0[0].0, c.y.0[1].0, c.y.0[2].0, c.y.0[3].0, c.y.0[3].0];
    for i in 0..4 {
        if u <= xs[i + 1] && xs[i + 1] > xs[i] {
            return ys[i] + (ys[i + 1] - ys[i]) * ((u - xs[i]) / (xs[i + 1] - xs[i]));
        }
    }
    ys[3]
}

pub(super) fn v3_cm(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z) * 0.01
}

pub(super) fn pos_or(v: f32, fb: f32) -> f32 {
    if v.is_finite() && v > 0.0 { v } else { fb }
}

pub(super) fn rgba_of(c: Color) -> [f32; 4] {
    [
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
        f32::from(c.a) / 255.0,
    ]
}

pub(super) fn hash_seed(e: usize, p: usize) -> u32 {
    let x = u32::try_from(e).unwrap_or(0).wrapping_mul(0x9e37_79b9)
        ^ u32::try_from(p).unwrap_or(0).wrapping_mul(0x85eb_ca6b);
    x ^ (x >> 16)
}

pub(super) fn seed_v3(seed: u32) -> Vec3 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "8-bit value fits exactly in f32"
    )]
    let unit = |shift: u32| ((seed.rotate_left(shift) & 0xff) as f32 / 127.5) - 1.0;
    Vec3::new(unit(0), unit(8), unit(16))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "bounded index"
)]
pub(super) fn to_usize(v: f32) -> usize {
    v.max(0.0) as usize
}

#[expect(clippy::cast_precision_loss, reason = "effect indices are small")]
pub(super) const fn to_f32(n: usize) -> f32 {
    n as f32
}
