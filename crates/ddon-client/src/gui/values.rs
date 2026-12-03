//! A parameter's value as `rGUI::setData` resolves it: by the parameter's type, an offset into
//! one of the value pools, or the word itself for the types outside its switch. The two
//! layout words a screen sets most, an object's `ControlPoint` and a message's text `Layout`,
//! are read as their two alignments.

use crate::Error;
use crate::core::model;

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

/// The value of a parameter: where `setData` points `pValue` (`INIT_PARAM`) or `keyValue`
/// (`PARAM`), by the parameter's `paramType`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// An offset into the 8-bit values (`PARAM_TYPE_BOOL`).
    Pool8(u32),
    /// An offset into the 32-bit values (the integers, floats and ids).
    Pool32(u32),
    /// An offset into the 128-bit values (`PARAM_TYPE_VECTOR`).
    Pool128(u32),
    /// The word as the file holds it, for a type outside `setData`'s switch: the value itself
    /// for `PARAM_TYPE_INIT_BOOL` and `PARAM_TYPE_INIT_INT` (the union's `bValue` and `iValue`),
    /// an offset no pool resolves for the others.
    Inline(u32),
    /// An `INIT_INT` named `ControlPoint`: `cGUIObj2D::mControlPoint`.
    ControlPoint(ControlPoint),
    /// An `INIT_INT` named `Layout`: `cGUIObjMessage::mLayout`.
    TextLayout(TextLayout),
}

impl Value {
    /// The value a parameter of type `param_type` holds in its word `word`.
    pub(crate) fn of(param_type: u8, word: u32) -> Self {
        match param_type {
            BOOL => Self::Pool8(word),
            VECTOR => Self::Pool128(word),
            _ if POOL32.contains(&param_type) => Self::Pool32(word),
            _ => Self::Inline(word),
        }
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

    /// The word the file holds for a parameter of type `param_type`, refused when the value is
    /// not the kind that type selects.
    pub(crate) fn word(self, param_type: u8) -> Result<u32, Error> {
        let word = match self {
            Self::Pool8(word) | Self::Pool32(word) | Self::Pool128(word) | Self::Inline(word) => {
                word
            }
            Self::ControlPoint(point) => point.word(),
            Self::TextLayout(layout) => layout.word(),
        };
        let expected = Self::of(param_type, word);
        let holds = match self {
            Self::ControlPoint(point) => {
                param_type == INIT_INT && ControlPoint::of(word) == Some(point)
            }
            Self::TextLayout(layout) => {
                param_type == INIT_INT && TextLayout::of(word) == Some(layout)
            }
            _ => expected == self,
        };
        if holds {
            Ok(word)
        } else {
            Err(Error::Field {
                record: format!("a parameter of type {param_type}"),
                field: "value",
                why: format!("is {self:?}, where its type holds {expected:?}"),
            })
        }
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
