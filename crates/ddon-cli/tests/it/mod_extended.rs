//! `mod build` and `mod check` for extended entry types: audio (`.wav`/`.flac`), `.dds` and
//! multi-layer `.png` textures, BMFont `.fnt` fonts, GUI `.gui.json`/`.gui.yaml` screens, and
//! extracted `.spkg` shader package directories.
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
use ddon_client::wave::{Chunk, Wave};
use ddon_client::{Layout, Text};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::ArchiveEntry;
use ddon_client_test::fixture::gui_screen::{K, P, ScreenBuilder};
use ddon_export::sound as sound_codec;
use ddon_export::texture::{Coverage, Pixels};
use rstest::rstest;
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

fn pcm16_wave(samples: &[i16]) -> Vec<u8> {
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
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    Wave {
        chunks: vec![Chunk::read(*b"fmt ", fmt), Chunk::read(*b"data", data)],
        trailer: Vec::new(),
    }
    .write(Layout::Pc)
    .expect("wave writes")
}

fn layered_texture(layers: u8) -> Vec<u8> {
    let subresources = (0..layers)
        .map(|layer| {
            let base = layer.saturating_mul(20).saturating_add(10);
            [base, 40, 80, 255].repeat(16)
        })
        .collect();
    Texture::V209d(Image {
        header: Header {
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
        },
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
    wave: Vec<u8>,
    tex_single: Vec<u8>,
    tex_multi: Vec<u8>,
    font: Vec<u8>,
    font_page: Vec<u8>,
    gui: Vec<u8>,
    spkg: Vec<u8>,
}

impl ClientFixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let build = "02030004".parse().expect("valid build");
        let wave = pcm16_wave(&[100, -100, 200, -200]);
        let tex_single = layered_texture(1);
        let tex_multi = layered_texture(2);
        let font = sample_font();
        let font_page = ycca_page();
        let gui = sample_gui();
        let spkg = sample_shader_package();

        let client = SyntheticClient::pc(Some(build)).archive(
            ARCHIVE,
            &[
                ArchiveEntry {
                    path: "sound\\beep",
                    class: Wave::CLASS,
                    bytes: wave.clone(),
                },
                ArchiveEntry {
                    path: "tex\\single",
                    class: Texture::CLASS,
                    bytes: tex_single.clone(),
                },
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
                    bytes: font_page.clone(),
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
            wave,
            tex_single,
            tex_multi,
            font,
            font_page,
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
    let out = tempfile::tempdir().expect("tempdir");
    let rom = client.rom();
    let (r_build, o_build) = run_args(&[
        "mod",
        "build",
        text(mod_dir),
        "--client",
        text(&rom),
        "-o",
        text(out.path()),
    ]);
    assert!(r_build.is_ok(), "{r_build:?}: {o_build}");
    let (r_check, o_check) = run_args(&[
        "mod",
        "check",
        text(mod_dir),
        text(out.path()),
        "--client",
        text(&rom),
    ]);
    assert!(r_check.is_ok(), "{r_check:?}: {o_check}");
    o_check
}

#[test]
fn mod_build_and_check_audio_wav_and_flac() {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let edited_pcm = sound_codec::Pcm {
        encoding: "PCM16",
        channels: 1,
        sample_rate: 22_050,
        samples: vec![300, -300, 400, -400],
    };
    let wav = sound_codec::encode_wav(&edited_pcm).expect("wav");
    std::fs::write(mod_dir.path().join("beep.wav"), wav).expect("write wav");
    write_single_mod(
        mod_dir.path(),
        "beep.wav",
        None,
        "sound/beep.xsew",
        &client.wave,
    );
    let out = build_and_check(mod_dir.path(), &client);
    assert!(
        out.contains("sound\tobj/pack.arc\tsound/beep.xsew"),
        "{out}"
    );

    let flac = sound_codec::encode_flac(&edited_pcm).expect("flac");
    std::fs::write(mod_dir.path().join("beep.flac"), flac).expect("write flac");
    write_single_mod(
        mod_dir.path(),
        "beep.flac",
        None,
        "sound/beep.xsew",
        &client.wave,
    );
    let out_flac = build_and_check(mod_dir.path(), &client);
    assert!(
        out_flac.contains("sound\tobj/pack.arc\tsound/beep.xsew"),
        "{out_flac}"
    );
}

#[test]
fn mod_build_and_check_texture_dds_and_multilayer_png() {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");

    // DDS from single texture
    let tex = Texture::read(&client.tex_single, Layout::Pc).expect("reads tex");
    let image = ddon_export::texture::image_of(&tex).expect("image");
    let dds = Pixels::of(image, Layout::Pc)
        .expect("pixels")
        .dds()
        .expect("dds");
    std::fs::write(mod_dir.path().join("single.dds"), dds).expect("write dds");
    write_single_mod(
        mod_dir.path(),
        "single.dds",
        None,
        "tex/single.tex",
        &client.tex_single,
    );
    let out_dds = build_and_check(mod_dir.path(), &client);
    assert!(
        out_dds.contains("texture\tobj/pack.arc\ttex/single.tex\tdds identical"),
        "{out_dds}"
    );

    // Multi-layer PNGs (layer 0 and layer 1)
    let mod_multi = tempfile::tempdir().expect("tempdir");
    let tex_m = Texture::read(&client.tex_multi, Layout::Pc).expect("reads tex");
    let pngs = ddon_export::texture::to_png(&tex_m, Layout::Pc, 0, Coverage::Colour).expect("pngs");
    assert_eq!(pngs.len(), 2);
    let mut img1 = image::load_from_memory(&pngs[1]).expect("png1").to_rgba8();
    img1.put_pixel(0, 0, image::Rgba([250, 10, 20, 255]));
    let mut bytes1 = std::io::Cursor::new(Vec::new());
    img1.write_to(&mut bytes1, image::ImageFormat::Png)
        .expect("encode png1");
    std::fs::write(mod_multi.path().join("multi.0.png"), &pngs[0]).expect("write 0");
    std::fs::write(mod_multi.path().join("multi.1.png"), bytes1.into_inner()).expect("write 1");
    write_single_mod(
        mod_multi.path(),
        "multi.0.png",
        None,
        "tex/multi.tex",
        &client.tex_multi,
    );
    let out_multi = build_and_check(mod_multi.path(), &client);
    assert!(
        out_multi.contains("texture\tobj/pack.arc\ttex/multi.tex\ttexels 32\tdiffering 0"),
        "{out_multi}"
    );
}

#[test]
fn mod_build_and_check_bmfont_gfd() {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");

    let gfd = GuiFont::read(&client.font, Layout::Pc).expect("gfd");
    let page_tex = Texture::read(&client.font_page, Layout::Pc).expect("page tex");
    let exported =
        ddon_export::font::export(&gfd, "test_font", &[page_tex], Layout::Pc).expect("export");
    std::fs::write(mod_dir.path().join("test_font.fnt"), &exported.text).expect("fnt");
    std::fs::write(
        mod_dir.path().join("test_font.ddon.json"),
        &exported.sidecar,
    )
    .expect("sidecar");
    for page in &exported.pages {
        std::fs::write(mod_dir.path().join(&page.file), &page.png).expect("page png");
    }
    write_single_mod(
        mod_dir.path(),
        "test_font.fnt",
        Some("test_font.ddon.json"),
        "ui/font/test_font.gfd",
        &client.font,
    );
    let out = build_and_check(mod_dir.path(), &client);
    assert!(
        out.contains("font\tobj/pack.arc\tui/font/test_font.gfd\tidentical"),
        "{out}"
    );
}

#[rstest]
#[case::json(false, "screen.gui.json")]
#[case::yaml(true, "screen.gui.yaml")]
fn mod_build_and_check_gui_document(#[case] yaml: bool, #[case] doc_name: &str) {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");

    let mut doc = ddon_export::gui::export_document(&client.gui, Layout::Pc, None).expect("export");
    doc.animations[0].objects[0].children[0].init_params[0].value =
        ddon_export::gui::ParamValueDoc::Float(F32(42.0));
    let doc_bytes = if yaml {
        serde_saphyr::to_string(&doc).expect("yaml").into_bytes()
    } else {
        serde_json::to_vec_pretty(&doc).expect("json")
    };
    std::fs::write(mod_dir.path().join(doc_name), doc_bytes).expect("write gui doc");
    write_single_mod(mod_dir.path(), doc_name, None, "ui/screen.gui", &client.gui);
    let out = build_and_check(mod_dir.path(), &client);
    assert!(
        out.contains("gui\tobj/pack.arc\tui/screen.gui\tidentical"),
        "{out}"
    );
}

#[test]
fn mod_build_and_check_shader_package_dir() {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let raw_spkg = mod_dir.path().join("raw.spkg");
    std::fs::write(&raw_spkg, &client.spkg).expect("write spkg");
    let spkg_dir = mod_dir.path().join("pkg_extracted");
    let (r_ext, o_ext) = run_args(&["shader", "extract", text(&raw_spkg), "-o", text(&spkg_dir)]);
    assert!(r_ext.is_ok(), "{o_ext}");

    // Modify program 0's file slightly (still valid token stream: flip operand index or keep valid)
    let listing: Value = serde_json::from_slice(
        &std::fs::read(spkg_dir.join("programs.json")).expect("programs.json"),
    )
    .expect("json");
    let prog1 = listing["programs"][1]["file"].as_str().expect("file");
    let new_ps: Vec<u8> = [
        0xffff_0300u32,
        0x0200_0001u32,
        0x800f_0801u32,
        0x90e4_0000u32,
        0x0000_ffffu32,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    std::fs::write(spkg_dir.join(prog1), new_ps).expect("write modified ps");

    write_single_mod(
        mod_dir.path(),
        "pkg_extracted",
        None,
        "shader/pkg.spkg",
        &client.spkg,
    );
    let out = build_and_check(mod_dir.path(), &client);
    assert!(
        out.contains("shader\tobj/pack.arc\tshader/pkg.spkg\tidentical (2 programs)"),
        "{out}"
    );
}

#[test]
fn mod_check_flags_mismatch_and_mod_build_refuses_wrong_class_for_extended_types() {
    let client = ClientFixture::new();
    let mod_dir = tempfile::tempdir().expect("tempdir");
    let edited_pcm = sound_codec::Pcm {
        encoding: "PCM16",
        channels: 1,
        sample_rate: 22_050,
        samples: vec![300, -300, 400, -400],
    };
    let wav = sound_codec::encode_wav(&edited_pcm).expect("wav");
    std::fs::write(mod_dir.path().join("beep.wav"), wav).expect("write wav");
    write_single_mod(
        mod_dir.path(),
        "beep.wav",
        None,
        "sound/beep.xsew",
        &client.wave,
    );

    let out_dir = tempfile::tempdir().expect("tempdir");
    let rom = client.rom();
    let (r_build, o_build) = run_args(&[
        "mod",
        "build",
        text(mod_dir.path()),
        "--client",
        text(&rom),
        "-o",
        text(out_dir.path()),
    ]);
    assert!(r_build.is_ok(), "{o_build}");

    // Edit the wav again after building so mod check detects the mismatch
    let other_pcm = sound_codec::Pcm {
        encoding: "PCM16",
        channels: 1,
        sample_rate: 22_050,
        samples: vec![900, -900, 1000, -1000],
    };
    std::fs::write(
        mod_dir.path().join("beep.wav"),
        sound_codec::encode_wav(&other_pcm).expect("wav"),
    )
    .expect("rewrite wav");
    let (r_check, o_check) = run_args(&[
        "mod",
        "check",
        text(mod_dir.path()),
        text(out_dir.path()),
        "--client",
        text(&rom),
    ]);
    assert!(
        matches!(r_check, Err(Failure::Findings(1))),
        "{r_check:?}: {o_check}"
    );

    // Wrong class refusal: WAV file pointed at rTexture entry
    write_single_mod(
        mod_dir.path(),
        "beep.wav",
        None,
        "tex/single.tex",
        &client.tex_single,
    );
    let out2 = tempfile::tempdir().expect("tempdir");
    let (r_wrong, o_wrong) = run_args(&[
        "mod",
        "build",
        text(mod_dir.path()),
        "--client",
        text(&rom),
        "-o",
        text(out2.path()),
    ]);
    assert!(
        matches!(r_wrong, Err(Failure::Findings(1))),
        "{r_wrong:?}: {o_wrong}"
    );
}
