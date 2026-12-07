//! The site's draw.io diagrams: each `docs/diagrams/<name>.drawio` beside its `<name>.svg`
//! export, checked with no draw.io. What a pair must be:
//!
//! - **paired:** every `.drawio` has its `.svg` and every `.svg` in `docs/diagrams` its
//!   `.drawio`; a source lies in `docs/diagrams` alone, and a page embeds the `.svg`;
//! - **fresh:** the SVG root's `data-source-sha256` is the SHA-256 of the source with CRLF read
//!   as LF, which the export stamps;
//! - **well formed:** draw.io's file structure (one root cell `0`, a layer `1`, each other cell
//!   a vertex or an edge with a geometry, edges whose ends exist), uncompressed, no page theme;
//! - **in the palette:** every `*Color` is `default`, `none` or a `light-dark()` pair of a
//!   category of `docs/stylesheets/ddon-palette.css`; no gradient, image, sketch or comic
//!   style, no fixed colour in a label; a diagram of more than one category or with a dashed
//!   line carries a legend, a container with id `legend` and cells in it;
//! - **light:** an SVG of at most [`SVG_CAP`] bytes with no `data:` URI, no `<image>` and no
//!   embedded copy of its source.
//!
//! An export is written by draw.io Desktop's command line
//! (`draw.io -x -f svg -t --theme auto --embed-svg-fonts false <name>.drawio`) and then stamped
//! (`tools/docs/check.sh --export`).

use super::Source;
use roxmltree::{Document, Node, ParsingOptions};
use sha2::{Digest as _, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// The diagrams' folder under the workspace root.
pub const DIAGRAMS: &str = "docs/diagrams/";
/// The palette's stylesheet under the workspace root.
pub const PALETTE: &str = "docs/stylesheets/ddon-palette.css";
/// The largest SVG export the check takes.
pub const SVG_CAP: usize = 256 * 1024;
/// The SVG root's attribute that records its source's hash.
pub const STAMP: &str = "data-source-sha256";
/// The id of the container that holds a diagram's legend.
pub const LEGEND: &str = "legend";

/// The palette: each normalized `light-dark()` pair with its category's name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Palette {
    /// Each pair, normalized, with the category it belongs to.
    pub pairs: BTreeMap<String, String>,
}

impl Palette {
    /// The pairs of a stylesheet's `--ddon-<category>-<fill|stroke|text>` tokens: the light
    /// value from the block before the slate scheme's, the dark one from the slate block.
    #[must_use]
    pub fn of_css(css: &str) -> Self {
        let (light, dark) = css
            .split_once("[data-md-color-scheme=\"slate\"]")
            .unwrap_or((css, ""));
        let tokens = |block: &str| -> BTreeMap<(String, String), String> {
            let mut found = BTreeMap::new();
            for part in block.split("--ddon-").skip(1) {
                let Some((name, rest)) = part.split_once(':') else {
                    continue;
                };
                let Some((category, role)) = name.rsplit_once('-') else {
                    continue;
                };
                let value: String = rest
                    .trim_start()
                    .chars()
                    .take_while(|c| *c == '#' || c.is_ascii_hexdigit())
                    .collect();
                if value.len() > 1 {
                    found.insert((category.to_owned(), role.to_owned()), value);
                }
            }
            found
        };
        let dark = tokens(dark);
        let mut pairs = BTreeMap::new();
        for (key, value) in tokens(light) {
            if let Some(other) = dark.get(&key) {
                pairs.insert(
                    normalized(&format!("light-dark({value}, {other})")),
                    key.0.clone(),
                );
            }
        }
        Self { pairs }
    }

    /// The number of categories.
    #[must_use]
    pub fn categories(&self) -> usize {
        self.pairs.values().collect::<BTreeSet<_>>().len()
    }
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
}

