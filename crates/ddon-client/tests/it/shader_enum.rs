//! Unit tests for `ddon_client::shader_enum`: GF(2) head-suffix linearity, inline FNV-1
//! rejection/acceptance, `PlayoutBloom` vs `UnfilteredBitset` equivalence, and end-to-end
//! `request_words` + `shader_id` verification.
#![expect(clippy::expect_used, reason = "test helpers fail via expect")]

use ddon_client::shader::{
    Attribute, Effect, FUNCTION, FunctionBody, FunctionObject, HANDLE_ID_SHIFT, Object, ObjectBody,
    Pass, TECHNIQUE, TEXTURE, Technique, TechniquePass, Variable, object_id,
};
use ddon_client::shader_enum::{EnumConfig, EnumError, FilterMode, Tier, enumerate_package};
use ddon_client::shader_package::key::{
    RequestHead, States, TextureUsage, request_words, shader_id, texture_crc,
};
use ddon_client::shader_package::{Package, Program, Shader, ShaderInput, ShaderTable, TABLE_SIZE};
use ddon_client::{Text, core::Word};
use rstest::rstest;

const CRC32_POLY: u32 = 0xedb8_8320;

fn dummy_var() -> Variable {
    Variable {
        name: None,
        attr: 0,
        ctype: 0,
        size: 0,
        type_info: 0,
        sname: None,
        sindex: 0,
        offset: 0,
        svalue: 0,
        annotations: Vec::new(),
        initial_values: None,
    }
}

fn fn_obj(name: &str, depends: &[u16]) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: FUNCTION,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Function(Box::new(FunctionObject {
            direct_call: false,
            attribute: Attribute { kind: 0, count: 0 },
            tessellation: 0,
            body: FunctionBody {
                arguments: 0,
                ret: dummy_var(),
                locals: Vec::new(),
                immediates: Vec::new(),
                statement: None,
            },
            objects: Vec::new(),
            depends: depends.to_vec(),
            annotations: Vec::new(),
        })),
    }
}

fn tex_obj(name: &str) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TEXTURE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Texture(ddon_client::shader::Texture {
            ttype: 2,
            bits: 0,
            values: [0.0; 4],
            annotations: Vec::new(),
        }),
    }
}

fn tech_obj(name: &str, passes: Vec<Pass>) -> Object {
    Object {
        name: Some(Text::from(name)),
        sname: None,
        kind: TECHNIQUE,
        attr: 0,
        sindex: 0,
        index: 0,
        hash: 0,
        body: ObjectBody::Technique(Technique {
            segmentation: false,
            reserved: 0,
            passes: passes
                .into_iter()
                .map(|pass| TechniquePass {
                    pass,
                    name: Some(Text::from("P0")),
                    annotations: Vec::new(),
                })
                .collect(),
            annotations: Vec::new(),
        }),
    }
}

fn handle_of(name: &str, idx: usize) -> u32 {
    (object_id(name.as_bytes()) << HANDLE_ID_SHIFT) | u32::try_from(idx).expect("idx")
}

/// Builds a synthetic `Effect` with:
/// - `FMode` (slot) + `FModeAlt` (variant)
/// - `tTexA` and `tTexB` textures (`tTexA` referenced twice across VS and PS!)
/// - `TMaterialVelocity` (1 pass) and `TMaterialNull` (1 pass, fixed)
fn build_synthetic_effect() -> Effect {
    let mut objects = vec![None];

    let tex_a = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(tex_obj("tTexA")));
    let tex_b = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(tex_obj("tTexB")));

    let fmode_idx = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(fn_obj("FMode", &[tex_a])));
    objects.push(Some(fn_obj("FModeAlt", &[tex_a, tex_b])));

    let vs1 = objects.len();
    objects.push(Some(fn_obj("VSVel", &[fmode_idx])));
    let ps1 = objects.len();
    objects.push(Some(fn_obj("PSVel", &[tex_a])));

    let vs2 = objects.len();
    objects.push(Some(fn_obj("VSNull", &[])));
    let ps2 = objects.len();
    objects.push(Some(fn_obj("PSNull", &[tex_b])));

    let tech1 = u16::try_from(objects.len()).expect("idx");
    let pass1 = Pass {
        vs_handle: handle_of("VSVel", vs1),
        ps_handle: handle_of("PSVel", ps1),
        ..Pass::default()
    };
    objects.push(Some(tech_obj(
        "TMaterialVelocity",
        vec![Pass {
            technique: tech1,
            ..pass1
        }],
    )));

    let tech2 = u16::try_from(objects.len()).expect("idx");
    let pass2 = Pass {
        vs_handle: handle_of("VSNull", vs2),
        ps_handle: handle_of("PSNull", ps2),
        ..Pass::default()
    };
    objects.push(Some(tech_obj(
        "TMaterialNull",
        vec![Pass {
            technique: tech2,
            ..pass2
        }],
    )));

    Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    }
}

