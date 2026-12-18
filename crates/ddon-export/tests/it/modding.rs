//! Pure modding helpers in `ddon-export::modding`: document validation with JSON Pointer
//! extraction, tolerance judgment, field-level JSON diffs, reference integrity checks, and
//! atomic in-memory archive patching.
#![expect(
    clippy::expect_used,
    reason = "test helpers fail via expect on synthetic fixture setup"
)]

use ddon_client::catalog::ResourceId;
use ddon_client::container::{
    Archive, Cipher, Ciphering, Entry, EntryName, IdList, ResourceArchive,
};
use ddon_client::core::Resource;
use ddon_client::deps::Reading;
use ddon_client::dti::type_id_of_class;
use ddon_client::index::ArchiveIndex;
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::source::MemorySource;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::{BuildNumber, ClientBuild, Layout, Platform};
use ddon_client_test::fixture::archive::{material_file, texture};
use ddon_export::document::{self, TextForm};
use ddon_export::mod_manifest::{ModFile, ModManifest};
use ddon_export::modding::archive::{
    EntryPatch, build_and_verify_archive, export_mod_document_entry, patch_archive,
    read_resource_archive, verify_read_back, verify_unchanged,
};
use ddon_export::modding::diff::{
    ChangeKind, FieldChange, diff_document_bytes, entry_key, json_diff, json_diff_document,
    normalize_entry_name,
};
use ddon_export::modding::references::{ComparedEntry, added_references, missing_references};
use ddon_export::modding::validate::{
    Measured, TextureDistance, Tolerances, dot_path_to_json_pointer, judge,
    measure_document_round_trip, sha256_hex, validate_document,
};
use ddon_export::{model, motion};
use rstest::rstest;
use serde_json::json;
use std::collections::BTreeSet;
use std::io;

const ADJUST_PARAM_ID: u32 = 0x4046_f1e1;

fn cipher() -> Cipher {
    Cipher::pc().expect("PC cipher keys")
}

fn adjust_param(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("adjust param writes")
}

fn adjust_param_json(param: f32) -> Vec<u8> {
    document::export(
        &ResourceId::AdjustParam.info(),
        &adjust_param(param),
        Layout::Pc,
        TextForm::Json,
        "pixels",
    )
    .expect("adjust param exports")
    .document
}

fn synthetic_archive(entries: &[(&str, u32, Vec<u8>)]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(Ciphering::Blowfish);
    for (path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id: *type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("entry builds"));
    }
    archive.relayout().expect("archive lays out");
    Archive::Resources(archive)
        .write(&cipher())
        .expect("archive writes")
}

fn no_pixels(_: &str) -> io::Result<Vec<u8>> {
    Err(io::Error::from(io::ErrorKind::NotFound))
}

#[rstest]
#[case::empty("", "/")]
#[case::dot(".", "/")]
#[case::nested(
    "data.tbl2.achievement.V2.records[3].id",
    "/data/tbl2/achievement/V2/records/3/id"
)]
#[case::escapes("a~b.c/d[0]", "/a~0b/c~1d/0")]
fn dot_paths_convert_to_rfc6901_pointers(#[case] input: &str, #[case] expected: &str) {
    assert_eq!(dot_path_to_json_pointer(input), expected);
}

#[test]
fn validate_document_accepts_valid_json_and_yaml() {
    let json_bytes = adjust_param_json(2.5);
    let report = validate_document(
        &json_bytes,
        TextForm::Json,
        Some("rAdjustParam"),
        None,
        no_pixels,
    );
    assert!(report.valid, "{report:?}");
    assert_eq!(report.class, Some("rAdjustParam"));
    assert_eq!(report.layout, Some(Layout::Pc));
    assert_eq!(report.bytes.as_deref(), Some(adjust_param(2.5).as_slice()));
    assert_eq!(report.errors.len(), 0);
    assert_eq!(report.findings.len(), 0);

    let yaml_bytes = document::export(
        &ResourceId::AdjustParam.info(),
        &adjust_param(3.25),
        Layout::Pc,
        TextForm::Yaml,
        "pixels",
    )
    .expect("yaml exports")
    .document;
    let yaml_report = validate_document(
        &yaml_bytes,
        TextForm::Yaml,
        Some("rAdjustParam"),
        Some(Layout::Pc),
        no_pixels,
    );
    assert!(yaml_report.valid, "{yaml_report:?}");
    assert_eq!(
        yaml_report.bytes.as_deref(),
        Some(adjust_param(3.25).as_slice())
    );
}

