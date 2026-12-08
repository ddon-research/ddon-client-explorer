//! The effect classes: their files are counted by version status, the grass winds (whose PS4
//! layout is the PC's) cross to the PS4 and back, and a named grass wind gives its parameter
//! sets.

use crate::support::{FamilyInfo, rom};
use ddon_schema::Layout;
use ddon_schema::core::Resource;
use ddon_schema::grass_wind::GrassWind;

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rEffectAnim", "rEffectList", "rEffectProvider", "rGrassWind"],
    same_crossed: &["rGrassWind"],
    ..FamilyInfo::NONE
};

#[test]
fn a_grass_wind_names_its_parameter_sets() {
    let Some(rom) = rom() else {
        return;
    };
    let bytes = crate::support::read(rom.join("job01_cs04/effect/grw/g_cm00_00.grw")).expect("reads");
    let model = GrassWind::read(&bytes, Layout::Pc).expect("reads");
    let sets = match &model {
        GrassWind::V3396(wind) => wind.param_sets.0.as_slice(),
        GrassWind::Unknown { .. } => &[],
    };
    let named: Vec<_> = sets
        .iter()
        .map(|set| (set.name.0.as_bytes(), set.keys.0.len()))
        .collect();
    let expected: [(&[u8], usize); 4] = [
        (b"mAmplification", 6),
        (b"mFrequency", 2),
        (b"mElapsedPhase", 6),
        (b"mAttenuation", 6),
    ];
    assert_eq!(named, expected);
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}

#[test]
fn a_2d_effect_a_strip_and_a_vibration_give_their_headers_and_write_back() {
    use ddon_schema::effect_2d::Effect2D;
    use ddon_schema::effect_strip::EffectStrip;
    use ddon_schema::vibration::Vibration;
    let Some(rom) = rom() else {
        return;
    };
    let read = |file: &str| crate::support::read(rom.join(file)).expect("reads");
    let bytes = read("em_common/effect/rtt/cm/e_cm001_00.e2d");
    let model = Effect2D::read(&bytes, Layout::Pc).expect("reads");
    let header = match &model {
        Effect2D::V20120306(header) => Some((header.params.entries.len(), header.params.size())),
        Effect2D::Unknown { .. } => None,
    };
    // Three units in a buffer of 0x940 bytes.
    assert_eq!(header, Some((3, Ok(0x940))));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("job06_cs11/effect/efs/cm/r_cm000_10.efs");
    let model = EffectStrip::read(&bytes, Layout::Pc).expect("reads");
    let header = match &model {
        EffectStrip::V20080912(strip) => Some((
            strip.params.0.len(),
            strip.total_vertex_num,
            strip.params.0.iter().map(|part| part.vertices.len()).sum::<usize>(),
            strip.params.size(),
        )),
        EffectStrip::Unknown { .. } => None,
    };
    // One part of nine vertices in a buffer of 300 bytes.
    assert_eq!(header, Some((1, 9, 9, Ok(300))));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
    let bytes = read("EM/EM010302/obj/em/emParams/em_common.vib");
    let model = Vibration::read(&bytes, Layout::Pc).expect("reads");
    let counts = match &model {
        Vibration::V20110824(vibrations) => {
            let pads = vibrations.list.iter().filter(|entry| entry.pad.is_some());
            let cams = vibrations.list.iter().filter(|entry| entry.cam.is_some());
            Some((vibrations.base_fps, vibrations.list.len(), pads.count() + cams.count()))
        }
        Vibration::Unknown { .. } => None,
    };
    // At 30 frames a second, 37 vibrations with 25 parameters between them.
    assert_eq!(counts, Some((30, 37, 25)));
    assert_eq!(model.write(Layout::Pc), Ok(bytes));
}
