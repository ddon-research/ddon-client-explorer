//! Field tables: a record's fields with their kinds, offsets and widths in a layout, which
//! `#[derive(FieldTable)]` builds from the record's binrw declaration.

use super::binary::{Ctx, Magic, RelOffset, Rest, Version16, Version32, Word, Zeros};
use crate::{FieldRow, Layout};

/// A class's field table: its records' fields in the order the file holds them.
pub trait FieldTable {
    /// The field table in `layout`.
    fn field_table(layout: Layout) -> Vec<FieldRow>;
}

/// A field's type as a table row states it: its kind and its width in the file.
pub trait FieldType {
    /// The kind (`u32`, `f32`, …) in `ctx`'s layout.
    fn kind(ctx: Ctx) -> &'static str;
    /// The width in bytes in `ctx`'s layout, `None` for a variable one.
    fn width(ctx: Ctx) -> Option<usize>;
}

macro_rules! fixed {
    ($($ty:ty => $kind:literal,)*) => {$(
        impl FieldType for $ty {
            fn kind(_: Ctx) -> &'static str {
                $kind
            }

            fn width(_: Ctx) -> Option<usize> {
                Some(size_of::<$ty>())
            }
        }
    )*};
}

fixed! {
    u8 => "u8",
    i8 => "s8",
    u16 => "u16",
    i16 => "s16",
    u32 => "u32",
    i32 => "s32",
    u64 => "u64",
    i64 => "s64",
    f32 => "f32",
    f64 => "f64",
}

impl<const M: u32> FieldType for Magic<M> {
    fn kind(_: Ctx) -> &'static str {
        "u32"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(4)
    }
}

impl<const V: u16> FieldType for Version16<V> {
    fn kind(_: Ctx) -> &'static str {
        "u16"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(2)
    }
}

impl<const V: u32> FieldType for Version32<V> {
    fn kind(_: Ctx) -> &'static str {
        "u32"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(4)
    }
}

/// The pointer-width kind of `ctx`'s layout.
const fn pointer_kind(ctx: Ctx) -> &'static str {
    match ctx.layout {
        Layout::Pc => "u32",
        Layout::Ps4 => "u64",
    }
}

impl FieldType for Word {
    fn kind(ctx: Ctx) -> &'static str {
        pointer_kind(ctx)
    }

    fn width(ctx: Ctx) -> Option<usize> {
        Some(ctx.pointer_width())
    }
}

impl FieldType for RelOffset {
    fn kind(ctx: Ctx) -> &'static str {
        pointer_kind(ctx)
    }

    fn width(ctx: Ctx) -> Option<usize> {
        Some(ctx.pointer_width())
    }
}

impl<const N: usize> FieldType for Zeros<N> {
    fn kind(_: Ctx) -> &'static str {
        "padding"
    }

    fn width(_: Ctx) -> Option<usize> {
        Some(N)
    }
}

impl FieldType for Rest {
    fn kind(_: Ctx) -> &'static str {
        "bytes"
    }

    fn width(_: Ctx) -> Option<usize> {
        None
    }
}

/// The rows of a field table as it is built, field after field: each row's offset follows from
/// the widths before it, and is `None` after a field of variable width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRows {
    ctx: Ctx,
    record: &'static str,
    offset: Option<usize>,
    rows: Vec<FieldRow>,
}

impl FieldRows {
    /// No rows yet, in `layout`, for the record named `record`.
    pub const fn new(layout: Layout, record: &'static str) -> Self {
        Self {
            ctx: Ctx::new(layout),
            record,
            offset: Some(0),
            rows: Vec::new(),
        }
    }

    /// The layout the rows are in.
    pub const fn ctx(&self) -> Ctx {
        self.ctx
    }

    /// Starts another version's rows: offsets count from the record's start again.
    pub const fn restart(&mut self) {
        self.offset = Some(0);
    }

    /// A row at the current offset, which then moves past `width`.
    pub fn push(
        &mut self,
        name: &'static str,
        kind: &'static str,
        width: Option<usize>,
        member_offset: Option<usize>,
    ) {
        self.rows.push(FieldRow {
            record: self.record,
            name,
            kind,
            offset: self.offset,
            width,
            member_offset,
        });
        self.offset = self
            .offset
            .zip(width)
            .and_then(|(offset, width)| offset.checked_add(width));
    }

    /// A row of a field of type `T`, its kind `T`'s unless `kind` names another.
    pub fn field<T: FieldType>(
        &mut self,
        name: &'static str,
        kind: Option<&'static str>,
        member_offset: Option<usize>,
    ) {
        let kind = kind.unwrap_or_else(|| T::kind(self.ctx));
        self.push(name, kind, T::width(self.ctx), member_offset);
    }

    /// The rows of `T`, a record that continues this one: each at its offset from the current
    /// one. The rows after it have no offset, since `T`'s width is not known here.
    pub fn nested<T: FieldTable>(&mut self) {
        let start = self.offset;
        self.rows
            .extend(T::field_table(self.ctx.layout).into_iter().map(|row| {
                FieldRow {
                    offset: start
                        .zip(row.offset)
                        .and_then(|(start, offset)| start.checked_add(offset)),
                    ..row
                }
            }));
        self.offset = None;
    }

    /// The rows of `T`, the element of a list among the fields, each at its offset from the
    /// element's start.
    pub fn elements<T: FieldTable>(&mut self) {
        self.rows.extend(T::field_table(self.ctx.layout));
    }

    /// The rows.
    pub fn finish(self) -> Vec<FieldRow> {
        self.rows
    }
}
