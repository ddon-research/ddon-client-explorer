//! rGrass: a field reads and writes back with its vertices of the layout `mUseComp` selects and
//! the counts, stride and path lengths the writer computes, the header's `dummy` comes back as read, a buffer, count
//! or path past the end and a trailing byte are refused, a stride other than the layout's is
//! refused, vertices of the other layout than `mUseComp` selects are not written, and another version is kept as bytes.

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::grass::{
    Cluster, CompressedVertex, Field, FullVertex, Grass, Setting, TextureName, TextureSlot,
    VERTEX_LAYOUT, Vertices,
};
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

/// An `IAGrassHicomp` vertex whose bytes are `n` to `n + 7`.
fn compressed(n: u8) -> CompressedVertex {
    let n = n.wrapping_mul(8);
    CompressedVertex {
        position: [n, n + 1, n + 2],
        vertex_no: n + 3,
        angle: n + 4,
        lightmap: n + 5,
        color_blend: n + 6,
        ambocc: n + 7,
    }
}

/// An `IAGrass` vertex whose bytes are 0 to 11.
const FULL: FullVertex = FullVertex {
    position: [0, 1, 2],
    color_blend: 3,
    cos_sin: [4, 5],
    lightmap: 6,
    vertex_no: 7,
    width_height: [8, 9],
    grass_power: 10,
    ambocc: 11,
};

fn field(dummy: u16, vertices: u8, clusters: Vec<Cluster>, settings: Vec<Setting>) -> Field {
    Field {
        dummy,
        use_comp: 1,
        grass_type: 0,
        max_length: F32(200.0),
        vertices: Vertices::Compressed((0..vertices).map(compressed).collect()),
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
    let cluster_count = VERTICES + 8 * field.vertices.len();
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
    Error::Truncated { what: "rGrass", at: 0 }
)]
#[case::the_maximum_vertex_count(
    |b: Vec<u8>| set_word(b, 13, u32::MAX),
    Error::Truncated { what: "rGrass", at: 0 }
)]
#[case::the_other_layout_s_stride(
    |b: Vec<u8>| set_word(b, 17, 12),
    Error::Unexpected { what: "mVertexStride", at: 17, found: 12, expected: 8 }
)]
#[case::a_stride_off_by_one(
    |b: Vec<u8>| set_word(b, 17, 9),
    Error::Unexpected { what: "mVertexStride", at: 17, found: 9, expected: 8 }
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
#[case::compressed_with_use_comp_clear(0, Vertices::Compressed(vec![compressed(0)]))]
#[case::full_with_use_comp_set(1, Vertices::Full(vec![FULL]))]
#[case::full_with_use_comp_past_one(2, Vertices::Full(vec![]))]
fn vertices_of_the_other_layout_are_not_written(#[case] use_comp: u8, #[case] vertices: Vertices) {
    let mut field = field(0, 0, vec![], vec![]);
    field.use_comp = use_comp;
    field.vertices = vertices;
    assert_eq!(
        Grass::V4048(Box::new(field)).write(Layout::Pc),
        Err(VERTEX_LAYOUT)
    );
}

#[rstest]
#[case::compressed_none(1, Vertices::Compressed(vec![]), 8, vec![])]
#[case::compressed_two(
    1,
    Vertices::Compressed(vec![compressed(0), compressed(1)]),
    8,
    (0..16).collect()
)]
#[case::compressed_with_use_comp_past_one(7, Vertices::Compressed(vec![compressed(1)]), 8, (8..16).collect())]
#[case::full_one(0, Vertices::Full(vec![FULL]), 12, (0..12).collect())]
fn the_vertices_write_their_layout_s_bytes_and_stride(
    #[case] use_comp: u8,
    #[case] vertices: Vertices,
    #[case] stride: u32,
    #[case] expected: Vec<u8>,
) {
    let mut field = field(0, 0, vec![], vec![]);
    field.use_comp = use_comp;
    field.vertices = vertices;
    let count = u32::try_from(field.vertices.len()).expect("few vertices");
    let bytes = round_trip(&Grass::V4048(Box::new(field)));
    assert_eq!(word(&bytes, 13), count, "mVertexCount");
    assert_eq!(word(&bytes, 17), stride, "mVertexStride");
    assert_eq!(bytes[VERTICES..VERTICES + expected.len()], expected);
}

#[test]
fn a_document_holds_each_vertex_s_values_as_integers() {
    let document = serde_json::to_value(field(0, 1, vec![], vec![])).expect("serializes");
    assert_eq!(
        document["vertices"]["Compressed"][0],
        serde_json::json!({
            "position": [0, 1, 2],
            "vertex_no": 3,
            "angle": 4,
            "lightmap": 5,
            "color_blend": 6,
            "ambocc": 7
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
