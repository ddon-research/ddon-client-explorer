//! Synthetic client fixtures and payload assertion helpers for `export_io` tests.

use crate::common::{BUILD, at_once, client_of, counted, no_repaint, texture_id};
use ddon_client::browser_font::{BrowserFont, BrowserFontData, PAGES, SIDE};
use ddon_client::core::Resource;
use ddon_client::gui_font::{Font, FontChar, GuiFont};
use ddon_client::model::ModelFile;
use ddon_client::shader::Shader;
use ddon_client::shader_package::{Package, PackageData, Program, ShaderPackage, TABLE_SIZE};
use ddon_client::tbl2::types::F32;
use ddon_client::tbl2::{AdjustParam, CAdjustParam, Tbl2Body};
use ddon_client::texture::{Header, Image, Texture};
use ddon_client::{BuildNumber, Layout, Text};
use ddon_client_fs::VersionList;
use ddon_client_test::client::SyntheticClient;
use ddon_client_test::fixture::archive::{ArchiveEntry, material_file};
use ddon_client_test::fixture::collision::{PartSpec, sbc};
use ddon_client_test::fixture::model::{
    effect as model_effect, extra as model_extra, model as sample_model,
};
use ddon_gui::export_io::ExportPayload;
use ddon_gui::model3d::EFFECT_FILE;
use ddon_gui::state::State;
use ddon_gui::ui::Explorer;
use egui_kittest::Harness;
use std::collections::BTreeMap;

const RGBA8: u8 = 7;
const YCCA: u8 = 43;

pub(super) fn adjust_bytes(param: f32) -> Vec<u8> {
    AdjustParam::V256(Tbl2Body {
        head: (),
        records: vec![CAdjustParam { param: F32(param) }],
    })
    .write(Layout::Pc)
    .expect("adjust param writes")
}

fn rgba_texture(width: u16, height: u16, pixels: Vec<u8>) -> Vec<u8> {
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width,
            height,
            array_count: 1,
            format: RGBA8,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![pixels],
    })
    .write(Layout::Pc)
    .expect("RGBA texture writes")
}

fn ycca_font_page() -> Vec<u8> {
    let mut block = vec![240, 240, 0, 0, 0, 0, 0, 0];
    block.extend([0x10, 0x7c, 0x00, 0x7c, 0x55, 0x55, 0x55, 0x55]);
    Texture::V209d(Image {
        header: Header {
            attr: 0,
            prebias: 0,
            kind: 2,
            level_count: 1,
            width: 8,
            height: 4,
            array_count: 1,
            format: YCCA,
            depth: 1,
            auto_resize: false,
            render_target: false,
            use_vtf: false,
        },
        sh_factor: None,
        subresources: vec![block.repeat(2)],
    })
    .write(Layout::Pc)
    .expect("YCCA page writes")
}

fn gui_font_bytes(page_path: &str) -> Vec<u8> {
    GuiFont::V10C06(Font {
        attr: 0,
        suffix: 0,
        font_type: 1,
        font_size: 16,
        texture_num: 1,
        max_ascent: 12.0,
        max_descent: 4.0,
        descents: vec![F32(0.0)],
        texture_path: Text::from(page_path),
        chars: vec![FontChar {
            code: u32::from(b'A'),
            texture_index: 0,
            u: 0,
            v: 0,
            tw: 4,
            th: 4,
            w: 4,
            ..FontChar::default()
        }],
        dynamic: None,
    })
    .write(Layout::Pc)
    .expect("GUI font writes")
}

fn browser_font_bytes() -> Vec<u8> {
    let pages: [Vec<u8>; PAGES] = std::array::from_fn(|_| vec![0u8; SIDE * SIDE]);
    let data = BrowserFontData::from_coverage_pages(&pages).expect("browser font pages build");
    BrowserFont::V20140000(data)
        .write(Layout::Pc)
        .expect("browser font writes")
}

