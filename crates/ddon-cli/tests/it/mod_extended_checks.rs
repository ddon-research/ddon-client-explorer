//! Coverage tests for `mod build` and `mod check` extended error and variant paths: DDS images,
//! folder-based layered PNGs, GUI mismatch, font mismatch, and shader package checks.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::{Context, Failure, run};
use ddon_client::core::Resource;
use ddon_client::gui::Gui;
use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::shader_package::{self, Package, PackageData, Program, Shader, ShaderPackage};
use ddon_client::tbl2::types::F32;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use ddon_export::texture::{Coverage, Pixels};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;
use tempfile::TempDir;

const ARCHIVE: &str = "obj/pack.arc";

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
    path.to_str().expect("UTF-8 path")
}

fn tex_header(layers: u8) -> Header {
    Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: 1,
        width: 4,
        height: 4,
        array_count: layers,
        format: 40,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    }
}

fn layered_texture(layers: u8, r_override: Option<u8>) -> Vec<u8> {
    let subresources = (0..layers)
        .map(|layer| {
            let base = if layer == 0 {
                r_override.unwrap_or_else(|| layer.saturating_mul(20).saturating_add(10))
            } else {
                layer.saturating_mul(20).saturating_add(10)
            };
            [base, 40, 80, 255].repeat(16)
        })
        .collect();
    Texture::V209d(Image {
        header: tex_header(layers),
        sh_factor: None,
        subresources,
    })
    .write(Layout::Pc)
    .expect("texture writes")
}

fn ycca_page() -> Vec<u8> {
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

fn sample_font() -> Vec<u8> {
    let font = Font {
        attr: 0,
        suffix: 2,
        font_type: 1,
        font_size: 12,
        texture_num: 1,
        max_ascent: 7.25,
        max_descent: 1.5,
        descents: vec![F32(0.0), F32(1.5)],
        texture_path: Text::from("ui\\font\\test_font"),
        chars: vec![
            FontChar {
                code: 0x20,
                texture_index: 0,
                u: 0,
                v: 0,
                offset: 1,
                tw: 2,
                th: 4,
                w: 3,
                descent_index: 1,
                invisible: true,
                ..FontChar::default()
            },
            FontChar {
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
            },
        ],
        dynamic: None,
    };
    GuiFont::V10C06(font)
        .write(Layout::Pc)
        .expect("font writes")
}

fn sample_gui() -> Vec<u8> {
    let mut builder = ScreenBuilder::new().view_size([1280, 720]);
    builder.instance("Null", "cGUIInstNull", &[], None);
    let root = builder.animation(3, "anim", &[("DEFAULT", 99)]);
    builder.instance(
        "inst",
        "cGUIInstAnimation",
        &[("AnimationId", P::Int(3))],
        Some(0),
    );
    let poly = builder.object(
        root,
        "box",
        "cGUIObjPolygon",
        &[
            ("PosX", P::Float(10.0)),
            ("Size", P::Vector([32.0, 32.0, 0.0, 0.0])),
        ],
    );
    builder.keyed(poly, 0, "PosX", &[K(0, 3, P::Float(10.0))]);
    builder.bytes()
}

fn sample_shader_package() -> Vec<u8> {
    let mov = 0x0200_0001u32;
    let end = 0x0000_ffffu32;
    let vs: Vec<u8> = [0xfffe_0300u32, mov, 0xe00f_0000, 0xa0e4_0000, end]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let ps: Vec<u8> = [0xffff_0300u32, mov, 0x800f_0800, 0x90e4_0000, end]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let program = |code| Program {
        reserved: false,
        compiled: true,
        regcount: 2,
        crc: 0,
        code,
    };
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; shader_package::TABLE_SIZE],
            shaders: vec![Shader::default()],
            params: vec![0x0606_0606],
            resources: vec![0x170],
            inputs: Vec::new(),
            vertex: vec![program(vs)],
            pixel: vec![program(ps)],
            geometry: Vec::new(),
            tables: Vec::new(),
        }),
    }
    .write(Layout::Pc)
    .expect("shader package writes")
}

