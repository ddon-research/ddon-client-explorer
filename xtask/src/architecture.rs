//! The workspace's architecture rules. Each rule is a function that returns the violations it
//! finds, each naming the rule and the offending edge or path; `tests/it/architecture.rs` runs
//! every rule over the workspace as a named test.
//!
//! The rules read two tables under [`TABLE_DIR`]:
//!
//! - `crates.tsv`: each workspace crate's layer and the workspace crates it may depend on, as a
//!   dependency and as a dev-dependency. A crate missing from it is refused.
//! - `externals.tsv`: each heavy third-party crate and the workspace crates that may depend on
//!   it, so a format library or a thread pool stays in its adapter.
//!
//! The rules are per crate: a module of a crate (one per format version, say) is free to
//! depend on whatever its crate may.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;
use syn::visit::Visit;

/// The folder of the rules' tables, under the workspace root.
pub const TABLE_DIR: &str = "xtask/architecture";

/// A crate's layer, which says what it may depend on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// The domain: bytes in, bytes out; no file system, environment, process or network.
    Pure,
    /// The edge: the file system, the environment, threads; it composes pure crates.
    Adapter,
    /// An application: a command line or a window over the adapters.
    App,
    /// A development tool: the checks and generators.
    Tool,
    /// A test kit, only ever a dev-dependency.
    TestKit,
}

impl Layer {
    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pure" => Self::Pure,
            "adapter" => Self::Adapter,
            "app" => Self::App,
            "tool" => Self::Tool,
            "test-kit" => Self::TestKit,
            _ => return None,
        })
    }

    /// The layers a crate of this layer may depend on (a dev-dependency aside).
    fn may_use(self, other: Self) -> bool {
        match self {
            Self::Pure => other == Self::Pure,
            Self::Adapter | Self::App | Self::TestKit => {
                matches!(other, Self::Pure | Self::Adapter)
            }
            Self::Tool => matches!(other, Self::Pure | Self::Adapter | Self::App),
        }
    }
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pure => "pure",
            Self::Adapter => "adapter",
            Self::App => "app",
            Self::Tool => "tool",
            Self::TestKit => "test-kit",
        })
    }
}

/// How a crate depends on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    /// `[dependencies]`.
    Normal,
    /// `[dev-dependencies]`.
    Dev,
    /// `[build-dependencies]`.
    Build,
}

impl fmt::Display for DependencyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Normal => "dependency",
            Self::Dev => "dev-dependency",
            Self::Build => "build-dependency",
        })
    }
}

/// One declared dependency of a workspace crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The dependency's package name.
    pub name: String,
    /// How it is declared.
    pub kind: DependencyKind,
}

/// A workspace crate as `cargo metadata` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The package name.
    pub name: String,
    /// The folder of its manifest.
    pub dir: PathBuf,
    /// Its declared dependencies, the workspace's and the third-party ones.
    pub dependencies: Vec<Dependency>,
}

/// The workspace crates of `cargo metadata --format-version 1 --no-deps`'s output.
pub fn packages(metadata: &str) -> Result<Vec<Package>> {
    let value: Value = serde_json::from_str(metadata).context("cargo metadata's JSON")?;
    let packages = value["packages"]
        .as_array()
        .context("cargo metadata without `packages`")?;
    packages
        .iter()
        .map(|package| {
            let text = |value: &Value, key: &str| {
                value[key]
                    .as_str()
                    .map(str::to_owned)
                    .with_context(|| format!("cargo metadata: a package without `{key}`"))
            };
            let manifest = PathBuf::from(text(package, "manifest_path")?);
            let dependencies = package["dependencies"]
                .as_array()
                .context("cargo metadata: a package without `dependencies`")?
                .iter()
                .map(|dependency| {
                    let kind = match dependency["kind"].as_str() {
                        None => DependencyKind::Normal,
                        Some("dev") => DependencyKind::Dev,
                        Some("build") => DependencyKind::Build,
                        Some(other) => bail!("cargo metadata: dependency kind `{other}`"),
                    };
                    Ok(Dependency {
                        name: text(dependency, "name")?,
                        kind,
                    })
                })
                .collect::<Result<_>>()?;
            Ok(Package {
                name: text(package, "name")?,
                dir: manifest.parent().map_or_else(PathBuf::new, PathBuf::from),
                dependencies,
            })
        })
        .collect()
}

