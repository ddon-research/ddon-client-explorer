//! `#[resource(…)]`: a version enum, or the struct of a format without a version, as a resource
//! class.

use crate::attrs::binrw_magic;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser;
use syn::{
    Attribute, Expr, Fields, Ident, Item, ItemEnum, Lit, LitInt, LitStr, parse_quote,
    parse_quote_spanned,
};

/// The attribute's arguments.
struct Args {
    class: LitStr,
    ext: LitStr,
    magic: Option<Lit>,
    ps4: Expr,
    /// The version variant the season 2 build loads; `None` for a format without a version.
    season2: Option<Ident>,
    family: Option<Expr>,
    /// The version variant and the field of its record that keeps a region to the file's end
    /// as bytes: `region = V34.data`.
    region: Option<(Ident, Ident)>,
}

impl Args {
    fn parse(tokens: TokenStream) -> syn::Result<Self> {
        let (mut class, mut ext, mut magic, mut ps4, mut season2) = (None, None, None, None, None);
        let (mut family, mut region) = (None, None);
        syn::meta::parser(|meta| {
            let value = meta.value()?;
            if meta.path.is_ident("class") {
                class = Some(value.parse()?);
            } else if meta.path.is_ident("ext") {
                ext = Some(value.parse()?);
            } else if meta.path.is_ident("magic") {
                magic = Some(value.parse()?);
            } else if meta.path.is_ident("ps4") {
                ps4 = Some(value.parse()?);
            } else if meta.path.is_ident("season2") {
                season2 = Some(value.parse()?);
            } else if meta.path.is_ident("family") {
                family = Some(value.parse()?);
            } else if meta.path.is_ident("region") {
                let variant: Ident = value.parse()?;
                value.parse::<syn::Token![.]>()?;
                region = Some((variant, value.parse()?));
            } else {
                return Err(
                    meta.error("resource takes class, ext, magic, ps4, season2, family and region")
                );
            }
            Ok(())
        })
        .parse2(tokens)?;
        let missing =
            |key: &str| syn::Error::new(Span::call_site(), format!("resource needs `{key} = …`"));
        Ok(Self {
            class: class.ok_or_else(|| missing("class"))?,
            ext: ext.ok_or_else(|| missing("ext"))?,
            magic,
            ps4: ps4.ok_or_else(|| missing("ps4"))?,
            season2,
            family,
            region,
        })
    }
}

pub(crate) fn expand(args: TokenStream, item: Item) -> syn::Result<TokenStream> {
    let args = Args::parse(args)?;
    match item {
        Item::Enum(item) => expand_enum(&args, item),
        Item::Struct(mut item) => {
            if let Some(season2) = &args.season2 {
                return Err(syn::Error::new_spanned(
                    season2,
                    "a struct is a format without a version: it takes no season2",
                ));
            }
            if let Some((variant, _)) = &args.region {
                return Err(syn::Error::new_spanned(
                    variant,
                    "a region is a field of a version variant's record: a struct takes none",
                ));
            }
            add_binrw(&mut item.attrs, &args);
            let resource = impl_resource(&item.ident, &args, None, &[])?;
            Ok(quote! {
                #item

                #resource
            })
        }
        other => Err(syn::Error::new_spanned(
            other,
            "a resource is a version enum, or the struct of a format without a version",
        )),
    }
}

