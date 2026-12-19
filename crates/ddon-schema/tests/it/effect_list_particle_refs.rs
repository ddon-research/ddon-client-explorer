//! End-to-end verification that every `rEffectList` particle kind resolves its composed base and
//! own `Ref` offsets identically through `Params::parse` and round-trips byte-for-byte.

use ddon_schema::effect_list::{Heads, Params, ParamsArgs, Record};
use rstest::rstest;

#[derive(Clone, Copy)]
enum TargetKind {
    KfF32,
    KfColor,
    KfVec3,
    LevelCorrection,
    Culling,
    TexScroll,
    PatAnim,
    ShadeLight,
}

impl TargetKind {
    const fn width(self) -> usize {
        match self {
            Self::KfF32 | Self::KfColor | Self::KfVec3 => 16,
            Self::LevelCorrection | Self::ShadeLight => 0x20,
            Self::Culling => 0x30,
            Self::TexScroll => 0x40,
            Self::PatAnim => 0x50,
        }
    }

    fn matches(self, record: &Record) -> bool {
        matches!(
            (self, record),
            (Self::KfF32, Record::KeyframesF32(_))
                | (Self::KfColor, Record::KeyframesColor(_))
                | (Self::KfVec3, Record::KeyframesVector3(_))
                | (Self::LevelCorrection, Record::LevelCorrection(_))
                | (Self::Culling, Record::Culling(_))
                | (Self::TexScroll, Record::TexScroll(_))
                | (Self::PatAnim, Record::PatAnim(_))
                | (Self::ShadeLight, Record::ShadeLight(_))
        )
    }
}

#[derive(Clone, Copy)]
struct RefSpec {
    at: usize,
    shift: u32,
    bits: u32,
    target: TargetKind,
}

const COMMON: &[RefSpec] = &[
    RefSpec {
        at: 0x38,
        shift: 0,
        bits: 16,
        target: TargetKind::KfF32,
    },
    RefSpec {
        at: 0x38,
        shift: 16,
        bits: 16,
        target: TargetKind::KfF32,
    },
    RefSpec {
        at: 0x3c,
        shift: 0,
        bits: 16,
        target: TargetKind::LevelCorrection,
    },
    RefSpec {
        at: 0x3c,
        shift: 16,
        bits: 16,
        target: TargetKind::Culling,
    },
];

const DRAW: &[RefSpec] = &[
    RefSpec {
        at: 0x40,
        shift: 16,
        bits: 16,
        target: TargetKind::KfColor,
    },
    RefSpec {
        at: 0x44,
        shift: 0,
        bits: 16,
        target: TargetKind::KfF32,
    },
];

const FILTER: &[RefSpec] = &[RefSpec {
    at: 0x44,
    shift: 0,
    bits: 16,
    target: TargetKind::KfColor,
}];

const LIGHT: &[RefSpec] = &[
    RefSpec {
        at: 0x44,
        shift: 16,
        bits: 16,
        target: TargetKind::KfColor,
    },
    RefSpec {
        at: 0x7c,
        shift: 16,
        bits: 16,
        target: TargetKind::KfVec3,
    },
];

const BILLBOARD: &[RefSpec] = &[
    RefSpec {
        at: 0x198,
        shift: 0,
        bits: 32,
        target: TargetKind::KfF32,
    },
    RefSpec {
        at: 0x19c,
        shift: 0,
        bits: 32,
        target: TargetKind::ShadeLight,
    },
];

const POLYGON: &[RefSpec] = &[
    RefSpec {
        at: 0x1a8,
        shift: 0,
        bits: 32,
        target: TargetKind::TexScroll,
    },
    RefSpec {
        at: 0x1ac,
        shift: 0,
        bits: 32,
        target: TargetKind::KfVec3,
    },
    RefSpec {
        at: 0x1b0,
        shift: 0,
        bits: 32,
        target: TargetKind::KfF32,
    },
    RefSpec {
        at: 0x1b4,
        shift: 0,
        bits: 32,
        target: TargetKind::KfF32,
    },
    RefSpec {
        at: 0x1bc,
        shift: 0,
        bits: 32,
        target: TargetKind::KfVec3,
    },
];

