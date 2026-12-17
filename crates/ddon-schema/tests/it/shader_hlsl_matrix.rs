//! Matrix-multiply idiom folding (`mul(v, M)` and `mul(M, v)`) and its safety guards.
#![expect(
    clippy::expect_used,
    reason = "the test helpers fail the test through expect"
)]

use super::shader_hlsl::{CONST, END, INPUT, OUTPUT, TEMP, XYZW, bytes, dst, op, scalar_src, src};
use ddon_schema::shader_package::hlsl;
use ddon_schema::shader_package::sm3;

const VS_3_0: u32 = 0xfffe_0300;

struct MatrixDecl<'a> {
    name: &'a str,
    index: u16,
    count: u16,
    class: u16,
    rows: u16,
    columns: u16,
    elements: u16,
}

fn mat_decl(name: &'static str, index: u16, rows: u16, columns: u16) -> MatrixDecl<'static> {
    MatrixDecl {
        name,
        index,
        count: rows,
        class: 2,
        rows,
        columns,
        elements: 1,
    }
}

fn vs_with_ctab(decls: &[MatrixDecl<'_>], body: &[Vec<u32>]) -> Vec<u8> {
    let mut table = Vec::new();
    let header_size = 28u32;
    let info_size = 20u32;
    let type_info_size = 12u32;
    let count = u32::try_from(decls.len()).expect("small");
    let infos_at = header_size;
    let types_at = infos_at + count * info_size;
    let mut strings_at = types_at + count * type_info_size;

    let mut name_offsets = Vec::new();
    let mut strings = Vec::new();
    for decl in decls {
        name_offsets.push(strings_at);
        strings.extend_from_slice(decl.name.as_bytes());
        strings.push(0);
        strings_at += u32::try_from(decl.name.len() + 1).expect("small");
    }
    let target_offset = strings_at;
    let target = b"vs_3_0\0";
    strings.extend_from_slice(target);
    let creator_offset = target_offset + u32::try_from(target.len()).expect("small");
    strings.extend_from_slice(b"test\0");
    while (strings.len() % 4) != 0 {
        strings.push(0);
    }

    for word in [
        header_size,
        creator_offset,
        VS_3_0,
        count,
        infos_at,
        0,
        target_offset,
    ] {
        table.extend_from_slice(&word.to_le_bytes());
    }
    for (idx, decl) in decls.iter().enumerate() {
        table.extend_from_slice(&name_offsets[idx].to_le_bytes());
        for half in [2u16, decl.index, decl.count, 0u16] {
            table.extend_from_slice(&half.to_le_bytes());
        }
        let type_offset = types_at + u32::try_from(idx).expect("small") * type_info_size;
        table.extend_from_slice(&type_offset.to_le_bytes());
        table.extend_from_slice(&0u32.to_le_bytes());
    }
    for decl in decls {
        for half in [
            decl.class,
            3u16,
            decl.rows,
            decl.columns,
            decl.elements,
            0u16,
        ] {
            table.extend_from_slice(&half.to_le_bytes());
        }
    }
    table.extend_from_slice(&strings);

    let payload_words = u32::try_from(table.len() / 4 + 1).expect("small");
    let mut words = vec![
        VS_3_0,
        0xfffe | (payload_words << 16),
        u32::from_le_bytes(*b"CTAB"),
    ];
    for chunk in table.as_chunks::<4>().0 {
        words.push(u32::from_le_bytes(*chunk));
    }
    words.extend(op(31, &[0x8000_0000, dst(INPUT, 0, 0xf)]));
    words.extend(op(31, &[0x8000_0000, dst(OUTPUT, 0, 0xf)]));
    for instr in body {
        words.extend(instr);
    }
    words.push(END);
    bytes(&words)
}

fn dp_inst(opcode: u32, dst_kind: u32, dst_num: u32, mask: u32, c_reg: u32, v: u32) -> Vec<u32> {
    op(
        opcode,
        &[dst(dst_kind, dst_num, mask), src(CONST, c_reg, XYZW, 0), v],
    )
}

fn vec_mul_4_ops(
    dst_kind: u32,
    dst_num: u32,
    in_kind: u32,
    in_num: u32,
    w_param: Option<u32>,
) -> Vec<Vec<u32>> {
    let mut ops = vec![
        op(
            5,
            &[
                dst(TEMP, 0, 0xf),
                src(CONST, 1, XYZW, 0),
                scalar_src(in_kind, in_num, 1, 0),
            ],
        ),
        op(
            4,
            &[
                dst(TEMP, 0, 0xf),
                scalar_src(in_kind, in_num, 0, 0),
                src(CONST, 0, XYZW, 0),
                src(TEMP, 0, XYZW, 0),
            ],
        ),
        op(
            4,
            &[
                dst(TEMP, 0, 0xf),
                scalar_src(in_kind, in_num, 2, 0),
                src(CONST, 2, XYZW, 0),
                src(TEMP, 0, XYZW, 0),
            ],
        ),
    ];
    match w_param {
        Some(w) => ops.push(op(
            4,
            &[
                dst(dst_kind, dst_num, 0xf),
                w,
                src(CONST, 3, XYZW, 0),
                src(TEMP, 0, XYZW, 0),
            ],
        )),
        None => ops.push(op(
            2,
            &[
                dst(dst_kind, dst_num, 0xf),
                src(TEMP, 0, XYZW, 0),
                src(CONST, 3, XYZW, 0),
            ],
        )),
    }
    ops
}

#[test]
fn reconstructs_dp_matrix_multiplies_and_interleaved_rows() {
    let decls = [mat_decl("fWorld", 0, 3, 4), mat_decl("fProj", 4, 4, 4)];
    let v0 = src(INPUT, 0, XYZW, 0);
    let neg_v0 = src(INPUT, 0, XYZW, 1);
    let r1 = src(TEMP, 1, XYZW, 0);
    let code = vs_with_ctab(
        &decls,
        &[
            dp_inst(8, TEMP, 0, 0x1, 0, v0),
            dp_inst(8, TEMP, 0, 0x2, 1, v0),
            dp_inst(8, TEMP, 0, 0x4, 2, v0),
            dp_inst(9, TEMP, 1, 0x2, 1, neg_v0),
            dp_inst(9, TEMP, 1, 0x1, 0, neg_v0),
            dp_inst(9, TEMP, 1, 0x4, 2, neg_v0),
            op(1, &[dst(TEMP, 1, 0x8), scalar_src(TEMP, 0, 0, 0)]),
            dp_inst(9, OUTPUT, 0, 0x1, 4, r1),
            dp_inst(9, OUTPUT, 0, 0x2, 5, r1),
            dp_inst(9, OUTPUT, 0, 0x4, 6, r1),
            dp_inst(9, OUTPUT, 0, 0x8, 7, r1),
        ],
    );
    let hlsl_text = hlsl::decompile(&code).expect("decompiles");
    assert!(
        hlsl_text.contains("r0.xyz = mul((float3x3)fWorld, v0.xyz);"),
        "{hlsl_text}"
    );
    assert!(
        hlsl_text.contains("r1.xyz = mul(fWorld, -v0);"),
        "{hlsl_text}"
    );
    assert!(hlsl_text.contains("o0 = mul(fProj, r1);"), "{hlsl_text}");
}

#[test]
fn reconstructs_vec_mul_mat_chains_and_preserves_l2_equivalence() {
    let decls = [mat_decl("fViewProj", 0, 4, 4)];
    let affine_4x4 = vs_with_ctab(&decls, &vec_mul_4_ops(OUTPUT, 0, INPUT, 0, None));
    let hlsl_affine = hlsl::decompile(&affine_4x4).expect("decompiles");
    assert!(
        hlsl_affine.contains("o0 = mul(float4(v0.xyz, 1.0), fViewProj);"),
        "{hlsl_affine}"
    );
    let sem = sm3::eval::verify_equivalence(&affine_4x4, &affine_4x4).expect("l2");
    assert!(matches!(sem, sm3::eval::SemanticResult::Equivalent { .. }));

    let mut body = vec_mul_4_ops(TEMP, 1, INPUT, 0, Some(scalar_src(INPUT, 0, 3, 0)));
    body.extend([
        op(
            5,
            &[
                dst(TEMP, 2, 0x7),
                src(CONST, 1, XYZW, 0),
                scalar_src(TEMP, 1, 1, 0),
            ],
        ),
        op(
            4,
            &[
                dst(TEMP, 2, 0x7),
                scalar_src(TEMP, 1, 0, 0),
                src(CONST, 0, XYZW, 0),
                src(TEMP, 2, XYZW, 0),
            ],
        ),
        op(
            4,
            &[
                dst(OUTPUT, 0, 0x7),
                scalar_src(TEMP, 1, 2, 0),
                src(CONST, 2, XYZW, 0),
                src(TEMP, 2, XYZW, 0),
            ],
        ),
        op(1, &[dst(OUTPUT, 0, 0x8), scalar_src(TEMP, 1, 3, 0)]),
    ]);
    let hlsl_full = hlsl::decompile(&vs_with_ctab(&decls, &body)).expect("decompiles");
    assert!(
        hlsl_full.contains("r1 = mul(v0, fViewProj);"),
        "{hlsl_full}"
    );
    assert!(
        hlsl_full.contains("o0.xyz = mul(r1.xyz, (float3x3)fViewProj);"),
        "{hlsl_full}"
    );
}

#[test]
fn matrix_guards_reject_swizzles_hazards_arrays_and_split_registers() {
    let decls = [
        mat_decl("fWorld", 0, 4, 4),
        MatrixDecl {
            name: "fVecArr",
            index: 4,
            count: 4,
            class: 1,
            rows: 1,
            columns: 4,
            elements: 4,
        },
    ];
    let v0_zyx = src(INPUT, 0, 0x06, 0);
    let v0 = src(INPUT, 0, XYZW, 0);
    let guarded = vs_with_ctab(
        &decls,
        &[
            dp_inst(8, TEMP, 0, 0x1, 0, v0_zyx),
            dp_inst(8, TEMP, 0, 0x2, 1, v0_zyx),
            dp_inst(8, TEMP, 0, 0x4, 2, v0_zyx),
            op(8, &[dst(TEMP, 1, 0x1), src(CONST, 0, 0x34, 0), v0]),
            op(8, &[dst(TEMP, 1, 0x2), src(CONST, 1, 0x34, 0), v0]),
            op(1, &[dst(TEMP, 2, 0xf), v0]),
            dp_inst(9, TEMP, 2, 0x1, 0, src(TEMP, 2, XYZW, 0)),
            dp_inst(9, TEMP, 2, 0x2, 1, src(TEMP, 2, XYZW, 0)),
            op(1, &[dst(TEMP, 3, 0x1), scalar_src(INPUT, 0, 3, 0)]),
            dp_inst(9, TEMP, 3, 0x2, 1, v0),
            op(1, &[dst(TEMP, 4, 0x1), scalar_src(TEMP, 3, 0, 0)]),
            dp_inst(9, TEMP, 3, 0x1, 0, v0),
            dp_inst(9, TEMP, 5, 0x1, 4, v0),
            dp_inst(9, TEMP, 5, 0x2, 5, v0),
            op(
                5,
                &[
                    dst(TEMP, 6, 0x7),
                    src(CONST, 1, XYZW, 0),
                    scalar_src(TEMP, 3, 0, 0),
                ],
            ),
            op(
                4,
                &[
                    dst(TEMP, 6, 0x7),
                    scalar_src(TEMP, 4, 0, 0),
                    src(CONST, 0, XYZW, 0),
                    src(TEMP, 6, XYZW, 0),
                ],
            ),
            op(
                4,
                &[
                    dst(OUTPUT, 0, 0x7),
                    scalar_src(TEMP, 3, 1, 0),
                    src(CONST, 2, XYZW, 0),
                    src(TEMP, 6, XYZW, 0),
                ],
            ),
            op(1, &[dst(OUTPUT, 0, 0x8), scalar_src(TEMP, 5, 0, 0)]),
        ],
    );
    let text = hlsl::decompile(&guarded).expect("decompiles");
    assert!(
        !text.contains("mul("),
        "none of the guarded patterns should fold:\n{text}"
    );
}
