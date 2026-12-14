//! A C++ source tree, indexed: each class's declared members (with their offsets in memory,
//! from the headers' declarations) and each method body, from `recompilation/src`.

use anyhow::{Context as _, Result};
use regex::Regex;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;
use walkdir::WalkDir;

/// One data member, as a header declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Member {
    pub(crate) name: String,
    /// The type as written, `u32`, `MtTypedArray<cEmList>`.
    pub(crate) ty: String,
    /// The member's offset in the class in memory.
    pub(crate) offset: usize,
    /// The array's dimensions, `[]` for a scalar member.
    pub(crate) dims: Vec<usize>,
}

/// A class's declaration: its bases, members and `static const` values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ClassDecl {
    /// The header it is declared in, from `recompilation/src`.
    pub(crate) header: String,
    pub(crate) bases: Vec<String>,
    pub(crate) members: Vec<Member>,
    pub(crate) constants: BTreeMap<String, usize>,
}

/// A method's body: the statements between its braces, one per line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Body {
    /// The file it is defined in, from `recompilation/src`.
    pub(crate) file: String,
    /// Its parameter list as written.
    pub(crate) params: String,
    pub(crate) lines: Vec<String>,
}

/// The patterns the index reads the sources with.
#[derive(Debug)]
struct Patterns {
    class_open: Regex,
    member: Regex,
    constant: Regex,
    alias: Regex,
    table: Regex,
    function: Regex,
    dim: Regex,
    namespace: Regex,
}

impl Patterns {
    fn get() -> Result<&'static Self, regex::Error> {
        static PATTERNS: OnceLock<Result<Patterns, regex::Error>> = OnceLock::new();
        PATTERNS
            .get_or_init(Self::new_inner)
            .as_ref()
            .map_err(Clone::clone)
    }

    fn new_inner() -> Result<Self, regex::Error> {
        Ok(Self {
            class_open: Regex::new(
                r"^(\s*)(?:class|struct) (?:alignas\(\d+\) )?([\w:]+)(?: final)?(?: : (.+))?$",
            )?,
            member: Regex::new(r"^\s+(.+?) (\w+)((?:\[\d+\])*);\s+// offset: 0x([0-9a-f]+)")?,
            constant: Regex::new(
                r"^\s+(?:static const \w+ (\w+) = (\d+)u?;|([A-Z][A-Z0-9_]*) = (\d+),?$)",
            )?,
            alias: Regex::new(r"^\s*using (\w+) = (.+);$")?,
            table: Regex::new(r"^(\s*)class (\w+) : public (?:::)?rTbl2<([\w:]+)>$")?,
            function: Regex::new(
                r"^(?:inline |__attribute__\(\(weak\)\) )?[\w:<>*& ]+? ((?:[\w<>]+::)+)(\w+)\(([^)]*)\)[^;{]*\{$",
            )?,
            dim: Regex::new(r"\[(\d+)\]")?,
            namespace: Regex::new(r"^(\s*)namespace (\w+) \{$")?,
        })
    }
}

/// The index of every header and source file.
#[derive(Debug)]
pub(crate) struct Source {
    patterns: &'static Patterns,
    /// Classes by qualified name (`cEnemyGroup::cEmList`).
    classes: BTreeMap<String, ClassDecl>,
    /// Method bodies by `Class::method`.
    bodies: BTreeMap<String, Vec<Body>>,
    /// `using` aliases.
    aliases: BTreeMap<String, String>,
    /// The aliases a class or namespace declares, by `Scope::Alias`: two classes may each
    /// declare one of the same name.
    scoped_aliases: BTreeMap<String, String>,
    /// Each `rTbl2<T>` subclass and its `T`, by class name.
    pub(crate) tables: BTreeMap<String, String>,
}

impl Source {
    /// An empty index.
    pub(crate) fn new() -> Result<Self> {
        Ok(Self {
            patterns: Patterns::get()?,
            classes: BTreeMap::new(),
            bodies: BTreeMap::new(),
            aliases: BTreeMap::new(),
            scoped_aliases: BTreeMap::new(),
            tables: BTreeMap::new(),
        })
    }

    /// Indexes every `.h` and `.cpp` under `src`.
    pub(crate) fn load(src: &Path) -> Result<Self> {
        let mut source = Self::new()?;
        let walk = WalkDir::new(src).sort_by_file_name();
        for entry in walk {
            let entry = entry.context("walking the C++ sources")?;
            let path = entry.path();
            let extension = path.extension().and_then(|extension| extension.to_str());
            if !matches!(extension, Some("h" | "cpp")) {
                continue;
            }
            let text =
                std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
            let text = String::from_utf8_lossy(&text);
            let shown = path.strip_prefix(src).unwrap_or(path);
            let shown = shown.to_string_lossy().replace('\\', "/");
            source.add(&shown, &text);
        }
        Ok(source)
    }

