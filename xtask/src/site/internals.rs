//! The pages speak in the reader's terms: a page or a diagram's source names no work item
//! (`B1234`), plan or package id (`EDIT-MATERIAL-2`), path of a planning folder, or date. Each
//! hit names its line and the fix.

/// The fix every finding names.
pub const FIX: &str = "say it in the reader's terms: what the tool does now";

/// Standard names the package-id shape also matches.
const ALLOWED: [&str; 8] = [
    "UTF-8",
    "UTF-16",
    "SHA-1",
    "SHA-256",
    "CRC-32",
    "ISO-8601",
    "ISO-8859-1",
    "BC1-7",
];

/// Whether `word` (letters, digits and hyphens) is a package id: an upper-case word of three
/// or more, hyphenated words, and a number last (`EDIT-MATERIAL-2`).
fn is_package_id(word: &str) -> bool {
    let parts: Vec<&str> = word.split('-').collect();
    let Some((last, head)) = parts.split_last() else {
        return false;
    };
    !head.is_empty()
        && !last.is_empty()
        && last.chars().all(|c| c.is_ascii_digit())
        && head[0].len() >= 3
        && head[0].starts_with(|c: char| c.is_ascii_uppercase())
        && head.iter().all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

/// Whether `word` is a backlog item: `B` and three or four digits.
fn is_backlog_id(word: &str) -> bool {
    word.strip_prefix('B').is_some_and(|digits| {
        (3..=4).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
    })
}

/// Whether `word` is an ISO date, `20YY-MM-DD`.
fn is_date(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() == 10
        && word.starts_with("20")
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(at, byte)| at == 4 || at == 7 || byte.is_ascii_digit())
}

/// Each project-internal mention in `text`, the file at `path`.
#[must_use]
pub fn findings(path: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let mut hit = |what: &str, token: &str| {
            found.push(format!("{path}:{}: {what}, `{token}`: {FIX}", number + 1));
        };
        for marker in ["specs/0", "research/briefs/", "research/scripts/", "plan-"] {
            if let Some(at) = line.find(marker) {
                let token: String = line[at..]
                    .chars()
                    .take_while(|c| !c.is_whitespace() && !matches!(c, ')' | '`'))
                    .collect();
                hit("a planning path or plan", &token);
            }
        }
        for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
            let word = word.trim_matches('-');
            if word.is_empty() || ALLOWED.contains(&word) {
                continue;
            }
            if is_backlog_id(word) {
                hit("a backlog id", word);
            } else if is_date(word) {
                hit("a date", word);
            } else if is_package_id(word) {
                hit("a package id", word);
            }
        }
    }
    found
}
