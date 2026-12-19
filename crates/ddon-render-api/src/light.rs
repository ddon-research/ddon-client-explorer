//! Scene light descriptors shared between stage exporters and GPU renderers.

/// A light source attached to a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneLight {
    /// Omnidirectional point light with smooth distance attenuation over `[start, end]`.
    Point {
        /// World-space light position.
        position: [f32; 3],
        /// Linear RGB intensity/colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB intensity/colour at night.
        night_color: [f32; 3],
        /// Inner distance where intensity begins to attenuate.
        start: f32,
        /// Outer distance where intensity reaches zero.
        end: f32,
    },
    /// Infinite directional light (`direction` points from surface toward the light).
    Directional {
        /// Vector pointing from lit surfaces toward the light source.
        direction: [f32; 3],
        /// Linear RGB intensity/colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB intensity/colour at night.
        night_color: [f32; 3],
    },
    /// Sky/ground hemisphere fill light.
    Hemisphere {
        /// Upper-hemisphere linear RGB colour during daytime.
        sky_day: [f32; 3],
        /// Lower-hemisphere linear RGB colour during daytime.
        ground_day: [f32; 3],
        /// Upper-hemisphere linear RGB colour at night.
        sky_night: [f32; 3],
        /// Lower-hemisphere linear RGB colour at night.
        ground_night: [f32; 3],
    },
    /// Constant ambient fill light.
    Ambient {
        /// Linear RGB ambient colour during daytime.
        day_color: [f32; 3],
        /// Linear RGB ambient colour at night.
        night_color: [f32; 3],
    },
}

impl SceneLight {
    /// Scales point-light positions and attenuation radii by `scale` (for example `0.01` to
    /// convert stage centimetres to metres).
    #[must_use]
    pub fn scaled(&self, scale: f32) -> Self {
        match *self {
            Self::Point {
                position,
                day_color,
                night_color,
                start,
                end,
            } => Self::Point {
                position: position.map(|v| v * scale),
                day_color,
                night_color,
                start: start * scale,
                end: end * scale,
            },
            other => other,
        }
    }
}
