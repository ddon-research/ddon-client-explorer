//! Cached parsed effect assets and pre-decoded texture/animation resources loaded once per
//! record so frame evaluation is pure in-memory math.

use super::{
    DEFAULT_EFFECT_DURATION, efl, eval_curve, eval_fade, eval_uv, hash_seed, lerp4, pos_or,
    push_bb, rgba_of, sample_kf, seed_v3, span_f, to_f32, to_usize, v3_cm,
};
use crate::content::Records;
use crate::handlers::resource_key_of;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::effect_2d::{
    Effect2D, GeneratorRecord, Header as Effect2dHeader, Life as E2dLife, MoveRecord as E2dMove,
    Particle as E2dParticle,
};
use ddon_client::effect_anim::{Anim, EffectAnim};
use ddon_client::effect_list::Header as EffectListHeader;
use ddon_client::effect_provider::{EffectProvider, Info as EffectProviderInfo};
use ddon_client::effect_strip::{EffectStrip, Strip};
use ddon_client::resolve::Resolver;
use ddon_client::texture::Texture;
use ddon_export::texture::{Coverage, Pixels, image_of};
use ddon_render::glam::Vec3;
use ddon_render::{
    Alpha, BillboardBatch, BlendMode, DepthState, Draw, Image, Material, Scene, TechniqueFamily,
    TechniqueKind, Vertex,
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Default, Clone)]
pub(super) struct ResolvedAssets {
    textures: Arc<Vec<Image>>,
    texture_slots: BTreeMap<String, usize>,
    texture_gen: u64,
    anims: BTreeMap<String, Anim>,
}

impl ResolvedAssets {
    pub(super) fn resolve_tex(&mut self, path: &str, resolver: &Resolver<'_>) {
        let p = path.trim();
        if p.is_empty() || self.texture_slots.contains_key(p) {
            return;
        }
        let Some(key) = resource_key_of("rTexture", p) else {
            return;
        };
        let Ok(bytes) = resolver.read_content(&key).bytes else {
            return;
        };
        let Ok(tex) = Texture::read(&bytes, Layout::Pc) else {
            return;
        };
        let Ok(img) = image_of(&tex) else {
            return;
        };
        let Ok((_, mut lyr)) = Pixels::decode_mip(img, Layout::Pc, 0, Coverage::Colour) else {
            return;
        };
        let Some(rgba) = lyr.drain(..).next() else {
            return;
        };
        let textures = Arc::make_mut(&mut self.textures);
        let slot = textures.len();
        textures.push(Image {
            width: rgba.width(),
            height: rgba.height(),
            pixels: rgba.into_raw(),
        });
        self.texture_slots.insert(p.to_owned(), slot);
        self.texture_gen = BillboardBatch::next_texture_gen();
    }

    pub(super) fn resolve_anim(&mut self, path: &str, resolver: &Resolver<'_>) {
        let p = path.trim();
        if p.is_empty() || self.anims.contains_key(p) {
            return;
        }
        let Some(key) = resource_key_of("rEffectAnim", p) else {
            return;
        };
        let Ok(bytes) = resolver.read_content(&key).bytes else {
            return;
        };
        let Ok(EffectAnim::V20120224(anim)) = EffectAnim::read(&bytes, Layout::Pc) else {
            return;
        };
        self.anims.insert(p.to_owned(), anim);
    }

    pub(super) fn tex_slot(&self, path: &str) -> Option<usize> {
        let p = path.trim();
        (!p.is_empty())
            .then(|| self.texture_slots.get(p).copied())
            .flatten()
    }

    pub(super) fn anim(&self, path: &str) -> Option<&Anim> {
        let p = path.trim();
        (!p.is_empty()).then(|| self.anims.get(p)).flatten()
    }
}

#[derive(Debug, Clone)]
enum EffectKind {
    List(EffectListHeader),
    Provider {
        info: EffectProviderInfo,
        efls: BTreeMap<String, EffectListHeader>,
        e2ds: BTreeMap<String, Effect2dHeader>,
    },
    Anim(Anim),
    TwoD(Effect2dHeader),
    Strip(Strip),
}

#[derive(Debug, Clone)]
pub(super) struct EffectAsset {
    kind: EffectKind,
    assets: ResolvedAssets,
}

