//! The generator, driven through `rows` over sources written here, and the committed table
//! checked against the real sources when `DDON_DATA_S2` names them.

use super::interpret::{Kind, Read, Variant};
use super::source::Source;
use super::{Layout, Mode, rows};
use rstest::rstest;
use std::path::Path;

/// The element's header: members of each shape the generator resolves.
const HEADER: &str = "\
using u32 = unsigned int;
using f32 = float;
using Flags = cFlagSet;
class cFlagSet : public nDDOUtility::cBitSet<64>
{
};
class cItem : public MtObject
{
public:
    u32 mItemId;  // offset: 0x8
    bool mOn;  // offset: 0xc
};
class cBase : public MtObject
{
public:
    f32 mScale;  // offset: 0x8
};
class cRow : public cBase
{
public:
    static const u32 SLOTS = 2;
    u32 mID;  // offset: 0xc
    f32 mRate[2];  // offset: 0x10
    bool mOn;  // offset: 0x18
    Flags mFlags;  // offset: 0x20
    MtString mName;  // offset: 0x30
    MtTypedArray<cItem> mItems;  // offset: 0x38
    MtTypedArray<cItem> mList;  // offset: 0x58
    cPart mParts[2];  // offset: 0x60
    u8* mpTable;  // offset: 0x70
    u32 mNum;  // offset: 0x78
    MtTypedArray<cCmd> mCmds;  // offset: 0x80
    class cPart : public MtObject
    {
    public:
        u32 mHp;  // offset: 0x8
    };
};
class cPart : public MtObject
{
public:
    u32 mOther;  // offset: 0x8
};
class cCmd : public MtObject
{
public:
    f32 mBegin;  // offset: 0x8
};
class cCmdWait : public cCmd
{
public:
    u32 mWait;  // offset: 0xc
};
class cCmdNone : public cCmd
{
};
class cCmdHidden : public cCmd
{
};
class MtDataReader
{
public:
    u8* mBuffer;  // offset: 0x10
    u32 mSeekPt;  // offset: 0x18
    u32 mBufsiz;  // offset: 0x1c
};
class rRow : public rTbl2<cRow>
{
public:
    u32 mMagic;  // offset: 0x80
};
";

/// The row's `getExt` and `getDataVersion`, and the item's and base's `load`.
const METHODS: &str = "\
MT_CTSTR rRow::getExt() const {
    return \"row\";
}
u32 rRow::getDataVersion() const {
    return 7u;
}
void cItem::load(MtDataReader& r) {
    nDDOIO::readData(r, this->mItemId);
    mOn = r.readU8() != 0;
}
void cBase::loadData(MtDataReader& r) {
    nDDOIO::readData(r, mScale);
}
const MtDTI& cCmd::getDTI() const {
    return cCmd::DTI;
}
const MtDTI& cCmdWait::getDTI() const {
    return cCmdWait::DTI;
}
const MtDTI& cCmdNone::getDTI() const {
    return cCmdNone::DTI;
}
void cCmd::load(MtDataReader& r) {
    mBegin = r.readF32();
}
void cCmdWait::load(MtDataReader& r) {
    this->cCmd::load(r);
    nDDOIO::readData(r, mWait);
}
";

