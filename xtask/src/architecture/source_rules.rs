//! Source-level and public-API architecture rules checked via `syn`.

use super::Violation;
use anyhow::{Context as _, Result};
use std::collections::BTreeSet;
use syn::visit::Visit;

/// The rule that a pure crate's sources name no file system, environment, process or network
/// path.
pub const PURE_SOURCES: &str =
    "a pure crate touches no file system, environment, process or network";

/// The modules a pure crate may not name.
pub const IMPURE: [&str; 4] = ["std::fs", "std::env", "std::process", "std::net"];

/// The rule that, of the library crates (the pure and adapter layers), only [`FS_CRATE`]
/// touches the file system.
pub const FS_LIBRARY: &str = "only ddon-client-fs among the library crates touches the file system";

/// The one library crate that reads the file system: the client folder's adapter.
pub const FS_CRATE: &str = "ddon-client-fs";

/// The rule that, among library crates and applications, only [`FS_CRATE`] names
/// `std::process::Command`.
pub const PROCESS_ADAPTER_ONLY: &str =
    "only ddon-client-fs among libraries and apps names std::process::Command";

/// The rule that `ddon-gui`'s pure logic modules name no UI framework crate.
pub const GUI_UI_FREE_MODULES: &str =
    "ddon-gui's pure logic modules name no egui, eframe or egui_dock";

/// The UI framework crates forbidden inside [`GUI_UI_FREE_MODULES`]'s modules.
const UI_CRATES: [&str; 3] = ["egui", "eframe", "egui_dock"];

/// Explicit source paths (under `crates/ddon-gui/src/`) that must stay free of UI framework
/// imports.
pub const GUI_UI_FREE_PATHS: [&str; 11] = [
    "handlers/shader_diag.rs",
    "handlers/material.rs",
    "handlers/table.rs",
    "handlers/table_delimited.rs",
    "handlers/event_3d_scene.rs",
    "handlers/convo_graph.rs",
    "handlers/timeline.rs",
    "handlers/shader_replace_fxc.rs",
    "view2d/logic.rs",
    "objects_view/nav.rs",
    "export_io.rs",
];

/// The rule that a pure crate's public API takes and gives no file-system path.
pub const NO_PATH_API: &str = "a pure crate's public API names no Path or PathBuf";

/// The rule that a library crate's public API uses typed errors rather than `String` or
/// `Vec<String>` in `Result<T, E>`.
pub const NO_STRING_ERROR_API: &str =
    "a library crate's public API uses no String or Vec<String> as Result error type";

/// The types a pure crate's public API may not name: a file-system path, by its last segment.
const PATH_TYPES: [&str; 2] = ["Path", "PathBuf"];

/// Every path a source names, in `use` declarations and in code (a macro's arguments aside),
/// as `a::b::c`.
#[derive(Default)]
struct Paths {
    paths: Vec<String>,
    aliases: Vec<(String, String)>,
}

