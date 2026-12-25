//! What the content tabs show of one record: its bytes, read once through the source when it
//! is selected, as a document, its class's fields, pages of hex, and the resources it names,
//! one level at a time.

use crate::tree::Entry;
use ddon_client::FieldRow;
use ddon_client::Layout;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, Need, Reading, Reference, ResourceKey};
use ddon_client::dti;
use ddon_client::enrich::{Enricher, Translation};
use ddon_client::index::{ArchiveIndex, ByteSource, ClientBuild, Held, Holder, SourceName};
use ddon_client::resolve::{ClientArchives, Completeness, Node, Origin, Resolver, Status};
use ddon_client::shader_package::ShaderPackage;
use ddon_client::shader_package::{hlsl, program};
use ddon_client::{BuildNumber, Platform};
use ddon_export::document::{self, ClientEnricher, ClientReader, TextForm, Views};
use std::fmt::Write as _;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// The bytes one hex page shows.
pub const PAGE: usize = 4096;

static NEXT_RECORDS_GENERATION: AtomicU64 = AtomicU64::new(1);

struct ReadingCache {
    generation: u64,
    effect: OnceLock<Option<Arc<ddon_client::shader::Effect>>>,
    objects: OnceLock<Option<ddon_client::om_param::Table>>,
    shader_package: OnceLock<Result<ShaderPackage, String>>,
}

impl Default for ReadingCache {
    fn default() -> Self {
        Self {
            generation: NEXT_RECORDS_GENERATION.fetch_add(1, Ordering::Relaxed),
            effect: OnceLock::new(),
            objects: OnceLock::new(),
            shader_package: OnceLock::new(),
        }
    }
}

/// What a reader of the client's records needs: its index, its files and the cipher.
#[derive(Clone)]
pub struct Records {
    /// The index of the client's archives.
    pub index: Arc<ArchiveIndex>,
    /// The client's files.
    pub source: Arc<dyn ByteSource>,
    /// The archives' cipher.
    pub cipher: Arc<Cipher>,
    build: ClientBuild,
    cache: Arc<ReadingCache>,
}

impl Records {
    /// Creates a new [`Records`] with an empty lazy reading cache and the default season 2 PC
    /// build (`02030004`).
    pub fn new(index: Arc<ArchiveIndex>, source: Arc<dyn ByteSource>, cipher: Arc<Cipher>) -> Self {
        Self {
            index,
            source,
            cipher,
            build: ClientBuild {
                platform: Platform::Pc,
                number: BuildNumber::new(2_030_004),
            },
            cache: Arc::new(ReadingCache::default()),
        }
    }

    /// Sets the client build used when reading build-disambiguated resources.
    #[must_use]
    pub const fn with_build(mut self, build: ClientBuild) -> Self {
        self.build = build;
        self
    }

    /// Returns the client build associated with these records.
    pub const fn build(&self) -> ClientBuild {
        self.build
    }

    /// Updates the client build associated with these records.
    pub const fn set_build(&mut self, build: ClientBuild) {
        self.build = build;
    }
    /// The bytes of what `held` names: a record's decoded bytes, read from its stored bytes
    /// alone through a stream of them, or a loose file's.
    ///
    /// # Errors
    ///
    /// Why the record or the file does not read.
    pub fn read_held(&self, held: &Held) -> Result<Vec<u8>, String> {
        match held {
            Held::Record(holder) => self.read(holder),
            Held::Loose(name) => self
                .source
                .read(&SourceName::Loose(name.clone()))
                .map_err(|error| error.to_string()),
        }
    }

    /// The decoded bytes of `holder`'s record, read from its stored bytes alone, through a
    /// stream of them.
    ///
    /// # Errors
    ///
    /// Why the record does not read.
    pub fn read(&self, holder: &Holder) -> Result<Vec<u8>, String> {
        let mut reader = self
            .index
            .open_entry(holder, self.source.as_ref(), &self.cipher)
            .map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        Ok(bytes)
    }

