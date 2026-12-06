//! `verify` of a client folder: the native folder, or its `rom` folder, walks `rom` and the
//! folders beside it, so a class file beside `rom` counts in its class's line and a file there
//! no class reads is listed as unread; a folder under `rom` walks that folder alone.

use ddon_cli::{Context, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::xfs::{AiFsm, Class, Xfs, XfsFile};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::io;
use std::path::{Path, PathBuf};

const NATIVE: &str = "D:/client";
const ROM: &str = "D:/client/rom";
const UNDER_ROM: &str = "D:/client/rom/em";

/// The fake client: an XFS file in `rom`, one in `sound` beside it, and a video no class reads.
fn fake_walk(root: &Path) -> io::Result<Vec<PathBuf>> {
    let files: &[&str] = if root == Path::new(NATIVE) {
        &["rom/em/q.fsm", "sound/s.fsm", "movie/intro.wmv"]
    } else if root == Path::new(UNDER_ROM) {
        &["q.fsm"]
    } else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "no such folder"));
    };
    Ok(files.iter().map(|file| root.join(file)).collect())
}

/// An XFS file that round-trips for each `.fsm`, three bytes for any other file.
fn fake_read(path: &Path) -> io::Result<Vec<u8>> {
    if path.extension().is_some_and(|extension| extension == "fsm") {
        let xfs = AiFsm(XfsFile::V15(Xfs {
            minor_version: 3,
            max_object_id: 0,
            reserved: 0,
            objects: vec![],
            root: Class::Null { inst: false, id: 0 },
        }));
        return xfs.write(Layout::Pc).map_err(io::Error::other);
    }
    Ok(vec![1, 2, 3])
}

fn context() -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: |path| {
            [NATIVE, ROM, UNDER_ROM]
                .iter()
                .any(|dir| path == Path::new(dir))
        },
        files: Files {
            walk: fake_walk,
            read: fake_read,
        },
    }
}

#[rstest]
#[case::the_native_folder(NATIVE, 2, Some("unread\twmv\tno class\t1\t3"))]
#[case::the_rom_folder(ROM, 2, Some("unread\twmv\tno class\t1\t3"))]
#[case::a_folder_under_rom(UNDER_ROM, 1, None)]
fn verify_walks_the_folders_beside_rom(
    #[case] folder: &str,
    #[case] fsm_files: usize,
    #[case] unread: Option<&str>,
) {
    let mut out = Vec::new();
    run(
        ["ddon-client-explorer", "verify", folder],
        &context(),
        &mut out,
    )
    .expect("verify runs");
    let out = String::from_utf8(out).expect("UTF-8");
    let fsm = format!("rAIFSM\tXFS\t{fsm_files}\t{fsm_files}\t{fsm_files}\tload-deep\t0\t-");
    assert!(out.lines().any(|line| line == fsm), "{out}");
    let listed = out.lines().find(|line| line.starts_with("unread\twmv"));
    assert_eq!(listed, unread, "{out}");
}
