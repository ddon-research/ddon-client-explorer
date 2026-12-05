//! The command palette: the window's commands and the tree's paths, matched by a part of
//! their name and ranked with the names that begin with it first.

/// A command the palette runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Command {
    /// Pick a client folder.
    OpenFolder,
    /// Pick one archive.
    OpenArchive,
    /// List the client's archives again, for those a patch added.
    Rescan,
    /// Clear the tree's filters.
    ClearFilters,
    /// Show the text tab.
    ShowText,
    /// Show the fields tab.
    ShowFields,
    /// Show the hex tab.
    ShowHex,
    /// Show the dependencies tab.
    ShowDependencies,
}

impl Command {
    /// Every command, in the palette's order.
    pub const ALL: [Self; 8] = [
        Self::OpenFolder,
        Self::OpenArchive,
        Self::Rescan,
        Self::ClearFilters,
        Self::ShowText,
        Self::ShowFields,
        Self::ShowHex,
        Self::ShowDependencies,
    ];

    /// The command's name in the palette.
    pub const fn name(self) -> &'static str {
        match self {
            Self::OpenFolder => "Open client folder",
            Self::OpenArchive => "Open archive",
            Self::Rescan => "Rescan the client folder",
            Self::ClearFilters => "Clear filters",
            Self::ShowText => "Show text",
            Self::ShowFields => "Show fields",
            Self::ShowHex => "Show hex",
            Self::ShowDependencies => "Show dependencies",
        }
    }
}

/// What the palette lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Commands and paths (Ctrl+Shift+P).
    Everything,
    /// Paths alone (Ctrl+P).
    Paths,
}

/// One match of the palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Match {
    /// A command.
    Command(Command),
    /// A record of the tree, by its place in its entries.
    Path(usize),
}

/// The items whose name holds `query` in any case, those beginning with it first, then the
/// shorter names, then by name; at most `limit` of them. `names` are the paths, by their
/// place in the tree.
pub fn matches<'a>(
    query: &str,
    scope: Scope,
    names: impl Iterator<Item = (usize, &'a str)>,
    limit: usize,
) -> Vec<Match> {
    let query = query.to_lowercase();
    let mut ranked: Vec<(bool, usize, String, Match)> = Vec::new();
    let mut rank = |name: &str, found: Match| {
        let lower = name.to_lowercase();
        if lower.contains(&query) {
            ranked.push((!lower.starts_with(&query), lower.len(), lower, found));
        }
    };
    if scope == Scope::Everything {
        for command in Command::ALL {
            rank(command.name(), Match::Command(command));
        }
    }
    for (at, name) in names {
        rank(name, Match::Path(at));
    }
    ranked.sort_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
    ranked
        .into_iter()
        .take(limit)
        .map(|(_, _, _, found)| found)
        .collect()
}
