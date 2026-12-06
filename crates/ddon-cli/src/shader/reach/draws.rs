//! The draw states a material is drawn under, and the states each one writes.

use super::materials::Info;
use ddon_client::shader::{Effect, HANDLE_ID_SHIFT, object_id};
use ddon_client::shader_package::key::{
    AlphaTest, AmbientMask, ColorSpace, DeferredLight, Dissolve, DrawState, Fog, Instancing,
    Lambert, Lighting, Placement, States,
};

/// What every state holds before a draw is applied, so a state the draw writes is told apart.
const SENTINEL: u32 = 0xffff_ffff;

/// The scene passes every material is drawn in, beside its own.
const SCENE_PASSES: [u32; 3] = [12, 15, 17];

/// The weights per vertex a model's primitives take.
const WEIGHTS: [u8; 5] = [0, 1, 2, 4, 8];

/// The lighting a draw takes.
const LIGHTING: [Lighting; 5] = [
    Lighting::Forward,
    Lighting::Deferred(DeferredLight::SeparateSpecular),
    Lighting::Deferred(DeferredLight::ApproximateSpecular),
    Lighting::Deferred(DeferredLight::Monochrome),
    Lighting::Tangent,
];

/// The states one draw writes, by object index: those it writes where the material's `FBRDF`
/// allows deferred lighting, and those where it does not.
#[derive(Clone, Debug)]
pub(super) struct Writes {
    pub(super) allowed: Vec<(usize, u32)>,
    pub(super) refused: Vec<(usize, u32)>,
}

/// The object indexes of `FBRDF` and of the functions in it that allow deferred lighting.
pub(super) struct Brdf {
    pub(super) slot: usize,
    pub(super) allowing: Vec<usize>,
}

impl Brdf {
    /// `FBRDF` and its `FBRDF` and `FBRDFHalfLambert` functions, where `effect` has the slot.
    pub(super) fn of(effect: &Effect) -> Option<Self> {
        let index = |name: &str| {
            effect
                .object_index_by_handle(object_id(name.as_bytes()) << HANDLE_ID_SHIFT)
                .ok()
        };
        Some(Self {
            slot: index("FBRDF")?,
            allowing: ["FBRDF", "FBRDFHalfLambert"]
                .into_iter()
                .filter_map(index)
                .collect(),
        })
    }

    /// Whether a material's states let a draw's deferred lights in.
    pub(super) fn allows(&self, crcs: &[u32]) -> bool {
        crcs.get(self.slot)
            .and_then(|crc| usize::try_from(crc & 0xfff).ok())
            .is_some_and(|function| self.allowing.contains(&function))
    }
}

/// Every draw state a material of `info` is drawn under: the product of the weights, the
/// Lambert terms it takes, both colour spaces, the lighting, its alpha test, both fogs, the
/// ambient mask, instancing and dissolve, in the world placement, over the scene passes.
pub(super) fn draws(info: Info) -> Vec<DrawState> {
    let lambert: &[Lambert] = if info.half {
        &[Lambert::Full, Lambert::Half]
    } else {
        &[Lambert::Full]
    };
    let alpha = if info.alphatest {
        vec![AlphaTest::Compare(info.func), AlphaTest::Coverage]
    } else {
        vec![AlphaTest::Off]
    };
    let mut passes = SCENE_PASSES.to_vec();
    passes.push(u32::from(info.draw_pass));
    passes.sort_unstable();
    passes.dedup();
    let mut out = vec![base()];
    out = expand(&out, &WEIGHTS, |draw, weights| DrawState {
        weights,
        ..draw
    });
    out = expand(&out, lambert, |draw, lambert| DrawState { lambert, ..draw });
    out = expand(
        &out,
        &[ColorSpace::Linear, ColorSpace::Srgb],
        |draw, color| DrawState { color, ..draw },
    );
    out = expand(&out, &LIGHTING, |draw, lighting| DrawState {
        lighting,
        ..draw
    });
    out = expand(&out, &alpha, |draw, alpha_test| DrawState {
        alpha_test,
        ..draw
    });
    out = expand(&out, &[Fog::Default, Fog::Uber], |draw, fog| DrawState {
        fog,
        ..draw
    });
    out = expand(
        &out,
        &[AmbientMask::Off, AmbientMask::On],
        |draw, ambient_mask| DrawState {
            ambient_mask,
            ..draw
        },
    );
    out = expand(
        &out,
        &[Instancing::Off, Instancing::On],
        |draw, instancing| DrawState { instancing, ..draw },
    );
    out = expand(
        &out,
        &[Dissolve::Own, Dissolve::Texture],
        |draw, dissolve| DrawState { dissolve, ..draw },
    );
    expand(&out, &passes, |draw, scene_pass| DrawState {
        scene_pass,
        ..draw
    })
}

/// Each draw of `draws` with each of `choices`.
fn expand<T: Copy>(
    draws: &[DrawState],
    choices: &[T],
    with: impl Fn(DrawState, T) -> DrawState,
) -> Vec<DrawState> {
    draws
        .iter()
        .flat_map(|&draw| choices.iter().map(move |&choice| (draw, choice)))
        .map(|(draw, choice)| with(draw, choice))
        .collect()
}

/// The draw every choice starts from.
const fn base() -> DrawState {
    DrawState {
        weights: 0,
        inputlayout: 0,
        placement: Placement::World,
        scene_pass: 0,
        lambert: Lambert::Full,
        color: ColorSpace::Linear,
        lighting: Lighting::Forward,
        alpha_test: AlphaTest::Off,
        fog: Fog::Default,
        ambient_mask: AmbientMask::Off,
        instancing: Instancing::Off,
        dissolve: Dissolve::Own,
        encode_targets: 0,
    }
}

/// The states `draw` writes, or `None` where the effect file lacks a slot it sets.
pub(super) fn writes(effect: &Effect, brdf: Option<&Brdf>, draw: &DrawState) -> Option<Writes> {
    let refused = written(effect, brdf.map(|brdf| (brdf.slot, 0)), draw)?;
    let allowed = match brdf {
        Some(brdf) => {
            let own = u32::try_from(brdf.slot).ok()?;
            written(effect, Some((brdf.slot, own)), draw)?
        }
        None => refused.clone(),
    };
    Some(Writes { allowed, refused })
}

/// The states `draw` writes over states that each hold [`SENTINEL`], with `FBRDF` (where
/// given) holding the crc given: every state that then holds another value, but `FBRDF`
/// holding its own.
fn written(
    effect: &Effect,
    brdf: Option<(usize, u32)>,
    draw: &DrawState,
) -> Option<Vec<(usize, u32)>> {
    let count = effect.objects.len();
    let mut states = States::defaults(effect);
    for index in 0..count {
        states.set(index, SENTINEL).ok()?;
    }
    if let Some((slot, crc)) = brdf {
        states.set(slot, crc).ok()?;
    }
    draw.apply(effect, &mut states).ok()?;
    Some(
        (0..count)
            .filter_map(|index| {
                let crc = states.crc(index).ok()?;
                let kept = crc == SENTINEL || brdf == Some((index, crc));
                (!kept).then_some((index, crc))
            })
            .collect(),
    )
}
