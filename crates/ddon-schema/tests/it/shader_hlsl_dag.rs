//! Basic-block DAG idiom folding, clobber guards, loop induction, and matrix array indexing.

use super::shader_hlsl::{
    COLOROUT, CONST, CONSTINT, END, INPUT, OUTPUT, TEMP, XYZW, bytes, dst, op, pixel, scalar_src,
    src, statements,
};
use ddon_schema::shader_package::hlsl;
use ddon_schema::shader_package::sm3;

#[test]
fn row_major_float4x4_array_relative_indexing_round_trips() {
    let orig = bytes(&[
        0xfffe0300, 0x001ffffe, 0x42415443, 0x0000001c, 0x0000004f, 0xfffe0300, 0x00000001,
        0x0000001c, 0x00000108, 0x00000048, 0x00000030, 0x00000002, 0x00020010, 0x00000038,
        0x00000000, 0x7374616d, 0xababab00, 0x00030002, 0x00040004, 0x00000004, 0x00000000,
        0x335f7376, 0x4d00305f, 0x6f726369, 0x74666f73, 0x29522820, 0x534c4820, 0x6853204c,
        0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072, 0xab00312e, 0x05000051, 0xa00f0010,
        0x40800000, 0x00000000, 0x00000000, 0x00000000, 0x0200001f, 0x80000000, 0x900f0000,
        0x0200001f, 0x80000005, 0x900f0001, 0x0200001f, 0x80000000, 0xe00f0000, 0x0300000c,
        0x80010000, 0x90000001, 0x91000001, 0x02000013, 0x80020000, 0x90000001, 0x03000002,
        0x80040000, 0x81550000, 0x90000001, 0x0300000c, 0x80020000, 0x81550000, 0x80550000,
        0x04000004, 0x80010000, 0x80000000, 0x80550000, 0x80aa0000, 0x03000005, 0x80010000,
        0x80000000, 0xa0000010, 0x0200002e, 0xb0010000, 0x80000000, 0x04000005, 0x800f0000,
        0x90550000, 0xa0e42001, 0xb0000000, 0x05000004, 0x800f0000, 0x90000000, 0xa0e42000,
        0xb0000000, 0x80e40000, 0x05000004, 0x800f0000, 0x90aa0000, 0xa0e42002, 0xb0000000,
        0x80e40000, 0x05000004, 0xe00f0000, 0x90ff0000, 0xa0e42003, 0xb0000000, 0x80e40000,
        0x0000ffff,
    ]);
    let text = hlsl::decompile(&orig).expect("decompiles");
    assert!(text.contains("a0.x = round(r0.x);"));
    assert!(text.contains("mats[(int)a0.x / 4][(int)a0.x % 4]"));
    assert!(text.contains("mats[((int)a0.x + 3) / 4][((int)a0.x + 3) % 4]"));
    let recomp = bytes(&[
        0xfffe0300, 0x001ffffe, 0x42415443, 0x0000001c, 0x0000004f, 0xfffe0300, 0x00000001,
        0x0000001c, 0x00000108, 0x00000048, 0x00000030, 0x00000002, 0x00020010, 0x00000038,
        0x00000000, 0x7374616d, 0xababab00, 0x00030002, 0x00040004, 0x00000004, 0x00000000,
        0x335f7376, 0x4d00305f, 0x6f726369, 0x74666f73, 0x29522820, 0x534c4820, 0x6853204c,
        0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072, 0xab00312e, 0x05000051, 0xa00f0010,
        0x3f800000, 0x40000000, 0x40400000, 0x00000000, 0x05000051, 0xa00f0011, 0x40800000,
        0x41800000, 0x3e800000, 0xc1000000, 0x0200001f, 0x80000000, 0x900f0000, 0x0200001f,
        0x80000005, 0x900f0001, 0x0200001f, 0x80000000, 0xe00f0000, 0x0300000c, 0x80010000,
        0x90000001, 0x91000001, 0x02000013, 0x80020000, 0x90000001, 0x03000002, 0x80040000,
        0x81550000, 0x90000001, 0x0300000c, 0x80020000, 0x81550000, 0x80550000, 0x04000004,
        0x80010000, 0x80000000, 0x80550000, 0x80aa0000, 0x03000005, 0x80030000, 0x80000000,
        0xa0e40011, 0x0300000d, 0x80020000, 0x80550000, 0x81550000, 0x04000004, 0x80020000,
        0x80550000, 0xa1ff0011, 0xa1000011, 0x02000006, 0x80040000, 0x80550000, 0x03000005,
        0x80040000, 0x80aa0000, 0x80000000, 0x02000013, 0x80040000, 0x80aa0000, 0x03000005,
        0x80020000, 0x80aa0000, 0x80550000, 0x02000013, 0x80040000, 0x80550000, 0x03000002,
        0x80080000, 0x80550000, 0x81aa0000, 0x0300000c, 0x80020000, 0x80550000, 0x81550000,
        0x0300000c, 0x80040000, 0x81aa0000, 0x80aa0000, 0x04000004, 0x80020000, 0x80550000,
        0x80aa0000, 0x80ff0000, 0x03000002, 0x80020000, 0x80550000, 0x80000000, 0x03000002,
        0x800d0000, 0x80000000, 0xa0940010, 0x0200002e, 0xb0010000, 0x80550000, 0x03000005,
        0x800f0001, 0x80a00000, 0xa0880011, 0x0300000d, 0x80050001, 0x80e40001, 0x81e40001,
        0x04000004, 0x80050001, 0x80e40001, 0xa1ff0011, 0xa1000011, 0x02000006, 0x80020000,
        0x80000001, 0x03000005, 0x80010000, 0x80550000, 0x80000000, 0x02000013, 0x80010000,
        0x80000000, 0x03000005, 0x80010000, 0x80000000, 0x80000001, 0x02000013, 0x80020000,
        0x80000000, 0x03000002, 0x80010001, 0x80000000, 0x81550000, 0x0300000c, 0x80010000,
        0x80000000, 0x81000000, 0x0300000c, 0x80020000, 0x81550000, 0x80550000, 0x04000004,
        0x80010000, 0x80000000, 0x80550000, 0x80000001, 0x02000013, 0x80030002, 0x80ed0001,
        0x03000002, 0x800c0002, 0x80d40001, 0x81440002, 0x0300000c, 0x80030002, 0x81e40002,
        0x80e40002, 0x0300000c, 0x80030001, 0x80ed0001, 0x81ed0001, 0x04000004, 0x80030001,
        0x80e40001, 0x80e40002, 0x80ee0002, 0x03000005, 0x80030001, 0x80e40001, 0xa0000011,
        0x03000002, 0x80010000, 0x80000000, 0x80000001, 0x0200002e, 0xb0020000, 0x80000000,
        0x04000005, 0x800f0002, 0x90550000, 0xa0e42000, 0xb0550000, 0x05000004, 0x800f0002,
        0x90000000, 0xa0e42000, 0xb0000000, 0x80e40002, 0x02000006, 0x80010000, 0x80aa0001,
        0x03000005, 0x80010000, 0x80000000, 0x80aa0000, 0x02000013, 0x80010000, 0x80000000,
        0x03000005, 0x80010000, 0x80000000, 0x80aa0001, 0x02000013, 0x80020000, 0x80000000,
        0x03000002, 0x80040000, 0x80000000, 0x81550000, 0x0300000c, 0x80010000, 0x80000000,
        0x81000000, 0x0300000c, 0x80020000, 0x81550000, 0x80550000, 0x04000004, 0x80010000,
        0x80000000, 0x80550000, 0x80aa0000, 0x03000002, 0x80010000, 0x80000000, 0x80550001,
        0x0200002e, 0xb0010000, 0x80000000, 0x05000004, 0x800f0001, 0x90aa0000, 0xa0e42000,
        0xb0000000, 0x80e40002, 0x03000005, 0x80030000, 0x80ff0000, 0xa0e80011, 0x0300000d,
        0x80010000, 0x80000000, 0x81000000, 0x04000004, 0x80010000, 0x80000000, 0xa1ff0011,
        0xa1000011, 0x02000006, 0x80040000, 0x80000000, 0x03000005, 0x80040000, 0x80aa0000,
        0x80ff0000, 0x02000013, 0x80040000, 0x80aa0000, 0x03000005, 0x80010000, 0x80aa0000,
        0x80000000, 0x02000013, 0x80040000, 0x80000000, 0x03000002, 0x80080000, 0x80000000,
        0x81aa0000, 0x0300000c, 0x80010000, 0x80000000, 0x81000000, 0x0300000c, 0x80040000,
        0x81aa0000, 0x80aa0000, 0x04000004, 0x80010000, 0x80000000, 0x80aa0000, 0x80ff0000,
        0x02000013, 0x80040000, 0x80550000, 0x03000002, 0x80080000, 0x80550000, 0x81aa0000,
        0x0300000c, 0x80040000, 0x81aa0000, 0x80aa0000, 0x0300000c, 0x80020000, 0x80550000,
        0x81550000, 0x04000004, 0x80020000, 0x80550000, 0x80aa0000, 0x80ff0000, 0x04000004,
        0x80010000, 0x80550000, 0xa0000011, 0x80000000, 0x0200002e, 0xb0010000, 0x80000000,
        0x05000004, 0xe00f0000, 0x90ff0000, 0xa0e42000, 0xb0000000, 0x80e40001, 0x0000ffff,
    ]);
    let l1 = sm3::canonical::compare_canonical(&orig, &recomp).expect("l1");
    assert!(l1.abi_diffs.is_empty(), "ABI diffs: {:?}", l1.abi_diffs);
    assert!(matches!(
        sm3::eval::verify_equivalence(&orig, &recomp).expect("l2"),
        sm3::eval::SemanticResult::Equivalent { .. }
    ));
}

