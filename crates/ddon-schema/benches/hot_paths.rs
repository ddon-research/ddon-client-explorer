//! Microbenchmarks for `ddon-schema` hot paths: `rEffectList` round-trip, `.mfx` string pool
//! building, `Xfs` database round-trip, and `rGUIMessage` key hashing over synthetic fixtures.

#![expect(
    clippy::expect_used,
    reason = "benchmarks fail by panicking on invalid synthetic fixtures"
)]

use ddon_schema::core::Resource;
use ddon_schema::effect_list::{EffectList, Header, Index, Params};
use ddon_schema::gui_message::{GuiMessage, Index as GmdIndex, Package};
use ddon_schema::shader::{Effect, Object, ObjectBody, Shader, TEXTURE, Texture, object_id};
use ddon_schema::xfs::{AiFsm, Bytes, Class, ObjectType, Property, Values, Xfs, XfsFile};
use ddon_schema::{Layout, Text};
use divan::{AllocProfiler, Bencher, black_box};

#[global_allocator]
static ALLOC: AllocProfiler = AllocProfiler::system();

fn main() {
    divan::main();
}

fn synthetic_effect_list() -> EffectList {
    let count = 64_usize;
    let index = (0..count).map(|_| Index::default()).collect();
    let joints = (0..16_usize).map(|_| 0_u32).collect();
    EffectList::V20120306(Header {
        base_fps: 60.0,
        unit_generator_type: 0,
        unit_move_type: 0,
        joint_share: 0,
        header_0415: 0,
        header_1616: 0,
        header_3218: 0,
        header_321c: 0,
        offsets: [0; 4],
        params: Params {
            index,
            joints,
            records: Vec::new(),
        },
    })
}

fn synthetic_mfx() -> Shader {
    let mut objects = Vec::with_capacity(128);
    for i in 0..128_u16 {
        let name = format!("tLayerMaterialSurfaceMap_{i:03}");
        let sname = format!("SurfaceMap_{i:03}");
        objects.push(Some(Object {
            name: Some(Text::from(name.as_bytes())),
            sname: Some(Text::from(sname.as_bytes())),
            kind: TEXTURE,
            attr: 0,
            sindex: 0,
            index: i,
            hash: object_id(name.as_bytes()),
            body: ObjectBody::Texture(Texture {
                ttype: 0,
                bits: 0,
                values: [0.0; 4],
                annotations: Vec::new(),
            }),
        }));
    }
    Shader::V33(Effect {
        shader_version: 0x0001_0000,
        objects,
        string_pool: Vec::new(),
        fill: 0,
    })
}

fn synthetic_xfs() -> AiFsm {
    let mut objects = Vec::with_capacity(16);
    for obj in 0..16_u32 {
        let mut properties = Vec::with_capacity(8);
        for p in 0..8_u32 {
            properties.push(Property {
                name: Text::from(format!("mField_{obj}_{p}").as_str()),
                kind: 6,
                attr: 0,
                bytes: Bytes::Fixed(4),
                disable: false,
                offset: p * 4,
                count: 1,
                setter: 0,
                setcount: 0,
            });
        }
        objects.push(ObjectType {
            dti: 0x1000_0000 + obj,
            init: false,
            reserved: 0,
            properties,
        });
    }
    let root_props = (0..8_usize)
        .map(|p| Values::Raw {
            count: 1,
            bytes: u32::try_from(p * 17)
                .expect("fits u32")
                .to_le_bytes()
                .to_vec(),
        })
        .collect();
    AiFsm(XfsFile::V15(Xfs {
        minor_version: 1,
        max_object_id: 1,
        reserved: 0,
        objects,
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: root_props,
        },
    }))
}

fn synthetic_gmd() -> GuiMessage {
    let count = 512_u32;
    let mut indices = Vec::with_capacity(count as usize);
    let mut messages = Vec::with_capacity(count as usize);
    for i in 0..count {
        indices.push(GmdIndex {
            index: i,
            same_hash_different_name: None,
            hash_a: None,
            hash_b: None,
            name: Text::from(format!("UI_MSG_CATEGORY_ENTRY_KEY_{i:04}").as_str()),
            link: None,
        });
        messages.push(Text::from(
            format!("Synthetic localized message #{i}").as_str(),
        ));
    }
    GuiMessage::V10302(Package {
        language_id: 0,
        update_time: 0,
        package_name: Text::from("bench_package"),
        hash_table: None,
        indices,
        messages,
    })
}

#[divan::bench]
fn effect_list_round_trip(bencher: Bencher<'_, '_>) {
    let efl = synthetic_effect_list();
    let bytes = efl.write(Layout::Pc).expect("efl writes");
    bencher.bench_local(|| {
        let parsed = EffectList::read(&bytes, Layout::Pc).expect("efl reads");
        black_box(parsed.write(Layout::Pc).expect("efl rewrites"))
    });
}

#[divan::bench]
fn mfx_pool_round_trip(bencher: Bencher<'_, '_>) {
    let mfx = synthetic_mfx();
    let bytes = mfx.write(Layout::Pc).expect("mfx writes");
    bencher.bench_local(|| {
        let parsed = Shader::read(&bytes, Layout::Pc).expect("mfx reads");
        black_box(parsed.write(Layout::Pc).expect("mfx rewrites"))
    });
}

#[divan::bench]
fn xfs_round_trip(bencher: Bencher<'_, '_>) {
    let xfs = synthetic_xfs();
    let bytes = xfs.write(Layout::Pc).expect("xfs writes");
    bencher.bench_local(|| {
        let parsed = AiFsm::read(&bytes, Layout::Pc).expect("xfs reads");
        black_box(parsed.write(Layout::Pc).expect("xfs rewrites"))
    });
}

#[divan::bench]
fn gui_message_hash_and_write(bencher: Bencher<'_, '_>) {
    let gmd = synthetic_gmd();
    bencher.bench_local(|| black_box(gmd.write(Layout::Pc).expect("gmd hashes and writes")));
}
