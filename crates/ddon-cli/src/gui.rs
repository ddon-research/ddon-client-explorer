//! The screen commands, each on a screen found through the client's archive index:
//!
//! - `gui deps <path> [--archive <arc>] [--client <dir>] [--loaded <arc>]... [--language <xxx>]
//!   [--json] [--strict | --strict-applied]`: a screen's whole dependency tree.
//! - `gui render <path> …` ([`render`]): the screen drawn into a PNG at a sequence and frame.
//!
//! The screen is the rGUI entry at `path` (its folders separated by `\` or `/`, with or without
//! `.gui`) in `--archive`, else in the first archive that holds it in sorted order; that archive
//! is the screen's own, looked in first. Each archive `--loaded` names is looked in next, in
//! order, as the game takes a resource it has already loaded; then the rest in sorted order.
//! `--language` names the language short name a path's language token is replaced by in the
//! loaded variant the game looks for first; without it the token stays as written.
//!
//! `deps`' output is a `gui` line (the screen and its own archive), then the tree as JSON with
//! `--json`; a `differing` line for each node whose path other archives hold with other content
//! (the node, the archive taken and the others); a line for each node missing or not applied;
//! and the `completeness` line. `--strict` counts each missing node but one drawn at run time as
//! a finding, `--strict-applied` each node not applied too; a finding exits 1.

pub(crate) mod doc;
mod render;

use crate::model::lookup::{self, Client};
use crate::{Context, Failure};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::{LANGUAGE_SHORT_NAMES, Reading, ResourceKey};
use ddon_client::dti::type_id_of_class;
use ddon_client::gui::Gui;
use ddon_client::index::ByteSource;
use ddon_client::resolve::Origin;
use ddon_client_fs::{ClientArchives, ClientFolder, Node, Resolver, Strictness};
use std::io::Write;
use std::path::PathBuf;

/// The screen commands.
#[derive(Subcommand, Debug)]
pub(crate) enum GuiCommand {
    /// Print a screen's dependency tree: its textures, fonts and their pages, messages,
    /// included screens and general resources, each node whose holders differ, missing or not
    /// applied, and the completeness line.
    Deps(DepsArgs),
    /// Draw a screen into a PNG at a sequence and frame, by the game's draw order, anchoring,
    /// stencil masks and blend states, with a report beside it (`<out>.report.json`) of what
    /// was drawn, skipped and not read.
    Render(render::RenderArgs),
    /// Write a screen as an editable JSON or YAML document, with optional view-only sprite PNGs.
    Export(doc::ExportArgs),
    /// Compile an edited screen document back into a `.gui` file using its source as template.
    Import(doc::ImportArgs),
}

/// The screen a command reads and the archives it is looked up through.
#[derive(Args, Debug)]
pub(crate) struct ScreenArgs {
    /// The screen's path in the archives, with or without `.gui`.
    path: String,
    /// The archive that holds the screen, under `rom`; without it, the first that does.
    #[arg(long)]
    archive: Option<String>,
    /// The client folder (its native folder or `rom`); without it, the one `DDON_CLIENT_DIR`
    /// names.
    #[arg(long)]
    client: Option<PathBuf>,
    /// An archive under `rom` taken as loaded, looked in after the screen's own; repeatable,
    /// in order.
    #[arg(long)]
    loaded: Vec<String>,
    /// The language short name (`jpn`, `eng`…) a path's language token is replaced by.
    #[arg(long)]
    language: Option<String>,
}

/// `gui deps`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct DepsArgs {
    #[command(flatten)]
    screen: ScreenArgs,
    /// Print the tree as JSON.
    #[arg(long)]
    json: bool,
    /// Exit 1 on each missing node but one drawn at run time.
    #[arg(long)]
    strict: bool,
    /// As `--strict`, and on each node not applied.
    #[arg(long)]
    strict_applied: bool,
}

impl DepsArgs {
    fn strictness(&self) -> Strictness {
        if self.strict_applied {
            Strictness::MissingAndNotApplied
        } else if self.strict {
            Strictness::Missing
        } else {
            Strictness::Lenient
        }
    }
}

/// A screen found in the client: its key and its own archive, and what reads them.
pub(crate) struct Located {
    client: Client,
    cipher: Cipher,
    own: String,
    key: ResourceKey,
}

