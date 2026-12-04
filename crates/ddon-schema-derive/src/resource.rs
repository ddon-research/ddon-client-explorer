//! `#[resource(…)]`: a version enum, or the struct of a format without a version, as a resource
//! class.

use crate::attrs::binrw_magic;
use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::parse::Parser;
use syn::{
    Attribute, Expr, Fields, Ident, Item, ItemEnum, Lit, LitInt, LitStr, Variant, parse_quote,
    parse_quote_spanned,
};

/// The attribute's arguments.
struct Args {
    class: LitStr,
    ext: LitStr,
    magic: Option<Lit>,
    ps4: Expr,
    family: Option<Expr>,
}

impl Args {
    fn parse(tokens: TokenStream) -> syn::Result<Self> {
        let (mut class, mut ext, mut magic, mut ps4, mut family) = (None, None, None, None, None);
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
            } else if meta.path.is_ident("family") {
                family = Some(value.parse()?);
            } else {
                return Err(meta.error("resource takes class, ext, magic, ps4 and family"));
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
            family,
        })
    }
}

/// A build number's digits.
const BUILD_DIGITS: usize = 8;
/// The season 2 builds every layout without a `#[builds]` is cited for: 02030004 to 02030010.
const SEASON2: Range = Range {
    from: Some(2_030_004),
    to: Some(2_030_010),
};

/// The inclusive range of builds a version variant is cited for; an absent end is open.
#[derive(Clone, Copy)]
struct Range {
    from: Option<u32>,
    to: Option<u32>,
}

impl Range {
    fn overlaps(self, other: Self) -> bool {
        let ordered = |from: Option<u32>, to: Option<u32>| match (from, to) {
            (Some(from), Some(to)) => from <= to,
            _ => true,
        };
        ordered(self.from, other.to) && ordered(other.from, self.to)
    }