fn source(load_data: &str, load_core: Option<&str>) -> Source {
    let mut source = Source::new().expect("the patterns compile");
    source.add("prog/rRow.h", HEADER);
    let mut cpp = METHODS.to_owned();
    cpp.push_str("bool rRow::loadData(MtDataReader& in, cRow* pData) {\n");
    cpp.push_str(load_data);
    cpp.push_str("    return true;\n}\n");
    if let Some(core) = load_core {
        cpp.push_str("bool rRow::loadCore(MtDataReader& r) {\n");
        cpp.push_str(core);
        cpp.push_str("}\n");
    }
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

fn outcome(load_data: &str, load_core: Option<&str>) -> Result<Layout, String> {
    let source = source(load_data, load_core);
    let rows = rows(&source).expect("the generator runs");
    assert_eq!(rows.len(), 1);
    let row = rows.into_iter().next().expect("one row");
    assert_eq!(
        (row.extension.as_deref(), row.version),
        (Some("row"), Some(7))
    );
    row.outcome
}

fn item_fields() -> Vec<Read> {
    vec![
        read("mItemId", Kind::U32, Some(0x8)),
        read("mOn", Kind::Bool, Some(0xc)),
    ]
}

/// The classes a `cCmd` element may be: each with a DTI, `cCmdNone` by its base's load and
/// `cCmdWait` by its own after its base's; `cCmdHidden` has no DTI.
fn commands() -> Vec<Variant> {
    let begin = read("mBegin", Kind::F32, Some(0x8));
    vec![
        variant(
            "cCmd",
            vec![begin.clone()],
            &["prog/rRow.h", "prog/rRow.cpp"],
        ),
        variant(
            "cCmdNone",
            vec![begin.clone()],
            &["prog/rRow.h", "prog/rRow.cpp"],
        ),
        variant(
            "cCmdWait",
            vec![begin, read("mWait", Kind::U32, Some(0xc))],
            &["prog/rRow.h", "prog/rRow.cpp"],
        ),
    ]
}

/// One class an element may be, with the files its declaration and its `load` come from.
fn variant(class: &str, fields: Vec<Read>, sources: &[&str]) -> Variant {
    Variant {
        class: class.to_owned(),
        id: ddon_client::dti::class_id(class),
        fields,
        sources: sources.iter().map(|&source| source.to_owned()).collect(),
    }
}

#[rstest]
#[case::a_typed_read("    nDDOIO::readData(in, pData->mID);\n", vec![read("mID", Kind::U32, Some(0xc))])]
#[case::a_read_call("    pData->mID = in.readS32();\n", vec![read("mID", Kind::S32, Some(0xc))])]
#[case::a_bool_by_its_type("    nDDOIO::readData(in, pData->mOn);\n", vec![read("mOn", Kind::Bool, Some(0x18))])]
#[case::a_wide_bool("    pData->mOn = in.readU32() != 0;\n", vec![read("mOn", Kind::Bool32, Some(0x18))])]
#[case::a_byte_stored_in_a_bool("    pData->mOn = in.readU8();\n", vec![read("mOn", Kind::Bool, Some(0x18))])]
#[case::a_word_stored_in_a_bool("    pData->mOn = in.readU32();\n", vec![read("mOn", Kind::Bool32, Some(0x18))])]
#[case::a_signed_read_stored_in_a_bool("    pData->mOn = in.readS32();\n", vec![read("mOn", Kind::S32, Some(0x18))])]
#[case::a_bit_set_through_an_alias(
    "    nDDOIO::readData(in, pData->mFlags);\n",
    vec![read("mFlags", Kind::Words, Some(0x20))]
)]
#[case::an_inlined_bit_set(
    "    Flags* held0 = &pData->mFlags;\n    u32 t0 = in.readU32();\n    in.read(static_cast<void*>(held0), t0 * 4u);\n",
    vec![read("mFlags", Kind::Words, Some(0x20))]
)]
#[case::a_string("    nDDOIO::readData(in, pData->mName);\n", vec![read("mName", Kind::String, Some(0x30))])]
#[case::a_temporary_stored(
    "    f32 t1 = in.readF32();\n    pData->mScale = t1;\n",
    vec![read("mScale", Kind::F32, Some(0x8))]
)]
#[case::a_buffered_string(
    "    MT_CHAR str[64] = {};\n    in.readString(str, 63u);\n    pData->mName = str;\n",
    vec![read("mName", Kind::String, Some(0x30))]
)]
#[case::an_unrolled_loop(
    "    for (u32 i = 0u; i < SLOTS; i++) {\n        pData->mRate[i] = in.readF32();\n    }\n",
    vec![read("mRate[0]", Kind::F32, Some(0x10)), read("mRate[1]", Kind::F32, Some(0x14))]
)]
#[case::a_do_loop(
    "    u32 i = 0;\n    do {\n        nDDOIO::readData(in, pData->mRate[i]);\n    } while (++i < 2);\n",
    vec![read("mRate[0]", Kind::F32, Some(0x10)), read("mRate[1]", Kind::F32, Some(0x14))]
)]
#[case::a_base_class_load("    pData->loadData(in);\n", vec![read("mScale", Kind::F32, Some(0x8))])]
#[case::a_typed_array(
    "    nDDOIO::readMtArray(in, pData->mItems);\n",
    vec![read("mItems", Kind::List { element: "cItem".to_owned(), fields: item_fields() }, Some(0x38))]
)]
#[case::a_list_whose_class_a_dti_id_chooses(
    "    nDDOIO::readMtArrayEx(in, pData->mCmds);\n",
    vec![read("mCmds", Kind::Classes { base: "cCmd".to_owned(), variants: commands() }, Some(0x80))]
)]
#[case::a_counted_loop(
    "    const u32 n = in.readU32();\n    for (u32 i = 0; i < n; ++i) {\n        cItem* p = new (16u) cItem;\n        if (p != nullptr) {\n            p->load(in);\n            pData->addList(p);\n        }\n    }\n",
    vec![read("mList", Kind::List { element: "cItem".to_owned(), fields: item_fields() }, Some(0x58))]
)]
#[case::a_setter(
    "    pData->setRate(in.readF32());\n",
    vec![read("setRate()", Kind::F32, None)]
)]
#[case::a_local_typed_by_its_declaration(
    "    f32 v;\n    nDDOIO::readData(in, v);\n    pData->setScale(v);\n",
    vec![read("v", Kind::F32, None)]
)]
#[case::a_loop_from_one(
    "    for (u32 i = 1u; i < 2u; i++) {\n        pData->mRate[i] = in.readF32();\n    }\n",
    vec![read("mRate[1]", Kind::F32, Some(0x14))]
)]
#[case::a_reference(
    "    {\n        u32& data = pData->mID;\n        data = in.readU32();\n    }\n",
    vec![read("mID", Kind::U32, Some(0xc))]
)]
#[case::a_pointer_to_a_nested_class(
    "    cRow::cPart* ptr = &pData->mParts[1];\n    ptr->mHp = in.readU32();\n",
    vec![read("mParts[1].mHp", Kind::U32, None)]
)]
#[case::an_inlined_read_on_the_then_path(
    "    bool t0 = false;\n    if (in.mSeekPt < in.mBufsiz || in.refill()) {\n        u8 t2 = in.mBuffer[in.mSeekPt];\n        in.mSeekPt = in.mSeekPt + 1;\n        t0 = t2 != 0;\n    }\n    pData->mOn = t0;\n",
    vec![read("mOn", Kind::Bool, Some(0x18))]
)]
#[case::an_inlined_read_on_the_else_path(
    "    u32 t5 = in.mSeekPt;\n    u32 t6 = *reinterpret_cast<unsigned int*>(reinterpret_cast<char*>(&in) + 28);\n    if (t5 >= t6) {\n        if (in.refill()) {\n            pData->mID = 0;\n        }\n    } else {\n        unsigned long t9 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(&in) + 16);\n        unsigned char t10 = *reinterpret_cast<unsigned char*>(reinterpret_cast<char*>(t9 + t5) + 0);\n        in.mSeekPt = t5 + 1u;\n        pData->mOn = t10 != 0;\n    }\n",
    vec![read("mOn", Kind::Bool, Some(0x18))]
)]
#[case::a_virtual_call_s_lookup_in_the_reader_s_vtable(
    "    unsigned long t8 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(&in) + 0);\n    unsigned long t9 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(t8) + 120);\n    pData->mID = in.readU32();\n",
    vec![read("mID", Kind::U32, Some(0xc))]
)]
#[case::a_loop_counted_by_a_member(
    "    pData->mNum = in.readU32();\n    u32 i = 0;\n    do {\n        u8* t17 = pData->mpTable;\n        t17[i] = in.readU8();\n        i += 1u;\n    } while (i < pData->mNum);\n",
    vec![read("mNum", Kind::List { element: "cRow".to_owned(), fields: vec![read("mpTable[i]", Kind::U8, None)] }, Some(0x78))]
)]
#[case::branches_that_read_alike(
    "    if (pData->mID != 0) {\n        pData->mOn = in.readU8() != 0;\n    } else {\n        pData->mOn = in.readU8() != 0;\n    }\n",
    vec![read("mOn", Kind::Bool, Some(0x18))]
)]
#[case::a_guard_that_returns(
    "    if (pData == nullptr) {\n        return false;\n    }\n    nDDOIO::readData(in, pData->mID);\n",
    vec![read("mID", Kind::U32, Some(0xc))]
)]
fn a_load_data_body_gives_its_reads(#[case] body: &str, #[case] fields: Vec<Read>) {
    let layout = outcome(body, None).expect("the class reads");
    assert_eq!(layout.fields, fields);
    assert_eq!(layout.head, vec![]);
}