fn build_package_from_ids(inputs: Vec<[u32; 4]>, entries: Vec<(u64, usize)>) -> Package {
    let mut buckets = vec![0u64; TABLE_SIZE];
    let mut tables = vec![ShaderTable {
        id: 0,
        next: 0,
        index: 0,
        conflict: false,
    }];
    let mut shaders = Vec::new();
    for (si, _) in inputs.iter().enumerate() {
        shaders.push(Shader {
            playout: Word(u64::try_from(si).expect("si")),
            ..Shader::default()
        });
    }
    if shaders.is_empty() {
        shaders.push(Shader::default());
    }

    for (id, playout_idx) in entries {
        let bucket = usize::try_from(id & 0xfff).expect("bucket");
        let new_idx = tables.len();
        let prev = buckets[bucket];
        buckets[bucket] = u64::try_from(new_idx).expect("idx");
        tables.push(ShaderTable {
            id,
            next: u32::try_from(prev).expect("prev"),
            index: u32::try_from(playout_idx).expect("playout_idx"),
            conflict: prev != 0,
        });
    }

    let prog = |code: Vec<u8>| Program {
        reserved: false,
        compiled: true,
        regcount: 1,
        crc: 0,
        code,
    };

    Package {
        buckets,
        shaders,
        params: Vec::new(),
        resources: Vec::new(),
        inputs: inputs
            .into_iter()
            .map(|layouts| ShaderInput { layouts, crc: 0 })
            .collect(),
        vertex: vec![prog(vec![0x00, 0x03, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x00])],
        pixel: vec![prog(vec![0x00, 0x03, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00])],
        geometry: Vec::new(),
        tables,
    }
}

fn crc_be(mut reg: u32, words: &[u32]) -> u32 {
    for &w in words {
        for b in w.to_be_bytes() {
            reg ^= u32::from(b);
            for _ in 0..8 {
                reg = if reg & 1 != 0 {
                    CRC32_POLY ^ (reg >> 1)
                } else {
                    reg >> 1
                };
            }
        }
    }
    reg
}

fn carry_zeros(mut reg: u32, n: usize) -> u32 {
    for _ in 0..n {
        reg = crc_be(reg, &[0]);
    }
    reg
}

fn make_request(
    effect: &Effect,
    tech_name: &str,
    use_alt_mode: bool,
    tex_a_fmt: Option<u8>,
    tex_b_fmt: Option<u8>,
    head: RequestHead,
) -> Vec<u32> {
    let mut states = States::defaults(effect);
    if use_alt_mode {
        states
            .set_function(
                effect,
                object_id(b"FMode") << HANDLE_ID_SHIFT,
                object_id(b"FModeAlt") << HANDLE_ID_SHIFT,
            )
            .expect("set_function");
    }
    if let Some(fmt) = tex_a_fmt {
        let slot = effect
            .object_index_by_handle(object_id(b"tTexA") << HANDLE_ID_SHIFT)
            .expect("tTexA");
        states
            .set(
                slot,
                ((object_id(b"tTexA") << HANDLE_ID_SHIFT) & 0xffff_f000)
                    | texture_crc(fmt, TextureUsage::DEFAULT),
            )
            .expect("set texA");
    }
    if let Some(fmt) = tex_b_fmt {
        let slot = effect
            .object_index_by_handle(object_id(b"tTexB") << HANDLE_ID_SHIFT)
            .expect("tTexB");
        states
            .set(
                slot,
                ((object_id(b"tTexB") << HANDLE_ID_SHIFT) & 0xffff_f000)
                    | texture_crc(fmt, TextureUsage::RENDER_TARGET),
            )
            .expect("set texB");
    }
    let pass = effect
        .object_by_handle(object_id(tech_name.as_bytes()) << HANDLE_ID_SHIFT)
        .expect("tech")
        .passes()
        .expect("passes")[0];
    request_words(effect, &pass, &states, &head).expect("request_words")
}

