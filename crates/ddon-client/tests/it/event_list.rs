//! The event register as a list of events: ids in file order, the first record of a pair found
//! by the lookup and a later one reported, each type and flag named and an unknown one kept, the
//! archive path and its parse, and a version with no layout refused.

use ddon_client::Text;
use ddon_client::core::Rest;
use ddon_client::event_list::{
    EVENT_LIST_VERSION, EventFlag, EventFlags, EventList, EventName, EventType, Shadowed,
};
use ddon_client::tbl2::types::{F32, List};
use ddon_client::tbl2::{CEventParam, EventParam, Tbl2Body};
use rstest::rstest;

fn record(type_: u16, stage: u16, ev_no: u16, flag: u16) -> CEventParam {
    CEventParam {
        type_,
        stage,
        ev_no,
        flag,
        fname: Text::from(
            format!("event\\st{stage:04}\\ev{ev_no:03}\\st{stage:04}ev{ev_no:03}").as_str(),
        ),
        quest_id: 0,
        light_ctrl: 0,
        start_fade_type: 0,
        end_fade_type: 0,
        sub_mixer_before: -1,
        sub_mixer_after: -1,
        om_aqc_scale: F32(1.0),
        om_list: List(Vec::new()),
    }
}

fn list(records: Vec<CEventParam>) -> Result<EventList, ddon_client::Error> {
    EventList::new(&EventParam::V18(Tbl2Body { head: (), records }))
}

const fn name(stage: u16, number: u16) -> EventName {
    EventName { stage, number }
}

#[rstest]
#[case::no_record(vec![], vec![])]
#[case::one(vec![(100, 10)], vec![name(100, 10)])]
#[case::many_in_file_order(
    vec![(201, 5), (100, 10), (100, 15)],
    vec![name(201, 5), name(100, 10), name(100, 15)]
)]
fn each_record_is_an_event_with_its_index_as_id(
    #[case] pairs: Vec<(u16, u16)>,
    #[case] expected: Vec<EventName>,
) {
    let records = pairs
        .iter()
        .map(|&(stage, number)| record(2, stage, number, 0))
        .collect();
    let events = list(records).expect("version 18 lists").events;
    let found: Vec<(usize, EventName)> =
        events.iter().map(|event| (event.id, event.name)).collect();
    assert_eq!(found, expected.into_iter().enumerate().collect::<Vec<_>>());
}

#[rstest]
#[case::distinct_pairs(vec![(100, 10), (100, 15)], name(100, 15), Some(1), vec![])]
#[case::a_pair_not_listed(vec![(100, 10)], name(100, 11), None, vec![])]
#[case::the_first_of_a_repeated_pair(
    vec![(100, 10), (100, 15), (100, 10)],
    name(100, 10),
    Some(0),
    vec![Shadowed { id: 2, first: 0 }]
)]
#[case::a_pair_three_times(
    vec![(1, 1), (1, 1), (1, 1)],
    name(1, 1),
    Some(0),
    vec![Shadowed { id: 1, first: 0 }, Shadowed { id: 2, first: 0 }]
)]
fn the_lookup_finds_the_first_record_of_a_pair(
    #[case] pairs: Vec<(u16, u16)>,
    #[case] lookup: EventName,
    #[case] id: Option<usize>,
    #[case] shadowed: Vec<Shadowed>,
) {
    let records = pairs
        .iter()
        .map(|&(stage, number)| record(2, stage, number, 0))
        .collect();
    let events = list(records).expect("version 18 lists");
    assert_eq!(events.id(lookup), id);
    assert_eq!(events.shadowed(), shadowed);
    assert_eq!(events.events.len(), pairs.len());
}

#[rstest]
#[case::cutin(0, EventType::Cutin, "TYPE_CUTIN")]
#[case::movie(1, EventType::Movie, "TYPE_MOVIE")]
#[case::fsm(2, EventType::Fsm, "TYPE_FSM")]
#[case::one_past_the_last(3, EventType::Other(3), "3")]
#[case::the_maximum(u16::MAX, EventType::Other(u16::MAX), "65535")]
fn each_type_is_named_and_an_unknown_one_kept(
    #[case] raw: u16,
    #[case] kind: EventType,
    #[case] shown: &str,
) {
    let events = list(vec![record(raw, 100, 10, 0)]).expect("version 18 lists");
    assert_eq!(events.events[0].kind, kind);
    assert_eq!(kind.raw(), raw);
    assert_eq!(kind.to_string(), shown);
}

