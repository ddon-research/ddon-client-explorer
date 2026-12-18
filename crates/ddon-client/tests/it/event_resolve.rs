//! Event dependency resolution over synthetic event archives and client indexes: unit
//! classes, direct and transitive sub-resource dependencies, archive-first priority, missing
//! and unrecognized items, and structured completeness reports.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use crate::event_fixture::{UNKNOWN_RESOURCE_DTI, UNKNOWN_UNIT_DTI, fixture_source};
use ddon_client::deps::ResourceKey;
use ddon_client::event::{
    EventRequest, EventResolution, ResolutionSource, ResourceCategory, ResourceScope, UnitRole,
    resolve_event, resolve_event_request,
};
use ddon_client::event_list::EventName;
use ddon_client::index::{ArchiveIndex, ByteSource};
use ddon_client::resolve::{ClientArchives, Origin, Status};
use rstest::rstest;
use std::collections::BTreeMap;

fn resolve_fixture_event() -> EventResolution {
    let (source, cipher) = fixture_source();
    let names = source.names().expect("names");
    let index = ArchiveIndex::build(&source, &names, &cipher, source.client_build());
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };
    let event = EventName::parse("st0120ev045").expect("valid event name");
    resolve_event(archives, Some(&source as &dyn ByteSource), None, event).expect("event resolves")
}

#[test]
fn resolve_event_walks_units_and_roles() {
    let resolved = resolve_fixture_event();
    assert_eq!(resolved.event.as_deref(), Some("st0120ev045"));
    assert_eq!(
        resolved.own_archive.as_deref(),
        Some("event/st0120/st0120ev045.arc")
    );
    let record = resolved.record.as_ref().expect("event record present");
    assert_eq!(record.kind, "TYPE_CUTIN");
    assert_eq!(record.flags, "FLAG_LIGHT1");

    assert_eq!(resolved.timelines.len(), 1);
    let timeline = &resolved.timelines[0];
    assert!(matches!(
        &timeline.origin,
        Origin::OwnArchive { archive, .. } if archive == "event/st0120/st0120ev045.arc"
    ));
    let roles: Vec<(&str, UnitRole)> = timeline
        .units
        .iter()
        .map(|u| (u.name.as_str(), u.role))
        .collect();
    assert_eq!(
        roles,
        vec![
            ("cam01", UnitRole::Camera),
            ("pl01", UnitRole::Actor),
            ("telop01", UnitRole::Telop),
            ("snd01", UnitRole::Sound),
            ("efx01", UnitRole::Effect),
            ("mov01", UnitRole::Movie),
            ("vib01", UnitRole::Vibration),
            ("missing01", UnitRole::Actor),
            ("mystery01", UnitRole::Unrecognized),
        ]
    );
}

#[test]
fn resolve_event_walks_transitive_model_audio_effect_and_movie_chains() {
    let resolved = resolve_fixture_event();
    let units = &resolved.timelines[0].units;

    let pl_model = units[1]
        .resources
        .iter()
        .find(|r| r.property == "mpModel")
        .expect("mpModel");
    assert_eq!(pl_model.category, ResourceCategory::Model);
    assert_eq!(pl_model.scope, ResourceScope::Exportable);
    assert_eq!(pl_model.status, Status::Resolved);
    let tex_dep = pl_model
        .transitive
        .iter()
        .find(|d| d.key.to_string().contains("pl_BM.tex"))
        .expect("pl_BM transitive dep");
    assert!(matches!(
        &tex_dep.origin,
        Origin::OwnArchive { archive, .. } if archive == "event/st0120/st0120ev045.arc"
    ));
    let rt_dep = pl_model
        .transitive
        .iter()
        .find(|d| d.category == ResourceCategory::RunTimeOnly)
        .expect("run-time render target dep");
    assert_eq!(rt_dep.status, Status::RunTimeOnly);

    assert_eq!(units[3].resources[0].category, ResourceCategory::Audio);
    assert_eq!(units[3].resources[0].scope, ResourceScope::NonExported);
    assert_eq!(
        units[3].resources[0].transitive[0].key,
        ResourceKey::File("sound/stream/st0120ev045.sngw".to_owned())
    );
    assert_eq!(units[3].resources[0].transitive[0].status, Status::Resolved);

    let efx_deps: Vec<String> = units[4].resources[0]
        .transitive
        .iter()
        .map(|d| d.key.to_string())
        .collect();
    assert!(
        efx_deps
            .iter()
            .any(|k| k == "sound\\se\\ev\\wave\\hit.xsew"),
        "{efx_deps:?}"
    );

    assert_eq!(
        units[5].resources[0].key,
        ResourceKey::File("movie/st0120ev045.wmv".to_owned())
    );
    assert_eq!(units[5].resources[0].status, Status::Resolved);
    assert_eq!(units[5].resources[0].category, ResourceCategory::Movie);
}

