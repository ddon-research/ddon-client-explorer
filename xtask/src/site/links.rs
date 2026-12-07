//! The links into the client data site: each `https://ddon-research.github.io/ddon-data-s2/`
//! address a page writes names a page the data site's `docs` folder holds (`<path>.md`, or
//! `<path>/index.md` for a folder's address), so a renamed or moved page there is found here.

/// The client data site's address.
pub const DATA_SITE: &str = "https://ddon-research.github.io/ddon-data-s2/";

/// Each link into the data site on `pages` (path and text): the page's path and the address's
/// path under the site, without its anchor.
fn addresses(pages: &[(String, String)]) -> Vec<(&str, String)> {
    let mut found = Vec::new();
    for (path, text) in pages {
        for (at, _) in text.match_indices(DATA_SITE) {
            let rest = &text[at + DATA_SITE.len()..];
            let address: String = rest
                .chars()
                .take_while(|c| !c.is_whitespace() && !matches!(c, ')' | '>' | '"' | '#' | '`'))
                .collect();
            found.push((path.as_str(), address));
        }
    }
    found
}

/// The number of links into the data site on `pages`.
#[must_use]
pub fn count(pages: &[(String, String)]) -> usize {
    addresses(pages).len()
}

/// Each link on `pages` to a data site page that `known` (the data site's `.md` files, by
/// their `/`-separated path under its `docs`) does not hold.
#[must_use]
pub fn findings(pages: &[(String, String)], known: &[String]) -> Vec<String> {
    let mut found = Vec::new();
    for (page, address) in addresses(pages) {
        let trimmed = address.trim_end_matches('/');
        let candidates = if trimmed.is_empty() {
            vec!["index.md".to_owned()]
        } else if let Some(stem) = trimmed.strip_suffix(".html") {
            vec![format!("{stem}.md")]
        } else {
            vec![format!("{trimmed}.md"), format!("{trimmed}/index.md")]
        };
        if !candidates.iter().any(|candidate| known.contains(candidate)) {
            found.push(format!(
                "{page}: links {DATA_SITE}{address}, which names no page of the client data site \
                 ({})",
                candidates.join(" or ")
            ));
        }
    }
    found
}