impl Located {
    /// The resolver the screen's resources are found through: its own archive first, then
    /// `--loaded`'s, then the rest.
    fn resolver<'a>(&'a self, args: &ScreenArgs) -> Resolver<'a> {
        Resolver {
            native: Some(&self.client.source as &dyn ByteSource),
            archives: Some(ClientArchives {
                index: &self.client.index,
                source: &self.client.source,
                cipher: &self.cipher,
                own: Some(&self.own),
            }),
            loaded: args.loaded.clone(),
            language: args.language.clone(),
            ..Resolver::default()
        }
    }
}

/// Runs a screen command.
pub(crate) fn run(
    command: &GuiCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        GuiCommand::Deps(args) => deps(args, context, out),
        GuiCommand::Render(args) => render::run(args, context, out),
        GuiCommand::Export(args) => doc::run_export(args, context, out),
        GuiCommand::Import(args) => doc::run_import(args, out),
    }
}

/// The screen `args` names, refused where the language is no short name, there is no client
/// folder or no archive holds it.
fn locate(args: &ScreenArgs, context: &Context) -> Result<Located, Failure> {
    if let Some(language) = &args.language
        && !LANGUAGE_SHORT_NAMES.contains(&language.as_str())
    {
        return Err(Failure::Refused(format!(
            "--language {language} is not a language short name: {}",
            LANGUAGE_SHORT_NAMES.join(", ")
        )));
    }
    let folder = match &args.client {
        Some(dir) => ClientFolder::resolve(Some(dir.clone().into_os_string()), context.is_dir),
        None => context.client_from_env.clone(),
    };
    let Some(client) = lookup::client(Some(folder))? else {
        return Err(Failure::Refused("no client folder".to_owned()));
    };
    let cipher = Cipher::pc().map_err(Failure::Container)?;
    let path = args.path.replace('/', "\\");
    let suffix = format!(".{}", Gui::EXTENSION);
    let tail = path.len().saturating_sub(suffix.len());
    let path = if path
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        &path[..tail]
    } else {
        &path
    };
    let type_id = type_id_of_class(Gui::CLASS)
        .ok_or_else(|| Failure::Refused(format!("{} has no DTI id", Gui::CLASS)))?;
    let key = ResourceKey::Path {
        type_id,
        path: path.to_owned(),
    };
    let holders = client.index.holders(path, type_id);
    let own = match &args.archive {
        Some(archive) => holders
            .iter()
            .map(|holder| client.index.archive_of(holder))
            .find(|held| {
                held.replace('\\', "/")
                    .eq_ignore_ascii_case(&archive.replace('\\', "/"))
            }),
        None => holders
            .first()
            .map(|holder| client.index.archive_of(holder)),
    }
    .map(str::to_owned)
    .ok_or_else(|| {
        let place = args
            .archive
            .as_ref()
            .map_or_else(|| "the client's archives".to_owned(), Clone::clone);
        Failure::Refused(format!("no screen {key} in {place}"))
    })?;
    Ok(Located {
        client,
        cipher,
        own,
        key,
    })
}

/// `gui deps`.
fn deps(args: &DepsArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let located = locate(&args.screen, context)?;
    let resolver = located.resolver(&args.screen);
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };
    let tree = resolver.tree(&located.key, &reading);
    writeln!(
        out,
        "gui\t{}\t{}",
        located.key,
        located.own.replace('\\', "/")
    )?;
    if args.json {
        serde_json::to_writer_pretty(&mut *out, &tree)
            .map_err(|error| Failure::Refused(error.to_string()))?;
        writeln!(out)?;
    }
    differing(&tree, out)?;
    match lookup::report(&tree, "gui", args.strictness(), out)? {
        0 => Ok(()),
        count => Err(Failure::Findings(count)),
    }
}

/// A `differing` line for each node of `tree` whose path other archives hold with other
/// content: the node's edges, its key, the archive taken and the others.
fn differing(tree: &Node, out: &mut impl Write) -> Result<(), Failure> {
    for placed in tree.walk() {
        let (Origin::OwnArchive {
            archive, differing, ..
        }
        | Origin::Indexed {
            archive, differing, ..
        }) = &placed.node.origin
        else {
            continue;
        };
        if differing.is_empty() {
            continue;
        }
        let path = if placed.path.is_empty() {
            "gui"
        } else {
            placed.path.as_str()
        };
        writeln!(
            out,
            "differing\t{path}\t{}\t{archive}\t{}",
            placed.node.key,
            differing.join(", ")
        )?;
    }
    Ok(())
}
