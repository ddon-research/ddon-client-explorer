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
