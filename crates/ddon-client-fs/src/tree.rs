//! The entries a resource tree lists: the indexed records whose file extension is a class's
//! own extension in the class catalog. Every other record is counted under its extension, so
//! what the tree leaves out is named.

use crate::index::{ArchiveIndex, Holder};
use ddon_client::catalog;
use ddon_client::dti::extension_of;
use std::collections::BTreeMap;

/// The records a resource tree lists, and the ones it leaves out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeEntries<'a> {
    /// The records whose extension a catalog class has, by archive and then in record order.
    pub kept: Vec<&'a Holder>,
    /// How many kept records have each extension.
    pub kept_extensions: BTreeMap<String, usize>,
    /// How many records the tree leaves out have each extension, which no catalog class has.
    pub skipped: BTreeMap<String, usize>,
}

impl TreeEntries<'_> {
    /// How many records the tree leaves out.
    pub fn skipped_records(&self) -> usize {
        self.skipped.values().sum()
    }
}

impl ArchiveIndex {
    /// The records a resource tree lists: each whose file extension (its class's, as an
    /// extracted entry is named) is the extension of a class in [`catalog::all`].
    pub fn tree_entries(&self) -> TreeEntries<'_> {
        let mut tree = TreeEntries::default();
        for holder in self.entries() {
            let extension = extension_of(holder.info.type_id);
            if catalog::by_extension(&extension).is_some() {
                tree.kept.push(holder);
                *tree.kept_extensions.entry(extension).or_default() += 1;
            } else {
                *tree.skipped.entry(extension).or_default() += 1;
            }
        }
        tree.kept
            .sort_by_key(|holder| (holder.archive, holder.record));
        tree
    }
}
