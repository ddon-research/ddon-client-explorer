//! A model of an archive held in memory, exported through the client's routes into a memory
//! sink: the files it gives, and the bytes its lookups read, the model's direct references
//! alone unless the dependency tree is asked for.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::fixture::archive as archive_fixture;
use ddon_client_test::fixture::model as model_fixture;

use archive_fixture::{archive, material_file, texture};
use ddon_client::container::Cipher;
use ddon_client::core::Resource;
use ddon_client::deps::ResourceKey;
use ddon_client::dti::type_id_of_class;
use ddon_client::index::{ArchiveIndex, ByteSource, SourceName};
use ddon_client::model::ModelFile;
use ddon_client::resolve::{ClientArchives, Origin, Resolver};
use ddon_client::source::MemorySource;
use ddon_client::{ClientBuild, Layout, Platform};
use ddon_client_test::count::Counted;
use ddon_export::model::resolved::{self, Dependencies, Lookups};
use ddon_export::model::{Applied, Container, Exported, Sidecar};
use ddon_export::sink::{MemorySink, Part};
use model_fixture::{effect, extra, model};
use rstest::rstest;

/// The model's path in the archive, which its material file shares.
const PATH: &str = "obj\\m01\\model\\m01";
/// The texture the material file names.
const ALBEDO: &str = "obj\\m01\\model\\m01_BM";
/// The archive, by its name under `rom`.
const ARCHIVE: &str = "obj/m01.arc";

fn class(name: &str) -> u32 {
    type_id_of_class(name).expect("the class has a DTI id")
}

/// The archive of the model, its material file and its texture, beside a texture nothing
/// names whose bytes do not compress, held in memory.
fn source() -> Counted<MemorySource> {
    let model = ModelFile::V210(model(&extra(Vec::new(), &[]), 0))
        .write(Layout::Pc)
        .expect("the model writes");
    let unnamed: Vec<u8> = (0..65_536u32)
        .map(|n| n.wrapping_mul(2_654_435_761).to_le_bytes()[3])
        .collect();
    let entries = [
        (PATH, class("rModel"), model),
        (
            PATH,
            class("rMaterial"),
            material_file(&[(class("rTexture"), ALBEDO)]),
        ),
        (ALBEDO, class("rTexture"), texture()),
        ("obj\\m01\\model\\unnamed_BM", class("rTexture"), unnamed),
    ];
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    Counted::new(MemorySource::new(
        build,
        [(SourceName::Archive(ARCHIVE.to_owned()), archive(&entries))],
    ))
}

/// The bytes `source`'s reads give while `run` looks its files up through the routes of its
/// archive.
fn counted<T>(run: impl FnOnce(&Resolver<'_>) -> T) -> (T, u64) {
    let source = source();
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let names = source.names().expect("the names list");
    let index = ArchiveIndex::build(&source, &names, &cipher, source.inner().client_build());
    let resolver = Resolver {
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some(ARCHIVE),
        }),
        ..Resolver::default()
    };
    let before = source.bytes_read();
    let out = run(&resolver);
    (out, source.bytes_read() - before)
}

/// The model exported with `dependencies` as a document of `container`, and the bytes its
/// lookups read.
fn exported(dependencies: Dependencies, container: Container) -> (Exported, u64) {
    let effect = effect(&extra(Vec::new(), &[]));
    let model = model(&extra(Vec::new(), &[]), 0);
    counted(|resolver| {
        let lookups = Lookups {
            resolver,
            path: PATH,
            layout: Layout::Pc,
            effect: &effect,
        };
        resolved::export(
            &lookups,
            &model,
            &Applied::default(),
            container,
            "m01",
            dependencies,
        )
        .expect("the model exports")
    })
}

/// The bytes the lookups of the model's file and of its direct references read: the model,
/// its material file and the texture that names.
fn direct_references() -> u64 {
    let ((), read) = counted(|resolver| {
        for (class, path) in [("rModel", PATH), ("rMaterial", PATH), ("rTexture", ALBEDO)] {
            let key = ResourceKey::of_class(class, path).expect("the class has a DTI id");
            assert!(resolver.lookup(&key).bytes.is_ok(), "{key} is found");
        }
    });
    read
}

#[rstest]
#[case::a_glb(Container::Glb, &[
    ("m01.ddon.json", Part::Sidecar),
    ("m01.glb", Part::Document),
    ("m01.m01_BM.png", Part::Image),
])]
#[case::a_gltf_with_its_buffer(Container::Gltf, &[
    ("m01.bin", Part::Buffer),
    ("m01.ddon.json", Part::Sidecar),
    ("m01.gltf", Part::Document),
    ("m01.m01_BM.png", Part::Image),
])]
fn a_model_of_an_archive_in_memory_exports_into_a_memory_sink(
    #[case] container: Container,
    #[case] files: &[(&str, Part)],
) {
    let (exported, _) = exported(Dependencies::Direct, container);
    let mut sink = MemorySink::new();
    exported
        .write_to("m01", container, &mut sink)
        .expect("the memory sink takes every file");
    let found: Vec<(&str, Part)> = sink
        .files()
        .iter()
        .map(|(name, (part, _))| (name.as_str(), *part))
        .collect();
    assert_eq!(found, files);
    let texture = &exported.sidecar.materials[0].textures[0];
    assert_eq!(
        texture.origin,
        Some(Origin::OwnArchive {
            archive: ARCHIVE.to_owned(),
            record: 2,
            differing: Vec::new(),
        })
    );
    assert_eq!(texture.missing, None);
    let sidecar = sink.bytes("m01.ddon.json").expect("the sidecar");
    let read: Sidecar = serde_json::from_slice(sidecar).expect("the sidecar reads");
    assert_eq!(read, exported.sidecar);
}

#[rstest]
#[case::the_direct_references_alone(Dependencies::Direct)]
#[case::the_whole_tree_on_request(Dependencies::Tree)]
fn the_lookups_read_the_direct_references_unless_the_tree_is_asked_for(
    #[case] dependencies: Dependencies,
) {
    let (exported, read) = exported(dependencies, Container::Glb);
    let direct = direct_references();
    match dependencies {
        Dependencies::Direct => {
            assert_eq!(read, direct);
            assert_eq!(exported.sidecar.dependencies, None);
        }
        Dependencies::Tree => {
            assert!(read > direct, "{read} bytes, {direct} for the references");
            let tree = exported.sidecar.dependencies.expect("the tree");
            assert!(!tree.children.is_empty(), "{tree:?}");
        }
    }
}
