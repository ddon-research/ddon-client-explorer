//! In-place archive reading across asset commands, `find` / `list` archive search, flag
//! consistency aliases (`--client`, `-o`), and grouped `--help` headings.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::Layout;
use ddon_client::Text;
use ddon_client::camera_list::CameraList;
use ddon_client::core::Resource;
use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::model::ModelFile;
use ddon_client::motion_list::MotionList;
use ddon_client::shader::Shader;
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::wave::{Chunk, Wave};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::camera_lists;
use ddon_client_test::fixture::model as model_fixture;
use ddon_client_test::fixture::motion_lists::{MotionSpec, bobbing, lmt, turning};
use rstest::rstest;
use std::path::Path;
use tempfile::TempDir;

const OBJ_ARCHIVE: &str = "obj/pack.arc";
const STAGE_ARCHIVE: &str = "stage/st0100.arc";

fn run_with_client(args: &[&str], client_env: ClientFolder) -> (Result<(), Failure>, String) {
    let context = Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: client_env,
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

fn run_args(args: &[&str]) -> (Result<(), Failure>, String) {
    run_with_client(args, ClientFolder::Unavailable(Unavailable::NotNamed))
}

fn text(path: &Path) -> &str {
    path.to_str().expect("UTF-8 path")
}

fn triangle_bytes() -> Vec<u8> {
    ModelFile::V210(model_fixture::model(&model_fixture::extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("model writes")
}

fn effect_bytes() -> Vec<u8> {
    let mut effect = model_fixture::effect(&model_fixture::extra(vec![], &[]));
    if let Some(Some(object)) = effect.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(effect)
        .write(Layout::Pc)
        .expect("effect writes")
}

fn texture_bytes() -> Vec<u8> {
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 40,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![[10, 20, 30, 255].repeat(16)],
    })
    .write(Layout::Pc)
    .expect("texture writes")
}

fn ycca_page_bytes() -> Vec<u8> {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 4,
            height: 4,
            array_count: 1,
            format: 43,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![block],
    })
    .write(Layout::Pc)
    .expect("page writes")
}

fn font_bytes() -> Vec<u8> {
    GuiFont::V10C06(Font {
        attr: 0,
        suffix: 2,
        font_type: 1,
        font_size: 12,
        texture_num: 1,
        max_ascent: 7.25,
        max_descent: 1.5,
        descents: vec![F32(0.0), F32(1.5)],
        texture_path: Text::from("ui\\font\\f"),
        chars: vec![FontChar {
            code: 0x41,
            texture_index: 0,
            u: 0,
            v: 0,
            offset: 1,
            tw: 3,
            th: 4,
            w: 4,
            descent_index: 1,
            invisible: false,
            ..FontChar::default()
        }],
        dynamic: None,
    })
    .write(Layout::Pc)
    .expect("font writes")
}

fn wave_bytes() -> Vec<u8> {
    let mut fmt = Vec::new();
    for half in [1u16, 1] {
        fmt.extend(half.to_le_bytes());
    }
    for word in [22_050u32, 44_100] {
        fmt.extend(word.to_le_bytes());
    }
    for half in [2u16, 16] {
        fmt.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = [100i16, -100, 200, -200]
        .iter()
        .flat_map(|s| s.to_le_bytes())
        .collect();
    Wave {
        chunks: vec![Chunk::read(*b"fmt ", fmt), Chunk::read(*b"data", data)],
        trailer: Vec::new(),
    }
    .write(Layout::Pc)
    .expect("wave writes")
}

fn motion_bytes() -> Vec<u8> {
    lmt(
        &[MotionSpec {
            frame_num: 5,
            info: 0,
            tracks: vec![turning(), bobbing()],
        }],
        &[Some(0)],
    )
}

fn adjust_bytes() -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(1.5) }],
    })
    .write(Layout::Pc)
    .expect("adjust writes")
}

