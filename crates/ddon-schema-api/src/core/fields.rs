//! Field tables: a record's fields with their kinds, offsets and widths in a layout, which
//! `#[derive(FieldTable)]` builds from the record's binrw declaration.

use super::binary::{
    Align, Computed, Fill, Magic, Ps4Zeros, ReadContext, RelOffset, Rest, SignedWord, Version16,
    Version32, Word, Zeros,
};
use crate::{FieldRow, Layout};
use std::collections::BTreeSet;

/// A class's field table: its records' fields in the order the file holds them.
pub trait FieldTable {
    /// The field table in `layout`.
    fn field_table(layout: Layout) -> Vec<FieldRow>;
}

/// A boxed record's table is the record's.
impl<T: FieldTable> FieldTable for Box<T> {
    fn field_table(layout: Layout) -> Vec<FieldRow> {
        T::field_table(layout)
    }
}

/// A field's type as a table row states it: its kind and its width in the file.
pub trait FieldType {
    /// The kind (`u32`, `f32`, …) in `ctx`'s layout.
    fn kind(ctx: ReadContext) -> &'static str;
    /// The width in bytes in `ctx`'s layout, `None` for a variable one.
    fn width(ctx: ReadContext) -> Option<usize>;
}

macro_rules! fixed {
    ($($ty:ty => $kind:literal,)*) => {$(
        impl FieldType for $ty {
            fn kind(_: ReadContext) -> &'static str {
                $kind
            }

            fn width(_: ReadContext) -> Option<usize> {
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
    fn kind(_: ReadContext) -> &'static str {
        "u32"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(4)
    }
}

impl<const V: u16> FieldType for Version16<V> {
    fn kind(_: ReadContext) -> &'static str {
        "u16"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(2)
    }
}

impl<const V: u32> FieldType for Version32<V> {
    fn kind(_: ReadContext) -> &'static str {
        "u32"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(4)
    }
}

/// The pointer-width kind of `ctx`'s layout.
const fn pointer_kind(ctx: ReadContext) -> &'static str {
    match ctx.layout() {
        Layout::Pc => "u32",
        Layout::Ps4 => "u64",
    }
}

impl FieldType for Word {
    fn kind(ctx: ReadContext) -> &'static str {
        pointer_kind(ctx)
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        Some(ctx.pointer_width())
    }
}

impl FieldType for RelOffset {
    fn kind(ctx: ReadContext) -> &'static str {
        pointer_kind(ctx)
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        Some(ctx.pointer_width())
    }
}

impl<T: FieldType> FieldType for Computed<T> {
    fn kind(ctx: ReadContext) -> &'static str {
        T::kind(ctx)
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        T::width(ctx)
    }
}

impl FieldType for SignedWord {
    fn kind(ctx: ReadContext) -> &'static str {
        match ctx.layout() {
            Layout::Pc => "s32",
            Layout::Ps4 => "s64",
        }
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        Some(ctx.pointer_width())
    }
}

/// A field the file holds only where another field says so: `T`'s kind, of variable width.
impl<T: FieldType> FieldType for Option<T> {
    fn kind(ctx: ReadContext) -> &'static str {
        T::kind(ctx)
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// None wide in the PC layout, so the PC's field table has no row for it.
impl<const N: usize> FieldType for Ps4Zeros<N> {
    fn kind(_: ReadContext) -> &'static str {
        "padding"
    }

    fn width(ctx: ReadContext) -> Option<usize> {
        Some(match ctx.layout() {
            Layout::Pc => 0,
            Layout::Ps4 => N,
        })
    }
}

impl<const N: u64> FieldType for Align<N> {
    fn kind(_: ReadContext) -> &'static str {
        "padding"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

impl<const N: usize, const B: u8> FieldType for Fill<N, B> {
    fn kind(_: ReadContext) -> &'static str {
        "fill"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(N)
    }
}

impl<const N: usize> FieldType for Zeros<N> {
    fn kind(_: ReadContext) -> &'static str {
        "padding"
    }

    fn width(_: ReadContext) -> Option<usize> {
        Some(N)
    }
}

impl FieldType for Rest {
    fn kind(_: ReadContext) -> &'static str {
        "bytes"
    }

    fn width(_: ReadContext) -> Option<usize> {
        None
    }
}

