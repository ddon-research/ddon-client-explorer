//! `rEffectList` (`.efl`) particle emitter evaluator for [`super::build_effect_preview`].

use super::{
    DEFAULT_EFFECT_DURATION, ResolvedAssets, eval_curve, eval_fade, eval_uv, hash_seed, kf_col,
    kf_f32, pos_or, push_bb, rgba_of, seed_v3, span_f, to_f32, to_usize, v3_cm,
};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::effect_list::moves::MoveBase;
use ddon_client::effect_list::particles::common::{ParticleDrawCommon, ParticlePrimCommon};
use ddon_client::effect_list::{EffectList, Header as EffectListHeader, Record};
use ddon_client::resolve::Resolver;
use ddon_render::BillboardBatch;
use ddon_render::glam::Vec3;
use std::collections::BTreeMap;

const MAX_PARTICLES: usize = 48;

pub(super) fn parse_efl(bytes: &[u8]) -> Result<EffectListHeader, String> {
    let EffectList::V20120306(hdr) =
        EffectList::read(bytes, Layout::Pc).map_err(|e| e.to_string())?
    else {
        return Err("rEffectList version has no layout here".to_owned());
    };
    Ok(hdr)
}

pub(super) fn collect_efl_assets(
    hdr: &EffectListHeader,
    resolver: &Resolver<'_>,
    assets: &mut ResolvedAssets,
) {
    let by_off: BTreeMap<u32, &Record> = hdr
        .params
        .records
        .iter()
        .map(|p| (p.offset, &p.record))
        .collect();
    for entry in &hdr.params.index {
        let off = entry.particle.offset;
        if let Some(rec) = (off != 0).then(|| by_off.get(&off)).flatten().copied()
            && let Some(p) = extract_efl_part(off, rec)
        {
            assets.resolve_tex(&p.tex, resolver);
            assets.resolve_anim(&p.anim, resolver);
        }
    }
}

pub(super) fn eval_efl(
    hdr: &EffectListHeader,
    assets: &ResolvedAssets,
    t: f32,
    batch: &mut BillboardBatch,
) -> (f32, usize) {
    let fps = pos_or(hdr.base_fps, 60.0).max(1.0);
    let by_off: BTreeMap<u32, &Record> = hdr
        .params
        .records
        .iter()
        .map(|p| (p.offset, &p.record))
        .collect();
    let (mut max_end, count) = (DEFAULT_EFFECT_DURATION * fps, hdr.params.index.len());
    let ctx = EflEvalCtx {
        joints: &hdr.params.joints,
        by_off: &by_off,
        fps,
        t,
        assets,
    };

    for (e_idx, entry) in hdr.params.index.iter().enumerate() {
        let end = emit_efl_entry(e_idx, entry, &ctx, batch);
        max_end = max_end.max(end);
    }

    if batch.is_empty() && hdr.params.records.is_empty() {
        for i in 0..count.max(1) {
            let ph = (t / DEFAULT_EFFECT_DURATION + to_f32(i) * 0.25).fract();
            let x = (to_f32(i) - to_f32(count.saturating_sub(1)) * 0.5) * 0.6;
            let sz = 0.5 + ph * 0.3;
            push_bb(
                batch,
                Vec3::new(x, 0.4 + ph * 0.8, 0.0),
                [sz, sz],
                ph * std::f32::consts::TAU,
                [1.0, 0.75, 0.3, 0.85],
                None,
                true,
                None,
            );
        }
    }
    ((max_end / fps).clamp(0.5, 10.0), count)
}

struct EflEvalCtx<'a> {
    joints: &'a [u32],
    by_off: &'a BTreeMap<u32, &'a Record>,
    fps: f32,
    t: f32,
    assets: &'a ResolvedAssets,
}