/// The SHA-256 of `source` with each CRLF read as LF, in lower-case hex.
#[must_use]
pub fn source_sha256(source: &[u8]) -> String {
    let mut hasher = Sha256::new();
    let mut rest = source;
    while let Some(at) = rest.windows(2).position(|pair| pair == b"\r\n") {
        hasher.update(&rest[..at]);
        rest = &rest[at + 1..];
    }
    hasher.update(rest);
    hasher
        .finalize()
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// `svg` (draw.io's export) with `sha256` stamped on its root, and the root's random id
/// replaced by one derived from it, so an export of one source is the same bytes every time.
#[must_use]
pub fn stamp(svg: &str, sha256: &str) -> Option<String> {
    let start = svg.find("<svg ")?;
    let end = start + svg[start..].find('>')?;
    let root_tag = &svg[start..end];
    let mut text = svg.to_owned();
    if let Some(at) = root_tag.find(" id=\"") {
        let value_start = start + at + " id=\"".len();
        let value_end = value_start + svg[value_start..].find('"')?;
        let random = &svg[value_start..value_end];
        if !random.is_empty() {
            text = text.replace(random, &format!("ge-svg-{}", sha256.get(..20)?));
        }
    }
    if root_tag.contains(STAMP) {
        let at = text.find(STAMP)? + STAMP.len() + 2;
        let close = at + text[at..].find('"')?;
        text.replace_range(at..close, sha256);
        return Some(text);
    }
    text.insert_str(start + "<svg".len(), &format!(" {STAMP}=\"{sha256}\""));
    Some(text)
}

fn has_data_uri(text: &str) -> bool {
    text.match_indices("data:").any(|(at, _)| {
        let rest = &text[at + "data:".len()..];
        let kind = rest
            .bytes()
            .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
            .count();
        kind > 0 && rest.as_bytes().get(kind) == Some(&b'/')
    })
}

fn style(text: &str) -> BTreeMap<&str, &str> {
    text.split(';')
        .filter(|entry| !entry.trim().is_empty())
        .map(|entry| entry.split_once('=').unwrap_or((entry, "")))
        .collect()
}

fn fixed_colour_in_label(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.contains("rgb(")
        || lower.contains("color=")
        || lower.contains("color:")
        || lower.match_indices('#').any(|(at, _)| {
            lower[at + 1..]
                .chars()
                .take(3)
                .filter(char::is_ascii_hexdigit)
                .count()
                == 3
        })
}

/// Every finding in `text`, a `.drawio` source, against `palette`.
#[must_use]
pub fn source_findings(text: &str, palette: &Palette) -> Vec<String> {
    let document = match Document::parse(text) {
        Ok(document) => document,
        Err(error) => return vec![format!("not well-formed XML: {error}")],
    };
    let mut found = Vec::new();
    if has_data_uri(text) {
        found.push("holds a `data:` URI: no embedded image".to_owned());
    }
    let root = document.root_element();
    if root.tag_name().name() != "mxfile" {
        found.push(format!(
            "its root is <{}>, not <mxfile>",
            root.tag_name().name()
        ));
        return found;
    }
    let pages: Vec<Node> = root
        .children()
        .filter(|node| node.has_tag_name("diagram"))
        .collect();
    if pages.is_empty() {
        found.push("no <diagram> page".to_owned());
    }
    let mut seen = BTreeSet::new();
    for page in pages {
        let id = page.attribute("id").unwrap_or_default();
        let label = format!("page {id:?}");
        if id.is_empty() || page.attribute("name").is_none() {
            found.push(format!("{label}: a <diagram> needs an id and a name"));
        }
        if !seen.insert(id) {
            found.push(format!("{label}: a second page with this id"));
        }
        match page
            .children()
            .find(|node| node.has_tag_name("mxGraphModel"))
        {
            Some(model) => found.extend(
                model_findings(model, palette)
                    .into_iter()
                    .map(|finding| format!("{label}: {finding}")),
            ),
            None => found.push(if page.text().is_some_and(|text| !text.trim().is_empty()) {
                format!("{label}: compressed; save it uncompressed")
            } else {
                format!("{label}: no <mxGraphModel>")
            }),
        }
    }
    found
}

/// One cell of a page: the element its id is on, and its `mxCell`.
struct Cell<'a, 'input> {
    id: &'a str,
    outer: Node<'a, 'input>,
    inner: Node<'a, 'input>,
}

/// What the cells of a page share while each is checked: the ids, the palette, and the
/// categories and line styles found so far.
struct Seen<'a, 'input, 'p> {
    ids: BTreeMap<&'a str, Node<'a, 'input>>,
    palette: &'p Palette,
    categories: BTreeSet<String>,
    dashed: bool,
}

