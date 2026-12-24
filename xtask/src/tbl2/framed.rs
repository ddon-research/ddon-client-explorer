//! The framed classes' table: each resource class whose own `load(MtStream&)` reads a magic, a
//! version and then its members through an `MtDataReader`, or only values it does not compare
//! (`interpret::framed`), written as `ddon-client`'s typed framed classes, and the framed
//! classes it cannot read with the reason.

use super::emit::{self, Module, hex_u32};
use super::interpret::{Compared, Frame, Framed, Interpreter, Kind};
use super::source::Source;
use std::fmt::Write as _;

/// Where the framed table goes, under the workspace root.
pub(crate) const TABLE: &str = "crates/ddon-schema/src/framed/classes.rs";

/// The framed and `rTable` classes a module of their own reads, which the generator leaves to
/// it, with the module: a class read twice fails the catalog's listed-once check.
pub(crate) const READ_ELSEWHERE: &[(&str, &str)] = &[
    ("rAreaInfo", "area_info"),
    ("rCharacterEdit", "character_edit"),
    ("rGUIFont", "gui_font"),
    ("rGUIMessage", "gui_message"),
    ("rItemList", "item_list"),
    ("rLayout", "stage_layout"),
    ("rNpcEditData", "npc_edit"),
    ("rOmParam", "om_param"),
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

/// Every resource class with a `load(MtStream&)` that compares a magic and a version (or reads
/// only values it compares none of) and a `getExt()`, that is no `rTbl2`, by class name; a class [`READ_ELSEWHERE`] lists is refused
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

/// One class: its members' record, then its version enum over it; a class whose load compares
/// nothing, one struct of its reads.
fn class(module: &mut Module, row: &FramedRow, framed: &Framed, name: &str) {
    let Some(compared) = &framed.compared else {
        let fields = module.fields(&framed.fields);
        let text = &mut module.text;
        let _ = writeln!(text, "// {}", row.sources.join(", "));
        let _ = writeln!(
            text,
            "/// `{}` (`.{}`): the values `load` reads, none of them compared.",
            row.class, row.extension
        );
        let _ = writeln!(
            text,
            "#[resource(class = {:?}, ext = {:?}, ps4 = Ps4Route::Same)]",
            row.class, row.extension
        );
        text.push_str("#[derive(FieldTable)]\n");
        let _ = writeln!(text, "#[field_table(record = {:?})]", row.class);
        text.push_str("#[model]\n#[derive(Clone, Debug, PartialEq)]\n");
        let _ = writeln!(text, "pub struct {name} {{");
        text.push_str(&fields);
        text.push_str("}\n\n");
        return;
    };
    let version = compared.version;
    let width = version_width(compared);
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
        "#[resource(class = {:?}, ext = {:?}, magic = {}, ps4 = Ps4Route::Same)]",
        row.class,
        row.extension,
        hex_u32(compared.magic)
    );
    text.push_str("#[model]\n#[derive(Clone, Debug, PartialEq, FieldTable)]\n");
    let _ = writeln!(text, "#[field_table(record = {:?})]", row.class);
    let _ = writeln!(text, "pub enum {name} {{");
    if super::season1::same_layout(&row.class) {
        text.push_str(
            "    /// The version `load` compares, the one the season 1 and season 2 builds load.\n",
        );
        text.push_str("    #[builds(from = 01010004, to = 02030010)]\n");
    } else {
        text.push_str("    /// The version `load` compares, the one the season 2 build loads.\n");
    }
    let _ = writeln!(text, "    #[brw(magic = {version}{width})]");
    let _ = writeln!(text, "    V{version}(Box<{record}>),");
    if let Some(s1_ver) = super::season1::version_only(&row.class) {
        text.push_str("    /// The version `load` compares, the one the season 1 build loads.\n");
        text.push_str("    #[field(skip)]\n");
        text.push_str("    #[builds(from = 01010004, to = 01020003)]\n");
        let _ = writeln!(text, "    #[brw(magic = {s1_ver}{width})]");
        let _ = writeln!(text, "    V{s1_ver}(Box<{record}>),");
    }
    if let Some(extra) = super::season1::extra_variant(&row.class) {
        text.push_str("    /// The version `load` compares, the one the season 1 build loads.\n");
        text.push_str("    #[field(skip)]\n");
        text.push_str("    #[builds(from = 01010004, to = 01020003)]\n");
        let _ = writeln!(text, "    #[brw(magic = {}{width})]", extra.version);
        let _ = writeln!(text, "    V{}(Box<{}>),", extra.version, extra.record);
    }
    text.push_str("    /// A version with no layout here, kept as bytes.\n");
    let _ = writeln!(
        text,
        "    Unknown {{ version: {width}, bytes: Rest }},\n}}\n"
    );
}

/// The Rust type of the version a load compares: `u16` or `u32`.
const fn version_width(compared: &Compared) -> &'static str {
    match compared.version_kind {
        Kind::U16 => "u16",
        _ => "u32",
    }
}

const HEADER: &str = "\
//! Generated by `cargo xtask tbl2 --source <ddon-data-s2>` from its C++ sources
//! (`recompilation/src`): each resource class whose own `load(MtStream&)` compares a magic and a
//! version and then reads its members, or reads only values it compares none of, with the reads
//! (typed by the read call or by the member's declaration). Do not edit by hand;
//! `cargo xtask tbl2 --check` proves it current.

use crate::core::{FieldTable, Ps4Route, Rest, model, resource};
use crate::tbl2::Unread;
use crate::tbl2::types as t;
use binrw::binrw;

";
