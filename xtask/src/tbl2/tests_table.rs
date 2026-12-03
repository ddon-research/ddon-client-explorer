//! The `rTable` classes and the tables declared in a namespace, driven through `rows` over
//! sources written here: each way an `rTable` load checks its header, and the loads it refuses.

use super::interpret::{Kind, Read};
use super::source::Source;
use super::{Container, Layout, rows};
use rstest::rstest;

const HEADER: &str = "\
using u16 = unsigned short;
using u32 = unsigned int;
class cResource : public MtObject
{
};
class rTable : public cResource
{
public:
    static const u32 mMagic = 4997716;
};
class cGoods : public MtObject
{
public:
    static const u16 DATA_VERSION = 259;
    u32 mID;  // offset: 0x8
    u16 mPrice;  // offset: 0xc
};
class rGoods : public rTable
{
};
";

/// `rGoods`'s methods: its `getExt`, its `getDataVersion`, the record's `loadData` and the
/// table's own `loadData`, whose body is `load`.
fn methods(load: &str) -> String {
    format!(
        "MT_CTSTR rGoods::getExt() const {{
    return \"gds\";
}}
u16 rGoods::getDataVersion() {{
    return 259;
}}
bool rGoods::loadData(MtDataReader& in, cGoods* pData) {{
    nDDOIO::readData(in, pData->mID);
    pData->mPrice = in.readU16();
    return true;
}}
__attribute__((weak)) bool rGoods::loadData(MtDataReader& in) {{
{load}
}}
"
    )
}

/// The checks joined by `&&` around the reads, the record loaded inside the loop.
const GUARDED: &str = "\
    bool ret = false;
    u32 magic = in.readU32();
    u32 version = in.readU16();
    if (magic == rTable::mMagic && version == cGoods::DATA_VERSION) {
        u32 dmy = in.readU16();
        (void)dmy;
        u32 Num = in.readU32();
        for (u32 i = 0; i < Num; i++) {
            cGoods* pObj = new (16u) cGoods;
            if (pObj != nullptr) {
                loadData(in, pObj);
                mArray.add(pObj);
            }
        }
        ret = true;
    }
    return ret;";

/// The checks joined by `||` returning early, the record's load as a condition.
const EARLY_RETURN: &str = "\
    u32 magic = in.readU32();
    u32 version = in.readU16();
    if (magic != mMagic || version != cGoods::DATA_VERSION) {
        return false;
    }
    u32 dmy = in.readU16();
    u32 Num = in.readU32();
    for (u32 i = 0; i < Num; ++i) {
        cGoods* pObj = new (16u) cGoods;
        if (loadData(in, pObj)) {
            mArray.add(pObj);
        }
    }
    return true;";

fn table_rows(load: &str) -> Vec<super::Row> {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/rGoods.h", HEADER);
    source.add("DD_ONLINE/prog/rGoods.cpp", &methods(load));
    rows(&source).expect("the generator runs")
}

fn read(name: &str, kind: Kind, offset: Option<usize>) -> Read {
    Read {
        name: name.to_owned(),
        kind,
        offset,
    }
}

#[rstest]
#[case::checks_around_the_reads(GUARDED)]
#[case::checks_that_return_early(EARLY_RETURN)]
fn an_rtable_load_gives_its_magic_head_and_records(#[case] load: &str) {
    let rows = table_rows(load);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = &rows[0];
    assert_eq!(row.class, "rGoods");
    assert_eq!(row.element, "cGoods");
    assert_eq!(row.container, Container::Table { magic: 0x004c_4254 });
    assert_eq!(
        (row.extension.as_deref(), row.version),
        (Some("gds"), Some(259))
    );
    let expected = Layout {
        head: vec![read("dmy", Kind::U16, None)],
        fields: vec![
            read("mID", Kind::U32, Some(0x8)),
            read("mPrice", Kind::U16, Some(0xc)),
        ],
    };
    assert_eq!(row.outcome, Ok(expected));
}

#[rstest]
#[case::no_check(
    &GUARDED.replace("if (magic == rTable::mMagic && version == cGoods::DATA_VERSION) {", "{"),
    "loadData compares no magic and version"
)]
#[case::checks_mixed(
    &EARLY_RETURN.replace("|| version !=", "&& version !="),
    "`if (magic != mMagic && version != cGoods::DATA_VERSION) {`: a check the generator does not recognize"
)]
#[case::another_version(
    &GUARDED.replace("cGoods::DATA_VERSION", "260"),
    "a constant `260` the sources do not give"
)]
#[case::a_version_word(
    &GUARDED.replace("u32 version = in.readU16();", "u32 version = in.readU32();"),
    "loadData reads no u32 magic, u16 version and u32 count"
)]
#[case::a_loop_by_another_word(
    &GUARDED.replace("i < Num", "i < dmy"),
    "loadData's checks and loop name other words than it reads"
)]
#[case::no_records(
    &GUARDED.replace("loadData(in, pObj);", "(void)pObj;"),
    "loadData reads no records"
)]
#[case::a_read_among_the_records(
    &GUARDED.replace("mArray.add(pObj);", "u32 skip = in.readU32();"),
    "`u32 skip = in.readU32();`: a read among the records"
)]
#[case::another_read(
    &GUARDED.replace("(void)dmy;", "in.readF32();"),
    "`in.readF32();`: a read the generator does not recognize"
)]
fn an_rtable_load_the_generator_cannot_read_is_refused(#[case] load: &str, #[case] reason: &str) {
    let rows = table_rows(load);
    assert_eq!(rows[0].outcome, Err(reason.to_owned()));
}

