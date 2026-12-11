//! `map export` conformance against the real client (`DDON_CLIENT_DIR`):
//! - `st0200` (`lb000_m00`): 8 localized spot markers (no `spot <id>` fallback)
//! - `st0418` (`rm110_m01`): OBB `-9999` floor hit-testing (floor 0 = 1 spot, floor 1 = 3 spots)
//! - `sfield000_m00`: `mDispWideMap` filtering on land maps
//! - `--tile-side 256`: proportional image and marker coordinate scaling

use crate::support::{rom, run_cli};

fn parse_markers(printed: &str) -> Vec<(&str, f32, f32, &str)> {
    printed
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("marker\t")?;
            let mut parts = rest.splitn(4, '\t');
            let kind = parts.next()?;
            let x = parts.next()?.parse().ok()?;
            let y = parts.next()?.parse().ok()?;
            let name = parts.next()?;
            Some((kind, x, y, name))
        })
        .collect()
}

#[test]
fn st0200_exports_eight_localized_spots_without_fallback() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8 path");
    let dir = tempfile::tempdir().expect("tempdir");
    let out = dir.path().join("st0200.png");
    let out_str = out.to_str().expect("UTF-8 path");

    let (res, printed) = run_cli(&[
        "map", "export", "st0200", "--client", rom, "--markers", "--out", out_str,
    ]);
    assert!(res.is_ok(), "{res:?}\n{printed}");
    assert!(
        printed.contains("map\tlb000_m00\tfloor 0\tvariant 0\tsize 1024x1536\ttiles 6\tmarkers 8"),
        "{printed}"
    );

    let markers = parse_markers(&printed);
    assert_eq!(markers.len(), 8);
    assert!(
        markers
            .iter()
            .all(|(kind, _, _, name)| *kind == "spot" && !name.starts_with("spot ")),
        "{markers:?}"
    );
    let names: Vec<&str> = markers.iter().map(|(_, _, _, name)| *name).collect();
    for expected in [
        "Central Square",
        "Shopping District",
        "Relay Station District",
        "Craft Room",
        "Cave Harbor",
        "Front Gate",
        "Audience Chamber",
        "Clan Hall",
    ] {
        assert!(names.contains(&expected), "missing {expected} in {names:?}");
    }
    let img = image::open(&out).expect("PNG reads");
    assert_eq!((img.width(), img.height()), (1024, 1536));
}

#[test]
fn st0418_filters_negative_floor_spots_via_obb_shapes() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8 path");
    let dir = tempfile::tempdir().expect("tempdir");

    let out0 = dir.path().join("st0418_f0.png");
    let (res0, printed0) = run_cli(&[
        "map",
        "export",
        "st0418",
        "--client",
        rom,
        "--floor",
        "0",
        "--markers",
        "--out",
        out0.to_str().expect("UTF-8 path"),
    ]);
    assert!(res0.is_ok(), "{res0:?}\n{printed0}");
    assert!(
        printed0.contains("map\trm110_m01\tfloor 0\tvariant 0\tsize 1024x1536\ttiles 2\tmarkers 1"),
        "{printed0}"
    );
    let markers0 = parse_markers(&printed0);
    assert_eq!(markers0.len(), 1);
    assert_eq!(markers0[0].3, "Mergan Alchemdia");

    let out1 = dir.path().join("st0418_f1.png");
    let (res1, printed1) = run_cli(&[
        "map",
        "export",
        "st0418",
        "--client",
        rom,
        "--floor",
        "1",
        "--markers",
        "--out",
        out1.to_str().expect("UTF-8 path"),
    ]);
    assert!(res1.is_ok(), "{res1:?}\n{printed1}");
    assert!(
        printed1.contains("map\trm110_m01\tfloor 1\tvariant 0\tsize 1024x1536\ttiles 4\tmarkers 3"),
        "{printed1}"
    );
    let markers1 = parse_markers(&printed1);
    assert_eq!(markers1.len(), 3);
    let names1: Vec<&str> = markers1.iter().map(|(_, _, _, name)| *name).collect();
    for expected in [
        "Sealed Sepulcher",
        "Elixir Refining Chamber",
        "Mergoda Ruins: Royal Palace Level",
    ] {
        assert!(names1.contains(&expected), "missing {expected} in {names1:?}");
    }
}

#[test]
fn sfield000_filters_non_wide_map_points() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8 path");
    let dir = tempfile::tempdir().expect("tempdir");

    let out_land = dir.path().join("sfield000.png");
    let (res, printed) = run_cli(&[
        "map",
        "export",
        "sfield000_m00",
        "--client",
        rom,
        "--markers",
        "--out",
        out_land.to_str().expect("UTF-8 path"),
    ]);
    assert!(res.is_ok(), "{res:?}\n{printed}");
    assert!(
        printed.contains("map\tsfield000_m00\tfloor 0\tvariant 0\tsize 1536x2048\ttiles 12\tmarkers 21"),
        "{printed}"
    );
    let markers = parse_markers(&printed);
    assert_eq!(markers.len(), 21);
    assert!(
        markers
            .iter()
            .all(|(kind, _, _, name)| *kind == "point" && !name.starts_with("point ")),
        "{markers:?}"
    );
}

#[test]
fn tile_side_256_scales_output_and_marker_positions() {
    let Some(rom) = rom() else {
        return;
    };
    let rom = rom.to_str().expect("UTF-8 path");
    let dir = tempfile::tempdir().expect("tempdir");

    let out512 = dir.path().join("st0200_512.png");
    let (res512, printed512) = run_cli(&[
        "map",
        "export",
        "st0200",
        "--client",
        rom,
        "--markers",
        "--out",
        out512.to_str().expect("UTF-8 path"),
    ]);
    assert!(res512.is_ok(), "{res512:?}\n{printed512}");

    let out256 = dir.path().join("st0200_256.png");
    let (res256, printed256) = run_cli(&[
        "map",
        "export",
        "st0200",
        "--client",
        rom,
        "--markers",
        "--tile-side",
        "256",
        "--out",
        out256.to_str().expect("UTF-8 path"),
    ]);
    assert!(res256.is_ok(), "{res256:?}\n{printed256}");
    assert!(
        printed256.contains("map\tlb000_m00\tfloor 0\tvariant 0\tsize 512x768\ttiles 6\tmarkers 8"),
        "{printed256}"
    );

    let img256 = image::open(&out256).expect("PNG reads");
    assert_eq!((img256.width(), img256.height()), (512, 768));

    let m512 = parse_markers(&printed512);
    let m256 = parse_markers(&printed256);
    assert_eq!(m512.len(), m256.len());
    for ((_, x512, y512, n512), (_, x256, y256, n256)) in m512.iter().zip(m256.iter()) {
        assert_eq!(n512, n256);
        assert!((x256 - x512 * 0.5).abs() <= 0.15, "{n256}: {x256} vs {x512}");
        assert!((y256 - y512 * 0.5).abs() <= 0.15, "{n256}: {y256} vs {y512}");
    }
}
