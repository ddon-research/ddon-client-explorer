//! The tree's records and filters, and its rows with folders open and closed.

use crate::common::synthetic;
use ddon_client::container::Cipher;
use ddon_gui::tree::{Filter, Folders, Row, Tree};
use rstest::rstest;
use std::collections::BTreeSet;

fn tree() -> Tree {
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    Tree::of(&synthetic().source().index(&cipher))
}

fn filter(class: Option<&str>, archive: Option<&str>, glob: &str, text: &str) -> Filter {
    Filter {
        class: class.map(str::to_owned),
        archive: archive.map(str::to_owned),
        glob: glob.to_owned(),
        text: text.to_owned(),
    }
}

#[rstest]
#[case::none(filter(None, None, "", ""), &["obj/m01/m01.mrl", "obj/m01/m01_BM.tex", "obj/m01/m01_NM.tex", "stage/st01/sky.tex"])]
#[case::a_class(filter(Some("rMaterial"), None, "", ""), &["obj/m01/m01.mrl"])]
#[case::an_archive(filter(None, Some("stage/st01.arc"), "", ""), &["stage/st01/sky.tex"])]
#[case::a_glob(filter(None, None, "obj/**/*_?M.tex", ""), &["obj/m01/m01_BM.tex", "obj/m01/m01_NM.tex"])]
#[case::text_in_any_case(filter(None, None, "", "_bm"), &["obj/m01/m01_BM.tex"])]
#[case::the_four_combined(filter(Some("rTexture"), Some("obj/m01.arc"), "obj/**", "nm"), &["obj/m01/m01_NM.tex"])]
#[case::nothing_matches(filter(None, None, "", "no such path"), &[])]
#[case::an_archive_the_tree_does_not_hold(filter(None, Some("other.arc"), "", ""), &[])]
#[case::a_skipped_extension(filter(None, None, "**/*.arc", ""), &[])]
fn a_filter_keeps_the_records_it_names(#[case] filter: Filter, #[case] kept: &[&str]) {
    let tree = tree();
    let matching = tree.matching(&filter).expect("the glob parses");
    let paths: Vec<String> = matching
        .iter()
        .map(|&at| tree.entries[at].slashed())
        .collect();
    assert_eq!(paths, kept);
}

#[test]
fn the_records_with_no_class_are_counted_by_extension() {
    let tree = tree();
    assert_eq!(tree.skipped.get("arc"), Some(&1));
    assert_eq!(tree.entries.len(), 4);
    assert_eq!(tree.archives, ["obj/m01.arc", "stage/st01.arc"]);
    assert_eq!(tree.classes(), ["rMaterial", "rTexture"]);
}

#[test]
fn a_glob_that_does_not_parse_is_refused() {
    let tree = tree();
    assert!(tree.matching(&filter(None, None, "obj/[", "")).is_err());
}

#[rstest]
#[case::every_folder_closed(&[], &["obj"])]
#[case::one_folder_open(&["obj"], &["obj", "obj\\m01"])]
#[case::its_folder_open(&["obj", "obj\\m01"], &["obj", "obj\\m01", "m01.mrl", "m01_BM.tex", "m01_NM.tex"])]
#[case::a_folder_under_a_closed_one(&["obj\\m01"], &["obj"])]
fn folders_open_and_close(#[case] open: &[&str], #[case] rows: &[&str]) {
    let tree = tree();
    let only_obj = tree
        .matching(&filter(None, Some("obj/m01.arc"), "", ""))
        .expect("the glob parses");
    let open: BTreeSet<String> = open.iter().map(|path| (*path).to_owned()).collect();
    let shown: Vec<String> = tree
        .rows(&only_obj, &Folders::Open(open))
        .iter()
        .map(|row| match row {
            Row::Folder { path, .. } => path.clone(),
            Row::Entry { entry, .. } => tree.entries[*entry].name(),
        })
        .collect();
    assert_eq!(shown, rows);
}

#[test]
fn every_folder_opens_for_a_filter() {
    let tree = tree();
    let all: Vec<usize> = (0..tree.entries.len()).collect();
    let rows = tree.rows(&all, &Folders::AllOpen);
    assert_eq!(rows.len(), 4 + 4, "four folders and four records");
}