    /// Indexes one file's text.
    pub(crate) fn add(&mut self, file: &str, text: &str) {
        let lines: Vec<&str> = text.lines().collect();
        // The classes and namespaces open at each indentation, innermost last; a namespace's
        // name is not a class.
        let mut open: Vec<(usize, String)> = Vec::new();
        let mut index = 0;
        while index < lines.len() {
            let line = lines[index];
            if let Some(found) = self.patterns.namespace.captures(line) {
                let name = match open.last() {
                    Some((_, outer)) => format!("{outer}::{}", &found[2]),
                    None => found[2].to_owned(),
                };
                open.push((found[1].len(), name));
                index += 1;
                continue;
            }
            self.table(line, open.last().map(|(_, scope)| scope.as_str()));
            if let Some(found) = self.patterns.alias.captures(line) {
                self.aliases
                    .entry(found[1].to_owned())
                    .or_insert_with(|| found[2].to_owned());
                if let Some((_, scope)) = open.last() {
                    self.scoped_aliases
                        .insert(format!("{scope}::{}", &found[1]), found[2].to_owned());
                }
            }
            if let Some(found) = self.patterns.class_open.captures(line)
                && lines.get(index + 1).map(|next| next.trim()) == Some("{")
            {
                let indent = found[1].len();
                let name = match open.last() {
                    Some((_, outer)) if indent > 0 => format!("{outer}::{}", &found[2]),
                    _ => found[2].to_owned(),
                };
                let bases = found.get(3).map_or_else(Vec::new, |bases| {
                    bases
                        .as_str()
                        .split(", ")
                        .map(|base| base.trim_start_matches("public ").trim().to_owned())
                        .collect()
                });
                let decl = ClassDecl {
                    header: file.to_owned(),
                    bases,
                    ..ClassDecl::default()
                };
                self.classes.entry(name.clone()).or_insert(decl);
                open.push((indent, name));
                index += 2;
                continue;
            }
            if let Some((indent, _)) = open.last()
                && closes(line, *indent)
            {
                open.pop();
            } else if let Some((_, class)) = open.last() {
                let class = class.clone();
                self.member(&class, line);
            } else if let Some(found) = self.patterns.function.captures(line) {
                let class = found[1].trim_end_matches("::").to_owned();
                let end = lines[index..]
                    .iter()
                    .position(|line| *line == "}")
                    .map_or(lines.len(), |end| index + end);
                let body = Body {
                    file: file.to_owned(),
                    params: found[3].to_owned(),
                    lines: lines[index + 1..end]
                        .iter()
                        .map(|line| (*line).to_owned())
                        .collect(),
                };
                self.bodies
                    .entry(format!("{class}::{}", &found[2]))
                    .or_default()
                    .push(body);
                index = end;
            }
            index += 1;
        }
    }

    /// Indexes one text given beside the sources: each method it defines replaces the bodies
    /// indexed before (a stubbed `load` gives way to the one the text reads).
    pub(crate) fn supply(&mut self, file: &str, text: &str) {
        self.add(file, text);
        for bodies in self.bodies.values_mut() {
            if bodies.iter().any(|body| body.file == file) {
                bodies.retain(|body| body.file == file);
            }
        }
    }

    /// Records `line` when it declares an `rTbl2<T>` subclass: one declared in a namespace
    /// (`rAcquirement::rAbilityData`) by its qualified name, as its methods' definitions name
    /// it.
    fn table(&mut self, line: &str, scope: Option<&str>) {
        let Some(found) = self.patterns.table.captures(line) else {
            return;
        };
        let name = match scope {
            Some(outer) if !found[1].is_empty() => format!("{outer}::{}", &found[2]),
            _ => found[2].to_owned(),
        };
        self.tables.insert(name, found[3].to_owned());
    }

    fn member(&mut self, class: &str, line: &str) {
        let Some(decl) = self.classes.get_mut(class) else {
            return;
        };
        if let Some(found) = self.patterns.member.captures(line) {
            let ty = found[1].trim_start_matches("mutable ").to_owned();
            if ty.starts_with("static ") {
                return;
            }
            let dims = self
                .patterns
                .dim
                .captures_iter(&found[3])
                .filter_map(|dim| dim[1].parse().ok())
                .collect();
            let offset = usize::from_str_radix(&found[4], 16).unwrap_or_default();
            decl.members.push(Member {
                name: found[2].to_owned(),
                ty,
                offset,
                dims,
            });
        } else if let Some(found) = self.patterns.constant.captures(line) {
            // A `static const` member, or an enumerator of an enum the class declares.
            let (name, value) = match (found.get(1), found.get(2)) {
                (Some(name), Some(value)) => (name, value),
                _ => match (found.get(3), found.get(4)) {
                    (Some(name), Some(value)) => (name, value),
                    _ => return,
                },
            };
            if let Ok(value) = value.as_str().parse() {
                decl.constants.insert(name.as_str().to_owned(), value);
            }
        }
    }

    /// The class `name` names, qualified or bare (a nested class by its last parts when only one
    /// class has them).
    pub(crate) fn class(&self, name: &str) -> Option<(&str, &ClassDecl)> {
        let name = name.trim_start_matches("::");
        if let Some((key, decl)) = self.classes.get_key_value(name) {
            return Some((key, decl));
        }
        let suffix = format!("::{name}");
        let mut found = self
            .classes
            .iter()
            .filter(|(key, _)| key.ends_with(&suffix));
        let first = found.next()?;
        found
            .next()
            .is_none()
            .then_some((first.0.as_str(), first.1))
    }