#[test]
fn validate_document_reports_json_pointer_and_class_errors() {
    let mut doc: serde_json::Value =
        serde_json::from_slice(&adjust_param_json(1.5)).expect("valid json");
    doc["data"]["tbl2"]["adjust_param"]["V256"]["records"][0]["param"] = json!("not-a-float");
    let bad = serde_json::to_vec(&doc).expect("json encodes");
    let report = validate_document(&bad, TextForm::Json, Some("rAdjustParam"), None, no_pixels);
    assert!(!report.valid);
    assert_eq!(report.errors.len(), 1);
    assert_eq!(
        report.errors[0].pointer.as_deref(),
        Some("/data/tbl2/adjust_param/V256/records/0/param")
    );

    let wrong_class = validate_document(
        &adjust_param_json(1.5),
        TextForm::Json,
        Some("rMaterial"),
        None,
        no_pixels,
    );
    assert!(!wrong_class.valid);
    assert_eq!(wrong_class.errors[0].pointer.as_deref(), Some("/class"));

    let unknown_class = json!({
        "class": "rDoesNotExist",
        "layout": "pc",
        "build": null,
        "data": { "tbl2": { "adjust_param": { "V256": { "head": null, "records": [] } } } }
    });
    let unknown_report = validate_document(
        &serde_json::to_vec(&unknown_class).expect("json"),
        TextForm::Json,
        None,
        None,
        no_pixels,
    );
    assert!(!unknown_report.valid);
    assert_eq!(unknown_report.errors[0].pointer.as_deref(), Some("/class"));
}

#[test]
fn judge_covers_document_model_and_texture_tolerances() {
    let tolerances = Tolerances::default();
    let ok_doc = judge(&tolerances, &Measured::Document { identical: true });
    assert_eq!(ok_doc.kind, "document");
    assert_eq!(ok_doc.summary, "identical");
    assert!(ok_doc.exceeded.is_none());
    assert!(
        judge(&tolerances, &Measured::Document { identical: false })
            .exceeded
            .is_some()
    );
    assert!(
        judge(
            &tolerances,
            &Measured::Model(model::Distance {
                primitives: 1,
                vertices: 3,
                largest: 0.005,
            }),
        )
        .exceeded
        .is_none()
    );
    let model_past = judge(
        &tolerances,
        &Measured::Model(model::Distance {
            primitives: 1,
            vertices: 3,
            largest: 0.5,
        }),
    );
    assert!(
        model_past
            .exceeded
            .as_deref()
            .is_some_and(|s| s.contains("--position-tolerance"))
    );
    assert!(
        judge(
            &tolerances,
            &Measured::Model(model::Distance {
                primitives: 0,
                vertices: 0,
                largest: 0.0,
            }),
        )
        .exceeded
        .is_some()
    );
    let tex_past = judge(
        &tolerances,
        &Measured::Texture(TextureDistance {
            texels: 16,
            differing: 1,
            largest: 40,
        }),
    );
    assert!(
        tex_past
            .exceeded
            .as_deref()
            .is_some_and(|s| s.contains("--texel-tolerance"))
    );
    let rt = measure_document_round_trip("rAdjustParam", &adjust_param(1.0), Layout::Pc)
        .expect("round trip measures");
    assert!(matches!(rt, Measured::Document { identical: true }));
}

#[test]
fn judge_covers_motion_and_camera_tolerances() {
    let tolerances = Tolerances::default();
    let motion_rot = judge(
        &tolerances,
        &Measured::Motion(motion::Distance {
            animations: 1,
            channels: 2,
            rotation: 2.0,
            translation: 0.0,
        }),
    );
    assert!(
        motion_rot
            .exceeded
            .as_deref()
            .is_some_and(|s| s.contains("--rotation-tolerance"))
    );
    let camera_shift = judge(
        &tolerances,
        &Measured::Camera(motion::Distance {
            animations: 1,
            channels: 2,
            rotation: 0.0,
            translation: 1.0,
        }),
    );
    assert_eq!(camera_shift.kind, "camera");
    assert!(
        camera_shift
            .exceeded
            .as_deref()
            .is_some_and(|s| s.contains("--translation-tolerance"))
    );
}

