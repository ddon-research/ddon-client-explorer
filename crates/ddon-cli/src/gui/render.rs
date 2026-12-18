//! `gui render <path> [--archive] [--client] [--loaded]... [--language] --sequence <name>
//! --frame <n> [--size WxH] [--hide <instance>]... [--text <object>=<string>]...
//! [--message <object>=<package>:<key>]...
//! [--background RRGGBBAA] --out <png>`: the
//! screen drawn ([`ddon_export::gui_raster::render`]) into a PNG, and its report beside it as
//! `<out>.report.json`: each node drawn, each skipped with its reason, each feature not read
//! with its count, and the instances `--hide` set invisible and the strings `--text` set, as
//! given.
//!
//! The blend states are the effect file's (`usershader/DDOShaderPackage.mfx` in the client's
//! native folder). The output is one line: `rendered`, the PNG's path, and the counts drawn,
//! skipped and not read.

use super::{ScreenArgs, locate};
use crate::{Context, Failure};
use clap::Args;
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::deps::{Edge, ResourceKey, loaded_variant};
use ddon_client::gui_message::GuiMessage;
use ddon_client::gui_scene::{Request, message_of};
use ddon_client::resolve::Resolver;
use ddon_client::shader::Shader;
use ddon_export::gui_raster;
use ddon_export::texture::encode_png;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