/// A crate's row of `crates.tsv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrateRule {
    /// Its layer.
    pub layer: Layer,
    /// The workspace crates it may depend on.
    pub dependencies: BTreeSet<String>,
    /// The workspace crates it may dev-depend on.
    pub dev_dependencies: BTreeSet<String>,
}

/// The rules' tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tables {
    /// Each workspace crate's row, by name.
    pub crates: BTreeMap<String, CrateRule>,
    /// Each heavy third-party crate and the workspace crates that may depend on it.
    pub externals: BTreeMap<String, BTreeSet<String>>,
}

/// A table's rows: tab-separated cells, `#` lines and empty lines left out; a cell's list is
/// space-separated, `-` for none.
fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
}

fn list(cell: &str) -> BTreeSet<String> {
    cell.split_whitespace()
        .filter(|name| *name != "-")
        .map(str::to_owned)
        .collect()
}

impl Tables {
    /// The tables from `crates.tsv`'s and `externals.tsv`'s texts.
    pub fn parse(crates: &str, externals: &str) -> Result<Self> {
        let mut tables = Self::default();
        for row in rows(crates) {
            let [name, layer, dependencies, dev] = row[..] else {
                bail!("crates.tsv: a row of {} cells, not 4: {row:?}", row.len());
            };
            let layer = Layer::parse(layer)
                .with_context(|| format!("crates.tsv: {name}: no layer `{layer}`"))?;
            tables.crates.insert(
                name.to_owned(),
                CrateRule {
                    layer,
                    dependencies: list(dependencies),
                    dev_dependencies: list(dev),
                },
            );
        }
        for row in rows(externals) {
            let [name, holders] = row[..] else {
                bail!(
                    "externals.tsv: a row of {} cells, not 2: {row:?}",
                    row.len()
                );
            };
            tables.externals.insert(name.to_owned(), list(holders));
        }
        Ok(tables)
    }
}

/// One rule broken: the rule, and the edge or path that breaks it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// The rule, as its test is named.
    pub rule: &'static str,
    /// What breaks it.
    pub what: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.rule, self.what)
    }
}

/// The rule that every crate has a row and depends only on the workspace crates its row
/// allows.
pub const ALLOWED_EDGES: &str = "each crate depends only on the workspace crates its row allows";

/// The rule that a crate depends only on crates of the layers its own may use, and on a test
/// kit only as a dev-dependency.
pub const LAYERS: &str = "a crate depends only on the layers its layer may use";

/// The rule that a heavy third-party crate is a dependency only of the crates its row names.
pub const HEAVY: &str = "a heavy third-party crate stays in the crates its row names";

/// The rule that a pure crate's sources name no file system, environment, process or network
/// path.
pub const PURE_SOURCES: &str =
    "a pure crate touches no file system, environment, process or network";

/// Each dependency of a workspace crate on another, with the crate.
fn workspace_dependencies(packages: &[Package]) -> Vec<(&Package, &Dependency)> {
    let members: BTreeSet<&str> = packages.iter().map(|p| p.name.as_str()).collect();
    packages
        .iter()
        .flat_map(|package| {
            package
                .dependencies
                .iter()
                .map(move |dependency| (package, dependency))
        })
        .filter(|(_, dependency)| members.contains(dependency.name.as_str()))
        .collect()
}

