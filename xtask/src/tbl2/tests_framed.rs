//! The framed generator, driven through `framed::rows` over sources written here: each way a
//! load checks its magic and version, and the loads it refuses.

use super::framed::{rows, table};
use super::interpret::{Compared, Interpreter, Kind, Shapes};
use super::source::Source;
use rstest::rstest;

const HEADER: &str = "\
using u32 = unsigned int;
class cResource : public MtObject
{
};
class rThing : public cResource
{
public:
    static const u32 DATA_VERSION = 15;
    u32 mStageNo;  // offset: 0x70
    bool mOn;  // offset: 0x74
};
";

/// `rThing`'s `getExt` and its `load`, whose body is `load`.
fn methods(load: &str) -> String {
    format!(
        "MT_CTSTR rThing::getExt() const {{
    return \"thg\";
}}
bool rThing::load(MtStream& in) {{
{load}
}}
"
    )
}

const NESTED: &str = "\
    MtDataReader r(in, 4096u);
    if ((&r)->readU32() == 0x474854) {
        if ((&r)->readU32() == 15) {
            nDDOIO::readData(r, mStageNo);
            nDDOIO::readData(r, mOn);
            return true;
        }
    }
    return false;";

const TEMPORARIES: &str = "\
    MtDataReader r(in, 4096u);
    u32 magic = (&r)->readU32();
    u32 version = (&r)->readU32();
    if (magic == 0x474854) {
        if (version == 15) {
            mStageNo = (&r)->readU32();
            nDDOIO::readData(r, mOn);
            return true;
        }
    } else {
        return false;
    }
    return false;";

const EARLY_RETURN: &str = "\
    MtDataReader r(in, 4096u);
    u32 magic = r.readU32();
    u32 version = r.readU32();
    if (magic != 0x474854u || version != DATA_VERSION) {
        return false;
    }
    nDDOIO::readData(r, mStageNo);
    nDDOIO::readData(r, mOn);
    return true;";

const CONJOINED: &str = "\
    MtDataReader r(in, 4096u);
    mStageNo = r.readU32();
    u32 version = r.readU32();
    if (mStageNo == 0x474854 && version == 15) {
        nDDOIO::readData(r, mStageNo);
        nDDOIO::readData(r, mOn);
    }
    return true;";

fn framed_rows(load: &str) -> Vec<super::framed::FramedRow> {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/rThing.h", HEADER);
    source.add("DD_ONLINE/prog/rThing.cpp", &methods(load));
    let shapes = Shapes::new().expect("patterns");
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    rows(&source, &interpreter)
}

#[rstest]
#[case::nested_direct_reads(NESTED)]
#[case::temporaries_compared(TEMPORARIES)]
#[case::an_early_return_with_a_constant(EARLY_RETURN)]
#[case::comparisons_joined(CONJOINED)]
fn a_checked_load_reads_its_members(#[case] load: &str) {
    let rows = framed_rows(load);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        (row.class.as_str(), row.extension.as_str()),
        ("rThing", "thg")
    );
    let framed = row.outcome.as_ref().expect("reads");
    assert_eq!(framed.compared, Some(compared(15, Kind::U32)));
    let reads: Vec<(&str, &Kind, Option<usize>)> = framed
        .fields
        .iter()
        .map(|read| (read.name.as_str(), &read.kind, read.offset))
        .collect();
    assert_eq!(
        reads,
        [
            ("mStageNo", &Kind::U32, Some(0x70)),
            ("mOn", &Kind::Bool, Some(0x74)),
        ]
    );
    let text = table(&rows);
    for expected in [
        "#[resource(class = \"rThing\", ext = \"thg\", magic = 0x0047_4854_u32, \
         ps4 = Ps4Route::Same, season2 = V15)]",
        "    #[brw(magic = 15u32)]\n    V15(Box<ThingV15>),",
        "            Thing(crate::framed::Thing);",
    ] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
}

/// `rThing`'s magic `GHT` compared, with `version`.
fn compared(version: u32, version_kind: Kind) -> Compared {
    Compared {
        magic: 0x47_4854,
        version,
        version_kind,
    }
}

const SHORT_VERSION: &str = "\
    MtDataReader r(in, 4096u);
    if ((&r)->readU32() == 0x474854) {
        if ((&r)->readU16() == 15) {
            nDDOIO::readData(r, mStageNo);
            nDDOIO::readData(r, mOn);
            return true;
        }
    }
    return false;";

#[rstest]
#[case::a_direct_read(SHORT_VERSION)]
#[case::a_temporary(&EARLY_RETURN.replace("u32 version = r.readU32();", "u32 version = r.readU16();"))]
fn a_u16_version_is_compared_and_written_as_a_u16(#[case] load: &str) {
    let rows = framed_rows(load);
    let framed = rows[0].outcome.as_ref().expect("reads");
    assert_eq!(framed.compared, Some(compared(15, Kind::U16)));
    let text = table(&rows);
    for expected in [
        "    #[brw(magic = 15u16)]\n    V15(Box<ThingV15>),",
        "    Unknown { version: u16, bytes: Rest },",
    ] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
}

