//! A texture's lookup over a fake client folder of two synthetic archives and a loose folder:
//! the route each class of path takes and the outcome the sidecar records.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::model::TextureOrigin;
use ddon_client::deps::ResourceKey;
use ddon_client::container::{Archive, Cipher, Ciphering, Entry, EntryName, ResourceArchive};
use ddon_client_fs::{ArchiveIndex, ClientArchives, Resolver};
use rstest::rstest;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

const TEXTURE: u32 = 0x241f_5deb;
const RENDER_TARGET: u32 = 0x7808_ea10;
const MODEL: u32 = 0x58a1_5856;

fn cipher() -> Cipher {
    Cipher::pc().expect("the PC key suits Blowfish")
}

fn archive(ciphering: Ciphering, entries: &[(&str, u32, &[u8])]) -> Vec<u8> {
    let mut archive = ResourceArchive::new(ciphering);
    for &(path, type_id, data) in entries {
        let name = EntryName {
            path,
            type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, data).expect("the entry compresses"));
    }
    archive.relayout().expect("the archive lays out");
    Archive::Resources(archive)
        .write(&cipher())
        .expect("the archive writes")
}

/// The client's two archives: the model's own (ARCC) and a common one (ARC).
fn archives() -> BTreeMap<PathBuf, Vec<u8>> {
    BTreeMap::from([
        (
            PathBuf::from("em/em01.arc"),
            archive(
                Ciphering::Blowfish,
                &[
                    ("em\\own_BM", TEXTURE, b"own"),
                    ("common\\shared_BM", TEXTURE, b"same"),
                    ("common\\differs_BM", TEXTURE, b"em's copy"),
                    ("scr\\sky\\Cube_CM", RENDER_TARGET, b"target"),
                ],
            ),
        ),
        (
            PathBuf::from("game_common.arc"),
            archive(
                Ciphering::Plain,
                &[
                    ("common\\only_BM", TEXTURE, b"only here"),
                    ("common\\shared_BM", TEXTURE, b"same"),
                    ("common\\differs_BM", TEXTURE, b"common's copy"),
                    ("common\\a_model", MODEL, b"model"),
                    ("loose\\edited_BM", TEXTURE, b"archived"),
                ],
            ),
        ),
    ])
}

fn read(
    files: &BTreeMap<PathBuf, Vec<u8>>,
    path: &Path,
    offset: u64,
    len: usize,
) -> io::Result<Vec<u8>> {
    let bytes = files
        .get(path)
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let start = usize::try_from(offset).map_or(bytes.len(), |start| start.min(bytes.len()));
    Ok(bytes[start..start.saturating_add(len).min(bytes.len())].to_vec())
}

/// The lookup of `path` with `own` as the model's archive and a loose folder holding
/// `loose/edited_BM.tex`; with `client` false, the loose folder alone.
fn lookup(
    path: &str,
    own: Option<&str>,
    client: bool,
) -> (Option<TextureOrigin>, Result<Vec<u8>, String>) {
    let folder = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir_all(folder.path().join("loose")).expect("the folder is made");
    std::fs::write(folder.path().join("loose/edited_BM.tex"), b"edited").expect("the file writes");
    let files = archives();
    let reader = |path: &Path, offset: u64, len: usize| read(&files, path, offset, len);
    let paths: Vec<PathBuf> = files.keys().cloned().collect();
    let cipher = cipher();
    let index = ArchiveIndex::build(&paths, &reader, &cipher);
    let routes = Resolver {
        roots: vec![folder.path().to_path_buf()],
        archives: client.then(|| ClientArchives {
            index: &index,
            read: &reader,
            cipher: &cipher,
            own: own.map(Path::new),
        }),
        ..Resolver::default()
    };
    let key = ResourceKey::of_class("rTexture", path).expect("rTexture has a DTI id");
    let found = routes.lookup(&key);
    let located = shown(routes.locate(&key));
    let origin = found.origin.map(shown);
    let without_differing = origin.clone().map(|origin| match origin {
        TextureOrigin::Indexed {
            archive, record, ..
        } => TextureOrigin::Indexed {
            archive,
            record,
            differing: Vec::new(),
        },
        other => other,
    });
    assert_eq!(
        Some(located),
        without_differing,
        "locate finds what lookup finds"
    );
    (origin, found.bytes)
}