#[test]
fn resolve_event_builds_ordered_completeness_report() {
    let resolved = resolve_fixture_event();
    let comp = &resolved.completeness;
    assert_eq!(comp.counts.run_time_only, 1);
    assert_eq!(comp.counts.missing, 3);
    assert!(
        comp.resolved
            .iter()
            .any(|e| e.source == ResolutionSource::Indexed && e.location == "npc/n0001.arc")
    );
    assert!(
        comp.resolved
            .iter()
            .any(|e| e.source == ResolutionSource::Loose && e.location == "movie/st0120ev045.wmv")
    );
    assert!(comp.resolved.is_sorted_by_key(|e| e.key.to_string()));
    assert!(comp.missing.is_sorted_by_key(|e| e.key.to_string()));
    assert_eq!(comp.unrecognized_units.len(), 1);
    assert_eq!(comp.unrecognized_units[0].dti_id, UNKNOWN_UNIT_DTI);
    assert_eq!(comp.unrecognized_resources.len(), 1);
    assert_eq!(comp.unrecognized_resources[0].type_id, UNKNOWN_RESOURCE_DTI);
    assert!(comp.non_exported.contains_key(&ResourceCategory::Audio));
    assert!(comp.non_exported.contains_key(&ResourceCategory::Effect));
    assert!(comp.non_exported.contains_key(&ResourceCategory::Movie));
    assert!(comp.non_exported.contains_key(&ResourceCategory::Telop));
    assert!(comp.non_exported.contains_key(&ResourceCategory::Vibration));
    assert!(
        comp.non_exported
            .contains_key(&ResourceCategory::CharacterEdit)
    );
    assert_eq!(
        comp.unit_classes,
        BTreeMap::from([
            ("sVibrationExt".to_owned(), 1),
            ("uDDOActorModelEm".to_owned(), 1),
            ("uDDOActorModelPl".to_owned(), 1),
            ("uEffectExt".to_owned(), 1),
            ("uGUITelop".to_owned(), 1),
            ("uMovie".to_owned(), 1),
            ("uOfsMotionCamera".to_owned(), 1),
            ("uSoundStream".to_owned(), 1),
            ("unknown(0x7fff0001)".to_owned(), 1),
        ])
    );
}

#[test]
fn resolve_event_request_supports_explicit_timeline_paths() {
    let (source, cipher) = fixture_source();
    let names = source.names().expect("names");
    let index = ArchiveIndex::build(&source, &names, &cipher, source.client_build());
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };
    let request = EventRequest::for_timelines(
        Some("event/st0120/st0120ev045.arc".to_owned()),
        vec!["event/st0120/ev045/st0120ev045.sdl".to_owned()],
    );
    let resolved =
        resolve_event_request(archives, Some(&source as &dyn ByteSource), None, &request)
            .expect("timeline resolves");
    assert_eq!(resolved.timelines.len(), 1);
    assert_eq!(
        resolved.timelines[0].key.to_string(),
        "event\\st0120\\ev045\\st0120ev045.sdl"
    );
}

#[rstest]
#[case::empty_request(EventRequest::default(), "needs an event name")]
#[case::missing_event_archive(
    EventRequest::for_event(EventName::parse("st9999ev001").expect("valid name")),
    "no event archive event/st9999/st9999ev001.arc"
)]
#[case::missing_explicit_timeline(
    EventRequest::for_timelines(None, vec!["event/st0120/ev045/none.sdl".to_owned()]),
    "none.sdl"
)]
fn resolve_event_refuses_missing_or_empty_inputs(
    #[case] request: EventRequest,
    #[case] expected: &str,
) {
    let (source, cipher) = fixture_source();
    let names = source.names().expect("names");
    let index = ArchiveIndex::build(&source, &names, &cipher, source.client_build());
    let archives = ClientArchives {
        index: &index,
        source: &source,
        cipher: &cipher,
        own: None,
    };
    let err = resolve_event_request(archives, Some(&source as &dyn ByteSource), None, &request)
        .expect_err("expected refusal");
    assert!(err.to_string().contains(expected), "{err}");
}
