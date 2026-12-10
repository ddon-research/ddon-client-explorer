//! `ddon_export::map_stitch`: map screen scales, tile/setting naming, tile decoding, grid
//! stitching, marker overlay rendering, PNG encoding, and invalid-input refusals.

use ddon_client::Layout;
use ddon_client::core::{Resource, Rest};
use ddon_client::map::spot::Spot;
use ddon_client::map::{FieldMapPoint, MapData, MapSetting};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::texture::Texture;
use ddon_client_test::fixture::archive::texture;
use ddon_export::map_stitch::{
    MapScreen, Marker, MarkerKind, StitchOptions, TILE_SIDE, TileInput, decode_tile_texture,
    draw_markers, floor_count, map_point, marker_from_field_point, marker_from_spot,
    setting_res_id, spots_archive, stitch_floor, stitch_floor_png, tile_name,
};
use ddon_export::texture::decode_png;
use image::{Rgba, RgbaImage};
use rstest::rstest;

fn solid_tile(side: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(side, side, Rgba(color))
}

fn sample_setting(floors: &[u32]) -> MapSetting {
    MapSetting {
        center: Array([F32(512.0), F32(256.0)]),
        floor_base_id: 0,
        floor_base_size_id: 0,
        texture_num_x: 2,
        texture_num_y: 2,
        rect: [0; 4],
        foundation_scale: F32(0.0),
        offset_pos_x: F32(0.0),
        offset_pos_y: F32(0.0),
        use_id_tex: Bool(false),
        data: List(
            floors
                .iter()
                .map(|&floor_id| MapData {
                    shape: None,
                    floor_id,
                })
                .collect(),
        ),
    }
}

#[rstest]
#[case::stage("lb000_m00", MapScreen::Stage, 0.028_444_444)]
#[case::field("field000_m00", MapScreen::Field, 0.008_982_456)]
#[case::land("sfield004_m00", MapScreen::Land, 0.002_245_614)]
fn map_screen_classification_and_projection(
    #[case] name: &str,
    #[case] expected_screen: MapScreen,
    #[case] expected_scale: f64,
) {
    let screen = MapScreen::of_name(name);
    assert_eq!(screen, expected_screen);
    assert!((screen.scale() - expected_scale).abs() < 1.0e-7);

    let setting = sample_setting(&[0]);
    let pt = map_point(&setting, screen, [1000.0, 42.0, -500.0]);
    assert!((f64::from(pt[0]) - (512.0 + 1000.0 * expected_scale)).abs() < 1.0e-3);
    assert!((f64::from(pt[1]) - (256.0 - 500.0 * expected_scale)).abs() < 1.0e-3);
}

#[test]
fn naming_helpers_and_floor_counts_match_client_conventions() {
    assert_eq!(TILE_SIDE, 512);
    assert_eq!(setting_res_id("lb000_m00"), "RES_ID_LB000_M00_GMP");
    assert_eq!(spots_archive(200), "st0200_msd");
    assert_eq!(tile_name("m00", 1, 2, 0, 3, false), "m00_0102_0003");
    assert_eq!(tile_name("m00", 0, 1, 2, 0, true), "m00_0001_0200_ID");
    assert_eq!(floor_count(&sample_setting(&[])), 0);
    assert_eq!(floor_count(&sample_setting(&[0, 3, 1])), 4);
}

#[test]
fn decode_tile_texture_decodes_bc1_and_refuses_invalid_inputs() {
    let rgba = decode_tile_texture(&texture(), Layout::Pc).expect("decodes BC1 tile");
    assert_eq!((rgba.width(), rgba.height()), (4, 4));

    assert!(decode_tile_texture(b"not a texture", Layout::Pc).is_err());
    let unknown = Texture::Unknown {
        version: 0x1234,
        bytes: Rest(vec![0, 1, 2]),
    }
    .write(Layout::Pc)
    .expect("writes unknown");
    assert!(decode_tile_texture(&unknown, Layout::Pc).is_err());
}

