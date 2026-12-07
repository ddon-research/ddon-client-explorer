//! rDeformWeightMap: a soft body reads and writes back with every buffer as its values, each
//! texture kind's texels in place, a half kept bit for bit through its document, and the soft
//! body buffer's size computed; a file of no level still holds one; a buffer past the end, a
//! soft body buffer of no whole words, a flag that is neither 0 nor 1 and a trailing byte are
//! refused; a buffer of another length than its counts give and levels other than `mNumLOD`
//! says are not written; and another version is kept as bytes.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_client_test::round_trip as support;

use ddon_client::core::{FieldTable, Resource, Rest, VersionStatus};
use ddon_client::deform_weight_map::{
    DeformWeightMap, FloatRow, HalfRow, LEVEL_COUNT, Lod, Records, SizedWords, SoftBody,
};
use ddon_client::tbl2::types::{Array, Bool32, F16, F32};
use ddon_client::{Error, Layout};
use rstest::rstest;
use support::{round_trip, row, set_word, with_version, word};

fn count(n: u32) -> usize {
    usize::try_from(n).expect("a short buffer")
}

/// `n` words from `seed` on.
fn words(n: u32, seed: u32) -> Records<u32> {
    Records((seed..).take(count(n)).collect())
}

/// `rows` rows of halves, each texel's four the bits from `seed` on.
fn half_rows(rows: u32, seed: u16) -> Records<HalfRow> {
    let texel = |n: u16| Array([0, 1, 2, 3].map(|k| F16(seed.wrapping_add(n).wrapping_add(k))));
    let row = Array(std::array::from_fn(|n| {
        texel(u16::try_from(n).expect("a texel"))
    }));
    Records(vec![row; count(rows)])
}

/// `rows` rows of floats, each texel `seed`, a half, a quarter and an eighth.
fn float_rows(rows: u32, seed: f32) -> Records<FloatRow> {
    let texel = Array([seed, 0.5, 0.25, 0.125].map(F32));
    Records(vec![Array([texel; 32]); count(rows)])
}

fn lod(particles: u32, rows: u32, soft_body: usize) -> Lod {
    Lod {
        num_particles: particles,
        vtx_tex_h: rows,
        wind_barycentric_idx: 5,
        tex_init: half_rows(rows, 1),
        tex_batch_vtx: [0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17].map(|n| half_rows(rows, n)),
        tex_fix_prim_vtx: half_rows(rows, 2),
        tex_fix_joint: float_rows(rows, 3.0),
        tex_fix_weight: float_rows(rows, 4.0),
        tex_fix_normal: half_rows(rows, 5),
        tex_wind_normal: half_rows(rows, 6),
        soft_body_vb: SizedWords(vec![9; soft_body / 4]),
        vb_byte_idx: words(particles, 7),
        vb_prim_idx: words(particles, 8),
    }
}

fn soft_body(num_lod: u32, lods: Vec<Lod>, vertex_bases: u32, prims: u32) -> DeformWeightMap {
    DeformWeightMap::V53(Box::new(body(num_lod, lods, vertex_bases, prims)))
}

fn body(num_lod: u32, lods: Vec<Lod>, vertex_bases: u32, prims: u32) -> SoftBody {
    SoftBody {
        grass_wind: Bool32(true),
        detailed_wind: Bool32(false),
        pseudo_wind: Bool32(true),
        wind_scale_point: F32(1.0),
        wind_scale_direction: F32(0.5),
        n_collision: Bool32(false),
        nc_global_weight: F32(0.25),
        image_space_collision: Bool32(false),
        approx_scr_collision: Bool32(true),
        scr_collision: Bool32(false),
        sbc_type: 3,
        sbc_filter: 0xffff_ffff,
        collider_collision: Bool32(true),
        collider_type: 1,
        collider_filter: 2,
        vtx_col_size: F32(4.0),
        reset_restart: Bool32(false),
        sim_culling: Bool32(true),
        alpha: F32(0.75),
        max_iterate: 8,
        gravity: Array([F32(0.0), F32(-980.0), F32(-0.0)]),
        weight_offset: F32(0.0),
        avoid_z_fight: F32(0.01),
        world_coeff_trans: F32(1.0),
        world_coeff_rot: F32(1.0),
        base_joint_no: -1,
        wind_group_mask: 1,
        sound_threashold: F32(10.0),
        local_only: Bool32(false),
        num_lod,
        lods,
        soft_body_vb_stride: 32,
        vertex_base_num: vertex_bases,
        vertex_base: words(vertex_bases, 0x20),
        prim_num: prims,
        is_sim_per_prim: Records(vec![-1; count(prims)]),
        reduction_vertex_base: words(prims, 0x22),
    }
}

/// The offset of `mNumLOD`: the header and the settings before it.
const NUM_LOD: usize = 8 + 31 * 4;
/// The offset of the first level's first texture.
const TEX_INIT: usize = NUM_LOD + 4 + 12;

