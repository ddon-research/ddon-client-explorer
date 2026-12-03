//! The effect classes: their files are counted by version status, the grass winds (whose PS4
//! layout is the PC's) cross to the PS4 and back, and a named grass wind gives its parameter
//! sets.

use crate::support::{FamilyInfo, rom};
use ddon_client::Layout;
use ddon_client::core::Resource;
use ddon_client::grass_wind::GrassWind;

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
    let bytes = std::fs::read(rom.join("job01_cs04/effect/grw/g_cm00_00.grw")).expect("reads");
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