#[test]
fn stitch_floor_places_tiles_in_row_column_order_and_resizes_when_needed() {
    let t00 = solid_tile(16, [255, 0, 0, 255]);
    let t01 = solid_tile(16, [0, 255, 0, 255]);
    let t10 = solid_tile(8, [0, 0, 255, 255]); // deliberately half-size to exercise resize
    let tiles = [
        TileInput {
            row: 0,
            column: 0,
            image: &t00,
        },
        TileInput {
            row: 0,
            column: 1,
            image: &t01,
        },
        TileInput {
            row: 1,
            column: 0,
            image: &t10,
        },
    ];
    let opts = StitchOptions {
        columns: 2,
        rows: 2,
        tile_side: 16,
        background: [10, 20, 30, 255],
    };
    let stitched = stitch_floor(&tiles, &opts).expect("stitches 2x2 grid");
    assert_eq!((stitched.width(), stitched.height()), (32, 32));
    assert_eq!(stitched.get_pixel(4, 4).0, [255, 0, 0, 255]);
    assert_eq!(stitched.get_pixel(20, 4).0, [0, 255, 0, 255]);
    assert_eq!(stitched.get_pixel(4, 20).0, [0, 0, 255, 255]);
    // Missing (1, 1) tile retains background color.
    assert_eq!(stitched.get_pixel(20, 20).0, [10, 20, 30, 255]);
}

#[test]
fn stitch_floor_refuses_invalid_grid_and_out_of_bounds_tiles() {
    let tile = solid_tile(4, [255, 255, 255, 255]);
    assert!(stitch_floor(&[], &StitchOptions::new(0, 1)).is_err());
    assert!(stitch_floor(&[], &StitchOptions::new(1, 0)).is_err());
    assert!(
        stitch_floor(
            &[],
            &StitchOptions {
                columns: 1,
                rows: 1,
                tile_side: 0,
                background: [0; 4],
            }
        )
        .is_err()
    );
    let oob = [TileInput {
        row: 2,
        column: 0,
        image: &tile,
    }];
    assert!(stitch_floor(&oob, &StitchOptions::new(2, 2)).is_err());
}

#[test]
fn stitch_floor_png_and_draw_markers_render_spots_and_labels() {
    let setting = sample_setting(&[0]);
    let spot = Spot {
        pos: Array([0.0, 0.0, 0.0].map(F32)),
        mess_id: 3,
        floor_no: 0,
        group_no: 0,
        floor_check: Bool(true),
    };
    let field_point = FieldMapPoint {
        kind: 1,
        mess_id: 5,
        id: 7,
        stage_no: 200,
        point: Array([F32(0.0), F32(0.0)]),
        world_pos: Array([-1000.0, 0.0, 1000.0].map(F32)),
        disp_wide_map: Bool(true),
        quest_id: 0,
    };
    let markers = [
        marker_from_spot(&setting, MapScreen::Stage, &spot, "Gate!".to_owned()),
        marker_from_field_point(&setting, MapScreen::Stage, &field_point, "Well".to_owned()),
        Marker {
            name: "Edge".to_owned(),
            position: [1018.0, 505.0],
            kind: MarkerKind::Spot,
        },
        Marker {
            name: String::new(),
            position: [100.0, 100.0],
            kind: MarkerKind::FieldPoint,
        },
        Marker {
            name: "OutOfBounds".to_owned(),
            position: [-200.0, 10.0],
            kind: MarkerKind::Spot,
        },
        Marker {
            name: "IgnoredNaN".to_owned(),
            position: [f32::NAN, 10.0],
            kind: MarkerKind::Spot,
        },
    ];

    let t0 = solid_tile(64, [30, 40, 50, 255]);
    let t1 = solid_tile(64, [40, 50, 60, 128]);
    let tiles = [
        TileInput {
            row: 0,
            column: 0,
            image: &t0,
        },
        TileInput {
            row: 0,
            column: 1,
            image: &t1,
        },
    ];
    let opts = StitchOptions {
        columns: 2,
        rows: 1,
        tile_side: 512,
        background: [24, 24, 24, 0],
    };

    let base_png = stitch_floor_png(&tiles, &opts, &[]).expect("base png");
    let marked_png = stitch_floor_png(&tiles, &opts, &markers).expect("marked png");
    assert_ne!(base_png, marked_png);

    let decoded = decode_png(&marked_png).expect("valid PNG");
    assert_eq!((decoded.width(), decoded.height()), (1024, 512));
    // Gate marker center at (512, 256) should have spot fill color [64, 200, 255, 255].
    assert_eq!(decoded.get_pixel(512, 256).0, [64, 200, 255, 255]);

    // Direct draw_markers call reports exact number of finite in-bounds markers drawn (4 of 6).
    let mut img = stitch_floor(&tiles, &opts).expect("stitched");
    let drawn = draw_markers(&mut img, &markers).expect("markers draw");
    assert_eq!(drawn, 4);
}