fn build_client() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    let build = "02030004".parse().expect("valid build");
    let model = triangle_bytes();
    let tex = texture_bytes();
    let wave = wave_bytes();
    let font = font_bytes();
    let font_page = ycca_page_bytes();
    let motion = motion_bytes();
    let camera = camera_lists::two_cuts();
    let adjust = adjust_bytes();

    let client = SyntheticClient::pc(Some(build))
        .archive(
            OBJ_ARCHIVE,
            &[
                ArchiveEntry {
                    path: "model\\tri",
                    class: ModelFile::CLASS,
                    bytes: model,
                },
                ArchiveEntry {
                    path: "tex\\t",
                    class: Texture::CLASS,
                    bytes: tex,
                },
                ArchiveEntry {
                    path: "sound\\beep",
                    class: Wave::CLASS,
                    bytes: wave,
                },
                ArchiveEntry {
                    path: "ui\\font\\f",
                    class: GuiFont::CLASS,
                    bytes: font,
                },
                ArchiveEntry {
                    path: "ui\\font\\f_00_HQ",
                    class: Texture::CLASS,
                    bytes: font_page,
                },
                ArchiveEntry {
                    path: "motion\\x",
                    class: MotionList::CLASS,
                    bytes: motion,
                },
                ArchiveEntry {
                    path: "camera\\c",
                    class: CameraList::CLASS,
                    bytes: camera,
                },
            ],
        )
        .archive(
            STAGE_ARCHIVE,
            &[ArchiveEntry {
                path: "param\\adjust",
                class: AdjustParam::CLASS,
                bytes: adjust,
            }],
        )
        .loose("usershader/DDOShaderPackage.mfx", effect_bytes());

    for file in client.install_files() {
        let dest = dir.path().join(&file.path);
        std::fs::create_dir_all(dest.parent().expect("parent")).expect("mkdir");
        std::fs::write(dest, &file.bytes).expect("write");
    }
    dir
}

#[rstest]
#[case::with_client_flag(true)]
#[case::with_client_from_env(false)]
fn asset_commands_read_archive_entries_in_place(#[case] pass_flag: bool) {
    let client = build_client();
    let native = client.path().join("nativePC");
    let out = tempfile::tempdir().expect("tempdir");
    let env = if pass_flag {
        ClientFolder::Unavailable(Unavailable::NotNamed)
    } else {
        ClientFolder::resolve(Some(native.as_os_str().to_owned()), Path::is_dir)
    };
    let client_flag: Vec<&str> = if pass_flag {
        vec!["--client", text(&native)]
    } else {
        vec![]
    };

    // 1. model export
    let model_out = out.path().join("tri.glb");
    let mut args = vec!["model", "export", "model/tri.mod", "-o", text(&model_out)];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env.clone());
    assert!(r.is_ok(), "model export: {r:?}: {o}");
    assert!(model_out.is_file());

    // 2. texture
    let tex_out = out.path().join("tex");
    let mut args = vec!["texture", "tex/t.tex", "--to", "png", "-o", text(&tex_out)];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env.clone());
    assert!(r.is_ok(), "texture: {r:?}: {o}");
    assert!(tex_out.join("t.png").is_file());

    // 3. sound
    let sound_out = out.path().join("sound");
    let mut args = vec![
        "sound",
        "sound/beep.xsew",
        "--to",
        "wav",
        "-o",
        text(&sound_out),
    ];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env.clone());
    assert!(r.is_ok(), "sound: {r:?}: {o}");
    assert!(sound_out.join("beep.wav").is_file());

    // 4. font export
    let font_out = out.path().join("font");
    let mut args = vec!["font", "export", "ui/font/f.gfd", "-o", text(&font_out)];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env.clone());
    assert!(r.is_ok(), "font export: {r:?}: {o}");
    assert!(font_out.join("f.fnt").is_file());

    // 5. motion export
    let motion_out = out.path().join("motion.glb");
    let mut args = vec![
        "motion",
        "export",
        "motion/x.lmt",
        "--model",
        "none",
        "-o",
        text(&motion_out),
    ];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env.clone());
    assert!(r.is_ok(), "motion export: {r:?}: {o}");
    assert!(motion_out.is_file());

    // 6. camera export
    let cam_out = out.path().join("cam.glb");
    let mut args = vec!["camera", "export", "camera/c.lcm", "-o", text(&cam_out)];
    args.extend(&client_flag);
    let (r, o) = run_with_client(&args, env);
    assert!(r.is_ok(), "camera export: {r:?}: {o}");
    assert!(cam_out.is_file());
}

