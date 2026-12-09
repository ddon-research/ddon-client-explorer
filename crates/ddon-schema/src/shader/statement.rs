//! A function's statements (`nDraw::ST_*`, `nDrawShader.h`) and the expressions in them
//! (`nDraw::SQ_*`), read from the bytes the function's object is kept as.
//!
//! Every statement starts with a word whose low four bits are its `nDraw::STATEMENT_TYPE`;
//! in the PS4 layout a word of padding follows it. Pointers are file offsets, a pointer wide:
//!
//! - `ST_BLOCK`: `attrtype:4`, `attrcount:8`, `statement_num:16`, then `statement_num`
//!   pointers to its statements;
//! - `ST_DECLARATION`: `variable:14` (an index into the function's locals), then
//!   `pinitializer`, 0 for none;
//! - `ST_EXPRESSION`: `sequence_num:28`, then that many words of sequence, in postfix order:
//!   each operand before the operator, call, subscript or cast that takes it;
//! - `ST_IF`: the attribute, then `pcondition`, `pthen` and `pelse` (0 for none);
//! - `ST_WHILE`, `ST_DO`, `ST_SWITCH`: the attribute, then the condition or selector and the
//!   statement;
//! - `ST_FOR`: the attribute, `initializer_num:8`, `iterator_num:8`, then `pcondition`
//!   (0 for none), `pstatement` and `initializer_num + iterator_num` pointers;
//! - `ST_CASE`: `bdefault` in the word's top bit, then the `s32` value;
//! - `ST_RETURN`: `pstatement`, the returned expression, 0 for none;
//! - `ST_BREAK`, `ST_CONTINUE` and `ST_DISCARD`: the word alone.
//!
//! A sequence word's low four bits are its `nDraw::SEQUENCE_TYPE`; the rest are its kind's
//! fields ([`Sequence`]).

use super::Kept;
use crate::core::model;
use crate::{Error, Layout};

/// A statement's attribute: `attrtype` (`nDraw::STATEMENT_ATTRIBUTE_TYPE`, 0 for none) and
/// `attrcount`, its argument (`[unroll(4)]`).
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Attribute {
    /// `attrtype`, 4 bits.
    pub kind: u8,
    /// `attrcount`, 8 bits.
    pub count: u8,
}

/// The type a value has: `ctype` (`nDraw::CLASS_TYPE`), `dtype` (`nDraw::DATA_TYPE`) and its
/// columns and rows.
#[model]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ValueType {
    /// `ctype`, 4 bits: scalar 2, vector 3, matrix 4, structure 5.
    pub class: u8,
    /// `dtype`, 4 bits: float 1, half 2, bool 3, int 4, uint 5, double 6.
    pub data: u8,
    /// `col_num`, 4 bits.
    pub cols: u8,
    /// `row_num`, 4 bits.
    pub rows: u8,
}