fn model_findings(model: Node<'_, '_>, palette: &Palette) -> Vec<String> {
    let mut found = Vec::new();
    if model.attribute("style").is_some() {
        found.push("a page theme (`style` on <mxGraphModel>): use the palette".to_owned());
    }
    if model.attribute("extFonts").is_some() {
        found.push("web fonts (`extFonts`) load from the network".to_owned());
    }
    if let Some(background) = model.attribute("background")
        && background != "none"
        && !palette.pairs.contains_key(&normalized(background))
    {
        found.push(format!(
            "the page background {background:?} is outside the palette"
        ));
    }
    let Some(root) = model.children().find(|node| node.has_tag_name("root")) else {
        found.push("no <root>".to_owned());
        return found;
    };
    let cells = cells(root, &mut found);
    let mut seen = Seen {
        ids: cells.iter().map(|cell| (cell.id, cell.inner)).collect(),
        palette,
        categories: BTreeSet::new(),
        dashed: false,
    };
    if seen.ids.len() != cells.len() {
        found.push("two cells share an id".to_owned());
    }
    if seen
        .ids
        .get("0")
        .is_none_or(|cell| cell.attribute("parent").is_some())
    {
        found.push("no root cell `0` without a parent".to_owned());
    }
    if seen
        .ids
        .get("1")
        .is_none_or(|cell| cell.attribute("parent") != Some("0"))
    {
        found.push("no layer `1` with parent `0`".to_owned());
    }
    for cell in &cells {
        found.extend(
            cell_findings(cell, &mut seen)
                .into_iter()
                .map(|finding| format!("cell {:?}: {finding}", cell.id)),
        );
    }
    let has_legend = seen.ids.contains_key(LEGEND)
        && cells
            .iter()
            .any(|cell| cell.inner.attribute("parent") == Some(LEGEND));
    if (seen.categories.len() > 1 || seen.dashed) && !has_legend {
        found.push(format!(
            "its own visual language ({} palette categories{}) and no legend: a container with \
             id `{LEGEND}` and a cell per meaning",
            seen.categories.len(),
            if seen.dashed { ", dashed lines" } else { "" }
        ));
    }
    found
}

/// The cells of a page's `<root>`; each element that is no cell, or has no id, is a finding.
fn cells<'a, 'input>(root: Node<'a, 'input>, found: &mut Vec<String>) -> Vec<Cell<'a, 'input>> {
    let mut cells = Vec::new();
    for node in root.children().filter(Node::is_element) {
        let inner = if node.has_tag_name("mxCell") {
            Some(node)
        } else {
            node.children().find(|child| child.has_tag_name("mxCell"))
        };
        let Some(inner) = inner else {
            found.push(format!(
                "a <{}> in <root> that is no cell",
                node.tag_name().name()
            ));
            continue;
        };
        let Some(id) = node.attribute("id") else {
            found.push("a cell without an id".to_owned());
            continue;
        };
        cells.push(Cell {
            id,
            outer: node,
            inner,
        });
    }
    cells
}

/// What is wrong with one cell: its parent, its style, its label, its kind and its geometry.
fn cell_findings(cell: &Cell<'_, '_>, seen: &mut Seen<'_, '_, '_>) -> Vec<String> {
    let mut found = Vec::new();
    let inner = cell.inner;
    let parent = inner.attribute("parent");
    if parent == Some(cell.id) {
        found.push("its own parent".to_owned());
    } else if let Some(parent) = parent
        && !seen.ids.contains_key(parent)
    {
        found.push(format!("its parent {parent:?} is no cell"));
    }
    let entries = style(inner.attribute("style").unwrap_or_default());
    seen.dashed |= entries.get("dashed") == Some(&"1");
    found.extend(style_findings(&entries, seen.palette, &mut seen.categories));
    let label = cell
        .outer
        .attribute("value")
        .or_else(|| cell.outer.attribute("label"))
        .unwrap_or_default();
    if fixed_colour_in_label(label) {
        found.push("a fixed colour in its label: style the cell with the palette".to_owned());
    }
    if parent.is_none() || parent == Some("0") {
        return found;
    }
    let edge = inner.attribute("edge") == Some("1");
    if (inner.attribute("vertex") == Some("1")) == edge {
        found.push("needs exactly one of vertex=\"1\" and edge=\"1\"".to_owned());
    }
    let Some(geometry) = inner
        .children()
        .find(|node| node.has_tag_name("mxGeometry") && node.attribute("as") == Some("geometry"))
    else {
        found.push("no <mxGeometry as=\"geometry\">".to_owned());
        return found;
    };
    if edge {
        for (end, point) in [("source", "sourcePoint"), ("target", "targetPoint")] {
            match inner.attribute(end) {
                Some(other) if !seen.ids.contains_key(other) => {
                    found.push(format!("its {end} {other:?} is no cell"));
                }
                None if !geometry.children().any(|node| {
                    node.has_tag_name("mxPoint") && node.attribute("as") == Some(point)
                }) =>
                {
                    found.push(format!("no {end} and no {point}"));
                }
                Some(_) | None => {}
            }
        }
    }
    found
}

fn style_findings(
    entries: &BTreeMap<&str, &str>,
    palette: &Palette,
    categories: &mut BTreeSet<String>,
) -> Vec<String> {
    let mut found = Vec::new();
    if entries.contains_key("image") || entries.get("shape") == Some(&"image") {
        found.push("`image`: an embedded or linked image".to_owned());
    }
    for key in ["sketch", "comic"] {
        if entries.get(key).is_some_and(|value| *value != "0") {
            found.push(format!(
                "`{key}`: the hand-drawn style, decoration with no meaning"
            ));
        }
    }
    for (key, value) in entries {
        if !key.ends_with("Color") || matches!(*value, "default" | "none") {
            continue;
        }
        if *key == "gradientColor" {
            found.push("`gradientColor`: a gradient, decoration with no meaning".to_owned());
        } else if let Some(category) = palette.pairs.get(&normalized(value)) {
            categories.insert(category.clone());
        } else {
            found.push(format!(
                "`{key}={value}` is outside the palette (`default`, `none` or a pair of {PALETTE})"
            ));
        }
    }
    found
}

