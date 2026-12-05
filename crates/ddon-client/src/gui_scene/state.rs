//! A node's properties in a state: its init parameters, then its sequence's, then each keyed
//! parameter's value at the frame, as `nGUI::initProperty` sets them and the sequence's play
//! interpolates them.
//!
//! A value is read where `rGUI::setData` points it ([`Value`]): the 32-bit pool for the
//! integers, floats and ids (a `PARAM_TYPE_FLOAT` read as a float), the 8-bit pool for a
//! bool, the 128-bit pool for a vector, the word itself for `INIT_INT` and `INIT_BOOL`. A
//! keyed parameter's values are its keys' run in the pool from its `valueOffset`, one value
//! each.

use super::curve::{HermiteCurve, ease_in, ease_out, hermite};
use crate::gui::records::{InitParam, Key, Param};
use crate::gui::sections::Sections;
use crate::gui::values::{ControlPoint, Horizontal, Value, Vertical};
use std::collections::BTreeMap;

/// `nGUI::PARAM_TYPE_FLOAT`.
const FLOAT: u8 = 2;
/// `nGUI::PARAM_TYPE_BOOL`.
const BOOL: u8 = 3;
/// `nGUI::KEY::MODE_OFFSET`.
const MODE_OFFSET: u8 = 1;
/// `nGUI::KEY::MODE_OFFSET_F`.
const MODE_OFFSET_F: u8 = 4;
/// `nGUI::KEY::MODE_HERMITE`.
const MODE_HERMITE: u8 = 5;
/// `nGUI::KEY::MODE_EASEIN`.
const MODE_EASEIN: u8 = 6;
/// `nGUI::KEY::MODE_EASEOUT`.
const MODE_EASEOUT: u8 = 7;
/// `nGUI::KEY::MODE_HERMITE2`.
const MODE_HERMITE2: u8 = 8;
/// The modes interpolated toward the next key: `LINEAR`, `HERMITE`, `EASEIN`, `EASEOUT` and
/// `HERMITE2`; `CONSTANT` and `TRIGGER` hold.
const INTERPOLATED: [u8; 5] = [3, MODE_HERMITE, MODE_EASEIN, MODE_EASEOUT, MODE_HERMITE2];

/// A property's value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    /// An integer, a bool or an id.
    Int(i64),
    /// A float.
    Float(f32),
    /// A vector of four floats: a colour, a size, a rectangle.
    Vector([f32; 4]),
}

impl Prop {
    /// The value as a float: an integer converted.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a property's integer is a small count or id"
    )]
    pub const fn float(self) -> Option<f32> {
        match self {
            Self::Float(value) => Some(value),
            Self::Int(value) => Some(value as f32),
            Self::Vector(_) => None,
        }
    }

    /// The value as an integer, `None` for a float or a vector.
    pub const fn int(self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(value),
            Self::Float(_) | Self::Vector(_) => None,
        }
    }

    /// The value as a vector, `None` otherwise.
    pub const fn vector(self) -> Option<[f32; 4]> {
        match self {
            Self::Vector(value) => Some(value),
            Self::Float(_) | Self::Int(_) => None,
        }
    }
}

/// A node's properties by name, each with the order it was last set in.
#[derive(Clone, Debug, Default)]
pub struct Props {
    values: BTreeMap<String, (Prop, usize)>,
    set: usize,
}

impl Props {
    /// The value of the property `name`.
    pub fn get(&self, name: &str) -> Option<Prop> {
        self.values.get(name).map(|(value, _)| *value)
    }

    /// The property `name` as a float, `default` where it is unset.
    pub fn float(&self, name: &str, default: f32) -> f32 {
        self.get(name).and_then(Prop::float).unwrap_or(default)
    }

    /// The property `name` as an integer, `default` where it is unset.
    pub fn int(&self, name: &str, default: i64) -> i64 {
        self.get(name).and_then(Prop::int).unwrap_or(default)
    }

    /// The properties whose name starts with `prefix`, in the order they were set.
    pub fn in_set_order(&self, prefix: &str) -> Vec<(&str, Prop)> {
        let mut found: Vec<_> = self
            .values
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, (value, order))| (*order, name.as_str(), *value))
            .collect();
        found.sort_by_key(|(order, _, _)| *order);
        found
            .into_iter()
            .map(|(_, name, value)| (name, value))
            .collect()
    }

    /// Sets `name` to `value`, after every value set before it.
    pub fn set(&mut self, name: &str, value: Prop) {
        self.set += 1;
        self.values.insert(name.to_owned(), (value, self.set));
    }
}

