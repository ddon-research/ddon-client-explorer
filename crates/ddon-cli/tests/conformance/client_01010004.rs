//! Conformance checks against the season 1 `01010004` client folder named by
//! `DDON_CLIENT_S1_DIR`. Without that variable every row reports `unavailable`.

use crate::support::run_cli;
use ddon_client::container::{Archive, Cipher};
use ddon_client::core::{ReadContext, Resource, VersionStatus};
use ddon_client::effect_provider::EffectProvider;
use ddon_client::framed::AreaInfo;
use ddon_client::item_list::ItemList;
use ddon_client::layout_group::LayoutGroupParamList;
use ddon_client::obj_collision::ObjCollision;
use ddon_client::om_param::OmParamTable;
use ddon_client::server_catalog::{self, File, Source, TABLES, read_table_in, sha256};
use ddon_client::stage_info::StageInfo;
use ddon_client::stage_layout::StageLayout;
use ddon_client::stage_list::StageList;
use ddon_client::tbl2::PawnAIAction;
use ddon_client::{BuildNumber, ClientBuild, Platform};
use ddon_client_fs::{ClientDirs, ClientFolder, Unavailable};
use ddon_client_test::conformance::CLIENT_S1_VAR;
use std::path::Path;

fn client_s1_dirs() -> Option<ClientDirs> {
    let raw = std::env::var_os(CLIENT_S1_VAR);
    match ClientFolder::resolve(raw, Path::is_dir) {
        ClientFolder::Available(dirs) => Some(dirs),
        ClientFolder::Unavailable(Unavailable::NotNamed) => {
            eprintln!("conformance: client_01010004: unavailable ({CLIENT_S1_VAR} is not set)");
            None
        }
        ClientFolder::Unavailable(reason) => {
            eprintln!("conformance: client_01010004: unavailable ({CLIENT_S1_VAR}: {reason})");
            None
        }
    }
}

fn s1_ctx() -> ReadContext {
    ReadContext::new(ClientBuild {
        platform: Platform::Pc,
        number: BuildNumber::new(1_010_004),
    })
}

fn extract_entry(dirs: &ClientDirs, archive_rel: &str, entry_path: &str) -> Vec<u8> {
    let cipher = Cipher::pc().expect("PC cipher");
    let raw = std::fs::read(dirs.rom.join(archive_rel)).expect("archive reads");
    let archive = Archive::read(&raw, &cipher).expect("archive parses");
    let resources = match archive {
        Archive::Resources(resources) => Some(resources),
        Archive::Ids(_) => None,
    }
    .expect("resource archive");
    let entry_norm = entry_path.replace('/', "\\").to_ascii_lowercase();
    let entry = resources
        .entries
        .iter()
        .find(|entry| {
            let full = format!(
                "{}.{}",
                entry.info().path_text(),
                ddon_client::dti::extension_of(entry.info().type_id)
            );
            full.to_ascii_lowercase() == entry_norm
        })
        .expect("entry present in archive");
    entry.inflate().expect("entry inflates").data
}

fn assert_s1_round_trip<T: Resource>(bytes: &[u8], label: &str) {
    let ctx = s1_ctx();
    let model = T::read(bytes, ctx).expect("season 1 resource reads");
    assert_eq!(
        model.version_status(&ctx),
        VersionStatus::Expected,
        "{label} version status"
    );
    let written = model.write(ctx).expect("season 1 resource writes");
    assert_eq!(written, bytes, "{label} round-trip differs");
}

#[test]
fn build_and_archives_round_trip_on_01010004() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let build = dirs
        .build(|path| std::fs::read(path), None)
        .expect("client build reads");
    assert_eq!(
        build.number.map(|n| n.to_string()).as_deref(),
        Some("01010004")
    );
    assert!(server_catalog::require_build(build).is_ok());

    let cipher = Cipher::pc().expect("PC cipher");
    for rel in ["game_common.arc", "stage/pd000/pd000_00.arc", "pawn.arc"] {
        let path = dirs.rom.join(rel);
        let original = std::fs::read(&path).expect("archive reads");
        let archive = Archive::read(&original, &cipher).expect("archive parses");
        let rewritten = archive.write(&cipher).expect("archive writes");
        assert_eq!(rewritten, original, "{rel} round-trip differs");
    }
}