/// [`ALLOWED_EDGES`]: each workspace dependency against its crate's row.
pub fn allowed_edges(tables: &Tables, packages: &[Package]) -> Vec<Violation> {
    let mut found: Vec<Violation> = packages
        .iter()
        .filter(|package| !tables.crates.contains_key(&package.name))
        .map(|package| Violation {
            rule: ALLOWED_EDGES,
            what: format!("{} has no row in {TABLE_DIR}/crates.tsv", package.name),
        })
        .collect();
    for (package, dependency) in workspace_dependencies(packages) {
        let Some(rule) = tables.crates.get(&package.name) else {
            continue;
        };
        let allowed = match dependency.kind {
            DependencyKind::Normal | DependencyKind::Build => &rule.dependencies,
            DependencyKind::Dev => &rule.dev_dependencies,
        };
        if !allowed.contains(&dependency.name) {
            found.push(Violation {
                rule: ALLOWED_EDGES,
                what: format!(
                    "{} -> {} ({}) is not in its row of {TABLE_DIR}/crates.tsv",
                    package.name, dependency.name, dependency.kind
                ),
            });
        }
    }
    found
}

/// [`LAYERS`]: each workspace dependency against the two crates' layers.
pub fn layers(tables: &Tables, packages: &[Package]) -> Vec<Violation> {
    let mut found = Vec::new();
    for (package, dependency) in workspace_dependencies(packages) {
        let (Some(from), Some(to)) = (
            tables.crates.get(&package.name),
            tables.crates.get(&dependency.name),
        ) else {
            continue;
        };
        let refused = if to.layer == Layer::TestKit {
            dependency.kind != DependencyKind::Dev
        } else {
            dependency.kind != DependencyKind::Dev && !from.layer.may_use(to.layer)
        };
        if refused {
            found.push(Violation {
                rule: LAYERS,
                what: format!(
                    "{} ({}) -> {} ({}) as a {}",
                    package.name, from.layer, dependency.name, to.layer, dependency.kind
                ),
            });
        }
    }
    found
}

/// [`HEAVY`]: each dependency (not a dev-dependency) on a crate of `externals.tsv`.
pub fn heavy(tables: &Tables, packages: &[Package]) -> Vec<Violation> {
    let mut found = Vec::new();
    for package in packages {
        for dependency in &package.dependencies {
            let Some(holders) = tables.externals.get(&dependency.name) else {
                continue;
            };
            if dependency.kind != DependencyKind::Dev && !holders.contains(&package.name) {
                found.push(Violation {
                    rule: HEAVY,
                    what: format!(
                        "{} -> {} ({}); {TABLE_DIR}/externals.tsv allows it in {}",
                        package.name,
                        dependency.name,
                        dependency.kind,
                        holders.iter().cloned().collect::<Vec<_>>().join(", ")
                    ),
                });
            }
        }
    }
    found
}

/// The modules a pure crate may not name.
pub const IMPURE: [&str; 4] = ["std::fs", "std::env", "std::process", "std::net"];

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

/// The rule that, of the library crates (the pure and adapter layers), only [`FS_CRATE`]
/// touches the file system.
pub const FS_LIBRARY: &str = "only ddon-client-fs among the library crates touches the file system";

/// The one library crate that reads the file system: the client folder's adapter.
pub const FS_CRATE: &str = "ddon-client-fs";

/// [`FS_LIBRARY`]: the paths of one source `file` of the library crate `package` that name
/// `std::fs`, none where `package` is [`FS_CRATE`].
pub fn file_system_source(package: &str, file: &str, text: &str) -> Result<Vec<Violation>> {
    if package == FS_CRATE {
        return Ok(Vec::new());
    }
    naming(FS_LIBRARY, &["std::fs"], file, text)
}

/// The rule that a pure crate's public API takes and gives no file-system path.
pub const NO_PATH_API: &str = "a pure crate's public API names no Path or PathBuf";

/// The types a pure crate's public API may not name: a file-system path, by its last segment.
const PATH_TYPES: [&str; 2] = ["Path", "PathBuf"];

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

/// The public items of a source, each with the type names its signature or fields name.
#[derive(Default)]
struct PublicApi(Vec<(String, BTreeSet<String>)>);

impl PublicApi {
    fn add(&mut self, item: String, visit: impl FnOnce(&mut TypeNames)) {
        let mut names = TypeNames::default();
        visit(&mut names);
        self.0.push((item, names.0));
    }