    /// The file at `path` (`/` between folders, with its extension), as an enricher names
    /// it: a loose file, or else the record its path names as an unpacked client folder
    /// lays it out (`ui/gui_cmn/ui/00_message/common/stage_list.gmd` is
    /// `ui\00_message\common\stage_list` in `ui/gui_cmn.arc`), or else the first record of
    /// that path and extension.
    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(loose) = self.index.loose_file(path)
            && let Ok(bytes) = self.source.read(&SourceName::Loose(loose.to_owned()))
        {
            return Some(bytes);
        }
        let (_, extension) = path.rsplit_once('.')?;
        let type_id = dti::type_id_of(extension)?;
        let holder = self.index.find_file(path, type_id)?;
        self.read(holder).ok()
    }

    /// The routes a dependency is looked up through, with `own` (if any) searched first.
    pub fn resolver_for<'a>(&'a self, own: Option<&'a str>) -> Resolver<'a> {
        Resolver {
            native: Some(self.source.as_ref()),
            archives: Some(ClientArchives {
                index: &self.index,
                source: self.source.as_ref(),
                cipher: &self.cipher,
                own,
            }),
            ..Resolver::default()
        }
    }

    /// The routes a dependency is looked up through: the index of the client's archives.
    pub fn resolver(&self) -> Resolver<'_> {
        self.resolver_for(None)
    }

    /// Monotonic generation identifier for this [`Records`] instance and its cache.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.cache.generation
    }

    /// Generation token for the cached effect file when available.
    #[must_use]
    pub fn effect_id(&self) -> Option<u64> {
        self.effect().map(|_| self.cache.generation)
    }

    /// Generation token for the cached PC root shader package when available.
    #[must_use]
    pub fn spkg_id(&self) -> Option<u64> {
        self.shader_package().ok().map(|_| self.cache.generation)
    }

    /// The client's cached effect file, read once on demand.
    pub fn effect(&self) -> Option<&ddon_client::shader::Effect> {
        self.cache
            .effect
            .get_or_init(|| self.load_effect_arc())
            .as_deref()
    }

    /// Shared handle to the client's cached effect file, read once on demand.
    pub fn effect_arc(&self) -> Option<Arc<ddon_client::shader::Effect>> {
        self.cache
            .effect
            .get_or_init(|| self.load_effect_arc())
            .as_ref()
            .map(Arc::clone)
    }

    fn load_effect_arc(&self) -> Option<Arc<ddon_client::shader::Effect>> {
        crate::model3d::effect(self).ok().map(Arc::new)
    }

    /// The client's cached object parameter table (`rOmParamTable`), read once on demand.
    pub fn object_table(&self) -> Option<&ddon_client::om_param::Table> {
        self.cache
            .objects
            .get_or_init(|| ddon_client::index::object_table(&self.resolver()).ok())
            .as_ref()
    }

    /// The client's cached PC root shader package (`sc/dx9/root.spkg`), read once on demand.
    ///
    /// # Errors
    ///
    /// Returns an explanation when no root shader package is present or fails to parse.
    pub fn shader_package(&self) -> Result<&ShaderPackage, &str> {
        self.cache
            .shader_package
            .get_or_init(|| crate::model3d::root_shader_package(self))
            .as_ref()
            .map_err(String::as_str)
    }

    /// The reading context for `key` in `layout`, loading only the tables its class uses.
    fn reading_for(&self, key: &ResourceKey, layout: Layout) -> Reading<'_> {
        let needs_effect =
            key.type_id() == dti::type_id_of_class(ddon_client::material::Material::CLASS);
        let needs_objects = matches!(key, ResourceKey::Record { .. });
        Reading {
            layout,
            effect: needs_effect.then(|| self.effect()).flatten(),
            objects: needs_objects.then(|| self.object_table()).flatten(),
        }
    }

    /// The archive path of `id`'s resolved `origin`, when `origin` names an indexed entry.
    pub(crate) fn id_path(&self, id: dti::ResPathId, origin: Option<&Origin>) -> Option<String> {
        let (Origin::OwnArchive {
            archive, record, ..
        }
        | Origin::Indexed {
            archive, record, ..
        }) = origin?
        else {
            return None;
        };
        let normalized = archive.replace('\\', "/");
        self.index
            .holders_of_key(id)
            .iter()
            .find(|holder| {
                holder.record == *record
                    && self
                        .index
                        .archive_of(holder)
                        .replace('\\', "/")
                        .eq_ignore_ascii_case(&normalized)
            })
            .map(|holder| holder.info.path_text())
    }
}

/// The record selected, and its bytes, shared by every tab.
#[derive(Clone)]
pub struct Selected {
    /// The record.
    pub entry: Entry,
    /// The name of the archive that holds it.
    pub archive: String,
    /// Its decoded bytes, or why they do not read.
    pub bytes: Result<Arc<Vec<u8>>, String>,
}

impl Selected {
    /// The bytes the archive stores the record in; a loose file's, the bytes read.
    pub fn stored(&self) -> u64 {
        match &self.entry.held {
            Held::Record(holder) => u64::from(holder.info.datasize),
            Held::Loose(_) => self
                .bytes
                .as_ref()
                .map_or(0, |bytes| u64::try_from(bytes.len()).unwrap_or(u64::MAX)),
        }
    }