/// `origin` with the temporary folder's paths left out.
fn shown(origin: TextureOrigin) -> TextureOrigin {
    match origin {
        TextureOrigin::Loose { .. } => TextureOrigin::Loose {
            file: "<loose>".to_owned(),
        },
        TextureOrigin::Absent { tried, held_as } => TextureOrigin::Absent {
            tried: tried
                .into_iter()
                .map(|route| {
                    if route.starts_with("loose files under") {
                        "<loose>".to_owned()
                    } else {
                        route
                    }
                })
                .collect(),
            held_as,
        },
        other => other,
    }
}

fn in_own(record: usize) -> TextureOrigin {
    TextureOrigin::OwnArchive {
        archive: "em/em01.arc".to_owned(),
        record,
    }
}

fn indexed(archive: &str, record: usize, differing: &[&str]) -> TextureOrigin {
    TextureOrigin::Indexed {
        archive: archive.to_owned(),
        record,
        differing: differing
            .iter()
            .map(|&archive| archive.to_owned())
            .collect(),
    }
}

#[rstest]
#[case::in_the_own_archive("em\\own_BM", Some("em/em01.arc"), in_own(0), Some("own"))]
#[case::only_in_another("common\\only_BM", Some("em/em01.arc"), indexed("game_common.arc", 0, &[]), Some("only here"))]
#[case::in_two_the_own_first(
    "common\\differs_BM",
    Some("em/em01.arc"),
    in_own(2),
    Some("em's copy")
)]
#[case::in_two_sorted_order_differing("common\\differs_BM", None, indexed("em/em01.arc", 2, &["game_common.arc"]), Some("em's copy"))]
#[case::in_two_sorted_order_the_same("common\\shared_BM", None, indexed("em/em01.arc", 1, &[]), Some("same"))]
#[case::a_render_target("scr\\sky\\Cube_CM", Some("em/em01.arc"), TextureOrigin::RunTimeOnly { holder: "em/em01.arc".to_owned() }, None)]
#[case::held_as_another_class(
    "common\\a_model",
    None,
    TextureOrigin::Absent {
        tried: vec!["<loose>".to_owned(), "the index of 2 archives".to_owned()],
        held_as: vec!["rModel".to_owned()],
    },
    None
)]
#[case::nowhere(
    "common\\absent_BM",
    Some("em/em01.arc"),
    TextureOrigin::Absent {
        tried: vec![
            "<loose>".to_owned(),
            "the model's archive em/em01.arc".to_owned(),
            "the index of 2 archives".to_owned(),
        ],
        held_as: Vec::new(),
    },
    None
)]
#[case::a_loose_file_wins("loose\\edited_BM", Some("em/em01.arc"), TextureOrigin::Loose { file: "<loose>".to_owned() }, Some("edited"))]
fn each_path_takes_its_route(
    #[case] path: &str,
    #[case] own: Option<&str>,
    #[case] origin: TextureOrigin,
    #[case] content: Option<&str>,
) {
    let (found, bytes) = lookup(path, own, true);
    assert_eq!(found, Some(origin));
    assert_eq!(
        bytes.ok(),
        content.map(|content| content.as_bytes().to_vec())
    );
}

#[rstest]
#[case::archived("common\\only_BM", None)]
#[case::loose("loose\\edited_BM", Some("edited"))]
fn without_the_client_only_loose_files_are_found(
    #[case] path: &str,
    #[case] content: Option<&str>,
) {
    let (origin, bytes) = lookup(path, None, false);
    assert_eq!(
        bytes.as_ref().ok(),
        content.map(|content| content.as_bytes().to_vec()).as_ref()
    );
    if content.is_none() {
        assert_eq!(
            origin,
            Some(TextureOrigin::Absent {
                tried: vec!["<loose>".to_owned()],
                held_as: Vec::new()
            })
        );
        assert!(bytes.is_err_and(|why| why.starts_with("no common\\only_BM.tex in")));
    }
}

#[rstest]
#[case::an_old_sidecar_without_a_route(
    r#"{"slot":"tAlbedoMap","path":"a","file":null,"missing":"gone"}"#,
    None
)]
#[case::a_run_time_route(
    r#"{"slot":"tAlbedoMap","path":"a","file":null,"missing":"gone","origin":{"route":"run_time_only","holder":"x.arc"}}"#,
    Some(TextureOrigin::RunTimeOnly { holder: "x.arc".to_owned() })
)]
fn a_texture_s_route_is_optional_in_the_sidecar(
    #[case] json: &str,
    #[case] origin: Option<TextureOrigin>,
) {
    let map: ddon_cli::model::TextureMap = serde_json::from_str(json).expect("the map reads");
    assert_eq!(map.origin, origin);
    assert_eq!(serde_json::to_string(&map).expect("the map writes"), json);
}