    fn tokens(self) -> TokenStream {
        let end = |end: Option<u32>| {
            end.map_or_else(
                || quote!(::core::option::Option::None),
                |number| quote!(::ddon_schema_api::BuildNumber::new(#number)),
            )
        };
        let (from, to) = (end(self.from), end(self.to));
        quote!(::ddon_schema_api::BuildRange { from: #from, to: #to })
    }
}

/// A version variant: its name, its version word and the builds it is cited for.
struct Known {
    ident: Ident,
    word: u32,
    builds: Range,
}

pub(crate) fn expand(args: TokenStream, item: Item) -> syn::Result<TokenStream> {
    let args = Args::parse(args)?;
    match item {
        Item::Enum(item) => expand_enum(&args, item),
        Item::Struct(mut item) => {
            add_binrw(&mut item.attrs, &args);
            let resource = impl_resource(&item.ident, &args, None);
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
                #[brw(little, #(magic = #magic,)* import_raw(ctx: ::ddon_schema_api::core::ReadContext))]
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

/// A variant's `#[builds(from = 02030004, to = 02030010)]`, taken off the variant; the season 2
/// builds without one.
fn take_builds(variant: &mut Variant) -> syn::Result<Range> {
    let Some(at) = variant
        .attrs
        .iter()
        .position(|attr| attr.path().is_ident("builds"))
    else {
        return Ok(SEASON2);
    };
    let attr = variant.attrs.remove(at);
    let mut range = Range {
        from: None,
        to: None,
    };
    attr.parse_nested_meta(|meta| {
        let number = build_number(&meta.value()?.parse::<LitInt>()?)?;
        if meta.path.is_ident("from") {
            range.from = Some(number);
        } else if meta.path.is_ident("to") {
            range.to = Some(number);
        } else {
            return Err(meta.error("builds takes from and to"));
        }
        Ok(())
    })?;
    if let (Some(from), Some(to)) = (range.from, range.to)
        && from > to
    {
        return Err(syn::Error::new_spanned(attr, "builds: from comes after to"));
    }
    Ok(range)
}

/// A build number written as its eight digits, unsuffixed (`02030004`).
fn build_number(literal: &LitInt) -> syn::Result<u32> {
    if literal.suffix().is_empty() && literal.to_string().len() == BUILD_DIGITS {
        literal.base10_parse()
    } else {
        Err(syn::Error::new_spanned(
            literal,
            "a build number is its eight digits, unsuffixed: 02030004",
        ))
    }
}

/// The version variants of `versions`, each with its word and builds, their `#[builds]` taken
/// off; two variants of one word whose builds overlap are refused.
fn known_versions(versions: &mut [&mut Variant]) -> syn::Result<(Vec<Known>, Vec<LitInt>)> {
    let mut known: Vec<Known> = Vec::new();
    let mut words: Vec<LitInt> = Vec::new();
    for variant in versions.iter_mut() {
        let Some(Lit::Int(version)) = binrw_magic(&variant.attrs)? else {
            return Err(syn::Error::new_spanned(
                &variant.ident,
                "a version variant starts with its version: #[brw(magic = 67u16)]",
            ));
        };
        let builds = take_builds(variant)?;
        let word = version.base10_parse::<u32>()?;
        if let Some(other) = known
            .iter()
            .find(|other| other.word == word && other.builds.overlaps(builds))
        {
            return Err(syn::Error::new_spanned(
                &variant.ident,
                format!(
                    "version {word}'s builds overlap {}'s: a build reads one layout of a version",
                    other.ident
                ),
            ));
        }
        if !known.iter().any(|other| other.word == word) {
            words.push(version);
        }
        known.push(Known {
            ident: variant.ident.clone(),
            word,
            builds,
        });
    }
    Ok((known, words))
}

fn expand_enum(args: &Args, mut item: ItemEnum) -> syn::Result<TokenStream> {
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
    let (known, words) = known_versions(versions)?;
    // A version with layouts for several build ranges: each variant reads only in its builds,
    // and a build none covers is refused by name.
    let class = &args.class;
    for (variant, this) in versions.iter_mut().zip(&known) {
        if known.iter().filter(|other| other.word == this.word).count() > 1 {
            let range = this.builds.tokens();
            variant.attrs.push(parse_quote! {
                #[br(pre_assert(
                    ctx.build_in(#range),
                    ::ddon_schema_api::Error::UnknownBuild { class: #class, build: ctx.build }
                ))]
            });
        }
    }
    if let Some(version) = raw.named.first_mut() {
        // On one line, the field's: binrw's error context quotes a field's attributes by line.
        let span = syn::spanned::Spanned::span(&version.ident);
        version.attrs.push(parse_quote_spanned! {span=>
            #[br(assert(
                !matches!(version, #(#words)|*),
                ::ddon_schema_api::core::KNOWN_VERSION
            ))]
        });
    }
    add_binrw(&mut item.attrs, args);
    let resource = impl_resource(&item.ident, args, Some(&known));
    Ok(quote! {
        #item

        #resource
    })
}

/// The `Resource` impl: the class's constants, binrw's read and write and each variant's
/// version status; a format without a version (`known` `None`) keeps the trait's status.
fn impl_resource(name: &Ident, args: &Args, known: Option<&[Known]>) -> TokenStream {
    let Args {
        class,
        ext,
        ps4,
        family,
        ..
    } = args;
    let family = family
        .iter()
        .map(|family| quote!(const FAMILY: ::ddon_schema_api::core::Family = #family;));
    let versions = known.unwrap_or_default().iter().map(|known| {
        let (word, builds) = (known.word, known.builds.tokens());
        quote! {
            ::ddon_schema_api::VersionInfo {
                word: #word,
                builds: #builds,
                source: ::core::module_path!(),
            }
        }
    });
    let version_status = known.map(|known| {
        let arms = known.iter().map(|known| {
            let (ident, builds) = (&known.ident, known.builds.tokens());
            quote! {
                Self::#ident { .. } => ::ddon_schema_api::core::VersionStatus::of_cited(#builds, ctx),
            }
        });
        quote! {
            fn version_status(
                &self,
                ctx: &::ddon_schema_api::core::ReadContext,
            ) -> ::ddon_schema_api::core::VersionStatus {
                match self {
                    #(#arms)*
                    Self::Unknown { version, .. } => ::ddon_schema_api::core::VersionStatus::Uncited(
                        ::core::convert::From::from(*version),
                    ),
                }
            }
        }
    });
    quote! {
        impl ::ddon_schema_api::core::Resource for #name {
            const CLASS: &'static str = #class;
            const EXTENSION: &'static str = #ext;
            const PS4: ::ddon_schema_api::core::Ps4Route = #ps4;
            #(#family)*
            const VERSIONS: &'static [::ddon_schema_api::VersionInfo] = &[#(#versions),*];

            fn parse(
                bytes: &[u8],
                ctx: &::ddon_schema_api::core::ReadContext,
            ) -> ::core::result::Result<
                ::ddon_schema_api::core::Parsed<Self>,
                ::ddon_schema_api::Error,
            > {
                ::ddon_schema_api::core::parse_binrw(bytes, *ctx, #class)
            }

            fn emit(
                &self,
                ctx: &::ddon_schema_api::core::ReadContext,
            ) -> ::core::result::Result<::std::vec::Vec<u8>, ::ddon_schema_api::Error> {
                ::ddon_schema_api::core::emit_binrw(self, *ctx)
            }

            #version_status
        }
    }
}

fn not_raw(ident: &Ident) -> syn::Error {
    syn::Error::new_spanned(
        ident,
        "a resource's last variant keeps an unknown version as bytes: \
         `Unknown { version: u16, bytes: Rest }`",
    )
}