#[rstest]
#[case::unset_textures([0x1111_1000, 0, 0, 0], 0, false, None, None)]
#[case::repeated_tex_default([0x1111_1000, 0x2222_2000, 0, 0], 7, false, Some(47), None)]
#[case::alt_fn_and_both_tex([0x1111_1000, 0x2222_2000, 0x3333_3000, 0x4444_4000], 63, true, Some(35), Some(37))]
fn gf2_head_suffix_linearity_holds_and_enumerates_exact_id(
    #[case] layouts: [u32; 4],
    #[case] encode_targets: u32,
    #[case] use_alt_mode: bool,
    #[case] tex_a_fmt: Option<u8>,
    #[case] tex_b_fmt: Option<u8>,
) {
    let effect = build_synthetic_effect();
    let head = RequestHead {
        layouts,
        encode_targets,
    };
    let words = make_request(
        &effect,
        "TMaterialVelocity",
        use_alt_mode,
        tex_a_fmt,
        tex_b_fmt,
        head,
    );
    let head_len = head.words().len();
    let (head_words, suffix_words) = words.split_at(head_len);
    let expected_id = shader_id(&words);

    // Verify GF(2) identity: crc(head || suffix) == A_n(crc(head)) ^ crc_0(suffix).
    let head_crc = crc_be(0xffff_ffff, head_words);
    let split_high = carry_zeros(head_crc, suffix_words.len()) ^ crc_be(0, suffix_words);
    assert_eq!(u64::from(split_high), expected_id >> 32);

    let package = build_package_from_ids(vec![layouts], vec![(expected_id, 0)]);
    let report = enumerate_package(
        &effect,
        &package,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(Tier::Tier1),
            techniques: vec!["TMaterialVelocity".to_owned()],
            passes: None,
        },
    )
    .expect("enumerate");

    assert_eq!(report.reached_requests.len(), 1);
    assert!(report.reached_requests.contains(&expected_id));
    let hit = &report.hits[0];
    assert_eq!(hit.request_id, expected_id);
    assert_eq!(hit.head_words, head_words);
    assert_eq!(hit.suffix_words, suffix_words);
    let mut full = hit.head_words.clone();
    full.extend_from_slice(&hit.suffix_words);
    assert_eq!(shader_id(&full), expected_id);
}

#[rstest]
#[case::playout_bloom(FilterMode::PlayoutBloom)]
#[case::unfiltered_bitset(FilterMode::UnfilteredBitset)]
fn inline_fnv1_accepts_true_id_and_rejects_same_high32_collision(#[case] mode: FilterMode) {
    let effect = build_synthetic_effect();
    let layouts = [0x1234_5000, 0, 0, 0];
    let head = RequestHead {
        layouts,
        encode_targets: 5,
    };
    let words = make_request(&effect, "TMaterialNull", false, None, Some(47), head);
    let true_id = shader_id(&words);
    // Keep high 32 bits identical (guaranteed D_n match) while flipping low 32 bits.
    let fake_id = true_id ^ 0x0000_1001;
    assert_eq!(true_id >> 32, fake_id >> 32);

    let package = build_package_from_ids(vec![layouts], vec![(true_id, 0), (fake_id, 0)]);
    let report = enumerate_package(
        &effect,
        &package,
        &EnumConfig {
            mode,
            tier: None,
            techniques: vec!["TMaterialNull".to_owned()],
            passes: None,
        },
    )
    .expect("enumerate");

    assert_eq!(report.total_requests, 2);
    assert!(report.reached_requests.contains(&true_id));
    assert!(!report.reached_requests.contains(&fake_id));
    assert_eq!(report.hits.len(), 1);
}

#[test]
fn playout_bloom_and_unfiltered_bitset_agree_when_layouts_match() {
    let effect = build_synthetic_effect();
    let layout_a = [0x1000_1000, 0, 0, 0];
    let layout_b = [0x2000_2000, 0, 0, 0];
    let id_matching = shader_id(&make_request(
        &effect,
        "TMaterialVelocity",
        true,
        Some(47),
        Some(9),
        RequestHead {
            layouts: layout_a,
            encode_targets: 2,
        },
    ));
    let id_null = shader_id(&make_request(
        &effect,
        "TMaterialNull",
        false,
        None,
        Some(30),
        RequestHead {
            layouts: layout_b,
            encode_targets: 4,
        },
    ));
    let matched_pkg = build_package_from_ids(
        vec![layout_a, layout_b],
        vec![(id_matching, 0), (id_null, 1)],
    );
    let bloom_report = enumerate_package(
        &effect,
        &matched_pkg,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(Tier::Tier1),
            techniques: Vec::new(),
            passes: None,
        },
    )
    .expect("bloom");
    let bitset_report = enumerate_package(
        &effect,
        &matched_pkg,
        &EnumConfig {
            mode: FilterMode::UnfilteredBitset,
            tier: Some(Tier::Tier1),
            techniques: Vec::new(),
            passes: None,
        },
    )
    .expect("bitset");

    assert_eq!(
        bloom_report.reached_requests,
        bitset_report.reached_requests
    );
    assert_eq!(bloom_report.hits, bitset_report.hits);
    assert_eq!(bloom_report.reached_requests.len(), 2);
}

