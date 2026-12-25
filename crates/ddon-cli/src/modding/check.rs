//! `mod check <mod> <built> --client <rom>`: the archives `mod build` wrote, checked against the
//! mod and the client.

use super::diff::key;
use super::edited::{Edited, Tools, font_archive_pages};
use super::references::{ClientLookup, Compared};
use super::{ModFile, by_archive, print_findings, read_manifest, read_resources};
use crate::pack::entry_named;
use crate::{Context, Failure};
use clap::Args;
use ddon_client::container::ResourceArchive;
use ddon_client::dti::class_of;
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform};
use ddon_client_fs::{Finding, relative_path};
use ddon_export::modding::archive::{verify_read_back_in, verify_unchanged};
use ddon_export::modding::validate::Tolerances;
use std::collections::BTreeSet;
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

impl CheckArgs {
    fn tolerances(&self) -> Tolerances {
        Tolerances {
            position_tolerance: self.position_tolerance,
            rotation_tolerance: self.rotation_tolerance,
            translation_tolerance: self.translation_tolerance,
            texel_tolerance: self.texel_tolerance,
        }
    }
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
    let number = manifest.client.parse::<BuildNumber>().map_err(|error| {
        Failure::Refused(format!(
            "{}: invalid client build `{}`: {error}",
            args.folder.display(),
            manifest.client
        ))
    })?;
    let build = ClientBuild {
        platform: Platform::Pc,
        number: Some(number),
    };
    let checking = Checking {
        args,
        build,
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
    build: ClientBuild,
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
    let read_back =
        verify_read_back_in(&built, ddon_client::core::ReadContext::new(checking.build));
    for (entry, what) in read_back.findings {
        found.finding(built_path.clone(), format!("{entry}: {what}"));
    }
    found.lines.push(format!(
        "read-back\t{archive}\t{} of {} entries",
        read_back.read_ok, read_back.total
    ));
    let unchanged = verify_unchanged(&built, &client, &named);
    for (entry, what) in unchanged.findings {
        found.finding(built_path.clone(), format!("{entry}: {what}"));
    }
    found.lines.push(format!(
        "unchanged\t{archive}\t{} of {} entries byte for byte",
        unchanged.same, unchanged.total
    ));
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
    let (type_id, path, class, base) = {
        let before = entry_named(client, &file.entry).map_err(in_archive)?;
        let class = class_of(before.info().type_id).map(|class| class.name);
        let (type_id, path) = (before.info().type_id, before.info().path_text());
        let base = before
            .inflate()
            .map_err(|error| in_archive(error.to_string()))?
            .data;
        (type_id, path, class, base)
    };
    let content = {
        let entry = entry_named(built, &file.entry).map_err(in_archive)?;
        entry
            .inflate()
            .map_err(|error| in_archive(error.to_string()))?
    };
    let archive_pages = font_archive_pages(&base, class, &[built, client], Layout::Pc);
    let edited = Edited::open(&args.folder, file, class, tools)?;
    let judgment = edited
        .judge_built(file, &content.data, &args.tolerances(), &archive_pages)
        .map_err(in_archive)?;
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
    let past: Vec<String> = judgment.exceeded.into_iter().chain(missing).collect();
    Ok(Checked {
        line: format!(
            "{}\t{}\t{}\t{}",
            judgment.kind, file.archive, file.entry, judgment.summary
        ),
        past: (!past.is_empty()).then(|| in_archive(past.join("; "))),
    })
}
