//! `cargo xtask enums --source <ddon-data-s2> [--check]`: writes `ddon-client`'s enum table from
//! a C++ source tree's headers and reference enum tables, or checks that the committed one is what
//! it writes.
//!
//! Each enum [`ENUMS`] names is found first by its qualified name in the headers of
//! `recompilation/src`: its scope is the namespaces, classes and structs around it, and header
//! definitions stay authoritative when both exist. Any enum absent from the headers is looked up in
//! the markdown tables of `docs/reference/*/enums.md`. Each enumerator needs its value written out
//! (`NAME = 1,`); an enum that is missing from both, has an enumerator without a value, or is
//! declared twice with different enumerators fails the run.

use crate::generated::{self, Mode, Target};
use anyhow::{Context as _, Result, bail};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use walkdir::WalkDir;

/// Where the table goes.
pub const TABLE: Target<'static> = Target {
    path: "crates/ddon-client/src/enrich/enums.rs",
    task: "enums",
};

/// The headers' folder, under the source checkout.
pub const SOURCE: &str = "recompilation/src";

/// The reference docs' folder, under the source checkout.
pub const DOCS_SOURCE: &str = "docs/reference";

/// The enums the table holds, by qualified name: each one a field of a document is declared as,
/// or one the code that reads the field converts its value to.
pub const ENUMS: [&str; 63] = [
    "MtProperty::TYPE",
    "SCENARIO_BOOT_ENUM",
    "SCENARIO_PRIO_ENUM",
    "SCENARIO_TASK_ENUM",
    "cEnemyStatusChange::BIT_COMMAND_TYPE",
    "cEvaluationName::cEvaluationPoint::CATEGORY",
    "cEventParam::EVENT_FLAG",
    "cEventParam::EVENT_TYPE",
    "cEventParam::LIGHT_CTRL_TYPE",
    "cEventParam::OM_CTRL_TYPE",
    "cGroupParam::KILL_AREA_TYPE",
    "cKeyCustomParam::KBM_FLAG_BIT",
    "cKeyCustomParam::PAD_FLAG_BIT",
    "cNamedParam::NAMED_TYPE",
    "cRage::MIND_STATUS",
    "cShopGoods::CATEGORY_TYPE",
    "cShopGoods::REPLENISH_TYPE",
    "cShopGoods::SALE_TYPE",
    "cShotReqInfo2::SHOT_REQ_TYPE",
    "nCatch::CATCH_TYPE",
    "nDDOGame::ELEMENT_TYPE",
    "nDraw::FORMAT_TYPE",
    "nDraw::TEXTURE_TYPE",
    "nEnemy::DMG_TIMER_TYPE",
    "nEnemy::DM_DIR_JUDGE_TYPE",
    "nEnemy::EM_CLASS_TYPE",
    "nEnemy::ENEMY_BLOOD_STAIN_TYPE",
    "nEnemy::ENEMY_CATEGORY",
    "nGUI::LANGUAGE",
    "nHuman::JOB_ENUM",
    "nLayout::U_KIND",
    "nObjCollision::SHRINK_BLOW_TYPE",
    "nObjCondition::OCD_BAD_TYPE",
    "nQuest::QUEST_TEXT_TYPE",
    "nRegionStatus::CORE_POINT_TYPE",
    "nRegionStatus::P_REGION_CATEGORY",
    "nRegionStatus::REGION_C_STATUS_TYPE",
    "nRegionStatus::REGION_REGENERATE_PRIORITY",
    "nStamina::CONTINUATION_TYPE",
    "nStamina::UPDATE_TYPE",
    "nStamina::VALUE_TYPE",
    "nStatusEnemy::WORKRATE_STATUS_TYPE",
    "nWeapon::WEAPON_CATEGORY",
    "nZone::ShapeInfoArea::CONCAVE_STATUS",
    "rGrass::GRASSTYPE",
    "rItemList::ITEM_CATEGORY",
    "rItemList::KIND_TYPE",
    "rItemList::SEX_TYPE",
    "rItemList::rItemParam::ELEMENT_TYPE",
    "rItemList::rItemParam::FLAG_TYPE",
    "rItemList::rItemParam::PHYSICAL_TYPE",
    "rItemList::rParam::PARAM_KIND",
    "rItemList::rVsEnemyParam::EM_PHYLOGENY_KIND",
    "rPawnQuestTalk::MSGTYPE",
    "rPawnQuestTalk::RESTYPE",
    "rScheduler::KEY::MODE",
    "rScheduler::TRACK::TYPE",
    "rSoundRequest::SOUND_REQUEST_CATEGORY",
    "rSoundStreamRequest::SOUND_STREAM_READ_TYPE",
    "rSoundStreamRequest::SOUND_STREAM_REQUEST_CATEGORY",
    "rSoundStreamRequest::SOUND_STREAM_REQUEST_COMMAND",
    "rStageInfo::LOAD_FLAG",
    "rTexDetailEdit::DETAIL_TYPE",
];