#[test]
fn tree_of_matches_tree_entries_order_and_skipped_counts() {
    use ddon_client::dti::type_id_of_class;
    use ddon_client::index::SourceName;
    use ddon_client::source::MemorySource;
    use ddon_client::{BuildNumber, ClientBuild, Platform};
    use ddon_client_test::fixture::archive::{ArchiveEntry, archive_of, texture};

    let tex_id = type_id_of_class("rTexture").expect("rTexture");
    let arc_a = archive_of(&[
        ArchiveEntry {
            path: "obj\\Same",
            class: "rTexture",
            bytes: texture(),
        },
        ArchiveEntry {
            path: "obj\\same",
            class: "rTexture",
            bytes: texture(),
        },
        ArchiveEntry {
            path: "obj\\skip_arc",
            class: "rArchive",
            bytes: vec![0; 4],
        },
        ArchiveEntry {
            path: "obj\\skip_arc_2",
            class: "rArchive",
            bytes: vec![0; 4],
        },
    ]);
    let arc_b = archive_of(&[
        ArchiveEntry {
            path: "obj\\same",
            class: "rTexture",
            bytes: texture(),
        },
        ArchiveEntry {
            path: "obj\\Alpha",
            class: "rTexture",
            bytes: texture(),
        },
    ]);
    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    };
    let source = MemorySource::new(
        build,
        [
            (SourceName::Archive("a.arc".to_owned()), arc_a),
            (SourceName::Archive("b.arc".to_owned()), arc_b),
            (SourceName::Loose("loose/extra.tex".to_owned()), texture()),
        ],
    );
    let cipher = Cipher::pc().expect("cipher");
    let index = source.index(&cipher);
    let tree = Tree::of(&index);
    let raw = index.tree_entries();

    assert_eq!(tree.archives, ["a.arc", "b.arc"]);
    assert_eq!(tree.skipped, raw.skipped);
    assert_eq!(tree.entries.len(), raw.kept.len() + 1);
    assert_eq!(
        tree.entries
            .iter()
            .map(|e| (&e.path, e.extension.as_str(), e.archive))
            .collect::<Vec<_>>(),
        [
            (&"loose\\extra".to_owned(), "tex", None),
            (&"obj\\Alpha".to_owned(), "tex", Some(1)),
            (&"obj\\Same".to_owned(), "tex", Some(0)),
            (&"obj\\same".to_owned(), "tex", Some(0)),
            (&"obj\\same".to_owned(), "tex", Some(1)),
        ]
    );
    for holder in raw.kept {
        let archive = index.archive_of(holder);
        let at = tree
            .record(archive, holder.record)
            .expect("record lookup finds kept entry");
        assert_eq!(tree.entries[at].type_id, tex_id);
    }
    let loose_at = tree.loose("loose/extra.tex").expect("loose lookup");
    assert_eq!(tree.entries[loose_at].archive, None);
}

#[test]
fn tree_record_loose_and_filter_normalize_case_and_separators() {
    use ddon_client::index::SourceName;
    use ddon_client::source::MemorySource;
    use ddon_client::{BuildNumber, ClientBuild, Platform};
    use ddon_client_test::fixture::archive::{ArchiveEntry, archive_of, texture};

    let arc_a = archive_of(&[ArchiveEntry {
        path: "obj\\Same",
        class: "rTexture",
        bytes: texture(),
    }]);
    let arc_b = archive_of(&[ArchiveEntry {
        path: "obj\\Alpha",
        class: "rTexture",
        bytes: texture(),
    }]);
    let build = ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(2_030_004),
    };
    let source = MemorySource::new(
        build,
        [
            (SourceName::Archive("a.arc".to_owned()), arc_a),
            (SourceName::Archive("b.arc".to_owned()), arc_b),
            (SourceName::Loose("loose/extra.tex".to_owned()), texture()),
        ],
    );
    let cipher = Cipher::pc().expect("cipher");
    let tree = Tree::of(&source.index(&cipher));
    assert_eq!(tree.record("A.ARC", 0), tree.record("a.arc", 0));
    assert_eq!(tree.record("sub\\a.arc", 0), None);
    let loose_at = tree.loose("loose/extra.tex").expect("loose");
    assert_eq!(tree.loose("LOOSE\\EXTRA.TEX"), Some(loose_at));
    assert_eq!(
        tree.loose("D:\\DDON\\nativePC\\LOOSE\\EXTRA.TEX"),
        Some(loose_at)
    );
    let filtered = tree
        .matching(&filter(None, Some("B.ARC"), "", ""))
        .expect("glob");
    assert_eq!(filtered.len(), 1);
}

