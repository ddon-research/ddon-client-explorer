//! A node's properties in a state: its init parameters, then its sequence's, then each keyed
//! parameter's value at the frame, as `nGUI::initProperty` sets them and the sequence's play
//! interpolates them.
//!
//! A value is read where `rGUI::setData` points it ([`Value`]): the 32-bit pool for the
//! integers, floats and ids (a `PARAM_TYPE_FLOAT` read as a float), the 8-bit pool for a
//! bool, the 128-bit pool for a vector, the word itself for `INIT_INT` and `INIT_BOOL`. A
//! keyed parameter's values are its keys' run in the pool from its `valueOffset`, one value
//! each.

use crate::gui::records::{InitParam, Key, Param};
use crate::gui::sections::Sections;
use crate::gui::values::{ControlPoint, Horizontal, Value, Vertical};
use std::collections::BTreeMap;

/// `nGUI::PARAM_TYPE_FLOAT`.
const FLOAT: u8 = 2;
/// `nGUI::KEY::MODE_CONSTANT`.
const MODE_CONSTANT: u8 = 0;
/// `nGUI::KEY::MODE_TRIGGER`.
const MODE_TRIGGER: u8 = 2;
/// `nGUI::KEY::MODE_LINEAR`.
const MODE_LINEAR: u8 = 3;
/// `nGUI::KEY::MODE`'s names, by value.
const MODE_NAMES: [&str; 9] = [
    "CONSTANT", "OFFSET", "TRIGGER", "LINEAR", "OFFSET_F", "HERMITE", "EASEIN", "EASEOUT",
    "HERMITE2",
];
/// The modes interpolated between their keys: `MODE_HERMITE`, `MODE_EASEIN`, `MODE_EASEOUT` and
/// `MODE_HERMITE2` are drawn at their linear value and listed as unread.
const CURVED: [u8; 4] = [5, 6, 7, 8];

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

/// What reading a node's state met that the drawing does not read: a key mode, by name.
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

/// A keyed parameter's value at `frame`: held before its first key and after its last; between
/// two keys interpolated by the earlier key's mode.
fn keyed(
    sections: &Sections,
    param: &Param,
    keys: &[Key],
    frame: f32,
    unread: &mut Unread,
) -> Option<Prop> {
    let value = |at: usize| value_at(sections, param.param_type, param.value, at);
    let Some(last) = keys.iter().rposition(|key| key_frame(key) <= frame) else {
        return value(0);
    };
    let key = keys.get(last)?;
    let Some(next) = keys.get(last + 1) else {
        return value(last);
    };
    let mode = key.mode;
    if mode == MODE_CONSTANT || mode == MODE_TRIGGER {
        return value(last);
    }
    if mode != MODE_LINEAR {
        let name = MODE_NAMES.get(usize::from(mode)).map_or_else(
            || format!("key mode {mode}"),
            |name| format!("key mode {name}"),
        );
        unread.0.push(name);
        if !CURVED.contains(&mode) {
            return value(last);
        }
    }
    let span = key_frame(next) - key_frame(key);
    let t = if span > 0.0 {
        (frame - key_frame(key)) / span
    } else {
        0.0
    };
    Some(lerp(value(last)?, value(last + 1)?, t))
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a key's frame is 24 bits, exact in a float"
)]
fn key_frame(key: &Key) -> f32 {
    key.frame as f32
}

/// `a` to `b` at `t`: floats and vectors interpolated, an integer held at `a`.
fn lerp(a: Prop, b: Prop, t: f32) -> Prop {
    match (a, b) {
        (Prop::Float(a), Prop::Float(b)) => Prop::Float((b - a).mul_add(t, a)),
        (Prop::Vector(a), Prop::Vector(b)) => {
            Prop::Vector(std::array::from_fn(|at| (b[at] - a[at]).mul_add(t, a[at])))
        }
        _ => a,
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