#[test]
fn json_diff_and_document_diff_report_field_changes() {
    let before = json!({
        "class": "rAdjustParam",
        "enriched": { "ignored": "before" },
        "data": {
            "a": 1,
            "b": [10, 20],
            "removed": true,
            "nested~slash/key": "old"
        }
    });
    let after = json!({
        "class": "rAdjustParam",
        "enriched": { "ignored": "after" },
        "data": {
            "a": 2,
            "b": [10, 25, 30],
            "added": "hi",
            "nested~slash/key": "new"
        }
    });
    let changes = json_diff_document(&before, &after);
    assert_eq!(changes.len(), 6);
    assert!(changes.iter().any(|c| c.pointer == "/data/a"
        && matches!(&c.kind, ChangeKind::Changed { before, after } if before == &json!(1) && after == &json!(2))));
    assert!(changes.iter().any(|c| c.pointer == "/data/b/1"));
    assert!(
        changes
            .iter()
            .any(|c| c.pointer == "/data/b/2" && matches!(c.kind, ChangeKind::Added { .. }))
    );
    assert!(
        changes
            .iter()
            .any(|c| c.pointer == "/data/removed" && matches!(c.kind, ChangeKind::Removed { .. }))
    );
    assert!(
        changes
            .iter()
            .any(|c| c.pointer == "/data/added" && matches!(c.kind, ChangeKind::Added { .. }))
    );
    assert!(
        changes
            .iter()
            .any(|c| c.pointer == "/data/nested~0slash~1key")
    );
    for change in &changes {
        assert_ne!(change.summary(), "");
    }

    assert_eq!(json_diff(&json!(1), &json!(1)), Vec::new());
    assert_eq!(
        json_diff(&json!(1), &json!(2)),
        vec![FieldChange {
            pointer: "/".to_owned(),
            kind: ChangeKind::Changed {
                before: json!(1),
                after: json!(2),
            },
        }]
    );

    let doc_changes = diff_document_bytes(
        &ResourceId::AdjustParam.info(),
        &adjust_param(1.5),
        &adjust_param(4.5),
        Layout::Pc,
    )
    .expect("document bytes diff");
    assert_eq!(doc_changes.len(), 1);
    assert_eq!(
        doc_changes[0].pointer,
        "/data/tbl2/adjust_param/V256/records/0/param"
    );
    assert_eq!(
        normalize_entry_name("\\param\\adjust.ajp"),
        "param/adjust.ajp"
    );
}

#[test]
fn references_detects_missing_and_present_added_resources() {
    let tex_id = type_id_of_class("rTexture").expect("rTexture id");
    let mrl_id = type_id_of_class("rMaterial").expect("rMaterial id");
    let base_mrl = material_file(&[(tex_id, "obj\\m01\\existing")]);
    let missing_mrl = material_file(&[
        (tex_id, "obj\\m01\\existing"),
        (tex_id, "obj\\m01\\missing_tex"),
    ]);
    let present_mrl =
        material_file(&[(tex_id, "obj\\m01\\existing"), (tex_id, "obj\\m01\\second")]);

    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    };
    let arc_bytes = synthetic_archive(&[
        ("obj\\m01\\existing", tex_id, texture()),
        ("obj\\m01\\second", tex_id, texture()),
    ]);
    let source = MemorySource::new(
        build,
        [(
            ddon_client::index::SourceName::Archive("obj/m01.arc".to_owned()),
            arc_bytes,
        )],
    );
    let cipher = cipher();
    let index = ArchiveIndex::build(
        &source,
        &[ddon_client::index::SourceName::Archive(
            "obj/m01.arc".to_owned(),
        )],
        &cipher,
        build,
    );
    let resolver = Resolver {
        native: Some(&source),
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some("obj/m01.arc"),
        }),
        ..Resolver::default()
    };
    let reading = Reading {
        layout: Layout::Pc,
        effect: None,
        objects: None,
    };

    let compared_missing = ComparedEntry {
        type_id: mrl_id,
        path: "obj\\m01\\m01",
        client: &base_mrl,
        built: &missing_mrl,
    };
    assert_eq!(added_references(&compared_missing).expect("added").len(), 1);
    let missing = missing_references(&compared_missing, &resolver, &reading).expect("check");
    assert_eq!(missing.len(), 1);
    assert!(missing[0].format_message().contains("missing_tex"));

    let compared_present = ComparedEntry {
        type_id: mrl_id,
        path: "obj\\m01\\m01",
        client: &base_mrl,
        built: &present_mrl,
    };
    let none_missing = missing_references(&compared_present, &resolver, &reading).expect("check");
    assert_eq!(none_missing.len(), 0);

    let no_refs = ComparedEntry {
        type_id: ADJUST_PARAM_ID,
        path: "param\\adjust",
        client: &adjust_param(1.0),
        built: &adjust_param(2.0),
    };
    assert_eq!(added_references(&no_refs).expect("none").len(), 0);
}