#[test]
fn a_version_unlike_get_data_version_is_refused() {
    let mut source = Source::new().expect("patterns");
    source.add(
        "DD_ONLINE/prog/rGoods.h",
        &HEADER.replace("= 259;", "= 258;"),
    );
    source.add("DD_ONLINE/prog/rGoods.cpp", &methods(GUARDED));
    let rows = rows(&source).expect("the generator runs");
    assert_eq!(
        rows[0].outcome,
        Err("loadData compares version 258, getDataVersion() returns 259".to_owned())
    );
}

#[test]
fn an_rtable_a_module_reads_is_left_to_it() {
    let mut source = Source::new().expect("patterns");
    let header = HEADER.replace("rGoods", "rOmParam");
    source.add("DD_ONLINE/prog/rOmParam.h", &header);
    source.add(
        "DD_ONLINE/prog/rOmParam.cpp",
        &methods(GUARDED).replace("rGoods", "rOmParam"),
    );
    let rows = rows(&source).expect("the generator runs");
    assert_eq!(
        rows[0].outcome,
        Err("read by `ddon_client::om_param`".to_owned())
    );
}

/// A table declared in a namespace, its namespace closed with a comment as the headers close
/// it, and a table after it outside.
const NAMESPACED: &str = "\
using u16 = unsigned short;
namespace nSkill {
    class cLevel : public MtObject
    {
    public:
        u16 mLv;  // offset: 0x8
    };
}  // namespace nSkill

namespace nSkill {
    class rLevel : public ::rTbl2<nSkill::cLevel>
    {
    public:
        virtual bool loadData(MtDataReader& r, nSkill::cLevel* pData);  // vtable slot 16
    };
}  // namespace nSkill

class cTop : public MtObject
{
public:
    u16 mTop;  // offset: 0x8
};
class rTop : public rTbl2<cTop>
{
};
";

const NAMESPACED_METHODS: &str = "\
bool nSkill::rLevel::loadData(MtDataReader& r, nSkill::cLevel* pData) {
    ::nDDOIO::readData(r, pData->mLv);
    return true;
}
MT_CTSTR nSkill::rLevel::getExt() const {
    return \"lvl\";
}
u32 nSkill::rLevel::getDataVersion() const {
    return 2;
}
bool rTop::loadData(MtDataReader& in, cTop* pData) {
    nDDOIO::readData(in, pData->mTop);
    return true;
}
MT_CTSTR rTop::getExt() const {
    return \"top\";
}
u32 rTop::getDataVersion() const {
    return 1;
}
";

#[test]
fn a_table_in_a_namespace_is_read_by_its_qualified_name() {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/nSkill.h", NAMESPACED);
    source.add("DD_ONLINE/prog/nSkill.cpp", NAMESPACED_METHODS);
    let rows = rows(&source).expect("the generator runs");
    let found: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row.class.as_str(),
                row.element.as_str(),
                row.outcome.clone(),
            )
        })
        .collect();
    let layout = |name: &str| {
        Ok(Layout {
            head: Vec::new(),
            fields: vec![read(name, Kind::U16, Some(0x8))],
        })
    };
    assert_eq!(
        found,
        [
            ("nSkill::rLevel", "nSkill::cLevel", layout("mLv")),
            ("rTop", "cTop", layout("mTop")),
        ]
    );
}

#[test]
fn a_table_in_a_namespace_is_a_type_of_its_parts() {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/nSkill.h", NAMESPACED);
    source.add("DD_ONLINE/prog/nSkill.cpp", NAMESPACED_METHODS);
    let text = super::emit::table(&rows(&source).expect("the generator runs"));
    assert!(text.contains("pub enum NSkillLevel {"), "{text}");
    assert!(
        text.contains("NSkillLevel(crate::tbl2::NSkillLevel);"),
        "{text}"
    );
    assert!(
        text.contains("#[resource(class = \"nSkill-rLevel\", ext = \"lvl\""),
        "{text}"
    );
}

#[test]
fn an_rtable_is_written_with_its_magic_and_a_u16_version() {
    let text = super::emit::table(&table_rows(GUARDED));
    for line in [
        "magic = 0x004c_4254_u32, ps4 = Ps4Route::Same, family = Family::Tbl2, season2 = V259)]",
        "    #[brw(magic = 259u16)]",
        "    V259(Tbl2Body<GoodsHead, CGoods>),",
        "    Unknown { version: u16, bytes: Rest },",
        "        rtable_rows::<GoodsHead, CGoods>(layout)",
    ] {
        assert!(text.contains(line), "{line} in {text}");
    }
}
