//! `ddon_export::map_stitch`: map screen scales, tile/setting naming, tile decoding, grid
//! stitching, marker overlay rendering, PNG encoding, and invalid-input refusals.

use ddon_client::Layout;
use ddon_client::core::{Resource, Rest};
use ddon_client::layout_group::AreaHitShape;
use ddon_client::map::spot::Spot;
use ddon_client::map::{FieldMapPoint, MapData, MapSetting};
use ddon_client::tbl2::types::{Array, Bool, F32, List};
use ddon_client::texture::Texture;
use ddon_client::zone::{Aabb, Area, Cylinder, Obb, Shape, ShapeKind, Sphere};
use ddon_client_test::fixture::archive::texture;
use ddon_export::map_stitch::{
    MapScreen, Marker, MarkerKind, StitchOptions, TILE_SIDE, TileInput, decode_tile_texture,
    draw_markers, floor_count, floor_id_from_pos, map_point, marker_from_field_point,
    marker_from_spot, resolve_spot_floor, scale_marker_position, setting_res_id,
    shape_contains_point, spots_archive, stitch_floor, stitch_floor_png, tile_name,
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

fn sample_markers(setting: &MapSetting) -> [Marker; 6] {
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
        world_pos: Array([-3000.0, 0.0, 1000.0].map(F32)),
        disp_wide_map: Bool(true),
        quest_id: 0,
    };
    [
        marker_from_spot(setting, MapScreen::Stage, &spot, "Gate!".to_owned()),
        marker_from_field_point(setting, MapScreen::Stage, &field_point, "Well".to_owned()),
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
    ]
}

#[test]
fn stitch_floor_png_and_draw_markers_render_spots_and_labels() {
    let setting = sample_setting(&[0]);
    let markers = sample_markers(&setting);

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
    // Spot markers draw no pin dot at their base coordinate (512, 256).
    assert_eq!(decoded.get_pixel(512, 256).0, [40, 50, 60, 128]);
    // Spot label is centered near (512, 256 + 24 = 280), so pixels differ from the bare tile.
    let base_decoded = decode_png(&base_png).expect("base PNG");
    let spot_label_modified =
        (273..=287).any(|y| decoded.get_pixel(512, y) != base_decoded.get_pixel(512, y));
    assert!(
        spot_label_modified,
        "spot label should render around y = 256 + 24"
    );

    // FieldPoint ("Well") still draws an amber [255, 195, 50, 255] dot at its center.
    let well_pos = markers[1].position;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "in-bounds test pixel"
    )]
    let (wx, wy) = (well_pos[0].round() as u32, well_pos[1].round() as u32);
    assert_eq!(decoded.get_pixel(wx, wy).0, [255, 195, 50, 255]);

    // Direct draw_markers call reports exact number of finite in-bounds markers drawn (4 of 6).
    let mut img = stitch_floor(&tiles, &opts).expect("stitched");
    let drawn = draw_markers(&mut img, &markers).expect("markers draw");
    assert_eq!(drawn, 4);
}

fn hit_shape(kind: ShapeKind) -> AreaHitShape {
    AreaHitShape {
        name: ddon_client::Text::from("floor"),
        check_angle: 0.0,
        check_range: 0.0,
        check_toward: 0.0,
        angle_flag: Bool(false),
        toward_flag: Bool(false),
        shape_type: AreaHitShape::shape_type_of(&Shape {
            decay: 1.0,
            is_native_data: 0,
            kind: kind.clone(),
        })
        .unwrap_or(0),
        zone: Some(Shape {
            decay: 1.0,
            is_native_data: 0,
            kind,
        }),
    }
}