/// One word of an expression (`nDraw::SQ_*`), by its `nDraw::SEQUENCE_TYPE`.
#[model]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sequence {
    /// `SQT_VARIABLE` (`SQ_VARIABLE`): `cbuffer:16`, the effect's object index of the
    /// constant buffer, 0 for the function's own locals; `variable:12`, the variable's index
    /// in it.
    Variable { cbuffer: u16, variable: u16 },
    /// `SQT_OPERATOR` (`SQ_OPERATOR`): `argument_num:12` operands and `optype:16`
    /// (`nDraw::OPERATOR_TYPE`).
    Operator { arguments: u16, operator: u16 },
    /// `SQT_SUBSCRIPT` (`SQ_SUBSCRIPT`): `ss_num:4` components `x`, `y`, `z`, `w` (4 bits
    /// each) of a value of `col_num` columns and `row_num` rows.
    Subscript {
        count: u8,
        #[serde(with = "crate::small_ints::four")]
        components: [u8; 4],
        cols: u8,
        rows: u8,
    },
    /// `SQT_IMMEDIATE` (`SQ_IMMEDIATE`): a value of its type at word `offset:12` of the
    /// function's immediates.
    Immediate { value: ValueType, offset: u16 },
    /// `SQT_FUNCTION` (`SQ_FUNCTION`): a call of `argument_num:12` arguments to `function:16`,
    /// an index into the function's depends.
    Function { arguments: u16, function: u16 },
    /// `SQT_MFUNCTION` (`SQ_MFUNCTION`): a method call (`argument_num:12`, `mfunction:16`,
    /// a `nDraw::FUNCTION_TYPE`), its object first.
    Method { arguments: u16, function: u16 },
    /// `SQT_INTRINSIC` (`SQ_INTRINSIC`): `argument_num:12` and `intrinsic:16` (a
    /// `nDraw::FUNCTION_TYPE`).
    Intrinsic { arguments: u16, intrinsic: u16 },
    /// `SQT_CAST` (`SQ_CAST`): a cast to the type.
    Cast(ValueType),
    /// `SQT_STRUCTCAST` (`SQ_STRUCTCAST`): `ctype:4` and `hstruct:16`, an effect object index.
    StructCast { class: u8, hstruct: u16 },
    /// `SQT_CONSTRUCT` (`SQ_CONSTRUCT`): a value of the type from `argument_num:12` operands.
    Construct { arguments: u16, value: ValueType },
    /// `SQT_MEMBER` (`SQ_MEMBER`): `member:12` of the structure `hstruct:16`.
    Member { member: u16, hstruct: u16 },
    /// `SQT_SYSTEM` (`SQ_SYSTEM`): `sstype:8` (`nDraw::SYSTEM_SEQUENCE_TYPE`), `hobject:10`
    /// and `htexture:10`.
    System { kind: u8, object: u16, texture: u16 },
    /// `SQT_DEFAULTARG` (`SQ_DEFAULTARG`): argument `arg_index:12` of `function:16`'s default
    /// values.
    DefaultArgument { function: u16, argument: u16 },
    /// `SQT_IMMEDIATECONSTRUCT` (`SQ_IMMEDIATECONSTRUCT`): `argument_num:4`, `array_num:8`
    /// and the type, with `hstruct` in the top 12 bits for a structure.
    ImmediateConstruct {
        arguments: u8,
        array: u8,
        value: ValueType,
    },
}

/// An expression: its sequence words in postfix order.
#[model]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expression {
    pub sequences: Vec<Sequence>,
}

/// One statement (`nDraw::ST_*`), by its `nDraw::STATEMENT_TYPE`.
#[model]
#[derive(Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Statement {
    /// `STT_BLOCK`.
    Block {
        attribute: Attribute,
        statements: Vec<Statement>,
    },
    /// `STT_DECLARATION`: a local and its initializer.
    Declaration {
        variable: u16,
        initializer: Option<Expression>,
    },
    /// `STT_EXPRESSION`.
    Expression(Expression),
    /// `STT_IF`.
    If {
        attribute: Attribute,
        condition: Expression,
        then: Box<Statement>,
        otherwise: Option<Box<Statement>>,
    },
    /// `STT_WHILE`.
    While {
        attribute: Attribute,
        condition: Expression,
        body: Box<Statement>,
    },
    /// `STT_FOR`.
    For {
        attribute: Attribute,
        initializers: Vec<Statement>,
        condition: Option<Expression>,
        iterators: Vec<Statement>,
        body: Box<Statement>,
    },
    /// `STT_DO`.
    Do {
        attribute: Attribute,
        condition: Expression,
        body: Box<Statement>,
    },
    /// `STT_SWITCH`.
    Switch {
        attribute: Attribute,
        selector: Expression,
        body: Box<Statement>,
    },
    /// `STT_CASE`: the value, `None` for `default`.
    Case(Option<i32>),
    /// `STT_BREAK`.
    Break,
    /// `STT_RETURN`.
    Return(Option<Expression>),
    /// `STT_CONTINUE`.
    Continue,
    /// `STT_DISCARD`.
    Discard,
    /// A statement pointer of 0, where a block, a loop or a branch holds nothing.
    Empty,
}

/// The statements' and sequences' type names, for a refusal.
const STATEMENT: &str = "a function's statement";

/// The deepest statement nesting read before the tree is refused as a cycle.
pub(super) const MAX_DEPTH: usize = 256;

/// Reads statements from a function's kept bytes.
pub(super) struct Reader<'k> {
    kept: &'k Kept,
    base: u64,
}

impl<'k> Reader<'k> {
    pub(super) const fn new(kept: &'k Kept, base: u64) -> Self {
        Self { kept, base }
    }

    const fn layout(&self) -> Layout {
        self.kept.layout
    }

    /// The width of a statement's first word with its padding.
    const fn head(&self) -> usize {
        match self.layout() {
            Layout::Pc => 4,
            Layout::Ps4 => 8,
        }
    }

