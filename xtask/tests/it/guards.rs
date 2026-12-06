//! ast-grep's findings judged against the rules' allowlists.

use rstest::rstest;
use std::collections::BTreeMap;
use xtask::guards::{self, Allowlist, Finding, Listed};

/// One `ast-grep scan --json=stream` line, its path spelled as on Windows.
fn line(rule: &str, file: &str, line: u64) -> String {
    serde_json::json!({
        "text": "// x",
        "range": { "start": { "line": line, "column": 0 }, "end": { "line": line, "column": 4 } },
        "file": file.replace('/', "\\"),
        "ruleId": rule,
        "severity": "error",
        "message": "the fix",
    })
    .to_string()
}

fn finding(rule: &str, file: &str, line: u64) -> Finding {
    Finding {
        rule: rule.to_owned(),
        file: file.to_owned(),
        line,
        message: "the fix".to_owned(),
    }
}

#[rstest]
#[case::empty("", vec![])]
#[case::blank_lines("\n\n", vec![])]
#[case::one(&line("r", "crates/a/src/x.rs", 0), vec![finding("r", "crates/a/src/x.rs", 1)])]
#[case::many(
    &format!("{}\n{}\n", line("r", "a.rs", 4), line("s", "b/c.rs", 9)),
    vec![finding("r", "a.rs", 5), finding("s", "b/c.rs", 10)]
)]
fn findings_are_read_one_per_line(#[case] stream: &str, #[case] expected: Vec<Finding>) {
    assert_eq!(guards::parse(stream).expect("the stream reads"), expected);
}

#[rstest]
#[case::not_json("not json")]
#[case::no_rule(r#"{"file":"a.rs","range":{"start":{"line":0}},"message":"m"}"#)]
#[case::no_line(r#"{"file":"a.rs","ruleId":"r","message":"m"}"#)]
fn a_malformed_line_is_refused(#[case] stream: &str) {
    assert!(guards::parse(stream).is_err());
}

#[test]
fn an_allowlist_reads_paths_and_skips_its_reason() {
    let list = guards::allowlist(
        "r",
        "# The reason, until each file is rewritten.\n\ncrates/a/src/x.rs\n  crates\\b\\src\\y.rs  \n",
    );
    assert_eq!(list.rule, "r");
    assert_eq!(
        list.files.into_iter().collect::<Vec<_>>(),
        ["crates/a/src/x.rs", "crates/b/src/y.rs"]
    );
}

fn listed(rule: &str, files: &[&str]) -> Allowlist {
    Allowlist {
        rule: rule.to_owned(),
        files: files.iter().map(|file| (*file).to_owned()).collect(),
    }
}

/// `(refused files, stale files, backlog per rule)` as the verdict gives them.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    refused: Vec<String>,
    stale: Vec<String>,
    backlog: BTreeMap<String, usize>,
    passes: bool,
}

fn outcome(findings: &[Finding], lists: &[Allowlist]) -> Outcome {
    let verdict = guards::judge(findings, lists);
    Outcome {
        refused: verdict.refused.iter().map(|f| f.file.clone()).collect(),
        stale: verdict
            .stale
            .iter()
            .map(|Listed { file, .. }| file.clone())
            .collect(),
        backlog: verdict.backlog.clone(),
        passes: verdict.passes(),
    }
}

#[rstest]
#[case::nothing_found_nothing_listed(vec![], vec![], vec![], vec![], &[], true)]
#[case::a_finding_not_listed(vec![finding("r", "a.rs", 1)], vec![], vec!["a.rs"], vec![], &[], false)]
#[case::a_listed_finding_is_backlog(
    vec![finding("r", "a.rs", 1)], vec![listed("r", &["a.rs"])], vec![], vec![], &[("r", 1)], true
)]
#[case::two_findings_in_one_listed_file_count_once(
    vec![finding("r", "a.rs", 1), finding("r", "a.rs", 7)],
    vec![listed("r", &["a.rs"])], vec![], vec![], &[("r", 1)], true
)]
#[case::a_listed_file_now_clean_is_stale(
    vec![], vec![listed("r", &["a.rs"])], vec![], vec!["a.rs"], &[], false
)]
#[case::another_rules_list_does_not_cover(
    vec![finding("r", "a.rs", 1)], vec![listed("s", &["a.rs"])], vec!["a.rs"], vec!["a.rs"], &[], false
)]
fn findings_pass_only_through_their_rules_list(
    #[case] findings: Vec<Finding>,
    #[case] lists: Vec<Allowlist>,
    #[case] refused: Vec<&str>,
    #[case] stale: Vec<&str>,
    #[case] backlog: &[(&str, usize)],
    #[case] passes: bool,
) {
    let expected = Outcome {
        refused: refused.into_iter().map(str::to_owned).collect(),
        stale: stale.into_iter().map(str::to_owned).collect(),
        backlog: backlog
            .iter()
            .map(|(rule, count)| ((*rule).to_owned(), *count))
            .collect(),
        passes,
    };
    assert_eq!(outcome(&findings, &lists), expected);
}

#[test]
fn the_report_names_each_refusal_stale_entry_and_backlog() {
    let verdict = guards::judge(
        &[finding("r", "a.rs", 3), finding("s", "b.rs", 1)],
        &[listed("s", &["b.rs"]), listed("t", &["c.rs"])],
    );
    assert_eq!(
        guards::report(&verdict),
        [
            "a.rs:3: r: the fix",
            ".ast-grep/allow/t.txt: c.rs is clean now; remove it from the list",
            "s: 1 file(s) on its allowlist (.ast-grep/allow/s.txt)",
        ]
    );
}

#[test]
fn allowlists_are_read_from_the_folder_by_rule() {
    let root = tempfile::tempdir().expect("a scratch folder");
    assert_eq!(
        guards::allowlists(root.path()).expect("no folder, no lists"),
        []
    );
    let dir = root.path().join(guards::ALLOW_DIR);
    std::fs::create_dir_all(&dir).expect("the folder");
    std::fs::write(dir.join("b-rule.txt"), "# why\nx.rs\n").expect("a list");
    std::fs::write(dir.join("a-rule.txt"), "y.rs\n").expect("a list");
    std::fs::write(dir.join("README.md"), "not a list\n").expect("a note");
    let lists = guards::allowlists(root.path()).expect("the lists read");
    assert_eq!(
        lists,
        [listed("a-rule", &["y.rs"]), listed("b-rule", &["x.rs"])]
    );
}