impl EffectAsset {
    pub(super) fn parse(class: &str, bytes: &[u8]) -> Result<Self, String> {
        let mut assets = ResolvedAssets::default();
        let kind = match class {
            "rEffectList" => EffectKind::List(efl::parse_efl(bytes)?),
            "rEffectProvider" => {
                let epv = EffectProvider::read(bytes, Layout::Pc).map_err(|e| e.to_string())?;
                let Some(info) = epv.to_info() else {
                    return Err("rEffectProvider version has no layout here".to_owned());
                };
                EffectKind::Provider {
                    info: info.into_owned(),
                    efls: BTreeMap::new(),
                    e2ds: BTreeMap::new(),
                }
            }
            "rEffectAnim" => {
                let EffectAnim::V20120224(anim) =
                    EffectAnim::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
                else {
                    return Err("rEffectAnim version has no layout here".to_owned());
                };
                if !anim.sequences.is_empty() {
                    assets.textures = Arc::new(vec![procedural_uv_atlas()]);
                    assets.texture_gen = BillboardBatch::next_texture_gen();
                }
                EffectKind::Anim(anim)
            }
            "rEffect2D" => EffectKind::TwoD(parse_e2d(bytes)?),
            "rEffectStrip" => {
                let EffectStrip::V20080912(strip) =
                    EffectStrip::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
                else {
                    return Err("rEffectStrip version has no layout here".to_owned());
                };
                EffectKind::Strip(strip)
            }
            other => return Err(format!("unsupported 3D effect class {other}")),
        };
        Ok(Self { kind, assets })
    }

    pub(super) fn resolve_records(&mut self, records: &Records) {
        let resolver = records.resolver();
        match &mut self.kind {
            EffectKind::List(hdr) => efl::collect_efl_assets(hdr, &resolver, &mut self.assets),
            EffectKind::Provider { info, efls, e2ds } => {
                resolve_epv_links(info, &resolver, efls, e2ds, &mut self.assets);
            }
            EffectKind::TwoD(hdr) => collect_e2d_assets(hdr, &resolver, &mut self.assets),
            EffectKind::Anim(_) | EffectKind::Strip(_) => {}
        }
    }

    pub(super) fn scene(&self, t: f32) -> Scene {
        let mut scene = reference_floor_scene();
        if let EffectKind::Strip(strip) = &self.kind {
            populate_strip_scene(strip, t, &mut scene);
        }
        scene
    }

    pub(super) fn evaluate(&self, t: f32) -> (BillboardBatch, f32, usize) {
        let mut batch = BillboardBatch::with_textures(
            Arc::clone(&self.assets.textures),
            self.assets.texture_gen,
        );
        let (duration, count) = match &self.kind {
            EffectKind::List(hdr) => efl::eval_efl(hdr, &self.assets, t, &mut batch),
            EffectKind::Provider { info, efls, e2ds } => {
                eval_epv(info, efls, e2ds, &self.assets, t, &mut batch)
            }
            EffectKind::Anim(anim) => eval_ean(anim, t, &mut batch),
            EffectKind::TwoD(hdr) => eval_e2d(hdr, &self.assets, t, &mut batch),
            EffectKind::Strip(strip) => eval_efs(strip, &mut batch),
        };
        (batch, duration, count)
    }
}

fn parse_e2d(bytes: &[u8]) -> Result<Effect2dHeader, String> {
    let Effect2D::V20120306(hdr) = Effect2D::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffect2D version has no layout here".to_owned());
    };
    Ok(hdr)
}

fn collect_e2d_assets(hdr: &Effect2dHeader, resolver: &Resolver<'_>, assets: &mut ResolvedAssets) {
    for entry in &hdr.params.entries {
        if let E2dParticle::Sprite(sp) = &entry.particle {
            assets.resolve_tex(
                &String::from_utf8_lossy(sp.fields.texture_path[0].0.as_bytes()),
                resolver,
            );
            assets.resolve_anim(
                &String::from_utf8_lossy(sp.fields.anim_path.0.as_bytes()),
                resolver,
            );
        }
    }
}

