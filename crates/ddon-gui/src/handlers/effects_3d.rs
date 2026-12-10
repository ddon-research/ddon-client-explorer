//! Pure 3D emitter/billboard simulator for effect resources (`rEffectList`, `rEffectProvider`,
//! `rEffectAnim`, `rEffect2D`, `rEffectStrip`) into `ddon_render::BillboardBatch` quads.

mod efl;

use crate::content::Records;
use crate::handlers::resource_key_of;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::effect_2d::{
    Effect2D, GeneratorRecord, Life as E2dLife, MoveRecord as E2dMove, Particle as E2dParticle,
};
use ddon_client::effect_anim::{Anim, EffectAnim};
use ddon_client::effect_buffer::{Color, SimpleCurve};
use ddon_client::effect_list::Record;
use ddon_client::effect_list::params::TexScroll;
use ddon_client::effect_provider::EffectProvider;
use ddon_client::effect_strip::EffectStrip;
use ddon_client::texture::Texture;
use ddon_export::texture::{Coverage, Pixels, image_of};
use ddon_render::glam::Vec3;
use ddon_render::{
    Alpha, Billboard, BillboardBatch, BillboardBlend, Draw, Image, Material, Scene, Vertex,
};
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
    records_resolved: bool,
}

impl EffectPlayer {
    /// Builds an [`EffectPlayer`] from raw resource `bytes` at `t = 0.0`.
    ///
    /// # Errors
    ///
    /// Returns an explanation when `class` is unsupported or `bytes` fails to parse.
    pub fn from_bytes(class: &'static str, bytes: Arc<Vec<u8>>) -> Result<Self, String> {
        let p = build_effect_preview(class, &bytes, None, 0.0)?;
        Ok(Self {
            class,
            bytes,
            playing: false,
            time_secs: 0.0,
            duration_secs: p.duration_secs.max(0.1),
            emitter_count: p.emitter_count,
            batch: Arc::new(p.billboards),
            records_resolved: false,
        })
    }

    /// Rebuilds billboard quads for `time_secs`, resolving `.tex`, `.ean`, and `.efl` links.
    pub fn rebuild_at(&mut self, records: Option<&Records>, time_secs: f32) {
        self.time_secs = time_secs.clamp(0.0, self.duration_secs);
        if records.is_some() {
            self.records_resolved = true;
        }
        if let Ok(p) = build_effect_preview(self.class, &self.bytes, records, self.time_secs) {
            self.duration_secs = p.duration_secs.max(0.1);
            self.emitter_count = p.emitter_count;
            self.batch = Arc::new(p.billboards);
        }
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
    let mut batch = BillboardBatch::new();
    let mut caches = Caches::default();
    let mut scene = reference_floor_scene();
    let (duration_secs, emitter_count) = match class {
        "rEffectList" => efl::build_efl(bytes, records, time_secs, &mut batch, &mut caches)?,
        "rEffectProvider" => build_epv(bytes, records, time_secs, &mut batch, &mut caches)?,
        "rEffectAnim" => build_ean(bytes, time_secs, &mut batch)?,
        "rEffect2D" => build_e2d(bytes, records, time_secs, &mut batch, &mut caches)?,
        "rEffectStrip" => build_efs(bytes, time_secs, &mut scene, &mut batch)?,
        other => return Err(format!("unsupported 3D effect class {other}")),
    };
    Ok(EffectPreview3d {
        scene,
        billboards: batch,
        duration_secs,
        emitter_count,
    })
}

#[derive(Default)]
pub(super) struct Caches {
    tex: BTreeMap<String, Option<usize>>,
    anim: BTreeMap<String, Option<Anim>>,
}

impl Caches {
    pub(super) fn tex(
        &mut self,
        path: &str,
        r: Option<&Records>,
        b: &mut BillboardBatch,
    ) -> Option<usize> {
        let p = path.trim();
        if p.is_empty() {
            return None;
        }
        if let Some(&slot) = self.tex.get(p) {
            return slot;
        }
        let slot = r.and_then(|rec| {
            let bytes = rec
                .resolver()
                .lookup(&resource_key_of("rTexture", p)?)
                .bytes
                .ok()?;
            let tex = Texture::read(&bytes, Layout::Pc).ok()?;
            let img = image_of(&tex).ok()?;
            let (_, mut lyr) = Pixels::decode_mip(img, Layout::Pc, 0, Coverage::Colour).ok()?;
            let rgba = lyr.drain(..).next()?;
            Some(b.add_texture(Image {
                width: rgba.width(),
                height: rgba.height(),
                pixels: rgba.into_raw(),
            }))
        });
        self.tex.insert(p.to_owned(), slot);
        slot
    }

