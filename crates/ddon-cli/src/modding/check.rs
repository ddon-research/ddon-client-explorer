//! `mod check <mod> <built> --client <rom>`: the archives `mod build` wrote, checked against the
//! mod and the client.
//!
//! Each entry the mod names is read from its built archive and set beside the mod's edited
//! file, in the file's own unit: a model exported again, by the largest distance between a
//! vertex's two positions in centimetres; a motion list exported again, by the largest angle
//! in degrees and the largest distance between a channel's two values at a frame; a camera
//! list exported again, by the largest distance between where its eye or target is at a frame
//! (its rotation follows from the two); a texture decoded again, by the largest difference of a
//! texel's channel; a document, by its bytes. A distance past its tolerance is a finding, and
//! so is a file nothing of which could be compared. Then every entry of each built archive is
//! inflated and, where a class reads it, read and written back to its own bytes and checked
//! for what its load would not take as written (a layout's records past their reservation);
//! and every entry the mod does not name is compared with the client's, byte for byte.

use super::diff::{key, shown};
use super::edited::{Edited, Measured, Tools};
use super::references::{ClientLookup, Compared};
use super::{ModFile, by_archive, print_findings, read_manifest, read_resources};
use crate::pack::entry_named;
use crate::{Context, Failure};
use clap::Args;
use ddon_client::container::{Entry, ResourceArchive};
use ddon_client::dti::class_of;
use ddon_client::{Layout, catalog};
use ddon_client_fs::{Finding, relative_path};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `mod check`.
#[derive(Args, Debug)]
pub(crate) struct CheckArgs {
    /// The mod's folder: its manifest and its edited files.
    folder: PathBuf,
    /// The folder `mod build` wrote the mod's archives into.
    built: PathBuf,
    /// The client's `rom` folder, which the built archives are compared with.
    #[arg(long)]
    client: PathBuf,
    /// The effect file a model's vertices are read through; without it, the client folder's.
    #[arg(long)]
    effect: Option<PathBuf>,
    /// How far, in centimetres, a built model's vertex may lie from the edited document's.
    #[arg(long, default_value_t = 0.01)]
    position_tolerance: f32,
    /// How far, in degrees, a built list's rotation may lie from the edited document's at a
    /// frame.
    #[arg(long, default_value_t = 0.5)]
    rotation_tolerance: f32,
    /// How far, in centimetres, a built list's translation may lie from the edited document's
    /// at a frame.
    #[arg(long, default_value_t = 0.01)]
    translation_tolerance: f32,
    /// How far, in its 255 levels, a channel of a built texture's texel may lie from the
    /// edited image's.
    #[arg(long, default_value_t = 32)]
    texel_tolerance: u8,
}

/// What a check found: the lines of what it measured, and its findings.
#[derive(Default)]
struct Found {
    lines: Vec<String>,
    findings: Vec<Finding>,
}

impl Found {
    fn finding(&mut self, path: PathBuf, what: String) {
        self.findings.push(Finding {
            archive: path,
            what,
        });
    }
}

pub(super) fn run(
    args: &CheckArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let manifest = read_manifest(&args.folder)?;
    let tools = Tools::new(&args.client, args.effect.as_deref(), context);
    let lookup = ClientLookup::new(&args.client, context);
    let archives = by_archive(&manifest);
    let mut found = Found::default();
    let checking = Checking {
        args,
        tools: &tools,
        lookup: &lookup,
    };
    for (archive, files) in &archives {
        check_archive(&checking, archive, files, &mut found);
    }
    for line in &found.lines {
        writeln!(out, "{line}")?;
    }
    writeln!(
        out,
        "checked\t{} archives\t{} files",
        archives.len(),
        manifest.files.len()
    )?;
    if found.findings.is_empty() {
        Ok(())
    } else {
        print_findings(&found.findings, out)
    }
}

/// What a check reads beside the mod: its arguments, the importers' files and the client's
/// archives.
struct Checking<'a> {
    args: &'a CheckArgs,
    tools: &'a Tools<'a>,
    lookup: &'a ClientLookup<'a>,
}