fn resolve_epv_links(
    info: &EffectProviderInfo,
    resolver: &Resolver<'_>,
    efls: &mut BTreeMap<String, EffectListHeader>,
    e2ds: &mut BTreeMap<String, Effect2dHeader>,
    assets: &mut ResolvedAssets,
) {
    for elem in info.effect_indices.0.iter().flat_map(|g| &g.elements.0) {
        let mut resolved = false;
        for lp in &elem.effect_lists.0 {
            let p = String::from_utf8_lossy(lp.as_bytes()).into_owned();
            if efls.contains_key(&p) {
                resolved = true;
                continue;
            }
            if let Some(key) = resource_key_of("rEffectList", &p)
                && let Ok(bytes) = resolver.read_content(&key).bytes
                && let Ok(hdr) = efl::parse_efl(&bytes)
            {
                efl::collect_efl_assets(&hdr, resolver, assets);
                efls.insert(p, hdr);
                resolved = true;
            }
        }
        let e2p = String::from_utf8_lossy(elem.effect_2d.as_bytes()).into_owned();
        if !resolved
            && !e2ds.contains_key(&e2p)
            && let Some(key) = resource_key_of("rEffect2D", &e2p)
            && let Ok(bytes) = resolver.read_content(&key).bytes
            && let Ok(hdr) = parse_e2d(&bytes)
        {
            collect_e2d_assets(&hdr, resolver, assets);
            e2ds.insert(e2p, hdr);
        }
    }
}

fn eval_epv(
    info: &EffectProviderInfo,
    efls: &BTreeMap<String, EffectListHeader>,
    e2ds: &BTreeMap<String, Effect2dHeader>,
    assets: &ResolvedAssets,
    t: f32,
    batch: &mut BillboardBatch,
) -> (f32, usize) {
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
        for lp in &elem.effect_lists.0 {
            let p = String::from_utf8_lossy(lp.as_bytes());
            if let Some(hdr) = efls.get(p.as_ref()) {
                let at = batch.billboards.len();
                let (dur, _) = efl::eval_efl(hdr, assets, t, batch);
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
        if !resolved && let Some(hdr) = e2ds.get(e2p.as_ref()) {
            let at = batch.billboards.len();
            let (dur, _) = eval_e2d(hdr, assets, t, batch);
            max_dur = max_dur.max(dur);
            for bb in &mut batch.billboards[at..] {
                bb.position = pos + bb.position * sc;
            }
            resolved = true;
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
    (max_dur, count)
}

fn eval_ean(anim: &Anim, t: f32, batch: &mut BillboardBatch) -> (f32, usize) {
    let max_p = anim
        .sequences
        .iter()
        .map(|s| s.pats.len())
        .max()
        .unwrap_or(1)
        .max(1);
    let dur = (to_f32(max_p) / 15.0).max(0.5);
    let tex = (!anim.sequences.is_empty()).then_some(0);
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
    (dur, anim.sequences.len())
}

fn eval_e2d(
    hdr: &Effect2dHeader,
    assets: &ResolvedAssets,
    t: f32,
    batch: &mut BillboardBatch,
) -> (f32, usize) {
    let fps = pos_or(hdr.base_fps.0, 60.0).max(1.0);
    let mut max_f = DEFAULT_EFFECT_DURATION * fps;
    for (idx, entry) in hdr.params.entries.iter().enumerate() {
        let span = emit_e2d_entry(idx, entry, fps, t, assets, batch);
        max_f = max_f.max(span);
    }
    ((max_f / fps).clamp(0.5, 10.0), hdr.params.entries.len())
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
    assets: &ResolvedAssets,
    batch: &mut BillboardBatch,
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
    let tex = assets.tex_slot(&String::from_utf8_lossy(
        sp.fields.texture_path[0].0.as_bytes(),
    ));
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
        assets,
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

fn populate_strip_scene(strip: &Strip, t: f32, scene: &mut Scene) {
    scene.materials.push(Material {
        name: Some("effect strip".to_owned()),
        base_color: [0.35, 0.85, 1.0, 0.75],
        alpha: Alpha::Blend,
        blend_mode: BlendMode::AlphaBlend,
        depth: DepthState {
            test: true,
            write: false,
        },
        double_sided: true,
        technique_family: TechniqueFamily::Vfx,
        technique_kind: TechniqueKind::Particle,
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
                uv1: [0.0, 0.0],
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
                ..Draw::default()
            });
        }
    }
}

fn eval_efs(strip: &Strip, batch: &mut BillboardBatch) -> (f32, usize) {
    for part in &strip.params.0 {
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
    (DEFAULT_EFFECT_DURATION, strip.params.0.len())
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
        uv1: [0.0, 0.0],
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
        ..Draw::default()
    });
    scene
}