fn wave_pcm16(channels: u16, sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let mut format = Vec::new();
    for half in [1u16, channels] {
        format.extend(half.to_le_bytes());
    }
    for word in [sample_rate, sample_rate * 2 * u32::from(channels)] {
        format.extend(word.to_le_bytes());
    }
    for half in [2 * channels, 16u16] {
        format.extend(half.to_le_bytes());
    }
    let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut body = b"WAVE".to_vec();
    for (id, chunk) in [(*b"fmt ", format), (*b"data", data)] {
        body.extend(id);
        body.extend(u32::try_from(chunk.len()).expect("small").to_le_bytes());
        body.extend(chunk);
    }
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(body.len()).expect("small").to_le_bytes());
    out.extend(body);
    out
}

fn bank_bytes(paths: &[&str]) -> Vec<u8> {
    let wave_id = ddon_client::dti::type_id_of_class("rSoundSourceMSADPCM").expect("wave id");
    let mut file = b"SBKR".to_vec();
    for word in [4u32, 0, u32::try_from(paths.len()).expect("few"), 0] {
        file.extend(word.to_le_bytes());
    }
    for path in paths {
        file.extend(path.as_bytes());
        file.push(0);
        let mut element = wave_id.to_le_bytes().to_vec();
        element.resize(0x50, 0);
        file.extend(element);
    }
    file
}

fn minimal_vs30_tokens() -> Vec<u8> {
    let kind = |k: u32| ((k & 7) << 28) | (((k >> 3) & 3) << 11);
    let dst = |reg: u32, num: u32, mask: u32| 0x8000_0000 | kind(reg) | (mask << 16) | num;
    let src = |reg: u32, num: u32| 0x8000_0000 | kind(reg) | (0xe4 << 16) | num;
    let op = |opcode: u32, params: &[u32]| -> Vec<u32> {
        let len = u32::try_from(params.len()).expect("few");
        let mut v = vec![opcode | (len << 24)];
        v.extend_from_slice(params);
        v
    };
    let mut words = vec![0xfffe_0300u32];
    words.extend(op(31, &[0x8000_0000, dst(1, 0, 0xf)]));
    words.extend(op(31, &[0x8000_0000, dst(6, 0, 0xf)]));
    words.extend(op(1, &[dst(6, 0, 0xf), src(1, 0)]));
    words.push(0x0000_ffff);
    words.into_iter().flat_map(u32::to_le_bytes).collect()
}

fn shader_package_bytes() -> Vec<u8> {
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets: vec![0; TABLE_SIZE],
            shaders: Vec::new(),
            params: Vec::new(),
            resources: Vec::new(),
            vertex: vec![Program {
                reserved: false,
                compiled: true,
                regcount: 1,
                crc: 0,
                code: minimal_vs30_tokens(),
            }],
            pixel: Vec::new(),
            geometry: Vec::new(),
            tables: Vec::new(),
            inputs: Vec::new(),
        }),
    }
    .write(Layout::Pc)
    .expect("shader package writes")
}

pub(super) fn effect_bytes() -> Vec<u8> {
    let mut eff = model_effect(&model_extra(vec![], &[]));
    if let Some(Some(object)) = eff.objects.get_mut(2) {
        object.kind = ddon_client::shader::CBUFFER;
    }
    Shader::V33(eff).write(Layout::Pc).expect("effect writes")
}

fn model_bytes() -> Vec<u8> {
    ModelFile::V210(sample_model(&model_extra(vec![], &[]), 0))
        .write(Layout::Pc)
        .expect("model writes")
}

fn collision_bytes() -> Vec<u8> {
    sbc(&[PartSpec {
        vertices: 3,
        triangles: &[([0, 1, 2], 0, 0)],
    }])
}

pub(super) fn open_client_state(client: &SyntheticClient) -> State {
    let mut state = State::new(at_once(), no_repaint()).expect("state builds");
    let source = counted(client);
    state.open(client_of(
        source,
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    state.receive();
    state
}

pub(super) fn open_explorer(client: &SyntheticClient) -> Harness<'static, Explorer> {
    let mut explorer = Explorer::new(at_once(), no_repaint()).expect("explorer builds");
    explorer.set_search_debounce(0.0);
    let source = counted(client);
    explorer.state.open(client_of(
        source,
        VersionList::Recorded(BuildNumber::new(BUILD).expect("build")),
        None,
    ));
    let mut harness = Harness::builder()
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut Explorer| app.ui(ui), explorer);
    harness.run();
    harness
}