#[rstest]
#[case::no_level_holds_one(soft_body(0, vec![lod(0, 0, 0)], 0, 0), 0)]
#[case::one_level(soft_body(1, vec![lod(3, 1, 16)], 2, 1), 1)]
#[case::many_levels(soft_body(3, vec![lod(4, 2, 64), lod(0, 0, 0), lod(1, 1, 8)], 5, 3), 3)]
fn a_deform_weight_map_round_trips(#[case] model: DeformWeightMap, #[case] num_lod: u32) {
    let bytes = round_trip(&model);
    assert_eq!(word(&bytes, NUM_LOD), num_lod, "mNumLOD");
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Expected
    );
}

#[test]
fn the_writer_sizes_the_soft_body_buffer() {
    let bytes = soft_body(1, vec![lod(2, 1, 24)], 0, 0)
        .write(Layout::Pc)
        .expect("writes");
    let size_at = TEX_INIT + 256 * 12 + 512 * 2;
    assert_eq!(word(&bytes, size_at), 24, "the soft body buffer's size");
    let end = size_at + 4 + 24 + 2 * 8 + 4 + 4 + 4;
    assert_eq!(bytes.len(), end);
}

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "rDeformWeightMap", at: 0 })]
#[case::a_flag_that_is_two(
    |b: Vec<u8>| set_word(b, 8, 2),
    Error::Unexpected { what: "a bool", at: 8, found: 2, expected: 1 }
)]
#[case::textures_past_the_end(
    |b: Vec<u8>| set_word(b, NUM_LOD + 8, 1000),
    Error::Truncated { what: "mpTexInit", at: TEX_INIT }
)]
#[case::particle_indices_past_the_end(
    |b: Vec<u8>| set_word(b, NUM_LOD + 4, 1000),
    Error::Truncated { what: "mVbByteIdx", at: TEX_INIT + 256 * 12 + 512 * 2 + 4 + 16 }
)]
#[case::a_soft_body_buffer_past_the_end(
    |b: Vec<u8>| set_word(b, TEX_INIT + 256 * 12 + 512 * 2, 100_000),
    Error::Truncated { what: "mpSoftBodyVB's size", at: TEX_INIT + 256 * 12 + 512 * 2 }
)]
#[case::a_soft_body_buffer_of_no_whole_words(
    |b: Vec<u8>| set_word(b, TEX_INIT + 256 * 12 + 512 * 2, 6),
    Error::Invalid { what: "mpSoftBodyVB's size", why: "it is not a whole count of 32-bit words" }
)]
#[case::a_trailing_byte(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: TEX_INIT + 256 * 12 + 512 * 2 + 4 + 16 + 8 + 8 + 4 + 4 + 8, count: 1 }
)]
fn a_malformed_deform_weight_map_is_refused(
    #[case] spoil: fn(Vec<u8>) -> Vec<u8>,
    #[case] expected: Error,
) {
    let bytes = soft_body(1, vec![lod(1, 1, 16)], 1, 1)
        .write(Layout::Pc)
        .expect("writes");
    assert_eq!(
        DeformWeightMap::read(&spoil(bytes), Layout::Pc),
        Err(expected)
    );
}

#[rstest]
#[case::two_levels_for_one(1, 2)]
#[case::no_level_for_none(0, 0)]
#[case::one_level_for_two(2, 1)]
fn levels_other_than_the_count_says_are_not_written(#[case] num_lod: u32, #[case] held: usize) {
    let model = soft_body(num_lod, vec![lod(0, 0, 0); held], 0, 0);
    assert_eq!(model.write(Layout::Pc), Err(LEVEL_COUNT));
}

#[rstest]
#[case::a_texture(|body: &mut SoftBody| { body.lods[0].tex_fix_joint.0.pop(); }, "mpTexFixJoint")]
#[case::a_batch_texture(|body: &mut SoftBody| body.lods[0].tex_batch_vtx[7].0.clear(), "mpTexBatchVtx")]
#[case::particle_indices(|body: &mut SoftBody| body.lods[0].vb_prim_idx.0.clear(), "mVbPrimIdx")]
#[case::vertex_bases(|body: &mut SoftBody| body.vertex_base.0.push(0), "mpVertexBase")]
#[case::primitive_flags(|body: &mut SoftBody| body.is_sim_per_prim.0.clear(), "mpIsSimPerPrim")]
fn a_buffer_of_another_length_is_not_written(
    #[case] spoil: fn(&mut SoftBody),
    #[case] what: &'static str,
) {
    let mut body = body(1, vec![lod(1, 1, 16)], 1, 1);
    spoil(&mut body);
    assert_eq!(
        DeformWeightMap::V53(Box::new(body)).write(Layout::Pc),
        Err(Error::Invalid {
            what,
            why: "its length is not the one the fields before it give",
        })
    );
}

