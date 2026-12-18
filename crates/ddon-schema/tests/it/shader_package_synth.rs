//! Unit tests for `shader_package::synth`: `.spkg` mutation, bucket-0 sentinel preservation,
//! `ShaderInput::crc`, `build_pc_params`, and shader/request forking round-trips.
#![expect(clippy::expect_used, reason = "test helpers and cases fail via expect")]

use ddon_schema::core::Resource;
use ddon_schema::shader::{
    CBUFFER, ConstantBuffer, Effect, Object, ObjectBody, SAMPLER, SAMPLERCMP, Sampler, TEXTURE,
    Texture, Variable,
};
use ddon_schema::shader_package::program::Stage;
use ddon_schema::shader_package::synth::{
    NewShaderEntry, SynthError, UpsertOutcome, build_pc_params, shader_input_crc,
};
use ddon_schema::shader_package::{
    Package, PackageData, Shader, ShaderPackage, ShaderTable, TABLE_SIZE,
};
use ddon_schema::{Layout, Text};
use rstest::rstest;

fn encode_words(words: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(words.len() * 4);
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out
}

const fn inst(opcode: u16, len: u32) -> u32 {
    (opcode as u32) | ((len & 0xf) << 24)
}

const fn reg_token(kind: u32, number: u32, swizzle_or_mask: u32) -> u32 {
    0x8000_0000
        | (number & 0x7ff)
        | ((kind & 7) << 28)
        | ((kind & 0x18) << 8)
        | ((swizzle_or_mask & 0xff) << 16)
}

struct CtabEntry<'a> {
    name: &'a str,
    reg_set: u16,
    reg_index: u16,
    reg_count: u16,
    type_kind: u16,
}