fn build_particle_buffer(
    particle_type: u8,
    width: usize,
    selector: Option<(usize, u8)>,
    groups: &[&[RefSpec]],
) -> (Vec<u8>, Vec<(u32, TargetKind)>) {
    let start: u32 = 0x10;
    let start_usize = 0x10usize;
    let mut bytes = vec![0u8; start_usize + width];
    bytes[4..8].copy_from_slice(&(u32::from(particle_type) | (start << 8)).to_le_bytes());
    if let Some((offset, value)) = selector {
        bytes[start_usize + offset] = value;
    }
    let mut expected = Vec::new();
    for group in groups {
        for spec in *group {
            let target_at = bytes.len();
            let Ok(rel) = u32::try_from(target_at - start_usize) else {
                continue;
            };
            let mask = 1u32.checked_shl(spec.bits).map_or(u32::MAX, |b| b - 1);
            assert!(rel <= mask, "relative offset exceeds field bits");
            let word_at = start_usize + spec.at;
            let cur = u32::from_le_bytes([
                bytes[word_at],
                bytes[word_at + 1],
                bytes[word_at + 2],
                bytes[word_at + 3],
            ]);
            let next = cur | (rel << spec.shift);
            bytes[word_at..word_at + 4].copy_from_slice(&next.to_le_bytes());
            bytes.resize(target_at + spec.target.width(), 0);
            if let Ok(at32) = u32::try_from(target_at) {
                expected.push((at32, spec.target));
            }
        }
    }
    (bytes, expected)
}

