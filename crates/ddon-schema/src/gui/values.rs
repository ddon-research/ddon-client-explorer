//! A parameter's values as `rGUI::setData` resolves them: by the parameter's type, a run in one
//! of the value pools, or the word itself for the types outside its switch. The two layout
//! words a screen sets most, an object's `ControlPoint` and a message's text `Layout`, are read
//! as their two alignments.
//!
//! The pools are derived: the writer places each parameter's run, the initial parameters'
//! first and then the animated parameters', a value a key ([`Pools`]). The 8-bit pool gives
//! every run its own place; the 32-bit and 128-bit pools give a run equal to one placed before
//! it that one's place, and an empty run the pool's end. Each pool is then filled with zeros
//! to a multiple of 16 bytes. Every one of the client's 484 files gives its pools and every
//! parameter's place back this way.

use crate::Error;
use crate::core::model;
use crate::tbl2::types::{Array, Bool, F32};
use std::collections::HashMap;

/// `nGUI::PARAM_TYPE_FLOAT`: a value in the 32-bit pool, a float.
pub(crate) const FLOAT: u8 = 2;
/// `nGUI::PARAM_TYPE_BOOL`: a value in the 8-bit pool.
const BOOL: u8 = 3;
/// `nGUI::PARAM_TYPE_VECTOR`: a value in the 128-bit pool.
const VECTOR: u8 = 4;
/// The types `setData` resolves into the 32-bit pool: `PARAM_TYPE_INT`, `FLOAT`, `STRING`
/// (whose 32-bit value is the string's offset in the string pool), `TEXTURE`, `FONT`,
/// `MESSAGE`, `VARIABLE`, `ANIMATION`, `EVENT`, `GUIRESOURCE`, `FONT_FILTER`, `SEQUENCE` and
/// `GENERALRESOURCE`.
const POOL32: [u8; 13] = [1, 2, 6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 19];
/// `nGUI::PARAM_TYPE_STRING`.
pub(crate) const STRING: u8 = 6;
/// `nGUI::PARAM_TYPE_INIT_INT`: the value itself, a signed word.
const INIT_INT: u8 = 18;
/// The pools' alignment.
const ALIGN: usize = 16;

/// The values of a parameter: what `setData` points `pValue` (`INIT_PARAM`) or `keyValue`
/// (`PARAM`) at, by the parameter's `paramType`, one a key.
#[model]
#[derive(Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// `PARAM_TYPE_BOOL`'s values, in the 8-bit pool.
    Bools(Vec<Bool>),
    /// `PARAM_TYPE_FLOAT`'s values, in the 32-bit pool.
    Floats(Vec<F32>),
    /// The other 32-bit types' values (`PARAM_TYPE_INT`, and the ids, indices and string
    /// offsets of the others), in the 32-bit pool.
    Ints(Vec<i32>),
    /// `PARAM_TYPE_VECTOR`'s values, four floats each, in the 128-bit pool.
    Vectors(Vec<Array<F32, 4>>),
    /// The word as the file holds it, for a type outside `setData`'s switch: the value itself
    /// for `PARAM_TYPE_INIT_BOOL` and `PARAM_TYPE_INIT_INT` (the union's `bValue` and `iValue`),
    /// an offset no pool resolves for the others.
    Inline(u32),
    /// An `INIT_INT` named `ControlPoint`: `cGUIObj2D::mControlPoint`.
    ControlPoint(ControlPoint),
    /// An `INIT_INT` named `Layout`: `cGUIObjMessage::mLayout`.
    TextLayout(TextLayout),
}

/// Which pool a parameter type's values are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pool {
    Values8,
    Values32,
    Values128,
}

impl Pool {
    /// The pool of `param_type`'s values, `None` for a type whose word is its value.
    fn of(param_type: u8) -> Option<Self> {
        match param_type {
            BOOL => Some(Self::Values8),
            VECTOR => Some(Self::Values128),
            _ if POOL32.contains(&param_type) => Some(Self::Values32),
            _ => None,
        }
    }

    const fn width(self) -> usize {
        match self {
            Self::Values8 => 1,
            Self::Values32 => 4,
            Self::Values128 => 16,
        }
    }
}

/// The three value pools as the file holds them.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PoolBytes<'a> {
    pub(crate) values8: &'a [u8],
    pub(crate) values32: &'a [u8],
    pub(crate) values128: &'a [u8],
}

/// Refused: a parameter's run is not in its pool.
fn outside(param_type: u8, word: u32) -> Error {
    Error::Field {
        record: format!("a parameter of type {param_type}"),
        field: "valueOffset",
        why: format!("its values from 0x{word:x} are past its pool's end"),
    }
}