fn deps_test_client() -> ddon_client_test::client::SyntheticClient {
    use ddon_client::core::Resource;
    use ddon_client::dti::type_id_of_class;
    use ddon_client::shader::{CBUFFER, Shader};
    use ddon_client::{BuildNumber, Layout};
    use ddon_client_test::client::SyntheticClient;
    use ddon_client_test::fixture::archive::{ArchiveEntry, material_file, texture};
    use ddon_client_test::fixture::model::{effect, element, extra};
    use ddon_client_test::fixture::stage::{Collision, files as stage_files};

    let ex = extra(
        vec![element(
            "TexCoord",
            0,
            ddon_client::model::vertex::Format::F32,
            2,
            12,
        )],
        &[0; 8],
    );
    let mut eff = effect(&ex);
    if let Some(Some(obj)) = eff.objects.get_mut(2) {
        obj.kind = CBUFFER;
    }
    let mfx = Shader::V33(eff).write(Layout::Pc).expect("mfx");
    let tex_id = type_id_of_class("rTexture").expect("rTexture");
    let mrl_a = material_file(&[(tex_id, "obj\\m01\\a_only")]);
    let mrl_b = material_file(&[(tex_id, "obj\\m01\\shared_tex")]);
    let mut client = SyntheticClient::pc(BuildNumber::new(2_030_004))
        .loose("usershader/DDOShaderPackage.mfx", mfx)
        .archive(
            "arc_a.arc",
            &[
                ArchiveEntry {
                    path: "obj\\m01\\shared",
                    class: "rMaterial",
                    bytes: mrl_a,
                },
                ArchiveEntry {
                    path: "obj\\m01\\shared_tex",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        )
        .archive(
            "arc_b.arc",
            &[
                ArchiveEntry {
                    path: "obj\\m01\\shared",
                    class: "rMaterial",
                    bytes: mrl_b,
                },
                ArchiveEntry {
                    path: "obj\\m01\\shared_tex",
                    class: "rTexture",
                    bytes: texture(),
                },
            ],
        );
    for (name, bytes) in stage_files(Collision::None).archives {
        client = client.archive_bytes(name, bytes);
    }
    client
}

#[test]
fn dependencies_tab_uses_own_effect_and_om_param_table() {
    use crate::common::{at_once, client_of, no_repaint};
    use ddon_client::core::Resource;
    use ddon_client::deps::Edge;
    use ddon_client::resolve::Origin;
    use ddon_client_fs::VersionList;
    use ddon_gui::state::State;

    let mut state = State::new(at_once(), no_repaint()).expect("cipher");
    state.open(client_of(
        std::sync::Arc::new(deps_test_client().source()),
        VersionList::Absent,
        None,
    ));
    state.receive();

    let mrl_b_idx = state
        .tree
        .entries
        .iter()
        .position(|e| {
            e.slashed() == "obj/m01/shared.mrl"
                && e.archive
                    .and_then(|a| state.tree.archives.get(a))
                    .is_some_and(|a| a == "arc_b.arc")
        })
        .expect("arc_b material");
    state.select(mrl_b_idx);
    state.receive();
    let deps = state.dependencies.as_ref().expect("dependencies");
    assert!(matches!(
        &deps.node.origin,
        Origin::OwnArchive { archive, .. } if archive == "arc_b.arc"
    ));
    let children = deps
        .children
        .as_ref()
        .expect("expanded")
        .as_ref()
        .expect("children");
    assert_eq!(children.len(), 1);
    assert!(matches!(
        &children[0].node.edge,
        Some(Edge::Texture { slot }) if slot == "tAlbedoMap"
    ));
    assert!(matches!(
        &children[0].node.origin,
        Origin::OwnArchive { archive, .. } if archive == "arc_b.arc"
    ));

    let lot_idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.class == ddon_client::stage_layout::StageLayout::CLASS)
        .expect("stage layout");
    state.select(lot_idx);
    state.receive();
    let lot_children = state
        .dependencies
        .as_ref()
        .expect("deps")
        .children
        .as_ref()
        .expect("expanded")
        .as_ref()
        .expect("children");
    let unit_pos = lot_children
        .iter()
        .position(|c| matches!(c.node.edge, Some(Edge::LayoutUnit { id: 1 })))
        .expect("LayoutUnit 1");
    state.expand(&[unit_pos]);
    state.receive();
    let unit = &state
        .dependencies
        .as_ref()
        .expect("deps")
        .children
        .as_ref()
        .expect("root children")
        .as_ref()
        .expect("ok")[unit_pos];
    let om_children = unit
        .children
        .as_ref()
        .expect("unit expanded")
        .as_ref()
        .expect("expanded without NoTable");
    assert_ne!(om_children.len(), 0);
}

#[test]
fn stage_scene_build_prefers_own_for_resource_key_id() {
    use ddon_client::BuildNumber;
    use ddon_client::deps::ResourceKey;
    use ddon_client_test::client::SyntheticClient;
    use ddon_client_test::fixture::archive::ArchiveEntry;
    use ddon_client_test::fixture::stage::{Collision, MODEL, OBJECT_MODEL, files as stage_files};

    let om_id = ddon_client::dti::ResPathId::of(MODEL, OBJECT_MODEL.as_bytes());
    let mut dup_client = SyntheticClient::pc(BuildNumber::new(2_030_004));
    for (name, bytes) in stage_files(Collision::None).archives {
        dup_client = dup_client.archive_bytes(name, bytes);
    }
    for (name, bytes) in stage_files(Collision::None).loose {
        dup_client = dup_client.loose(name, bytes);
    }
    dup_client = dup_client.archive(
        "a_first_invalid.arc",
        &[ArchiveEntry {
            path: OBJECT_MODEL,
            class: "rModel",
            bytes: b"bad".to_vec(),
        }],
    );
    let (dup_records, _) = crate::common::records_of(&dup_client);
    let effect = ddon_gui::model3d::effect(&dup_records).expect("effect");
    let file = ddon_gui::stage_scene::StageFile::new(
        ddon_export::stage::Layer::Objects,
        ResourceKey::Id(om_id),
        None,
    );
    let built = ddon_gui::stage_scene::build(&dup_records, "om/om000001.arc", Some(&effect), &file);
    assert!(
        built.is_ok(),
        "own archive should beat a_first_invalid.arc: {built:?}"
    );
}

#[test]
fn objects_and_same_archive_normalize_mixed_case_and_separators() {
    use ddon_client::core::Resource;
    use ddon_client::gui_message::{GuiMessage, Package};
    use ddon_client::{Layout, Text};
    use ddon_client_test::client::SyntheticClient;
    use ddon_client_test::fixture::archive::ArchiveEntry;
    use ddon_gui::objects::{self, Kind, archived::same_archive};

    assert!(same_archive("Stage\\ST01.ARC", "stage/st01"));
    assert!(same_archive("quest/Q00000001.Arc", "QUEST\\q00000001.arc"));

    let msg = GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("Test"),
        hash_table: None,
        indices: Vec::new(),
        messages: vec![Text::from("Hello")],
    })
    .write(Layout::Pc)
    .expect("gmd");
    let client = SyntheticClient::pc(None)
        .archive(
            "Event/ST0100/ST0100EV010.ARC",
            &[ArchiveEntry {
                path: "UI\\00_MESSAGE\\EVENT\\ST0100\\EV010",
                class: "rGUIMessage",
                bytes: msg.clone(),
            }],
        )
        .archive(
            "NPC/N0005.ARC",
            &[ArchiveEntry {
                path: "UI\\00_MESSAGE\\NPC\\BASE\\N0005",
                class: "rGUIMessage",
                bytes: msg,
            }],
        );
    let (records, tree) = crate::common::records_of(&client);
    let cat = objects::catalogue(&records, &tree);
    let dlg = cat
        .objects
        .iter()
        .find(|o| o.kind == Kind::Dialog && o.id.eq_ignore_ascii_case("N0005"))
        .expect("dialog N0005 found despite uppercase path");
    let dlg_files = objects::files(&records, &tree, dlg).expect("dialog files");
    assert_ne!(dlg_files.files.len(), 0);
    let ev_obj = objects::Object::new(
        Kind::Event,
        "st0100ev010".to_owned(),
        String::new(),
        String::new(),
    );
    let ev_files = objects::files(&records, &tree, &ev_obj).expect("event files");
    assert_ne!(ev_files.files.len(), 0);
}
