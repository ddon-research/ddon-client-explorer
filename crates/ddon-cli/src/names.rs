//! `names export`: the names of the client's ids, read in place through the archive index, as
//! `names.tsv`; with `--check`, read again and compared with the folder's by value.
//! `names compare`: two such files compared, the rows each space shares and the cells each
//! column holds alike.

use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::container::Cipher;
use ddon_client::index::Holder;
use ddon_client::names::{self, COLUMNS, Difference, Row, Space};
use ddon_client_fs::{ArchiveIndex, ClientFolder, FsSource};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The names' commands.
#[derive(Subcommand, Debug)]
pub(crate) enum NamesCommand {
    /// Write `names.tsv` under `--out`: a row per stage, area, spot, land, job, item, enemy
    /// group, enemy, NPC and quest, with the message that names it.
    Export(ExportArgs),
    /// Compare the rows of `found` with those of `expected`: per space, the rows both hold and
    /// those alike; per column, the cells alike, and the first difference.
    Compare(CompareArgs),
}

/// The arguments of `names export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// The client's native folder (`nativePC`) or its `rom` folder.
    native: PathBuf,
    /// The names' folder.
    #[arg(short = 'o', long)]
    out: PathBuf,
    /// Read the client again and compare the names with those in `--out` by value, writing
    /// nothing; exits 1 on any difference.
    #[arg(long)]
    check: bool,
    /// Bypass the shared index cache.
    #[arg(long)]
    no_cache: bool,
    /// Walk the client folder to refresh the shared index cache with added archives.
    #[arg(long)]
    rescan: bool,
}

/// The arguments of `names compare`.
#[derive(Args, Debug)]
pub(crate) struct CompareArgs {
    /// The names expected, a TSV of the columns `names export` writes.
    expected: PathBuf,
    /// The names found.
    found: PathBuf,
}

/// The names' file name.
const NAMES: &str = "names.tsv";

/// Runs `command`.
pub(crate) fn run(
    command: &NamesCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        NamesCommand::Export(args) => export(args, context, out),
        NamesCommand::Compare(args) => {
            let expected = read_rows(&args.expected)?;
            let found = read_rows(&args.found)?;
            compare(&expected, &found, out)
        }
    }
}

/// `names export`.
fn export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let folder = ClientFolder::resolve(Some(args.native.clone().into_os_string()), context.is_dir);
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };
    let build = dirs
        .build(context.files.read, None)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let source = FsSource::client(&dirs);
    let mode = if crate::index::is_real_fs(context) {
        crate::index::CacheMode::from_flags(args.no_cache, args.rescan)
    } else {
        crate::index::CacheMode::Uncached
    };
    let index = crate::index::cached_index(
        &source,
        &dirs.rom,
        crate::index::CacheKind::Client,
        mode,
        &cipher,
        build,
    )?;
    let files = files(&index);
    let paths: Vec<String> = files.keys().cloned().collect();
    let read = |path: &str| {
        let holder = files.get(&path.to_ascii_lowercase())?;
        index.read_entry(holder, &source, &cipher).ok()
    };
    let names = names::names_in(&read, &paths, ddon_client::core::ReadContext::new(build));
    for space in Space::ALL {
        let rows = names
            .rows
            .iter()
            .filter(|row| row.space() == space.name())
            .count();
        writeln!(out, "space\t{}\t{rows} rows", space.name())?;
    }
    for unread in &names.unread {
        writeln!(out, "unread\t{unread}")?;
    }
    let read_spaces = Space::ALL.len() - names.unread.len();
    writeln!(out, "spaces\t{read_spaces} of {}", Space::ALL.len())?;
    let path = args.out.join(NAMES);
    if args.check {
        let found = read_rows(&path)?;
        let differences = names::differences(&names.rows, &found);
        for difference in &differences {
            writeln!(out, "differs\t{difference}")?;
        }
        writeln!(out, "check\t{} differences", differences.len())?;
        return match differences.len() {
            0 => Ok(()),
            count => Err(Failure::Findings(count)),
        };
    }
    std::fs::create_dir_all(&args.out)?;
    std::fs::write(path, names::to_tsv(&names.rows))?;
    Ok(())
}

/// Every file the index holds, by its path in the client folder in lower case (the archive's
/// path without `.arc`, then the entry's path and extension), the first holder's where two
/// archives hold one.
fn files(index: &ArchiveIndex) -> HashMap<String, &Holder> {
    let mut files = HashMap::new();
    for holder in index.entries() {
        let archive = index.archive_of(holder);
        let archive = archive.strip_suffix(".arc").unwrap_or(archive);
        let extension = ddon_client::dti::extension_of(holder.info.type_id);
        let path = format!("{archive}/{}.{extension}", holder.info.path_text())
            .replace('\\', "/")
            .to_ascii_lowercase();
        files.entry(path).or_insert(holder);
    }
    files
}

/// The rows of the TSV at `path`.
fn read_rows(path: &Path) -> Result<Vec<Row>, Failure> {
    let refused = |why: String| Failure::Refused(format!("{}: {why}", path.display()));
    let bytes = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
    let text = String::from_utf8(bytes).map_err(|error| refused(error.to_string()))?;
    names::from_tsv(&text).map_err(|error| refused(error.to_string()))
}

/// A space's rows in a comparison: those expected, those found, those both hold, those alike,
/// and per column the cells that differ with the first difference.
#[derive(Default)]
struct Tally {
    expected: usize,
    found: usize,
    absent: usize,
    differing: BTreeMap<&'static str, (usize, String)>,
    rows_differing: std::collections::BTreeSet<String>,
}

/// Prints, per space, the rows `expected` and `found` share and those alike, then per column
/// the cells alike and the first difference.
fn compare(expected: &[Row], found: &[Row], out: &mut impl Write) -> Result<(), Failure> {
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    for row in expected {
        tallies.entry(row.space().to_owned()).or_default().expected += 1;
    }
    for row in found {
        tallies.entry(row.space().to_owned()).or_default().found += 1;
    }
    for difference in names::differences(expected, found) {
        match &difference {
            Difference::Absent { space, .. } => {
                tallies.entry(space.clone()).or_default().absent += 1;
            }
            Difference::NotExpected { .. } => {}
            Difference::Cell {
                space, id, column, ..
            } => {
                let tally = tallies.entry(space.clone()).or_default();
                tally.rows_differing.insert(id.clone());
                let (count, first) = tally.differing.entry(column).or_default();
                *count += 1;
                if first.is_empty() {
                    *first = difference.to_string();
                }
            }
        }
    }
    let order = |space: &str| Space::named(space).map_or(usize::MAX, |space| space as usize);
    let mut spaces: Vec<(&String, &Tally)> = tallies.iter().collect();
    spaces.sort_by_key(|(space, _)| order(space));
    for (space, tally) in spaces {
        let shared = tally.expected - tally.absent;
        let alike = shared - tally.rows_differing.len();
        writeln!(
            out,
            "space\t{space}\texpected {}\tfound {}\tshared {shared}\talike {alike}",
            tally.expected, tally.found
        )?;
        for column in COLUMNS {
            match tally.differing.get(column) {
                None => writeln!(out, "column\t{space}\t{column}\talike {shared} of {shared}")?,
                Some((count, first)) => writeln!(
                    out,
                    "column\t{space}\t{column}\talike {} of {shared}\tfirst\t{first}",
                    shared - count
                )?,
            }
        }
    }
    Ok(())
}
