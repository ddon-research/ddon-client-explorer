//! What the window's tests share: a synthetic client of two archives, read through a counting
//! source, a cache file held in memory, and jobs run at once.

use ddon_client::index::ByteSource;
use ddon_client::source::MemorySource;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::count::Counted;
use ddon_client_test::fixture::archive::{ArchiveEntry, material_file, texture};
use ddon_gui::client::{CacheFile, Client};
use ddon_gui::content::Records;
use ddon_gui::state::{Repaint, Spawn};
use ddon_gui::tree::Tree;
use std::sync::{Arc, Mutex};

/// The `rom` folder the synthetic client stands for.
pub(crate) const ROM: &str = "D:/client/nativePC/rom";

/// The build the synthetic client records.
pub(crate) const BUILD: u32 = 2_030_004;

/// Jobs run at once, on the test's thread.
pub(crate) fn at_once() -> Spawn {
    Arc::new(|job| job())
}

/// No frame to ask for.
pub(crate) fn no_repaint() -> Repaint {
    Arc::new(|| {})
}

/// The texture class's type id.
pub(crate) fn texture_id() -> u32 {
    ddon_client::dti::type_id_of_class("rTexture").expect("rTexture has an id")
}

/// The archive of the model's files: a material naming two textures, both held, and a
/// nested archive, which the tree leaves out.
pub(crate) fn model_archive() -> Vec<ArchiveEntry<'static>> {
    let textures = [
        (texture_id(), "obj\\m01\\m01_BM"),
        (texture_id(), "obj\\m01\\m01_NM"),
    ];
    vec![
        ArchiveEntry {
            path: "obj\\m01\\m01",
            class: "rMaterial",
            bytes: material_file(&textures),
        },
        ArchiveEntry {
            path: "obj\\m01\\m01_BM",
            class: "rTexture",
            bytes: texture(),
        },
        ArchiveEntry {
            path: "obj\\m01\\m01_NM",
            class: "rTexture",
            bytes: texture(),
        },
        ArchiveEntry {
            path: "obj\\m01\\inner",
            class: "rArchive",
            bytes: vec![0; 16],
        },
    ]
}

/// The archive of a stage's texture.
pub(crate) fn stage_archive() -> Vec<ArchiveEntry<'static>> {
    vec![ArchiveEntry {
        path: "stage\\st01\\sky",
        class: "rTexture",
        bytes: texture(),
    }]
}

/// The synthetic client: `obj/m01.arc` and `stage/st01.arc`.
pub(crate) fn synthetic() -> SyntheticClient {
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .archive("obj/m01.arc", &model_archive())
        .archive("stage/st01.arc", &stage_archive())
}

/// The synthetic client of one stage ([`ddon_client_test::fixture::stage`]), its stage info
/// naming its scroll collision mesh.
pub(crate) fn stage_client() -> SyntheticClient {
    let files = ddon_client_test::fixture::stage::files(
        ddon_client_test::fixture::stage::Collision::Scroll,
    );
    let mut client = SyntheticClient::pc(BuildNumber::new(BUILD));
    for (name, bytes) in files.archives {
        client = client.archive_bytes(name, bytes);
    }
    for (name, bytes) in files.loose {
        client = client.loose(name, bytes);
    }
    client
}

/// `client`'s records and tree, as the window holds them once it is open.
pub(crate) fn records_of(client: &SyntheticClient) -> (Records, Tree) {
    let cipher = Arc::new(ddon_client::container::Cipher::pc().expect("the PC key suits Blowfish"));
    let source: Arc<dyn ByteSource> = Arc::new(client.source());
    let index = Arc::new(client.source().index(&cipher));
    let tree = Tree::of(&index);
    (Records::new(index, source, cipher), tree)
}

/// A cache file held in memory: its bytes, `None` before the first write.
#[derive(Clone, Default)]
pub(crate) struct MemoryCache(pub(crate) Arc<Mutex<Option<Vec<u8>>>>);

impl MemoryCache {
    /// The cache file reading and writing these bytes.
    pub(crate) fn file(&self) -> CacheFile {
        let read = Arc::clone(&self.0);
        let write = Arc::clone(&self.0);
        CacheFile {
            read: Box::new(move || {
                read.lock()
                    .expect("the cache locks")
                    .clone()
                    .ok_or_else(|| std::io::ErrorKind::NotFound.into())
            }),
            write: Box::new(move |bytes| {
                *write.lock().expect("the cache locks") = Some(bytes.to_vec());
                Ok(())
            }),
        }
    }

    /// The bytes last written.
    pub(crate) fn bytes(&self) -> Option<Vec<u8>> {
        self.0.lock().expect("the cache locks").clone()
    }
}

/// `source` as a client folder of the synthetic build, its cache `cache`.
pub(crate) fn client_of(
    source: Arc<dyn ByteSource>,
    version: VersionList,
    cache: Option<&MemoryCache>,
) -> Client {
    Client {
        name: "client".to_owned(),
        source,
        build: ClientBuild {
            platform: Platform::Pc,
            number: BuildNumber::new(BUILD),
        },
        version,
        cache: cache.map(MemoryCache::file),
        rom: Some(ROM.to_owned()),
    }
}

/// The synthetic client read through a counting source, and the source.
pub(crate) fn counted(client: &SyntheticClient) -> Arc<Counted<MemorySource>> {
    Arc::new(Counted::new(client.source()))
}

/// A scene holding one two-triangle quad from four vertex positions.
pub(crate) fn quad_scene(verts: [[f32; 3]; 4]) -> Arc<ddon_render::Scene> {
    let v = |position: [f32; 3]| ddon_render::Vertex {
        position,
        normal: [0.0, 0.0, 1.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        uv1: [0.0, 0.0],
        color: [1.0; 4],
    };
    Arc::new(ddon_render::Scene {
        draws: vec![ddon_render::Draw {
            vertices: verts.into_iter().map(v).collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
            material: 0,
            mesh: 0,
            ..ddon_render::Draw::default()
        }],
        materials: vec![ddon_render::Material::default()],
        images: Vec::new(),
        notes: Vec::new(),
        ..ddon_render::Scene::default()
    })
}