/// What reading a node's state met that the drawing does not read: a key mode past
/// `nGUI::KEY::MODE`'s, a curve outside the extend data.
#[derive(Clone, Debug, Default)]
pub struct Unread(pub Vec<String>);

/// Sets each of `params` on `props`, in order.
pub fn apply_init(sections: &Sections, params: &[InitParam], props: &mut Props) {
    for param in params {
        let Some(name) = sections.string(param.prop_name_offset) else {
            continue;
        };
        if let Some(value) = value_at(sections, param.param_type, param.value, 0) {
            props.set(&String::from_utf8_lossy(name), value);
        }
    }
}

/// Sets each of `params` on `props` at `frame`, listing in `unread` each key mode drawn at its
/// linear value or held.
pub fn apply_keyed(
    sections: &Sections,
    params: &[Param],
    frame: f32,
    props: &mut Props,
    unread: &mut Unread,
) {
    for param in params {
        let Some(name) = sections.string(param.prop_name_offset) else {
            continue;
        };
        let first = usize::try_from(param.frame_offset).unwrap_or(usize::MAX);
        let keys = sections
            .keys
            .get(first..first.saturating_add(usize::from(param.key_num)))
            .unwrap_or_default();
        if let Some(value) = keyed(sections, param, keys, frame, unread) {
            props.set(&String::from_utf8_lossy(name), value);
        }
    }
}

/// A keyed parameter's value at `frame`, as `nGUI::playProperty` sets it.
///
/// The current key is the last whose frame is at most the frame's whole part, the first where
/// none is; past the last key, or in a mode that holds, its value. Between it and the next, by
/// its mode: `LINEAR` interpolates; `HERMITE` is a cubic through the keys around it (linear for
/// an integer); `EASEIN` and `EASEOUT` weigh by a quarter sine; `HERMITE2` by the key's
/// [`HermiteCurve`] (an integer is left unset); `OFFSET` and `OFFSET_F` add the frames past the
/// key to its value. A `BOOL` is held.
fn keyed(
    sections: &Sections,
    param: &Param,
    keys: &[Key],
    frame: f32,
    unread: &mut Unread,
) -> Option<Prop> {
    let value = |at: usize| value_at(sections, param.param_type, param.value, at);
    let whole = frame.max(0.0).floor();
    let current = keys
        .iter()
        .rposition(|key| key_frame(key) <= whole)
        .unwrap_or(0);
    let key = keys.get(current)?;
    let mode = key.mode;
    let since = frame - key_frame(key);
    if mode == MODE_OFFSET || mode == MODE_OFFSET_F {
        return value(current).map(|value| offset(value, since));
    }
    let Some(next) = keys.get(current + 1) else {
        return value(current);
    };
    if param.param_type == BOOL || !INTERPOLATED.contains(&mode) {
        if mode > MODE_HERMITE2 {
            unread.0.push(format!("key mode {mode}"));
        }
        return value(current);
    }
    let span = key_frame(next) - key_frame(key);
    let t = if span == 0.0 { 0.0 } else { since / span };
    let (from, to) = (value(current)?, value(current + 1)?);
    let integer = matches!(from, Prop::Int(_));
    let weight = match mode {
        MODE_EASEIN => ease_in(t),
        MODE_EASEOUT => ease_out(t),
        MODE_HERMITE2 if integer => return None,
        MODE_HERMITE2 => {
            let curve = usize::try_from(key.curve_offset)
                .ok()
                .and_then(|at| sections.extend_data.get(at..))
                .and_then(HermiteCurve::read);
            let Some(curve) = curve else {
                unread
                    .0
                    .push("a HERMITE2 key's curve outside the extend data".to_owned());
                return Some(from);
            };
            curve.value(t)
        }
        MODE_HERMITE if !integer => {
            let before = value(current.saturating_sub(1))?;
            let after = if current + 2 < keys.len() {
                value(current + 2)?
            } else {
                to
            };
            return Some(lanes([before, from, to, after], |[b, f, x, a]| {
                hermite(b, f, x, a, t)
            }));
        }
        _ => t,
    };
    Some(lerp(from, to, weight))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a key's frame is 24 bits, exact in a float"
)]
fn key_frame(key: &Key) -> f32 {
    key.frame as f32
}