impl Paths {
    fn use_tree(&mut self, prefix: &str, tree: &syn::UseTree) {
        let join = |name: &str| {
            if prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{prefix}::{name}")
            }
        };
        match tree {
            syn::UseTree::Path(path) => self.use_tree(&join(&path.ident.to_string()), &path.tree),
            syn::UseTree::Name(name) => {
                let ident = name.ident.to_string();
                let target = if ident == "self" && !prefix.is_empty() {
                    prefix.to_owned()
                } else {
                    join(&ident)
                };
                if !prefix.is_empty() {
                    let alias = if ident == "self" {
                        prefix.rsplit("::").next().unwrap_or(prefix).to_owned()
                    } else {
                        ident
                    };
                    if alias != target {
                        self.aliases.push((alias, target.clone()));
                    }
                }
                self.paths.push(target);
            }
            syn::UseTree::Rename(rename) => {
                let ident = rename.ident.to_string();
                let target = if ident == "self" && !prefix.is_empty() {
                    prefix.to_owned()
                } else {
                    join(&ident)
                };
                self.paths.push(target.clone());
                self.aliases.push((rename.rename.to_string(), target));
            }
            syn::UseTree::Glob(_) => self.paths.push(join("*")),
            syn::UseTree::Group(group) => {
                for tree in &group.items {
                    self.use_tree(prefix, tree);
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for Paths {
    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        let name = item.ident.to_string();
        self.paths.push(name.clone());
        if let Some((_, alias)) = &item.rename {
            self.aliases.push((alias.to_string(), name));
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.use_tree("", &item.tree);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let text: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        self.paths.push(text.join("::"));
        syn::visit::visit_path(self, path);
    }
}

fn expand_aliases(path: &str, aliases: &[(String, String)]) -> String {
    let mut current = path.trim_start_matches("::").to_owned();
    for _ in 0..4 {
        let mut changed = false;
        for (alias, target) in aliases {
            let target = target.trim_start_matches("::");
            if current == *alias {
                target.clone_into(&mut current);
                changed = true;
                break;
            }
            if let Some(rest) = current.strip_prefix(alias.as_str())
                && rest.starts_with("::")
            {
                current = format!("{target}{rest}");
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    current
}

fn matches_module_or_glob(path: &str, modules: &[&str]) -> bool {
    if modules.iter().any(|module| {
        path == *module
            || path
                .strip_prefix(module)
                .is_some_and(|rest| rest.starts_with("::"))
    }) {
        return true;
    }
    path.strip_suffix("::*").is_some_and(|base| {
        modules.iter().any(|module| {
            module
                .strip_prefix(base)
                .is_some_and(|rest| rest.starts_with("::"))
        })
    })
}

/// The paths of the source `file` (its text `text`) that name one of `modules` or an item in
/// it, each as a violation of `rule`.
fn naming(rule: &'static str, modules: &[&str], file: &str, text: &str) -> Result<Vec<Violation>> {
    let parsed = syn::parse_file(text).with_context(|| format!("parsing {file}"))?;
    let mut paths = Paths::default();
    paths.visit_file(&parsed);
    let mut found: Vec<Violation> = paths
        .paths
        .iter()
        .map(|raw| expand_aliases(raw, &paths.aliases))
        .filter(|path| matches_module_or_glob(path, modules))
        .map(|path| Violation {
            rule,
            what: format!("{file} names {path}"),
        })
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// [`PURE_SOURCES`]: the paths of one source `file` of a pure crate that name [`IMPURE`]'s
/// modules.
pub fn pure_source(file: &str, text: &str) -> Result<Vec<Violation>> {
    naming(PURE_SOURCES, &IMPURE, file, text)
}

/// [`FS_LIBRARY`]: the paths of one source `file` of the library crate `package` that name
/// `std::fs`, none where `package` is [`FS_CRATE`].
pub fn file_system_source(package: &str, file: &str, text: &str) -> Result<Vec<Violation>> {
    if package == FS_CRATE {
        return Ok(Vec::new());
    }
    naming(FS_LIBRARY, &["std::fs"], file, text)
}

/// [`PROCESS_ADAPTER_ONLY`]: the paths of one source `file` of `package` that name
/// `std::process::Command`, none where `package` is [`FS_CRATE`].
pub fn process_source(package: &str, file: &str, text: &str) -> Result<Vec<Violation>> {
    if package == FS_CRATE {
        return Ok(Vec::new());
    }
    naming(PROCESS_ADAPTER_ONLY, &["std::process::Command"], file, text)
}

/// [`GUI_UI_FREE_MODULES`]: the paths of one source `file` that name `egui`, `eframe` or
/// `egui_dock`.
pub fn ui_free_source(file: &str, text: &str) -> Result<Vec<Violation>> {
    naming(GUI_UI_FREE_MODULES, &UI_CRATES, file, text)
}

/// Every type name a signature or a field names, by its last segment.
#[derive(Default)]
struct TypeNames(BTreeSet<String>);

impl<'ast> Visit<'ast> for TypeNames {
    fn visit_type_path(&mut self, path: &'ast syn::TypePath) {
        if let Some(last) = path.path.segments.last() {
            self.0.insert(last.ident.to_string());
        }
        syn::visit::visit_type_path(self, path);
    }
}

/// Finds `String` and `Vec<String>` in the second generic argument `E` of `Result<T, E>`.
#[derive(Default)]
struct StringErrors(Vec<&'static str>);

fn path_segments(path: &syn::Path) -> Vec<String> {
    path.segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect()
}

fn is_result_path(path: &syn::Path) -> bool {
    let segs = path_segments(path);
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["Result"] | ["std" | "core", "result", "Result"]
    )
}

fn is_string_type(ty: &syn::Type) -> bool {
    match ty {
        syn::Type::Group(group) => is_string_type(&group.elem),
        syn::Type::Paren(paren) => is_string_type(&paren.elem),
        syn::Type::Path(tp) if tp.qself.is_none() => {
            let segs = path_segments(&tp.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            matches!(
                refs.as_slice(),
                ["String"] | ["std" | "alloc", "string", "String"]
            )
        }
        _ => false,
    }
}

fn is_error_assoc_type(ident: &syn::Ident) -> bool {
    ident == "Err" || ident == "Error"
}

fn string_error_type(ty: &syn::Type) -> Option<&'static str> {
    match ty {
        syn::Type::Group(group) => string_error_type(&group.elem),
        syn::Type::Paren(paren) => string_error_type(&paren.elem),
        syn::Type::Path(tp) if tp.qself.is_none() => {
            if is_string_type(ty) {
                return Some("String");
            }
            let segs = path_segments(&tp.path);
            let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
            let is_vec = matches!(refs.as_slice(), ["Vec"] | ["std" | "alloc", "vec", "Vec"]);
            if is_vec
                && let Some(last) = tp.path.segments.last()
                && let syn::PathArguments::AngleBracketed(args) = &last.arguments
                && let Some(syn::GenericArgument::Type(inner)) = args
                    .args
                    .iter()
                    .find(|arg| matches!(arg, syn::GenericArgument::Type(_)))
                && is_string_type(inner)
            {
                return Some("Vec<String>");
            }
            None
        }
        _ => None,
    }
}

impl<'ast> Visit<'ast> for StringErrors {
    fn visit_type_path(&mut self, path: &'ast syn::TypePath) {
        if path.qself.is_none()
            && is_result_path(&path.path)
            && let Some(last) = path.path.segments.last()
            && let syn::PathArguments::AngleBracketed(args) = &last.arguments
            && let Some(err_ty) = args
                .args
                .iter()
                .filter_map(|arg| match arg {
                    syn::GenericArgument::Type(ty) => Some(ty),
                    _ => None,
                })
                .nth(1)
            && let Some(found) = string_error_type(err_ty)
        {
            self.0.push(found);
        }
        syn::visit::visit_type_path(self, path);
    }
}

struct PublicItem {
    label: String,
    type_names: BTreeSet<String>,
    string_errors: Vec<&'static str>,
}

/// The public items of a source, each with the type names and `Result` string error types its
/// signature or fields name.
#[derive(Default)]
struct PublicApi(Vec<PublicItem>);

impl PublicApi {
    fn add_other(&mut self, label: String, visit: impl FnOnce(&mut TypeNames, &mut StringErrors)) {
        let mut names = TypeNames::default();
        let mut errors = StringErrors::default();
        visit(&mut names, &mut errors);
        self.0.push(PublicItem {
            label,
            type_names: names.0,
            string_errors: errors.0,
        });
    }

    fn add_signature(&mut self, label: String, sig: &syn::Signature) {
        self.add_other(label, |names, errors| {
            names.visit_signature(sig);
            errors.visit_signature(sig);
        });
    }

    fn add_type(&mut self, label: String, ty: &syn::Type) {
        self.add_other(label, |names, errors| {
            names.visit_type(ty);
            errors.visit_type(ty);
        });
    }

    fn fields(&mut self, owner: &str, fields: &syn::Fields) {
        for (at, field) in fields.iter().enumerate() {
            if matches!(field.vis, syn::Visibility::Public(_)) {
                let name = field
                    .ident
                    .as_ref()
                    .map_or_else(|| at.to_string(), ToString::to_string);
                self.add_type(format!("{owner}.{name}"), &field.ty);
            }
        }
    }
}

impl<'ast> Visit<'ast> for PublicApi {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_signature(format!("fn {}", item.sig.ident), &item.sig);
        }
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let of_trait = item.trait_.is_some();
        for member in &item.items {
            match member {
                syn::ImplItem::Fn(method)
                    if of_trait || matches!(method.vis, syn::Visibility::Public(_)) =>
                {
                    self.add_signature(format!("fn {}", method.sig.ident), &method.sig);
                }
                syn::ImplItem::Type(ty)
                    if of_trait || matches!(ty.vis, syn::Visibility::Public(_)) =>
                {
                    self.add_other(format!("type {}", ty.ident), |names, errors| {
                        names.visit_type(&ty.ty);
                        errors.visit_type(&ty.ty);
                        if is_error_assoc_type(&ty.ident)
                            && let Some(found) = string_error_type(&ty.ty)
                        {
                            errors.0.push(found);
                        }
                    });
                }
                syn::ImplItem::Const(konst)
                    if of_trait || matches!(konst.vis, syn::Visibility::Public(_)) =>
                {
                    self.add_type(format!("const {}", konst.ident), &konst.ty);
                }
                _ => {}
            }
        }
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_other(format!("trait {}", item.ident), |names, errors| {
                names.visit_generics(&item.generics);
                errors.visit_generics(&item.generics);
                for bound in &item.supertraits {
                    names.visit_type_param_bound(bound);
                    errors.visit_type_param_bound(bound);
                }
            });
            for member in &item.items {
                match member {
                    syn::TraitItem::Fn(method) => {
                        self.add_signature(format!("fn {}", method.sig.ident), &method.sig);
                    }
                    syn::TraitItem::Type(ty) => {
                        self.add_other(format!("type {}", ty.ident), |names, errors| {
                            for bound in &ty.bounds {
                                names.visit_type_param_bound(bound);
                                errors.visit_type_param_bound(bound);
                            }
                            if let Some((_, default)) = &ty.default {
                                names.visit_type(default);
                                errors.visit_type(default);
                                if is_error_assoc_type(&ty.ident)
                                    && let Some(found) = string_error_type(default)
                                {
                                    errors.0.push(found);
                                }
                            }
                        });
                    }
                    syn::TraitItem::Const(konst) => {
                        self.add_type(format!("const {}", konst.ident), &konst.ty);
                    }
                    _ => {}
                }
            }
        }
    }

    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_type(format!("type {}", item.ident), &item.ty);
        }
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_type(format!("static {}", item.ident), &item.ty);
        }
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_type(format!("const {}", item.ident), &item.ty);
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add_other("use".to_owned(), |names, _| {
                collect_use_names(&item.tree, names);
            });
        }
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.fields(&item.ident.to_string(), &item.fields);
        }
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            for variant in &item.variants {
                let owner = format!("{}::{}", item.ident, variant.ident);
                for (at, field) in variant.fields.iter().enumerate() {
                    let name = field
                        .ident
                        .as_ref()
                        .map_or_else(|| at.to_string(), ToString::to_string);
                    self.add_type(format!("{owner}.{name}"), &field.ty);
                }
            }
        }
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            syn::visit::visit_item_mod(self, item);
        }
    }
}