/// An enum's enumerators, `(value, name)` in their declaration's order.
pub type Enumerators = Vec<(i64, String)>;

/// Writes or checks the table from `<source>/recompilation/src`'s headers and
/// `<source>/docs/reference/*/enums.md`.
pub fn run(root: &Path, source: &Path, mode: Mode) -> Result<()> {
    let folder = source.join(SOURCE);
    let mut headers = Vec::new();
    for entry in WalkDir::new(&folder).sort_by_file_name() {
        let entry = entry.with_context(|| format!("walking {}", folder.display()))?;
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "h")
        {
            let text = std::fs::read_to_string(entry.path())
                .with_context(|| format!("reading {}", entry.path().display()))?;
            headers.push(text);
        }
    }
    let mut docs = Vec::new();
    let docs_folder = source.join(DOCS_SOURCE);
    if docs_folder.is_dir() {
        for entry in WalkDir::new(&docs_folder).sort_by_file_name() {
            let entry = entry.with_context(|| format!("walking {}", docs_folder.display()))?;
            if entry
                .path()
                .file_name()
                .is_some_and(|name| name == "enums.md")
            {
                let text = std::fs::read_to_string(entry.path())
                    .with_context(|| format!("reading {}", entry.path().display()))?;
                docs.push(text);
            }
        }
    }
    let text = render_with_docs(
        headers.iter().map(String::as_str),
        docs.iter().map(String::as_str),
        &ENUMS,
    )?;
    generated::emit(root, TABLE, &text, mode)?;
    eprintln!(
        "enums: {} enums, {} {}",
        ENUMS.len(),
        TABLE.path,
        match mode {
            Mode::Write => "written",
            Mode::Check => "current",
        }
    );
    Ok(())
}

/// The table's Rust source for `wanted`, each found in `headers`.
pub fn render<'a>(headers: impl Iterator<Item = &'a str>, wanted: &[&str]) -> Result<String> {
    render_with_docs(headers, std::iter::empty(), wanted)
}