impl Value {
    /// The values a parameter of type `param_type` holds from its word `word`, `count` of them
    /// (one for an initial parameter, `keyNum` for an animated one).
    pub(crate) fn read(
        param_type: u8,
        word: u32,
        count: usize,
        pools: PoolBytes<'_>,
    ) -> Result<Self, Error> {
        let Some(pool) = Pool::of(param_type) else {
            return Ok(Self::Inline(word));
        };
        let bytes = match pool {
            Pool::Values8 => pools.values8,
            Pool::Values32 => pools.values32,
            Pool::Values128 => pools.values128,
        };
        let run = usize::try_from(word)
            .ok()
            .and_then(|start| Some(start..start.checked_add(count.checked_mul(pool.width())?)?))
            .and_then(|range| bytes.get(range))
            .ok_or_else(|| outside(param_type, word))?;
        let words = || {
            run.as_chunks::<4>()
                .0
                .iter()
                .map(|word| u32::from_le_bytes(*word))
        };
        Ok(match pool {
            Pool::Values8 => Self::Bools(
                run.iter()
                    .map(|byte| match byte {
                        0 => Ok(Bool(false)),
                        1 => Ok(Bool(true)),
                        other => Err(Error::Field {
                            record: format!("a parameter of type {param_type}"),
                            field: "a value",
                            why: format!("the 8-bit value {other} is neither 0 nor 1"),
                        }),
                    })
                    .collect::<Result<_, _>>()?,
            ),
            Pool::Values32 if param_type == FLOAT => {
                Self::Floats(words().map(|word| F32(f32::from_bits(word))).collect())
            }
            Pool::Values32 => Self::Ints(words().map(u32::cast_signed).collect()),
            Pool::Values128 => Self::Vectors(
                words()
                    .collect::<Vec<_>>()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|lanes| Array(lanes.map(|lane| F32(f32::from_bits(lane)))))
                    .collect(),
            ),
        })
    }

    /// The value typed by its parameter's name: an `INIT_INT` `ControlPoint` or `Layout` whose
    /// word holds two alignments, the value as it is otherwise.
    pub(crate) fn named(self, param_type: u8, name: &[u8]) -> Self {
        let Self::Inline(word) = self else {
            return self;
        };
        if param_type != INIT_INT {
            return self;
        }
        match name {
            b"ControlPoint" => ControlPoint::of(word).map_or(self, Self::ControlPoint),
            b"Layout" => TextLayout::of(word).map_or(self, Self::TextLayout),
            _ => self,
        }
    }

    /// The values a key at a time, `None` for a word that is its own value.
    pub fn len(&self) -> Option<usize> {
        match self {
            Self::Bools(values) => Some(values.len()),
            Self::Floats(values) => Some(values.len()),
            Self::Ints(values) => Some(values.len()),
            Self::Vectors(values) => Some(values.len()),
            Self::Inline(_) | Self::ControlPoint(_) | Self::TextLayout(_) => None,
        }
    }

    /// Whether a value of a pool holds no value.
    pub fn is_empty(&self) -> bool {
        self.len() == Some(0)
    }

    /// The pool and bytes of the run this value places, `None` for a word that is its own
    /// value.
    fn run(&self) -> Option<(Pool, Vec<u8>)> {
        let words = |words: &mut dyn Iterator<Item = u32>| {
            words.flat_map(u32::to_le_bytes).collect::<Vec<u8>>()
        };
        Some(match self {
            Self::Bools(values) => (
                Pool::Values8,
                values.iter().map(|value| u8::from(value.0)).collect(),
            ),
            Self::Floats(values) => (
                Pool::Values32,
                words(&mut values.iter().map(|value| value.0.to_bits())),
            ),
            Self::Ints(values) => (
                Pool::Values32,
                words(&mut values.iter().map(|value| value.cast_unsigned())),
            ),
            Self::Vectors(values) => (
                Pool::Values128,
                words(
                    &mut values
                        .iter()
                        .flat_map(|vector| vector.0.map(|lane| lane.0.to_bits())),
                ),
            ),
            Self::Inline(_) | Self::ControlPoint(_) | Self::TextLayout(_) => return None,
        })
    }

    /// The kind of value `param_type` selects, to name in a refusal.
    fn kind(param_type: u8) -> &'static str {
        match Pool::of(param_type) {
            Some(Pool::Values8) => "bools",
            Some(Pool::Values32) if param_type == FLOAT => "floats",
            Some(Pool::Values32) => "ints",
            Some(Pool::Values128) => "vectors",
            None if param_type == INIT_INT => "inline, control_point or text_layout",
            None => "inline",
        }
    }

    /// Whether this value is the kind `param_type` selects.
    fn fits(&self, param_type: u8) -> bool {
        let pool = Pool::of(param_type);
        match self {
            Self::Bools(_) => pool == Some(Pool::Values8),
            Self::Floats(_) => pool == Some(Pool::Values32) && param_type == FLOAT,
            Self::Ints(_) => pool == Some(Pool::Values32) && param_type != FLOAT,
            Self::Vectors(_) => pool == Some(Pool::Values128),
            Self::Inline(_) => pool.is_none(),
            Self::ControlPoint(_) | Self::TextLayout(_) => param_type == INIT_INT,
        }
    }
}

/// The value pools a writer builds, and each parameter's word.
#[derive(Debug, Default)]
pub(crate) struct Pools {
    pub(crate) values8: Vec<u8>,
    pub(crate) values32: Vec<u8>,
    pub(crate) values128: Vec<u8>,
    placed32: HashMap<Vec<u8>, u32>,
    placed128: HashMap<Vec<u8>, u32>,
}

