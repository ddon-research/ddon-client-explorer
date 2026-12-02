//! The model's placement from a motion's root tracks (`uModel::updateMotionNullParam`).
//!
//! Each frame the client moves the model by the root tracks' change since the frame before:
//! `Δq = P⁻¹ · N` and `δ = R(Q · P⁻¹) · (T − T_prev)`, with `P` and `T_prev` the previous
//! values and `Q` the model's rotation; then `mPos += δ` and `mQuat = Q · Δq`. Summed from the
//! start frame `s`, with the model at the origin unrotated there, that is
//! `pos = R(N(s)⁻¹) · (T(f) − T(s))` and `rot = N(s)⁻¹ · N(f)`.

use super::{Error, Mirror, PoseOptions, RootMode, Trs};
use crate::motion_list::track::Track;
use glam::{Quat, Vec3};

/// The motion's root tracks: usage 3 the rotation `N`, usage 4 the translation `T`.
#[derive(Default)]
pub(super) struct RootTracks<'t, 'a> {
    pub(super) rotation: Option<&'t Track<'a>>,
    pub(super) translation: Option<&'t Track<'a>>,
}

/// The root tracks' values at a frame.
struct RootValues {
    translation: Vec3,
    rotation: Quat,
}

impl RootTracks<'_, '_> {
    /// The values at `frame`, mirrored as `uModel::updateMotionNullParam` mirrors them (T.x,
    /// N.y and N.z negated); a motion without a track holds none.
    fn at(&self, frame: f32, mirror: Mirror) -> Result<RootValues, Error> {
        let mut translation = match self.translation {
            Some(track) => {
                let [x, y, z, _] = track.sample(frame)?;
                Vec3::new(x, y, z)
            }
            None => Vec3::ZERO,
        };
        let mut rotation = match self.rotation {
            Some(track) => {
                let [x, y, z, w] = track.sample(frame)?;
                Quat::from_xyzw(x, y, z, w)
            }
            None => Quat::IDENTITY,
        };
        if mirror == Mirror::On {
            translation.x = -translation.x;
            rotation = Quat::from_xyzw(rotation.x, -rotation.y, -rotation.z, rotation.w);
        }
        Ok(RootValues {
            translation,
            rotation,
        })
    }
}

/// The model's placement at `frame` under the caller's options.
pub(super) fn placement(
    tracks: &RootTracks<'_, '_>,
    frame: f32,
    options: PoseOptions,
) -> Result<Trs, Error> {
    match options.root {
        RootMode::InPlace => Ok(Trs::IDENTITY),
        RootMode::Travel => {
            let start = tracks.at(options.start_frame, options.mirror)?;
            let now = tracks.at(frame, options.mirror)?;
            let back = start.rotation.inverse();
            Ok(Trs {
                translation: back * (now.translation - start.translation),
                rotation: (back * now.rotation).normalize(),
                scale: Vec3::ONE,
            })
        }
    }
}
