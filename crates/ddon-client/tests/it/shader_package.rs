//! rShaderPackage reads and writes back in both layouts with its shaders field by field, a
//! replaced program writes with its offsets computed again, a program that runs past the body
//! is refused with its offset, the parameters are words and a part word is refused, another version is kept as bytes, and a shader is found by its
//! request's id through the table's buckets.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::Word;
use ddon_client::core::{Resource, VersionStatus};
use ddon_client::shader_package::{
    self, Package, PackageData, Program, Shader, ShaderInput, ShaderPackage, ShaderTable,
    TABLE_PAST_THE_LISTS, UNKNOWN_SHADER_ID,
};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, set_word, word};

/// A shader whose fields are each told apart by `seed`, the PS4's own fields 0.
fn shader(seed: u64) -> Shader {
    Shader {
        desc: 0x101,
        params: Word(seed),
        param_info: [0x0102_0304, 0x0506_0708],
        pvs: Word(seed + 1),
        pps: Word(seed + 2),
        playout: Word(seed + 3),
        resources: Word(seed + 4),
        resource_num: 5,
        ..Shader::default()
    }
}

fn program(byte: u8, length: usize) -> Program {
    Program {
        reserved: false,
        compiled: true,
        regcount: 3,
        crc: 0,
        code: vec![byte; length],
    }
}

fn package() -> ShaderPackage {
    with_shaders(vec![shader(0), shader(0x10)])
}

fn with_shaders(shaders: Vec<Shader>) -> ShaderPackage {
    let mut buckets = vec![0; shader_package::TABLE_SIZE];
    buckets[7] = 1;
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            buckets,
            shaders,
            params: vec![0x0606_0606; 3],
            resources: vec![0x170, 0x20e, 0x16f],
            inputs: vec![ShaderInput {
                layouts: [0xd829_7028, 0, 0, 0],
                crc: 0xaeaa_f323,
            }],
            vertex: vec![program(0xa, 8), program(0xb, 12)],
            pixel: vec![program(0xc, 4)],
            geometry: Vec::new(),
            tables: vec![
                ShaderTable {
                    id: 0x0004_057b_be27_ba62,
                    next: 0,
                    index: 1,
                    conflict: false,
                },
                ShaderTable {
                    id: u64::MAX,
                    next: 0,
                    index: 0x7fff_ffff,
                    conflict: true,
                },
            ],
        }),
    }
}

#[test]
fn a_package_round_trips_in_both_layouts_with_its_body_after_its_core() {
    let pc = round_trip(&package());
    // body_offset plus body_size is the file's length.
    assert_eq!(
        usize::try_from(word(&pc, 0x20) + word(&pc, 0x1c)).expect("small"),
        pc.len()
    );
    assert!(pc.ends_with(&[[0xa; 8].as_slice(), &[0xb; 12], &[0xc; 4]].concat()));
}

#[test]
fn a_replaced_program_writes_with_its_offsets_computed_again() {
    let mut model = package();
    model.package_mut().expect("version 36").vertex[0].code = vec![0xd; 40];
    for layout in Layout::ALL {
        let bytes = model.write(layout).expect("writes");
        assert_eq!(ShaderPackage::read(&bytes, layout), Ok(model.clone()));
    }
    let bytes = model.write(Layout::Pc).expect("writes");
    assert!(bytes.ends_with(&[[0xd; 40].as_slice(), &[0xb; 12], &[0xc; 4]].concat()));
}

#[test]
fn a_program_that_runs_past_the_body_is_refused_with_its_offset() {
    let bytes = package().write(Layout::Pc).expect("writes");
    let core = 0x24;
    let vs_list = core + usize::try_from(word(&bytes, core + 3 * 4)).expect("small");
    let body = usize::try_from(word(&bytes, 0x20)).expect("small");
    // The second vertex program's codesize, one byte past what the body holds after it.
    let second = vs_list + 12;
    let past = u32::try_from(bytes.len() - body - 8 + 1).expect("small") << 10;
    let truncated = set_word(bytes, second, past);
    assert_eq!(
        ShaderPackage::read(&truncated, Layout::Pc),
        Err(Error::Truncated {
            what: shader_package::PROGRAM_PAST_BODY,
            at: body + 8,
        })
    );
}

#[rstest]
#[case::none(Vec::new())]
#[case::one(vec![0x0100_3000])]
#[case::many(vec![0x0105_0200, 0x0401_0002, 0x00c0_2000])]
fn the_parameters_round_trip_as_words(#[case] params: Vec<u32>) {
    let mut model = package();
    model.package_mut().expect("version 36").params = params.clone();
    let pc = round_trip(&model);
    let start = CORE + usize::try_from(word(&pc, CORE)).expect("small");
    let end = CORE + usize::try_from(word(&pc, CORE + 4)).expect("small");
    assert_eq!(end - start, 4 * params.len());
    for (at, param) in (start..).step_by(4).zip(&params) {
        assert_eq!(word(&pc, at), *param);
    }
}