    /// Where the file offset `offset` lies in the kept bytes.
    fn place(&self, offset: u64, what: &'static str) -> Result<usize, Error> {
        offset
            .checked_sub(self.base)
            .and_then(|at| usize::try_from(at).ok())
            .filter(|at| *at < self.kept.bytes.len())
            .ok_or(Error::Field {
                record: what.to_owned(),
                field: "a pointer",
                why: format!("0x{offset:x} lies outside the function's bytes"),
            })
    }

    fn word(&self, at: usize, what: &'static str) -> Result<u32, Error> {
        self.kept
            .bytes
            .get(at..at + 4)
            .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
            .ok_or(Error::Truncated { what, at })
    }

    pub(super) fn pointer(&self, at: usize, what: &'static str) -> Result<u64, Error> {
        let width = self.layout().pointer_width();
        let bytes = self
            .kept
            .bytes
            .get(at..at + width)
            .ok_or(Error::Truncated { what, at })?;
        let mut word = [0; 8];
        word[..width].copy_from_slice(bytes);
        Ok(u64::from_le_bytes(word))
    }

    /// The statement at file offset `offset`.
    pub(super) fn statement(&self, offset: u64, depth: usize) -> Result<Statement, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Invalid {
                what: STATEMENT,
                why: "the statements nest past 256 levels",
            });
        }
        let at = self.place(offset, STATEMENT)?;
        let word = self.word(at, STATEMENT)?;
        let fields = Fields {
            reader: self,
            start: at + self.head(),
            offset,
            depth,
        };
        fields.statement(word)
    }
}

/// A statement's fields after its first word: its expressions and substatements, by slot.
struct Fields<'r, 'k> {
    reader: &'r Reader<'k>,
    /// Where its fields start in the kept bytes.
    start: usize,
    /// Its file offset.
    offset: u64,
    depth: usize,
}

impl Fields<'_, '_> {
    fn pointer(&self, slot: usize) -> Result<u64, Error> {
        let width = self.reader.layout().pointer_width();
        self.reader.pointer(self.start + slot * width, STATEMENT)
    }

    /// The substatement at `slot`; [`Statement::Empty`] where its pointer is 0.
    fn child(&self, slot: usize) -> Result<Box<Statement>, Error> {
        Ok(Box::new(
            self.optional_child(slot)?.unwrap_or(Statement::Empty),
        ))
    }

    fn optional_child(&self, slot: usize) -> Result<Option<Statement>, Error> {
        match self.pointer(slot)? {
            0 => Ok(None),
            pointer => self.reader.statement(pointer, self.depth + 1).map(Some),
        }
    }

    /// `count` substatements from `slot`.
    fn children(&self, from: usize, count: usize) -> Result<Vec<Statement>, Error> {
        (from..from + count)
            .map(|slot| self.child(slot).map(|statement| *statement))
            .collect()
    }

    fn expression(&self, slot: usize) -> Result<Option<Expression>, Error> {
        match self.pointer(slot)? {
            0 => Ok(None),
            pointer => self.reader.expression_at(pointer).map(Some),
        }
    }

    fn required(&self, slot: usize, what: &'static str) -> Result<Expression, Error> {
        self.expression(slot)?.ok_or_else(|| Error::Field {
            record: format!("{what} at 0x{:x}", self.offset),
            field: "its expression",
            why: "is absent".to_owned(),
        })
    }

    /// The statement whose first word is `word`, by its `type`.
    fn statement(&self, word: u32) -> Result<Statement, Error> {
        let attribute = Attribute {
            kind: field(word, 4, 4),
            count: field(word, 8, 8),
        };
        Ok(match word & 0xf {
            1 => Statement::Block {
                attribute,
                statements: self.children(0, usize::from(field::<u16>(word, 16, 16)))?,
            },
            2 => Statement::Declaration {
                variable: field(word, 4, 14),
                initializer: self.expression(0)?,
            },
            3 => Statement::Expression(self.reader.expression_at(self.offset)?),
            4 => Statement::If {
                attribute,
                condition: self.required(0, "ST_IF")?,
                then: self.child(1)?,
                otherwise: self.optional_child(2)?.map(Box::new),
            },
            5 => Statement::While {
                attribute,
                condition: self.required(0, "ST_WHILE")?,
                body: self.child(1)?,
            },
            6 => {
                let initializers = usize::from(field::<u8>(word, 16, 8));
                Statement::For {
                    attribute,
                    condition: self.expression(0)?,
                    body: self.child(1)?,
                    initializers: self.children(2, initializers)?,
                    iterators: self.children(2 + initializers, field(word, 24, 8))?,
                }
            }
            7 => Statement::Do {
                attribute,
                condition: self.required(0, "ST_DO")?,
                body: self.child(1)?,
            },
            8 => Statement::Switch {
                attribute,
                selector: self.required(0, "ST_SWITCH")?,
                body: self.child(1)?,
            },
            9 => {
                let value = self.reader.word(self.start, STATEMENT)?.cast_signed();
                Statement::Case((word >> 31 == 0).then_some(value))
            }
            10 => Statement::Break,
            11 => Statement::Return(self.expression(0)?),
            12 => Statement::Continue,
            13 => Statement::Discard,
            kind => {
                return Err(Error::Field {
                    record: format!("a statement at 0x{:x}", self.offset),
                    field: "type",
                    why: format!("{kind} is no STATEMENT_TYPE this reader knows"),
                });
            }
        })
    }
}