#[test]
fn interleaved_length_multi_rcp_and_partial_normalize() {
    let code = pixel(&[
        op(
            8,
            &[
                dst(TEMP, 0, 0x1),
                src(INPUT, 0, XYZW, 0),
                src(INPUT, 0, XYZW, 0),
            ],
        ),
        op(1, &[dst(TEMP, 2, 0x8), scalar_src(INPUT, 0, 3, 0)]),
        op(7, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(6, &[dst(COLOROUT, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(6, &[dst(TEMP, 1, 0x8), scalar_src(INPUT, 0, 3, 0)]),
        op(
            5,
            &[
                dst(TEMP, 1, 0x3),
                src(INPUT, 0, XYZW, 0),
                scalar_src(TEMP, 1, 3, 0),
            ],
        ),
        op(
            5,
            &[
                dst(TEMP, 2, 0x3),
                scalar_src(TEMP, 2, 3, 0),
                scalar_src(TEMP, 1, 3, 0),
            ],
        ),
        op(
            8,
            &[
                dst(TEMP, 3, 0x1),
                src(TEMP, 1, XYZW, 0),
                src(TEMP, 1, XYZW, 0),
            ],
        ),
        op(1, &[dst(TEMP, 4, 0x4), scalar_src(INPUT, 0, 2, 0)]),
        op(7, &[dst(TEMP, 3, 0x1), scalar_src(TEMP, 3, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 3, 0x3),
                src(TEMP, 1, XYZW, 0),
                scalar_src(TEMP, 3, 0, 0),
            ],
        ),
    ]);
    let stmts = statements(&code);
    assert!(
        stmts.contains(&"oC0.x = length(v0.xyz);".to_owned()),
        "{stmts:?}"
    );
    assert!(
        stmts.contains(&"r1.xy = v0.xy / v0.w;".to_owned()),
        "{stmts:?}"
    );
    assert!(
        stmts.contains(&"r2.xy = r2.ww / v0.w;".to_owned()),
        "{stmts:?}"
    );
    assert!(
        stmts.contains(&"r3.xy = normalize(r1.xyz).xy;".to_owned()),
        "{stmts:?}"
    );
}

#[test]
fn clobber_guard_and_vs_pow() {
    let code = pixel(&[
        op(1, &[dst(TEMP, 4, 0x1), scalar_src(INPUT, 0, 0, 0)]),
        op(6, &[dst(TEMP, 4, 0x2), scalar_src(TEMP, 4, 0, 0)]),
        op(1, &[dst(TEMP, 4, 0x1), scalar_src(INPUT, 0, 1, 0)]),
        op(
            5,
            &[
                dst(COLOROUT, 0, 0x8),
                scalar_src(INPUT, 0, 2, 0),
                scalar_src(TEMP, 4, 1, 0),
            ],
        ),
        op(15, &[dst(TEMP, 5, 0x1), scalar_src(INPUT, 0, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 5, 0x1),
                scalar_src(TEMP, 5, 0, 0),
                scalar_src(INPUT, 0, 1, 0),
            ],
        ),
        op(14, &[dst(COLOROUT, 0, 0x2), scalar_src(TEMP, 5, 0, 0)]),
    ]);
    let stmts = statements(&code);
    assert!(
        stmts.contains(&"r4.y = 1.0 / r4.x;".to_owned()),
        "{stmts:?}"
    );
    assert!(
        stmts.contains(&"oC0.w = v0.z * r4.y;".to_owned()),
        "{stmts:?}"
    );
    assert!(!stmts.iter().any(|s| s.contains("pow(")), "{stmts:?}");

    let mut vs_words = vec![0xfffe_0300];
    vs_words.extend(op(31, &[0x8000_0000, dst(INPUT, 0, 0xf)]));
    vs_words.extend(op(31, &[0x8000_0000, dst(OUTPUT, 0, 0xf)]));
    vs_words.extend(op(15, &[dst(TEMP, 0, 0x1), scalar_src(INPUT, 0, 0, 0)]));
    vs_words.extend(op(
        5,
        &[
            dst(TEMP, 0, 0x1),
            scalar_src(TEMP, 0, 0, 0),
            scalar_src(INPUT, 0, 1, 0),
        ],
    ));
    vs_words.extend(op(14, &[dst(OUTPUT, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]));
    vs_words.push(END);
    assert_eq!(
        statements(&bytes(&vs_words)),
        vec!["o0.x = pow(v0.x, v0.y);"]
    );
}

fn arr_ctab_vertex(body: &[Vec<u32>]) -> Vec<u8> {
    let mut vs_words = vec![
        0xfffe_0300,
        0x0016_fffe,
        0x4241_5443,
        28,
        72,
        0xfffe_0300,
        1,
        28,
        0x108,
        76,
        48,
        0x0001_0002,
        4,
        56,
        0,
        0x0072_7261,
        0,
        0x0003_0001,
        0x0004_0001,
        4,
        0,
        0x0074_7374,
        0x335f_7376,
        0x0000_305f,
    ];
    vs_words.extend(op(31, &[0x8000_0000, dst(INPUT, 0, 0xf)]));
    vs_words.extend(op(31, &[0x8000_0000, dst(OUTPUT, 0, 0xf)]));
    for instr in body {
        vs_words.extend(instr);
    }
    vs_words.push(END);
    bytes(&vs_words)
}

fn trunc_r0x_from_v0x() -> Vec<Vec<u32>> {
    vec![
        op(
            12,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(INPUT, 0, 0, 1),
            ],
        ),
        op(19, &[dst(TEMP, 0, 0x2), scalar_src(INPUT, 0, 0, 0)]),
        op(
            2,
            &[
                dst(TEMP, 0, 0x4),
                scalar_src(INPUT, 0, 0, 0),
                scalar_src(TEMP, 0, 1, 1),
            ],
        ),
        op(
            12,
            &[
                dst(TEMP, 0, 0x2),
                scalar_src(TEMP, 0, 1, 1),
                scalar_src(TEMP, 0, 1, 0),
            ],
        ),
        op(
            4,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(TEMP, 0, 1, 0),
                scalar_src(TEMP, 0, 2, 0),
            ],
        ),
    ]
}

fn reduced_sincos_r3y_from_v0z() -> Vec<Vec<u32>> {
    vec![
        op(
            4,
            &[
                dst(TEMP, 2, 0x8),
                scalar_src(INPUT, 0, 2, 0),
                scalar_src(CONST, 0, 0, 0),
                scalar_src(CONST, 0, 1, 0),
            ],
        ),
        op(19, &[dst(TEMP, 2, 0x8), scalar_src(TEMP, 2, 3, 0)]),
        op(
            4,
            &[
                dst(TEMP, 2, 0x8),
                scalar_src(TEMP, 2, 3, 0),
                scalar_src(CONST, 0, 2, 0),
                scalar_src(CONST, 0, 3, 0),
            ],
        ),
        op(37, &[dst(TEMP, 3, 0x2), scalar_src(TEMP, 2, 3, 0)]),
    ]
}

#[test]
fn rep_breakc_sincos_and_loop_induction_elides_mova() {
    let mut body = vec![
        op(
            81,
            &[
                dst(CONST, 0, 0xf),
                0x3e22_f983,
                0x3f00_0000,
                0x40c9_0fdb,
                0xc049_0fdb,
            ],
        ),
        op(81, &[dst(CONST, 5, 0xf), 0x3f80_0000, 0, 0, 0]),
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
    ];
    body.extend(trunc_r0x_from_v0x());
    body.extend([
        op(1, &[dst(TEMP, 1, 0xf), scalar_src(CONST, 5, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 1, 0)],
        ),
        op(46, &[dst(3, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
    ]);
    body.extend(reduced_sincos_r3y_from_v0z());
    body.extend([
        op(
            2,
            &[
                dst(TEMP, 1, 0x1),
                scalar_src(CONST, 1, 0, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
                scalar_src(TEMP, 1, 0, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 1, 0x2),
                scalar_src(TEMP, 1, 1, 0),
                scalar_src(TEMP, 3, 1, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 5, 0, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(OUTPUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
    ]);
    let text = hlsl::decompile(&arr_ctab_vertex(&body)).expect("decompiles");
    assert!(
        text.contains("for (int i0 = (int)r0.x; i0 < v0.y; i0++)"),
        "{text}"
    );
    assert!(text.contains("arr[i0].x"), "{text}");
    assert!(text.contains("r3.y = sin(v0.z);"), "{text}");
    assert!(!text.contains("a0"), "{text}");
}

fn vs_pos_program(body: &[Vec<u32>]) -> Vec<u8> {
    let mut vs_words = vec![0xfffe_0300];
    vs_words.extend(op(31, &[0x8000_0000, dst(INPUT, 0, 0xf)]));
    vs_words.extend(op(31, &[0x8000_0000, dst(OUTPUT, 0, 0xf)]));
    for instr in body {
        vs_words.extend(instr);
    }
    vs_words.push(END);
    bytes(&vs_words)
}

fn ce_sqrt_raw() -> Vec<u8> {
    pixel(&[
        op(7, &[dst(TEMP, 1, 0x1), scalar_src(INPUT, 0, 0, 0)]),
        op(6, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 1, 0, 0)]),
        op(7, &[dst(TEMP, 1, 0x2), scalar_src(TEMP, 0, 0, 0)]),
        op(6, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 1, 1, 0)]),
        op(1, &[dst(TEMP, 0, 0xc), src(INPUT, 0, XYZW, 0)]),
        op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0, XYZW, 0)]),
    ])
}

fn ce_pow_raw() -> Vec<u8> {
    vs_pos_program(&[
        op(15, &[dst(TEMP, 1, 0x1), scalar_src(INPUT, 0, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 1, 0x1),
                scalar_src(TEMP, 1, 0, 0),
                scalar_src(INPUT, 0, 1, 0),
            ],
        ),
        op(14, &[dst(TEMP, 0, 0x1), scalar_src(TEMP, 1, 0, 0)]),
        op(15, &[dst(TEMP, 1, 0x2), scalar_src(TEMP, 0, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 1, 0x2),
                scalar_src(TEMP, 1, 1, 0),
                scalar_src(INPUT, 0, 2, 0),
            ],
        ),
        op(14, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 1, 1, 0)]),
        op(1, &[dst(TEMP, 0, 0xc), src(INPUT, 0, XYZW, 0)]),
        op(1, &[dst(OUTPUT, 0, 0xf), src(TEMP, 0, XYZW, 0)]),
    ])
}

fn ce_normalize_raw() -> Vec<u8> {
    pixel(&[
        op(1, &[dst(TEMP, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(
            8,
            &[
                dst(TEMP, 1, 0x1),
                src(TEMP, 0, XYZW, 0),
                src(TEMP, 0, XYZW, 0),
            ],
        ),
        op(7, &[dst(TEMP, 1, 0x1), scalar_src(TEMP, 1, 0, 0)]),
        op(
            5,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(TEMP, 1, 0, 0),
            ],
        ),
        op(
            8,
            &[
                dst(TEMP, 1, 0x2),
                src(TEMP, 0, XYZW, 0),
                src(TEMP, 0, XYZW, 0),
            ],
        ),
        op(7, &[dst(TEMP, 1, 0x2), scalar_src(TEMP, 1, 1, 0)]),
        op(
            5,
            &[
                dst(TEMP, 0, 0x2),
                scalar_src(TEMP, 0, 1, 0),
                scalar_src(TEMP, 1, 1, 0),
            ],
        ),
        op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0, XYZW, 0)]),
    ])
}

fn ce_rounding_sibling_raw() -> Vec<u8> {
    pixel(&[
        op(1, &[dst(TEMP, 0, 0xf), src(INPUT, 0, XYZW, 0)]),
        op(1, &[dst(TEMP, 1, 0xf), src(INPUT, 0, 0x39, 0)]),
        op(19, &[dst(TEMP, 1, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            2,
            &[
                dst(TEMP, 0, 0x3),
                scalar_src(TEMP, 0, 0, 0),
                src(TEMP, 1, XYZW, 1),
            ],
        ),
        op(1, &[dst(COLOROUT, 0, 0xf), src(TEMP, 0, XYZW, 0)]),
    ])
}

fn ce_multicomp_mova_in_rep() -> Vec<u8> {
    arr_ctab_vertex(&[
        op(81, &[dst(CONST, 5, 0xf), 0x3f80_0000, 0, 0, 0]),
        op(81, &[dst(CONST, 9, 0xf), 0, 0, 0x3f80_0000, 0]),
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(1, &[dst(TEMP, 0, 0x1), scalar_src(CONST, 5, 1, 0)]),
        op(1, &[dst(TEMP, 1, 0xf), scalar_src(CONST, 5, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 1, 0)],
        ),
        op(46, &[dst(3, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            0x0001_0029,
            &[scalar_src(INPUT, 0, 2, 0), scalar_src(CONST, 5, 1, 0)],
        ),
        op(46, &[dst(3, 0, 0x3), scalar_src(CONST, 9, 2, 0)]),
        op(43, &[]),
        op(
            2,
            &[
                dst(TEMP, 1, 0xf),
                src(TEMP, 1, XYZW, 0),
                src(CONST, 1, XYZW, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 5, 0, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(OUTPUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
    ])
}

fn ce_negated_frc_floor_add() -> Vec<u8> {
    arr_ctab_vertex(&[
        op(81, &[dst(CONST, 5, 0xf), 0x3f80_0000, 0, 0, 0]),
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(1, &[dst(TEMP, 2, 0x1), scalar_src(INPUT, 0, 0, 0)]),
        op(19, &[dst(TEMP, 0, 0x2), scalar_src(TEMP, 2, 0, 1)]),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 2, 0, 0),
                scalar_src(TEMP, 0, 1, 1),
            ],
        ),
        op(1, &[dst(TEMP, 1, 0xf), scalar_src(CONST, 5, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[scalar_src(TEMP, 0, 0, 0), scalar_src(INPUT, 0, 1, 0)],
        ),
        op(46, &[dst(3, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            2,
            &[
                dst(TEMP, 1, 0xf),
                src(TEMP, 1, XYZW, 0),
                src(CONST, 1, XYZW, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 5, 0, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(OUTPUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
    ])
}

fn ce_breakc_relative_a0() -> Vec<u8> {
    arr_ctab_vertex(&[
        op(81, &[dst(CONST, 5, 0xf), 0x3f80_0000, 0, 0, 0]),
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(46, &[dst(3, 0, 0x1), scalar_src(INPUT, 0, 2, 0)]),
        op(1, &[dst(TEMP, 0, 0x1), scalar_src(CONST, 5, 1, 0)]),
        op(1, &[dst(TEMP, 1, 0xf), scalar_src(CONST, 5, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 1, 0, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
            ],
        ),
        op(46, &[dst(3, 0, 0x1), scalar_src(TEMP, 0, 0, 0)]),
        op(
            2,
            &[
                dst(TEMP, 1, 0xf),
                src(TEMP, 1, XYZW, 0),
                src(CONST, 1, XYZW, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 5, 0, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(OUTPUT, 0, 0xf), src(TEMP, 1, XYZW, 0)]),
    ])
}

#[expect(
    clippy::expect_used,
    reason = "test helper asserts decompilation and semantic equivalence succeed"
)]
fn assert_equiv(orig: &[u8], recomp_words: &[u32], required: &[&str], forbidden: &[&str]) {
    let text = hlsl::decompile(orig).expect("decompiles");
    for pat in required {
        assert!(text.contains(pat), "missing `{pat}` in:\n{text}");
    }
    for pat in forbidden {
        assert!(!text.contains(pat), "unexpected `{pat}` in:\n{text}");
    }
    let recomp = bytes(recomp_words);
    let sem = sm3::eval::verify_equivalence(orig, &recomp).expect("l2 eval");
    assert!(
        matches!(sem, sm3::eval::SemanticResult::Equivalent { .. }),
        "expected Equivalent, got {sem:?}\nHLSL:\n{text}"
    );
}

#[test]
fn can_coalesce_rejects_cross_inst_raw_hazards_for_sqrt_pow_and_normalize() {
    assert_equiv(
        &ce_sqrt_raw(),
        &[
            0xffff0300, 0x0014fffe, 0x42415443, 0x0000001c, 0x00000023, 0xffff0300, 0x00000000,
            0x00000000, 0x00000108, 0x0000001c, 0x335f7370, 0x4d00305f, 0x6f726369, 0x74666f73,
            0x29522820, 0x534c4820, 0x6853204c, 0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072,
            0xab00312e, 0x0200001f, 0x80000005, 0x900d0000, 0x02000007, 0x80010000, 0x90000000,
            0x02000006, 0x80010000, 0x80000000, 0x02000007, 0x80020000, 0x80000000, 0x02000001,
            0x80010800, 0x80000000, 0x02000006, 0x80020800, 0x80550000, 0x02000001, 0x800c0800,
            0x90e40000, 0x0000ffff,
        ],
        &["r0.x = sqrt(v0.x);", "r0.y = sqrt(r0.x);"],
        &["r0.xy = sqrt("],
    );
    assert_equiv(
        &ce_pow_raw(),
        &[
            0xfffe0300, 0x0014fffe, 0x42415443, 0x0000001c, 0x00000023, 0xfffe0300, 0x00000000,
            0x00000000, 0x00000108, 0x0000001c, 0x335f7376, 0x4d00305f, 0x6f726369, 0x74666f73,
            0x29522820, 0x534c4820, 0x6853204c, 0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072,
            0xab00312e, 0x0200001f, 0x80000000, 0x900f0000, 0x0200001f, 0x80000000, 0xe00f0000,
            0x0200000f, 0x80010000, 0x90000000, 0x03000005, 0x80010000, 0x80000000, 0x90550000,
            0x0200000e, 0xe0010000, 0x80000000, 0x03000005, 0x80010000, 0x80000000, 0x90aa0000,
            0x0200000e, 0xe0020000, 0x80000000, 0x02000001, 0xe00c0000, 0x90e40000, 0x0000ffff,
        ],
        &["r0.x = pow(v0.x, v0.y);", "r0.y = pow(r0.x, v0.z);"],
        &["r0.xy = pow("],
    );
    assert_equiv(
        &ce_normalize_raw(),
        &[
            0xffff0300, 0x0014fffe, 0x42415443, 0x0000001c, 0x00000023, 0xffff0300, 0x00000000,
            0x00000000, 0x00000108, 0x0000001c, 0x335f7370, 0x4d00305f, 0x6f726369, 0x74666f73,
            0x29522820, 0x534c4820, 0x6853204c, 0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072,
            0xab00312e, 0x0200001f, 0x80000005, 0x900f0000, 0x03000008, 0x80010000, 0x90e40000,
            0x90e40000, 0x02000007, 0x80010000, 0x80000000, 0x03000005, 0x80010000, 0x80000000,
            0x90000000, 0x02000001, 0x80060000, 0x90e40000, 0x03000008, 0x80020000, 0x80e40000,
            0x80e40000, 0x02000001, 0x80050800, 0x80e40000, 0x02000007, 0x80010000, 0x80550000,
            0x03000005, 0x80020800, 0x80000000, 0x90550000, 0x02000001, 0x80080800, 0x90ff0000,
            0x0000ffff,
        ],
        &["r0.x = normalize(r0.xyz).x;", "r0.y = normalize(r0.xyz).y;"],
        &["r0.xy = normalize("],
    );
}

#[test]
fn partial_rounding_fold_rejects_sibling_raw_hazard() {
    assert_equiv(
        &ce_rounding_sibling_raw(),
        &[
            0xffff0300, 0x0014fffe, 0x42415443, 0x0000001c, 0x00000023, 0xffff0300, 0x00000000,
            0x00000000, 0x00000108, 0x0000001c, 0x335f7370, 0x4d00305f, 0x6f726369, 0x74666f73,
            0x29522820, 0x534c4820, 0x6853204c, 0x72656461, 0x6d6f4320, 0x656c6970, 0x30312072,
            0xab00312e, 0x0200001f, 0x80000005, 0x900d0000, 0x02000013, 0x80010000, 0x90000000,
            0x02000001, 0x80020000, 0x90aa0000, 0x03000002, 0x80030800, 0x81e40000, 0x90000000,
            0x02000001, 0x800c0800, 0x90e40000, 0x0000ffff,
        ],
        &["r1.x = frac(r0.x);", "r0.xy = r0.xx + -r1.xy;"],
        &["floor("],
    );
}

#[test]
fn induction_guards_reject_multicomp_mova_and_negated_frc() {
    assert_equiv(
        &ce_multicomp_mova_in_rep(),
        &[
            0xfffe0300, 0x001efffe, 0x42415443, 0x0000001c, 0x0000004b, 0xfffe0300, 0x00000001,
            0x0000001c, 0x00000108, 0x00000044, 0x00000030, 0x00010002, 0x00060004, 0x00000034,
            0x00000000, 0x00727261, 0x00030001, 0x00040001, 0x00000004, 0x00000000, 0x335f7376,
            0x4d00305f, 0x6f726369, 0x74666f73, 0x29522820, 0x534c4820, 0x6853204c, 0x72656461,
            0x6d6f4320, 0x656c6970, 0x30312072, 0xab00312e, 0x05000051, 0xa00f0000, 0x00000000,
            0x00000000, 0x3f800000, 0x00000000, 0x05000030, 0xf00f0000, 0x000000ff, 0x00000000,
            0x00000000, 0x00000000, 0x0200001f, 0x80000000, 0x900f0000, 0x0200001f, 0x80000000,
            0xe00f0000, 0x02000001, 0x800f0000, 0xa0550000, 0x02000001, 0x80010001, 0xa0550000,
            0x01000026, 0xf0e40000, 0x0203002d, 0x80000001, 0x90550000, 0x02040029, 0xa0550000,
            0x90aa0000, 0x02000001, 0x80020001, 0xa0aa0000, 0x0000002a, 0x02000001, 0x80020001,
            0x80000001, 0x0000002b, 0x0200002e, 0xb0010000, 0x80550001, 0x04000002, 0x800f0000,
            0x80e40000, 0xa0e42001, 0xb0000000, 0x03000002, 0x80010001, 0x80000001, 0xa0aa0000,
            0x00000027, 0x02000001, 0xe00f0000, 0x80e40000, 0x0000ffff,
        ],
        &["a0.x = round(r0.x);", "a0.xy = round(float2(1.0, 1.0));"],
        &["arr[i0]"],
    );
    assert_equiv(
        &ce_negated_frc_floor_add(),
        &[
            0xfffe0300, 0x001efffe, 0x42415443, 0x0000001c, 0x0000004b, 0xfffe0300, 0x00000001,
            0x0000001c, 0x00000108, 0x00000044, 0x00000030, 0x00010002, 0x00060004, 0x00000034,
            0x00000000, 0x00727261, 0x00030001, 0x00040001, 0x00000004, 0x00000000, 0x335f7376,
            0x4d00305f, 0x6f726369, 0x74666f73, 0x29522820, 0x534c4820, 0x6853204c, 0x72656461,
            0x6d6f4320, 0x656c6970, 0x30312072, 0xab00312e, 0x05000051, 0xa00f0000, 0x00000000,
            0x00000000, 0x3f000000, 0x3f800000, 0x05000030, 0xf00f0000, 0x000000ff, 0x00000000,
            0x00000000, 0x00000000, 0x0200001f, 0x80000000, 0x900f0000, 0x0200001f, 0x80000000,
            0xe00f0000, 0x02000013, 0x80010000, 0x91000000, 0x03000002, 0x80010000, 0x81000000,
            0x90000000, 0x02000001, 0x800f0001, 0xa0550000, 0x02000001, 0x80020000, 0x80000000,
            0x01000026, 0xf0e40000, 0x0203002d, 0x80550000, 0x90550000, 0x03000002, 0x80060000,
            0x80550000, 0xa0ec0000, 0x02000013, 0x80080000, 0x80aa0000, 0x03000002, 0x80040000,
            0x81ff0000, 0x80aa0000, 0x0200002e, 0xb0010000, 0x80aa0000, 0x04000002, 0x800f0001,
            0x80e40001, 0xa0e42001, 0xb0000000, 0x00000027, 0x02000001, 0xe00f0000, 0x80e40001,
            0x0000ffff,
        ],
        &["r0.y = frac(-r2.x);", "a0.x = round(r0.x);"],
        &["(int)r0.x"],
    );
}

#[test]
fn induction_guard_rejects_relative_breakc() {
    assert_equiv(
        &ce_breakc_relative_a0(),
        &[
            0xfffe0300, 0x001efffe, 0x42415443, 0x0000001c, 0x0000004b, 0xfffe0300, 0x00000001,
            0x0000001c, 0x00000108, 0x00000044, 0x00000030, 0x00010002, 0x00060004, 0x00000034,
            0x00000000, 0x00727261, 0x00030001, 0x00040001, 0x00000004, 0x00000000, 0x335f7376,
            0x4d00305f, 0x6f726369, 0x74666f73, 0x29522820, 0x534c4820, 0x6853204c, 0x72656461,
            0x6d6f4320, 0x656c6970, 0x30312072, 0xab00312e, 0x05000051, 0xa00f0000, 0x3f000000,
            0x00000000, 0x00000000, 0x3f800000, 0x05000030, 0xf00f0000, 0x00000004, 0x00000000,
            0x00000001, 0x00000000, 0x0200001f, 0x80000000, 0x900f0000, 0x0200001f, 0x80000000,
            0xe00f0000, 0x03000002, 0x80010000, 0xa0000000, 0x90aa0000, 0x02000013, 0x80020000,
            0x80000000, 0x03000002, 0x80010000, 0x81550000, 0x80000000, 0x02000001, 0x800f0001,
            0xa0aa0000, 0x02000001, 0x80020000, 0x80000000, 0x02000001, 0x80040000, 0xa0aa0000,
            0x0200001b, 0xf0e40800, 0xf0e40000, 0x0200002e, 0xb0010000, 0x80550000, 0x0303002d,
            0x80aa0000, 0xa0002001, 0xb0000000, 0x04000002, 0x800f0001, 0x80e40001, 0xa0e42001,
            0xf0e40800, 0x03000002, 0x80080000, 0x80aa0000, 0xa0ff0000, 0x02000001, 0x80020000,
            0x80aa0000, 0x02000001, 0x80040000, 0x80ff0000, 0x0000001d, 0x02000001, 0xe00f0000,
            0x80e40001, 0x0000ffff,
        ],
        &["float4 a0;", "r0.x < arr[a0.x].x", "a0.x = round(r0.x);"],
        &["arr[i0]"],
    );
    let no_mova_rel_breakc = arr_ctab_vertex(&[
        op(81, &[dst(CONST, 5, 0xf), 0x3f80_0000, 0, 0, 0]),
        op(48, &[dst(CONSTINT, 0, 0xf), 255, 0, 0, 0]),
        op(1, &[dst(TEMP, 0, 0x1), scalar_src(CONST, 5, 1, 0)]),
        op(38, &[scalar_src(CONSTINT, 0, 0, 0)]),
        op(
            0x0003_002d,
            &[
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 1, 0, 0) | 0x2000,
                scalar_src(3, 0, 0, 0),
            ],
        ),
        op(
            2,
            &[
                dst(TEMP, 0, 0x1),
                scalar_src(TEMP, 0, 0, 0),
                scalar_src(CONST, 5, 0, 0),
            ],
        ),
        op(39, &[]),
        op(1, &[dst(OUTPUT, 0, 0xf), scalar_src(TEMP, 0, 0, 0)]),
    ]);
    assert!(hlsl::decompile(&no_mova_rel_breakc).is_ok_and(|text| text.contains("float4 a0;")));
}