#[rstest]
#[case::all_entries(&["find"], 8)]
#[case::list_alias(&["list", "*.tex"], 2)]
#[case::class_name(&["find", "--class", "rTexture"], 2)]
#[case::class_extension(&["find", "--class", "ajp"], 1)]
#[case::archive_glob(&["find", "--archive", "stage/*"], 1)]
#[case::substring_and_limit(&["find", "--limit", "3"], 3)]
fn find_and_list_search_client_archive_index(
    #[case] base_args: &[&str],
    #[case] expected_rows: usize,
) {
    let client = build_client();
    let native = client.path().join("nativePC");
    let mut args = base_args.to_vec();
    args.extend(["--client", text(&native)]);
    let (result, output) = run_args(&args);
    assert!(result.is_ok(), "{result:?}: {output}");
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), expected_rows, "{output}");
    for line in lines {
        let cols: Vec<&str> = line.split('\t').collect();
        assert_eq!(cols.len(), 4, "expected 4 tab-separated columns: {line}");
        assert!(cols[3].parse::<u32>().is_ok(), "expected byte size: {line}");
    }
}

#[test]
fn help_lists_grouped_headings_and_flag_aliases_work() {
    let (Err(Failure::Usage(err)), _) = run_args(&["--help"]) else {
        unreachable_usage();
        return;
    };
    let help = err.to_string();
    for expected in [
        "Modding",
        "3D & Scenes",
        "2D, GUI & Audio",
        "Inspection & Server",
        "find",
    ] {
        assert!(help.contains(expected), "missing `{expected}` in:\n{help}");
    }

    let client = build_client();
    let native = client.path().join("nativePC");
    // `client --client <dir>` alias
    let (r_client, o_client) = run_args(&["client", "--client", text(&native)]);
    assert!(r_client.is_ok(), "{o_client}");
    assert!(o_client.starts_with("available "), "{o_client}");

    // `index --client <dir>` alias
    let (r_index, o_index) = run_args(&["index", "--client", text(&native)]);
    assert!(r_index.is_ok(), "{o_index}");
    assert!(o_index.contains("archives\t2"), "{o_index}");

    // `mod diff ... --client <rom> -o <out>` aliases
    let diff_out = tempfile::tempdir().expect("tempdir");
    let rom = client.path().join("nativePC/rom");
    let (r_diff, o_diff) = run_args(&[
        "mod",
        "diff",
        text(&rom),
        "--client",
        text(&rom),
        "-o",
        text(diff_out.path()),
        "--client-build",
        "02030004",
    ]);
    assert!(r_diff.is_ok(), "{r_diff:?}: {o_diff}");
    assert_eq!(o_diff, "documents\t0\n");

    // `export --client <rom> -o <out>` aliases
    let ajp_dir = tempfile::tempdir().expect("tempdir");
    let ajp_file = ajp_dir.path().join("adjust.ajp");
    std::fs::write(&ajp_file, adjust_bytes()).expect("write ajp");
    let export_out = tempfile::tempdir().expect("tempdir");
    let (r_exp, o_exp) = run_args(&[
        "export",
        text(&ajp_file),
        "--to",
        "json",
        "--client",
        text(&rom),
        "-o",
        text(export_out.path()),
    ]);
    assert!(r_exp.is_ok(), "{r_exp:?}: {o_exp}");
    assert!(export_out.path().join("adjust.ajp.json").is_file());

    // `event list --client <dir>` alias parses cleanly (even when rom has no event_list.evl)
    let (r_ev, _) = run_args(&["event", "list", "--client", text(&native)]);
    assert!(matches!(r_ev, Err(Failure::Input(_))), "{r_ev:?}");
}

fn unreachable_usage() {}
