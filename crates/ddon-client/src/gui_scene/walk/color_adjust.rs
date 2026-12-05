//! `cGUIObjColorAdjust`: the colour change its children are drawn with ([`ColorAdjust`]).

use super::Walk;
use crate::gui_scene::ColorAdjust;
use crate::gui_scene::state::{Prop, Props};

/// `nGUI::Draw`'s colour stack's depth: `pushColorConstantBuffer` pushes nothing past it.
const MAX_LEVELS: usize = 16;

/// `ColorControl` 0: the colour constant buffer pushed.
const CONTROL_SCALE: u32 = 0;
/// `ColorControl` 1: the saturation set.
const CONTROL_SATURATION: u32 = 1;

impl Walk<'_> {
    /// Draws `children` with the colour adjust `props` sets on what encloses it, as
    /// `cGUIObjColorAdjust::beginDraw` and `endDraw` do around them.
    pub(super) fn color_adjust(&mut self, props: &Props, children: impl FnOnce(&mut Self)) {
        let control = color_control(props);
        let enclosing = self.color;
        let mut pushed = false;
        match control {
            CONTROL_SCALE if self.color_levels < MAX_LEVELS => {
                self.color = push(enclosing, color_scale(props), ambient_color(props));
                self.color_levels += 1;
                pushed = true;
            }
            CONTROL_SCALE => self
                .report
                .unread(format!("a colour adjust nested past {MAX_LEVELS} levels")),
            CONTROL_SATURATION => self.color.saturation = Some(color_scale(props)[3]),
            _ => {}
        }
        children(self);
        if pushed {
            self.color_levels -= 1;
            self.color.scale = enclosing.scale;
            self.color.ambient = enclosing.ambient;
        } else if control == CONTROL_SATURATION {
            self.color.saturation = None;
        }
    }
}

/// `pushColorConstantBuffer`: under `enclosing`, the scale multiplied by `scale` and the ambient
/// plus `ambient` times the enclosing scale.
fn push(enclosing: ColorAdjust, scale: [f32; 4], ambient: [f32; 4]) -> ColorAdjust {
    ColorAdjust {
        scale: std::array::from_fn(|at| enclosing.scale[at] * scale[at]),
        ambient: std::array::from_fn(|at| {
            ambient[at].mul_add(enclosing.scale[at], enclosing.ambient[at])
        }),
        saturation: enclosing.saturation,
    }
}

/// `mColorControl`, the low four bits of the word `setColorControl` stores; 0 where unset (the
/// constructor clears it).
fn color_control(props: &Props) -> u32 {
    u32::try_from(props.int("ColorControl", 0) & 0xf).unwrap_or_default()
}

/// `mColorScale`: `ColorScale`, its w replaced by `Saturation` where that was set after it
/// (`setSaturation` writes `mColorScale.w`); 1 in each lane where unset (the constructor's).
fn color_scale(props: &Props) -> [f32; 4] {
    let mut scale = [1.0; 4];
    for (name, value) in props.in_set_order("") {
        match (name, value) {
            ("ColorScale", Prop::Vector(vector)) => scale = vector,
            ("Saturation", value) => {
                if let Some(w) = value.float() {
                    scale[3] = w;
                }
            }
            _ => {}
        }
    }
    scale
}

/// `mAmbientColor`'s bytes over 255, as `beginDraw` converts them (`* (1 / 255.0)`, the
/// constant at 0x1F65EF0); 0 where unset (the constructor's). A vector holds the bytes as
/// floats, as the vertex colours do (inferred: each lane rounded and clamped to a byte); an
/// integer is the packed `rgba`, red in the low byte.
fn ambient_color(props: &Props) -> [f32; 4] {
    let bytes = match props.get("AmbientColor") {
        Some(Prop::Vector(vector)) => vector.map(to_byte),
        Some(Prop::Int(word)) => (word & 0xffff_ffff).to_le_bytes()[..4]
            .first_chunk::<4>()
            .copied()
            .unwrap_or_default(),
        Some(Prop::Float(_)) | None => [0; 4],
    };
    bytes.map(|byte| f32::from(byte) / 255.0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded and clamped to 0..=255 first"
)]
fn to_byte(lane: f32) -> u8 {
    lane.round().clamp(0.0, 255.0) as u8
}