    fn fields(&mut self, owner: &str, fields: &syn::Fields) {
        for (at, field) in fields.iter().enumerate() {
            if matches!(field.vis, syn::Visibility::Public(_)) {
                let name = field
                    .ident
                    .as_ref()
                    .map_or_else(|| at.to_string(), ToString::to_string);
                self.add(format!("{owner}.{name}"), |names| {
                    names.visit_type(&field.ty);
                });
            }
        }
    }
}

impl<'ast> Visit<'ast> for PublicApi {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add(format!("fn {}", item.sig.ident), |names| {
                names.visit_signature(&item.sig);
            });
        }
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let of_trait = item.trait_.is_some();
        for member in &item.items {
            match member {
                syn::ImplItem::Fn(method)
                    if of_trait || matches!(method.vis, syn::Visibility::Public(_)) =>
                {
                    self.add(format!("fn {}", method.sig.ident), |names| {
                        names.visit_signature(&method.sig);
                    });
                }
                syn::ImplItem::Type(ty)
                    if of_trait || matches!(ty.vis, syn::Visibility::Public(_)) =>
                {
                    self.add(format!("type {}", ty.ident), |names| {
                        names.visit_type(&ty.ty);
                    });
                }
                syn::ImplItem::Const(konst)
                    if of_trait || matches!(konst.vis, syn::Visibility::Public(_)) =>
                {
                    self.add(format!("const {}", konst.ident), |names| {
                        names.visit_type(&konst.ty);
                    });
                }
                _ => {}
            }
        }
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            for member in &item.items {
                match member {
                    syn::TraitItem::Fn(method) => {
                        self.add(format!("fn {}", method.sig.ident), |names| {
                            names.visit_signature(&method.sig);
                        });
                    }
                    syn::TraitItem::Type(ty) => {
                        self.add(format!("type {}", ty.ident), |names| {
                            for bound in &ty.bounds {
                                names.visit_type_param_bound(bound);
                            }
                            if let Some((_, default)) = &ty.default {
                                names.visit_type(default);
                            }
                        });
                    }
                    syn::TraitItem::Const(konst) => {
                        self.add(format!("const {}", konst.ident), |names| {
                            names.visit_type(&konst.ty);
                        });
                    }
                    _ => {}
                }
            }
        }
    }

    fn visit_item_type(&mut self, item: &'ast syn::ItemType) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add(format!("type {}", item.ident), |names| {
                names.visit_type(&item.ty);
            });
        }
    }

    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add(format!("static {}", item.ident), |names| {
                names.visit_type(&item.ty);
            });
        }
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add(format!("const {}", item.ident), |names| {
                names.visit_type(&item.ty);
            });
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        if matches!(item.vis, syn::Visibility::Public(_)) {
            self.add("use".to_owned(), |names| {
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
                    self.add(format!("{owner}.{name}"), |names| {
                        names.visit_type(&field.ty);
                    });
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
/// fields name `Path` or `PathBuf`. A `pub` item of a private module counts: what the crate
/// re-exports is not followed.
pub fn path_api(file: &str, text: &str) -> Result<Vec<Violation>> {
    let parsed = syn::parse_file(text).with_context(|| format!("parsing {file}"))?;
    let mut api = PublicApi::default();
    api.visit_file(&parsed);
    Ok(api
        .0
        .into_iter()
        .filter_map(|(item, names)| {
            let named: Vec<&str> = PATH_TYPES
                .into_iter()
                .filter(|path| names.contains(*path))
                .collect();
            (!named.is_empty()).then(|| Violation {
                rule: NO_PATH_API,
                what: format!("{file}: {item} names {}", named.join(", ")),
            })
        })
        .collect())
}

/// The workspace crates of `layer`.
pub fn crates_of(tables: &Tables, layer: Layer) -> Vec<&str> {
    tables
        .crates
        .iter()
        .filter(|(_, rule)| rule.layer == layer)
        .map(|(name, _)| name.as_str())
        .collect()
}