impl Pools {
    /// The word of a parameter of type `param_type` holding `value`, `count` values of it
    /// (one for an initial parameter, `keyNum` for an animated one): its run's place, placing
    /// it, or the word that is its value. Refused where the value is not the kind the type
    /// selects or holds another count of values.
    pub(crate) fn place(
        &mut self,
        param_type: u8,
        value: &Value,
        count: usize,
    ) -> Result<u32, Error> {
        let refused = |why: String| Error::Field {
            record: format!("a parameter of type {param_type}"),
            field: "value",
            why,
        };
        if !value.fits(param_type) {
            return Err(refused(format!(
                "is {value:?}, where its type holds {}",
                Value::kind(param_type)
            )));
        }
        if let Some(len) = value.len()
            && len != count
        {
            return Err(refused(format!(
                "holds {len} values, where it has {count} keys"
            )));
        }
        let Some((pool, run)) = value.run() else {
            return match value {
                Value::ControlPoint(point) if ControlPoint::of(point.word()) != Some(*point) => {
                    Err(refused(format!("{point:?} is not one of the nine points")))
                }
                Value::ControlPoint(point) => Ok(point.word()),
                Value::TextLayout(layout) => Ok(layout.word()),
                Value::Inline(word) => Ok(*word),
                _ => Ok(0),
            };
        };
        let (bytes, placed) = match pool {
            Pool::Values8 => (&mut self.values8, None),
            Pool::Values32 => (&mut self.values32, Some(&mut self.placed32)),
            Pool::Values128 => (&mut self.values128, Some(&mut self.placed128)),
        };
        let end = u32::try_from(bytes.len()).map_err(|_| Error::Overflow {
            what: "a value pool",
        })?;
        if let Some(placed) = placed {
            if let Some(at) = placed.get(&run).filter(|_| !run.is_empty()) {
                return Ok(*at);
            }
            placed.entry(run.clone()).or_insert(end);
        }
        bytes.extend_from_slice(&run);
        Ok(end)
    }

    /// The pools, each filled with zeros to a multiple of 16 bytes.
    pub(crate) fn finish(mut self) -> [Vec<u8>; 3] {
        for pool in [&mut self.values8, &mut self.values32, &mut self.values128] {
            pool.resize(pool.len().next_multiple_of(ALIGN), 0);
        }
        [self.values8, self.values32, self.values128]
    }
}

/// A horizontal alignment: `nGUI::LETTER_HALIGN`'s order, left, centre, right.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Horizontal {
    Left,
    Center,
    Right,
}

/// A vertical alignment: `nGUI::LETTER_VALIGN`'s order, top, centre, bottom, baseline.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Vertical {
    Top,
    Center,
    Bottom,
    Baseline,
}

impl Horizontal {
    const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    fn of(value: u32) -> Option<Self> {
        Self::ALL.get(usize::try_from(value).ok()?).copied()
    }

    fn value(self) -> u32 {
        match self {
            Self::Left => 0,
            Self::Center => 1,
            Self::Right => 2,
        }
    }
}

impl Vertical {
    const ALL: [Self; 4] = [Self::Top, Self::Center, Self::Bottom, Self::Baseline];

    fn of(value: u32) -> Option<Self> {
        Self::ALL.get(usize::try_from(value).ok()?).copied()
    }

    fn value(self) -> u32 {
        match self {
            Self::Top => 0,
            Self::Center => 1,
            Self::Bottom => 2,
            Self::Baseline => 3,
        }
    }
}

/// `cGUIObj2D::mControlPoint` (4 bits): the point of the object its position places,
/// `getControlPointH` in bits 0-1 and `getControlPointV` in bits 2-3, each left (top), centre
/// or right (bottom).
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlPoint {
    pub horizontal: Horizontal,
    pub vertical: Vertical,
}

impl ControlPoint {
    /// The point a word holds, `None` for a word outside the nine.
    fn of(word: u32) -> Option<Self> {
        let horizontal = Horizontal::of(word & 3)?;
        let vertical =
            Vertical::of(word >> 2).filter(|vertical| *vertical != Vertical::Baseline)?;
        Some(Self {
            horizontal,
            vertical,
        })
    }

    fn word(self) -> u32 {
        self.horizontal.value() | (self.vertical.value() << 2)
    }
}

/// `cGUIObjMessage::mLayout` (8 bits): where the text sits in its box, the horizontal
/// alignment in bits 0-3 and the vertical in bits 4-7.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextLayout {
    pub horizontal: Horizontal,
    pub vertical: Vertical,
}

impl TextLayout {
    /// The layout a word holds, `None` for a word outside the alignments.
    fn of(word: u32) -> Option<Self> {
        Some(Self {
            horizontal: Horizontal::of(word & 0xf)?,
            vertical: Vertical::of(word >> 4)?,
        })
    }

    fn word(self) -> u32 {
        self.horizontal.value() | (self.vertical.value() << 4)
    }
}