#[rstest]
#[case::a_head_then_the_default(
    "    nDDOIO::readData(r, this->mMagic);\n    return this->::rTbl2<cRow>::loadCore(r);\n",
    Ok(vec![read("mMagic", Kind::U32, Some(0x80))])
)]
#[case::a_magic_word(
    "    u32 magic = r.readU32();\n    return rTbl2<cRow>::loadCore(r);\n",
    Ok(vec![read("magic", Kind::U32, None)])
)]
#[case::the_default_inlined(
    "    u32 n;\n    this->::rTbl2Base::readDataValue(r, n);\n    do {\n        if (!this->loadData(r, &p[i])) {\n            return false;\n        }\n    } while (i < n);\n    return true;\n",
    Ok(vec![])
)]
#[case::no_count("    return true;\n", Err("loadCore reads no record count"))]
#[case::no_records(
    "    u32 n;\n    this->::rTbl2Base::readDataValue(r, n);\n    return true;\n",
    Err("loadCore reads no records after the count")
)]
#[case::a_read_after_the_records(
    "    u32 n;\n    this->readDataValue(r, n);\n    this->loadData(r, &p[0]);\n    mMagic = r.readU32();\n",
    Err("loadCore reads around the records: `mMagic = r.readU32();`")
)]
fn a_load_core_override_gives_its_head(#[case] core: &str, #[case] head: Result<Vec<Read>, &str>) {
    let found = outcome("    nDDOIO::readData(in, pData->mID);\n", Some(core));
    assert_eq!(found.map(|layout| layout.head), head.map_err(str::to_owned));
}