/// `gui render`'s arguments.
#[derive(Args, Debug)]
pub(crate) struct RenderArgs {
    #[command(flatten)]
    screen: ScreenArgs,
    /// The sequence each animation plays, by name; one without it plays its first.
    #[arg(long, default_value = "DEFAULT")]
    sequence: String,
    /// The frame of the sequence.
    #[arg(long, default_value_t = 0.0)]
    frame: f32,
    /// The target's size, `<width>x<height>`; without it, the screen's `viewSize`.
    #[arg(long, value_parser = parse_size)]
    size: Option<[u32; 2]>,
    /// An instance set invisible at run time, by name; repeatable.
    #[arg(long)]
    hide: Vec<String>,
    /// The string a text object shows, `<object>=<string>`, the object by its name or node
    /// path (its text is set by code at run time); repeatable.
    #[arg(long, value_parser = parse_text)]
    text: Vec<(String, String)>,
    /// The message a text object shows, `<object>=<package>:<key>`: the message the key names
    /// in the message package (`.gmd`, its path in the archives, the language token replaced
    /// by `--language`), as code sets a package's message on it; repeatable. `--text` wins
    /// over it.
    #[arg(long, value_parser = parse_message)]
    message: Vec<(String, PackageMessage)>,
    /// The colour under the screen, eight hex digits `RRGGBBAA`.
    #[arg(long, value_parser = parse_colour, default_value = "00000000")]
    background: [u8; 4],
    /// The PNG to write; the report goes beside it as `<out>.report.json`.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// `<width>x<height>`, each at least 1.
fn parse_size(text: &str) -> Result<[u32; 2], String> {
    let (width, height) = text
        .split_once('x')
        .ok_or_else(|| format!("{text}: not <width>x<height>"))?;
    let side = |side: &str| {
        side.parse::<u32>()
            .ok()
            .filter(|side| *side > 0)
            .ok_or_else(|| format!("{text}: a side is not a whole number from 1"))
    };
    Ok([side(width)?, side(height)?])
}

/// `<object>=<string>`, the object's name not empty.
fn parse_text(text: &str) -> Result<(String, String), String> {
    text.split_once('=')
        .filter(|(object, _)| !object.is_empty())
        .map(|(object, string)| (object.to_owned(), string.to_owned()))
        .ok_or_else(|| format!("{text}: not <object>=<string>"))
}

/// A message package's path and a key in it.
#[derive(Clone, Debug)]
struct PackageMessage {
    package: String,
    key: String,
}

/// `<object>=<package>:<key>`, none of the three empty; the key after the last `:`.
fn parse_message(text: &str) -> Result<(String, PackageMessage), String> {
    let refused = || format!("{text}: not <object>=<package>:<key>");
    let (object, message) = text
        .split_once('=')
        .filter(|(object, _)| !object.is_empty())
        .ok_or_else(refused)?;
    let (package, key) = message
        .rsplit_once(':')
        .filter(|(package, key)| !package.is_empty() && !key.is_empty())
        .ok_or_else(refused)?;
    Ok((
        object.to_owned(),
        PackageMessage {
            package: package.to_owned(),
            key: key.to_owned(),
        },
    ))
}

/// The string each `--message` names, read through `resolver`; refused where its package does
/// not resolve or read or holds no such key.
fn package_messages(
    args: &RenderArgs,
    resolver: &Resolver<'_>,
) -> Result<BTreeMap<String, String>, Failure> {
    let mut texts = BTreeMap::new();
    for (object, PackageMessage { package, key }) in &args.message {
        let refused =
            |why: String| Failure::Refused(format!("--message {object}: {package}: {why}"));
        let path = loaded_variant(
            &Edge::GuiMessage { id: 0 },
            package,
            resolver.language.as_deref(),
            Layout::Pc,
        )
        .unwrap_or_else(|| package.clone());
        let resource = ResourceKey::of_class(GuiMessage::CLASS, &path)
            .ok_or_else(|| refused("not a path".to_owned()))?;
        let bytes = resolver
            .lookup(&resource)
            .bytes
            .map_err(|error| refused(error.to_string()))?;
        let read =
            GuiMessage::read(&bytes, Layout::Pc).map_err(|error| refused(error.to_string()))?;
        let GuiMessage::V10302(read) = read else {
            return Err(refused(
                "a message package of a version with no layout here".to_owned(),
            ));
        };
        let text = message_of(&read, key).map_err(|error| refused(error.to_string()))?;
        texts.insert(object.clone(), text.to_owned());
    }
    Ok(texts)
}

/// `RRGGBBAA`.
fn parse_colour(text: &str) -> Result<[u8; 4], String> {
    let value = (text.len() == 8)
        .then(|| u32::from_str_radix(text, 16).ok())
        .flatten()
        .ok_or_else(|| format!("{text}: not eight hex digits RRGGBBAA"))?;
    Ok(value.to_be_bytes())
}

/// `gui render`.
pub(super) fn run(
    args: &RenderArgs,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let located = locate(&args.screen, context)?;
    let resolver = located.resolver(&args.screen);
    let effect = located.client.dirs.effect_file();
    let shader = std::fs::read(&effect)
        .map_err(|error| Failure::Refused(format!("{}: {error}", effect.display())))
        .and_then(|bytes| {
            Shader::read(&bytes, Layout::Pc)
                .map_err(|error| Failure::Refused(format!("{}: {error}", effect.display())))
        })?;
    let mut texts = package_messages(args, &resolver)?;
    texts.extend(args.text.iter().cloned());
    let request = Request {
        sequence: args.sequence.clone(),
        frame: args.frame,
        size: args.size,
        hidden: args.hide.clone(),
        texts,
        messages: BTreeMap::new(),
    };
    let rendered = gui_raster::render(
        &resolver,
        &located.key,
        Some(&shader),
        &request,
        args.background,
    )
    .map_err(|error| Failure::Refused(error.to_string()))?;
    let png = encode_png(&rendered.image).map_err(|error| Failure::Refused(error.to_string()))?;
    std::fs::write(&args.out, png).map_err(Failure::Output)?;
    let mut report_path = args.out.clone().into_os_string();
    report_path.push(".report.json");
    let report = serde_json::to_vec_pretty(&rendered.report)
        .map_err(|error| Failure::Refused(error.to_string()))?;
    std::fs::write(report_path, report).map_err(Failure::Output)?;
    writeln!(
        out,
        "rendered\t{}\tdrawn {}\tskipped {}\tunread {}",
        args.out.display(),
        rendered.report.drawn.len(),
        rendered.report.skipped.len(),
        rendered.report.unread.values().sum::<usize>()
    )?;
    Ok(())
}