#[rstest]
#[case::none(0, vec![], 0, "-")]
#[case::light1(1, vec![EventFlag::Light1], 0, "FLAG_LIGHT1")]
#[case::dummy(2, vec![EventFlag::Dummy], 0, "FLAG_DUMMY")]
#[case::no_fsm_sdl(4, vec![EventFlag::NoFsmSdl], 0, "FLAG_NO_FSM_SDL")]
#[case::no_party(8, vec![EventFlag::NoParty], 0, "FLAG_NO_PARTY")]
#[case::chg_sub_mixer(16, vec![EventFlag::ChgSubMixer], 0, "FLAG_CHG_SUB_MIXER")]
#[case::on_stg_bgm(32, vec![EventFlag::OnStgBgm], 0, "FLAG_ON_STG_BGM")]
#[case::on_btl_bgm(64, vec![EventFlag::OnBtlBgm], 0, "FLAG_ON_BTL_BGM")]
#[case::two(
    17,
    vec![EventFlag::Light1, EventFlag::ChgSubMixer],
    0,
    "FLAG_LIGHT1|FLAG_CHG_SUB_MIXER"
)]
#[case::one_unknown_bit(128, vec![], 128, "0x80")]
#[case::named_and_unknown_bits(
    0x8008,
    vec![EventFlag::NoParty],
    0x8000,
    "FLAG_NO_PARTY|0x8000"
)]
fn each_flag_is_named_and_unknown_bits_kept(
    #[case] raw: u16,
    #[case] flags: Vec<EventFlag>,
    #[case] unknown: u16,
    #[case] shown: &str,
) {
    let events = list(vec![record(2, 100, 10, raw)]).expect("version 18 lists");
    let found = events.events[0].flags;
    assert_eq!(found, EventFlags(raw));
    assert_eq!(found.flags(), flags);
    assert_eq!(found.unknown(), unknown);
    assert_eq!(found.to_string(), shown);
}

#[rstest]
#[case::small(name(100, 10), "st0100ev010", "event/st0100/st0100ev010.arc")]
#[case::zero(name(0, 0), "st0000ev000", "event/st0000/st0000ev000.arc")]
#[case::wider_than_the_padding(
    name(65535, 1000),
    "st65535ev1000",
    "event/st65535/st65535ev1000.arc"
)]
fn a_name_gives_its_archive_and_parses_back(
    #[case] event: EventName,
    #[case] text: &str,
    #[case] archive: &str,
) {
    assert_eq!(event.to_string(), text);
    assert_eq!(event.archive(), archive);
    assert_eq!(EventName::parse(text), Some(event));
    assert_eq!(EventName::of_archive(archive), Some(event));
}

#[rstest]
#[case::unpadded("event/st100/st100ev10.arc")]
#[case::another_stage_s_folder("event/st0101/st0100ev010.arc")]
#[case::a_nested_archive("event/st0110/st0110ev000/rom/wp/wp301019.arc")]
#[case::another_extension("event/st0100/st0100ev010.lcm")]
#[case::outside_the_event_folder("stage/st0100/st0100ev010.arc")]
#[case::another_name("event/st0100/st0100.arc")]
#[case::a_sign("event/st+100/st+100ev010.arc")]
#[case::past_the_maximum("event/st65536/st65536ev000.arc")]
fn another_file_is_no_event_archive(#[case] path: &str) {
    assert_eq!(EventName::of_archive(path), None);
}

#[test]
fn a_version_with_no_layout_is_refused() {
    let param = EventParam::Unknown {
        version: 19,
        bytes: Rest(vec![0; 4]),
    };
    assert_eq!(EventList::new(&param), Err(EVENT_LIST_VERSION));
}