    /// The record's class.
    pub fn class(&self) -> Option<&'static ClassInfo> {
        catalog::by_class(self.entry.class)
    }

    /// The archive that holds this record, or `None` when it is a loose file.
    pub fn own_archive(&self) -> Option<&str> {
        self.entry.archive.map(|_| self.archive.as_str())
    }
}

/// The text tab: the record as a JSON document, named from the client's files, with each
/// shader program of a shader package after it as HLSL. A name from a message file carries
/// `translation`'s Japanese and English text where it has the message.
///
/// # Errors
///
/// The library's refusal: a class it does not read, or a file of a version it does not know.
pub fn text(
    selected: &Selected,
    records: &Records,
    build: ClientBuild,
    translation: Option<&Translation>,
) -> Result<String, String> {
    let bytes = selected.bytes.as_ref().map_err(Clone::clone)?;
    if selected.entry.class == crate::tree::OTHER_CLASS {
        return other_text(bytes, &selected.entry.extension);
    }
    let class = selected
        .class()
        .ok_or_else(|| format!("no class {}", selected.entry.class))?;
    let file_records = records.clone();
    let reader: ClientReader = Box::new(move |path| file_records.file(path));
    let enricher: ClientEnricher = Enricher::new(reader, translation.cloned());
    let views = Views {
        effect: None,
        enricher: Some(&enricher),
        file: None,
    };
    let name = selected.entry.name();
    let exported = document::export_viewed(class, bytes, build, TextForm::Json, &name, &views)
        .map_err(|error| format!("{}: {error}", selected.entry.class))?;
    let mut text = String::from_utf8_lossy(&exported.document).into_owned();
    if class.class == "rShaderPackage" {
        text.push_str(&shaders(bytes));
    }
    Ok(text)
}

fn other_text(bytes: &[u8], extension: &str) -> Result<String, String> {
    let is_text_ext = matches!(
        extension.to_ascii_lowercase().as_str(),
        "txt" | "tags" | "hlp" | "ini" | "cfg" | "log" | "csv" | "json" | "xml" | "yaml" | "yml"
    );
    if is_text_ext && !bytes.contains(&0) {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }
    Err(format!(
        "non-class binary resource (.{extension}): inspect in Hex or Extract Raw"
    ))
}

/// Each program of a shader package, its token stream checked and decompiled to HLSL.
fn shaders(bytes: &[u8]) -> String {
    let mut text = String::new();
    let package = match ShaderPackage::read(bytes, Layout::Pc) {
        Ok(package) => package,
        Err(error) => return format!("\n// programs: {error}\n"),
    };
    let Some(package) = package.package() else {
        return "\n// programs: a package of this version is kept as bytes\n".to_owned();
    };
    for listed in package.listed() {
        let code = &listed.program.code;
        let _ = writeln!(
            text,
            "\n// program {} ({:?}) at {}",
            listed.index, listed.stage, listed.offset
        );
        if let Err(error) = program::read_token_stream(code) {
            let _ = writeln!(text, "// token stream: {error}");
            continue;
        }
        match hlsl::decompile(code) {
            Ok(hlsl) => text.push_str(&hlsl),
            Err(error) => {
                let _ = writeln!(text, "// {error}");
            }
        }
    }
    text
}

/// The fields tab: the class's fields in the PC layout.
pub fn fields(selected: &Selected) -> Vec<FieldRow> {
    selected
        .class()
        .map_or_else(Vec::new, |class| class.field_table(Layout::Pc))
}

/// One row of the Fields tab: the PC layout row paired with its PS4 offset and width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedFieldRow {
    /// The field in the PC layout.
    pub pc: FieldRow,
    /// Its offset in the PS4 layout, where fixed.
    pub ps4_offset: Option<usize>,
    /// Its width in the PS4 layout, where fixed.
    pub ps4_width: Option<usize>,
}

/// The class's fields in the PC layout paired with their PS4 offsets and widths.
pub fn paired_fields(selected: &Selected) -> Vec<PairedFieldRow> {
    let Some(class) = selected.class() else {
        return Vec::new();
    };
    let pc_rows = class.field_table(Layout::Pc);
    let ps4_rows = class.field_table(Layout::Ps4);
    let ps4_by_key: std::collections::BTreeMap<(&'static str, &'static str), &FieldRow> = ps4_rows
        .iter()
        .map(|row| ((row.record, row.name), row))
        .collect();
    pc_rows
        .into_iter()
        .enumerate()
        .map(|(at, pc)| {
            let ps4 = ps4_rows
                .get(at)
                .filter(|row| row.record == pc.record && row.name == pc.name)
                .or_else(|| ps4_by_key.get(&(pc.record, pc.name)).copied());
            PairedFieldRow {
                pc,
                ps4_offset: ps4.and_then(|row| row.offset),
                ps4_width: ps4.and_then(|row| row.width),
            }
        })
        .collect()
}