struct ClientFixture {
    dir: TempDir,
    tex_multi: Vec<u8>,
    font: Vec<u8>,
    gui: Vec<u8>,
    spkg: Vec<u8>,
}

impl ClientFixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let build = "02030004".parse().expect("valid build");
        let tex_multi = layered_texture(2, None);
        let font = sample_font();
        let font_page = ycca_page();
        let gui = sample_gui();
        let spkg = sample_shader_package();

        let client = SyntheticClient::pc(Some(build)).archive(
            ARCHIVE,
            &[
                ArchiveEntry {
                    path: "tex\\multi",
                    class: Texture::CLASS,
                    bytes: tex_multi.clone(),
                },
                ArchiveEntry {
                    path: "ui\\font\\test_font",
                    class: GuiFont::CLASS,
                    bytes: font.clone(),
                },
                ArchiveEntry {
                    path: "ui\\font\\test_font_00_HQ",
                    class: Texture::CLASS,
                    bytes: font_page,
                },
                ArchiveEntry {
                    path: "ui\\screen",
                    class: Gui::CLASS,
                    bytes: gui.clone(),
                },
                ArchiveEntry {
                    path: "shader\\pkg",
                    class: ShaderPackage::CLASS,
                    bytes: spkg.clone(),
                },
            ],
        );
        for file in client.install_files() {
            let dest = dir.path().join(&file.path);
            std::fs::create_dir_all(dest.parent().expect("parent")).expect("mkdir");
            std::fs::write(dest, &file.bytes).expect("write");
        }
        Self {
            dir,
            tex_multi,
            font,
            gui,
            spkg,
        }
    }

    fn rom(&self) -> std::path::PathBuf {
        self.dir.path().join("nativePC/rom")
    }
}

fn write_single_mod(
    mod_dir: &Path,
    document: &str,
    sidecar: Option<&str>,
    entry: &str,
    base: &[u8],
) {
    let manifest = json!({
        "client": "02030004",
        "files": [{
            "document": document,
            "sidecar": sidecar,
            "archive": ARCHIVE,
            "entry": entry,
            "base_sha256": base16ct::lower::encode_string(&Sha256::digest(base)),
        }]
    });
    std::fs::write(
        mod_dir.join("mod.json"),
        serde_json::to_vec_pretty(&manifest).expect("json"),
    )
    .expect("writes mod.json");
}

fn build_and_check(mod_dir: &Path, client: &ClientFixture) -> String {
    let out_dir = tempfile::tempdir().expect("tempdir");
    let rom = client.rom();
    let (r_build, o_build) = run_args(&[
        "mod",
        "build",
        text(mod_dir),
        "--client",
        text(&rom),
        "-o",
        text(out_dir.path()),
    ]);
    assert!(r_build.is_ok(), "{r_build:?}: {o_build}");
    let (r_check, o_check) = run_args(&[
        "mod",
        "check",
        text(mod_dir),
        text(out_dir.path()),
        "--client",
        text(&rom),
    ]);
    assert!(r_check.is_ok(), "{r_check:?}: {o_check}");
    o_check
}