#[rstest]
#[case::one_byte(1)]
#[case::two_bytes(2)]
#[case::three_bytes(3)]
fn parameters_that_end_inside_a_word_are_refused(#[case] extra: u32) {
    let bytes = package().write(Layout::Pc).expect("writes");
    // `resources`, moved past the parameters' last whole word.
    let resources = word(&bytes, CORE + 4) + extra;
    let moved = set_word(bytes, CORE + 4, resources);
    assert_eq!(
        ShaderPackage::read(&moved, Layout::Pc),
        Err(shader_package::PARAMS_NOT_WORDS)
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = package().write(Layout::Pc).expect("writes");
    let mut changed = bytes;
    changed[8..10].copy_from_slice(&35u16.to_le_bytes());
    let read = ShaderPackage::read(&changed, Layout::Pc).expect("reads");
    assert_eq!(
        read.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(35)
    );
    assert_eq!(read.write(Layout::Pc), Ok(changed));
}

/// The core's start in the PC layout, and the shaders' there: after the seven list offsets and
/// the 4096 buckets.
const CORE: usize = 0x24;
const SHADERS: usize = CORE + 4 * (7 + shader_package::TABLE_SIZE);

#[rstest]
#[case::none(0)]
#[case::one(1)]
#[case::many(3)]
fn the_shaders_round_trip_in_both_layouts_at_their_width(#[case] count: u64) {
    let shaders: Vec<Shader> = (0..count).map(|seed| shader(seed * 0x10)).collect();
    let pc = round_trip(&with_shaders(shaders.clone()));
    // The parameters start where the shaders end: 36 bytes each in the PC layout.
    let count = usize::try_from(count).expect("small");
    assert_eq!(
        word(&pc, CORE),
        u32::try_from(SHADERS - CORE + 36 * count).expect("small")
    );
    for (at, shader) in (SHADERS..).step_by(36).zip(&shaders) {
        assert_eq!(u64::from(word(&pc, at + 0x10)), shader.pvs.0);
        assert_eq!(
            u64::from(word(&pc, at + 0x20)),
            u64::from(shader.resource_num)
        );
    }
    let ps4 = with_shaders(shaders).write(Layout::Ps4).expect("writes");
    let core = 0x28;
    let params = u64::from(word(&ps4, core));
    assert_eq!(
        params,
        8 * (7 + 4096) + 0x70 * u64::try_from(count).expect("small")
    );
}

#[test]
fn a_shader_s_ps4_stages_and_padding_round_trip_in_the_ps4_layout() {
    let model = with_shaders(vec![Shader {
        desc_padding: 1,
        stage_param_info: [2, 3, 4, 5],
        stage_programs: [Word(6), Word(7), Word(8), Word(9)],
        padding: 10,
        ..shader(0x20)
    }]);
    let bytes = model.write(Layout::Ps4).expect("writes");
    assert_eq!(ShaderPackage::read(&bytes, Layout::Ps4), Ok(model));
    let at = 0x28 + 8 * (7 + 4096);
    assert_eq!(word(&bytes, at + 0x38), 6);
    assert_eq!(word(&bytes, at + 0x6c), 10);
}

/// The bucket the table below fills: two entries chained in it.
const BUCKET: u64 = 0x123;

/// A package whose bucket [`BUCKET`] starts at entry 1 and chains to entry 2; entry 0 heads
/// bucket 0x456 and every other bucket that holds 0.
fn chained() -> Package {
    let mut buckets = vec![0; shader_package::TABLE_SIZE];
    buckets[usize::try_from(BUCKET).expect("small")] = 1;
    let entry = |id, next, index| ShaderTable {
        id,
        next,
        index,
        conflict: false,
    };
    Package {
        buckets,
        shaders: vec![shader(0), shader(0x10), shader(0x20)],
        params: Vec::new(),
        resources: Vec::new(),
        inputs: Vec::new(),
        vertex: Vec::new(),
        pixel: Vec::new(),
        geometry: Vec::new(),
        tables: vec![
            entry(0xaaaa_0000_0000_0456, 0, 0),
            entry(0x1111_0000_0000_0123, 2, 1),
            entry(0x2222_0000_0000_0123, 0, 2),
            entry(0x3333_0000_0000_0789, 0, 7),
        ],
    }
}

#[rstest]
#[case::the_bucket_s_first(0x1111_0000_0000_0123, Ok(0x10))]
#[case::the_second_along_next(0x2222_0000_0000_0123, Ok(0x20))]
#[case::an_empty_bucket_s_through_entry_0(0xaaaa_0000_0000_0456, Ok(0))]
#[case::absent_from_a_full_bucket(0x4444_0000_0000_0123, Err(UNKNOWN_SHADER_ID))]
#[case::absent_from_an_empty_bucket(0x4444_0000_0000_0124, Err(UNKNOWN_SHADER_ID))]
#[case::zero(0, Err(UNKNOWN_SHADER_ID))]
fn a_shader_is_found_by_its_id_along_its_bucket(
    #[case] id: u64,
    #[case] expected: Result<u64, Error>,
) {
    let package = chained();
    assert_eq!(package.shader(id).map(|shader| shader.params.0), expected);
}

#[test]
fn an_entry_naming_a_shader_past_the_list_is_refused() {
    let mut package = chained();
    package.buckets[0x789] = 3;
    assert_eq!(
        package.shader(0x3333_0000_0000_0789),
        Err(TABLE_PAST_THE_LISTS)
    );
}
