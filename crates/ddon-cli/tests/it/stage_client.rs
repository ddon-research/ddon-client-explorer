//! The fake client folder `stage deps` and `stage export` read: the test kit's synthetic stage
//! client ([`ddon_client_test::fixture::stage`]) written under a folder.

use ddon_client_test::fixture::stage::files;
pub(crate) use ddon_client_test::fixture::stage::{
    COLLISION, Collision, MODEL, OBJECT_MODEL, PLACES, Place, SCENERY, STAGE, class,
};
use std::path::{Path, PathBuf};

/// The fake client's `rom` folder under `root`, its stage info naming `collision`.
pub(crate) fn client(root: &Path, collision: Collision) -> PathBuf {
    let native = root.join("nativePC");
    let rom = native.join("rom");
    let files = files(collision);
    for (name, bytes) in files.archives {
        write(&rom.join(name), &bytes);
    }
    for (name, bytes) in files.loose {
        write(&native.join(name), &bytes);
    }
    rom
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the folders are made");
    }
    std::fs::write(path, bytes).expect("it writes");
}
