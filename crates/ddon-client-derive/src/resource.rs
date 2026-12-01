//! `#[resource(…)]`: a version enum as a resource class.

use crate::attrs::binrw_magic;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser;
use syn::{Expr, Fields, Ident, ItemEnum, Lit, LitInt, LitStr, parse_quote, parse_quote_spanned};

/// The attribute's arguments.
struct Args {
    class: LitStr,
    ext: LitStr,
    magic: Option<Lit>,
    ps4: Expr,
    season2: Ident,
    family: Option<Expr>,
}

impl Args {
    fn parse(tokens: TokenStream) -> syn::Result<Self> {
        let (mut class, mut ext, mut magic, mut ps4, mut season2) = (None, None, None, None, None);
        let mut family = None;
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
            } else {
                return Err(meta.error("resource takes class, ext, magic, ps4, season2 and family"));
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
            season2: season2.ok_or_else(|| missing("season2"))?,
            family,
        })
    }
}

pub(crate) fn expand(args: TokenStream, mut item: ItemEnum) -> syn::Result<TokenStream> {
    let args = Args::parse(args)?;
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
    let Some((_, season2)) = known.iter().find(|(ident, _)| *ident == args.season2) else {
        return Err(syn::Error::new_spanned(
            &args.season2,
            "season2 names one of the enum's version variants",
        ));
    };
    let season2 = season2.base10_parse::<u32>()?;
    let literals = known.iter().map(|(_, version)| version);
    if let Some(version) = raw.named.first_mut() {
        // On one line, the field's: binrw's error context quotes a field's attributes by line.
        let span = syn::spanned::Spanned::span(&version.ident);
        version.attrs.push(parse_quote_spanned! {span=>
            #[br(assert(
                !matches!(version, #(#literals)|*),
                ::ddon_schema::core::KNOWN_VERSION
            ))]
        });
    }
    let magic = args.magic.iter();
    item.attrs.push(parse_quote!(#[::binrw::binrw]));
    item.attrs.push(parse_quote! {
        #[brw(little, #(magic = #magic,)* import_raw(ctx: ::ddon_schema::core::Ctx))]
    });
    let resource = impl_resource(&item.ident, &args, season2, &known)?;
    Ok(quote! {
        #item

        #resource
    })
}

/// The `Resource` impl: the class's constants, binrw's read and write, and each variant's
/// version status.
fn impl_resource(
    name: &Ident,
    args: &Args,
    season2: u32,
    known: &[(Ident, LitInt)],
) -> syn::Result<TokenStream> {
    let mut arms = Vec::new();
    for (ident, version) in known {
        let status = if *ident == args.season2 {
            quote!(::ddon_schema::core::VersionStatus::Season2)
        } else {
            let version = version.base10_parse::<u32>()?;
            quote!(::ddon_schema::core::VersionStatus::Other(#version))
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
        .map(|family| quote!(const FAMILY: ::ddon_schema::core::Family = #family;));
    Ok(quote! {
        impl ::ddon_schema::core::Resource for #name {
            const CLASS: &'static str = #class;
            const EXTENSION: &'static str = #ext;
            const PS4: ::ddon_schema::core::Ps4Route = #ps4;
            #(#family)*
            const SEASON2_VERSION: ::core::option::Option<u32> =
                ::core::option::Option::Some(#season2);

            fn parse(
                bytes: &[u8],
                ctx: ::ddon_schema::core::Ctx,
            ) -> ::core::result::Result<
                ::ddon_schema::core::Parsed<Self>,
                ::ddon_schema::Error,
            > {
                ::ddon_schema::core::parse_binrw(bytes, ctx, #class)
            }

            fn emit(
                &self,
                ctx: ::ddon_schema::core::Ctx,
            ) -> ::core::result::Result<::std::vec::Vec<u8>, ::ddon_schema::Error> {
                ::ddon_schema::core::emit_binrw(self, ctx)
            }

            fn version_status(&self) -> ::ddon_schema::core::VersionStatus {
                match self {
                    #(#arms)*
                    Self::Unknown { version, .. } => ::ddon_schema::core::VersionStatus::Unknown(
                        ::core::convert::From::from(*version),
                    ),
                }
            }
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
