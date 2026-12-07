//! The hover abbreviations, generated from the glossary: each row
//! `| <a id="anchor"></a>Term, other name | meaning | … |` gives the forms a reader meets of each
//! name (the name, its plural, and the name with its first letter's case flipped, unless the name
//! keeps its case), each an `abbr` definition `*[form]: hover` whose hover is the meaning's first
//! sentence as plain text, at most [`LIMIT`] characters. A name holding code is left out, and so
//! is a form two rows claim. The site appends the file to every page (`pymdownx.snippets`'
//! `auto_append`), so `abbr` marks each form outside code.

use anyhow::{Result, bail};
use regex::Regex;
use std::collections::BTreeMap;

/// The hover's length at most, in characters, before the cut adds an ellipsis.
pub const LIMIT: usize = 150;

/// The generated file's first line.
pub const HEADER: &str = "[//]: # \"Generated from docs/reference/glossary.md by `cargo xtask site --write`; do not edit by hand.\"";

/// The abbreviations file and what it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Abbreviations {
    /// The file's text.
    pub text: String,
    /// The glossary's rows.
    pub terms: usize,
    /// The forms defined.
    pub forms: usize,
}

/// The patterns the glossary is read with.
struct Patterns {
    row: Regex,
    link: Regex,
    tag: Regex,
    qualifier: Regex,
}

impl Patterns {
    fn new() -> Result<Self> {
        Ok(Self {
            row: Regex::new(r#"^\|\s*<a id="([^"]+)"></a>"#)?,
            link: Regex::new(r"!?\[([^\[\]]*)\]\([^()\s]*\)")?,
            tag: Regex::new(r"</?[a-zA-Z][^>]*>")?,
            qualifier: Regex::new(r"\s*\([^()]*\)$")?,
        })
    }
}

/// The meaning as plain text: links to their text, code marks, emphasis and tags dropped.
fn plain(patterns: &Patterns, markdown: &str) -> String {
    let mut text = markdown.replace("\\|", "|");
    loop {
        let next = patterns.link.replace_all(&text, "$1").into_owned();
        if next == text {
            break;
        }
        text = next;
    }
    let text = patterns.tag.replace_all(&text, "");
    let text: String = text.chars().filter(|c| !matches!(c, '`' | '*')).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The meaning's first sentence as plain text, cut at a word to [`LIMIT`] characters.
fn hover(patterns: &Patterns, meaning: &str) -> String {
    let text = plain(patterns, meaning);
    let first = text
        .match_indices(". ")
        .find(|(at, _)| {
            text[at + 2..]
                .chars()
                .next()
                .is_some_and(|c| c.is_uppercase() || c == '(')
        })
        .map_or(text.as_str(), |(at, _)| &text[..at]);
    let first = first.trim_end_matches('.');
    if first.chars().count() <= LIMIT {
        return first.to_owned();
    }
    let head: String = first.chars().take(LIMIT - 1).collect();
    let cut = head.rfind(' ').map_or(head.as_str(), |at| &head[..at]);
    format!("{}…", cut.trim_end_matches([',', ';', ':', ' ']))
}

fn keeps_case(name: &str) -> bool {
    name.chars()
        .skip(1)
        .any(|c| c.is_uppercase() || c.is_ascii_digit() || c == '_')
}

fn plural(name: &str) -> Option<String> {
    let last = name.rsplit([' ', '-']).next().unwrap_or(name);
    if last.chars().count() < 2
        || !last.chars().last().is_some_and(char::is_alphabetic)
        || last.ends_with('s')
        || last.ends_with("ed")
        || last.ends_with("ing")
    {
        return None;
    }
    if last.ends_with('x') || last.ends_with("sh") || last.ends_with("ch") {
        return Some(format!("{name}es"));
    }
    let mut chars = last.chars().rev();
    if chars.next() == Some('y') && chars.next().is_some_and(|c| !"aeiou".contains(c)) {
        return Some(format!("{}ies", &name[..name.len() - 1]));
    }
    Some(format!("{name}s"))
}

/// The spellings of `name` a reader meets: itself and, unless it keeps its case, its first
/// letter's other case, each with its plural.
fn forms(name: &str) -> Vec<String> {
    let mut spellings = vec![name.to_owned()];
    if !keeps_case(name) {
        let mut chars = name.chars();
        if let Some(first) = chars.next() {
            let flipped: String = if first.is_uppercase() {
                first.to_lowercase().collect()
            } else {
                first.to_uppercase().collect()
            };
            spellings.push(flipped + chars.as_str());
        }
    }
    let mut found = Vec::new();
    for spelling in spellings {
        if let Some(many) = plural(&spelling) {
            found.push(spelling);
            found.push(many);
        } else {
            found.push(spelling);
        }
    }
    found.dedup();
    found
}

/// The abbreviations file of `glossary`, the glossary page's text.
///
/// # Errors
///
/// A glossary with no row.
pub fn abbreviations(glossary: &str) -> Result<Abbreviations> {
    let patterns = Patterns::new()?;
    let mut claims: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut order: Vec<(String, String)> = Vec::new();
    let mut terms = 0;
    for line in glossary.lines() {
        let Some(captures) = patterns.row.captures(line) else {
            continue;
        };
        let anchor = captures[1].to_owned();
        let cells: Vec<&str> = line.split(" | ").collect();
        let Some(meaning) = cells.get(1) else {
            continue;
        };
        terms += 1;
        let term = patterns
            .tag
            .replace_all(cells[0].trim_start_matches('|'), "");
        let term = patterns.qualifier.replace(term.trim(), "");
        let text = hover(&patterns, meaning.trim().trim_end_matches('|').trim_end());
        for name in term
            .split(", ")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            if name.contains('`') {
                continue;
            }
            for form in forms(name) {
                let anchors = claims.entry(form.clone()).or_default();
                if anchors.is_empty() {
                    order.push((form, text.clone()));
                }
                anchors.push(anchor.clone());
            }
        }
    }
    if terms == 0 {
        bail!("the glossary has no row `| <a id=\"…\"></a>Term | meaning |`");
    }
    let mut lines = vec![HEADER.to_owned()];
    for (form, text) in &order {
        let anchors = &claims[form];
        if anchors.iter().all(|anchor| *anchor == anchors[0]) {
            lines.push(format!("*[{form}]: {text}"));
        }
    }
    let forms = lines.len() - 1;
    Ok(Abbreviations {
        text: lines.join("\n\n") + "\n",
        terms,
        forms,
    })
}
