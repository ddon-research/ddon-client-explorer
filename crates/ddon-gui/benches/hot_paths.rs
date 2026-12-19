//! Microbenchmarks for `ddon-gui` hot paths: 10k-entry tree row layout and table filtering and
//! sorting over synthetic fixtures.

#![expect(
    clippy::expect_used,
    reason = "benchmarks fail by panicking on invalid synthetic fixtures"
)]

use ddon_client::container::{
    ArchiveTable, Ciphering, DATA_VERSION, PATH_SIZE, PackedSize, ResourceInfo,
};
use ddon_client::dti;
use ddon_client::index::ArchiveIndex;
use ddon_client::{ClientBuild, Platform};
use ddon_gui::handlers::ledger_for_class;
use ddon_gui::handlers::table::{CellKind, SortDir, TableCell, TableData, TableRow};
use ddon_gui::tree::{Folders, Tree};
use divan::{AllocProfiler, Bencher, black_box};
use serde_json::Value;
use std::collections::BTreeSet;

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

fn synthetic_tree(count: usize) -> Tree {
    let type_id = dti::type_id_of_class("rTexture").expect("rTexture DTI id");
    let archive_count = 4_usize;
    let per_archive = count.div_ceil(archive_count);
    let mut archives = Vec::with_capacity(archive_count);
    let mut tables = Vec::with_capacity(archive_count);
    let mut remaining = count;
    for a in 0..archive_count {
        archives.push(format!("obj/arc_{a:02}.arc"));
        let take = remaining.min(per_archive);
        remaining -= take;
        let mut records = Vec::with_capacity(take);
        for local in 0..take {
            let i = a * per_archive + local;
            let group = i / 500;
            let sub = (i / 50) % 10;
            let leaf = i % 50;
            let text = format!("obj\\group_{group:02}\\sub_{sub:02}\\asset_{leaf:03}_{i:05}");
            let mut path = [0u8; PATH_SIZE];
            let len = text.len().min(PATH_SIZE - 1);
            path[..len].copy_from_slice(&text.as_bytes()[..len]);
            records.push(ResourceInfo {
                path,
                type_id,
                datasize: 64,
                size: PackedSize::new().with_orgsize(64).with_quality(2),
                offset: u32::try_from(0x8000 + local * 64).expect("offset fits u32"),
            });
        }
        tables.push(Ok(ArchiveTable::Resources {
            ciphering: Ciphering::Plain,
            version: DATA_VERSION,
            records,
        }));
    }
    let build = ClientBuild {
        platform: Platform::Pc,
        number: None,
    };
    let index = ArchiveIndex::from_tables(build, archives, tables, Vec::new());
    Tree::of(&index)
}

fn synthetic_table(row_count: usize) -> TableData {
    let columns = vec![
        "ID".to_owned(),
        "Key".to_owned(),
        "Text".to_owned(),
        "Value".to_owned(),
    ];
    let col_widths = vec![64.0, 180.0, 320.0, 80.0];
    let mut rows = Vec::with_capacity(row_count);
    for i in 0..row_count {
        rows.push(TableRow {
            index: i,
            cells: vec![
                TableCell {
                    raw: i.to_string(),
                    badge: None,
                    jump: None,
                    pointer: None,
                    kind: CellKind::Unsigned,
                },
                TableCell {
                    raw: format!("MSG_KEY_GROUP_{:02}_ENTRY_{i:04}", i % 20),
                    badge: None,
                    jump: None,
                    pointer: None,
                    kind: CellKind::Text,
                },
                TableCell {
                    raw: format!("Synthetic table entry description number {i}"),
                    badge: (i % 3 == 0).then(|| "Localized".to_owned()),
                    jump: None,
                    pointer: None,
                    kind: CellKind::Text,
                },
                TableCell {
                    raw: ((i * 37) % 1000).to_string(),
                    badge: None,
                    jump: None,
                    pointer: None,
                    kind: CellKind::Signed,
                },
            ],
        });
    }
    TableData {
        class: "rGUIMessage".to_owned(),
        columns,
        col_widths,
        rows,
        document: Value::Null,
        ledger: ledger_for_class("rGUIMessage"),
        subtitle: format!("{row_count} rows"),
    }
}

#[divan::bench]
fn tree_rows_10k_all_open(bencher: Bencher<'_, '_>) {
    let tree = synthetic_tree(10_000);
    let matching: Vec<usize> = (0..tree.entries.len()).collect();
    let open = Folders::AllOpen;
    bencher.bench_local(|| black_box(tree.rows(&matching, &open)));
}

#[divan::bench]
fn tree_rows_10k_partial_open(bencher: Bencher<'_, '_>) {
    let tree = synthetic_tree(10_000);
    let matching: Vec<usize> = (0..tree.entries.len()).collect();
    let mut opened = BTreeSet::new();
    for g in 0..5 {
        opened.insert(format!("obj\\group_{g:02}"));
        for s in 0..3 {
            opened.insert(format!("obj\\group_{g:02}\\sub_{s:02}"));
        }
    }
    opened.insert("obj".to_owned());
    let open = Folders::Open(opened);
    bencher.bench_local(|| black_box(tree.rows(&matching, &open)));
}

#[divan::bench]
fn table_visible_rows_filter_and_sort(bencher: Bencher<'_, '_>) {
    let table = synthetic_table(2_000);
    let filters = vec![
        String::new(),
        "GROUP_0".to_owned(),
        String::new(),
        String::new(),
    ];
    bencher
        .bench_local(|| black_box(table.visible_rows("entry", &filters, Some((3, SortDir::Desc)))));
}
