//! ast-grep's findings against the rules' allowlists. A rule may list files it still finds in
//! `.ast-grep/allow/<rule>.txt` (the reason in its `#` lines, one path per other line): those
//! findings are the rule's backlog, counted on each run. Any other finding fails, and so does a
//! listed file the rule no longer finds, so a list only shrinks.

use anyhow::{Context as _, Result};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The directory of the rules' allowlists, under the workspace root.
pub const ALLOW_DIR: &str = ".ast-grep/allow";

/// One finding of `ast-grep scan --json=stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The rule's id.
    pub rule: String,
    /// The file's path under the workspace root, with `/` separators.
    pub file: String,
    /// The first line of the match, counted from 1.
    pub line: u64,
    /// The rule's message.
    pub message: String,
}

/// A rule's allowlist: the files whose findings are its backlog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowlist {
    /// The rule's id.
    pub rule: String,
    /// The files, with `/` separators.
    pub files: BTreeSet<String>,
}

/// A rule and a file of its allowlist.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Listed {
    /// The rule's id.
    pub rule: String,
    /// The file, with `/` separators.
    pub file: String,
}

/// The findings judged against the allowlists.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// Findings in no allowlist: each fails the run.
    pub refused: Vec<Finding>,
    /// Listed files their rule no longer finds: each fails the run until it leaves the list.
    pub stale: Vec<Listed>,
    /// Per rule, the listed files it still finds.
    pub backlog: BTreeMap<String, usize>,
}

impl Verdict {
    /// Whether the run passes.
    pub fn passes(&self) -> bool {
        self.refused.is_empty() && self.stale.is_empty()
    }
}

/// The findings of `ast-grep scan --json=stream`'s output, one JSON object per line.
pub fn parse(stream: &str) -> Result<Vec<Finding>> {
    stream
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let value: Value = serde_json::from_str(line).context("an ast-grep JSON line")?;
            let text = |key: &str| {
                value[key]
                    .as_str()
                    .map(str::to_owned)
                    .with_context(|| format!("an ast-grep finding without `{key}`: {line}"))
            };
            let line_index = value["range"]["start"]["line"]
                .as_u64()
                .with_context(|| format!("an ast-grep finding without a line: {line}"))?;
            Ok(Finding {
                rule: text("ruleId")?,
                file: text("file")?.replace('\\', "/"),
                line: line_index + 1,
                message: text("message")?,
            })
        })
        .collect()
}

/// An allowlist from its file's text: `#` lines give the reason, every other non-empty line a
/// path.
pub fn allowlist(rule: &str, text: &str) -> Allowlist {
    let files = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.replace('\\', "/"))
        .collect();
    Allowlist {
        rule: rule.to_owned(),
        files,
    }
}

/// Every allowlist under `root`'s [`ALLOW_DIR`], one per `<rule>.txt`.
pub fn allowlists(root: &Path) -> Result<Vec<Allowlist>> {
    let dir = root.join(ALLOW_DIR);
    let mut lists = Vec::new();
    if !dir.is_dir() {
        return Ok(lists);
    }
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry.context("listing the allowlists")?.path();
        let Some(rule) = path
            .extension()
            .is_some_and(|extension| extension == "txt")
            .then(|| path.file_stem().and_then(|stem| stem.to_str()))
            .flatten()
        else {
            continue;
        };
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        lists.push(allowlist(rule, &text));
    }
    lists.sort_by(|a, b| a.rule.cmp(&b.rule));
    Ok(lists)
}

/// The findings judged against the allowlists.
pub fn judge(findings: &[Finding], allowlists: &[Allowlist]) -> Verdict {
    let listed = |finding: &Finding| {
        allowlists
            .iter()
            .any(|list| list.rule == finding.rule && list.files.contains(&finding.file))
    };
    let found: BTreeSet<Listed> = findings
        .iter()
        .map(|finding| Listed {
            rule: finding.rule.clone(),
            file: finding.file.clone(),
        })
        .collect();
    let mut verdict = Verdict {
        refused: findings
            .iter()
            .filter(|finding| !listed(finding))
            .cloned()
            .collect(),
        ..Verdict::default()
    };
    for list in allowlists {
        for file in &list.files {
            let entry = Listed {
                rule: list.rule.clone(),
                file: file.clone(),
            };
            if found.contains(&entry) {
                *verdict.backlog.entry(list.rule.clone()).or_default() += 1;
            } else {
                verdict.stale.push(entry);
            }
        }
    }
    verdict
}

/// The verdict as the lines `cargo xtask lint` prints: each refusal with its fix, each stale
/// entry, and each rule's backlog count.
pub fn report(verdict: &Verdict) -> Vec<String> {
    let refused = verdict.refused.iter().map(|finding| {
        format!(
            "{}:{}: {}: {}",
            finding.file, finding.line, finding.rule, finding.message
        )
    });
    let stale = verdict.stale.iter().map(|entry| {
        format!(
            "{ALLOW_DIR}/{}.txt: {} is clean now; remove it from the list",
            entry.rule, entry.file
        )
    });
    let backlog = verdict.backlog.iter().map(|(rule, files)| {
        format!("{rule}: {files} file(s) on its allowlist ({ALLOW_DIR}/{rule}.txt)")
    });
    refused.chain(stale).chain(backlog).collect()
}