#[rstest]
#[case::a_stub("    DDON_STUB(\"rRow::loadData\")\n", "loadData is a stub")]
#[case::nothing_read("    pData->mID = 0;\n", "loadData reads nothing")]
#[case::an_unknown_read(
    "    pData->mID = scale(in.readF32());\n",
    "`pData->mID = scale(in.readF32());`: a read the generator does not recognize"
)]
#[case::branches_that_read_differently(
    "    if (pData->mID != 0) {\n        pData->mOn = in.readU8() != 0;\n    } else {\n        pData->mID = in.readU32();\n    }\n",
    "`if (pData->mID != 0) {`: branches that read differently"
)]
#[case::a_seek_no_load_explains(
    "    in.mSeekPt = in.mSeekPt + 4u;\n",
    "`in.mSeekPt = in.mSeekPt + 4u;`: a seek no load explains"
)]
#[case::a_load_the_seek_never_passes(
    "    u8 t2 = in.mBuffer[in.mSeekPt];\n    pData->mOn = t2 != 0;\n",
    "a load from the buffer that the seek never moves past"
)]
#[case::a_load_from_elsewhere(
    "    u8 t2 = other[in.mSeekPt];\n",
    "`u8 t2 = other[in.mSeekPt];`: a load from something other than the buffer"
)]
#[case::a_conditional_read(
    "    if (pData->mID != 0) {\n        nDDOIO::readData(in, pData->mOn);\n    }\n",
    "`if (pData->mID != 0) {`: a block that reads, which the generator does not recognize"
)]
#[case::an_unknown_member(
    "    nDDOIO::readData(in, pData->mNone);\n",
    "`pData->mNone`: `cRow` has no member `mNone`"
)]
#[case::another_object(
    "    nDDOIO::readData(in, other->mID);\n",
    "`other->mID`: not the record's member"
)]
#[case::an_unknown_bound(
    "    for (u32 i = 0; i < COUNT; ++i) {\n        pData->mRate[i] = in.readF32();\n    }\n",
    "a loop bound `COUNT` the sources do not give"
)]
#[case::a_type_with_no_read(
    "    nDDOIO::readData(in, pData->mItems);\n",
    "readData of `MtTypedArray<cItem>` (`mItems`)"
)]
#[case::a_base_load_outside_the_record(
    "    this->cBase::load(in);\n",
    "`this->cBase::load`: not the record's"
)]
#[case::a_use_of_the_reader_s_vtable(
    "    unsigned long t8 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(&in) + 0);\n    unsigned long t9 = *reinterpret_cast<unsigned long*>(reinterpret_cast<char*>(t8) + 120);\n    pData->mID = in.readU32();\n    pData->mNum = t9;\n",
    "`pData->mNum = t9;`: a use of the reader's vtable (`t9`)"
)]
fn a_body_the_generator_cannot_read_is_refused_with_its_statement(
    #[case] body: &str,
    #[case] reason: &str,
) {
    assert_eq!(outcome(body, None), Err(reason.to_owned()));
}