/// Keeps only field rows whose record, name or kind contain every whitespace-separated term
/// of `query` (case-insensitive).
pub fn filter_fields(rows: &[PairedFieldRow], query: &str) -> Vec<PairedFieldRow> {
    let lower = query.to_lowercase();
    let terms: Vec<&str> = lower.split_whitespace().collect();
    if terms.is_empty() {
        return rows.to_vec();
    }
    rows.iter()
        .filter(|row| {
            let record = row.pc.record.to_lowercase();
            let name = row.pc.name.to_lowercase();
            let kind = row.pc.kind.to_lowercase();
            terms
                .iter()
                .all(|term| record.contains(term) || name.contains(term) || kind.contains(term))
        })
        .cloned()
        .collect()
}

/// The hex tab's page `page` of `bytes`: sixteen bytes a line, each line's offset first,
/// followed by its hex bytes and a printable ASCII column.
pub fn hex_page(bytes: &[u8], page: usize) -> String {
    let start = page.saturating_mul(PAGE).min(bytes.len());
    let end = start.saturating_add(PAGE).min(bytes.len());
    let mut text = String::new();
    for (line, chunk) in bytes[start..end].chunks(16).enumerate() {
        let _ = write!(text, "{:08x} ", start + line * 16);
        for byte in chunk {
            let _ = write!(text, " {byte:02x}");
        }
        for _ in chunk.len()..16 {
            text.push_str("   ");
        }
        text.push_str("  |");
        for &byte in chunk {
            if byte.is_ascii_graphic() || byte == b' ' {
                text.push(char::from(byte));
            } else {
                text.push('.');
            }
        }
        text.push_str("|\n");
    }
    text
}

/// Parses a hexadecimal byte offset, accepting an optional `0x` or `0X` prefix.
///
/// # Errors
///
/// The text is empty or contains non-hexadecimal characters or overflows `usize`.
pub fn parse_hex_offset(input: &str) -> Result<usize, String> {
    let trimmed = input.trim();
    let hex = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);
    if hex.is_empty() {
        return Err("enter a hex offset".to_owned());
    }
    usize::from_str_radix(hex, 16).map_err(|_| format!("invalid hex offset `{trimmed}`"))
}

/// The hex page holding byte `offset` in a buffer of `len` bytes.
pub const fn page_of_offset(offset: usize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let last = len - 1;
    let clamped = if offset > last { last } else { offset };
    clamped / PAGE
}

/// The pages of `len` bytes.
pub const fn pages(len: usize) -> usize {
    len.div_ceil(PAGE)
}

/// The entry in `tree` that a resolved `dependency` points to, where the tree holds it.
pub fn dependency_entry(tree: &crate::tree::Tree, dependency: &Dependency) -> Option<usize> {
    match &dependency.node.origin {
        Origin::Loose { file } => tree.loose(file),
        Origin::OwnArchive {
            archive, record, ..
        }
        | Origin::Indexed {
            archive, record, ..
        } => tree.record(archive, *record),
        Origin::RunTimeOnly { .. } | Origin::Absent { .. } => None,
    }
}

/// One resource of the dependencies tab: what names it and where it was found. Its own
/// references are read when it is expanded.
#[derive(Debug, Clone)]
pub struct Dependency {
    /// The resource and where it was found.
    pub node: Node,
    /// Its references, once expanded; why they do not read where they do not.
    pub children: Option<Result<Vec<Dependency>, String>>,
}

impl Dependency {
    /// The resource `key`, where `records` find it (preferring `own`), its references not yet
    /// read.
    pub fn root(records: &Records, key: ResourceKey, own: Option<&str>) -> Self {
        let origin: Origin = records.resolver_for(own).locate(&key);
        Self {
            node: Node {
                key,
                edge: None,
                origin,
                children: Vec::new(),
                not_applied: Vec::new(),
                unreadable: None,
            },
            children: None,
        }
    }

    /// The resource's status.
    pub fn status(&self) -> Status {
        self.node.status()
    }

    /// What its children are, counted by status; zero before it is expanded.
    pub fn completeness(&self) -> Completeness {
        self.node.completeness()
    }

    /// The edge that names it, as the tab shows it.
    pub fn edge(&self) -> String {
        self.node
            .edge
            .as_ref()
            .map_or_else(String::new, |edge: &Edge| format!("{edge:?}"))
    }
}

