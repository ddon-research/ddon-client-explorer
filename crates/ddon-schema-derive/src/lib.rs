//! The schema's derives, read from a resource's binrw declaration so its field table and its
//! read and write come from the one place that states the layout.
//!
//! - `#[derive(FieldTable)]` lists a record's fields as `FieldRow`s: each field's type gives its
//!   kind and width (a pointer-width word the layout's), and its offset follows from the widths
//!   before it. A version enum gives one table per version variant, each starting with the
//!   magic and the version that select it. Placed before `#[binrw]`, it sees the fields binrw
//!   keeps out of the model (a count it computes on write).
//! - `#[resource(class = "…", ext = "…", magic = …, ps4 = …)]` turns a version enum into a
//!   resource: binrw's attributes, the `Resource` impl, each variant's cited version and the
//!   version status it gives. A variant is cited for the season 2 builds (02030004 to 02030010)
//!   unless it says `#[builds(from = …, to = …)]`, each end eight digits and either one open;
//!   two variants of one version whose builds overlap are refused, and where one version has
//!   several variants a build none of them covers is refused by name. The enum ends with
//!   `Unknown { version, bytes }`, which keeps a version with no layout as bytes, so every file
//!   reads and writes back. On a struct it makes a class whose format has no version.
//! - `#[model]` gives a type a document holds its serde form and its JSON Schema, refusing a
//!   key the type does not have.
//!
//! The expansions name the schema's types by their paths in `ddon_schema_api`, which re-exports
//! the derives in `ddon_schema_api::core`; use them through it.
//!
//! # Example
//!
//! A record's field table in each layout, its pointer-wide word four bytes in the PC layout
//! and eight in the PS4's:
//!
//! ```
//! use binrw::binrw;
//! use ddon_schema_api::Layout;
//! use ddon_schema_api::core::{ReadContext, FieldTable, Word};
//!
//! /// A count, then a pointer.
//! #[derive(FieldTable)]
//! #[binrw]
//! #[brw(little, import_raw(ctx: ReadContext))]
//! struct Node {
//!     #[field(name = "mCount")]
//!     count: u32,
//!     #[brw(args_raw = ctx)]
//!     next: Word,
//! }
//!
//! let columns = |layout| {
//!     Node::field_table(layout)
//!         .into_iter()
//!         .map(|row| (row.name, row.kind, row.offset, row.width))
//!         .collect::<Vec<_>>()
//! };
//! assert_eq!(
//!     columns(Layout::Pc),
//!     [("mCount", "u32", Some(0), Some(4)), ("next", "u32", Some(4), Some(4))]
//! );
//! assert_eq!(
//!     columns(Layout::Ps4),
//!     [("mCount", "u32", Some(0), Some(4)), ("next", "u64", Some(4), Some(8))]
//! );
//! ```

mod attrs;
mod field_table;
mod model;
mod resource;

use proc_macro::TokenStream;

/// Implements `FieldTable` for a binrw struct or version enum (see the crate's text).
///
/// Struct attribute `#[field_table(record = "…", layout = "pc", magic = "…", version = "…",
/// version_kind = "…")]`: the record's name (the type's by default); `layout = "pc"` for records
/// every file holds in the PC layout; the names of the magic and version rows (`magic` and
/// `version`); the version row's kind when the version is a bit field (`u32 : 16`). A version
/// variant marked `#[field(skip)]` shares an earlier variant's layout and gives no rows.
///
/// Field attribute `#[field(name = "…", kind = "…", member_offset = 0x…, skip)]`: the source's
/// name (the field's by default), the kind (required for a list or an array), the member's
/// offset in memory, or no row at all. `#[field(bits = "Name:24, Other:8")]` gives a word of bit
/// fields one row per field, each at the word's offset and width, its kind the declared word's
/// (`kind = "u32"`) or the field type's; `#[field(record)]` gives a
/// field whose type is a record of its own that record's rows, from the field's offset;
/// `#[field(elements)]` appends the rows of a list's element type after the record's, and
/// `#[field(elements = "A, B")]` those of the types it names.
#[proc_macro_derive(FieldTable, attributes(field, field_table))]
pub fn derive_field_table(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    field_table::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Makes a version enum a resource class (see the crate's text); on a struct, a class whose
/// format has no version.
#[proc_macro_attribute]
pub fn resource(args: TokenStream, item: TokenStream) -> TokenStream {
    let item = syn::parse_macro_input!(item as syn::Item);
    resource::expand(args.into(), item)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// A type a document holds: `Serialize`, `Deserialize` refusing an unknown key, and
/// `JsonSchema`. A field whose serde form comes from a module (`#[serde(with = "m")]`) takes
/// its schema from `m::json_schema`. Placed after `#[binrw]`, so that the fields binrw keeps
/// out of the model are out of the document too.
#[proc_macro_attribute]
pub fn model(args: TokenStream, item: TokenStream) -> TokenStream {
    let item = syn::parse_macro_input!(item as syn::Item);
    model::expand(args.into(), item)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