#[test]
fn mod_build_and_check_dds_and_folder_png_variants() {
    let client = ClientFixture::new();
    let rom = client.rom();
    let tex_multi = Texture::read(&client.tex_multi, Layout::Pc).expect("multi tex");
    let image = ddon_export::texture::image_of(&tex_multi).expect("image");
    let dds = Pixels::of(image, Layout::Pc)
        .expect("pixels")
        .dds()
        .expect("dds");
    let mod_dds = tempfile::tempdir().expect("tempdir");
    std::fs::write(mod_dds.path().join("multi.dds"), &dds).expect("write dds");
    write_single_mod(
        mod_dds.path(),
        "multi.dds",
        None,
        "tex/multi.tex",
        &client.tex_multi,
    );
    let out_dds = build_and_check(mod_dds.path(), &client);
    assert!(out_dds.contains("dds identical"), "{out_dds}");

    // Folder holding numbered PNG layers (`0.png`, `1.png`)
    let pngs =
        ddon_export::texture::to_png(&tex_multi, Layout::Pc, 0, Coverage::Colour).expect("pngs");
    let mod_dir_png = tempfile::tempdir().expect("tempdir");
    let folder = mod_dir_png.path().join("layers");
    std::fs::create_dir_all(&folder).expect("mkdir layers");
    std::fs::write(folder.join("0.png"), &pngs[0]).expect("write 0");
    std::fs::write(folder.join("1.png"), &pngs[1]).expect("write 1");
    write_single_mod(
        mod_dir_png.path(),
        "layers",
        None,
        "tex/multi.tex",
        &client.tex_multi,
    );
    let out_dir = build_and_check(mod_dir_png.path(), &client);
    assert!(out_dir.contains("differing 0"), "{out_dir}");

    // Missing layer inside folder returns Findings(1)
    std::fs::remove_file(folder.join("1.png")).expect("remove layer 1");
    let out_missing = tempfile::tempdir().expect("tempdir");
    let (r_miss, o_miss) = run_args(&[
        "mod",
        "build",
        text(mod_dir_png.path()),
        "--client",
        text(&rom),
        "-o",
        text(out_missing.path()),
    ]);
    assert!(matches!(r_miss, Err(Failure::Findings(1))), "{o_miss}");
}

#[test]
fn mod_check_flags_mismatch_for_dds() {
    let client = ClientFixture::new();
    let rom = client.rom();
    let tex_multi = Texture::read(&client.tex_multi, Layout::Pc).expect("multi tex");
    let image = ddon_export::texture::image_of(&tex_multi).expect("image");
    let dds = Pixels::of(image, Layout::Pc)
        .expect("pixels")
        .dds()
        .expect("dds");
    let mod_dds = tempfile::tempdir().expect("tempdir");
    std::fs::write(mod_dds.path().join("multi.dds"), &dds).expect("write dds");
    write_single_mod(
        mod_dds.path(),
        "multi.dds",
        None,
        "tex/multi.tex",
        &client.tex_multi,
    );
    let alt_bytes = layered_texture(2, Some(250));
    let alt_tex = Texture::read(&alt_bytes, Layout::Pc).expect("alt tex");
    let alt_img = ddon_export::texture::image_of(&alt_tex).expect("alt image");
    let alt_dds = Pixels::of(alt_img, Layout::Pc)
        .expect("alt pixels")
        .dds()
        .expect("alt dds");
    let out_built = tempfile::tempdir().expect("tempdir");
    assert!(
        run_args(&[
            "mod",
            "build",
            text(mod_dds.path()),
            "--client",
            text(&rom),
            "-o",
            text(out_built.path()),
        ])
        .0
        .is_ok()
    );
    std::fs::write(mod_dds.path().join("multi.dds"), &alt_dds).expect("overwrite dds");
    let (r_chk, o_chk) = run_args(&[
        "mod",
        "check",
        text(mod_dds.path()),
        text(out_built.path()),
        "--client",
        text(&rom),
    ]);
    assert!(matches!(r_chk, Err(Failure::Findings(1))), "{o_chk}");
}

#[test]
fn mod_check_flags_mismatch_for_gui() {
    let client = ClientFixture::new();
    let rom = client.rom();
    let mod_gui = tempfile::tempdir().expect("tempdir");
    let mut doc = ddon_export::gui::export_document(&client.gui, Layout::Pc, None).expect("export");
    std::fs::write(
        mod_gui.path().join("screen.gui.json"),
        serde_json::to_vec_pretty(&doc).expect("json"),
    )
    .expect("write gui");
    write_single_mod(
        mod_gui.path(),
        "screen.gui.json",
        None,
        "ui/screen.gui",
        &client.gui,
    );
    let out_gui = tempfile::tempdir().expect("tempdir");
    assert!(
        run_args(&[
            "mod",
            "build",
            text(mod_gui.path()),
            "--client",
            text(&rom),
            "-o",
            text(out_gui.path()),
        ])
        .0
        .is_ok()
    );
    doc.animations[0].objects[0].children[0].init_params[0].value =
        ddon_export::gui::ParamValueDoc::Float(F32(99.0));
    std::fs::write(
        mod_gui.path().join("screen.gui.json"),
        serde_json::to_vec_pretty(&doc).expect("json2"),
    )
    .expect("rewrite gui");
    let (r_gui, _) = run_args(&[
        "mod",
        "check",
        text(mod_gui.path()),
        text(out_gui.path()),
        "--client",
        text(&rom),
    ]);
    assert!(matches!(r_gui, Err(Failure::Findings(1))));
}

