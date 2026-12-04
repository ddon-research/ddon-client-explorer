//! The attributes both derives read: binrw's magic, and a literal's kind and width.

use syn::meta::ParseNestedMeta;
use syn::{Attribute, Expr, Lit, Token};

/// The `magic = …` literal of the binrw attributes (`brw` or `br`) among `attrs`.
pub(crate) fn binrw_magic(attrs: &[Attribute]) -> syn::Result<Option<Lit>> {
    let mut magic = None;
    for attr in attrs
        .iter()
        .filter(|attr| attr.path().is_ident("brw") || attr.path().is_ident("br"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("magic") {
                magic = Some(meta.value()?.parse::<Lit>()?);
                Ok(())
            } else {
                skip(&meta)
            }
        })?;
    }
    Ok(magic)
}

/// Passes over one binrw directive this crate does not read: `key`, `key = expr` or
/// `key(…)`/`key { … }`.
fn skip(meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<Expr>()?;
    } else if !meta.input.is_empty() && !meta.input.peek(Token![,]) {
        meta.input.parse::<proc_macro2::TokenTree>()?;
    }
    Ok(())
}

/// A magic or version literal's kind and width in the file: an integer's by its suffix, a
/// byte string's as bytes.
pub(crate) fn literal_kind(lit: &Lit) -> syn::Result<(String, usize)> {
    match lit {
        Lit::ByteStr(bytes) => {
            let width = bytes.value().len();
            Ok((format!("u8[{width}]"), width))
        }
        Lit::Int(int) => {
            let width = match int.suffix() {
                "u8" | "i8" => 1,
                "u16" | "i16" => 2,
                "u32" | "i32" => 4,
                "u64" | "i64" => 8,
                _ => {
                    return Err(syn::Error::new_spanned(
                        int,
                        "a magic or version literal names its type, as `67u16`",
                    ));
                }
            };
            Ok((int.suffix().to_owned(), width))
        }
        other => Err(syn::Error::new_spanned(
            other,
            "a magic or version is an integer or byte string literal",
        )),
    }
}