    /// The class's member `name`, searched in the class and then its bases, depth first.
    pub(crate) fn member_of(&self, class: &str, name: &str) -> Option<Member> {
        // A template's instance (`cResPath<rSoundRequest>`) has the template's members.
        let template = class.split('<').next().unwrap_or(class).trim();
        let (_, decl) = self.class(class).or_else(|| self.class(template))?;
        if let Some(member) = decl.members.iter().find(|member| member.name == name) {
            return Some(member.clone());
        }
        decl.bases
            .iter()
            .find_map(|base| self.member_of(base, name))
    }

    /// A `static const` of the class or a base.
    pub(crate) fn constant(&self, class: &str, name: &str) -> Option<usize> {
        let (_, decl) = self.class(class)?;
        decl.constants
            .get(name)
            .copied()
            .or_else(|| decl.bases.iter().find_map(|base| self.constant(base, name)))
    }

    /// Whether `class` is `base` or derives from it, matched by the base's name without its
    /// namespace and template arguments.
    pub(crate) fn derives(&self, class: &str, base: &str) -> bool {
        if bare(class) == base {
            return true;
        }
        self.class(class)
            .is_some_and(|(_, decl)| decl.bases.iter().any(|next| self.derives(next, base)))
    }

    /// Every class that derives from `base`, not `base` itself, by name.
    pub(crate) fn subclasses<'a>(&'a self, base: &'a str) -> impl Iterator<Item = &'a str> {
        self.classes
            .keys()
            .map(String::as_str)
            .filter(move |class| bare(class) != base && self.derives(class, base))
    }

    /// The method `Class::method` whose one parameter is a `MtDataReader&`, found in the class
    /// or, failing that, its bases; with the class that defines it.
    pub(crate) fn reader_method(&self, class: &str, method: &str) -> Option<(String, &Body)> {
        let (key, decl) = self.class(class)?;
        let own = self
            .bodies
            .get(&format!("{key}::{method}"))
            .and_then(|bodies| {
                bodies.iter().find(|body| {
                    body.params.starts_with("MtDataReader&") && !body.params.contains(',')
                })
            });
        if let Some(body) = own {
            return Some((key.to_owned(), body));
        }
        decl.bases
            .iter()
            .find_map(|base| self.reader_method(base, method))
    }

    /// Every class with a `load(MtStream& …)` body (a resource's own load), with the body.
    pub(crate) fn stream_loads(&self) -> impl Iterator<Item = (&str, &Body)> {
        self.bodies.iter().filter_map(|(key, bodies)| {
            let class = key.strip_suffix("::load")?;
            let body = bodies
                .iter()
                .find(|body| body.params.starts_with("MtStream&"))?;
            Some((class, body))
        })
    }

    /// What the alias `ty` stands for as `class` names it: declared in the class or a class
    /// or namespace around it, innermost first.
    pub(crate) fn scoped_alias(&self, class: &str, ty: &str) -> Option<&str> {
        let mut scope = self.class(class).map_or(class, |(key, _)| key);
        loop {
            if let Some(found) = self.scoped_aliases.get(&format!("{scope}::{ty}")) {
                return Some(found);
            }
            scope = scope.rsplit_once("::")?.0;
        }
    }

    /// Every body of `Class::method`.
    pub(crate) fn bodies(&self, class: &str, method: &str) -> &[Body] {
        self.bodies
            .get(&format!("{class}::{method}"))
            .map_or(&[], Vec::as_slice)
    }

    /// The type and each type its alias stands for, in turn (`BitData`, `u64`, `unsigned
    /// long`).
    pub(crate) fn spellings<'a>(&'a self, ty: &'a str) -> Vec<&'a str> {
        let mut chain = vec![ty];
        while chain.len() < 8
            && let Some(next) = chain
                .last()
                .and_then(|last| self.aliases.get(bare_alias(last)))
        {
            chain.push(next);
        }
        chain
    }
}

/// Whether `line` closes the class or namespace opened at `indent`: `};`, `}`, or
/// `}  // namespace rAcquirement`.
fn closes(line: &str, indent: usize) -> bool {
    let lead = line
        .get(..indent)
        .is_some_and(|lead| lead.trim().is_empty());
    lead && line.get(indent..).is_some_and(|rest| {
        let code = rest.split_once("//").map_or(rest, |(code, _)| code);
        code.starts_with("};") || code.trim_end() == "}"
    })
}

/// An alias's name as a member's type spells it, without the class or namespace it is in.
fn bare_alias(ty: &str) -> &str {
    if ty.contains('<') {
        return ty;
    }
    ty.rsplit("::").next().unwrap_or(ty)
}

/// A type's name without its namespace and template arguments: `nDDOUtility::cBitSet<128>` is
/// `cBitSet`.
pub(crate) fn bare(ty: &str) -> &str {
    let ty = ty.split('<').next().unwrap_or(ty);
    ty.rsplit("::").next().unwrap_or(ty).trim()
}
