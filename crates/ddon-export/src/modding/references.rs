//! Reference integrity checks for edited archive entries: each required resource that an edited
//! entry names and the base client entry did not, walked through a [`Resolver`] to report any
//! absent or unreadable target.

use super::ModdingError;
use ddon_client::Layout;
use ddon_client::deps::{Named, Need, Reading, Reference, names_references, references};
use ddon_client::resolve::{Resolver, Status};

/// An edited entry compared against its base client bytes.
#[derive(Debug, Clone, Copy)]
pub struct ComparedEntry<'a> {
    /// The entry's DTI class type id.
    pub type_id: u32,
    /// The entry's archive path without its extension (`\`-separated).
    pub path: &'a str,
    /// The entry's original bytes from the client.
    pub client: &'a [u8],
    /// The entry's edited or built bytes.
    pub built: &'a [u8],
}

/// One missing or unreadable dependency introduced by an edited entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingReference {
    /// The newly added reference from the edited entry.
    pub reference: Reference,
    /// The key of the downstream node that failed, when not the direct reference itself.
    pub reaches_key: Option<String>,
    /// The path of edges from `reference` to the failing downstream node (empty when direct).
    pub reaches_path: String,
    /// Reason the target is absent or unreadable.
    pub reason: String,
}

impl MissingReference {
    /// Formats this missing reference in the standard diagnostic form.
    #[must_use]
    pub fn format_message(&self) -> String {
        let reaches = match &self.reaches_key {
            Some(key) if !self.reaches_path.is_empty() => {
                format!(", which reaches {key} through {}", self.reaches_path)
            }
            _ => String::new(),
        };
        format!(
            "it names {} ({}){reaches}: {}",
            self.reference.key, self.reference.edge, self.reason
        )
    }
}

/// The required references that `compared.built` introduces beyond `compared.client`.
///
/// # Errors
///
/// Either the base bytes or the edited bytes fail to parse their references.
pub fn added_references(compared: &ComparedEntry<'_>) -> Result<Vec<Reference>, ModdingError> {
    if !names_references(compared.type_id) {
        return Ok(Vec::new());
    }
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let of = |bytes| {
        let named = Named {
            type_id: compared.type_id,
            path: compared.path,
            bytes,
        };
        references(&named, &reading).map_err(ModdingError::from)
    };
    let before = of(compared.client)?;
    Ok(of(compared.built)?
        .into_iter()
        .filter(|reference| reference.need == Need::Required && !before.contains(reference))
        .collect())
}

/// Checks each newly added required reference in `added` through `resolver` and `reading`,
/// returning every absent or unreadable node reachable from it.
#[must_use]
pub fn resolve_missing(
    added: &[Reference],
    resolver: &Resolver<'_>,
    reading: &Reading<'_>,
) -> Vec<MissingReference> {
    let mut missing = Vec::new();
    for reference in added {
        let tree = resolver.tree(&reference.key, reading);
        for placed in tree.walk() {
            if !matches!(placed.node.status(), Status::Absent | Status::Unreadable) {
                continue;
            }
            let reaches_key = (!placed.path.is_empty()).then(|| placed.node.key.to_string());
            missing.push(MissingReference {
                reference: reference.clone(),
                reaches_key,
                reaches_path: placed.path.clone(),
                reason: placed.node.why().unwrap_or_default(),
            });
        }
    }
    missing
}

/// Finds every absent or unreadable dependency introduced by `compared.built` relative to
/// `compared.client`, resolved through `resolver` and `reading`.
///
/// # Errors
///
/// Either the base bytes or the edited bytes fail to parse their references.
pub fn missing_references(
    compared: &ComparedEntry<'_>,
    resolver: &Resolver<'_>,
    reading: &Reading<'_>,
) -> Result<Vec<MissingReference>, ModdingError> {
    let added = added_references(compared)?;
    if added.is_empty() {
        return Ok(Vec::new());
    }
    Ok(resolve_missing(&added, resolver, reading))
}