/// binrw's attributes: little-endian, the magic, and the reading context. They go after every
/// derive of `FieldTable` and before the first `#[model]` or other derive after it: binrw
/// takes a struct's temporary fields and its magic out, which `FieldTable` must still see and
/// the document must not.
fn add_binrw(attrs: &mut Vec<Attribute>, args: &Args) {
    let magic = args.magic.iter();
    let after_field_table = attrs
        .iter()
        .rposition(|attr| attr.path().is_ident("derive") && derives_field_table(attr))
        .map_or(0, |at| at + 1);
    let at = attrs
        .iter()
        .enumerate()
        .skip(after_field_table)
        .find(|(_, attr)| {
            attr.path().is_ident("model")
                || (attr.path().is_ident("derive") && !derives_field_table(attr))
        })
        .map_or(attrs.len(), |(at, _)| at);
    attrs.splice(
        at..at,
        [
            parse_quote!(#[::binrw::binrw]),
            parse_quote! {
                #[brw(little, #(magic = #magic,)* import_raw(ctx: ::ddon_client::core::Ctx))]
            },
        ],
    );
}

/// Whether a `derive` attribute lists `FieldTable`.
fn derives_field_table(attr: &Attribute) -> bool {
    let mut found = false;
    let _ = attr.parse_nested_meta(|meta| {
        found |= meta.path.is_ident("FieldTable");
        Ok(())
    });
    found
}

fn expand_enum(args: &Args, mut item: ItemEnum) -> syn::Result<TokenStream> {
    let Some(season2_variant) = &args.season2 else {
        return Err(syn::Error::new(
            Span::call_site(),
            "a version enum names the version the season 2 build loads: `season2 = …`",
        ));
    };
    let mut variants: Vec<_> = item.variants.iter_mut().collect();
    let Some((unknown, versions)) = variants.split_last_mut() else {
        return Err(syn::Error::new_spanned(
            &item.ident,
            "a resource is a version enum: its versions, then `Unknown { version, bytes }`",
        ));
    };
    let Fields::Named(raw) = &mut unknown.fields else {
        return Err(not_raw(&unknown.ident));
    };
    let names: Vec<_> = raw.named.iter().filter_map(|f| f.ident.as_ref()).collect();
    if unknown.ident != "Unknown" || names != ["version", "bytes"] {
        return Err(not_raw(&unknown.ident));
    }
    let mut known: Vec<(Ident, LitInt)> = Vec::new();
    for variant in versions.iter() {
        let Some(Lit::Int(version)) = binrw_magic(&variant.attrs)? else {
            return Err(syn::Error::new_spanned(
                &variant.ident,
                "a version variant starts with its version: #[brw(magic = 67u16)]",
            ));
        };
        known.push((variant.ident.clone(), version));
    }
    let Some((_, season2)) = known.iter().find(|(ident, _)| ident == season2_variant) else {
        return Err(syn::Error::new_spanned(
            season2_variant,
            "season2 names one of the enum's version variants",
        ));
    };
    let season2 = season2.base10_parse::<u32>()?;
    if let Some((variant, _)) = &args.region
        && !known.iter().any(|(ident, _)| ident == variant)
    {
        return Err(syn::Error::new_spanned(
            variant,
            "region names one of the enum's version variants and a field of its record",
        ));
    }
    let literals = known.iter().map(|(_, version)| version);
    if let Some(version) = raw.named.first_mut() {
        // On one line, the field's: binrw's error context quotes a field's attributes by line.
        let span = syn::spanned::Spanned::span(&version.ident);
        version.attrs.push(parse_quote_spanned! {span=>
            #[br(assert(
                !matches!(version, #(#literals)|*),
                ::ddon_client::core::KNOWN_VERSION
            ))]
        });
    }
    add_binrw(&mut item.attrs, args);
    let resource = impl_resource(&item.ident, args, Some(season2), &known)?;
    Ok(quote! {
        #item

        #resource
    })
}

/// The `Resource` impl: the class's constants, binrw's read and write, each variant's version
/// status and the region a variant's record keeps as bytes; a format without a version
/// (`season2` `None`) keeps the trait's status, and a class with no `region` the trait's.
fn impl_resource(
    name: &Ident,
    args: &Args,
    season2: Option<u32>,
    known: &[(Ident, LitInt)],
) -> syn::Result<TokenStream> {
    let mut arms = Vec::new();
    for (ident, version) in known {
        let status = if args.season2.as_ref() == Some(ident) {
            quote!(::ddon_client::core::VersionStatus::Season2)
        } else {
            let version = version.base10_parse::<u32>()?;
            quote!(::ddon_client::core::VersionStatus::Other(#version))
        };
        arms.push(quote!(Self::#ident { .. } => #status,));
    }
    let Args {
        class,
        ext,
        ps4,
        family,
        ..
    } = args;
    let family = family
        .iter()
        .map(|family| quote!(const FAMILY: ::ddon_client::core::Family = #family;));
    let season2_version = season2.map_or_else(
        || quote!(::core::option::Option::None),
        |version| quote!(::core::option::Option::Some(#version)),
    );
    let version_status = season2.map(|_| {
        quote! {
            fn version_status(&self) -> ::ddon_client::core::VersionStatus {
                match self {
                    #(#arms)*
                    Self::Unknown { version, .. } => ::ddon_client::core::VersionStatus::Unknown(
                        ::core::convert::From::from(*version),
                    ),
                }
            }
        }
    });
    let region = args.region.as_ref().map(|(variant, field)| {
        let others = known.iter().map(|(ident, _)| ident);
        let others = others.filter(|ident| *ident != variant);
        quote! {
            fn region(&self) -> ::core::option::Option<usize> {
                match self {
                    Self::#variant(record) => ::core::option::Option::Some(record.#field.0.len()),
                    #(Self::#others { .. } |)* Self::Unknown { .. } => ::core::option::Option::None,
                }
            }
        }
    });
    Ok(quote! {
        impl ::ddon_client::core::Resource for #name {
            const CLASS: &'static str = #class;
            const EXTENSION: &'static str = #ext;
            const PS4: ::ddon_client::core::Ps4Route = #ps4;
            #(#family)*
            const SEASON2_VERSION: ::core::option::Option<u32> = #season2_version;

            fn parse(
                bytes: &[u8],
                ctx: ::ddon_client::core::Ctx,
            ) -> ::core::result::Result<
                ::ddon_client::core::Parsed<Self>,
                ::ddon_client::Error,
            > {
                ::ddon_client::core::parse_binrw(bytes, ctx, #class)
            }

            fn emit(
                &self,
                ctx: ::ddon_client::core::Ctx,
            ) -> ::core::result::Result<::std::vec::Vec<u8>, ::ddon_client::Error> {
                ::ddon_client::core::emit_binrw(self, ctx)
            }

            #version_status

            #region
        }
    })
}

fn not_raw(ident: &Ident) -> syn::Error {
    syn::Error::new_spanned(
        ident,
        "a resource's last variant keeps an unknown version as bytes: \
         `Unknown { version: u16, bytes: Rest }`",
    )
}
