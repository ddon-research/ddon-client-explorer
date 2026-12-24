//! The registry: every class found by extension and by name, its family, PS4 route and
//! version, and each family's read and write through it.

use ddon_client::catalog::{self, AnyResource, Kind, ResourceId};
use ddon_client::core::{Family, Ps4Route, Resource, VersionStatus};
use ddon_client::effect_provider::EffectProvider;
use ddon_client::tbl2::CAdjustParam;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, Tbl2Body};
use ddon_client::xfs::{Class, QuestList, Xfs, XfsFile};
use ddon_client::{Error, Layout};
use rstest::rstest;

#[rstest]
#[case::a_table("acv", Some(("rAchievement", Family::Tbl2)))]
#[case::an_xfs_class("fsm", Some(("rAIFSM", Family::Xfs)))]
#[case::the_last_xfs_class("tde", Some(("rTexDetailEdit", Family::Xfs)))]
#[case::a_texture("tex", Some(("rTexture", Family::Texture)))]
#[case::a_wave("xsew", Some(("rSoundSourceMSADPCM", Family::Class)))]
#[case::the_last_resource("zon", Some(("rZone", Family::Class)))]
#[case::a_class_without_a_reader("cdt", None)]
#[case::unknown("arc", None)]
#[case::empty("", None)]
fn an_extension_names_its_class_and_family(
    #[case] extension: &str,
    #[case] expected: Option<(&str, Family)>,
) {
    let found = catalog::by_extension(extension);
    assert_eq!(found.map(|info| (info.class, info.family)), expected);
    if let Some(info) = found {
        assert_eq!(catalog::by_class(info.class), Some(info));
    }
}

#[rstest]
#[case::its_extension("fsm", Some("rAIFSM"))]
#[case::a_spelled_id_in_upper_case("66B45610", Some("rAIFSM"))]
#[case::a_spelled_id_in_lower_case("66b45610", Some("rAIFSM"))]
#[case::the_id_of_a_read_class_s_name("53dec7d3", Some("rLinkageEnemy"))]
#[case::a_spelled_id_with_no_reader("785E6622", None)]
#[case::an_id_no_class_has("00000000", None)]
#[case::seven_digits("66B4561", None)]
#[case::not_hex("66B4561G", None)]
#[case::unknown("arc", None)]
fn a_file_extension_names_its_class_or_its_spelled_id(
    #[case] extension: &str,
    #[case] expected: Option<&str>,
) {
    let found = catalog::by_file_extension(extension).map(|info| info.class);
    assert_eq!(found, expected);
}

#[test]
fn every_class_is_listed_once() {
    let mut classes: Vec<_> = catalog::all().iter().map(|info| info.class).collect();
    let expected = ResourceId::ALL.len();
    assert_eq!(classes.len(), expected);
    classes.sort_unstable();
    classes.dedup();
    assert_eq!(classes.len(), expected);
}

#[test]
fn every_extension_is_listed_once() {
    let mut extensions: Vec<_> = catalog::all().iter().map(|info| info.extension).collect();
    let count = extensions.len();
    extensions.sort_unstable();
    extensions.dedup();
    assert_eq!(extensions.len(), count);
}

#[rstest]
#[case::a_table("rAchievement", Ps4Route::Same, false)]
#[case::xfs("rAIFSM", Ps4Route::Direct, true)]
#[case::a_direct_class("rGUIMessage", Ps4Route::Direct, true)]
#[case::a_same_class("rEffectList", Ps4Route::Same, false)]
fn a_class_names_its_ps4_route(
    #[case] class: &str,
    #[case] route: Ps4Route,
    #[case] differs: bool,
) {
    let info = catalog::by_class(class).expect("a known class");
    assert_eq!((info.ps4, info.ps4.differs()), (route, differs));
}

#[rstest]
#[case::via_pc("rMotionList", "via-pc")]
#[case::refused("rZone", "refused")]
fn a_crossing_or_refused_class_names_its_route(#[case] class: &str, #[case] name: &str) {
    let info = catalog::by_class(class).expect("a known class");
    assert_eq!(info.ps4.name(), name);
}

