//! Comment-only HLSL enrichment with `.mfx` metadata: packed constant-buffer lanes,
//! combined sampler/texture details, vertex input-layout comments, and lossless comment
//! stripping.

use super::shader_hlsl::{COLOROUT, CONST, END, INPUT, OUTPUT, XYZW, bytes, dst, op, src};
use ddon_client_test::fixture::shader::ctab::{CtabEntry, ctab_comment_with, target_for_version};
use ddon_client_test::fixture::shader::sm3::{PS_3_0, SAMPLER as SAMPLER_REG, VS_3_0};
use ddon_schema::Text;
use ddon_schema::shader::{
    CBUFFER, ConstantBuffer, Effect, INPUTLAYOUT, InputElement, InputLayout, Object, ObjectBody,
    SAMPLER, SAMPLERCMP, Sampler, TEXTURE, Texture, Variable,
};
use ddon_schema::shader_package::hlsl;

struct CtabConstant<'a> {
    name: &'a str,
    register_set: u16,
    index: u16,
    count: u16,
    class: u16,
    kind: u16,
    rows: u16,
    columns: u16,
}

fn ctab_comment(version: u32, constants: &[CtabConstant<'_>]) -> Vec<u32> {
    let entries: Vec<CtabEntry<'_>> = constants
        .iter()
        .map(|c| {
            CtabEntry::typed(
                c.name,
                c.register_set,
                c.index,
                c.count,
                c.class,
                c.kind,
                c.rows,
                c.columns,
                1,
            )
        })
        .collect();
    ctab_comment_with(version, "test", target_for_version(version), 0, &entries)
}

fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let (body, ending) = match line.strip_suffix('\n') {
            Some(stripped) => (stripped, "\n"),
            None => (line, ""),
        };
        if body.starts_with("//") {
            continue;
        }
        let clean = body.split_once(" //").map_or(body, |(head, _)| head);
        out.push_str(clean);
        out.push_str(ending);
    }
    out
}

fn packed_var(name: &str, ctype: u8, cols: u32, offset: u16) -> Variable {
    let type_info = 0x0010_0001 | (cols << 4);
    Variable {
        name: Some(Text::from(name)),
        attr: 0x8000,
        ctype,
        size: 1,
        type_info,
        sname: None,
        sindex: 0,
        offset,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn cbuffer_object(name: &str, index: u16, variables: Vec<Variable>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: CBUFFER,
        attr: 0,
        sindex: 0,
        index,
        hash: u32::from(index) + 1,
        body: ObjectBody::ConstantBuffer(ConstantBuffer {
            id: u32::from(index) + 1,
            variables,
            initial_values: Vec::new(),
        }),
    }
}

fn sampler_object(name: &str, index: u16, is_cmp: bool, filter: u8, cmp_func: u8) -> Object {
    let desc = Sampler {
        filter,
        address_u: 2,
        address_v: 2,
        address_w: 2,
        max_aniso: 16,
        cmp_func,
        reserved: 0,
        lod_bias: 0.0,
        lod_min: 0.0,
        lod_max: 1.0,
        border_color: [0.0; 4],
        annotations: Vec::new(),
    };
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: if is_cmp { SAMPLERCMP } else { SAMPLER },
        attr: 0,
        sindex: 0,
        index,
        hash: u32::from(index) + 1,
        body: if is_cmp {
            ObjectBody::SamplerCmp(desc)
        } else {
            ObjectBody::Sampler(desc)
        },
    }
}

