//! `#[model]`: a model type's document form, one attribute for every type a document holds.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Field, Fields, Item, LitStr, parse_quote};

pub(crate) fn expand(args: TokenStream, item: Item) -> syn::Result<TokenStream> {
    if !args.is_empty() {
        return Err(syn::Error::new_spanned(args, "model takes no arguments"));
    }
    let mut item = item;
    match &mut item {
        Item::Struct(item) => describe_with(&mut item.fields)?,
        Item::Enum(item) => {
            for variant in &mut item.variants {
                describe_with(&mut variant.fields)?;
            }
        }
        other => {
            return Err(syn::Error::new_spanned(
                other,
                "a model is a struct or an enum a document holds",
            ));
        }
    }
    Ok(quote! {
        #[derive(::serde::Serialize, ::serde::Deserialize, ::schemars::JsonSchema)]
        #[serde(deny_unknown_fields)]
        #item
    })
}

/// Gives each field whose serde form comes from a module (`#[serde(with = "m")]`) that
/// module's JSON Schema, `m::json_schema`, unless the field names its own.
fn describe_with(fields: &mut Fields) -> syn::Result<()> {
    for field in fields.iter_mut() {
        if field
            .attrs
            .iter()
            .any(|attr| attr.path().is_ident("schemars"))
        {
            continue;
        }
        if let Some(module) = serde_with(field)? {
            let function = LitStr::new(&format!("{}::json_schema", module.value()), module.span());
            field
                .attrs
                .push(parse_quote!(#[schemars(schema_with = #function)]));
        }
    }
    Ok(())
}

/// The module of a field's `#[serde(with = "…")]`.
fn serde_with(field: &Field) -> syn::Result<Option<LitStr>> {
    let mut module = None;
    for attr in field.attrs.iter().filter(|attr| is_serde(attr)) {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("with") {
                module = Some(meta.value()?.parse::<LitStr>()?);
            } else if meta.input.peek(syn::Token![=]) {
                meta.value()?.parse::<syn::Expr>()?;
            }
            Ok(())
        })?;
    }
    Ok(module)
}

fn is_serde(attr: &Attribute) -> bool {
    attr.path().is_ident("serde")
}