/// The resource key of `entry`.
pub fn key_of(entry: &Entry) -> ResourceKey {
    ResourceKey::Path {
        path: entry.path.clone(),
        type_id: entry.type_id,
    }
}

/// The resources `key`'s file names, one level, each looked up (preferring `own`) and none
/// of them read.
///
/// # Errors
///
/// Why `key`'s file does not read.
pub fn references(
    records: &Records,
    key: &ResourceKey,
    own: Option<&str>,
    layout: Layout,
) -> Result<Vec<Dependency>, String> {
    let reading = records.reading_for(key, layout);
    let resolver = records.resolver_for(own);
    let referenced = resolver
        .references(key, &reading)
        .map_err(|e| e.to_string())?;
    Ok(referenced
        .into_iter()
        .map(|found| dependency(found.reference, found.origin))
        .collect())
}

/// `references`, each looked up through `records` (preferring `own`) and none of them read.
pub fn located(
    records: &Records,
    references: Vec<Reference>,
    own: Option<&str>,
) -> Vec<Dependency> {
    let resolver = records.resolver_for(own);
    references
        .into_iter()
        .map(|reference| {
            let origin = resolver.locate(&reference.key);
            dependency(reference, origin)
        })
        .collect()
}

fn dependency(reference: Reference, origin: Origin) -> Dependency {
    let not_applied = match reference.need {
        Need::NotApplied(why) => vec![why.to_owned()],
        Need::Required | Need::WherePresent => Vec::new(),
    };
    Dependency {
        node: Node {
            key: reference.key,
            edge: Some(reference.edge),
            origin,
            children: Vec::new(),
            not_applied,
            unreadable: None,
        },
        children: None,
    }
}

/// `dependency` with its children's nodes set, so its completeness counts them.
pub fn expanded(dependency: &mut Dependency, children: Result<Vec<Dependency>, String>) {
    if let Ok(children) = &children {
        dependency.node.children = children.iter().map(|child| child.node.clone()).collect();
    }
    dependency.children = Some(children);
}

/// The references of the root `key`, from its bytes already read, each looked up (preferring
/// `own`).
pub(crate) fn root_references(
    records: &Records,
    key: &ResourceKey,
    bytes: &[u8],
    own: Option<&str>,
    layout: Layout,
) -> Result<Vec<Dependency>, String> {
    let (Some(type_id), ResourceKey::Path { path, .. }) = (key.type_id(), key) else {
        return Ok(Vec::new());
    };
    let named = ddon_client::deps::Named {
        type_id,
        path,
        bytes,
    };
    let reading = records.reading_for(key, layout);
    let references =
        ddon_client::deps::references(&named, &reading).map_err(|error| error.to_string())?;
    Ok(located(records, references, own))
}

/// The `own` archive preference when expanding `dependency` at `path` under `selected`.
pub(crate) fn expand_own(
    selected: Option<&Selected>,
    path: &[usize],
    dependency: &Dependency,
) -> Option<String> {
    let selected_own = selected.and_then(Selected::own_archive);
    if path.is_empty() || matches!(dependency.node.key, ResourceKey::Record { .. }) {
        return selected_own.map(str::to_owned);
    }
    match &dependency.node.origin {
        Origin::OwnArchive { archive, .. } | Origin::Indexed { archive, .. } => {
            Some(archive.clone())
        }
        _ => selected_own.map(str::to_owned),
    }
}

/// Reads one dependency node's child references, using `bytes` directly when expanding the
/// root.
pub(crate) fn expand_node(
    records: &Records,
    key: &ResourceKey,
    bytes: Option<&[u8]>,
    own: Option<&str>,
    layout: Layout,
) -> Result<Vec<Dependency>, String> {
    match bytes {
        Some(bytes) => root_references(records, key, bytes, own, layout),
        None => references(records, key, own, layout),
    }
}

/// Mutable lookup of a dependency node by child index path from `root`.
pub(crate) fn at_path<'a>(root: &'a mut Dependency, path: &[usize]) -> Option<&'a mut Dependency> {
    let mut at = root;
    for &child in path {
        at = at.children.as_mut()?.as_mut().ok()?.get_mut(child)?;
    }
    Some(at)
}

/// Shared lookup of a dependency node by child index path from `root`.
pub(crate) fn at_path_ref<'a>(root: &'a Dependency, path: &[usize]) -> Option<&'a Dependency> {
    let mut at = root;
    for &child in path {
        at = at.children.as_ref()?.as_ref().ok()?.get(child)?;
    }
    Some(at)
}