    fn anim(&mut self, path: &str, r: Option<&Records>) -> Option<&Anim> {
        let p = path.trim();
        if p.is_empty() {
            return None;
        }
        if !self.anim.contains_key(p) {
            let val = r.and_then(|rec| {
                let b = rec
                    .resolver()
                    .lookup(&resource_key_of("rEffectAnim", p)?)
                    .bytes
                    .ok()?;
                match EffectAnim::read(&b, Layout::Pc).ok()? {
                    EffectAnim::V20120224(a) => Some(a),
                    EffectAnim::Unknown { .. } => None,
                }
            });
            self.anim.insert(p.to_owned(), val);
        }
        self.anim.get(p).and_then(Option::as_ref)
    }
}

fn build_epv(
    bytes: &[u8],
    recs: Option<&Records>,
    t: f32,
    batch: &mut BillboardBatch,
    caches: &mut Caches,
) -> Result<(f32, usize), String> {
    let EffectProvider::V20(info) =
        EffectProvider::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectProvider version has no layout here".to_owned());
    };
    let (mut count, mut max_dur) = (0usize, DEFAULT_EFFECT_DURATION);
    for elem in info.effect_indices.0.iter().flat_map(|g| &g.elements.0) {
        let pos = v3_cm(
            elem.position.0[0].0,
            elem.position.0[1].0,
            elem.position.0[2].0,
        );
        let (sc, c) = (
            pos_or(elem.scale.0, 1.0).clamp(0.1, 20.0),
            elem.default_color.to_le_bytes(),
        );
        let tint = [
            f32::from(c[0]) / 255.0,
            f32::from(c[1]) / 255.0,
            f32::from(c[2]) / 255.0,
            elem.alpha_scale.0.clamp(0.1, 1.0),
        ];
        let mut resolved = false;
        if let Some(r) = recs {
            for lp in &elem.effect_lists.0 {
                let p = String::from_utf8_lossy(lp.as_bytes());
                let Some(efl) = resource_key_of("rEffectList", &p)
                    .and_then(|k| r.resolver().lookup(&k).bytes.ok())
                else {
                    continue;
                };
                let at = batch.billboards.len();
                if let Ok((dur, _)) = efl::build_efl(&efl, Some(r), t, batch, caches) {
                    max_dur = max_dur.max(dur);
                    for bb in &mut batch.billboards[at..] {
                        bb.position = pos + bb.position * sc;
                        bb.width *= sc;
                        bb.height *= sc;
                        for (d, s) in bb.tint.iter_mut().zip(tint) {
                            *d *= s;
                        }
                    }
                    resolved = true;
                }
            }
            let e2p = String::from_utf8_lossy(elem.effect_2d.as_bytes());
            if !resolved
                && let Some(e2d) = resource_key_of("rEffect2D", &e2p)
                    .and_then(|k| r.resolver().lookup(&k).bytes.ok())
            {
                let at = batch.billboards.len();
                if let Ok((dur, _)) = build_e2d(&e2d, Some(r), t, batch, caches) {
                    max_dur = max_dur.max(dur);
                    for bb in &mut batch.billboards[at..] {
                        bb.position = pos + bb.position * sc;
                    }
                    resolved = true;
                }
            }
        }
        if !resolved {
            let sz = 0.45 * (0.85 + 0.15 * (t * 3.0 + to_f32(count)).sin()) * sc;
            push_bb(
                batch,
                pos + Vec3::Y * 0.3,
                [sz, sz],
                0.0,
                tint,
                None,
                true,
                None,
            );
        }
        count += 1;
    }
    Ok((max_dur, count))
}

fn build_ean(bytes: &[u8], t: f32, batch: &mut BillboardBatch) -> Result<(f32, usize), String> {
    let EffectAnim::V20120224(anim) =
        EffectAnim::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectAnim version has no layout here".to_owned());
    };
    let max_p = anim
        .sequences
        .iter()
        .map(|s| s.pats.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let dur = (to_f32(max_p) / 15.0).max(0.5);
    let tex = (!anim.sequences.is_empty()).then(|| batch.add_texture(procedural_uv_atlas()));
    for (i, seq) in anim.sequences.iter().enumerate() {
        if seq.pats.is_empty() {
            continue;
        }
        let pat =
            &seq.pats[to_usize((t / dur).fract() * to_f32(seq.pats.len())).min(seq.pats.len() - 1)];
        let ratio = if pat.h > 0 && pat.w > 0 {
            (f32::from(pat.w) / f32::from(pat.h)).clamp(0.25, 4.0)
        } else {
            1.0
        };
        let x = (to_f32(i) - to_f32(anim.sequences.len().saturating_sub(1)) * 0.5) * 1.1;
        push_bb(
            batch,
            Vec3::new(x, 0.7, 0.0),
            [0.85 * ratio, 0.85],
            0.0,
            [0.95, 0.98, 1.0, 1.0],
            Some([pat.u0, pat.v0, pat.u1, pat.v1]),
            false,
            tex,
        );
    }
    Ok((dur, anim.sequences.len()))
}