/// `value` plus the `frames` past its key: an integer by the whole frames, a float and each
/// lane of a vector by the frames.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a frame count is far inside an i64"
)]
fn offset(value: Prop, frames: f32) -> Prop {
    match value {
        Prop::Int(value) => Prop::Int(value + frames.floor() as i64),
        Prop::Float(value) => Prop::Float(value + frames),
        Prop::Vector(value) => Prop::Vector(value.map(|lane| lane + frames)),
    }
}

/// `a` to `b` at weight `t`, `(1 - t)·a + t·b`: floats and vectors, and an integer truncated
/// toward zero.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "a property's integer is a small count or id"
)]
fn lerp(a: Prop, b: Prop, t: f32) -> Prop {
    match (a, b) {
        (Prop::Float(a), Prop::Float(b)) => Prop::Float((1.0 - t).mul_add(a, t * b)),
        (Prop::Vector(a), Prop::Vector(b)) => Prop::Vector(std::array::from_fn(|at| {
            (1.0 - t).mul_add(a[at], t * b[at])
        })),
        (Prop::Int(a), Prop::Int(b)) => Prop::Int((1.0 - t).mul_add(a as f32, t * b as f32) as i64),
        _ => a,
    }
}

/// `curve` over four values lane by lane: floats as one lane, vectors as four; the second
/// value where they differ in kind.
fn lanes(values: [Prop; 4], curve: impl Fn([f32; 4]) -> f32) -> Prop {
    match values {
        [
            Prop::Float(a),
            Prop::Float(b),
            Prop::Float(c),
            Prop::Float(d),
        ] => Prop::Float(curve([a, b, c, d])),
        [
            Prop::Vector(a),
            Prop::Vector(b),
            Prop::Vector(c),
            Prop::Vector(d),
        ] => Prop::Vector(std::array::from_fn(|at| {
            curve([a[at], b[at], c[at], d[at]])
        })),
        [_, from, ..] => from,
    }
}

/// The `at`th value of a parameter of type `param_type` whose value is `value`.
fn value_at(sections: &Sections, param_type: u8, value: Value, at: usize) -> Option<Prop> {
    let offset = |base: u32, width: usize| {
        usize::try_from(base)
            .ok()?
            .checked_add(at.checked_mul(width)?)
    };
    match value {
        Value::Pool8(base) => sections
            .values8
            .get(offset(base, 1)?)
            .map(|byte| Prop::Int(i64::from(*byte))),
        Value::Pool32(base) => {
            let start = offset(base, 4)?;
            let bytes = *sections
                .values32
                .get(start..start + 4)?
                .first_chunk::<4>()?;
            Some(if param_type == FLOAT {
                Prop::Float(f32::from_le_bytes(bytes))
            } else {
                Prop::Int(i64::from(i32::from_le_bytes(bytes)))
            })
        }
        Value::Pool128(base) => {
            let start = offset(base, 16)?;
            let bytes = sections.values128.get(start..start + 16)?;
            let mut vector = [0.0; 4];
            for (lane, chunk) in vector.iter_mut().zip(bytes.as_chunks::<4>().0) {
                *lane = f32::from_le_bytes(*chunk);
            }
            Some(Prop::Vector(vector))
        }
        Value::Inline(word) => Some(Prop::Int(i64::from(word.cast_signed()))),
        Value::ControlPoint(point) => Some(Prop::Int(control_point_word(point))),
        Value::TextLayout(layout) => Some(Prop::Int(
            horizontal(layout.horizontal) | (vertical(layout.vertical) << 4),
        )),
    }
}

/// `cGUIObj2D::mControlPoint`'s word: the horizontal in bits 0-1, the vertical in bits 2-3.
fn control_point_word(point: ControlPoint) -> i64 {
    horizontal(point.horizontal) | (vertical(point.vertical) << 2)
}

const fn horizontal(value: Horizontal) -> i64 {
    match value {
        Horizontal::Left => 0,
        Horizontal::Center => 1,
        Horizontal::Right => 2,
    }
}

const fn vertical(value: Vertical) -> i64 {
    match value {
        Vertical::Top => 0,
        Vertical::Center => 1,
        Vertical::Bottom => 2,
        Vertical::Baseline => 3,
    }
}
