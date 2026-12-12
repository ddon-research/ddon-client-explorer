//! Conformance of `export` and `import` on the client's linkage files named by their class's DTI
//! id, as an archive that names the class by its id alone gives them: each file exports as
//! rLinkageEnemy and imports back to the same bytes.

use crate::support::{read, rom, run_cli};
use rstest::rstest;
use tempfile::TempDir;

#[rstest]
#[case::six_enemies("EM/EM022000/obj/em/em022000/le/em022000.lae", "em022000")]
#[case::nine_enemies("EM/EM080400/obj/em/em080400/le/em080400.lae", "em080400")]
#[case::no_enemy("EM/EM080500/obj/em/em080500/le/em080500.lae", "em080500")]
fn a_linkage_file_named_by_its_class_s_id_exports_and_imports_back(
    #[case] relative: &str,
    #[case] stem: &str,
) {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = read(rom.join(relative)).expect("reads");
    let root = TempDir::new().expect("a temporary folder");
    let (input, documents, back) = (
        root.path().join("in"),
        root.path().join("documents"),
        root.path().join("back"),
    );
    std::fs::create_dir_all(&input).expect("a folder");
    let name = format!("{stem}.53dec7d3");
    std::fs::write(input.join(&name), &bytes).expect("the file writes");
    let text = |path: &std::path::Path| path.to_str().expect("UTF-8 path").to_owned();
    let (input_text, documents_text, back_text) = (text(&input), text(&documents), text(&back));

    let args = ["export", &input_text, "--to", "json", "--out", &documents_text];
    let (result, printed) = run_cli(&args);
    assert!(result.is_ok(), "{result:?}\n{printed}");
    assert_eq!(printed, "class\trLinkageEnemy\t1\nexported\t1\n");

    let (result, printed) = run_cli(&["import", &documents_text, "--out", &back_text]);
    assert!(result.is_ok(), "{result:?}\n{printed}");
    assert_eq!(std::fs::read(back.join(&name)).expect("written back"), bytes);
}