/// The table's Rust source for `wanted`, looking in `headers` first and falling back to `docs`
/// markdown enum tables only for enums not declared in `headers`.
pub fn render_with_docs<'a>(
    headers: impl Iterator<Item = &'a str>,
    docs: impl Iterator<Item = &'a str>,
    wanted: &[&str],
) -> Result<String> {
    let mut found: BTreeMap<String, Enumerators> = BTreeMap::new();
    for header in headers {
        for (name, enumerators) in scan(header, wanted)? {
            insert_enum(&mut found, name, enumerators)?;
        }
    }
    let missing: Vec<&str> = wanted
        .iter()
        .copied()
        .filter(|name| !found.contains_key(*name))
        .collect();
    if !missing.is_empty() {
        let mut from_docs: BTreeMap<String, Enumerators> = BTreeMap::new();
        for markdown in docs {
            for (name, enumerators) in scan_docs(markdown, &missing)? {
                insert_enum(&mut from_docs, name, enumerators)?;
            }
        }
        for (name, enumerators) in from_docs {
            found.entry(name).or_insert(enumerators);
        }
    }
    let mut text = String::from(HEADER);
    let _ = writeln!(
        text,
        "pub(crate) const ENUMS: [(&str, &[(i64, &str)]); {}] = [",
        wanted.len()
    );
    for name in wanted {
        let Some(enumerators) = found.get(*name) else {
            bail!("{name} is in no header or reference enum table");
        };
        let _ = writeln!(text, "    (\"{name}\", &[");
        let mut line = String::from("        ");
        for (value, enumerator) in enumerators {
            let item = format!("({value}, \"{enumerator}\"),");
            if line.len() > 8 && line.len() + 1 + item.len() > 96 {
                text.push_str(&line);
                text.push('\n');
                line.clear();
                line.push_str("        ");
            }
            if line.len() > 8 {
                line.push(' ');
            }
            line.push_str(&item);
        }
        if line.len() > 8 {
            text.push_str(&line);
            text.push('\n');
        }
        text.push_str("    ]),\n");
    }
    text.push_str("];\n");
    Ok(text)
}

fn insert_enum(
    found: &mut BTreeMap<String, Enumerators>,
    name: String,
    enumerators: Enumerators,
) -> Result<()> {
    match found.get(&name) {
        Some(first) if *first != enumerators => {
            bail!("{name} is declared twice with different enumerators")
        }
        Some(_) => {}
        None => {
            found.insert(name, enumerators);
        }
    }
    Ok(())
}

/// Each enum of `wanted` that a reference `enums.md` markdown file tables, by qualified name.
pub fn scan_docs(markdown: &str, wanted: &[&str]) -> Result<Vec<(String, Enumerators)>> {
    let mut found = Vec::new();
    let mut current: Option<(String, Enumerators)> = None;
    for line in markdown.lines() {
        let trimmed = line.trim();
        if let Some(heading) = trimmed.strip_prefix("### ") {
            if let Some((name, enumerators)) = current.take()
                && !enumerators.is_empty()
            {
                found.push((name, enumerators));
            }
            if let Some(qualified) = parse_doc_heading(heading)
                && wanted.contains(&qualified.as_str())
            {
                current = Some((qualified, Vec::new()));
            }
            continue;
        }
        let Some((name, enumerators)) = current.as_mut() else {
            continue;
        };
        if !trimmed.starts_with('|') {
            continue;
        }
        let mut cells = trimmed.trim_matches('|').split('|').map(str::trim);
        let Some(first) = cells.next() else {
            continue;
        };
        let Some(second) = cells.next() else {
            continue;
        };
        let Some(enumerator) = first
            .strip_prefix('`')
            .and_then(|rest| rest.strip_suffix('`'))
            .map(str::trim)
        else {
            continue;
        };
        if !is_name(enumerator) {
            continue;
        }
        let value = number(second).with_context(|| format!("reading {name}"))?;
        enumerators.push((value, enumerator.to_owned()));
    }
    if let Some((name, enumerators)) = current
        && !enumerators.is_empty()
    {
        found.push((name, enumerators));
    }
    Ok(found)
}

fn parse_doc_heading(heading: &str) -> Option<String> {
    let rest = heading.trim().strip_prefix('`')?;
    let (name, tail) = rest.split_once('`')?;
    if name.contains("(unnamed)") {
        return None;
    }
    if name.contains("::") {
        return Some(name.to_owned());
    }
    if let Some(after_paren) = tail.trim_start().strip_prefix('(') {
        let scope = after_paren
            .split([',', ')'])
            .next()
            .map(str::trim)
            .filter(|scope| !scope.is_empty() && is_name(scope));
        if let Some(scope) = scope {
            return Some(format!("{scope}::{name}"));
        }
    }
    Some(name.to_owned())
}