#[test]
fn season1_specific_versions_read_expected_and_round_trip() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let itemlist = extract_entry(&dirs, "base.arc", "etc/itemlist.ipa");
    assert_s1_round_trip::<ItemList>(&itemlist, "rItemList v47");

    let layout = extract_entry(
        &dirs,
        "stage/pd000/pd000_00.arc",
        "scr/pd/pd000/etc/pd000_00m00n_s04.lot",
    );
    assert_s1_round_trip::<StageLayout>(&layout, "rLayout v82");

    let group = extract_entry(
        &dirs,
        "stage/pd000/pd000_00.arc",
        "scr/pd/pd000/etc/pd000_00_s.gpl",
    );
    assert_s1_round_trip::<LayoutGroupParamList>(&group, "rLayoutGroupParamList v51");

    let om = extract_entry(&dirs, "base.arc", "obj/om/pmparam.omp");
    assert_s1_round_trip::<OmParamTable>(&om, "rOmParam v54");

    let ari = extract_entry(&dirs, "game_common.arc", "scr/area_list.ari");
    assert_s1_round_trip::<AreaInfo>(&ari, "rAreaInfo v2 S1");

    let paa = extract_entry(&dirs, "pawn.arc", "pw/pwact_tbl.paa");
    assert_s1_round_trip::<PawnAIAction>(&paa, "rPawnAIAction v52");

    let slt = extract_entry(&dirs, "base.arc", "scr/stage_list.slt");
    assert_s1_round_trip::<StageList>(&slt, "rStageList v26");

    let col = extract_entry(&dirs, "EM/EM010100.arc", "obj/em/em010100/collision/em010100.col");
    assert_s1_round_trip::<ObjCollision>(&col, "rObjCollision v105");
}

#[test]
fn export_and_import_01010004_documents_round_trip() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let temp = tempfile::tempdir().expect("tempdir");
    for (archive_rel, entry_path, file_name) in [
        ("base.arc", "etc/itemlist.ipa", "itemlist.ipa"),
        (
            "stage/pd000/pd000_00.arc",
            "scr/pd/pd000/etc/pd000_00m00n_s04.lot",
            "pd000_00m00n_s04.lot",
        ),
    ] {
        let original = extract_entry(&dirs, archive_rel, entry_path);
        let input = temp.path().join(file_name);
        std::fs::write(&input, &original).expect("input writes");
        let doc_dir = temp.path().join(format!("{file_name}_doc"));
        let out_dir = temp.path().join(format!("{file_name}_out"));

        let (exported, out) = run_cli(&[
            "export",
            input.to_str().expect("utf8"),
            "--to",
            "json",
            "--client-build",
            "01010004",
            "-o",
            doc_dir.to_str().expect("utf8"),
        ]);
        assert!(exported.is_ok(), "{file_name} export: {exported:?}\n{out}");

        let doc = doc_dir.join(format!("{file_name}.json"));
        let (imported, out) = run_cli(&[
            "import",
            doc.to_str().expect("utf8"),
            "--client-build",
            "01010004",
            "-o",
            out_dir.to_str().expect("utf8"),
        ]);
        assert!(imported.is_ok(), "{file_name} import: {imported:?}\n{out}");

        let rebuilt = std::fs::read(out_dir.join(file_name)).expect("rebuilt file");
        assert_eq!(rebuilt, original, "{file_name} CLI round-trip differs");
    }
}

#[test]
fn server_catalog_reads_season1_tables_directly() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let ctx = s1_ctx();
    for (table_name, archive_rel, entry_path) in [
        ("item_list", "base.arc", "etc/itemlist.ipa"),
        ("area_info", "game_common.arc", "scr/area_list.ari"),
        ("stage_list", "base.arc", "scr/stage_list.slt"),
        (
            "warp_location",
            "ui/gui_cmn.arc",
            "ui/03_warp/warpLocationList.wal",
        ),
    ] {
        let table = TABLES
            .iter()
            .find(|table| table.name == table_name)
            .expect("table exists in TABLES");
        let bytes = extract_entry(&dirs, archive_rel, entry_path);
        let file = File {
            source: Source {
                archive: archive_rel.to_owned(),
                path: entry_path.to_owned(),
                sha256: sha256(&bytes),
            },
            bytes,
        };
        let read = read_table_in(table, &[file], ctx).expect("season 1 table reads");
        assert!(read.records > 0, "{table_name} had zero records");
    }
}