#[test]
fn mod_check_flags_mismatch_for_font_archive_page() {
    let client = ClientFixture::new();
    let rom = client.rom();
    let mod_font = tempfile::tempdir().expect("tempdir");
    let gfd = GuiFont::read(&client.font, Layout::Pc).expect("gfd");
    let page_tex = Texture::read(&ycca_page(), Layout::Pc).expect("page tex");
    let exported =
        ddon_export::font::export(&gfd, "test_font", &[page_tex], Layout::Pc).expect("export");
    std::fs::write(mod_font.path().join("test_font.fnt"), &exported.text).expect("fnt");
    std::fs::write(
        mod_font.path().join("test_font.ddon.json"),
        &exported.sidecar,
    )
    .expect("sidecar");
    for page in &exported.pages {
        std::fs::write(mod_font.path().join(&page.file), &page.png).expect("page png");
    }
    write_single_mod(
        mod_font.path(),
        "test_font.fnt",
        Some("test_font.ddon.json"),
        "ui/font/test_font.gfd",
        &client.font,
    );
    let out_font = tempfile::tempdir().expect("tempdir");
    assert!(
        run_args(&[
            "mod",
            "build",
            text(mod_font.path()),
            "--client",
            text(&rom),
            "-o",
            text(out_font.path()),
        ])
        .0
        .is_ok()
    );
    let text_fnt = String::from_utf8_lossy(&exported.text).replace("xadvance=4", "xadvance=9");
    std::fs::write(mod_font.path().join("test_font.fnt"), text_fnt.as_bytes()).expect("mutate fnt");
    let (r_font, _) = run_args(&[
        "mod",
        "check",
        text(mod_font.path()),
        text(out_font.path()),
        "--client",
        text(&rom),
    ]);
    assert!(matches!(r_font, Err(Failure::Findings(1))));
}

#[test]
fn mod_check_flags_mismatch_for_shader_dir() {
    let client = ClientFixture::new();
    let rom = client.rom();
    let mod_sh = tempfile::tempdir().expect("tempdir");
    let raw_spkg = mod_sh.path().join("raw.spkg");
    std::fs::write(&raw_spkg, &client.spkg).expect("spkg");
    let spkg_dir = mod_sh.path().join("pkg_extracted");
    assert!(
        run_args(&["shader", "extract", text(&raw_spkg), "-o", text(&spkg_dir)])
            .0
            .is_ok()
    );
    write_single_mod(
        mod_sh.path(),
        "pkg_extracted",
        None,
        "shader/pkg.spkg",
        &client.spkg,
    );
    let out_sh = tempfile::tempdir().expect("tempdir");
    assert!(
        run_args(&[
            "mod",
            "build",
            text(mod_sh.path()),
            "--client",
            text(&rom),
            "-o",
            text(out_sh.path()),
        ])
        .0
        .is_ok()
    );
    let listing: Value = serde_json::from_slice(
        &std::fs::read(spkg_dir.join("programs.json")).expect("programs.json"),
    )
    .expect("json");
    let prog1 = listing["programs"][1]["file"].as_str().expect("file");
    let alt_ps: Vec<u8> = [
        0xffff_0300u32,
        0x0200_0001u32,
        0x800f_0801u32,
        0x90e4_0000u32,
        0x0000_ffffu32,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    std::fs::write(spkg_dir.join(prog1), alt_ps).expect("mutate ps");
    let (r_sh, _) = run_args(&[
        "mod",
        "check",
        text(mod_sh.path()),
        text(out_sh.path()),
        "--client",
        text(&rom),
    ]);
    assert!(matches!(r_sh, Err(Failure::Findings(1))));
}
