//! `export` finds a file's class by its extension as the class spells it, capitals included,
//! and by any other case of it, or by the DTI id its extension spells: a file of each class
//! whose extension has a capital, the same extension in lower and upper case, and a file named
//! by its class's id, exported from a walked folder and imported back; an id no class read here
//! has is refused.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::linkage_enemy::{LinkageEnemy, Lists};
use ddon_client::tbl2::{
    AdjustParam, DamageSpecialAdj, ErosionShakeConvert, ErosionSmallInfoRes, ErosionSuperInfoRes,
    OcdImmuneParamRes, Tbl2Body,
};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut out = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut out);
    (result, String::from_utf8(out).expect("UTF-8"))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// A table of `class` with no record.
fn empty(class: &str) -> Vec<u8> {
    fn body<R>() -> Tbl2Body<(), R> {
        Tbl2Body {
            head: (),
            records: vec![],
        }
    }
    let written = match class {
        "rDamageSpecialAdj" => DamageSpecialAdj::V2(body()).write(Layout::Pc),
        "rErosionShakeConvert" => ErosionShakeConvert::V1(body()).write(Layout::Pc),
        "rErosionSmallInfoRes" => ErosionSmallInfoRes::V4(body()).write(Layout::Pc),
        "rErosionSuperInfoRes" => ErosionSuperInfoRes::V4(body()).write(Layout::Pc),
        "rOcdImmuneParamRes" => OcdImmuneParamRes::V23(body()).write(Layout::Pc),
        "rLinkageEnemy" => LinkageEnemy::V1(Lists::default()).write(Layout::Pc),
        _ => AdjustParam::V256(body()).write(Layout::Pc),
    };
    written.expect("the table writes")
}

#[rstest]
#[case::damage_sp_adj("t.damage_spAdj", "rDamageSpecialAdj")]
#[case::ero_add_time("t.ero_addTime", "rErosionShakeConvert")]
#[case::ero_small_info("t.eroSmall_info", "rErosionSmallInfoRes")]
#[case::ero_super_info("t.eroSuper_info", "rErosionSuperInfoRes")]
#[case::o_ip("t.oIp", "rOcdImmuneParamRes")]
#[case::a_capital_spelled_in_lower_case("t.oip", "rOcdImmuneParamRes")]
#[case::a_capital_spelled_in_upper_case("t.OIP", "rOcdImmuneParamRes")]
#[case::a_lower_case_extension_in_upper_case("T.AJP", "rAdjustParam")]
#[case::its_class_s_id("t.53dec7d3", "rLinkageEnemy")]
#[case::its_class_s_id_in_upper_case("t.53DEC7D3", "rLinkageEnemy")]
fn a_file_exports_as_the_class_its_extension_names_in_any_case(
    #[case] name: &str,
    #[case] class: &str,
) {
    let root = TempDir::new().expect("a temporary folder");
    let (input, documents, back) = (
        root.path().join("in"),
        root.path().join("documents"),
        root.path().join("back"),
    );
    let bytes = empty(class);
    std::fs::create_dir_all(&input).expect("a folder");
    std::fs::write(input.join(name), &bytes).expect("the file writes");
    let args = [
        "export",
        text(&input),
        "--to",
        "json",
        "--out",
        text(&documents),
    ];
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{output}");
    assert_eq!(output, format!("class\t{class}\t1\nexported\t1\n"));
    let (result, output) = run_args(&["import", text(&documents), "--out", text(&back)]);
    assert!(result.is_ok(), "{output}");
    let imported = std::fs::read(back.join(name)).expect("the file is written");
    assert_eq!(imported, bytes);
}

#[rstest]
#[case::an_id_no_class_has("t.00000000")]
#[case::an_id_of_a_class_with_no_reader("t.785e6622")]
fn a_file_named_by_an_id_no_read_class_has_is_refused(#[case] name: &str) {
    let root = TempDir::new().expect("a temporary folder");
    let (input, documents) = (root.path().join("in"), root.path().join("documents"));
    std::fs::create_dir_all(&input).expect("a folder");
    let file = input.join(name);
    std::fs::write(&file, empty("rLinkageEnemy")).expect("the file writes");
    let args = [
        "export",
        text(&file),
        "--to",
        "json",
        "--out",
        text(&documents),
    ];
    let (result, output) = run_args(&args);
    assert!(result.is_err(), "{output}");
    let extension = name.rsplit_once('.').map(|(_, extension)| extension);
    let reason = format!(
        "no class the schema reads has `.{}` files",
        extension.unwrap_or("")
    );
    assert!(output.contains(&reason), "{output}");
}