fn build_sm3_with_ctab(version_token: u32, entries: &[CtabEntry<'_>], body: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&version_token.to_le_bytes());

    if !entries.is_empty() {
        let count = u32::try_from(entries.len()).expect("count fits u32");
        let header_size = 28_u32;
        let info_table_offset = header_size;
        let info_entry_size = 20_u32;
        let type_info_size = 16_u32;
        let type_table_offset = info_table_offset + count * info_entry_size;
        let strings_offset = type_table_offset + count * type_info_size;

        let mut string_blob = Vec::new();
        let creator_offset = strings_offset + u32::try_from(string_blob.len()).expect("fits");
        string_blob.extend_from_slice(b"fxc\0");
        let target_offset = strings_offset + u32::try_from(string_blob.len()).expect("fits");
        let target = if (version_token >> 16) == 0xfffe {
            b"vs_3_0\0"
        } else {
            b"ps_3_0\0"
        };
        string_blob.extend_from_slice(target);

        let mut name_offsets = Vec::with_capacity(entries.len());
        for entry in entries {
            let off = strings_offset + u32::try_from(string_blob.len()).expect("fits");
            name_offsets.push(off);
            string_blob.extend_from_slice(entry.name.as_bytes());
            string_blob.push(0);
        }
        while !string_blob.len().is_multiple_of(4) {
            string_blob.push(0);
        }

        let mut ctab = Vec::new();
        for word in [
            header_size,
            creator_offset,
            version_token,
            count,
            info_table_offset,
            0_u32,
            target_offset,
        ] {
            ctab.extend_from_slice(&word.to_le_bytes());
        }
        for (idx, entry) in entries.iter().enumerate() {
            let type_off = type_table_offset + u32::try_from(idx).expect("fits") * type_info_size;
            ctab.extend_from_slice(&name_offsets[idx].to_le_bytes());
            ctab.extend_from_slice(&entry.reg_set.to_le_bytes());
            ctab.extend_from_slice(&entry.reg_index.to_le_bytes());
            ctab.extend_from_slice(&entry.reg_count.to_le_bytes());
            ctab.extend_from_slice(&0_u16.to_le_bytes());
            ctab.extend_from_slice(&type_off.to_le_bytes());
            ctab.extend_from_slice(&0_u32.to_le_bytes());
        }
        for entry in entries {
            // D3DXSHADER_TYPEINFO (12 bytes) + 4 bytes padding.
            for word in [1_u16, entry.type_kind, 1, 4, 1, 0, 0, 0] {
                ctab.extend_from_slice(&word.to_le_bytes());
            }
        }
        ctab.extend_from_slice(&string_blob);

        let comment_words = u32::try_from(1 + ctab.len() / 4).expect("fits");
        let comment_tok = 0x0000_fffe | (comment_words << 16);
        out.extend_from_slice(&comment_tok.to_le_bytes());
        out.extend_from_slice(b"CTAB");
        out.extend_from_slice(&ctab);
    }

    out.extend_from_slice(&encode_words(body));
    out.extend_from_slice(&0x0000_ffff_u32.to_le_bytes());
    out
}

fn minimal_vs() -> Vec<u8> {
    build_sm3_with_ctab(
        0xfffe_0300,
        &[],
        &[
            inst(1, 2), // mov o0, c0
            reg_token(6, 0, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

fn minimal_ps() -> Vec<u8> {
    build_sm3_with_ctab(
        0xffff_0300,
        &[],
        &[
            inst(1, 2), // mov oC0, c0
            reg_token(8, 0, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

fn empty_package() -> Package {
    Package {
        buckets: vec![0; TABLE_SIZE],
        shaders: Vec::new(),
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: Vec::new(),
    }
}

fn text(s: &str) -> Text {
    Text::from(s.as_bytes())
}

fn make_cbuf_var(name: &str, offset: u16) -> Variable {
    Variable {
        name: Some(text(name)),
        attr: 0,
        ctype: 3,
        size: 4,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn make_cbuf_obj(name: &str, vars: Vec<Variable>) -> Object {
    Object {
        name: Some(text(name)),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: 0,
            variables: vars,
            initial_values: Vec::new(),
        }),
    }
}

fn make_sampler_obj(name: &str, cmp: bool) -> Object {
    let sampler = Sampler {
        filter: 0,
        address_u: 0,
        address_v: 0,
        address_w: 0,
        max_aniso: 0,
        cmp_func: 0,
        reserved: 0,
        lod_bias: 0.0,
        lod_min: 0.0,
        lod_max: 0.0,
        border_color: [0.0; 4],
        annotations: Vec::new(),
    };
    Object {
        name: Some(text(name)),
        sname: None,
        kind: if cmp { SAMPLERCMP } else { SAMPLER },
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: if cmp {
            ObjectBody::SamplerCmp(sampler)
        } else {
            ObjectBody::Sampler(sampler)
        },
    }
}

fn make_texture_obj(name: &str) -> Object {
    Object {
        name: Some(text(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(Texture {
            ttype: 2,
            bits: 2,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn test_effect() -> Effect {
    Effect {
        shader_version: 1,
        objects: vec![
            Some(make_cbuf_obj(
                "$Globals",
                vec![
                    make_cbuf_var("gWorld", 12),
                    make_cbuf_var("gColor", 288),
                    make_cbuf_var("gFlags", 4),
                    make_cbuf_var("gLoopCount", 8),
                    make_cbuf_var("gEnable", 16),
                ],
            )),
            Some(make_cbuf_obj("CBFrame", vec![make_cbuf_var("gView", 0)])),
            Some(make_sampler_obj("SLinear", false)),
            Some(make_sampler_obj("SShadow", true)),
            Some(make_texture_obj("tAlbedo")),
            Some(make_texture_obj("tNormal")),
            Some(make_cbuf_obj(
                "CBPixel",
                vec![make_cbuf_var("gPixelScale", 2)],
            )),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

#[rstest]
#[case::root_ia0([0xa7d7_d000, 0, 0, 0], 0xaeaa_f323)]
#[case::root_ia1([0xd829_7000, 0x1a6a_1000, 0, 0], 0x6763_c891)]
#[case::root_ia2([0xb668_1000, 0, 0, 0], 0xf287_d6c8)]
#[case::root_ia3([0xcab6_c000, 0, 0, 0], 0x03d6_9e9a)]
fn shader_input_crc_matches_known_vectors(#[case] layouts: [u32; 4], #[case] expected: u32) {
    assert_eq!(shader_input_crc(&layouts), expected);
}

#[test]
fn intern_input_layout_masks_dedups_and_computes_crc() {
    let mut pkg = empty_package();
    let idx0 = pkg
        .intern_input_layout([0xa7d7_d123, 0x0000_0456, 0, 0])
        .expect("intern first");
    assert_eq!(idx0, 0);
    assert_eq!(pkg.inputs[0].layouts, [0xa7d7_d000, 0, 0, 0]);
    assert_eq!(pkg.inputs[0].crc, 0xaeaa_f323);

    // Same top 20 bits -> reuses index 0.
    let idx0_again = pkg
        .intern_input_layout([0xa7d7_dfff, 0x0000_0001, 0, 0])
        .expect("dedup");
    assert_eq!(idx0_again, 0);
    assert_eq!(pkg.inputs.len(), 1);

    // Different layout -> appends index 1.
    let idx1 = pkg
        .intern_input_layout([0xd829_7001, 0x1a6a_1002, 0, 0])
        .expect("intern second");
    assert_eq!(idx1, 1);
    assert_eq!(pkg.inputs[1].crc, 0x6763_c891);
}

#[test]
fn upsert_request_sentinel_bucket_zero_collisions_and_inspection() {
    let mut pkg = empty_package();
    pkg.shaders.push(Shader {
        pvs: ddon_schema::core::Word(0),
        pps: ddon_schema::core::Word(0),
        ..Shader::default()
    });
    pkg.shaders.push(Shader {
        pvs: ddon_schema::core::Word(0),
        pps: ddon_schema::core::Word(1),
        ..Shader::default()
    });

    // Reject id == 0 and out-of-bounds shader index.
    assert_eq!(pkg.upsert_request(0, 0), Err(SynthError::ZeroRequestId));
    assert!(matches!(
        pkg.upsert_request(0x1000, 99),
        Err(SynthError::ShaderOutOfBounds {
            index: 99,
            count: 2
        })
    ));

    // Empty tables + bucket 0 insertion: creates sentinel tables[0] and splices after it.
    let b0_a = 0x1_0000_0000_u64;
    let b0_b = 0x2_0000_0000_u64;
    let out0 = pkg.upsert_request(b0_a, 0).expect("insert bucket 0 first");
    assert_eq!(out0, UpsertOutcome::Inserted { table_index: 1 });
    assert_eq!(pkg.buckets[0], 0);
    assert_eq!(pkg.tables[0].id, 0);
    assert_eq!(pkg.tables[0].next, 1);

    let out1 = pkg.upsert_request(b0_b, 1).expect("insert bucket 0 second");
    assert_eq!(out1, UpsertOutcome::Inserted { table_index: 2 });
    assert_eq!(pkg.buckets[0], 0);
    assert_eq!(pkg.tables[0].id, 0);
    assert_eq!(pkg.tables[0].next, 2);
    assert_eq!(pkg.tables[2].next, 1);

    // Non-bucket-0 collision chain.
    let b5_a = 0x1005_u64;
    let b5_b = 0x2005_u64;
    assert_eq!(
        pkg.upsert_request(b5_a, 0).expect("insert b5_a"),
        UpsertOutcome::Inserted { table_index: 3 }
    );
    assert_eq!(
        pkg.upsert_request(b5_b, 1).expect("insert b5_b"),
        UpsertOutcome::Inserted { table_index: 4 }
    );
    assert_eq!(pkg.buckets[5], 4);
    assert_eq!(pkg.tables[4].next, 3);

    // Update existing id in place.
    assert_eq!(
        pkg.upsert_request(b0_a, 1).expect("update b0_a"),
        UpsertOutcome::Updated { table_index: 1 }
    );
    assert_eq!(pkg.shader_index(b0_a).expect("find b0_a"), 1);
    assert_eq!(pkg.shader_index(b0_b).expect("find b0_b"), 1);
    assert_eq!(pkg.shader_index(b5_a).expect("find b5_a"), 0);
    assert_eq!(pkg.shader_index(b5_b).expect("find b5_b"), 1);
    assert!(pkg.shader(b5_b).is_ok());

    // Inspection helpers.
    assert_eq!(pkg.program_share_count(Stage::Vertex, 0), 2);
    assert_eq!(pkg.program_share_count(Stage::Pixel, 0), 1);
    assert_eq!(pkg.program_share_count(Stage::Pixel, 1), 1);
    assert_eq!(pkg.program_share_count(Stage::Geometry, 0), 0);
    assert_eq!(pkg.shader_request_ids(0), vec![b5_a]);
    assert_eq!(pkg.shader_request_ids(1), vec![b5_b, b0_a, b0_b]);
}

#[test]
fn upsert_request_detects_corrupt_cycle_and_bad_buckets() {
    let mut pkg = empty_package();
    pkg.shaders.push(Shader::default());
    pkg.tables.push(ShaderTable {
        id: 0,
        next: 1,
        index: 0,
        conflict: false,
    });
    pkg.tables.push(ShaderTable {
        id: 0x1007,
        next: 1,
        index: 0,
        conflict: false,
    });
    pkg.buckets[7] = 1;
    assert_eq!(
        pkg.upsert_request(0x2007, 0),
        Err(SynthError::CorruptTableChain { bucket: 7 })
    );

    let mut bad_buckets = empty_package();
    bad_buckets.shaders.push(Shader::default());
    bad_buckets.buckets.pop();
    assert_eq!(
        bad_buckets.upsert_request(0x1001, 0),
        Err(SynthError::InvalidBucketCount {
            found: TABLE_SIZE - 1
        })
    );
}

const fn expected_cbuf_word(is_ib: u32, c_res: u32, word: u32, reg: u32, count: u32) -> u32 {
    is_ib | (c_res << 1) | (word << 6) | (reg << 16) | (count << 24)
}

const fn expected_sampler_word(reg: u32, s_res: u32, t_res: u32) -> u32 {
    reg | (s_res << 12) | (t_res << 22)
}

const fn expected_texsize_word(t_res: u32, kind: u32, reg: u32, count: u32) -> u32 {
    (t_res << 1) | (kind << 8) | (reg << 16) | (count << 24)
}

const fn ctab(
    name: &'static str,
    reg_set: u16,
    reg_index: u16,
    reg_count: u16,
    type_kind: u16,
) -> CtabEntry<'static> {
    CtabEntry {
        name,
        reg_set,
        reg_index,
        reg_count,
        type_kind,
    }
}

fn sample_vs() -> Vec<u8> {
    build_sm3_with_ctab(
        0xfffe_0300,
        &[
            ctab("CBFrame__packed3", 2, 4, 2, 3),
            ctab("SLinear__tAlbedo", 3, 1, 1, 10),
            ctab("Globals__packed1", 2, 0, 1, 3),
        ],
        &[inst(1, 2), reg_token(6, 0, 0x0f), reg_token(2, 0, 0xe4)],
    )
}

fn sample_ps() -> Vec<u8> {
    build_sm3_with_ctab(
        0xffff_0300,
        &[
            ctab("__tAlbedo__invsize", 2, 9, 1, 3),
            ctab("gColor", 2, 2, 1, 3),
            ctab("gFlags", 2, 3, 1, 2),
            ctab("SShadow__tNormal+0", 3, 2, 1, 10),
            ctab("gLoopCount", 1, 1, 1, 2),
            ctab("gEnable", 0, 4, 1, 1),
            ctab("SLinear", 3, 5, 1, 10),
            ctab("gPixelScale", 2, 5, 1, 3),
            ctab("__tNormal__size", 2, 10, 1, 3),
            ctab("__invsize", 2, 11, 1, 3),
        ],
        &[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)],
    )
}

#[test]
fn build_pc_params_packs_all_five_sections_and_prepass_order() {
    let effect = test_effect();
    let (vs, ps) = (sample_vs(), sample_ps());
    let built = build_pc_params(&vs, &ps, &effect).expect("build_pc_params");
    assert_eq!(built.desc, 0x1);
    // Stage 0 (VS): pre-pass interns CBFrame (1), $Globals (0), then VS sampler SLinear (2),
    // tAlbedo (4); Stage 1 (PS): pre-pass interns CBPixel (6), then PS sampler SShadow (3), tNormal (5).
    assert_eq!(built.resources, vec![1, 0, 2, 4, 6, 3, 5]);

    let vs_info = 0x3 | (0x1 << 8) | (0x2 << 12);
    let ps_info = 0xa | (0x2 << 8) | (0x3 << 12) | (0x1 << 19) | (0x1 << 23) | (0x3 << 28);
    assert_eq!(built.param_info, [vs_info, ps_info]);

    assert_eq!(
        built.params,
        vec![
            expected_sampler_word(1, 2, 3),
            expected_cbuf_word(0, 0, 12, 4, 2),
            expected_cbuf_word(0, 1, 4, 0, 1),
            expected_sampler_word(2, 5, 6),
            expected_sampler_word(5, 2, 0),
            expected_cbuf_word(0, 1, 288, 2, 1),
            expected_cbuf_word(1, 1, 4, 3, 1),
            expected_cbuf_word(0, 4, 2, 5, 1),
            expected_cbuf_word(1, 1, 8, 1, 1),
            expected_cbuf_word(1, 1, 16, 4, 1),
            expected_texsize_word(3, 3, 9, 1),
            expected_texsize_word(6, 7, 10, 1),
            expected_texsize_word(0, 3, 11, 1),
        ]
    );
}

#[rstest]
#[case::oc0(&[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)], 0x001)]
#[case::oc0_oc1(&[
    inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4),
    inst(1, 2), reg_token(8, 1, 0x0f), reg_token(2, 0, 0xe4),
], 0x003)]
#[case::oc0_odepth(&[
    inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4),
    inst(1, 2), reg_token(9, 0, 0x01), reg_token(2, 0, 0xe4),
], 0x101)]
#[case::oc0_oc2_odepth(&[
    inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4),
    inst(1, 2), reg_token(8, 2, 0x0f), reg_token(2, 0, 0xe4),
    inst(1, 2), reg_token(9, 0, 0x01), reg_token(2, 0, 0xe4),
], 0x105)]
#[case::dcl_oc1(&[inst(31, 2), 0x800a_0001, reg_token(8, 1, 0x0f)], 0x002)]
fn build_pc_params_computes_ps_output_desc(#[case] body: &[u32], #[case] expected_desc: u32) {
    let effect = test_effect();
    let vs = minimal_vs();
    let ps = build_sm3_with_ctab(0xffff_0300, &[], body);
    let built = build_pc_params(&vs, &ps, &effect).expect("build_pc_params");
    assert_eq!(built.desc, expected_desc);
}

#[test]
fn build_pc_params_refuses_missing_mfx_bindings() {
    let effect = test_effect();
    let vs = minimal_vs();

    let bad_var = build_sm3_with_ctab(
        0xffff_0300,
        &[CtabEntry {
            name: "gDoesNotExist",
            reg_set: 2,
            reg_index: 0,
            reg_count: 1,
            type_kind: 3,
        }],
        &[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)],
    );
    assert!(matches!(
        build_pc_params(&vs, &bad_var, &effect),
        Err(SynthError::MissingVariable { .. })
    ));

    let bad_sampler = build_sm3_with_ctab(
        0xffff_0300,
        &[CtabEntry {
            name: "SMissing__tAlbedo",
            reg_set: 3,
            reg_index: 0,
            reg_count: 1,
            type_kind: 10,
        }],
        &[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)],
    );
    assert!(matches!(
        build_pc_params(&vs, &bad_sampler, &effect),
        Err(SynthError::MissingSampler { .. })
    ));
}

fn two_target_ps() -> Vec<u8> {
    build_sm3_with_ctab(
        0xffff_0300,
        &[CtabEntry {
            name: "SLinear__tAlbedo",
            reg_set: 3,
            reg_index: 0,
            reg_count: 1,
            type_kind: 10,
        }],
        &[
            inst(1, 2),
            reg_token(8, 0, 0x0f),
            reg_token(2, 0, 0xe4),
            inst(1, 2),
            reg_token(8, 1, 0x0f),
            reg_token(2, 0, 0xe4),
        ],
    )
}

#[test]
fn fork_and_add_preserve_siblings_and_round_trip() {
    let effect = test_effect();
    let vs0 = minimal_vs();
    let ps0 = build_sm3_with_ctab(
        0xffff_0300,
        &[CtabEntry {
            name: "gWorld",
            reg_set: 2,
            reg_index: 0,
            reg_count: 1,
            type_kind: 3,
        }],
        &[inst(1, 2), reg_token(8, 0, 0x0f), reg_token(2, 0, 0xe4)],
    );

    let mut pkg = empty_package();
    let req_a = 0x1000_0000_u64;
    let req_b = 0x2000_0007_u64;
    let added = pkg
        .add_shader_entry(NewShaderEntry {
            vs_code: &vs0,
            ps_code: &ps0,
            layouts: [0xa7d7_d000, 0, 0, 0],
            effect: &effect,
            request_ids: &[req_a, req_b],
        })
        .expect("add_shader_entry");
    assert_eq!(added.shader_index, 0);
    assert_eq!(pkg.shader_request_ids(0), vec![req_a, req_b]);

    let orig_shader = pkg.shaders[0];
    let orig_params_len = pkg.params.len();
    let orig_resources_len = pkg.resources.len();

    let fork_req = pkg
        .fork_shader_for_request(req_b, Stage::Pixel, two_target_ps(), Some(&effect))
        .expect("fork_shader_for_request");
    assert_eq!(fork_req.shader_index, 1);
    assert_eq!(fork_req.program_index, 1);
    assert!(fork_req.params_rebuilt);
    assert!(matches!(
        fork_req.table_outcome,
        Some(UpsertOutcome::Updated { .. })
    ));

    assert_eq!(pkg.shader_index(req_a).expect("req_a"), 0);
    assert_eq!(pkg.shaders[0], orig_shader);
    assert_eq!(pkg.shader_index(req_b).expect("req_b"), 1);
    assert_eq!(pkg.shaders[1].desc, 0x3);
    assert_eq!(
        pkg.shaders[1].params.0,
        u64::try_from(orig_params_len).expect("fits")
    );
    assert_eq!(
        pkg.shaders[1].resources.0,
        u64::try_from(orig_resources_len).expect("fits")
    );
    assert_eq!(pkg.program_share_count(Stage::Vertex, 0), 2);
    assert_eq!(pkg.program_share_count(Stage::Pixel, 0), 1);
    assert_eq!(pkg.program_share_count(Stage::Pixel, 1), 1);

    let fork_prog = pkg
        .fork_program_for_shader(0, Stage::Pixel, minimal_ps(), None)
        .expect("fork_program_for_shader");
    assert_eq!(fork_prog.program_index, 2);
    assert!(!fork_prog.params_rebuilt);
    assert_eq!(pkg.shaders[0].pps.0, 2);
    assert_eq!(pkg.shaders[0].params, orig_shader.params);

    let spkg = ShaderPackage {
        shader_version: 1,
        data: PackageData::V36(pkg),
    };
    let bytes = spkg.write(Layout::Pc).expect("write spkg");
    let read_back = ShaderPackage::read(&bytes, Layout::Pc).expect("read spkg");
    assert_eq!(read_back, spkg);
    let read_pkg = read_back.package().expect("V36");
    assert_eq!(read_pkg.shader_index(req_a).expect("round-trip req_a"), 0);
    assert_eq!(read_pkg.shader_index(req_b).expect("round-trip req_b"), 1);
}

#[test]
fn append_program_validates_stage_and_codesize_limit() {
    let mut pkg = empty_package();
    assert!(matches!(
        pkg.append_program(Stage::Pixel, minimal_vs()),
        Err(SynthError::StageMismatch {
            expected: Stage::Pixel,
            found: Stage::Vertex
        })
    ));

    // Create a valid SM3 stream of length >= 1 << 22 using a large comment token.
    // Max single comment length is 0x7fff tokens (~128 KiB), so chain 33 comments.
    let comment_words = 0x7fff_u32;
    let comment_hdr = 0x0000_fffe_u32 | (comment_words << 16);
    let mut huge = Vec::with_capacity((1 << 22) + 64);
    huge.extend_from_slice(&0xfffe_0300_u32.to_le_bytes());
    for _ in 0..33 {
        huge.extend_from_slice(&comment_hdr.to_le_bytes());
        huge.resize(
            huge.len() + usize::try_from(comment_words).expect("fits") * 4,
            0,
        );
    }
    huge.extend_from_slice(&0x0000_ffff_u32.to_le_bytes());
    assert!(huge.len() >= (1 << 22));
    assert!(matches!(
        pkg.append_program(Stage::Vertex, huge),
        Err(SynthError::ProgramTooLarge { .. })
    ));
}

#[test]
fn upsert_request_rejects_corrupt_bucket_zero_sentinel() {
    // Update path: tables[0].id != 0 (matches id in bucket 0) must reject without mutation.
    let mut pkg_bad_id = empty_package();
    pkg_bad_id.shaders.push(Shader::default());
    pkg_bad_id.shaders.push(Shader::default());
    pkg_bad_id.tables.push(ShaderTable {
        id: 0x1000,
        next: 0,
        index: 0,
        conflict: false,
    });
    let orig_tables = pkg_bad_id.tables.clone();
    let orig_buckets = pkg_bad_id.buckets.clone();
    assert_eq!(
        pkg_bad_id.upsert_request(0x1000, 1),
        Err(SynthError::CorruptTableChain { bucket: 0 })
    );
    assert_eq!(pkg_bad_id.tables, orig_tables);
    assert_eq!(pkg_bad_id.buckets, orig_buckets);

    // Insert path: buckets[0] != 0 must reject instead of overwriting buckets[0].
    let mut pkg_bad_head = empty_package();
    pkg_bad_head.shaders.push(Shader::default());
    pkg_bad_head.shaders.push(Shader::default());
    pkg_bad_head.tables.push(ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    });
    pkg_bad_head.tables.push(ShaderTable {
        id: 0x1000,
        next: 0,
        index: 0,
        conflict: false,
    });
    pkg_bad_head.buckets[0] = 1;
    let orig_tables = pkg_bad_head.tables.clone();
    let orig_buckets = pkg_bad_head.buckets.clone();
    assert_eq!(
        pkg_bad_head.upsert_request(0x2000, 1),
        Err(SynthError::CorruptTableChain { bucket: 0 })
    );
    assert_eq!(pkg_bad_head.tables, orig_tables);
    assert_eq!(pkg_bad_head.buckets, orig_buckets);
}