#[rstest]
#[case::a_stub_load(
    "void cCmdNone::load(MtDataReader& r) {\n    DDON_STUB(\"cCmdNone::load\")\n}\n",
    "`DDON_STUB(\"cCmdNone::load\")`: a read the generator does not recognize"
)]
#[case::the_load_of_a_class_not_a_base(
    "void cCmdNone::load(MtDataReader& r) {\n    this->cItem::load(r);\n}\n",
    "`cItem::load` from `cCmdNone`, not a base"
)]
fn a_list_whose_class_a_dti_id_chooses_is_refused_with_its_first_unread_class(
    #[case] load: &str,
    #[case] reason: &str,
) {
    let mut source = source("    nDDOIO::readMtArrayEx(in, pData->mCmds);\n", None);
    source.add("prog/cCmdNone.cpp", load);
    let rows = rows(&source).expect("the generator runs");
    assert_eq!(rows[0].outcome, Err(reason.to_owned()));
}

const STUB: &str = "void cCmdNone::load(MtDataReader& r) {\n    DDON_STUB(\"cCmdNone::load\")\n}\n";
const SUPPLIED_LOAD: &str =
    "void cCmdNone::load(MtDataReader& r) {\n    mBegin = r.readF32();\n}\n";
const SUPPLIED_CLASS: &str = "\
class cCmdPhoto : public cCmd
{
};
const MtDTI& cCmdPhoto::getDTI() const {
    return cCmdPhoto::DTI;
}
";

