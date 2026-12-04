//! rGrass: a field reads and writes back with its vertex buffer as bytes and the counts and
//! path lengths the writer computes, the header's `dummy` comes back as read, a buffer, count
//! or path past the end and a trailing byte are refused, a buffer of another length than its
//! fields give is not written, and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

mod support;

use ddon_client::core::{FieldTable, Payload, Resource, Rest, VersionStatus};
use ddon_client::grass::{Cluster, Field, Grass, Setting, TextureName, TextureSlot};
use ddon_client::tbl2::types::{Array, F32, List};
use ddon_client::{Error, Layout, Text};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn vector(x: f32) -> Array<F32, 4> {
    Array([F32(x), F32(-0.0), F32(0.5), F32(1.0)])
}

fn cluster(vertex_base: i32) -> Cluster {
    Cluster {
        vertex_base,
        vertex_count: 4,
        index_count: 6,
        dequantization_coord_scale: vector(200.0),
        dequantization_coord_offset: vector(-1024.5),
    }
}

fn texture(path: &str) -> TextureSlot {
    TextureSlot(Some(TextureName {
        dti: 0x241f_5deb,
        path: Text::from(path),
    }))
}

fn setting(albedo_map: TextureSlot, normal_map: TextureSlot) -> Setting {
    Setting {
        curve_begin_value: F32(0.0),
        curve_end_value: F32(1.0),
        ratio: F32(0.25),
        chain: Array([vector(1.0); 16]),
        normal: Array([vector(2.0); 16]),
        tangent: Array([vector(3.0); 16]),
        scale: F32(100.0),
        aspect: F32(1.0),
        begin: F32(10.0),
        width: F32(20.0),
        global_wind_param: vector(100.0),
        color_offset: vector(1.0),
        color_scale: vector(0.0),
        specular_power: F32(5.0),
        albedo_map,
        mask_map: TextureSlot(None),
        normal_map,
    }
}

fn field(dummy: u16, vertices: u8, clusters: Vec<Cluster>, settings: Vec<Setting>) -> Field {
    Field {
        dummy,
        use_comp: 1,
        grass_type: 0,
        vertex_count: u32::from(vertices),
        vertex_stride: 8,
        max_length: F32(200.0),
        vertices: Payload((0..vertices * 8).collect()),
        clusters: List(clusters),
        settings: List(settings),
    }
}

fn grass(dummy: u16, vertices: u8, clusters: Vec<Cluster>, settings: Vec<Setting>) -> Grass {
    Grass::V4048(Box::new(field(dummy, vertices, clusters, settings)))
}

/// The offset of the vertex buffer: the header, a flag, three words and a float.
const VERTICES: usize = 8 + 1 + 16;
/// A cluster's width.
const CLUSTER: usize = 12 + 32;
/// A setting's width before its textures.
const SETTING: usize = 12 + 3 * 256 + 16 + 48 + 4;

#[rstest]
#[case::nothing(field(0xcdcd, 0, vec![], vec![]), 0, 0)]
#[case::one_of_each(
    field(0xcdcd, 1, vec![cluster(0)], vec![setting(texture("stage/grass_BM"), TextureSlot(None))]),
    1,
    1
)]
#[case::many(
    field(
        0xcdcd,
        3,
        vec![cluster(0), cluster(-1), cluster(8)],
        vec![
            setting(TextureSlot(None), TextureSlot(None)),
            setting(texture("a"), texture("b_NM")),
            setting(texture(""), TextureSlot(None)),
        ],
    ),
    3,
    3
)]
#[case::a_zero_dummy(field(0, 2, vec![], vec![setting(TextureSlot(None), TextureSlot(None))]), 0, 1)]
fn a_grass_round_trips(#[case] field: Field, #[case] clusters: u32, #[case] settings: u32) {
    let model = Grass::V4048(Box::new(field.clone()));
    let bytes = round_trip(&model);
    let cluster_count = VERTICES + field.vertices.0.len();
    let setting_count = cluster_count + 4 + CLUSTER * field.clusters.0.len();
    assert_eq!(word(&bytes, cluster_count), clusters, "the cluster count");
    assert_eq!(word(&bytes, setting_count), settings, "the setting count");
    assert_eq!(&bytes[6..8], &field.dummy.to_le_bytes(), "the dummy");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_counts_a_path_with_its_nul() {
    let model = grass(
        0,
        0,
        vec![],
        vec![setting(texture("ab"), TextureSlot(None))],
    );
    let bytes = model.write(Layout::Pc).expect("writes");
    let albedo = VERTICES + 4 + 4 + SETTING;
    assert_eq!(word(&bytes, albedo), 3, "the path's length");
    assert_eq!(word(&bytes, albedo + 4), 0x241f_5deb, "the class id");
    assert_eq!(&bytes[albedo + 8..albedo + 11], b"ab\0");
    assert_eq!(&bytes[albedo + 11..], &[0; 8], "no mask and no normal map");
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rGrass", at: 0 })]
#[case::a_vertex_buffer_past_the_end(
    |b: Vec<u8>| set_word(b, 13, 1_000_000),
    Error::Truncated { what: "the vertex buffer", at: VERTICES }
)]
#[case::a_vertex_buffer_past_what_a_count_holds(
    |b: Vec<u8>| set_word(set_word(b, 13, u32::MAX), 17, u32::MAX),
    Error::Truncated { what: "the vertex buffer", at: VERTICES }
)]
#[case::a_cluster_count_past_the_end(
    |b: Vec<u8>| set_word(b, VERTICES + 8, 100_000),
    Error::Truncated { what: "a list's count", at: VERTICES + 8 }
)]
#[case::a_path_length_past_the_end(
    |b: Vec<u8>| set_word(b, VERTICES + 8 + 4 + CLUSTER + 4 + SETTING, 1000),
    Error::Truncated {
        what: "a texture path's length",
        at: VERTICES + 8 + 4 + CLUSTER + 4 + SETTING
    }
)]
#[case::a_path_without_its_nul(
    |mut b: Vec<u8>| { b[VERTICES + 8 + 4 + CLUSTER + 4 + SETTING + 9] = b'x'; b },
    Error::NonZero {
        what: "a texture path's terminator",
        at: VERTICES + 8 + 4 + CLUSTER + 4 + SETTING + 9
    }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: VERTICES + 8 + 4 + CLUSTER + 4 + SETTING + 18, count: 1 }
)]
fn a_malformed_grass_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let model = grass(
        0,
        1,
        vec![cluster(0)],
        vec![setting(texture("a"), TextureSlot(None))],
    );
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Grass::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_byte_short(15)]
#[case::a_byte_long(17)]
#[case::empty(0)]
fn a_vertex_buffer_of_another_length_is_not_written(#[case] length: usize) {
    let mut field = field(0, 2, vec![], vec![]);
    field.vertices = Payload(vec![7; length]);
    assert_eq!(
        Grass::V4048(Box::new(field)).write(Layout::Pc),
        Err(Error::Invalid {
            what: "the vertex buffer",
            why: "its length is not the one the fields before it give",
        })
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&grass(0, 1, vec![], vec![]), 4049);
    let model = read.expect("reads");
    assert_eq!(
        model,
        Grass::Unknown {
            version: 4049,
            bytes: Rest(bytes[6..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(4049)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::the_dummy("rGrass", "dummy", Some(0x76))]
#[case::the_vertex_buffer("rGrass", "mpVertexBuffer", Some(0x110))]
#[case::a_cluster("rGrass::cCluster", "mVertexBase", Some(0x144))]
#[case::a_setting_texture("rGrass::cSetting", "mpNormalMap", Some(0x4f8))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = Grass::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}
