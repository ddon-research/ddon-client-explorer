//! The resource file types of Dragon's Dogma Online.
//!
//! Each class family gets its module (E2 and E3); every type reads and writes both client
//! layouts through a [`Layout`] argument. Today the crate holds only that argument.

use std::fmt;
use std::str::FromStr;

/// The client build a file was written for: the two differ in pointer width and in some
/// classes' fields, so every reader and writer takes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layout {
    /// The Windows client.
    Pc,
    /// The PlayStation 4 client.
    Ps4,
}

impl Layout {
    /// Every layout, in a fixed order.
    pub const ALL: [Self; 2] = [Self::Pc, Self::Ps4];

    /// The layout's name on the command line and in reports.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pc => "pc",
            Self::Ps4 => "ps4",
        }
    }
}

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A layout name that is not one of [`Layout::ALL`]'s.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown layout `{0}`: expected `pc` or `ps4`")]
pub struct UnknownLayout(pub String);

impl FromStr for Layout {
    type Err = UnknownLayout;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|layout| layout.name() == text)
            .ok_or_else(|| UnknownLayout(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, UnknownLayout};
    use rstest::rstest;

    #[rstest]
    #[case::pc("pc", Ok(Layout::Pc))]
    #[case::ps4("ps4", Ok(Layout::Ps4))]
    #[case::empty("", Err(UnknownLayout(String::new())))]
    #[case::other_case("PC", Err(UnknownLayout("PC".to_owned())))]
    #[case::unknown("xbox", Err(UnknownLayout("xbox".to_owned())))]
    fn a_name_parses_to_its_layout(
        #[case] text: &str,
        #[case] expected: Result<Layout, UnknownLayout>,
    ) {
        assert_eq!(text.parse::<Layout>(), expected);
    }

    #[test]
    fn every_layout_parses_back_from_its_name() {
        for layout in Layout::ALL {
            assert_eq!(layout.to_string().parse::<Layout>(), Ok(layout));
        }
    }
}
