//! rStartPos: every `.stp` entry of the client's archives, found through the archive index,
//! read with its graph's values typed and written back byte for byte, with no value left
//! without a typed reading.

use crate::support::{PC, archive_names, rom};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::core::Resource as _;
use ddon_client::dti::type_id_of_class;
use ddon_client::xfs::StartPos;
use ddon_client_fs::{ArchiveIndex, FsSource};

#[test]
fn every_start_position_file_comes_back_typed() {
    let Some(rom) = rom() else {
        return;
    };
    let source = FsSource::archives(&rom);
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let index = ArchiveIndex::build(&source, &archive_names(&rom), &cipher, PC);
    let class = type_id_of_class("rStartPos").expect("rStartPos's id");
    let mut files = 0;
    let mut failures = Vec::new();
    for holder in index.entries().filter(|holder| holder.info.type_id == class) {
        files += 1;
        let name = format!("{}:{}", index.archive_of(holder), holder.info.path_text());
        let bytes = index
            .read_entry(holder, &source, &cipher)
            .expect("the entry reads");
        let model = StartPos::read(&bytes, Layout::Pc);
        if let Ok(StartPos::Unknown { version, .. }) = &model {
            failures.push(format!("{name}: major version {version}, kept as bytes"));
            continue;
        }
        match model.and_then(|model| model.write(Layout::Pc)) {
            Ok(written) if written == bytes => {}
            Ok(_) => failures.push(format!("{name}: written back with other bytes")),
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }
    eprintln!(
        "rStartPos: {files} files, {} came back typed",
        files - failures.len()
    );
    assert!(files > 0, "the archives hold no rStartPos");
    assert!(failures.is_empty(), "{failures:#?}");
}
