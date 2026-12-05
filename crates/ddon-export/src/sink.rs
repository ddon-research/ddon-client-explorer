//! Where an export's files go: a [`Sink`] takes each file by its name and what it is, and the
//! caller decides where it lands, a folder it writes or memory ([`MemorySink`]).

use std::collections::BTreeMap;
use std::io;

/// What a file of an export is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// The document: a `.gltf` JSON file, or a `.glb` file holding its buffer.
    Document,
    /// The `.bin` buffer of a `.gltf` document.
    Buffer,
    /// An image the document names, a PNG file.
    Image,
    /// The sidecar of what the document has no place for, a JSON file.
    Sidecar,
}

/// One file of an export: what it is, its name and its bytes.
#[derive(Clone, Copy, Debug)]
pub struct File<'a> {
    /// What the file is.
    pub part: Part,
    /// The file's name, which the document's references to it use.
    pub name: &'a str,
    /// The file's bytes.
    pub bytes: &'a [u8],
}

/// Where an export's files go, one at a time in the order the export gives them.
pub trait Sink {
    /// Takes `file`; an error stops the export's writing there.
    ///
    /// # Errors
    ///
    /// Whatever the place the file goes to refuses.
    fn put(&mut self, file: &File<'_>) -> io::Result<()>;
}

/// A sink that holds every file in memory by its name, writing nothing anywhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemorySink {
    files: BTreeMap<String, (Part, Vec<u8>)>,
}

impl MemorySink {
    /// An empty sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// The files taken, by name; a name given twice holds its last bytes.
    pub const fn files(&self) -> &BTreeMap<String, (Part, Vec<u8>)> {
        &self.files
    }

    /// The bytes of the file `name`, where the sink took one.
    pub fn bytes(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(|(_, bytes)| bytes.as_slice())
    }

    /// The files taken, by name.
    pub fn into_files(self) -> BTreeMap<String, (Part, Vec<u8>)> {
        self.files
    }
}

impl Sink for MemorySink {
    fn put(&mut self, file: &File<'_>) -> io::Result<()> {
        self.files
            .insert(file.name.to_owned(), (file.part, file.bytes.to_vec()));
        Ok(())
    }
}
