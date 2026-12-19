//! Microbenchmarks for `ddon-client` hot paths: archive indexing, path resolution, archive
//! writing, and entry inflation over synthetic fixtures.

#![expect(
    clippy::expect_used,
    reason = "benchmarks fail by panicking on invalid synthetic fixtures"
)]

use ddon_client::container::{
    Archive, ArchiveTable, Cipher, Ciphering, Entry, EntryName, PATH_SIZE, PackedSize,
    ResourceArchive, ResourceInfo,
};
use ddon_client::dti;
use ddon_client::index::ArchiveIndex;
use ddon_client::{ClientBuild, Platform};
use divan::{AllocProfiler, Bencher, black_box};

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

const ARCHIVE_COUNT: usize = 32;
const ENTRIES_PER_ARCHIVE: usize = 64;

fn synthetic_type_ids() -> [u32; 4] {
    [
        dti::type_id_of_class("rTexture").expect("rTexture DTI id"),
        dti::type_id_of_class("rMaterial").expect("rMaterial DTI id"),
        dti::type_id_of_class("rEffectList").expect("rEffectList DTI id"),
        dti::type_id_of_class("rGUIMessage").expect("rGUIMessage DTI id"),
    ]
}

fn synthetic_tables() -> (Vec<String>, Vec<ArchiveTable>) {
    let type_ids = synthetic_type_ids();
    let mut archives = Vec::with_capacity(ARCHIVE_COUNT);
    let mut tables = Vec::with_capacity(ARCHIVE_COUNT);
    for a in 0..ARCHIVE_COUNT {
        archives.push(format!("obj/arc_{a:03}.arc"));
        let mut records = Vec::with_capacity(ENTRIES_PER_ARCHIVE);
        for e in 0..ENTRIES_PER_ARCHIVE {
            let mut path = [0u8; PATH_SIZE];
            let text = format!("obj\\arc_{a:03}\\item_{e:04}");
            let len = text.len().min(PATH_SIZE - 1);
            path[..len].copy_from_slice(&text.as_bytes()[..len]);
            records.push(ResourceInfo {
                path,
                type_id: type_ids[e % type_ids.len()],
                datasize: 64,
                size: PackedSize::new().with_orgsize(256).with_quality(2),
                offset: u32::try_from(0x8000 + e * 64).expect("offset fits u32"),
            });
        }
        tables.push(ArchiveTable::Resources {
            ciphering: Ciphering::Plain,
            version: ddon_client::container::DATA_VERSION,
            records,
        });
    }
    (archives, tables)
}

fn synthetic_archive(entry_count: usize) -> ResourceArchive {
    let type_id = dti::type_id_of_class("rTexture").expect("rTexture DTI id");
    let mut archive = ResourceArchive::new(Ciphering::Plain);
    let payload: Vec<u8> = (0..2048_usize)
        .map(|i| u8::try_from((i.wrapping_mul(13) ^ (i >> 3)) & 0xff).expect("masked byte"))
        .collect();
    for i in 0..entry_count {
        let path = format!("obj\\bench\\entry_{i:04}");
        let name = EntryName {
            path: &path,
            type_id,
            quality: 2,
        };
        archive
            .entries
            .push(Entry::new(name, &payload).expect("synthetic entry added to archive"));
    }
    archive.relayout().expect("synthetic archive relayout");
    archive
}

#[divan::bench]
fn archive_index_build(bencher: Bencher<'_, '_>) {
    let (archives, tables) = synthetic_tables();
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    bencher.bench_local(|| {
        black_box(ArchiveIndex::from_tables(
            build,
            archives.clone(),
            tables.iter().cloned().map(Ok).collect(),
            Vec::new(),
        ))
    });
}

#[divan::bench]
fn archive_index_lookup(bencher: Bencher<'_, '_>) {
    let (archives, tables) = synthetic_tables();
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let index = ArchiveIndex::from_tables(
        build,
        archives,
        tables.into_iter().map(Ok).collect(),
        Vec::new(),
    );
    let type_ids = synthetic_type_ids();
    let queries: Vec<(&str, u32)> = vec![
        ("obj\\arc_000\\item_0000", type_ids[0]),
        ("obj\\arc_015\\item_0031", type_ids[3]),
        ("obj\\arc_031\\item_0063", type_ids[3]),
        ("obj\\missing\\entry_9999", type_ids[1]),
    ];
    bencher.bench_local(|| {
        let mut hits = 0usize;
        for &(path, type_id) in &queries {
            if index.find_file(path, type_id).is_some() {
                hits += 1;
            }
            if index
                .resolve(path, type_id, Some("obj/arc_015.arc"))
                .is_some()
            {
                hits += 1;
            }
        }
        black_box(hits)
    });
}

#[divan::bench]
fn resource_archive_write(bencher: Bencher<'_, '_>) {
    let archive = Archive::Resources(synthetic_archive(32));
    let cipher = Cipher::pc().expect("PC cipher");
    bencher.bench_local(|| black_box(archive.write(&cipher).expect("archive writes")));
}

#[divan::bench]
fn resource_archive_inflate(bencher: Bencher<'_, '_>) {
    let archive = synthetic_archive(32);
    bencher.bench_local(|| {
        let mut total = 0usize;
        for entry in &archive.entries {
            total += entry.inflate().expect("entry inflates").data.len();
        }
        black_box(total)
    });
}