#[rstest]
#[case::a_u32_version("rEffectProvider", Some((20, ddon_client::SEASON2)))]
#[case::a_u16_version("rMotionList", Some((67, ddon_client::SEASON1_TO_2)))]
#[case::no_version_word("rSoundSourceMSADPCM", None)]
#[case::an_xfs_classs_minor("rAIFSM", Some((2, ddon_client::SEASON1_TO_2)))]
#[case::an_s2_only_xfs_class("rOmKey", Some((0, ddon_client::SEASON2)))]
fn a_class_cites_its_version_for_its_builds(
    #[case] class: &str,
    #[case] expected: Option<(u32, ddon_client::BuildRange)>,
) {
    let info = catalog::by_class(class).expect("a known class");
    let cited: Vec<_> = info
        .versions
        .iter()
        .map(|version| (version.word, version.builds))
        .collect();
    assert_eq!(cited, expected.into_iter().collect::<Vec<_>>());
}

#[rstest]
#[case::pc(Layout::Pc)]
#[case::ps4(Layout::Ps4)]
fn a_table_and_an_xfs_file_round_trip_through_their_class(#[case] layout: Layout) {
    let table = catalog::by_extension("ajp").expect("rAdjustParam");
    assert_eq!(table.kind, Kind::Resource(ResourceId::AdjustParam));
    let records = [0.5, 2.0].map(|param| CAdjustParam { param: F32(param) });
    let table_bytes = AdjustParam::V256(Tbl2Body {
        head: (),
        records: records.to_vec(),
    })
    .write(layout)
    .expect("writes");
    assert_eq!(table.round_trip(&table_bytes, layout), Ok(table_bytes));
    let xfs = QuestList(XfsFile::V15(Xfs {
        minor_version: 1,
        max_object_id: 0,
        reserved: 0,
        objects: vec![],
        root: Class::Null { inst: false, id: 0 },
    }));
    let bytes = xfs.write(layout).expect("writes");
    let format = catalog::by_extension("qst").expect("rQuestList");
    assert_eq!(format.round_trip(&bytes, layout), Ok(bytes));
    assert_eq!(
        format.round_trip(&[], layout),
        Err(Error::Truncated {
            what: "rQuestList",
            at: 0
        })
    );
}

/// An rEffectProvider file of no elements.
const PROVIDER: [u8; 20] = [
    0x65, 0x70, 0x76, 0x00, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[test]
fn a_resource_reads_through_its_id_and_writes_back() {
    let bytes = PROVIDER.to_vec();
    let provider = EffectProvider::read(&bytes, Layout::Pc).expect("an empty provider reads");
    let info = catalog::by_class(EffectProvider::CLASS).expect("rEffectProvider");
    let id = ResourceId::EffectProvider;
    assert_eq!(info.kind, Kind::Resource(id));
    let read = id.read(&bytes, Layout::Pc).expect("it reads");
    assert_eq!(read, AnyResource::EffectProvider(provider));
    assert_eq!(
        (
            read.id(),
            read.class(),
            read.version_status(&ddon_client::Layout::Pc.into())
        ),
        (id, "rEffectProvider", VersionStatus::Expected)
    );
    assert_eq!(read.write(Layout::Pc), Ok(bytes.clone()));
    assert_eq!(info.convert(&bytes, Layout::Pc, Layout::Ps4), Ok(bytes));
}

#[test]
fn a_refused_route_refuses_the_ps4_layout() {
    let info = catalog::by_class("rZone").expect("a known class");
    assert_eq!(
        info.round_trip(&[], Layout::Ps4),
        Err(ddon_client::zone::PS4_REFUSED)
    );
}

#[test]
fn a_document_of_a_resource_names_its_variant() {
    let provider = EffectProvider::read(&PROVIDER, Layout::Pc).expect("an empty provider reads");
    let model = AnyResource::EffectProvider(provider);
    let json = serde_json::to_value(&model).expect("it serializes");
    assert!(json.get("effect_provider").is_some(), "{json}");
    let back: AnyResource = serde_json::from_value(json).expect("and back");
    assert_eq!(back, model);
}