#[test]
fn cli_client_and_names_export_on_01010004() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let native = dirs.native.clone();
    let rom_shown = dirs.rom.display().to_string();
    let native_shown = dirs.native.display().to_string();
    let mut ctx = crate::support::context();
    ctx.client_from_env = ClientFolder::Available(dirs);
    let mut out = Vec::new();
    let result = ddon_cli::run(["ddon-client-explorer", "client"], &ctx, &mut out);
    let text = String::from_utf8(out).expect("UTF-8");
    assert!(result.is_ok(), "{result:?}\n{text}");
    assert!(text.contains("available "), "{text}");
    assert!(text.contains(&rom_shown), "{text}");
    assert!(text.contains(&native_shown), "{text}");

    let temp = tempfile::tempdir().expect("tempdir");
    let (res, out) = run_cli(&[
        "names",
        "export",
        native.to_str().expect("utf8"),
        "-o",
        temp.path().to_str().expect("utf8"),
        "--no-cache",
    ]);
    assert!(res.is_ok(), "{res:?}\n{out}");
    assert!(out.contains("9 of 10"), "{out}");
    assert!(out.contains("unread\tlands:"), "{out}");
    let tsv = std::fs::read_to_string(temp.path().join("names.tsv")).expect("names.tsv reads");
    assert!(tsv.contains("\nitems\t"), "items space missing from names.tsv");
}

#[test]
fn stage_export_and_events_on_01010004() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let native = dirs.native.to_str().expect("utf8");
    let (events_res, events_out) = run_cli(&["stage", "events", "202", "--client", native]);
    assert!(events_res.is_ok(), "{events_res:?}\n{events_out}");
    assert!(events_out.contains("stage\t202\t"), "{events_out}");

    let temp = tempfile::tempdir().expect("tempdir");
    let (export_res, export_out) = run_cli(&[
        "stage",
        "export",
        "202",
        "--client",
        native,
        "-o",
        temp.path().to_str().expect("utf8"),
    ]);
    assert!(export_res.is_ok(), "{export_res:?}\n{export_out}");
    assert!(export_out.contains("completeness\t"), "{export_out}");
    assert!(
        std::fs::read_dir(temp.path())
            .expect("read export dir")
            .any(|entry| entry.is_ok()),
        "expected exported stage files in output directory"
    );
}

#[test]
fn npc_export_and_item_list_v47_on_01010004() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let itemlist_bytes = extract_entry(&dirs, "base.arc", "etc/itemlist.ipa");
    let list = ItemList::read(&itemlist_bytes, s1_ctx()).expect("rItemList v47 reads");
    let items = list.to_items().expect("V47 projects to canonical items");
    assert!(!items.is_empty(), "expected non-empty item catalogue");
    assert!(
        items.iter().any(|item| list.equipment(item.item_id).is_some()),
        "expected at least one equipment item in Season 1 rItemList"
    );

    let temp = tempfile::tempdir().expect("tempdir");
    let native = dirs.native.to_str().expect("utf8");
    let (res, out) = run_cli(&[
        "npc",
        "export",
        "5",
        "--look",
        "0",
        "--client",
        native,
        "-o",
        temp.path().to_str().expect("utf8"),
    ]);
    assert!(res.is_ok(), "{res:?}\n{out}");
    assert!(out.contains("part\twepmain_"), "{out}");
    assert!(out.contains("completeness\t"), "{out}");
}

#[test]
fn effect_provider_v16_and_stage_info_v74_on_01010004() {
    let Some(dirs) = client_s1_dirs() else {
        return;
    };
    let sti_bytes = extract_entry(&dirs, "stage/st0202/st0202.arc", "scr/st0202/etc/st0202.sti");
    assert_s1_round_trip::<StageInfo>(&sti_bytes, "rStageInfo v74");
    let sti = StageInfo::read(&sti_bytes, s1_ctx()).expect("stage info reads");
    let info = sti.to_info().expect("V74 projects to Info");
    assert_eq!(info.stage_no, 202);

    let epv_bytes = extract_entry(
        &dirs,
        "EM/EM010100.arc",
        "effect/epv/em/em0101/p_em0101.epv",
    );
    assert_s1_round_trip::<EffectProvider>(&epv_bytes, "rEffectProvider v16");
    let epv = EffectProvider::read(&epv_bytes, s1_ctx()).expect("effect provider reads");
    let epv_info = epv.to_info().expect("V16 projects to Info");
    assert!(
        !epv_info.effect_indices.0.is_empty(),
        "expected non-empty effect indices"
    );
}