fn collect_use_names(tree: &syn::UseTree, names: &mut TypeNames) {
    match tree {
        syn::UseTree::Path(path) => collect_use_names(&path.tree, names),
        syn::UseTree::Name(name) => {
            names.0.insert(name.ident.to_string());
        }
        syn::UseTree::Rename(rename) => {
            names.0.insert(rename.ident.to_string());
        }
        syn::UseTree::Glob(_) => {}
        syn::UseTree::Group(group) => {
            for item in &group.items {
                collect_use_names(item, names);
            }
        }
    }
}

/// [`NO_PATH_API`]: the public items of one source `file` of a pure crate whose signature or
/// fields name `Path` or `PathBuf`. Private inline `mod` blocks are skipped; separate module
/// files are checked directly, since what the crate re-exports is not followed.
pub fn path_api(file: &str, text: &str) -> Result<Vec<Violation>> {
    let parsed = syn::parse_file(text).with_context(|| format!("parsing {file}"))?;
    let mut api = PublicApi::default();
    api.visit_file(&parsed);
    Ok(api
        .0
        .into_iter()
        .filter_map(|item| {
            let named: Vec<&str> = PATH_TYPES
                .into_iter()
                .filter(|path| item.type_names.contains(*path))
                .collect();
            (!named.is_empty()).then(|| Violation {
                rule: NO_PATH_API,
                what: format!("{file}: {} names {}", item.label, named.join(", ")),
            })
        })
        .collect())
}

/// [`NO_STRING_ERROR_API`]: the public items (functions, methods, traits, impls, fields,
/// enum variant fields, consts, statics, and type aliases) of one source `file` whose
/// `Result<T, E>` error argument `E` is `String` or `Vec<String>`, or whose associated `Err` /
/// `Error` type is `String` or `Vec<String>`.
pub fn string_error_api(file: &str, text: &str) -> Result<Vec<Violation>> {
    let parsed = syn::parse_file(text).with_context(|| format!("parsing {file}"))?;
    let mut api = PublicApi::default();
    api.visit_file(&parsed);
    let mut found = Vec::new();
    for item in api.0 {
        let mut errors = item.string_errors;
        errors.sort_unstable();
        errors.dedup();
        if !errors.is_empty() {
            found.push(Violation {
                rule: NO_STRING_ERROR_API,
                what: format!(
                    "{file}: {} uses Result<_, {}>",
                    item.label,
                    errors.join(", ")
                ),
            });
        }
    }
    Ok(found)
}
