//! The framed classes' table: each resource class whose own `load(MtStream&)` reads a magic, a
//! version and then its members through an `MtDataReader` (`interpret::framed`), written as
//! `ddon-client`'s typed framed classes, and the framed classes it cannot read with the reason.

use super::emit::{self, Module};
use super::interpret::{Frame, Framed, Interpreter};
use super::source::Source;
use std::fmt::Write as _;

/// Where the framed table goes, under the workspace root.
pub(crate) const TABLE: &str = "crates/ddon-client/src/framed/classes.rs";

/// The framed classes a module of their own reads, which the generator leaves to it, with the
/// module: a class read twice fails the catalog's listed-once check.
pub(crate) const READ_ELSEWHERE: &[(&str, &str)] = &[
    ("rCharacterEdit", "character_edit"),
    ("rGUIFont", "gui_font"),
    ("rGUIMessage", "gui_message"),
    ("rItemList", "item_list"),
    ("rLayout", "stage_layout"),
    ("rNpcEditData", "npc_edit"),
    ("rQuestTextData", "quest_text"),
    ("rStageAdjoinList", "stage_adjoin"),
    ("rStageInfo", "stage_info"),
    ("rStageList", "stage_list"),
];

/// One framed class's row: its reads, or why the generator cannot read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FramedRow {
    pub(crate) class: String,
    pub(crate) extension: String,
    /// The file its `load` is defined in, from `recompilation/src`, and its header.
    pub(crate) sources: Vec<String>,
    pub(crate) outcome: Result<Framed, String>,
}

/// Every resource class with a `load(MtStream&)` that compares a magic and a version and a
/// `getExt()`, that is no `rTbl2`, by class name; a class [`READ_ELSEWHERE`] lists is refused
/// with its module.
pub(crate) fn rows(source: &Source, interpreter: &Interpreter<'_>) -> Vec<FramedRow> {
    source
        .stream_loads()
        .filter(|(class, _)| {
            !source.tables.contains_key(*class) && source.derives(class, "cResource")
        })
        .filter_map(|(class, load)| {
            let extension = source
                .bodies(class, "getExt")
                .first()?
                .lines
                .iter()
                .find_map(|line| line.trim().strip_prefix("return \""))?
                .trim_end_matches("\";")
                .to_owned();
            if extension.is_empty() {
                // `cResource::getExt`: no file class.
                return None;
            }
            let mut sources = vec![load.file.clone()];
            if let Some((_, decl)) = source.class(class) {
                sources.push(decl.header.clone());
            }
            sources.dedup();
            let frame = Frame {
                class: class.to_owned(),
                receivers: vec!["this".to_owned()],
                bare_members: true,
                prefix: String::new(),
                offset: Some(0),
                resource: class.to_owned(),
            };
            let outcome = match interpreter.framed(&frame, &load.lines) {
                Ok(None) => return None,
                Ok(Some(framed)) => Ok(framed),
                Err(refusal) => Err(refusal),
            };
            let outcome = match READ_ELSEWHERE.iter().find(|(name, _)| *name == class) {
                Some((_, module)) => Err(format!("read by `ddon_client::{module}`")),
                None => outcome,
            };
            Some(FramedRow {
                class: class.to_owned(),
                extension,
                sources,
                outcome,
            })
        })
        .collect()
}

/// The table's text.
pub(crate) fn table(rows: &[FramedRow]) -> String {
    let mut module = Module::default();
    let read: Vec<(&FramedRow, &Framed)> = rows
        .iter()
        .filter_map(|row| row.outcome.as_ref().ok().map(|framed| (row, framed)))
        .collect();
    let mut names = Vec::new();
    for (row, framed) in &read {
        let name = emit::class_type(&row.class);
        class(&mut module, row, framed, &name);
        names.push(name);
    }
    let mut out = String::from(HEADER);
    out.push_str(&module.text);
    out.push_str("/// The framed classes the schema does not read, each with the reason.\n");
    out.push_str("pub static UNREAD: &[Unread] = &[\n");
    for row in rows {
        if let Err(reason) = &row.outcome {
            let _ = writeln!(
                out,
                "    Unread {{ class: {:?}, extension: {:?}, reason: {:?} }},",
                row.class, row.extension, reason
            );
        }
    }
    out.push_str("];\n\n");
    out.push_str(
        "/// The framed classes' registry lines, after the caller's: `resources!` over all.\n",
    );
    out.push_str("macro_rules! with_framed {\n    ($($resources:tt)*) => {\n");
    out.push_str("        resources! {\n            $($resources)*\n");
    for name in &names {
        let _ = writeln!(out, "            {name}(crate::framed::{name});");
    }
    out.push_str("        }\n    };\n}\n\npub(crate) use with_framed;\n");
    out
}

/// One class: its members' record, then its version enum over it.
fn class(module: &mut Module, row: &FramedRow, framed: &Framed, name: &str) {
    let version = framed.version;
    let record = module.record(&format!("{name}V{version}"), &row.class, &framed.fields);
    let text = &mut module.text;
    let _ = writeln!(text, "// {}", row.sources.join(", "));
    let _ = writeln!(
        text,
        "/// `{}` (`.{}`): its magic, its version, then the members `load` reads.",
        row.class, row.extension
    );
    let _ = writeln!(
        text,
        "#[resource(class = {:?}, ext = {:?}, magic = {}, ps4 = Ps4Route::Same, season2 = V{version})]",
        row.class,
        row.extension,
        hex_u32(framed.magic)
    );
    text.push_str("#[model]\n#[derive(Clone, Debug, PartialEq, FieldTable)]\n");
    let _ = writeln!(text, "#[field_table(record = {:?})]", row.class);
    let _ = writeln!(text, "pub enum {name} {{");
    text.push_str("    /// The version `load` compares, the one the season 2 build loads.\n");
    let _ = writeln!(text, "    #[brw(magic = {version}u32)]");
    let _ = writeln!(text, "    V{version}(Box<{record}>),");
    text.push_str("    /// A version with no layout here, kept as bytes.\n");
    text.push_str("    Unknown { version: u32, bytes: Rest },\n}\n\n");
}

/// A `u32` as a hex literal in groups of four digits: `0x0049_4d51_u32`.
fn hex_u32(value: u32) -> String {
    let high = value >> 16;
    let low = value & 0xffff;
    format!("0x{high:04x}_{low:04x}_u32")
}

const HEADER: &str = "\
//! Generated by `cargo xtask tbl2 --source <ddon-data-s2>` from its C++ sources
//! (`recompilation/src`): each resource class whose own `load(MtStream&)` compares a magic and a
//! version and then reads its members, with the reads (typed by the read call or by the
//! member's declaration). Do not edit by hand; `cargo xtask tbl2 --check` proves it current.

use crate::core::{FieldTable, Ps4Route, Rest, model, resource};
use crate::tbl2::Unread;
use crate::tbl2::types as t;
use binrw::binrw;

";