/// One built archive: each of `files` beside its entry, then its entries read back and
/// compared with the client's.
fn check_archive(checking: &Checking<'_>, archive: &str, files: &[&ModFile], found: &mut Found) {
    let args = checking.args;
    let relative = match relative_path(archive) {
        Ok(relative) => relative,
        Err(error) => return found.finding(PathBuf::from(archive), error.to_string()),
    };
    let built_path = args.built.join(&relative);
    let mut built = match read_resources(&built_path) {
        Ok(built) => built,
        Err(what) => return found.finding(built_path, what),
    };
    let client_path = args.client.join(&relative);
    let mut client = match read_resources(&client_path) {
        Ok(client) => client,
        Err(what) => return found.finding(client_path, what),
    };
    let mut named = BTreeSet::new();
    for file in files {
        let document = args.folder.join(file.document.replace('\\', "/"));
        if let Ok(entry) = entry_named(&mut client, &file.entry) {
            named.insert(key(entry));
        }
        match check_file(checking, file, &mut client, &mut built) {
            Ok(checked) => {
                found.lines.push(checked.line);
                if let Some(past) = checked.past {
                    found.finding(document, past);
                }
            }
            Err(what) => found.finding(document, what),
        }
    }
    read_back(archive, &built, &built_path, found);
    unchanged(archive, &built, &client, &named, &built_path, found);
}

/// One file's check: its line, and what is past a tolerance.
struct Checked {
    line: String,
    past: Option<String>,
}

/// `file`'s entry of the built archive beside the mod's edited file; then each file the built
/// entry names, and the client's does not, that the client lacks.
fn check_file(
    checking: &Checking<'_>,
    file: &ModFile,
    client: &mut ResourceArchive,
    built: &mut ResourceArchive,
) -> Result<Checked, String> {
    let (args, tools) = (checking.args, checking.tools);
    let in_archive = |what: String| format!("{} in {}: {what}", file.entry, file.archive);
    let before = entry_named(client, &file.entry).map_err(in_archive)?;
    let class = class_of(before.info().type_id).map(|class| class.name);
    let (type_id, path) = (before.info().type_id, before.info().path_text());
    let base = before
        .inflate()
        .map_err(|error| in_archive(error.to_string()))?
        .data;
    let entry = entry_named(built, &file.entry).map_err(in_archive)?;
    let content = entry
        .inflate()
        .map_err(|error| in_archive(error.to_string()))?;
    let edited = Edited::open(&args.folder, file, class, tools)?;
    let measured = edited.measure(file, &content.data).map_err(in_archive)?;
    let (kind, what, past) = judged(args, &measured);
    let archive = relative_path(&file.archive).map_err(|error| in_archive(error.to_string()))?;
    let archive = crate::archive_name(&archive);
    let missing = checking
        .lookup
        .missing(&Compared {
            type_id,
            path: &path,
            archive: &archive,
            client: &base,
            built: &content.data,
        })
        .map_err(in_archive)?;
    let past: Vec<String> = past.into_iter().chain(missing).collect();
    Ok(Checked {
        line: format!("{kind}\t{}\t{}\t{what}", file.archive, file.entry),
        past: (!past.is_empty()).then(|| in_archive(past.join("; "))),
    })
}

