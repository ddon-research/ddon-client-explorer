//! rShaderPackage reads and writes back in both layouts, a replaced program writes with its
//! offsets computed again, a program that runs past the body is refused with its offset, and
//! another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

#[expect(
    dead_code,
    reason = "the support module serves every class's tests; these use a part"
)]
mod support;

use ddon_client::core::{Resource, VersionStatus};
use ddon_client::shader_package::{
    self, Package, PackageData, Program, ShaderInput, ShaderPackage, ShaderTable,
};
use ddon_client::{Error, Layout};
use support::{round_trip, set_word, word};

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
    let mut buckets = vec![0; shader_package::TABLE_SIZE];
    buckets[7] = 1;
    ShaderPackage {
        shader_version: 0x4363_cdf4,
        data: PackageData::V36(Package {
            shader_num: 2,
            buckets,
            shaders: vec![5; 72],
            params: vec![6; 12],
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

#[test]
fn another_version_is_kept_as_bytes() {
    let bytes = package().write(Layout::Pc).expect("writes");
    let mut changed = bytes;
    changed[8..10].copy_from_slice(&35u16.to_le_bytes());
    let read = ShaderPackage::read(&changed, Layout::Pc).expect("reads");
    assert_eq!(read.version_status(), VersionStatus::Unknown(35));
    assert_eq!(read.write(Layout::Pc), Ok(changed));
}