fn emit_efl_entry(
    e_idx: usize,
    entry: &ddon_client::effect_list::Index,
    ctx: &EflEvalCtx<'_>,
    batch: &mut BillboardBatch,
) -> f32 {
    let get = |off: u32| (off != 0).then(|| ctx.by_off.get(&off)).flatten().copied();
    let Some(p) =
        get(entry.particle.offset).and_then(|r| extract_efl_part(entry.particle.offset, r))
    else {
        return 0.0;
    };
    let j_off = ctx
        .joints
        .get(usize::from(entry.generator.joint_index))
        .copied();
    let jnt = match j_off.and_then(|o| ctx.by_off.get(&o).copied()) {
        Some(Record::Joint(j)) => Some(j.as_ref()),
        _ => None,
    };
    let gen_rec = match get(entry.generator.offset) {
        Some(Record::Generator(g)) => Some(g.as_ref()),
        _ => None,
    };
    let (life_rec, move_rec) = (get(entry.life.offset), get(entry.moves.offset));
    let (span, wait) = (
        efl_span(life_rec),
        jnt.map_or(0.0, |j| f32::from(j.wait_frame.s)),
    );
    let set_num = gen_rec
        .map_or(1, |g| usize::from(g.set_num.s.max(1)))
        .min(16);
    let (sf, ivf) = gen_rec.map_or((0.0, 0.0), |g| {
        (f32::from(g.set_frame.s), f32::from(g.interval_frame.s))
    });
    let period = if sf > 0.0 {
        sf
    } else if ivf > 0.0 {
        ivf
    } else {
        span.max(1.0)
    };
    let ln = gen_rec.map_or(1usize, |g| usize::from(g.loop_num.s));
    let bursts = if ln == 0 {
        to_usize(
            ((DEFAULT_EFFECT_DURATION * ctx.fps) / period)
                .ceil()
                .clamp(1.0, 16.0),
        )
    } else {
        ln.clamp(1, 16)
    };
    let tex = ctx.assets.tex_slot(&p.tex);
    let orig = jnt.map_or(Vec3::ZERO, |j| {
        v3_cm(j.ofs.0[0].0, j.ofs.0[1].0, j.ofs.0[2].0)
    });
    let esc = gen_rec.map_or(1.0, |g| pos_or(g.particle_scale.s.0, 1.0));
    let rng = gen_rec.map_or(Vec3::ZERO, |g| {
        v3_cm(g.range.0[0].s.0, g.range.0[1].s.0, g.range.0[2].s.0)
    });
    let scroll = match p.scroll.and_then(get) {
        Some(Record::TexScroll(ts)) => Some(ts.as_ref()),
        _ => None,
    };
    let cur_f = ctx.t.max(0.0) * ctx.fps;
    let mut emitted = 0usize;
    let params = BurstParams {
        e_idx,
        entry,
        p: &p,
        life_rec,
        move_rec,
        scroll,
        orig,
        rng,
        esc,
        span,
        set_num,
        tex,
    };
    for b in 0..bursts {
        let age = cur_f - (wait + to_f32(b) * period);
        if age >= 0.0 && age <= span {
            emit_efl_burst(b, age, &params, &mut emitted, ctx, batch);
        }
    }
    wait + period * to_f32(bursts.saturating_sub(1)) + span
}

struct BurstParams<'a> {
    e_idx: usize,
    entry: &'a ddon_client::effect_list::Index,
    p: &'a EflPart,
    life_rec: Option<&'a Record>,
    move_rec: Option<&'a Record>,
    scroll: Option<&'a ddon_client::effect_list::params::TexScroll>,
    orig: Vec3,
    rng: Vec3,
    esc: f32,
    span: f32,
    set_num: usize,
    tex: Option<usize>,
}

fn emit_efl_burst(
    b: usize,
    age: f32,
    bp: &BurstParams<'_>,
    emitted: &mut usize,
    ctx: &EflEvalCtx<'_>,
    batch: &mut BillboardBatch,
) {
    let u = (age / bp.span.max(1.0)).clamp(0.0, 1.0);
    for slot in 0..bp.set_num {
        if *emitted >= MAX_PARTICLES {
            break;
        }
        *emitted += 1;
        let jit = seed_v3(hash_seed(bp.e_idx, b * 64 + slot));
        let pos = bp.orig + bp.rng * jit + eval_efl_move(bp.move_rec, age / ctx.fps, jit);
        let alpha = eval_efl_life(bp.life_rec, bp.entry.life.offset, ctx.by_off, age);
        let skf = kf_f32(ctx.by_off, bp.p.off + u32::from(bp.p.kf_s), age, bp.p.scale);
        let bsz = ((skf + bp.p.scale_add * u) * bp.esc * 0.01).clamp(0.05, 25.0);
        let width =
            bp.p.w
                .map_or(bsz, |(w, wa)| ((w + wa * u) * 0.01).clamp(0.05, 25.0));
        let height =
            bp.p.h
                .map_or(bsz, |(h, ha)| ((h + ha * u) * 0.01).clamp(0.05, 25.0));
        let mut col = kf_col(ctx.by_off, bp.p.off + u32::from(bp.p.kf_c), age, bp.p.color);
        col[3] = (col[3] * alpha).clamp(0.0, 1.0);
        if col[3] <= 0.005 {
            continue;
        }
        let ang = kf_f32(ctx.by_off, bp.p.off + bp.p.kf_a, age, bp.p.ang[0]) + bp.p.ang[1] * u;
        let uv = eval_uv(
            &bp.p.anim,
            bp.p.seq,
            bp.p.pat_min,
            bp.p.pat_spd,
            bp.p.pat_max,
            age,
            bp.scroll,
            ctx.t,
            ctx.assets,
        );
        push_bb(
            batch,
            pos,
            [width, height],
            ang.to_radians(),
            col,
            uv,
            bp.p.add,
            bp.tex,
        );
    }
}

