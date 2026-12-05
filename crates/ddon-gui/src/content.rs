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
use ddon_export::document::{self, ClientEnricher, ClientReader, TextForm, Views};
use std::fmt::Write as _;
use std::io::Read;
use std::sync::Arc;

/// The bytes one hex page shows.
pub const PAGE: usize = 4096;

/// What a reader of the client's records needs: its index, its files and the cipher.
#[derive(Clone)]
pub struct Records {
    /// The index of the client's archives.
    pub index: Arc<ArchiveIndex>,
    /// The client's files.
    pub source: Arc<dyn ByteSource>,
    /// The archives' cipher.
    pub cipher: Arc<Cipher>,
}

impl Records {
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

    /// The routes a dependency is looked up through: the index of the client's archives.
    pub fn resolver(&self) -> Resolver<'_> {
        Resolver {
            native: Some(self.source.as_ref()),
            archives: Some(ClientArchives {
                index: &self.index,
                source: self.source.as_ref(),
                cipher: &self.cipher,
                own: None,
            }),
            ..Resolver::default()
        }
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

/// The hex tab's page `page` of `bytes`: sixteen bytes a line, each line's offset first.
pub fn hex_page(bytes: &[u8], page: usize) -> String {
    let start = page.saturating_mul(PAGE).min(bytes.len());
    let end = start.saturating_add(PAGE).min(bytes.len());
    let mut text = String::new();
    for (line, chunk) in bytes[start..end].chunks(16).enumerate() {
        let _ = write!(text, "{:08x} ", start + line * 16);
        for byte in chunk {
            let _ = write!(text, " {byte:02x}");
        }
        text.push('\n');
    }
    text
}

/// The pages of `len` bytes.
pub const fn pages(len: usize) -> usize {
    len.div_ceil(PAGE)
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
    /// The resource `key`, where `records` find it, its references not yet read.
    pub fn root(records: &Records, key: ResourceKey) -> Self {
        let origin: Origin = records.resolver().locate(&key);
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

/// The resources `key`'s file names, one level, each looked up and none of them read.
///
/// # Errors
///
/// Why `key`'s file does not read.
pub fn references(records: &Records, key: &ResourceKey) -> Result<Vec<Dependency>, String> {
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let resolver = records.resolver();
    let referenced = resolver.references(key, &reading)?;
    Ok(referenced
        .into_iter()
        .map(|found| dependency(found.reference, found.origin))
        .collect())
}

/// `references`, each looked up through `records` and none of them read.
pub fn located(records: &Records, references: Vec<Reference>) -> Vec<Dependency> {
    let resolver = records.resolver();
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
