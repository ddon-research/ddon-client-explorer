//! Line coverage: one instrumented run of every crate's tests and doc tests (cargo-llvm-cov),
//! without the client folder, so the client conformance suites report `unavailable`, and on a
//! machine with no GPU without the drawing tests, which it names `unavailable`; then 80% of
//! lines for the workspace and for each crate under `crates/`. xtask itself is not floored:
//! it starts processes, and its pure parts carry their own tests.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use xtask::check::{Gpu, test_run};

/// The share of lines each crate and the workspace must cover, in percent.
const FLOOR: f64 = 80.0;

/// Where the summary goes, under the workspace root.
const SUMMARY: &str = "target/coverage/summary.json";

/// Covered and counted lines.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Lines {
    covered: u64,
    count: u64,
}

impl Lines {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a line count stays far below the 2^52 an f64 holds exactly"
    )]
    fn percent(self) -> f64 {
        if self.count == 0 {
            return 100.0;
        }
        self.covered as f64 * 100.0 / self.count as f64
    }

    fn add(&mut self, other: Self) {
        self.covered += other.covered;
        self.count += other.count;
    }
}

pub(crate) fn run(root: &Path, gpu: Gpu, packages: &[String]) -> Result<()> {
    std::fs::create_dir_all(root.join("target/coverage")).context("creating target/coverage")?;
    let run = test_run(gpu);
    if let Some(line) = &run.line {
        eprintln!("xtask: {line}");
    }
    let mut args: Vec<String> = vec!["llvm-cov".to_owned()];
    if packages.is_empty() {
        args.extend([
            "--workspace".to_owned(),
            "--exclude".to_owned(),
            "xtask".to_owned(),
            "--doctests".to_owned(),
        ]);
    } else {
        for pkg in packages {
            args.push("-p".to_owned());
            args.push(pkg.clone());
        }
    }
    args.extend([
        "--locked".to_owned(),
        "--json".to_owned(),
        "--summary-only".to_owned(),
        "--output-path".to_owned(),
        SUMMARY.to_owned(),
        "--".to_owned(),
        "--quiet".to_owned(),
    ]);
    if !run.args.is_empty() {
        args.extend(run.args);
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    crate::tool(root, "cargo", &arg_refs, crate::ClientEnv::Remove)?;
    let text = std::fs::read_to_string(root.join(SUMMARY)).context("reading the summary")?;
    let summary: Value = serde_json::from_str(&text).context("parsing the summary")?;
    let mut crates = per_crate(&summary)?;
    if !packages.is_empty() {
        crates.retain(|name, _| name == "workspace" || packages.iter().any(|p| p == name));
    }
    let below = below_floor(&crates);
    for (name, lines) in &crates {
        eprintln!(
            "coverage: {name} {:.1}% ({} of {} lines)",
            lines.percent(),
            lines.covered,
            lines.count
        );
    }
    if !below.is_empty() {
        if packages.is_empty() {
            bail!("under {FLOOR}% of lines: {}", below.join(", "));
        }
        eprintln!(
            "coverage: scoped delta run ({FLOOR}% floor checked by full `cargo xtask check`; below in isolation: {})",
            below.join(", ")
        );
    }
    Ok(())
}

/// Each crate's lines, keyed by its directory under `crates/`, and the workspace's under
/// `workspace`, from cargo-llvm-cov's JSON summary.
fn per_crate(summary: &Value) -> Result<BTreeMap<String, Lines>> {
    let files = summary
        .pointer("/data/0/files")
        .and_then(Value::as_array)
        .context("the summary has no data[0].files")?;
    let mut crates = BTreeMap::new();
    let mut total = Lines::default();
    for file in files {
        let name = file
            .get("filename")
            .and_then(Value::as_str)
            .context("a file without a filename")?;
        let lines = Lines {
            covered: count(file, "/summary/lines/covered")?,
            count: count(file, "/summary/lines/count")?,
        };
        total.add(lines);
        let slashed = name.replace('\\', "/");
        if let Some((_, rest)) = slashed.split_once("/crates/")
            && let Some((krate, _)) = rest.split_once('/')
        {
            crates
                .entry(krate.to_owned())
                .or_insert_with(Lines::default)
                .add(lines);
        }
    }
    crates.insert("workspace".to_owned(), total);
    Ok(crates)
}

fn count(file: &Value, pointer: &str) -> Result<u64> {
    file.pointer(pointer)
        .and_then(Value::as_u64)
        .with_context(|| format!("a file without {pointer}"))
}

/// The names under [`FLOOR`], with their share.
fn below_floor(crates: &BTreeMap<String, Lines>) -> Vec<String> {
    crates
        .iter()
        .filter(|(_, lines)| lines.percent() < FLOOR)
        .map(|(name, lines)| format!("{name} {:.1}%", lines.percent()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Lines, below_floor, per_crate};
    use rstest::rstest;
    use serde_json::json;

    fn file(name: &str, covered: u64, count: u64) -> serde_json::Value {
        json!({ "filename": name, "summary": { "lines": { "covered": covered, "count": count } } })
    }

    fn summary(files: &[serde_json::Value]) -> serde_json::Value {
        json!({ "data": [{ "files": files }] })
    }

    #[rstest]
    #[case::no_files(&[], &[("workspace", 0, 0)], &[])]
    #[case::one_crate_above(
        &[("C:\\w\\crates\\a\\src\\lib.rs", 9, 10)],
        &[("a", 9, 10), ("workspace", 9, 10)],
        &[]
    )]
    #[case::at_the_floor(&[("/w/crates/a/src/lib.rs", 8, 10)], &[("a", 8, 10), ("workspace", 8, 10)], &[])]
    #[case::one_crate_below(
        &[("/w/crates/a/src/lib.rs", 10, 10), ("/w/crates/b/src/lib.rs", 7, 10)],
        &[("a", 10, 10), ("b", 7, 10), ("workspace", 17, 20)],
        &["b 70.0%"]
    )]
    #[case::files_of_one_crate_add(
        &[("/w/crates/a/src/lib.rs", 1, 2), ("/w/crates/a/src/main.rs", 1, 8)],
        &[("a", 2, 10), ("workspace", 2, 10)],
        &["a 20.0%", "workspace 20.0%"]
    )]
    fn each_crate_and_the_workspace_meet_the_floor(
        #[case] files: &[(&str, u64, u64)],
        #[case] expected: &[(&str, u64, u64)],
        #[case] below: &[&str],
    ) {
        let files: Vec<_> = files.iter().map(|&(n, c, t)| file(n, c, t)).collect();
        let crates = per_crate(&summary(&files)).expect("a well-formed summary");
        let got: Vec<_> = crates
            .iter()
            .map(|(name, lines)| (name.as_str(), lines.covered, lines.count))
            .collect();
        assert_eq!(got, expected);
        assert_eq!(below_floor(&crates), below);
    }

    #[rstest]
    #[case::no_data(json!({}))]
    #[case::no_filename(summary(&[json!({ "summary": { "lines": { "covered": 1, "count": 1 } } })]))]
    #[case::no_lines(summary(&[json!({ "filename": "/w/crates/a/src/lib.rs" })]))]
    fn a_malformed_summary_is_refused(#[case] summary: serde_json::Value) {
        assert!(per_crate(&summary).is_err());
    }

    #[test]
    fn nothing_counted_is_fully_covered() {
        assert!((Lines::default().percent() - 100.0).abs() < f64::EPSILON);
    }
}