#[derive(Default)]
struct EflPart {
    off: u32,
    tex: String,
    anim: String,
    seq: usize,
    pat_min: u16,
    pat_spd: f32,
    pat_max: f32,
    add: bool,
    color: [f32; 4],
    scale: f32,
    scale_add: f32,
    w: Option<(f32, f32)>,
    h: Option<(f32, f32)>,
    ang: [f32; 2],
    kf_s: u16,
    kf_c: u16,
    kf_a: u32,
    scroll: Option<u32>,
}

fn draw_part(off: u32, dc: &ParticleDrawCommon) -> EflPart {
    EflPart {
        off,
        add: dc.base.word_00.blend_state == 2,
        color: rgba_of(dc.color.0[0]),
        scale: pos_or(dc.base.scale.s.0, 100.0),
        scale_add: dc.base.scale_add.s.0,
        kf_s: dc.base.word_38.keyframe_scale_param_offset,
        kf_c: dc.word_40.keyframe_color_param_offset,
        ..EflPart::default()
    }
}

fn prim_part(off: u32, prim: &ParticlePrimCommon) -> EflPart {
    let mut o = draw_part(off, &prim.base.base);
    o.tex = String::from_utf8_lossy(prim.texture_path.0[0].0.as_bytes()).into_owned();
    o.anim = String::from_utf8_lossy(prim.anim_path.0.as_bytes()).into_owned();
    o.seq = usize::from(prim.base.word_50.seq_no_min);
    o.pat_min = prim.base.word_54.pat_no_min;
    o.pat_spd = prim.base.pat_speed.0;
    o.pat_max = prim.base.pat_no_max.0;
    o
}

fn extract_efl_part(off: u32, rec: &Record) -> Option<EflPart> {
    let prim = match rec {
        Record::ParticleBillboard(b) => Some(&b.base),
        Record::ParticleBillboardStrip(b) => Some(&b.base.base),
        Record::ParticleSizeBillboard(s) => Some(&s.base),
        Record::ParticlePolygon(p) => Some(&p.base),
        Record::ParticleAxisPolygon(a) => Some(&a.base.base),
        Record::ParticleAdhesion(a) => Some(&a.base.base),
        Record::ParticleClothPolygon(c) => Some(&c.base),
        Record::ParticlePolygonStrip(p) => Some(&p.base),
        Record::ParticlePolyline(p) => Some(&p.base),
        Record::ParticleTexline(t) => Some(&t.base),
        Record::ParticleCustom(c) => Some(&c.base),
        _ => None,
    };
    if let Some(p) = prim {
        let mut o = prim_part(off, p);
        match rec {
            Record::ParticleBillboard(b) => {
                o.ang = [b.angle.s.0, b.angle_add.s.0];
                o.kf_a = b.keyframe_angle_param_offset;
            }
            Record::ParticleBillboardStrip(b) => {
                o.ang = [b.base.angle.s.0, b.base.angle_add.s.0];
                o.kf_a = b.base.keyframe_angle_param_offset;
            }
            Record::ParticleSizeBillboard(s) => {
                o.w = Some((pos_or(s.width.s.0, 100.0), s.width_add.s.0));
                o.h = Some((pos_or(s.height.s.0, 100.0), s.height_add.s.0));
                o.ang = [s.angle.s.0, s.angle_add.s.0];
                o.kf_a = s.keyframe_angle_param_offset;
            }
            Record::ParticlePolygon(g) => {
                o.w = Some((pos_or(g.width.s.0, 100.0), g.width_add.s.0));
                o.h = Some((pos_or(g.height.s.0, 100.0), g.height_add.s.0));
                o.ang = [g.rot.0[2].s.0, g.rot_add.0[2].s.0];
                o.scroll =
                    (g.tex_scroll_param_offset != 0).then_some(off + g.tex_scroll_param_offset);
            }
            Record::ParticleAxisPolygon(a) => {
                o.w = Some((pos_or(a.base.width.s.0, 100.0), 0.0));
                o.h = Some((pos_or(a.base.height.s.0, 100.0), 0.0));
            }
            Record::ParticleAdhesion(a) => {
                o.w = Some((pos_or(a.base.width.s.0, 100.0), 0.0));
                o.h = Some((pos_or(a.base.height.s.0, 100.0), 0.0));
            }
            Record::ParticlePolygonStrip(s) => o.w = Some((pos_or(s.width.s.0, 100.0), 0.0)),
            Record::ParticlePolyline(pl) => {
                let s = pl.word_1ac.tex_scroll_param_offset;
                o.scroll = (s != 0).then_some(off + u32::from(s));
            }
            _ => {}
        }
        return Some(o);
    }
    Some(match rec {
        Record::ParticleMassBillboard(m) => {
            let mut p = draw_part(off, &m.base.base);
            p.tex = String::from_utf8_lossy(m.base_map_path.0.as_bytes()).into_owned();
            p.anim = String::from_utf8_lossy(m.anim_path.0.as_bytes()).into_owned();
            p
        }
        Record::ParticleNodeBillboard(n) => {
            let mut p = draw_part(off, &n.base.base.base);
            p.tex = String::from_utf8_lossy(n.base.base_map_path.0.as_bytes()).into_owned();
            p.anim = String::from_utf8_lossy(n.base.anim_path.0.as_bytes()).into_owned();
            p
        }
        Record::ParticleLine(l) => draw_part(off, &l.base),
        Record::ParticlePoint(p) => draw_part(off, &p.base),
        _ => return None,
    })
}