fn build_e2d(
    bytes: &[u8],
    recs: Option<&Records>,
    t: f32,
    batch: &mut BillboardBatch,
    caches: &mut Caches,
) -> Result<(f32, usize), String> {
    let Effect2D::V20120306(hdr) = Effect2D::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffect2D version has no layout here".to_owned());
    };
    let fps = pos_or(hdr.base_fps.0, 60.0).max(1.0);
    let mut max_f = DEFAULT_EFFECT_DURATION * fps;
    for (idx, entry) in hdr.params.entries.iter().enumerate() {
        let span = emit_e2d_entry(idx, entry, fps, t, recs, batch, caches);
        max_f = max_f.max(span);
    }
    Ok(((max_f / fps).clamp(0.5, 10.0), hdr.params.entries.len()))
}

fn e2d_span_alpha(life: &E2dLife, age: f32) -> (f32, f32) {
    match life {
        E2dLife::None => (60.0, 1.0),
        E2dLife::FrameAlpha(l) | E2dLife::FrameColor(l) => (
            span_f(l.appear_frame.s, l.keep_frame.s, l.vanish_frame.s),
            eval_fade(l.appear_frame.s, l.keep_frame.s, l.vanish_frame.s, age),
        ),
        E2dLife::CurveframeAlpha(l) | E2dLife::CurveframeColor(l) => {
            let span = span_f(l.life_rate_frame.s, 0, l.vanish_frame.s);
            let u = (age / span.max(1.0)).clamp(0.0, 1.0);
            (span, eval_curve(&l.life_rate_curve, u).clamp(0.0, 1.0))
        }
    }
}

fn emit_e2d_entry(
    idx: usize,
    entry: &ddon_client::effect_2d::Entry,
    fps: f32,
    t: f32,
    recs: Option<&Records>,
    batch: &mut BillboardBatch,
    caches: &mut Caches,
) -> f32 {
    let E2dParticle::Sprite(sp) = &entry.particle else {
        return 0.0;
    };
    let g = match &entry.generator {
        GeneratorRecord::Single(g) | GeneratorRecord::Loop(g) => g,
    };
    let (wait, set_num) = (
        f32::from(g.wait_frame.s),
        usize::from(g.set_num.s.max(1)).min(16),
    );
    let age = t.max(0.0) * fps - wait;
    let (span, alpha) = e2d_span_alpha(&entry.life, age);
    if age < 0.0 || age > span {
        return wait + span;
    }
    let tex = caches.tex(
        &String::from_utf8_lossy(sp.fields.texture_path[0].0.as_bytes()),
        recs,
        batch,
    );
    let anim = String::from_utf8_lossy(sp.fields.anim_path.0.as_bytes());
    let add = sp.common.draw_target_param.0[0].blend_state == 2;
    let (spd, grav, acc) = match &entry.moves {
        E2dMove::None => (0.0, 0.0, 0.0),
        E2dMove::Add(m) => (m.speed.s.0, m.gravity_y.s.0, m.rate.s.0),
        E2dMove::Mul(m) => (m.speed.s.0, m.gravity_y.s.0, 0.0),
    };
    let (u, age_s, orig) = (
        (age / span.max(1.0)).clamp(0.0, 1.0),
        age / fps,
        v3_cm(g.ofs.0[0].0, g.ofs.0[1].0, g.ofs.0[2].0),
    );
    let mut color = sp
        .common_keys
        .color
        .as_ref()
        .and_then(|k| sample_kf(&k.keys, |x| x.frame, age, |x| rgba_of(x.param.0[0]), lerp4))
        .unwrap_or_else(|| rgba_of(sp.common.color.0[0]));
    color[3] *= alpha;
    let sx = (pos_or(sp.fields.scale_x.s.0, 100.0) * 0.01).clamp(0.15, 20.0);
    let sy = (pos_or(sp.fields.scale_y.s.0, 100.0) * 0.01).clamp(0.15, 20.0);
    let pr = &sp.fields.pat_ranges;
    let uv = eval_uv(
        &anim,
        usize::from(pr.seq_no_min),
        u16::from(pr.pat_no_min),
        sp.fields.pat_speed.0,
        sp.fields.pat_no_max.0,
        age,
        None,
        t,
        recs,
        caches,
    );
    let rot = sp.fields.angle.s.0.to_radians() + sp.fields.angle_add.s.0.to_radians() * u;
    for slot in 0..set_num {
        let j = seed_v3(hash_seed(idx, slot));
        let sp_v = Vec3::new(
            g.range.0[0].s.0 * 0.01 * j.x,
            g.range.0[1].s.0 * 0.01 * j.y,
            0.0,
        );
        let dy = (spd * 0.01 * age_s + 0.5 * acc * 0.01 * age_s * age_s)
            - 0.5 * grav * 0.01 * age_s * age_s;
        push_bb(
            batch,
            orig + sp_v + Vec3::new(spd * 0.01 * age_s * j.x, dy, 0.0) + Vec3::new(0.0, 0.5, 0.0),
            [sx, sy],
            rot,
            color,
            uv,
            add,
            tex,
        );
    }
    wait + span
}