#[rstest]
#[case::words_it_does_not_compare(
    "    MtDataReader r(in, 4096u);\n    (&r)->readU32();\n    (&r)->readU32();\n    nDDOIO::readData(r, mStageNo);\n    return true;",
    &[("(unused)", Kind::U32, None), ("(unused)", Kind::U32, None), ("mStageNo", Kind::U32, Some(0x70))]
)]
#[case::members_alone(
    "    MtDataReader r(in, 4096u);\n    nDDOIO::readData(r, mStageNo);\n    nDDOIO::readData(r, mOn);",
    &[("mStageNo", Kind::U32, Some(0x70)), ("mOn", Kind::Bool, Some(0x74))]
)]
fn a_load_that_compares_nothing_reads_every_value_as_data(
    #[case] load: &str,
    #[case] expected: &[(&str, Kind, Option<usize>)],
) {
    let rows = framed_rows(load);
    let framed = rows[0].outcome.as_ref().expect("reads");
    assert_eq!(framed.compared, None);
    let reads: Vec<(&str, Kind, Option<usize>)> = framed
        .fields
        .iter()
        .map(|read| (read.name.as_str(), read.kind.clone(), read.offset))
        .collect();
    assert_eq!(reads, expected);
    let text = table(&rows);
    for expected in [
        "#[resource(class = \"rThing\", ext = \"thg\", ps4 = Ps4Route::Same)]\n#[derive(FieldTable)]",
        "pub struct Thing {\n",
        "            Thing(crate::framed::Thing);",
    ] {
        assert!(text.contains(expected), "{expected} in {text}");
    }
}

#[rstest]
#[case::a_read_it_does_not_recognize("    MtDataReader r(in, 4096u);\n    r.readBytes(buf, 4u);")]
#[case::nothing_read("    MtDataReader r(in, 4096u);\n    return true;")]
#[case::a_u16_magic(&SHORT_VERSION.replace("readU32() == 0x474854", "readU16() == 0x4748"))]
#[case::only_a_magic(
    "    MtDataReader r(in, 4096u);\n    if (r.readU32() == 0x474854) {\n        nDDOIO::readData(r, mStageNo);\n    }"
)]
#[case::a_stub("    DDON_STUB(\"rThing::load\")\n    return {};")]
fn a_load_without_a_magic_and_a_version_is_not_framed(#[case] load: &str) {
    assert_eq!(framed_rows(load), Vec::new());
}

#[test]
fn an_unknown_read_is_refused_with_its_statement() {
    let load = "    MtDataReader r(in, 4096u);\n    if (r.readU32() == 1) {\n        if (r.readU32() == 2) {\n            r.readBytes(buf, 4u);\n        }\n    }";
    let rows = framed_rows(load);
    let reason = "`r.readBytes(buf, 4u);`: a read the generator does not recognize";
    assert_eq!(rows[0].outcome, Err(reason.to_owned()));
    let text = table(&rows);
    assert!(text.contains("Unread { class: \"rThing\""), "{text}");
    assert!(!text.contains("#[resource"), "{text}");
}

#[test]
fn a_class_a_module_of_its_own_reads_is_left_to_it() {
    let mut source = Source::new().expect("patterns");
    source.add(
        "DD_ONLINE/prog/rStageInfo.h",
        &HEADER.replace("rThing", "rStageInfo"),
    );
    let methods = methods(NESTED).replace("rThing", "rStageInfo");
    source.add("DD_ONLINE/prog/rStageInfo.cpp", &methods);
    let shapes = Shapes::new().expect("patterns");
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    let rows = rows(&source, &interpreter);
    let reason = "read by `ddon_client::stage_info`";
    assert_eq!(rows[0].outcome, Err(reason.to_owned()));
}

/// Two classes that each declare an `IndexArray` of their own `cIndex`.
const ALIASED: &str = "\
using u32 = unsigned int;
using u16 = unsigned short;
using u8 = unsigned char;
class cResource : public MtObject
{
};
class rOther : public cResource
{
    class cIndex;
    using IndexArray = MtTypedArray<rOther::cIndex>;
    class cIndex : public MtObject
    {
    public:
        u8 mIndex;  // offset: 0x8
    };
};
class rThing : public cResource
{
    class cIndex;
    using IndexArray = MtTypedArray<rThing::cIndex>;
    class cIndex : public MtObject
    {
    public:
        u16 mIndex;  // offset: 0x8
    };
public:
    IndexArray mIndex;  // offset: 0x70
};
";

const ALIASED_METHODS: &str = "\
inline void rOther::cIndex::load(MtDataReader& r) {
    this->mIndex = r.readU8();
}
inline void rThing::cIndex::load(MtDataReader& r) {
    this->mIndex = r.readU16();
}
MT_CTSTR rThing::getExt() const {
    return \"thg\";
}
bool rThing::load(MtStream& in) {
    MtDataReader r(in, 4096u);
    if ((&r)->readU32() == 0x474854) {
        if ((&r)->readU32() == 1) {
            nDDOIO::readMtArray(r, mIndex);
            return true;
        }
    }
    return false;
}
";

