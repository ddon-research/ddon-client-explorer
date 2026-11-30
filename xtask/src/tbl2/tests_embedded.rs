//! A table embedded in a record: read where the record's constructor allocates it, refused
//! where it does not or where the embedded class is itself refused.

use super::interpret::{Kind, Read};
use super::rows;
use super::source::Source;
use rstest::rstest;

const HEADER: &str = "\
using u32 = unsigned int;
class cSub : public MtObject
{
public:
    u32 mValue;  // offset: 0x8
};
class rSub : public rTbl2<cSub>
{
};
class cRow : public MtObject
{
public:
    u32 mID;  // offset: 0x8
    rSub* mpSub;  // offset: 0x10
};
class rRow : public rTbl2<cRow>
{
};
";

fn source(constructor: &str, sub_load: &str, row_load: &str) -> Source {
    let mut source = Source::new().expect("the patterns compile");
    let mut header = HEADER.to_owned();
    header.push_str("inline cRow::cRow() {\n");
    header.push_str(constructor);
    header.push_str("}\n");
    source.add("prog/rRow.h", &header);
    let cpp = format!(
        "MT_CTSTR rSub::getExt() const {{\n    return \"sub\";\n}}\n\
         u32 rSub::getDataVersion() const {{\n    return 2;\n}}\n\
         bool rSub::loadData(MtDataReader& r, cSub* pData) {{\n{sub_load}    return true;\n}}\n\
         MT_CTSTR rRow::getExt() const {{\n    return \"row\";\n}}\n\
         u32 rRow::getDataVersion() const {{\n    return 7;\n}}\n\
         bool rRow::loadData(MtDataReader& in, cRow* pData) {{\n{row_load}    return true;\n}}\n"
    );
    source.add("prog/rRow.cpp", &cpp);
    source
}

fn read(name: &str, kind: Kind, offset: Option<usize>) -> Read {
    Read {
        name: name.to_owned(),
        kind,
        offset,
    }
}

const ALLOCATED: &str = "    mID = 0;\n    mpSub = new (16u) rSub();\n";
const SUB: &str = "    nDDOIO::readData(r, pData->mValue);\n";
const GUARDED: &str = "    nDDOIO::readData(in, pData->mID);\n    bool ret = false;\n    if (pData->mpSub != nullptr) {\n        ret = pData->mpSub->loadRoot(in);\n    }\n";
const CONDITION: &str = "    if (pData->mpSub != nullptr && pData->mpSub->loadRoot(in)) {\n        nDDOIO::readData(in, pData->mID);\n        return true;\n    }\n    return false;\n";

fn table(name: &str) -> Read {
    read(
        name,
        Kind::Table {
            class: "rSub".to_owned(),
        },
        Some(0x10),
    )
}

#[rstest]
#[case::a_guarded_load_root(ALLOCATED, SUB, GUARDED, Ok(vec![read("mID", Kind::U32, Some(0x8)), table("mpSub")]))]
#[case::a_load_root_in_the_condition(ALLOCATED, SUB, CONDITION, Ok(vec![table("mpSub"), read("mID", Kind::U32, Some(0x8))]))]
#[case::a_member_the_constructor_does_not_allocate(
    "    mpSub = nullptr;\n",
    SUB,
    "    pData->mpSub->loadRoot(in);\n",
    Err("`pData->mpSub`: `cRow`'s constructor does not allocate it")
)]
#[case::an_embedded_class_that_is_refused(
    ALLOCATED,
    "    DDON_STUB(\"rSub::loadData\")\n",
    GUARDED,
    Err("embeds `rSub`, which the schema does not read")
)]
fn a_record_embeds_a_table_its_constructor_allocates(
    #[case] constructor: &str,
    #[case] sub_load: &str,
    #[case] row_load: &str,
    #[case] fields: Result<Vec<Read>, &str>,
) {
    let rows = rows(&source(constructor, sub_load, row_load)).expect("the generator runs");
    let row = rows
        .iter()
        .find(|row| row.class == "rRow")
        .expect("the row class");
    let found = row.outcome.clone().map(|layout| layout.fields);
    assert_eq!(found, fields.map_err(str::to_owned));
}