#[test]
fn another_version_is_kept_as_bytes() {
    let (read, bytes) = with_version(&soft_body(0, vec![lod(0, 0, 0)], 0, 0), 52);
    let model = read.expect("reads");
    assert_eq!(
        model,
        DeformWeightMap::Unknown {
            version: 52,
            bytes: Rest(bytes[8..].to_vec())
        }
    );
    assert_eq!(
        model.version_status(&ddon_client::Layout::Pc.into()),
        VersionStatus::Uncited(52)
    );
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_flag("rDeformWeightMap", "mGrassWind", Some(0xb4))]
#[case::the_level_count("rDeformWeightMap", "mNumLOD", Some(0x80))]
#[case::the_last_buffer("rDeformWeightMap", "mpReductionVertexBase", Some(0xa0))]
#[case::a_level_texture("rDeformWeightMap::LOD", "mpTexWindNormal", Some(0x78))]
#[case::a_level_buffer("rDeformWeightMap::LOD", "mpSoftBodyVB", Some(0x88))]
fn the_field_table_names_each_member(
    #[case] record: &str,
    #[case] name: &str,
    #[case] member_offset: Option<usize>,
) {
    let rows = DeformWeightMap::field_table(Layout::Pc);
    assert_eq!(row(&rows, record, name).member_offset, member_offset);
}

/// The offset of the first level's texture `n`, counting the eight batch textures each.
const fn texture_at(n: usize) -> usize {
    let halves_before = if n < 10 { n } else { 10 + n.saturating_sub(12) };
    let floats_before = if n < 12 { n.saturating_sub(10) } else { 2 };
    TEX_INIT + 256 * halves_before + 512 * floats_before
}

#[rstest]
#[case::init_halves(texture_at(0), &[1, 0, 2, 0, 3, 0, 4, 0])]
#[case::a_batch_texture_s_halves(texture_at(1), &[0x10, 0, 0x11, 0, 0x12, 0, 0x13, 0])]
#[case::fix_prim_vtx_halves(texture_at(9), &[2, 0, 3, 0, 4, 0, 5, 0])]
#[case::fix_joint_floats(texture_at(10), &[0, 0, 0x40, 0x40, 0, 0, 0, 0x3f])]
#[case::fix_weight_floats(texture_at(11), &[0, 0, 0x80, 0x40, 0, 0, 0, 0x3f])]
#[case::fix_normal_halves(texture_at(12), &[5, 0, 6, 0, 7, 0, 8, 0])]
#[case::wind_normal_halves(texture_at(13), &[6, 0, 7, 0, 8, 0, 9, 0])]
fn a_row_of_each_texture_kind_writes_its_texels_in_place(
    #[case] at: usize,
    #[case] first_texel: &[u8],
) {
    let model = soft_body(1, vec![lod(1, 1, 16)], 1, 1);
    let bytes = round_trip(&model);
    assert_eq!(&bytes[at..at + first_texel.len()], first_texel);
}

/// The model of a file whose first texture's first half is `bits`.
fn with_first_half(bits: u16) -> (DeformWeightMap, Vec<u8>) {
    let mut bytes = soft_body(1, vec![lod(1, 1, 16)], 1, 1)
        .write(Layout::Pc)
        .expect("writes");
    bytes[TEX_INIT..TEX_INIT + 2].copy_from_slice(&bits.to_le_bytes());
    let model = DeformWeightMap::read(&bytes, Layout::Pc).expect("reads");
    (model, bytes)
}

fn first_half(model: &DeformWeightMap) -> Option<F16> {
    match model {
        DeformWeightMap::V53(body) => body.lods[0].tex_init.0[0].0[0].0.first().copied(),
        DeformWeightMap::Unknown { .. } => None,
    }
}

#[rstest]
#[case::a_quiet_nan(0x7e00, "\"nan:0x7e00\"")]
#[case::a_signalling_nan_s_payload(0x7c01, "\"nan:0x7c01\"")]
#[case::a_negative_nan_s_payload(0xfd55, "\"nan:0xfd55\"")]
#[case::an_infinity(0x7c00, "\"inf\"")]
#[case::negative_zero(0x8000, "-0.0")]
#[case::the_least_subnormal(0x0001, "5.9604645e-8")]
#[case::the_greatest_half(0x7bff, "65504.0")]
fn a_half_is_kept_bit_for_bit_through_its_document(#[case] bits: u16, #[case] json: &str) {
    let (model, bytes) = with_first_half(bits);
    assert_eq!(first_half(&model), Some(F16(bits)));
    assert_eq!(serde_json::to_string(&F16(bits)).expect("serializes"), json);
    let document = serde_json::to_value(&model).expect("serializes");
    let back: DeformWeightMap = serde_json::from_value(document).expect("and back");
    assert_eq!(back.write(Layout::Pc), Ok(bytes));
}

#[rstest]
#[case::a_value_held_exactly("0.5", Some(0x3800))]
#[case::the_nearest_half("0.1", Some(0x2e66))]
#[case::the_greatest_half("65504", Some(0x7bff))]
#[case::past_the_range("65520", None)]
#[case::past_the_range_negative("-1e10", None)]
#[case::an_infinity_s_spelling("\"-inf\"", Some(0xfc00))]
#[case::an_infinity_s_bits_as_a_nan("\"nan:0x7c00\"", None)]
#[case::a_nan_of_three_digits("\"nan:0x7e0\"", None)]
#[case::another_spelling("\"half\"", None)]
fn a_half_reads_from_a_number_or_its_spelling(#[case] json: &str, #[case] bits: Option<u16>) {
    assert_eq!(serde_json::from_str::<F16>(json).ok(), bits.map(F16));
}
