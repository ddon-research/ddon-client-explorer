//! Conformance of the client index on the real client folder: `sa/DX9` archives indexed as
//! native archives, loose client resource files outside `rom`, and `Resolver` finding loose
//! files in `native`.

use crate::support::PC;
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::model::ModelFile;
use ddon_client::resolve::{ClientArchives, Origin, Resolver};
use ddon_client::shader_package::ShaderPackage;
use ddon_client::texture::Texture;
use ddon_client_fs::{ClientFolder, FsSource};

#[test]
fn sa_archives_and_loose_native_resources_are_indexed_and_resolved() {
    let ClientFolder::Available(dirs) = ClientFolder::from_env() else {
        eprintln!("conformance: index unavailable (DDON_CLIENT_DIR is not set)");
        return;
    };
    let source = FsSource::client(&dirs);
    let names = source.names().expect("client source names list");
    for archive in ["sa/DX9/launcher.arc", "sa/DX9/root.arc"] {
        assert!(
            names.contains(&SourceName::NativeArchive(archive.to_owned())),
            "missing native archive {archive}"
        );
    }
    for loose in [
        "movie/fullscreen.rtex",
        "system/fullbodyik/FBIKHuman.mod",
        "system/fullbodyik/FBIKHuman.mrl",
        "system/help/system.hlp",
        "system/texture/DefaultCube_CM.tex",
        "usershader/DDOShaderPackage.mfx",
    ] {
        assert!(
            names.contains(&SourceName::Loose(loose.to_owned())),
            "missing loose file {loose}"
        );
    }
    assert!(
        names.iter().all(|name| {
            !std::path::Path::new(name.path())
                .extension()
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("wmv") || ext.eq_ignore_ascii_case("txt")
                })
        }),
        "non-resource files must not be indexed"
    );

    let cipher = Cipher::pc().expect("PC cipher");
    let index = ArchiveIndex::build(&source, &names, &cipher, PC);
    assert!(
        index.archives().contains(&"sa/DX9/launcher.arc")
            && index.archives().contains(&"sa/DX9/root.arc")
    );
    let spkg = index
        .holders("sc\\DX9\\root", 0x397b_c1ee)
        .first()
        .copied()
        .or_else(|| {
            index
                .entries()
                .find(|holder| index.archive_of(holder) == "sa/DX9/root.arc")
                .copied()
        })
        .expect("root.arc holds an entry");
    let bytes = index
        .read_entry(&spkg, &source, &cipher)
        .expect("read sa/DX9/root.arc entry");
    ShaderPackage::read(&bytes, ddon_client::Layout::Pc).expect("valid shader package");

    let resolver = Resolver {
        native: Some(&source),
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    for (class, path) in [
        (Texture::CLASS, "system\\texture\\DefaultCube_CM"),
        (Texture::CLASS, "SYSTEM\\TEXTURE\\defaultcube_cm.tex"),
        (ModelFile::CLASS, "system\\fullbodyik\\FBIKHuman"),
    ] {
        let key = ResourceKey::of_class(class, path).expect("known class");
        let found = resolver.lookup(&key);
        assert!(
            matches!(found.origin, Some(Origin::Loose { .. })) && found.bytes.is_ok(),
            "{path}: {found:?}"
        );
    }
    eprintln!(
        "conformance: index: {} archives, {} loose files, {} records",
        index.archives().len(),
        index.loose().len(),
        index.records()
    );
}