#[test]
fn archive_patch_and_verify_enforces_sha256_and_unchanged_entries() {
    let base_a = adjust_param(1.5);
    let base_b = adjust_param(9.0);
    let edited_a = adjust_param(3.0);
    let arc_bytes = synthetic_archive(&[
        ("param\\a", ADJUST_PARAM_ID, base_a.clone()),
        ("param\\b", ADJUST_PARAM_ID, base_b.clone()),
    ]);
    let cipher = cipher();

    let patched = build_and_verify_archive(
        &arc_bytes,
        &[EntryPatch {
            entry: "param/a.ajp",
            expected_base_sha256: &sha256_hex(&base_a),
            new_bytes: &edited_a,
        }],
        &cipher,
        Layout::Pc,
    )
    .expect("patch builds and verifies");
    assert_eq!(patched.replaced, 1);
    assert_eq!(patched.total_entries, 2);

    let built = read_resource_archive(&patched.bytes, &cipher).expect("built reads");
    let client = read_resource_archive(&arc_bytes, &cipher).expect("client reads");
    assert_eq!(verify_read_back(&built, Layout::Pc).findings.len(), 0);
    let named: BTreeSet<(String, u32)> = [entry_key(&client.entries[0])].into_iter().collect();
    let unchanged = verify_unchanged(&built, &client, &named);
    assert_eq!(unchanged.same, 1);
    assert_eq!(unchanged.total, 1);
    assert_eq!(unchanged.findings.len(), 0);

    // Wrong SHA-256 must fail atomically.
    let wrong_sha = patch_archive(
        &arc_bytes,
        &[EntryPatch {
            entry: "param/a.ajp",
            expected_base_sha256: "0000",
            new_bytes: &edited_a,
        }],
        &cipher,
    );
    assert!(wrong_sha.is_err());

    // Duplicate entry target must fail.
    let dup = patch_archive(
        &arc_bytes,
        &[
            EntryPatch {
                entry: "param/a.ajp",
                expected_base_sha256: &sha256_hex(&base_a),
                new_bytes: &edited_a,
            },
            EntryPatch {
                entry: "param\\a.ajp",
                expected_base_sha256: &sha256_hex(&base_a),
                new_bytes: &edited_a,
            },
        ],
        &cipher,
    );
    assert!(dup.is_err());

    // ARCS id list must be refused.
    let arcs = Archive::Ids(IdList {
        version: 1,
        ids: vec![1, 2],
    })
    .write(&cipher)
    .expect("arcs writes");
    assert!(read_resource_archive(&arcs, &cipher).is_err());
}

#[test]
fn mod_manifest_helpers_group_and_round_trip() {
    let manifest = ModManifest {
        client: "02030004".to_owned(),
        files: vec![
            ModFile {
                document: "a.json".to_owned(),
                sidecar: None,
                archive: "obj/m01.arc".to_owned(),
                entry: "param/a.ajp".to_owned(),
                base_sha256: sha256_hex(b"a"),
            },
            ModFile {
                document: "b.json".to_owned(),
                sidecar: None,
                archive: "obj/m01.arc".to_owned(),
                entry: "param/b.ajp".to_owned(),
                base_sha256: sha256_hex(b"b"),
            },
        ],
    };
    assert_eq!(
        manifest.by_archive().get("obj/m01.arc").map(Vec::len),
        Some(2)
    );
    let text = manifest.to_json_pretty().expect("serializes");
    assert!(text.ends_with('\n'));
    let parsed = ModManifest::from_json_slice(text.as_bytes()).expect("parses");
    assert_eq!(parsed, manifest);
}

#[rstest]
#[case::parent_entry("obj/pack.arc", "../../outside/evil.ajp")]
#[case::parent_archive("../evil.arc", "param/adjust.ajp")]
#[case::rooted_entry("obj/pack.arc", "/etc/passwd")]
#[case::backslash_rooted("obj/pack.arc", "\\Windows\\evil.ajp")]
#[case::drive_prefix("obj/pack.arc", "C:evil.ajp")]
#[case::drive_abs("obj/pack.arc", "C:\\evil.ajp")]
#[case::empty_entry("obj/pack.arc", "")]
fn export_mod_document_entry_rejects_escaping_paths(#[case] archive: &str, #[case] entry: &str) {
    let bytes = adjust_param(1.5);
    let err = export_mod_document_entry(
        archive,
        entry,
        "rAdjustParam",
        &sha256_hex(&bytes),
        &bytes,
        Layout::Pc,
        TextForm::Json,
    )
    .expect_err("escaping path must be refused");
    assert!(err.to_string().contains("invalid"), "{err}");
}