fn efl_span(life: Option<&Record>) -> f32 {
    match life {
        Some(Record::LifeFrame(l)) => span_f(l.appear_frame.s, l.keep_frame.s, l.vanish_frame.s),
        Some(Record::LifeHideframe(l)) => span_f(
            l.base.appear_frame.s,
            l.base.keep_frame.s,
            l.base.vanish_frame.s,
        ),
        Some(Record::LifeKeyframe(l)) => f32::from(l.vanish_frame.s.max(30)),
        Some(Record::LifeCurveframe(l)) => span_f(l.life_rate_frame.s, 0, l.vanish_frame.s),
        _ => 60.0,
    }
}

fn eval_efl_life(
    life: Option<&Record>,
    off: u32,
    by_off: &BTreeMap<u32, &Record>,
    age: f32,
) -> f32 {
    match life {
        Some(Record::LifeFrame(l)) => {
            eval_fade(l.appear_frame.s, l.keep_frame.s, l.vanish_frame.s, age)
        }
        Some(Record::LifeHideframe(l)) => eval_fade(
            l.base.appear_frame.s,
            l.base.keep_frame.s,
            l.base.vanish_frame.s,
            age,
        ),
        Some(Record::LifeKeyframe(l)) => {
            kf_f32(by_off, off + l.keyframe_life_rate_param_offset, age, 1.0).clamp(0.0, 1.0)
        }
        Some(Record::LifeCurveframe(l)) => {
            let sp = span_f(l.life_rate_frame.s, 0, l.vanish_frame.s);
            eval_curve(&l.life_rate_curve, (age / sp).clamp(0.0, 1.0)).clamp(0.0, 1.0)
        }
        _ => (1.0 - (age / 60.0).clamp(0.0, 1.0) * 0.5).clamp(0.0, 1.0),
    }
}

fn eval_efl_move(move_rec: Option<&Record>, age_s: f32, jit: Vec3) -> Vec3 {
    let integrate = |b: &MoveBase, accel: f32| -> Vec3 {
        let (rx, ry) = (b.rot.0[0].s.0, b.rot.0[1].s.0);
        let dir = Vec3::new(
            ry.sin() + jit.x * 0.35,
            rx.cos().abs().max(0.25),
            ry.cos() + jit.z * 0.35,
        )
        .normalize_or(Vec3::Y);
        let spd = (b.speed.s.0 * 0.01).clamp(-10.0, 10.0);
        let grav = (b.gravity.s.0 * 0.01).clamp(-20.0, 20.0);
        let acc = (accel * 0.01).clamp(-20.0, 20.0);
        dir * (spd * age_s + 0.5 * acc * age_s * age_s) + Vec3::Y * (-0.5 * grav * age_s * age_s)
    };
    match move_rec {
        Some(Record::MoveAdd(m)) => integrate(&m.base, m.acceleration.s.0),
        Some(Record::MoveMul(m)) => integrate(&m.base, 0.0),
        Some(Record::MoveSpin(sp)) => {
            let r = (sp.circle_radius.s.0 * 0.01).clamp(0.05, 10.0);
            let ang = sp.circle_angle.s.0.to_radians()
                + sp.circle_angle_add.s.0.to_radians() * age_s * 60.0;
            Vec3::new(ang.cos() * r, age_s * 0.5, ang.sin() * r)
        }
        _ => Vec3::ZERO,
    }
}