#[rstest]
#[case::billboard(0, 0x1a0, None, &[COMMON, DRAW, BILLBOARD])]
#[case::polyline(1, 0x1b0, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x1a8, shift: 0, bits: 16, target: TargetKind::KfColor },
    RefSpec { at: 0x1a8, shift: 16, bits: 16, target: TargetKind::KfF32 },
    RefSpec { at: 0x1ac, shift: 0, bits: 16, target: TargetKind::KfF32 },
    RefSpec { at: 0x1ac, shift: 16, bits: 16, target: TargetKind::TexScroll },
]])]
#[case::polygon(2, 0x1f0, None, &[COMMON, DRAW, POLYGON])]
#[case::texline(3, 0x180, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x174, shift: 16, bits: 16, target: TargetKind::KfColor },
]])]
#[case::line(4, 0x60, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x54, shift: 16, bits: 16, target: TargetKind::KfColor },
]])]
#[case::model(5, 0x140, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x130, shift: 0, bits: 16, target: TargetKind::KfVec3 },
    RefSpec { at: 0x130, shift: 16, bits: 16, target: TargetKind::KfVec3 },
    RefSpec { at: 0x134, shift: 0, bits: 16, target: TargetKind::TexScroll },
    RefSpec { at: 0x138, shift: 0, bits: 16, target: TargetKind::PatAnim },
]])]
#[case::prim_model(6, 0x260, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x240, shift: 0, bits: 32, target: TargetKind::TexScroll },
    RefSpec { at: 0x244, shift: 0, bits: 32, target: TargetKind::KfColor },
    RefSpec { at: 0x248, shift: 0, bits: 32, target: TargetKind::KfVec3 },
    RefSpec { at: 0x24c, shift: 0, bits: 32, target: TargetKind::KfVec3 },
    RefSpec { at: 0x250, shift: 0, bits: 16, target: TargetKind::KfF32 },
    RefSpec { at: 0x250, shift: 16, bits: 16, target: TargetKind::KfF32 },
    RefSpec { at: 0x254, shift: 0, bits: 16, target: TargetKind::KfF32 },
    RefSpec { at: 0x254, shift: 16, bits: 16, target: TargetKind::KfF32 },
]])]
#[case::lens_flare(7, 0x120, None, &[COMMON, &[
    RefSpec { at: 0x44, shift: 0, bits: 16, target: TargetKind::KfVec3 },
]])]
#[case::mass_billboard(8, 0xe0, None, &[COMMON, DRAW])]
#[case::radial_blur(9, 0xe0, Some((0x40, 0)), &[COMMON, FILTER])]
#[case::color_correct(9, 0x90, Some((0x40, 1)), &[COMMON, FILTER])]
#[case::god_rays(9, 0xb0, Some((0x40, 2)), &[COMMON, FILTER])]
#[case::bloom(9, 0x80, Some((0x40, 3)), &[COMMON, FILTER])]
#[case::light(10, 0x80, Some((0x45, 0)), &[COMMON, LIGHT])]
#[case::spot_light(10, 0xd0, Some((0x45, 1)), &[COMMON, LIGHT])]
#[case::hit(11, 0x50, None, &[COMMON])]
#[case::polygon_strip(15, 0x1d0, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x174, shift: 16, bits: 16, target: TargetKind::KfColor },
    RefSpec { at: 0x178, shift: 0, bits: 16, target: TargetKind::KfVec3 },
    RefSpec { at: 0x178, shift: 16, bits: 16, target: TargetKind::KfF32 },
]])]
#[case::custom(16, 0x200, None, &[COMMON, DRAW])]
#[case::cloth_polygon(17, 0x280, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x1d8, shift: 0, bits: 32, target: TargetKind::KfVec3 },
    RefSpec { at: 0x1dc, shift: 0, bits: 32, target: TargetKind::KfF32 },
]])]
#[case::adhesion(18, 0x200, None, &[COMMON, DRAW, POLYGON])]
#[case::billboard_strip(19, 0x1c0, None, &[COMMON, DRAW, BILLBOARD, &[
    RefSpec { at: 0x1a4, shift: 0, bits: 32, target: TargetKind::KfColor },
]])]
#[case::size_billboard(20, 0x1c0, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x1b0, shift: 0, bits: 32, target: TargetKind::ShadeLight },
    RefSpec { at: 0x1b4, shift: 0, bits: 32, target: TargetKind::KfF32 },
    RefSpec { at: 0x1b8, shift: 0, bits: 32, target: TargetKind::KfF32 },
    RefSpec { at: 0x1bc, shift: 0, bits: 32, target: TargetKind::KfF32 },
]])]
#[case::light_shaft(21, 0x1d0, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x1a8, shift: 0, bits: 32, target: TargetKind::KfVec3 },
]])]
#[case::point(22, 0x50, None, &[COMMON, DRAW])]
#[case::axis_polygon(23, 0x220, None, &[COMMON, DRAW, POLYGON])]
#[case::force(24, 0x90, None, &[COMMON])]
#[case::node_billboard(25, 0x200, None, &[COMMON, DRAW])]
#[case::trail(26, 0x1b0, None, &[COMMON, DRAW, &[
    RefSpec { at: 0x174, shift: 16, bits: 16, target: TargetKind::TexScroll },
]])]
fn particle_refs_resolve_and_round_trip(
    #[case] particle_type: u8,
    #[case] width: usize,
    #[case] selector: Option<(usize, u8)>,
    #[case] groups: &[&[RefSpec]],
) {
    let (bytes, expected) = build_particle_buffer(particle_type, width, selector, groups);
    let heads = Heads {
        unit_move_type: 0,
        offsets: [0; 4],
    };
    let args = ParamsArgs {
        buff_size: u32::try_from(bytes.len()).expect("len fits u32"),
        list_num: 1,
        joint_num: 0,
        heads,
    };
    let params = Params::parse(&bytes, &args).expect("params parse");
    assert_eq!(params.records.len(), 1 + expected.len(), "record count");
    for (offset, kind) in expected {
        let placed = params
            .records
            .iter()
            .find(|p| p.offset == offset)
            .expect("target record present");
        assert!(
            kind.matches(&placed.record),
            "target at {offset:#x} decoded as unexpected variant: {:?}",
            placed.record
        );
    }
    let back = params.to_bytes(&heads).expect("params serialize");
    assert_eq!(back, bytes, "round-trip bytes match");
}
