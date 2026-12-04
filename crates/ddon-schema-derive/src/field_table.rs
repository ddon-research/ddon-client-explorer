//! `#[derive(FieldTable)]`: a record's rows, built through the schema's `FieldRows`.

use crate::attrs::{binrw_magic, literal_kind};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{Attribute, Data, DeriveInput, Field, Fields, LitInt, LitStr, Type};

/// The type's `#[field_table(…)]`.
struct Table {
    record: String,
    pinned_pc: bool,
    magic: String,
    version: String,
    /// The version row's kind, when the version is a bit field read as a whole integer.
    version_kind: Option<String>,
}

impl Table {
    fn of(input: &DeriveInput) -> syn::Result<Self> {
        let mut table = Self {
            record: input.ident.to_string(),
            pinned_pc: false,
            magic: "magic".to_owned(),
            version: "version".to_owned(),
            version_kind: None,
        };
        for attr in input
            .attrs
            .iter()
            .filter(|attr| attr.path().is_ident("field_table"))
        {
            attr.parse_nested_meta(|meta| {
                let value = meta.value()?.parse::<LitStr>()?.value();
                if meta.path.is_ident("record") {
                    table.record = value;
                } else if meta.path.is_ident("layout") && value == "pc" {
                    table.pinned_pc = true;
                } else if meta.path.is_ident("magic") {
                    table.magic = value;
                } else if meta.path.is_ident("version") {
                    table.version = value;
                } else if meta.path.is_ident("version_kind") {
                    table.version_kind = Some(value);
                } else {
                    return Err(meta.error(
                        "field_table takes record = \"…\", layout = \"pc\", magic = \"…\", \
                         version = \"…\" and version_kind = \"…\"",
                    ));
                }
                Ok(())
            })?;
        }
        Ok(table)
    }
}

/// The records whose rows follow a record's for one of its fields.
#[derive(Default)]
enum Elements {
    #[default]
    None,
    /// `elements`: the field's list's element type.
    Own,
    /// `elements = "A, B"`: the types it names.
    Named(Vec<Type>),
}

/// A field's `#[field(…)]`.
#[derive(Default)]
struct FieldAttrs {
    given: bool,
    name: Option<String>,
    kind: Option<String>,
    member_offset: Option<LitInt>,
    skip: bool,
    /// The types whose rows follow the record's.
    elements: Elements,
    /// `record`: the field's type is a record whose rows continue this one's.
    record: bool,
    /// `bits = "Name:24, …"`: the word's bit fields, each with its width in bits.
    bits: Option<LitStr>,
}

impl FieldAttrs {
    fn of(attrs: &[Attribute]) -> syn::Result<Self> {
        let mut field = Self::default();
        for attr in attrs.iter().filter(|attr| attr.path().is_ident("field")) {
            field.given = true;
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("skip") {
                    field.skip = true;
                } else if meta.path.is_ident("record") {
                    field.record = true;
                } else if meta.path.is_ident("elements") {
                    if meta.input.peek(syn::Token![=]) {
                        let types = meta.value()?.parse::<LitStr>()?;
                        let types = types.parse_with(
                            syn::punctuated::Punctuated::<Type, syn::Token![,]>::parse_terminated,
                        )?;
                        field.elements = Elements::Named(types.into_iter().collect());
                    } else {
                        field.elements = Elements::Own;
                    }
                } else if meta.path.is_ident("bits") {
                    field.bits = Some(meta.value()?.parse()?);
                } else if meta.path.is_ident("member_offset") {
                    field.member_offset = Some(meta.value()?.parse()?);
                } else if meta.path.is_ident("name") {
                    field.name = Some(meta.value()?.parse::<LitStr>()?.value());
                } else if meta.path.is_ident("kind") {
                    field.kind = Some(meta.value()?.parse::<LitStr>()?.value());
                } else {
                    return Err(meta.error(
                        "field takes name = \"…\", kind = \"…\", member_offset = …, bits = \"…\", \
                         skip, record and elements",
                    ));
                }
                Ok(())
            })?;
        }
        Ok(field)
    }
}

