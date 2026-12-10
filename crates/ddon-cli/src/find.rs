//! `find [<glob>] [--class <name>] [--archive <glob>] [--client <dir>] [--limit <n>]`:
//! searches the client's archive index and prints `<archive>\t<entry>\t<class>\t<size>` per match.

use crate::index::{CacheKind, CacheMode, cached_index, is_real_fs};
use crate::{Context, Failure};
use clap::Args;
use ddon_client::container::Cipher;
use ddon_client::dti::{class_of, extension_of, name_of};
use ddon_client_fs::{ClientFolder, FsSource};
use globset::{GlobBuilder, GlobMatcher};
use std::io::Write;
use std::path::PathBuf;

/// The arguments of `find` (`list`).
#[derive(Args, Debug)]
pub(crate) struct FindArgs {
    /// Entry path glob (or substring) to match against `<path>.<ext>`, e.g. `**/*.tex` or `pl000`.
    pattern: Option<String>,
    /// Filter entries by DTI class name (`rTexture`, `rModel`) or extension (`tex`, `mod`).
    #[arg(long)]
    class: Option<String>,
    /// Filter entries by archive path glob (or substring) under `rom`, e.g. `stage/*`.
    #[arg(long)]
    archive: Option<String>,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long, visible_alias = "dir", visible_alias = "rom")]
    client: Option<PathBuf>,
    /// Stop after printing this many matches.
    #[arg(long)]
    limit: Option<usize>,
    /// Bypass the shared index cache.
    #[arg(long)]
    no_cache: bool,
    /// Walk the client folder to refresh the shared index cache with added archives.
    #[arg(long)]
    rescan: bool,
}

enum Matcher {
    Glob(GlobMatcher),
    Substring(String),
}

impl Matcher {
    fn compile(pattern: &str) -> Result<Self, Failure> {
        if pattern.contains(['*', '?', '[', '{']) {
            let matcher = GlobBuilder::new(pattern)
                .case_insensitive(true)
                .build()
                .map_err(|error| Failure::Refused(format!("{pattern}: {error}")))?
                .compile_matcher();
            Ok(Self::Glob(matcher))
        } else {
            Ok(Self::Substring(pattern.to_ascii_lowercase()))
        }
    }

    fn is_match(&self, candidate: &str) -> bool {
        match self {
            Self::Glob(matcher) => matcher.is_match(candidate),
            Self::Substring(sub) => candidate.to_ascii_lowercase().contains(sub),
        }
    }
}

/// Searches the client's archive index and writes matching entries.
pub(crate) fn run(args: &FindArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let entry_matcher = args.pattern.as_deref().map(Matcher::compile).transpose()?;
    let archive_matcher = args.archive.as_deref().map(Matcher::compile).transpose()?;

    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let dirs = match folder {
        ClientFolder::Available(dirs) => dirs,
        ClientFolder::Unavailable(reason) => {
            return Err(Failure::Refused(format!("no client folder: {reason}")));
        }
    };

    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let source = FsSource::client(&dirs);
    let build = crate::client_build(&dirs)?;
    let mode = if is_real_fs(context) {
        CacheMode::from_flags(args.no_cache, args.rescan)
    } else {
        CacheMode::Uncached
    };
    let index = cached_index(&source, &dirs.rom, CacheKind::Client, mode, &cipher, build)?;

    let wanted_class = args
        .class
        .as_deref()
        .map(|name| name.trim().trim_start_matches('.').to_ascii_lowercase());

    let mut rows: Vec<(String, String, String, u32)> = Vec::new();
    for holder in index.entries() {
        let archive = index.archive_of(holder).replace('\\', "/");
        if let Some(matcher) = &archive_matcher
            && !matcher.is_match(&archive)
        {
            continue;
        }
        let type_id = holder.info.type_id;
        let class_info = class_of(type_id);
        let class_label = class_info
            .map(|c| c.name.to_owned())
            .or_else(|| name_of(type_id).map(str::to_owned))
            .unwrap_or_else(|| format!("0x{type_id:08x}"));
        if let Some(wanted) = &wanted_class {
            let matches_class = class_label.to_ascii_lowercase() == *wanted
                || class_info.is_some_and(|c| c.extension.eq_ignore_ascii_case(wanted))
                || format!("0x{type_id:08x}") == *wanted
                || format!("{type_id:08x}") == *wanted;
            if !matches_class {
                continue;
            }
        }
        let entry = format!(
            "{}.{}",
            holder.info.path_text().replace('\\', "/"),
            extension_of(type_id)
        );
        if let Some(matcher) = &entry_matcher
            && !matcher.is_match(&entry)
        {
            continue;
        }
        rows.push((archive, entry, class_label, holder.info.size.orgsize()));
    }

    rows.sort();
    let iter = match args.limit {
        Some(limit) => &rows[..rows.len().min(limit)],
        None => &rows[..],
    };
    for (archive, entry, class_label, size) in iter {
        writeln!(out, "{archive}\t{entry}\t{class_label}\t{size}")?;
    }
    Ok(())
}
