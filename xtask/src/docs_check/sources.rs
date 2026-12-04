//! Header member declarations, each with its offset in memory in a trailing comment
//! (`u32 mMsgSerial;  // offset: 0x8`), parsed so a claimed name, offset or type is checked
//! against the line that declares it.

use regex::Regex;
use std::sync::LazyLock;

/// One member declaration of a header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// The declared type, with a bit-field's width as ` : N`: `u32`, `rTexture*`, `u32 : 24`.
    pub kind: String,
    /// The member's name.
    pub name: String,
    /// The member's offset in memory, from the declaration's trailing comment.
    pub offset: usize,
}

/// A header's member declarations.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Header {
    /// Its member declarations, in the header's order.
    pub declarations: Vec<Declaration>,
    /// Its text, for the type declarations (`class T`, `struct T`).
    text: String,
}

static MEMBER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?m)^[ \t]*(?:(?:mutable|static|const|volatile)[ \t]+)*",
        r"(?P<kind>[A-Za-z_][^;/=\n]*?[\w>*&\]])[ \t]*\b(?P<name>[A-Za-z_]\w*)[ \t]*",
        r"(?:\[[^\]\n]*\][ \t]*)*(?::[ \t]*(?P<bits>\d+)[ \t]*)?;[ \t]*//[ \t]*offset:[ \t]*",
        r"0x(?P<offset>[0-9a-fA-F]+)",
    ))
    .ok()
});

impl Header {
    /// Reads a header's text.
    pub fn parse(text: &str) -> Self {
        let declarations = MEMBER.as_ref().map_or_else(Vec::new, |member| {
            member
                .captures_iter(text)
                .filter_map(|found| {
                    let offset = usize::from_str_radix(&found["offset"], 16).ok()?;
                    let kind = found["kind"].trim();
                    let kind = match found.name("bits") {
                        Some(bits) => format!("{kind} : {}", bits.as_str()),
                        None => kind.to_owned(),
                    };
                    Some(Declaration {
                        kind,
                        name: found["name"].to_owned(),
                        offset,
                    })
                })
                .collect()
        });
        Self {
            declarations,
            text: text.to_owned(),
        }
    }

    /// The declaration of `name` at `offset`, if the header has one.
    pub fn member(&self, name: &str, offset: usize) -> Option<&Declaration> {
        self.declarations
            .iter()
            .find(|declaration| declaration.name == name && declaration.offset == offset)
    }

    /// Whether the header declares the type `name`'s last component as a class or struct.
    pub fn declares_type(&self, name: &str) -> bool {
        let last = name.rsplit("::").next().unwrap_or(name);
        ["class", "struct"].iter().any(|key| {
            self.text.lines().any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some(key)
                    && words
                        .next()
                        .is_some_and(|word| word.trim_end_matches([':', '{', ';']) == last)
                    && !line.trim_end().ends_with(';')
            })
        })
    }
}