pub(super) fn select_slashed(state: &mut State, slashed: &str) {
    let idx = state
        .tree
        .entries
        .iter()
        .position(|e| e.slashed() == slashed)
        .expect("entry found in tree");
    state.select(idx);
    state.receive();
}

pub(super) fn expect_single_file(
    payload: ExportPayload,
) -> (String, Vec<u8>, BTreeMap<String, Vec<u8>>) {
    match payload {
        ExportPayload::SingleFile {
            default_name,
            bytes,
            sidecars,
            ..
        } => (default_name, bytes, sidecars),
        other => {
            assert!(
                matches!(other, ExportPayload::SingleFile { .. }),
                "expected SingleFile, got {other:?}"
            );
            (String::new(), Vec::new(), BTreeMap::new())
        }
    }
}

pub(super) fn expect_folder(payload: ExportPayload) -> BTreeMap<String, Vec<u8>> {
    match payload {
        ExportPayload::Folder { files, .. } => files,
        other => {
            assert!(
                matches!(other, ExportPayload::Folder { .. }),
                "expected Folder, got {other:?}"
            );
            BTreeMap::new()
        }
    }
}

pub(super) fn full_media_client() -> SyntheticClient {
    let tex_id = texture_id();
    let rgba_pixels = vec![
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
    ];
    let wave_a = wave_pcm16(1, 8_000, &[0, 4096, 8192, -8192, -4096, 0, 1024, -1024]);
    let wave_b = wave_pcm16(1, 8_000, &[100, 200, 300, 400, -400, -300, -200, -100]);
    SyntheticClient::pc(BuildNumber::new(BUILD))
        .loose(EFFECT_FILE, effect_bytes())
        .archive(
            "pack.arc",
            &[
                ArchiveEntry {
                    path: "param\\adjust",
                    class: "rAdjustParam",
                    bytes: adjust_bytes(2.5),
                },
                ArchiveEntry {
                    path: "obj\\m01\\m01",
                    class: "rMaterial",
                    bytes: material_file(&[(tex_id, "obj\\m01\\m01_BM")]),
                },
                ArchiveEntry {
                    path: "obj\\m01\\m01_BM",
                    class: "rTexture",
                    bytes: rgba_texture(2, 2, rgba_pixels),
                },
                ArchiveEntry {
                    path: "ui\\font\\sample",
                    class: "rGUIFont",
                    bytes: gui_font_bytes("ui\\font\\sample"),
                },
                ArchiveEntry {
                    path: "ui\\font\\sample_00",
                    class: "rTexture",
                    bytes: ycca_font_page(),
                },
                ArchiveEntry {
                    path: "browser\\fontjpn00",
                    class: "rBrowserFont",
                    bytes: browser_font_bytes(),
                },
                ArchiveEntry {
                    path: "obj\\m02\\m02",
                    class: "rModel",
                    bytes: model_bytes(),
                },
                ArchiveEntry {
                    path: "stage\\st02\\st02_h00",
                    class: "rCollision",
                    bytes: collision_bytes(),
                },
                ArchiveEntry {
                    path: "sound\\se\\wave_a",
                    class: "rSoundSourceMSADPCM",
                    bytes: wave_a,
                },
                ArchiveEntry {
                    path: "sound\\se\\wave_b",
                    class: "rSoundSourceMSADPCM",
                    bytes: wave_b,
                },
                ArchiveEntry {
                    path: "sound\\se\\bank",
                    class: "rSoundBank",
                    bytes: bank_bytes(&["sound\\se\\wave_a", "sound\\se\\wave_b"]),
                },
                ArchiveEntry {
                    path: "shader\\pkg",
                    class: "rShaderPackage",
                    bytes: shader_package_bytes(),
                },
                ArchiveEntry {
                    path: "shader\\eff",
                    class: "rShader2",
                    bytes: effect_bytes(),
                },
            ],
        )
}