/// The rows of a field table as it is built, field after field: each row's offset follows from
/// the widths before it, and is `None` after a field of variable width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldRows {
    ctx: ReadContext,
    record: &'static str,
    offset: Option<usize>,
    rows: Vec<FieldRow>,
}

impl FieldRows {
    /// No rows yet, in `layout`, for the record named `record`.
    pub const fn new(layout: Layout, record: &'static str) -> Self {
        Self {
            ctx: ReadContext::of_layout(layout),
            record,
            offset: Some(0),
            rows: Vec::new(),
        }
    }

    /// The layout the rows are in.
    pub const fn ctx(&self) -> ReadContext {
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

    /// A row of a field of type `T`, its kind `T`'s unless `kind` names another; none for a
    /// field of no bytes in this layout.
    pub fn field<T: FieldType>(
        &mut self,
        name: &'static str,
        kind: Option<&'static str>,
        member_offset: Option<usize>,
    ) {
        let width = T::width(self.ctx);
        if width == Some(0) {
            return;
        }
        let kind = kind.unwrap_or_else(|| T::kind(self.ctx));
        self.push(name, kind, width, member_offset);
    }

    /// The rows of `T`, a record that continues this one: its own rows (those of its first
    /// row's record) each at its offset from the current one, its elements' rows as they are.
    /// The rows after it have no offset, since `T`'s width is not known here.
    pub fn nested<T: FieldTable>(&mut self) {
        self.continued_by(T::field_table(self.ctx.layout()));
        self.offset = None;
    }

    /// The rows of `T`, a fixed record held among the fields, placed as [`Self::nested`]
    /// places them; the offset then moves to the end of the last of `T`'s own rows, or to
    /// none when one of them has no offset or width.
    pub fn record<T: FieldTable>(&mut self) {
        let start = self.offset;
        let end = self.continued_by(T::field_table(self.ctx.layout()));
        self.offset = start
            .zip(end)
            .and_then(|(start, end)| start.checked_add(end));
    }

    /// Appends `rows`, a record's own rows (those of its first row's record) moved to the
    /// current offset and its elements' rows as they are; the end of its own rows. A record
    /// the table already lists (a base several classes share) is listed once.
    fn continued_by(&mut self, rows: Vec<FieldRow>) -> Option<usize> {
        let start = self.offset;
        let own = rows.first().map(|row| row.record);
        let listed = self.listed();
        let mut end = Some(0usize);
        for row in rows {
            if Some(row.record) != own {
                if !listed.contains(row.record) {
                    self.rows.push(row);
                }
                continue;
            }
            let row_end = row.offset.zip(row.width);
            end = end
                .zip(row_end)
                .and_then(|(end, (offset, width))| Some(end.max(offset.checked_add(width)?)));
            if listed.contains(row.record) {
                continue;
            }
            self.rows.push(FieldRow {
                offset: start
                    .zip(row.offset)
                    .and_then(|(start, offset)| start.checked_add(offset)),
                ..row
            });
        }
        end
    }

    /// A word of bit fields of type `T`: one row per `(name, kind)`, each at the word's offset
    /// with its width, which the offset then moves past once.
    pub fn bits<T: FieldType>(
        &mut self,
        fields: &[(&'static str, &'static str)],
        member_offset: Option<usize>,
    ) {
        let start = self.offset;
        let width = T::width(self.ctx);
        for (name, kind) in fields {
            self.offset = start;
            self.push(name, kind, width, member_offset);
        }
    }

    /// The rows of `T`, the element of a list among the fields, each at its offset from the
    /// element's start; a record the table already lists is listed once.
    pub fn elements<T: FieldTable>(&mut self) {
        let listed = self.listed();
        self.rows.extend(
            T::field_table(self.ctx.layout())
                .into_iter()
                .filter(|row| !listed.contains(row.record)),
        );
    }

    /// The records of the rows so far, but the table's own, whose rows continue.
    fn listed(&self) -> BTreeSet<&'static str> {
        self.rows
            .iter()
            .map(|row| row.record)
            .filter(|&record| record != self.record)
            .collect()
    }

    /// The rows.
    pub fn finish(self) -> Vec<FieldRow> {
        self.rows
    }
}