impl Reader<'_> {
    /// The `ST_EXPRESSION` at file offset `offset`.
    fn expression_at(&self, offset: u64) -> Result<Expression, Error> {
        const WHAT: &str = "ST_EXPRESSION";
        let at = self.place(offset, WHAT)?;
        let word = self.word(at, WHAT)?;
        if word & 0xf != 3 {
            return Err(Error::Field {
                record: format!("an expression at 0x{offset:x}"),
                field: "type",
                why: format!("{} is not STT_EXPRESSION", word & 0xf),
            });
        }
        let count = usize::try_from(word >> 4).unwrap_or(usize::MAX);
        let start = at + self.head();
        let sequences = (0..count)
            .map(|index| {
                let word = self.word(start + 4 * index, WHAT)?;
                sequence(word).ok_or_else(|| Error::Field {
                    record: format!("an expression at 0x{offset:x}"),
                    field: "a sequence's type",
                    why: format!("{} is no SEQUENCE_TYPE this reader knows", word & 0xf),
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Expression { sequences })
    }
}

/// The value type in a sequence word whose `ctype`, `dtype`, `col_num` and `row_num` start at
/// bit `from`.
fn value_type(word: u32, from: u32) -> ValueType {
    ValueType {
        class: field(word, from, 4),
        data: field(word, from + 4, 4),
        cols: field(word, from + 8, 4),
        rows: field(word, from + 12, 4),
    }
}

/// One sequence word, `None` for a type no `SQ_*` record has.
pub(super) fn sequence(word: u32) -> Option<Sequence> {
    let arguments = field(word, 4, 12);
    let high = field(word, 16, 16);
    Some(match word & 0xf {
        1 => Sequence::Variable {
            cbuffer: field(word, 4, 16),
            variable: field(word, 20, 12),
        },
        2 => Sequence::Operator {
            arguments,
            operator: high,
        },
        3 => Sequence::Subscript {
            count: field(word, 4, 4),
            components: [
                field(word, 8, 4),
                field(word, 12, 4),
                field(word, 16, 4),
                field(word, 20, 4),
            ],
            cols: field(word, 24, 4),
            rows: field(word, 28, 4),
        },
        4 => Sequence::Immediate {
            value: value_type(word, 4),
            offset: field(word, 20, 12),
        },
        5 => Sequence::Function {
            arguments,
            function: high,
        },
        6 => Sequence::Method {
            arguments,
            function: high,
        },
        7 => Sequence::Intrinsic {
            arguments,
            intrinsic: high,
        },
        8 => Sequence::Cast(value_type(word, 4)),
        9 => Sequence::StructCast {
            class: field(word, 4, 4),
            hstruct: field(word, 8, 16),
        },
        10 => Sequence::Construct {
            arguments,
            value: value_type(word, 16),
        },
        11 => Sequence::Member {
            member: arguments,
            hstruct: high,
        },
        12 => Sequence::System {
            kind: field(word, 4, 8),
            object: field(word, 12, 10),
            texture: field(word, 22, 10),
        },
        13 => Sequence::DefaultArgument {
            function: field(word, 4, 16),
            argument: field(word, 20, 12),
        },
        14 => Sequence::ImmediateConstruct {
            arguments: field(word, 4, 4),
            array: field(word, 8, 8),
            value: value_type(word, 16),
        },
        _ => return None,
    })
}

/// The `width` bits of `word` from bit `from`, in the type that holds them.
fn field<T: TryFrom<u32> + Default>(word: u32, from: u32, width: u32) -> T {
    T::try_from((word >> from) & ((1 << width) - 1)).unwrap_or_default()
}