/// Every finding in `svg`, an export whose source hashes to `expected`.
#[must_use]
pub fn svg_findings(svg: &[u8], expected: &str) -> Vec<String> {
    let mut found = Vec::new();
    if svg.len() > SVG_CAP {
        found.push(format!(
            "{} bytes, over the cap of {SVG_CAP}: split the diagram",
            svg.len()
        ));
    }
    let Ok(text) = std::str::from_utf8(svg) else {
        found.push("not UTF-8".to_owned());
        return found;
    };
    if has_data_uri(text) {
        found.push("holds a `data:` URI: no embedded image or font".to_owned());
    }
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = match Document::parse_with_options(text, options) {
        Ok(document) => document,
        Err(error) => {
            found.push(format!("not well-formed XML: {error}"));
            return found;
        }
    };
    let root = document.root_element();
    if root.tag_name().name() != "svg" {
        found.push(format!(
            "its root is <{}>, not <svg>",
            root.tag_name().name()
        ));
    }
    if root.attribute("content").is_some() {
        found.push("embeds its source (a root `content` attribute): export without -e".to_owned());
    }
    if root.descendants().any(|node| node.has_tag_name("image")) {
        found.push("holds an <image>".to_owned());
    }
    match root.attribute(STAMP) {
        None => found.push(format!(
            "has no {STAMP} stamp (run `bash tools/docs/check.sh --export`)"
        )),
        Some(stamp) if stamp != expected => found.push(format!(
            "stale: stamped {stamp}, its source is {expected} (run `bash tools/docs/check.sh --export`)"
        )),
        Some(_) => {}
    }
    found
}

/// Every pair of `sources` checked, each `.svg` looked for in `pages`; the number of pairs, or
/// every finding.
///
/// # Errors
///
/// Each finding, naming its file.
pub fn check(sources: &[Source], pages: &[(String, String)]) -> Result<usize, Vec<String>> {
    let mut found = Vec::new();
    let palette = sources
        .iter()
        .find(|source| source.path == PALETTE)
        .map(|source| Palette::of_css(&String::from_utf8_lossy(&source.bytes)));
    let mut drawio = BTreeMap::new();
    let mut svg = BTreeMap::new();
    for source in sources {
        if let Some(stem) = source.path.strip_suffix(".drawio") {
            if !source.path.starts_with(DIAGRAMS) || stem[DIAGRAMS.len()..].contains('/') {
                found.push(format!(
                    "{}: a draw.io source outside {DIAGRAMS}",
                    source.path
                ));
                continue;
            }
            drawio.insert(&stem[DIAGRAMS.len()..], &source.bytes);
        } else if let Some(stem) = source.path.strip_suffix(".svg")
            && let Some(name) = stem.strip_prefix(DIAGRAMS)
        {
            svg.insert(name, &source.bytes);
        }
    }
    if drawio.is_empty() && svg.is_empty() {
        return if found.is_empty() { Ok(0) } else { Err(found) };
    }
    let Some(palette) = palette.filter(|palette| !palette.pairs.is_empty()) else {
        found.push(format!("{PALETTE}: no --ddon-* light and dark tokens"));
        return Err(found);
    };
    let names: BTreeSet<&str> = drawio.keys().chain(svg.keys()).copied().collect();
    for name in &names {
        let label = format!("{DIAGRAMS}{name}");
        let Some(source) = drawio.get(name) else {
            found.push(format!("{label}.svg: no {name}.drawio beside it"));
            continue;
        };
        match std::str::from_utf8(source) {
            Ok(text) => found.extend(
                source_findings(text, &palette)
                    .into_iter()
                    .map(|finding| format!("{label}.drawio: {finding}")),
            ),
            Err(_) => found.push(format!("{label}.drawio: not UTF-8")),
        }
        let Some(export) = svg.get(name) else {
            found.push(format!(
                "{label}.drawio: no {name}.svg beside it (run `bash tools/docs/check.sh --export`)"
            ));
            continue;
        };
        found.extend(
            svg_findings(export, &source_sha256(source))
                .into_iter()
                .map(|finding| format!("{label}.svg: {finding}")),
        );
        let embed = format!("diagrams/{name}.svg");
        if !pages.iter().any(|(_, text)| text.contains(&embed)) {
            found.push(format!("{label}.svg: no page embeds it"));
        }
    }
    if found.is_empty() {
        Ok(drawio.len())
    } else {
        Err(found)
    }
}