#[test]
fn resolve_spot_floor_tests_obb_and_shape_volumes_with_base_fallback() {
    // Rotated OBB (45 deg in XZ) at center (1000, 3000, -2000), half-extents (500, 400, 300).
    let c = std::f32::consts::FRAC_1_SQRT_2;
    let floor1_obb = hit_shape(ShapeKind::Obb(Obb {
        obb: [
            c, 0.0, c, 0.0, 0.0, 1.0, 0.0, 0.0, -c, 0.0, c, 0.0, 1000.0, 3000.0, -2000.0, 1.0,
            500.0, 400.0, 300.0, 0.0,
        ],
        decay_y: 1.0,
        decay_z: 1.0,
        is_enable_extended_decay: 0,
    }));
    let floor0_aabb = hit_shape(ShapeKind::Aabb(Aabb {
        aabb: [-100.0, 0.0, -100.0, 0.0, 100.0, 500.0, 100.0, 0.0],
        decay_y: 1.0,
        decay_z: 1.0,
        is_enable_extended_decay: 0,
    }));
    let setting = MapSetting {
        floor_base_id: 2,
        data: List(vec![
            MapData {
                shape: Some(floor0_aabb),
                floor_id: 0,
            },
            MapData {
                shape: Some(floor1_obb),
                floor_id: 1,
            },
        ]),
        ..sample_setting(&[])
    };

    let make_spot = |pos: [f32; 3], floor_no: i32, floor_check: bool| Spot {
        pos: Array(pos.map(F32)),
        mess_id: 1,
        floor_no,
        group_no: -9999,
        floor_check: Bool(floor_check),
    };

    // floor_check = false always returns None (visible on all floors).
    assert_eq!(
        resolve_spot_floor(&setting, &make_spot([0.0, 100.0, 0.0], -9999, false)),
        None
    );
    // Explicit non-negative floor_no ignores geometry.
    assert_eq!(
        resolve_spot_floor(&setting, &make_spot([0.0, 100.0, 0.0], 4, true)),
        Some(4)
    );
    // -9999 resolves against AABB -> floor 0.
    assert_eq!(
        resolve_spot_floor(&setting, &make_spot([10.0, 200.0, -50.0], -9999, true)),
        Some(0)
    );
    // -9999 resolves against rotated OBB -> floor 1.
    assert_eq!(
        resolve_spot_floor(
            &setting,
            &make_spot(
                [1000.0 + 300.0 * c, 3100.0, -2000.0 + 300.0 * c],
                -9999,
                true
            )
        ),
        Some(1)
    );
    // Outside all shapes falls back to floor_base_id (2).
    assert_eq!(
        resolve_spot_floor(
            &setting,
            &make_spot([99999.0, 99999.0, 99999.0], -9999, true)
        ),
        Some(2)
    );

    // Negative floor_base_id returns None when no shape matches.
    let no_base = MapSetting {
        floor_base_id: -1,
        ..setting
    };
    assert_eq!(floor_id_from_pos(&no_base, [99999.0, 0.0, 0.0]), None);
}

#[test]
fn shape_contains_point_tests_sphere_cylinder_and_area() {
    let sphere = hit_shape(ShapeKind::Sphere(Sphere {
        sphere: [10.0, 20.0, 30.0, 5.0],
    }));
    assert!(shape_contains_point(&sphere, [13.0, 24.0, 30.0]));
    assert!(!shape_contains_point(&sphere, [16.0, 20.0, 30.0]));

    let cyl = hit_shape(ShapeKind::Cylinder(Cylinder {
        cylinder: [0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0],
    }));
    assert!(shape_contains_point(&cyl, [3.0, 5.0, 0.0]));
    assert!(!shape_contains_point(&cyl, [3.0, 11.0, 0.0]));

    let area = hit_shape(ShapeKind::Area(Area {
        height: 10.0,
        bottom: 5.0,
        vertex: [
            0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0,
        ],
        concave_cross_pos: [0.0; 4],
        flg_convex: 1,
        concave_status: 0,
    }));
    assert!(shape_contains_point(&area, [5.0, 10.0, 5.0]));
    assert!(!shape_contains_point(&area, [5.0, 20.0, 5.0]));
    assert!(!shape_contains_point(&area, [15.0, 10.0, 5.0]));
}

#[test]
fn scale_marker_position_and_tile_side_256_scale_coordinates_and_labels() {
    assert_eq!(scale_marker_position([512.0, 256.0], 512), [512.0, 256.0]);
    assert_eq!(scale_marker_position([512.0, 256.0], 256), [256.0, 128.0]);

    let tile = solid_tile(64, [30, 40, 50, 255]);
    let tiles = [TileInput {
        row: 0,
        column: 0,
        image: &tile,
    }];
    let opts = StitchOptions {
        columns: 1,
        rows: 1,
        tile_side: 256,
        background: [24, 24, 24, 255],
    };
    let marker = Marker {
        name: "Hall".to_owned(),
        position: scale_marker_position([256.0, 256.0], 256),
        kind: MarkerKind::Spot,
    };
    let base = decode_png(&stitch_floor_png(&tiles, &opts, &[]).expect("base")).expect("png");
    let marked =
        decode_png(&stitch_floor_png(&tiles, &opts, &[marker]).expect("marked")).expect("png");
    assert_eq!((marked.width(), marked.height()), (256, 256));
    // Spot draws no dot at (128, 128), and renders centered label around y = 128 + 12 = 140.
    assert_eq!(marked.get_pixel(128, 128).0, [30, 40, 50, 255]);
    let labeled = (135..=145).any(|y| marked.get_pixel(128, y) != base.get_pixel(128, y));
    assert!(labeled, "scaled spot label should render around y = 140");
}
