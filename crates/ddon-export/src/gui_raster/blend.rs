//! One pixel blended by a `BLEND_DESC`: `src · source op dest · destination` per channel, the
//! colour by the desc's colour equation and the alpha by its alpha equation, each channel
//! written only where `wmask[0]` has its bit (red 1, green 2, blue 4, alpha 8). A desc whose
//! first render target does not blend writes the source.

use ddon_client::shader::{BlendDesc, BlendEquation, BlendFactor, BlendOp};

/// `source` blended over `destination` by `desc`.
pub(super) fn blend(desc: &BlendDesc, source: [f32; 4], destination: [f32; 4]) -> [f32; 4] {
    let blended = if desc.blends(0) {
        let color = desc.color();
        let alpha = desc.alpha();
        std::array::from_fn(|channel| {
            let equation = if channel == 3 { alpha } else { color };
            apply(equation, channel, source, destination)
        })
    } else {
        source
    };
    let mask = desc.wmask[0];
    std::array::from_fn(|channel| {
        if mask & (1 << channel) != 0 {
            blended[channel].clamp(0.0, 1.0)
        } else {
            destination[channel]
        }
    })
}

/// Channel `channel` of `equation` on `source` and `destination`.
fn apply(equation: BlendEquation, channel: usize, source: [f32; 4], destination: [f32; 4]) -> f32 {
    let s = source[channel] * factor(equation.src, channel, source, destination);
    let d = destination[channel] * factor(equation.dest, channel, source, destination);
    match equation.op {
        BlendOp::Subtract => s - d,
        BlendOp::ReverseSubtract => d - s,
        BlendOp::Min => source[channel].min(destination[channel]),
        BlendOp::Max => source[channel].max(destination[channel]),
        BlendOp::Add | BlendOp::Other(_) => s + d,
    }
}

/// Factor `factor` for channel `channel`. The draw's constant blend factor is not read: taken as
/// 1 (the scene lists the modes that use it).
fn factor(factor: BlendFactor, channel: usize, source: [f32; 4], destination: [f32; 4]) -> f32 {
    match factor {
        BlendFactor::One | BlendFactor::ConstantColor | BlendFactor::Other(_) => 1.0,
        BlendFactor::OneMinusConstantColor | BlendFactor::Zero => 0.0,
        BlendFactor::SrcColor => source[channel],
        BlendFactor::OneMinusSrcColor => 1.0 - source[channel],
        BlendFactor::SrcAlpha => source[3],
        BlendFactor::OneMinusSrcAlpha => 1.0 - source[3],
        BlendFactor::DestAlpha => destination[3],
        BlendFactor::OneMinusDestAlpha => 1.0 - destination[3],
        BlendFactor::DestColor => destination[channel],
        BlendFactor::OneMinusDestColor => 1.0 - destination[channel],
        BlendFactor::SrcAlphaSaturate => {
            if channel == 3 {
                1.0
            } else {
                source[3].min(1.0 - destination[3])
            }
        }
    }
}