/// A measurement's kind, its line's text, and what of it is past a tolerance.
fn judged(args: &CheckArgs, measured: &Measured) -> (&'static str, String, Option<String>) {
    let nothing = |compared: usize| {
        (compared == 0).then(|| "nothing of the edited file is in the built entry".to_owned())
    };
    match measured {
        Measured::Document { identical: true } => ("document", "identical".to_owned(), None),
        Measured::Document { identical: false } => (
            "document",
            "differs".to_owned(),
            Some("the built entry is not the file the document writes".to_owned()),
        ),
        Measured::Model(distance) => {
            let tolerance = args.position_tolerance;
            let past = (distance.largest > tolerance).then(|| {
                format!(
                    "a vertex lies {:.4} cm from the edited document's, past the {tolerance} cm \
                     of --position-tolerance",
                    distance.largest
                )
            });
            (
                "model",
                format!(
                    "primitives {}\tvertices {}\tlargest position distance {:.4} cm\ttolerance \
                     {tolerance} cm",
                    distance.primitives, distance.vertices, distance.largest
                ),
                nothing(distance.vertices).or(past),
            )
        }
        Measured::Motion(distance) | Measured::Camera(distance) => {
            let (turn, shift) = (args.rotation_tolerance, args.translation_tolerance);
            let camera = matches!(measured, Measured::Camera(_));
            let past = if distance.rotation > turn {
                Some(format!(
                    "a rotation lies {:.4} degrees from the edited document's, past the {turn} \
                     degrees of --rotation-tolerance",
                    distance.rotation
                ))
            } else if distance.translation > shift {
                Some(format!(
                    "a translation lies {:.4} cm from the edited document's, past the {shift} \
                     cm of --translation-tolerance",
                    distance.translation
                ))
            } else {
                None
            };
            let turned = if camera {
                String::new()
            } else {
                format!(
                    "\tlargest rotation {:.4} degrees\ttolerance {turn} degrees",
                    distance.rotation
                )
            };
            (
                if camera { "camera" } else { "motion" },
                format!(
                    "animations {}\tchannels {}{turned}\tlargest translation {:.4} cm\ttolerance \
                     {shift} cm",
                    distance.animations, distance.channels, distance.translation
                ),
                nothing(distance.channels).or(past),
            )
        }
        Measured::Texture(distance) => {
            let tolerance = args.texel_tolerance;
            let past = (distance.largest > tolerance).then(|| {
                format!(
                    "a texel's channel lies {} levels from the edited image's, past the \
                     {tolerance} of --texel-tolerance",
                    distance.largest
                )
            });
            (
                "texture",
                format!(
                    "texels {}\tdiffering {}\tlargest channel difference {} of 255\ttolerance \
                     {tolerance}",
                    distance.texels, distance.differing, distance.largest
                ),
                nothing(distance.texels).or(past),
            )
        }
    }
}

/// Every entry of `built` inflated and, where a class reads it, read and written back to its
/// own bytes.
fn read_back(archive: &str, built: &ResourceArchive, path: &std::path::Path, found: &mut Found) {
    let mut read = 0;
    for entry in &built.entries {
        match entry_reads(entry) {
            Ok(()) => read += 1,
            Err(what) => found.finding(path.to_path_buf(), format!("{}: {what}", shown(entry))),
        }
    }
    found.lines.push(format!(
        "read-back\t{archive}\t{read} of {} entries",
        built.entries.len()
    ));
}

fn entry_reads(entry: &Entry) -> Result<(), String> {
    let content = entry.inflate().map_err(|error| error.to_string())?.data;
    let class = class_of(entry.info().type_id).and_then(|class| catalog::by_class(class.name));
    let Some(class) = class else {
        return Ok(());
    };
    match class.round_trip(&content, Layout::Pc) {
        Ok(written) if written == content => {}
        Ok(_) => return Err("it does not write back to its own bytes".to_owned()),
        Err(error) => return Err(error.to_string()),
    }
    let findings = class
        .findings(&content, Layout::Pc)
        .map_err(|error| error.to_string())?;
    if findings.is_empty() {
        Ok(())
    } else {
        Err(findings.join("; "))
    }
}

/// Every entry of `built` the mod does not name, beside the client's of its path and type.
fn unchanged(
    archive: &str,
    built: &ResourceArchive,
    client: &ResourceArchive,
    named: &BTreeSet<(String, u32)>,
    path: &std::path::Path,
    found: &mut Found,
) {
    let mut unmatched = BTreeMap::<(String, u32), Vec<&Entry>>::new();
    for entry in client.entries.iter().rev() {
        unmatched.entry(key(entry)).or_default().push(entry);
    }
    let (mut same, mut total) = (0, 0);
    for entry in &built.entries {
        let mut finding = |what: &str| {
            found.finding(path.to_path_buf(), format!("{}: {what}", shown(entry)));
        };
        let Some(before) = unmatched.get_mut(&key(entry)).and_then(Vec::pop) else {
            finding("the client's archive has no such entry");
            continue;
        };
        if named.contains(&key(entry)) {
            continue;
        }
        total += 1;
        match (entry.inflate(), before.inflate()) {
            (Ok(now), Ok(before)) if now.data == before.data => same += 1,
            (Ok(_), Ok(_)) => finding("it is not the client's entry, and the mod does not name it"),
            _ => finding("it does not inflate"),
        }
    }
    for entry in unmatched.values().flatten() {
        found.finding(
            path.to_path_buf(),
            format!("{}: the built archive lacks this entry", shown(entry)),
        );
    }
    found.lines.push(format!(
        "unchanged\t{archive}\t{same} of {total} entries byte for byte"
    ));
}