pub(crate) fn expand(input: &DeriveInput) -> syn::Result<TokenStream> {
    let table = Table::of(input)?;
    let body = match &input.data {
        Data::Struct(data) => fields(&data.fields)?,
        Data::Enum(data) => {
            let magic = binrw_magic(&input.attrs)?;
            let mut variants = Vec::new();
            for variant in data.variants.iter().filter(|v| v.ident != "Unknown") {
                if FieldAttrs::of(&variant.attrs)?.skip {
                    continue;
                }
                let mut rows = vec![quote!(rows.restart();)];
                if let Some(magic) = &magic {
                    rows.push(header(&table.magic, &literal_kind(magic)?));
                }
                if let Some(version) = binrw_magic(&variant.attrs)? {
                    let (kind, width) = literal_kind(&version)?;
                    let kind = table.version_kind.clone().unwrap_or(kind);
                    rows.push(header(&table.version, &(kind, width)));
                }
                rows.push(variant_fields(&variant.fields)?);
                variants.push(quote!(#(#rows)*));
            }
            quote!(#(#variants)*)
        }
        Data::Union(data) => {
            return Err(syn::Error::new_spanned(
                data.union_token,
                "a field table is a struct's or an enum's",
            ));
        }
    };
    let record = &table.record;
    let (param, layout) = if table.pinned_pc {
        (quote!(_layout), quote!(::ddon_schema_api::Layout::Pc))
    } else {
        (quote!(layout), quote!(layout))
    };
    let name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics ::ddon_schema_api::core::FieldTable for #name #type_generics
        #where_clause
        {
            fn field_table(
                #param: ::ddon_schema_api::Layout,
            ) -> ::std::vec::Vec<::ddon_schema_api::FieldRow> {
                let mut rows = ::ddon_schema_api::core::FieldRows::new(#layout, #record);
                #body
                rows.finish()
            }
        }
    })
}

/// A magic or version row.
fn header(name: &str, (kind, width): &(String, usize)) -> TokenStream {
    quote!(rows.push(#name, #kind, ::core::option::Option::Some(#width), ::core::option::Option::None);)
}

/// A version variant's rows: a lone unnamed field without `#[field]` is a record of its own,
/// whose rows follow the header; other fields are walked one by one.
fn variant_fields(fields: &Fields) -> syn::Result<TokenStream> {
    if let Fields::Unnamed(unnamed) = fields
        && let [field] = unnamed.unnamed.iter().collect::<Vec<_>>()[..]
        && !FieldAttrs::of(&field.attrs)?.given
    {
        let ty = &field.ty;
        return Ok(quote!(rows.nested::<#ty>();));
    }
    self::fields(fields)
}

/// The fields' rows in order, then the rows of each `#[field(elements)]` list's element type.
fn fields(fields: &Fields) -> syn::Result<TokenStream> {
    let mut rows = Vec::new();
    let mut elements = Vec::new();
    for field in fields {
        if let Some(row) = row(field)? {
            rows.push(row);
        }
        let types = match FieldAttrs::of(&field.attrs)?.elements {
            Elements::None => vec![],
            Elements::Own => vec![element(&field.ty).cloned().ok_or_else(|| {
                syn::Error::new_spanned(&field.ty, "an elements field is a list of a record type")
            })?],
            Elements::Named(types) => types,
        };
        for element in types {
            elements.push(quote!(rows.elements::<#element>();));
        }
    }
    Ok(quote!(#(#rows)* #(#elements)*))
}

/// The element type of a list type: its first type argument (`List<T>`, `Vec<T>`).
fn element(ty: &Type) -> Option<&Type> {
    let Type::Path(path) = ty else { return None };
    let syn::PathArguments::AngleBracketed(arguments) = &path.path.segments.last()?.arguments
    else {
        return None;
    };
    arguments.args.iter().find_map(|argument| match argument {
        syn::GenericArgument::Type(ty) => Some(ty),
        _ => None,
    })
}

/// One field's row, `None` for a skipped field.
fn row(field: &Field) -> syn::Result<Option<TokenStream>> {
    let attrs = FieldAttrs::of(&field.attrs)?;
    if attrs.skip {
        return Ok(None);
    }
    let ty = &field.ty;
    if attrs.record {
        return Ok(Some(quote!(rows.record::<#ty>();)));
    }
    let member_offset = attrs.member_offset.as_ref().map_or_else(
        || quote!(::core::option::Option::None),
        |offset| quote!(::core::option::Option::Some(#offset)),
    );
    if let Some(bits) = &attrs.bits {
        let base = attrs
            .kind
            .clone()
            .unwrap_or_else(|| quote!(#ty).to_string());
        let mut fields = Vec::new();
        for part in bits.value().split(',') {
            let parsed = part.split_once(':').and_then(|(name, width)| {
                let width = width.trim().parse::<u32>().ok()?;
                Some((name.trim().to_owned(), format!("{base} : {width}")))
            });
            let Some((name, kind)) = parsed else {
                return Err(syn::Error::new_spanned(
                    bits,
                    "bits lists each field as Name:width, separated by commas",
                ));
            };
            fields.push(quote!((#name, #kind)));
        }
        return Ok(Some(
            quote!(rows.bits::<#ty>(&[#(#fields),*], #member_offset);),
        ));
    }
    let name = match (&attrs.name, &field.ident) {
        (Some(name), _) => name.clone(),
        (None, Some(ident)) => ident.to_string().trim_start_matches("r#").to_owned(),
        (None, None) => {
            return Err(syn::Error::new_spanned(
                field,
                "a tuple field names its row: #[field(name = \"…\")]",
            ));
        }
    };
    let kind = attrs.kind.as_deref();
    let row = match (sequence(ty), kind) {
        (Some(Sequence::List), Some(kind)) => {
            quote!(rows.push(#name, #kind, ::core::option::Option::None, #member_offset);)
        }
        (Some(Sequence::Array(element, len)), Some(kind)) => quote! {
            let width = <#element as ::ddon_schema_api::core::FieldType>::width(rows.ctx())
                .and_then(|width| width.checked_mul(#len));
            rows.push(#name, #kind, width, #member_offset);
        },
        (Some(_), None) => {
            return Err(syn::Error::new_spanned(
                ty,
                "a list or array field names its kind: #[field(kind = \"u32[count]\")]",
            ));
        }
        (None, Some(kind)) => quote! {
            rows.field::<#ty>(#name, ::core::option::Option::Some(#kind), #member_offset);
        },
        (None, None) => quote! {
            rows.field::<#ty>(#name, ::core::option::Option::None, #member_offset);
        },
    };
    Ok(Some(row))
}

/// A field whose type repeats an element.
enum Sequence<'a> {
    /// `Vec<T>`: as many as the file says.
    List,
    /// `[T; N]`.
    Array(&'a Type, &'a syn::Expr),
}

fn sequence(ty: &Type) -> Option<Sequence<'_>> {
    match ty {
        Type::Array(array) => Some(Sequence::Array(&array.elem, &array.len)),
        Type::Path(path) => {
            path.path
                .segments
                .last()
                .and_then(|segment| match &segment.arguments {
                    _ if segment.ident == "Vec" => Some(Sequence::List),
                    // A list a document may leave out is still a list where the file holds it.
                    syn::PathArguments::AngleBracketed(arguments) if segment.ident == "Option" => {
                        match arguments.args.first() {
                            Some(syn::GenericArgument::Type(inner)) => {
                                sequence(inner).filter(|inner| matches!(inner, Sequence::List))
                            }
                            _ => None,
                        }
                    }
                    _ => None,
                })
        }
        _ => None,
    }
}
