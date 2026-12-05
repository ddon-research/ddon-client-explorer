//! `motion export <.lmt>… --model <.gltf|.glb|none> [--motions <i,j,…>] [--root travel|in-place]
//! --out <.gltf|.glb>`: motion lists as named glTF animations, on the skeleton of a document
//! `model export` wrote or, with `--model none`, on one node per joint number; beside it a
//! `.ddon-motion.json` sidecar ([`Sidecar`]) of what glTF has no place for.
//!
//! `motion import <.gltf|.glb> --sidecar <.ddon-motion.json> --out-dir <dir>`: each list built
//! again from the two, byte for byte where the document's values did not change, and a report
//! of each track: `kept`, `re-encoded`, `relaid` with what moved or `not-applied` with why.
//!
//! An animation is named `<list>_<index>`: the list's file stem and the motion's index in its
//! table, in three digits; a stem an earlier list has takes `-<k>` after it, `k` from 2. A frame lasts `1 / FRAMES_PER_SECOND` seconds.

mod asked;
mod distance;
mod export;
pub mod frames;
pub mod gltf_io;
mod import;
mod limbs;
mod nodes;
mod relay;
mod sidecar;

pub use crate::model::Container;
pub use distance::{Compared, Distance, between, distance};
pub use sidecar::{
    ChainMap, ExMap, FORMAT, JointMap, ListMap, MotionMap, NumberNode, RigMap, RootChoice, Sidecar,
    Span, TrackMap, TrsMap,
};

use ddon_client::Layout;
use sha2::Digest;
use std::collections::BTreeSet;

/// A motion list to export: its path as shown, its file stem and its bytes.
pub struct ListSource<'a> {
    pub path: String,
    pub name: String,
    pub bytes: &'a [u8],
}

/// A document `model export` wrote and the files its buffer's URI names.
pub struct ModelDocument<'a> {
    /// The `.gltf` or `.glb` file's bytes.
    pub document: &'a [u8],
    /// A buffer's bytes by the URI the document names, or why there are none.
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
}

/// What the animations drive.
pub enum RigSource<'a> {
    /// A model document's skeleton.
    Model(ModelDocument<'a>),
    /// One node per joint number.
    None,
}

/// How an export is written.
pub struct ExportOptions {
    /// The motions to export by table index; `None` for all.
    pub motions: Option<Vec<usize>>,
    pub root: RootChoice,
    /// The layout the lists are in.
    pub layout: Layout,
    pub container: Container,
    /// The output's file stem, which names its buffer.
    pub name: String,
    /// What goes before each relative image URI of the model document, so that the output
    /// finds the images from its own folder.
    pub uri_prefix: String,
}

/// One list's export: its motions, its tracks, its motions with `D_MOTION` set, the joint
/// numbers the model lacks and the motions not exported, with why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSummary {
    pub name: String,
    pub motions: usize,
    pub tracks: usize,
    pub d_motion: usize,
    pub unmatched: BTreeSet<u8>,
    pub refused: Vec<(usize, String)>,
}

/// An export: the document, the `.bin` buffer of a `.gltf` file, the sidecar and each list's
/// summary.
#[derive(Debug)]
pub struct Exported {
    pub document: Vec<u8>,
    pub buffer: Option<Vec<u8>>,
    pub sidecar: Sidecar,
    pub lists: Vec<ListSummary>,
}

/// Why an export or an import did not run.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct MotionError(pub String);

/// The lists exported as `options` asks, on `rig`.
pub fn export(
    lists: &[ListSource<'_>],
    rig: &RigSource<'_>,
    options: &ExportOptions,
) -> Result<Exported, MotionError> {
    export::export(lists, rig, options)
}

/// What an import reads: the document, the files its buffers' URIs name and its sidecar.
pub struct ImportSource<'a> {
    pub document: &'a [u8],
    pub buffer: &'a dyn Fn(&str) -> Result<Vec<u8>, String>,
    pub sidecar: &'a Sidecar,
}

/// What became of one track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Its keys as stored.
    Kept,
    /// Its keys encoded again from the document's values.
    ReEncoded,
    /// The document's edit written with the track laid out again (new keys appended, or a
    /// constant's value in place), with what moved.
    Relaid(String),
    /// The document's edit is not written, with why; its keys are kept.
    NotApplied(String),
}

impl Outcome {
    /// The outcome's word in a report, and its detail.
    pub fn label(&self) -> (&'static str, &str) {
        match self {
            Self::Kept => ("kept", ""),
            Self::ReEncoded => ("re-encoded", ""),
            Self::Relaid(what) => ("relaid", what.as_str()),
            Self::NotApplied(why) => ("not-applied", why.as_str()),
        }
    }
}

/// One track's outcome: its list, its motion's table index and its index in the motion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackReport {
    pub list: String,
    pub motion: usize,
    pub track: usize,
    pub outcome: Outcome,
}

/// A list built again: its path as the export was given it, its file stem, its bytes and
/// whether they are the original file's.
#[derive(Debug)]
pub struct ImportedList {
    pub path: String,
    pub name: String,
    pub bytes: Vec<u8>,
    pub identical: bool,
}

/// An import: each list and each track's outcome.
#[derive(Debug)]
pub struct Imported {
    pub lists: Vec<ImportedList>,
    pub report: Vec<TrackReport>,
}

/// The lists of `source`'s document and sidecar.
pub fn import(source: &ImportSource<'_>) -> Result<Imported, MotionError> {
    import::import(source)
}

/// The SHA-256 of `bytes`, in hex.
pub fn sha256(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(&sha2::Sha256::digest(bytes))
}