fn build_efs(
    bytes: &[u8],
    t: f32,
    scene: &mut Scene,
    batch: &mut BillboardBatch,
) -> Result<(f32, usize), String> {
    let EffectStrip::V20080912(strip) =
        EffectStrip::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectStrip version has no layout here".to_owned());
    };
    scene.materials.push(Material {
        name: Some("effect strip".to_owned()),
        base_color: [0.35, 0.85, 1.0, 0.75],
        alpha: Alpha::Blend,
        double_sided: true,
        ..Material::default()
    });
    let (mat, pulse) = (scene.materials.len() - 1, (t * 2.0).sin() * 0.05);
    for (p_idx, part) in strip.params.0.iter().enumerate() {
        let n = (part.vertices.len().max(1) / 2).max(1);
        let vertices: Vec<Vertex> = part
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| Vertex {
                position: v3_cm(
                    v.position.0[0].0,
                    v.position.0[1].0 + pulse,
                    v.position.0[2].0,
                )
                .to_array(),
                normal: Vec3::new(v.normal.0[0].0, v.normal.0[1].0, v.normal.0[2].0)
                    .normalize_or(Vec3::Y)
                    .to_array(),
                tangent: [1.0, 0.0, 0.0, 1.0],
                uv: [
                    to_f32(i / 2) / to_f32(n),
                    if i % 2 == 0 { 0.0 } else { 1.0 },
                ],
                color: [1.0; 4],
            })
            .collect();
        let indices: Vec<u32> = part
            .indices
            .iter()
            .flat_map(|i| i.vertices.into_iter().map(u32::from))
            .collect();
        if !vertices.is_empty() && !indices.is_empty() {
            scene.draws.push(Draw {
                vertices,
                indices,
                material: mat,
                mesh: p_idx + 1,
            });
        }
        if let Some(f) = part.vertices.first() {
            push_bb(
                batch,
                v3_cm(f.position.0[0].0, f.position.0[1].0, f.position.0[2].0),
                [0.25, 0.25],
                0.0,
                [0.4, 0.9, 1.0, 0.9],
                None,
                true,
                None,
            );
        }
    }
    Ok((DEFAULT_EFFECT_DURATION, strip.params.0.len()))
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
pub(super) fn eval_uv(
    anim_p: &str,
    seq: usize,
    pmin: u16,
    pspd: f32,
    pmax: f32,
    age: f32,
    ts: Option<&TexScroll>,
    t: f32,
    recs: Option<&Records>,
    c: &mut Caches,
) -> Option<[f32; 4]> {
    let mut rect = if let Some(a) = c.anim(anim_p, recs)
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

fn procedural_uv_atlas() -> Image {
    let size = 64u32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let rgba = if x % 16 == 0 || y % 16 == 0 {
                [255, 255, 255, 255]
            } else if ((x / 16) + (y / 16)).is_multiple_of(2) {
                [80, 190, 255, 255]
            } else {
                [255, 165, 80, 255]
            };
            pixels.extend_from_slice(&rgba);
        }
    }
    Image {
        width: size,
        height: size,
        pixels,
    }
}

fn reference_floor_scene() -> Scene {
    let (mut scene, h, y) = (Scene::default(), 1.5_f32, -0.02_f32);
    scene.materials.push(Material {
        name: Some("effect origin".to_owned()),
        base_color: [0.22, 0.24, 0.28, 1.0],
        alpha: Alpha::Opaque,
        double_sided: true,
        ..Material::default()
    });
    let v = |p: [f32; 3], uv: [f32; 2]| Vertex {
        position: p,
        normal: [0.0, 1.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv,
        color: [1.0; 4],
    };
    scene.draws.push(Draw {
        vertices: vec![
            v([-h, y, -h], [0.0, 0.0]),
            v([h, y, -h], [1.0, 0.0]),
            v([h, y, h], [1.0, 1.0]),
            v([-h, y, h], [0.0, 1.0]),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        material: 0,
        mesh: 0,
    });
    scene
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