#[test]
fn a_list_s_alias_is_the_reading_class_s_own() {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/rThing.h", ALIASED);
    source.add("DD_ONLINE/prog/rThing.cpp", ALIASED_METHODS);
    let shapes = Shapes::new().expect("patterns");
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    let rows = rows(&source, &interpreter);
    let framed = rows[0].outcome.as_ref().expect("reads");
    assert!(
        matches!(
            &framed.fields[0].kind,
            Kind::List { element, fields }
                if element == "rThing::cIndex" && fields[0].kind == Kind::U16
        ),
        "{framed:?}"
    );
}

/// A resource with a part the constructor allocates, a resource pointer, a name and its
/// constants as enumerators.
const SHAPED: &str = "\
using u32 = unsigned int;
using s32 = int;
using f32 = float;
class cResource : public MtObject
{
};
class cPart : public MtObject
{
public:
    u32 mHp;  // offset: 0x8
};
class rThing : public cResource
{
public:
    enum {
        MAGIC_NUM = 4671572,
        DATA_VERSION = 7,
    };
    cPart* mpPart;  // offset: 0x70
    rThing* mprNext;  // offset: 0x78
    MT_CHAR mName[16];  // offset: 0x80
    s32 mPointIdx[4];  // offset: 0x90
    f32 mWeight[4];  // offset: 0xa0
};
";

const PART_LOAD: &str = "\
bool cPart::load(MtDataReader& r) {
    nDDOIO::readData(r, mHp);
    return true;
}
";

const THROUGH_A_POINTER: &str = "\
    MtDataReader r(in, 4096u);
    u32 magic = (&r)->readU32();
    u32 version = (&r)->readU32();
    if (magic == 0x474854) {
        if (version == 7) {
            if (mpPart != nullptr) {
                bool t2 = mpPart->load(r);
                return t2;
            }
        }
    }
    return false;";

const RESOURCES_AND_NAMES: &str = "\
    MtDataReader r(in, MtDataReader::DEFAULT_BUFFERSIZE);
    u32 magic;
    nDDOIO::readData(r, magic);
    if (magic != MAGIC_NUM) {
        return false;
    }
    u32 version;
    nDDOIO::readData(r, version);
    if (version != 7u) { // constant 7 from 0x67cb91
        return false;
    }
    nDDOIO::readData(r, reinterpret_cast<cResource*&>(mprNext));
    nDDOIO::readData(r, mName, 16u);
    return true;";

#[rstest]
#[case::a_part_read_through_its_pointer(THROUGH_A_POINTER, &[("mpPart.mHp", Kind::U32, None)])]
#[case::a_resource_and_a_name(
    RESOURCES_AND_NAMES,
    &[("mprNext", Kind::Resource, Some(0x78)), ("mName", Kind::String, Some(0x80))]
)]
#[case::counted_values(
    &RESOURCES_AND_NAMES.replace(
        "    nDDOIO::readData(r, mName, 16u);",
        "    nDDOIO::readDataArray(r, mPointIdx, ROUTE_PARAM_NUM);\n    nDDOIO::readDataArray(r, mWeight, 4u);",
    ),
    &[
        ("mprNext", Kind::Resource, Some(0x78)),
        ("mPointIdx", Kind::Values { element: Box::new(Kind::S32) }, Some(0x90)),
        ("mWeight", Kind::Values { element: Box::new(Kind::F32) }, Some(0xa0)),
    ]
)]
fn a_load_reads_parts_resources_and_names(
    #[case] load: &str,
    #[case] expected: &[(&str, Kind, Option<usize>)],
) {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/rThing.h", SHAPED);
    source.add("DD_ONLINE/prog/cPart.cpp", PART_LOAD);
    source.add("DD_ONLINE/prog/rThing.cpp", &methods(load));
    let shapes = Shapes::new().expect("patterns");
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    let rows = rows(&source, &interpreter);
    let framed = rows[0].outcome.as_ref().expect("reads");
    assert_eq!(framed.compared, Some(compared(7, Kind::U32)));
    let reads: Vec<(&str, Kind, Option<usize>)> = framed
        .fields
        .iter()
        .map(|read| (read.name.as_str(), read.kind.clone(), read.offset))
        .collect();
    assert_eq!(reads, expected);
}

#[test]
fn counted_values_into_a_member_that_is_no_array_are_refused() {
    let mut source = Source::new().expect("patterns");
    source.add("DD_ONLINE/prog/rThing.h", SHAPED);
    let load = RESOURCES_AND_NAMES.replace(
        "    nDDOIO::readData(r, mName, 16u);",
        "    nDDOIO::readDataArray(r, mprNext, 4u);",
    );
    source.add("DD_ONLINE/prog/rThing.cpp", &methods(&load));
    let shapes = Shapes::new().expect("patterns");
    let interpreter = Interpreter {
        source: &source,
        shapes: &shapes,
    };
    let rows = rows(&source, &interpreter);
    let reason = "readDataArray of `mprNext`, not an array of values";
    assert_eq!(rows[0].outcome, Err(reason.to_owned()));
}