/// Each enum of `wanted` that `header` declares, by qualified name.
pub fn scan(header: &str, wanted: &[&str]) -> Result<Vec<(String, Enumerators)>> {
    let tokens = tokens(header);
    let mut found = Vec::new();
    let mut scopes: Vec<Option<&str>> = Vec::new();
    let mut pending: Option<&str> = None;
    let mut at = 0;
    while let Some(&token) = tokens.get(at) {
        at += 1;
        match token {
            "namespace" | "class" | "struct" | "union" => {
                pending = tokens.get(at).copied().filter(|name| is_name(name));
            }
            "enum" => {
                let mut name_at = at;
                if tokens.get(name_at) == Some(&"class") {
                    name_at += 1;
                }
                let Some(&name) = tokens.get(name_at).filter(|name| is_name(name)) else {
                    continue;
                };
                let open = tokens[name_at..]
                    .iter()
                    .position(|token| matches!(*token, "{" | ";"))
                    .map(|offset| name_at + offset);
                let Some(open) = open.filter(|open| tokens[*open] == "{") else {
                    continue;
                };
                let qualified = scopes
                    .iter()
                    .flatten()
                    .copied()
                    .chain([name])
                    .collect::<Vec<_>>()
                    .join("::");
                let close = tokens[open..]
                    .iter()
                    .position(|token| *token == "}")
                    .map_or(tokens.len(), |offset| open + offset);
                if wanted.contains(&qualified.as_str()) {
                    let enumerators = enumerators(&tokens[open + 1..close])
                        .with_context(|| format!("reading {qualified}"))?;
                    found.push((qualified, enumerators));
                }
                at = close + 1;
                pending = None;
            }
            ";" => pending = None,
            "{" => scopes.push(pending.take()),
            "}" => {
                scopes.pop();
                pending = None;
            }
            _ => {}
        }
    }
    Ok(found)
}

/// The `NAME = value` entries between an enum's braces.
fn enumerators(body: &[&str]) -> Result<Enumerators> {
    let mut enumerators = Vec::new();
    for entry in body.split(|token| *token == ",") {
        match entry {
            [] => {}
            [name, "=", value @ ..] => {
                let value: String = value.concat();
                enumerators.push((number(&value)?, (*name).to_owned()));
            }
            _ => bail!("an enumerator without its value: `{}`", entry.join(" ")),
        }
    }
    Ok(enumerators)
}

/// A decimal or hexadecimal literal, signed, with an optional `u`, `l` or `ll` suffix.
fn number(text: &str) -> Result<i64> {
    let trimmed = text.trim_end_matches(['u', 'U', 'l', 'L']);
    let (negative, digits) = match trimmed.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, trimmed),
    };
    let magnitude = match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => i64::from_str_radix(hex, 16),
        None => digits.parse(),
    }
    .with_context(|| format!("`{text}` is not a number"))?;
    Ok(if negative { -magnitude } else { magnitude })
}

fn is_name(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
}

/// The header's tokens: names and numbers, and each other character alone; comments, string
/// and character literals and preprocessor lines left out.
fn tokens(header: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    for line in header.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let line = line.split_once("//").map_or(line, |(code, _)| code);
        let mut rest = line;
        while let Some(first) = rest.chars().next() {
            let length = if first.is_ascii_alphanumeric() || first == '_' {
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len())
            } else if first == '"' || first == '\'' {
                rest[1..].find(first).map_or(rest.len(), |end| end + 2)
            } else {
                first.len_utf8()
            };
            let (token, tail) = rest.split_at(length);
            if !token.trim().is_empty() && !token.starts_with(['"', '\'']) {
                tokens.push(token);
            }
            rest = tail;
        }
    }
    tokens
}

const HEADER: &str = "\
//! Generated by `cargo xtask enums --source <ddon-data-s2>` from the C++ headers of
//! `recompilation/src` and the reference enum tables of `docs/reference`: each enum's
//! enumerators, by the enum's qualified name. Do not edit by hand; `cargo xtask enums --check`
//! proves it current.

/// `(enum, [(value, enumerator)])`, the enumerators in their declaration's order.
";