#[test]
fn playout_bloom_skips_mismatched_playout_while_bitset_finds_it() {
    let effect = build_synthetic_effect();
    let layout_a = [0x1000_1000, 0, 0, 0];
    let layout_b = [0x2000_2000, 0, 0, 0];
    let id_matching = shader_id(&make_request(
        &effect,
        "TMaterialVelocity",
        true,
        Some(47),
        Some(9),
        RequestHead {
            layouts: layout_a,
            encode_targets: 2,
        },
    ));
    let id_null = shader_id(&make_request(
        &effect,
        "TMaterialNull",
        false,
        None,
        Some(30),
        RequestHead {
            layouts: layout_b,
            encode_targets: 4,
        },
    ));
    let mismatched_pkg = build_package_from_ids(
        vec![layout_a, layout_b],
        vec![(id_matching, 0), (id_null, 0)],
    );
    let bloom_mis = enumerate_package(
        &effect,
        &mismatched_pkg,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(Tier::Tier1),
            techniques: Vec::new(),
            passes: None,
        },
    )
    .expect("bloom mismatch");
    let bitset_mis = enumerate_package(
        &effect,
        &mismatched_pkg,
        &EnumConfig {
            mode: FilterMode::UnfilteredBitset,
            tier: Some(Tier::Tier1),
            techniques: Vec::new(),
            passes: None,
        },
    )
    .expect("bitset mismatch");

    assert!(bloom_mis.reached_requests.contains(&id_matching));
    assert!(!bloom_mis.reached_requests.contains(&id_null));
    assert!(bitset_mis.reached_requests.contains(&id_matching));
    assert!(bitset_mis.reached_requests.contains(&id_null));
}

#[test]
fn unknown_technique_and_dependency_cycle_return_typed_errors() {
    let effect = build_synthetic_effect();
    let pkg = build_package_from_ids(vec![[0x1000_1000, 0, 0, 0]], vec![(1, 0)]);

    let missing = enumerate_package(
        &effect,
        &pkg,
        &EnumConfig {
            techniques: vec!["TNoSuchTech".to_owned()],
            ..EnumConfig::default()
        },
    );
    assert!(matches!(missing, Err(EnumError::UnknownTechnique(_))));

    // Build a cyclic effect: VS calls FCycle -> FCycle.
    let mut objects = vec![None];
    objects.push(Some(fn_obj("FCycle", &[1])));
    let tech_idx = u16::try_from(objects.len()).expect("idx");
    objects.push(Some(tech_obj(
        "TMaterialVelocity",
        vec![Pass {
            vs_handle: handle_of("FCycle", 1),
            technique: tech_idx,
            ..Pass::default()
        }],
    )));
    let cyclic_effect = Effect {
        shader_version: 1,
        objects,
        string_pool: vec![Text::from("")],
        fill: 0,
    };
    let cycle = enumerate_package(&cyclic_effect, &pkg, &EnumConfig::default());
    assert!(matches!(cycle, Err(EnumError::DependencyCycle)));
}

#[rstest]
#[case::default_no_tex([0x1111_1000, 0, 0, 0], 0, false, None, None)]
#[case::alt_fn_both_tex([0x1111_1000, 0x2222_2000, 0, 0], 17, true, Some(47), Some(35))]
fn hit_build_states_and_request_head_reproduce_request_id(
    #[case] layouts: [u32; 4],
    #[case] encode_targets: u32,
    #[case] use_alt_mode: bool,
    #[case] tex_a_fmt: Option<u8>,
    #[case] tex_b_fmt: Option<u8>,
) {
    let effect = build_synthetic_effect();
    let head = RequestHead {
        layouts,
        encode_targets,
    };
    let words = make_request(
        &effect,
        "TMaterialVelocity",
        use_alt_mode,
        tex_a_fmt,
        tex_b_fmt,
        head,
    );
    let expected_id = shader_id(&words);
    let package = build_package_from_ids(vec![layouts], vec![(expected_id, 0)]);
    let report = enumerate_package(
        &effect,
        &package,
        &EnumConfig {
            mode: FilterMode::PlayoutBloom,
            tier: Some(Tier::Tier1),
            techniques: vec!["TMaterialVelocity".to_owned()],
            passes: None,
        },
    )
    .expect("enumerate");

    assert_eq!(report.hits.len(), 1);
    let hit = &report.hits[0];
    assert!(hit.fn_choices.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(hit.tex_choices.windows(2).all(|w| w[0].0 < w[1].0));

    let states = hit.build_states(&effect).expect("build_states");
    let rebuilt_head = hit.request_head();
    assert_eq!(rebuilt_head, head);

    let pass = effect
        .object_by_handle(object_id(hit.technique.as_bytes()) << HANDLE_ID_SHIFT)
        .expect("tech")
        .passes()
        .expect("passes")[hit.pass];
    let rebuilt_words =
        request_words(&effect, &pass, &states, &rebuilt_head).expect("request_words");
    assert_eq!(rebuilt_words, words);
    assert_eq!(shader_id(&rebuilt_words), hit.request_id);
}