/// A text given beside the sources: a load it defines replaces the sources' stub, and a class
/// it declares joins the list by its base's load; a text without the load leaves the stub.
#[rstest]
#[case::a_load_in_place_of_a_stub(Some(STUB), SUPPLIED_LOAD, Ok(vec![
    variant("cCmd", vec![read("mBegin", Kind::F32, Some(0x8))], &["prog/rRow.h", "prog/rRow.cpp"]),
    variant("cCmdNone", vec![read("mBegin", Kind::F32, Some(0x8))], &["prog/rRow.h", "app.exe"]),
    commands().remove(2),
]))]
#[case::a_class_by_its_base_s_load(None, SUPPLIED_CLASS, Ok(vec![
    commands().remove(0),
    commands().remove(1),
    variant("cCmdPhoto", vec![read("mBegin", Kind::F32, Some(0x8))], &["app.exe", "prog/rRow.cpp"]),
    commands().remove(2),
]))]
#[case::a_text_without_the_load(
    Some(STUB),
    SUPPLIED_CLASS,
    Err("`DDON_STUB(\"cCmdNone::load\")`: a read the generator does not recognize")
)]
fn a_supplied_text_reads_beside_the_sources(
    #[case] stub: Option<&str>,
    #[case] supplied: &str,
    #[case] expected: Result<Vec<Variant>, &str>,
) {
    let mut source = source("    nDDOIO::readMtArrayEx(in, pData->mCmds);\n", None);
    if let Some(stub) = stub {
        source.add("prog/cCmdNone.cpp", stub);
    }
    source.supply("app.exe", supplied);
    let rows = rows(&source).expect("the generator runs");
    let expected = expected
        .map(|variants| {
            vec![read(
                "mCmds",
                Kind::Classes {
                    base: "cCmd".to_owned(),
                    variants,
                },
                Some(0x80),
            )]
        })
        .map_err(str::to_owned);
    assert_eq!(
        rows[0].outcome.clone().map(|layout| layout.fields),
        expected
    );
}

#[test]
fn a_class_without_its_methods_is_refused() {
    let mut source = Source::new().expect("the patterns compile");
    source.add("prog/rRow.h", HEADER);
    let rows = rows(&source).expect("the generator runs");
    assert_eq!(rows[0].outcome, Err("no loadData body".to_owned()));
    assert_eq!(rows[0].extension, None);
}

#[test]
fn season1_tables_are_sorted_unique_and_disjoint() {
    use super::season1::{EXTRA_VARIANTS, SAME_LAYOUT, VERSION_ONLY};

    for pair in SAME_LAYOUT.windows(2) {
        assert!(pair[0] < pair[1], "SAME_LAYOUT out of order: {pair:?}");
    }
    for pair in VERSION_ONLY.windows(2) {
        assert!(pair[0].0 < pair[1].0, "VERSION_ONLY out of order: {pair:?}");
    }
    for pair in EXTRA_VARIANTS.windows(2) {
        assert!(
            pair[0].class < pair[1].class,
            "EXTRA_VARIANTS out of order: {} vs {}",
            pair[0].class,
            pair[1].class
        );
    }
    for &(class, _) in VERSION_ONLY {
        assert!(
            SAME_LAYOUT.binary_search(&class).is_err(),
            "{class} appears in both SAME_LAYOUT and VERSION_ONLY"
        );
    }
    for entry in EXTRA_VARIANTS {
        assert!(
            SAME_LAYOUT.binary_search(&entry.class).is_err(),
            "{} appears in both SAME_LAYOUT and EXTRA_VARIANTS",
            entry.class
        );
        assert!(
            VERSION_ONLY
                .binary_search_by_key(&entry.class, |(name, _)| *name)
                .is_err(),
            "{} appears in both VERSION_ONLY and EXTRA_VARIANTS",
            entry.class
        );
    }
}

/// The committed table is what the generator writes from ddon-data-s2's sources; without them
/// the check is unavailable, never passed.
#[test]
fn the_committed_table_is_what_the_sources_give() {
    let Some(data) = std::env::var_os("DDON_DATA_S2") else {
        eprintln!("tbl2: unavailable (DDON_DATA_S2 names no ddon-data-s2 checkout)");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the workspace root");
    super::run(root, Path::new(&data), Mode::Check).expect("the table is current");
}