fn texture_object(name: &str, index: u16, ttype: u8) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index,
        hash: u32::from(index) + 1,
        body: ObjectBody::Texture(Texture {
            ttype,
            bits: 0,
            values: [1.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn sample_effect() -> Effect {
    Effect {
        shader_version: 1,
        objects: vec![
            Some(cbuffer_object(
                "CBViewProjection",
                0,
                vec![
                    packed_var("vCameraDir", 3, 3, 16),
                    packed_var("fTime", 2, 1, 19),
                ],
            )),
            Some(cbuffer_object(
                "$Globals",
                1,
                vec![packed_var("fAlphaClipThreshold", 2, 1, 0)],
            )),
            Some(sampler_object("SSLinear", 2, false, 7, 0)),
            Some(sampler_object("SSShadowDepth", 3, true, 15, 4)),
            Some(texture_object("tAlbedoMap", 4, 2)),
            Some(texture_object("tEnvMap", 5, 6)),
        ],
        string_pool: Vec::new(),
        fill: 0,
    }
}

fn input_element(
    sname: &str,
    sindex: u8,
    format: u8,
    count: u8,
    offset: u16,
    instance: bool,
) -> InputElement {
    InputElement {
        sname: Some(Text::from(sname)),
        sindex,
        format,
        count,
        start: 0,
        offset,
        instance,
    }
}

fn sample_pixel_program() -> Vec<u8> {
    let mut words = vec![PS_3_0];
    words.extend(ctab_comment(
        PS_3_0,
        &[
            CtabConstant {
                name: "CBViewProjection__packed4",
                register_set: 2,
                index: 0,
                count: 1,
                class: 1,
                kind: 3,
                rows: 1,
                columns: 4,
            },
            CtabConstant {
                name: "Globals__packed0",
                register_set: 2,
                index: 1,
                count: 1,
                class: 1,
                kind: 3,
                rows: 1,
                columns: 4,
            },
            CtabConstant {
                name: "SSLinear__tAlbedoMap",
                register_set: 3,
                index: 0,
                count: 1,
                class: 4,
                kind: 12,
                rows: 1,
                columns: 1,
            },
            CtabConstant {
                name: "SSShadowDepth__tEnvMap",
                register_set: 3,
                index: 1,
                count: 1,
                class: 4,
                kind: 14,
                rows: 1,
                columns: 1,
            },
        ],
    ));
    words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
    words.extend(op(31, &[0x9000_0000, dst(SAMPLER_REG, 0, 0xf)]));
    words.extend(op(31, &[0x9800_0000, dst(SAMPLER_REG, 1, 0xf)]));
    words.extend(op(
        66,
        &[
            dst(COLOROUT, 0, 0xf),
            src(INPUT, 0, XYZW, 0),
            src(SAMPLER_REG, 0, XYZW, 0),
        ],
    ));
    words.push(END);
    bytes(&words)
}

#[test]
fn pixel_annotations_enrich_packed_cbuffers_globals_and_samplers_losslessly() {
    let code = sample_pixel_program();

    let effect = sample_effect();
    let plain = hlsl::decompile(&code).expect("base decompiles");
    let enriched = hlsl::decompile_with_effect(&code, &effect, &[]).expect("enriched decompiles");

    assert!(
        enriched.contains(
            "float4 CBViewProjection__packed4 : register(c0); // .xyz=vCameraDir (float3), .w=fTime (float)\n"
        ),
        "{enriched}"
    );
    assert!(
        enriched.contains(
            "float4 Globals__packed0 : register(c1); // .x=fAlphaClipThreshold (float)\n"
        ),
        "{enriched}"
    );
    assert!(
        enriched.contains(
            "sampler2D SSLinear__tAlbedoMap : register(s0); // sampler=SSLinear (filter=linear, address=clamp), texture=tAlbedoMap (TT_2D)\n"
        ),
        "{enriched}"
    );
    assert!(
        enriched.contains(
            "samplerCUBE SSShadowDepth__tEnvMap : register(s1); // sampler=SSShadowDepth (cmp=Greater, filter=15, address=clamp), texture=tEnvMap (TT_CUBE)\n"
        ),
        "{enriched}"
    );
    assert_eq!(strip_comments(&enriched), plain);
}

#[test]
fn vertex_input_layouts_annotate_above_main_and_deduplicate_playouts() {
    let mut words = vec![VS_3_0];
    words.extend(ctab_comment(
        VS_3_0,
        &[CtabConstant {
            name: "CBViewProjection__packed4",
            register_set: 2,
            index: 0,
            count: 1,
            class: 1,
            kind: 3,
            rows: 1,
            columns: 4,
        }],
    ));
    // dcl_position v0; dcl_texcoord0 v1; dcl_position o0
    words.extend(op(31, &[0x8000_0000, dst(INPUT, 0, 0xf)]));
    words.extend(op(31, &[0x8000_0005, dst(INPUT, 1, 0x3)]));
    words.extend(op(31, &[0x8000_0000, dst(OUTPUT, 0, 0xf)]));
    words.extend(op(
        2,
        &[
            dst(OUTPUT, 0, 0xf),
            src(INPUT, 0, XYZW, 0),
            src(CONST, 0, XYZW, 0),
        ],
    ));
    words.push(END);
    let code = bytes(&words);

    let effect = sample_effect();
    // Layout 1 has Position + TexCoord + UV_Primary alias at the same offset (must deduplicate).
    let layout_a = InputLayout {
        stride: 20,
        elements: vec![
            input_element("Position", 0, 1, 3, 0, false),
            input_element("TexCoord", 0, 2, 2, 16, false),
            input_element("UV_Primary", 0, 2, 2, 16, false),
        ],
    };
    // Layout 2 has a duplicate Position and an alternate-stride TexCoord.
    let layout_b = InputLayout {
        stride: 24,
        elements: vec![
            input_element("Position", 0, 1, 3, 0, false),
            input_element("UV_Primary", 0, 1, 2, 16, true),
        ],
    };
    // Ensure object kind constant is valid in tests.
    let _ = ObjectBody::InputLayout(layout_a.clone());
    let _ = INPUTLAYOUT;

    let plain = hlsl::decompile(&code).expect("base decompiles");
    let enriched = hlsl::decompile_with_effect(&code, &effect, &[&layout_a, &layout_b])
        .expect("enriched decompiles");

    assert!(
        enriched.contains(
            "// inputs:\n\
             //   v0 (POSITION0): format=F32x3, offset=0, stride=20, instance=false; format=F32x3, offset=0, stride=24, instance=false\n\
             //   v1 (TEXCOORD0): format=F16x2, offset=16, stride=20, instance=false; format=F32x2, offset=16, stride=24, instance=true\n\
             void main("
        ),
        "{enriched}"
    );
    assert_eq!(strip_comments(&enriched), plain);
}

#[test]
fn effect_annotations_sanitize_newlines_and_control_characters() {
    let code = sample_pixel_program();
    let mut obj_var = packed_var("obj", 5, 1, 1);
    obj_var.type_info = 1;
    let effect = Effect {
        shader_version: 1,
        objects: vec![
            Some(cbuffer_object(
                "$Globals",
                1,
                vec![packed_var("x\nint INJECTED_TOKEN;\r\t", 2, 1, 0), obj_var],
            )),
            Some(Object {
                name: Some(Text::from("Bad\nType")),
                sname: None,
                kind: 0,
                attr: 0,
                sindex: 0,
                index: 2,
                hash: 3,
                body: ObjectBody::ConstantBuffer(ConstantBuffer {
                    id: 3,
                    variables: Vec::new(),
                    initial_values: Vec::new(),
                }),
            }),
        ],
        string_pool: Vec::new(),
        fill: 0,
    };

    let plain = hlsl::decompile(&code).expect("base decompiles");
    let enriched = hlsl::decompile_with_effect(&code, &effect, &[]).expect("enriched decompiles");

    assert!(
        enriched.contains(
            "float4 Globals__packed0 : register(c1); // .x=x int INJECTED_TOKEN;   (float), .y=obj (Bad Type)\n"
        ),
        "{enriched}"
    );
    assert!(!enriched.contains("\nint INJECTED_TOKEN;"), "{enriched}");
    assert_eq!(strip_comments(&enriched), plain);
}

#[test]
fn effect_annotations_neutralize_trailing_backslashes_against_line_splicing() {
    for suffix in ["\\", "\\\\", "foo\\", "foo\\\\", "foo\\\r\n"] {
        let mut words = vec![PS_3_0];
        let tex_name = format!("tTex_{suffix}");
        let sampler_const = format!("SSLinear__{tex_name}");
        let bad_type_name = format!("Type_{suffix}");
        let mut obj_var = packed_var("obj", 5, 1, 1);
        obj_var.type_info = 1;
        words.extend(ctab_comment(
            PS_3_0,
            &[
                CtabConstant {
                    name: "Globals__packed0",
                    register_set: 2,
                    index: 0,
                    count: 1,
                    class: 1,
                    kind: 3,
                    rows: 1,
                    columns: 4,
                },
                CtabConstant {
                    name: &sampler_const,
                    register_set: 3,
                    index: 0,
                    count: 1,
                    class: 4,
                    kind: 12,
                    rows: 1,
                    columns: 1,
                },
            ],
        ));
        words.extend(op(31, &[0x8000_0005, dst(INPUT, 0, 0xf)]));
        words.extend(op(31, &[0x9000_0000, dst(SAMPLER_REG, 0, 0xf)]));
        words.extend(op(
            66,
            &[
                dst(COLOROUT, 0, 0xf),
                src(INPUT, 0, XYZW, 0),
                src(SAMPLER_REG, 0, XYZW, 0),
            ],
        ));
        words.push(END);
        let code = bytes(&words);

        let effect = Effect {
            shader_version: 1,
            objects: vec![
                Some(cbuffer_object(
                    "$Globals",
                    0,
                    vec![packed_var(&format!("v_{suffix}"), 2, 1, 0), obj_var],
                )),
                Some(Object {
                    name: Some(Text::from(bad_type_name.as_str())),
                    sname: None,
                    kind: 0,
                    attr: 0,
                    sindex: 0,
                    index: 1,
                    hash: 2,
                    body: ObjectBody::ConstantBuffer(ConstantBuffer {
                        id: 2,
                        variables: Vec::new(),
                        initial_values: Vec::new(),
                    }),
                }),
            ],
            string_pool: Vec::new(),
            fill: 0,
        };

        let plain = hlsl::decompile(&code).expect("base decompiles");
        let enriched =
            hlsl::decompile_with_effect(&code, &effect, &[]).expect("enriched decompiles");

        for line in enriched.lines() {
            if line.contains("//") {
                assert!(
                    !line.ends_with('\\') && !line.trim_end().ends_with('\\'),
                    "comment line ends with trailing backslash for {suffix:?}: {line:?}\n{enriched}"
                );
            }
        }
        assert_eq!(strip_comments(&enriched), plain);
    }
}
