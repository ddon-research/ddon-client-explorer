//! Tracks pool placement offsets matching `ddon_schema::gui::values::Pools`.

use super::{ParamType, PoolKind, PoolRef};
use ddon_client::gui::sections::Sections;
use ddon_client::gui::values::{Horizontal, Value, Vertical};
use rustc_hash::FxHashMap;

pub(super) struct PoolTracker {
    pub(super) init_refs: Vec<PoolRef>,
    pub(super) param_refs: Vec<PoolRef>,
}

impl PoolTracker {
    pub(super) fn compute(sections: &Sections) -> Self {
        let mut tracker = TrackerState::default();
        let init_refs = sections
            .init_params
            .iter()
            .map(|p| tracker.place(p.param_type, &p.value))
            .collect();
        let param_refs = sections
            .params
            .iter()
            .map(|p| tracker.place(p.param_type, &p.value))
            .collect();
        Self {
            init_refs,
            param_refs,
        }
    }
}

#[derive(Default)]
struct TrackerState {
    len8: u32,
    len32: u32,
    len128: u32,
    placed32: FxHashMap<Vec<u8>, u32>,
    placed128: FxHashMap<Vec<u8>, u32>,
}

impl TrackerState {
    fn place(&mut self, param_type: u8, value: &Value) -> PoolRef {
        let pool = ParamType::from_raw(param_type).pool_kind();
        let Some(run) = run_bytes(value) else {
            return PoolRef {
                pool: PoolKind::Inline,
                offset: inline_word(value),
            };
        };
        let len = u32::try_from(run.len()).unwrap_or(0);
        match pool {
            PoolKind::Values8 => {
                let at = self.len8;
                self.len8 = self.len8.saturating_add(len);
                PoolRef { pool, offset: at }
            }
            PoolKind::Values32 => place_dedup(&mut self.len32, &mut self.placed32, pool, run, len),
            PoolKind::Values128 => {
                place_dedup(&mut self.len128, &mut self.placed128, pool, run, len)
            }
            PoolKind::Inline => PoolRef { pool, offset: 0 },
        }
    }
}

fn place_dedup(
    cursor: &mut u32,
    placed: &mut FxHashMap<Vec<u8>, u32>,
    pool: PoolKind,
    run: Vec<u8>,
    len: u32,
) -> PoolRef {
    if !run.is_empty()
        && let Some(&at) = placed.get(&run)
    {
        return PoolRef { pool, offset: at };
    }
    let at = *cursor;
    if !run.is_empty() {
        placed.insert(run, at);
    }
    *cursor = cursor.saturating_add(len);
    PoolRef { pool, offset: at }
}

fn run_bytes(value: &Value) -> Option<Vec<u8>> {
    match value {
        Value::Bools(vs) => Some(vs.iter().map(|b| u8::from(b.0)).collect()),
        Value::Floats(vs) => Some(vs.iter().flat_map(|v| v.0.to_le_bytes()).collect()),
        Value::Ints(vs) => Some(
            vs.iter()
                .flat_map(|v| v.cast_unsigned().to_le_bytes())
                .collect(),
        ),
        Value::Vectors(vs) => Some(
            vs.iter()
                .flat_map(|arr| arr.0.iter().flat_map(|f| f.0.to_le_bytes()))
                .collect(),
        ),
        Value::Inline(_) | Value::ControlPoint(_) | Value::TextLayout(_) => None,
    }
}

fn inline_word(value: &Value) -> u32 {
    match value {
        Value::Inline(w) => *w,
        Value::ControlPoint(cp) => horiz(cp.horizontal) | (vert(cp.vertical) << 2),
        Value::TextLayout(tl) => horiz(tl.horizontal) | (vert(tl.vertical) << 4),
        _ => 0,
    }
}

const fn horiz(h: Horizontal) -> u32 {
    match h {
        Horizontal::Left => 0,
        Horizontal::Center => 1,
        Horizontal::Right => 2,
    }
}

const fn vert(v: Vertical) -> u32 {
    match v {
        Vertical::Top => 0,
        Vertical::Center => 1,
        Vertical::Bottom => 2,
        Vertical::Baseline => 3,
    }
}
