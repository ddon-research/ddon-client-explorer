//! Microbenchmarks for `ddon-export` hot paths: SM3-to-naga shader translation and PNG import
//! with mipmap generation and BC1 encoding over synthetic fixtures.

#![expect(
    clippy::expect_used,
    reason = "benchmarks fail by panicking on invalid synthetic fixtures"
)]

use ddon_client::Layout;
use ddon_client::texture::{Header, Image, Texture};
use ddon_client_test::fixture::shader::sm3;
use ddon_export::shader;
use ddon_export::texture::{Coverage, Picture, Pngs, encode_rgba_png, import};
use divan::{AllocProfiler, Bencher, black_box};

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

fn synthetic_ps_code() -> Vec<u8> {
    let body = vec![
        sm3::dcl(5, 0, sm3::INPUT, 0),
        sm3::dcl_sampler(2, 0),
        sm3::def(0, [0.85, 0.72, 0.61, 1.0]),
        sm3::def(1, [0.25, 0.50, 0.75, 1.0]),
        // texld r0, v0, s0
        sm3::op(
            66,
            0,
            &[
                sm3::dst(sm3::TEMP, 0, sm3::MASK_XYZW),
                sm3::src(sm3::INPUT, 0),
                sm3::src(sm3::SAMPLER, 0),
            ],
        ),
        // mul r1, r0, c0
        sm3::op(
            5,
            0,
            &[
                sm3::dst(sm3::TEMP, 1, sm3::MASK_XYZW),
                sm3::src(sm3::TEMP, 0),
                sm3::src(sm3::CONST, 0),
            ],
        ),
        // mad r1, r1, c1, r0
        sm3::op(
            4,
            0,
            &[
                sm3::dst(sm3::TEMP, 1, sm3::MASK_XYZW),
                sm3::src(sm3::TEMP, 1),
                sm3::src(sm3::CONST, 1),
                sm3::src(sm3::TEMP, 0),
            ],
        ),
        // mov oC0, r1
        sm3::op(
            1,
            0,
            &[
                sm3::dst(sm3::COLOROUT, 0, sm3::MASK_XYZW),
                sm3::src(sm3::TEMP, 1),
            ],
        ),
    ];
    sm3::assemble(sm3::PS_3_0, None, &body)
}

fn synthetic_bc1_texture_and_png(size: u32) -> (Texture, Vec<u8>) {
    let mut levels = 0_u8;
    let mut dim = size;
    while dim >= 1 {
        levels += 1;
        if dim == 1 {
            break;
        }
        dim /= 2;
    }
    let mut subresources = Vec::with_capacity(usize::from(levels));
    for level in 0..u32::from(levels) {
        let w = (size >> level).max(1);
        let h = (size >> level).max(1);
        let blocks_x = w.div_ceil(4);
        let blocks_y = h.div_ceil(4);
        subresources.push(vec![
            0u8;
            usize::try_from(blocks_x * blocks_y * 8)
                .expect("fits usize")
        ]);
    }
    let header = Header {
        attr: 0,
        prebias: 0,
        kind: 2,
        level_count: levels,
        width: u16::try_from(size).expect("size fits u16"),
        height: u16::try_from(size).expect("size fits u16"),
        array_count: 1,
        format: 19,
        depth: 1,
        auto_resize: false,
        render_target: false,
        use_vtf: false,
    };
    let like = Texture::V209d(Image {
        header,
        sh_factor: None,
        subresources,
    });
    let mut rgba = Vec::with_capacity(usize::try_from(size * size * 4).expect("fits usize"));
    for y in 0..size {
        for x in 0..size {
            let r = u8::try_from((x.wrapping_mul(3) ^ y) & 0xff).expect("masked byte");
            let g = u8::try_from((y.wrapping_mul(5) + x) & 0xff).expect("masked byte");
            let b = u8::try_from((x ^ y.wrapping_mul(7)) & 0xff).expect("masked byte");
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let png = encode_rgba_png(size, size, rgba).expect("synthetic png encodes");
    (like, png)
}

#[divan::bench]
fn sm3_to_naga_translate(bencher: Bencher<'_, '_>) {
    let code = synthetic_ps_code();
    bencher.bench_local(|| {
        let translated = shader::translate(&code).expect("sm3 translates to naga");
        black_box(translated.wgsl().expect("naga writes wgsl"))
    });
}

#[divan::bench]
fn texture_import_png_mipmaps(bencher: Bencher<'_, '_>) {
    let (like, png) = synthetic_bc1_texture_and_png(128);
    let files = [png];
    bencher.bench_local(|| {
        let picture = Picture::Png(Pngs {
            files: &files,
            recorded: &[],
            coverage: Coverage::Colour,
        });
        black_box(import(picture, &like, Layout::Pc).expect("png imports to BC1 with mipmaps"))
    });
}
